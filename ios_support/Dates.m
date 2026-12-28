/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// More of Foundation: URLs, dates, files and numbers. Calendars are always
// Gregorian.
#import "internal.h"
#define NOT_FOUND ((NSUInteger)0x7fffffffffffffffl)
long random(void); double floor(double); double pow(double, double); double round(double); long labs(long); int strncmp(const char *, const char *, unsigned long); id class_createInstance(Class c, unsigned long n); NSString *NSTemporaryDirectory(void);
@interface NSValue : NSObject
- (void)getValue:(void *)b; - (void *)pointerValue; + (instancetype)valueWithPointer:(void *)p;
@end
@interface NSDateFormatter : NSObject
- (NSString *)stringFromDate:(NSDate *)d;
@end
@interface NSCharacterSet : NSObject
+ (id)URLPathAllowedCharacterSet; + (id)URLQueryAllowedCharacterSet; + (id)URLFragmentAllowedCharacterSet; + (id)URLHostAllowedCharacterSet; + (id)URLUserAllowedCharacterSet; + (id)characterSetWithCharactersInString:(NSString *)s;
@end
@interface NSString (IPDates)
- (NSString *)stringByAddingPercentEncodingWithAllowedCharacters:(id)s; - (NSString *)stringByRemovingPercentEncoding; - (NSString *)substringToIndex:(NSUInteger)i; - (NSString *)stringByDeletingPathExtension; - (NSString *)stringByAppendingPathExtension:(NSString *)s; - (NSArray *)pathComponents; - (NSRange)rangeOfString:(NSString *)s options:(NSUInteger)o;
@end
@interface NSURL (IPDates)
- (instancetype)initWithString:(NSString *)s; + (instancetype)fileURLWithPath:(NSString *)p isDirectory:(BOOL)d;
@end

