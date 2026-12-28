/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// More of Foundation: strings, data and collections
#import "internal.h"
void *memmove(void *, const void *, unsigned long); char *strchr(const char *, int);
@interface NSCharacterSet : NSObject
- (BOOL)longCharacterIsMember:(uint32_t)c; + (id)characterSetWithCharactersInString:(NSString *)s;
@end
@interface NSString (IPText)
- (void)getCharacters:(unsigned short *)b range:(NSRange)r; - (instancetype)initWithCharacters:(const unsigned short *)c length:(NSUInteger)n; - (NSString *)capitalizedString; - (NSInteger)compare:(NSString *)s options:(NSUInteger)o; - (NSString *)substringToIndex:(NSUInteger)i; - (NSString *)stringByAppendingPathExtension:(NSString *)s;
@end
#define NOT_FOUND ((NSUInteger)0x7fffffffffffffffl)

@implementation NSString (IPText2)
- (instancetype)initWithFormat:(NSString *)f locale:(id)l arguments:(va_list)a { return [self initWithFormat:f arguments:a]; }
- (instancetype)initWithFormat:(NSString *)f locale:(id)l, ... { va_list a; va_start(a, l); id s = [self initWithFormat:f arguments:a]; va_end(a); return s; }
+ (instancetype)localizedStringWithFormat:(NSString *)f, ... { va_list a; va_start(a, f); id s = [[self alloc] initWithFormat:f arguments:a]; va_end(a); return s; }
- (NSString *)localizedUppercaseString { return [self uppercaseString]; } - (NSString *)localizedLowercaseString { return [self lowercaseString]; } - (NSString *)localizedCapitalizedString { return [self capitalizedString]; }
- (NSString *)uppercaseStringWithLocale:(id)l { return [self uppercaseString]; } - (NSString *)lowercaseStringWithLocale:(id)l { return [self lowercaseString]; } - (NSString *)capitalizedStringWithLocale:(id)l { return [self capitalizedString]; }
- (NSInteger)compare:(NSString *)s options:(NSUInteger)o range:(NSRange)r { return [(r.location || r.length != self.length ? [self substringWithRange:r] : self) compare:s options:o]; } - (NSInteger)compare:(NSString *)s options:(NSUInteger)o range:(NSRange)r locale:(id)l { return [self compare:s options:o range:r]; }
- (NSInteger)localizedStandardCompare:(NSString *)s { return [self compare:s options:1 | 64]; }
- (NSRange)rangeOfString:(NSString *)s options:(NSUInteger)o range:(NSRange)r {
	NSUInteger n = s.length, m = r.length; if (!n || n > m) return NSMakeRange(NOT_FOUND, 0);
	unsigned short *a = malloc(m * 2), *b = malloc(n * 2); [(o & 1 ? [self lowercaseString] : self) getCharacters:a range:r]; [(o & 1 ? [s lowercaseString] : s) getCharacters:b range:NSMakeRange(0, n)];
	NSUInteger found = NOT_FOUND, last = m - n;
	for (NSUInteger i = 0; i <= last; i++) { NSUInteger at = o & 4 ? last - i : i; if (!memcmp(a + at, b, n * 2)) { found = r.location + at; break; } if (o & 8) break; }
	free(a); free(b); return NSMakeRange(found, found == NOT_FOUND ? 0 : n);
}
- (NSRange)rangeOfString:(NSString *)s options:(NSUInteger)o range:(NSRange)r locale:(id)l { return [self rangeOfString:s options:o range:r]; }
- (NSRange)rangeOfCharacterFromSet:(NSCharacterSet *)s options:(NSUInteger)o range:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) { NSUInteger at = r.location + (o & 4 ? r.length - 1 - i : i); if ([s longCharacterIsMember:[self characterAtIndex:at]]) return NSMakeRange(at, 1); if (o & 8) break; } return NSMakeRange(NOT_FOUND, 0); }
- (NSRange)rangeOfCharacterFromSet:(NSCharacterSet *)s options:(NSUInteger)o { return [self rangeOfCharacterFromSet:s options:o range:NSMakeRange(0, self.length)]; }
- (BOOL)localizedCaseInsensitiveContainsString:(NSString *)s { return [self rangeOfString:s options:1 range:NSMakeRange(0, self.length)].length > 0; } - (BOOL)localizedStandardContainsString:(NSString *)s { return [self localizedCaseInsensitiveContainsString:s]; } - (NSRange)localizedStandardRangeOfString:(NSString *)s { return [self rangeOfString:s options:1 range:NSMakeRange(0, self.length)]; }
- (NSString *)stringByReplacingCharactersInRange:(NSRange)r withString:(NSString *)s { return [[[self substringToIndex:r.location] stringByAppendingString:s] stringByAppendingString:[self substringFromIndex:r.location + r.length]]; }
- (NSString *)stringByPaddingToLength:(NSUInteger)n withString:(NSString *)s startingAtIndex:(NSUInteger)i { NSUInteger m = self.length; if (n <= m || !s.length) return n <= m ? [self substringToIndex:n] : self; unsigned short *b = malloc(n * 2); [self getCharacters:b range:NSMakeRange(0, m)]; for (NSUInteger k = m; k < n; k++) b[k] = [s characterAtIndex:(i + k - m) % s.length]; NSString *r = [[NSString alloc] initWithCharacters:b length:n]; free(b); return r; }
- (void)enumerateLinesUsingBlock:(void (^)(NSString *, BOOL *))b { BOOL stop = NO; NSArray *lines = [[self stringByReplacingOccurrencesOfString:@"\r\n" withString:@"\n"] componentsSeparatedByString:@"\n"]; NSUInteger n = lines.count; if (n && ![lines[n - 1] length]) n--; for (NSUInteger i = 0; i < n && !stop; i++) b(lines[i], &stop); }
- (NSString *)stringByAddingPercentEncodingWithAllowedCharacters:(NSCharacterSet *)s {
	const uint8_t *p = (void *)[self UTF8String]; NSUInteger n = strlen((void *)p), k = 0; char *b = malloc(n * 3 + 1);
	for (NSUInteger i = 0; i < n; i++) if (p[i] < 128 && [s longCharacterIsMember:p[i]]) b[k++] = p[i]; else { b[k++] = '%'; b[k++] = "0123456789ABCDEF"[p[i] >> 4]; b[k++] = "0123456789ABCDEF"[p[i] & 15]; }
	NSString *r = [[NSString alloc] initWithBytes:b length:k encoding:4]; free(b); return r;
}
static int hex(char c) { return c >= '0' && c <= '9' ? c - '0' : (c | 32) >= 'a' && (c | 32) <= 'f' ? (c | 32) - 'a' + 10 : -1; }
- (NSString *)stringByRemovingPercentEncoding { const char *p = [self UTF8String]; NSUInteger n = strlen(p), k = 0; char *b = malloc(n + 1); for (NSUInteger i = 0; i < n; i++) if (p[i] == '%') { int x = hex(p[i + 1]), y = x < 0 ? -1 : hex(p[i + 2]); if (y < 0) { free(b); return nil; } b[k++] = x << 4 | y; i += 2; } else b[k++] = p[i]; NSString *r = [[NSString alloc] initWithBytes:b length:k encoding:4]; free(b); return r; }
- (NSRange)rangeOfComposedCharacterSequenceAtIndex:(NSUInteger)i { unsigned short c = [self characterAtIndex:i]; if (c >= 0xd800 && c < 0xdc00 && i + 1 < self.length) return NSMakeRange(i, 2); if (c >= 0xdc00 && c < 0xe000 && i) return NSMakeRange(i - 1, 2); return NSMakeRange(i, 1); }
- (NSRange)rangeOfComposedCharacterSequencesForRange:(NSRange)r { if (!r.length) return r; NSRange a = [self rangeOfComposedCharacterSequenceAtIndex:r.location], b = [self rangeOfComposedCharacterSequenceAtIndex:r.location + r.length - 1]; return NSMakeRange(a.location, b.location + b.length - a.location); }
- (NSString *)commonPrefixWithString:(NSString *)s options:(NSUInteger)o { NSUInteger i = 0, n = MIN(self.length, s.length); while (i < n && [self characterAtIndex:i] == [s characterAtIndex:i]) i++; return [self substringToIndex:i]; }
- (BOOL)canBeConvertedToEncoding:(NSUInteger)e { if (e != 1) return YES; for (NSUInteger i = 0; i < self.length; i++) if ([self characterAtIndex:i] > 127) return NO; return YES; } - (NSUInteger)maximumLengthOfBytesUsingEncoding:(NSUInteger)e { return self.length * 3; } - (NSUInteger)fastestEncoding { return 4; } - (NSUInteger)smallestEncoding { return 4; }
- (BOOL)getBytes:(void *)b maxLength:(NSUInteger)m usedLength:(NSUInteger *)u encoding:(NSUInteger)e options:(NSUInteger)o range:(NSRange)r remainingRange:(NSRange *)left {
	// As much as fits, without splitting characters
	NSUInteger used = 0, i = r.location, end = r.location + r.length;
	while (i < end) { NSRange c = [self rangeOfComposedCharacterSequenceAtIndex:i]; if (c.location + c.length > end) c.length = end - c.location; NSData *d = [[self substringWithRange:c] dataUsingEncoding:e]; if (used + d.length > m) break; if (b) memcpy(b + used, d.bytes, d.length); used += d.length; i = c.location + c.length; }
	if (u) *u = used; if (left) *left = NSMakeRange(i, end - i); return i > r.location;
}
- (const char *)_fastCStringContents:(BOOL)n { return NULL; } - (const unsigned short *)_fastCharacterContents { return NULL; }
- (instancetype)initWithBytesNoCopy:(void *)b length:(NSUInteger)n encoding:(NSUInteger)e freeWhenDone:(BOOL)f { id s = [self initWithBytes:b length:n encoding:e]; if (f) free(b); return s; } - (instancetype)initWithCharactersNoCopy:(unsigned short *)b length:(NSUInteger)n freeWhenDone:(BOOL)f { id s = [self initWithCharacters:b length:n]; if (f) free(b); return s; }
- (NSString *)stringByFoldingWithOptions:(NSUInteger)o locale:(id)l { return o & 1 ? [self lowercaseString] : self; } - (NSString *)precomposedStringWithCanonicalMapping { return self; } - (NSString *)decomposedStringWithCanonicalMapping { return self; } - (NSString *)precomposedStringWithCompatibilityMapping { return self; } - (NSString *)decomposedStringWithCompatibilityMapping { return self; }
- (NSString *)stringByResolvingSymlinksInPath { return self; } - (id)propertyList { return nil; } + (NSString *)localizedNameOfStringEncoding:(NSUInteger)e { return @""; }
- (void)enumerateSubstringsInRange:(NSRange)r options:(NSUInteger)o usingBlock:(void (^)(NSString *, NSRange, NSRange, BOOL *))b { BOOL stop = NO; for (NSUInteger i = r.location; i < r.location + r.length && !stop;) { NSRange c = [self rangeOfComposedCharacterSequenceAtIndex:i]; b([self substringWithRange:c], c, c, &stop); i = c.location + c.length; } }
@end

