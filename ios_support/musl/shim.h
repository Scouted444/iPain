/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Takes the place of all headers of the C library for the files from musl in
// this folder, with types that have the same layout as on iOS.
#pragma once
#include <float.h>
#include <limits.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#define hidden __attribute__((visibility("hidden")))
#define weak_alias(a, b)
#define _Noreturn __attribute__((noreturn))
#define a_ctz_32 __builtin_ctz
#define a_clz_32 __builtin_clz
#define a_ctz_64 __builtin_ctzll
#define a_clz_64 __builtin_clzll
#define assert(x) ((void)0)
#define MB_LEN_MAX_ 4
#undef MB_CUR_MAX
#define MB_CUR_MAX 4
#define CURRENT_UTF8 1
#define SSIZE_MAX LONG_MAX
#define NL_ARGMAX 9
#define CHARCLASS_NAME_MAX 14
#define RE_DUP_MAX 255
#define EILSEQ 92
#define EINVAL 22
#define ENOMEM 12
#define EBADF 9
#define E2BIG 7
#define ERANGE 34
#define EOVERFLOW 84
#define WEOF ((wint_t)-1)
#define EOF (-1)
extern int *__error(void);
#define errno (*__error())
typedef unsigned wint_t; typedef unsigned long wctype_t; typedef const int *wctrans_t; typedef struct { unsigned __opaque1, __opaque2; char rest[120]; } mbstate_t; typedef void *locale_t; typedef long ssize_t; typedef long off_t; typedef struct FILE FILE; typedef void *iconv_t; typedef double double_t; typedef float float_t;
static locale_t __shim_locale;
#define CURRENT_LOCALE __shim_locale
#define UTF8_LOCALE 0
extern FILE *__stderrp;
#define stderr __stderrp
#define stdout __stdoutp
void qsort(void *, size_t, size_t, int (*)(const void *, const void *)); wchar_t *wcscpy(wchar_t *, const wchar_t *); wchar_t *wcsncpy(wchar_t *, const wchar_t *, size_t); int mblen(const char *, size_t); void __getopt_msg(const char *, const char *, const char *, size_t); void *malloc(size_t); void *calloc(size_t, size_t); void *realloc(void *, size_t); void free(void *); void abort(void); char *getenv(const char *);
size_t strlen(const char *); int strcmp(const char *, const char *); int strncmp(const char *, const char *, size_t); int strncasecmp(const char *, const char *, size_t); int strcasecmp(const char *, const char *); char *strchr(const char *, int); char *strrchr(const char *, int); size_t strspn(const char *, const char *); size_t strcspn(const char *, const char *); char *strcpy(char *, const char *); size_t strnlen(const char *, size_t); void *memcpy(void *, const void *, size_t); void *memmove(void *, const void *, size_t); void *memset(void *, int, size_t); int memcmp(const void *, const void *, size_t); void *memchr(const void *, int, size_t); size_t strlcpy(char *, const char *, size_t);
int snprintf(char *, size_t, const char *, ...); int fputs(const char *, FILE *); size_t fwrite(const void *, size_t, size_t, FILE *); int putc(int, FILE *); void flockfile(FILE *); void funlockfile(FILE *);
// Characters
#define P(name) int name(int);
P(isalnum) P(isalpha) P(isascii) P(isblank) P(iscntrl) P(isdigit) P(isgraph) P(islower) P(isprint) P(ispunct) P(isspace) P(isupper) P(isxdigit) P(toascii) P(tolower) P(toupper)
#undef P
#define P(name) int name(wint_t);
P(iswalnum) P(iswalpha) P(iswblank) P(iswcntrl) P(iswdigit) P(iswgraph) P(iswlower) P(iswprint) P(iswpunct) P(iswspace) P(iswupper) P(iswxdigit)
#undef P
int iswctype(wint_t, wctype_t); wctype_t wctype(const char *); wint_t towlower(wint_t); wint_t towupper(wint_t); wint_t towctrans(wint_t, wctrans_t); wctrans_t wctrans(const char *); int wcwidth(wchar_t); size_t wcslen(const wchar_t *); wchar_t *wcschr(const wchar_t *, wchar_t); int wcscmp(const wchar_t *, const wchar_t *); wchar_t *wmemchr(const wchar_t *, wchar_t, size_t); wchar_t *wmemset(wchar_t *, wchar_t, size_t); size_t wcsspn(const wchar_t *, const wchar_t *); size_t wcscspn(const wchar_t *, const wchar_t *); size_t wcsnlen(const wchar_t *, size_t); wchar_t *wcspbrk(const wchar_t *, const wchar_t *); int wcsncasecmp(const wchar_t *, const wchar_t *, size_t);
wint_t btowc(int); int wctob(wint_t); int mbsinit(const mbstate_t *); size_t mbrtowc(wchar_t *, const char *, size_t, mbstate_t *); size_t wcrtomb(char *, wchar_t, mbstate_t *); size_t mbrlen(const char *, size_t, mbstate_t *); int mbtowc(wchar_t *, const char *, size_t); int wctomb(char *, wchar_t); size_t mbsrtowcs(wchar_t *, const char **, size_t, mbstate_t *); size_t mbsnrtowcs(wchar_t *, const char **, size_t, size_t, mbstate_t *); size_t wcsrtombs(char *, const wchar_t **, size_t, mbstate_t *);
// Maths
union __float_representation { float f; unsigned i; }; union __double_representation { double f; unsigned long i; };
static __inline unsigned __FLOAT_BITS(float f) { return ((union __float_representation){f}).i; } static __inline unsigned long __DOUBLE_BITS(double f) { return ((union __double_representation){f}).i; }
#define HUGE_VAL __builtin_huge_val()
#define HUGE_VALF __builtin_huge_valf()
#define INFINITY __builtin_inff()
#define NAN __builtin_nanf("")
#define M_PI_2 1.57079632679489661923
#define M_PI 3.14159265358979323846
#define M_PI_4 0.78539816339744830962
#define FP_NAN 1
#define FP_INFINITE 2
#define FP_ZERO 3
#define FP_NORMAL 4
#define FP_SUBNORMAL 5
#define FP_ILOGBNAN (-1 - 0x7fffffff)
#define FP_ILOGB0 (-1 - 0x7fffffff)
#define isnan(x) __builtin_isnan(x)
#define isinf(x) __builtin_isinf(x)
#define isfinite(x) __builtin_isfinite(x)
#define signbit(x) (sizeof(x) == 4 ? __builtin_signbitf(x) : __builtin_signbit(x))
#define FE_INVALID 1
#define FE_DIVBYZERO 2
#define FE_OVERFLOW 4
#define FE_UNDERFLOW 8
#define FE_INEXACT 16
#define FE_TONEAREST 0
#define FE_TOWARDZERO 0x00c00000
int fetestexcept(int); int feclearexcept(int); int feraiseexcept(int); int fegetround(void); int fesetround(int);
#define F(name) double name(double); float name##f(float);
F(sin) F(cos) F(tan) F(asin) F(acos) F(atan) F(sinh) F(cosh) F(tanh) F(exp) F(expm1) F(log) F(log1p) F(sqrt) F(fabs) F(floor) F(rint) F(lgamma) F(tgamma) F(nearbyint) F(logb) F(j0) F(j1) F(y0) F(y1) F(exp2) F(ceil) F(trunc) F(round)
#undef F
#define F(name) double name(double, double); float name##f(float, float);
F(atan2) F(pow) F(hypot) F(copysign) F(fdim) F(nextafter) F(fmod) F(remainder)
#undef F
double scalbn(double, int); float scalbnf(float, int); double ldexp(double, int); double scalbln(double, long); float scalblnf(float, long); int ilogb(double); int ilogbf(float); double remquo(double, double, int *); float remquof(float, float, int *); double jn(int, double); double yn(int, double); double lgamma_r(double, int *); float lgammaf_r(float, int *); extern int signgam; double frexp(double, int *);
#define complex _Complex
#define _Complex_I ((_Complex float){0, 1})
#define I _Complex_I
#define CMPLX(x, y) ((_Complex double){x, y})
#define CMPLXF(x, y) ((_Complex float){x, y})
#define creal(x) __builtin_creal(x)
#define crealf(x) __builtin_crealf(x)
#define cimag(x) __builtin_cimag(x)
#define cimagf(x) __builtin_cimagf(x)
#define G(name) double complex name(double complex); float complex name##f(float complex);
G(cexp) G(clog) G(csqrt) G(csinh) G(ccosh) G(conj) G(cproj)
#undef G
double cabs(double complex); float cabsf(float complex); double carg(double complex); float cargf(float complex);
// Others
typedef struct { int re_magic; size_t re_nsub; const char *re_endp; void *__opaque; } regex_t; typedef long regoff_t; typedef struct { regoff_t rm_so, rm_eo; } regmatch_t;
enum { REG_EXTENDED = 1, REG_ICASE = 2, REG_NOSUB = 4, REG_NEWLINE = 8, REG_NOTBOL = 1, REG_NOTEOL = 2, REG_OK = 0, REG_NOMATCH = 1, REG_BADPAT, REG_ECOLLATE, REG_ECTYPE, REG_EESCAPE, REG_ESUBREG, REG_EBRACK, REG_EPAREN, REG_EBRACE, REG_BADBR, REG_ERANGE, REG_ESPACE, REG_BADRPT };
int regcomp(regex_t *, const char *, int); void regfree(regex_t *);
typedef enum { FIND, ENTER } ACTION; typedef enum { preorder, postorder, endorder, leaf } VISIT; typedef struct entry { char *key; void *data; } ENTRY; struct hsearch_data { struct __tab *__tab; unsigned __unused1, __unused2; };
struct qelem { struct qelem *q_forw, *q_back; char q_data[1]; };
struct option { const char *name; int has_arg; int *flag; int val; };
#define no_argument 0
#define required_argument 1
#define optional_argument 2
extern char *optarg; extern int optind, opterr, optopt, optreset; int getopt(int, char *const *, const char *);
unsigned short *seed48(unsigned short *);
#define LCTRANS_CUR(s) (s)
#define __lctrans_cur(s) (s)
extern FILE *__stdoutp;
#define FLOCK(f) ((void)0)
#define FUNLOCK(f) ((void)0)
