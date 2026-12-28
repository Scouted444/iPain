/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Part of Accelerate.c, which includes this once for float (vDSP_vadd) and once
// for double (vDSP_vaddD). T is the type, F() the name, M() a math function.

typedef struct { T *re, *im; } F(Split);
#define Split F(Split)

// === Elements of vectors ===
#define UNARY(name, x) EXPORT void F(name)(const T *A, L IA, T *C, L IC, U N) { EACH { T a = A[i * IA]; C[i * IC] = x; } }
UNARY(vDSP_vabs, M(fabs)(a)) UNARY(vDSP_vneg, -a) UNARY(vDSP_vnabs, -M(fabs)(a)) UNARY(vDSP_vsq, a * a) UNARY(vDSP_vssq, a * M(fabs)(a)) UNARY(vDSP_vfrac, a - M(trunc)(a))
#define BINARY(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, L IB, T *C, L IC, U N) { EACH { T a = A[i * IA], b = B[i * IB]; C[i * IC] = x; } }
// The first operand of these two is the one that's subtracted or divided by.
BINARY(vDSP_vsub, b - a) BINARY(vDSP_vdiv, b / a)
BINARY(vDSP_vadd, a + b) BINARY(vDSP_vmul, a * b) BINARY(vDSP_vdist, M(sqrt)(a * a + b * b)) BINARY(vDSP_vmax, a > b ? a : b) BINARY(vDSP_vmin, a < b ? a : b) BINARY(vDSP_vmaxmg, M(fmax)(M(fabs)(a), M(fabs)(b))) BINARY(vDSP_vminmg, M(fmin)(M(fabs)(a), M(fabs)(b)))
#define SCALAR(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, T *C, L IC, U N) { T b = *B; EACH { T a = A[i * IA]; C[i * IC] = x; } }
SCALAR(vDSP_vsadd, a + b) SCALAR(vDSP_vsmul, a * b) SCALAR(vDSP_vsdiv, a / b) SCALAR(vDSP_vthr, a >= b ? a : b) SCALAR(vDSP_vthres, a >= b ? a : 0)
EXPORT void F(vDSP_svdiv)(const T *A, const T *B, L IB, T *C, L IC, U N) { T a = *A; EACH C[i * IC] = a / B[i * IB]; }
#define TERNARY(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, L IB, const T *C, L IC, T *D, L ID, U N) { EACH { T a = A[i * IA], b = B[i * IB], c = C[i * IC]; D[i * ID] = x; } }
TERNARY(vDSP_vam, (a + b) * c) TERNARY(vDSP_vsbm, (a - b) * c) TERNARY(vDSP_vma, a * b + c) TERNARY(vDSP_vmsb, a * b - c)
#define TERNARY_S(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, L IB, const T *C, T *D, L ID, U N) { T c = *C; EACH { T a = A[i * IA], b = B[i * IB]; D[i * ID] = x; } }
TERNARY_S(vDSP_vasm, (a + b) * c) TERNARY_S(vDSP_vsbsm, (a - b) * c) TERNARY_S(vDSP_vmsa, a * b + c) TERNARY_S(vDSP_vintb, a + c * (b - a))
EXPORT void F(vDSP_vsma)(const T *A, L IA, const T *B, const T *C, L IC, T *D, L ID, U N) { T b = *B; EACH D[i * ID] = A[i * IA] * b + C[i * IC]; }
EXPORT void F(vDSP_vsmsb)(const T *A, L IA, const T *B, const T *C, L IC, T *D, L ID, U N) { T b = *B; EACH D[i * ID] = A[i * IA] * b - C[i * IC]; }
#define LIMITS(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, const T *C, T *D, L ID, U N) { T b = *B, c = *C; EACH { T a = A[i * IA]; D[i * ID] = x; } }
LIMITS(vDSP_vsmsa, a * b + c) LIMITS(vDSP_vclip, a < b ? b : a > c ? c : a) LIMITS(vDSP_viclip, a <= b || a >= c ? a : a < 0 ? b : c) LIMITS(vDSP_vlim, a >= b ? c : -c) LIMITS(vDSP_vthrsc, a >= b ? c : -c)
EXPORT void F(vDSP_vsmsma)(const T *A, L IA, const T *B, const T *C, L IC, const T *D, T *E, L IE, U N) { T b = *B, d = *D; EACH E[i * IE] = A[i * IA] * b + C[i * IC] * d; }
#define FOUR(name, x) EXPORT void F(name)(const T *A, L IA, const T *B, L IB, const T *C, L IC, const T *D, L ID, T *E, L IE, U N) { EACH { T a = A[i * IA], b = B[i * IB], c = C[i * IC], d = D[i * ID]; E[i * IE] = x; } }
FOUR(vDSP_vaam, (a + b) * (c + d)) FOUR(vDSP_vsbsbm, (a - b) * (c - d)) FOUR(vDSP_vasbm, (a + b) * (c - d)) FOUR(vDSP_vmma, a * b + c * d) FOUR(vDSP_vmmsb, a * b - c * d) FOUR(vDSP_vpythg, M(sqrt)((a - c) * (a - c) + (b - d) * (b - d)))
EXPORT void F(vDSP_vaddsub)(const T *A, L IA, const T *B, L IB, T *C, L IC, T *D, L ID, U N) { EACH { T a = A[i * IA], b = B[i * IB]; C[i * IC] = b + a; D[i * ID] = b - a; } }

