#include "salva_rattle.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    const size_t n = 19;
    double xs[19] = {
        -100.0, -2.5, -2.0, -1.9999, -0.5, -0.0, 0.0, 0.25,
        0.5, 1.0, 1.9999, 2.0, 3.5, 5.9999, 6.0, 10.0,
        NAN, INFINITY, -INFINITY
    };
    uint32_t out_base[19] = {0};
    uint32_t out_opt[19] = {0};

    salva_rattle_quantify_axis_base(xs, n, -2.0, 2.0, 16, out_base, n, n);
    salva_rattle_quantify_axis_opt(xs, n, -2.0, 2.0, 16, out_opt, n, n);

    for (size_t i = 0; i < n; i++) {
        if (out_base[i] != out_opt[i]) {
            fprintf(stderr, "C ABI mismatch at %zu: base=%u opt=%u\n", i, out_base[i], out_opt[i]);
            return 1;
        }
    }
    printf("C_HEADER_PARITY_PASS: %zu/19 exact\n", n);
    return 0;
}