// === URLs ===
/// The parts of a URL, still encoded. Missing ones are nil, except for the path.
typedef struct { __strong NSString *scheme, *user, *password, *host, *port, *path, *query, *fragment; } Parts;
static NSRange find(NSString *s, NSString *what) { return [s rangeOfString:what]; }
static Parts split(NSString *s) {
	Parts p = {0}; NSRange r = find(s, @"#"); if (r.length) { p.fragment = [s substringFromIndex:r.location + 1]; s = [s substringToIndex:r.location]; }
	r = find(s, @"?"); if (r.length) { p.query = [s substringFromIndex:r.location + 1]; s = [s substringToIndex:r.location]; }
	r = find(s, @":"); NSRange slash = find(s, @"/"); if (r.length && r.location && (!slash.length || r.location < slash.location)) { p.scheme = [s substringToIndex:r.location]; s = [s substringFromIndex:r.location + 1]; }
	if ([s hasPrefix:@"//"]) {
		s = [s substringFromIndex:2]; r = find(s, @"/"); NSString *a = r.length ? [s substringToIndex:r.location] : s; s = r.length ? [s substringFromIndex:r.location] : @"";
		r = find(a, @"@"); if (r.length) { NSString *u = [a substringToIndex:r.location]; a = [a substringFromIndex:r.location + 1]; r = find(u, @":"); p.user = r.length ? [u substringToIndex:r.location] : u; if (r.length) p.password = [u substringFromIndex:r.location + 1]; }
		NSRange end = find(a, @"]"); r = [a rangeOfString:@":" options:4]; if (r.length && (!end.length || r.location > end.location)) { p.port = [a substringFromIndex:r.location + 1]; a = [a substringToIndex:r.location]; } p.host = a;
	}
	p.path = s; return p;
}
static NSString *decoded(NSString *s) { return s ? ([s stringByRemovingPercentEncoding] ?: s) : nil; }
static NSString *encoded(NSString *s, id set) { return [s stringByAddingPercentEncodingWithAllowedCharacters:set]; }
@implementation NSURL (IPDates2)
- (Parts)_parts { return split([self absoluteString]); }
- (NSString *)path { NSString *p = decoded([self _parts].path); return p.length > 1 && [p hasSuffix:@"/"] ? [p substringToIndex:p.length - 1] : p; }
- (NSString *)scheme { return [self _parts].scheme; } - (NSString *)host { return decoded([self _parts].host); } - (NSNumber *)port { NSString *p = [self _parts].port; return p.length ? @(p.integerValue) : nil; } - (NSString *)user { return decoded([self _parts].user); } - (NSString *)password { return decoded([self _parts].password); } - (NSString *)query { return [self _parts].query; } - (NSString *)fragment { return [self _parts].fragment; } - (NSString *)relativeString { return [self absoluteString]; } - (NSString *)relativePath { return [self path]; } - (NSURL *)baseURL { return nil; } - (NSString *)parameterString { return nil; } - (NSString *)resourceSpecifier { NSString *s = [self absoluteString]; NSRange r = find(s, @":"); return r.length ? [s substringFromIndex:r.location + 1] : s; }
- (BOOL)hasDirectoryPath { return [[self _parts].path hasSuffix:@"/"]; } - (NSString *)lastPathComponent { return [[self path] lastPathComponent]; } - (NSString *)pathExtension { return [[self path] pathExtension]; } - (NSArray *)pathComponents { return [[self path] pathComponents]; }
- (NSURL *)_withPath:(NSString *)path directory:(BOOL)d {
	if ([self isFileURL]) return [NSURL fileURLWithPath:path isDirectory:d];
	NSString *s = [self absoluteString], *tail = @""; Parts p = split(s); if (p.query) tail = [@"?" stringByAppendingString:p.query]; if (p.fragment) tail = [[tail stringByAppendingString:@"#"] stringByAppendingString:p.fragment];
	NSString *head = [s substringToIndex:s.length - tail.length - p.path.length], *e = encoded(path, [NSCharacterSet URLPathAllowedCharacterSet]); if (d && ![e hasSuffix:@"/"]) e = [e stringByAppendingString:@"/"]; if (p.host && ![e hasPrefix:@"/"]) e = [@"/" stringByAppendingString:e];
	return [NSURL URLWithString:[[head stringByAppendingString:e] stringByAppendingString:tail]];
}
- (NSURL *)URLByAppendingPathComponent:(NSString *)c isDirectory:(BOOL)d { return [self _withPath:[([self path] ?: @"") stringByAppendingPathComponent:c] directory:d]; } - (NSURL *)URLByAppendingPathComponent:(NSString *)c { return [self URLByAppendingPathComponent:c isDirectory:[c hasSuffix:@"/"]]; }
- (NSURL *)URLByDeletingLastPathComponent { return [self _withPath:[[self path] stringByDeletingLastPathComponent] directory:YES]; } - (NSURL *)URLByAppendingPathExtension:(NSString *)e { return [self _withPath:[[self path] stringByAppendingPathExtension:e] directory:NO]; } - (NSURL *)URLByDeletingPathExtension { return [self _withPath:[[self path] stringByDeletingPathExtension] directory:NO]; }
- (NSURL *)standardizedURL { return self; } - (NSURL *)URLByStandardizingPath { return self; } - (NSURL *)URLByResolvingSymlinksInPath { return self; } - (NSURL *)filePathURL { return self.isFileURL ? self : nil; } - (BOOL)isFileReferenceURL { return NO; } - (NSData *)dataRepresentation { return [[self absoluteString] dataUsingEncoding:4]; }
static NSString *resolve(NSString *s, NSURL *base) {
	Parts p = split(s); if (!base || p.scheme) return s; Parts b = split([base absoluteString]); NSString *origin = [b.scheme stringByAppendingString:@":"];
	if ([s hasPrefix:@"//"]) return [origin stringByAppendingString:s]; NSString *all = [base absoluteString]; NSRange r = find(all, @"://"); NSUInteger at = r.length ? r.location + 3 : 0; NSRange slash = find([all substringFromIndex:at], @"/"); NSString *root = slash.length ? [all substringToIndex:at + slash.location] : all;
	if ([s hasPrefix:@"/"]) return [root stringByAppendingString:s]; NSRange last = [b.path rangeOfString:@"/" options:4]; NSString *folder = last.length ? [b.path substringToIndex:last.location + 1] : @"/"; return [[root stringByAppendingString:folder] stringByAppendingString:s];
}
- (instancetype)initWithString:(NSString *)s relativeToURL:(NSURL *)b { return s ? [self initWithString:resolve(s, b)] : nil; } + (instancetype)URLWithString:(NSString *)s relativeToURL:(NSURL *)b { return s ? [NSURL URLWithString:resolve(s, b)] : nil; }
- (instancetype)initFileURLWithPath:(NSString *)p isDirectory:(BOOL)d relativeToURL:(NSURL *)b { return [self performSelector:@selector(initFileURLWithPath:) withObject:b && ![p hasPrefix:@"/"] ? [b.path stringByAppendingPathComponent:p] : p]; } - (instancetype)initFileURLWithPath:(NSString *)p relativeToURL:(NSURL *)b { return [self initFileURLWithPath:p isDirectory:NO relativeToURL:b]; } + (instancetype)fileURLWithPath:(NSString *)p isDirectory:(BOOL)d relativeToURL:(NSURL *)b { return [[self alloc] initFileURLWithPath:p isDirectory:d relativeToURL:b]; } + (instancetype)fileURLWithPath:(NSString *)p relativeToURL:(NSURL *)b { return [self fileURLWithPath:p isDirectory:NO relativeToURL:b]; }
- (BOOL)checkResourceIsReachableAndReturnError:(NSError **)e { BOOL ok = self.isFileURL && [[NSFileManager defaultManager] fileExistsAtPath:self.path]; if (e) *e = ok ? nil : [NSError errorWithDomain:@"NSCocoaErrorDomain" code:260 userInfo:nil]; return ok; }
- (BOOL)setResourceValue:(id)v forKey:(NSString *)k error:(NSError **)e { return YES; } - (BOOL)setResourceValues:(id)v error:(NSError **)e { return YES; } - (NSDictionary *)resourceValuesForKeys:(NSArray *)k error:(NSError **)e { return [NSDictionary dictionary]; } - (BOOL)getResourceValue:(id __autoreleasing *)v forKey:(NSString *)k error:(NSError **)e { if (v) *v = nil; return YES; } - (void)removeAllCachedResourceValues {} - (void)removeCachedResourceValueForKey:(id)k {} - (BOOL)startAccessingSecurityScopedResource { return YES; } - (void)stopAccessingSecurityScopedResource {}
- (BOOL)isEqual:(id)o { return o == self || ([o isKindOfClass:[NSURL class]] && [[self absoluteString] isEqualToString:[o absoluteString]]); } - (NSUInteger)hash { return [self absoluteString].hash; }
@end
@interface NSURLQueryItem : NSObject
@property(readonly) NSString *name, *value;
@end
@implementation NSURLQueryItem
- (instancetype)initWithName:(NSString *)n value:(NSString *)v { if ((self = [super init])) { _name = [n copy]; _value = [v copy]; } return self; } + (instancetype)queryItemWithName:(NSString *)n value:(NSString *)v { return [[self alloc] initWithName:n value:v]; } - (id)copyWithZone:(void *)z { return self; }
- (BOOL)isEqual:(NSURLQueryItem *)o { return [o isKindOfClass:[NSURLQueryItem class]] && [_name isEqual:o.name] && (_value == o.value || [_value isEqual:o.value]); } - (NSUInteger)hash { return _name.hash ^ _value.hash; }
@end
@interface NSURLComponents : NSObject { Parts _p; }
@end
@implementation NSURLComponents
- (instancetype)init { if ((self = [super init])) _p.path = @""; return self; } - (instancetype)initWithString:(NSString *)s { if (!s) return nil; if ((self = [super init])) _p = split(s); return self; } + (instancetype)componentsWithString:(NSString *)s { return [[self alloc] initWithString:s]; }
- (instancetype)initWithURL:(NSURL *)u resolvingAgainstBaseURL:(BOOL)b { return [self initWithString:u.absoluteString]; } + (instancetype)componentsWithURL:(NSURL *)u resolvingAgainstBaseURL:(BOOL)b { return [[self alloc] initWithString:u.absoluteString]; }
- (id)copyWithZone:(void *)z { return [[NSURLComponents alloc] initWithString:self.string]; }
- (NSString *)string { NSMutableString *s = [NSMutableString string]; if (_p.scheme) { [s appendString:_p.scheme]; [s appendString:@":"]; } if (_p.host) { [s appendString:@"//"]; if (_p.user) { [s appendString:_p.user]; if (_p.password) { [s appendString:@":"]; [s appendString:_p.password]; } [s appendString:@"@"]; } [s appendString:_p.host]; if (_p.port) { [s appendString:@":"]; [s appendString:_p.port]; } if (_p.path.length && ![_p.path hasPrefix:@"/"]) return nil; } [s appendString:_p.path ?: @""]; if (_p.query) { [s appendString:@"?"]; [s appendString:_p.query]; } if (_p.fragment) { [s appendString:@"#"]; [s appendString:_p.fragment]; } return s; }
- (NSURL *)URL { NSString *s = self.string; return s ? [NSURL URLWithString:s] : nil; } - (NSURL *)URLRelativeToURL:(NSURL *)b { NSString *s = self.string; return s ? [NSURL URLWithString:resolve(s, b)] : nil; }
- (NSString *)scheme { return _p.scheme; } - (void)setScheme:(NSString *)s { _p.scheme = [s copy]; } - (NSNumber *)port { return _p.port.length ? @(_p.port.integerValue) : nil; } - (void)setPort:(NSNumber *)n { _p.port = n.stringValue; }
#define PART(name, Name, allowed) - (NSString *)name { return decoded(_p.name); } - (void)set##Name:(NSString *)s { _p.name = encoded(s, [NSCharacterSet URL##allowed##AllowedCharacterSet]); } - (NSString *)percentEncoded##Name { return _p.name; } - (void)setPercentEncoded##Name:(NSString *)s { _p.name = [s copy]; }
PART(user, User, User) PART(password, Password, User) PART(host, Host, Host) PART(path, Path, Path) PART(query, Query, Query) PART(fragment, Fragment, Fragment)
- (NSArray *)_items:(BOOL)raw { if (!_p.query) return nil; NSMutableArray *a = [NSMutableArray array]; if (_p.query.length) for (NSString *x in [_p.query componentsSeparatedByString:@"&"]) { NSRange r = find(x, @"="); NSString *n = r.length ? [x substringToIndex:r.location] : x, *v = r.length ? [x substringFromIndex:r.location + 1] : nil; [a addObject:[NSURLQueryItem queryItemWithName:raw ? n : decoded(n) value:raw ? v : decoded(v)]]; } return a; }
- (void)_setItems:(NSArray *)items raw:(BOOL)raw { if (!items) { _p.query = nil; return; } static id set; if (!set) set = [NSCharacterSet characterSetWithCharactersInString:@"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~!$'()*+,;:@/?"]; NSMutableArray *a = [NSMutableArray array]; for (NSURLQueryItem *i in items) { NSString *n = raw ? i.name : encoded(i.name, set); [a addObject:i.value ? [[n stringByAppendingString:@"="] stringByAppendingString:raw ? i.value : encoded(i.value, set)] : n]; } _p.query = [a componentsJoinedByString:@"&"]; }
- (NSArray *)queryItems { return [self _items:NO]; } - (void)setQueryItems:(NSArray *)i { [self _setItems:i raw:NO]; } - (NSArray *)percentEncodedQueryItems { return [self _items:YES]; } - (void)setPercentEncodedQueryItems:(NSArray *)i { [self _setItems:i raw:YES]; }
@end

