/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Objects with exact decimal numbers. The math is in Decimal.c.
#import "internal.h"
typedef struct { signed exponent : 8; unsigned length : 4, negative : 1, compact : 1, reserved : 18; unsigned short mantissa[8]; } NSDecimal;
#define MATH(name) NSUInteger name(NSDecimal *, const NSDecimal *, const NSDecimal *, NSUInteger);
MATH(NSDecimalAdd) MATH(NSDecimalSubtract) MATH(NSDecimalMultiply) MATH(NSDecimalDivide) NSUInteger NSDecimalPower(NSDecimal *, const NSDecimal *, NSUInteger, NSUInteger); NSUInteger NSDecimalMultiplyByPowerOf10(NSDecimal *, const NSDecimal *, short, NSUInteger); void NSDecimalRound(NSDecimal *, const NSDecimal *, NSInteger, NSUInteger); NSInteger NSDecimalCompare(const NSDecimal *, const NSDecimal *);
int _ipain_decimal_text(const NSDecimal *, char *); int _ipain_decimal_parse(const char *, NSDecimal *); double strtod(const char *, char **); int snprintf(char *, size_t, const char *, ...); unsigned long long strtoull(const char *, char **, int); long long strtoll(const char *, char **, int);
@interface NSLocale : NSObject
- (NSString *)decimalSeparator;
@end
enum { NoScale = 0x7fff };
static BOOL isNaN(const NSDecimal *d) { return !d->length && d->negative; }
static double toDouble(const NSDecimal *d) { char t[180]; _ipain_decimal_text(d, t); return isNaN(d) ? __builtin_nan("") : strtod(t, NULL); }
static NSDecimal fromDouble(double v) { NSDecimal d; char t[40]; for (int digits = 15; digits <= 17; digits++) { snprintf(t, sizeof t, "%.*g", digits, v); if (strtod(t, NULL) == v) break; } if (v != v) _ipain_decimal_parse("", &d); else _ipain_decimal_parse(t, &d); return d; }
static NSDecimal fromString(NSString *s, id locale) { NSDecimal d; NSString *point = [locale isKindOfClass:[NSDictionary class]] ? locale[@"NSDecimalSeparator"] : [locale respondsToSelector:@selector(decimalSeparator)] ? [locale decimalSeparator] : nil; if (point.length && ![point isEqual:@"."]) s = [s stringByReplacingOccurrencesOfString:point withString:@"."]; _ipain_decimal_parse(s.UTF8String ?: "", &d); return d; }
NSString *NSDecimalString(const NSDecimal *d, id locale) { char t[180]; _ipain_decimal_text(d, t); NSString *s = [NSString stringWithUTF8String:t], *point = [locale isKindOfClass:[NSDictionary class]] ? locale[@"NSDecimalSeparator"] : [locale respondsToSelector:@selector(decimalSeparator)] ? [locale decimalSeparator] : nil; return point.length && ![point isEqual:@"."] ? [s stringByReplacingOccurrencesOfString:@"." withString:point] : s; }

@interface NSDecimalNumberHandler : NSObject
- (NSUInteger)roundingMode; - (short)scale;
@end
@implementation NSDecimalNumberHandler { NSUInteger _mode; short _scale; BOOL _raises[5]; }
+ (id)defaultDecimalNumberHandler { static id h; if (!h) h = [[self alloc] initWithRoundingMode:0 scale:NoScale raiseOnExactness:NO raiseOnOverflow:YES raiseOnUnderflow:YES raiseOnDivideByZero:YES]; return h; } - (instancetype)init { return [self initWithRoundingMode:0 scale:NoScale raiseOnExactness:NO raiseOnOverflow:YES raiseOnUnderflow:YES raiseOnDivideByZero:YES]; }
- (instancetype)initWithRoundingMode:(NSUInteger)m scale:(short)s raiseOnExactness:(BOOL)a raiseOnOverflow:(BOOL)b raiseOnUnderflow:(BOOL)c raiseOnDivideByZero:(BOOL)d { if ((self = [super init])) { _mode = m; _scale = s; _raises[1] = a; _raises[2] = c; _raises[3] = b; _raises[4] = d; } return self; }
+ (id)decimalNumberHandlerWithRoundingMode:(NSUInteger)m scale:(short)s raiseOnExactness:(BOOL)a raiseOnOverflow:(BOOL)b raiseOnUnderflow:(BOOL)c raiseOnDivideByZero:(BOOL)d { return [[self alloc] initWithRoundingMode:m scale:s raiseOnExactness:a raiseOnOverflow:b raiseOnUnderflow:c raiseOnDivideByZero:d]; }
- (NSUInteger)roundingMode { return _mode; } - (short)scale { return _scale; }
- (id)exceptionDuringOperation:(SEL)s error:(NSUInteger)e leftOperand:(id)l rightOperand:(id)r { static NSString *const names[] = {nil, @"NSDecimalNumberExactnessException", @"NSDecimalNumberUnderflowException", @"NSDecimalNumberOverflowException", @"NSDecimalNumberDivideByZeroException"}; if (e && e < 5 && _raises[e]) [[NSException exceptionWithName:names[e] reason:names[e] userInfo:nil] raise]; return nil; }
@end

