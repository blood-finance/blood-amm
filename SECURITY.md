# Security Policy (`blood-amm`)

> **Pre-Alpha / Unaudited:** `blood-amm` is experimental financial mathematics software built on pre-alpha `anomalyco/blood` (`v0.0.28`) and has not undergone an independent security audit. Do not deploy it for production mainnet custody or real-money settlement without independent review.

## Security Scope

High-priority security issues for `blood-amm` include:
- Any rounding leak, fee-growth wrap-around, or accounting flaw that breaks `ClmmPool.verify_conservation()` or allows an attacker to extract more reserves than deposited
- Tick-crossing corruption (`liquidity_gross` / `liquidity_net` mismatch, unaligned tick injection, or `initialized_ticks` index desynchronization)
- Exact Q64.96 `TickMath` / `SqrtPriceMath` overflow, division-by-zero, or out-of-bounds `sqrtPriceX96` acceptance
- Curve StableSwap invariant `D` regression (`D_after < D_before`), Newton-Raphson non-convergence on valid inputs, coin-order permutation divergence, or 512-bit intermediate overflow
- Non-atomic partial state mutation on failed `Router.execute_route` calls, mismatched intermediate hop tokens, or silently dropped partial fills
- Any capability creep (`.Net`, `.Fs`, `.Process`, `.Clock`, `.Env`, `.Stdio`) in `blood_amm`, `wasm/`, or dependencies, or any non-empty WebAssembly host import table

## Private Disclosure

Do **not** file public issues for security vulnerabilities. Report privately via **GitHub Security Advisories** ("Security" -> "Report a vulnerability") with a minimal reproducer or seeded test case.