// === Files ===
void *NSSearchPathForDirectoriesInDomains(NSUInteger d, NSUInteger m, BOOL e);
@interface NSFileManager (IPDates)
- (BOOL)createDirectoryAtPath:(NSString *)p withIntermediateDirectories:(BOOL)i attributes:(NSDictionary *)a error:(NSError **)e; - (BOOL)removeItemAtPath:(NSString *)p error:(NSError **)e; - (BOOL)moveItemAtPath:(NSString *)a toPath:(NSString *)b error:(NSError **)e; - (BOOL)copyItemAtPath:(NSString *)a toPath:(NSString *)b error:(NSError **)e; - (BOOL)fileExistsAtPath:(NSString *)p isDirectory:(BOOL *)d;
@end
@implementation NSFileManager (IPDates2)
- (NSArray *)URLsForDirectory:(NSUInteger)d inDomains:(NSUInteger)m { NSMutableArray *a = [NSMutableArray array]; for (NSString *p in (__bridge NSArray *)NSSearchPathForDirectoriesInDomains(d, m, YES)) [a addObject:[NSURL fileURLWithPath:p isDirectory:YES]]; return a; }
- (NSURL *)URLForDirectory:(NSUInteger)d inDomain:(NSUInteger)m appropriateForURL:(NSURL *)u create:(BOOL)c error:(NSError **)e { NSURL *r = [self URLsForDirectory:d inDomains:m].firstObject; if (c && r) [self createDirectoryAtPath:r.path withIntermediateDirectories:YES attributes:nil error:e]; return r; }
- (NSURL *)containerURLForSecurityApplicationGroupIdentifier:(NSString *)g { return [self URLForDirectory:14 inDomain:1 appropriateForURL:nil create:YES error:NULL]; } - (id)ubiquityIdentityToken { return nil; } - (NSURL *)URLForUbiquityContainerIdentifier:(NSString *)i { return nil; }
- (NSArray *)contentsOfDirectoryAtURL:(NSURL *)u includingPropertiesForKeys:(NSArray *)k options:(NSUInteger)o error:(NSError **)e { NSArray *n = [self contentsOfDirectoryAtPath:u.path error:e]; if (!n) return nil; NSMutableArray *a = [NSMutableArray array]; for (NSString *x in n) if (!(o & 4) || ![x hasPrefix:@"."]) [a addObject:[NSURL fileURLWithPath:[u.path stringByAppendingPathComponent:x]]]; return a; }
- (BOOL)createDirectoryAtURL:(NSURL *)u withIntermediateDirectories:(BOOL)i attributes:(NSDictionary *)a error:(NSError **)e { return [self createDirectoryAtPath:u.path withIntermediateDirectories:i attributes:a error:e]; } - (BOOL)removeItemAtURL:(NSURL *)u error:(NSError **)e { return [self removeItemAtPath:u.path error:e]; } - (BOOL)moveItemAtURL:(NSURL *)a toURL:(NSURL *)b error:(NSError **)e { return [self moveItemAtPath:a.path toPath:b.path error:e]; } - (BOOL)copyItemAtURL:(NSURL *)a toURL:(NSURL *)b error:(NSError **)e { return [self copyItemAtPath:a.path toPath:b.path error:e]; }
- (BOOL)replaceItemAtURL:(NSURL *)a withItemAtURL:(NSURL *)b backupItemName:(NSString *)n options:(NSUInteger)o resultingItemURL:(NSURL * __autoreleasing *)r error:(NSError **)e { [self removeItemAtURL:a error:NULL]; if (r) *r = a; return [self moveItemAtURL:b toURL:a error:e]; } - (NSString *)displayNameAtPath:(NSString *)p { return p.lastPathComponent; } - (BOOL)setAttributes:(NSDictionary *)a ofItemAtPath:(NSString *)p error:(NSError **)e { return YES; } - (NSURL *)temporaryDirectory { return [NSURL fileURLWithPath:NSTemporaryDirectory() isDirectory:YES]; }
@end