// === Making and moving vectors ===
EXPORT void F(vDSP_vclr)(T *C, L IC, U N) { EACH C[i * IC] = 0; } EXPORT void F(vDSP_vfill)(const T *A, T *C, L IC, U N) { T a = *A; EACH C[i * IC] = a; }
EXPORT void F(vDSP_vramp)(const T *A, const T *B, T *C, L IC, U N) { T a = *A, b = *B; EACH C[i * IC] = a + (T)i * b; }
EXPORT void F(vDSP_vgen)(const T *A, const T *B, T *C, L IC, U N) { T a = *A, b = *B; EACH C[i * IC] = N > 1 ? a + (b - a) * (T)i / (T)(N - 1) : a; }
EXPORT void F(vDSP_vrampmul)(const T *A, L IA, T *Start, const T *Step, T *C, L IC, U N) { T s = *Start; EACH { C[i * IC] = A[i * IA] * s; s += *Step; } *Start = s; }
EXPORT void F(vDSP_vrampmul2)(const T *A, const T *B, L I, T *Start, const T *Step, T *C, T *D, L O, U N) { T s = *Start; EACH { C[i * O] = A[i * I] * s; D[i * O] = B[i * I] * s; s += *Step; } *Start = s; }
EXPORT void F(vDSP_vrampmuladd)(const T *A, L IA, T *Start, const T *Step, T *C, L IC, U N) { T s = *Start; EACH { C[i * IC] += A[i * IA] * s; s += *Step; } *Start = s; }
EXPORT void F(vDSP_vrvrs)(T *C, L IC, U N) { for (U i = 0; i < N / 2; i++) { T t = C[i * IC]; C[i * IC] = C[(N - 1 - i) * IC]; C[(N - 1 - i) * IC] = t; } }
EXPORT void F(vDSP_vswap)(T *A, L IA, T *B, L IB, U N) { EACH { T t = A[i * IA]; A[i * IA] = B[i * IB]; B[i * IB] = t; } }
EXPORT void F(vDSP_vlint)(const T *A, const T *B, L IB, T *C, L IC, U N, U size) { EACH { T b = B[i * IB]; L p = (L)b; T f = b - (T)p; C[i * IC] = f != 0 ? A[p] + f * (A[p + 1] - A[p]) : A[p]; } }
EXPORT void F(vDSP_vindex)(const T *A, const T *B, L IB, T *C, L IC, U N) { EACH C[i * IC] = A[(L)B[i * IB]]; }
EXPORT void F(vDSP_vgathr)(const T *A, const U *B, L IB, T *C, L IC, U N) { EACH C[i * IC] = A[B[i * IB] - 1]; }
EXPORT void F(vDSP_mmov)(const T *A, T *C, U columns, U rows, U TA, U TC) { for (U y = 0; y < rows; y++) for (U x = 0; x < columns; x++) C[y * TC + x] = A[y * TA + x]; }
EXPORT void F(vDSP_mtrans)(const T *A, L IA, T *C, L IC, U rows, U columns) { for (U y = 0; y < rows; y++) for (U x = 0; x < columns; x++) C[(L)(y * columns + x) * IC] = A[(L)(x * rows + y) * IA]; }
EXPORT void F(vDSP_mmul)(const T *A, L IA, const T *B, L IB, T *C, L IC, U rows, U columns, U P) { for (U y = 0; y < rows; y++) for (U x = 0; x < columns; x++) { T s = 0; for (U p = 0; p < P; p++) s += A[(L)(y * P + p) * IA] * B[(L)(p * columns + x) * IB]; C[(L)(y * columns + x) * IC] = s; } }
static int F(up)(const void *a, const void *b) { T x = *(const T *)a, y = *(const T *)b; return (x > y) - (x < y); } static int F(down)(const void *a, const void *b) { return F(up)(b, a); }
EXPORT void F(vDSP_vsort)(T *C, U N, int order) { qsort(C, N, sizeof(T), order < 0 ? F(down) : F(up)); }
typedef struct { T value; U index; } F(Indexed); static int F(upIndexed)(const void *a, const void *b) { const F(Indexed) *x = a, *y = b; return x->value != y->value ? (x->value > y->value) - (x->value < y->value) : (x->index > y->index) - (x->index < y->index); }
EXPORT void F(vDSP_vsorti)(const T *C, U *I, U *unused, U N, int order) { F(Indexed) *t = malloc(N * sizeof *t); EACH t[i] = (F(Indexed)){order < 0 ? -C[I[i]] : C[I[i]], I[i]}; qsort(t, N, sizeof *t, F(upIndexed)); EACH I[i] = t[i].index; free(t); }

