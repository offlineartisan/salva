# Salva Rattle Optimization Flow Ledger

Tracking decisions, upstream policy gates, proof verdicts, parity/compatibility/accuracy checks, planted-bug checks, and pinned CPU-0 measurements for `dimforge/salva` (`HGrid` spatial hash binning).

## 1. Session & Policy Gate Summary

- **Repo:** `dimforge/salva` (`master` @ `34eda88`)
- **Fork:** `offlineartisan/salva`
- **License:** Apache-2.0 (root `LICENSE` + `build/*/Cargo.toml`); zero copyleft files or flags. `rattle-opt` stays local per sprint policy.
- **AI policy:** None stated in repo, README, or `.github/`. Standard AI disclosure included in PR body.
- **Issue-first rule:** None.
- **Base branch & template:** `master`; no `.github/PULL_REQUEST_TEMPLATE.md`.
- **Required gates:** `cargo fmt -- --check`, `RUSTFLAGS="-D warnings"`, `cargo test` across `salva2d`, `salva2d-f64`, `salva3d`, `salva3d-f64`, `cargo clippy`, and `wasm32-unknown-unknown` compile check.
- **Open/recent PR overlap:** Zero open or recent PRs touch `src/geometry/hgrid.rs` (PR `#71` touches `src/geometry/mod.rs` and `src/integrations/rapier/fluids_pipeline.rs`).
- **Host:** Linux x86-64, `AMD Ryzen 9 7900X3D 12-Core Processor` (24 threads, AVX2/AVX-512), `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`.

## 2. `jev_proof_match` & `dsp_core` Reuse

- Scout dossier match: `jev_family = cellhash_grid`, `jev_coverage = 1.56`, `jev_headroom = 2.45`, matched proofs:
  - `@rattle_dsp_proofs//dsp_core::clamp_axis_u32`
  - `@rattle_dsp_proofs//dsp_core::specs.axis_bin`
  - `@rattle_dsp_proofs//dsp_core::specs.magic52_64`
  - `@rattle_dsp_proofs//dsp_core::{load_f64x4, store_u32x8}`
- Running `jev_proof_match.py match src/geometry/hgrid.rs` exited 0 with message `failed to locate body for pub fn load_f64x4 in /home/offlineartisan/rattle/proofs/dsp_core/src/lib.rt` (parser formatting quirk in `dsp_core`); inspected `dsp_core/specs/CellHash.antt` and `dsp_core/src/lib.rt` directly per `SKILL.md` §2.2.

## 3. Rattle Proof & Verification Status (Pending Step 2-3)

_To be populated after building `//base:...`, `//opt:...`, `//:salva_bridge`, `//:libsalva_rattle.so`, `dup_scan.py`, planted-bug check, and FFI parity/benchmark runs._

## 4. Native Backport Status (Pending Step 4-5)

_To be populated after implementing `perf/hgrid-inv-cell-width`, running compatibility/accuracy checks, planted-bug checks, size/LoC audit, and pinned CPU-0 benchmarks._