// === Dates ===
@interface NSTimeZone : NSObject
+ (NSTimeZone *)localTimeZone; + (NSTimeZone *)timeZoneWithName:(NSString *)n; - (NSInteger)secondsFromGMT; - (NSString *)name;
@end
@interface NSDate (IPDates)
+ (NSDate *)dateWithTimeIntervalSince1970:(double)t; + (NSDate *)dateWithTimeIntervalSinceReferenceDate:(double)t; - (double)timeIntervalSinceReferenceDate;
@end
@interface _IPTimeZone : NSTimeZone { @public NSInteger _seconds; }
@end
@implementation _IPTimeZone
+ (instancetype)allocWithZone:(void *)z { return class_createInstance(self, 0); }
- (NSInteger)secondsFromGMT { return _seconds; } - (NSString *)name { if (!_seconds) return @"GMT"; NSInteger m = labs(_seconds) / 60; return [NSString stringWithFormat:@"GMT%c%02d%02d", _seconds < 0 ? '-' : '+', (int)(m / 60), (int)(m % 60)]; } - (NSString *)abbreviation { return [self name]; } - (id)copyWithZone:(void *)z { return self; } - (void)dealloc {}
@end
@implementation NSTimeZone (IPDates)
+ (NSTimeZone *)timeZoneForSecondsFromGMT:(NSInteger)s { _IPTimeZone *z = [_IPTimeZone alloc]; z->_seconds = s; return z; } + (NSTimeZone *)timeZoneWithAbbreviation:(NSString *)a { return [a isEqual:@"UTC"] || [a isEqual:@"GMT"] || [a isEqual:@"Z"] ? [self timeZoneForSecondsFromGMT:0] : nil; } + (NSArray *)knownTimeZoneNames { return @[@"UTC", [self localTimeZone].name]; } + (void)resetSystemTimeZone {}
- (NSInteger)secondsFromGMTForDate:(NSDate *)d { return [self secondsFromGMT]; } - (NSString *)abbreviationForDate:(NSDate *)d { return [self performSelector:@selector(abbreviation)]; } - (BOOL)isDaylightSavingTime { return NO; } - (BOOL)isDaylightSavingTimeForDate:(NSDate *)d { return NO; } - (double)daylightSavingTimeOffset { return 0; } - (double)daylightSavingTimeOffsetForDate:(NSDate *)d { return 0; } - (NSDate *)nextDaylightSavingTimeTransition { return nil; } - (NSDate *)nextDaylightSavingTimeTransitionAfterDate:(NSDate *)d { return nil; }
- (BOOL)isEqualToTimeZone:(NSTimeZone *)z { return [self.name isEqualToString:z.name]; } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[NSTimeZone class]] && [self isEqualToTimeZone:o]; } - (NSUInteger)hash { return self.name.hash; } - (NSString *)localizedName:(NSInteger)s locale:(id)l { return self.name; }
@end
/// Days since 1970, and back
static long daysFrom(long y, long m, long d) { y += (m - 1) / 12; m = (m - 1) % 12; if (m < 0) { m += 12; y--; } m++; y -= m <= 2; long era = (y >= 0 ? y : y - 399) / 400, yoe = y - era * 400, doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1; return era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468; }
static void civil(long z, long *y, long *m, long *d) { z += 719468; long era = (z >= 0 ? z : z - 146096) / 146097, doe = z - era * 146097, yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365, doy = doe - (365 * yoe + yoe / 4 - yoe / 100), mp = (5 * doy + 2) / 153; *d = doy - (153 * mp + 2) / 5 + 1; *m = mp < 10 ? mp + 3 : mp - 9; *y = yoe + era * 400 + (*m <= 2); }
enum { ERA = 2, YEAR = 4, MONTH = 8, DAY = 16, HOUR = 32, MINUTE = 64, SECOND = 128, WEEKDAY = 512, WEEKDAY_ORDINAL = 1024, QUARTER = 2048, WEEK_OF_MONTH = 4096, WEEK_OF_YEAR = 8192, YEAR_FOR_WEEK = 16384, NANOSECOND = 32768 };
#define UNDEFINED ((NSInteger)0x7fffffffffffffffl)
#define FIELDS(X) X(era, Era, ERA) X(year, Year, YEAR) X(month, Month, MONTH) X(day, Day, DAY) X(hour, Hour, HOUR) X(minute, Minute, MINUTE) X(second, Second, SECOND) X(nanosecond, Nanosecond, NANOSECOND) X(weekday, Weekday, WEEKDAY) X(weekdayOrdinal, WeekdayOrdinal, WEEKDAY_ORDINAL) X(quarter, Quarter, QUARTER) X(weekOfMonth, WeekOfMonth, WEEK_OF_MONTH) X(weekOfYear, WeekOfYear, WEEK_OF_YEAR) X(yearForWeekOfYear, YearForWeekOfYear, YEAR_FOR_WEEK)
@interface NSDateComponents : NSObject
#define X(f, F, u) @property NSInteger f;
FIELDS(X)
#undef X
@property(copy) id calendar; @property(copy) NSTimeZone *timeZone; @property(getter=isLeapMonth) BOOL leapMonth;
@end
@implementation NSDateComponents
- (instancetype)init {
	if (!(self = [super init])) return nil;
#define X(f, F, u) _##f = UNDEFINED;
	FIELDS(X)
#undef X
	return self;
}
- (id)copyWithZone:(void *)z {
	NSDateComponents *c = [NSDateComponents new]; c.calendar = _calendar; c.timeZone = _timeZone;
#define X(f, F, u) c.f = _##f;
	FIELDS(X)
#undef X
	return c;
}
- (void)setValue:(NSInteger)v forComponent:(NSUInteger)unit {
#define X(f, F, u) if (unit == u) _##f = v;
	FIELDS(X)
#undef X
}
- (NSInteger)valueForComponent:(NSUInteger)unit {
#define X(f, F, u) if (unit == u) return _##f;
	FIELDS(X)
#undef X
	return UNDEFINED;
}
- (BOOL)isEqual:(NSDateComponents *)o {
	if (![o isKindOfClass:[NSDateComponents class]]) return NO;
#define X(f, F, u) if (_##f != o.f) return NO;
	FIELDS(X)
#undef X
	return YES;
}
- (NSUInteger)hash { return _year * 366 + _month * 31 + _day + _hour * 7 + _minute; } - (NSDate *)date { return [_calendar performSelector:@selector(dateFromComponents:) withObject:self]; } - (BOOL)isValidDate { return YES; } - (BOOL)isValidDateInCalendar:(id)c { return YES; } - (NSInteger)week { return _weekOfYear; } - (void)setWeek:(NSInteger)w { _weekOfYear = w; }
@end
@interface NSCalendar : NSObject
@property(copy) NSTimeZone *timeZone; @property(copy) id locale; @property NSUInteger firstWeekday, minimumDaysInFirstWeek; @property(readonly) NSString *calendarIdentifier;
@end
#define SET(value) ((value) != UNDEFINED ? (value) : 0)
@implementation NSCalendar
- (instancetype)initWithCalendarIdentifier:(NSString *)i { if ((self = [super init])) { _timeZone = [NSTimeZone localTimeZone]; _firstWeekday = 1; _minimumDaysInFirstWeek = 1; _calendarIdentifier = i ?: @"gregorian"; } return self; }
+ (instancetype)calendarWithIdentifier:(NSString *)i { return [[self alloc] initWithCalendarIdentifier:i]; } + (instancetype)currentCalendar { return [[self alloc] initWithCalendarIdentifier:@"gregorian"]; } + (instancetype)autoupdatingCurrentCalendar { return [self currentCalendar]; }
- (id)copyWithZone:(void *)z { NSCalendar *c = [[NSCalendar alloc] initWithCalendarIdentifier:_calendarIdentifier]; c.timeZone = _timeZone; c.locale = _locale; c.firstWeekday = _firstWeekday; c.minimumDaysInFirstWeek = _minimumDaysInFirstWeek; return c; } - (BOOL)isEqual:(NSCalendar *)o { return [o isKindOfClass:[NSCalendar class]] && [_calendarIdentifier isEqual:o.calendarIdentifier] && [_timeZone isEqual:o.timeZone]; } - (NSUInteger)hash { return _calendarIdentifier.hash; }
- (NSDateComponents *)components:(NSUInteger)u fromDate:(NSDate *)date {
	NSDateComponents *c = [NSDateComponents new]; double t = date.timeIntervalSince1970 + _timeZone.secondsFromGMT, whole = floor(t); long days = (long)floor(whole / 86400), s = (long)whole - days * 86400, y, m, d; civil(days, &y, &m, &d);
	long weekday = ((days + 4) % 7 + 7) % 7 + 1, first = daysFrom(y, 1, 1), jan = ((first + 4) % 7 + 7) % 7 + 1, shift = (jan - (long)_firstWeekday + 7) % 7;
	if (u & ERA) c.era = 1; if (u & YEAR) c.year = y; if (u & MONTH) c.month = m; if (u & DAY) c.day = d; if (u & HOUR) c.hour = s / 3600; if (u & MINUTE) c.minute = s / 60 % 60; if (u & SECOND) c.second = s % 60; if (u & NANOSECOND) c.nanosecond = (NSInteger)((t - whole) * 1e9);
	if (u & WEEKDAY) c.weekday = weekday; if (u & WEEKDAY_ORDINAL) c.weekdayOrdinal = (d - 1) / 7 + 1; if (u & QUARTER) c.quarter = (m - 1) / 3 + 1; if (u & WEEK_OF_YEAR) c.weekOfYear = (days - first + shift) / 7 + 1; if (u & YEAR_FOR_WEEK) c.yearForWeekOfYear = y; if (u & WEEK_OF_MONTH) { long f = daysFrom(y, m, 1), w = ((f + 4) % 7 + 7) % 7 + 1; c.weekOfMonth = (days - f + (w - (long)_firstWeekday + 7) % 7) / 7 + 1; }
	if (u & (1 << 20)) c.calendar = self; if (u & (1 << 21)) c.timeZone = _timeZone; return c;
}
- (NSDate *)dateFromComponents:(NSDateComponents *)c { NSTimeZone *z = c.timeZone ?: _timeZone; long days = daysFrom(c.year == UNDEFINED ? 1 : c.year, c.month == UNDEFINED ? 1 : c.month, c.day == UNDEFINED ? 1 : c.day); return [NSDate dateWithTimeIntervalSince1970:days * 86400.0 + SET(c.hour) * 3600.0 + SET(c.minute) * 60.0 + SET(c.second) + SET(c.nanosecond) / 1e9 - z.secondsFromGMT]; }
- (NSDate *)dateByAddingComponents:(NSDateComponents *)a toDate:(NSDate *)date options:(NSUInteger)o {
	NSDateComponents *c = [self components:YEAR | MONTH | DAY | HOUR | MINUTE | SECOND | NANOSECOND fromDate:date]; long m = c.month - 1 + SET(a.month) + SET(a.quarter) * 3, y = c.year + SET(a.year) + SET(a.yearForWeekOfYear) + (m >= 0 ? m / 12 : -((11 - m) / 12)); m = (m % 12 + 12) % 12 + 1;
	long length = daysFrom(m == 12 ? y + 1 : y, m == 12 ? 1 : m + 1, 1) - daysFrom(y, m, 1); c.year = y; c.month = m; c.day = MIN(c.day, length) + SET(a.day) + SET(a.weekday) + 7 * (SET(a.weekOfYear) + SET(a.weekOfMonth) + SET(a.weekdayOrdinal));
	double extra = SET(a.hour) * 3600.0 + SET(a.minute) * 60.0 + SET(a.second) + SET(a.nanosecond) / 1e9; return [NSDate dateWithTimeIntervalSince1970:[self dateFromComponents:c].timeIntervalSince1970 + extra];
}
- (NSDate *)dateByAddingUnit:(NSUInteger)u value:(NSInteger)v toDate:(NSDate *)d options:(NSUInteger)o { NSDateComponents *c = [NSDateComponents new]; [c setValue:v forComponent:u]; return [self dateByAddingComponents:c toDate:d options:o]; }
- (NSDateComponents *)components:(NSUInteger)u fromDate:(NSDate *)a toDate:(NSDate *)b options:(NSUInteger)o {
	// Add as much as possible of each unit, starting with the largest.
	static const NSUInteger units[] = {YEAR, QUARTER, MONTH, WEEK_OF_YEAR, WEEK_OF_MONTH, DAY, HOUR, MINUTE, SECOND, NANOSECOND}; static const double seconds[] = {31557600, 7889400, 2629800, 604800, 604800, 86400, 3600, 60, 1, 1e-9};
	NSDateComponents *c = [NSDateComponents new]; int sign = b.timeIntervalSince1970 < a.timeIntervalSince1970 ? -1 : 1;
	for (int i = 0; i < 10; i++) { if (!(u & units[i])) continue; NSInteger n = (NSInteger)(([b timeIntervalSinceDate:a] * sign) / seconds[i]) + (seconds[i] > 1); NSDate *x = [self dateByAddingUnit:units[i] value:n * sign toDate:a options:0]; while (n > 0 && [x timeIntervalSinceDate:b] * sign > 0) { n--; x = [self dateByAddingUnit:units[i] value:n * sign toDate:a options:0]; } [c setValue:n * sign forComponent:units[i]]; a = x; } return c;
}
- (NSDateComponents *)components:(NSUInteger)u fromDateComponents:(NSDateComponents *)a toDateComponents:(NSDateComponents *)b options:(NSUInteger)o { return [self components:u fromDate:[self dateFromComponents:a] toDate:[self dateFromComponents:b] options:o]; } - (NSDateComponents *)componentsInTimeZone:(NSTimeZone *)z fromDate:(NSDate *)d { NSCalendar *c = [self copy]; c.timeZone = z; NSDateComponents *r = [c components:0xffff | 3 << 20 fromDate:d]; return r; } - (NSInteger)component:(NSUInteger)u fromDate:(NSDate *)d { return [[self components:u fromDate:d] valueForComponent:u]; }
static const NSUInteger order[] = {ERA, YEAR, MONTH, DAY, HOUR, MINUTE, SECOND, NANOSECOND};
- (NSDate *)startOfUnit:(NSUInteger)u ofDate:(NSDate *)d { if (u == WEEK_OF_YEAR || u == WEEK_OF_MONTH) { NSDate *s = [self startOfDayForDate:d]; NSInteger w = [self component:WEEKDAY fromDate:s]; return [self dateByAddingUnit:DAY value:-((w - (NSInteger)_firstWeekday + 7) % 7) toDate:s options:0]; } if (u == WEEKDAY) u = DAY; NSUInteger mask = 0; for (int i = 0; i < 8; i++) { mask |= order[i]; if (order[i] == u) break; } NSDateComponents *c = [self components:mask fromDate:d]; if (u == QUARTER) c.month = (c.month - 1) / 3 * 3 + 1, c.day = 1, c.hour = c.minute = c.second = c.nanosecond = 0; return [self dateFromComponents:c]; }
- (NSDate *)startOfDayForDate:(NSDate *)d { return [self dateFromComponents:[self components:YEAR | MONTH | DAY fromDate:d]]; }
- (BOOL)rangeOfUnit:(NSUInteger)u startDate:(NSDate * __autoreleasing *)s interval:(double *)i forDate:(NSDate *)d { NSDate *a = [self startOfUnit:u ofDate:d]; if (s) *s = a; if (i) *i = [[self dateByAddingUnit:u == WEEKDAY ? DAY : u value:1 toDate:a options:0] timeIntervalSinceDate:a]; return YES; }
- (NSRange)maximumRangeOfUnit:(NSUInteger)u { return u == MONTH ? NSMakeRange(1, 12) : u == DAY ? NSMakeRange(1, 31) : u == HOUR ? NSMakeRange(0, 24) : u == MINUTE || u == SECOND ? NSMakeRange(0, 60) : u == WEEKDAY ? NSMakeRange(1, 7) : u == WEEK_OF_YEAR ? NSMakeRange(1, 53) : NSMakeRange(1, 10000); } - (NSRange)minimumRangeOfUnit:(NSUInteger)u { return u == DAY ? NSMakeRange(1, 28) : [self maximumRangeOfUnit:u]; }
- (NSRange)rangeOfUnit:(NSUInteger)u inUnit:(NSUInteger)l forDate:(NSDate *)d { if (u == DAY && (l == MONTH || l == YEAR)) { NSDate *s; double t; [self rangeOfUnit:l startDate:&s interval:&t forDate:d]; return NSMakeRange(1, (NSUInteger)round(t / 86400)); } return [self maximumRangeOfUnit:u]; }
- (NSUInteger)ordinalityOfUnit:(NSUInteger)u inUnit:(NSUInteger)l forDate:(NSDate *)d { if (u == DAY && l == YEAR) return (NSUInteger)([d timeIntervalSinceDate:[self startOfUnit:YEAR ofDate:d]] / 86400) + 1; if (u == DAY && l == ERA) return (NSUInteger)(floor((d.timeIntervalSince1970 + _timeZone.secondsFromGMT) / 86400) + 719163); return [self component:u fromDate:d]; }
- (NSInteger)compareDate:(NSDate *)a toDate:(NSDate *)b toUnitGranularity:(NSUInteger)u { double x = [[self startOfUnit:u ofDate:a] timeIntervalSinceDate:[self startOfUnit:u ofDate:b]]; return x < 0 ? -1 : x > 0; } - (BOOL)isDate:(NSDate *)a equalToDate:(NSDate *)b toUnitGranularity:(NSUInteger)u { return ![self compareDate:a toDate:b toUnitGranularity:u]; } - (BOOL)isDate:(NSDate *)a inSameDayAsDate:(NSDate *)b { return [self isDate:a equalToDate:b toUnitGranularity:DAY]; }
- (BOOL)isDateInToday:(NSDate *)d { return [self isDate:d inSameDayAsDate:[NSDate date]]; } - (BOOL)isDateInYesterday:(NSDate *)d { return [self isDate:d inSameDayAsDate:[self dateByAddingUnit:DAY value:-1 toDate:[NSDate date] options:0]]; } - (BOOL)isDateInTomorrow:(NSDate *)d { return [self isDate:d inSameDayAsDate:[self dateByAddingUnit:DAY value:1 toDate:[NSDate date] options:0]]; } - (BOOL)isDateInWeekend:(NSDate *)d { NSInteger w = [self component:WEEKDAY fromDate:d]; return w == 1 || w == 7; }
- (NSDate *)dateBySettingHour:(NSInteger)h minute:(NSInteger)m second:(NSInteger)s ofDate:(NSDate *)d options:(NSUInteger)o { NSDateComponents *c = [self components:YEAR | MONTH | DAY fromDate:d]; c.hour = h; c.minute = m; c.second = s; return [self dateFromComponents:c]; } - (BOOL)date:(NSDate *)d matchesComponents:(NSDateComponents *)c { for (int i = 0; i < 8; i++) { NSInteger v = [c valueForComponent:order[i]]; if (v != UNDEFINED && v != [self component:order[i] fromDate:d]) return NO; } return YES; }
- (NSDate *)nextDateAfterDate:(NSDate *)d matchingComponents:(NSDateComponents *)c options:(NSUInteger)o { NSUInteger step = c.month != UNDEFINED || c.day != UNDEFINED || c.weekday != UNDEFINED || c.hour != UNDEFINED ? DAY : HOUR; NSDate *day = [self startOfUnit:step ofDate:d]; for (int i = 0; i < 800; i++) { NSDateComponents *x = [self components:YEAR | MONTH | DAY | HOUR | WEEKDAY fromDate:day]; if ((c.month == UNDEFINED || c.month == x.month) && (c.day == UNDEFINED || c.day == x.day) && (c.weekday == UNDEFINED || c.weekday == x.weekday)) { x.hour = c.hour == UNDEFINED ? (step == HOUR ? x.hour : 0) : c.hour; x.minute = SET(c.minute); x.second = SET(c.second); NSDate *r = [self dateFromComponents:x]; if ([r timeIntervalSinceDate:d] > 0) return r; } day = [self dateByAddingUnit:step value:1 toDate:day options:0]; } return nil; }
static NSArray *const *names(void) { static NSArray *n[4]; if (!n[0]) { n[0] = @[@"January", @"February", @"March", @"April", @"May", @"June", @"July", @"August", @"September", @"October", @"November", @"December"]; n[1] = @[@"Jan", @"Feb", @"Mar", @"Apr", @"May", @"Jun", @"Jul", @"Aug", @"Sep", @"Oct", @"Nov", @"Dec"]; n[2] = @[@"Sunday", @"Monday", @"Tuesday", @"Wednesday", @"Thursday", @"Friday", @"Saturday"]; n[3] = @[@"Sun", @"Mon", @"Tue", @"Wed", @"Thu", @"Fri", @"Sat"]; } return n; }
- (NSArray *)monthSymbols { return names()[0]; } - (NSArray *)shortMonthSymbols { return names()[1]; } - (NSArray *)standaloneMonthSymbols { return names()[0]; } - (NSArray *)shortStandaloneMonthSymbols { return names()[1]; } - (NSArray *)weekdaySymbols { return names()[2]; } - (NSArray *)shortWeekdaySymbols { return names()[3]; } - (NSArray *)standaloneWeekdaySymbols { return names()[2]; } - (NSArray *)shortStandaloneWeekdaySymbols { return names()[3]; } - (NSArray *)veryShortWeekdaySymbols { return @[@"S", @"M", @"T", @"W", @"T", @"F", @"S"]; } - (NSString *)AMSymbol { return @"AM"; } - (NSString *)PMSymbol { return @"PM"; } - (NSArray *)eraSymbols { return @[@"BC", @"AD"]; }
@end

