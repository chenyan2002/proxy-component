//! The thin P3 layer. Every selected site gets the same stateless adapter, which calls the
//! imported [`proxy:abi/hooks`](WIT) around the original operation. Adapters read no memory,
//! hold no state and know no WIT types. Only `thread.new-indirect` needs its own module, a
//! trampoline that runs inside the new thread.
//!
//! The rewritten guest imports [`INTERFACE`] first. Its core modules are kept byte for byte.

use crate::{CanonicalFunction as Op, CanonicalOption, Kind, Prefix, Selected, Site, ValType};
use anyhow::{Result, bail, ensure};
use std::collections::HashMap;
use wasm_encoder::reencode::{Reencode, RoundtripReencoder};
use wasm_encoder::{
    Alias, CanonicalFunctionSection, CodeSection, Component, ComponentAliasSection,
    ComponentExportKind, ComponentImportSection, ComponentSectionId, ComponentTypeRef,
    ComponentTypeSection, ComponentValType, ConstExpr, ElementSection, Elements, EntityType,
    ExportKind, ExportSection, Function, FunctionSection, HeapType, ImportSection, InstanceSection,
    InstanceType, InstructionSink, Module, ModuleArg, PrimitiveValType, RawSection, RefType,
    TableSection, TableType, TypeSection,
};

/// The WIT of the hook interface.
pub const WIT: &str = include_str!("../wit/hooks.wit");
/// The import name of the hook interface in a rewritten guest.
pub const INTERFACE: &str = "proxy:abi/hooks";

/// A site whose hooks the rewritten guest calls, by its index in [`Instrumented::sites`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookSite {
    /// Byte offset of the canonical declaration in the input.
    pub offset: u64,
    pub kind: Kind,
    /// The built-in, e.g. `waitable-set.wait`. `lift` and `callback` for a lift's entry and
    /// callback. `thread-start` for the body of a thread made by the preceding
    /// `thread.new-indirect` site: `before` at its start, `after` at its exit.
    pub op: &'static str,
    /// For a lift or a lowering, the WIT functions it implements.
    pub functions: Vec<String>,
}

pub struct Instrumented {
    pub component: Vec<u8>,
    pub sites: Vec<HookSite>,
}

/// Which hooks one site calls, in this order: `before`, the original, `after`, `event`. A
/// callback drains right after `before`, since its event arrives in its parameters. Every
/// other site drains last.
#[derive(Clone, Copy, Debug)]
struct Row {
    before: bool,
    after: bool,
    event: bool,
    drain: bool,
    /// Pass the first three core parameters. Lifts and lowerings carry typed values instead,
    /// which the proxy sees through WIT.
    params: bool,
}

const NONE: Row = Row {
    before: false,
    after: false,
    event: false,
    drain: false,
    params: true,
};
const BEFORE: Row = Row {
    before: true,
    ..NONE
};
const AROUND: Row = Row {
    after: true,
    ..BEFORE
};

#[derive(Clone, Copy, Debug)]
enum Hook {
    Plain { site: u32, row: Row },
    // Ids `site` (creation) and `site + 1` (the thread's body). Trampoline slot `slot`.
    Spawn { site: u32, slot: u32 },
}

fn is_async(options: &[CanonicalOption]) -> bool {
    options.contains(&CanonicalOption::Async)
}

