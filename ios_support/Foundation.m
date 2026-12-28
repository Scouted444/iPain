/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Foundation classes that touchHLE doesn't have.
#import "internal.h"

struct Json { const unsigned char *p, *end; BOOL mutable, failed; };
static id json_value(struct Json *j, int depth);
static void json_space(struct Json *j) { while (j->p < j->end && (*j->p == ' ' || *j->p == '\n' || *j->p == '\r' || *j->p == '\t')) j->p++; }
static int json_hex(struct Json *j) { int v = 0; for (int i = 0; i < 4; i++, j->p++) { int c = j->p < j->end ? *j->p : 0; v = v * 16 + (c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : (j->failed = YES, 0)); } return v; }
static NSString *json_string(struct Json *j) {
    const unsigned char *start = ++j->p; size_t size = 0; while (start + size < j->end && start[size] != '"') size += start[size] == '\\' ? 2 : 1; if (start + size >= j->end) { j->failed = YES; return nil; }
    char *out = malloc(size + 1), *o = out;
    while (*j->p != '"') {
        if (*j->p < 32) { j->failed = YES; break; } if (*j->p != '\\') { *o++ = *j->p++; continue; }
        int c = j->p[1]; j->p += 2;
        switch (c) {
        case 'n': *o++ = '\n'; break; case 't': *o++ = '\t'; break; case 'r': *o++ = '\r'; break; case 'b': *o++ = '\b'; break; case 'f': *o++ = '\f'; break; case '"': case '\\': case '/': *o++ = c; break;
        case 'u': { unsigned v = json_hex(j); if (v >= 0xd800 && v < 0xdc00 && j->p + 6 <= j->end && j->p[0] == '\\' && j->p[1] == 'u') { j->p += 2; v = 0x10000 + ((v - 0xd800) << 10) + (json_hex(j) - 0xdc00); }
            if (v < 0x80) *o++ = v; else if (v < 0x800) { *o++ = 0xc0 | v >> 6; *o++ = 0x80 | (v & 63); } else if (v < 0x10000) { *o++ = 0xe0 | v >> 12; *o++ = 0x80 | (v >> 6 & 63); *o++ = 0x80 | (v & 63); } else { *o++ = 0xf0 | v >> 18; *o++ = 0x80 | (v >> 12 & 63); *o++ = 0x80 | (v >> 6 & 63); *o++ = 0x80 | (v & 63); } break; }
        default: j->failed = YES;
        }
        if (j->failed) break;
    }
    j->p++; NSString *s = [[NSString alloc] initWithBytes:out length:o - out encoding:4]; free(out); if (!s) j->failed = YES; return s;
}
static id json_value(struct Json *j, int depth) {
    json_space(j); if (j->p >= j->end || depth > 200) { j->failed = YES; return nil; }
    unsigned char c = *j->p;
    if (c == '"') return json_string(j);
    if (c == '{') {
        NSMutableDictionary *d = [NSMutableDictionary dictionary]; j->p++; json_space(j); if (j->p < j->end && *j->p == '}') { j->p++; return d; }
        while (!j->failed) { json_space(j); if (j->p >= j->end || *j->p != '"') break; NSString *k = json_string(j); json_space(j); if (j->failed || j->p >= j->end || *j->p != ':') break; j->p++; id v = json_value(j, depth + 1); if (!v) break; d[k] = v; json_space(j); if (j->p >= j->end) break; if (*j->p == ',') { j->p++; continue; } if (*j->p == '}') { j->p++; return d; } break; }
        j->failed = YES; return nil;
    }
    if (c == '[') {
        NSMutableArray *a = [NSMutableArray array]; j->p++; json_space(j); if (j->p < j->end && *j->p == ']') { j->p++; return a; }
        while (!j->failed) { id v = json_value(j, depth + 1); if (!v) break; [a addObject:v]; json_space(j); if (j->p >= j->end) break; if (*j->p == ',') { j->p++; continue; } if (*j->p == ']') { j->p++; return a; } break; }
        j->failed = YES; return nil;
    }
#define WORD(s, v) if ((size_t)(j->end - j->p) >= sizeof s - 1 && !memcmp(j->p, s, sizeof s - 1)) { j->p += sizeof s - 1; return v; }
    WORD("true", @YES) WORD("false", @NO) WORD("null", [NSNull null])
    if (c == '-' || (c >= '0' && c <= '9')) {
        char buf[64]; int n = 0; BOOL real = NO; while (j->p < j->end && n < 63 && ((*j->p >= '0' && *j->p <= '9') || *j->p == '-' || *j->p == '+' || *j->p == '.' || *j->p == 'e' || *j->p == 'E')) { if (*j->p == '.' || *j->p == 'e' || *j->p == 'E') real = YES; buf[n++] = *j->p++; } buf[n] = 0;
        if (real || n > 18) return [NSNumber numberWithDouble:strtod(buf, NULL)]; long long v = 0; for (int i = buf[0] == '-'; i < n; i++) v = v * 10 + buf[i] - '0'; return [NSNumber numberWithLongLong:buf[0] == '-' ? -v : v];
    }
    j->failed = YES; return nil;
}
static BOOL json_write(NSMutableString *out, id o, NSUInteger options, int depth) {
    NSString *newline = @"", *inner = @""; if (options & 1) { NSMutableString *s = [NSMutableString string]; [s appendString:@"\n"]; for (int i = 0; i < depth; i++) [s appendString:@"  "]; newline = s; inner = [s stringByAppendingString:@"  "]; }
    if ([o isKindOfClass:[NSString class]]) {
        [out appendString:@"\""]; NSUInteger n = [o length], start = 0;
        for (NSUInteger i = 0; i < n; i++) { unsigned short c = [o characterAtIndex:i]; NSString *e = nil; if (c == '"') e = @"\\\""; else if (c == '\\') e = @"\\\\"; else if (c == '\n') e = @"\\n"; else if (c == '\t') e = @"\\t"; else if (c == '\r') e = @"\\r"; else if (c == '/' && !(options & 8)) e = @"\\/"; else if (c < 32) e = [NSString stringWithFormat:@"\\u%04x", c]; if (!e) continue; [out appendString:[o substringWithRange:NSMakeRange(start, i - start)]]; [out appendString:e]; start = i + 1; }
        [out appendString:[o substringWithRange:NSMakeRange(start, n - start)]]; [out appendString:@"\""]; return YES;
    }
    if ([o isKindOfClass:[NSNumber class]]) { const char *t = [o objCType]; if (*t == 'B' || *t == 'c') [out appendString:[o boolValue] ? @"true" : @"false"]; else if (*t == 'd' || *t == 'f') { double d = [o doubleValue]; char buf[40]; for (int p = 6; p <= 17; p++) { snprintf(buf, sizeof buf, "%.*g", p, d); if (strtod(buf, NULL) == d) break; } [out appendString:[NSString stringWithUTF8String:buf]]; } else [out appendString:[NSString stringWithFormat:@"%lld", [o longLongValue]]]; return YES; }
    if ([o isKindOfClass:[NSNull class]]) { [out appendString:@"null"]; return YES; }
    if ([o isKindOfClass:[NSArray class]]) { [out appendString:@"["]; BOOL first = YES; for (id v in o) { if (!first) [out appendString:@","]; first = NO; [out appendString:inner]; if (!json_write(out, v, options, depth + 1)) return NO; } if (!first) [out appendString:newline]; [out appendString:@"]"]; return YES; }
    if ([o isKindOfClass:[NSDictionary class]]) { NSArray *keys = [o allKeys]; if (options & 2) keys = [keys sortedArrayUsingComparator:^NSInteger(id a, id b) { return [a compare:b]; }]; [out appendString:@"{"]; BOOL first = YES; for (id k in keys) { if (![k isKindOfClass:[NSString class]]) return NO; if (!first) [out appendString:@","]; first = NO; [out appendString:inner]; json_write(out, k, options, depth); [out appendString:options & 1 ? @" : " : @":"]; if (!json_write(out, [o objectForKey:k], options, depth + 1)) return NO; } if (!first) [out appendString:newline]; [out appendString:@"}"]; return YES; }
    return NO;
}
@implementation NSJSONSerialization
+ (id)JSONObjectWithData:(NSData *)d options:(NSUInteger)o error:(NSError **)e { struct Json j = {d.bytes, (const unsigned char *)d.bytes + d.length, NO, NO}; if (d.length >= 3 && !memcmp(j.p, "\xef\xbb\xbf", 3)) j.p += 3; id v = json_value(&j, 0); json_space(&j); if (j.failed || j.p != j.end) { if (e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:3840 userInfo:nil]; return nil; } return v; }
+ (NSData *)dataWithJSONObject:(id)o options:(NSUInteger)n error:(NSError **)e { NSMutableString *s = [NSMutableString string]; if (!json_write(s, o, n, 0)) { if (e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:3851 userInfo:nil]; return nil; } return [s dataUsingEncoding:4]; }
+ (BOOL)isValidJSONObject:(id)o { return ([o isKindOfClass:[NSArray class]] || [o isKindOfClass:[NSDictionary class]]) && json_write([NSMutableString string], o, 0, 0); }
@end

