/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// vImage, the part of Accelerate for pictures: the usual functions for pixels
// with 8 bits per channel. Other formats get an error, which apps can expect.
#import "internal.h"
typedef struct { void *data; unsigned long height, width; size_t rowBytes; } Buffer; typedef unsigned char u8; typedef long Error; enum { NoMemory = -21771, IsNull = -21772, BadParameter = -21773, WrongSize = -21774, BadFormat = -21778 };
typedef struct { uint32_t bitsPerComponent, bitsPerPixel; void *colorSpace; uint32_t bitmapInfo, version; const CGFloat *decode; int intent; } Format;
void *memmove(void *, const void *, size_t), *malloc(size_t); void free(void *); void *CGColorSpaceCreateDeviceRGB(void), *CGBitmapContextCreate(void *, size_t, size_t, size_t, size_t, void *, uint32_t), *CGBitmapContextCreateImage(void *); void CGColorSpaceRelease(void *), CGContextRelease(void *), CGContextDrawImage(void *, CGRect, void *); size_t CGImageGetWidth(void *), CGImageGetHeight(void *);
#define ROW(b, y) ((u8 *)(b)->data + (y) * (b)->rowBytes)

/// Where each channel is in a pixel, -1 for those that don't exist.
typedef struct { int bytes, r, g, b, a, isPremultiplied; } Order;
static int parse(const Format *f, Order *o) {
	if (!f || f->bitsPerComponent != 8 || f->bitmapInfo & 0x100) return 0; int alpha = f->bitmapInfo & 31, bytes = f->bitsPerPixel / 8; *o = (Order){bytes, 0, 1, 2, -1, alpha == 1 || alpha == 2};
	if (bytes == 1) { o->g = o->b = 0; if (alpha == 7) return 0; return 1; } if (bytes == 3) return alpha == 0; if (bytes != 4) return 0;
	int first = alpha == 2 || alpha == 4 || alpha == 6, has = alpha >= 1 && alpha <= 4; if (first) { o->r = 1; o->g = 2; o->b = 3; } o->a = has ? first ? 0 : 3 : -1; if ((f->bitmapInfo & 0x7000) == 0x2000) { o->r = 3 - o->r; o->g = 3 - o->g; o->b = 3 - o->b; if (has) o->a = 3 - o->a; } return 1;
}
static u8 times(int c, int a) { int x = c * a + 128; return (x + (x >> 8)) >> 8; } static u8 over(int c, int a) { int x = a ? (c * 255 + a / 2) / a : 0; return x > 255 ? 255 : x; }
@interface _IPConverter : NSObject { @public Order from, to; u8 background[3]; }
@end
@implementation _IPConverter
@end
void *vImageConverter_CreateWithCGImageFormat(const Format *from, const Format *to, const CGFloat *background, uint32_t flags, Error *e) { _IPConverter *c = [_IPConverter new]; if (!parse(from, &c->from) || !parse(to, &c->to)) { if (e) *e = BadFormat; NSLog(@"[missing] vImage converter for %u and %u bits per pixel", from ? from->bitsPerPixel : 0, to ? to->bitsPerPixel : 0); return NULL; } if (background) for (int i = 0; i < 3; i++) c->background[i] = background[i] * 255; if (e) *e = 0; return (__bridge_retained void *)c; }
void vImageConverter_Retain(void *c) { if (c) { void *more = (__bridge_retained void *)(__bridge id)c; } } void vImageConverter_Release(void *c) { if (c) { id o = (__bridge_transfer id)c; } }
unsigned long vImageConverter_GetNumberOfSourceBuffers(void *c) { return 1; } unsigned long vImageConverter_GetNumberOfDestinationBuffers(void *c) { return 1; } Error vImageConverter_MustOperateOutOfPlace(void *p, const Buffer *a, const Buffer *b, uint32_t flags) { _IPConverter *c = (__bridge id)p; return c->from.bytes == c->to.bytes ? 0 : -21780; }
Error vImageConvert_AnyToAny(void *p, const Buffer *from, const Buffer *to, void *temp, uint32_t flags) {
	if (!p || !from || !to || !from->data || !to->data) return IsNull; if (from->width < to->width || from->height < to->height) return WrongSize; _IPConverter *c = (__bridge id)p; Order s = c->from, d = c->to; const u8 *back = c->background;
	for (unsigned long y = 0; y < to->height; y++) { const u8 *in = ROW(from, y); u8 *out = ROW(to, y); for (unsigned long x = 0; x < to->width; x++, in += s.bytes, out += d.bytes) {
		int r = in[s.r], g = in[s.g], b = in[s.b], a = s.a < 0 ? 255 : in[s.a]; if (d.a < 0 && s.a >= 0) { if (!s.isPremultiplied) { r = times(r, a); g = times(g, a); b = times(b, a); } r = MIN(255, r + times(back[0], 255 - a)); g = MIN(255, g + times(back[1], 255 - a)); b = MIN(255, b + times(back[2], 255 - a)); } else if (d.a >= 0 && s.isPremultiplied != d.isPremultiplied && a != 255 && s.a >= 0) { if (d.isPremultiplied) { r = times(r, a); g = times(g, a); b = times(b, a); } else { r = over(r, a); g = over(g, a); b = over(b, a); } }
		if (d.bytes == 1) { out[0] = s.bytes == 1 ? r : (r * 54 + g * 183 + b * 19) >> 8; continue; } if (d.bytes == 4 && d.a < 0) out[6 - d.r - d.g - d.b] = 255; out[d.r] = r; out[d.g] = g; out[d.b] = b; if (d.a >= 0) out[d.a] = a; } }
	return 0;
}
Error vImageBuffer_Init(Buffer *b, unsigned long h, unsigned long w, uint32_t bits, uint32_t flags) { if (!b) return IsNull; size_t row = ((w * bits + 7) / 8 + 63) & ~63ul; b->height = h; b->width = w; b->rowBytes = row; if (flags & 512) { b->data = NULL; return 64; } b->data = malloc(row * h + 64); return b->data ? 0 : NoMemory; }
CGSize vImageBuffer_GetSize(const Buffer *b) { return CGSizeMake(b->width, b->height); }
static const Format usual = {8, 32, NULL, 1, 0, NULL, 0};
Error vImageBuffer_InitWithCGImage(Buffer *b, Format *f, const CGFloat *background, void *image, uint32_t flags) {
	if (!b || !image) return IsNull; unsigned long w = CGImageGetWidth(image), h = CGImageGetHeight(image); if (f && !f->bitsPerPixel) { void *space = f->colorSpace; *f = usual; f->colorSpace = space; } Buffer t; Error e = vImageBuffer_Init(&t, h, w, 32, 0); if (e) return e; __builtin_memset(t.data, 0, t.rowBytes * h); void *space = CGColorSpaceCreateDeviceRGB(), *c = CGBitmapContextCreate(t.data, w, h, 8, t.rowBytes, space, 1); CGContextDrawImage(c, CGRectMake(0, 0, w, h), image); CGContextRelease(c); CGColorSpaceRelease(space);
	void *v = vImageConverter_CreateWithCGImageFormat(&usual, f ?: &usual, background, 0, &e); if (v && !(flags & 512)) e = vImageBuffer_Init(b, h, w, f ? f->bitsPerPixel : 32, 0); if (v && !e) e = vImageConvert_AnyToAny(v, &t, b, NULL, 0); vImageConverter_Release(v); free(t.data); return e;
}
void *vImageCreateCGImageFromBuffer(const Buffer *b, const Format *f, void (*done)(void *, void *), void *user, uint32_t flags, Error *e) {
	Error x = 0; void *v = vImageConverter_CreateWithCGImageFormat(f, &usual, NULL, 0, &x), *image = NULL; Buffer t; if (v && !(x = vImageBuffer_Init(&t, b->height, b->width, 32, 0))) { x = vImageConvert_AnyToAny(v, b, &t, NULL, 0); void *space = CGColorSpaceCreateDeviceRGB(), *c = CGBitmapContextCreate(t.data, t.width, t.height, 8, t.rowBytes, space, 1); image = CGBitmapContextCreateImage(c); CGContextRelease(c); CGColorSpaceRelease(space); free(t.data); } vImageConverter_Release(v); if (image && flags & 512) { if (done) done(user, b->data); else free(b->data); } if (e) *e = x; return image;
}