/// The hooks of a site, or `None` if it isn't observed. Not hooked: deterministic guest
/// operations that replay never answers (sets, joins, `resume-later`, `thread.index`,
/// backpressure, context, resources, error contexts, `task.cancel`), synchronous calls
/// and exports, which the WIT proxies see, and post-return, which may not call imports.
fn row(site: &Site<'_>) -> Result<Option<Row>> {
    Ok(Some(match (site.kind, site.op) {
        (Kind::PostReturn, _) => return Ok(None),
        (Kind::Entry, Op::Lift { options, .. }) if is_async(options) || site.async_type => Row {
            params: false,
            ..AROUND
        },
        (Kind::Entry, _) => return Ok(None),
        (Kind::Callback, _) => Row {
            drain: true,
            ..AROUND
        },
        (_, Op::Lower { options, .. }) if is_async(options) => Row {
            after: true,
            drain: true,
            params: false,
            ..NONE
        },
        // A synchronous call of an async function can suspend the caller.
        (_, Op::Lower { .. }) if site.async_type => Row {
            params: false,
            ..AROUND
        },
        (_, Op::WaitableSetWait { .. } | Op::WaitableSetPoll { .. }) => Row {
            event: true,
            drain: true,
            ..BEFORE
        },
        (
            _,
            Op::ThreadYield
            | Op::ThreadSuspend
            | Op::ThreadSuspendThenResume
            | Op::ThreadYieldThenResume
            | Op::ThreadSuspendThenPromote
            | Op::ThreadYieldThenPromote,
        ) => AROUND,
        (
            _,
            Op::StreamRead { .. }
            | Op::StreamWrite { .. }
            | Op::FutureRead { .. }
            | Op::FutureWrite { .. }
            | Op::StreamCancelRead { .. }
            | Op::StreamCancelWrite { .. }
            | Op::FutureCancelRead { .. }
            | Op::FutureCancelWrite { .. }
            | Op::SubtaskCancel { .. },
        ) => Row {
            drain: true,
            ..AROUND
        },
        (_, Op::StreamNew { .. } | Op::FutureNew { .. }) => Row {
            after: true,
            ..NONE
        },
        (
            _,
            Op::StreamDropReadable { .. }
            | Op::StreamDropWritable { .. }
            | Op::FutureDropReadable { .. }
            | Op::FutureDropWritable { .. }
            | Op::SubtaskDrop,
        ) => BEFORE,
        (_, Op::ThreadSpawnRef { .. } | Op::ThreadSpawnIndirect { .. }) => {
            bail!("shared-everything threads are unsupported")
        }
        _ => return Ok(None),
    }))
}

