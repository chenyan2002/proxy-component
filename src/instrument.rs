use crate::{Mode, codegen};
use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use wit_bindgen_core::Files;
use wit_component::{ComponentEncoder, embed_component_metadata};
use wit_parser::{Resolve, WorldId};

#[derive(Parser)]
pub struct InstrumentArgs {
    /// The path to the wasm component file.
    pub wasm_file: PathBuf,
    /// Instrumentation mode
    #[arg(short, long)]
    pub mode: Mode,
    /// Whether to use the host recorder implementation or link the recorder component
    #[arg(long)]
    pub use_host_recorder: bool,
    /// Use 1-byte wasm pages for the generated and bundled components
    #[arg(long)]
    pub one_byte_page_size: bool,
    /// Record on Fastly Compute: write the trace to the `proxy-trace` log endpoint instead of
    /// stdout. Implies --one-byte-page-size.
    #[arg(long)]
    pub fastly: bool,
}

const DEBUG_WASM: &[u8] = include_bytes!("../assets/debug.wasm");
const RECORDER_WASM: &[u8] = include_bytes!("../assets/recorder.wasm");
const GAMMA_WASM: &[u8] = include_bytes!("../assets/gamma.wasm");
// Built with `--features one-byte-page` (see Makefile `build-components`).
const DEBUG_WASM_ONE_BYTE_PAGE: &[u8] = include_bytes!("../assets/debug.one_byte_page.wasm");
const RECORDER_WASM_ONE_BYTE_PAGE: &[u8] = include_bytes!("../assets/recorder.one_byte_page.wasm");
const GAMMA_WASM_ONE_BYTE_PAGE: &[u8] = include_bytes!("../assets/gamma.one_byte_page.wasm");
// Built with `--features fastly,one-byte-page`.
const RECORDER_WASM_FASTLY: &[u8] = include_bytes!("../assets/recorder.fastly.one_byte_page.wasm");

pub fn run(mut args: InstrumentArgs) -> Result<()> {
    if args.use_host_recorder && !matches!(args.mode, Mode::Record | Mode::Replay) {
        anyhow::bail!("--use-host-recorder only works in record or replay mode");
    }
    if args.fastly {
        if !matches!(args.mode, Mode::Record) || args.use_host_recorder {
            anyhow::bail!("--fastly only works in record mode, with the bundled recorder");
        }
        args.one_byte_page_size = true;
    }
    // Every guest goes through the rewriter, which hooks a P3 guest's canonical sites (see
    // docs/p3-thin-abi.md) and gives back a guest with none, e.g. any P2 guest, as it is.
    let guest = fs::read(&args.wasm_file)
        .with_context(|| format!("failed to read {}", args.wasm_file.display()))?;
    let hooked = abi_instrument::instrument(&guest)?;
    let sites: Vec<codegen::Site> = hooked
        .sites
        .iter()
        .map(|s| (s.op.to_string(), s.instance, s.functions.clone()))
        .collect();
    let runtime = matches!(args.mode, Mode::Record | Mode::Replay);
    if !sites.is_empty() && !runtime {
        anyhow::bail!("a guest with async sites can only be recorded or replayed yet");
    }
    // 1. Create a tmp directory and initialize a new Rust project in it.
    let tmp_dir = init_rust_project(runtime)?;
    let wit_dir = tmp_dir.join("wit");

    // 2. Extract WIT from the rewritten guest into {tmp_dir/wit}. A hooked P3 guest imports
    // `proxy:abi/hooks`, which tells `Opt` it is one.
    // TODO: no need to write to disk
    let guest_path = tmp_dir.join("guest.wasm");
    fs::write(&guest_path, &hooked.component)?;
    crate::wit_util::extract_wit(&guest_path, &wit_dir)?;

    // 3-5. Generate the WIT and Rust sources of the proxy components.
    let mut opts = generate_sources(&args, &tmp_dir, &sites)?;
    // 6. cargo build
    let mut cmd = Command::new("cargo");
    // A relay's thread takes its start function from the exported function table, which
    // wit-component finds as `__indirect_function_table` (see `assets/relay.rs`).
    let mut rustflags = "-C link-arg=--export-table".to_string();
    if args.one_byte_page_size {
        rustflags.push_str(" -C link-arg=--page-size=1");
    }
    cmd.env("RUSTFLAGS", rustflags);
    cmd.arg("build")
        .arg("--target=wasm32-unknown-unknown")
        .arg("--release")
        .current_dir(tmp_dir.as_path());
    let status = cmd.status()?;
    assert!(status.success());

    let exports_wasm_path =
        component_new(&tmp_dir, &wit_dir, "exports", "release/record_exports.wasm")?;
    let imports_wasm_path =
        component_new(&tmp_dir, &wit_dir, "imports", "release/record_imports.wasm")?;
    // 7. run wac
    opts.generate_wac(&imports_wasm_path, &exports_wasm_path, &wit_dir)?;
    let output_file = "composed.wasm";
    let imports = format!("import:proxy={}", imports_wasm_path.display());
    let exports = format!("export:proxy={}", exports_wasm_path.display());
    let root = format!("root:component={}", guest_path.display());
    let (debug_wasm, recorder_wasm, gamma_wasm) = if args.fastly {
        (
            DEBUG_WASM_ONE_BYTE_PAGE,
            RECORDER_WASM_FASTLY,
            GAMMA_WASM_ONE_BYTE_PAGE,
        )
    } else if args.one_byte_page_size {
        (
            DEBUG_WASM_ONE_BYTE_PAGE,
            RECORDER_WASM_ONE_BYTE_PAGE,
            GAMMA_WASM_ONE_BYTE_PAGE,
        )
    } else {
        (DEBUG_WASM, RECORDER_WASM, GAMMA_WASM)
    };
    fs::write(tmp_dir.join("debug.wasm"), debug_wasm)?;
    let debug = format!("import:debug={}/debug.wasm", tmp_dir.display());
    let wac_path = tmp_dir.join("wit/compose.wac");
    let mut cmd = Command::new("wac");
    cmd.arg("compose")
        .arg("--dep")
        .arg(&imports)
        .arg("--dep")
        .arg(&exports)
        .arg("--dep")
        .arg(&debug)
        .arg("--dep")
        .arg(&root)
        .arg(&wac_path)
        .arg("-o")
        .arg(output_file);
    if opts.needs_recorder() {
        let wasm_path = tmp_dir.join("recorder.wasm");
        fs::write(&wasm_path, recorder_wasm)?;
        let recorder = format!("import:recorder={}", wasm_path.display());
        cmd.arg("--dep").arg(&recorder);
    }
    if opts.needs_gamma_component() {
        let wasm_path = tmp_dir.join("gamma.wasm");
        fs::write(&wasm_path, gamma_wasm)?;
        let gamma = format!("import:gamma={}", wasm_path.display());
        cmd.arg("--dep").arg(&gamma);
    }
    let status = cmd.status()?;
    assert!(status.success());
    eprintln!("Generated component: {output_file}");
    Ok(())
}

