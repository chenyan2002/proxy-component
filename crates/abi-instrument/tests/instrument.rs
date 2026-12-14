use abi_instrument::{CanonicalFunction, Kind, ValType, instrument, instrument_with_shim};
use anyhow::Result;
use wasmparser::{Instance, Parser, Payload};

fn wasm(source: &str) -> Vec<u8> {
    wat::parse_str(source).unwrap()
}

const FORWARD: &str = r#"(module
    (import "env" "original" (func $f (result i32)))
    (func (export "wrapped") (result i32) (call $f)))"#;

#[test]
fn requires_a_valid_compiled_component() {
    for bytes in [
        wasm("(module)"),
        b"(component)".to_vec(),
        wasm("(component (core module))")[..12].to_vec(),
    ] {
        assert!(instrument(&bytes, |_| Ok(None)).is_err());
    }
}

#[test]
fn rejects_invalid_adapters_even_on_unused_builtins() {
    let guest = wasm("(component (canon waitable-set.new (core func)))");
    for wat in [
        "(component)",
        "(module)",
        r#"(module (func (export "wrapped")))"#,
        r#"(module (import "env" "original" (func)) (func (export "wrapped") (result i32) unreachable))"#,
    ] {
        assert!(
            instrument(&guest, |_| Ok(Some(wasm(wat)))).is_err(),
            "{wat}"
        );
    }
    let err = instrument(&guest, |_| anyhow::bail!("unsupported")).unwrap_err();
    assert_eq!(err.root_cause().to_string(), "unsupported");
}

#[test]
fn one_private_instance_supplies_all_selected_adapters() -> Result<()> {
    let guest = wasm(
        r#"(component
        (core module $m (func (export "get") (result i32) i32.const 1))
        (core instance $i (instantiate $m))
        (canon waitable-set.new (core func))
        (func (export "get") (result u32) (canon lift (core func $i "get"))))"#,
    );
    let shim = wasm(r#"(module (global (export "count") (mut i32) (i32.const 0)))"#);
    let adapter = wasm(
        r#"(module
        (import "shim" "count" (global $count (mut i32)))
        (import "env" "original" (func $f (result i32)))
        (func (export "wrapped") (result i32)
            (global.set $count (i32.add (global.get $count) (i32.const 1)))
            (call $f)))"#,
    );
    assert_eq!(instrument_with_shim(&guest, &shim, |_| Ok(None))?, guest);
    let result = instrument_with_shim(&guest, &shim, |_| Ok(Some(adapter.clone())))?;
    let mut shim_instances = 0;
    let mut uses = Vec::new();
    for item in Parser::new(0).parse_all(&result) {
        if let Payload::InstanceSection(instances) = item? {
            for instance in instances {
                if let Instance::Instantiate { module_index, args } = instance? {
                    if module_index == 0 {
                        shim_instances += 1;
                    }
                    uses.extend(args.iter().filter(|a| a.name == "shim").map(|a| a.index));
                }
            }
        }
    }
    assert_eq!(shim_instances, 1);
    assert_eq!(uses, [0, 0]);
    Ok(())
}

#[test]
fn rejects_incompatible_shims() {
    let guest = wasm("(component (canon waitable-set.new (core func)))");
    let adapter = wasm(
        r#"(module
        (import "shim" "get" (func $get (result i32)))
        (export "wrapped" (func $get)))"#,
    );
    for bad in [
        "(component)",
        "(module)",
        r#"(module (func (export "get") (result i64) i64.const 0))"#,
        r#"(module (import "host" "get" (func $f (result i32))) (export "get" (func $f)))"#,
    ] {
        assert!(
            instrument_with_shim(&guest, &wasm(bad), |_| Ok(Some(adapter.clone()))).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn redirects_lower_and_builtin_uses_and_reuses_the_module() -> Result<()> {
    let guest = wasm(
        r#"(component
        (import "get" (func $get (result u32)))
        (canon lower (func $get) (core func $a))
        (canon waitable-set.new (core func $b))
        (core instance (export "get" (func $a)) (export "new" (func $b))))"#,
    );
    let adapter = wasm(FORWARD);
    let mut seen = Vec::new();
    let output = instrument(&guest, |site| {
        assert_eq!(site.kind, Kind::Canonical);
        assert_eq!(site.signature.params(), &[]);
        assert_eq!(site.signature.results(), &[ValType::I32]);
        assert_eq!(site.memory(), None);
        seen.push(site.core_func_index);
        Ok(Some(adapter.clone()))
    })?;
    assert_eq!(seen, [0, 1]);
    assert_eq!(
        output
            .windows(adapter.len())
            .filter(|w| *w == adapter)
            .count(),
        1
    );
    let mut exports = Vec::new();
    for item in Parser::new(0).parse_all(&output) {
        if let Payload::InstanceSection(instances) = item? {
            for instance in instances {
                if let Instance::FromExports(items) = instance? {
                    exports.extend(items.iter().map(|e| (e.name, e.index)));
                }
            }
        }
    }
    // Adapter inputs still target the originals. Guest uses target aliases.
    assert_eq!(
        exports,
        [("original", 0), ("original", 2), ("get", 1), ("new", 3)]
    );
    Ok(())
}

#[test]
fn entry_and_post_return_wrappers_are_local_to_one_lift() -> Result<()> {
    let guest = wasm(
        r#"(component
        (core module $m
            (func (export "get") (result i32) i32.const 1)
            (func (export "free") (param i32)))
        (core instance $i (instantiate $m))
        (alias core export $i "get" (core func $get))
        (alias core export $i "free" (core func $free))
        (func (export "a") (result u32) (canon lift (core func $get) (post-return $free)))
        (func (export "b") (result u32) (canon lift (core func $get) (post-return $free))))"#,
    );
    let mut first = None;
    let output = instrument(&guest, |site| {
        if site.offset != *first.get_or_insert(site.offset) {
            return Ok(None);
        }
        Ok(Some(wasm(match site.kind {
            Kind::Entry => FORWARD,
            Kind::PostReturn => {
                r#"(module
                (import "env" "original" (func $f (param i32)))
                (func (export "wrapped") (param i32) local.get 0 call $f))"#
            }
            _ => panic!(),
        })))
    })?;
    let mut indices = Vec::new();
    instrument(&output, |site| {
        indices.push(site.core_func_index);
        Ok(None)
    })?;
    assert_eq!(indices, [2, 3, 0, 1]);
    Ok(())
}

