#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
RATTLE_DIR="${REPO_ROOT}/rattle_opt"
DISK_CACHE="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}"
TOPIC_BRANCH="${1:-perf/hgrid-inv-cell-width}"
SCRATCH="${HOME}/scratch/salva-check-$$"

cleanup() {
    rm -rf "${SCRATCH}"
}
trap cleanup EXIT

echo "=== 1. Rattle proofs, tests, and shared library build ==="
(
    cd "${RATTLE_DIR}"
    bazel test --override_module=rattle="${RATTLE_DSP:-$HOME/rattle}/rattle" --override_module=rattle_dsp_proofs="${RATTLE_DSP:-$HOME/rattle}/proofs" --disk_cache="${DISK_CACHE}" --nocache_test_results \
        @rattle_dsp_proofs//dsp_core:dsp_core_test //base/... //opt/...
    bazel build --override_module=rattle="${RATTLE_DSP:-$HOME/rattle}/rattle" --override_module=rattle_dsp_proofs="${RATTLE_DSP:-$HOME/rattle}/proofs" --disk_cache="${DISK_CACHE}" //:salva_bridge //:libsalva_rattle.so
    mkdir -p build
    cp -f bazel-bin/libsalva_rattle.so build/
    bazel shutdown
)

echo "=== 2. Zero-axiom check & dsp_core duplicate scan ==="
if grep -rnE '^\s*(pub\s+)?(axiom|postulate)\b|\b(sorry|admit)\b' \
    "${RATTLE_DIR}/base" "${RATTLE_DIR}/opt" "${RATTLE_DIR}/src" "${RATTLE_DIR}/proofs" \
    ${RATTLE_DSP:-$HOME/rattle}/proofs/dsp_core; then
    echo "FAIL: axiom/sorry/admit found"
    exit 1
fi
echo "PASS: 0 axioms"

DUP_OUT="$(python3 ${RATTLE_DSP:-$HOME/rattle}/docs/dsp/tools/dup_scan.py --min 2 --extra "${RATTLE_DIR}")"
echo "${DUP_OUT}"
if echo "${DUP_OUT}" | grep -q "salva"; then
    echo "FAIL: duplicate declaration detected in salva rattle_opt"
    exit 1
fi
echo "PASS: 0 dsp_core duplicates"

echo "=== 3. Direct C ABI header parity check ==="
cc -O3 -std=c11 -fno-fast-math -ffp-contract=off -Wall -Wextra -Werror \
    -I"${RATTLE_DIR}/include" "${RATTLE_DIR}/harness/test_c_header.c" \
    -L"${RATTLE_DIR}/build" -Wl,-rpath,"${RATTLE_DIR}/build" -lsalva_rattle -lm \
    -o "${SCRATCH}_test_c_header"
"${SCRATCH}_test_c_header"
rm -f "${SCRATCH}_test_c_header"

echo "=== 4. Clean topic branch (${TOPIC_BRANCH}) leak check, tests, clippy, fmt, cross-compile ==="
if git -C "${REPO_ROOT}" ls-tree -r --name-only "${TOPIC_BRANCH}" | grep -qE '^rattle_opt/|\.rt$|\.antt$|MODULE\.bazel|BUILD\.bazel'; then
    echo "FAIL: Rattle/Bazel file leaked onto ${TOPIC_BRANCH}"
    exit 1
fi
echo "PASS: zero Rattle/Bazel leakage on ${TOPIC_BRANCH}"

mkdir -p "${SCRATCH}/topic" "${SCRATCH}/target" "${SCRATCH}/harness"
git -C "${REPO_ROOT}" archive "${TOPIC_BRANCH}" | tar -x -C "${SCRATCH}/topic"

(
    cd "${SCRATCH}/topic"
    cargo fmt -- --check
    CARGO_TARGET_DIR="${SCRATCH}/target" RUSTFLAGS="-D warnings" \
        cargo test --release -p salva2d -p salva2d-f64 -p salva3d -p salva3d-f64 --lib
    CARGO_TARGET_DIR="${SCRATCH}/target" RUSTFLAGS="-D warnings" \
        cargo test -p salva2d -p salva3d --features parallel --lib
    CARGO_TARGET_DIR="${SCRATCH}/target" \
        cargo clippy -p salva2d -p salva2d-f64 -p salva3d -p salva3d-f64 --lib --all-targets 2>&1 \
        | tee "${SCRATCH}/clippy.log" >/dev/null
    if grep -q "hgrid\.rs" "${SCRATCH}/clippy.log"; then
        echo "FAIL: clippy warning in src/geometry/hgrid.rs"
        grep -C 3 "hgrid\.rs" "${SCRATCH}/clippy.log"
        exit 1
    fi
    echo "PASS: 0 clippy warnings in src/geometry/hgrid.rs"
    CARGO_TARGET_DIR="${SCRATCH}/target" \
        cargo build --release -p salva2d -p salva3d --target wasm32-unknown-unknown
    CARGO_TARGET_DIR="${SCRATCH}/target" \
        cargo build --release -p salva3d --target aarch64-unknown-linux-musl
)

echo "=== 5. Direct Rust FFI parity check (${TOPIC_BRANCH} vs libsalva_rattle.so) ==="
cp -r "${RATTLE_DIR}/harness/"* "${SCRATCH}/harness/"
sed -i "s|../../build/|${SCRATCH}/topic/build/|g" "${SCRATCH}/harness/Cargo.toml"
SALVA_RATTLE_LIB_DIR="${RATTLE_DIR}/build" CARGO_TARGET_DIR="${SCRATCH}/target_harness" \
    cargo run --release --manifest-path "${SCRATCH}/harness/Cargo.toml" -- parity

echo "ALL CHECKS PASSED (exit 0)"
