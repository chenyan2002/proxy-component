//! Interpose on the Canonical ABI of a compiled WebAssembly component.
//!
//! The caller supplies policy as core Wasm adapters. Each selected site gets
//! its own adapter instance. Identical adapter binaries share a module.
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

pub mod p3;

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
/// site's signature. The module can import `env.original` and, when selected
/// by the ABI, `env.memory`. A lift visits entry first, then its function
/// options in declaration order. Wrapping a lift leaves other uses of its
/// core functions alone. Wrapping a built-in redirects all of its uses.
///
/// Nested components retain their own ABI. The result is validated with
/// all wasmparser features enabled. A no-op returns the exact input bytes.
pub fn instrument(
    guest: &[u8],
    select: impl FnMut(Site<'_>) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    rewrite(guest, None, select)
}

/// Like [`instrument`], with one private core instance shared by all adapters.
///
/// Supply a self-contained core module. Each selected adapter can import
/// any of its exports under the module name `shim`. The shim is instantiated
/// once per root component instance, before the guest's own core instances.
/// If no site is selected the shim is omitted entirely.
pub fn instrument_with_shim(
    guest: &[u8],
    shim: &[u8],
    select: impl FnMut(Site<'_>) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    rewrite(guest, Some(Shim::Standalone(shim)), select)
}

enum Shim<'a> {
    Standalone(&'a [u8]),
    P3(&'a [u8]),
}

fn rewrite(
    guest: &[u8],
    shim: Option<Shim<'_>>,
    mut select: impl FnMut(Site<'_>) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<u8>> {
    ensure!(
        Parser::is_component(guest),
        "expected a compiled Wasm component"
    );

    // Plan with the validator's original index spaces. This also handles
    // references in name sections that precede the definitions they name.
    let mut wire = Wire::default();
    let mut out = Component::new();
    if let Some(shim) = shim {
        let mut instances = InstanceSection::new();
        let (data, args) = match shim {
            Shim::Standalone(data) => (data, vec![]),
            Shim::P3(data) => {
                // Give the shim its own unwrapped join in the guest's
                // handle table. Private joins never reenter the adapters.
                out.section(CanonicalFunctionSection::new().waitable_join());
                wire.func_shifts.push(0);
                instances.export_items([("waitable-join", ExportKind::Func, 0)]);
                (data, vec![("canon", ModuleArg::Instance(0))])
            }
        };
        ensure!(Parser::is_core_wasm(data), "expected a core Wasm shim");
        out.section(&RawSection {
            id: ComponentSectionId::CoreModule.into(),
            data,
        });
        wire.shim = Some(instances.len());
        out.section(instances.instantiate(0, args));
        wire.modules = 1;
    }
    let mut modules = HashMap::new();
    visit_sites(guest, |site, next_func, next_instance| {
        let Some(bytes) = select(site).with_context(|| format!("selecting {site:?}"))? else {
            return Ok(());
        };
        ensure!(
            Parser::is_core_wasm(&bytes),
            "expected a core Wasm adapter for {site:?}"
        );
        let module = *modules.entry(bytes).or_insert_with_key(|data| {
            out.section(&RawSection {
                id: ComponentSectionId::CoreModule.into(),
                data,
            });
            wire.modules += 1;
            wire.modules - 1
        });

        // A built-in is emitted before its wrapper. A lift uses the wrapper
        // only at this site and leaves the original definition in place.
        let wrapper = Wrapper {
            module,
            memory: site.memory(),
            original: wire.function_index(site.core_func_index)?,
            alias: wire.function_index(next_func)? + u32::from(site.kind == Kind::Canonical),
            instance: wire.instance_index(next_instance),
        };
        wire.hooks.insert((site.offset, site.kind), wrapper);
        wire.func_shifts.push(next_func);
        wire.instance_shifts.push(next_instance);
        Ok(())
    })?;
    let result = if wire.hooks.is_empty() {
        guest.to_vec()
    } else {
        wire.parse_component(&mut out, Parser::new(0), guest)?;
        out.finish()
    };
    let types = Validator::new_with_features(WasmFeatures::all())
        .validate_all(&result)
        .context("invalid instrumented component")?;
    // A built-in can be unused. In that case validation alone cannot
    // detect a replacement with the wrong signature.
    let signature = |index| types[types.as_ref().core_function_at(index)].unwrap_func();
    for ((offset, kind), w) in &wire.hooks {
        ensure!(
            signature(w.original) == signature(w.alias),
            "wrong adapter signature for {kind:?} at offset {offset:#x}"
        );
    }
    Ok(result)
}

// The validator counts core definitions, including aliases. A lift creates
// a component function, so only non-lifts advance the core function index.
fn visit_sites(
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
            let mut add = |kind, index| {
                let site = Site {
                    offset,
                    kind,
                    op: &op,
                    core_func_index: index,
                    signature: types[types.core_function_at(index)].unwrap_func(),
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
    memory: Option<u32>,
    original: u32,
    instance: u32,
    alias: u32,
}

#[derive(Default)]
struct Wire {
    depth: u32,
    modules: u32,
    shim: Option<u32>,
    // Each wrapper adds one function alias and two core instances.
    // Store the first affected input index, in order, for each insertion.
    func_shifts: Vec<u32>,
    instance_shifts: Vec<u32>,
    hooks: HashMap<(u64, Kind), Wrapper>,
}

impl Wire {
    fn install(&self, out: &mut Component, offset: u64, kind: Kind) -> Option<u32> {
        let w = self.hooks.get(&(offset, kind))?;
        let mut instances = InstanceSection::new();
        let mut env = vec![("original", ExportKind::Func, w.original)];
        if let Some(memory) = w.memory {
            env.push(("memory", ExportKind::Memory, memory));
        }
        instances.export_items(env);
        let mut args = vec![("env", ModuleArg::Instance(w.instance))];
        if let Some(shim) = self.shim {
            args.push(("shim", ModuleArg::Instance(shim)));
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
            section.lift(entry, type_index, mapped);
            out.section(&section);
        } else {
            self.parse_component_canonical(&mut section, op)?;
            out.section(&section);
            self.install(out, offset, Kind::Canonical);
        }
        Ok(())
    }
}

impl Reencode for Wire {
    type Error = Infallible;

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
            i + self.shim.map_or(0, |index| index + 1)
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
