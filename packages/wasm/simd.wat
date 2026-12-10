;; WASM SIMD Module for Quanteon
;; Provides vectorized f64x2 operations for Monte Carlo acceleration
;; Compile with: wat2wasm simd.wat -o simd.wasm --enable-simd

(module
  (import "env" "memory" (memory 1))
  (import "env" "abort" (func $abort (param i32 i32 i32 i32)))

  ;; ============================================================================
  ;; Helper: abort on invalid memory access
  ;; ============================================================================
  (func $check_bounds (param $ptr i32) (param $len i32) (param $max i32)
    (if (i32.gt_u (i32.add (local.get $ptr) (local.get $len)) (local.get $max))
      (then
        (call $abort
          (i32.const 1)  ;; file index
          (i32.const 20) ;; line
          (i32.const 10) ;; col
          (i32.const 0)  ;; message
        )
      )
    )
  )

  ;; ============================================================================
  ;; f64x2 Add: out[i] = a[i] + b[i] for i in 0..n-1 (n must be even)
  ;; ============================================================================
  (func $f64x2_add (export "f64x2_add") (param $a i32) (param $b i32) (param $out i32) (param $n i32)
    (local $i i32)
    (local $end i32)

    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $b) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $out) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))

      ;; Load f64x2 vectors
      (local.set $i (i32.add (local.get $a) (i32.const 0)))
      (v128.load (local.get $a))
      (v128.load (local.get $b))
      (f64x2.add)
      (v128.store (local.get $out))

      ;; Advance pointers by 16 bytes (2 f64)
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (local.set $b (i32.add (local.get $b) (i32.const 16)))
      (local.set $out (i32.add (local.get $out) (i32.const 16)))

      (br $loop)
    )
  )

  ;; ============================================================================
  ;; f64x2 Mul: out[i] = a[i] * b[i] for i in 0..n-1 (n must be even)
  ;; ============================================================================
  (func $f64x2_mul (export "f64x2_mul") (param $a i32) (param $b i32) (param $out i32) (param $n i32)
    (local $end i32)
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $b) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $out) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (v128.load (local.get $b))
      (f64x2.mul)
      (v128.store (local.get $out))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (local.set $b (i32.add (local.get $b) (i32.const 16)))
      (local.set $out (i32.add (local.get $out) (i32.const 16)))
      (br $loop)
    )
  )

  ;; ============================================================================
  ;; f64x2 Sqrt: out[i] = sqrt(a[i]) for i in 0..n-1 (n must be even)
  ;; ============================================================================
  (func $f64x2_sqrt (export "f64x2_sqrt") (param $a i32) (param $out i32) (param $n i32)
    (local $end i32)
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $out) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (f64x2.sqrt)
      (v128.store (local.get $out))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (local.set $out (i32.add (local.get $out) (i32.const 16)))
      (br $loop)
    )
  )

  ;; ============================================================================
  ;; f64x2 FMA: out[i] = a[i] * b[i] + c[i] for i in 0..n-1 (n must be even)
  ;; ============================================================================
  (func $f64x2_fma (export "f64x2_fma") (param $a i32) (param $b i32) (param $c i32) (param $out i32) (param $n i32)
    (local $end i32)
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $b) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $c) (i32.mul (local.get $n) (i32.const 8)) (memory.size))
    (call $check_bounds (local.get $out) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (v128.load (local.get $b))
      (v128.load (local.get $c))
      (f64x2.fma)
      (v128.store (local.get $out))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (local.set $b (i32.add (local.get $b) (i32.const 16)))
      (local.set $c (i32.add (local.get $c) (i32.const 16)))
      (local.set $out (i32.add (local.get $out) (i32.const 16)))
      (br $loop)
    )
  )

  ;; ============================================================================
  ;; f64x2 Horizontal Sum: returns sum of all elements in array
  ;; ============================================================================
  (func $f64x2_hsum (export "f64x2_hsum") (param $a i32) (param $n i32) (result f64)
    (local $sum v128)
    (local $i i32)
    (local $end i32)

    (local.set $sum (v128.const f64x2 0 0))
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (local.set $sum (f64x2.add (local.get $sum) (v128.load (local.get $a))))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (br $loop)
    )

    ;; Horizontal add: extract both lanes and sum
    (local.get $sum)
    (f64x2.extract_lane 0)
    (local.get $sum)
    (f64x2.extract_lane 1)
    (f64.add)
  )

  ;; ============================================================================
  ;; f64x2 Min Reduction: returns minimum of all elements
  ;; ============================================================================
  (func $f64x2_min (export "f64x2_min") (param $a i32) (param $n i32) (result f64)
    (local $min_val v128)
    (local $end i32)

    ;; Initialize with +inf
    (local.set $min_val (v128.const f64x2 (f64.const inf) (f64.const inf)))
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (local.set $min_val (f64x2.min (local.get $min_val) (v128.load (local.get $a))))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (br $loop)
    )

    ;; Horizontal min
    (local.get $min_val)
    (f64x2.extract_lane 0)
    (local.get $min_val)
    (f64x2.extract_lane 1)
    (f64.min)
  )

  ;; ============================================================================
  ;; f64x2 Max Reduction: returns maximum of all elements
  ;; ============================================================================
  (func $f64x2_max (export "f64x2_max") (param $a i32) (param $n i32) (result f64)
    (local $max_val v128)
    (local $end i32)

    ;; Initialize with -inf
    (local.set $max_val (v128.const f64x2 (f64.const -inf) (f64.const -inf)))
    (local.set $end (i32.add (local.get $a) (i32.mul (local.get $n) (i32.const 8))))
    (call $check_bounds (local.get $a) (i32.mul (local.get $n) (i32.const 8)) (memory.size))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $a) (local.get $end)))
      (v128.load (local.get $a))
      (local.set $max_val (f64x2.max (local.get $max_val) (v128.load (local.get $a))))
      (local.set $a (i32.add (local.get $a) (i32.const 16)))
      (br $loop)
    )

    ;; Horizontal max
    (local.get $max_val)
    (f64x2.extract_lane 0)
    (local.get $max_val)
    (f64x2.extract_lane 1)
    (f64.max)
  )

  ;; ============================================================================
  ;; Box-Muller Normal Batch: generates n normal variates using SIMD
  ;; out = mu + sigma * z where z ~ N(0,1) via Box-Muller
  ;; ============================================================================
  (func $box_muller_batch (export "box_muller_batch")
    (param $out i32) (param $n i32) (param $mu f64) (param $sigma f64)
    (local $i i32)
    (local $u1 f64)
    (local $u2 f64)
    (local $r f64)
    (local $theta f64)
    (local $pi2 f64)

    (local.set $pi2 (f64.mul (f64.const 6.283185307179586) (f64.const 1.0))) ;; 2*PI
    (local.set $i (i32.const 0))

    (loop $loop
      (br_if $loop (i32.ge_u (local.get $i) (local.get $n)))
      ;; Generate pair of uniform variates
      (call $get_uniform)
      (local.set $u1)
      (call $get_uniform)
      (local.set $u2)

      ;; Box-Muller transform
      (local.set $r (f64.sqrt (f64.mul (f64.const -2.0) (f64.log (local.get $u1)))))
      (local.set $theta (f64.mul (local.get $pi2) (local.get $u2)))

      (local.set $u1 (f64.mul (local.get $r) (f64.cos (local.get $theta))))
      (local.set $u2 (f64.mul (local.get $r) (f64.sin (local.get $theta))))

      ;; Store mu + sigma * z
      (f64.store (local.get $out) (f64.add (local.get $mu) (f64.mul (local.get $sigma) (local.get $u1))))
      (local.set $out (i32.add (local.get $out) (i32.const 8)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))

      (br_if $loop (i32.ge_u (local.get $i) (local.get $n)))

      (f64.store (local.get $out) (f64.add (local.get $mu) (f64.mul (local.get $sigma) (local.get $u2))))
      (local.set $out (i32.add (local.get $out) (i32.const 8)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))

      (br $loop)
    )
  )

  ;; ============================================================================
  ;; Import uniform RNG from host
  ;; ============================================================================
  (import "env" "random_uniform" (func $get_uniform (result f64)))

  ;; ============================================================================
  ;; Welford Online Update (single value)
  ;; Returns updated mean, m2, m3, m4
  ;; ============================================================================
  (func $welford_update (export "welford_update")
    (param $mean f64) (param $m2 f64) (param $m3 f64) (param $m4 f64)
    (param $x f64) (param $n i32) (result f64)
    ;; Returns packed f64x4: [mean, m2, m3, m4]
    (local $delta f64)
    (local $delta_n f64)
    (local $delta_n2 f64)
    (local $term1 f64)
    (local $nn f64)
    (local $n1 f64)

    (local.set $nn (i32.to_f64 (local.get $n)))
    (local.set $n1 (f64.sub (local.get $nn) (f64.const 1.0)))
    (local.set $delta (f64.sub (local.get $x) (local.get $mean)))
    (local.set $delta_n (f64.div (local.get $delta) (local.get $nn)))
    (local.set $delta_n2 (f64.mul (local.get $delta_n) (local.get $delta_n)))
    (local.set $term1 (f64.mul (f64.mul (local.get $delta) (local.get $delta_n)) (local.get $n1)))

    ;; mean += delta_n
    (local.set $mean (f64.add (local.get $mean) (local.get $delta_n)))

    ;; m4 update
    (local.set $m4 (f64.add
      (local.get $m4)
      (f64.add
        (f64.mul
          (local.get $term1)
          (f64.mul
            (local.get $delta_n2)
            (f64.sub
              (f64.add (f64.mul (local.get $nn) (local.get $nn))
                (f64.sub (f64.const 3.0) (f64.mul (f64.const 3.0) (local.get $nn)))))
        )
        (f64.add
          (f64.mul (f64.const 6.0) (f64.mul (local.get $delta_n2) (local.get $m2)))
          (f64.mul (f64.const -4.0) (f64.mul (local.get $delta_n) (local.get $m3)))
        )
      )
    ))

    ;; m3 update
    (local.set $m3 (f64.add
      (local.get $m3)
      (f64.sub
        (f64.mul (local.get $term1) (f64.mul (local.get $delta_n) (f64.sub (local.get $nn) (f64.const 2.0))))
        (f64.mul (f64.const 3.0) (f64.mul (local.get $delta_n) (local.get $m2)))
      )
    ))

    ;; m2 update
    (local.set $m2 (f64.add (local.get $m2) (local.get $term1)))

    ;; Pack results into v128 (4 f64 lanes)
    (v128.const f64x4
      (local.get $mean)
      (local.get $m2)
      (local.get $m3)
      (local.get $m4)
    )
  )

  ;; ============================================================================
  ;; Memory views for typed array access
  ;; ============================================================================
  (memory (export "memory") 1)
)