// === Data ===
@interface NSMutableData : NSData
+ (instancetype)dataWithLength:(NSUInteger)n; - (void *)mutableBytes; - (void)appendBytes:(const void *)b length:(NSUInteger)n; - (void)setLength:(NSUInteger)n;
@end
@interface NSData (IPText)
- (instancetype)initWithBytes:(const void *)b length:(NSUInteger)n; - (instancetype)initWithContentsOfFile:(NSString *)f; - (BOOL)writeToFile:(NSString *)p atomically:(BOOL)a;
@end
static NSError *fileError(NSInteger code, NSString *path) { NSMutableDictionary *d = [NSMutableDictionary dictionary]; if (path) d[@"NSFilePath"] = path; return [NSError errorWithDomain:@"NSCocoaErrorDomain" code:code userInfo:d]; }
@implementation NSData (IPText2)
static const char digits[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
- (NSData *)base64EncodedDataWithOptions:(NSUInteger)o {
	const uint8_t *p = self.bytes; NSUInteger n = self.length, k = 0; NSMutableData *d = [NSMutableData dataWithLength:(n + 2) / 3 * 4]; char *b = d.mutableBytes;
	for (NSUInteger i = 0; i < n; i += 3) { uint32_t v = p[i] << 16 | (i + 1 < n ? p[i + 1] << 8 : 0) | (i + 2 < n ? p[i + 2] : 0); for (int j = 0; j < 4; j++) b[k++] = i + j > n ? '=' : digits[v >> (18 - 6 * j) & 63]; } return d;
}
- (NSString *)base64EncodedStringWithOptions:(NSUInteger)o { return self.length ? [[NSString alloc] initWithData:[self base64EncodedDataWithOptions:o] encoding:4] : @""; }
- (instancetype)initWithBase64EncodedData:(NSData *)d options:(NSUInteger)o {
	const uint8_t *p = d.bytes; NSUInteger n = d.length, k = 0; uint8_t *b = malloc(n + 1); uint32_t v = 0; int bits = 0, count = 0; BOOL bad = NO;
	for (NSUInteger i = 0; i < n; i++) { const char *at = p[i] ? strchr(digits, p[i]) : NULL; if (!at) { if (p[i] == '=') count++; else if (!(o & 1)) bad = YES; continue; } count++; v = v << 6 | (uint32_t)(at - digits); if ((bits += 6) >= 8) b[k++] = v >> (bits -= 8); }
	if (bad || count % 4) { free(b); return nil; } id r = [self initWithBytes:b length:k]; free(b); return r;
}
- (instancetype)initWithBase64EncodedString:(NSString *)s options:(NSUInteger)o { return s ? [self initWithBase64EncodedData:[s dataUsingEncoding:4] options:o] : nil; }
- (NSData *)subdataWithRange:(NSRange)r { return [NSData dataWithBytes:self.bytes + r.location length:r.length]; }
- (NSRange)rangeOfData:(NSData *)d options:(NSUInteger)o range:(NSRange)r { NSUInteger n = d.length; if (n && n <= r.length) for (NSUInteger i = 0; i <= r.length - n; i++) { NSUInteger at = r.location + (o & 1 ? r.length - n - i : i); if (!memcmp(self.bytes + at, d.bytes, n)) return NSMakeRange(at, n); if (o & 2) break; } return NSMakeRange(NOT_FOUND, 0); }
- (void)enumerateByteRangesUsingBlock:(void (^)(const void *, NSRange, BOOL *))b { BOOL stop = NO; if (self.length) b(self.bytes, NSMakeRange(0, self.length), &stop); }
- (BOOL)writeToFile:(NSString *)p options:(NSUInteger)o error:(NSError **)e { BOOL ok = [self writeToFile:p atomically:YES]; if (e) *e = ok ? nil : fileError(512, p); return ok; } - (BOOL)writeToURL:(NSURL *)u options:(NSUInteger)o error:(NSError **)e { return [self writeToFile:u.path options:o error:e]; } - (BOOL)writeToURL:(NSURL *)u atomically:(BOOL)a { return [self writeToFile:u.path atomically:a]; }
- (instancetype)initWithContentsOfFile:(NSString *)p options:(NSUInteger)o error:(NSError **)e { if (!p || ![[NSFileManager defaultManager] fileExistsAtPath:p]) { if (e) *e = fileError(260, p); return nil; } id d = [self initWithContentsOfFile:p]; if (e) *e = d ? nil : fileError(256, p); return d; } - (instancetype)initWithContentsOfURL:(NSURL *)u options:(NSUInteger)o error:(NSError **)e { if (!u.isFileURL) { if (e) *e = [NSError errorWithDomain:@"NSURLErrorDomain" code:-1009 userInfo:nil]; return nil; } return [self initWithContentsOfFile:u.path options:o error:e]; }
+ (instancetype)dataWithContentsOfFile:(NSString *)p options:(NSUInteger)o error:(NSError **)e { return [[self alloc] initWithContentsOfFile:p options:o error:e]; } + (instancetype)dataWithContentsOfURL:(NSURL *)u options:(NSUInteger)o error:(NSError **)e { return [[self alloc] initWithContentsOfURL:u options:o error:e]; }
@end
@implementation NSMutableData (IPText2)
- (void)replaceBytesInRange:(NSRange)r withBytes:(const void *)b length:(NSUInteger)n { NSUInteger old = self.length, tail = old - r.location - r.length; if (n > r.length) [self setLength:old - r.length + n]; uint8_t *p = self.mutableBytes; memmove(p + r.location + n, p + r.location + r.length, tail); if (b) memcpy(p + r.location, b, n); else memset(p + r.location, 0, n); if (n < r.length) [self setLength:old - r.length + n]; }
- (void)replaceBytesInRange:(NSRange)r withBytes:(const void *)b { [self replaceBytesInRange:r withBytes:b length:r.length]; } - (void)resetBytesInRange:(NSRange)r { [self replaceBytesInRange:r withBytes:NULL length:r.length]; } - (void)setData:(NSData *)d { [self setLength:0]; [self appendBytes:d.bytes length:d.length]; }
@end

// === Collections ===
@implementation NSDictionary (IPText)
- (instancetype)initWithObjects:(const __unsafe_unretained id *)o forKeys:(const __unsafe_unretained id *)k count:(NSUInteger)n { return [self performSelector:@selector(initWithDictionary:) withObject:[NSDictionary dictionaryWithObjects:o forKeys:k count:n]]; }
- (void)getObjects:(__unsafe_unretained id *)o andKeys:(__unsafe_unretained id *)k count:(NSUInteger)n { NSUInteger i = 0; for (id key in self) { if (i == n) return; if (k) k[i] = key; if (o) o[i] = [self objectForKey:key]; i++; } }
- (void)getObjects:(__unsafe_unretained id *)o andKeys:(__unsafe_unretained id *)k { [self getObjects:o andKeys:k count:self.count]; }
- (void)enumerateKeysAndObjectsWithOptions:(NSUInteger)o usingBlock:(void (^)(id, id, BOOL *))b { BOOL stop = NO; for (id k in [self allKeys]) { b(k, [self objectForKey:k], &stop); if (stop) return; } }
@end
@implementation NSArray (IPText)
- (void)getObjects:(__unsafe_unretained id *)o range:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) o[i] = [self objectAtIndex:r.location + i]; } - (void)getObjects:(__unsafe_unretained id *)o { [self getObjects:o range:NSMakeRange(0, self.count)]; }
@end
@implementation NSSet (IPText)
- (id)member:(id)o { for (id x in self) if (x == o || [x isEqual:o]) return x; return nil; } - (void)getObjects:(__unsafe_unretained id *)o count:(NSUInteger)n { NSUInteger i = 0; for (id x in self) { if (i == n) return; o[i++] = x; } } - (void)getObjects:(__unsafe_unretained id *)o { [self getObjects:o count:self.count]; }
@end
@interface NSIndexSet : NSObject { @public NSRange *_ranges; NSUInteger _count; }
@end
@interface NSMutableIndexSet : NSIndexSet
@end
/// Sorted ranges that don't touch each other
@implementation NSIndexSet
- (void)dealloc { free(_ranges); }
static void edit(NSIndexSet *s, NSRange r, BOOL add) {
	if (!r.length) return; NSRange *out = malloc((s->_count + 2) * sizeof *out); NSUInteger n = 0, a = r.location, b = a + r.length; BOOL placed = !add;
	for (NSUInteger i = 0; i < s->_count; i++) {
		NSUInteger c = s->_ranges[i].location, d = c + s->_ranges[i].length;
		if (add) { if (d < a) out[n++] = s->_ranges[i]; else if (c > b) { if (!placed) { out[n++] = NSMakeRange(a, b - a); placed = YES; } out[n++] = s->_ranges[i]; } else { a = MIN(a, c); b = MAX(b, d); } }
		else { if (c < a) out[n++] = NSMakeRange(c, MIN(d, a) - c); if (d > b) { NSUInteger from = MAX(c, b); out[n++] = NSMakeRange(from, d - from); } }
	}
	if (!placed) out[n++] = NSMakeRange(a, b - a); free(s->_ranges); s->_ranges = out; s->_count = n;
}
+ (instancetype)indexSet { return [self new]; } + (instancetype)indexSetWithIndex:(NSUInteger)i { return [[self alloc] initWithIndex:i]; } + (instancetype)indexSetWithIndexesInRange:(NSRange)r { return [[self alloc] initWithIndexesInRange:r]; }
- (instancetype)initWithIndex:(NSUInteger)i { return [self initWithIndexesInRange:NSMakeRange(i, 1)]; } - (instancetype)initWithIndexesInRange:(NSRange)r { if ((self = [self init])) edit(self, r, YES); return self; } - (instancetype)initWithIndexSet:(NSIndexSet *)s { if ((self = [self init])) for (NSUInteger i = 0; i < s->_count; i++) edit(self, s->_ranges[i], YES); return self; }
- (id)copyWithZone:(void *)z { return [[NSIndexSet alloc] initWithIndexSet:self]; } - (id)mutableCopyWithZone:(void *)z { return [[NSMutableIndexSet alloc] initWithIndexSet:self]; }
- (NSUInteger)count { NSUInteger n = 0; for (NSUInteger i = 0; i < _count; i++) n += _ranges[i].length; return n; } - (NSUInteger)firstIndex { return _count ? _ranges[0].location : NOT_FOUND; } - (NSUInteger)lastIndex { return _count ? _ranges[_count - 1].location + _ranges[_count - 1].length - 1 : NOT_FOUND; } - (NSUInteger)rangeCount { return _count; } - (NSRange)rangeAtIndex:(NSUInteger)i { return _ranges[i]; }
- (NSUInteger)countOfIndexesInRange:(NSRange)r { NSUInteger n = 0; for (NSUInteger i = 0; i < _count; i++) { NSUInteger a = MAX(r.location, _ranges[i].location), b = MIN(r.location + r.length, _ranges[i].location + _ranges[i].length); if (b > a) n += b - a; } return n; }
- (BOOL)containsIndexesInRange:(NSRange)r { return r.length && [self countOfIndexesInRange:r] == r.length; } - (BOOL)containsIndex:(NSUInteger)i { return [self countOfIndexesInRange:NSMakeRange(i, 1)]; } - (BOOL)intersectsIndexesInRange:(NSRange)r { return [self countOfIndexesInRange:r] > 0; } - (BOOL)containsIndexes:(NSIndexSet *)s { for (NSUInteger i = 0; i < s->_count; i++) if (![self containsIndexesInRange:s->_ranges[i]]) return NO; return YES; }
- (NSUInteger)indexGreaterThanOrEqualToIndex:(NSUInteger)i { for (NSUInteger k = 0; k < _count; k++) { if (_ranges[k].location >= i) return _ranges[k].location; if (i < _ranges[k].location + _ranges[k].length) return i; } return NOT_FOUND; } - (NSUInteger)indexGreaterThanIndex:(NSUInteger)i { return [self indexGreaterThanOrEqualToIndex:i + 1]; }
- (NSUInteger)indexLessThanOrEqualToIndex:(NSUInteger)i { for (NSUInteger k = _count; k--;) { NSUInteger last = _ranges[k].location + _ranges[k].length - 1; if (last <= i) return last; if (i >= _ranges[k].location) return i; } return NOT_FOUND; } - (NSUInteger)indexLessThanIndex:(NSUInteger)i { return i ? [self indexLessThanOrEqualToIndex:i - 1] : NOT_FOUND; }
- (NSUInteger)getIndexes:(NSUInteger *)b maxCount:(NSUInteger)n inIndexRange:(NSRange *)r { NSUInteger k = 0, i = [self indexGreaterThanOrEqualToIndex:r ? r->location : 0], end = r ? r->location + r->length : NOT_FOUND; while (k < n && i != NOT_FOUND && i < end) { b[k++] = i; i = [self indexGreaterThanIndex:i]; } if (r) *r = i == NOT_FOUND || i >= end ? NSMakeRange(end, 0) : NSMakeRange(i, end - i); return k; }
- (void)enumerateIndexesUsingBlock:(void (^)(NSUInteger, BOOL *))b { BOOL stop = NO; for (NSUInteger i = self.firstIndex; i != NOT_FOUND && !stop; i = [self indexGreaterThanIndex:i]) b(i, &stop); } - (void)enumerateRangesUsingBlock:(void (^)(NSRange, BOOL *))b { BOOL stop = NO; for (NSUInteger i = 0; i < _count && !stop; i++) b(_ranges[i], &stop); }
- (BOOL)isEqualToIndexSet:(NSIndexSet *)s { return _count == s->_count && (!_count || !memcmp(_ranges, s->_ranges, _count * sizeof *_ranges)); } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[NSIndexSet class]] && [self isEqualToIndexSet:o]; } - (NSUInteger)hash { return self.count * 31 + self.firstIndex; }
@end
@implementation NSMutableIndexSet
- (void)addIndex:(NSUInteger)i { edit(self, NSMakeRange(i, 1), YES); } - (void)addIndexesInRange:(NSRange)r { edit(self, r, YES); } - (void)addIndexes:(NSIndexSet *)s { for (NSUInteger i = 0; i < s->_count; i++) edit(self, s->_ranges[i], YES); }
- (void)removeIndex:(NSUInteger)i { edit(self, NSMakeRange(i, 1), NO); } - (void)removeIndexesInRange:(NSRange)r { edit(self, r, NO); } - (void)removeIndexes:(NSIndexSet *)s { for (NSUInteger i = 0; i < s->_count; i++) edit(self, s->_ranges[i], NO); } - (void)removeAllIndexes { _count = 0; }
@end
@implementation NSUUID (IPText)
- (void)getUUIDBytes:(uint8_t *)b { const char *p = [self UUIDString].UTF8String; int n = 0; while (*p && n < 16) { if (*p == '-') { p++; continue; } b[n++] = hex(p[0]) << 4 | hex(p[1]); p += 2; } }
- (instancetype)initWithUUIDBytes:(const uint8_t *)b { char s[37]; int k = 0; for (int i = 0; i < 16; i++) { if (i == 4 || i == 6 || i == 8 || i == 10) s[k++] = '-'; s[k++] = "0123456789ABCDEF"[b[i] >> 4]; s[k++] = "0123456789ABCDEF"[b[i] & 15]; } s[36] = 0; return [self performSelector:@selector(initWithUUIDString:) withObject:[NSString stringWithUTF8String:s]]; }
@end

