# Contributing to `blood-amm`

`blood-amm` is a pure-Blood, deterministic, zero-capability (`caps: []`), zero-float Automated Market Maker engine combining a Uniswap v3-style Concentrated Liquidity Market Maker (`ClmmPool`), a 2-coin and 3-coin Curve StableSwap engine (`StableSwapPool`), an atomic mixed multi-hop `Router`, and a 0-import WebAssembly quoting module (`wasm/`).

## Non-Negotiable Invariants

- **Strict capability isolation:** Root `blood_amm`, `wasm/` (`blood_amm_wasm`), and all dependencies (`blood_u256`) remain strictly `caps: []` with zero host-service `needs { ... }` clauses and zero IEEE-754 floating-point operations.
- **Pool-favorable rounding & solvency:** Every `SqrtPriceMath`, `SwapMath`, and fee calculation rounds in the direction that strictly favors pool reserves (input amounts rounded up, output amounts rounded down). `ClmmPool.verify_conservation()` must hold unconditionally across mints, swaps, burns, and fee collection.
- **Exact TickMath boundaries:** `get_sqrt_ratio_at_tick` and `get_tick_at_sqrt_ratio` match Uniswap v3 Q64.96 bit-for-bit across `[-887272, 887272]` with zero floating-point approximation.
- **StableSwap Newton-Raphson monotonicity:** `get_D` and `get_y` use exact 256/512-bit integer arithmetic with permutation-invariant sorted divisors, strict `|x - x_prev| <= 1` convergence within `255` iterations, and unconditional `D_after >= D_before` across swaps.
- **Atomic multi-hop routing:** `Router.execute_route` stages execution on a deep clone and commits only when every hop succeeds with zero partial-fill drops and `amount_out >= min_amount_out`.

## Local Verification

```sh
blood pkg lock
blood check --all-errors
blood lint
blood test
blood test --release --engine native
blood test --release --guard=underflow
blood test --release --asan
blood test --fuzz 5s
./bench/compare/run.sh
```

Keep `@bench` / `bench_*` functions in `bench_tests.blood` (do not create a top-level `bench.blood`). Contributions are dual-licensed under **`MIT OR Apache-2.0`**.
