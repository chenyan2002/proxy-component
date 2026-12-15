//! Interpose on the Canonical ABI of a compiled WebAssembly component.
//!
//! [`instrument`] is the general mechanism: the caller supplies a core Wasm adapter per
//! selected site. [`hooks::instrument`] is the P3 record and replay layer built on it, where
//! every adapter only forwards to the imported `proxy:abi/hooks` interface.
//!
//! ```
//! use abi_instrument::{CanonicalFunction, instrument};
//!
//! # fn wrap(guest: &[u8], poll_adapter: &[u8]) -> anyhow::Result<Vec<u8>> {
//! instrument(guest, |site| Ok(match site.op {
//!     CanonicalFunction::WaitableSetPoll { .. } => Some(poll_adapter.to_vec()),
//!     _ => None,
//! }))
//! # }
//! ```

pub mod hooks;
mod plan;
pub use plan::{Declaration, declarations};

use std::collections::HashMap;
use std::convert::Infallible;

use anyhow::{Context, Result, ensure};
use wasm_encoder::reencode::{Error, Reencode, ReencodeComponent, component_utils};
use wasm_encoder::{
    Alias, CanonicalFunctionSection, Component, ComponentAliasSection, ComponentSectionId,
    ExportKind, InstanceSection, ModuleArg, RawSection,
};
pub use wasmparser::{CanonicalFunction, CanonicalOption, FuncType, ValType};
use wasmparser::{Parser, Payload, Validator, WasmFeatures};

/// Which call at a canonical declaration to intercept.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Kind {
    /// A core function defined by a canonical built-in or `canon lower`.
    Canonical,
    /// The core function entered by this `canon lift`.
    Entry,
    /// An async lift's callback.
    Callback,
    /// A lift's post-return cleanup.
    PostReturn,
}

/// All indices refer to the uninstrumented root component.
#[derive(Clone, Copy, Debug)]
pub struct Site<'a> {
    /// Byte offset of the canonical declaration in the input.
    pub offset: u64,
    pub kind: Kind,
    pub op: &'a CanonicalFunction,
    pub core_func_index: u32,
    pub signature: &'a FuncType,
    /// For a lift or a lowering, whether its WIT function type is `async`.
    pub async_type: bool,
}

impl Site<'_> {
    /// The memory selected by the canonical declaration, if any.
    pub fn memory(&self) -> Option<u32> {
        use CanonicalFunction::*;
        let options = match self.op {
            WaitableSetWait { memory } | WaitableSetPoll { memory } => return Some(*memory),
            Lift { options, .. }
            | Lower { options, .. }
            | TaskReturn { options, .. }
            | StreamRead { options, .. }
            | StreamWrite { options, .. }
            | FutureRead { options, .. }
            | FutureWrite { options, .. }
            | ErrorContextNew { options }
            | ErrorContextDebugMessage { options } => options,
            _ => return None,
        };
        options.iter().find_map(|opt| match opt {
            CanonicalOption::Memory(i) => Some(*i),
            _ => None,
        })
    }
}

/// Visit root canonical declarations in binary order. Return `None` to skip
/// a site or the bytes of a core Wasm module exporting `wrapped` with the
/// site's signature. The module can import `env.original`. A lift visits
/// entry first, then its function options in declaration order. Wrapping a
/// lift leaves other uses of its core functions alone. Wrapping a built-in
/// redirects all of its uses.
///
/// Nested components retain their own ABI. The result is validated with
/// all wasmparser features enabled. A no-op returns the exact input bytes.
pub fn instrument(
    guest: &[u8],
    mut select: impl FnMut(Site<'_>) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    rewrite(guest, None, |site| {
        Ok(select(site)?.map(|module| Selected {
            module,
            ..Selected::default()
        }))
    })
}

/// One adapter for one site.
#[derive(Default)]
pub(crate) struct Selected {
    pub module: Vec<u8>,
    /// Lower [`Prefix::event`] with the site's memory and pass it as `env.event`.
    pub event: bool,
    /// For `thread.new-indirect`: pass the guest's table as `env.table` and make the
    /// declaration itself read the prefix's table 0, which holds the trampolines.
    pub trampoline: bool,
}

/// Root definitions placed before the guest's. Every count shifts the guest's indices.
pub(crate) struct Prefix {
    /// A complete component. Only its sections are kept.
    pub bytes: Vec<u8>,
    pub types: u32,
    pub instances: u32,
    pub funcs: u32,
    pub core_funcs: u32,
    pub core_instances: u32,
    pub modules: u32,
    pub tables: u32,
    /// The core instance every adapter receives as `hooks`.
    pub hooks: u32,
    /// The component function that [`Selected::event`] lowers.
    pub event: u32,
}

