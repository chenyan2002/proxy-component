;; One private buffer per instance. The first page holds the cursor,
;; expected count + 1 (zero while recording), mismatch flag and five-word
;; rows. The second page maps each live introduction row to its local slot.
(module $trace
  (memory (export "abi-trace") 2 2)
  ;; Used only by the allocation perturbation control.
  (global (export "spare") (mut i32) (i32.const 0))

  ;; Kind 7 is a waitable set, 8 is an outstanding async future read.
  ;; An introduction row's position is its logical label. Only the
  ;; private table contains physical handles. Zero means retired.
  (func $find (param $kind i32) (param $slot i32) (result i32)
    (local $i i32)
    (local.set $i (i32.load (i32.const 0)))
    (block $done (loop $next
      (br_if $done (i32.eqz (local.get $i)))
      (local.set $i (i32.sub (local.get $i) (i32.const 1)))
      (if (i32.and
          (i32.eq (i32.load offset=12 (i32.mul (local.get $i) (i32.const 20))) (local.get $kind))
          (i32.eq (i32.load offset=65536 (i32.shl (local.get $i) (i32.const 2))) (local.get $slot)))
        (then (return (local.get $i))))
      (br $next)))
    (i32.const -1))

  (func $resolve (param $kind i32) (param $slot i32) (param $retire i32) (result i32)
    (local $id i32)
    (if (i32.eqz (local.get $slot)) (then unreachable))
    (local.set $id (call $find (local.get $kind) (local.get $slot)))
    (if (i32.eq (local.get $id) (i32.const -1)) (then unreachable))
    (if (local.get $retire) (then
      (i32.store offset=65536 (i32.shl (local.get $id) (i32.const 2)) (i32.const 0))))
    (local.get $id))

  ;; No suspension between checking a position and advancing the cursor.
  ;; A mismatch traps before the adapter can return the observation.
  (func $append (export "append") (param $tag i32) (param $a i32) (param $b i32)
      (param $c i32) (param $d i32) (result i32)
    (local $index i32) (local $ptr i32) (local $limit i32)
    (local.set $index (i32.load (i32.const 0)))
    (local.set $limit (i32.load (i32.const 4)))
    (if (i32.ge_u (local.get $index) (i32.const 3276)) (then unreachable))
    (local.set $ptr (i32.add (i32.const 12) (i32.mul (local.get $index) (i32.const 20))))

    ;; Bind sets on creation and read attempts in submission order.
    (if (i32.or (i32.eq (local.get $tag) (i32.const 7)) (i32.eq (local.get $tag) (i32.const 8))) (then
      (if (i32.eqz (local.get $a)) (then unreachable))
      (if (i32.ne (call $find (local.get $tag) (local.get $a)) (i32.const -1)) (then unreachable))
      (if (i32.or (i32.eq (local.get $tag) (i32.const 7)) (i32.eq (local.get $b) (i32.const -1)))
        (then (i32.store offset=65536 (i32.shl (local.get $index) (i32.const 2)) (local.get $a))))
      (local.set $a (local.get $index))))
    ;; Poll, wait and set drop carry a set. WAIT packs it above the opcode.
    (if (i32.or (i32.eq (local.get $tag) (i32.const 1)) (i32.eq (local.get $tag) (i32.const 2)))
      (then (local.set $a (call $resolve (i32.const 7) (local.get $a) (i32.const 0)))))
    (if (i32.eq (local.get $tag) (i32.const 9))
      (then (local.set $a (call $resolve (i32.const 7) (local.get $a) (i32.const 1)))))
    (if (i32.and
          (i32.or (i32.eq (local.get $tag) (i32.const 5)) (i32.eq (local.get $tag) (i32.const 6)))
          (i32.eq (i32.and (local.get $b) (i32.const 15)) (i32.const 2)))
      (then
        (local.set $b (i32.or (i32.const 2) (i32.shl
          (call $resolve (i32.const 7) (i32.shr_u (local.get $b) (i32.const 4)) (i32.const 0))
          (i32.const 4))))))
    ;; FUTURE_READ reaches the guest via poll, wait delivery or callback.
    (if (i32.and (i32.eq (local.get $b) (i32.const 4))
          (i32.or (i32.eq (local.get $tag) (i32.const 1))
            (i32.or (i32.eq (local.get $tag) (i32.const 3)) (i32.eq (local.get $tag) (i32.const 4)))))
      (then (local.set $c (call $resolve (i32.const 8) (local.get $c) (i32.const 1)))))

    (if (local.get $limit) (then
      (block $mismatch
        (br_if $mismatch (i32.ge_u (i32.add (local.get $index) (i32.const 1)) (local.get $limit)))
        (br_if $mismatch (i32.ne (i32.load (local.get $ptr)) (local.get $tag)))
        (br_if $mismatch (i32.ne (i32.load offset=4 (local.get $ptr)) (local.get $a)))
        (br_if $mismatch (i32.ne (i32.load offset=8 (local.get $ptr)) (local.get $b)))
        (br_if $mismatch (i32.ne (i32.load offset=12 (local.get $ptr)) (local.get $c)))
        (br_if $mismatch (i32.ne (i32.load offset=16 (local.get $ptr)) (local.get $d)))
        (i32.store (i32.const 0) (i32.add (local.get $index) (i32.const 1)))
        (return (local.get $index)))
      ;; Keep the rejected row for the host's diagnostic.
      (i32.store (i32.const 8) (i32.const 1))))
    (i32.store (local.get $ptr) (local.get $tag))
    (i32.store offset=4 (local.get $ptr) (local.get $a))
    (i32.store offset=8 (local.get $ptr) (local.get $b))
    (i32.store offset=12 (local.get $ptr) (local.get $c))
    (i32.store offset=16 (local.get $ptr) (local.get $d))
    (if (local.get $limit) (then unreachable))
    (i32.store (i32.const 0) (i32.add (local.get $index) (i32.const 1)))
    (local.get $index)))
