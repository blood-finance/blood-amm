<div align="center">
  <img src="assets/hero-banner.png" alt="blood-amm — Concentrated Liquidity (Uniswap v3) + StableSwap + Multi-Hop Router in Blood" width="100%" />
</div>

<p align="center">
  <strong>Zero-capability (<code>caps: []</code>) Concentrated Liquidity (Uniswap v3) AMM, 2/3-coin Curve StableSwap, atomic multi-hop router, and 64.2 KiB 0-import WebAssembly engine in pure <a href="https://github.com/anomalyco/blood">Blood</a>.</strong>
</p>

<p align="center">
  <a href="https://github.com/anomalyco/blood"><img src="https://img.shields.io/badge/Blood-0.0.28-dc2626?style=flat-square" alt="Blood 0.0.28" /></a>
  <img src="https://img.shields.io/badge/core-caps%3A%20%5B%5D-dc2626?style=flat-square" alt="caps: [] core" />
  <a href="#verification--performance-scorecard"><img src="https://img.shields.io/badge/mutants-91.90%25-238636?style=flat-square" alt="Mutation kill rate 91.90%" /></a>
  <a href="#0-import-webassembly"><img src="https://img.shields.io/badge/WASM-64.2%20KiB%20%C2%B7%200%20imports-161b22?style=flat-square" alt="64.2 KiB 0-import WASM" /></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-1f6feb?style=flat-square" alt="MIT OR Apache-2.0" /></a>
</p>

<p align="center">
  <a href="#benchmarks-vs-rust--o3">Rust -O3 Benchmarks</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#0-import-webassembly">0-Import WASM</a> ·
  <a href="#architecture--capability-boundary">Architecture</a> ·
  <a href="#verification--performance-scorecard">Scorecard</a> ·
  <a href="https://github.com/blood-finance">Blood Finance Org</a>
</p>

<p align="center">
  <img src="assets/demo.gif" alt="Live terminal demo: blood-amm multi-tick CLMM swap, Curve StableSwap 3-pool exchange, 0-import WASM verification, and Rust -O3 parity" width="100%" />
</p>

> [!WARNING]
> **Pre-alpha / unaudited.** Built on pre-alpha `anomalyco/blood` (`v0.0.28`). Not audited and not intended for production mainnet pools or real-money settlement — use synthetic pools and test vectors only.

## Benchmarks vs Rust `-O3`

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/bench-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="assets/bench-light.svg" />
    <img src="assets/bench-dark.svg" alt="blood-amm -O3 vs rustc 1.100.1 -O3 benchmarks on Apple M4 Max" width="100%" />
  </picture>
</p>

Every cross-language benchmark runs **strict 1:1 algorithms** (identical 4×64-bit `U256` / 8×64-bit `U512` Knuth Algorithm D arithmetic, identical Q64.96 `TickMath`, identical 7-band CLMM swap, and identical 3-coin StableSwap Newton-Raphson solver) and asserts **bit-for-bit `MATCH`** on golden outputs before reporting timings (Apple M4 Max, `macos-arm64`, reproducible via `./bench/compare/run.sh`):

| Workload | `blood-amm` (`Blood 0.0.28 -O3`) | Rust (`rustc 1.100.1 -O3`, `lto=fat`, `cpu=native`) | Ratio (`b/r`) | Parity |
| :--- | ---: | ---: | ---: | :---: |
| `clmm_multi_tick_swap` (7 LP bands, 5 ticks crossed) | **1,348 ns** | 1,814 ns | **0.74× (Blood faster)** | MATCH |
| `stableswap_3pool_exchange` (3-coin Newton-Raphson, `A = 200`) | 1,524 ns | **1,432 ns** | 1.06× | MATCH |
| `tick_math_roundtrip_100` (100× Q64.96 `tick ↔ sqrtPriceX96`) | 17.26 µs | **15.10 µs** | 1.14× | MATCH |
| `router_3hop_swap` (CLMM → StableSwap 3-pool → CLMM) | **3.23 µs** (`1.9 MiB` RSS) | — | Blood-only | PASS |

<details>
<summary><strong>Honest benchmark methodology &amp; parity verification</strong></summary>

