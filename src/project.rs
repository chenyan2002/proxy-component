//! The Rust project of the generated components: a workspace of their crates, and of those they
//! link.
use crate::codegen::Proxy;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use wit_component::{ComponentEncoder, embed_component_metadata};
use wit_parser::{Resolve, WorldId};

/// A crate to write next to the generated ones: its name, its `[dependencies]`, and its source
/// files, by their paths in the crate.
type Crate = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The source files of the crate `$name` of this repository.
macro_rules! sources {
    ($name:literal: $($file:literal),* $(,)?) => {
        &[$(($file, include_str!(concat!("../crates/", $name, "/", $file)))),*]
    };
}

/// The crates the imports component of a record or replay links: the runtime, and what it builds
/// on. Of `gamma` and `trace` only the types: Γ and the replay cursor run in the prebuilt
/// recorder, so their `logic` feature, and its files, are left out.
const RUNTIME_CRATES: &[Crate] = &[
    (
        "abi-proxy",
        r#"[features]
in-process = []

[dependencies]
futures-channel = "0.3"
gamma = { path = "../gamma" }
trace = { path = "../trace" }
wit-bindgen = { workspace = true, features = ["macros"] }
"#,
        sources![
            "abi-proxy":
            "src/abi.rs",
            "src/component.rs",
            "src/component/record.rs",
            "src/component/replay.rs",
            "src/hooks.rs",
            "src/label.rs",
            "src/lib.rs",
            "src/record.rs",
            "src/replay.rs",
            // Its imports of the recorder (`proxy:recorder/runtime`).
            "wit/recorder.wit",
            "wit/util.wit",
        ],
    ),
    (
        "gamma",
        r#"[features]
logic = []

[dependencies]
wit-bindgen = { workspace = true, features = ["macros"] }
"#,
        // The WIT has `proxy:util/gamma-types`, which it generates.
        sources!["gamma": "src/lib.rs", "wit/util.wit"],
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
        // The WIT has `proxy:recorder/types`, which it generates.
        sources![
            "trace":
            "src/display.rs",
            "src/lib.rs",
            "src/semantics.rs",
            "wit/recorder.wit",
            "wit/util.wit",
        ],
    ),
];

/// Creates the project, without the generated sources. `runtime`: the imports component links the
/// runtime.
pub fn init(runtime: bool) -> Result<PathBuf> {
    let dir = PathBuf::from("/tmp/proxy-component");
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    write(
        &dir.join("Cargo.toml"),
        include_str!("../assets/workspace_cargo.toml"),
    )?;
    for proxy in [Proxy::Imports, Proxy::Exports] {
        let name = proxy.crate_name();
        let mut toml = include_str!("../assets/proj_cargo.toml").replace("{proj_name}", name);
        if runtime && proxy == Proxy::Imports {
            toml.push_str("abi-proxy = { path = \"../abi-proxy\" }\n");
        }
        write(&dir.join(name).join("Cargo.toml"), toml)?;
    }
    if runtime {
        for (name, deps, files) in RUNTIME_CRATES {
            let toml = format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{deps}"
            );
            write(&dir.join(name).join("Cargo.toml"), toml)?;
            for (file, content) in *files {
                write(&dir.join(name).join(file), content)?;
            }
        }
    }
    Ok(dir)
}

/// Writes a file, and the directories it is in.
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, content).with_context(|| format!("failed to write {}", path.display()))
}

/// Builds the project's core modules, for [`component`].
pub fn build(dir: &Path, one_byte_page_size: bool) -> Result<()> {
    // A relay's thread takes its start function from the exported function table, which
    // wit-component finds as `__indirect_function_table` (see `assets/relay.rs`).
    let mut rustflags = "-C link-arg=--export-table".to_string();
    if one_byte_page_size {
        rustflags.push_str(" -C link-arg=--page-size=1");
    }
    let status = Command::new("cargo")
        .env("RUSTFLAGS", rustflags)
        .args(["build", "--target=wasm32-unknown-unknown", "--release"])
        .current_dir(dir)
        .status()?;
    assert!(status.success());
    Ok(())
}

/// Makes the component of the world `world` from the built module of `proxy`. Returns its path.
pub fn component(dir: &Path, proxy: Proxy, resolve: &Resolve, world: WorldId) -> Result<PathBuf> {
    let name = proxy.crate_name();
    let path = dir.join(format!("target/wasm32-unknown-unknown/release/{name}.wasm"));
    let mut wasm = fs::read(&path)?;
    let encoding = wit_component::StringEncoding::UTF8;
    embed_component_metadata(&mut wasm, resolve, world, encoding, false)?;
    let component = ComponentEncoder::default()
        .module(&wasm)?
        .encode()
        .context("failed to encode a component from module")?;
    fs::write(&path, component)?;
    Ok(path)
}
