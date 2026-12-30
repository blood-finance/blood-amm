#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$HOME/.blood/bin:$PATH"
BLOOD_BIN="${BLOOD_BIN:-$HOME/.blood/bin/blood}"
TMP_BLOOD_OUT="/tmp/blood-amm-bench-out-$$.txt"
TMP_RUST_OUT="/tmp/rust-amm-bench-out-$$.txt"
trap 'rm -f "${TMP_BLOOD_OUT}" "${TMP_RUST_OUT}"' EXIT

echo "=== Environment ==="
sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m
"${BLOOD_BIN}" --version
rustc --version

echo ""
echo "=== Verifying Blood -O3 Golden Parity Outputs ==="
(cd "${REPO_ROOT}" && "${BLOOD_BIN}" test blood_amm.bench_compare_golden_outputs --release --engine native)

echo ""
echo "=== Running Blood (-O3) ==="
(cd "${REPO_ROOT}" && "${BLOOD_BIN}" bench --samples 10 --min-ms 150) | tee "${TMP_BLOOD_OUT}"

echo ""
echo "=== Building & Running Rust (-O3, lto=fat, codegen-units=1, target-cpu=native) ==="
(cd "${SCRIPT_DIR}/rust_amm" && RUSTFLAGS="-C target-cpu=native" cargo build --release --quiet)
(cd "${SCRIPT_DIR}/rust_amm" && RUSTFLAGS="-C target-cpu=native" cargo run --release --quiet) | tee "${TMP_RUST_OUT}"

echo ""
echo "=== Apples-to-Apples Parity & Latency Comparison ==="
python3 - "${TMP_BLOOD_OUT}" "${TMP_RUST_OUT}" <<'PYEOF'
import re, sys

GOLDEN = {
    "tick_math_roundtrip_100": "13998085567799041497",
    "clmm_multi_tick_swap": "504760118:1644159:4295128740:-887272:5",
    "stableswap_3pool_exchange": "149927225932417655884:59994888328298382:3000030000322761509572",
}

blood = {}
bpat = re.compile(r"^blood_amm\.bench_(\S+)\s+([0-9.]+)\s+([0-9.]+)")
with open(sys.argv[1]) as f:
    for line in f:
        m = bpat.match(line.strip())
        if m:
            blood[m.group(1)] = float(m.group(2))

rust = {}
rpat = re.compile(r"^BENCH\s+(\S+)\s+(\d+)\s+ns\s+\|\s+out=(\S+)")
with open(sys.argv[2]) as f:
    for line in f:
        m = rpat.match(line.strip())
        if m:
            rust[m.group(1)] = {"ns": float(m.group(2)), "out": m.group(3)}

order = ["tick_math_roundtrip_100", "clmm_multi_tick_swap", "stableswap_3pool_exchange"]
print(f"{'Workload':<28} {'Blood -O3 (ns)':>15} {'Rust -O3 (ns)':>15} {'ratio (b/r)':>12} {'parity':>8}")
print("-" * 82)
all_ok = True
for name in order:
    b_ns = blood[name]
    r_ns = rust[name]["ns"]
    ok = rust[name]["out"] == GOLDEN[name]
    all_ok = all_ok and ok
    ratio = b_ns / r_ns if r_ns > 0 else float("inf")
    print(f"{name:<28} {b_ns:>15.1f} {r_ns:>15.1f} {ratio:>11.2f}x {'MATCH' if ok else 'DIFF':>8}")
    if not ok:
        print(f"  MISMATCH {name}: rust={rust[name]['out']} expected={GOLDEN[name]}", file=sys.stderr)

if not all_ok:
    sys.exit(1)
print("\nALL 3 WORKLOADS BIT-FOR-BIT IDENTICAL (TickMath, CLMM multi-tick swap, StableSwap 3-pool).")
PYEOF
