/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The less common parts of libdispatch, and Core Foundation's character sets
// and errors. The rest is in src/libc/dispatch.rs.
#import "internal.h"
#define NAMED(name) __asm("_" name)
typedef void (^Block)(void);
static void *CFBridgingRetain(id o) { return (__bridge_retained void *)o; }
id dispatch_queue_create(const char *label, id attr); id dispatch_get_current_queue(void); id dispatch_group_create(void); void dispatch_group_enter(id g); void dispatch_group_leave(id g); long dispatch_group_wait(id g, uint64_t t); void dispatch_group_notify(id g, id q, Block b); void dispatch_source_set_event_handler(id s, Block b); void dispatch_source_set_cancel_handler(id s, Block b);
void setAssociated(id o, const void *key, void *value, unsigned long policy) NAMED("objc_setAssociatedObject"); void *getAssociated(id o, const void *key) NAMED("objc_getAssociatedObject"); void *memmove(void *, const void *, unsigned long); SEL NSSelectorFromString(NSString *); void CFRunLoopRun(void);

// === Queues ===
id dispatch_queue_attr_make_with_qos_class(id a, unsigned q, int p) { return a; }
id dispatch_queue_attr_make_with_autorelease_frequency(id a, unsigned long f) { return a; }
id dispatch_queue_attr_make_initially_inactive(id a) { return a; }
id create_with_target(const char *label, id attr, id target) NAMED("dispatch_queue_create_with_target$V2");
id create_with_target(const char *label, id attr, id target) { return dispatch_queue_create(label, attr); }
unsigned dispatch_queue_get_qos_class(id q, int *priority) { if (priority) *priority = 0; return 0x15; }
void assert_queue(id q) NAMED("dispatch_assert_queue$V2"); void assert_queue(id q) {}
void assert_queue_not(id q) NAMED("dispatch_assert_queue_not$V2"); void assert_queue_not(id q) {}
void dispatch_assert_queue_barrier(id q) {}
// Associated objects can be any pointer, if they don't get retained.
void dispatch_queue_set_specific(id q, const void *key, void *value, void (*destructor)(void *)) { setAssociated(q, key, value, 0); }
void *dispatch_queue_get_specific(id q, const void *key) { return getAssociated(q, key); }
void *dispatch_get_specific(const void *key) { id q = dispatch_get_current_queue(); return q ? getAssociated(q, key) : NULL; }
static char contextKey;
void dispatch_set_context(id o, void *c) { if (o) setAssociated(o, &contextKey, c, 0); }
void *dispatch_get_context(id o) { return o ? getAssociated(o, &contextKey) : NULL; }
void dispatch_set_finalizer_f(id o, void (*f)(void *)) {}
void dispatch_main(void) { for (;;) CFRunLoopRun(); }

// === Sources ===
#define TYPE(name, n) const unsigned long _dispatch_source_type_##name[8] = {n};
TYPE(data_add, 1) TYPE(data_or, 2) TYPE(data_replace, 3) TYPE(mach_recv, 4) TYPE(mach_send, 5) TYPE(memorypressure, 6) TYPE(proc, 7) TYPE(read, 8) TYPE(signal, 9) TYPE(vnode, 10) TYPE(write, 11)
void dispatch_source_set_event_handler_f(id s, void (*f)(void *)) { __unsafe_unretained id source = s; dispatch_source_set_event_handler(s, f ? ^{ f(dispatch_get_context(source)); } : (Block)nil); }
void dispatch_source_set_cancel_handler_f(id s, void (*f)(void *)) { __unsafe_unretained id source = s; dispatch_source_set_cancel_handler(s, f ? ^{ f(dispatch_get_context(source)); } : (Block)nil); }
void dispatch_source_set_registration_handler(id s, Block b) { if (b) dispatch_async(dispatch_get_global_queue(0, 0), b); }

