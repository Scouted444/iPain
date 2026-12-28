/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Objective-C exceptions. As on real iOS, they are C++ exceptions with special
// type information, so the C++ library does the hard part.
#import "internal.h"

void *__cxa_allocate_exception(size_t); _Noreturn void __cxa_throw(void *, void *, void (*)(void *)); void *__cxa_begin_catch(void *); void __cxa_end_catch(void); _Noreturn void __cxa_rethrow(void);
extern int __gxx_personality_v0(int, int, unsigned long long, void *, void *);
id objc_retain(id); void objc_release(id);

struct TypeInfo { const void **vtable; const char *name; const Class *class; };
static void nothing(void *x) {}
static _Bool never(const void *a, const void *b, void **c, unsigned d) { return 0; }
static _Bool canCatch(struct TypeInfo *wanted, struct TypeInfo *thrown, void **object, unsigned outer);
const void *objc_ehtype_vtable[] = {0, &objc_ehtype_vtable, (void *)nothing, (void *)nothing, (void *)never, (void *)never, (void *)canCatch, (void *)never, (void *)never, (void *)nothing};
struct TypeInfo OBJC_EHTYPE_id = {objc_ehtype_vtable + 2, "id", 0}; extern Class exceptionClass; Class exceptionClass;
extern struct TypeInfo exceptionType __asm__("_OBJC_EHTYPE_$_NSException"); struct TypeInfo exceptionType = {objc_ehtype_vtable + 2, "NSException", &exceptionClass};
// Compilers sometimes point directly at the class instead of at a pointer to it.
static Class classOf(struct TypeInfo *t) { extern int object_isClass(id); if (t == &exceptionType) return [NSException class]; id c = (__bridge id)(void *)t->class; return c ? (Class)c : Nil; }
static _Bool canCatch(struct TypeInfo *wanted, struct TypeInfo *thrown, void **object, unsigned outer) {
	if (thrown->vtable != objc_ehtype_vtable + 2) return 0; if (wanted == &OBJC_EHTYPE_id) return 1;
	id o = (__bridge id)*(void **)*object; Class c = classOf(wanted); return o && c && [o isKindOfClass:c];
}
static void destroy(void *e) { objc_release((__bridge id)*(void **)e); }
int __objc_personality_v0(int v, int a, unsigned long long c, void *e, void *x) { return __gxx_personality_v0(v, a, c, e, x); }
_Noreturn void objc_exception_throw(id o) {
	if ([o isKindOfClass:[NSException class]]) NSLog(@"The app reports an exception: %@: %@", [(NSException *)o name], [(NSException *)o reason]);
	struct { id __unsafe_unretained object; void *more[4]; } *e = __cxa_allocate_exception(sizeof *e); e->object = objc_retain(o);
	__cxa_throw(e, &OBJC_EHTYPE_id, destroy);
}
_Noreturn void objc_exception_rethrow(void) { __cxa_rethrow(); }
id objc_begin_catch(void *e) { return (__bridge id)*(void **)__cxa_begin_catch(e); }
void objc_end_catch(void) { __cxa_end_catch(); }
_Noreturn void objc_terminate(void) { extern _Noreturn void abort(void); abort(); }
void *objc_setUncaughtExceptionHandler(void *f) { static void *old; void *o = old; old = f; return o; } static void (*uncaught)(NSException *);
void NSSetUncaughtExceptionHandler(void (*f)(NSException *)) { uncaught = f; } void *NSGetUncaughtExceptionHandler(void) { return uncaught; }

@implementation NSException
+ (NSException *)exceptionWithName:(NSString *)n reason:(NSString *)r userInfo:(NSDictionary *)u { return [[self alloc] initWithName:n reason:r userInfo:u]; }
- (instancetype)initWithName:(NSString *)n reason:(NSString *)r userInfo:(NSDictionary *)u { if ((self = [super init])) { _name = [n copy]; _reason = [r copy]; _userInfo = [u copy]; } return self; }
+ (void)raise:(NSString *)n format:(NSString *)f, ... { va_list a; va_start(a, f); NSString *r = [[NSString alloc] initWithFormat:f arguments:a]; va_end(a); [[self exceptionWithName:n reason:r userInfo:nil] raise]; }
+ (void)raise:(NSString *)n format:(NSString *)f arguments:(va_list)a { [[self exceptionWithName:n reason:[[NSString alloc] initWithFormat:f arguments:a] userInfo:nil] raise]; }
- (void)raise { objc_exception_throw(self); } - (NSArray *)callStackSymbols { return @[]; } - (NSArray *)callStackReturnAddresses { return @[]; } - (NSString *)description { return _reason ?: _name; } - (id)copyWithZone:(void *)z { return self; }
@end
@implementation NSAssertionHandler
+ (NSAssertionHandler *)currentHandler { static NSAssertionHandler *h; if (!h) h = [self new]; return h; }
- (void)handleFailureInMethod:(SEL)s object:(id)o file:(NSString *)f lineNumber:(NSInteger)l description:(NSString *)d, ... { va_list a; va_start(a, d); NSString *r = [[NSString alloc] initWithFormat:d arguments:a]; va_end(a); [[NSException exceptionWithName:@"NSInternalInconsistencyException" reason:r userInfo:nil] raise]; }
- (void)handleFailureInFunction:(NSString *)s file:(NSString *)f lineNumber:(NSInteger)l description:(NSString *)d, ... { va_list a; va_start(a, d); NSString *r = [[NSString alloc] initWithFormat:d arguments:a]; va_end(a); [[NSException exceptionWithName:@"NSInternalInconsistencyException" reason:r userInfo:nil] raise]; }
@end