#[test]
fn nested_components_keep_local_indices_and_follow_outer_module_aliases() -> Result<()> {
    let guest = wasm(
        r#"(component
        (core module $m (func (export "get") (result i32) i32.const 7))
        (canon waitable-set.new (core func))
        (component
            (alias outer 1 0 (core module $m))
            (core instance $i (instantiate $m))
            (canon waitable-set.new (core func))
            (func (export "get") (result u32) (canon lift (core func $i "get")))))"#,
    );
    let mut count = 0;
    instrument(&guest, |site| {
        count += 1;
        assert_eq!(site.core_func_index, 0);
        Ok(Some(wasm(FORWARD)))
    })?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn uses_the_selected_memory_for_builtins_and_options() -> Result<()> {
    let guest = wasm(
        r#"(component
        (core module $small (memory (export "mem") 1))
        (core module $large (memory (export "mem") 2))
        (core instance $a (instantiate $small))
        (core instance $b (instantiate $large))
        (alias core export $a "mem" (core memory))
        (alias core export $b "mem" (core memory $mem))
        (type $f (future u32))
        (canon future.read $f async (memory $mem) (core func))
        (canon waitable-set.poll (memory $mem) (core func)))"#,
    );
    let mut count = 0;
    let output = instrument(&guest, |site| {
        assert!(matches!(
            site.op,
            CanonicalFunction::FutureRead { .. } | CanonicalFunction::WaitableSetPoll { .. }
        ));
        assert_eq!(site.memory(), Some(1));
        count += 1;
        Ok(None)
    })?;
    assert_eq!(count, 2);
    assert_eq!(guest, output);
    // Only memory 1 satisfies the adapter's minimum. The two operations
    // share a signature but each must receive its own original function.
    let adapter = wasm(
        r#"(module
        (import "env" "memory" (memory 2))
        (import "env" "original" (func $f (param i32 i32) (result i32)))
        (func (export "wrapped") (param i32 i32) (result i32)
            local.get 0 local.get 1 call $f))"#,
    );
    instrument(&guest, |_| Ok(Some(adapter.clone())))?;
    Ok(())
}

#[test]
fn private_join_bypasses_the_guest_join_adapter() -> Result<()> {
    // Both functions have the same type. Validation alone cannot tell
    // whether the shim accidentally calls back through its own adapter.
    let guest = wasm(
        r#"(component
        (canon waitable.join (core func $join))
        (core instance (export "guest-join" (func $join))))"#,
    );
    let shim = wasm(
        r#"(module
        (import "canon" "waitable-join" (func $private (param i32 i32)))
        (func (export "joined") (param i32 i32)))"#,
    );
    let output = abi_instrument::p3::instrument(&guest, &shim)?;
    let mut exports = Vec::new();
    for item in Parser::new(0).parse_all(&output) {
        if let Payload::InstanceSection(instances) = item? {
            for instance in instances {
                if let Instance::FromExports(items) = instance? {
                    exports.extend(items.iter().map(|e| (e.name, e.index)));
                }
            }
        }
    }
    assert_eq!(
        exports,
        [("waitable-join", 0), ("original", 1), ("guest-join", 2)]
    );
    Ok(())
}
