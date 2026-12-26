# Salva Rattle Optimization Flow Ledger

Complete decision log, policy gates, proof verdicts, compatibility/accuracy comparisons, planted-bug checks, cost audit, and interleaved pinned CPU-0 benchmarks for `dimforge/salva` (`src/geometry/hgrid.rs`).

## 1. Upstream Policy & Integration Gates (`rattlecage-pr` §1)

| Gate | Finding |
|---|---|
| **Upstream & base** | `dimforge/salva`, base branch `master` @ `34eda88e559248f21e4dbbb5894a7df997d16fb3` |
| **Fork** | `offlineartisan/salva` (`origin`) |
| **Effective license** | **Apache-2.0** (root `LICENSE`, `build/*/Cargo.toml`); zero copyleft files or optional GPL flags. `rattle-opt` stays local per sprint policy. |
| **AI policy** | None stated (no AI restriction in repo, `README.md`, or `.github/`). Standard AI disclosure included in PR body. |
| **Issue-first / template** | No issue-first rule; no `.github/PULL_REQUEST_TEMPLATE.md`. |
| **Required gates** | `cargo fmt -- --check`, `RUSTFLAGS="-D warnings"`, `cargo test` across `salva2d`, `salva2d-f64`, `salva3d`, `salva3d-f64`, `--features parallel`, `cargo clippy`, `wasm32-unknown-unknown` build. |
| **Open/recent PR overlap** | Zero open or recent PRs touch `src/geometry/hgrid.rs` (PR `#71` touches `src/geometry/mod.rs` and `src/integrations/rapier/fluids_pipeline.rs`). |
| **Host & toolchain** | Linux `7.3.6-11-omarchy` x86-64, `AMD Ryzen 9 7900X3D 12-Core Processor`, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`, Bazel `8.4.2`. |

## 2. `jev_proof_match` & `@rattle_dsp_proofs//dsp_core` Reuse

- Scout dossier: `jev_family = cellhash_grid`, `jev_coverage = 1.56`, `jev_headroom = 2.45`.
- Direct invocation of `jev_proof_match.py match src/geometry/hgrid.rs` printed `failed to locate body for pub fn load_f64x4 in /home/offlineartisan/rattle/proofs/dsp_core/src/lib.rt`; inspected `@rattle_dsp_proofs//dsp_core` directly per `rattlecage/SKILL.md` §2.2.
- Reused directly from `@rattle_dsp_proofs//dsp_core` with **0 duplicated declarations**:
  - Kernels: `clamp_axis_u32`, `load_f64x4`, `store_u32x8`
  - Specs: `axis_bin`, `magic52_64`, `lane_f64`, `clane_f64`, `zero64`
  - Lemmas: `Canon::{add-canon-l, canon, le_canon_l, le_canon_r, mul-canon-l}`, `SimdLanes::{get_or-map-lt, splat_lane_eq}`, `SimdLanes64::{elem_lane_f64, simd_add64_cr, simd_le64, simd_mul64_cr, simd_op64, simd_select64}`.

## 3. Rattle Proof & Verification Verdict (`rattle_opt/`)

- **Crates proved (`#![total]`, `proved = True`, 0 axioms):**
  - `@rattle_dsp_proofs//dsp_core:dsp_core_test` — PASSED
  - `//base:salva_base` / `//base:salva_base_test` — PASSED (`quantify_axis_batch_base`, `quantify_3d_batch_base`)
  - `//opt:salva_opt` / `//opt:salva_opt_test` — PASSED (`clamp_axis_f64x4`, `quantify_axis_batch_opt`, `quantify_3d_batch_opt`, exact lane-for-lane equality with `dsp_core::specs.axis_bin`)
  - `//:salva_bridge` + `//:libsalva_rattle.so` — BUILT (`o3 = True, whole_program = True`)
- **Axiom audit:** `0` axioms (`axiom`, `postulate`, `sorry`, `admit`) across `rattle_opt/` and `/home/offlineartisan/rattle/proofs/dsp_core/`.
- **Duplicate scan:** `dup_scan.py --min 2 --extra rattle_opt` reported **0 duplicates**.
- **Codegen audit (`objdump -d build/libsalva_rattle.so`):**
  - AVX2 hot loop emits `vsubpd`, `vmulpd`, `vroundpd $0x9`, `vaddpd`.
  - `0` `ud2` instructions inside any kernel (only 2 `ud2` in the entire `.so`, inside runtime `_overflow` and `_panic` stubs).
