use anyhow::Context;
use clap::Parser;
use std::path::PathBuf;
use wasmtime::component::types::{ComponentExtern, ComponentFunc, ComponentItem as CItem};
use wasmtime::component::wasm_wave::{untyped::UntypedFuncCall, wasm::WasmFunc};
use wasmtime::component::{Component, HasSelf, Linker, ResourceTable, Val};
use wasmtime::*;
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView, p2::add_to_linker_sync};

#[derive(Parser)]
pub struct RunArgs {
    /// The path to the wasm component file.
    wasm_file: PathBuf,
    /// Invoke an exported function to record execution
    #[arg(short, long)]
    invoke: Option<String>,
    /// Replay a trace file
    #[arg(short, long)]
    trace: Option<PathBuf>,
}

/// `proxy:util/debug`, which a record's or replay's runtime reports through, with
/// `--use-host-recorder`.
mod debug_bindings {
    wasmtime::component::bindgen!({
        path: "assets/util.wit",
        world: "proxy:util/host-debug",
        // `wasi:cli/exit` doesn't return: replay traps the guest from here.
        imports: { "proxy:util/debug.exit": trappable },
    });
}

pub struct State {
    wasi_ctx: WasiCtx,
    resource_table: ResourceTable,
    exit_called: bool,
    /// The epoch of `now`.
    start: std::time::Instant,
}
impl debug_bindings::proxy::util::debug::Host for State {
    fn print(&mut self, x: String) {
        println!("{x}");
    }
    fn eprint(&mut self, x: String) {
        eprintln!("{x}");
    }
    fn get_random(&mut self) -> Vec<u8> {
        use std::hash::{BuildHasher, RandomState};
        (0..128)
            .flat_map(|i: u64| RandomState::new().hash_one(i).to_le_bytes())
            .collect()
    }
    fn now(&mut self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }
    fn exit(&mut self, code: i32) -> wasmtime::Result<()> {
        // `wasi:cli/exit` doesn't return: trap, which `run` treats as the exit.
        self.exit_called = true;
        Err(wasmtime::Error::msg(format!(
            "the guest exited with {code}"
        )))
    }
}

const MAX_FUEL: u64 = u64::MAX;

pub fn run(args: RunArgs) -> anyhow::Result<()> {
    // Patch ctrlc until https://github.com/console-rs/dialoguer/issues/77 is fixed
    let _ = ctrlc::try_set_handler(move || {
        let term = dialog::console::Term::stdout();
        let _ = term.show_cursor();
    });
    let mut config = Config::new();
    config
        .consume_fuel(true)
        .wasm_custom_page_sizes(true)
        // `start` of replay, fuzz and dialog is async (`proxy:recorder/start`), and P3 guests may lift
        // stackful exports: the same features as the Makefile's `WASMTIME_FLAGS`.
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_more_async_builtins(true)
        // Instrumented guests read thread.index to name the task of each hook.
        .wasm_component_model_threading(true)
        //.debug_info(true)
        .wasm_backtrace_details(WasmBacktraceDetails::Enable);
    let engine = Engine::new(&config)?;

    let mut linker = Linker::<State>::new(&engine);
    add_to_linker_sync(&mut linker)?;
    let mut wasi = WasiCtxBuilder::new();
    wasi.inherit_stdio().inherit_args();
    // The recorder reads a replay's trace from stdin.
    if let Some(path) = &args.trace {
        let replay = std::fs::read_to_string(path)?;
        wasi.stdin(wasmtime_wasi::p2::pipe::MemoryInputPipe::new(replay));
    }
    let wasi = wasi.build();
    let state = State {
        wasi_ctx: wasi,
        resource_table: ResourceTable::new(),
        exit_called: false,
        start: std::time::Instant::now(),
    };
    dialog_bindings::proxy::util::dialog::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |state| state,
    )?;
    debug_bindings::proxy::util::debug::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |state| state,
    )?;

    let mut store = Store::new(&engine, state);
    store.set_fuel(MAX_FUEL)?;
    let component = Component::from_file(&engine, args.wasm_file)?;
    if let Some(invoke) = &args.invoke {
        let untyped_call = UntypedFuncCall::parse(invoke)?;
        let exports = collect_export_funcs(&engine, &component);
        //println!("Exported funcs: {exports:?}");
        let (names, func_type) = exports
            .into_iter()
            .find(|(names, _)| names.last().is_some_and(|name| name == untyped_call.name()))
            .with_context(|| format!("no exported function named `{}`", untyped_call.name()))?;
        let export = names
            .iter()
            .fold(None, |instance, name| {
                component.get_export_index(instance.as_ref(), name)
            })
            .unwrap();
        let instance = linker.instantiate(&mut store, &component)?;

        let param_types = WasmFunc::params(&func_type).collect::<Vec<_>>();
        let params = untyped_call.to_wasm_params(&param_types)?;
        let func = instance.get_func(&mut store, export).unwrap();
        let mut results = vec![Val::Bool(false); func_type.results().len()];
        // `start` is async (`proxy:recorder/start`). The WASI host functions are sync and run their
        // own Tokio runtime, so this executor must not be Tokio's. A replayed
        // `wasi:cli/exit` traps the guest on purpose.
        futures::executor::block_on(func.call_async(&mut store, &params, &mut results)).or_else(
            |e| {
                if store.data().exit_called {
                    Ok(())
                } else {
                    Err(e)
                }
            },
        )?;
    }
    let fuel = MAX_FUEL - store.get_fuel()?;
    println!("Executed {fuel} Wasm instructions.");
    Ok(())
}

