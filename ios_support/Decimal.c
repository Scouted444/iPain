/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// NSDecimal: exact decimal numbers with up to 38 digits (Decimal in Swift).
#include <stdint.h>
void *memcpy(void *, const void *, unsigned long); void *memset(void *, int, unsigned long);
#define EXPORT __attribute__((visibility("default")))
#define WORDS 15
#define DIGITS 38
enum { Plain, Down, Up, Bankers };
enum { Fine, LossOfPrecision, Underflow, Overflow, DivideByZero };
typedef struct { signed exponent : 8; unsigned length : 4, negative : 1, compact : 1, reserved : 18; uint16_t mantissa[8]; } Decimal;
/// A number on its way through a calculation. sticky: something smaller than its last digit was lost.
typedef struct { uint32_t w[WORDS]; int exponent, negative, sticky; } Big;

static int isNaN(const Decimal *d) { return !d->length && d->negative; }
static int fail(Decimal *r, int error) { memset(r, 0, sizeof *r); r->negative = 1; return error; }
static Big load(const Decimal *d) { Big b; memset(&b, 0, sizeof b); for (unsigned i = 0; i < d->length && i < 8; i++) b.w[i / 2] |= (uint32_t)d->mantissa[i] << i % 2 * 16; b.exponent = d->exponent; b.negative = d->negative; return b; }
static int isZero(const Big *b) { uint32_t x = 0; for (int i = 0; i < WORDS; i++) x |= b->w[i]; return !x; }
static int fits(const Big *b) { uint32_t x = 0; for (int i = 4; i < WORDS; i++) x |= b->w[i]; return !x; }
static int order(const Big *a, const Big *b) { for (int i = WORDS - 1; i >= 0; i--) if (a->w[i] != b->w[i]) return a->w[i] < b->w[i] ? -1 : 1; return 0; }
static uint32_t multiply(Big *b, uint32_t by, uint32_t carry) { for (int i = 0; i < WORDS; i++) { uint64_t x = (uint64_t)b->w[i] * by + carry; b->w[i] = x; carry = x >> 32; } return carry; }
static uint32_t divide(Big *b, uint32_t by) { uint64_t rest = 0; for (int i = WORDS - 1; i >= 0; i--) { rest = rest << 32 | b->w[i]; b->w[i] = rest / by; rest %= by; } return rest; }
static void add(Big *a, const Big *b) { uint64_t c = 0; for (int i = 0; i < WORDS; i++) { c += (uint64_t)a->w[i] + b->w[i]; a->w[i] = c; c >>= 32; } }
static void subtract(Big *a, const Big *b) { int64_t c = 0; for (int i = 0; i < WORDS; i++) { c += (int64_t)a->w[i] - b->w[i]; a->w[i] = c; c >>= 32; } }
static int digits(Big b) { int n = 0; while (!isZero(&b)) { divide(&b, 10); n++; } return n; }
/// Move the point to the left, and round what falls off the end.
static int drop(Big *b, int count, int mode) {
	uint32_t last = 0;
	for (; count > 0; count--) { b->sticky |= last != 0; last = isZero(b) ? 0 : divide(b, 10); b->exponent++; }
	if (!last && !b->sticky) return Fine;
	int up = mode == Down ? b->negative : mode == Up ? !b->negative : last > 5 || (last == 5 && (b->sticky || mode == Plain || (b->w[0] & 1)));
	if (up) multiply(b, 1, 1);
	b->sticky = 0; return LossOfPrecision;
}
static int store(Decimal *r, Big b, int mode, int most) {
	int error = Fine;
	if (isZero(&b) && !b.sticky) { memset(r, 0, sizeof *r); r->compact = 1; return Fine; }
	// Rounding everything at once, because rounding twice is wrong.
	int n = digits(b), count = n > most ? n - most : 0;
	if (!count) { Big t = b; for (; !fits(&t); count++) divide(&t, 10); }
	if (b.exponent + count < -128) count = -128 - b.exponent;
	Big whole = b; if (count || b.sticky) error = drop(&b, count, mode);
	if (!fits(&b)) { b = whole; error = drop(&b, count + 1, mode); }
	if (isZero(&b)) { fail(r, 0); r->negative = 0; return Underflow; }
	for (;;) { Big t = b; if (b.exponent >= 127 || divide(&t, 10)) break; b = t; b.exponent++; }
	while (b.exponent > 127) { multiply(&b, 10, 0); b.exponent--; if (!fits(&b)) return fail(r, Overflow); }
	memset(r, 0, sizeof *r); r->exponent = b.exponent; r->negative = b.negative; r->compact = 1;
	for (int i = 0; i < 8; i++) { r->mantissa[i] = b.w[i / 2] >> i % 2 * 16; if (r->mantissa[i]) r->length = i + 1; }
	return error;
}
/// Give both the same exponent. If they're too far apart, only a trace of the smaller one is left.
static void align(Big *a, Big *b) {
	if (a->exponent < b->exponent) { Big *t = a; a = b; b = t; }
	if (isZero(a)) { a->exponent = b->exponent; return; } if (isZero(b)) { b->exponent = a->exponent; return; }
	for (int i = 0; a->exponent > b->exponent && i < 90; i++) { multiply(a, 10, 0); a->exponent--; }
	while (a->exponent > b->exponent) { b->sticky |= divide(b, 10) != 0; b->exponent++; }
}
EXPORT void NSDecimalCopy(Decimal *r, const Decimal *a) { *r = *a; }
EXPORT void NSDecimalCompact(Decimal *r) { if (!isNaN(r)) store(r, load(r), Plain, 39); }
EXPORT long NSDecimalCompare(const Decimal *l, const Decimal *r) {
	if (isNaN(l) || isNaN(r)) return isNaN(r) - isNaN(l);
	Big a = load(l), b = load(r); int x = isZero(&a) ? 0 : a.negative ? -1 : 1, y = isZero(&b) ? 0 : b.negative ? -1 : 1; if (x != y) return x < y ? -1 : 1;
	align(&a, &b); int o = order(&a, &b); if (!o) o = a.sticky - b.sticky; return x * o;
}
static int sum(Decimal *r, const Decimal *l, const Decimal *m, int flip, unsigned long mode) {
	if (isNaN(l) || isNaN(m)) return fail(r, Fine);
	Big a = load(l), b = load(m); b.negative ^= flip; align(&a, &b); int o = order(&a, &b);
	if (o < 0) { Big t = a; a = b; b = t; }
	if (a.negative == b.negative) { add(&a, &b); a.sticky |= b.sticky; } else { subtract(&a, &b); if (b.sticky) { Big one; memset(&one, 0, sizeof one); one.w[0] = 1; subtract(&a, &one); a.sticky = 1; } if (!o) a.negative = 0; }
	return store(r, a, mode, 39);
}
EXPORT unsigned long NSDecimalAdd(Decimal *r, const Decimal *a, const Decimal *b, unsigned long mode) { return sum(r, a, b, 0, mode); }
EXPORT unsigned long NSDecimalSubtract(Decimal *r, const Decimal *a, const Decimal *b, unsigned long mode) { return sum(r, a, b, 1, mode); }
EXPORT unsigned long NSDecimalMultiply(Decimal *r, const Decimal *l, const Decimal *m, unsigned long mode) {
	if (isNaN(l) || isNaN(m)) return fail(r, Fine);
	Big a = load(l), b = load(m), p; memset(&p, 0, sizeof p); p.exponent = a.exponent + b.exponent; p.negative = a.negative ^ b.negative;
	for (int i = 0; i < 4; i++) { uint64_t c = 0; for (int j = 0; j < 5; j++) { c += (uint64_t)a.w[i] * b.w[j] + p.w[i + j]; p.w[i + j] = c; c >>= 32; } }
	return store(r, p, mode, 39);
}
EXPORT unsigned long NSDecimalDivide(Decimal *r, const Decimal *l, const Decimal *m, unsigned long mode) {
	if (isNaN(l) || isNaN(m)) return fail(r, Fine);
	Big a = load(l), b = load(m), q, rest; if (isZero(&b)) return fail(r, DivideByZero);
	memset(&q, 0, sizeof q); memset(&rest, 0, sizeof rest); q.negative = a.negative ^ b.negative; q.exponent = a.exponent - b.exponent;
	for (int i = 0; i < 80; i++) { multiply(&a, 10, 0); q.exponent--; }
	for (int i = WORDS * 32 - 1; i >= 0; i--) { multiply(&rest, 2, a.w[i / 32] >> i % 32 & 1); if (order(&rest, &b) >= 0) { subtract(&rest, &b); q.w[i / 32] |= 1u << i % 32; } }
	q.sticky = !isZero(&rest); return store(r, q, mode, DIGITS);
}
EXPORT unsigned long NSDecimalPower(Decimal *r, const Decimal *a, unsigned long power, unsigned long mode) {
	Decimal base = *a, result = {0, 1, 0, 1, 0, {1}}; unsigned long error = Fine, e; if (isNaN(a)) return fail(r, Fine);
	for (; power; power >>= 1) { if (power & 1) { e = NSDecimalMultiply(&result, &result, &base, mode); if (e > error) error = e; } if (power > 1) { e = NSDecimalMultiply(&base, &base, &base, mode); if (e > error) error = e; } }
	*r = result; return error;
}
EXPORT unsigned long NSDecimalMultiplyByPowerOf10(Decimal *r, const Decimal *a, short power, unsigned long mode) { if (isNaN(a)) return fail(r, Fine); Big b = load(a); b.exponent += power; if (b.exponent > 200) return isZero(&b) ? store(r, b, mode, 39) : fail(r, Overflow); return store(r, b, mode, 39); }
EXPORT void NSDecimalRound(Decimal *r, const Decimal *a, long scale, unsigned long mode) { if (isNaN(a)) { fail(r, 0); return; } Big b = load(a); if (scale < 128 && -b.exponent > scale) drop(&b, -b.exponent - scale, mode); store(r, b, mode, 39); }
EXPORT unsigned long NSDecimalNormalize(Decimal *l, Decimal *r, unsigned long mode) {
	if (isNaN(l) || isNaN(r) || l->exponent == r->exponent) return Fine;
	Decimal *high = l->exponent > r->exponent ? l : r, *low = high == l ? r : l; Big a = load(high), b = load(low); unsigned long error = Fine;
	while (a.exponent > b.exponent) { Big t = a; multiply(&t, 10, 0); if (!fits(&t)) break; a = t; a.exponent--; }
	if (a.exponent > b.exponent) error = drop(&b, a.exponent - b.exponent, mode);
	for (int k = 0; k < 2; k++) { Decimal *d = k ? low : high; Big *x = k ? &b : &a; d->exponent = a.exponent; d->compact = 0; d->length = 0; for (int i = 0; i < 8; i++) { d->mantissa[i] = x->w[i / 2] >> i % 2 * 16; if (d->mantissa[i]) d->length = i + 1; } if (!d->length) d->negative = 0; }
	return error;
}
/// Digits, sign and point. Needs up to 170 bytes.
int _ipain_decimal_text(const Decimal *d, char *out) {
	if (isNaN(d)) { memcpy(out, "NaN", 4); return 3; }
	Big b = load(d); if (isZero(&b)) { memcpy(out, "0", 2); return 1; }
	char t[180]; int n = 0, left = b.exponent; for (int i = 0; i < left; i++) t[n++] = '0';
	while (!isZero(&b) || left < 0) { t[n++] = '0' + divide(&b, 10); if (++left == 0 && b.exponent < 0) t[n++] = '.'; }
	if (t[n - 1] == '.') t[n++] = '0'; if (b.negative) t[n++] = '-';
	for (int i = 0; i < n; i++) out[i] = t[n - 1 - i]; out[n] = 0; return n;
}
/// Returns how many characters were used: 0 if there's no number.
int _ipain_decimal_parse(const char *s, Decimal *r) {
	Big b; memset(&b, 0, sizeof b); const char *p = s; while (*p == ' ' || *p == '\t' || *p == '\n') p++; if (*p == '-' || *p == '+') b.negative = *p++ == '-';
	int any = 0, point = 0, count = 0; for (;; p++) { if (*p == '.' && !point) { point = 1; continue; } if (*p < '0' || *p > '9') break; any = 1; if (count < 100) { multiply(&b, 10, *p - '0'); if (count || *p != '0') count++; b.exponent -= point; } else { b.sticky |= *p != '0'; b.exponent += !point; } }
	if (!any) { fail(r, 0); return 0; }
	if (*p == 'e' || *p == 'E') { const char *q = p + 1; int minus = *q == '-', e = 0; if (*q == '-' || *q == '+') q++; if (*q >= '0' && *q <= '9') { for (; *q >= '0' && *q <= '9'; q++) if (e < 10000) e = e * 10 + *q - '0'; b.exponent += minus ? -e : e; p = q; } }
	if (b.exponent > 300 && !isZero(&b)) fail(r, 0); else store(r, b, Plain, 39); return p - s;
}