- **Rattle planted-bug checks:**
  1. `scaled.floor()` -> `scaled.ceil()` in `clamp_axis_f64x4`: **REJECTED** by Rattle theorem checker (`//opt:salva_opt_test` failed to build).
  2. Magic constant `4503599627370496.0_f64` -> `4503599627370497.0_f64`: **REJECTED** by Rattle theorem checker.
- **Direct FFI parity:**
  - C ABI header (`include/salva_rattle.h` compiled with `cc -O3 -std=c11 -fno-fast-math -ffp-contract=off -Wall -Wextra -Werror`): `C_HEADER_PARITY_PASS: 19/19 exact`.
  - Rust FFI (`rattle_opt/harness` linking `libsalva_rattle.so` against `salva3d-f64::geometry::HGrid::key`): `PARITY_PASS: 0 differences across rattle-base, rattle-opt, and salva3d-f64 HGrid::key (n=10003 + edge suite)`.

## 4. Optimization Triage & Native Backport (`perf/hgrid-inv-cell-width` @ `583545e`)

- **Bucket A (backported to `src/geometry/hgrid.rs`, zero Rattle dependencies):**
  1. Cache `inv_cell_width = (1.0 as Real) / cell_width` on `HGrid<T>` (replacing per-coordinate FP division `e / cell_width` in `quantify` with `e * inv_cell_width`). Keep exact `value / cell_width` in `quantify_ceil` so integer-multiple radii like `3 * 0.29_f32` or `7 * 0.1_f64` do not overshoot by +1 cell.
  2. Replace `na::try_convert::<Real, f64>((value / cell_width).floor()).unwrap() as i64` with branchless IEEE-754 signed magic-`2^52` (`MAGIC = 1.5 * 2^52 = 6755399441055744.0`, `FAST_BOUND = 2^50`) `floor_to_i64` / `ceil_to_i64` with exact `.floor() as i64` / `.ceil() as i64` fallback outside `|scaled| < 2^50`.
  3. Manual `PartialEq` comparing `cell_width` and `cells` so `HGrid::new(0.0) == HGrid::new(-0.0)` preserves upstream equality semantics.
