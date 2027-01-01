//! The rewriter. It re-encodes the guest with each definition's prefix at its start, each
//! hooked core function replaced by an adapter instance, and each child instantiation given
//! the hooks and its wrapper. Core modules are copied byte for byte. Only indices change.
use crate::Kind;
use crate::prefix::{BASE_INSTANCE, EVENT, HOOKS_INSTANCE};
use crate::{INSTANCE, INTERFACE};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::convert::Infallible;
use wasm_encoder::reencode::{Error, Reencode, ReencodeComponent, component_utils};
use wasm_encoder::{
    Alias, CanonicalFunctionSection, Component, ComponentAliasSection, ComponentExportKind,
    ComponentInstanceSection, ComponentSectionId, ExportKind, InstanceSection, ModuleArg,
    NestedComponentSection, RawSection,
};
use wasmparser::{CanonicalFunction, Parser, Payload, Validator, WasmFeatures};

/// What to add to one component definition.
#[derive(Default)]
pub(crate) struct Level {
    pub prefix: Option<Prefix>,
    /// Instantiations of definitions that take hooks, in binary order.
    pub children: Vec<Child>,
    /// In binary order.
    pub adapters: Vec<Adapter>,
}

/// An instantiation that gets two more arguments: the level's hooks, and an instance of a
/// wrapper component that the prefix defines for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Child {
    /// Byte offset of the `instantiate` in the input.
    pub offset: u64,
    /// Its component instance index in the input.
    pub index: u32,
    /// The wrapper component, as an index into the level's output components.
    pub wrapper: u32,
}

/// Definitions placed at the start of a level. Every count shifts the level's own indices.
pub(crate) struct Prefix {
    /// A component holding just the prefix sections.
    pub bytes: Vec<u8>,
    pub types: u32,
    pub instances: u32,
    pub funcs: u32,
    pub components: u32,
    pub core_funcs: u32,
    pub core_instances: u32,
    pub modules: u32,
    pub tables: u32,
    /// The core instance every adapter receives as `hooks`, if the level has sites.
    pub hooks: Option<u32>,
    /// Whether the level imports its base, to pass on to its children's wrappers.
    pub nested: bool,
}

/// A core module that replaces one core function. It exports `wrapped` and imports
/// `env.original`, plus whatever `event` and `table` add. Indices are the input's.
pub(crate) struct Adapter {
    pub offset: u64,
    pub kind: Kind,
    pub module: Vec<u8>,
    /// The function it wraps, and the core function and instance counts before the
    /// canonical declaration.
    pub original: u32,
    pub next_func: u32,
    pub next_instance: u32,
    /// Lower the event hook with this memory and pass it as `env.event`.
    pub event: Option<u32>,
    /// For `thread.new-indirect`: pass the guest's table as `env.table` and make the
    /// declaration itself read the prefix's table 0, which holds the trampolines.
    pub table: Option<u32>,
}

/// Rewrite the guest with one [`Level`] per definition, by definition id. The result is
/// validated with all wasmparser features enabled.
pub(crate) fn rewrite(guest: &[u8], levels: Vec<Level>) -> Result<Vec<u8>> {
    let mut wire = Wire {
        levels: levels.into_iter().map(State::new).collect(),
        scopes: vec![Some(0)],
        next_def: 1,
    };
    let mut out = Component::new();
    wire.head(0, &mut out);
    wire.parse_component(&mut out, Parser::new(0), guest)?;
    let out = out.finish();
    Validator::new_with_features(WasmFeatures::all())
        .validate_all(&out)
        .context("invalid instrumented component")?;
    Ok(out)
}

struct Wrapper {
    module: u32,
    table: Option<u32>,
    // The per-site lowering of the event hook and its memory.
    event: Option<(u32, u32)>,
    original: u32,
    instance: u32,
    alias: u32,
}

#[derive(Default)]
struct Offsets {
    types: u32,
    instances: u32,
    funcs: u32,
    components: u32,
    core_instances: u32,
    tables: u32,
}

