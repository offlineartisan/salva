#ifndef SALVA_RATTLE_H
#define SALVA_RATTLE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Scalar batch axis quantization (salva_base, proved total, 0 axioms).
 * Computes clamped magic-2^52 floor((vals[i] - origin) * inv_cell_width) in [0, n_axis - 1].
 *
 * Preconditions:
 *   - n_axis > 0
 *   - vals_ptr != NULL with vals_len >= n
 *   - out_ptr  != NULL with out_len  >= n (non-aliasing with vals_ptr)
 */
void salva_rattle_quantify_axis_base(
    const double *vals_ptr,
    size_t vals_len,
    double origin,
    double inv_cell_width,
    uint32_t n_axis,
    uint32_t *out_ptr,
    size_t out_len,
    size_t n
);

/*
 * 8-wide AVX2 f64x4 batch axis quantization (salva_opt, proved total, 0 axioms).
 * Proved bit-identical to salva_rattle_quantify_axis_base for every lane.
 *
 * Preconditions:
 *   - n_axis > 0
 *   - vals_ptr != NULL with vals_len >= n
 *   - out_ptr  != NULL with out_len  >= n (non-aliasing with vals_ptr)
 */
void salva_rattle_quantify_axis_opt(
    const double *vals_ptr,
    size_t vals_len,
    double origin,
    double inv_cell_width,
    uint32_t n_axis,
    uint32_t *out_ptr,
    size_t out_len,
    size_t n
);

/*
 * Scalar 3D SoA batch quantization (salva_base, proved total, 0 axioms).
 *
 * Preconditions:
 *   - nx > 0, ny > 0, nz > 0
 *   - xs_len, ys_len, zs_len, out_x_len, out_y_len, out_z_len >= n
 *   - output slices non-overlapping and non-aliasing with input slices
 */
void salva_rattle_quantify_3d_base(
    const double *xs_ptr,
    size_t xs_len,
    const double *ys_ptr,
    size_t ys_len,
    const double *zs_ptr,
    size_t zs_len,
    double ox,
    double oy,
    double oz,
    double inv_cell_width,
    uint32_t nx,
    uint32_t ny,
    uint32_t nz,
    uint32_t *out_x_ptr,
    size_t out_x_len,
    uint32_t *out_y_ptr,
    size_t out_y_len,
    uint32_t *out_z_ptr,
    size_t out_z_len,
    size_t n
);

/*
 * 8-wide AVX2 f64x4 3D SoA batch quantization (salva_opt, proved total, 0 axioms).
 * Proved bit-identical to salva_rattle_quantify_3d_base for every particle and axis.
 *
 * Preconditions:
 *   - nx > 0, ny > 0, nz > 0
 *   - xs_len, ys_len, zs_len, out_x_len, out_y_len, out_z_len >= n
 *   - output slices non-overlapping and non-aliasing with input slices
 */
void salva_rattle_quantify_3d_opt(
    const double *xs_ptr,
    size_t xs_len,
    const double *ys_ptr,
    size_t ys_len,
    const double *zs_ptr,
    size_t zs_len,
    double ox,
    double oy,
    double oz,
    double inv_cell_width,
    uint32_t nx,
    uint32_t ny,
    uint32_t nz,
    uint32_t *out_x_ptr,
    size_t out_x_len,
    uint32_t *out_y_ptr,
    size_t out_y_len,
    uint32_t *out_z_ptr,
    size_t out_z_len,
    size_t n
);

#ifdef __cplusplus
}
#endif

#endif /* SALVA_RATTLE_H */
