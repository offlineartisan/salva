# Salva Target Sheet (Rattle DSP Pilot)

Complete execution-environment, numerical-contract, and upstream-policy dossier for `dimforge/salva`.
Every target claim, exactness claim, and benchmark in `rattle_opt/` traces directly to a build configuration recorded here and executed by `rattle_opt/scripts/check.sh`.

## 1. Repository & Upstream Policy

| Field | Value | Source |
|---|---|---|
| **Upstream repository** | `https://github.com/dimforge/salva` | `build/*/Cargo.toml` |
| **Scratchpad fork** | `https://github.com/offlineartisan/salva` (`origin`) | Local clone |
| **License (root & target files)** | **Apache-2.0** (no copyleft flags, no GPL/LGPL/AGPL/MPL files) | `LICENSE`, `build/*/Cargo.toml` |
| **PR base branch** | **`master`** (HEAD at `34eda88`) | `.github/workflows/salva-ci-build.yml`, `git branch -r` |
| **Topic branch convention** | `perf/hgrid-inv-cell-width` (clean, zero Rattle files) | Pilot policy |
| **Scratchpad isolation** | All Rattle proofs, Bazel files, FFI harnesses, and ledgers stay on local branch `rattle-opt` under `rattle_opt/` | Pilot policy |
| **AI policy** | None stated (no AI restriction in repo, `README.md`, or `.github/`). Include standard AI disclosure in PR body. | Repo audit |
| **Issue-first rule** | None (no `CONTRIBUTING.md` or issue-first gate) | Repo audit |
| **Formatting gate** | `cargo fmt -- --check` (`rustfmt.toml` has all unstable options commented out; standard Rust 2021 formatting) | `.github/workflows/salva-ci-build.yml`, `rustfmt.toml` |
| **Warning & lint gates** | CI builds with `RUSTFLAGS="-D warnings"`; `src/lib.rs` sets `#![deny(non_camel_case_types, unused_parens, non_upper_case_globals, unused_results)]` and `#![warn(missing_docs)]` | `.github/workflows/salva-ci-build.yml`, `src/lib.rs` |
| **Rust edition & dependencies** | Edition `2021`; `nalgebra 0.35`, `fnv 1.0`, `num-traits 0.2`, `glamx 0.3` | `build/*/Cargo.toml` |
| **Coding conventions** | `crate::math::{Real, Vector, DIM}`; `Real` is `f32` (`salva2d`/`salva3d`) or `f64` (`salva2d-f64`/`salva3d-f64`). Public items require doc comments (`#[warn(missing_docs)]`). No unused return values (`#[deny(unused_results)]`). | `src/lib.rs`, `src/geometry/hgrid.rs` |
| **Work in flight (open PRs)** | PR `#71` (`src/geometry/mod.rs`, `src/integrations/rapier/fluids_pipeline.rs`), PR `#66` (`fluids_pipeline.rs`), PR `#64` (profiling), PR `#61` (`f64` support, already landed in workspace), PR `#53` (`web-time`), PR `#9` (`wasm-bindgen`). **Zero open PRs touch `src/geometry/hgrid.rs`.** | `gh pr list --repo dimforge/salva --state open` |

## 2. Intended Execution Environments & Build Matrix

| Target / Package | Hot-Path Backend (`HGrid`) | Compiler / Arch | Default FP Contraction | Stack Constraints | Verification Coverage |
|---|---|---|---|---|---|
| **`salva3d`** (`dim3`, `f32`, default) | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / x86-64 Linux (SSE2 baseline, `-C opt-level=3`) | OFF (Rust never contracts separate `*`/`+` into FMA) | Standard thread stack; `HGrid::key`/`quantify` use only scalar registers | **Run natively** (unit tests, parity, planted-bug, pinned CPU-0 bench, clippy, fmt) |
| **`salva3d-f64`** (`dim3`, `f64`) | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / x86-64 Linux | OFF | Register-only | **Run natively** |
| **`salva2d`** (`dim2`, `f32`) | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / x86-64 Linux | OFF | Register-only | **Run natively** |
| **`salva2d-f64`** (`dim2`, `f64`) | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / x86-64 Linux | OFF | Register-only | **Run natively** |
| **`salva2d`/`salva3d` `--features parallel`** | Native Rust `HGrid` (grid insertion is sequential; contact queries parallel via `rayon`) | `rustc 1.100.1` / x86-64 Linux | OFF | Rayon worker stacks | **Run natively** |
| **WebAssembly (`wasm32-unknown-unknown`)** | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / `wasm32-unknown-unknown` | OFF | 1 MiB WASM stack | **Compiled only** (`cargo build --target wasm32-unknown-unknown`) |
| **ARM64 Linux (`aarch64-unknown-linux-musl`)** | Native Rust `src/geometry/hgrid.rs` | `rustc 1.100.1` / `aarch64` | OFF | Standard Linux stack | **Compiled only / not timed** (no native ARM hardware timing claimed) |