// === Blocks that can be cancelled ===
@interface IPBlockState : NSObject { @public BOOL _cancelled, _done; id _group; }
@end
@implementation IPBlockState
@end
static char stateKey;
Block dispatch_block_create(unsigned long flags, Block b) {
	IPBlockState *s = [IPBlockState new]; s->_group = dispatch_group_create(); dispatch_group_enter(s->_group);
	Block res = ^{ if (!s->_cancelled) b(); if (!s->_done) { s->_done = YES; dispatch_group_leave(s->_group); } };
	res = [res copy]; setAssociated(res, &stateKey, (__bridge void *)s, 1); return res;
}
Block dispatch_block_create_with_qos_class(unsigned long f, unsigned q, int p, Block b) { return dispatch_block_create(f, b); }
static IPBlockState *state(Block b) { return (__bridge id)getAssociated(b, &stateKey); }
void dispatch_block_cancel(Block b) { IPBlockState *s = state(b); if (s) s->_cancelled = YES; }
long dispatch_block_testcancel(Block b) { IPBlockState *s = state(b); return s && s->_cancelled; }
long dispatch_block_wait(Block b, uint64_t t) { IPBlockState *s = state(b); return s ? dispatch_group_wait(s->_group, t) : 0; }
void dispatch_block_notify(Block b, id q, Block n) { IPBlockState *s = state(b); if (s) dispatch_group_notify(s->_group, q, n); }
void dispatch_block_perform(unsigned long f, Block b) { b(); }

// === Data ===
@interface OS_dispatch_data : NSObject { @public const void *_bytes; NSUInteger _length; Block _destructor; id _parent; }
@end
@implementation OS_dispatch_data
- (void)dealloc { if (_destructor) _destructor(); }
- (NSUInteger)length { return _length; } - (const void *)bytes { return _bytes; }
@end
static void nothing(void) {}
#define DESTRUCTOR(name) Block _dispatch_data_destructor_##name;
DESTRUCTOR(free) DESTRUCTOR(munmap)
/// Swift passes the address of this as an object.
struct { void *isa; const void *bytes; NSUInteger length; void *rest[6]; } _dispatch_data_empty;
@interface OS_os_log : NSObject
@end
@implementation OS_os_log
@end
extern struct { void *isa; } _os_log_default;
__attribute__((constructor)) static void setUpData(void) { _os_log_default.isa = (__bridge void *)[OS_os_log class]; _dispatch_data_empty.isa = (__bridge void *)[OS_dispatch_data class]; _dispatch_data_destructor_free = ^{ nothing(); }; _dispatch_data_destructor_munmap = ^{ nothing(); }; }
static id data(const void *bytes, NSUInteger length, Block destructor, id parent) { OS_dispatch_data *d = [OS_dispatch_data new]; d->_bytes = bytes; d->_length = length; d->_destructor = destructor; d->_parent = parent; return d; }
static id copied(const void *a, NSUInteger n, const void *b, NSUInteger m) { char *p = malloc(n + m + 1); memcpy(p, a, n); if (m) memcpy(p + n, b, m); return data(p, n + m, ^{ free(p); }, nil); }
id dispatch_data_create(const void *b, NSUInteger n, id q, Block d) { if (!d) return copied(b, n, NULL, 0); if (d == _dispatch_data_destructor_free) return data(b, n, ^{ free((void *)b); }, nil); return data(b, n, d, nil); }
NSUInteger dispatch_data_get_size(OS_dispatch_data *d) { return d->_length; }
id dispatch_data_create_map(OS_dispatch_data *d, const void **b, NSUInteger *n) { if (b) *b = d->_bytes; if (n) *n = d->_length; return d; }
id dispatch_data_create_concat(OS_dispatch_data *a, OS_dispatch_data *b) { return copied(a->_bytes, a->_length, b->_bytes, b->_length); }
id dispatch_data_create_subrange(OS_dispatch_data *d, NSUInteger o, NSUInteger n) { if (o > d->_length) o = d->_length; if (n > d->_length - o) n = d->_length - o; return data(d->_bytes + o, n, nil, d); }
BOOL dispatch_data_apply(OS_dispatch_data *d, BOOL (^f)(id, NSUInteger, const void *, NSUInteger)) { return !d->_length || f(d, 0, d->_bytes, d->_length); }
id dispatch_data_copy_region(OS_dispatch_data *d, NSUInteger l, NSUInteger *o) { if (o) *o = 0; return d; }

