;; The host of guest.wat: `get(x)` is `x * 10`, at once for x < 100, and after yielding three
;; times otherwise; a cancel of a pending `get` ends it with `task.cancel`. A `counter`'s rep is its value x: `make(x)` makes one, and `read(c)` is
;; x * 10, after yielding three times.
(component
  (type $counter (resource (rep i32)))
  (canon resource.new $counter (core func $rnew))
  (canon task.return (result u32) (core func $return))
  (canon context.get i32 0 (core func $ctx_get))
  (canon context.set i32 0 (core func $ctx_set))
  (canon task.cancel (core func $cancel))
  (core module $m
    (import "" "rnew" (func $rnew (param i32) (result i32)))
    (import "" "return" (func $return (param i32)))
    (import "" "ctx_get" (func $ctx_get (result i32)))
    (import "" "ctx_set" (func $ctx_set (param i32)))
    (import "" "cancel" (func $cancel))
    ;; The context is x << 4 | the yields so far.
    (func (export "get") (param $x i32) (result i32)
      (if (i32.lt_u (local.get $x) (i32.const 100)) (then
        (call $return (i32.mul (local.get $x) (i32.const 10)))
        (return (i32.const 0)))) ;; EXIT
      (call $ctx_set (i32.shl (local.get $x) (i32.const 4)))
      (i32.const 1)) ;; YIELD
    (func (export "get-callback") (param $event i32) (param i32 i32) (result i32) (local $c i32)
      ;; TASK_CANCELLED
      (if (i32.eq (local.get $event) (i32.const 6)) (then
        (call $cancel)
        (return (i32.const 0)))) ;; EXIT
      (local.set $c (i32.add (call $ctx_get) (i32.const 1)))
      (if (i32.lt_u (i32.and (local.get $c) (i32.const 15)) (i32.const 3)) (then
        (call $ctx_set (local.get $c))
        (return (i32.const 1)))) ;; YIELD
      (call $return (i32.mul (i32.shr_u (local.get $c) (i32.const 4)) (i32.const 10)))
      (i32.const 0)) ;; EXIT
    (func (export "make") (param $x i32) (result i32)
      (call $rnew (local.get $x)))
    ;; A borrow of the host's own resource comes as its rep, so `read` is `get` of the rep, always
    ;; pending.
    (func (export "read") (param $x i32) (result i32)
      (call $ctx_set (i32.shl (local.get $x) (i32.const 4)))
      (i32.const 1))) ;; YIELD
  (core instance $i (instantiate $m (with "" (instance
    (export "rnew" (func $rnew)) (export "return" (func $return)) (export "ctx_get" (func $ctx_get))
    (export "ctx_set" (func $ctx_set)) (export "cancel" (func $cancel))))))
  (func $get async (param "x" u32) (result u32)
    (canon lift (core func $i "get") async (callback (core func $i "get-callback"))))
  (instance $types (export "counter" (type $counter)))
  (alias export $types "counter" (type $c))
  (func $make (param "x" u32) (result (own $c))
    (canon lift (core func $i "make")))
  (func $read async (param "c" (borrow $c)) (result u32)
    (canon lift (core func $i "read") async (callback (core func $i "get-callback"))))
  (instance $host
    (export "counter" (type $c)) (export "get" (func $get)) (export "make" (func $make))
    (export "read" (func $read)))
  (export "test:p3/host" (instance $host)))
