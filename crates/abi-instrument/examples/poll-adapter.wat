;; Forward the real poll. The race fixture can only deliver FUTURE_READ.
(module $poll_adapter
  (import "env" "original" (func $poll (param i32 i32) (result i32)))
  (import "env" "memory" (memory 0))
  (import "shim" "append" (func $append (param i32 i32 i32 i32 i32) (result i32)))
  (func $check (export "wrapped") (param $set i32) (param $dst i32) (result i32)
    (local $code i32) (local $source i32) (local $status i32)
    (local.set $code (call $poll (local.get $set) (local.get $dst)))
    (if (local.get $code) (then
      (if (i32.ne (local.get $code) (i32.const 4)) (then unreachable))
      (if (i32.eqz (local.tee $source (i32.load (local.get $dst)))) (then unreachable))
      (if (local.tee $status (i32.load offset=4 (local.get $dst))) (then unreachable))))
    ;; An empty poll leaves the destination untouched. Ignore stale bytes.
    (drop (call $append (i32.const 1) (local.get $set) (local.get $code)
      (local.get $source) (local.get $status)))
    (local.get $code)))
