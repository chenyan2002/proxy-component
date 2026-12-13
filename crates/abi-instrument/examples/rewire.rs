//! Record or verify the race fixture's Canonical ABI observations.
//! For controls, pass a wrapper name to trap or `shift` to reserve a set.
use abi_instrument::{CanonicalFunction, CanonicalOption, Kind, Site, instrument_with_shim};
use std::{env, fs};

fn lift(site: Site<'_>, name: &str, trap: &str) -> String {
    let mut sig = String::new();
    let mut args = String::new();
    for (i, ty) in site.signature.params().iter().enumerate() {
        sig.push_str(&format!(" (param {ty})"));
        args.push_str(&format!(" (local.get {i})"));
    }
    for ty in site.signature.results() {
        sig.push_str(&format!(" (result {ty})"));
    }

    let index = site.core_func_index;
    let (before, exit_tag) = match site.kind {
        Kind::Callback => (format!("(i32.const 4) (i32.const {index}) {args}"), 6),
        _ => (
            format!("(i32.const 0) (i32.const {index}) (i32.const 0) (i32.const 0) (i32.const 0)"),
            5,
        ),
    };
    // Only callback-based lifts return a packed scheduling instruction.
    let after = match site.op {
        CanonicalFunction::Lift { options, .. }
            if options
                .iter()
                .any(|o| matches!(o, CanonicalOption::Callback(_))) =>
        {
            format!(
                "(local.set $instruction)
                (drop (call $append (i32.const {exit_tag}) (i32.const {index})
                  (local.get $instruction) (i32.const 0) (i32.const 0)))
                (local.get $instruction)"
            )
        }
        _ => String::new(),
    };
    format!(
        r#"(module ${name}_adapter
        (import "env" "original" (func $original {sig}))
        (import "shim" "append" (func $append (param i32 i32 i32 i32 i32) (result i32)))
        (func $check (export "wrapped") {sig} (local $instruction i32)
          {trap}
          (drop (call $append {before}))
          (call $original {args})
          {after}))"#
    )
}

fn wait(trap: &str) -> String {
    format!(
        r#"(module $wait_adapter
      (import "env" "original" (func $wait (param i32 i32) (result i32)))
      (import "env" "memory" (memory 0))
      (import "shim" "append" (func $append (param i32 i32 i32 i32 i32) (result i32)))
      (func $check (export "wrapped") (param $set i32) (param $dst i32) (result i32)
        (local $request i32) (local $code i32)
        {trap}
        (local.set $request (call $append (i32.const 2) (local.get $set)
          (i32.const 0) (i32.const 0) (i32.const 0)))
        (local.set $code (call $wait (local.get $set) (local.get $dst)))
        (drop (call $append (i32.const 3) (local.get $request) (local.get $code)
          (i32.load (local.get $dst)) (i32.load offset=4 (local.get $dst))))
        (local.get $code)))"#
    )
}

// Keep a spare set live across the race to move the runtime's allocation
// order without changing the guest's sequence of ABI requests.
fn set_adapter(create: bool, shift: bool) -> String {
    let (sig, body) = if create {
        let reserve = if shift {
            "(global.set $spare (call $original))"
        } else {
            ""
        };
        (
            "(result i32)",
            format!(
                r#"(local $set i32)
          {reserve}
          (local.set $set (call $original))
          (drop (call $append (i32.const 7) (local.get $set) (i32.const 0) (i32.const 0) (i32.const 0)))
          (local.get $set)"#
            ),
        )
    } else {
        let release = if shift {
            "(call $original (global.get $spare))"
        } else {
            ""
        };
        (
            "(param i32)",
            format!(
                r#"
          (drop (call $append (i32.const 9) (local.get 0) (i32.const 0) (i32.const 0) (i32.const 0)))
          (call $original (local.get 0))
          {release}"#
            ),
        )
    };
    format!(
        r#"(module
        (import "env" "original" (func $original {sig}))
        (import "shim" "append" (func $append (param i32 i32 i32 i32 i32) (result i32)))
        (import "shim" "spare" (global $spare (mut i32)))
        (func (export "wrapped") {sig} {body}))"#
    )
}

const READ: &str = r#"(module
    (import "env" "original" (func $read (param i32 i32) (result i32)))
    (import "shim" "append" (func $append (param i32 i32 i32 i32 i32) (result i32)))
    (func (export "wrapped") (param $end i32) (param $dst i32) (result i32)
      (local $status i32)
      (local.set $status (call $read (local.get $end) (local.get $dst)))
      (drop (call $append (i32.const 8) (local.get $end) (local.get $status)
        (i32.const 0) (i32.const 0)))
      (local.get $status)))"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let input = args.next().ok_or("missing component path")?;
    let output = args.next().ok_or("missing output path")?;
    let control = args.next();
    let shift = control.as_deref() == Some("shift");
    let trap = |name| {
        if control.as_deref() == Some(name) {
            "unreachable"
        } else {
            ""
        }
    };
    let shim = wat::parse_str(include_str!("trace.wat"))?;
    let poll = wat::parse_str(include_str!("poll-adapter.wat"))?;
    let result = instrument_with_shim(&fs::read(input)?, &shim, |site| {
        let adapter = match (site.kind, site.op) {
            (_, CanonicalFunction::WaitableSetPoll { .. }) => return Ok(Some(poll.clone())),
            (_, CanonicalFunction::WaitableSetWait { .. }) => wait(trap("wait")),
            (_, CanonicalFunction::WaitableSetNew) => set_adapter(true, shift),
            (_, CanonicalFunction::WaitableSetDrop) => set_adapter(false, shift),
            (_, CanonicalFunction::FutureRead { options, .. })
                if options.contains(&CanonicalOption::Async) =>
            {
                READ.to_owned()
            }
            (Kind::Entry, _) => lift(site, "entry", trap("entry")),
            (Kind::Callback, _) => lift(site, "callback", trap("callback")),
            _ => return Ok(None),
        };
        Ok(Some(wat::parse_str(adapter)?))
    })?;
    fs::write(output, result)?;
    Ok(())
}