/// Generates the WIT of the proxy components into `dir/wit`, next to the main component's
/// WIT, and their Rust sources into `dir/record_imports` and `dir/record_exports`. `sites` are
/// the rewritten guest's hook sites.
pub fn generate_sources<'a>(
    args: &'a InstrumentArgs,
    dir: &Path,
    sites: &[codegen::Site],
) -> Result<crate::ast::Opt<'a>> {
    let wit_dir = dir.join("wit");
    // 3. Parse the main wit file from dir/wit and feed into opts.generate_component
    let (resolve, world) = parse_wit(&wit_dir, None)?;
    let mut opts = crate::ast::Opt::new(args);
    let mut files = Files::default();
    opts.generate_component(&resolve, world, &mut files)?;

    // 4. Write generated files to the temp directory.
    for (name, content) in files.iter() {
        let path = wit_dir.as_path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, content)?;
    }
    // Re-generate exports world to bring in extra imports
    let (export_resolve, export_world) = parse_wit(&wit_dir, Some("tmp-exports"))?;
    opts.generate_exports_world(&export_resolve, export_world, &mut files)?;
    for (name, content) in files.iter() {
        let path = wit_dir.as_path().join(name);
        eprintln!("Generating: {}", path.display());
        std::fs::write(&path, content)?;
    }

    // 5. Generate Rust binding for both import and export interface
    bindgen(
        dir,
        &wit_dir,
        &args.mode,
        "imports",
        "record_imports",
        args.one_byte_page_size,
        sites,
    )?;
    bindgen(
        dir,
        &wit_dir,
        &args.mode,
        "exports",
        "record_exports",
        args.one_byte_page_size,
        sites,
    )?;
    Ok(opts)
}

