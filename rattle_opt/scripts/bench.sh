#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SCRATCH="${HOME}/scratch/salva-bench-$$"
RATTLE_LIB_DIR="${REPO_ROOT}/rattle_opt/build"
BASE_REF="${1:-upstream/master}"
TOPIC_REF="${2:-perf/hgrid-inv-cell-width}"

cleanup() {
    rm -rf "${SCRATCH}"
}
trap cleanup EXIT

if [[ ! -f "${RATTLE_LIB_DIR}/libsalva_rattle.so" ]]; then
    (
        cd "${REPO_ROOT}/rattle_opt"
        bazel build --disk_cache="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}" //:salva_bridge //:libsalva_rattle.so
        mkdir -p build
        cp -f bazel-bin/libsalva_rattle.so build/
        bazel shutdown
    )
fi

mkdir -p "${SCRATCH}/base_repo" "${SCRATCH}/cand_repo" "${SCRATCH}/ab_bench/src" "${SCRATCH}/size_base/src" "${SCRATCH}/size_cand/src"
git -C "${REPO_ROOT}" archive "${BASE_REF}" | tar -x -C "${SCRATCH}/base_repo"
git -C "${REPO_ROOT}" archive "${TOPIC_REF}" | tar -x -C "${SCRATCH}/cand_repo"
sed -i 's/^version = "0\.11\.0"$/version = "0.11.0-cand"/' "${SCRATCH}"/cand_repo/build/*/Cargo.toml

cat > "${SCRATCH}/ab_bench/Cargo.toml" <<EOF
[package]
name = "salva-ab-bench"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
salva2d_base = { package = "salva2d", path = "${SCRATCH}/base_repo/build/salva2d" }
salva2d_opt = { package = "salva2d", path = "${SCRATCH}/cand_repo/build/salva2d" }
salva2d_f64_base = { package = "salva2d-f64", path = "${SCRATCH}/base_repo/build/salva2d-f64" }
salva2d_f64_opt = { package = "salva2d-f64", path = "${SCRATCH}/cand_repo/build/salva2d-f64" }
salva3d_base = { package = "salva3d", path = "${SCRATCH}/base_repo/build/salva3d" }
salva3d_opt = { package = "salva3d", path = "${SCRATCH}/cand_repo/build/salva3d" }
salva3d_f64_base = { package = "salva3d-f64", path = "${SCRATCH}/base_repo/build/salva3d-f64" }
salva3d_f64_opt = { package = "salva3d-f64", path = "${SCRATCH}/cand_repo/build/salva3d-f64" }
nalgebra = "0.35"
EOF

cp "${REPO_ROOT}/rattle_opt/harness/build.rs" "${SCRATCH}/ab_bench/build.rs"

cat > "${SCRATCH}/ab_bench/src/main.rs" <<'EOF'
use std::hint::black_box;
use std::time::Instant;

extern "C" {
    fn salva_rattle_quantify_3d_base(
        xs_ptr: *const f64, xs_len: usize,
        ys_ptr: *const f64, ys_len: usize,
        zs_ptr: *const f64, zs_len: usize,
        ox: f64, oy: f64, oz: f64, inv_cell_width: f64,
        nx: u32, ny: u32, nz: u32,
        out_x_ptr: *mut u32, out_x_len: usize,
        out_y_ptr: *mut u32, out_y_len: usize,
        out_z_ptr: *mut u32, out_z_len: usize,
        n: usize,
    );
    fn salva_rattle_quantify_3d_opt(
        xs_ptr: *const f64, xs_len: usize,
        ys_ptr: *const f64, ys_len: usize,
        zs_ptr: *const f64, zs_len: usize,
        ox: f64, oy: f64, oz: f64, inv_cell_width: f64,
        nx: u32, ny: u32, nz: u32,
        out_x_ptr: *mut u32, out_x_len: usize,
        out_y_ptr: *mut u32, out_y_len: usize,
        out_z_ptr: *mut u32, out_z_len: usize,
        n: usize,
    );
}

fn xorshift64(st: &mut u64) -> u64 {
    let mut x = *st;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *st = x;
    x
}

fn gen_f64_coords(n: usize, seed: u64, lo: f64, hi: f64) -> Vec<f64> {
    let mut st = seed;
    let span = hi - lo;
    (0..n).map(|_| {
        let u = (xorshift64(&mut st) >> 11) as f64 * (1.0 / ((1u64 << 53) as f64));
        lo + u * span
    }).collect()
}

fn gen_sph_block_3d_f32(nx: usize, ny: usize, nz: usize, spacing: f32) -> Vec<nalgebra::Vector3<f32>> {
    let mut pts = Vec::with_capacity(nx * ny * nz);
    let mut st = 0x5eed_cafe_1234_5678u64;
    for iz in 0..nz {
        for iy in 0..ny {
            for ix in 0..nx {
                let jx = ((xorshift64(&mut st) >> 40) as f32 * (1.0 / 16_777_216.0) - 0.5) * 0.1 * spacing;
                let jy = ((xorshift64(&mut st) >> 40) as f32 * (1.0 / 16_777_216.0) - 0.5) * 0.1 * spacing;
                let jz = ((xorshift64(&mut st) >> 40) as f32 * (1.0 / 16_777_216.0) - 0.5) * 0.1 * spacing;
                pts.push(nalgebra::Vector3::new(
                    (ix as f32 - (nx as f32) * 0.5) * spacing + jx,
                    (iy as f32 - (ny as f32) * 0.5) * spacing + jy,
                    (iz as f32 - (nz as f32) * 0.5) * spacing + jz,
                ));
            }
        }
    }
    pts
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn paired_bench<FB: FnMut() -> i64, FO: FnMut() -> i64>(
    name: &str,
    warmup: usize,
    rounds: usize,
    mut fb: FB,
    mut fo: FO,
) {
    let mut cb = 0i64;
    let mut co = 0i64;
    for _ in 0..warmup {
        cb = cb.wrapping_add(black_box(fb()));
        co = co.wrapping_add(black_box(fo()));
    }
    let mut tb = Vec::with_capacity(rounds);
    let mut to = Vec::with_capacity(rounds);
    let mut ratios = Vec::with_capacity(rounds);
    for r in 0..rounds {
        let (db, do_) = if r % 2 == 0 {
            let t0 = Instant::now();
            cb = cb.wrapping_add(black_box(fb()));
            let db = t0.elapsed().as_secs_f64() * 1e6;
            let t1 = Instant::now();
            co = co.wrapping_add(black_box(fo()));
            let do_ = t1.elapsed().as_secs_f64() * 1e6;
            (db, do_)
        } else {
            let t1 = Instant::now();
            co = co.wrapping_add(black_box(fo()));
            let do_ = t1.elapsed().as_secs_f64() * 1e6;
            let t0 = Instant::now();
            cb = cb.wrapping_add(black_box(fb()));
            let db = t0.elapsed().as_secs_f64() * 1e6;
            (db, do_)
        };
        tb.push(db);
        to.push(do_);
        ratios.push(db / do_);
    }
    let mb = median(tb);
    let mo = median(to);
    let mr = median(ratios);
    println!("PAIRED,{name},base_us={mb:.2},opt_us={mo:.2},speedup={mr:.2}x,chk_eq={}", cb == co);
}

fn main() {
    let rounds = 30usize;
    let warmup = 10usize;

    for &(n, tag) in &[(1_024usize, "small_1k"), (100_000usize, "large_100k")] {
        for &(cw64, cw_tag) in &[(0.125_f64, "pow2_0.125"), (0.05_f64, "nonpow2_0.05")] {
            let cw32 = cw64 as f32;
            let xs64 = gen_f64_coords(n, 0x1111_2222_3333_4444, -5.0, 5.0);
            let ys64 = gen_f64_coords(n, 0x5555_6666_7777_8888, -5.0, 5.0);
            let zs64 = gen_f64_coords(n, 0x9999_aaaa_bbbb_cccc, -5.0, 5.0);
            let pts3_32: Vec<nalgebra::Vector3<f32>> = (0..n).map(|i| nalgebra::Vector3::new(xs64[i] as f32, ys64[i] as f32, zs64[i] as f32)).collect();
            let pts3_64: Vec<nalgebra::Vector3<f64>> = (0..n).map(|i| nalgebra::Vector3::new(xs64[i], ys64[i], zs64[i])).collect();
            let pts2_32: Vec<nalgebra::Vector2<f32>> = (0..n).map(|i| nalgebra::Vector2::new(xs64[i] as f32, ys64[i] as f32)).collect();
            let pts2_64: Vec<nalgebra::Vector2<f64>> = (0..n).map(|i| nalgebra::Vector2::new(xs64[i], ys64[i])).collect();

            let gb3_32 = salva3d_base::geometry::HGrid::<usize>::new(cw32);
            let go3_32 = salva3d_opt::geometry::HGrid::<usize>::new(cw32);
            paired_bench(&format!("key_salva3d_f32,{tag},{cw_tag}"), warmup, rounds,
                || pts3_32.iter().fold(0i64, |s, p| { let k = gb3_32.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131)) }),
                || pts3_32.iter().fold(0i64, |s, p| { let k = go3_32.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131)) }),
            );

            let gb3_64 = salva3d_f64_base::geometry::HGrid::<usize>::new(cw64);
            let go3_64 = salva3d_f64_opt::geometry::HGrid::<usize>::new(cw64);
            paired_bench(&format!("key_salva3d_f64,{tag},{cw_tag}"), warmup, rounds,
                || pts3_64.iter().fold(0i64, |s, p| { let k = gb3_64.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131)) }),
                || pts3_64.iter().fold(0i64, |s, p| { let k = go3_64.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131)) }),
            );

            let gb2_32 = salva2d_base::geometry::HGrid::<usize>::new(cw32);
            let go2_32 = salva2d_opt::geometry::HGrid::<usize>::new(cw32);
            paired_bench(&format!("key_salva2d_f32,{tag},{cw_tag}"), warmup, rounds,
                || pts2_32.iter().fold(0i64, |s, p| { let k = gb2_32.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31)) }),
                || pts2_32.iter().fold(0i64, |s, p| { let k = go2_32.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31)) }),
            );

            let gb2_64 = salva2d_f64_base::geometry::HGrid::<usize>::new(cw64);
            let go2_64 = salva2d_f64_opt::geometry::HGrid::<usize>::new(cw64);
            paired_bench(&format!("key_salva2d_f64,{tag},{cw_tag}"), warmup, rounds,
                || pts2_64.iter().fold(0i64, |s, p| { let k = gb2_64.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31)) }),
                || pts2_64.iter().fold(0i64, |s, p| { let k = go2_64.key(p); s.wrapping_add(k.x ^ k.y.wrapping_mul(31)) }),
            );

            let inv_w = 1.0_f64 / cw64;
            let origin = -16.0_f64;
            let n_axis = 4096u32;
            let mut rx_b = vec![0u32; n];
            let mut ry_b = vec![0u32; n];
            let mut rz_b = vec![0u32; n];
            let mut rx_o = vec![0u32; n];
            let mut ry_o = vec![0u32; n];
            let mut rz_o = vec![0u32; n];
            paired_bench(&format!("rattle_base_vs_opt_3d_f64,{tag},{cw_tag}"), warmup, rounds,
                || {
                    unsafe {
                        salva_rattle_quantify_3d_base(
                            xs64.as_ptr(), xs64.len(), ys64.as_ptr(), ys64.len(), zs64.as_ptr(), zs64.len(),
                            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
                            rx_b.as_mut_ptr(), rx_b.len(), ry_b.as_mut_ptr(), ry_b.len(), rz_b.as_mut_ptr(), rz_b.len(), n,
                        );
                    }
                    (rx_b[0] ^ ry_b[n - 1] ^ rz_b[n / 2]) as i64
                },
                || {
                    unsafe {
                        salva_rattle_quantify_3d_opt(
                            xs64.as_ptr(), xs64.len(), ys64.as_ptr(), ys64.len(), zs64.as_ptr(), zs64.len(),
                            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
                            rx_o.as_mut_ptr(), rx_o.len(), ry_o.as_mut_ptr(), ry_o.len(), rz_o.as_mut_ptr(), rz_o.len(), n,
                        );
                    }
                    (rx_o[0] ^ ry_o[n - 1] ^ rz_o[n / 2]) as i64
                },
            );
        }
    }

    let sph_pts_32 = gen_sph_block_3d_f32(46, 46, 48, 0.05);
    let sph_pts_64: Vec<nalgebra::Vector3<f64>> = sph_pts_32
        .iter()
        .map(|p| nalgebra::Vector3::new(f64::from(p.x), f64::from(p.y), f64::from(p.z)))
        .collect();
    for &(h64, h_tag) in &[(0.125_f64, "pow2_0.125"), (0.1_f64, "nonpow2_0.1")] {
        let h32 = h64 as f32;
        let f32_b = [salva3d_base::object::Fluid::new(sph_pts_32.clone(), 0.025, 1000.0, salva3d_base::object::interaction_groups::InteractionGroups::default())];
        let f32_o = [salva3d_opt::object::Fluid::new(sph_pts_32.clone(), 0.025, 1000.0, salva3d_opt::object::interaction_groups::InteractionGroups::default())];
        let mut g32_b = salva3d_base::geometry::HGrid::new(h32);
        let mut g32_o = salva3d_opt::geometry::HGrid::new(h32);
        paired_bench(&format!("insert_fluids_salva3d_f32,sph_block_101k,{h_tag}"), 5, rounds,
            || { g32_b.clear(); salva3d_base::geometry::insert_fluids_to_grid(&f32_b, &mut g32_b); g32_b.inner_table().len() as i64 },
            || { g32_o.clear(); salva3d_opt::geometry::insert_fluids_to_grid(&f32_o, &mut g32_o); g32_o.inner_table().len() as i64 },
        );

        let f64_b = [salva3d_f64_base::object::Fluid::new(sph_pts_64.clone(), 0.025, 1000.0, salva3d_f64_base::object::interaction_groups::InteractionGroups::default())];
        let f64_o = [salva3d_f64_opt::object::Fluid::new(sph_pts_64.clone(), 0.025, 1000.0, salva3d_f64_opt::object::interaction_groups::InteractionGroups::default())];
        let mut g64_b = salva3d_f64_base::geometry::HGrid::new(h64);
        let mut g64_o = salva3d_f64_opt::geometry::HGrid::new(h64);
        paired_bench(&format!("insert_fluids_salva3d_f64,sph_block_101k,{h_tag}"), 5, rounds,
            || { g64_b.clear(); salva3d_f64_base::geometry::insert_fluids_to_grid(&f64_b, &mut g64_b); g64_b.inner_table().len() as i64 },
            || { g64_o.clear(); salva3d_f64_opt::geometry::insert_fluids_to_grid(&f64_o, &mut g64_o); g64_o.inner_table().len() as i64 },
        );
    }
}
EOF

SALVA_RATTLE_LIB_DIR="${RATTLE_LIB_DIR}" CARGO_TARGET_DIR="${SCRATCH}/target_ab" \
    cargo build --release --manifest-path "${SCRATCH}/ab_bench/Cargo.toml"

echo "=== Host & Compiler ==="
uname -srvm
lscpu | grep -E "Model name|Architecture" | head -n 2
rustc --version

echo "=== Interleaved Paired CPU-0 Benchmark (${BASE_REF} vs ${TOPIC_REF}, 30 rounds) ==="
taskset -c 0 "${SCRATCH}/target_ab/release/salva-ab-bench"

echo "=== Linked Code Size & Runtime Helper Audit (salva3d release binary) ==="
for arm in base cand; do
    cat > "${SCRATCH}/size_${arm}/Cargo.toml" <<EOF
[package]
name = "salva-size-probe"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
salva3d = { path = "${SCRATCH}/${arm}_repo/build/salva3d" }
nalgebra = "0.35"
EOF
    cat > "${SCRATCH}/size_${arm}/src/main.rs" <<'EOF'
use salva3d::geometry::HGrid;
use std::hint::black_box;

fn main() {
    let mut g = HGrid::new(black_box(0.125f32));
    for i in 0usize..64 {
        let p = nalgebra::Vector3::new(i as f32 * 0.03 - 1.0, i as f32 * -0.02, 0.5);
        g.insert(&p, i);
    }
    let k = g.key(&nalgebra::Vector3::new(0.1, -0.2, 0.3));
    let n: usize = g.neighbor_cells(&k, 0.125).count();
    println!("{} {}", k.x, n);
}
EOF
    CARGO_TARGET_DIR="${SCRATCH}/target_size_${arm}" \
        cargo build --release --manifest-path "${SCRATCH}/size_${arm}/Cargo.toml" >/dev/null 2>&1
    echo "--- size (${arm}) ---"
    size "${SCRATCH}/target_size_${arm}/release/salva-size-probe"
    echo "--- floor/ceil/div symbols (${arm}) ---"
    nm -u "${SCRATCH}/target_size_${arm}/release/salva-size-probe" | grep -E "floor|ceil|fmod" || echo "(none)"
done