// Four channels of any kind
#define EACH(from, to, ...) if (!from || !to || !from->data || !to->data) return IsNull; for (unsigned long y = 0; y < to->height; y++) { const u8 *s = ROW(from, y); u8 *d = ROW(to, y); for (unsigned long x = 0; x < to->width; x++, s += 4, d += 4) { __VA_ARGS__ } } return 0;
Error vImagePermuteChannels_ARGB8888(const Buffer *a, const Buffer *b, const u8 map[4], uint32_t flags) { EACH(a, b, u8 p[4] = {s[map[0]], s[map[1]], s[map[2]], s[map[3]]}; __builtin_memcpy(d, p, 4);) }
Error vImagePremultiplyData_RGBA8888(const Buffer *a, const Buffer *b, uint32_t flags) { EACH(a, b, int k = s[3]; for (int i = 0; i < 3; i++) d[i] = times(s[i], k); d[3] = k;) } Error vImagePremultiplyData_ARGB8888(const Buffer *a, const Buffer *b, uint32_t flags) { EACH(a, b, int k = s[0]; for (int i = 1; i < 4; i++) d[i] = times(s[i], k); d[0] = k;) } Error vImageUnpremultiplyData_RGBA8888(const Buffer *a, const Buffer *b, uint32_t flags) { EACH(a, b, int k = s[3]; for (int i = 0; i < 3; i++) d[i] = over(s[i], k); d[3] = k;) } Error vImageUnpremultiplyData_ARGB8888(const Buffer *a, const Buffer *b, uint32_t flags) { EACH(a, b, int k = s[0]; for (int i = 1; i < 4; i++) d[i] = over(s[i], k); d[0] = k;) } Error vImagePremultiplyData_BGRA8888(const Buffer *a, const Buffer *b, uint32_t f) { return vImagePremultiplyData_RGBA8888(a, b, f); } Error vImageUnpremultiplyData_BGRA8888(const Buffer *a, const Buffer *b, uint32_t f) { return vImageUnpremultiplyData_RGBA8888(a, b, f); }
Error vImageVerticalReflect_ARGB8888(const Buffer *a, const Buffer *b, uint32_t flags) { if (!a || !b) return IsNull; size_t n = b->width * 4; u8 *t = malloc(n + 1); for (unsigned long y = 0; y < (b->height + 1) / 2; y++) { unsigned long z = b->height - 1 - y; __builtin_memcpy(t, ROW(a, y), n); memmove(ROW(b, y), ROW(a, z), n); __builtin_memcpy(ROW(b, z), t, n); } free(t); return 0; } Error vImageHorizontalReflect_ARGB8888(const Buffer *a, const Buffer *b, uint32_t flags) { if (!a || !b) return IsNull; for (unsigned long y = 0; y < b->height; y++) { const uint32_t *s = (void *)ROW(a, y); uint32_t *d = (void *)ROW(b, y); for (unsigned long x = 0; x < (b->width + 1) / 2; x++) { uint32_t p = s[x], q = s[b->width - 1 - x]; d[x] = q; d[b->width - 1 - x] = p; } } return 0; }
Error vImageBufferFill_ARGB8888(const Buffer *b, const u8 c[4], uint32_t flags) { const Buffer *a = b; EACH(a, b, __builtin_memcpy(d, c, 4);) } Error vImageCopyBuffer(const Buffer *a, const Buffer *b, size_t size, uint32_t flags) { if (!a || !b) return IsNull; for (unsigned long y = 0; y < b->height; y++) memmove(ROW(b, y), ROW(a, y), b->width * size); return 0; }
/// Average of what each new pixel covers, or between the nearest ones.
static Error scale(const Buffer *a, const Buffer *b, int n) {
	if (!a || !b || !a->data || !b->data) return IsNull; if (!a->width || !a->height) return BadParameter; double kx = (double)a->width / b->width, ky = (double)a->height / b->height;
	for (unsigned long y = 0; y < b->height; y++) for (unsigned long x = 0; x < b->width; x++) { double sum[4] = {}, all = 0, y0 = y * ky, y1 = y0 + ky, x0 = x * kx, x1 = x0 + kx; if (ky < 1) { y0 = (y + .5) * ky - .5; y1 = y0 + 1; } if (kx < 1) { x0 = (x + .5) * kx - .5; x1 = x0 + 1; } long ya = y0 < 0 ? -1 : y0, xa = x0 < 0 ? -1 : x0; for (long v = ya; v < y1; v++) { double wy = MIN(v + 1, y1) - MAX(v, y0); if (wy <= 0) continue; const u8 *row = ROW(a, v < 0 ? 0 : v >= a->height ? a->height - 1 : v); for (long u = xa; u < x1; u++) { double w = (MIN(u + 1, x1) - MAX(u, x0)) * wy; if (w <= 0) continue; const u8 *p = row + n * (u < 0 ? 0 : u >= a->width ? a->width - 1 : u); for (int i = 0; i < n; i++) sum[i] += p[i] * w; all += w; } } u8 *d = ROW(b, y) + x * n; for (int i = 0; i < n; i++) d[i] = sum[i] / all + .5; }
	return 0;
}
Error vImageScale_ARGB8888(const Buffer *a, const Buffer *b, void *t, uint32_t flags) { return flags & 128 ? 0 : scale(a, b, 4); } Error vImageScale_Planar8(const Buffer *a, const Buffer *b, void *t, uint32_t flags) { return flags & 128 ? 0 : scale(a, b, 1); }
/// Average of a rectangle around each pixel. Flag 8 repeats the edges, 2 uses a color.
Error vImageBoxConvolve_ARGB8888(const Buffer *a, const Buffer *b, void *temp, unsigned long ox, unsigned long oy, uint32_t kh, uint32_t kw, const u8 *back, uint32_t flags) {
	if (flags & 128) return 0; if (!a || !b) return IsNull; if (!(kh & 1) || !(kw & 1)) return -21767; unsigned long w = b->width, h = b->height; Buffer m; Error e = vImageBuffer_Init(&m, h, w, 32, 0); if (e) return e;
	for (int pass = 0; pass < 2; pass++) { const Buffer *in = pass ? &m : a, *out = pass ? b : &m; long lines = pass ? w : h, n = pass ? h : w, r = (pass ? kh : kw) / 2, k = r * 2 + 1; for (long l = 0; l < lines; l++) for (int c = 0; c < 4; c++) { size_t si = pass ? in->rowBytes : 4, so = pass ? out->rowBytes : 4; const u8 *s = (pass ? ROW(in, 0) + l * 4 : ROW(in, l)) + c; u8 *d = (pass ? ROW(out, 0) + l * 4 : ROW(out, l)) + c; long sum = 0; 
#define AT(i) (i < 0 ? flags & 2 && back ? back[c] : s[0] : i >= n ? flags & 2 && back ? back[c] : s[(n - 1) * si] : s[(i) * si])
		for (long i = -r; i <= r; i++) sum += AT(i); for (long i = 0; i < n; i++) { d[i * so] = (sum + k / 2) / k; sum += AT((i + r + 1)) - AT((i - r)); } } }
	free(m.data); return 0;
}
Error vImageTentConvolve_ARGB8888(const Buffer *a, const Buffer *b, void *t, unsigned long ox, unsigned long oy, uint32_t kh, uint32_t kw, const u8 *back, uint32_t f) { uint32_t h = (kh / 2) | 1, w = (kw / 2) | 1; Error e = vImageBoxConvolve_ARGB8888(a, b, t, ox, oy, h, w, back, f); if (e || f & 128) return e; Buffer c; if ((e = vImageBuffer_Init(&c, b->height, b->width, 32, 0))) return e; vImageCopyBuffer(b, &c, 4, 0); e = vImageBoxConvolve_ARGB8888(&c, b, t, ox, oy, h, w, back, f); free(c.data); return e; }