// === Character sets ===
#define SET(x) ((__bridge NSMutableCharacterSet *)(x))
#define STR(x) ((__bridge NSString *)(x))
typedef struct { long location, length; } CFRange;
@interface NSCharacterSet : NSObject
+ (id)characterSetWithRange:(NSRange)r; + (id)characterSetWithCharactersInString:(NSString *)s; + (id)characterSetWithBitmapRepresentation:(NSData *)d; - (id)invertedSet; - (BOOL)longCharacterIsMember:(uint32_t)c; - (BOOL)isSupersetOfSet:(id)o; - (BOOL)hasMemberInPlane:(uint8_t)p; - (NSData *)bitmapRepresentation;
@end
@interface NSMutableCharacterSet : NSCharacterSet
- (void)addCharactersInRange:(NSRange)r; - (void)removeCharactersInRange:(NSRange)r; - (void)addCharactersInString:(NSString *)s; - (void)removeCharactersInString:(NSString *)s; - (void)formUnionWithCharacterSet:(id)o; - (void)formIntersectionWithCharacterSet:(id)o; - (void)invert;
@end
static NSRange range(CFRange r) { return NSMakeRange(r.location, r.length); }
const void *CFCharacterSetGetPredefined(long which) {
	static const char *const names[] = {"", "control", "whitespace", "whitespaceAndNewline", "decimalDigit", "letter", "lowercaseLetter", "uppercaseLetter", "nonBase", "decomposable", "alphanumeric", "punctuation", "illegal", "capitalizedLetter", "symbol", "newline"};
	static const void *sets[16]; if (which < 1 || which > 15) return NULL;
	if (!sets[which]) sets[which] = CFBridgingRetain([NSCharacterSet performSelector:NSSelectorFromString([NSString stringWithFormat:@"%sCharacterSet", names[which]])]);
	return sets[which];
}
void *CFCharacterSetCreateWithCharactersInRange(void *a, CFRange r) { return CFBridgingRetain([NSCharacterSet characterSetWithRange:range(r)]); }
void *CFCharacterSetCreateWithCharactersInString(void *a, void *s) { return CFBridgingRetain([NSCharacterSet characterSetWithCharactersInString:STR(s)]); }
void *CFCharacterSetCreateWithBitmapRepresentation(void *a, void *d) { return CFBridgingRetain([NSCharacterSet characterSetWithBitmapRepresentation:(__bridge NSData *)d]); }
void *CFCharacterSetCreateInvertedSet(void *a, void *s) { return CFBridgingRetain([SET(s) invertedSet]); }
void *CFCharacterSetCreateMutable(void *a) { return CFBridgingRetain([NSMutableCharacterSet new]); }
void *CFCharacterSetCreateCopy(void *a, void *s) { return CFBridgingRetain([SET(s) copy]); }
void *CFCharacterSetCreateMutableCopy(void *a, void *s) { return CFBridgingRetain([SET(s) mutableCopy]); }
void *CFCharacterSetCreateBitmapRepresentation(void *a, void *s) { return CFBridgingRetain([SET(s) bitmapRepresentation]); }
unsigned char CFCharacterSetIsCharacterMember(void *s, unsigned short c) { return [SET(s) longCharacterIsMember:c]; } unsigned char CFCharacterSetIsLongCharacterMember(void *s, uint32_t c) { return [SET(s) longCharacterIsMember:c]; }
unsigned char CFCharacterSetHasMemberInPlane(void *s, long p) { return [SET(s) hasMemberInPlane:p]; } unsigned char CFCharacterSetIsSupersetOfSet(void *s, void *o) { return [SET(s) isSupersetOfSet:SET(o)]; }
void CFCharacterSetAddCharactersInRange(void *s, CFRange r) { [SET(s) addCharactersInRange:range(r)]; } void CFCharacterSetRemoveCharactersInRange(void *s, CFRange r) { [SET(s) removeCharactersInRange:range(r)]; }
void CFCharacterSetAddCharactersInString(void *s, void *t) { [SET(s) addCharactersInString:STR(t)]; } void CFCharacterSetRemoveCharactersInString(void *s, void *t) { [SET(s) removeCharactersInString:STR(t)]; }
void CFCharacterSetUnion(void *s, void *o) { [SET(s) formUnionWithCharacterSet:SET(o)]; } void CFCharacterSetIntersect(void *s, void *o) { [SET(s) formIntersectionWithCharacterSet:SET(o)]; } void CFCharacterSetInvert(void *s) { [SET(s) invert]; }
#define URLSET(name) const void *_CFURLComponentsGetURL##name##AllowedCharacterSet(void) { static const void *set; if (!set) set = CFBridgingRetain([NSCharacterSet performSelector:@selector(URL##name##AllowedCharacterSet)]); return set; }
URLSET(User) URLSET(Password) URLSET(Host) URLSET(Path) URLSET(Query) URLSET(Fragment)

