/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Parts of CoreFoundation, CoreGraphics and CoreText.
#import "internal.h"
#import "devices.h"
#define R(x) ((__bridge_retained void *)(x))
#define O(T, x) ((__bridge T *)(x))
id objc_retain(id); void objc_release(id);

// === CoreFoundation ===
@interface NSLocale : NSObject
- (NSString *)localeIdentifier;
@end
enum { TypeString = 7, TypeNull = 16, TypeDictionary = 18, TypeArray = 19, TypeData = 20, TypeBoolean = 21, TypeNumber = 22, TypeSet = 17, TypeURL = 29, TypeUUID = 40, TypeDate = 42, TypeError = 27, TypeLocale = 23 };
#define TYPE(name) unsigned long CF##name##GetTypeID(void) { return Type##name; }
TYPE(String) TYPE(Null) TYPE(Dictionary) TYPE(Array) TYPE(Data) TYPE(Boolean) TYPE(Number) TYPE(Set) TYPE(URL) TYPE(UUID) TYPE(Date) TYPE(Error) TYPE(Locale)
unsigned long CFGetTypeID(void *p) {
	id o = (__bridge id)p; if (!o) return 0;
	if ([o isKindOfClass:[NSString class]]) return TypeString; if ([o isKindOfClass:[NSNumber class]]) { const char *t = [o objCType]; return t && (*t == 'B' || *t == 'c') ? TypeBoolean : TypeNumber; }
	if ([o isKindOfClass:[NSDictionary class]]) return TypeDictionary; if ([o isKindOfClass:[NSArray class]]) return TypeArray; if ([o isKindOfClass:[NSData class]]) return TypeData; if ([o isKindOfClass:[NSNull class]]) return TypeNull; if ([o isKindOfClass:[NSSet class]]) return TypeSet; if ([o isKindOfClass:[NSURL class]]) return TypeURL; if ([o isKindOfClass:[NSUUID class]]) return TypeUUID; if ([o isKindOfClass:[NSDate class]]) return TypeDate; if ([o isKindOfClass:[NSError class]]) return TypeError; if ([o isKindOfClass:[NSLocale class]]) return TypeLocale;
	return 1;
}
struct ArrayCallBacks { long version; void *retain, *release, *copyDescription, *equal; }; static const void *retainItem(void *a, void *x) { return (__bridge void *)objc_retain((__bridge id)x); } static void releaseItem(void *a, void *x) { objc_release((__bridge id)x); }
const struct ArrayCallBacks kCFTypeArrayCallBacks = {0, retainItem, releaseItem, 0, 0};
void *CFLocaleGetIdentifier(void *l) { static NSMutableDictionary *known; NSString *s = [O(NSLocale, l) localeIdentifier] ?: @"en_US"; if (!known) known = [NSMutableDictionary new]; if (!known[s]) known[s] = s; return (__bridge void *)known[s]; }
void *CFStringCreateWithCharacters(void *a, const unsigned short *c, long n) { return R([NSString stringWithCharacters:c length:n]); }
long CFStringGetMaximumSizeForEncoding(long n, unsigned e) { return e == 0x100 || e == 0x10000100 || e == 0x14000100 ? n * 2 + 2 : e == 0xc000100 || e == 0x8000100 ? n * 4 : e == 0x8000100 ? n * 3 : n * 3; }
// Returns how many characters have been converted.
long CFStringGetBytes(void *s, struct { long location, length; } range, unsigned e, unsigned char loss, unsigned char external, unsigned char *out, long size, long *used) {
	NSString *x = O(NSString, s); long n = 0, i = range.location, end = i + range.length; BOOL wide = e == 0x100 || e == 0x10000100 || e == 0x14000100, big = e == 0x10000100, ucs4 = e == 0xc000100 || e == 0x1c000100, utf8 = e == 0x8000100;
	while (i < end) {
		unsigned c = [x characterAtIndex:i], k = 1; unsigned char b[4]; int l; if (!wide && c >= 0xd800 && c < 0xdc00 && i + 1 < end) { c = 0x10000 + ((c - 0xd800) << 10) + ([x characterAtIndex:i + 1] - 0xdc00); k = 2; }
		if (wide) { b[big] = c; b[!big] = c >> 8; l = 2; } else if (ucs4) { b[0] = c; b[1] = c >> 8; b[2] = c >> 16; b[3] = 0; l = 4; }
		else if (c < 0x80) { b[0] = c; l = 1; } else if (utf8) { l = c < 0x800 ? 2 : c < 0x10000 ? 3 : 4; unsigned v = c; for (int j = l - 1; j; j--, v >>= 6) b[j] = 0x80 | (v & 63); b[0] = (0xf00 >> l & 0xff) | v; }
		else if (e == 0x201 && c < 0x100) { b[0] = c; l = 1; } else if (loss) { b[0] = loss; l = 1; } else break;
		if (out) { if (n + l > size) break; memcpy(out + n, b, l); } n += l; i += k;
	}
	if (used) *used = n; return i - range.location;
}
unsigned char CFStringTransform(void *s, void *r, void *t, unsigned char x) { return 0; }
void CFDictionaryApplyFunction(void *d, void (*f)(const void *, const void *, void *), void *c) { NSDictionary *x = O(NSDictionary, d); for (id k in [x allKeys]) f((__bridge void *)k, (__bridge void *)x[k], c); }
typedef struct { unsigned char b[16]; } UUIDBytes;
static int hex(unsigned c) { return c <= '9' ? c - '0' : (c | 32) - 'a' + 10; }
UUIDBytes CFUUIDGetUUIDBytes(void *u) { UUIDBytes r; id o = (__bridge id)u; NSString *s = [o isKindOfClass:[NSUUID class]] ? [o UUIDString] : [o description]; for (int i = 0, k = 0; i < 16; i++) { if ([s characterAtIndex:k] == '-') k++; r.b[i] = hex([s characterAtIndex:k]) << 4 | hex([s characterAtIndex:k + 1]); k += 2; } return r; }
void *CFUUIDCreateFromUUIDBytes(void *a, UUIDBytes u) { NSMutableString *s = [NSMutableString string]; for (int i = 0; i < 16; i++) { if (i == 4 || i == 6 || i == 8 || i == 10) [s appendString:@"-"]; [s appendFormat:@"%02X", u.b[i]]; } return R([[NSUUID alloc] initWithUUIDString:s]); }
void *CFCopyDescription(void *o) { return R([(__bridge id)o description]); }

