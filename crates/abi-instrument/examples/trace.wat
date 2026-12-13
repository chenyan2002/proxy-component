;; A private buffer per guest instance. The first word is the number of
;; committed rows. Each row has five words (tag and four arguments).
(module $trace
  (memory (export "abi-trace") 1 1)
  ;; No calls or suspension between reserving a position and publishing it.
  ;; A full buffer traps before the count can advance.
  (func $append (export "append") (param $tag i32) (param $a i32) (param $b i32)
      (param $c i32) (param $d i32) (result i32)
    (local $index i32) (local $ptr i32)
    (local.set $index (i32.load (i32.const 0)))
    (local.set $ptr (i32.mul (local.get $index) (i32.const 20)))
    (i32.store offset=4 (local.get $ptr) (local.get $tag))
    (i32.store offset=8 (local.get $ptr) (local.get $a))
    (i32.store offset=12 (local.get $ptr) (local.get $b))
    (i32.store offset=16 (local.get $ptr) (local.get $c))
    (i32.store offset=20 (local.get $ptr) (local.get $d))
    (i32.store (i32.const 0) (i32.add (local.get $index) (i32.const 1)))
    (local.get $index)))
