/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// CoreMedia, CoreVideo, Security, haptics, game controllers and video players.
// Times and pixel buffers work. The rest politely says that it isn't there.
#import "internal.h"
void _ipain_missing_function(const char *);
#define NONE(T, name, ...) T name(__VA_ARGS__) { return (T)0; }

// === CoreMedia ===
#pragma pack(push, 4)
typedef struct { long long value; int timescale; unsigned flags; long long epoch; } CMTime; typedef struct { CMTime start, duration; } CMTimeRange;
#pragma pack(pop)
const CMTime kCMTimeInvalid = {0, 0, 0, 0}, kCMTimeZero = {0, 1, 1, 0}, kCMTimePositiveInfinity = {0, 0, 5, 0}, kCMTimeNegativeInfinity = {0, 0, 9, 0}, kCMTimeIndefinite = {0, 0, 17, 0}; const CMTimeRange kCMTimeRangeZero = {{0, 1, 1, 0}, {0, 1, 1, 0}}, kCMTimeRangeInvalid;
CMTime CMTimeMake(long long v, int s) { return (CMTime){v, s, s > 0, 0}; } CMTime CMTimeMakeWithEpoch(long long v, int s, long long e) { return (CMTime){v, s, s > 0, e}; }
CMTime CMTimeMakeWithSeconds(double t, int s) { double v = t * s; return CMTimeMake((long long)(v < 0 ? v - .5 : v + .5), s); }
double CMTimeGetSeconds(CMTime t) { return !(t.flags & 1) ? __builtin_nan("") : t.flags & 4 ? __builtin_inf() : t.flags & 8 ? -__builtin_inf() : t.timescale ? (double)t.value / t.timescale : __builtin_nan(""); }
CMTime CMTimeConvertScale(CMTime t, int s, unsigned method) { if ((t.flags & 0x1d) != 1 || t.timescale == s || !t.timescale) return t; return CMTimeMake((long long)((__int128)t.value * s / t.timescale), s); }
static CMTime combine(CMTime a, CMTime b, int sign) {
	if (!(a.flags & b.flags & 1)) return kCMTimeInvalid; if (a.flags & 0x1c) return a; if (b.flags & 0x1c) return sign > 0 ? b : b.flags & 4 ? kCMTimeNegativeInfinity : kCMTimePositiveInfinity;
	int s = a.timescale; if (b.timescale != s) { long long x = a.timescale, y = b.timescale; while (y) { long long t = x % y; x = y; y = t; } long long l = (long long)a.timescale / x * b.timescale; s = l > 0x7fffffff ? MAX(a.timescale, b.timescale) : (int)l; }
	return CMTimeMake(CMTimeConvertScale(a, s, 1).value + sign * CMTimeConvertScale(b, s, 1).value, s);
}
CMTime CMTimeAdd(CMTime a, CMTime b) { return combine(a, b, 1); } CMTime CMTimeSubtract(CMTime a, CMTime b) { return combine(a, b, -1); } CMTime CMTimeMultiply(CMTime t, int m) { t.value *= m; return t; }
int CMTimeCompare(CMTime a, CMTime b) { double x = a.flags & 1 ? CMTimeGetSeconds(a) : -__builtin_inf(), y = b.flags & 1 ? CMTimeGetSeconds(b) : -__builtin_inf(); return x < y ? -1 : x > y; }
CMTimeRange CMTimeRangeMake(CMTime s, CMTime d) { return (CMTimeRange){s, d}; } CMTime CMTimeRangeGetEnd(CMTimeRange r) { return CMTimeAdd(r.start, r.duration); } BOOL CMTimeRangeContainsTime(CMTimeRange r, CMTime t) { return CMTimeCompare(t, r.start) >= 0 && CMTimeCompare(t, CMTimeRangeGetEnd(r)) < 0; }
CMTimeRange CMTimeRangeFromTimeToTime(CMTime a, CMTime b) { return (CMTimeRange){a, CMTimeSubtract(b, a)}; } BOOL CMTimeRangeEqual(CMTimeRange a, CMTimeRange b) { return !CMTimeCompare(a.start, b.start) && !CMTimeCompare(a.duration, b.duration); } BOOL CMTimeRangeContainsTimeRange(CMTimeRange a, CMTimeRange b) { return CMTimeCompare(b.start, a.start) >= 0 && CMTimeCompare(CMTimeRangeGetEnd(b), CMTimeRangeGetEnd(a)) <= 0; }
CMTimeRange CMTimeRangeGetIntersection(CMTimeRange a, CMTimeRange b) { CMTime s = CMTimeCompare(a.start, b.start) > 0 ? a.start : b.start, x = CMTimeRangeGetEnd(a), y = CMTimeRangeGetEnd(b), e = CMTimeCompare(x, y) < 0 ? x : y; return CMTimeCompare(s, e) < 0 ? CMTimeRangeFromTimeToTime(s, e) : kCMTimeRangeZero; }
CMTimeRange CMTimeRangeGetUnion(CMTimeRange a, CMTimeRange b) { CMTime s = CMTimeCompare(a.start, b.start) < 0 ? a.start : b.start, x = CMTimeRangeGetEnd(a), y = CMTimeRangeGetEnd(b); return CMTimeRangeFromTimeToTime(s, CMTimeCompare(x, y) > 0 ? x : y); }
NONE(void *, CMAudioFormatDescriptionGetRichestDecodableFormat, void *d) NONE(void *, CMAudioFormatDescriptionGetStreamBasicDescription, void *d) NONE(unsigned long, CMBlockBufferGetTypeID, void) NONE(void *, CMFormatDescriptionGetExtension, void *d, void *k) NONE(void *, CMFormatDescriptionGetExtensions, void *d) NONE(unsigned, CMFormatDescriptionGetMediaSubType, void *d) NONE(void *, CMSampleBufferGetDataBuffer, void *b) NONE(void *, CMSampleBufferGetImageBuffer, void *b) NONE(long, CMSampleBufferGetNumSamples, void *b)
int CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(void *b) { return -12731; } CMTime CMSampleBufferGetPresentationTimeStamp(void *b) { return kCMTimeInvalid; } CMTime CMSampleBufferGetOutputPresentationTimeStamp(void *b) { return kCMTimeInvalid; } CGSize CMVideoFormatDescriptionGetPresentationDimensions(void *d, BOOL a, BOOL b) { return CGSizeMake(0, 0); }