// === CoreGraphics ===
static CGRect standard(CGRect r) { if (r.size.width < 0) { r.origin.x += r.size.width; r.size.width = -r.size.width; } if (r.size.height < 0) { r.origin.y += r.size.height; r.size.height = -r.size.height; } return r; }
BOOL CGRectIsNull(CGRect r);
CGRect CGRectUnion(CGRect a, CGRect b) { if (a.origin.x == __builtin_inf()) return b; if (b.origin.x == __builtin_inf()) return a; a = standard(a); b = standard(b); CGFloat x = MIN(a.origin.x, b.origin.x), y = MIN(a.origin.y, b.origin.y), r = MAX(a.origin.x + a.size.width, b.origin.x + b.size.width), s = MAX(a.origin.y + a.size.height, b.origin.y + b.size.height); return CGRectMake(x, y, r - x, s - y); }

// === CoreText. This only answers questions about which fonts there are. ===
@interface _IPFontDescriptor : NSObject { @public NSDictionary *attributes; CGFloat size; }
@end
@implementation _IPFontDescriptor
@end
extern NSString *const kCTFontURLAttribute, *const kCTFontFamilyNameAttribute, *const kCTFontNameAttribute, *const kCTFontStyleNameAttribute, *const kCTFontTraitsAttribute, *const kCTFontSymbolicTrait;
static _IPFontDescriptor *descriptor(NSDictionary *a, CGFloat size) {
	_IPFontDescriptor *d = [_IPFontDescriptor new]; NSMutableDictionary *m = [NSMutableDictionary dictionary]; for (id k in [a allKeys]) m[k] = a[k]; d->size = size ?: 12;
	NSString *n = m[kCTFontNameAttribute] ?: m[kCTFontFamilyNameAttribute] ?: @"Helvetica"; BOOL bold = [n rangeOfString:@"Bold"].length, italic = [n rangeOfString:@"Italic"].length || [n rangeOfString:@"Oblique"].length, mono = [n rangeOfString:@"Courier"].length || [n rangeOfString:@"Mono"].length || [n rangeOfString:@"Menlo"].length, serif = [n rangeOfString:@"Times"].length || [n rangeOfString:@"Georgia"].length;
	NSString *style = bold && italic ? @"BoldItalic" : bold ? @"Bold" : italic ? @"Italic" : @"Regular";
	if (!m[kCTFontNameAttribute]) m[kCTFontNameAttribute] = n; if (!m[kCTFontFamilyNameAttribute]) m[kCTFontFamilyNameAttribute] = n; if (!m[kCTFontStyleNameAttribute]) m[kCTFontStyleNameAttribute] = style;
	if (!m[kCTFontTraitsAttribute]) m[kCTFontTraitsAttribute] = @{kCTFontSymbolicTrait: [NSNumber numberWithInt:(bold ? 2 : 0) | (italic ? 1 : 0) | (mono ? 1024 : 0)]};
	m[kCTFontURLAttribute] = [NSURL fileURLWithPath:[NSString stringWithFormat:@"/System/Library/Fonts/Liberation%@-%@.ttf", mono ? @"Mono" : serif ? @"Serif" : @"Sans", style]];
	d->attributes = m; return d;
}
void *CTFontDescriptorCreateWithAttributes(void *a) { return R(descriptor(O(NSDictionary, a), 0)); }
void *CTFontDescriptorCreateWithNameAndSize(void *n, CGFloat s) { return R(descriptor(n ? @{kCTFontNameAttribute: O(NSString, n)} : @{}, s)); }
void *CTFontDescriptorCreateMatchingFontDescriptor(void *d, void *s) { return d ? (__bridge void *)objc_retain((__bridge id)d) : NULL; }
void *CTFontDescriptorCreateMatchingFontDescriptors(void *d, void *s) { return d ? R(@[(__bridge id)d]) : NULL; }
void *CTFontDescriptorCopyAttribute(void *d, void *k) { return d ? R(O(_IPFontDescriptor, d)->attributes[(__bridge id)k]) : NULL; }
void *CTFontCreateUIFontForLanguage(unsigned t, CGFloat s, void *l) { return R(descriptor(@{kCTFontNameAttribute: t == 3 ? @"Helvetica-Bold" : @"Helvetica"}, s)); }
void *CTFontCreateWithName(void *n, CGFloat s, void *m) { return CTFontDescriptorCreateWithNameAndSize(n, s); } void *CTFontCreateWithFontDescriptor(void *d, CGFloat s, void *m) { return R(descriptor(O(_IPFontDescriptor, d)->attributes, s ?: O(_IPFontDescriptor, d)->size)); }
void *CTFontCopyFontDescriptor(void *f) { return CTFontDescriptorCreateMatchingFontDescriptor(f, NULL); } CGFloat CTFontGetSize(void *f) { return O(_IPFontDescriptor, f)->size; }
void *CTFontCopyPostScriptName(void *f) { return CTFontDescriptorCopyAttribute(f, (__bridge void *)kCTFontNameAttribute); } void *CTFontCopyFamilyName(void *f) { return CTFontDescriptorCopyAttribute(f, (__bridge void *)kCTFontFamilyNameAttribute); } void *CTFontCopyAttribute(void *f, void *k) { return CTFontDescriptorCopyAttribute(f, k); }
void *CTFontCopyDefaultCascadeListForLanguages(void *f, void *l) { return R(@[(__bridge id)f]); } void *CTFontCreateForString(void *f, void *s, struct { long a, b; } r) { return CTFontDescriptorCreateMatchingFontDescriptor(f, NULL); }
@implementation UIFont (IPNames)
+ (NSArray *)familyNames { return @[@"Arial", @"Courier New", @"Helvetica", @"Helvetica Neue", @"Times New Roman"]; }
+ (NSArray *)fontNamesForFamilyName:(NSString *)n { NSDictionary *d = @{@"Arial": @[@"ArialMT", @"Arial-BoldMT", @"Arial-ItalicMT", @"Arial-BoldItalicMT"], @"Courier New": @[@"CourierNewPSMT", @"CourierNewPS-BoldMT", @"CourierNewPS-ItalicMT", @"CourierNewPS-BoldItalicMT"], @"Helvetica": @[@"Helvetica", @"Helvetica-Bold", @"Helvetica-Oblique", @"Helvetica-BoldOblique"], @"Helvetica Neue": @[@"HelveticaNeue", @"HelveticaNeue-Bold", @"HelveticaNeue-Italic"], @"Times New Roman": @[@"TimesNewRomanPSMT", @"TimesNewRomanPS-BoldMT", @"TimesNewRomanPS-ItalicMT", @"TimesNewRomanPS-BoldItalicMT"]}; return d[n] ?: @[]; }
@end

