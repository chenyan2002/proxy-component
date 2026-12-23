//! The WIT of the two generated components: their worlds, `imports` and `exports` (see
//! `codegen::Proxy`), and the packages the worlds use besides the main component's.
use crate::Mode;
use crate::wit_util::*;
use anyhow::Result;
use wit_bindgen_core::{Files, Source};
use wit_component::WitPrinter;
use wit_parser::*;

mod conversion;

/// The package the main component's WIT is replaced with. Its world `tmp-exports` is `exports`
/// without the interfaces of the host that the exports' types need, which only show once it is
/// parsed (see [`exports_world`]).
pub fn generate(mode: &Mode, resolve: &Resolve, main: WorldId) -> Result<Files> {
    let world = &resolve.worlds[main];
    let mut out = Source::default();
    out.push_str("package component:proxy;\nworld imports {\n");
    out.push_str(&tool_interfaces(mode));
    out.push_str(&format!("export {CONVERSION};\n"));
    for name in interface_names(resolve, &world.imports)? {
        // The tool's interfaces aren't virtualized.
        if is_tool_interface(&name) {
            continue;
        }
        if mode.mocks_host() {
            out.push_str(&format!("export {name};\n"));
        } else {
            out.push_str(&format!(
                "import {name};\nexport {};\n",
                wrapped_name(&name)
            ));
        }
    }
    out.push_str("}\nworld tmp-exports {\n");
    for name in interface_names(resolve, &world.exports)? {
        if mode.mocks_host() {
            out.push_str(&format!("import {name};\n"));
        } else {
            out.push_str(&format!(
                "import {};\nexport {name};\n",
                wrapped_name(&name)
            ));
        }
    }
    if mode.mocks_host() {
        out.push_str("export proxy:recorder/start-replay@0.1.0;\n");
    }
    out.push_str("}\n");

    let mut files = Files::default();
    files.push("component.wit", out.as_bytes());
    let conversion = conversion::generate(mode, resolve, main);
    files.push("deps/conversion.wit", conversion.as_bytes());
    if matches!(mode, Mode::Record) {
        let main_pkg = world.package.unwrap();
        generate_wrapped_wits(resolve, main_pkg, &mut files)?;
    }
    files.push(
        "deps/recorder.wit",
        include_bytes!("../../assets/recorder.wit"),
    );
    files.push("deps/util.wit", include_bytes!("../../assets/util.wit"));
    Ok(files)
}

/// The world `exports`, from the parsed world `tmp-exports`.
pub fn exports_world(mode: &Mode, resolve: &Resolve, tmp_exports: WorldId) -> Result<Source> {
    let world = &resolve.worlds[tmp_exports];
    let mut out = Source::default();
    out.push_str("world exports {\n");
    out.push_str(&tool_interfaces(mode));
    out.push_str(&format!("import {CONVERSION};\n"));
    for name in interface_names(resolve, &world.imports)? {
        out.push_str(&format!("import {name};\n"));
    }
    for name in interface_names(resolve, &world.exports)? {
        out.push_str(&format!("export {name};\n"));
    }
    out.push_str("}\n");
    Ok(out)
}

/// The tool's interfaces that both generated components import, whatever the main component's
/// world.
fn tool_interfaces(mode: &Mode) -> String {
    let record = "proxy:recorder/%record@0.1.0";
    match mode {
        Mode::Record => format!("import {record};\nimport {GAMMA};\n"),
        Mode::Replay => format!("import proxy:recorder/replay@0.1.0;\nimport {GAMMA};\n"),
        // Fuzz writes its session as a trace, and so does dialog, through `proxy-component run`.
        Mode::Fuzz => format!("import {DEBUG};\nimport {record};\nimport {GAMMA};\n"),
        Mode::Dialog => format!("import {DIALOG};\nimport {record};\nimport {GAMMA};\n"),
    }
}

/// Generate a copy of every non-main package with the namespace prefixed by `wrapped-`.
fn generate_wrapped_wits(resolve: &Resolve, main_pkg: PackageId, files: &mut Files) -> Result<()> {
    let mut resolve = resolve.clone();
    resolve.package_names = resolve
        .package_names
        .into_iter()
        .map(|(mut name, id)| {
            name.namespace = wrapped_name(&name.namespace);
            (name, id)
        })
        .collect();
    for (_, pkg) in resolve.packages.iter_mut() {
        pkg.name.namespace = wrapped_name(&pkg.name.namespace);
    }
    for (id, pkg) in resolve.packages.iter().filter(|(id, _)| *id != main_pkg) {
        let mut printer = WitPrinter::default();
        printer.print_package(&resolve, id, true)?;
        let filename = match &pkg.name.version {
            Some(ver) => format!("{}@{}.wit", pkg.name.name, ver),
            None => format!("{}.wit", pkg.name.name),
        };
        files.push(
            &format!("deps/{}", wrapped_name(&filename)),
            printer.output.to_string().as_bytes(),
        );
    }
    Ok(())
}