pub(crate) fn rewrite(
    guest: &[u8],
    prefix: Option<Prefix>,
    mut select: impl FnMut(Site<'_>) -> Result<Option<Selected>>,
) -> Result<Vec<u8>> {
    ensure!(
        Parser::is_component(guest),
        "expected a compiled Wasm component"
    );

    // Plan with the validator's original index spaces. This also handles
    // references in name sections that precede the definitions they name.
    let mut wire = Wire::default();
    let mut out = Component::new();
    let head = match prefix {
        Some(p) => {
            wire.offsets = Offsets {
                types: p.types,
                instances: p.instances,
                funcs: p.funcs,
                core_instances: p.core_instances,
                tables: p.tables,
            };
            wire.modules = p.modules;
            wire.func_shifts.resize(p.core_funcs as usize, 0);
            wire.hooks_instance = Some(p.hooks);
            wire.event = Some(p.event);
            p.bytes
        }
        None => Vec::new(),
    };
    let mut modules = HashMap::new();
    visit_sites(guest, |site, next_func, next_instance| {
        let Some(selected) = select(site).with_context(|| format!("selecting {site:?}"))? else {
            return Ok(());
        };
        ensure!(
            Parser::is_core_wasm(&selected.module),
            "expected a core Wasm adapter for {site:?}"
        );
        let memory = site.memory();
        ensure!(
            !selected.event || (wire.event.is_some() && memory.is_some()),
            "no memory to lower the event hook with for {site:?}"
        );
        let module = *modules.entry(selected.module).or_insert_with_key(|data| {
            out.section(&RawSection {
                id: ComponentSectionId::CoreModule.into(),
                data,
            });
            wire.modules += 1;
            wire.modules - 1
        });

        // A built-in is emitted before its wrapper. A lift uses the wrapper
        // only at this site and leaves the original definition in place.
        let original = wire.function_index(site.core_func_index)?;
        let mut at = wire.function_index(next_func)? + u32::from(site.kind == Kind::Canonical);
        let event = selected.event.then(|| {
            at += 1;
            (at - 1, memory.unwrap())
        });
        let table = match site.op {
            CanonicalFunction::ThreadNewIndirect { table_index, .. } if selected.trampoline => {
                Some(wire.table_index(*table_index)?)
            }
            _ => None,
        };
        let wrapper = Wrapper {
            module,
            table,
            event,
            original,
            alias: at,
            instance: wire.instance_index(next_instance),
        };
        wire.wrappers.insert((site.offset, site.kind), wrapper);
        // Each inserted core function shifts the guest's later ones.
        for _ in 0..=u32::from(event.is_some()) {
            wire.func_shifts.push(next_func);
        }
        wire.instance_shifts.push(next_instance);
        Ok(())
    })?;
    let result = if wire.wrappers.is_empty() {
        guest.to_vec()
    } else {
        wire.parse_component(&mut out, Parser::new(0), guest)?;
        let bytes = out.finish();
        if head.is_empty() {
            bytes
        } else {
            let mut head = head;
            head.extend_from_slice(&bytes[Component::HEADER.len()..]);
            head
        }
    };
    let types = Validator::new_with_features(WasmFeatures::all())
        .validate_all(&result)
        .context("invalid instrumented component")?;
    // A built-in can be unused. In that case validation alone cannot
    // detect a replacement with the wrong signature.
    let signature = |index| types[types.as_ref().core_function_at(index)].unwrap_func();
    for ((offset, kind), w) in &wire.wrappers {
        ensure!(
            signature(w.original) == signature(w.alias),
            "wrong adapter signature for {kind:?} at offset {offset:#x}"
        );
    }
    Ok(result)
}

// The validator counts core definitions, including aliases. A lift creates
// a component function, so only non-lifts advance the core function index.
pub(crate) fn visit_sites(
    guest: &[u8],
    mut visit: impl FnMut(Site<'_>, u32, u32) -> Result<()>,
) -> Result<()> {
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    let mut parser = Parser::new(0);
    parser.set_features(WasmFeatures::all());
    for payload in parser.parse_all(guest) {
        let payload = payload?;
        // Core function bodies are copied verbatim and validated on output.
        let Payload::ComponentCanonicalSection(ops) = &payload else {
            validator.payload(&payload)?;
            continue;
        };
        let mut next = validator
            .types(0)
            .context("missing component")?
            .function_count();
        validator.payload(&payload)?;
        if validator.types(1).is_some() {
            continue;
        }
        let types = validator.types(0).unwrap();
        for op in ops.clone().into_iter_with_offsets() {
            let (offset, op) = op?;
            let async_type = match &op {
                CanonicalFunction::Lift { type_index, .. } => {
                    types[types.component_any_type_at(*type_index).unwrap_func()].async_
                }
                CanonicalFunction::Lower { func_index, .. } => {
                    types[types.component_function_at(*func_index)].async_
                }
                _ => false,
            };
            let mut add = |kind, index| {
                let site = Site {
                    offset,
                    kind,
                    op: &op,
                    core_func_index: index,
                    signature: types[types.core_function_at(index)].unwrap_func(),
                    async_type,
                };
                visit(site, next, types.core_instance_count())
            };
            if let CanonicalFunction::Lift {
                core_func_index,
                options,
                ..
            } = &op
            {
                add(Kind::Entry, *core_func_index)?;
                for option in options {
                    match option {
                        CanonicalOption::Callback(i) => add(Kind::Callback, *i)?,
                        CanonicalOption::PostReturn(i) => add(Kind::PostReturn, *i)?,
                        _ => {}
                    }
                }
            } else {
                add(Kind::Canonical, next)?;
                next += 1;
            }
        }
    }
    Ok(())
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
    core_instances: u32,
    tables: u32,
}

#[derive(Default)]
struct Wire {
    depth: u32,
    modules: u32,
    offsets: Offsets,
    hooks_instance: Option<u32>,
    event: Option<u32>,
    // Each wrapper adds one or two core functions and two core instances.
    // Store the first affected input index, in order, for each insertion.
    func_shifts: Vec<u32>,
    instance_shifts: Vec<u32>,
    wrappers: HashMap<(u64, Kind), Wrapper>,
}

impl Wire {
    fn install(&self, out: &mut Component, offset: u64, kind: Kind) -> Option<u32> {
        let w = self.wrappers.get(&(offset, kind))?;
        let mut env = vec![("original", ExportKind::Func, w.original)];
        if let Some((func, memory)) = w.event {
            let mut lower = CanonicalFunctionSection::new();
            lower.lower(
                self.event.unwrap(),
                [wasm_encoder::CanonicalOption::Memory(memory)],
            );
            out.section(&lower);
            env.push(("event", ExportKind::Func, func));
        }
        if let Some(table) = w.table {
            env.push(("table", ExportKind::Table, table));
        }
        let mut instances = InstanceSection::new();
        instances.export_items(env);
        let mut args = vec![("env", ModuleArg::Instance(w.instance))];
        if let Some(hooks) = self.hooks_instance {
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
                .wrappers
                .get(&(offset, Kind::Canonical))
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
}

impl Reencode for Wire {
    type Error = Infallible;

    fn table_index(&mut self, i: u32) -> Result<u32, Error> {
        Ok(if self.depth == 0 {
            i + self.offsets.tables
        } else {
            i
        })
    }

    fn function_index(&mut self, i: u32) -> Result<u32, Error> {
        Ok(if self.depth == 0 {
            i + self.func_shifts.partition_point(|&start| start <= i) as u32
        } else {
            i
        })
    }
}

impl ReencodeComponent for Wire {
    fn push_depth(&mut self) {
        self.depth += 1;
    }
    fn pop_depth(&mut self) {
        self.depth -= 1;
    }

    fn component_type_index(&mut self, i: u32) -> u32 {
        self.outer_component_type_index(0, i)
    }
    fn outer_component_type_index(&mut self, count: u32, i: u32) -> u32 {
        if self.depth == count {
            i + self.offsets.types
        } else {
            i
        }
    }
    fn component_instance_index(&mut self, i: u32) -> u32 {
        if self.depth == 0 {
            i + self.offsets.instances
        } else {
            i
        }
    }
    fn component_func_index(&mut self, i: u32) -> u32 {
        if self.depth == 0 {
            i + self.offsets.funcs
        } else {
            i
        }
    }

    fn module_index(&mut self, i: u32) -> u32 {
        self.outer_module_index(0, i)
    }
    fn outer_module_index(&mut self, count: u32, i: u32) -> u32 {
        if self.depth == count {
            i + self.modules
        } else {
            i
        }
    }

    fn instance_index(&mut self, i: u32) -> u32 {
        if self.depth == 0 {
            i + self.offsets.core_instances
                + 2 * self.instance_shifts.partition_point(|&start| start <= i) as u32
        } else {
            i
        }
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

    fn parse_component_payload(
        &mut self,
        out: &mut Component,
        payload: Payload<'_>,
        bytes: &[u8],
    ) -> Result<(), Error> {
        if self.depth == 0
            && let Payload::ComponentCanonicalSection(ops) = payload
        {
            for op in ops.into_iter_with_offsets() {
                let (offset, op) = op?;
                self.canonical(out, offset, op)?;
            }
            return Ok(());
        }
        component_utils::parse_component_payload(self, out, payload, bytes)
    }
}