// === Swift ===

// The Swift runtime replaces these. The old one gets called for what it doesn't
// know.
typedef BOOL (*IPClassHook)(const char *name, Class *out);
void _ipain_set_class_hook(IPClassHook hook);
static BOOL noClass(const char *name, Class *out) { return NO; }
static BOOL noName(Class c, const char **out) { return NO; }
void objc_setHook_getClass(IPClassHook hook, IPClassHook *old) { static IPClassHook current = noClass; *old = current; current = hook; _ipain_set_class_hook(hook); }
void objc_setHook_getImageName(BOOL (*hook)(Class, const char **), BOOL (**old)(Class, const char **)) { static BOOL (*current)(Class, const char **) = noName; *old = current; current = hook; }
// It's important that these are the same as -[NSString hash].
NSUInteger CFStringHashNSString(NSString *s) { return s.hash; }
NSUInteger CFStringHashCString(const uint8_t *bytes, NSInteger length) { return [[NSString alloc] initWithBytes:bytes length:length encoding:4].hash; }
void _ipain_set_class_namer(const char *(*hook)(Class));
static const char *noNameYet(Class c) { return NULL; }
void objc_setHook_lazyClassNamer(const char *(*hook)(Class), const char *(**old)(Class)) { *old = noNameYet; _ipain_set_class_namer(hook); }