- **Bucket B (Rattle-only, not forced into Salva):**
  - 8-wide SoA AVX2 `2 × f64x4` + `store_u32x8` clamped batch kernel (Salva's public `HGrid::key(&self, &Vector<Real>) -> Vector<i64>` takes single AoS vectors and supports arbitrary signed `i64` cell coordinates).

## 5. Compatibility, Accuracy & Exhaustive Verification

- **Exhaustive `floor_to_i64` verification across all `2^32` (4,294,967,296) IEEE-754 `f32` bit patterns:** `0` differences vs `x.floor() as i64`.
- **Two-reference comparison (`55,001` coordinates per `cell_width`: `5,001` exact multiples `k * cell_width` for `k ∈ [-2500, 2500]` + `50,000` uniform pseudo-random values in `[-10, 10]`):**

| Precision | `cell_width` | Diffs vs upstream `floor(v / w)` | Upstream errors vs exact `ℚ` `floor(v / w)` | Backport errors vs exact `ℚ` `floor(v / w)` | Max cell diff vs upstream |
|---|---|---|---|---|---|
| `f32` | `0.125`, `0.25` (pow2) | **0** / 55,001 | 0 | 0 | 0 |
| `f32` | `0.1`, `0.05`, `0.025` | **0** / 55,001 | 2,182–2,183 | 2,182–2,183 | 0 |
| `f32` | `0.3` | 441 / 55,001 (exact boundary multiples only) | 2,208 | **2,039** (169 closer to exact `ℚ`) | ±1 |
| `f32` | `0.07` | 82 / 55,001 (exact boundary multiples only) | 2,298 | **2,296** (2 closer to exact `ℚ`) | ±1 |
| `f64` | `0.125`, `0.25` (pow2) | **0** / 55,001 | 0 | 0 | 0 |
| `f64` | `0.3` | **0** / 55,001 | 2,215 | 2,215 | 0 |
| `f64` | `0.1`, `0.05`, `0.025` | 405 / 55,001 (exact boundary multiples only) | 2,180 | **1,971** (209 closer to exact `ℚ`) | ±1 |
| `f64` | `0.07` | 304 / 55,001 (exact boundary multiples only) | 2,269 | **2,059** (210 closer to exact `ℚ`) | ±1 |

- On all `50,000` pseudo-random non-boundary coordinates, there were `0` differences across all tested `cell_width` values; every difference occurs solely on exact boundary multiples `k * cell_width` where `1 ULP` of `1 / cell_width` flips `k` to `k - 1` or vice versa, and `salva::geometry::compute_contacts` scans the full `[-1, 0, +1]^DIM` halo with exact distance filtering `||p_i - p_j|| <= h`.

## 6. Native Planted-Bug Checks (`src/geometry/hgrid.rs`)

| Mutation | Caught by |
|---|---|
| PB1: `inv_cell_width = cell_width` (missing reciprocal) | `key_matches_division_for_power_of_two_and_negative_coords`, `insert_lookup_and_neighbor_cells_exact_radius` (FAILED) |
| PB2: Drop `- i64::from(scaled < rounded_f)` negative-floor adjustment | `floor_and_ceil_to_i64_match_std_across_boundaries`, `key_matches_division_for_power_of_two_and_negative_coords` (FAILED) |
| PB3: Corrupt `MAGIC_BITS` (`0x4338...0000` -> `0x4338...0001`) | `floor_and_ceil_to_i64_match_std_across_boundaries`, `key_matches_division_for_power_of_two_and_negative_coords`, `insert_lookup_and_neighbor_cells_exact_radius` (FAILED) |
| PB4: Replace `value / cell_width` with `value * (1.0 / cell_width)` in `quantify_ceil` | `insert_lookup_and_neighbor_cells_exact_radius` FAILED on BOTH `salva3d` (`k = 3, cw = 0.29_f32`) AND `salva3d-f64` (`k = 7, cw = 0.1_f64`) |

## 7. Multi-Target Verification Matrix

| Target / Suite | Status | Notes |
|---|---|---|
| `salva3d` (`dim3`, `f32`, release, `-D warnings`) | **Run — PASS (5/5)** | Default 3D crate |
| `salva3d-f64` (`dim3`, `f64`, release, `-D warnings`) | **Run — PASS (5/5)** | 3D f64 crate |
| `salva2d` (`dim2`, `f32`, release, `-D warnings`) | **Run — PASS (6/6)** | Default 2D crate |
| `salva2d-f64` (`dim2`, `f64`, release, `-D warnings`) | **Run — PASS (6/6)** | 2D f64 crate |
| `salva2d`, `salva3d` `--features parallel` (`-D warnings`) | **Run — PASS** | Rayon parallel feature |
| `cargo fmt -- --check` | **Run — PASS** | Zero formatting diffs |
| `cargo clippy` (all 4 crates) | **Run — PASS** | Zero warnings in `src/geometry/hgrid.rs` |
| `wasm32-unknown-unknown` (`salva2d`, `salva3d`, release) | **Compiled only — PASS** | Not executed in browser |
| `aarch64-unknown-linux-musl` (`salva3d`, release) | **Compiled only — PASS** | Not timed on ARM hardware |

## 8. Interleaved Pinned CPU-0 Benchmark Results (`rattle_opt/scripts/bench.sh`)

- **Machine:** `AMD Ryzen 9 7900X3D 12-Core Processor`, Linux `7.3.6-11-omarchy` x86-64, pinned `taskset -c 0`.
- **Compiler & flags:** `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo build --release` (default x86-64 baseline target, no `-C target-cpu=native`).
- **Protocol:** 30 interleaved rounds after warm-up (alternating `base`/`opt` order every round within one binary to eliminate turbo/frequency drift). Checksum equality `chk_eq=true` on every cell.

| Workload | Crate / Arm | `cell_width` | Upstream median (µs) | Optimized median (µs) | Paired median speedup |
|---|---|---|---:|---:|---:|
| `HGrid::key` × 100k | `salva3d` (`f32`, default) | `0.125` (pow2) | 649.24 | 267.44 | **2.44×** |
| `HGrid::key` × 100k | `salva3d` (`f32`, default) | `0.05` (non-pow2) | 591.85 | 267.14 | **2.23×** |
| `HGrid::key` × 100k | `salva3d-f64` (`f64`) | `0.125` (pow2) | 688.94 | 251.19 | **2.76×** |
| `HGrid::key` × 100k | `salva3d-f64` (`f64`) | `0.05` (non-pow2) | 629.73 | 256.46 | **2.49×** |
| `HGrid::key` × 100k | `salva2d` (`f32`) | `0.125` (pow2) | 448.03 | 176.91 | **2.53×** |
| `HGrid::key` × 100k | `salva2d` (`f32`) | `0.05` (non-pow2) | 414.12 | 173.94 | **2.38×** |
| `HGrid::key` × 100k | `salva2d-f64` (`f64`) | `0.125` (pow2) | 454.70 | 167.61 | **2.72×** |
| `HGrid::key` × 100k | `salva2d-f64` (`f64`) | `0.05` (non-pow2) | 420.53 | 164.24 | **2.57×** |
| `HGrid::key` × 1k (L1 hot) | `salva3d` (`f32`) | `0.125` / `0.05` | 6.07 / 5.91 | 2.75 / 2.75 | **2.22× / 2.15×** |
| `HGrid::key` × 1k (L1 hot) | `salva3d-f64` (`f64`) | `0.125` / `0.05` | 6.08 / 6.12 | 2.56 / 2.53 | **2.40× / 2.41×** |
| `HGrid::key` × 1k (L1 hot) | `salva2d` (`f32`) | `0.125` / `0.05` | 4.30 / 4.15 | 1.82 / 1.79 | **2.35× / 2.31×** |
| `HGrid::key` × 1k (L1 hot) | `salva2d-f64` (`f64`) | `0.125` / `0.05` | 4.09 / 4.11 | 1.69 / 1.69 | **2.41× / 2.43×** |
| `insert_fluids_to_grid` (101,568 SPH block) | `salva3d` (`f32`) | `0.125` / `0.1` | 12,004.43 / 14,798.70 | 11,314.07 / 12,156.57 | **1.06× / 1.19×** |
| `insert_fluids_to_grid` (101,568 SPH block) | `salva3d-f64` (`f64`) | `0.125` / `0.1` | 12,071.39 / 14,196.66 | 11,269.60 / 12,223.23 | **1.16× / 1.09×** |
| Rattle FFI SoA 3D × 100k (`f64`, reference ceiling) | `rattle-base` vs `rattle-opt` (AVX2) | `0.125` / `0.05` | 82.85 / 79.15 (`base`) | 74.09 / 73.61 (`opt`) | **1.07× / 1.07×** (`9.30×` vs upstream `salva3d-f64`) |

## 9. Complete Cost Audit (`salva3d` minimal linked release binary)

| Cost metric | Upstream (`upstream/master`) | Backport (`perf/hgrid-inv-cell-width`) | Delta |
|---|---:|---:|---:|
| Linked `.text` (`size`) | 324,871 B | 325,484 B | `+613 B` |
| Linked `.data` (`size`) | 12,568 B | 12,568 B | `0 B` |
| External `floor`/`ceil`/`fmod` helpers (`nm -u`) | none | none | `0` new helpers |
| `HGrid<T>` struct size | `HashMap + Real` | `HashMap + 2 * Real` | `+4 B` (`f32`) / `+8 B` (`f64`) |
| Stack scratch | 0 B | 0 B | `0 B` |
| Code diff (`git diff --stat`) | — | `src/geometry/hgrid.rs`: `+219 / -9` (74 impl/docs, 145 tests) | 1 file |

## 10. End-to-End Check Script

- `rattle_opt/scripts/check.sh perf/hgrid-inv-cell-width`: **PASSED (`exit 0`)**.
