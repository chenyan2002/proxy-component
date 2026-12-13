//! Exercise the library with a future-only event check and optional traps.
use abi_instrument::{CanonicalFunction, Kind, Site, instrument};
use std::{env, fs};

fn forward(site: &Site<'_>, name: &str, trap: bool) -> String {
    let mut sig = String::new();
    let mut args = String::new();
    for (i, ty) in site.signature.params().iter().enumerate() {
        sig.push_str(&format!(" (param {ty})"));
        args.push_str(&format!(" (local.get {i})"));
    }
    for ty in site.signature.results() {
        sig.push_str(&format!(" (result {ty})"));
    }
    let check = if trap { "unreachable" } else { "" };
    format!(
        r#"(module ${name}_adapter
        (import "env" "original" (func $original {sig}))
        (func $check (export "wrapped") {sig} {check} (call $original {args})))"#
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let input = args.next().ok_or("missing component path")?;
    let output = args.next().ok_or("missing output path")?;
    let trap = args.next();
    let poll = wat::parse_str(include_str!("poll-adapter.wat"))?;
    let result = instrument(&fs::read(input)?, |site| {
        let name = match (site.kind, site.op) {
            (_, CanonicalFunction::WaitableSetPoll { .. }) => return Ok(Some(poll.clone())),
            (_, CanonicalFunction::WaitableSetWait { .. }) => "wait",
            (Kind::Entry, _) => "entry",
            (Kind::Callback, _) => "callback",
            _ => return Ok(None),
        };
        let adapter = forward(&site, name, trap.as_deref() == Some(name));
        Ok(Some(wat::parse_str(adapter)?))
    })?;
    fs::write(output, result)?;
    Ok(())
}
