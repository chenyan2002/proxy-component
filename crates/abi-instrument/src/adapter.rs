//! The core modules the rewriter generates: the adapter template, the thread trampoline
//! and the support module. They read no guest memory, hold no guest state and know no WIT
//! types.
use crate::Kind;
use crate::guest::Site;
use crate::table::Row;
use wasm_encoder::reencode::{Reencode, RoundtripReencoder};
use wasm_encoder::{
    CodeSection, ConstExpr, ElementSection, Elements, EntityType, ExportKind, ExportSection,
    Function, FunctionSection, GlobalSection, GlobalType, HeapType, ImportSection, InstructionSink,
    Module, RefType, TableSection, TableType, TypeSection,
};
use wasmparser::ValType;

/// Core imports of a generated module, numbered in import order.
#[derive(Default)]
pub(crate) struct Imports {
    types: TypeSection,
    imports: ImportSection,
    pub funcs: u32,
}

impl Imports {
    pub(crate) fn ty(&mut self, params: &[ValType], results: &[ValType]) -> u32 {
        let convert = |t: &[ValType]| RoundtripReencoder.val_types(t.to_vec()).unwrap();
        self.types.ty().function(convert(params), convert(results));
        self.types.len() - 1
    }
    pub(crate) fn func(
        &mut self,
        module: &str,
        name: &str,
        params: &[ValType],
        results: &[ValType],
    ) -> u32 {
        let ty = self.ty(params, results);
        self.imports.import(module, name, EntityType::Function(ty));
        self.funcs += 1;
        self.funcs - 1
    }
    pub(crate) fn table(&mut self, module: &str, name: &str) {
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

pub(crate) use ValType::{I32, I64};
const BEFORE_TY: [ValType; 5] = [I32; 5];
const AFTER_TY: [ValType; 6] = [I32, I32, I32, I32, I32, I64];

pub(crate) fn finish(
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

/// Push the site id: `id` at the root, the instance's base plus `id` in a nested component.
pub(crate) fn site_id(code: &mut InstructionSink<'_>, base: Option<u32>, id: u32) {
    code.i32_const(id as i32);
    if let Some(f) = base {
        code.call(f).i32_add();
    }
}

/// The one template: `before`, drain for a callback, the original, `after`, `event`, drain.
pub(crate) fn adapter(site: &Site, id: u32, row: Row, threads: bool, nested: bool) -> Vec<u8> {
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
    let base = nested.then(|| m.func("hooks", "site-base", &[], &[I32]));
    let ty = m.ty(params, results);

    let n = params.len() as u32;
    let (t, s) = (n, n + 1);
    let r = n + 2;
    let mut locals = vec![(2, wasm_encoder::ValType::I32)];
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
    site_id(&mut code, base, id);
    code.local_set(s);
    let head = |code: &mut InstructionSink<'_>| {
        code.local_get(s).local_get(t);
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
        code.local_get(s)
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
pub(crate) fn spawn(id: u32, slot: u32, nested: bool) -> Vec<u8> {
    let mut m = Imports::default();
    let original = m.func("env", "original", &[I32; 2], &[I32]);
    let before = m.func("hooks", "before", &BEFORE_TY, &[]);
    let after = m.func("hooks", "after", &AFTER_TY, &[]);
    let thread = m.func("hooks", "thread-index", &[], &[I32]);
    let base = nested.then(|| m.func("hooks", "site-base", &[], &[I32]));
    m.table("env", "table");
    m.table("hooks", "trampolines");
    let (guest, trampolines, starts) = (0, 1, 2);
    let wrapped_ty = m.ty(&[I32; 2], &[I32]);
    let start_ty = m.ty(&[I32], &[]);
    let (wrapped, trampoline) = (m.funcs, m.funcs + 1);

    let mut create = Function::new([(3, wasm_encoder::ValType::I32)]);
    let (fi, context, index, t, grow) = (0, 1, 2, 3, 4);
    let mut code = create.instructions();
    code.local_get(fi)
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
        .local_set(t);
    site_id(&mut code, base, id);
    code.local_get(t)
        .local_get(fi)
        .local_get(context)
        .i32_const(0)
        .local_get(index)
        .i64_extend_i32_u()
        .call(after)
        .local_get(index)
        .end();

    let mut run = Function::new([(2, wasm_encoder::ValType::I32)]);
    let (context, t, body) = (0, 1, 2);
    let mut code = run.instructions();
    site_id(&mut code, base, id + 1);
    code.local_set(body)
        .call(thread)
        .local_set(t)
        .local_get(body)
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
        .local_get(body)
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
/// In a nested component, also `site-base()`: the instance's `base()`, asked once.
pub(crate) fn support(nested: bool) -> Vec<u8> {
    let mut m = Imports::default();
    let next = m.func("hooks", "next-capture", &[], &[I32]);
    let region = m.func("hooks", "capture-region", &[], &[I64]);
    let base = nested.then(|| m.func("hooks", "base", &[], &[I32]));
    let ty = m.ty(&[], &[]);
    let base_ty = m.ty(&[], &[I32]);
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
    let mut functions = vec![ty];
    let mut bodies = vec![body];
    if let Some(base) = base {
        let mut cached = Function::new([]);
        cached
            .instructions()
            .global_get(0)
            .i32_const(-1)
            .i32_eq()
            .if_(wasm_encoder::BlockType::Empty)
            .call(base)
            .global_set(0)
            .end()
            .global_get(0)
            .end();
        functions.push(base_ty);
        bodies.push(cached);
    }
    finish(m, &functions, &bodies, |module| {
        module.section(TableSection::new().table(FUNCREFS));
        if nested {
            let mut globals = GlobalSection::new();
            globals.global(
                GlobalType {
                    val_type: wasm_encoder::ValType::I32,
                    mutable: true,
                    shared: false,
                },
                &ConstExpr::i32_const(-1),
            );
            module.section(&globals);
        }
        let mut exports = ExportSection::new();
        exports.export("drain", ExportKind::Func, index);
        if nested {
            exports.export("site-base", ExportKind::Func, index + 1);
        }
        module.section(&exports);
    })
}

pub(crate) fn trampoline_table(slots: u32) -> Vec<u8> {
    let mut module = Module::new();
    module.section(TableSection::new().table(TableType {
        minimum: slots.into(),
        ..FUNCREFS
    }));
    module.section(ExportSection::new().export("trampolines", ExportKind::Table, 0));
    module.finish()
}
