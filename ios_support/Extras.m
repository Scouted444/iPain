/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Small functions and values that apps refer to. Constants.m has the strings.
#import "internal.h"
#define OBJ(x) ((__bridge id)(void *)(x))
#define OWNED(...) ((__bridge_retained void *)(__VA_ARGS__))
void free(void *); int munmap(void *, size_t); int vm_deallocate(unsigned, unsigned long, size_t); extern unsigned mach_task_self_; void *opendir(const char *); int *__error(void); void _ipain_missing_function(const char *); const char *sel_getName(SEL);

// === Foundation ===
typedef void (^Deallocator)(void *, NSUInteger);
const Deallocator NSDataDeallocatorVM = ^(void *p, NSUInteger n) { vm_deallocate(mach_task_self_, (unsigned long)p, n); }, NSDataDeallocatorUnmap = ^(void *p, NSUInteger n) { munmap(p, n); }, NSDataDeallocatorFree = ^(void *p, NSUInteger n) { free(p); }, NSDataDeallocatorNone = ^(void *p, NSUInteger n) {};
const float NSURLSessionTaskPriorityDefault = 0.5, NSURLSessionTaskPriorityLow = 0.25, NSURLSessionTaskPriorityHigh = 0.75; const long long NSURLSessionTransferSizeUnknown = -1;
NSRange NSUnionRange(NSRange a, NSRange b) { NSUInteger s = MIN(a.location, b.location), e = MAX(a.location + a.length, b.location + b.length); return NSMakeRange(s, e - s); }
NSRange NSIntersectionRange(NSRange a, NSRange b) { NSUInteger s = MAX(a.location, b.location), e = MIN(a.location + a.length, b.location + b.length); return s < e ? NSMakeRange(s, e - s) : NSMakeRange(0, 0); }
@interface NSRunLoop (IPRun)
- (void)run;
@end
void CFRunLoopRun(void) { [[NSRunLoop currentRunLoop] run]; }
const double kCFAbsoluteTimeIntervalSince1970 = 978307200, kCFAbsoluteTimeIntervalSince1904 = 3061152000; void *const kCFAllocatorMalloc = NULL;
static const void *keep(void *a, const void *x) { return OWNED(OBJ(x)); } static void drop(void *a, const void *x) { id o = (__bridge_transfer id)(void *)x; } static unsigned char same(const void *a, const void *b) { return [OBJ(a) isEqual:OBJ(b)]; } static unsigned long hashOf(const void *x) { return [OBJ(x) hash]; } static void *describe(const void *x) { return OWNED([OBJ(x) description]); }
const struct { long version; const void *(*retain)(void *, const void *); void (*release)(void *, const void *); void *(*describe)(const void *); unsigned char (*equal)(const void *, const void *); unsigned long (*hash)(const void *); } kCFTypeSetCallBacks = {0, keep, drop, describe, same, hashOf};

// The emulator has these too, but exceptions can't pass through its functions.
id objc_msgSend(id, SEL, ...);
@implementation NSObject (IPPerform)
- (id)performSelector:(SEL)s { return ((id (*)(id, SEL))objc_msgSend)(self, s); } - (id)performSelector:(SEL)s withObject:(id)a { return ((id (*)(id, SEL, id))objc_msgSend)(self, s, a); } - (id)performSelector:(SEL)s withObject:(id)a withObject:(id)b { return ((id (*)(id, SEL, id, id))objc_msgSend)(self, s, a, b); }
@end

#define FOR_EACH(name) @implementation name (IPPerformAll) - (void)makeObjectsPerformSelector:(SEL)s { for (id o in [self copy]) ((void (*)(id, SEL))objc_msgSend)(o, s); } - (void)makeObjectsPerformSelector:(SEL)s withObject:(id)a { for (id o in [self copy]) ((void (*)(id, SEL, id))objc_msgSend)(o, s, a); } @end
FOR_EACH(NSArray) FOR_EACH(NSSet)