/// The rewriting state of one component definition. Indices are its own.
#[derive(Default)]
struct State {
    modules: u32,
    adapters: Vec<Vec<u8>>,
    offsets: Offsets,
    prefix: Vec<u8>,
    hooks: Option<u32>,
    nested: bool,
    children: Vec<Child>,
    // Each wrapper adds one or two core functions and two core instances,
    // and each child one component instance. Store the first affected input
    // index, in order, for each insertion.
    func_shifts: Vec<u32>,
    instance_shifts: Vec<u32>,
    child_shifts: Vec<u32>,
    wrappers: HashMap<(u64, Kind), Wrapper>,
}

impl State {
    fn new(level: Level) -> Self {
        let mut state = State::default();
        if let Some(p) = level.prefix {
            state.offsets = Offsets {
                types: p.types,
                instances: p.instances,
                funcs: p.funcs,
                components: p.components,
                core_instances: p.core_instances,
                tables: p.tables,
            };
            state.modules = p.modules;
            state.func_shifts.resize(p.core_funcs as usize, 0);
            state.hooks = p.hooks;
            state.nested = p.nested;
            state.prefix = p.bytes;
        }
        state.child_shifts = level.children.iter().map(|c| c.index).collect();
        state.children = level.children;
        // All wrappers are known before encoding starts, so references in name sections
        // that precede the definitions they name are mapped too.
        for adapter in level.adapters {
            let module = state.modules;
            state.modules += 1;
            // A built-in is emitted before its wrapper. A lift uses the wrapper
            // only at this site and leaves the original definition in place.
            let original = state.func(adapter.original);
            let mut at = state.func(adapter.next_func) + u32::from(adapter.kind == Kind::Canonical);
            let event = adapter.event.map(|memory| {
                at += 1;
                (at - 1, memory)
            });
            let wrapper = Wrapper {
                module,
                table: adapter.table.map(|t| t + state.offsets.tables),
                event,
                original,
                alias: at,
                instance: state.core_instance(adapter.next_instance),
            };
            state
                .wrappers
                .insert((adapter.offset, adapter.kind), wrapper);
            // Each inserted core function shifts the guest's later ones.
            for _ in 0..=u32::from(event.is_some()) {
                state.func_shifts.push(adapter.next_func);
            }
            state.instance_shifts.push(adapter.next_instance);
            state.adapters.push(adapter.module);
        }
        state
    }

    fn func(&self, i: u32) -> u32 {
        i + self.func_shifts.partition_point(|&start| start <= i) as u32
    }
    fn core_instance(&self, i: u32) -> u32 {
        i + self.offsets.core_instances
            + 2 * self.instance_shifts.partition_point(|&start| start <= i) as u32
    }
    fn component_instance(&self, i: u32) -> u32 {
        i + self.offsets.instances + self.child_shifts.partition_point(|&start| start <= i) as u32
    }
}

struct Wire {
    levels: Vec<State>,
    // The definition of each enclosing scope, None for a type or module scope.
    scopes: Vec<Option<usize>>,
    next_def: usize,
}

impl Wire {
    /// The level whose indices a reference `count` scopes out resolves in. Type and module
    /// scopes have their own local indices.
    fn outer(&self, count: u32) -> Option<&State> {
        let scope = self.scopes.len().checked_sub(1 + count as usize)?;
        self.scopes[scope].and_then(|def| self.levels.get(def))
    }

    fn level(&self) -> Option<&State> {
        self.outer(0)
    }

    fn current_def(&self) -> Option<usize> {
        self.scopes.last().copied().flatten()
    }

    /// The prefix and the adapter modules, at the start of a definition.
    fn head(&mut self, def: usize, out: &mut Component) {
        let Some(level) = self.levels.get_mut(def) else {
            return;
        };
        // Re-emit the prefix sections that follow its header.
        let prefix = std::mem::take(&mut level.prefix);
        let mut rest = prefix.get(Component::HEADER.len()..).unwrap_or_default();
        while let [id, tail @ ..] = rest {
            let mut reader = wasmparser::BinaryReader::new(tail, 0);
            let len = reader.read_var_u32().unwrap() as usize;
            let start = reader.original_position() as usize;
            out.section(&RawSection {
                id: *id,
                data: &tail[start..start + len],
            });
            rest = &tail[start + len..];
        }
        for data in &level.adapters {
            out.section(&RawSection {
                id: ComponentSectionId::CoreModule.into(),
                data,
            });
        }
    }