## 3. Configuration Options

| Option / Crate | Default | Effect on output | Effect on speed or memory | Upstream tests that build it |
|---|---|---|---|---|
| `salva3d` (`dim3`, `f32`) | Default 3D crate | `Vector3<f32>` -> `Vector3<i64>` cell keys | 3 coords/particle, `f32` multiply & floor-to-`i64` | `cargo test -p salva3d` |
| `salva3d-f64` (`dim3`, `f64`) | Default 3D f64 crate | `Vector3<f64>` -> `Vector3<i64>` cell keys | 3 coords/particle, `f64` multiply & floor-to-`i64` | `cargo test -p salva3d-f64` |
| `salva2d` (`dim2`, `f32`) | Default 2D crate | `Vector2<f32>` -> `Vector2<i64>` cell keys | 2 coords/particle, `f32` multiply & floor-to-`i64` | `cargo test -p salva2d` |
| `salva2d-f64` (`dim2`, `f64`) | Default 2D f64 crate | `Vector2<f64>` -> `Vector2<i64>` cell keys | 2 coords/particle, `f64` multiply & floor-to-`i64` | `cargo test -p salva2d-f64` |
| `parallel` (`rayon`) | OFF | Same cell keys; parallel contact/solver stages | Unchanged for `HGrid::insert` (single-threaded) | CI `build-native` matrix |
| `parry` / `rapier` / `sampling` | OFF | Adds rigid-body coupling & mesh sampling; still uses `HGrid` | Unchanged for `HGrid` | CI `build-native` matrix |

Default configuration benchmarked first: `salva3d` (`dim3`, `f32`, `cargo --release`), followed by `salva3d-f64`, `salva2d`, and `salva2d-f64`.

## 4. Shipped-Build Impact Truth Table

| File / Symbol | Callers in Salva | Shipped Targets Executing It | Targets Bypassing It |
|---|---|---|---|
| `src/geometry/hgrid.rs`: `HGrid::new`, `HGrid::quantify`, `HGrid::key`, `HGrid::insert`, `HGrid::cell_containing_point`, `HGrid::cells_intersecting_aabb` | `LiquidWorld::step_with_coupling` (`insert_fluids_to_grid`, `insert_boundaries_to_grid`), `compute_self_contacts`, `FluidPipeline`, direct user callers | **100% of shipped Salva builds** (`salva2d`, `salva2d-f64`, `salva3d`, `salva3d-f64`, `parallel`, `wasm32`) | None |
| `src/geometry/hgrid.rs`: `HGrid::quantify_ceil` (`neighbor_cells`) | `compute_self_contacts`, user radius queries | 100% of builds calling `neighbor_cells` | Kept using exact `value / self.cell_width` division to avoid `ceil(h * (1/h)) == 2` overshoot when `h * (1/h) = 1 + 1 ULP` |

## 5. Numerical & Cross-Backend API Contract

1. **Two references (`BACKPORT.md` §3):**
   - **Previous implementation (compatibility oracle):** unmodified upstream `na::try_convert::<Real, f64>((value / cell_width).floor()).unwrap() as i64` and `na::try_convert::<Real, f64>((value / cell_width).ceil()).unwrap() as i64`.
   - **Independent reference (accuracy):** exact rational floor `floor(Fraction(value) / Fraction(cell_width))` computed in Python `fractions.Fraction` directly from the exact IEEE-754 binary32/binary64 value of `value` and `cell_width`, saturated/clamped to `i64` bounds.
