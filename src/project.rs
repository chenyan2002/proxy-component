//! The Rust project of the generated components: a workspace of their crates.
use crate::codegen::Proxy;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use wit_component::{ComponentEncoder, embed_component_metadata};
use wit_parser::{Resolve, WorldId};

/// Creates the project, without the generated sources.
pub fn init() -> Result<PathBuf> {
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
        let toml = include_str!("../assets/proj_cargo.toml").replace("{proj_name}", name);
        write(&dir.join(name).join("Cargo.toml"), toml)?;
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
    let mut cmd = Command::new("cargo");
    if one_byte_page_size {
        cmd.env("RUSTFLAGS", "-C link-arg=--page-size=1");
    }
    let status = cmd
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
