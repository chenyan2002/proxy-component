;; Calls guest.wat's exports as a host would: `run(1)`, `run(2)`, `fetch(5)`, `block(3)` and
;; `tick(7)` at once, then `spin(9)` alone, then at once `keep` with counters 1, 2 and 3, which it
;; makes and gives away, `fresh(4)` and `fresh(5)`. Returns their results in that order.
;;
;; It calls no `peek`: a record cannot pass a borrow of the host's resource to an export yet.
;; lend.trace replays `peek` instead.
;;
;; `tick` comes last: a task that yields is ready at once, and if the host called an export while
;; one is ready, a replay could run them in the other order (see "Limits" in
;; docs/p3-thin-abi.md).
(component
  (import "test:p3/host" (instance $host
    (export "counter" (type $counter (sub resource)))
    (export "make" (func (param "x" u32) (result (own $counter))))))
  (alias export $host "counter" (type $counter))
  (alias export $host "make" (func $make))
  (import "test:p3/api" (instance $api
    (alias outer 1 $counter (type $c))
    (export "counter" (type (eq $c)))
    (export "run" (func async (param "x" u32) (result u32)))
    (export "tick" (func async (param "x" u32) (result u32)))
    (export "fetch" (func async (param "x" u32) (result u32)))
    (export "block" (func async (param "x" u32) (result u32)))
    (export "spin" (func async (param "x" u32) (result u32)))
    (export "keep" (func async (param "c" (own $counter)) (result u32)))
    (export "fresh" (func async (param "x" u32) (result u32)))))
  (alias export $api "run" (func $run))
  (alias export $api "tick" (func $tick))
  (alias export $api "fetch" (func $fetch))
  (alias export $api "block" (func $block))
  (alias export $api "spin" (func $spin))
  (alias export $api "keep" (func $keep))
  (alias export $api "fresh" (func $fresh))
  (core module $base (memory (export "mem") 1))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $mem))
  (canon lower (func $run) async (memory $mem) (core func $run_a))
  (canon lower (func $tick) async (memory $mem) (core func $tick_a))
  (canon lower (func $fetch) async (memory $mem) (core func $fetch_a))
  (canon lower (func $block) async (memory $mem) (core func $block_a))
  (canon lower (func $spin) async (memory $mem) (core func $spin_a))
  (canon lower (func $keep) async (memory $mem) (core func $keep_a))
  (canon lower (func $fresh) async (memory $mem) (core func $fresh_a))
  (canon lower (func $make) (core func $make_c))
  (canon waitable-set.new (core func $new))
  (canon waitable.join (core func $join))
  (canon waitable-set.wait (memory $mem) (core func $wait))
  (canon subtask.drop (core func $drop))
  (canon task.return (result (tuple u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32)) (core func $return))
  (core module $d
    (import "" "mem" (memory 1))
    (import "" "run" (func $run (param i32 i32) (result i32)))
    (import "" "tick" (func $tick (param i32 i32) (result i32)))
    (import "" "fetch" (func $fetch (param i32 i32) (result i32)))
    (import "" "block" (func $block (param i32 i32) (result i32)))
    (import "" "spin" (func $spin (param i32 i32) (result i32)))
    (import "" "keep" (func $keep (param i32 i32) (result i32)))
    (import "" "fresh" (func $fresh (param i32 i32) (result i32)))
    (import "" "make" (func $make (param i32) (result i32)))
    (import "" "new" (func $new (result i32)))
    (import "" "join" (func $join (param i32 i32)))
    (import "" "wait" (func $wait (param i32 i32) (result i32)))
    (import "" "drop" (func $drop (param i32)))
    (import "" "return" (func $return (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
    ;; The calls not returned yet.
    (global $left (mut i32) (i32.const 0))
    (func $start (param $state i32) (param $set i32)
      (if (i32.ne (i32.and (local.get $state) (i32.const 15)) (i32.const 2)) (then
        (call $join (i32.shr_u (local.get $state) (i32.const 4)) (local.get $set))
        (global.set $left (i32.add (global.get $left) (i32.const 1))))))
    ;; Waits until every call has returned. Events at 64.
    (func $drain (param $set i32)
      (block $out (loop $again
        (br_if $out (i32.eqz (global.get $left)))
        (if (i32.ne (call $wait (local.get $set) (i32.const 64)) (i32.const 1)) (then unreachable))
        (if (i32.eq (i32.load (i32.const 68)) (i32.const 2)) (then
          (call $join (i32.load (i32.const 64)) (i32.const 0))
          (call $drop (i32.load (i32.const 64)))
          (global.set $left (i32.sub (global.get $left) (i32.const 1)))))
        (br $again))))
    (func (export "run") (local $set i32)
      (local.set $set (call $new))
      (call $start (call $run (i32.const 1) (i32.const 0)) (local.get $set))
      (call $start (call $run (i32.const 2) (i32.const 4)) (local.get $set))
      (call $start (call $fetch (i32.const 5) (i32.const 8)) (local.get $set))
      (call $start (call $block (i32.const 3) (i32.const 12)) (local.get $set))
      (call $start (call $tick (i32.const 7) (i32.const 16)) (local.get $set))
      (call $drain (local.get $set))
      (call $start (call $spin (i32.const 9) (i32.const 20)) (local.get $set))
      (call $drain (local.get $set))
      (call $start (call $keep (call $make (i32.const 1)) (i32.const 24)) (local.get $set))
      (call $start (call $keep (call $make (i32.const 2)) (i32.const 28)) (local.get $set))
      (call $start (call $keep (call $make (i32.const 3)) (i32.const 32)) (local.get $set))
      (call $start (call $fresh (i32.const 4) (i32.const 36)) (local.get $set))
      (call $start (call $fresh (i32.const 5) (i32.const 40)) (local.get $set))
      (call $drain (local.get $set))
      (call $return
        (i32.load (i32.const 0)) (i32.load (i32.const 4)) (i32.load (i32.const 8))
        (i32.load (i32.const 12)) (i32.load (i32.const 16)) (i32.load (i32.const 20))
        (i32.load (i32.const 24)) (i32.load (i32.const 28)) (i32.load (i32.const 32))
        (i32.load (i32.const 36)) (i32.load (i32.const 40)))))
  (core instance $i (instantiate $d (with "" (instance
    (export "mem" (memory $mem)) (export "run" (func $run_a)) (export "tick" (func $tick_a))
    (export "fetch" (func $fetch_a)) (export "block" (func $block_a)) (export "spin" (func $spin_a))
    (export "keep" (func $keep_a)) (export "fresh" (func $fresh_a)) (export "make" (func $make_c))
    (export "new" (func $new)) (export "join" (func $join)) (export "wait" (func $wait))
    (export "drop" (func $drop)) (export "return" (func $return))))))
  (func (export "run") async (result (tuple u32 u32 u32 u32 u32 u32 u32 u32 u32 u32 u32))
    (canon lift (core func $i "run") async)))