// === CoreVideo ===
@interface _IPPixelBuffer : NSObject { @public void *data; size_t width, height, row, planes; unsigned format; size_t planeOffset[3], planeRow[3], planeWidth[3], planeHeight[3]; }
@end
@implementation _IPPixelBuffer
- (void)dealloc { free(data); }
@end
#define PB(x) ((__bridge _IPPixelBuffer *)(x))
id objc_retain(id); void objc_release(id);
void *CVBufferRetain(void *b) { return b ? (__bridge void *)objc_retain((__bridge id)b) : 0; } void CVBufferRelease(void *b) { if (b) objc_release((__bridge id)b); } void *CVPixelBufferRetain(void *b) { return CVBufferRetain(b); } void CVPixelBufferRelease(void *b) { CVBufferRelease(b); }
int CVPixelBufferCreate(void *a, size_t w, size_t h, unsigned f, void *attributes, void **out) {
	_IPPixelBuffer *b = [_IPPixelBuffer new]; b->width = w; b->height = h; b->format = f; size_t size;
	if (f == '420v' || f == '420f') { b->planes = 2; b->planeRow[0] = b->planeRow[1] = (w + 63) & ~63ul; b->planeWidth[0] = w; b->planeHeight[0] = h; b->planeWidth[1] = (w + 1) / 2; b->planeHeight[1] = (h + 1) / 2; b->planeOffset[1] = b->planeRow[0] * h; b->row = b->planeRow[0]; size = b->planeOffset[1] + b->planeRow[1] * b->planeHeight[1]; }
	else { size_t bytes = f == 'RGhA' ? 8 : f == 'L008' ? 1 : f == '2C08' || f == 'L00h' ? 2 : 4; b->row = (w * bytes + 63) & ~63ul; size = b->row * h; }
	b->data = calloc(1, size + 1); *out = (__bridge_retained void *)b; return 0;
}
int CVPixelBufferLockBaseAddress(void *b, unsigned long long f) { return 0; } int CVPixelBufferUnlockBaseAddress(void *b, unsigned long long f) { return 0; } void *CVPixelBufferGetBaseAddress(void *b) { return b ? PB(b)->data : 0; } size_t CVPixelBufferGetBytesPerRow(void *b) { return b ? PB(b)->row : 0; } size_t CVPixelBufferGetWidth(void *b) { return b ? PB(b)->width : 0; } size_t CVPixelBufferGetHeight(void *b) { return b ? PB(b)->height : 0; } unsigned CVPixelBufferGetPixelFormatType(void *b) { return b ? PB(b)->format : 0; } size_t CVPixelBufferGetPlaneCount(void *b) { return b ? PB(b)->planes : 0; } unsigned long CVPixelBufferGetTypeID(void) { return 0x4356; }
void *CVPixelBufferGetBaseAddressOfPlane(void *b, size_t p) { return b && p < 3 ? (char *)PB(b)->data + PB(b)->planeOffset[p] : 0; } size_t CVPixelBufferGetBytesPerRowOfPlane(void *b, size_t p) { return b && p < 3 ? PB(b)->planeRow[p] : 0; } size_t CVPixelBufferGetWidthOfPlane(void *b, size_t p) { return b && p < 3 ? PB(b)->planeWidth[p] : 0; } size_t CVPixelBufferGetHeightOfPlane(void *b, size_t p) { return b && p < 3 ? PB(b)->planeHeight[p] : 0; }
int CVMetalTextureCacheCreate(void *a, void *b, void *d, void *t, void **out) { *out = 0; return -6661; } int CVMetalTextureCacheCreateTextureFromImage(void *a) { return -6661; } void CVMetalTextureCacheFlush(void *c, unsigned long long f) {} void *CVMetalTextureGetTexture(void *t) { return 0; }