fn collect_exports(
    engine: &Engine,
    item: CItem,
    basename: Vec<String>,
) -> Vec<(Vec<String>, CItem)> {
    let exports: Box<dyn Iterator<Item = (&str, ComponentExtern<'_>)> + '_> = match &item {
        CItem::Component(c) => Box::new(c.exports(engine)),
        CItem::ComponentInstance(c) => Box::new(c.exports(engine)),
        _ => return vec![(basename, item)],
    };
    exports
        .flat_map(|(name, export)| {
            let mut names = basename.clone();
            names.push(name.to_string());
            collect_exports(engine, export.ty, names)
        })
        .collect()
}
fn collect_export_funcs(
    engine: &Engine,
    component: &Component,
) -> Vec<(Vec<String>, ComponentFunc)> {
    collect_exports(
        engine,
        CItem::Component(component.component_type()),
        Vec::new(),
    )
    .into_iter()
    .filter_map(|(names, item)| {
        let CItem::ComponentFunc(func) = item else {
            return None;
        };
        Some((names, func))
    })
    .collect()
}

impl WasiView for State {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi_ctx,
            table: &mut self.resource_table,
        }
    }
}

mod dialog_bindings {
    wasmtime::component::bindgen!({
        path: "assets/util.wit",
        world: "host-dialog",
    });
}

/// Forwards `dialog` host functions of the form `fn(&mut self, dep: u32) -> String`.
macro_rules! forward_dialog_reads {
    ($($name:ident),* $(,)?) => {
        $(
            fn $name(&mut self, dep: u32) -> String {
                dialog::$name(dep)
            }
        )*
    };
}
impl dialog_bindings::proxy::util::dialog::Host for crate::run::State {
    fn print(&mut self, dep: u32, message: String) {
        dialog::print(dep, &message);
    }
    forward_dialog_reads!(
        read_string,
        read_u8,
        read_u16,
        read_u32,
        read_u64,
        read_s8,
        read_s16,
        read_s32,
        read_s64,
        read_f32,
        read_f64,
        read_bool,
        read_char,
    );
    fn read_select(&mut self, dep: u32, prompt: String, items: Vec<String>) -> u32 {
        dialog::read_select(dep, prompt, items)
    }
    fn read_multi_select(&mut self, dep: u32, prompt: String, items: Vec<String>) -> Vec<u32> {
        dialog::read_multi_select(dep, prompt, items)
    }
    fn read_num(&mut self, dep: u32, prompt: String) -> u32 {
        dialog::read_num(dep, prompt)
    }
    fn read_raw_string(&mut self, dep: u32, prompt: String) -> String {
        dialog::read_raw_string(dep, prompt)
    }
}
