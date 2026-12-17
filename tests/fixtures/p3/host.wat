;; The host of guest.wat: `get(x)` is `x * 10`, at once for x < 100, and after yielding three
;; times otherwise.
(component
  (canon task.return (result u32) (core func $return))
  (canon context.get i32 0 (core func $ctx_get))
  (canon context.set i32 0 (core func $ctx_set))
  (core module $m
    (import "" "return" (func $return (param i32)))
    (import "" "ctx_get" (func $ctx_get (result i32)))
    (import "" "ctx_set" (func $ctx_set (param i32)))
    ;; The context is x << 4 | the yields so far.
    (func (export "get") (param $x i32) (result i32)
      (if (i32.lt_u (local.get $x) (i32.const 100)) (then
        (call $return (i32.mul (local.get $x) (i32.const 10)))
        (return (i32.const 0)))) ;; EXIT
      (call $ctx_set (i32.shl (local.get $x) (i32.const 4)))
      (i32.const 1)) ;; YIELD
    (func (export "get-callback") (param i32 i32 i32) (result i32) (local $c i32)
      (local.set $c (i32.add (call $ctx_get) (i32.const 1)))
      (if (i32.lt_u (i32.and (local.get $c) (i32.const 15)) (i32.const 3)) (then
        (call $ctx_set (local.get $c))
        (return (i32.const 1)))) ;; YIELD
      (call $return (i32.mul (i32.shr_u (local.get $c) (i32.const 4)) (i32.const 10)))
      (i32.const 0))) ;; EXIT
  (core instance $i (instantiate $m (with "" (instance
    (export "return" (func $return)) (export "ctx_get" (func $ctx_get))
    (export "ctx_set" (func $ctx_set))))))
  (func $get async (param "x" u32) (result u32)
    (canon lift (core func $i "get") async (callback (core func $i "get-callback"))))
  (instance $host (export "get" (func $get)))
  (export "test:p3/host" (instance $host)))