/// Replaces the class of the same name in 64-bit apps.
@implementation NSDateFormatter { NSString *_format; NSTimeZone *_zone; NSCalendar *_calendar; id _locale; NSUInteger _dateStyle, _timeStyle; BOOL _lenient; }
- (instancetype)init { if ((self = [super init])) { _zone = [NSTimeZone localTimeZone]; _calendar = [NSCalendar currentCalendar]; } return self; }
- (void)setDateFormat:(NSString *)f { _format = [f copy]; } - (NSTimeZone *)timeZone { return _zone; } - (void)setTimeZone:(NSTimeZone *)z { _zone = z ?: [NSTimeZone localTimeZone]; } - (id)locale { return _locale; } - (void)setLocale:(id)l { _locale = l; } - (id)calendar { return _calendar; } - (void)setCalendar:(NSCalendar *)c { _calendar = c ?: [NSCalendar currentCalendar]; } - (NSUInteger)dateStyle { return _dateStyle; } - (void)setDateStyle:(NSUInteger)s { _dateStyle = s; _format = nil; } - (NSUInteger)timeStyle { return _timeStyle; } - (void)setTimeStyle:(NSUInteger)s { _timeStyle = s; _format = nil; } - (BOOL)isLenient { return _lenient; } - (void)setLenient:(BOOL)l { _lenient = l; } - (void)setLocalizedDateFormatFromTemplate:(NSString *)t { _format = [NSDateFormatter dateFormatFromTemplate:t options:0 locale:_locale]; } - (void)setDoesRelativeDateFormatting:(BOOL)b {} - (void)setFormatterBehavior:(NSUInteger)b {} - (void)setDefaultDate:(NSDate *)d {} - (void)setAMSymbol:(NSString *)s {} - (void)setPMSymbol:(NSString *)s {}
+ (NSString *)dateFormatFromTemplate:(NSString *)t options:(NSUInteger)o locale:(id)l {
	// The template says what is wanted, in any order.
	int count[128] = {0}; NSUInteger n = t.length; for (NSUInteger i = 0; i < n; i++) { unsigned short c = [t characterAtIndex:i]; if (c == 'L') c = 'M'; if (c == 'j' || c == 'K') c = 'h'; if (c == 'k') c = 'H'; if (c == 'c' || c == 'e') c = 'E'; if (c == 'u' || c == 'Y') c = 'y'; if (c < 128) count[c]++; }
	NSMutableString *s = [NSMutableString string]; void (^add)(char, int, NSString *) = ^(char c, int k, NSString *before) { if (!k) return; if (s.length) [s appendString:before]; for (int i = 0; i < k; i++) [s appendFormat:@"%c", c]; };
	BOOL text = count['M'] > 2; add('E', count['E'], @""); add('M', count['M'], @", "); add('d', count['d'], text || (count['E'] && !count['M']) ? @" " : @"/"); add('y', count['y'] == 2 ? 2 : count['y'] ? 1 : 0, text ? count['d'] ? @", " : @" " : @"/");
	add('H', count['H'], @", "); add('h', count['h'], @", "); add('m', count['m'] ? (count['H'] || count['h'] || count['m'] > 1 ? 2 : 1) : 0, count['H'] || count['h'] ? @":" : @", "); add('s', count['s'] ? 2 : 0, @":"); add('S', count['S'], @"."); if (count['h']) add('a', 1, @" "); add('z', count['z'], @" "); return s;
} + (NSString *)localizedStringFromDate:(NSDate *)d dateStyle:(NSUInteger)a timeStyle:(NSUInteger)b { NSDateFormatter *f = [self new]; [f setDateStyle:a]; [f setTimeStyle:b]; return [f stringFromDate:d]; }
- (NSString *)dateFormat { if (_format) return _format; static NSString *const dates[] = {@"", @"M/d/yy", @"MMM d, y", @"MMMM d, y", @"EEEE, MMMM d, y"}, *const times[] = {@"", @"h:mm a", @"h:mm:ss a", @"h:mm:ss a z", @"h:mm:ss a zzzz"}; NSString *a = dates[MIN(_dateStyle, 4)], *b = times[MIN(_timeStyle, 4)]; return !a.length ? b : !b.length ? a : [[a stringByAppendingString:_dateStyle > 2 ? @" 'at' " : @", "] stringByAppendingString:b]; }
- (NSArray *)monthSymbols { return names()[0]; } - (NSArray *)shortMonthSymbols { return names()[1]; } - (NSArray *)weekdaySymbols { return names()[2]; } - (NSArray *)shortWeekdaySymbols { return names()[3]; } - (NSArray *)standaloneMonthSymbols { return names()[0]; } - (NSArray *)shortStandaloneMonthSymbols { return names()[1]; } - (NSArray *)standaloneWeekdaySymbols { return names()[2]; } - (NSArray *)shortStandaloneWeekdaySymbols { return names()[3]; } - (NSArray *)veryShortWeekdaySymbols { return @[@"S", @"M", @"T", @"W", @"T", @"F", @"S"]; } - (NSArray *)veryShortStandaloneWeekdaySymbols { return self.veryShortWeekdaySymbols; } - (NSArray *)eraSymbols { return @[@"BC", @"AD"]; } - (NSArray *)longEraSymbols { return @[@"Before Christ", @"Anno Domini"]; } - (NSString *)AMSymbol { return @"AM"; } - (NSString *)PMSymbol { return @"PM"; }
static NSString *zoneName(NSInteger s, BOOL colon, BOOL z) { if (!s && z) return @"Z"; NSInteger m = labs(s) / 60; return [NSString stringWithFormat:colon ? @"%c%02d:%02d" : @"%c%02d%02d", s < 0 ? '-' : '+', (int)(m / 60), (int)(m % 60)]; }
- (NSString *)stringFromDate:(NSDate *)date {
	if (!date) return nil; NSCalendar *c = [_calendar copy]; c.timeZone = _zone; NSDateComponents *x = [c components:0xffff fromDate:date]; NSString *f = [self dateFormat]; NSMutableString *out = [NSMutableString string]; NSUInteger n = f.length;
	for (NSUInteger i = 0; i < n;) {
		unsigned short k = [f characterAtIndex:i]; if (k == '\'') { i++; if (i < n && [f characterAtIndex:i] == '\'') { [out appendString:@"'"]; i++; continue; } while (i < n) { unsigned short q = [f characterAtIndex:i++]; if (q == '\'') { if (i < n && [f characterAtIndex:i] == '\'') i++; else break; } [out appendString:[NSString stringWithCharacters:&q length:1]]; } continue; }
		int w = 1; while (i + w < n && [f characterAtIndex:i + w] == k) w++; i += w; long v = 0; NSString *s = nil;
		switch (k) {
			case 'y': case 'Y': case 'u': v = w == 2 ? x.year % 100 : x.year; break; case 'M': case 'L': if (w > 2) s = w == 5 ? [names()[0][x.month - 1] substringToIndex:1] : names()[w == 3][x.month - 1]; v = x.month; break;
			case 'd': v = x.day; break; case 'E': case 'c': case 'e': s = w > 4 ? [names()[2][x.weekday - 1] substringToIndex:1] : names()[w == 4 ? 2 : 3][x.weekday - 1]; break; case 'H': v = x.hour; break; case 'k': v = x.hour ?: 24; break; case 'h': v = x.hour % 12 ?: 12; break; case 'K': v = x.hour % 12; break;
			case 'm': v = x.minute; break; case 's': v = x.second; break; case 'S': v = x.nanosecond; for (int j = w; j < 9; j++) v /= 10; break; case 'a': s = x.hour < 12 ? @"AM" : @"PM"; break; case 'G': s = @"AD"; break; case 'D': v = [c ordinalityOfUnit:DAY inUnit:YEAR forDate:date]; break; case 'w': v = x.weekOfYear; break; case 'W': v = x.weekOfMonth; break; case 'Q': case 'q': v = x.quarter; break;
			case 'Z': s = zoneName(_zone.secondsFromGMT, w > 4, w > 4); break; case 'X': s = zoneName(_zone.secondsFromGMT, w > 2, YES); break; case 'x': s = zoneName(_zone.secondsFromGMT, w > 2, NO); break; case 'z': case 'V': case 'v': case 'O': s = _zone.name; break;
			default: { unsigned short run[32]; for (int j = 0; j < MIN(w, 32); j++) run[j] = k; s = [NSString stringWithCharacters:run length:MIN(w, 32)]; }
		}
		[out appendString:s ?: [NSString stringWithFormat:@"%0*ld", w, v]];
	}
	return out;
}
- (NSDate *)dateFromString:(NSString *)t {
	if (!t) return nil; NSString *f = [self dateFormat]; NSDateComponents *x = [NSDateComponents new]; const char *p = t.UTF8String; NSUInteger n = f.length; BOOL pm = NO, half = NO; NSInteger offset = _zone.secondsFromGMT; x.year = 2000;
	for (NSUInteger i = 0; i < n;) {
		unsigned short k = [f characterAtIndex:i]; if (k == '\'') { i++; while (i < n && [f characterAtIndex:i] != '\'') if (*p++ != (char)[f characterAtIndex:i++]) return nil; i++; continue; }
		int w = 1; while (i + w < n && [f characterAtIndex:i + w] == k) w++; i += w; BOOL letter = (k | 32) >= 'a' && (k | 32) <= 'z';
		if (!letter) { for (int j = 0; j < w; j++) { if (k == ' ' && *p == ' ') { p++; continue; } if ((unsigned char)*p != k) return nil; p++; } continue; }
		if (((k == 'M' || k == 'L') && w > 2) || k == 'E') { NSArray *list = names()[k == 'E' ? (w == 4 ? 2 : 3) : w == 3]; BOOL found = NO; for (NSUInteger j = 0; j < list.count && !found; j++) { const char *s = [list[j] UTF8String]; size_t l = strlen(s); if (!strncmp(p, s, l)) { p += l; found = YES; if (k != 'E') x.month = j + 1; } } if (!found) return nil; continue; }
		if (k == 'a') { if ((*p | 32) != 'a' && (*p | 32) != 'p') return nil; pm = (*p | 32) == 'p'; half = YES; p += 2; continue; }
		if (k == 'Z' || k == 'X' || k == 'x' || k == 'z') { if (*p == 'Z') { offset = 0; p++; continue; } if (!strncmp(p, "GMT", 3) || !strncmp(p, "UTC", 3)) { p += 3; offset = 0; } if (*p != '+' && *p != '-') continue; int sign = *p++ == '-' ? -1 : 1, d[4] = {0}; for (int j = 0; j < 4 && ((*p >= '0' && *p <= '9') || *p == ':'); p++) if (*p != ':') d[j++] = *p - '0'; offset = sign * ((d[0] * 10 + d[1]) * 3600 + (d[2] * 10 + d[3]) * 60); continue; }
		// Numbers next to each other have a fixed length.
		BOOL joined = i < n && ({ unsigned short q = [f characterAtIndex:i]; (q | 32) >= 'a' && (q | 32) <= 'z'; }); int limit = joined || k == 'S' ? w : 10, count = 0; long v = 0; while (count < limit && *p >= '0' && *p <= '9') { v = v * 10 + *p++ - '0'; count++; } if (!count) return nil;
		switch (k) { case 'y': case 'u': case 'Y': x.year = w == 2 && count < 3 ? v + (v < 70 ? 2000 : 1900) : v; break; case 'M': case 'L': if (v < 1 || v > 12) return nil; x.month = v; break; case 'd': if (v < 1 || v > 31) return nil; x.day = v; break; case 'H': case 'k': if (v > 24) return nil; x.hour = v % 24; break; case 'h': case 'K': x.hour = v % 12; half = YES; break; case 'm': if (v > 59) return nil; x.minute = v; break; case 's': if (v > 60) return nil; x.second = v; break; case 'S': for (int j = count; j < 9; j++) v *= 10; x.nanosecond = v; while (*p >= '0' && *p <= '9') p++; break; }
	}
	if (*p) return nil; if (half && pm) x.hour = SET(x.hour) + 12; x.timeZone = [NSTimeZone timeZoneForSecondsFromGMT:offset]; return [_calendar dateFromComponents:x];
}
- (id)copyWithZone:(void *)z { NSDateFormatter *f = [NSDateFormatter new]; f->_format = _format; f->_zone = _zone; f->_calendar = _calendar; f->_locale = _locale; f->_dateStyle = _dateStyle; f->_timeStyle = _timeStyle; return f; }
@end
@interface NSISO8601DateFormatter : NSObject
@property NSUInteger formatOptions; @property(copy) NSTimeZone *timeZone;
@end
@implementation NSISO8601DateFormatter
- (instancetype)init { if ((self = [super init])) { _formatOptions = 1907; _timeZone = [NSTimeZone timeZoneForSecondsFromGMT:0]; } return self; }
- (NSDateFormatter *)_formatter:(BOOL)fraction { NSDateFormatter *f = [NSDateFormatter new]; f.timeZone = _timeZone; NSUInteger o = _formatOptions; NSMutableString *s = [NSMutableString string]; if (o & 1) [s appendString:@"yyyy"]; if (o & 2) [s appendString:o & 256 ? @"-MM" : @"MM"]; if (o & 16) [s appendString:o & 256 ? @"-dd" : @"dd"]; if (o & 32) { [s appendString:o & 128 ? @" " : @"'T'"]; [s appendString:o & 512 ? @"HH:mm:ss" : @"HHmmss"]; if (fraction) [s appendString:@".SSS"]; } if (o & 64) [s appendString:o & 1024 ? @"ZZZZZ" : @"X"]; [f setDateFormat:s]; return f; }
- (NSString *)stringFromDate:(NSDate *)d { return [[self _formatter:(_formatOptions & 2048) != 0] stringFromDate:d]; } - (NSDate *)dateFromString:(NSString *)s { return [[self _formatter:(_formatOptions & 2048) != 0] dateFromString:s]; }
@end
@interface NSDateInterval : NSObject
@property(readonly) NSDate *startDate; @property(readonly) double duration;
@end
@implementation NSDateInterval
- (instancetype)initWithStartDate:(NSDate *)s duration:(double)d { if ((self = [super init])) { _startDate = s; _duration = d; } return self; } - (instancetype)initWithStartDate:(NSDate *)s endDate:(NSDate *)e { return [self initWithStartDate:s duration:[e timeIntervalSinceDate:s]]; } - (NSDate *)endDate { return [NSDate dateWithTimeIntervalSince1970:_startDate.timeIntervalSince1970 + _duration]; } - (BOOL)containsDate:(NSDate *)d { double t = [d timeIntervalSinceDate:_startDate]; return t >= 0 && t <= _duration; }
@end
@implementation NSDate (IPDates2)
- (NSDate *)dateByAddingTimeInterval:(double)t { return [NSDate dateWithTimeIntervalSinceReferenceDate:self.timeIntervalSinceReferenceDate + t]; } - (BOOL)isEqualToDate:(NSDate *)d { return d && self.timeIntervalSinceReferenceDate == d.timeIntervalSinceReferenceDate; } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[NSDate class]] && [self isEqualToDate:o]; } - (NSUInteger)hash { return (NSUInteger)(long)self.timeIntervalSinceReferenceDate; } - (NSDate *)earlierDate:(NSDate *)d { return [self timeIntervalSinceDate:d] <= 0 ? self : d; } - (NSDate *)laterDate:(NSDate *)d { return [self timeIntervalSinceDate:d] >= 0 ? self : d; } - (NSString *)descriptionWithLocale:(id)l { return self.description; }
@end

