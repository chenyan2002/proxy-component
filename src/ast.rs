use crate::Mode;
use crate::instrument::InstrumentArgs;
use crate::wit_util::*;
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use wit_bindgen_core::name_package_module;
use wit_bindgen_core::{Files, Source};
use wit_component::WitPrinter;
use wit_parser::*;

pub struct Opt<'a> {
    args: &'a InstrumentArgs,
    mode: Mode,
    /// How each import of the main component is linked.
    main_imports: BTreeMap<String, LinkType>,
    main_exports: BTreeSet<String>,
    /// How each import of the generated `imports` component is linked.
    imports_links: BTreeMap<String, LinkType>,
    /// How each import of the generated `exports` component is linked.
    exports_links: BTreeMap<String, LinkType>,
    need_debug: bool,
}
/// The hooks a rewritten P3 guest imports from the imports proxy.
const HOOKS: &str = "proxy:abi/hooks";
/// What the exports proxy imports from the imports proxy's runtime: in a record, to report the
/// host's calls and drops, and in a replay, to make the trace's.
const EXPORT_RECORD: &str = "proxy:recorder/export-record@0.1.0";
const EXPORT_REPLAY: &str = "proxy:recorder/export-replay@0.1.0";
/// The trace, which the recorder writes in a record and holds, with its cursor, in a replay,
/// for the imports proxy's runtime.
const TRACE: [&str; 2] = [
    "proxy:recorder/%record@0.1.0",
    "proxy:recorder/replay@0.1.0",
];
/// The trace's types, which the interfaces of `TRACE` use. Only types, so no component exports
/// them: the imports component's and the recorder's imports of it stay the composition's, which
/// the host meets with nothing (Wasmtime checks no type of an instance import).
const TRACE_TYPES: &str = "proxy:recorder/types@0.1.0";
/// Γ: the recorder's, or in a dialog the gamma component's.
const GAMMA: &str = "proxy:util/gamma";
/// Γ's types, which `GAMMA` uses: like `TRACE_TYPES`, the composition's import.
const GAMMA_TYPES: &str = "proxy:util/gamma-types";
/// The instance in the composed component that provides an import.
enum LinkType {
    Debug,
    Recorder,
    /// Γ (`proxy:util/gamma`): the bundled recorder's, or the gamma component's.
    Gamma,
    Imports,
    /// `proxy:abi/hooks`, which the imports component implements: not a host import.
    Hooks,
    Main,
    Host,
}
impl<'a> Opt<'a> {
    pub fn new(args: &'a InstrumentArgs) -> Self {
        let mode = args.mode.clone();
        Self {
            args,
            mode,
            main_imports: BTreeMap::new(),
            main_exports: BTreeSet::new(),
            imports_links: BTreeMap::new(),
            exports_links: BTreeMap::new(),
            need_debug: false,
        }
    }
    /// Whether the imports component holds the runtime (see docs/p3-thin-abi.md), which records
    /// or replays the trace. The exports component reaches it through `proxy:recorder/export-record`
    /// or `proxy:recorder/export-replay`.
    /// The recorder holds the trace and Γ for the runtime and both proxies. A guest the
    /// rewriter hooked calls its hooks.
    fn runtime(&self) -> bool {
        matches!(self.mode, Mode::Record | Mode::Replay)
    }
    /// The interface the exports component of a record or replay imports from the runtime.
    fn export_driver(&self) -> &'static str {
        match self.mode {
            Mode::Replay => EXPORT_REPLAY,
            _ => EXPORT_RECORD,
        }
    }
    /// How `proxy:util/debug` is linked: to the debug component, or with `--use-host-recorder`
    /// in a record or replay, to the host (`proxy-component run`).
    fn debug_link(&mut self) -> LinkType {
        if self.runtime() && self.args.use_host_recorder {
            LinkType::Host
        } else {
            self.need_debug = true;
            LinkType::Debug
        }
    }
    /// The imports and exports of the generated components that don't depend on the main
    /// component's world. `imports` picks the imports component's.
    fn push_mode_imports(&self, out: &mut Source, imports: bool) {
        match self.mode {
            Mode::Record | Mode::Replay => {
                out.push_str("import proxy:util/debug;\n");
                if imports {
                    out.push_str(&format!(
                        "export {HOOKS};\nexport {};\n",
                        self.export_driver()
                    ));
                    for name in TRACE {
                        out.push_str(&format!("import {name};\n"));
                    }
                } else {
                    out.push_str(&format!("import {};\n", self.export_driver()));
                }
                out.push_str(&format!("import {GAMMA};\n"));
                return;
            }
            // Fuzz and dialog are out of date: they wrote their sessions through the removed
            // `proxy:recorder/record`, and must move onto the runtime to write traces again.
            Mode::Fuzz => out.push_str("import proxy:util/debug;\n"),
            Mode::Dialog => out.push_str("import proxy:util/dialog;\n"),
        }
        out.push_str("import proxy:util/gamma;\n");
    }
    /// Whether the gamma component (`import:gamma`) provides Γ, rather than the bundled
    /// recorder. The matches list every mode, so that a new mode has to choose.
    pub fn needs_gamma_component(&self) -> bool {
        match (&self.mode, self.args.use_host_recorder) {
            // The recorder holds Γ.
            (Mode::Record | Mode::Replay, _) => false,
            (Mode::Fuzz, _) => false,
            (Mode::Dialog, _) => true,
        }
    }
    /// Whether the composition needs the bundled recorder (`import:recorder`).
    pub fn needs_recorder(&self) -> bool {
        match (&self.mode, self.args.use_host_recorder) {
            // The recorder keeps the runtime's trace and Γ.
            (Mode::Record | Mode::Replay, _) => true,
            // Fuzz writes its session as a trace.
            (Mode::Fuzz, _) => true,
            // `proxy-component run` records dialog's session.
            (Mode::Dialog, _) => false,
        }
    }
    fn generate_main_wit(
        &mut self,
        resolve: &Resolve,
        id: WorldId,
        files: &mut Files,
    ) -> Result<()> {
        let mut out = Source::default();
        let world = &resolve.worlds[id];
        let imports = interface_names(resolve, &world.imports)?;
        if imports.iter().any(|name| name == HOOKS) {
            self.main_imports.insert(HOOKS.to_string(), LinkType::Hooks);
        }
        out.push_str("package component:proxy;\n");
        out.push_str("world imports {\n");
        self.push_mode_imports(&mut out, true);
        out.push_str("export proxy:conversion/conversion;\n");
        for name in imports {
            // Exported by `push_mode_imports`.
            if name == HOOKS {
                continue;
            }
            // Don't virtualize util imports
            if name.starts_with("proxy:util/") {
                // `push_mode_imports` imports the debug interface of a record or replay.
                if !(self.runtime() && name == "proxy:util/debug") {
                    out.push_str(&format!("import {name};\n"));
                }
                let link = self.debug_link();
                self.main_imports.insert(name, link);
                continue;
            }
            match self.mode {
                Mode::Record => {
                    out.push_str(&format!("import {name};\n"));
                    out.push_str(&format!("export {};\n", wrapped_name(&name)));
                }
                Mode::Replay | Mode::Fuzz | Mode::Dialog => {
                    out.push_str(&format!("export {name};\n"))
                }
            }
            self.main_imports.insert(name, LinkType::Imports);
        }
        out.push_str("}\n");
        out.push_str("world tmp-exports {\n");
        for name in interface_names(resolve, &world.exports)? {
            match self.mode {
                Mode::Record => {
                    out.push_str(&format!("import {};\n", wrapped_name(&name)));
                    out.push_str(&format!("export {name};\n"));
                }
                Mode::Replay | Mode::Fuzz | Mode::Dialog => {
                    out.push_str(&format!("import {name};\n"));
                }
            }
            self.main_exports.insert(name);
        }
        if matches!(self.mode, Mode::Replay | Mode::Fuzz | Mode::Dialog) {
            out.push_str("export proxy:recorder/start@0.1.0;\n")
        }
        out.push_str("}\n");
        files.push("component.wit", out.as_bytes());
        Ok(())
    }
    pub fn generate_exports_world(
        &self,
        resolve: &Resolve,
        id: WorldId,
        files: &mut Files,
    ) -> Result<()> {
        let mut out = Source::default();
        let world = &resolve.worlds[id];
        out.push_str("world exports {\n");
        self.push_mode_imports(&mut out, false);
        out.push_str("import proxy:conversion/conversion;\n");
        for name in interface_names(resolve, &world.imports)? {
            out.push_str(&format!("import {name};\n"));
        }
        for name in interface_names(resolve, &world.exports)? {
            out.push_str(&format!("export {name};\n"));
        }
        out.push_str("}\n");
        files.push("component.wit", out.as_bytes());
        Ok(())
    }
    pub fn generate_wac(
        &mut self,
        imports_wasm: &Path,
        exports_wasm: &Path,
        out_dir: &Path,
    ) -> Result<()> {
        self.load_imports(imports_wasm)?;
        self.load_exports(exports_wasm)?;
        let mut out = Source::default();
        out.push_str("package component:composed;\n");
        if self.need_debug {
            out.push_str("let debug = new import:debug { ... };\n");
        }
        if self.needs_recorder() {
            out.push_str("let recorder = new import:recorder { ... };\n");
        }
        if self.needs_gamma_component() {
            out.push_str("let gamma = new import:gamma { ... };\n");
        }
        out.push_str("let imports = new import:proxy {\n");
        let mut has_host = false;
        for (name, link_type) in &self.imports_links {
            has_host |= self.push_external_link(&mut out, name, link_type);
        }
        close_instance(&mut out, has_host);
        out.push_str("let main = new root:component {\n");
        has_host = false;
        for (name, link_type) in &self.main_imports {
            match link_type {
                LinkType::Debug => push_link(&mut out, name, "debug", name),
                LinkType::Host => has_host = true,
                LinkType::Imports => {
                    let export = match self.mode {
                        Mode::Record => wrapped_name(name),
                        _ => name.clone(),
                    };
                    push_link(&mut out, name, "imports", &export);
                }
                LinkType::Hooks => push_link(&mut out, name, "imports", name),
                LinkType::Main | LinkType::Recorder | LinkType::Gamma => unreachable!(),
            }
        }
        close_instance(&mut out, has_host);
        out.push_str("let final = new export:proxy {\n");
        has_host = false;
        for (name, link_type) in &self.exports_links {
            match link_type {
                LinkType::Imports => push_link(&mut out, name, "imports", name),
                LinkType::Main => {
                    push_link(&mut out, name, "main", strip_wrapped(name).unwrap_or(name))
                }
                _ => has_host |= self.push_external_link(&mut out, name, link_type),
            }
        }
        close_instance(&mut out, has_host);
        out.push_str("export final...;\n");
        std::fs::write(out_dir.join("compose.wac"), out.as_bytes())?;
        Ok(())
    }
    /// Links an import that is provided outside of the generated and main components.
    /// Returns true if the import is left for the host to provide.
    fn push_external_link(&self, out: &mut Source, name: &str, link_type: &LinkType) -> bool {
        match link_type {
            LinkType::Debug => push_link(out, name, "debug", name),
            LinkType::Recorder if self.needs_recorder() => push_link(out, name, "recorder", name),
            LinkType::Recorder | LinkType::Host => return true,
            LinkType::Gamma if self.needs_gamma_component() => push_link(out, name, "gamma", name),
            LinkType::Gamma => push_link(out, name, "recorder", name),
            LinkType::Imports | LinkType::Hooks | LinkType::Main => unreachable!(),
        }
        false
    }
    pub fn generate_component(
        &mut self,
        resolve: &Resolve,
        id: WorldId,
        files: &mut Files,
    ) -> Result<()> {
        let main_pkg = resolve.worlds[id].package.unwrap();
        self.generate_main_wit(resolve, id, files)?;
        self.generate_conversion_wit(resolve, id, files);
        if matches!(self.mode, Mode::Record) {
            generate_wrapped_wits(resolve, main_pkg, files)?;
        }
        files.push(
            "deps/recorder.wit",
            include_str!("../assets/recorder.wit").as_bytes(),
        );
        files.push(
            "deps/util.wit",
            include_str!("../assets/util.wit").as_bytes(),
        );
        if self.runtime() {
            // The whole `proxy:abi` package, over the part of it the guest's WIT has, as
            // `deps/util.wit` above is over the guest's `proxy:util`.
            files.push("deps/abi.wit", abi_instrument::WIT.as_bytes());
        }
        Ok(())
    }
    /// Generate the `proxy:conversion` interface for converting the resources of the interfaces
    /// the main component imports, which the generated components virtualize, between them.
    fn generate_conversion_wit(&self, resolve: &Resolve, world: WorldId, files: &mut Files) {
        let mut resources = BTreeMap::new();
        let imports = resolve.worlds[world].imports.iter();
        let virtualized = imports.filter_map(|(key, item)| match item {
            // Not virtualized, see `generate_main_wit`
            _ if resolve.name_world_key(key).starts_with("proxy:util/") => None,
            WorldItem::Interface { id, .. } => Some(*id),
            _ => None,
        });
        for iface_id in virtualized {
            let iface = &resolve.interfaces[iface_id];
            if iface.name.is_none() {
                continue;
            }
            let pkg_id = iface.package.unwrap();
            let pkg_name = &resolve.packages[pkg_id].name;
            let iface_name = iface.name.as_ref().unwrap();
            for (ty_name, ty_id) in iface.types.iter() {
                let ty = &resolve.types[*ty_id];
                if matches!(ty.kind, TypeDefKind::Resource) {
                    let resource = resolve.id_of(iface_id).unwrap();
                    // Unique across versions of a package, like wit-bindgen's module names.
                    let bindgen_name = format!(
                        "{}:{}/{iface_name}",
                        pkg_name.namespace,
                        name_package_module(resolve, pkg_id)
                    );
                    assert!(
                        resources
                            .insert(*ty_id, (ty_name, resource, bindgen_name))
                            .is_none()
                    );
                }
            }
        }
        let mut out = Source::default();
        // The `use`s of the functions, which may share them.
        let mut uses = BTreeSet::new();
        for (resource, iface, bindgen_name) in resources.into_values() {
            use heck::ToKebabCase;
            let func_name = format!("{bindgen_name}-{resource}").to_kebab_case();
            match self.mode {
                Mode::Record => {
                    let wrapped_iface = wrapped_name(&iface);
                    let wrapped_func = wrapped_name(&func_name);
                    uses.insert(format!("use {iface}.{{{resource} as host-{func_name}}};"));
                    uses.insert(format!(
                        "use {wrapped_iface}.{{{resource} as {wrapped_func}}};"
                    ));
                    out.push_str(&format!(
                        "get-{wrapped_func}: func(x: host-{func_name}) -> {wrapped_func};\n",
                    ));
                    out.push_str(&format!(
                        "get-host-{func_name}: func(x: {wrapped_func}) -> host-{func_name};\n",
                    ));
                    // The identity of a wrapped resource: the host handle it wraps, so that both
                    // generated components name each instance alike in Γ.
                    out.push_str(&format!(
                        "get-id-{wrapped_func}: func(x: borrow<{wrapped_func}>) -> u32;\n",
                    ));
                }
                Mode::Replay | Mode::Fuzz | Mode::Dialog => {
                    uses.insert(format!("use {iface}.{{{resource} as {func_name}}};"));
                    // A mock, and its identity.
                    out.push_str(&format!("get-mock-{func_name}: func() -> {func_name};\n"));
                    out.push_str(&format!(
                        "get-id-{func_name}: func(x: borrow<{func_name}>) -> u32;\n"
                    ));
                }
            }
        }
        // The ends of the guest's exports, which the imports component holds the other side of.
        // A record's relays them: the exports component hands the host's end of an argument's
        // stream or future over, and gets the end to give the guest, and the other way for a
        // result's, with the label the stream or future has, if `Relate` gave it one first. A
        // replay's mocks them: the exports component gets the guest's end of an argument's, and
        // sends the one of a result's, under the trace's label.
        let sides: &[Option<&str>] = match self.mode {
            Mode::Record => &[Some("host"), Some("wrapped")],
            Mode::Replay => &[None],
            Mode::Fuzz | Mode::Dialog => &[],
        };
        let mut ends = BTreeSet::new();
        let exports = resolve.worlds[world].exports.values();
        for item in exports.filter(|_| !sides.is_empty()) {
            let funcs: Vec<&Function> = match item {
                WorldItem::Interface { id, .. } => {
                    resolve.interfaces[*id].functions.values().collect()
                }
                WorldItem::Function(func) => vec![func],
                WorldItem::Type { .. } => vec![],
            };
            for func in funcs {
                let tys = func.params.iter().map(|p| &p.ty).chain(&func.result);
                for ty in tys {
                    export_ends(resolve, ty, &mut |id| {
                        let kind = match resolve.types[id].kind {
                            TypeDefKind::Stream(_) => "stream",
                            _ => "future",
                        };
                        let tys: Vec<_> = sides
                            .iter()
                            .map(|side| wit_type(resolve, world, &Type::Id(id), *side, &mut uses))
                            .collect();
                        ends.insert((kind, tys));
                    });
                }
            }
        }
        let mut counts = BTreeMap::new();
        for (kind, tys) in ends {
            let n = counts.entry(kind).or_insert(0);
            match &tys[..] {
                [host, wrapped] => out.push_str(&format!(
                    "relay-{kind}-in-{n}: func(label: option<string>, end: {host}) -> tuple<{wrapped}, string>;\n\
                     relay-{kind}-out-{n}: func(label: option<string>, end: {wrapped}) -> tuple<{host}, string>;\n"
                )),
                [ty] => out.push_str(&format!(
                    "get-mock-{kind}-{n}: func(label: string) -> {ty};\n\
                     send-mock-{kind}-{n}: func(label: string, end: {ty});\n"
                )),
                _ => unreachable!(),
            }
            *n += 1;
        }
        let mut wit = Source::default();
        wit.push_str("package proxy:conversion;\ninterface conversion {");
        for line in &uses {
            wit.push_str(&format!("\n{line}"));
        }
        if !uses.is_empty() || !out.is_empty() {
            wit.push_str("\n");
        }
        wit.push_str(&out);
        wit.push_str("}\n");
        files.push("deps/conversion.wit", wit.as_bytes());
    }
    fn load_imports(&mut self, file: &Path) -> Result<()> {
        for name in import_names(file)? {
            let link_type = match name.as_str() {
                "proxy:util/debug" => self.debug_link(),
                "proxy:util/dialog" => LinkType::Host,
                "proxy:util/gamma" => LinkType::Gamma,
                TRACE_TYPES | GAMMA_TYPES => LinkType::Host,
                name if name.starts_with("proxy:recorder/") => LinkType::Recorder,
                _ => LinkType::Host,
            };
            self.imports_links.insert(name, link_type);
        }
        Ok(())
    }
    fn load_exports(&mut self, file: &Path) -> Result<()> {
        for name in import_names(file)? {
            let link_type = match name.as_str() {
                "proxy:util/debug" => self.debug_link(),
                "proxy:conversion/conversion" | EXPORT_RECORD | EXPORT_REPLAY => LinkType::Imports,
                "proxy:util/dialog" | GAMMA_TYPES => LinkType::Host,
                GAMMA => LinkType::Gamma,
                name if name.starts_with("proxy:recorder/") => LinkType::Recorder,
                name if matches!(self.mode, Mode::Record) => match strip_wrapped(name) {
                    Some(stripped) if self.main_exports.contains(stripped) => LinkType::Main,
                    Some(_) => LinkType::Imports,
                    None => LinkType::Host,
                },
                name if self.main_exports.contains(name) => LinkType::Main,
                _ => LinkType::Imports,
            };
            self.exports_links.insert(name, link_type);
        }
        Ok(())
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

fn push_link(out: &mut Source, name: &str, instance: &str, export: &str) {
    out.push_str(&format!("\"{name}\": {instance}[\"{export}\"] ,\n"));
}
fn close_instance(out: &mut Source, has_host: bool) {
    if has_host {
        out.push_str("...,\n");
    }
    out.push_str("};\n");
}

/// Names of the interfaces in a world's imports or exports.
fn interface_names<'r>(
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
fn import_names(file: &Path) -> Result<Vec<String>> {
    use wit_parser::decoding::{DecodedWasm, decode};
    let bytes = std::fs::read(file)?;
    let DecodedWasm::Component(resolve, id) = decode(&bytes)? else {
        bail!("{} is not a component", file.display());
    };
    interface_names(&resolve, &resolve.worlds[id].imports)
}

/// The streams and futures a value of `ty` has, not counting those in their payloads, which
/// cross the other way.
fn export_ends(resolve: &Resolve, ty: &Type, f: &mut impl FnMut(TypeId)) {
    let Type::Id(id) = ty else { return };
    let mut each = |tys: &mut dyn Iterator<Item = &Type>| {
        for ty in tys {
            export_ends(resolve, ty, f);
        }
    };
    match &resolve.types[*id].kind {
        TypeDefKind::Stream(_) | TypeDefKind::Future(_) => f(*id),
        TypeDefKind::Record(r) => each(&mut r.fields.iter().map(|f| &f.ty)),
        TypeDefKind::Tuple(t) => each(&mut t.types.iter()),
        TypeDefKind::Variant(v) => each(&mut v.cases.iter().filter_map(|c| c.ty.as_ref())),
        TypeDefKind::Result(r) => each(&mut r.ok.iter().chain(&r.err)),
        TypeDefKind::Map(k, v) => each(&mut [k, v].into_iter()),
        TypeDefKind::Option(t)
        | TypeDefKind::List(t)
        | TypeDefKind::FixedLengthList(t, _)
        | TypeDefKind::Type(t) => each(&mut std::iter::once(t)),
        TypeDefKind::Resource
        | TypeDefKind::Handle(_)
        | TypeDefKind::Flags(_)
        | TypeDefKind::Enum(_)
        | TypeDefKind::Unknown => {}
    }
}

/// `ty` in WIT, with a `use` in `uses` of each named type it has, under a name unique across
/// packages, like wit-bindgen's module names. In a record, `side` is `host` or `wrapped`: the
/// type as the host sees it, or the guest.
fn wit_type(
    resolve: &Resolve,
    world: WorldId,
    ty: &Type,
    side: Option<&str>,
    uses: &mut BTreeSet<String>,
) -> String {
    use heck::ToKebabCase;
    let id = match ty {
        Type::Bool => return "bool".into(),
        Type::U8 => return "u8".into(),
        Type::U16 => return "u16".into(),
        Type::U32 => return "u32".into(),
        Type::U64 => return "u64".into(),
        Type::S8 => return "s8".into(),
        Type::S16 => return "s16".into(),
        Type::S32 => return "s32".into(),
        Type::S64 => return "s64".into(),
        Type::F32 => return "f32".into(),
        Type::F64 => return "f64".into(),
        Type::Char => return "char".into(),
        Type::String => return "string".into(),
        Type::ErrorContext => return "error-context".into(),
        Type::Id(id) => *id,
    };
    let def = &resolve.types[id];
    if let (Some(name), TypeOwner::Interface(iface)) = (&def.name, def.owner) {
        // Only the imports component's interfaces, the host's, have types it can name.
        let key = WorldKey::Interface(iface);
        if resolve.worlds[world].exports.contains_key(&key) {
            panic!(
                "a stream or future of {name}, a type of the guest's exports, is not supported yet"
            );
        }
        let pkg = resolve.interfaces[iface].package.unwrap();
        let alias = format!(
            "{}:{}/{}-{name}",
            resolve.packages[pkg].name.namespace,
            name_package_module(resolve, pkg),
            resolve.interfaces[iface].name.as_ref().unwrap(),
        )
        .to_kebab_case();
        let iface = resolve.id_of(iface).unwrap();
        let (alias, iface) = match side {
            None => (alias, iface),
            Some("wrapped") => (wrapped_name(&alias), wrapped_name(&iface)),
            Some(side) => (format!("{side}-{alias}"), iface),
        };
        uses.insert(format!("use {iface}.{{{name} as {alias}}};"));
        return alias;
    }
    let mut p = |ty: &Type| wit_type(resolve, world, ty, side, uses);
    match &def.kind {
        TypeDefKind::List(t) => format!("list<{}>", p(t)),
        TypeDefKind::FixedLengthList(t, n) => format!("list<{}, {n}>", p(t)),
        TypeDefKind::Option(t) => format!("option<{}>", p(t)),
        TypeDefKind::Map(k, v) => format!("map<{}, {}>", p(k), p(v)),
        TypeDefKind::Result(r) => match (&r.ok, &r.err) {
            (None, None) => "result".into(),
            (Some(ok), None) => format!("result<{}>", p(ok)),
            (None, Some(err)) => format!("result<_, {}>", p(err)),
            (Some(ok), Some(err)) => format!("result<{}, {}>", p(ok), p(err)),
        },
        TypeDefKind::Tuple(t) => {
            let tys: Vec<_> = t.types.iter().map(p).collect();
            format!("tuple<{}>", tys.join(", "))
        }
        TypeDefKind::Stream(t) | TypeDefKind::Future(t) => {
            let kind = if matches!(def.kind, TypeDefKind::Stream(_)) {
                "stream"
            } else {
                "future"
            };
            match t {
                Some(t) => format!("{kind}<{}>", p(t)),
                None => kind.into(),
            }
        }
        TypeDefKind::Handle(Handle::Own(r)) => p(&Type::Id(*r)),
        TypeDefKind::Handle(Handle::Borrow(r)) => format!("borrow<{}>", p(&Type::Id(*r))),
        TypeDefKind::Type(t) => p(t),
        kind => panic!("a {} of no interface in a stream or future", kind.as_str()),
    }
}