fn parse_wit(dir: &Path, world: Option<&str>) -> Result<(Resolve, WorldId)> {
    let mut resolve = Resolve::default();
    let (pkg, _files) = resolve
        .push_dir(dir)
        .with_context(|| format!("Failed to parse wit files in {}", dir.display()))?;

    let world = resolve
        .select_world(&[pkg], world)
        .context("Failed to select a world from the parsed wit files")?;
    Ok((resolve, world))
}
fn bindgen(
    tmp_dir: &Path,
    wit_dir: &Path,
    mode: &Mode,
    world_name: &str,
    dest_name: &str,
    use_custom_allocator: bool,
    sites: &[codegen::Site],
) -> Result<()> {
    let out_dir = tmp_dir.join(dest_name);
    fs::create_dir_all(&out_dir)?;
    let (mut resolve, world) = parse_wit(wit_dir, Some(world_name))?;
    let bindings = crate::wit_util::generate_bindings(&mut resolve, world)?;
    fs::write(out_dir.join("bindings.rs"), &bindings)?;
    let lib = codegen::generate(mode, resolve, world, &bindings, use_custom_allocator, sites)?;
    fs::write(out_dir.join("lib.rs"), lib)?;
    Ok(())
}
fn component_new(
    tmp_dir: &Path,
    wit_dir: &Path,
    world_name: &str,
    wasm_file: &str,
) -> Result<PathBuf> {
    let wasm_path = tmp_dir
        .join("target/wasm32-unknown-unknown/")
        .join(wasm_file);
    let world = "component:proxy/".to_string() + world_name;
    // embed component type metadata
    let mut wasm = fs::read(&wasm_path)?;
    let (resolve, world_id) = parse_wit(wit_dir, Some(&world))?;
    embed_component_metadata(
        &mut wasm,
        &resolve,
        world_id,
        wit_component::StringEncoding::UTF8,
        false,
    )?;
    // create component from the embedded module.
    let component = ComponentEncoder::default()
        .module(&wasm)?
        .encode()
        .context("failed to encode a component from module")?;
    fs::write(&wasm_path, component)?;
    Ok(wasm_path)
}
/// A crate to write next to the generated ones: its name, its `[dependencies]`, and its source
/// files, by their paths in the crate.
type Crate = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
/// The crates the imports component of a record or replay links: the runtime, and what it builds
/// on. Of `gamma` and `trace` only the types: Γ and the replay cursor run in the prebuilt
/// recorder, so their `logic` feature, and its files, are left out.
const RUNTIME_CRATES: &[Crate] = &[
    (
        "abi-proxy",
        r#"[dependencies]
futures-channel = "0.3"
gamma = { path = "../gamma" }
trace = { path = "../trace" }
wit-bindgen = { workspace = true, features = ["macros"] }
"#,
        &[
            ("src/lib.rs", include_str!("../crates/abi-proxy/src/lib.rs")),
            (
                "src/component.rs",
                include_str!("../crates/abi-proxy/src/component.rs"),
            ),
            // Its imports of the recorder (`proxy:recorder/runtime`).
            ("wit/util.wit", include_str!("../assets/util.wit")),
            ("wit/recorder.wit", include_str!("../assets/recorder.wit")),
        ],
    ),
    (
        "gamma",
        r#"[features]
logic = []

[dependencies]
wit-bindgen = { workspace = true, features = ["macros"] }
"#,
        &[
            ("src/lib.rs", include_str!("../crates/gamma/src/lib.rs")),
            // `proxy:util/gamma-types`, which it generates.
            ("wit/util.wit", include_str!("../assets/util.wit")),
        ],
    ),
    (
        "trace",
        r#"[features]
logic = []

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
wit-bindgen = { workspace = true, features = ["macros"] }
"#,
        &[
            ("src/lib.rs", include_str!("../crates/trace/src/lib.rs")),
            // `proxy:recorder/types`, which it generates.
            ("wit/util.wit", include_str!("../assets/util.wit")),
            ("wit/recorder.wit", include_str!("../assets/recorder.wit")),
        ],
    ),
];

/// `runtime`: the imports component links the runtime.
fn init_rust_project(runtime: bool) -> Result<PathBuf> {
    /*let tmp_dir = tempfile::Builder::new()
    .prefix("proxy-component-")
    .disable_cleanup(true)
    .tempdir_in("/tmp")?;*/
    let tmp_dir = PathBuf::from("/tmp/proxy-component");
    // create tmp_dir, if exists, empty the dir
    if tmp_dir.exists() {
        fs::remove_dir_all(&tmp_dir)?;
    }
    fs::create_dir_all(&tmp_dir)?;
    fs::write(
        tmp_dir.join("Cargo.toml"),
        include_str!("../assets/workspace_cargo.toml"),
    )?;

    let wit_dir = tmp_dir.join("wit");
    let import_src_dir = tmp_dir.join("record_imports");
    let export_src_dir = tmp_dir.join("record_exports");
    fs::create_dir_all(&wit_dir)?;
    fs::create_dir_all(&import_src_dir)?;
    fs::create_dir_all(&export_src_dir)?;
    let toml = include_str!("../assets/proj_cargo.toml");
    let mut import_toml = toml.replace("{proj_name}", "record_imports");
    if runtime {
        import_toml.push_str("abi-proxy = { path = \"../abi-proxy\" }\n");
        for (name, deps, files) in RUNTIME_CRATES {
            let dir = tmp_dir.join(name);
            fs::create_dir_all(&dir)?;
            let toml = format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{deps}"
            );
            fs::write(dir.join("Cargo.toml"), toml)?;
            for (file, content) in *files {
                let path = dir.join(file);
                fs::create_dir_all(path.parent().unwrap())?;
                fs::write(path, content)?;
            }
        }
    }
    fs::write(import_src_dir.join("Cargo.toml"), import_toml)?;
    fs::write(
        export_src_dir.join("Cargo.toml"),
        toml.replace("{proj_name}", "record_exports"),
    )?;
    Ok(tmp_dir)
}
