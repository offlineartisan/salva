> **AI disclosure:** AI agents wrote this patch, its tests and this description, working under my direction.

Fluid simulations using `HGrid` compute spatial-hash keys 2.15× to 2.76× faster. On a 101k-particle 3D fluid block, `insert_fluids_to_grid` runs 1.06× to 1.19× faster.

## What users get

Measurements ran on an AMD Ryzen 9 7900X3D (Linux x86-64, pinned CPU-0 via `taskset -c 0`). We built with `rustc 1.100.1` and default `cargo build --release` flags. Each row reports the median of 30 interleaved paired rounds against `master` (`34eda88`):

| Workload | Crate | `cell_width` | Before (µs) | After (µs) | Speedup |
|---|---|---|---:|---:|---:|
| `HGrid::key` × 100k | `salva3d` (`f32`, default) | `0.125` | 649.24 | 267.44 | 2.44× |
| `HGrid::key` × 100k | `salva3d` (`f32`, default) | `0.05` | 591.85 | 267.14 | 2.23× |
| `HGrid::key` × 100k | `salva3d-f64` (`f64`) | `0.125` | 688.94 | 251.19 | 2.76× |
| `HGrid::key` × 100k | `salva3d-f64` (`f64`) | `0.05` | 629.73 | 256.46 | 2.49× |
| `HGrid::key` × 100k | `salva2d` (`f32`) | `0.125` | 448.03 | 176.91 | 2.53× |
| `HGrid::key` × 100k | `salva2d` (`f32`) | `0.05` | 414.12 | 173.94 | 2.38× |
| `HGrid::key` × 100k | `salva2d-f64` (`f64`) | `0.125` | 454.70 | 167.61 | 2.72× |
| `HGrid::key` × 100k | `salva2d-f64` (`f64`) | `0.05` | 420.53 | 164.24 | 2.57× |
| `HGrid::key` × 1k (L1 hot) | `salva3d` (`f32`) | `0.125` / `0.05` | 6.07 / 5.91 | 2.75 / 2.75 | 2.22× / 2.15× |
| `HGrid::key` × 1k (L1 hot) | `salva3d-f64` (`f64`) | `0.125` / `0.05` | 6.08 / 6.12 | 2.56 / 2.53 | 2.40× / 2.41× |
| `insert_fluids_to_grid` (101,568 SPH block) | `salva3d` (`f32`) | `0.125` / `0.1` | 12,004 / 14,799 | 11,314 / 12,157 | 1.06× / 1.19× |
| `insert_fluids_to_grid` (101,568 SPH block) | `salva3d-f64` (`f64`) | `0.125` / `0.1` | 12,071 / 14,197 | 11,270 / 12,223 | 1.16× / 1.09× |

Workloads dominated by pressure solvers, viscosity solvers, or `HashMap` bucket allocation see smaller end-to-end gains.

**Cost:**
- Minimal `salva3d` release binary `.text` grows from `324,871 B` to `325,484 B` (`+613 B`). `.data` stays `12,568 B`.
- Zero new external `floor`, `ceil`, or `fmod` runtime helpers appear in `nm -u`.
- `HGrid<T>` adds one `Real` field (`+4 B` in `f32`, `+8 B` in `f64`). Stack scratch stays `0 B`.
- The diff touches one file: `src/geometry/hgrid.rs` (`+219 / -9` lines including unit tests and derivation comments).

## What changed

All edits live in `src/geometry/hgrid.rs`:

- Cached `inv_cell_width: Real = 1.0 / cell_width` on `HGrid<T>`. Implemented `PartialEq` over `(cell_width, cells)` so `HGrid::new(0.0) == HGrid::new(-0.0)` keeps upstream behavior.
- Replaced `na::try_convert::<Real, f64>((value / cell_width).floor()).unwrap() as i64` in `HGrid::quantify` with `floor_to_i64(real_to_f64(value * inv_cell_width))`.
- Used an IEEE-754 signed magic-2^52 (`1.5 * 2^52`) fast path for `|scaled| < 2^50`. Values outside that range (including `±inf` and `NaN`) fall back to `scaled.floor() as i64`.
- Kept exact division `value / cell_width` in `HGrid::quantify_ceil` with the symmetric `ceil_to_i64` helper. This prevents `neighbor_cells(cell, k * cell_width)` from overshooting by 1 cell when `(k * cell_width) * (1.0 / cell_width) > k` (such as `3 * 0.29_f32` or `7 * 0.1_f64`).
- Added unit tests for `floor_to_i64` and `ceil_to_i64` across subnormals, `-0.0`, `±2^50`, `±2^52`, `±2^63`, `±inf`, and `NaN`. Also tested power-of-two negative/positive keys and exact-radius `neighbor_cells`.

