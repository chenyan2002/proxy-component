//! The WIT and the bindings of components, and the names of the interfaces in them.
use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::path::Path;
use wit_component::WitPrinter;
use wit_parser::{Resolve, WorldId, WorldItem, WorldKey};

// In record mode, the guest sees a copy of each imported package with its namespace
// prefixed by `wrapped-` in WIT, which becomes `wrapped_` in the generated Rust modules
// (see `crate::codegen::util::is_wrapped`).
const WRAPPED_WIT: &str = "wrapped-";
/// `ns:pkg/iface` -> `wrapped-ns:pkg/iface`
pub fn wrapped_name(name: &str) -> String {
    format!("{WRAPPED_WIT}{name}")
}
/// `wrapped-ns:pkg/iface` -> `Some("ns:pkg/iface")`
pub fn strip_wrapped(name: &str) -> Option<&str> {
    name.strip_prefix(WRAPPED_WIT)
}

// The tool's own interfaces.

pub const DEBUG: &str = "proxy:util/debug";
pub const DIALOG: &str = "proxy:util/dialog";
/// Γ: the recorder's, or in a dialog the gamma component's.
pub const GAMMA: &str = "proxy:util/gamma";
/// How the generated components exchange resources and ends.
pub const CONVERSION: &str = "proxy:conversion/conversion";
/// The hooks a rewritten P3 guest imports from the imports component.
pub const HOOKS: &str = "proxy:abi/hooks";
/// What the exports component imports from the imports component's runtime: in a record, to
/// report the host's calls and drops, and in a replay, to make the trace's.
pub const EXPORT_RECORD: &str = "proxy:recorder/export-record@0.1.0";
pub const EXPORT_REPLAY: &str = "proxy:recorder/export-replay@0.1.0";
/// The types of the trace and of Γ. Only types, so no component exports them: the generated
/// components' and the recorder's imports of them stay the composition's, which the host meets
/// with nothing (Wasmtime checks no type of an instance import).
pub const TRACE_TYPES: &str = "proxy:recorder/types@0.1.0";
pub const GAMMA_TYPES: &str = "proxy:util/gamma-types";

/// Whether the main component's import `name` is one of the tool's interfaces, which are linked
/// as they are, not virtualized.
pub fn is_tool_interface(name: &str) -> bool {
    name.starts_with("proxy:util/") || name == HOOKS
}

/// Names of the interfaces in a world's imports or exports.
pub fn interface_names<'r>(
    resolve: &Resolve,
    items: impl IntoIterator<Item = (&'r WorldKey, &'r WorldItem)>,
) -> Result<Vec<String>> {
    items
        .into_iter()
        .map(|(key, item)| match item {
            WorldItem::Interface { .. } => Ok(resolve.name_world_key(key)),
            _ => bail!(
                "unsupported world item `{}`: only interfaces are supported",
                resolve.name_world_key(key)
            ),
        })
        .collect()
}

/// Interface imports of a built component. Reading them from the wasm
/// accounts for unused imports being optimized away.
pub fn import_names(file: &Path) -> Result<Vec<String>> {
    use wit_parser::decoding::{DecodedWasm, decode};
    let bytes = std::fs::read(file)?;
    let DecodedWasm::Component(resolve, id) = decode(&bytes)? else {
        bail!("{} is not a component", file.display());
    };
    interface_names(&resolve, &resolve.worlds[id].imports)
}

/// Extract WIT definitions from a wasm component and write them to `out_dir`.
/// Equivalent to `wasm-tools component wit <wasm_file> --out-dir <out_dir>`.
pub fn extract_wit(wasm_file: &Path, out_dir: &Path) -> Result<()> {
    let wasm = std::fs::read(wasm_file)
        .with_context(|| format!("failed to read {}", wasm_file.display()))?;
    let decoded = wit_component::decode(&wasm)
        .with_context(|| format!("failed to decode component {}", wasm_file.display()))?;
    let resolve = decoded.resolve();
    let main_pkg = decoded.package();

    std::fs::create_dir_all(out_dir)?;

    let mut names: HashMap<&str, HashMap<&str, usize>> = HashMap::new();
    for (_id, pkg) in resolve.packages.iter() {
        *names
            .entry(&pkg.name.name)
            .or_default()
            .entry(&pkg.name.namespace)
            .or_insert(0) += 1;
    }

    for (id, pkg) in resolve.packages.iter() {
        let is_main = id == main_pkg;
        let mut printer = WitPrinter::default();
        printer.print(resolve, id, &[])?;
        let output = printer.output.to_string();
        let dir = if is_main {
            out_dir.to_path_buf()
        } else {
            out_dir.join("deps")
        };
        let packages_with_same_name = &names[pkg.name.name.as_str()];
        let packages_with_same_namespace = packages_with_same_name[pkg.name.namespace.as_str()];
        let stem = if packages_with_same_name.len() == 1 {
            if packages_with_same_namespace == 1 {
                pkg.name.name.clone()
            } else {
                pkg.name
                    .version
                    .as_ref()
                    .map(|ver| format!("{}@{}", pkg.name.name, ver))
                    .unwrap_or_else(|| pkg.name.name.clone())
            }
        } else if packages_with_same_namespace == 1 {
            format!("{}:{}", pkg.name.namespace, pkg.name.name)
        } else {
            pkg.name.to_string()
        };
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{stem}.wit"));
        std::fs::write(&path, &output)?;
    }
    Ok(())
}

/// Generate Rust bindings for a world, returning the bindings file.
/// Equivalent to `wit-bindgen rust --generate-all --merge-structurally-equal-types=true`.
pub fn generate_bindings(resolve: &mut Resolve, world: WorldId) -> Result<String> {
    use wit_bindgen_core::{Files, WorldGenerator};
    let opts = wit_bindgen_rust::Opts {
        generate_all: true,
        merge_structurally_equal_types: Some(Some(true)),
        ..Default::default()
    };
    let mut generator = opts.build();
    let mut files = Files::default();
    generator.generate(resolve, world, &mut files)?;
    // A single file, `{world}.rs`
    let (_, content) = files
        .iter()
        .next()
        .context("wit-bindgen generated no file")?;
    Ok(String::from_utf8(content.to_vec())?)
}