2. **Numerical Regime (Regime A/B):**
   - **Integer conversion (`floor(scaled) -> i64`)**: **Exact (0 difference)** vs `scaled.floor() as i64` for every IEEE-754 finite, infinite, and NaN `scaled` value:
     - On `|scaled| < 2^52` (`f64`, and all `f32` values converted or in `|scaled| < 2^23`): `let t = scaled as i64; t - i64::from(scaled < t as f64)` (and in Rattle, IEEE-754 magic-`2^52` `floor -> u32` bit extraction matching `@rattle_dsp_proofs//dsp_core::specs.axis_bin`).
     - Outside `|scaled| < 2^52` (including `>= 2^52`, `<= -2^52`, `±inf`, `NaN`): exact fallback `scaled.floor() as i64`, preserving Rust's saturating `as i64` semantics (`NaN -> 0`, `+inf -> i64::MAX`, `-inf -> i64::MIN`) without `na::try_convert(...).unwrap()`.
   - **Reciprocal multiplication (`value * inv_cell_width` vs `value / cell_width`)**:
     - For **power-of-two `cell_width`** (e.g. `0.0625`, `0.125`, `0.25`, `0.5`, `1.0`, `2.0`): `inv_cell_width = 1.0 / cell_width` is exact in IEEE-754, so `value * inv_cell_width` is **bit-identical (0 ULP, 0 cell index differences)** to `value / cell_width` across all finite non-subnormal values.
     - For **non-power-of-two `cell_width`** (e.g. `0.1`, `0.05`, `0.025`, `0.3`): `value * (1.0 / cell_width)` can differ from `value / cell_width` by up to `1 ULP`. Away from exact integer multiples of `cell_width`, the cell index is identical; right on an exact integer cell boundary `value ≈ k * cell_width`, a `1 ULP` difference can shift the cell index by `±1`. Because SPH neighborhood search (`compute_contacts`) inspects all `[-1, 0, +1]^DIM` adjacent cells and filters by exact Euclidean distance `||p_i - p_j|| <= h`, boundary points remain within the 1-cell halo of all neighbors at distance `< h`. We quantify exact cell-difference counts and worst cases against both references in `FLOW_LEDGER.md` and `PR_BODY.md`.
   - **`quantify_ceil` safety invariant:** `quantify_ceil` keeps `value / self.cell_width` (not `value * self.inv_cell_width`) because `h * (1.0 / h)` exceeds `1.0` for several `f32`/`f64` values (e.g., `0.3_f32 * (1.0_f32 / 0.3_f32) = 1.0000001_f32`), which would wrongly inflate `ceil(1) = 1` to `2` in `neighbor_cells(cell, h)`.
   - **`PartialEq` on `HGrid<T>`:** `inv_cell_width` is derived deterministically from `cell_width` (`1.0 / cell_width`). We also handle `PartialEq` cleanly (matching `cells` and `cell_width` so `HGrid::new(0.0) == HGrid::new(-0.0)` continues to match upstream behavior if ever compared).

## 6. Stack Frame Budget

- Baseline `HGrid::quantify`, `HGrid::key`, and `HGrid::insert` allocate **0 bytes** of scratch arrays on the stack (only scalar registers + `Vector<i64>` return value: 16 B in 2D, 24 B in 3D).
- `HGrid<T>` struct grows by one `Real` field (`+4 B` for `f32`, `+8 B` for `f64`, padded to alignment).
- No stack scratch buffers or heap allocations are introduced on the hot path.

## 7. Role of Rattle on Each Target

- **x86-64 Linux (`rattle_opt/` on branch `rattle-opt`):** Proved `#![total]`, `0`-axiom Rattle kernels (`salva_base`, `salva_opt`, `salva_bridge`) reusing `@rattle_dsp_proofs//dsp_core::{clamp_axis_u32, load_f64x4, store_u32x8}` and `specs::{axis_bin, magic52_64}`, compiled to `libsalva_rattle.so` and linked via C/Rust FFI harness for parity verification and AVX2 reference throughput.
- **Native Rust backport (`perf/hgrid-inv-cell-width`):** Idiomatic zero-Rattle Rust in `src/geometry/hgrid.rs`, shipping on x86-64, ARM64, macOS, and WASM. Rattle proofs cover only the x86-64 Rattle kernels in `rattle_opt/`, never the native Rust patch.
