//! Serve requests with `tests/wasi_http_p3.wasm`, a Rust wasi:http@0.3 service, on Wasmtime's
//! own P3 host, with and without instrumentation, and check that the hooks change nothing.
use abi_instrument::{HookSite, INTERFACE};
use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use std::collections::BTreeMap;
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Result, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};
use wasmtime_wasi_http::p3::Request;
use wasmtime_wasi_http::p3::bindings::Service;
use wasmtime_wasi_http::{
    Error, RequestOptions, WasiBody, WasiHttpCtx, WasiHttpCtxView, WasiHttpHooks, WasiHttpView,
};

type Io = Box<dyn Future<Output = Result<(), Error>> + Send>;

/// The service may fetch upstream. These tests never ask it to.
struct NoNetwork;

impl WasiHttpHooks for NoNetwork {
    fn send_request(
        &mut self,
        _: http::Request<WasiBody>,
        _: Option<RequestOptions>,
        _: Io,
    ) -> Box<dyn Future<Output = Result<(http::Response<WasiBody>, Io), Error>> + Send> {
        Box::new(async { Err(Error::HttpRequestDenied) })
    }
}

const GUEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/wasi_http_p3.wasm");

struct Ctx {
    wasi: WasiCtx,
    http: WasiHttpCtx,
    table: ResourceTable,
    no_network: NoNetwork,
    sites: Vec<HookSite>,
    lines: Vec<String>,
}

impl WasiView for Ctx {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl WasiHttpView for Ctx {
    fn http(&mut self) -> WasiHttpCtxView<'_> {
        WasiHttpCtxView {
            ctx: &mut self.http,
            table: &mut self.table,
            hooks: &mut self.no_network,
        }
    }
}

impl Ctx {
    fn push(&mut self, site: u32, line: String) {
        let op = self.sites[site as usize].op;
        self.lines.push(format!("{op} {line}"));
    }
}

fn link_hooks(linker: &mut Linker<Ctx>) -> Result<()> {
    let mut i = linker.instance(INTERFACE)?;
    i.func_wrap(
        "before",
        |mut s, (site, t, a, b, c): (u32, u32, u32, u32, u32)| {
            s.data_mut().push(site, format!("before t{t} {a} {b} {c}"));
            Ok(())
        },
    )?;
    i.func_wrap(
        "after",
        |mut s, (site, t, a, b, c, r): (u32, u32, u32, u32, u32, u64)| {
            s.data_mut()
                .push(site, format!("after t{t} {a} {b} {c} -> {r:#x}"));
            Ok(())
        },
    )?;
    i.func_wrap(
        "event",
        |mut s, (site, t, set, code, payload): (u32, u32, u32, u32, Vec<(u32, u32)>)| {
            let (a, b) = if code == 0 { (0, 0) } else { payload[0] };
            s.data_mut()
                .push(site, format!("event t{t} set={set} code={code} {a} {b}"));
            Ok(())
        },
    )?;
    i.func_wrap("next-capture", |_, (): ()| Ok((0u32,)))?;
    i.func_wrap("capture-region", |_, (): ()| -> Result<(u64,)> {
        wasmtime::bail!("no capture was requested")
    })?;
    Ok(())
}

struct Served {
    status: u16,
    body: String,
    lines: Vec<String>,
}

