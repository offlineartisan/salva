use std::hint::black_box;
use std::time::Instant;

extern "C" {
    fn salva_rattle_quantify_axis_base(
        vals_ptr: *const f64,
        vals_len: usize,
        origin: f64,
        inv_cell_width: f64,
        n_axis: u32,
        out_ptr: *mut u32,
        out_len: usize,
        n: usize,
    );

    fn salva_rattle_quantify_axis_opt(
        vals_ptr: *const f64,
        vals_len: usize,
        origin: f64,
        inv_cell_width: f64,
        n_axis: u32,
        out_ptr: *mut u32,
        out_len: usize,
        n: usize,
    );

    fn salva_rattle_quantify_3d_base(
        xs_ptr: *const f64,
        xs_len: usize,
        ys_ptr: *const f64,
        ys_len: usize,
        zs_ptr: *const f64,
        zs_len: usize,
        ox: f64,
        oy: f64,
        oz: f64,
        inv_cell_width: f64,
        nx: u32,
        ny: u32,
        nz: u32,
        out_x_ptr: *mut u32,
        out_x_len: usize,
        out_y_ptr: *mut u32,
        out_y_len: usize,
        out_z_ptr: *mut u32,
        out_z_len: usize,
        n: usize,
    );

    fn salva_rattle_quantify_3d_opt(
        xs_ptr: *const f64,
        xs_len: usize,
        ys_ptr: *const f64,
        ys_len: usize,
        zs_ptr: *const f64,
        zs_len: usize,
        ox: f64,
        oy: f64,
        oz: f64,
        inv_cell_width: f64,
        nx: u32,
        ny: u32,
        nz: u32,
        out_x_ptr: *mut u32,
        out_x_len: usize,
        out_y_ptr: *mut u32,
        out_y_len: usize,
        out_z_ptr: *mut u32,
        out_z_len: usize,
        n: usize,
    );
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn gen_f64_coords(n: usize, seed: u64, lo: f64, hi: f64) -> Vec<f64> {
    let mut st = seed;
    let span = hi - lo;
    (0..n)
        .map(|_| {
            let u = (xorshift64(&mut st) >> 11) as f64 * (1.0 / ((1u64 << 53) as f64));
            lo + u * span
        })
        .collect()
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

fn run_parity() {
    // 1. Direct FFI parity between salva_rattle base and opt on edge & non-multiple-of-8 sizes
    for &n in &[1usize, 7, 8, 15, 19, 1023, 8192] {
        let mut xs = gen_f64_coords(n, 0x1234_5678_9abc_def0 ^ (n as u64), -10.0, 10.0);
        if n >= 8 {
            xs[0] = -1000.0;
            xs[1] = 0.0;
            xs[2] = -0.0;
            xs[3] = 1000.0;
            xs[4] = f64::NAN;
            xs[5] = f64::INFINITY;
            xs[6] = f64::NEG_INFINITY;
            xs[7] = -1e-12;
        }
        let mut out_base = vec![0u32; n];
        let mut out_opt = vec![0u32; n];
        let origin = -8.0_f64;
        let inv_w = 8.0_f64;
        let n_axis = 256u32;
        unsafe {
            salva_rattle_quantify_axis_base(
                xs.as_ptr(), xs.len(), origin, inv_w, n_axis,
                out_base.as_mut_ptr(), out_base.len(), n,
            );
            salva_rattle_quantify_axis_opt(
                xs.as_ptr(), xs.len(), origin, inv_w, n_axis,
                out_opt.as_mut_ptr(), out_opt.len(), n,
            );
        }
        assert_eq!(out_base, out_opt, "rattle base vs opt mismatch at n={n}");
    }

    // 2. Direct FFI parity vs salva3d_f64::geometry::HGrid::key on power-of-two cell_width
    let n = 10_003usize;
    let xs = gen_f64_coords(n, 0xa1b2_c3d4_e5f6_0718, -16.0, 16.0);
    let ys = gen_f64_coords(n, 0xb2c3_d4e5_f607_1829, -16.0, 16.0);
    let zs = gen_f64_coords(n, 0xc3d4_e5f6_0718_293a, -16.0, 16.0);
    let cell_width = 0.125_f64;
    let inv_w = 1.0_f64 / cell_width;
    let origin = -32.0_f64;
    let offset: i64 = (origin * inv_w) as i64;
    let n_axis = 1024u32;

    let mut rx_b = vec![0u32; n];
    let mut ry_b = vec![0u32; n];
    let mut rz_b = vec![0u32; n];
    let mut rx_o = vec![0u32; n];
    let mut ry_o = vec![0u32; n];
    let mut rz_o = vec![0u32; n];

    unsafe {
        salva_rattle_quantify_3d_base(
            xs.as_ptr(), xs.len(), ys.as_ptr(), ys.len(), zs.as_ptr(), zs.len(),
            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
            rx_b.as_mut_ptr(), rx_b.len(), ry_b.as_mut_ptr(), ry_b.len(), rz_b.as_mut_ptr(), rz_b.len(), n,
        );
        salva_rattle_quantify_3d_opt(
            xs.as_ptr(), xs.len(), ys.as_ptr(), ys.len(), zs.as_ptr(), zs.len(),
            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
            rx_o.as_mut_ptr(), rx_o.len(), ry_o.as_mut_ptr(), ry_o.len(), rz_o.as_mut_ptr(), rz_o.len(), n,
        );
    }
    assert_eq!(rx_b, rx_o);
    assert_eq!(ry_b, ry_o);
    assert_eq!(rz_b, rz_o);

    let grid = salva3d_f64::geometry::HGrid::<usize>::new(cell_width);
    for i in 0..n {
        let p = nalgebra::Vector3::new(xs[i], ys[i], zs[i]);
        let k = grid.key(&p);
        assert_eq!(k.x, (rx_o[i] as i64) + offset, "x mismatch at i={i}");
        assert_eq!(k.y, (ry_o[i] as i64) + offset, "y mismatch at i={i}");
        assert_eq!(k.z, (rz_o[i] as i64) + offset, "z mismatch at i={i}");
    }
    println!("PARITY_PASS: 0 differences across rattle-base, rattle-opt, and salva3d-f64 HGrid::key (n={n} + edge suite)");
}

fn median_us(mut samples: Vec<f64>) -> (f64, f64, f64) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = samples.len() / 2;
    let med = if samples.len() % 2 == 1 {
        samples[mid]
    } else {
        0.5 * (samples[mid - 1] + samples[mid])
    };
    (med, samples[0], *samples.last().unwrap())
}

fn bench_rounds<F: FnMut() -> i64>(warmup: usize, rounds: usize, mut f: F) -> (f64, f64, f64, i64) {
    let mut acc = 0i64;
    for _ in 0..warmup {
        acc = acc.wrapping_add(black_box(f()));
    }
    let mut times = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = Instant::now();
        acc = acc.wrapping_add(black_box(f()));
        times.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    let (med, min, max) = median_us(times);
    (med, min, max, acc)
}

fn run_benchmarks(label: &str) {
    let rounds = 25usize;
    let warmup = 15usize;

    for &(n, tag) in &[(1_024usize, "small_1k"), (100_000usize, "large_100k")] {
        for &(cw64, cw_tag) in &[(0.125_f64, "pow2_0.125"), (0.05_f64, "nonpow2_0.05")] {
            let cw32 = cw64 as f32;
            let xs64 = gen_f64_coords(n, 0x1111_2222_3333_4444, -5.0, 5.0);
            let ys64 = gen_f64_coords(n, 0x5555_6666_7777_8888, -5.0, 5.0);
            let zs64 = gen_f64_coords(n, 0x9999_aaaa_bbbb_cccc, -5.0, 5.0);

            let pts3_32: Vec<nalgebra::Vector3<f32>> = (0..n)
                .map(|i| nalgebra::Vector3::new(xs64[i] as f32, ys64[i] as f32, zs64[i] as f32))
                .collect();
            let pts3_64: Vec<nalgebra::Vector3<f64>> = (0..n)
                .map(|i| nalgebra::Vector3::new(xs64[i], ys64[i], zs64[i]))
                .collect();
            let pts2_32: Vec<nalgebra::Vector2<f32>> = (0..n)
                .map(|i| nalgebra::Vector2::new(xs64[i] as f32, ys64[i] as f32))
                .collect();
            let pts2_64: Vec<nalgebra::Vector2<f64>> = (0..n)
                .map(|i| nalgebra::Vector2::new(xs64[i], ys64[i]))
                .collect();

            let g3_32 = salva3d::geometry::HGrid::<usize>::new(cw32);
            let (m3_32, min3_32, max3_32, s3_32) = bench_rounds(warmup, rounds, || {
                let mut sum = 0i64;
                for p in &pts3_32 {
                    let k = g3_32.key(p);
                    sum = sum.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131));
                }
                sum
            });

            let g3_64 = salva3d_f64::geometry::HGrid::<usize>::new(cw64);
            let (m3_64, min3_64, max3_64, s3_64) = bench_rounds(warmup, rounds, || {
                let mut sum = 0i64;
                for p in &pts3_64 {
                    let k = g3_64.key(p);
                    sum = sum.wrapping_add(k.x ^ k.y.wrapping_mul(31) ^ k.z.wrapping_mul(131));
                }
                sum
            });

            let g2_32 = salva2d::geometry::HGrid::<usize>::new(cw32);
            let (m2_32, min2_32, max2_32, s2_32) = bench_rounds(warmup, rounds, || {
                let mut sum = 0i64;
                for p in &pts2_32 {
                    let k = g2_32.key(p);
                    sum = sum.wrapping_add(k.x ^ k.y.wrapping_mul(31));
                }
                sum
            });

            let g2_64 = salva2d_f64::geometry::HGrid::<usize>::new(cw64);
            let (m2_64, min2_64, max2_64, s2_64) = bench_rounds(warmup, rounds, || {
                let mut sum = 0i64;
                for p in &pts2_64 {
                    let k = g2_64.key(p);
                    sum = sum.wrapping_add(k.x ^ k.y.wrapping_mul(31));
                }
                sum
            });

            println!("BENCH,{label},key_salva3d_f32,{tag},{cw_tag},med_us={m3_32:.2},min_us={min3_32:.2},max_us={max3_32:.2},chk={s3_32}");
            println!("BENCH,{label},key_salva3d_f64,{tag},{cw_tag},med_us={m3_64:.2},min_us={min3_64:.2},max_us={max3_64:.2},chk={s3_64}");
            println!("BENCH,{label},key_salva2d_f32,{tag},{cw_tag},med_us={m2_32:.2},min_us={min2_32:.2},max_us={max2_32:.2},chk={s2_32}");
            println!("BENCH,{label},key_salva2d_f64,{tag},{cw_tag},med_us={m2_64:.2},min_us={min2_64:.2},max_us={max2_64:.2},chk={s2_64}");

            if label == "native_backport" {
                let inv_w = 1.0_f64 / cw64;
                let origin = -16.0_f64;
                let n_axis = 4096u32;
                let mut rx = vec![0u32; n];
                let mut ry = vec![0u32; n];
                let mut rz = vec![0u32; n];

                let (mrb, minrb, maxrb, srb) = bench_rounds(warmup, rounds, || {
                    unsafe {
                        salva_rattle_quantify_3d_base(
                            xs64.as_ptr(), xs64.len(), ys64.as_ptr(), ys64.len(), zs64.as_ptr(), zs64.len(),
                            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
                            rx.as_mut_ptr(), rx.len(), ry.as_mut_ptr(), ry.len(), rz.as_mut_ptr(), rz.len(), n,
                        );
                    }
                    (rx[0] ^ ry[n - 1] ^ rz[n / 2]) as i64
                });

                let (mro, minro, maxro, sro) = bench_rounds(warmup, rounds, || {
                    unsafe {
                        salva_rattle_quantify_3d_opt(
                            xs64.as_ptr(), xs64.len(), ys64.as_ptr(), ys64.len(), zs64.as_ptr(), zs64.len(),
                            origin, origin, origin, inv_w, n_axis, n_axis, n_axis,
                            rx.as_mut_ptr(), rx.len(), ry.as_mut_ptr(), ry.len(), rz.as_mut_ptr(), rz.len(), n,
                        );
                    }
                    (rx[0] ^ ry[n - 1] ^ rz[n / 2]) as i64
                });
                println!("BENCH,rattle_ffi,rattle_base_3d_f64,{tag},{cw_tag},med_us={mrb:.2},min_us={minrb:.2},max_us={maxrb:.2},chk={srb}");
                println!("BENCH,rattle_ffi,rattle_opt_3d_f64,{tag},{cw_tag},med_us={mro:.2},min_us={minro:.2},max_us={maxro:.2},chk={sro}");
            }
        }
    }

    // Realistic dense SPH fluid block (46x46x48 = 101,568 particles, particle_radius=0.025, h=0.1 and h=0.125)
    let sph_pts_32 = gen_sph_block_3d_f32(46, 46, 48, 0.05);
    let sph_pts_64: Vec<nalgebra::Vector3<f64>> = sph_pts_32
        .iter()
        .map(|p| nalgebra::Vector3::new(f64::from(p.x), f64::from(p.y), f64::from(p.z)))
        .collect();
    for &(h64, h_tag) in &[(0.125_f64, "pow2_0.125"), (0.1_f64, "nonpow2_0.1")] {
        let h32 = h64 as f32;
        let fluid32 = salva3d::object::Fluid::new(
            sph_pts_32.clone(),
            0.025,
            1000.0,
            salva3d::object::interaction_groups::InteractionGroups::default(),
        );
        let fluids32 = [fluid32];
        let mut grid32 = salva3d::geometry::HGrid::new(h32);
        let (m32, min32, max32, c32) = bench_rounds(10, rounds, || {
            grid32.clear();
            salva3d::geometry::insert_fluids_to_grid(&fluids32, &mut grid32);
            grid32.inner_table().len() as i64
        });

        let fluid64 = salva3d_f64::object::Fluid::new(
            sph_pts_64.clone(),
            0.025,
            1000.0,
            salva3d_f64::object::interaction_groups::InteractionGroups::default(),
        );
        let fluids64 = [fluid64];
        let mut grid64 = salva3d_f64::geometry::HGrid::new(h64);
        let (m64, min64, max64, c64) = bench_rounds(10, rounds, || {
            grid64.clear();
            salva3d_f64::geometry::insert_fluids_to_grid(&fluids64, &mut grid64);
            grid64.inner_table().len() as i64
        });
        println!("BENCH,{label},insert_fluids_salva3d_f32,sph_block_101k,{h_tag},med_us={m32:.2},min_us={min32:.2},max_us={max32:.2},cells={c32}");
        println!("BENCH,{label},insert_fluids_salva3d_f64,sph_block_101k,{h_tag},med_us={m64:.2},min_us={min64:.2},max_us={max64:.2},cells={c64}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let label = args.get(2).map(|s| s.as_str()).unwrap_or("run");
    match mode {
        "parity" => run_parity(),
        "bench" => run_benchmarks(label),
        _ => {
            run_parity();
            run_benchmarks(label);
        }
    }
}
