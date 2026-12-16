use anyhow::Context;
use clap::Parser;
use std::path::PathBuf;
use trace::{Line, Recorder, Replayer};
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

mod bindings {
    wasmtime::component::bindgen!({
        path: ["assets/util.wit", "assets/recorder.wit"],
        world: "proxy:recorder/host",
        // `wasi:cli/exit` doesn't return: replay traps the guest from here.
        imports: { "proxy:recorder/replay.import-ret": trappable },
    });
}

pub struct State {
    wasi_ctx: WasiCtx,
    resource_table: ResourceTable,
    recorder: Recorder,
    /// The recorded trace, or the replayed one.
    trace: Vec<Line>,
    replayer: Replayer,
    exit_called: bool,
    /// The epoch of `now`.
    start: std::time::Instant,
}
impl bindings::proxy::recorder::record::Host for State {
    fn record_args(&mut self, method: Option<String>, args: Vec<String>, is_export: bool) {
        let line = self.recorder.args(method, args, is_export);
        println!("call: {line}");
        self.trace.push(line);
    }
    fn record_ret(
        &mut self,
        method: Option<String>,
        ret: Option<String>,
        is_export: bool,
        time: Option<u64>,
    ) {
        let _ = method;
        let line = self.recorder.ret(ret, is_export, time);
        println!("ret: {line}");
        self.trace.push(line);
    }
    fn now(&mut self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }
    fn record_drop(&mut self, handle: String, is_export: bool) {
        let line = self.recorder.drop(handle, is_export);
        println!("call: {line}");
        self.trace.push(line);
    }
}
use bindings::proxy::recorder::replay::{ExportCall, ExportEvent};
impl bindings::proxy::recorder::replay::Host for State {
    fn replay_export(&mut self) -> Option<ExportEvent> {
        self.replayer.replay_export().map(|event| match event {
            trace::ExportEvent::Call { method, args } => {
                ExportEvent::Call(ExportCall { method, args })
            }
            trace::ExportEvent::Drop { handle } => ExportEvent::Drop(handle),
        })
    }
    fn export_ret(&mut self, method: String) -> Option<String> {
        self.replayer.export_ret(&method)
    }
    fn import_args(&mut self, method: String) -> Vec<String> {
        self.replayer.import_args(&method)
    }
    fn import_ret(&mut self) -> wasmtime::Result<Option<String>> {
        match self.replayer.import_ret() {
            trace::ImportRet::Ret(ret) => Ok(ret),
            // `wasi:cli/exit` doesn't return: trap, which `run` treats as the exit.
            trace::ImportRet::Exit(code) => {
                self.exit_called = true;
                Err(wasmtime::Error::msg(format!("the guest exited with {code}")))
            }
        }
    }
    fn import_drop(&mut self) -> String {
        self.replayer.import_drop()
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
        // Instrumented guests read thread.index to name the task of each hook.
        .wasm_component_model_threading(true)
        //.debug_info(true)
        .wasm_backtrace_details(WasmBacktraceDetails::Enable);
    let engine = Engine::new(&config)?;

    let mut linker = Linker::<State>::new(&engine);
    add_to_linker_sync(&mut linker)?;
    let wasi = WasiCtxBuilder::new().inherit_stdio().inherit_args().build();
    let mut state = State {
        wasi_ctx: wasi,
        resource_table: ResourceTable::new(),
        recorder: Recorder::new(),
        trace: Vec::new(),
        replayer: Replayer::default(),
        exit_called: false,
        start: std::time::Instant::now(),
    };
    dialog_bindings::proxy::util::dialog::add_to_linker::<State, HasSelf<State>>(
        &mut linker,
        |state| state,
    )?;
    if let Some(path) = &args.trace {
        bindings::proxy::recorder::replay::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| {
            state
        })?;
        let trace = std::fs::read_to_string(path)?;
        state.replayer = Replayer::new(&trace);
    } else {
        bindings::proxy::recorder::record::add_to_linker::<State, HasSelf<State>>(
            &mut linker,
            |state| state,
        )?;
    }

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
        // A replayed `wasi:cli/exit` traps the guest on purpose.
        func.call(&mut store, &params, &mut results).or_else(|e| {
            if store.data().exit_called {
                Ok(())
            } else {
                Err(e)
            }
        })?;
        if args.trace.is_none() {
            let trace = trace::print(&store.data().trace);
            std::fs::write("trace.out", &trace)?;
        }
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
