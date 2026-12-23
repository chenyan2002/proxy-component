//! `proxy-component instrument`: generates, builds and composes the proxy of a component.
use crate::codegen::Proxy;
use crate::compose::Components;
use crate::{Mode, codegen, project, proxy_wit};
use anyhow::{Context, Result};
use clap::Parser;
use std::path::{Path, PathBuf};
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
    let dir = project::init()?;

    // 1. Extract the WIT of the main component.
    crate::wit_util::extract_wit(&args.wasm_file, &dir.join("wit"))?;

    // 2. Generate the WIT and Rust sources of the proxy components, and build them.
    let (resolve, world) = generate_sources(&args, &dir)?;
    project::build(&dir, args.one_byte_page_size)?;
    let component = |proxy: Proxy| {
        let (resolve, world) = parse_wit(&dir, Some(proxy.world()))?;
        project::component(&dir, proxy, &resolve, world)
    };

    // 3. Compose them with the main component.
    let output = Path::new("composed.wasm");
    Components {
        args: &args,
        resolve: &resolve,
        world,
        main: &args.wasm_file,
        imports: &component(Proxy::Imports)?,
        exports: &component(Proxy::Exports)?,
    }
    .compose(&dir, output)?;
    eprintln!("Generated component: {}", output.display());
    Ok(())
}

/// Generates the WIT of the proxy components into `dir/wit`, over the main component's own
/// world, and their Rust sources into the directories of their crates. Returns the main
/// component's WIT.
pub fn generate_sources(args: &InstrumentArgs, dir: &Path) -> Result<(Resolve, WorldId)> {
    let (resolve, world) = parse_wit(dir, None)?;
    let mut files = proxy_wit::generate(&args.mode, &resolve, world)?;
    let write_files = |files: &wit_bindgen_core::Files| {
        files
            .iter()
            .try_for_each(|(name, content)| project::write(&dir.join("wit").join(name), content))
    };
    write_files(&files)?;
    // The exports world takes the extra imports of the parsed one.
    let (exports_resolve, tmp_exports) = parse_wit(dir, Some("tmp-exports"))?;
    let exports_world = proxy_wit::exports_world(&args.mode, &exports_resolve, tmp_exports)?;
    files.push("component.wit", exports_world.as_bytes());
    write_files(&files)?;

    for proxy in [Proxy::Imports, Proxy::Exports] {
        let (mut resolve, world) = parse_wit(dir, Some(proxy.world()))?;
        let bindings = crate::wit_util::generate_bindings(&mut resolve, world)?;
        let lib = codegen::generate(
            &args.mode,
            proxy,
            resolve,
            world,
            &bindings,
            args.one_byte_page_size,
        )?;
        let crate_dir = dir.join(proxy.crate_name());
        project::write(&crate_dir.join("bindings.rs"), bindings)?;
        project::write(&crate_dir.join("lib.rs"), lib)?;
    }
    Ok((resolve, world))
}

/// The WIT in `dir/wit`, and its `world`, or its only one.
fn parse_wit(dir: &Path, world: Option<&str>) -> Result<(Resolve, WorldId)> {
    let dir = dir.join("wit");
    let mut resolve = Resolve::default();
    let (pkg, _files) = resolve
        .push_dir(&dir)
        .with_context(|| format!("Failed to parse wit files in {}", dir.display()))?;
    let world = resolve
        .select_world(&[pkg], world)
        .context("Failed to select a world from the parsed wit files")?;
    Ok((resolve, world))
}