fn name(site: &Site<'_>) -> &'static str {
    match (site.kind, site.op) {
        (Kind::Entry, _) => "lift",
        (Kind::Callback, _) => "callback",
        (Kind::PostReturn, _) => "post-return",
        (_, Op::Lower { .. }) => "lower",
        (_, Op::WaitableSetWait { .. }) => "waitable-set.wait",
        (_, Op::WaitableSetPoll { .. }) => "waitable-set.poll",
        (_, Op::ThreadYield) => "thread.yield",
        (_, Op::ThreadSuspend) => "thread.suspend",
        (_, Op::ThreadSuspendThenResume) => "thread.suspend-then-resume",
        (_, Op::ThreadYieldThenResume) => "thread.yield-then-resume",
        (_, Op::ThreadSuspendThenPromote) => "thread.suspend-then-promote",
        (_, Op::ThreadYieldThenPromote) => "thread.yield-then-promote",
        (_, Op::ThreadNewIndirect { .. }) => "thread.new-indirect",
        (_, Op::StreamRead { .. }) => "stream.read",
        (_, Op::StreamWrite { .. }) => "stream.write",
        (_, Op::FutureRead { .. }) => "future.read",
        (_, Op::FutureWrite { .. }) => "future.write",
        (_, Op::StreamCancelRead { .. }) => "stream.cancel-read",
        (_, Op::StreamCancelWrite { .. }) => "stream.cancel-write",
        (_, Op::FutureCancelRead { .. }) => "future.cancel-read",
        (_, Op::FutureCancelWrite { .. }) => "future.cancel-write",
        (_, Op::SubtaskCancel { .. }) => "subtask.cancel",
        (_, Op::StreamNew { .. }) => "stream.new",
        (_, Op::FutureNew { .. }) => "future.new",
        (_, Op::StreamDropReadable { .. }) => "stream.drop-readable",
        (_, Op::StreamDropWritable { .. }) => "stream.drop-writable",
        (_, Op::FutureDropReadable { .. }) => "future.drop-readable",
        (_, Op::FutureDropWritable { .. }) => "future.drop-writable",
        (_, Op::SubtaskDrop) => "subtask.drop",
        _ => "other",
    }
}

// The 🧵 built-ins. Only a guest that declares one may call `thread.index`.
fn uses_threads(op: &Op) -> bool {
    matches!(
        op,
        Op::ThreadIndex
            | Op::ThreadNewIndirect { .. }
            | Op::ThreadResumeLater
            | Op::ThreadSuspend
            | Op::ThreadSuspendThenResume
            | Op::ThreadYieldThenResume
            | Op::ThreadSuspendThenPromote
            | Op::ThreadYieldThenPromote
    )
}

/// Wire every observed site of a compiled component to `proxy:abi/hooks`.
pub fn instrument(guest: &[u8]) -> Result<Instrumented> {
    let names: HashMap<_, _> = crate::declarations(guest)?
        .into_iter()
        .map(|d| ((d.offset, d.kind), d.functions))
        .collect();
    let mut sites = Vec::new();
    let mut hooks = HashMap::new();
    let mut threads = false;
    let mut slots = 0;
    crate::visit_sites(guest, |site, _, _| {
        threads |= uses_threads(site.op);
        let functions = names
            .get(&(site.offset, site.kind))
            .cloned()
            .unwrap_or_default();
        let mut add = |op| {
            sites.push(HookSite {
                offset: site.offset,
                kind: site.kind,
                op,
                functions: functions.clone(),
            });
            sites.len() as u32 - 1
        };
        let hook = if let Op::ThreadNewIndirect { .. } = site.op {
            ensure!(
                site.signature.params() == [ValType::I32; 2],
                "expected a 32-bit table and context for thread.new-indirect"
            );
            let site = add(name(&site));
            add("thread-start");
            slots += 1;
            Hook::Spawn {
                site,
                slot: slots - 1,
            }
        } else if let Some(row) = row(&site)? {
            ensure!(
                !row.params || site.signature.params().iter().all(|t| *t == ValType::I32),
                "expected 32-bit operands for {} at {:#x}",
                name(&site),
                site.offset
            );
            Hook::Plain {
                site: add(name(&site)),
                row,
            }
        } else {
            return Ok(());
        };
        hooks.insert((site.offset, site.kind), hook);
        Ok(())
    })?;
    let prefix = prefix(threads, slots);
    let component = crate::rewrite(guest, Some(prefix), |site| {
        Ok(hooks
            .get(&(site.offset, site.kind))
            .map(|hook| match *hook {
                Hook::Plain { site: id, row } => Selected {
                    module: adapter(&site, id, row, threads),
                    event: row.event,
                    trampoline: false,
                },
                Hook::Spawn { site: id, slot } => Selected {
                    module: spawn(id, slot),
                    event: false,
                    trampoline: true,
                },
            }))
    })?;
    Ok(Instrumented { component, sites })
}

/// Core imports of a generated module, numbered in import order.
#[derive(Default)]
struct Imports {
    types: TypeSection,
    imports: ImportSection,
    funcs: u32,
}

impl Imports {
    fn ty(&mut self, params: &[ValType], results: &[ValType]) -> u32 {
        let convert = |t: &[ValType]| RoundtripReencoder.val_types(t.to_vec()).unwrap();
        self.types.ty().function(convert(params), convert(results));
        self.types.len() - 1
    }
    fn func(&mut self, module: &str, name: &str, params: &[ValType], results: &[ValType]) -> u32 {
        let ty = self.ty(params, results);
        self.imports.import(module, name, EntityType::Function(ty));
        self.funcs += 1;
        self.funcs - 1
    }
    fn table(&mut self, module: &str, name: &str) {
        self.imports.import(module, name, FUNCREFS);
    }
}

const FUNCREFS: TableType = TableType {
    element_type: RefType::FUNCREF,
    minimum: 0,
    maximum: None,
    table64: false,
    shared: false,
};

use ValType::{I32, I64};
const BEFORE_TY: [ValType; 5] = [I32; 5];
const AFTER_TY: [ValType; 6] = [I32, I32, I32, I32, I32, I64];

fn finish(
    imports: Imports,
    functions: &[u32],
    bodies: &[Function],
    extra: impl FnOnce(&mut Module),
) -> Vec<u8> {
    let mut module = Module::new();
    module.section(&imports.types).section(&imports.imports);
    let mut section = FunctionSection::new();
    for ty in functions {
        section.function(*ty);
    }
    module.section(&section);
    extra(&mut module);
    let mut code = CodeSection::new();
    for body in bodies {
        code.function(body);
    }
    module.section(&code);
    module.finish()
}

fn export_wrapped(module: &mut Module, index: u32) {
    module.section(ExportSection::new().export("wrapped", ExportKind::Func, index));
}

/// The one template: `before`, drain for a callback, the original, `after`, `event`, drain.
fn adapter(site: &Site<'_>, id: u32, row: Row, threads: bool) -> Vec<u8> {
    let params = site.signature.params();
    let results = site.signature.results();
    let mut m = Imports::default();
    let original = m.func("env", "original", params, results);
    let thread = threads.then(|| m.func("hooks", "thread-index", &[], &[I32]));
    let before = row
        .before
        .then(|| m.func("hooks", "before", &BEFORE_TY, &[]));
    let after = row.after.then(|| m.func("hooks", "after", &AFTER_TY, &[]));
    let event = row.event.then(|| m.func("env", "event", &[I32; 6], &[]));
    let drain = row.drain.then(|| m.func("hooks", "drain", &[], &[]));
    let ty = m.ty(params, results);

    let n = params.len() as u32;
    let t = n;
    let r = n + 1;
    let mut locals = vec![(1, wasm_encoder::ValType::I32)];
    locals.extend(
        RoundtripReencoder
            .val_types(results.to_vec())
            .unwrap()
            .into_iter()
            .map(|t| (1, t)),
    );
    let mut body = Function::new(locals);
    let mut code = body.instructions();
    match thread {
        Some(f) => code.call(f),
        None => code.i32_const(0),
    };
    code.local_set(t);
    let head = |code: &mut InstructionSink<'_>| {
        code.i32_const(id as i32).local_get(t);
        for i in 0..3 {
            if row.params && i < n {
                code.local_get(i);
            } else {
                code.i32_const(0);
            }
        }
    };
    if let Some(f) = before {
        head(&mut code);
        code.call(f);
    }
    let callback = site.kind == Kind::Callback;
    if let (Some(f), true) = (drain, callback) {
        code.call(f);
    }
    for i in 0..n {
        code.local_get(i);
    }
    code.call(original);
    for i in (0..results.len() as u32).rev() {
        code.local_set(r + i);
    }
    if let Some(f) = after {
        head(&mut code);
        match results {
            [I32] => code.local_get(r).i64_extend_i32_u(),
            [I64] => code.local_get(r),
            _ => code.i64_const(0),
        };
        code.call(f);
    }
    if let Some(f) = event {
        // The payload is the two words at the destination: a list of one tuple.
        code.i32_const(id as i32)
            .local_get(t)
            .local_get(0)
            .local_get(r)
            .local_get(1)
            .i32_const(1)
            .call(f);
    }
    if let (Some(f), false) = (drain, callback) {
        code.call(f);
    }
    for i in 0..results.len() as u32 {
        code.local_get(r + i);
    }
    code.end();
    let wrapped = m.funcs;
    finish(m, &[ty], &[body], |module| export_wrapped(module, wrapped))
}

