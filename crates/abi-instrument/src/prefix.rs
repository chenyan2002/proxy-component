//! What the rewriter places at the start of a component definition: the hook imports,
//! the lowered hooks every adapter calls, and one wrapper component per child instantiation
//! that tells the child its site base.
use crate::adapter::{I32, Imports, finish, site_id, support, trampoline_table};
use crate::rewrite::Prefix;
use crate::{INSTANCE, INTERFACE, WIT};
use std::sync::OnceLock;
use wasm_encoder::{
    Alias, CanonicalFunctionSection, Component, ComponentAliasSection, ComponentExportKind,
    ComponentExportSection, ComponentImportSection, ComponentSectionId, ComponentTypeRef,
    ComponentTypeSection, ComponentValType, ExportKind, ExportSection, Function, InstanceSection,
    InstanceType, ModuleArg, NestedComponentSection, PrimitiveValType, RawSection,
};

/// The type section of [`INTERFACE`], with its one instance type, as wit-component encodes
/// an import of it from `wit/hooks.wit`. So the hooks have one definition, the WIT, which the
/// generated imports proxy implements.
fn hooks_type_section() -> &'static [u8] {
    static SECTION: OnceLock<Vec<u8>> = OnceLock::new();
    SECTION.get_or_init(|| encode_hooks_type().expect("wit/hooks.wit encodes as an import"))
}

fn encode_hooks_type() -> anyhow::Result<Vec<u8>> {
    use wit_component::{ComponentEncoder, StringEncoding, embed_component_metadata};
    let mut resolve = wit_parser::Resolve::default();
    let world = "hooks-import";
    let wit = format!("{WIT}\nworld {world} {{ import hooks; }}\n");
    let package = resolve.push_str("hooks.wit", &wit)?;
    let world = resolve.select_world(&[package], Some(world))?;
    let mut module =
        wit_component::dummy_module(&resolve, world, wit_parser::ManglingAndAbi::Standard32);
    embed_component_metadata(&mut module, &resolve, world, StringEncoding::UTF8, false)?;
    let component = ComponentEncoder::default().module(&module)?.encode()?;
    // The first section: the instance type, which the import section after it imports.
    let mut section = None;
    for payload in wasmparser::Parser::new(0).parse_all(&component) {
        match payload? {
            wasmparser::Payload::Version { .. } => {}
            wasmparser::Payload::ComponentTypeSection(types) if section.is_none() => {
                anyhow::ensure!(types.count() == 1, "expected one type for the hooks");
                let range = types.range();
                section = Some(component[range.start as usize..range.end as usize].to_vec());
            }
            wasmparser::Payload::ComponentImportSection(imports) => {
                let import = imports.into_iter().next().transpose()?;
                anyhow::ensure!(
                    matches!(import, Some(i) if i.name.name == INTERFACE
                        && i.ty == wasmparser::ComponentTypeRef::Instance(0)),
                    "expected the hooks to import first"
                );
                return section.ok_or_else(|| anyhow::anyhow!("no type for the hooks"));
            }
            _ => anyhow::bail!("expected the hooks' type, then their import"),
        }
    }
    anyhow::bail!("the hooks are not imported")
}

/// The component instances every prefix imports: the hooks and, if nested, the base.
pub(crate) const HOOKS_INSTANCE: u32 = 0;
pub(crate) const BASE_INSTANCE: u32 = 1;
/// The component function a site's event hook is lowered from.
pub(crate) const EVENT: u32 = 2;

// Component functions 0..5 of the prefix, aliased by name in this order.
const HOOKS: [&str; 5] = ["before", "after", "event", "next-capture", "capture-region"];

/// `(instance (export "base" (func (result u32))))`: the type of [`INSTANCE`].
fn base_type() -> InstanceType {
    let mut ty = InstanceType::new();
    ty.ty()
        .function()
        .params::<_, ComponentValType>([])
        .result(Some(ComponentValType::Primitive(PrimitiveValType::U32)));
    ty.export("base", ComponentTypeRef::Func(0));
    ty
}

fn module(c: &mut Component, data: &[u8]) {
    c.section(&RawSection {
        id: ComponentSectionId::CoreModule.into(),
        data,
    });
}

/// A component exporting `base() = parent.base() + offset`, or `offset` without a parent.
/// Each instantiation of a nested definition gets an instance of one of these.
fn wrapper(parent: bool, offset: u32) -> Component {
    let mut c = Component::new();
    let mut types = ComponentTypeSection::new();
    if parent {
        types.instance(&base_type());
    }
    types
        .function()
        .params::<_, ComponentValType>([])
        .result(Some(ComponentValType::Primitive(PrimitiveValType::U32)));
    c.section(&types);
    let func_ty = u32::from(parent);
    if parent {
        let mut imports = ComponentImportSection::new();
        imports.import("parent", ComponentTypeRef::Instance(0));
        c.section(&imports);
        c.section(ComponentAliasSection::new().alias(Alias::InstanceExport {
            instance: 0,
            kind: ComponentExportKind::Func,
            name: "base",
        }));
        c.section(CanonicalFunctionSection::new().lower(0, []));
    }
    let mut m = Imports::default();
    let base = parent.then(|| m.func("env", "base", &[], &[I32]));
    let ty = m.ty(&[], &[I32]);
    let mut body = Function::new([]);
    let mut code = body.instructions();
    site_id(&mut code, base, offset);
    code.end();
    let get = m.funcs;
    module(
        &mut c,
        &finish(m, &[ty], &[body], |module| {
            module.section(ExportSection::new().export("get", ExportKind::Func, get));
        }),
    );
    let mut instances = InstanceSection::new();
    if parent {
        instances.export_items([("base", ExportKind::Func, 0)]);
        instances.instantiate(0, [("env", ModuleArg::Instance(0))]);
    } else {
        instances.instantiate(0, Vec::<(&str, ModuleArg)>::new());
    }
    c.section(&instances);
    c.section(
        ComponentAliasSection::new().alias(Alias::CoreInstanceExport {
            instance: u32::from(parent),
            kind: ExportKind::Func,
            name: "get",
        }),
    );
    let core = u32::from(parent);
    c.section(CanonicalFunctionSection::new().lift(core, func_ty, []));
    let func = u32::from(parent);
    c.section(ComponentExportSection::new().export("base", ComponentExportKind::Func, func, None));
    c
}