Callers reaching this code: `LiquidWorld::step_with_coupling` (via `insert_fluids_to_grid` and `insert_boundaries_to_grid`), `compute_self_contacts`, `HGrid::key`, `HGrid::insert`, `HGrid::cell_containing_point`, `HGrid::neighbor_cells`, and `HGrid::cells_intersecting_aabb`.

## Testing

> **Parity scope:** "bit-exact", "0 ULP", "0 LSB" and similar wording here means our tests found no differences on Linux x86-64 (`AMD Ryzen 9 7900X3D`), with `rustc 1.100.1` and default `cargo --release` flags. We have not tested other architectures.

- `floor_to_i64` matched `x.floor() as i64` with `0` differences across all `2^32` (4,294,967,296) IEEE-754 `f32` bit patterns. Unit tests also cover `f64` boundary and special values.
- We compared `HGrid::quantify` against both the previous division formula and an exact rational `floor(value / cell_width)` reference. Each `cell_width` test used `55,001` coordinates: `5,001` exact multiples `k * cell_width` (`k ∈ [-2500, 2500]`) plus `50,000` uniform values in `[-10, 10]`.
- For power-of-two `cell_width` (`0.125`, `0.25`), both `f32` and `f64` had `0` differences against the previous code and `0` differences against the exact rational reference.
- On the `50,000` non-boundary coordinates, every tested `cell_width` had `0` differences against the previous code.
- On exact multiples `k * cell_width` with non-power-of-two `cell_width`, `f32` had `0` differences for `0.1`, `0.05`, and `0.025`, and `f64` had `0` differences for `0.3`.
- Where boundary multiples differed (`f32`: `0.3` had 441 diffs, `0.07` had 82 diffs; `f64`: `0.1`/`0.05`/`0.025` had 405 diffs, `0.07` had 304 diffs), every shift was `±1` cell from 1 ULP rounding of `1.0 / cell_width`. In every differing case, reciprocal multiply had fewer mismatches against exact rational `floor(value / cell_width)` (`f64` `0.1`: 1,971 vs 2,180; `f32` `0.3`: 2,039 vs 2,208).
- Because `compute_contacts` scans all `[-1, 0, +1]^DIM` adjacent cells and filters by `||p_i - p_j|| <= h`, boundary particles stay inside every neighbor's 1-cell halo.

Target matrix:
- `salva2d`, `salva2d-f64`, `salva3d`, `salva3d-f64` (`cargo test --release`, `RUSTFLAGS="-D warnings"`): run, passed (6/6 on 2D crates, 5/5 on 3D crates).
- `salva2d`, `salva3d` (`--features parallel`, `RUSTFLAGS="-D warnings"`): run, passed.
- `cargo fmt -- --check` and `cargo clippy` (0 warnings in `src/geometry/hgrid.rs`): run, passed.
- `wasm32-unknown-unknown` (`salva2d`, `salva3d`, release): compiled only, passed.
- `aarch64-unknown-linux-musl` (`salva3d`, release): compiled only, passed (not timed on ARM hardware).

Commands to rerun:
```sh
cargo fmt -- --check
RUSTFLAGS="-D warnings" cargo test --release -p salva2d -p salva2d-f64 -p salva3d -p salva3d-f64 --lib
RUSTFLAGS="-D warnings" cargo test -p salva2d -p salva3d --features parallel --lib
cargo build --release -p salva2d -p salva3d --target wasm32-unknown-unknown
```

## Proof

> **Proof scope:** the proofs cover our separate Rattle kernels, not this patch.

A separate local Rattle prototype models scalar (`salva_base`) and 8-wide AVX2 `f64x4` + `store_u32x8` (`salva_opt`) axis binning. Both crates reuse `@rattle_dsp_proofs//dsp_core::{clamp_axis_u32, load_f64x4, store_u32x8}` and `specs::{axis_bin, magic52_64}`. They prove termination (`#![total]`), memory safety, and lane-for-lane equality between scalar and SIMD binning with `0` axioms via `bazel test @rattle_dsp_proofs//dsp_core:dsp_core_test //base/... //opt/...`. That proof branch stays local and is not published with this PR.
