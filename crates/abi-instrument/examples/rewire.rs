//! Install the compiled Rust shim. An optional probe traps on a chosen path.
use abi_instrument::{CanonicalFunction, Kind, p3};
use anyhow::{Result, ensure};
use std::{env, fs};

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    ensure!(
        (3..=4).contains(&args.len()),
        "usage: rewire GUEST OUTPUT SHIM [entry|callback|wait]"
    );
    let guest = fs::read(&args[0])?;
    let shim = fs::read(&args[2])?;
    let output = if let Some(probe) = args.get(3) {
        ensure!(
            matches!(probe.as_str(), "entry" | "callback" | "wait"),
            "unknown probe {probe}"
        );
        p3::instrument_with(&guest, &shim, |site, code| {
            if matches!(
                (probe.as_str(), site.kind, site.op),
                ("entry", Kind::Entry, _)
                    | ("callback", Kind::Callback, _)
                    | ("wait", _, CanonicalFunction::WaitableSetWait { .. })
            ) {
                code.unreachable();
            }
        })?
    } else {
        p3::instrument(&guest, &shim)?
    };
    fs::write(&args[1], output)?;
    Ok(())
}