// === One number from a vector ===
EXPORT void F(vDSP_sve)(const T *A, L IA, T *C, U N) { T s = 0; EACH s += A[i * IA]; *C = s; }
EXPORT void F(vDSP_svemg)(const T *A, L IA, T *C, U N) { T s = 0; EACH s += M(fabs)(A[i * IA]); *C = s; }
EXPORT void F(vDSP_svesq)(const T *A, L IA, T *C, U N) { T s = 0; EACH s += A[i * IA] * A[i * IA]; *C = s; }
EXPORT void F(vDSP_svs)(const T *A, L IA, T *C, U N) { T s = 0; EACH s += A[i * IA] * M(fabs)(A[i * IA]); *C = s; }
EXPORT void F(vDSP_sve_svesq)(const T *A, L IA, T *C, T *D, U N) { F(vDSP_sve)(A, IA, C, N); F(vDSP_svesq)(A, IA, D, N); }
#define MEAN(name, sum) EXPORT void F(name)(const T *A, L IA, T *C, U N) { F(sum)(A, IA, C, N); *C /= (T)N; }
MEAN(vDSP_meanv, vDSP_sve) MEAN(vDSP_meamgv, vDSP_svemg) MEAN(vDSP_measqv, vDSP_svesq) MEAN(vDSP_mvessq, vDSP_svs)
EXPORT void F(vDSP_rmsqv)(const T *A, L IA, T *C, U N) { F(vDSP_measqv)(A, IA, C, N); *C = M(sqrt)(*C); }
EXPORT void F(vDSP_normalize)(const T *A, L IA, T *C, L IC, T *mean, T *deviation, U N) { T m, d = 0; F(vDSP_meanv)(A, IA, &m, N); EACH d += (A[i * IA] - m) * (A[i * IA] - m); d = M(sqrt)(d / (T)N); *mean = m; *deviation = d; if (C) EACH C[i * IC] = (A[i * IA] - m) / d; }
EXPORT void F(vDSP_dotpr)(const T *A, L IA, const T *B, L IB, T *C, U N) { T s = 0; EACH s += A[i * IA] * B[i * IB]; *C = s; }
EXPORT void F(vDSP_distancesq)(const T *A, L IA, const T *B, L IB, T *C, U N) { T s = 0; EACH { T d = A[i * IA] - B[i * IB]; s += d * d; } *C = s; }
#define EXTREME(name, start, x, better) EXPORT void F(name##i)(const T *A, L IA, T *C, U *I, U N) { T r = start; U at = 0; EACH { T a = A[i * IA]; a = x; if (a better r) { r = a; at = i * IA; } } *C = r; if (I) *I = at; } EXPORT void F(name)(const T *A, L IA, T *C, U N) { F(name##i)(A, IA, C, NULL, N); }
EXTREME(vDSP_maxv, -__builtin_inf(), a, >) EXTREME(vDSP_minv, __builtin_inf(), a, <) EXTREME(vDSP_maxmgv, 0, M(fabs)(a), >) EXTREME(vDSP_minmgv, __builtin_inf(), M(fabs)(a), <)
EXPORT void F(vDSP_nzcros)(const T *A, L IA, U most, U *C, U *D, U N) { U found = 0; *C = 0; for (U i = 1; i < N && found < most; i++) if ((A[i * IA] < 0) != (A[(i - 1) * IA] < 0) && ++found == most) *C = i * IA; *D = found; }