/// `thread.new-indirect` creates the thread on a trampoline in slot `slot` of the shared
/// trampoline table. The start function is read from the guest's table at creation, as the
/// spec does, and kept in a private table at the new thread's index: the guest may overwrite
/// its own slot before the thread runs. A wrong start type traps at the thread's start
/// instead of at creation.
fn spawn(id: u32, slot: u32) -> Vec<u8> {
    let mut m = Imports::default();
    let original = m.func("env", "original", &[I32; 2], &[I32]);
    let before = m.func("hooks", "before", &BEFORE_TY, &[]);
    let after = m.func("hooks", "after", &AFTER_TY, &[]);
    let thread = m.func("hooks", "thread-index", &[], &[I32]);
    m.table("env", "table");
    m.table("hooks", "trampolines");
    let (guest, trampolines, starts) = (0, 1, 2);
    let wrapped_ty = m.ty(&[I32; 2], &[I32]);
    let start_ty = m.ty(&[I32], &[]);
    let (wrapped, trampoline) = (m.funcs, m.funcs + 1);

    let mut create = Function::new([(3, wasm_encoder::ValType::I32)]);
    let (fi, context, index, t, grow) = (0, 1, 2, 3, 4);
    create
        .instructions()
        .local_get(fi)
        .table_get(guest)
        .ref_is_null()
        .if_(wasm_encoder::BlockType::Empty)
        .unreachable()
        .end()
        .i32_const(slot as i32)
        .local_get(context)
        .call(original)
        .local_tee(index)
        .i32_const(-1)
        .i32_eq()
        .if_(wasm_encoder::BlockType::Empty)
        .i32_const(-1)
        .return_()
        .end()
        // Grow the private table to cover the new index.
        .local_get(index)
        .i32_const(1)
        .i32_add()
        .table_size(starts)
        .i32_sub()
        .local_tee(grow)
        .i32_const(0)
        .i32_gt_s()
        .if_(wasm_encoder::BlockType::Empty)
        .ref_null(HeapType::FUNC)
        .local_get(grow)
        .table_grow(starts)
        .i32_const(-1)
        .i32_eq()
        .if_(wasm_encoder::BlockType::Empty)
        .unreachable()
        .end()
        .end()
        .local_get(index)
        .local_get(fi)
        .table_get(guest)
        .table_set(starts)
        .call(thread)
        .local_set(t)
        .i32_const(id as i32)
        .local_get(t)
        .local_get(fi)
        .local_get(context)
        .i32_const(0)
        .local_get(index)
        .i64_extend_i32_u()
        .call(after)
        .local_get(index)
        .end();

    let mut run = Function::new([(1, wasm_encoder::ValType::I32)]);
    let (context, t) = (0, 1);
    let body = id as i32 + 1;
    run.instructions()
        .call(thread)
        .local_set(t)
        .i32_const(body)
        .local_get(t)
        .local_get(context)
        .i32_const(0)
        .i32_const(0)
        .call(before)
        .local_get(context)
        .local_get(t)
        .call_indirect(starts, start_ty)
        .local_get(t)
        .ref_null(HeapType::FUNC)
        .table_set(starts)
        .i32_const(body)
        .local_get(t)
        .local_get(context)
        .i32_const(0)
        .i32_const(0)
        .i64_const(0)
        .call(after)
        .end();

    finish(m, &[wrapped_ty, start_ty], &[create, run], |module| {
        module.section(TableSection::new().table(FUNCREFS));
        export_wrapped(module, wrapped);
        module.section(ElementSection::new().active(
            Some(trampolines),
            &ConstExpr::i32_const(slot as i32),
            Elements::Functions((&[trampoline][..]).into()),
        ));
    })
}

