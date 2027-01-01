;; An async lowering of another component's async export. The callee yields
;; once, so the caller sees STARTED and waits for the subtask to return.
(component
  (component $callee
    (core module $m
      (import "" "return" (func $return (param i32)))
      (global $x (mut i32) (i32.const 0))
      (func (export "run") (param $x i32) (result i32)
        (global.set $x (local.get $x))
        (i32.const 1)) ;; YIELD
      (func (export "callback") (param i32 i32 i32) (result i32)
        (call $return (i32.add (global.get $x) (i32.const 1)))
        (i32.const 0))) ;; EXIT
    (canon task.return (result u32) (core func $return))
    (core instance $i (instantiate $m (with "" (instance (export "return" (func $return))))))
    (func (export "inc") async (param "x" u32) (result u32)
      (canon lift (core func $i "run") async (callback (core func $i "callback")))))
  (instance $callee (instantiate $callee))
  (alias export $callee "inc" (func $inc))
  (core module $base (memory (export "mem") 1))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $mem))
  (canon lower (func $inc) async (memory $mem) (core func $call))
  (canon waitable-set.new (core func $new))
  (canon waitable.join (core func $join))
  (canon waitable-set.wait (memory $mem) (core func $wait))
  (canon subtask.drop (core func $drop))
  (canon waitable-set.drop (core func $close))
  (canon task.return (result u32) (core func $return))
  (core module $guest
    (import "" "mem" (memory 1))
    (import "" "call" (func $call (param i32 i32) (result i32)))
    (import "" "new" (func $new (result i32)))
    (import "" "join" (func $join (param i32 i32)))
    (import "" "wait" (func $wait (param i32 i32) (result i32)))
    (import "" "drop" (func $drop (param i32)))
    (import "" "close" (func $close (param i32)))
    (import "" "return" (func $return (param i32)))
    (func (export "run") (param $x i32) (local $state i32) (local $sub i32) (local $set i32)
      (local.set $state (call $call (local.get $x) (i32.const 64)))
      (if (i32.ne (i32.and (local.get $state) (i32.const 15)) (i32.const 1)) (then unreachable))
      (local.set $sub (i32.shr_u (local.get $state) (i32.const 4)))
      (local.set $set (call $new))
      (call $join (local.get $sub) (local.get $set))
      ;; SUBTASK events until RETURNED.
      (block $done (loop $next
        (if (i32.ne (call $wait (local.get $set) (i32.const 16)) (i32.const 1)) (then unreachable))
        (br_if $done (i32.eq (i32.load (i32.const 20)) (i32.const 2)))
        (br $next)))
      (call $join (local.get $sub) (i32.const 0))
      (call $drop (local.get $sub))
      (call $close (local.get $set))
      (call $return (i32.load (i32.const 64)))))
  (core instance $g (instantiate $guest (with "" (instance
    (export "mem" (memory $mem)) (export "call" (func $call)) (export "new" (func $new))
    (export "join" (func $join)) (export "wait" (func $wait)) (export "drop" (func $drop))
    (export "close" (func $close)) (export "return" (func $return))))))
  (func (export "run") async (param "x" u32) (result u32)
    (canon lift (core func $g "run") async)))