- **Zero algorithmic shortcuts:** Both `blood-amm` and `bench/compare/rust_amm` execute the exact same 256/512-bit integer arithmetic with zero floating-point operations and verify bit-for-bit output equality against golden digests (`tick_math_roundtrip_100`, `clmm_multi_tick_swap`: `amount_out=504760118`, `fee=1644159`, `sqrt_price=4295128740`, `tick=-887272`, `ticks_crossed=5`; `stableswap_3pool_exchange`: `dy=149927225932417655884`, `fee=59994888328298382`, `D=3000030000322761509572`).
- **Rust compiler flags:** `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `RUSTFLAGS="-C target-cpu=native"` (`rustc 1.100.1`).
- **Honest trade-off:** `blood-amm` beats `rustc -O3` by **26%** (`0.74×`) on the multi-tick CLMM swap loop, while `rustc -O3` is ~6% faster on `stableswap_3pool_exchange` (`1.06×`) and ~14% faster on tight `tick_math_roundtrip_100` bit-shifts (`1.14×`).

</details>

## Quickstart

### Use in your Blood project

Add the `caps: []` `blood_amm` library to your `package.blood`:

```blood
deps: [
    Dep {
        name: "blood_amm"
        source: .Git {
            url: "https://github.com/blood-finance/blood-amm"
            tag: "v0.1.0"
        }
        caps: []
    }
]
```

```sh
blood pkg lock && blood map blood_amm
```

### 1. Run tests, sanitizers, fuzzers, and the Rust `-O3` parity harness

```sh
git clone https://github.com/blood-finance/blood-amm && cd blood-amm
blood check --all-errors
blood lint
blood test --release --engine native
./bench/compare/run.sh
```

### 2. Embed the `caps: []` CLMM, StableSwap, and Multi-Hop Router in Blood

```blood
namespace demo

pub fn run_amm_demo() -> blood_u256.U256 fails { blood_amm.Error } {
    // 1. Uniswap v3-style Concentrated Liquidity pool (0.30% fee, tick spacing 60)
    let clmm = blood_amm.ClmmPool.new_with_tokens(blood_amm.FeeTier.Bps30, 500u32, 1, 2)?
    clmm.initialize(blood_amm.Q96)?
    let _mint = clmm.mint(1, -600i32, 600i32, blood_u256.U256.from_u64(5_000_000_000))?
    let _proof = clmm.verify_conservation()?

    // 2. Curve 3-coin StableSwap pool (A = 200, 4 bps fee, 50% admin share)
    let stable = blood_amm.StableSwapPool.new_with_tokens(
        blood_amm.StableSwapConfig { coin_count: 3, amp: 200, fee_pips: 400u32, admin_fee_bps: 5_000u32 },
        [2, 3, 4],
    )?
    let bal = blood_u256.U256.from_u64(50_000_000_000)
    let _lp = stable.add_liquidity([bal, bal, bal], blood_u256.ZERO)?

    // 3. Atomic mixed multi-hop route: Token 1 --(CLMM)--> Token 2 --(StableSwap)--> Token 4
    let router = blood_amm.Router.new()
    let id_clmm = router.add_clmm_pool(move clmm)
    let id_stable = router.add_stable_pool(move stable)
    let hops: [blood_amm.RouteHop; 2] = [
        blood_amm.RouteHop {
            kind: blood_amm.HopKind.Clmm, pool_id: id_clmm,
            zero_for_one: true, sqrt_price_limit_x96: blood_u256.ZERO, coin_in: 0, coin_out: 0,
        },
        blood_amm.RouteHop {
            kind: blood_amm.HopKind.StableSwap, pool_id: id_stable,
            zero_for_one: false, sqrt_price_limit_x96: blood_u256.ZERO, coin_in: 0, coin_out: 2,
        },
    ]
    let res = router.execute_route(hops, blood_u256.U256.from_u64(1_000_000), blood_u256.ONE)?
    res.amount_out
}
```

> Star `blood-amm` if zero-capability, deterministic AMM math in Blood interests you.

## 0-Import WebAssembly

The `wasm/` workspace package (`blood_amm_wasm`, `caps: []`) compiles the exact same CLMM, TickMath, and StableSwap engine to a **64.2 KiB (`65,744` bytes)** standalone `wasm32-unknown-unknown` binary with **zero host imports** (`WebAssembly.Module.imports(mod) === []`):

```sh
BLOOD_WASM_LD=/path/to/wasm-ld \
  blood build blood_amm_wasm --target wasm32-unknown-unknown --emit cdylib --opt z --lto full -o wasm/blood-amm.wasm
