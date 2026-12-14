//! Generate the forwarding adapters for the Rust `abi-shim` core module.
//! The adapters marshal core values and access guest memory. The shared
//! shim owns the clock, handle bindings and all replay decisions.

use crate::{CanonicalFunction as Op, CanonicalOption, Kind, Shim, Site, rewrite};
use anyhow::{Result, ensure};
use wasm_encoder::reencode::{Reencode, RoundtripReencoder};
use wasm_encoder::{
    BlockType, CodeSection, EntityType, ExportKind, ExportSection, Function, FunctionSection,
    ImportSection, InstructionSink, MemArg, MemoryType, Module, NameMap, NameSection, TypeSection,
    ValType::I32,
};

/// Instrument a compiled guest using a compiled `abi-shim` core module.
pub fn instrument(guest: &[u8], shim: &[u8]) -> Result<Vec<u8>> {
    instrument_with(guest, shim, |_, _| {})
}

/// As [`instrument`], with an optional stack-neutral probe before each
/// selected operation. The probe may access the original parameters.
pub fn instrument_with(
    guest: &[u8],
    shim: &[u8],
    mut before: impl FnMut(Site<'_>, &mut InstructionSink<'_>),
) -> Result<Vec<u8>> {
    rewrite(guest, Some(Shim::P3(shim)), |site| {
        let Some(name) = name(site) else {
            return Ok(None);
        };
        let mut module = Adapter::new(site)?;
        let mut body = Function::new([(3, I32)]);
        let mut code = body.instructions();
        before(site, &mut code);
        module.emit(site, &mut code);
        code.end();
        Ok(Some(module.finish(name, body)))
    })
}

fn name(site: Site<'_>) -> Option<&'static str> {
    Some(match (site.kind, site.op) {
        (Kind::Entry, _) => "entry",
        (Kind::Callback, _) => "callback",
        (_, Op::WaitableSetPoll { .. }) => "poll",
        (_, Op::WaitableSetWait { .. }) => "wait",
        (_, Op::WaitableSetNew) => "set_new",
        (_, Op::WaitableSetDrop) => "set_drop",
        (_, Op::WaitableJoin) => "joined",
        (_, Op::FutureRead { options, .. }) if options.contains(&CanonicalOption::Async) => {
            "future_read"
        }
        _ => return None,
    })
}

// Function and type zero are always env.original and its signature.
// Every shim function import adds one entry to each index space.
struct Adapter {
    types: TypeSection,
    imports: ImportSection,
}

impl Adapter {
    fn new(site: Site<'_>) -> Result<Self> {
        let mut types = TypeSection::new();
        let mut imports = ImportSection::new();
        let params = RoundtripReencoder.val_types(site.signature.params().to_vec())?;
        let results = RoundtripReencoder.val_types(site.signature.results().to_vec())?;
        if matches!(
            site.op,
            Op::WaitableSetPoll { .. } | Op::WaitableSetWait { .. }
        ) {
            ensure!(
                params == [I32, I32],
                "expected a memory32 event destination"
            );
            imports.import(
                "env",
                "memory",
                MemoryType {
                    minimum: 0,
                    maximum: None,
                    memory64: false,
                    shared: false,
                    page_size_log2: None,
                },
            );
        }
        types.ty().function(params, results);
        imports.import("env", "original", EntityType::Function(0));
        Ok(Self { types, imports })
    }

    fn hook(&mut self, name: &str, params: usize, result: bool) -> u32 {
        let index = self.types.len();
        self.types
            .ty()
            .function(vec![I32; params], result.then_some(I32));
        self.imports
            .import("shim", name, EntityType::Function(index));
        index
    }

    fn emit(&mut self, site: Site<'_>, code: &mut InstructionSink<'_>) {
        let function = site.core_func_index as i32;
        let n = site.signature.params().len() as u32;
        let forward = |code: &mut InstructionSink<'_>| {
            for i in 0..n {
                code.local_get(i);
            }
            code.call(0);
        };
        match site.op {
            Op::Lift { options, .. } => {
                let callback = site.kind == Kind::Callback;
                code.i32_const(function);
                if callback {
                    code.local_get(0)
                        .local_get(1)
                        .local_get(2)
                        .call(self.hook("callback", 4, false));
                } else {
                    code.call(self.hook("entry", 1, false));
                }
                forward(code);
                // Only a callback-based lift returns a scheduling instruction.
                if let Some(index) = options.iter().find_map(|o| match o {
                    CanonicalOption::Callback(i) => Some(*i),
                    _ => None,
                }) {
                    code.local_tee(n)
                        .i32_const(callback as i32)
                        .i32_const(function)
                        .i32_const(index as i32)
                        .local_get(n)
                        .call(self.hook("returned", 4, false));
                }
            }
            Op::WaitableSetWait { .. } | Op::WaitableSetPoll { .. } => {
                let wait = matches!(site.op, Op::WaitableSetWait { .. });
                // Keep the request (or set) below the forwarded call's
                // operands. Empty polls leave the destination untouched.
                code.local_get(0);
                if wait {
                    code.call(self.hook("wait", 1, true));
                } else {
                    code.local_get(0).call(self.hook("before_poll", 1, false));
                }
                forward(code);
                code.local_tee(n).if_(BlockType::Empty);
                for i in 0..2 {
                    code.local_get(1)
                        .i32_load(MemArg {
                            offset: u64::from(i * 4),
                            align: 2,
                            memory_index: 0,
                        })
                        .local_set(n + 1 + i);
                }
                code.end()
                    .local_get(n)
                    .local_get(n + 1)
                    .local_get(n + 2)
                    .call(self.hook(if wait { "deliver" } else { "poll" }, 4, false))
                    .local_get(n);
            }
            Op::WaitableSetNew => {
                forward(code);
                code.local_tee(n)
                    .call(self.hook("set_new", 1, false))
                    .local_get(n);
            }
            Op::WaitableSetDrop => {
                code.local_get(0).call(self.hook("set_drop", 1, false));
                forward(code);
            }
            Op::WaitableJoin => {
                forward(code);
                code.local_get(0)
                    .local_get(1)
                    .call(self.hook("joined", 2, false));
            }
            Op::FutureRead { .. } => {
                forward(code);
                code.local_tee(n).local_get(0).local_get(n).call(self.hook(
                    "future_read",
                    2,
                    false,
                ));
            }
            _ => unreachable!(),
        }
    }

    fn finish(self, name: &str, body: Function) -> Vec<u8> {
        let mut module = Module::new();
        let index = self.types.len();
        module.section(&self.types);
        module.section(&self.imports);
        module.section(FunctionSection::new().function(0));
        module.section(ExportSection::new().export("wrapped", ExportKind::Func, index));
        module.section(CodeSection::new().function(&body));
        let mut names = NameSection::new();
        names.module(&format!("{name}_adapter"));
        let mut functions = NameMap::new();
        functions.append(index, "check");
        names.functions(&functions);
        module.section(&names);
        module.finish()
    }
}