// === What newer Unity versions need ===
NSString *const AVAudioSessionInterruptionOptionKey = @"AVAudioSessionInterruptionOptionKey", *const AVPlayerRateDidChangeNotification = @"AVPlayerRateDidChangeNotification", *const AVPlayerRateDidChangeReasonKey = @"AVPlayerRateDidChangeReasonKey", *const UIWindowDidBecomeVisibleNotification = @"UIWindowDidBecomeVisibleNotification";
BOOL CGRectIsEmpty(CGRect r) { return r.size.width == 0 || r.size.height == 0; }
int AudioUnitRender(void *u, void *f, void *t, unsigned b, unsigned n, void *d) { return -10863; }
void sys_icache_invalidate(void *p, unsigned long n);
/// Makes a function that calls a block. The selector gets replaced by the
/// object, and the object by the block.
void *imp_implementationWithBlock(id block) {
	uint32_t *code = malloc(32); const uint32_t instructions[] = {0xaa0003e1 /* mov x1, x0 */, 0x58000080 /* ldr x0, #16 */, 0xf9400810 /* ldr x16, [x0, #16] */, 0xd61f0200 /* br x16 */, 0xd503201f};
	memcpy(code, instructions, 20); *(void **)(code + 6) = (__bridge_retained void *)[block copy]; code[1] = 0x580000a0; /* ldr x0, #20 */ sys_icache_invalidate(code, 32); return code;
}
id imp_getBlock(void *imp) { return (__bridge id)*(void **)((uint32_t *)imp + 6); } BOOL imp_removeBlock(void *imp) { return YES; }