/// `drain()`: while `next-capture()` names an observer, call it on `capture-region()`.
/// `observers` is empty until typed observers are generated, so a capture request traps.
fn drain() -> Vec<u8> {
    let mut m = Imports::default();
    let next = m.func("hooks", "next-capture", &[], &[I32]);
    let region = m.func("hooks", "capture-region", &[], &[I64]);
    let ty = m.ty(&[], &[]);
    let observer = m.ty(&[I32; 2], &[]);
    let mut body = Function::new([
        (1, wasm_encoder::ValType::I32),
        (1, wasm_encoder::ValType::I64),
    ]);
    let (k, r) = (0, 1);
    body.instructions()
        .block(wasm_encoder::BlockType::Empty)
        .loop_(wasm_encoder::BlockType::Empty)
        .call(next)
        .local_tee(k)
        .i32_eqz()
        .br_if(1)
        .call(region)
        .local_tee(r)
        .i32_wrap_i64()
        .local_get(r)
        .i64_const(32)
        .i64_shr_u()
        .i32_wrap_i64()
        .local_get(k)
        .i32_const(1)
        .i32_sub()
        .call_indirect(0, observer)
        .br(0)
        .end()
        .end()
        .end();
    let index = m.funcs;
    finish(m, &[ty], &[body], |module| {
        module.section(TableSection::new().table(FUNCREFS));
        module.section(ExportSection::new().export("drain", ExportKind::Func, index));
    })
}

fn trampoline_table(slots: u32) -> Vec<u8> {
    let mut module = Module::new();
    module.section(TableSection::new().table(TableType {
        minimum: slots.into(),
        ..FUNCREFS
    }));
    module.section(ExportSection::new().export("trampolines", ExportKind::Table, 0));
    module.finish()
}

