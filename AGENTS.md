# `blood-amm` — Agent & Contributor Guide

Pure `caps: []` Uniswap v3 Q64.96 concentrated-liquidity AMM, Curve StableSwap (`U512` Newton-Raphson), multi-hop router, and 64.2 KiB 0-import WASM (`v0.1.0`, verified on Blood `0.0.28`).

## 1. Fast Orientation
```sh
blood map .                   # Public AMM API map
blood show blood_amm.ClmmPool # Pool state & swap entry points
```

## 2. File Map
- `types.blood` — Pool state, tick info, swap params/results, and typed `Error` variants.
- `tick_math.blood` — Exact Q64.96 `get_sqrt_ratio_at_tick` / `get_tick_at_sqrt_ratio` bit-math.
- `sqrt_price_math.blood` — Directional-rounding liquidity & amount deltas (always rounding in pool's favor).
- `clmm.blood` — Multi-tick Uniswap v3 swap loop, fee growth accumulators, and liquidity mint/burn.
- `stableswap.blood` — Curve StableSwap invariant `D` and `get_y` Newton-Raphson solver using `blood_u256.U256`/`U512`.
- `router.blood` — Multi-hop exact-input/exact-output routing across heterogeneous CLMM + StableSwap pools.
- `amm_tests.blood`, `bench_tests.blood` — Differential, invariant, fuzz, and benchmark suites.
- `wasm/` — 0-import WASM wrapper (`WebAssembly.Module.imports(mod) === []`).

## 3. Hard Invariants
- **Strict `caps: []` & zero floats:** Every calculation uses exact integer `U256`/`U512` math; rounding must never leak value out of the pool.
- **0-import WASM:** Keep `wasm/` free of host imports.
- **Keep `bench_*` in `bench_tests.blood`** and `blood lint` at `0` findings (`{"lexicon": true}`).

## 4. Mandatory Verification Gate
```sh
blood check --all-errors && blood lint
blood test && blood test --release --engine native
blood test --release --guard=underflow && blood test --release --asan
blood test --fuzz 5s
blood-mutants --repo . --diff origin/main --fail-under 90
```
