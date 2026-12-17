;; The guest of the relay spikes (S9, S10, see tests/spikes/streams.rs): a stackful async export
;; `run` that reads and writes the streams the proxy's relay threads serve, logging each step
;; through the host's `log` as `tag << 16 | a << 8 | b`, in the same log as the proxy's.
(component
  (type $s (stream u8))
  (import "log" (func $log (param "x" u32)))
  (import "produce" (func $produce (param "n" u32) (result $s)))
  (import "forward" (func $forward (param "s" $s) (result $s)))
  (import "produce-async" (func $produce-async async (param "n" u32) (result $s)))
  (import "ping" (func $ping))
  (core module $base
    (memory (export "mem") 1)
    (data (i32.const 512) "\07\08\09"))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $memory))
  (canon lower (func $log) (core func $log))
  (canon lower (func $produce) (core func $produce))
  (canon lower (func $forward) (core func $forward))
  (canon lower (func $produce-async) async (memory $memory) (core func $produce-async))
  (canon lower (func $ping) (core func $ping))
  (canon stream.new $s (core func $snew))
  (canon stream.read $s async (memory $memory) (core func $sread))
  (canon stream.write $s async (memory $memory) (core func $swrite))
  (canon stream.drop-readable $s (core func $sdropr))
  (canon stream.drop-writable $s (core func $sdropw))
  (canon waitable-set.new (core func $wsnew))
  (canon waitable.join (core func $join))
  (canon waitable-set.wait (memory $memory) (core func $wait))
  (canon thread.yield (core func $yield))
  (canon subtask.drop (core func $subdrop))
  (canon task.return (core func $ret))
  (core module $m
    (import "" "mem" (memory 1))
    (import "" "log" (func $log (param i32)))
    (import "" "produce" (func $produce (param i32) (result i32)))
    (import "" "forward" (func $forward (param i32) (result i32)))
    (import "" "produce-async" (func $produce-async (param i32 i32) (result i32)))
    (import "" "ping" (func $ping))
    (import "" "snew" (func $snew (result i64)))
    (import "" "sread" (func $sread (param i32 i32 i32) (result i32)))
    (import "" "swrite" (func $swrite (param i32 i32 i32) (result i32)))
    (import "" "sdropr" (func $sdropr (param i32)))
    (import "" "sdropw" (func $sdropw (param i32)))
    (import "" "wsnew" (func $wsnew (result i32)))
    (import "" "join" (func $join (param i32 i32)))
    (import "" "wait" (func $wait (param i32 i32) (result i32)))
    (import "" "yield" (func $yield (result i32)))
    (import "" "subdrop" (func $subdrop (param i32)))
    (import "" "ret" (func $ret))
    (global $set (mut i32) (i32.const 0))
    ;; Memory: 16 the call result, 32 the event, 256 and 300 read buffers, 512 the bytes to
    ;; write.

    (func $note (param $tag i32) (param $a i32) (param $b i32)
      (call $log (i32.or (i32.shl (local.get $tag) (i32.const 16))
        (i32.or (i32.shl (i32.and (local.get $a) (i32.const 0xff)) (i32.const 8))
          (i32.and (local.get $b) (i32.const 0xff))))))

    ;; Waits for an event on `h` alone: G_WAIT, then G_EVENT (code, index) and G_PAYLOAD
    ;; (low 4 bits, the rest). Returns the payload.
    (func $wait-one (param $h i32) (result i32) (local $code i32) (local $p i32)
      (call $join (local.get $h) (global.get $set))
      (call $note (i32.const 0x42) (i32.const 0) (i32.const 0))
      (local.set $code (call $wait (global.get $set) (i32.const 32)))
      (local.set $p (i32.load offset=4 (i32.const 32)))
      (call $note (i32.const 0x43) (local.get $code) (i32.load (i32.const 32)))
      (call $note (i32.const 0x44) (i32.and (local.get $p) (i32.const 0xf))
        (i32.shr_u (local.get $p) (i32.const 4)))
      (call $join (local.get $h) (i32.const 0))
      (local.get $p))

    ;; Waits for any event in the set: G_WAIT, G_EVENT (code, index), G_PAYLOAD.
    (func $wait-any (local $p i32)
      (call $note (i32.const 0x42) (i32.const 0) (i32.const 0))
      (call $note (i32.const 0x43) (call $wait (global.get $set) (i32.const 32))
        (i32.load (i32.const 32)))
      (local.set $p (i32.load offset=4 (i32.const 32)))
      (call $note (i32.const 0x44) (i32.and (local.get $p) (i32.const 0xf))
        (i32.shr_u (local.get $p) (i32.const 4)))
      (call $join (i32.load (i32.const 32)) (i32.const 0)))

    ;; The subtask of an async call that returned `st`, waited for until RETURNED (2).
    (func $finish-call (param $st i32) (local $sub i32) (local $state i32)
      (call $note (i32.const 0x41) (i32.and (local.get $st) (i32.const 0xf))
        (i32.shr_u (local.get $st) (i32.const 4)))
      (local.set $state (i32.and (local.get $st) (i32.const 0xf)))
      (local.set $sub (i32.shr_u (local.get $st) (i32.const 4)))
      (block $done
        (br_if $done (i32.eq (local.get $state) (i32.const 2)))
        (loop $again
          (local.set $state (call $wait-one (local.get $sub)))
          (br_if $again (i32.ne (local.get $state) (i32.const 2))))
        (call $subdrop (local.get $sub))))

    ;; One read of up to `cap` items: G_READ, G_READ_STATUS (result code, 0xf if blocked;
    ;; count), waiting if it blocks. Returns the status.
    (func $read (param $h i32) (param $cap i32) (result i32) (local $st i32)
      (call $note (i32.const 0x45) (local.get $h) (local.get $cap))
      (local.set $st (call $sread (local.get $h) (i32.const 256) (local.get $cap)))
      (call $note (i32.const 0x46) (i32.and (local.get $st) (i32.const 0xf))
        (i32.shr_u (local.get $st) (i32.const 4)))
      (if (i32.eq (local.get $st) (i32.const -1))
        (then (local.set $st (call $wait-one (local.get $h)))))
      (if (i32.gt_u (i32.shr_u (local.get $st) (i32.const 4)) (i32.const 0))
        (then (call $note (i32.const 0x47) (i32.load8_u (i32.const 256))
          (i32.load8_u (i32.const 257)))))
      (local.get $st))

    ;; Reads `h` until the writer drops it, calling `ping` between reads, then drops it.
    (func $read-all (param $h i32) (param $cap i32)
      (block $done
        (loop $next
          (br_if $done (i32.eq (i32.and (call $read (local.get $h) (local.get $cap))
            (i32.const 0xf)) (i32.const 1)))
          (call $note (i32.const 0x48) (i32.const 0) (i32.const 0))
          (call $ping)
          (call $note (i32.const 0x48) (i32.const 1) (i32.const 0))
          (br $next)))
      (call $sdropr (local.get $h)))

    (func $part (param $n i32) (call $note (i32.const 0x4f) (local.get $n) (i32.const 0)))

    ;; Starts a read of one item on `a` and on `b`, both blocked since no relay has run yet,
    ;; and joins both to the set.
    (func $read-both (param $a i32) (param $b i32)
      (call $note (i32.const 0x45) (local.get $a) (i32.const 1))
      (call $note (i32.const 0x46) (call $sread (local.get $a) (i32.const 256) (i32.const 1))
        (i32.const 0))
      (call $note (i32.const 0x45) (local.get $b) (i32.const 1))
      (call $note (i32.const 0x46) (call $sread (local.get $b) (i32.const 300) (i32.const 1))
        (i32.const 0))
      (call $join (local.get $a) (global.get $set))
      (call $join (local.get $b) (global.get $set)))

    ;; Yields `n` times, so that ready relay threads run: G_YIELD (i).
    (func $spin (param $n i32) (local $i i32)
      (loop $again
        (call $note (i32.const 0x4b) (local.get $i) (i32.const 0))
        (drop (call $yield))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br_if $again (i32.lt_u (local.get $i) (local.get $n)))))

    (func $main (local $h i32) (local $ends i64) (local $w i32) (local $t i32) (local $st i32)
      (local $a i32) (local $b i32)
      ;; 1. A sync call returns a stream whose relay thread writes 1, 2, 3.
      (call $part (i32.const 1))
      (call $note (i32.const 0x40) (i32.const 1) (i32.const 3))
      (local.set $h (call $produce (i32.const 3)))
      (call $note (i32.const 0x41) (local.get $h) (i32.const 0))
      (call $read-all (local.get $h) (i32.const 1))
      ;; 2. A sync call whose relay thread copies the stream the guest writes 7, 8, 9 to,
      ;; after the call returned; the guest reads the copy two at a time.
      (call $part (i32.const 2))
      (local.set $ends (call $snew))
      (local.set $w (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
      (call $note (i32.const 0x40) (i32.const 2) (i32.const 0))
      (local.set $t (call $forward (i32.wrap_i64 (local.get $ends))))
      (call $note (i32.const 0x41) (local.get $t) (i32.const 0))
      (call $note (i32.const 0x49) (local.get $w) (i32.const 3))
      (local.set $st (call $swrite (local.get $w) (i32.const 512) (i32.const 3)))
      (call $note (i32.const 0x4a) (i32.and (local.get $st) (i32.const 0xf))
        (i32.shr_u (local.get $st) (i32.const 4)))
      (if (i32.eq (local.get $st) (i32.const -1))
        (then (drop (call $wait-one (local.get $w)))))
      (call $sdropw (local.get $w))
      (call $read-all (local.get $t) (i32.const 2))
      ;; 3. An async call whose relay thread writes 1, 2.
      (call $part (i32.const 3))
      (call $note (i32.const 0x40) (i32.const 3) (i32.const 2))
      (call $finish-call (call $produce-async (i32.const 2) (i32.const 16)))
      (call $read-all (i32.load (i32.const 16)) (i32.const 1))
      ;; 4. Two sync calls, both reads pending before one wait: one thread runs per wait.
      (call $part (i32.const 4))
      (local.set $a (call $produce (i32.const 1)))
      (local.set $b (call $produce (i32.const 1)))
      (call $read-both (local.get $a) (local.get $b))
      (call $wait-any)
      (call $wait-any)
      (call $sdropr (local.get $a))
      (call $sdropr (local.get $b))
      ;; 5. The same, but the guest yields until both threads have run, so both events are
      ;; pending before one wait. Which does the wait return first? `a`'s thread runs first,
      ;; and `a` gets the higher handle (the slots part 4 freed).
      (call $part (i32.const 5))
      (local.set $a (call $produce (i32.const 1)))
      (local.set $b (call $produce (i32.const 1)))
      (call $read-both (local.get $a) (local.get $b))
      (call $spin (i32.const 4))
      (call $wait-any)
      (call $wait-any)
      ;; Each event says the writer dropped after its one item, so neither is read again.
      (call $sdropr (local.get $a))
      (call $sdropr (local.get $b))
      ;; 6. The same after making and dropping a stream around the first call. The guest's
      ;; handles keep the order of part 5; only Wasmtime's own tables differ.
      (call $part (i32.const 6))
      (local.set $ends (call $snew))
      (local.set $a (call $produce (i32.const 1)))
      (call $sdropr (i32.wrap_i64 (local.get $ends)))
      (call $sdropw (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
      (local.set $b (call $produce (i32.const 1)))
      (call $read-both (local.get $a) (local.get $b))
      (call $spin (i32.const 4))
      (call $wait-any)
      (call $wait-any)
      (call $sdropr (local.get $a))
      (call $sdropr (local.get $b)))

    (func (export "run")
      (global.set $set (call $wsnew))
      (call $main)
      (call $ret)))
  (core instance $i (instantiate $m (with "" (instance
    (export "mem" (memory $memory)) (export "log" (func $log))
    (export "produce" (func $produce)) (export "forward" (func $forward))
    (export "produce-async" (func $produce-async)) (export "ping" (func $ping))
    (export "snew" (func $snew)) (export "sread" (func $sread)) (export "swrite" (func $swrite))
    (export "sdropr" (func $sdropr)) (export "sdropw" (func $sdropw))
    (export "wsnew" (func $wsnew)) (export "join" (func $join)) (export "wait" (func $wait))
    (export "yield" (func $yield)) (export "subdrop" (func $subdrop)) (export "ret" (func $ret))))))
  (func (export "run") async (canon lift (core func $i "run") async)))