fn hook_type() -> InstanceType {
    use ComponentValType::{Primitive, Type};
    let u32 = Primitive(PrimitiveValType::U32);
    let u64 = Primitive(PrimitiveValType::U64);
    let mut ty = InstanceType::new();
    ty.ty().defined_type().tuple([u32, u32]);
    ty.ty().defined_type().list(Type(0));
    let head = [("site", u32), ("thread", u32)];
    let abc = [("a", u32), ("b", u32), ("c", u32)];
    ty.ty()
        .function()
        .params([head[0], head[1], abc[0], abc[1], abc[2]])
        .result(None);
    ty.ty()
        .function()
        .params([head[0], head[1], abc[0], abc[1], abc[2], ("result", u64)])
        .result(None);
    ty.ty()
        .function()
        .params([
            head[0],
            head[1],
            ("set", u32),
            ("code", u32),
            ("payload", Type(1)),
        ])
        .result(None);
    ty.ty()
        .function()
        .params::<_, ComponentValType>([])
        .result(Some(u32));
    ty.ty()
        .function()
        .params::<_, ComponentValType>([])
        .result(Some(u64));
    for (i, name) in HOOKS.iter().enumerate() {
        ty.export(*name, ComponentTypeRef::Func(2 + i as u32));
    }
    ty
}

// Component functions 0..5 of the prefix, in this order.
const HOOKS: [&str; 5] = ["before", "after", "event", "next-capture", "capture-region"];

/// Import the hooks, lower the scalar ones, and build the core instance `hooks` that every
/// adapter imports from.
fn prefix(threads: bool, slots: u32) -> Prefix {
    let mut c = Component::new();
    let mut types = ComponentTypeSection::new();
    types.instance(&hook_type());
    c.section(&types);
    let mut imports = ComponentImportSection::new();
    imports.import(INTERFACE, ComponentTypeRef::Instance(0));
    c.section(&imports);
    let mut aliases = ComponentAliasSection::new();
    for name in HOOKS {
        aliases.alias(Alias::InstanceExport {
            instance: 0,
            kind: ComponentExportKind::Func,
            name,
        });
    }
    c.section(&aliases);
    // Core functions 0..4: before, after, next-capture, capture-region.
    let mut canon = CanonicalFunctionSection::new();
    for func in [0, 1, 3, 4] {
        canon.lower(func, []);
    }
    if threads {
        canon.thread_index();
    }
    c.section(&canon);
    let mut core_funcs = 4 + u32::from(threads);
    let mut modules = 1;
    let module = |c: &mut Component, data: &[u8]| {
        c.section(&RawSection {
            id: ComponentSectionId::CoreModule.into(),
            data,
        });
    };
    module(&mut c, &drain());
    if slots > 0 {
        module(&mut c, &trampoline_table(slots));
        modules += 1;
    }
    let mut instances = InstanceSection::new();
    instances.export_items([
        ("next-capture", ExportKind::Func, 2),
        ("capture-region", ExportKind::Func, 3),
    ]);
    instances.instantiate(0, [("hooks", ModuleArg::Instance(0))]);
    if slots > 0 {
        instances.instantiate(1, Vec::<(&str, ModuleArg)>::new());
    }
    c.section(&instances);
    let mut aliases = ComponentAliasSection::new();
    aliases.alias(Alias::CoreInstanceExport {
        instance: 1,
        kind: ExportKind::Func,
        name: "drain",
    });
    let drain = core_funcs;
    core_funcs += 1;
    if slots > 0 {
        aliases.alias(Alias::CoreInstanceExport {
            instance: 2,
            kind: ExportKind::Table,
            name: "trampolines",
        });
    }
    c.section(&aliases);
    let mut items = vec![
        ("before", ExportKind::Func, 0),
        ("after", ExportKind::Func, 1),
        ("next-capture", ExportKind::Func, 2),
        ("capture-region", ExportKind::Func, 3),
        ("drain", ExportKind::Func, drain),
    ];
    if threads {
        items.push(("thread-index", ExportKind::Func, 4));
    }
    if slots > 0 {
        items.push(("trampolines", ExportKind::Table, 0));
    }
    let mut hooks = InstanceSection::new();
    hooks.export_items(items);
    c.section(&hooks);
    let core_instances = 3 + u32::from(slots > 0);
    Prefix {
        bytes: c.finish(),
        types: 1,
        instances: 1,
        funcs: HOOKS.len() as u32,
        core_funcs,
        core_instances,
        modules,
        tables: u32::from(slots > 0),
        hooks: core_instances - 1,
        event: 2,
    }
}