// === UIKit and Core Graphics ===
const CGFloat UIWindowLevelNormal = 0; const unsigned UIAccessibilityAnnouncementNotification = 1008; const struct { CGFloat x, y; } UIOffsetZero = {0, 0}; const CGRect CGRectInfinite = {{-0x1.fffffffffffffp+1022, -0x1.fffffffffffffp+1022}, {0x1.fffffffffffffp+1023, 0x1.fffffffffffffp+1023}};
const uint64_t UIAccessibilityTraitLink = 2, UIAccessibilityTraitPlaysSound = 16, UIAccessibilityTraitSummaryElement = 128, UIAccessibilityTraitUpdatesFrequently = 512, UIAccessibilityTraitStartsMediaSession = 2048, UIAccessibilityTraitCausesPageTurn = 16384;
#define NO_FOR(name) BOOL name(void) { return NO; }
NO_FOR(UIAccessibilityButtonShapesEnabled) NO_FOR(UIAccessibilityIsGrayscaleEnabled) NO_FOR(UIAccessibilityIsInvertColorsEnabled) NO_FOR(UIAccessibilityIsOnOffSwitchLabelsEnabled) NO_FOR(UIAccessibilityPrefersCrossFadeTransitions) NO_FOR(UIAccessibilityShouldDifferentiateWithoutColor)
BOOL UIAccessibilityIsVideoAutoplayEnabled(void) { return YES; } BOOL UIAccessibilityIsShakeToUndoEnabled(void) { return YES; } CGRect UIAccessibilityConvertFrameToScreenCoordinates(CGRect r, UIView *v) { r = [v convertRect:r toView:nil]; return v.window ? [v.window convertRect:r toView:nil] : r; }
NSString *NSStringFromUIEdgeInsets(UIEdgeInsets i) { return [NSString stringWithFormat:@"{%.17g, %.17g, %.17g, %.17g}", i.top, i.left, i.bottom, i.right]; }
NSInteger UIContentSizeCategoryCompareToCategory(NSString *a, NSString *b) { NSArray *all = @[@"XS", @"S", @"M", @"L", @"XL", @"XXL", @"XXXL", @"AccessibilityM", @"AccessibilityL", @"AccessibilityXL", @"AccessibilityXXL", @"AccessibilityXXXL"]; NSUInteger i[2]; for (int k = 0; k < 2; k++) i[k] = [all indexOfObject:[k ? b : a stringByReplacingOccurrencesOfString:@"UICTContentSizeCategory" withString:@""]]; return i[0] == i[1] ? 0 : i[0] < i[1] ? -1 : 1; }

