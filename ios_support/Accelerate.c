/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Accelerate: math for vectors (vDSP and vForce). The version of it for Swift
// refers to all of these, so many apps need them to exist.
#include <stddef.h>
#include <stdint.h>
#define EXPORT __attribute__((visibility("default")))
#define PI 3.14159265358979323846
#define EACH for (L i = 0; i < (L)N; i++)
#pragma clang diagnostic ignored "-Wincompatible-library-redeclaration"
typedef long L; typedef unsigned long U;
void *malloc(size_t); void *calloc(size_t, size_t); void free(void *); void *memcpy(void *, const void *, size_t); void *memset(void *, int, size_t); void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
#define ONE(name) double name(double); float name##f(float);
#define TWO(name) double name(double, double); float name##f(float, float);
ONE(sin) ONE(cos) ONE(tan) ONE(asin) ONE(acos) ONE(atan) ONE(sinh) ONE(cosh) ONE(tanh) ONE(asinh) ONE(acosh) ONE(atanh) ONE(exp) ONE(exp2) ONE(expm1) ONE(log) ONE(log2) ONE(log10) ONE(log1p) ONE(logb) ONE(sqrt) ONE(cbrt) ONE(fabs) ONE(floor) ONE(ceil) ONE(trunc) ONE(rint) ONE(__sinpi) ONE(__cospi) ONE(__tanpi)
TWO(atan2) TWO(pow) TWO(fmod) TWO(remainder) TWO(copysign) TWO(nextafter) TWO(fmin) TWO(fmax)

#define T float
#define F(name) name
#define M(name) name##f
#include "accelerate.inc"
#define T double
#define F(name) name##D
#define M(name) name
#include "accelerate.inc"

EXPORT void vDSP_vdpsp(const double *A, L IA, float *C, L IC, U N) { EACH C[i * IC] = A[i * IA]; } EXPORT void vDSP_vspdp(const float *A, L IA, double *C, L IC, U N) { EACH C[i * IC] = A[i * IA]; }
EXPORT void vDSP_vaddi(const int *A, L IA, const int *B, L IB, int *C, L IC, U N) { EACH C[i * IC] = A[i * IA] + B[i * IB]; } EXPORT void vDSP_vsaddi(const int *A, L IA, const int *B, int *C, L IC, U N) { int b = *B; EACH C[i * IC] = A[i * IA] + b; } EXPORT void vDSP_vabsi(const int *A, L IA, int *C, L IC, U N) { EACH C[i * IC] = A[i * IA] < 0 ? -A[i * IA] : A[i * IA]; } EXPORT void vDSP_vfilli(const int *A, int *C, L IC, U N) { int a = *A; EACH C[i * IC] = a; }

// === vForce ===
#define VV1(name, x, y) EXPORT void vv##name(double *r, const double *p, const int *n) { for (int i = 0; i < *n; i++) { double a = p[i]; r[i] = x; } } EXPORT void vv##name##f(float *r, const float *p, const int *n) { for (int i = 0; i < *n; i++) { float a = p[i]; r[i] = y; } }
#define VV(name) VV1(name, name(a), name##f(a))
VV(sin) VV(cos) VV(tan) VV(asin) VV(acos) VV(atan) VV(sinh) VV(cosh) VV(tanh) VV(asinh) VV(acosh) VV(atanh) VV(exp) VV(exp2) VV(expm1) VV(log) VV(log2) VV(log10) VV(log1p) VV(logb) VV(sqrt) VV(cbrt) VV(fabs) VV(floor) VV(ceil)
VV1(int, trunc(a), truncf(a)) VV1(nint, rint(a), rintf(a)) VV1(rec, 1 / a, 1 / a) VV1(rsqrt, 1 / sqrt(a), 1 / sqrtf(a)) VV1(sinpi, __sinpi(a), __sinpif(a)) VV1(cospi, __cospi(a), __cospif(a)) VV1(tanpi, __tanpi(a), __tanpif(a))
#define VV2(name, x, y) EXPORT void vv##name(double *r, const double *p, const double *q, const int *n) { for (int i = 0; i < *n; i++) { double a = p[i], b = q[i]; r[i] = x; } } EXPORT void vv##name##f(float *r, const float *p, const float *q, const int *n) { for (int i = 0; i < *n; i++) { float a = p[i], b = q[i]; r[i] = y; } }
// The exponent comes first.
VV2(pow, pow(b, a), powf(b, a))
VV2(atan2, atan2(a, b), atan2f(a, b)) VV2(div, a / b, a / b) VV2(fmod, fmod(a, b), fmodf(a, b)) VV2(remainder, remainder(a, b), remainderf(a, b)) VV2(copysign, copysign(a, b), copysignf(a, b)) VV2(nextafter, nextafter(a, b), nextafterf(a, b))
EXPORT void vvpows(double *r, const double *p, const double *q, const int *n) { for (int i = 0; i < *n; i++) r[i] = pow(q[i], *p); } EXPORT void vvpowsf(float *r, const float *p, const float *q, const int *n) { for (int i = 0; i < *n; i++) r[i] = powf(q[i], *p); }
EXPORT void vvsincos(double *s, double *c, const double *p, const int *n) { for (int i = 0; i < *n; i++) { double a = p[i]; s[i] = sin(a); c[i] = cos(a); } } EXPORT void vvsincosf(float *s, float *c, const float *p, const int *n) { for (int i = 0; i < *n; i++) { float a = p[i]; s[i] = sinf(a); c[i] = cosf(a); } }
EXPORT void vvcosisin(double *r, const double *p, const int *n) { for (int i = 0; i < *n; i++) { double a = p[i]; r[2 * i] = cos(a); r[2 * i + 1] = sin(a); } } EXPORT void vvcosisinf(float *r, const float *p, const int *n) { for (int i = 0; i < *n; i++) { float a = p[i]; r[2 * i] = cosf(a); r[2 * i + 1] = sinf(a); } }