// === Filters ===
EXPORT void F(vDSP_conv)(const T *A, L IA, const T *B, L IB, T *C, L IC, U N, U P) { EACH { T s = 0; for (U p = 0; p < P; p++) s += A[(L)(i + p) * IA] * B[(L)p * IB]; C[i * IC] = s; } }
EXPORT void F(vDSP_desamp)(const T *A, L step, const T *B, T *C, U N, U P) { EACH { T s = 0; for (U p = 0; p < P; p++) s += A[(L)i * step + (L)p] * B[p]; C[i] = s; } }
EXPORT void F(vDSP_vswsum)(const T *A, L IA, T *C, L IC, U N, U P) { EACH { T s = 0; for (U p = 0; p < P; p++) s += A[(L)(i + p) * IA]; C[i * IC] = s; } }
EXPORT void F(vDSP_vswmax)(const T *A, L IA, T *C, L IC, U N, U P) { EACH { T s = A[i * IA]; for (U p = 1; p < P; p++) s = M(fmax)(s, A[(L)(i + p) * IA]); C[i * IC] = s; } }
EXPORT void F(vDSP_vrsum)(const T *A, L IA, const T *S, T *C, L IC, U N) { T s = 0, by = *S; EACH { if (i) s += by * A[i * IA]; C[i * IC] = s; } }
EXPORT void F(vDSP_vpoly)(const T *A, L IA, const T *B, L IB, T *C, L IC, U N, U P) { EACH { T b = B[i * IB], s = 0; for (U p = 0; p <= P; p++) s = s * b + A[(L)p * IA]; C[i * IC] = s; } }
EXPORT void F(vDSP_deq22)(const T *A, L IA, const T *B, T *C, L IC, U N) { for (L i = 2; i < (L)N + 2; i++) C[i * IC] = A[i * IA] * B[0] + A[(i - 1) * IA] * B[1] + A[(i - 2) * IA] * B[2] - C[(i - 1) * IC] * B[3] - C[(i - 2) * IC] * B[4]; }
EXPORT void F(vDSP_imgfir)(const T *A, U rows, U columns, const T *B, T *C, U P, U Q) { for (U y = 0; y < rows; y++) for (U x = 0; x < columns; x++) { T s = 0; if (y >= P / 2 && y + P / 2 < rows && x >= Q / 2 && x + Q / 2 < columns) for (U p = 0; p < P; p++) for (U q = 0; q < Q; q++) s += A[(y + p - P / 2) * columns + x + q - Q / 2] * B[p * Q + q]; C[y * columns + x] = s; } }
EXPORT void F(vDSP_f3x3)(const T *A, U rows, U columns, const T *B, T *C) { F(vDSP_imgfir)(A, rows, columns, B, C, 3, 3); } EXPORT void F(vDSP_f5x5)(const T *A, U rows, U columns, const T *B, T *C) { F(vDSP_imgfir)(A, rows, columns, B, C, 5, 5); }
#define WINDOW(name, x) EXPORT void F(name)(T *C, U N, int flags) { U count = flags & 1 ? (N + 1) / 2 : N; for (U i = 0; i < count; i++) { double t = 2 * PI * i / N; C[i] = x; } }
WINDOW(vDSP_hann_window, (flags & 2 ? 0.8165 : 0.5) * (1 - cos(t))) WINDOW(vDSP_hamm_window, 0.54 - 0.46 * cos(t)) WINDOW(vDSP_blkman_window, 0.42 - 0.5 * cos(t) + 0.08 * cos(2 * t))
EXPORT void F(vDSP_vdbcon)(const T *A, L IA, const T *B, T *C, L IC, U N, unsigned amplitude) { T b = *B; EACH C[i * IC] = (amplitude ? 20 : 10) * M(log10)(A[i * IA] / b); }
typedef struct { U sections, channels; T *coefficients, *state; } F(Biquad);
EXPORT F(Biquad) *F(vDSP_biquadm_CreateSetup)(const double *c, U sections, U channels) { F(Biquad) *s = calloc(1, sizeof *s); U n = 5 * sections * channels; s->sections = sections; s->channels = channels; s->coefficients = malloc(n * sizeof(T)); for (U i = 0; i < n; i++) s->coefficients[i] = c[i]; s->state = calloc((2 * sections + 2) * channels, sizeof(T)); return s; }
EXPORT void F(vDSP_biquadm_DestroySetup)(F(Biquad) *s) { if (!s) return; free(s->coefficients); free(s->state); free(s); } EXPORT void F(vDSP_biquadm_ResetState)(F(Biquad) *s) { memset(s->state, 0, (2 * s->sections + 2) * s->channels * sizeof(T)); }
EXPORT F(Biquad) *F(vDSP_biquad_CreateSetup)(const double *c, U sections) { return F(vDSP_biquadm_CreateSetup)(c, sections, 1); } EXPORT void F(vDSP_biquad_DestroySetup)(F(Biquad) *s) { F(vDSP_biquadm_DestroySetup)(s); }
// The state is the last two inputs of the first section and the last two outputs of each.
static void F(filter)(const T *c, U step, U sections, T *state, const T *X, L IX, T *Y, L IY, U N) { EACH { T x = X[i * IX]; for (U s = 0; s < sections; s++) { const T *k = c + 5 * s * step; T *in = state + 2 * s, *out = in + 2; T y = k[0] * x + k[1] * in[1] + k[2] * in[0] - k[3] * out[1] - k[4] * out[0]; in[0] = in[1]; in[1] = x; x = y; } state[2 * sections] = state[2 * sections + 1]; state[2 * sections + 1] = x; Y[i * IY] = x; } }
EXPORT void F(vDSP_biquad)(const F(Biquad) *s, T *delay, const T *X, L IX, T *Y, L IY, U N) { F(filter)(s->coefficients, 1, s->sections, delay, X, IX, Y, IY, N); }
EXPORT void F(vDSP_biquadm)(F(Biquad) *s, const T **X, L IX, T **Y, L IY, U N) { for (U c = 0; c < s->channels; c++) F(filter)(s->coefficients + 5 * c, s->channels, s->sections, s->state + c * (2 * s->sections + 2), X[c], IX, Y[c], IY, N); }