unsigned arc4random(void);
@implementation NSUUID { NSString *_string; }
+ (NSUUID *)UUID { NSUUID *u = [self new]; unsigned a = arc4random(), b = arc4random(), c = arc4random(), d = arc4random(); u->_string = [NSString stringWithFormat:@"%08X-%04X-4%03X-%04X-%04X%08X", a, b >> 16, b & 0xfff, (c >> 16 & 0x3fff) | 0x8000, c & 0xffff, d]; return u; }
- (instancetype)initWithUUIDString:(NSString *)s { if (s.length != 36) return nil; if ((self = [super init])) _string = [s uppercaseString]; return self; }
- (NSString *)UUIDString { return _string; } - (NSString *)description { return _string; } - (id)copyWithZone:(void *)z { return self; } - (NSUInteger)hash { return _string.hash; } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[NSUUID class]] && [[o UUIDString] isEqualToString:_string]; }
@end
@implementation NSCache { NSMutableDictionary *_d; }
- (instancetype)init { if ((self = [super init])) _d = [NSMutableDictionary dictionary]; return self; }
- (id)objectForKey:(id)k { @synchronized(self) { return _d[k]; } } - (void)setObject:(id)o forKey:(id)k { @synchronized(self) { _d[k] = o; } } - (void)setObject:(id)o forKey:(id)k cost:(NSUInteger)c { [self setObject:o forKey:k]; } - (void)removeObjectForKey:(id)k { @synchronized(self) { [_d removeObjectForKey:k]; } } - (void)removeAllObjects { @synchronized(self) { [_d removeAllObjects]; } } - (void)setCountLimit:(NSUInteger)n {} - (void)setTotalCostLimit:(NSUInteger)n {} - (void)setName:(id)n {}
@end