// === Names of attributes ===
#define NAME(n, v) NSString *const NS##n##AttributeName = @v;
NAME(ForegroundColor, "NSColor") NAME(BackgroundColor, "NSBackgroundColor") NAME(Kern, "NSKern") NAME(Tracking, "CTTracking") NAME(ParagraphStyle, "NSParagraphStyle") NAME(UnderlineStyle, "NSUnderline") NAME(UnderlineColor, "NSUnderlineColor") NAME(StrikethroughStyle, "NSStrikethrough") NAME(StrikethroughColor, "NSStrikethroughColor") NAME(StrokeColor, "NSStrokeColor") NAME(StrokeWidth, "NSStrokeWidth") NAME(Shadow, "NSShadow") NAME(Ligature, "NSLigature") NAME(BaselineOffset, "NSBaselineOffset") NAME(Link, "NSLink") NAME(Attachment, "NSAttachment") NAME(Obliqueness, "NSObliqueness") NAME(Expansion, "NSExpansion") NAME(TextEffect, "NSTextEffect") NAME(WritingDirection, "NSWritingDirection")
@interface NSParagraphStyle : NSObject
@property NSInteger alignment, lineBreakMode, baseWritingDirection; @property CGFloat lineSpacing, paragraphSpacing, paragraphSpacingBefore, headIndent, tailIndent, firstLineHeadIndent, minimumLineHeight, maximumLineHeight, lineHeightMultiple, defaultTabInterval; @property float hyphenationFactor; @property(copy) NSArray *tabStops;
@end
@implementation NSParagraphStyle
+ (instancetype)defaultParagraphStyle { return [self new]; }
- (id)copyWithZone:(void *)z { return [self mutableCopyWithZone:z]; }
- (id)mutableCopyWithZone:(void *)z { NSParagraphStyle *s = [NSClassFromString(@"NSMutableParagraphStyle") new]; [s setParagraphStyle:self]; return s; }
- (void)setParagraphStyle:(NSParagraphStyle *)o { _alignment = o.alignment; _lineBreakMode = o.lineBreakMode; _lineSpacing = o.lineSpacing; _paragraphSpacing = o.paragraphSpacing; _paragraphSpacingBefore = o.paragraphSpacingBefore; _headIndent = o.headIndent; _tailIndent = o.tailIndent; _firstLineHeadIndent = o.firstLineHeadIndent; _minimumLineHeight = o.minimumLineHeight; _maximumLineHeight = o.maximumLineHeight; _lineHeightMultiple = o.lineHeightMultiple; }
@end
@interface NSMutableParagraphStyle : NSParagraphStyle
@end
@implementation NSMutableParagraphStyle
@end
@interface NSShadow : NSObject
@property CGSize shadowOffset; @property CGFloat shadowBlurRadius; @property(retain) id shadowColor;
@end
@implementation NSShadow
@end
@interface NSProcessInfo : NSObject
@end
@implementation NSProcessInfo (IPArguments)
- (NSArray *)arguments { extern int *_NSGetArgc(void); extern char ***_NSGetArgv(void); NSMutableArray *a = [NSMutableArray array]; for (int i = 0; i < *_NSGetArgc(); i++) [a addObject:[NSString stringWithUTF8String:(*_NSGetArgv())[i]]]; return a; }
@end