// === Conversions ===
#define TO(name, from) EXPORT void F(name)(const from *A, L IA, T *C, L IC, U N) { EACH C[i * IC] = A[i * IA]; }
#define FROM(name, to, x) EXPORT void F(name)(const T *A, L IA, to *C, L IC, U N) { EACH { T a = A[i * IA]; C[i * IC] = (to)(long)(x); } }
TO(vDSP_vflt8, int8_t) TO(vDSP_vflt16, int16_t) TO(vDSP_vflt32, int32_t) TO(vDSP_vfltu8, uint8_t) TO(vDSP_vfltu16, uint16_t) TO(vDSP_vfltu32, uint32_t)
FROM(vDSP_vfix8, int8_t, a) FROM(vDSP_vfix16, int16_t, a) FROM(vDSP_vfix32, int32_t, a) FROM(vDSP_vfixu8, uint8_t, a) FROM(vDSP_vfixu16, uint16_t, a) FROM(vDSP_vfixu32, uint32_t, a)
FROM(vDSP_vfixr8, int8_t, M(rint)(a)) FROM(vDSP_vfixr16, int16_t, M(rint)(a)) FROM(vDSP_vfixr32, int32_t, M(rint)(a)) FROM(vDSP_vfixru8, uint8_t, M(rint)(a)) FROM(vDSP_vfixru16, uint16_t, M(rint)(a)) FROM(vDSP_vfixru32, uint32_t, M(rint)(a))

// === Complex numbers. Strides of interleaved ones count single numbers. ===
EXPORT void F(vDSP_ctoz)(const T *C, L IC, const Split *Z, L IZ, U N) { EACH { Z->re[i * IZ] = C[i * IC]; Z->im[i * IZ] = C[i * IC + 1]; } } EXPORT void F(vDSP_ztoc)(const Split *Z, L IZ, T *C, L IC, U N) { EACH { C[i * IC] = Z->re[i * IZ]; C[i * IC + 1] = Z->im[i * IZ]; } }
EXPORT void F(vDSP_polar)(const T *A, L IA, T *C, L IC, U N) { EACH { T x = A[i * IA], y = A[i * IA + 1]; C[i * IC] = M(sqrt)(x * x + y * y); C[i * IC + 1] = M(atan2)(y, x); } } EXPORT void F(vDSP_rect)(const T *A, L IA, T *C, L IC, U N) { EACH { T r = A[i * IA], t = A[i * IA + 1]; C[i * IC] = r * M(cos)(t); C[i * IC + 1] = r * M(sin)(t); } }
#define FROM_Z(name, x) EXPORT void F(name)(const Split *A, L IA, T *C, L IC, U N) { EACH { T a = A->re[i * IA], b = A->im[i * IA]; C[i * IC] = x; } }
FROM_Z(vDSP_zvabs, M(sqrt)(a * a + b * b)) FROM_Z(vDSP_zvmags, a * a + b * b) FROM_Z(vDSP_zvphas, M(atan2)(b, a))
EXPORT void F(vDSP_zvmgsa)(const Split *A, L IA, const T *B, L IB, T *C, L IC, U N) { EACH { T a = A->re[i * IA], b = A->im[i * IA]; C[i * IC] = a * a + b * b + B[i * IB]; } } EXPORT void F(vDSP_zaspec)(const Split *A, T *C, U N) { EACH C[i] += A->re[i] * A->re[i] + A->im[i] * A->im[i]; }
#define UNARY_Z(name, x, y) EXPORT void F(name)(const Split *A, L IA, const Split *C, L IC, U N) { EACH { T a = A->re[i * IA], b = A->im[i * IA]; C->re[i * IC] = x; C->im[i * IC] = y; } }
UNARY_Z(vDSP_zvmov, a, b) UNARY_Z(vDSP_zvconj, a, -b) UNARY_Z(vDSP_zvneg, -a, -b)
#define BINARY_Z(name, x, y) EXPORT void F(name)(const Split *A, L IA, const Split *B, L IB, const Split *C, L IC, U N) { EACH { T a = A->re[i * IA], b = A->im[i * IA], c = B->re[i * IB], d = B->im[i * IB]; C->re[i * IC] = x; C->im[i * IC] = y; } }
BINARY_Z(vDSP_zvadd, a + c, b + d) BINARY_Z(vDSP_zvsub, a - c, b - d) BINARY_Z(vDSP_zvdiv, (c * a + d * b) / (a * a + b * b), (d * a - c * b) / (a * a + b * b))
EXPORT void F(vDSP_zvmul)(const Split *A, L IA, const Split *B, L IB, const Split *C, L IC, U N, int conjugate) { EACH { T a = A->re[i * IA], b = conjugate < 0 ? -A->im[i * IA] : A->im[i * IA], c = B->re[i * IB], d = B->im[i * IB]; C->re[i * IC] = a * c - b * d; C->im[i * IC] = a * d + b * c; } }
#define REAL_Z(name, x, y) EXPORT void F(name)(const Split *A, L IA, const T *B, L IB, const Split *C, L IC, U N) { EACH { T a = A->re[i * IA], b = A->im[i * IA], c = B[i * IB]; C->re[i * IC] = x; C->im[i * IC] = y; } }
REAL_Z(vDSP_zrvmul, a * c, b * c) REAL_Z(vDSP_zrvdiv, a / c, b / c) REAL_Z(vDSP_zrvadd, a + c, b) REAL_Z(vDSP_zrvsub, a - c, b)
#define TERNARY_Z(name, sign) EXPORT void F(name)(const Split *A, L IA, const Split *B, L IB, const Split *C, L IC, const Split *D, L ID, U N) { EACH { T a = A->re[i * IA], b = sign A->im[i * IA], c = B->re[i * IB], d = B->im[i * IB], x = C->re[i * IC], y = C->im[i * IC]; D->re[i * ID] = a * c - b * d + x; D->im[i * ID] = a * d + b * c + y; } }
TERNARY_Z(vDSP_zvma, +) TERNARY_Z(vDSP_zvcma, -)
EXPORT void F(vDSP_zvzsml)(const Split *A, L IA, const Split *B, const Split *C, L IC, U N) { F(vDSP_zvmul)(A, IA, B, 0, C, IC, N, 1); } EXPORT void F(vDSP_zvfill)(const Split *A, const Split *C, L IC, U N) { F(vDSP_zvmov)(A, 0, C, IC, N); }
#define DOT_Z(name, sign) EXPORT void F(name)(const Split *A, L IA, const Split *B, L IB, const Split *C, U N) { T x = 0, y = 0; EACH { T a = A->re[i * IA], b = sign A->im[i * IA], c = B->re[i * IB], d = B->im[i * IB]; x += a * c - b * d; y += a * d + b * c; } *C->re = x; *C->im = y; }
DOT_Z(vDSP_zdotpr, +) DOT_Z(vDSP_zidotpr, -)

