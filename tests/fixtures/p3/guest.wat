;; A P3 guest with overlapping async exports over one async import, `test:p3/host.get`. The
;; host answers at once for x < 100, and after a few turns otherwise.
;; - `run` (stackful): `get(x)` returns at once, `get(x + 100)` is pending. A poll misses, and a
;;   wait delivers it. Returns the sum.
;; - `tick` (callback): yields once, then returns x + 1.
;; - `fetch` (callback): `get(x + 100)` is pending, and the callback gets its return.
;; - `block` (stackful): a synchronous call of `get(x + 100)`, which blocks.
;; - `spin` (stackful): `get(x + 100)` is pending. It yields until the host has answered, so a
;;   poll gets the return. Returns it + 1.
(component
  (import "test:p3/host" (instance $host
    (export "get" (func async (param "x" u32) (result u32)))))
  (alias export $host "get" (func $get))
  (core module $base (memory (export "mem") 1))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $mem))
  (canon lower (func $get) async (memory $mem) (core func $get_async))
  (canon lower (func $get) (core func $get_sync))
  (canon waitable-set.new (core func $new))
  (canon waitable.join (core func $join))
  (canon waitable-set.wait (memory $mem) (core func $wait))
  (canon waitable-set.poll (memory $mem) (core func $poll))
  (canon subtask.drop (core func $drop))
  (canon waitable-set.drop (core func $close))
  (canon task.return (result u32) (core func $return))
  (canon context.get i32 0 (core func $ctx_get))
  (canon context.set i32 0 (core func $ctx_set))
  (canon thread.yield (core func $yield))
  (core module $guest
    (import "" "mem" (memory 1))
    (import "" "get" (func $get (param i32 i32) (result i32)))
    (import "" "new" (func $new (result i32)))
    (import "" "join" (func $join (param i32 i32)))
    (import "" "wait" (func $wait (param i32 i32) (result i32)))
    (import "" "poll" (func $poll (param i32 i32) (result i32)))
    (import "" "drop" (func $drop (param i32)))
    (import "" "close" (func $close (param i32)))
    (import "" "return" (func $return (param i32)))
    (import "" "ctx_get" (func $ctx_get (result i32)))
    (import "" "ctx_set" (func $ctx_set (param i32)))
    (import "" "get_sync" (func $get_sync (param i32) (result i32)))
    (import "" "yield" (func $yield (result i32)))
    ;; A task's two results and its event, at 64 * (x & 0xff).
    (func (export "run") (param $x i32) (local $base i32) (local $state i32) (local $sub i32) (local $set i32)
      (local.set $base (i32.shl (i32.and (local.get $x) (i32.const 0xff)) (i32.const 6)))
      ;; RETURNED, with no handle.
      (local.set $state (call $get (local.get $x) (local.get $base)))
      (if (i32.ne (local.get $state) (i32.const 2)) (then unreachable))
      ;; STARTED.
      (local.set $state
        (call $get (i32.add (local.get $x) (i32.const 100)) (i32.add (local.get $base) (i32.const 4))))
      (if (i32.ne (i32.and (local.get $state) (i32.const 15)) (i32.const 1)) (then unreachable))
      (local.set $sub (i32.shr_u (local.get $state) (i32.const 4)))
      (local.set $set (call $new))
      (call $join (local.get $sub) (local.get $set))
      ;; Not yet.
      (if (i32.ne (call $poll (local.get $set) (i32.add (local.get $base) (i32.const 8))) (i32.const 0))
        (then unreachable))
      ;; SUBTASK, RETURNED.
      (if (i32.ne (call $wait (local.get $set) (i32.add (local.get $base) (i32.const 8))) (i32.const 1))
        (then unreachable))
      (if (i32.ne (i32.load (i32.add (local.get $base) (i32.const 12))) (i32.const 2)) (then unreachable))
      (call $drop (local.get $sub))
      (call $close (local.get $set))
      (call $return
        (i32.add (i32.load (local.get $base)) (i32.load (i32.add (local.get $base) (i32.const 4))))))
    (func (export "tick") (param $x i32) (result i32)
      (call $ctx_set (local.get $x))
      (i32.const 1)) ;; YIELD
    (func (export "tick-callback") (param i32 i32 i32) (result i32)
      (call $return (i32.add (call $ctx_get) (i32.const 1)))
      (i32.const 0)) ;; EXIT
    ;; The result at 64 * (x & 0xff), and the set after it.
    (func (export "fetch") (param $x i32) (result i32) (local $base i32) (local $state i32) (local $set i32)
      (local.set $base (i32.shl (i32.and (local.get $x) (i32.const 0xff)) (i32.const 6)))
      (call $ctx_set (local.get $base))
      (local.set $state (call $get (i32.add (local.get $x) (i32.const 100)) (local.get $base)))
      (if (i32.ne (i32.and (local.get $state) (i32.const 15)) (i32.const 1)) (then unreachable))
      (local.set $set (call $new))
      (call $join (i32.shr_u (local.get $state) (i32.const 4)) (local.get $set))
      (i32.store (i32.add (local.get $base) (i32.const 8)) (local.get $set))
      (i32.or (i32.const 2) (i32.shl (local.get $set) (i32.const 4)))) ;; WAIT on the set
    (func (export "fetch-callback") (param $event i32) (param $sub i32) (param $state i32) (result i32)
      (local $base i32)
      (local.set $base (call $ctx_get))
      (if (i32.ne (local.get $event) (i32.const 1)) (then unreachable))
      (if (i32.ne (local.get $state) (i32.const 2)) (then unreachable))
      (call $join (local.get $sub) (i32.const 0))
      (call $drop (local.get $sub))
      (call $close (i32.load (i32.add (local.get $base) (i32.const 8))))
      (call $return (i32.load (local.get $base)))
      (i32.const 0)) ;; EXIT
    (func (export "block") (param $x i32)
      (call $return (call $get_sync (i32.add (local.get $x) (i32.const 100)))))
    (func (export "spin") (param $x i32) (local $base i32) (local $state i32) (local $sub i32) (local $set i32) (local $n i32)
      (local.set $base (i32.shl (i32.and (local.get $x) (i32.const 0xff)) (i32.const 6)))
      (local.set $state (call $get (i32.add (local.get $x) (i32.const 100)) (local.get $base)))
      (if (i32.ne (i32.and (local.get $state) (i32.const 15)) (i32.const 1)) (then unreachable))
      (local.set $sub (i32.shr_u (local.get $state) (i32.const 4)))
      (local.set $set (call $new))
      (call $join (local.get $sub) (local.get $set))
      (loop $again
        (drop (call $yield))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $again (i32.lt_u (local.get $n) (i32.const 20))))
      ;; SUBTASK, RETURNED, at once.
      (if (i32.ne (call $poll (local.get $set) (i32.add (local.get $base) (i32.const 8))) (i32.const 1))
        (then unreachable))
      (if (i32.ne (i32.load (i32.add (local.get $base) (i32.const 12))) (i32.const 2)) (then unreachable))
      (call $drop (local.get $sub))
      (call $close (local.get $set))
      (call $return (i32.add (i32.load (local.get $base)) (i32.const 1)))))
  (core instance $g (instantiate $guest (with "" (instance
    (export "mem" (memory $mem)) (export "get" (func $get_async)) (export "new" (func $new))
    (export "join" (func $join)) (export "wait" (func $wait)) (export "poll" (func $poll))
    (export "drop" (func $drop)) (export "close" (func $close)) (export "return" (func $return))
    (export "ctx_get" (func $ctx_get)) (export "ctx_set" (func $ctx_set))
    (export "get_sync" (func $get_sync)) (export "yield" (func $yield))))))
  (func $run async (param "x" u32) (result u32)
    (canon lift (core func $g "run") async))
  (func $tick async (param "x" u32) (result u32)
    (canon lift (core func $g "tick") async (callback (core func $g "tick-callback"))))
  (func $fetch async (param "x" u32) (result u32)
    (canon lift (core func $g "fetch") async (callback (core func $g "fetch-callback"))))
  (func $block async (param "x" u32) (result u32)
    (canon lift (core func $g "block") async))
  (func $spin async (param "x" u32) (result u32)
    (canon lift (core func $g "spin") async))
  (instance $api
    (export "run" (func $run)) (export "tick" (func $tick)) (export "fetch" (func $fetch))
    (export "block" (func $block)) (export "spin" (func $spin)))
  (export "test:p3/api" (instance $api)))
