/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Apps can have their own kinds of collections and strings. They only have to
// provide a few methods, and the others here work with those. The emulator's own
// kinds are subclasses with faster versions of these.
#import "full.h"
@interface NSObject (IPPrimitive)
- (NSArray *)allKeys; - (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(__unsafe_unretained id *)b count:(NSUInteger)n; - (id)initWithObjects:(__unsafe_unretained id const *)o forKeys:(__unsafe_unretained id const *)k count:(NSUInteger)n; - (id)initWithObjects:(__unsafe_unretained id const *)o count:(NSUInteger)n; - (void)insertObject:(id)o atIndex:(NSUInteger)i; - (void)removeObjectAtIndex:(NSUInteger)i; - (unsigned short)characterAtIndex:(NSUInteger)i; - (NSArray *)sortedArrayUsingFunction:(NSInteger (*)(id, id, void *))f context:(void *)c; - (void)getLineStart:(NSUInteger *)s end:(NSUInteger *)e contentsEnd:(NSUInteger *)c forRange:(NSRange)r; - (NSArray *)componentsSeparatedByCharactersInSet:(id)s; - (NSData *)dataUsingEncoding:(NSUInteger)e allowLossyConversion:(BOOL)l; - (BOOL)isAbsolutePath; - (id)initWithCapacity:(NSUInteger)n;
@end
@interface _IPIndexEnumerator : NSEnumerator { @public id list; NSUInteger next; BOOL backwards; }
@end
@implementation _IPIndexEnumerator
- (id)nextObject { if (backwards) return next ? [list objectAtIndex:--next] : nil; return next < [list count] ? [list objectAtIndex:next++] : nil; }
- (NSArray *)allObjects { NSMutableArray *a = [NSMutableArray array]; for (id o; (o = [self nextObject]);) [a addObject:o]; return a; }
- (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(__unsafe_unretained id *)b count:(NSUInteger)n { static unsigned long same; s->state = 1; s->mutationsPtr = &same; s->itemsPtr = b; NSUInteger k = 0; while (k < n) { id o = [self nextObject]; if (!o) break; b[k++] = o; } return k; }
@end
/// The items get kept by the thing that is being enumerated, not by this.
static NSUInteger enumerate(NSArray *items, NSFastEnumerationState *s, __unsafe_unretained id *b, NSUInteger n) { static unsigned long same; NSUInteger start = s->state, k = 0; s->mutationsPtr = &same; s->itemsPtr = b; for (; k < n && start + k < items.count; k++) b[k] = items[start + k]; s->state = start + k; return k; }
static NSArray *drain(NSEnumerator *e) { NSMutableArray *a = [NSMutableArray array]; for (id o; (o = [e nextObject]);) [a addObject:o]; return a; }
static NSString *listed(NSString *start, NSString *end, NSArray *lines) { NSMutableString *s = [NSMutableString stringWithString:start]; NSUInteger i = 0; for (NSString *l in lines) { [s appendString:i++ ? @",\n    " : @"\n    "]; [s appendString:l]; } [s appendString:end]; return s; }

@implementation NSArray (IPAbstract)
- (NSEnumerator *)objectEnumerator { _IPIndexEnumerator *e = [_IPIndexEnumerator new]; e->list = self; return e; } - (NSEnumerator *)reverseObjectEnumerator { _IPIndexEnumerator *e = [_IPIndexEnumerator new]; e->list = self; e->next = self.count; e->backwards = YES; return e; }
- (id)initWithArray:(NSArray *)a { NSUInteger n = a.count, i = 0; __unsafe_unretained id *o = (__unsafe_unretained id *)malloc((n + 1) * sizeof(id)); for (id x in a) o[i++] = x; id r = [self initWithObjects:o count:n]; free(o); return r; }
- (NSString *)description { NSMutableArray *l = [NSMutableArray array]; for (NSUInteger i = 0; i < self.count; i++) [l addObject:[self[i] description] ?: @"(null)"]; return listed(@"(", @"\n)", l); }
- (NSArray *)sortedArrayUsingSelector:(SEL)s { return [self sortedArrayUsingComparator:^NSInteger(id a, id b) { return ((NSInteger (*)(id, SEL, id))objc_msgSend)(a, s, b); }]; }
@end
@implementation NSMutableArray (IPAbstract)
- (void)addObject:(id)o { [self insertObject:o atIndex:self.count]; } - (void)removeLastObject { if (self.count) [self removeObjectAtIndex:self.count - 1]; } - (void)removeAllObjects { while (self.count) [self removeLastObject]; } - (void)removeObject:(id)o { for (NSUInteger i = self.count; i > 0; i--) if ([self[i - 1] isEqual:o]) [self removeObjectAtIndex:i - 1]; } - (void)removeObjectsInArray:(NSArray *)a { for (id o in a) [self removeObject:o]; }
- (void)_ip_order:(NSArray *)a { a = [a copy]; for (NSUInteger i = 0; i < a.count; i++) [self replaceObjectAtIndex:i withObject:a[i]]; } - (void)sortUsingSelector:(SEL)s { [self _ip_order:[self sortedArrayUsingSelector:s]]; } - (void)sortUsingFunction:(NSInteger (*)(id, id, void *))f context:(void *)c { [self _ip_order:[self sortedArrayUsingComparator:^NSInteger(id a, id b) { return f(a, b, c); }]]; }
@end
@implementation NSDictionary (IPAbstract)
- (NSArray *)allKeys { return drain([self keyEnumerator]); } - (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(__unsafe_unretained id *)b count:(NSUInteger)n { return enumerate([self allKeys], s, b, n); }
- (NSString *)description { NSMutableArray *l = [NSMutableArray array]; for (id k in [self allKeys]) [l addObject:[NSString stringWithFormat:@"%@ = %@;", k, [self objectForKey:k]]]; NSMutableString *s = [NSMutableString stringWithString:@"{\n"]; for (NSString *x in l) [s appendString:[NSString stringWithFormat:@"    %@\n", x]]; [s appendString:@"}"]; return s; }
- (id)_ip_values:(NSArray *)v keys:(NSArray *)k { NSUInteger n = k.count; __unsafe_unretained id *p = (__unsafe_unretained id *)malloc((2 * n + 1) * sizeof(id)); for (NSUInteger i = 0; i < n; i++) { p[i] = v[i]; p[n + i] = k[i]; } id r = [self initWithObjects:p forKeys:p + n count:n]; free(p); return r; }
- (id)initWithObjects:(NSArray *)v forKeys:(NSArray *)k { return [self _ip_values:v keys:k]; } - (id)initWithDictionary:(NSDictionary *)d { NSArray *k = d.allKeys ?: @[]; NSMutableArray *v = [NSMutableArray array]; for (id x in k) [v addObject:d[x]]; return [self _ip_values:v keys:k]; } - (id)initWithObjectsAndKeys:(id)first, ... { NSMutableArray *k = [NSMutableArray array], *v = [NSMutableArray array]; va_list l; va_start(l, first); for (id o = first; o; o = va_arg(l, id)) { id x = va_arg(l, id); if (!x) break; [v addObject:o]; [k addObject:x]; } va_end(l); return [self _ip_values:v keys:k]; }
@end
@implementation NSMutableDictionary (IPAbstract)
- (void)setValue:(id)v forKey:(NSString *)k { if (v) [self setObject:v forKey:k]; else [self removeObjectForKey:k]; } - (void)addEntriesFromDictionary:(NSDictionary *)d { for (id k in d.allKeys) [self setObject:d[k] forKey:k]; } - (void)removeAllObjects { for (id k in [self allKeys]) [self removeObjectForKey:k]; } - (void)setDictionary:(NSDictionary *)d { d = [d copy]; [self removeAllObjects]; [self addEntriesFromDictionary:d]; }
- (id)initWithObjects:(__unsafe_unretained id const *)o forKeys:(__unsafe_unretained id const *)k count:(NSUInteger)n { id s = [self initWithCapacity:n]; for (NSUInteger i = 0; i < n; i++) [s setObject:o[i] forKey:k[i]]; return s; }
@end
@implementation NSSet (IPAbstract)
- (NSArray *)allObjects { return drain([self objectEnumerator]); } - (id)anyObject { return [[self objectEnumerator] nextObject]; } - (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(__unsafe_unretained id *)b count:(NSUInteger)n { return enumerate([self allObjects], s, b, n); }
@end
@interface NSMutableSet : NSSet
@end
@implementation NSMutableSet (IPAbstract)
- (void)removeAllObjects { for (id o in [self allObjects]) [self removeObject:o]; } - (void)unionSet:(NSSet *)s { for (id o in [s allObjects]) [self addObject:o]; }
@end
@implementation NSString (IPAbstract)
/// The same text as one of the emulator's own strings.
- (NSString *)_ip_plain { NSUInteger n = self.length; unsigned short *c = malloc(n * 2 + 2); for (NSUInteger i = 0; i < n; i++) c[i] = [self characterAtIndex:i]; NSString *s = [NSString stringWithCharacters:c length:n]; free(c); return s; }
- (NSString *)substringWithRange:(NSRange)r { return [[self _ip_plain] substringWithRange:r]; } - (NSArray *)componentsSeparatedByCharactersInSet:(id)s { return [[self _ip_plain] componentsSeparatedByCharactersInSet:s]; } - (NSData *)dataUsingEncoding:(NSUInteger)e allowLossyConversion:(BOOL)l { return [[self _ip_plain] dataUsingEncoding:e allowLossyConversion:l]; } - (void)getLineStart:(NSUInteger *)s end:(NSUInteger *)e contentsEnd:(NSUInteger *)c forRange:(NSRange)r { [[self _ip_plain] getLineStart:s end:e contentsEnd:c forRange:r]; } - (NSRange)lineRangeForRange:(NSRange)r { return [[self _ip_plain] lineRangeForRange:r]; } - (BOOL)boolValue { return [(NSNumber *)[self _ip_plain] boolValue]; } - (BOOL)isAbsolutePath { return [self hasPrefix:@"/"] || [self hasPrefix:@"~"]; }
@end
@implementation NSMutableString (IPAbstract)
- (void)setString:(NSString *)s { [self replaceCharactersInRange:NSMakeRange(0, self.length) withString:s]; } - (void)appendFormat:(NSString *)f, ... { va_list l; va_start(l, f); NSString *s = [[NSString alloc] initWithFormat:f arguments:l]; va_end(l); [self appendString:s]; }
@end

// === Setting properties by name ===
@interface NSMethodSignature : NSObject
- (const char *)getArgumentTypeAtIndex:(NSUInteger)i; - (NSUInteger)numberOfArguments; - (const char *)methodReturnType;
@end
@interface NSInvocation : NSObject
+ (id)invocationWithMethodSignature:(id)s; - (void)setSelector:(SEL)s; - (void)setArgument:(void *)p atIndex:(NSInteger)i; - (void)invokeWithTarget:(id)t;
@end
@interface NSObject (IPSetting)
- (id)methodSignatureForSelector:(SEL)s; - (void)getValue:(void *)p; - (void)setNilValueForKey:(NSString *)k; - (void)setValue:(id)v forUndefinedKey:(NSString *)k;
@end
void *class_getInstanceVariable(Class, const char *); long ivar_getOffset(void *); const char *ivar_getTypeEncoding(void *);
/// Store a number or structure as what the property needs.
static BOOL unbox(id v, const char *t, void *p) { switch (*t) { case 'q': case 'l': case 'Q': case 'L': *(unsigned long *)p = [v respondsToSelector:@selector(unsignedLongLongValue)] ? [v unsignedLongLongValue] : [(NSNumber *)v longLongValue]; return YES; case 'i': case 'I': *(int *)p = [(NSNumber *)v longLongValue]; return YES; case 's': case 'S': *(short *)p = [(NSNumber *)v longLongValue]; return YES; case 'c': case 'C': *(char *)p = [(NSNumber *)v longLongValue]; return YES; case 'B': *(BOOL *)p = [(NSNumber *)v boolValue]; return YES; case 'd': *(double *)p = [(NSNumber *)v doubleValue]; return YES; case 'f': *(float *)p = [(NSNumber *)v floatValue]; return YES; case '{': [v getValue:p]; return YES; } return NO; }
@implementation NSObject (IPSettingByName)
+ (BOOL)accessInstanceVariablesDirectly { return YES; }
- (void)setValue:(id)v forKey:(NSString *)k {
	if (!k.length) return; NSString *upper = [[[k substringToIndex:1] uppercaseString] stringByAppendingString:[k substringFromIndex:1]], *under = [@"_" stringByAppendingString:k]; long buffer[64] __attribute__((aligned(16)));
	for (NSString *start in @[@"set", @"_set"]) {
		SEL s = sel_registerName([NSString stringWithFormat:@"%@%@:", start, upper].UTF8String); if (![self respondsToSelector:s]) continue; NSMethodSignature *m = [self methodSignatureForSelector:s]; const char *t = m.numberOfArguments > 2 ? [m getArgumentTypeAtIndex:2] : "@"; while (*t == 'r' || *t == 'n') t++;
		if (*t == '@' || *t == '#' || *t == '^') { ((void (*)(id, SEL, id))objc_msgSend)(self, s, v); return; } if (!v) { [self setNilValueForKey:k]; return; } memset(buffer, 0, sizeof buffer); if (!unbox(v, t, buffer)) break; NSInvocation *i = [NSInvocation invocationWithMethodSignature:m]; [i setSelector:s]; [i setArgument:buffer atIndex:2]; [i invokeWithTarget:self]; return;
	}
	if ([object_getClass(self) accessInstanceVariablesDirectly]) for (NSString *name in @[under, [@"_is" stringByAppendingString:upper], k, [@"is" stringByAppendingString:upper]]) {
		void *x = class_getInstanceVariable(object_getClass(self), name.UTF8String); if (!x) continue; const char *t = ivar_getTypeEncoding(x); void *p = (char *)(__bridge void *)self + ivar_getOffset(x);
		if (*t == '@' || *t == '#') { void *old = *(void **)p; *(void **)p = v ? (__bridge_retained void *)v : NULL; if (old) { id gone = (__bridge_transfer id)old; } return; } if (!v) { [self setNilValueForKey:k]; return; } if (unbox(v, t, p)) return;
	}
	[self setValue:v forUndefinedKey:k];
}
@end
// Layers and animations keep values with any name.
#define KEEPS_ANY(name) @implementation name (IPAnyKey) - (void)setValue:(id)v forUndefinedKey:(NSString *)k { NSMutableDictionary *d = STORED(self, "anyKey"); if (!d) { d = [NSMutableDictionary dictionary]; STORE(self, "anyKey", d); } if (v) d[k] = v; else [d removeObjectForKey:k]; } - (id)valueForUndefinedKey:(NSString *)k { return ((NSDictionary *)STORED(self, "anyKey"))[k]; } @end
@interface CAAnimation : NSObject
@end
KEEPS_ANY(CALayer) KEEPS_ANY(CAAnimation)