async fn serve(hooked: bool, method: &str, path: &str, body: &'static str) -> Result<Served> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let guest = std::fs::read(GUEST)?;
    let mut sites = Vec::new();
    let bytes = if hooked {
        let out = abi_instrument::instrument(&guest)
            .map_err(|e| wasmtime::Error::msg(format!("{e:#}")))?;
        sites = out.sites;
        out.component
    } else {
        guest
    };
    let component = Component::new(&engine, &bytes)?;
    let mut linker = Linker::new(&engine);
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
    if hooked {
        link_hooks(&mut linker)?;
    }
    let ctx = Ctx {
        wasi: WasiCtx::builder().build(),
        http: WasiHttpCtx::new(),
        table: ResourceTable::new(),
        no_network: NoNetwork,
        sites,
        lines: Vec::new(),
    };
    let mut store = Store::new(&engine, ctx);
    let service = Service::instantiate_async(&mut store, &component, &linker).await?;
    let req = http::Request::builder()
        .method(method)
        .uri(format!("http://localhost{path}"))
        .body(Full::new(Bytes::from_static(body.as_bytes())))?;
    let (req, io) = Request::from_http(&mut NoNetwork, req);
    let (status, body) = store
        .run_concurrent(async |store| {
            let (res, ()) = tokio::try_join!(
                async {
                    let res = service.handle(store, req).await??;
                    let res = store.with(|store| res.into_http(store, async { Ok(()) }))?;
                    let status = res.status().as_u16();
                    let body = res.into_body().collect().await?.to_bytes();
                    wasmtime::error::Ok((status, String::from_utf8_lossy(&body).into_owned()))
                },
                async { Ok(io.await?) }
            )?;
            wasmtime::error::Ok(res)
        })
        .await??;
    let lines = std::mem::take(&mut store.data_mut().lines);
    Ok(Served {
        status,
        body,
        lines,
    })
}

/// Serve both ways and require the same status and the same body up to `mask`.
async fn compare(
    method: &str,
    path: &str,
    body: &'static str,
    mask: fn(&str) -> String,
) -> Result<Vec<String>> {
    let plain = serve(false, method, path, body).await?;
    assert!(plain.lines.is_empty());
    let hooked = serve(true, method, path, body).await?;
    assert_eq!(plain.status, hooked.status, "{method} {path}");
    assert_eq!(mask(&plain.body), mask(&hooked.body), "{method} {path}");
    assert!(!hooked.lines.is_empty(), "no hook ran for {method} {path}");
    Ok(hooked.lines)
}

fn ops(lines: &[String]) -> BTreeMap<String, usize> {
    let mut ops = BTreeMap::new();
    for line in lines {
        let mut words = line.split(' ');
        let key = format!("{} {}", words.next().unwrap(), words.next().unwrap());
        *ops.entry(key).or_default() += 1;
    }
    ops
}

#[tokio::test(flavor = "multi_thread")]
async fn routes_behave_the_same() -> Result<()> {
    let same = |s: &str| s.to_string();
    for (method, path, body, mask) in [
        ("GET", "/", "", same as fn(&str) -> String),
        ("POST", "/echo", "hello, streams", same),
        ("GET", "/missing", "", same),
        // Elapsed time and random bytes differ from run to run.
        ("GET", "/wait?ms=20", "", |s: &str| {
            s.split(", slept").next().unwrap().to_string()
        }),
        ("GET", "/random", "", |s: &str| {
            s.lines()
                .map(|l| l.split(':').next().unwrap())
                .collect::<Vec<_>>()
                .join("\n")
        }),
    ] {
        let lines = compare(method, path, body, mask).await?;
        println!("{method} {path}: {:?}", ops(&lines));
        if std::env::var_os("HOOK_LOG").is_some() {
            println!("  {}", lines.join("\n  "));
        }
    }
    Ok(())
}

#[test]
fn the_shim_export_names_the_handler() -> Result<()> {
    // wit-component lifts `handle` at the root, passes it into a shim component and exports
    // the shim's instance.
    let guest = std::fs::read(GUEST)?;
    let out =
        abi_instrument::instrument(&guest).map_err(|e| wasmtime::Error::msg(format!("{e:#}")))?;
    let mut named: Vec<_> = out
        .sites
        .iter()
        .filter(|s| !s.functions.is_empty())
        .map(|s| (s.op, s.functions.join(" ")))
        .collect();
    named.sort();
    assert_eq!(
        named,
        [
            ("callback", "wasi:http/handler@0.3.2.handle".to_string()),
            ("lift", "wasi:http/handler@0.3.2.handle".to_string()),
            (
                "lower",
                "wasi:clocks/monotonic-clock@0.3.2.wait-for".to_string()
            ),
            ("lower", "wasi:http/client@0.3.2.send".to_string()),
        ]
    );
    Ok(())
}