// === Other frameworks ===
const double kCLLocationAccuracyBestForNavigation = -2, kCLLocationAccuracyHundredMeters = 100, kCLLocationAccuracyThreeKilometers = 3000; const struct { double latitude, longitude; } kCLLocationCoordinate2DInvalid = {-180, -180};
const double GKTurnTimeoutDefault = 604800, GKExchangeTimeoutDefault = 86400, GKExchangeTimeoutNone = 0;
const float matrix_identity_float4x4[16] __attribute__((aligned(16))) = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
/// Kinds of files. The older functions for them are in CoreMore.m.
void *UTTypeCreatePreferredIdentifierForTag(void *, void *, void *); void *UTTypeCopyPreferredTagWithClass(void *, void *); unsigned char UTTypeConformsTo(void *, void *); extern NSString *const kUTTagClassFilenameExtension, *const kUTTagClassMIMEType;
@interface UTType : NSObject
@property(nonatomic, readonly) NSString *identifier;
@end
@implementation UTType
+ (instancetype)typeWithIdentifier:(NSString *)s { if (!s) return nil; UTType *t = [self new]; t->_identifier = [s copy]; return t; } + (instancetype)importedTypeWithIdentifier:(NSString *)s { return [self typeWithIdentifier:s]; } + (instancetype)exportedTypeWithIdentifier:(NSString *)s { return [self typeWithIdentifier:s]; }
+ (instancetype)_ip_type:(NSString *)s tag:(NSString *)k { return s ? [self typeWithIdentifier:(__bridge_transfer id)UTTypeCreatePreferredIdentifierForTag((__bridge void *)k, (__bridge void *)s, NULL)] : nil; } + (instancetype)typeWithFilenameExtension:(NSString *)s { return [self _ip_type:s tag:kUTTagClassFilenameExtension]; } + (instancetype)typeWithFilenameExtension:(NSString *)s conformingToType:(UTType *)t { return [self typeWithFilenameExtension:s]; } + (instancetype)typeWithMIMEType:(NSString *)s { return [self _ip_type:s tag:kUTTagClassMIMEType]; } + (instancetype)typeWithMIMEType:(NSString *)s conformingToType:(UTType *)t { return [self typeWithMIMEType:s]; }
- (NSString *)preferredFilenameExtension { return (__bridge_transfer id)UTTypeCopyPreferredTagWithClass((__bridge void *)_identifier, (__bridge void *)kUTTagClassFilenameExtension); } - (NSString *)preferredMIMEType { return (__bridge_transfer id)UTTypeCopyPreferredTagWithClass((__bridge void *)_identifier, (__bridge void *)kUTTagClassMIMEType); } - (NSString *)localizedDescription { return _identifier; } - (NSString *)description { return _identifier; }
- (BOOL)conformsToType:(UTType *)t { return UTTypeConformsTo((__bridge void *)_identifier, (__bridge void *)t.identifier); } - (BOOL)isDynamic { return [_identifier hasPrefix:@"dyn."]; } - (BOOL)isDeclared { return ![self isDynamic]; } - (BOOL)isPublicType { return [_identifier hasPrefix:@"public."]; } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[UTType class]] && [[o identifier] isEqual:_identifier]; } - (NSUInteger)hash { return _identifier.hash; } - (id)copyWithZone:(void *)z { return self; }
@end
#define TYPES(X) X(Item, "public.item") X(Content, "public.content") X(Data, "public.data") X(Folder, "public.folder") X(Directory, "public.directory") X(Image, "public.image") X(PNG, "public.png") X(JPEG, "public.jpeg") X(GIF, "com.compuserve.gif") X(HEIC, "public.heic") X(TIFF, "public.tiff") X(BMP, "com.microsoft.bmp") X(SVG, "public.svg-image") X(WebP, "org.webmproject.webp") X(Audio, "public.audio") X(MP3, "public.mp3") X(WAV, "com.microsoft.waveform-audio") X(MPEG4Audio, "public.mpeg-4-audio") X(Movie, "public.movie") X(Video, "public.video") X(MPEG4Movie, "public.mpeg-4") X(QuickTimeMovie, "com.apple.quicktime-movie") X(Text, "public.text") X(PlainText, "public.plain-text") X(UTF8PlainText, "public.utf8-plain-text") X(RTF, "public.rtf") X(HTML, "public.html") X(XML, "public.xml") X(JSON, "public.json") X(PropertyList, "com.apple.property-list") X(CommaSeparatedText, "public.comma-separated-values-text") X(PDF, "com.adobe.pdf") X(ZIP, "public.zip-archive") X(Archive, "public.archive") X(URL, "public.url") X(FileURL, "public.file-url")
#define DEFINE(name, value) UTType *UTType##name;
#define FILL(name, value) UTType##name = [UTType typeWithIdentifier:@value];
TYPES(DEFINE) __attribute__((constructor)) static void setUpTypes(void) { TYPES(FILL) }

// === C library and runtime ===
void *__opendir2(const char *p, int flags) { return opendir(p); } void _Exit(int s) { extern void _exit(int); _exit(s); } const int sys_nerr = 107; int syscall(int n, ...) { _ipain_missing_function("syscall"); *__error() = 78; return -1; }
// Debuggers and crash reporters look at these.
void *malloc_logger; unsigned long objc_debug_taggedpointer_obfuscator; const unsigned char objc_debug_tag60_permutations[8] = {0, 1, 2, 3, 4, 5, 6, 7};
/// What a method that doesn't exist leads to. Apps compare against it.
id _objc_msgForward(id self, SEL s) { _ipain_missing_function(sel_getName(s)); return nil; }
