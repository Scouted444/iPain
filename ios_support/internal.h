/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Things shared between the files of the support library, and the functions the
// emulator provides for it (see src/modern/support.rs).
#pragma once
#import "ipain.h"

// More of Foundation that touchHLE has
#define Nil ((Class)0)
@interface NSURL : NSObject
+ (instancetype)URLWithString:(NSString *)s; + (instancetype)fileURLWithPath:(NSString *)p; - (NSString *)path; - (NSString *)absoluteString; - (BOOL)isFileURL;
@end
@interface NSFileManager : NSObject
+ (NSFileManager *)defaultManager; - (BOOL)fileExistsAtPath:(NSString *)p; - (NSArray *)contentsOfDirectoryAtPath:(NSString *)p error:(NSError **)e;
@end
@interface NSString (IPMore)
- (NSString *)stringByAppendingPathComponent:(NSString *)s; - (NSString *)stringByDeletingLastPathComponent; - (NSString *)lastPathComponent; - (NSString *)pathExtension; - (NSString *)lowercaseString;
@end
@interface NSBundle (IPMore)
+ (NSBundle *)bundleWithPath:(NSString *)p; - (NSString *)bundlePath; - (NSString *)executablePath; - (NSString *)bundleIdentifier; - (BOOL)load; - (BOOL)isLoaded; - (NSString *)privateFrameworksPath;
@end

typedef __builtin_va_list va_list;
#define va_start(a, b) __builtin_va_start(a, b)
#define va_arg(a, T) __builtin_va_arg(a, T)
#define va_end(a) __builtin_va_end(a)
@interface NSString (IPFormat)
- (instancetype)initWithFormat:(NSString *)f arguments:(va_list)a;
@end
@interface NSException : NSObject
@property(readonly, copy) NSString *name; @property(readonly, copy) NSString *reason; @property(readonly, copy) NSDictionary *userInfo;
+ (NSException *)exceptionWithName:(NSString *)n reason:(NSString *)r userInfo:(NSDictionary *)u; - (instancetype)initWithName:(NSString *)n reason:(NSString *)r userInfo:(NSDictionary *)u; - (void)raise;
@end
@interface NSAssertionHandler : NSObject
@end

struct IPTerm { int32_t var; int32_t _pad; double coef; };
struct IPConstraint { struct IPTerm terms[6]; int32_t count; int32_t relation; double constant, priority; };
/// Solve a system of linear constraints. Returns the number of required ones
/// that had to be ignored because they contradict others.
int _ipain_solve(const struct IPConstraint *constraints, int count, double *values, int value_count);
void _ipain_set_needs_layout(void);
float _ipain_priority(UIView *view, int which);
void _ipain_set_priority(UIView *view, int which, float priority);

@interface UIView (IPInternal)
- (instancetype)initWithCoder:(id)c;
- (void)_ip_addStackConstraints;
@end
@interface _IPLayout : NSObject
+ (void)solveRoot:(UIView *)root;
@end
/// Safe area insets that a container (navigation bar etc.) gives to a view.
void IPSetInsets(UIView *view, UIEdgeInsets insets);
void IPRaw(id a, NSInteger x, NSInteger relation, id b, NSInteger y, double multiplier, double constant, double priority);
void IPRawGap(id a, NSInteger x, id b, NSInteger y, id c, NSInteger z, id d, NSInteger w, double priority);
static inline BOOL IPRectEqual(CGRect a, CGRect b) { return fabs(a.origin.x - b.origin.x) < 0.01 && fabs(a.origin.y - b.origin.y) < 0.01 && fabs(a.size.width - b.size.width) < 0.01 && fabs(a.size.height - b.size.height) < 0.01; }
#define ASSOC(Type, getter, setter) - (Type)getter { return objc_getAssociatedObject(self, @selector(getter)); } - (void)setter:(Type)value { objc_setAssociatedObject(self, @selector(getter), value, 1); }