// === Security. Certificates are checked by the host, if at all. ===
NONE(void *, SecCertificateCopyData, void *c) NONE(void *, SecCertificateCreateWithData, void *a, void *d) NONE(void *, SecPolicyCreateBasicX509, void) NONE(void *, SecTrustGetCertificateAtIndex, void *t, long i) NONE(long, SecTrustGetCertificateCount, void *t) NONE(BOOL, SecTrustEvaluateWithError, void *t, void **e)
int SecTrustCreateWithCertificates(void *a, void *b, void **out) { *out = 0; return -50; } int SecTrustEvaluate(void *t, unsigned *r) { *r = 5; return -50; } int SecTrustGetTrustResult(void *t, unsigned *r) { *r = 5; return -50; }

// === Accessibility ===
NONE(BOOL, UIAccessibilityIsBoldTextEnabled, void) NONE(BOOL, UIAccessibilityIsClosedCaptioningEnabled, void) NONE(BOOL, UIAccessibilityIsVoiceOverRunning, void) NONE(BOOL, UIAccessibilityIsReduceMotionEnabled, void) NONE(BOOL, UIAccessibilityIsReduceTransparencyEnabled, void) NONE(BOOL, UIAccessibilityIsSwitchControlRunning, void) NONE(BOOL, UIAccessibilityIsGuidedAccessEnabled, void) NONE(BOOL, UIAccessibilityDarkerSystemColorsEnabled, void) void UIAccessibilityPostNotification(unsigned n, id a) {}

// === Haptics: there's nothing that could vibrate. ===
@implementation UIFeedbackGenerator
- (void)prepare {}
@end
@implementation UIImpactFeedbackGenerator
- (instancetype)initWithStyle:(NSInteger)s { return [super init]; } - (void)impactOccurred {} - (void)impactOccurredWithIntensity:(CGFloat)i {}
@end
@implementation UISelectionFeedbackGenerator
- (void)selectionChanged {}
@end
@implementation UINotificationFeedbackGenerator
- (void)notificationOccurred:(NSInteger)t {}
@end