/// The start of one component definition. Import the hooks and, if nested, the instance's
/// base. Define a [`wrapper`] for each child instantiation, at `bases`. If the definition
/// has sites (`own`: its trampoline slots), lower the scalar hooks and `thread.index`, and
/// build the core instance `hooks` that every adapter imports from.
pub(crate) fn prefix(nested: bool, own: Option<u32>, bases: &[u32]) -> Prefix {
    let mut c = Component::new();
    c.section(&RawSection {
        id: ComponentSectionId::Type.into(),
        data: hooks_type_section(),
    });
    if nested {
        let mut types = ComponentTypeSection::new();
        types.instance(&base_type());
        c.section(&types);
    }
    let mut imports = ComponentImportSection::new();
    imports.import(INTERFACE, ComponentTypeRef::Instance(0));
    if nested {
        imports.import(INSTANCE, ComponentTypeRef::Instance(1));
    }
    c.section(&imports);
    for base in bases {
        c.section(&NestedComponentSection(&wrapper(nested, *base)));
    }
    let n = u32::from(nested);
    let mut prefix = Prefix {
        bytes: Vec::new(),
        types: 1 + n,
        instances: 1 + n,
        funcs: 0,
        components: bases.len() as u32,
        core_funcs: 0,
        core_instances: 0,
        modules: 0,
        tables: 0,
        hooks: None,
        nested,
    };
    if let Some(slots) = own {
        let mut aliases = ComponentAliasSection::new();
        for name in HOOKS {
            aliases.alias(Alias::InstanceExport {
                instance: 0,
                kind: ComponentExportKind::Func,
                name,
            });
        }
        if nested {
            aliases.alias(Alias::InstanceExport {
                instance: 1,
                kind: ComponentExportKind::Func,
                name: "base",
            });
        }
        c.section(&aliases);
        // Core functions 0..4: before, after, next-capture, capture-region. Then base.
        let mut canon = CanonicalFunctionSection::new();
        for func in [0, 1, 3, 4] {
            canon.lower(func, []);
        }
        if nested {
            canon.lower(HOOKS.len() as u32, []);
        }
        // The host must enable component-model-threading for this.
        let thread_index = 4 + n;
        canon.thread_index();
        c.section(&canon);
        let mut core_funcs = thread_index + 1;
        module(&mut c, &support(nested));
        if slots > 0 {
            module(&mut c, &trampoline_table(slots));
        }
        let mut instances = InstanceSection::new();
        let mut env = vec![
            ("next-capture", ExportKind::Func, 2),
            ("capture-region", ExportKind::Func, 3),
        ];
        if nested {
            env.push(("base", ExportKind::Func, 4));
        }
        instances.export_items(env);
        instances.instantiate(0, [("hooks", ModuleArg::Instance(0))]);
        if slots > 0 {
            instances.instantiate(1, Vec::<(&str, ModuleArg)>::new());
        }
        c.section(&instances);
        let mut aliases = ComponentAliasSection::new();
        let mut items = vec![
            ("before", ExportKind::Func, 0),
            ("after", ExportKind::Func, 1),
            ("next-capture", ExportKind::Func, 2),
            ("capture-region", ExportKind::Func, 3),
        ];
        let support_exports: &[&str] = if nested {
            &["drain", "site-base"]
        } else {
            &["drain"]
        };
        for name in support_exports {
            aliases.alias(Alias::CoreInstanceExport {
                instance: 1,
                kind: ExportKind::Func,
                name,
            });
            items.push((name, ExportKind::Func, core_funcs));
            core_funcs += 1;
        }
        if slots > 0 {
            aliases.alias(Alias::CoreInstanceExport {
                instance: 2,
                kind: ExportKind::Table,
                name: "trampolines",
            });
            items.push(("trampolines", ExportKind::Table, 0));
        }
        c.section(&aliases);
        items.push(("thread-index", ExportKind::Func, thread_index));
        let mut hooks = InstanceSection::new();
        hooks.export_items(items);
        c.section(&hooks);
        let core_instances = 3 + u32::from(slots > 0);
        prefix.funcs = HOOKS.len() as u32 + n;
        prefix.core_funcs = core_funcs;
        prefix.core_instances = core_instances;
        prefix.modules = 1 + u32::from(slots > 0);
        prefix.tables = u32::from(slots > 0);
        prefix.hooks = Some(core_instances - 1);
    }
    prefix.bytes = c.finish();
    prefix
}