    fn install(&self, out: &mut Component, offset: u64, kind: Kind) -> Option<u32> {
        let level = self.level()?;
        let w = level.wrappers.get(&(offset, kind))?;
        let mut env = vec![("original", ExportKind::Func, w.original)];
        if let Some((func, memory)) = w.event {
            let mut lower = CanonicalFunctionSection::new();
            lower.lower(EVENT, [wasm_encoder::CanonicalOption::Memory(memory)]);
            out.section(&lower);
            env.push(("event", ExportKind::Func, func));
        }
        if let Some(table) = w.table {
            env.push(("table", ExportKind::Table, table));
        }
        let mut instances = InstanceSection::new();
        instances.export_items(env);
        let mut args = vec![("env", ModuleArg::Instance(w.instance))];
        if let Some(hooks) = level.hooks {
            args.push(("hooks", ModuleArg::Instance(hooks)));
        }
        instances.instantiate(w.module, args);
        out.section(&instances);
        out.section(
            ComponentAliasSection::new().alias(Alias::CoreInstanceExport {
                instance: w.instance + 1,
                kind: ExportKind::Func,
                name: "wrapped",
            }),
        );
        Some(w.alias)
    }

    fn canonical(
        &mut self,
        out: &mut Component,
        offset: u64,
        op: CanonicalFunction,
    ) -> Result<(), Error> {
        let mut section = CanonicalFunctionSection::new();
        if let CanonicalFunction::Lift {
            core_func_index,
            type_index,
            options,
        } = op
        {
            let entry = self
                .install(out, offset, Kind::Entry)
                .unwrap_or(self.function_index(core_func_index)?);
            let mut mapped = Vec::new();
            for opt in options {
                use wasm_encoder::CanonicalOption as Opt;
                mapped.push(match self.canonical_option(opt)? {
                    Opt::Callback(i) => {
                        Opt::Callback(self.install(out, offset, Kind::Callback).unwrap_or(i))
                    }
                    Opt::PostReturn(i) => {
                        Opt::PostReturn(self.install(out, offset, Kind::PostReturn).unwrap_or(i))
                    }
                    other => other,
                });
            }
            section.lift(entry, self.component_type_index(type_index), mapped);
            out.section(&section);
        } else {
            let trampoline = self
                .level()
                .and_then(|l| l.wrappers.get(&(offset, Kind::Canonical)))
                .is_some_and(|w| w.table.is_some());
            match op {
                // The prefix's table 0 holds the trampolines. The adapter
                // still reads the guest's own table through env.table.
                CanonicalFunction::ThreadNewIndirect { func_ty_index, .. } if trampoline => {
                    section.thread_new_indirect(self.type_index(func_ty_index)?, 0);
                }
                op => self.parse_component_canonical(&mut section, op)?,
            }
            out.section(&section);
            self.install(out, offset, Kind::Canonical);
        }
        Ok(())
    }

    /// Instantiate each child's wrapper just before it, then pass the child the hooks and
    /// the wrapper. Other instances are re-encoded as usual, one per section.
    fn instances(
        &mut self,
        out: &mut Component,
        section: wasmparser::ComponentInstanceSectionReader<'_>,
    ) -> Result<(), Error> {
        for item in section.into_iter_with_offsets() {
            let (offset, instance) = item?;
            let level = self.level().unwrap();
            let child = level.children.iter().find(|c| c.offset == offset).copied();
            let mut instances = ComponentInstanceSection::new();
            match (child, instance) {
                (
                    Some(child),
                    wasmparser::ComponentInstance::Instantiate {
                        component_index,
                        args,
                    },
                ) => {
                    let base = level.nested.then_some(BASE_INSTANCE);
                    let wrapper = level.component_instance(child.index) - 1;
                    let mut first = ComponentInstanceSection::new();
                    first.instantiate(
                        child.wrapper,
                        base.map(|b| ("parent", ComponentExportKind::Instance, b)),
                    );
                    out.section(&first);
                    let mut mapped: Vec<_> = args
                        .iter()
                        .map(|arg| {
                            (
                                arg.name,
                                arg.kind.into(),
                                self.component_external_index(arg.kind, arg.index),
                            )
                        })
                        .collect();
                    mapped.push((INTERFACE, ComponentExportKind::Instance, HOOKS_INSTANCE));
                    mapped.push((INSTANCE, ComponentExportKind::Instance, wrapper));
                    instances.instantiate(self.component_index(component_index), mapped);
                }
                (_, instance) => self.parse_component_instance(&mut instances, instance)?,
            }
            out.section(&instances);
        }
        Ok(())
    }
}