```

```js
// Run in Node.js or any browser with an empty import object {}
const fs = require("fs");
const mod = new WebAssembly.Module(fs.readFileSync("wasm/blood-amm.wasm"));
console.log(WebAssembly.Module.imports(mod)); // []  <-- ZERO HOST IMPORTS
const inst = new WebAssembly.Instance(mod, {});
inst.exports.__wasm_call_ctors?.();
// Exported C-ABI entrypoints:
//   wasm_tick_to_sqrt_price(tick, out_limbs)
//   wasm_sqrt_price_to_tick(w0, w1, w2, w3, out_tick)
//   wasm_clmm_quote_swap(..., out_buf, out_len)
//   wasm_stableswap_quote(..., out_buf, out_len)
```

All WASM entrypoints return explicit `u32` status codes (`0 = STATUS_OK`, `1..8 = typed AMM/buffer errors`) and emit deterministic UTF-8 JSON quotes with `conservation_ok: true` directly into caller-provided linear memory buffers.

## Architecture & Capability Boundary

```text
blood-amm workspace (Blood 0.0.28 · zero floats · zero FFI · 100% caps: [])
├─ blood_amm (root package · caps: [])           ← compile-time proof: zero .Net, .Fs, .Env, .Clock, .Stdio
│  ├─ tick_math.blood        Exact Uniswap v3 Q64.96 TickMath ([-887272, 887272], bit-decomposition & log2)
│  ├─ sqrt_price_math.blood  512-bit FullMath (mul_div / mul_div_rounding_up), SqrtPriceMath & SwapMath
│  ├─ clmm.blood             ClmmPool: 4 fee tiers, O(log N) tick index, Q128.128 fee growth, verify_conservation()
│  ├─ stableswap.blood       StableSwapPool (2/3 coins): exact U512 Newton-Raphson get_D/get_y, sorted divisors
│  ├─ router.blood           Mixed CLMM + StableSwap multi-hop Router with deep-clone atomic execute_route()
│  ├─ types.blood            Typed Error enum, FeeTier, SignedLiquidity, Position, SwapResult, Conservation proofs
│  └─ dep (caps: [])         jackrdye/blood-u256@v0.1.0 (exact 256/512-bit Knuth D arithmetic)
└─ wasm/ (blood_amm_wasm · caps: [])             ← 64.2 KiB (65,744 B) 0-import wasm32-unknown-unknown cdylib
```

### Engine Coverage Matrix

| Component | Mathematical Invariants | Precision & Rounding |
| :--- | :--- | :--- |
| **`TickMath`** | Bijective `[-887272, 887272]` tick ↔ `sqrtPriceX96` bounds (`MIN_SQRT_RATIO..MAX_SQRT_RATIO`) | Exact Q64.96 (`U256`/`U512`), zero floats |
| **`SqrtPriceMath` & `SwapMath`** | Exact `amount0`/`amount1` deltas, `compute_swap_step` ExactIn & ExactOut | Pool-favorable rounding (`mul_div_rounding_up` on inputs, floor on outputs) |
| **`ClmmPool`** | `Bps1`/`Bps5`/`Bps30`/`Bps100` tiers, protocol fees (`<= 25%`), multi-tick crossing, `verify_conservation()` | Q128.128 `fee_growth_global` / `outside` / `inside`, signed 128-bit `liquidity_net` |
| **`StableSwapPool`** | 2-coin & 3-coin Curve invariant `A·nⁿΣxᵢ + D = A·D·nⁿ + Dⁿ⁺¹/(nⁿ∏xᵢ)`, `D_after >= D_before` | Pure `U256`/`U512` Newton-Raphson (`<= 255` iters, `|Δ| <= 1`), permutation-invariant |
| **`Router`** | Arbitrary mixed CLMM + StableSwap hops, token-graph validation, zero partial-fill drops | Side-effect-free `quote_route`, all-or-nothing staged `execute_route` |

## Verification & Performance Scorecard

Verified on Apple M4 Max (`macos-arm64`, Blood `0.0.28 #43475fb3`):

| Axis | Verified Status (`Blood 0.0.28 #43475fb3`, Apple M4 Max) |
| :--- | :--- |
| **Capability Isolation** | Root `blood_amm` & `wasm/` (`blood_amm_wasm`): **`caps: []`** · dep [`jackrdye/blood-u256@v0.1.0`](https://github.com/jackrdye/blood-u256): **`caps: []`** · zero floats · zero host FFI |
| **Checks & Sanitizers** | `blood check --all-errors` · **`0` lint findings** (`{"lexicon": true}`) · **`62 / 62` tests PASSED** across VM, `-O3` native, `--guard=underflow`, and `--asan` |
| **Timed VM Fuzzing** | `blood test --fuzz` — **`0` failures** across **3 fuzz targets** (**`7,269`** fuzz cases total) |
| **Mutation Testing** | [`blood-mutants`](https://github.com/jackrdye/blood-mutants): **`91.90%`** killed (**`329 / 358`**, **`0` unviable**, **`0` timeouts**) |
| **Rust `-O3` Parity** | **3 / 3** cross-language workloads bit-for-bit `MATCH` vs `rustc 1.100.1 -O3 lto=fat cpu=native` · `clmm_multi_tick_swap`: **1,348 ns** (**0.74× — Blood faster**) · `stableswap_3pool_exchange`: **1,524 ns** (`1.06×`) · `tick_math_roundtrip_100`: **17.26 µs** (`1.14×`) · `router_3hop_swap`: **3.23 µs** (`1.9 MiB` RSS) |
| **0-Import WASM Footprint** | `wasm/blood-amm.wasm` (`--opt z --lto full`): **`65,744` bytes (`64.2 KiB`)** · **`0` host imports** (`WebAssembly.Module.imports(mod) === []`) |

```sh
blood check --all-errors
blood lint
blood test
blood test --release --engine native
blood test --release --guard=underflow
blood test --release --asan
blood test --fuzz 5s
./bench/compare/run.sh
```

## Contributing & Security

See [AGENTS.md](AGENTS.md) (for coding agents & fast repo orientation), [CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md). Concrete failing swap sequences, rounding edge cases, or invariant-violation reproducers are the highest-value contributions.

## License

Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)).