@interface _IPBlockTimer : NSObject { @public void (^block)(NSTimer *); }
@end
@implementation _IPBlockTimer
- (void)fire:(NSTimer *)t { block(t); }
@end
@implementation NSTimer (Blocks)
+ (NSTimer *)scheduledTimerWithTimeInterval:(NSTimeInterval)t repeats:(BOOL)r block:(void (^)(NSTimer *))b { _IPBlockTimer *x = [_IPBlockTimer new]; x->block = b; return [self scheduledTimerWithTimeInterval:t target:x selector:@selector(fire:) userInfo:nil repeats:r]; }
@end
@implementation NSIndexPath { NSUInteger _count, _indexes[4]; }
+ (instancetype)indexPathWithIndexes:(const NSUInteger *)i length:(NSUInteger)n { NSIndexPath *p = [self new]; p->_count = MIN(n, 4); for (NSUInteger k = 0; k < p->_count; k++) p->_indexes[k] = i[k]; return p; }
+ (instancetype)indexPathWithIndex:(NSUInteger)i { return [self indexPathWithIndexes:&i length:1]; }
+ (NSIndexPath *)indexPathForRow:(NSInteger)r inSection:(NSInteger)s { NSUInteger i[2] = {s, r}; return [self indexPathWithIndexes:i length:2]; }
+ (NSIndexPath *)indexPathForItem:(NSInteger)i inSection:(NSInteger)s { return [self indexPathForRow:i inSection:s]; }
- (NSUInteger)length { return _count; } - (NSUInteger)indexAtPosition:(NSUInteger)i { return i < _count ? _indexes[i] : NSNotFound; }
- (NSInteger)section { return _indexes[0]; } - (NSInteger)row { return _indexes[1]; } - (NSInteger)item { return _indexes[1]; }
- (BOOL)isEqual:(id)o { if (self == o) return YES; if (![o isKindOfClass:[NSIndexPath class]]) return NO; NSIndexPath *p = o; if (p->_count != _count) return NO; for (NSUInteger i = 0; i < _count; i++) if (p->_indexes[i] != _indexes[i]) return NO; return YES; }
- (NSUInteger)hash { NSUInteger h = _count; for (NSUInteger i = 0; i < _count; i++) h = h * 1000003 + _indexes[i]; return h; }
- (id)copyWithZone:(void *)z { return self; }
- (NSInteger)compare:(NSIndexPath *)o { for (NSUInteger i = 0; i < _count && i < o->_count; i++) { NSInteger a = _indexes[i], b = o->_indexes[i]; if (a != b) return a < b ? -1 : 1; } return _count == o->_count ? 0 : _count < o->_count ? -1 : 1; }
- (NSString *)description { NSMutableString *s = [NSMutableString string]; for (NSUInteger i = 0; i < _count; i++) [s appendFormat:i ? @" - %ld" : @"%ld", (long)_indexes[i]]; return [NSString stringWithFormat:@"<NSIndexPath: %p> {length = %lu, path = %@}", self, (unsigned long)_count, s]; }
@end
NSString *const NSLocalizedDescriptionKey = @"NSLocalizedDescription", *const NSUnderlyingErrorKey = @"NSUnderlyingError", *const NSLocalizedFailureReasonErrorKey = @"NSLocalizedFailureReason", *const NSLocalizedRecoverySuggestionErrorKey = @"NSLocalizedRecoverySuggestion";
@implementation NSError
+ (instancetype)errorWithDomain:(NSString *)d code:(NSInteger)c userInfo:(NSDictionary *)u { return [[self alloc] initWithDomain:d code:c userInfo:u]; }
- (instancetype)initWithDomain:(NSString *)d code:(NSInteger)c userInfo:(NSDictionary *)u { if ((self = [super init])) { _domain = [d copy]; _code = c; _userInfo = [u copy] ?: @{}; } return self; }
- (NSString *)localizedDescription { return _userInfo[NSLocalizedDescriptionKey] ?: [NSString stringWithFormat:@"The operation couldn\u2019t be completed. (%@ error %ld.)", _domain, (long)_code]; }
- (NSString *)localizedFailureReason { return _userInfo[NSLocalizedFailureReasonErrorKey]; } - (NSString *)localizedRecoverySuggestion { return _userInfo[NSLocalizedRecoverySuggestionErrorKey]; }
- (NSString *)description { return [NSString stringWithFormat:@"Error Domain=%@ Code=%ld \"%@\"", _domain, (long)_code, self.localizedDescription]; } - (id)copyWithZone:(void *)z { return self; }
@end
@implementation NSNull (Description)
- (NSString *)description { return @"<null>"; }
@end
void *dlopen(const char *, int); struct IPDlInfo { const char *file; void *base; const char *name; void *address; }; int dladdr(const void *, struct IPDlInfo *); int _ipain_image_loaded(const char *);
@implementation NSBundle (Loading)
- (BOOL)isLoaded { return self == [NSBundle mainBundle] || [[self bundlePath] hasPrefix:@"/System/"] || _ipain_image_loaded([self executablePath].UTF8String); }
- (BOOL)loadAndReturnError:(NSError **)e { if ([self isLoaded]) return YES; NSString *p = [self executablePath]; if (p && dlopen(p.UTF8String, 2)) { [[NSNotificationCenter defaultCenter] postNotificationName:@"NSBundleDidLoadNotification" object:self]; return YES; } if (e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:4 userInfo:nil]; return NO; }
- (BOOL)load { return [self loadAndReturnError:NULL]; } - (BOOL)preflightAndReturnError:(NSError **)e { return YES; } - (BOOL)unload { return NO; }
- (Class)principalClass { if (![self load]) return Nil; NSString *n = [self objectForInfoDictionaryKey:@"NSPrincipalClass"]; return n ? NSClassFromString(n) : Nil; }
- (Class)classNamed:(NSString *)n { return [self load] ? NSClassFromString(n) : Nil; }
- (NSString *)privateFrameworksPath { return [[self bundlePath] stringByAppendingPathComponent:@"Frameworks"]; } - (NSURL *)privateFrameworksURL { return [NSURL fileURLWithPath:[self privateFrameworksPath]]; } - (NSString *)sharedFrameworksPath { return [[self bundlePath] stringByAppendingPathComponent:@"SharedFrameworks"]; } - (NSString *)builtInPlugInsPath { return [[self bundlePath] stringByAppendingPathComponent:@"PlugIns"]; }
- (NSString *)developmentLocalization { return [self objectForInfoDictionaryKey:@"CFBundleDevelopmentRegion"] ?: @"en"; } - (NSDictionary *)localizedInfoDictionary { return nil; } - (NSURL *)appStoreReceiptURL { return [NSURL fileURLWithPath:[[self bundlePath] stringByAppendingPathComponent:@"StoreKit/receipt"]]; }
+ (NSBundle *)bundleForClass:(Class)c {
    struct IPDlInfo i; if (!c || !dladdr((__bridge void *)c, &i) || !i.file) return [NSBundle mainBundle]; NSString *d = [[NSString stringWithUTF8String:i.file] stringByDeletingLastPathComponent];
    return [d hasSuffix:@".framework"] || [d hasSuffix:@".bundle"] ? [NSBundle bundleWithPath:d] : [NSBundle mainBundle];
}
+ (NSArray *)allFrameworks { NSMutableArray *a = [NSMutableArray array]; NSString *d = [[NSBundle mainBundle] privateFrameworksPath]; for (NSString *n in [[NSFileManager defaultManager] contentsOfDirectoryAtPath:d error:NULL]) if ([n hasSuffix:@".framework"]) { NSBundle *b = [NSBundle bundleWithPath:[d stringByAppendingPathComponent:n]]; if ([b isLoaded]) [a addObject:b]; } return a; }
+ (NSArray *)allBundles { return @[[NSBundle mainBundle]]; }
+ (NSBundle *)bundleWithIdentifier:(NSString *)i { if ([[[NSBundle mainBundle] bundleIdentifier] isEqualToString:i]) return [NSBundle mainBundle]; for (NSBundle *b in [self allFrameworks]) if ([[b bundleIdentifier] isEqualToString:i]) return b; return nil; }
@end
@implementation NSArray (Ranges)
- (NSArray *)subarrayWithRange:(NSRange)r { NSMutableArray *a = [NSMutableArray array]; for (NSUInteger i = r.location; i < r.location + r.length; i++) [a addObject:[self objectAtIndex:i]]; return a; }
@end

// The compiler replaces calls to sin() and cos() with the same argument by
// these. The pointers prevent it from doing the same thing here.
static double (*volatile sinPointer)(double) = sin, (*volatile cosPointer)(double) = cos;
static float (*volatile sinfPointer)(float) = sinf, (*volatile cosfPointer)(float) = cosf;
struct IPSinCos { double sinval, cosval; }; struct IPSinCosF { float sinval, cosval; };
struct IPSinCos __sincos_stret(double x) { return (struct IPSinCos){sinPointer(x), cosPointer(x)}; }
struct IPSinCosF __sincosf_stret(float x) { return (struct IPSinCosF){sinfPointer(x), cosfPointer(x)}; }
struct IPSinCos __sincospi_stret(double x) { return __sincos_stret(x * 3.14159265358979323846); }
struct IPSinCosF __sincospif_stret(float x) { return __sincosf_stret(x * 3.14159265358979323846f); }