impl Reencode for Wire {
    type Error = Infallible;

    fn table_index(&mut self, i: u32) -> Result<u32, Error> {
        Ok(self.level().map_or(i, |l| i + l.offsets.tables))
    }

    fn function_index(&mut self, i: u32) -> Result<u32, Error> {
        Ok(self.level().map_or(i, |l| l.func(i)))
    }
}

impl ReencodeComponent for Wire {
    fn push_depth(&mut self) {
        self.scopes.push(None);
    }
    fn pop_depth(&mut self) {
        self.scopes.pop();
    }

    fn component_type_index(&mut self, i: u32) -> u32 {
        self.outer_component_type_index(0, i)
    }
    fn outer_component_type_index(&mut self, count: u32, i: u32) -> u32 {
        self.outer(count).map_or(i, |l| i + l.offsets.types)
    }
    fn component_instance_index(&mut self, i: u32) -> u32 {
        self.level().map_or(i, |l| l.component_instance(i))
    }
    fn component_func_index(&mut self, i: u32) -> u32 {
        self.level().map_or(i, |l| i + l.offsets.funcs)
    }
    fn component_index(&mut self, i: u32) -> u32 {
        self.outer_component_index(0, i)
    }
    fn outer_component_index(&mut self, count: u32, i: u32) -> u32 {
        self.outer(count).map_or(i, |l| i + l.offsets.components)
    }

    fn module_index(&mut self, i: u32) -> u32 {
        self.outer_module_index(0, i)
    }
    fn outer_module_index(&mut self, count: u32, i: u32) -> u32 {
        self.outer(count).map_or(i, |l| i + l.modules)
    }

    fn instance_index(&mut self, i: u32) -> u32 {
        self.level().map_or(i, |l| l.core_instance(i))
    }

    fn parse_component_submodule(
        &mut self,
        out: &mut Component,
        _: Parser,
        bytes: &[u8],
    ) -> Result<(), Error> {
        out.section(&RawSection {
            id: ComponentSectionId::CoreModule.into(),
            data: bytes,
        });
        Ok(())
    }

    fn parse_component_subcomponent(
        &mut self,
        out: &mut Component,
        parser: Parser,
        data: &[u8],
        whole: &[u8],
    ) -> Result<(), Error> {
        let def = self.next_def;
        self.next_def += 1;
        self.scopes.push(Some(def));
        let mut component = Component::new();
        self.head(def, &mut component);
        component_utils::parse_component(self, &mut component, parser, data, whole)?;
        out.section(&NestedComponentSection(&component));
        self.scopes.pop();
        Ok(())
    }

    fn parse_component_payload(
        &mut self,
        out: &mut Component,
        payload: Payload<'_>,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let Some(def) = self.current_def() else {
            return component_utils::parse_component_payload(self, out, payload, bytes);
        };
        match payload {
            Payload::ComponentCanonicalSection(ops) => {
                for op in ops.into_iter_with_offsets() {
                    let (offset, op) = op?;
                    self.canonical(out, offset, op)?;
                }
                Ok(())
            }
            Payload::ComponentInstanceSection(section)
                if self.levels.get(def).is_some_and(|l| !l.children.is_empty()) =>
            {
                self.instances(out, section)
            }
            payload => component_utils::parse_component_payload(self, out, payload, bytes),
        }
    }
}