// === Numbers ===
@interface NSNumberFormatter : NSObject
@property NSUInteger numberStyle, minimumFractionDigits, maximumFractionDigits, minimumIntegerDigits, maximumIntegerDigits, groupingSize, roundingMode, minimumSignificantDigits, maximumSignificantDigits, formatterBehavior; @property BOOL usesGroupingSeparator, usesSignificantDigits, allowsFloats, generatesDecimalNumbers, lenient; @property(copy) NSString *groupingSeparator, *decimalSeparator, *currencySymbol, *currencyCode, *positivePrefix, *positiveSuffix, *negativePrefix, *negativeSuffix, *percentSymbol, *nilSymbol, *positiveFormat, *negativeFormat, *zeroSymbol, *plusSign, *minusSign, *internationalCurrencySymbol, *currencyDecimalSeparator, *currencyGroupingSeparator, *notANumberSymbol, *positiveInfinitySymbol, *negativeInfinitySymbol, *perMillSymbol, *exponentSymbol, *paddingCharacter; @property NSUInteger secondaryGroupingSize, formatWidth; @property(retain) id locale; @property(retain) NSNumber *multiplier, *roundingIncrement, *minimum, *maximum;
@end
@interface NSLocale : NSObject
+ (NSLocale *)currentLocale; - (NSString *)decimalSeparator; - (NSString *)groupingSeparator; - (NSString *)currencySymbol; - (NSString *)currencyCode; - (int)_ip_currencyDigits;
@end
@implementation NSNumberFormatter
@synthesize positiveFormat = _positiveFormat, negativeFormat = _negativeFormat, locale = _locale;
- (void)setLocale:(NSLocale *)l { _locale = l ?: [NSLocale currentLocale]; _groupingSeparator = _currencyGroupingSeparator = [_locale groupingSeparator]; _decimalSeparator = _currencyDecimalSeparator = [_locale decimalSeparator]; _currencySymbol = [_locale currencySymbol]; _currencyCode = [_locale currencyCode]; self.numberStyle = _style; }
- (NSString *)positiveFormat { if (_positiveFormat) return _positiveFormat; NSMutableString *f = [NSMutableString string]; [f appendString:_usesGroupingSeparator || _style == 3 ? @"#,##0" : @"0"]; if (_maximumFractionDigits) [f appendString:@"."]; for (NSUInteger i = 0; i < _maximumFractionDigits && i < 20; i++) [f appendString:i < _minimumFractionDigits ? @"0" : @"#"]; return _style == 2 ? [@"¤" stringByAppendingString:f] : _style == 3 ? [f stringByAppendingString:@"%"] : f; }
- (NSString *)negativeFormat { return _negativeFormat ?: [@"-" stringByAppendingString:self.positiveFormat]; }
- (instancetype)init { if ((self = [super init])) { _plusSign = @"+"; _notANumberSymbol = @"NaN"; _positiveInfinitySymbol = @"+∞"; _negativeInfinitySymbol = @"-∞"; _perMillSymbol = @"‰"; _exponentSymbol = @"E"; self.locale = nil; _percentSymbol = @"%"; _minusSign = @"-"; _groupingSize = 3; _minimumIntegerDigits = 1; _allowsFloats = YES; } return self; }
@synthesize numberStyle = _style;
- (void)setNumberStyle:(NSUInteger)s { _style = s; _usesGroupingSeparator = s == 1 || s == 2; int money = [_locale _ip_currencyDigits]; _maximumFractionDigits = s == 1 ? 3 : s == 2 ? money : s == 4 ? 6 : 0; _minimumFractionDigits = s == 2 ? money : 0; }
+ (NSString *)localizedStringFromNumber:(NSNumber *)n numberStyle:(NSUInteger)s { NSNumberFormatter *f = [self new]; f.numberStyle = s; return [f stringFromNumber:n]; }
- (NSString *)stringFromNumber:(NSNumber *)number {
	if (!number) return _nilSymbol ?: @""; double v = number.doubleValue; if (v != v) return @"NaN"; if (_style == 4) return [NSString stringWithFormat:@"%gE0", v]; if (_style == 3) v *= 100; if (_multiplier) v *= _multiplier.doubleValue; BOOL negative = v < 0; if (negative) v = -v;
	double scale = pow(10, _maximumFractionDigits); if (_roundingMode == 2 || _roundingMode == 1) v = floor(v * scale + 1e-9) / scale; else if (_roundingMode == 0) v = ceil(v * scale - 1e-9) / scale;
	const char *digits = [NSString stringWithFormat:@"%.*f", (int)_maximumFractionDigits, v].UTF8String; int whole = 0, n = strlen(digits); while (digits[whole] && digits[whole] != '.') whole++; while (n > whole + 1 + (int)_minimumFractionDigits && digits[n - 1] == '0') n--; if (n <= whole + 1) n = whole;
	NSMutableString *s = [NSMutableString string]; for (int i = whole; i < (int)_minimumIntegerDigits; i++) [s appendString:@"0"]; for (int i = 0; i < whole; i++) { if (i && _usesGroupingSeparator && _groupingSize && (whole - i) % _groupingSize == 0) [s appendString:_groupingSeparator]; [s appendFormat:@"%c", digits[i]]; } if (n > whole) { [s appendString:_decimalSeparator]; for (int i = whole + 1; i < n; i++) [s appendFormat:@"%c", digits[i]]; }
	NSString *prefix = negative ? (_negativePrefix ?: @"-") : (_positivePrefix ?: @""), *suffix = (negative ? _negativeSuffix : _positiveSuffix) ?: _style == 3 ? _percentSymbol : @""; if (_style == 2) prefix = [prefix stringByAppendingString:_currencySymbol]; return [[prefix stringByAppendingString:s] stringByAppendingString:suffix];
}
- (NSNumber *)numberFromString:(NSString *)s { if (!s.length) return nil; s = [s stringByReplacingOccurrencesOfString:_groupingSeparator withString:@""]; if (![_decimalSeparator isEqual:@"."]) s = [s stringByReplacingOccurrencesOfString:_decimalSeparator withString:@"."]; const char *p = s.UTF8String; BOOL point = NO, any = NO; for (const char *c = p + (*p == '-' || *p == '+'); *c; c++) { if (*c == '.' && !point) point = YES; else if (*c >= '0' && *c <= '9') any = YES; else return nil; } if (!any) return nil; if (_generatesDecimalNumbers) return [NSClassFromString(@"NSDecimalNumber") performSelector:@selector(decimalNumberWithString:) withObject:s]; return point ? @(s.doubleValue) : @(s.integerValue); }
- (NSString *)stringForObjectValue:(id)o { return [o isKindOfClass:[NSNumber class]] ? [self stringFromNumber:o] : nil; } - (id)copyWithZone:(void *)z { NSNumberFormatter *f = [NSNumberFormatter new]; f.numberStyle = _style; f.minimumFractionDigits = _minimumFractionDigits; f.maximumFractionDigits = _maximumFractionDigits; f.usesGroupingSeparator = _usesGroupingSeparator; f.groupingSeparator = _groupingSeparator; f.decimalSeparator = _decimalSeparator; f.currencySymbol = _currencySymbol; return f; }
@end
@implementation NSValue (IPDates)
- (void)getValue:(void *)b size:(NSUInteger)n { [self getValue:b]; } - (id)nonretainedObjectValue { return (__bridge id)[self pointerValue]; } + (instancetype)valueWithNonretainedObject:(id)o { return [self valueWithPointer:(__bridge void *)o]; }
@end
@interface _IPRangeValue : NSValue { @public NSRange _range; }
@end
@implementation _IPRangeValue
+ (instancetype)allocWithZone:(void *)z { return class_createInstance(self, 0); } - (NSRange)rangeValue { return _range; } - (const char *)objCType { return "{_NSRange=QQ}"; } - (void)getValue:(void *)b { *(NSRange *)b = _range; } - (BOOL)isEqual:(id)o { return [o isKindOfClass:[_IPRangeValue class]] && ((_IPRangeValue *)o)->_range.location == _range.location && ((_IPRangeValue *)o)->_range.length == _range.length; } - (NSUInteger)hash { return _range.location * 31 + _range.length; } - (void)dealloc {}
@end
@implementation NSValue (IPRanges)
+ (NSValue *)valueWithRange:(NSRange)r { _IPRangeValue *v = [_IPRangeValue alloc]; v->_range = r; return v; }
@end