@interface NSDecimalNumber : NSNumber
- (instancetype)initWithDecimal:(NSDecimal)d; - (NSDecimal)decimalValue;
@end
@interface NSNumber (IPDecimal)
- (NSDecimal)decimalValue; - (instancetype)initWithDouble:(double)d; - (const char *)objCType;
@end
static id defaultBehavior;
static NSDecimalNumber *make(NSDecimal d) { return [[NSDecimalNumber alloc] initWithDecimal:d]; }
static NSDecimalNumber *finish(SEL s, NSUInteger error, NSDecimal d, id behavior, id l, id r) {
	id b = behavior ?: defaultBehavior ?: [NSDecimalNumberHandler defaultDecimalNumberHandler];
	if (error) { id other = [b exceptionDuringOperation:s error:error leftOperand:l rightOperand:r]; if (other) return other; }
	if ([(NSDecimalNumberHandler *)b scale] != NoScale) NSDecimalRound(&d, &d, [(NSDecimalNumberHandler *)b scale], [b roundingMode]); return make(d);
}
@implementation NSDecimalNumber { NSDecimal _decimal; }
- (instancetype)initWithDecimal:(NSDecimal)d { if ((self = [super initWithDouble:toDouble(&d)])) _decimal = d; return self; } - (NSDecimal)decimalValue { return _decimal; }
- (instancetype)initWithString:(NSString *)s { return [self initWithDecimal:fromString(s, nil)]; } - (instancetype)initWithString:(NSString *)s locale:(id)l { return [self initWithDecimal:fromString(s, l)]; }
- (instancetype)initWithMantissa:(unsigned long long)m exponent:(short)e isNegative:(BOOL)n { char t[60]; NSDecimal d; snprintf(t, sizeof t, "%s%llue%d", n ? "-" : "", m, e); _ipain_decimal_parse(t, &d); return [self initWithDecimal:d]; }
#define WHOLE(name, T, format, cast) - (instancetype)name:(T)v { char t[40]; NSDecimal d; snprintf(t, sizeof t, format, (cast)v); _ipain_decimal_parse(t, &d); return [self initWithDecimal:d]; }
WHOLE(initWithInt, int, "%lld", long long) WHOLE(initWithInteger, NSInteger, "%lld", long long) WHOLE(initWithLong, long, "%lld", long long) WHOLE(initWithLongLong, long long, "%lld", long long) WHOLE(initWithShort, short, "%lld", long long) WHOLE(initWithChar, char, "%lld", long long) WHOLE(initWithBool, BOOL, "%lld", long long)
WHOLE(initWithUnsignedInt, unsigned, "%llu", unsigned long long) WHOLE(initWithUnsignedInteger, NSUInteger, "%llu", unsigned long long) WHOLE(initWithUnsignedLong, unsigned long, "%llu", unsigned long long) WHOLE(initWithUnsignedLongLong, unsigned long long, "%llu", unsigned long long) WHOLE(initWithUnsignedShort, unsigned short, "%llu", unsigned long long)
- (instancetype)initWithDouble:(double)v { return [self initWithDecimal:fromDouble(v)]; } - (instancetype)initWithFloat:(float)v { char t[40]; NSDecimal d; snprintf(t, sizeof t, "%.7g", v); _ipain_decimal_parse(v == v ? t : "", &d); return [self initWithDecimal:d]; }
#define NUMBER(name, init, T) + (id)name:(T)v { return [[self alloc] init:v]; }
NUMBER(numberWithInt, initWithInt, int) NUMBER(numberWithInteger, initWithInteger, NSInteger) NUMBER(numberWithLong, initWithLong, long) NUMBER(numberWithLongLong, initWithLongLong, long long) NUMBER(numberWithShort, initWithShort, short) NUMBER(numberWithBool, initWithBool, BOOL) NUMBER(numberWithUnsignedInt, initWithUnsignedInt, unsigned) NUMBER(numberWithUnsignedInteger, initWithUnsignedInteger, NSUInteger) NUMBER(numberWithUnsignedLong, initWithUnsignedLong, unsigned long) NUMBER(numberWithUnsignedLongLong, initWithUnsignedLongLong, unsigned long long) NUMBER(numberWithDouble, initWithDouble, double) NUMBER(numberWithFloat, initWithFloat, float)
+ (id)decimalNumberWithDecimal:(NSDecimal)d { return [[self alloc] initWithDecimal:d]; } + (id)decimalNumberWithString:(NSString *)s { return [[self alloc] initWithString:s]; } + (id)decimalNumberWithString:(NSString *)s locale:(id)l { return [[self alloc] initWithString:s locale:l]; } + (id)decimalNumberWithMantissa:(unsigned long long)m exponent:(short)e isNegative:(BOOL)n { return [[self alloc] initWithMantissa:m exponent:e isNegative:n]; }
+ (id)zero { return [self decimalNumberWithString:@"0"]; } + (id)one { return [self decimalNumberWithString:@"1"]; } + (id)notANumber { return [self decimalNumberWithString:@""]; } + (id)maximumDecimalNumber { return [self decimalNumberWithString:@"340282366920938463463374607431768211455e127"]; } + (id)minimumDecimalNumber { return [self decimalNumberWithString:@"-340282366920938463463374607431768211455e127"]; }
+ (id)defaultBehavior { return defaultBehavior ?: [NSDecimalNumberHandler defaultDecimalNumberHandler]; } + (void)setDefaultBehavior:(id)b { defaultBehavior = b; }
- (NSString *)descriptionWithLocale:(id)l { return NSDecimalString(&_decimal, l); } - (NSString *)description { return NSDecimalString(&_decimal, nil); } - (NSString *)stringValue { return NSDecimalString(&_decimal, nil); } - (const char *)objCType { return "d"; }
- (double)doubleValue { return toDouble(&_decimal); } - (float)floatValue { return toDouble(&_decimal); } - (BOOL)boolValue { return _decimal.length != 0 || isNaN(&_decimal); }
- (long long)longLongValue { char t[180]; _ipain_decimal_text(&_decimal, t); return isNaN(&_decimal) ? 0 : strtoll(t, NULL, 10); } - (unsigned long long)unsignedLongLongValue { char t[180]; _ipain_decimal_text(&_decimal, t); return isNaN(&_decimal) ? 0 : _decimal.negative ? (unsigned long long)strtoll(t, NULL, 10) : strtoull(t, NULL, 10); }
#define AS(name, T, source) - (T)name { return (T)[self source]; }
AS(integerValue, NSInteger, longLongValue) AS(longValue, long, longLongValue) AS(intValue, int, longLongValue) AS(shortValue, short, longLongValue) AS(charValue, char, longLongValue) AS(unsignedIntegerValue, NSUInteger, unsignedLongLongValue) AS(unsignedLongValue, unsigned long, unsignedLongLongValue) AS(unsignedIntValue, unsigned, unsignedLongLongValue) AS(unsignedShortValue, unsigned short, unsignedLongLongValue)
- (NSInteger)compare:(NSNumber *)n { NSDecimal d = [n decimalValue]; return NSDecimalCompare(&_decimal, &d); } - (BOOL)isEqualToNumber:(NSNumber *)n { return n && ![self compare:n]; } - (BOOL)isEqual:(id)o { return o == self || ([o isKindOfClass:[NSNumber class]] && [self isEqualToNumber:o]); }
- (id)copyWithZone:(void *)z { return self; }
@end
// Any number can be used where a decimal number is expected.
@implementation NSNumber (IPDecimal)
- (NSDecimal)decimalValue { char c = *[self objCType]; if (c == 'd' || c == 'f') return fromDouble(c == 'f' ? [[self stringValue] doubleValue] : [self doubleValue]); NSDecimal d; _ipain_decimal_parse([self stringValue].UTF8String, &d); return d; }
#define CALCULATE(name, function) - (id)name:(NSNumber *)n withBehavior:(id)b { NSDecimal x = [self decimalValue], y = [n decimalValue], r; NSUInteger e = function(&r, &x, &y, b ? [b roundingMode] : 0); return finish(_cmd, e, r, b, self, n); } - (id)name:(NSNumber *)n { return [self name:n withBehavior:nil]; }
CALCULATE(decimalNumberByAdding, NSDecimalAdd) CALCULATE(decimalNumberBySubtracting, NSDecimalSubtract) CALCULATE(decimalNumberByMultiplyingBy, NSDecimalMultiply) CALCULATE(decimalNumberByDividingBy, NSDecimalDivide)
- (id)decimalNumberByRaisingToPower:(NSUInteger)n withBehavior:(id)b { NSDecimal x = [self decimalValue], r; NSUInteger e = NSDecimalPower(&r, &x, n, b ? [b roundingMode] : 0); return finish(_cmd, e, r, b, self, nil); } - (id)decimalNumberByRaisingToPower:(NSUInteger)n { return [self decimalNumberByRaisingToPower:n withBehavior:nil]; }
- (id)decimalNumberByMultiplyingByPowerOf10:(short)n withBehavior:(id)b { NSDecimal x = [self decimalValue], r; NSUInteger e = NSDecimalMultiplyByPowerOf10(&r, &x, n, b ? [b roundingMode] : 0); return finish(_cmd, e, r, b, self, nil); } - (id)decimalNumberByMultiplyingByPowerOf10:(short)n { return [self decimalNumberByMultiplyingByPowerOf10:n withBehavior:nil]; }
- (id)decimalNumberByRoundingAccordingToBehavior:(id)b { return finish(_cmd, 0, [self decimalValue], b, self, nil); }
@end
