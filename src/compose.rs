//! Composes the main component with the two generated ones and the bundled ones they need, with
//! `wac`.
use crate::Mode;
use crate::instrument::InstrumentArgs;
use crate::wit_util::*;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use wit_parser::{Resolve, WorldId};

/// The components the CLI bundles (see Makefile `build-components`), as `wac` instances.
const DEBUG_COMPONENT: &str = "debug";
const RECORDER_COMPONENT: &str = "recorder";
const GAMMA_COMPONENT: &str = "gamma";
/// The instances of the generated component that implements the main component's imports, and of
/// the main component.
const IMPORTS: &str = "imports";
const MAIN: &str = "main";

/// The wasm of a bundled component, of the build that `args` asks for.
fn bundled(name: &str, args: &InstrumentArgs) -> &'static [u8] {
    macro_rules! asset {
        ($file:literal) => {
            include_bytes!(concat!("../assets/", $file, ".wasm"))
        };
    }
    match (name, args.one_byte_page_size) {
        (DEBUG_COMPONENT, false) => asset!("debug"),
        (DEBUG_COMPONENT, true) => asset!("debug.one_byte_page"),
        (RECORDER_COMPONENT, true) if args.fastly => asset!("recorder.fastly.one_byte_page"),
        (RECORDER_COMPONENT, false) => asset!("recorder"),
        (RECORDER_COMPONENT, true) => asset!("recorder.one_byte_page"),
        (GAMMA_COMPONENT, false) => asset!("gamma"),
        (GAMMA_COMPONENT, true) => asset!("gamma.one_byte_page"),
        _ => unreachable!("{name} is not bundled"),
    }
}

/// What provides an import in the composition.
enum Provider {
    /// An instance, by its export of the name.
    Instance(&'static str, String),
    /// The host: it stays an import of the composition.
    Host,
}

/// The components to compose.
pub struct Components<'a> {
    pub args: &'a InstrumentArgs,
    /// The WIT of the main component.
    pub resolve: &'a Resolve,
    pub world: WorldId,
    /// The wasm files: the main component, and the generated ones.
    pub main: &'a Path,
    pub imports: &'a Path,
    pub exports: &'a Path,
}

impl Components<'_> {
    /// Writes the composition to `output`, by way of files in `dir`.
    pub fn compose(&self, dir: &Path, output: &Path) -> Result<()> {
        let world = &self.resolve.worlds[self.world];
        let main_imports = interface_names(self.resolve, &world.imports)?;
        let main_exports = interface_names(self.resolve, &world.exports)?;
        let main_exports = BTreeSet::from_iter(main_exports);

        let imports = links(import_names(self.imports)?, |name| {
            self.tool_provider(name).unwrap_or(Provider::Host)
        });
        let main = links(main_imports, |name| self.main_provider(name));
        let exports = links(import_names(self.exports)?, |name| {
            self.exports_provider(name, &main_exports)
        });

        let mut wac = String::from("package component:composed;\n");
        let mut cmd = Command::new("wac");
        cmd.arg("compose");
        let mut dep = |package: &str, wasm: &Path| {
            cmd.arg("--dep")
                .arg(format!("{package}={}", wasm.display()));
        };
        dep("root:component", self.main);
        dep("import:proxy", self.imports);
        dep("export:proxy", self.exports);
        // The bundled components that something imports.
        for component in [DEBUG_COMPONENT, RECORDER_COMPONENT, GAMMA_COMPONENT] {
            let used = [&imports, &main, &exports]
                .into_iter()
                .flat_map(|links| links.values())
                .any(|p| matches!(p, Provider::Instance(name, _) if *name == component));
            if used {
                let wasm = dir.join(format!("{component}.wasm"));
                std::fs::write(&wasm, bundled(component, self.args))?;
                dep(&format!("import:{component}"), &wasm);
                wac.push_str(&format!(
                    "let {component} = new import:{component} {{ ... }};\n"
                ));
            }
        }
        push_instance(&mut wac, IMPORTS, "import:proxy", &imports);
        push_instance(&mut wac, MAIN, "root:component", &main);
        push_instance(&mut wac, "final", "export:proxy", &exports);
        wac.push_str("export final...;\n");

        let wac_path = dir.join("compose.wac");
        std::fs::write(&wac_path, wac)?;
        let status = cmd.arg(&wac_path).arg("-o").arg(output).status()?;
        assert!(status.success());
        Ok(())
    }

    /// What provides one of the tool's interfaces to any component. `None` for other interfaces,
    /// and for those of the generated imports component.
    fn tool_provider(&self, name: &str) -> Option<Provider> {
        let dialog = matches!(self.args.mode, Mode::Dialog);
        let component = match name {
            // `proxy-component run` is the host of both.
            DEBUG if self.args.use_host_recorder => return Some(Provider::Host),
            DIALOG => return Some(Provider::Host),
            DEBUG => DEBUG_COMPONENT,
            TRACE_TYPES | GAMMA_TYPES => return Some(Provider::Host),
            // The recorder keeps Γ. A dialog has none: `proxy-component run` records it.
            GAMMA if dialog => GAMMA_COMPONENT,
            GAMMA => RECORDER_COMPONENT,
            _ if !name.starts_with("proxy:recorder/") => return None,
            EXPORT_RECORD | EXPORT_REPLAY => return None,
            _ if dialog => return Some(Provider::Host),
            _ => RECORDER_COMPONENT,
        };
        Some(Provider::Instance(component, name.to_string()))
    }
    /// What provides an import of the main component: the generated imports component, unless
    /// the interface isn't virtualized.
    fn main_provider(&self, name: &str) -> Provider {
        if let Some(provider) = self.tool_provider(name) {
            return provider;
        }
        let export = if name == HOOKS || self.args.mode.mocks_host() {
            name.to_string()
        } else {
            wrapped_name(name)
        };
        Provider::Instance(IMPORTS, export)
    }
    /// What provides an import of the generated exports component: the main component its
    /// exports, and the imports component the interfaces they need.
    fn exports_provider(&self, name: &str, main_exports: &BTreeSet<String>) -> Provider {
        if let Some(provider) = self.tool_provider(name) {
            return provider;
        }
        // In a record, what comes from the guest's side is wrapped, and the rest is the host's.
        let guest_name = match strip_wrapped(name) {
            Some(guest_name) => guest_name,
            None if self.args.mode.mocks_host() || name.starts_with("proxy:") => name,
            None => return Provider::Host,
        };
        if main_exports.contains(guest_name) {
            Provider::Instance(MAIN, guest_name.to_string())
        } else {
            Provider::Instance(IMPORTS, name.to_string())
        }
    }
}

fn links(names: Vec<String>, provider: impl Fn(&str) -> Provider) -> BTreeMap<String, Provider> {
    names
        .into_iter()
        .map(|name| {
            let provider = provider(&name);
            (name, provider)
        })
        .collect()
}

/// Writes the instance `name` of `package`, with its imports from `links`.
fn push_instance(wac: &mut String, name: &str, package: &str, links: &BTreeMap<String, Provider>) {
    wac.push_str(&format!("let {name} = new {package} {{\n"));
    for (import, provider) in links {
        if let Provider::Instance(instance, export) = provider {
            wac.push_str(&format!("  \"{import}\": {instance}[\"{export}\"],\n"));
        }
    }
    if links.values().any(|p| matches!(p, Provider::Host)) {
        wac.push_str("  ...,\n");
    }
    wac.push_str("};\n");
}