// === Others ===
long CFErrorGetCode(void *e) { return ((__bridge NSError *)e).code; } void *CFErrorGetDomain(void *e) { return (__bridge void *)((__bridge NSError *)e).domain; } void *CFErrorCopyUserInfo(void *e) { return CFBridgingRetain([((__bridge NSError *)e).userInfo copy]); }
NSUInteger NSPageSize(void) { return 16384; } NSUInteger NSRoundUpToMultipleOfPageSize(NSUInteger n) { return (n + 16383) & ~16383ul; } NSUInteger NSRoundDownToMultipleOfPageSize(NSUInteger n) { return n & ~16383ul; } void NSCopyMemoryPages(const void *a, void *b, NSUInteger n) { memmove(b, a, n); }

/// The arguments are packed: each has its kind, its size and the value itself.
void _os_log_impl(void *d, void *l, uint8_t type, const char *f, const uint8_t *b, uint32_t size) {
	if (type == 1 || type == 2 || !f) return; int n = size > 1 ? b[1] : 0; b += 2; NSMutableString *s = [NSMutableString string]; NSString *format = [NSString stringWithUTF8String:f]; NSUInteger length = format.length;
	for (NSUInteger i = 0; i < length;) {
		unsigned short c = [format characterAtIndex:i++]; if (c != '%') { [s appendString:[NSString stringWithCharacters:&c length:1]]; continue; } if (i < length && [format characterAtIndex:i] == '%') { [s appendString:@"%"]; i++; continue; }
		char spec[24] = "%"; int k = 1; unsigned short e = 0;
		while (i < length) { e = [format characterAtIndex:i++]; if (e == '{') { while (i < length && [format characterAtIndex:i++] != '}'); continue; } if ((e | 32) >= 'a' && (e | 32) <= 'z' && e != 'l' && e != 'h' && e != 'z' && e != 'q' && e != 'j' && e != 't') break; if (e == '@') break; if (e != 'l' && e != 'h' && e != 'z' && e != 'q' && e != 'j' && e != 't' && k < 16) spec[k++] = e; }
		int precision = -1; long value = 0; int kind = -1, bytes = 0; while (n-- > 0) { kind = b[0] >> 4; bytes = b[1]; value = 0; __builtin_memcpy(&value, b + 2, bytes < 8 ? bytes : 8); b += 2 + bytes; if (kind != 1) break; precision = (int)value; }
		if (kind == 4 || e == '@') { [s appendString:value ? [(__bridge id)(void *)value description] : @"(null)"]; continue; }
		if (kind == 2 || e == 's') { NSString *x = value ? [NSString stringWithUTF8String:(const char *)value] : @"(null)"; if (precision >= 0 && precision < x.length) x = [x substringWithRange:NSMakeRange(0, precision)]; [s appendString:x ?: @"?"]; continue; }
		if (e == 'e' || e == 'f' || e == 'g' || e == 'E' || e == 'F' || e == 'G') { spec[k++] = e; double x; __builtin_memcpy(&x, &value, 8); [s appendString:[NSString stringWithFormat:[NSString stringWithUTF8String:spec], x]]; continue; }
		if (bytes == 4 && (e == 'd' || e == 'i')) value = (int)value; if (e != 'c' && e != 'p') spec[k++] = 'l'; spec[k++] = e; [s appendString:[NSString stringWithFormat:[NSString stringWithUTF8String:spec], value]];
	}
	NSLog(@"%@", s);
}