// === Fourier transforms ===
// Lengths are products of 2, 3 and 5. The table has all the roots of one.
typedef struct { U length; int direction, kind; T *cosine, *sine; } F(Table);
static F(Table) *F(table)(U length) { F(Table) *t = calloc(1, sizeof *t); t->length = length; t->cosine = malloc(2 * length * sizeof(T)); t->sine = t->cosine + length; for (U i = 0; i < length; i++) { double a = 2 * PI * i / length; t->cosine[i] = cos(a); t->sine[i] = sin(a); } return t; }
static void F(freeTable)(F(Table) *t) { if (t) { free(t->cosine); free(t); } }
// Each step splits the input into p shorter ones. out has no stride.
static void F(split)(const F(Table) *t, int sign, U n, const T *ar, const T *ai, L stride, T *r, T *m) {
	if (n == 1) { *r = *ar; *m = *ai; return; }
	U p = n % 4 == 0 ? 4 : n % 2 == 0 ? 2 : n % 3 == 0 ? 3 : 5, q = n / p, step = t->length / n; if (n % p) { p = n; q = 1; }
	for (U k = 0; k < p; k++) F(split)(t, sign, q, ar + (L)k * stride, ai + (L)k * stride, stride * (L)p, r + k * q, m + k * q);
	T x[p], y[p];
	for (U k = 0; k < q; k++) {
		for (U j = 0; j < p; j++) { U w = j * k * step; T c = t->cosine[w], s = sign * t->sine[w], a = r[j * q + k], b = m[j * q + k]; x[j] = a * c - b * s; y[j] = a * s + b * c; }
		if (p == 4) {
			T a = x[0] + x[2], b = y[0] + y[2], c = x[0] - x[2], d = y[0] - y[2], e = x[1] + x[3], f = y[1] + y[3], g = sign * (x[1] - x[3]), h = sign * (y[1] - y[3]);
			r[k] = a + e; m[k] = b + f; r[k + q] = c - h; m[k + q] = d + g; r[k + 2 * q] = a - e; m[k + 2 * q] = b - f; r[k + 3 * q] = c + h; m[k + 3 * q] = d - g;
		} else for (U o = 0; o < p; o++) { T a = x[0], b = y[0]; for (U j = 1; j < p; j++) { U w = j * o % p * (t->length / p); T c = t->cosine[w], s = sign * t->sine[w]; a += x[j] * c - y[j] * s; b += x[j] * s + y[j] * c; } r[o * q + k] = a; m[o * q + k] = b; }
	}
}
static void F(complexTransform)(const F(Table) *t, int direction, U n, const T *ar, const T *ai, L IA, T *cr, T *ci, L IC) { T *r = malloc(2 * n * sizeof(T)), *m = r + n; F(split)(t, direction > 0 ? -1 : 1, n, ar, ai, IA, r, m); for (U i = 0; i < n; i++) { cr[(L)i * IC] = r[i]; ci[(L)i * IC] = m[i]; } free(r); }
// n real numbers, as n / 2 complex ones. The highest frequency is in the
// imaginary part of the lowest. Going forward, everything is twice as large.
static void F(realTransform)(const F(Table) *t, int direction, U n, const T *ar, const T *ai, L IA, T *cr, T *ci, L IC) {
	U h = n / 2, step = t->length / n; T *r = malloc(4 * h * sizeof(T)), *m = r + h, *x = m + h, *y = x + h;
	if (direction > 0) {
		F(split)(t, -1, h, ar, ai, IA, r, m); x[0] = 2 * (r[0] + m[0]); y[0] = 2 * (r[0] - m[0]);
		for (U k = 1; k < h; k++) { T a = r[k] + r[h - k], b = m[k] - m[h - k], c = m[k] + m[h - k], d = r[h - k] - r[k], u = t->cosine[k * step], v = -t->sine[k * step]; x[k] = a + c * u - d * v; y[k] = b + c * v + d * u; }
		for (U k = 0; k < h; k++) { cr[(L)k * IC] = x[k]; ci[(L)k * IC] = y[k]; }
	} else {
		T a = ar[0], b = ai[0]; x[0] = a + b; y[0] = a - b;
		for (U k = 1; k < h; k++) { T p = ar[(L)k * IA], q = ai[(L)k * IA], s = ar[(L)(h - k) * IA], o = -ai[(L)(h - k) * IA], u = t->cosine[k * step], v = t->sine[k * step], e = p - s, f = q - o; x[k] = p + s - (e * v + f * u); y[k] = q + o + (e * u - f * v); }
		F(split)(t, 1, h, x, y, 1, r, m); for (U k = 0; k < h; k++) { cr[(L)k * IC] = r[k]; ci[(L)k * IC] = m[k]; }
	}
	free(r);
}
EXPORT F(Table) *F(vDSP_create_fftsetup)(U log2n, int radix) { U f = radix == 1 ? 3 : radix == 2 ? 5 : 1; return F(table)(f << log2n); } EXPORT void F(vDSP_destroy_fftsetup)(F(Table) *t) { F(freeTable)(t); }
static void F(moved)(const F(Table) *t, int real, int direction, U n, const Split *A, L IA, const Split *C, L IC) { (real ? F(realTransform) : F(complexTransform))(t, direction, n, A->re, A->im, IA, C->re, C->im, IC); }
#define FFT(name, real) \
	EXPORT void F(vDSP_fft_z##name##op)(const F(Table) *t, const Split *A, L IA, const Split *C, L IC, U log2n, int d) { F(moved)(t, real, d, (U)1 << log2n, A, IA, C, IC); } \
	EXPORT void F(vDSP_fft_z##name##ip)(const F(Table) *t, const Split *C, L IC, U log2n, int d) { F(moved)(t, real, d, (U)1 << log2n, C, IC, C, IC); } \
	EXPORT void F(vDSP_fft_z##name##opt)(const F(Table) *t, const Split *A, L IA, const Split *C, L IC, const Split *buffer, U log2n, int d) { F(moved)(t, real, d, (U)1 << log2n, A, IA, C, IC); } \
	EXPORT void F(vDSP_fft_z##name##ipt)(const F(Table) *t, const Split *C, L IC, const Split *buffer, U log2n, int d) { F(moved)(t, real, d, (U)1 << log2n, C, IC, C, IC); }
FFT(, 0) FFT(r, 1)
EXPORT void F(vDSP_fft2d_zop)(const F(Table) *t, const Split *A, L IA, L JA, const Split *C, L IC, L JC, U log2w, U log2h, int d) { U w = (U)1 << log2w, h = (U)1 << log2h; if (!JA) JA = IA * w; if (!JC) JC = IC * w; for (U y = 0; y < h; y++) F(complexTransform)(t, d, w, A->re + (L)y * JA, A->im + (L)y * JA, IA, C->re + (L)y * JC, C->im + (L)y * JC, IC); for (U x = 0; x < w; x++) F(complexTransform)(t, d, h, C->re + (L)x * IC, C->im + (L)x * IC, JC, C->re + (L)x * IC, C->im + (L)x * IC, JC); }
EXPORT void F(vDSP_fft2d_zip)(const F(Table) *t, const Split *C, L IC, L JC, U log2w, U log2h, int d) { F(vDSP_fft2d_zop)(t, C, IC, JC, C, IC, JC, log2w, log2h, d); }
// The first column has the lowest frequency of all rows in its real and the
// highest one in its imaginary part. Both are columns of real numbers.
static void F(firstColumn)(const F(Table) *t, int d, U h, T *c, L stride) { T *r = malloc(h * sizeof(T)), *m = r + h / 2; for (U y = 0; y < h; y++) (y % 2 ? m : r)[y / 2] = c[(L)y * stride]; F(realTransform)(t, d, h, r, m, 1, r, m, 1); T half = d > 0 ? 0.5 : 1; for (U y = 0; y < h; y++) c[(L)y * stride] = half * (y % 2 ? m : r)[y / 2]; free(r); }
EXPORT void F(vDSP_fft2d_zrop)(const F(Table) *t, const Split *A, L IA, L JA, const Split *C, L IC, L JC, U log2w, U log2h, int d) {
	U w = (U)1 << log2w, h = (U)1 << log2h; if (!JA) JA = IA * (w / 2); if (!JC) JC = IC * (w / 2); T *cr = C->re, *ci = C->im;
	if (d > 0) for (U y = 0; y < h; y++) F(realTransform)(t, d, w, A->re + (L)y * JA, A->im + (L)y * JA, IA, cr + (L)y * JC, ci + (L)y * JC, IC); else if (A->re != cr) for (U y = 0; y < h; y++) for (U x = 0; x < w / 2; x++) { cr[(L)y * JC + (L)x * IC] = A->re[(L)y * JA + (L)x * IA]; ci[(L)y * JC + (L)x * IC] = A->im[(L)y * JA + (L)x * IA]; }
	F(firstColumn)(t, d, h, cr, JC); F(firstColumn)(t, d, h, ci, JC); for (U x = 1; x < w / 2; x++) F(complexTransform)(t, d, h, cr + (L)x * IC, ci + (L)x * IC, JC, cr + (L)x * IC, ci + (L)x * IC, JC);
	if (d < 0) for (U y = 0; y < h; y++) F(realTransform)(t, d, w, cr + (L)y * JC, ci + (L)y * JC, IC, cr + (L)y * JC, ci + (L)y * JC, IC);
}
EXPORT void F(vDSP_fft2d_zrip)(const F(Table) *t, const Split *C, L IC, L JC, U log2w, U log2h, int d) { F(vDSP_fft2d_zrop)(t, C, IC, JC, C, IC, JC, log2w, log2h, d); }
static F(Table) *F(dft)(U n, int direction, int kind, U least) { U f = n; int twos = 0; while (f && f % 2 == 0) { f /= 2; twos++; } if (twos < least || (f != 1 && f != 3 && f != 5 && f != 15)) return NULL; F(Table) *t = F(table)(n); t->direction = direction; t->kind = kind; return t; }
EXPORT F(Table) *F(vDSP_DFT_zop_CreateSetup)(F(Table) *previous, U n, int direction) { return F(dft)(n, direction, 0, 3); } EXPORT F(Table) *F(vDSP_DFT_zrop_CreateSetup)(F(Table) *previous, U n, int direction) { return F(dft)(n, direction, 1, 4); }
EXPORT void F(vDSP_DFT_DestroySetup)(F(Table) *t) { F(freeTable)(t); }
EXPORT void F(vDSP_DFT_Execute)(const F(Table) *t, const T *ar, const T *ai, T *cr, T *ci) { (t->kind ? F(realTransform) : F(complexTransform))(t, t->direction, t->length, ar, ai, 1, cr, ci, 1); }
EXPORT F(Table) *F(vDSP_DCT_CreateSetup)(F(Table) *previous, U n, int type) { F(Table) *t = F(table)(n * 8); t->length = n; t->kind = type; return t; }
EXPORT void F(vDSP_DCT_Execute)(const F(Table) *t, const T *in, T *out) {
	U n = t->length; T *r = malloc(n * sizeof(T)); // Whole turns are 8 * n steps of the table.
	for (U k = 0; k < n; k++) { T s = 0; for (U i = 0; i < n; i++) s += in[i] * (t->kind == 2 ? t->cosine[k * (2 * i + 1) * 2 % (8 * n)] : t->kind == 3 ? i ? t->cosine[i * (2 * k + 1) * 2 % (8 * n)] : (T)0.5 : t->cosine[(2 * i + 1) * (2 * k + 1) % (8 * n)]); r[k] = s; }
	memcpy(out, r, n * sizeof(T)); free(r);
}
#undef Split
#undef T
#undef F
#undef M
