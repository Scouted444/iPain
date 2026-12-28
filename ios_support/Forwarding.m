/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Calls as objects: NSMethodSignature, NSInvocation, and what happens to
// messages that an object doesn't have a method for.
#import "internal.h"
void *malloc(size_t); void *calloc(size_t, size_t); void free(void *); char *strdup(const char *); void _ipain_missing_function(const char *); const char *sel_getName(SEL); int snprintf(char *, size_t, const char *, ...); const char *class_getName(Class); BOOL class_isMetaClass(Class); id objc_msgSend(id, SEL, ...);

char *strchr(const char *, int); int strcmp(const char *, const char *); Class object_getClass(id); void *class_getInstanceMethod(Class, SEL); const char *method_getTypeEncoding(void *); typedef long long int64_t;

// === Types ===
/// Skip words like const and in.
static const char *start(const char *t) { while (*t && strchr("rnNoORVA", *t)) t++; return t; }
static const char *after(const char *t) {
	t = start(t);
	switch (*t) {
		case 0: return t;
		case '^': return after(t + 1);
		case '@': t++; if (*t == '"') { t = strchr(t + 1, '"'); return t ? t + 1 : ""; } if (*t != '?') return t; t++; if (*t != '<') return t; for (int depth = 0; *t; t++) { if (*t == '<') depth++; else if (*t == '>' && !--depth) return t + 1; } return t;
		case '{': case '(': case '[': { char open = *t, close = open == '{' ? '}' : open == '(' ? ')' : ']'; for (int depth = 0; *t; t++) { if (*t == '"') { t = strchr(t + 1, '"'); if (!t) return ""; } else if (*t == open) depth++; else if (*t == close && !--depth) return t + 1; } return t; }
		case 'b': for (t++; *t >= '0' && *t <= '9'; t++) {} return t;
		default: return t + 1;
	}
}
/// The first field of a struct or union, or NULL if they aren't known.
static const char *fields(const char *t) { char close = *t == '{' ? '}' : ')'; for (t++; *t && *t != '=' && *t != close; t++) {} return *t == '=' ? t + 1 : NULL; }
static const char *field(const char *t) { if (*t == '"') { t = strchr(t + 1, '"'); return t ? t + 1 : ""; } return t; }
static void measure(const char *t, size_t *size, size_t *align) {
	t = start(t); size_t s = 8, a = 8;
	switch (*t) {
		case 'v': case 0: s = 0; a = 1; break; case 'c': case 'C': case 'B': s = a = 1; break; case 's': case 'S': s = a = 2; break; case 'i': case 'I': case 'f': case 'b': s = a = 4; break; case 't': case 'T': s = a = 16; break;
		case '[': { size_t n = 0; for (t++; *t >= '0' && *t <= '9'; t++) n = n * 10 + *t - '0'; measure(t, &s, &a); s *= n; break; }
		case '{': case '(': { BOOL isStruct = *t == '{'; char close = isStruct ? '}' : ')'; s = 0; a = 1; const char *f = fields(t); while (f && *f && *f != close) { f = field(f); size_t fs, fa; measure(f, &fs, &fa); if (fa > a) a = fa; if (isStruct) s = (s + fa - 1) / fa * fa + fs; else if (fs > s) s = fs; f = after(f); } s = (s + a - 1) / a * a; break; }
	}
	*size = s; *align = a;
}
const char *NSGetSizeAndAlignment(const char *t, NSUInteger *size, NSUInteger *align) { size_t s, a; measure(t, &s, &a); if (size) *size = s; if (align) *align = a; t = after(t); while (*t >= '0' && *t <= '9') t++; return t; }
/// Up to four floats or doubles are passed separately. Returns how many, or -1 if it's something else.
static int floats(const char *t, char *kind) {
	t = start(t);
	if (*t == 'f' || *t == 'd') { if (*kind && *kind != *t) return -1; *kind = *t; return 1; }
	if (*t == '[') { int n = 0; for (t++; *t >= '0' && *t <= '9'; t++) n = n * 10 + *t - '0'; int m = floats(t, kind); return m < 0 ? -1 : n * m; }
	if (*t != '{') return -1;
	const char *f = fields(t); int n = 0; while (f && *f && *f != '}') { f = field(f); int m = floats(f, kind); if (m < 0) return -1; n += m; f = after(f); } return n > 0 && n <= 4 ? n : -1;
}

@interface NSMethodSignature : NSObject
@property(readonly) NSUInteger numberOfArguments, methodReturnLength, frameLength;
- (const char *)getArgumentTypeAtIndex:(NSUInteger)i; - (const char *)methodReturnType;
@end
@implementation NSMethodSignature { char **_types; NSUInteger _count; }
+ (NSMethodSignature *)signatureWithObjCTypes:(const char *)t {
	if (!t || !*t) return nil; NSMethodSignature *s = [self new]; s->_types = calloc(strlen(t) + 1, sizeof(char *));
	while (*t) { const char *end = after(t); if (end == t) break; size_t n = end - t; char *c = malloc(n + 1); memcpy(c, t, n); c[n] = 0; s->_types[s->_count++] = c; for (t = end; (*t >= '0' && *t <= '9') || *t == '-' || *t == '+'; t++) {} }
	return s;
}
- (void)dealloc { for (NSUInteger i = 0; i < _count; i++) free(_types[i]); free(_types); }
- (NSUInteger)numberOfArguments { return _count ? _count - 1 : 0; } - (const char *)methodReturnType { return _types[0]; } - (NSUInteger)methodReturnLength { size_t s, a; measure(_types[0], &s, &a); return s; } - (NSUInteger)frameLength { return 224; } - (BOOL)isOneway { return strchr(_types[0], 'V') != NULL; }
- (const char *)getArgumentTypeAtIndex:(NSUInteger)i { if (i + 1 >= _count) [[NSException exceptionWithName:@"NSInvalidArgumentException" reason:@"-[NSMethodSignature getArgumentTypeAtIndex:]: index out of bounds" userInfo:nil] raise]; return _types[i + 1]; }
- (BOOL)isEqual:(NSMethodSignature *)o { if (o == self) return YES; if (![o isKindOfClass:[NSMethodSignature class]] || o->_count != _count) return NO; for (NSUInteger i = 0; i < _count; i++) if (strcmp(_types[i], o->_types[i])) return NO; return YES; } - (NSUInteger)hash { return _count; }
@end

// === Calls ===
struct frame { uint64_t x[9], unused; struct { unsigned char b[16]; } v[8]; };
void _ipain_invoke(void *function, struct frame *f, const void *stack, size_t size);
/// Both of these have to match struct frame.
__asm__(".p2align 2\n__ipain_invoke:\n .cfi_startproc\n stp x29, x30, [sp, #-32]!\n mov x29, sp\n .cfi_def_cfa w29, 32\n .cfi_offset w30, -24\n .cfi_offset w29, -32\n str x19, [sp, #16]\n .cfi_offset w19, -16\n mov x19, x1\n mov x16, x0\n"
	" sub sp, sp, x3\n mov x9, sp\n1: cbz x3, 2f\n ldr x10, [x2], #8\n str x10, [x9], #8\n sub x3, x3, #8\n b 1b\n2:\n"
	" ldp q0, q1, [x19, #80]\n ldp q2, q3, [x19, #112]\n ldp q4, q5, [x19, #144]\n ldp q6, q7, [x19, #176]\n ldp x0, x1, [x19]\n ldp x2, x3, [x19, #16]\n ldp x4, x5, [x19, #32]\n ldp x6, x7, [x19, #48]\n ldr x8, [x19, #64]\n blr x16\n"
	" stp x0, x1, [x19]\n stp q0, q1, [x19, #80]\n stp q2, q3, [x19, #112]\n mov sp, x29\n ldr x19, [sp, #16]\n ldp x29, x30, [sp], #32\n ret\n .cfi_endproc\n");
__asm__(".p2align 2\n.globl __ipain_forward\n.globl __objc_msgForward\n__ipain_forward:\n__objc_msgForward:\n .cfi_startproc\n stp x29, x30, [sp, #-16]!\n mov x29, sp\n .cfi_def_cfa w29, 16\n .cfi_offset w30, -8\n .cfi_offset w29, -16\n sub sp, sp, #208\n"
	" stp x0, x1, [sp]\n stp x2, x3, [sp, #16]\n stp x4, x5, [sp, #32]\n stp x6, x7, [sp, #48]\n str x8, [sp, #64]\n stp q0, q1, [sp, #80]\n stp q2, q3, [sp, #112]\n stp q4, q5, [sp, #144]\n stp q6, q7, [sp, #176]\n mov x0, sp\n add x1, x29, #16\n bl __ipain_forwarded\n"
	" ldp x0, x1, [sp]\n ldp q0, q1, [sp, #80]\n ldp q2, q3, [sp, #112]\n mov sp, x29\n ldp x29, x30, [sp], #16\n ret\n .cfi_endproc\n");

@interface NSInvocation : NSObject
@property(readonly) NSMethodSignature *methodSignature; @property(readonly) BOOL argumentsRetained; @property(assign) SEL selector;
+ (NSInvocation *)invocationWithMethodSignature:(NSMethodSignature *)s; - (void)setTarget:(id)t; - (void)invoke;
@end
@interface NSInvocation ()
- (size_t)_ip_move:(struct frame *)f stack:(unsigned char *)stack in:(BOOL)in; - (void)_ip_result:(struct frame *)f in:(BOOL)in;
@end
@implementation NSInvocation { unsigned char **_values; void *_result; NSMutableArray *_kept; }
+ (NSInvocation *)invocationWithMethodSignature:(NSMethodSignature *)s {
	if (!s) [[NSException exceptionWithName:@"NSInvalidArgumentException" reason:@"+[NSInvocation invocationWithMethodSignature:]: method signature argument cannot be nil" userInfo:nil] raise];
	NSInvocation *i = [self new]; NSUInteger n = s.numberOfArguments; i->_methodSignature = s; i->_values = calloc(n + 2, sizeof(void *)); for (NSUInteger k = 0; k < n; k++) { size_t size, align; measure([s getArgumentTypeAtIndex:k], &size, &align); i->_values[k] = calloc(1, size + 16); } i->_result = calloc(1, s.methodReturnLength + 16); return i;
}
- (void)dealloc { for (NSUInteger i = 0; i < _methodSignature.numberOfArguments; i++) free(_values[i]); free(_values); free(_result); }
- (id)target { return _methodSignature.numberOfArguments ? (__bridge id)*(void **)_values[0] : nil; } - (void)setTarget:(id)t { [self setArgument:&t atIndex:0]; } - (SEL)selector { return _methodSignature.numberOfArguments > 1 ? *(SEL *)_values[1] : NULL; } - (void)setSelector:(SEL)s { [self setArgument:&s atIndex:1]; }
- (void)_ip_keep:(NSUInteger)i { const char *t = start([_methodSignature getArgumentTypeAtIndex:i]); if (*t == '@') { id o = (__bridge id)*(void **)_values[i]; if (t[1] == '?') o = [o copy]; *(void **)_values[i] = (__bridge void *)o; if (o) [_kept addObject:o]; } else if (*t == '*' && *(char **)_values[i]) { const char *s = *(char **)_values[i]; NSData *d = [NSData dataWithBytes:s length:strlen(s) + 1]; [_kept addObject:d]; *(const void **)_values[i] = d.bytes; } }
- (void)retainArguments { if (_argumentsRetained) return; _argumentsRetained = YES; _kept = [NSMutableArray array]; for (NSUInteger i = 0; i < _methodSignature.numberOfArguments; i++) [self _ip_keep:i]; }
- (size_t)_ip_size:(NSInteger)i { size_t s, a; measure([_methodSignature getArgumentTypeAtIndex:i], &s, &a); return s; }
- (void)setArgument:(void *)p atIndex:(NSInteger)i { size_t n = [self _ip_size:i]; if (p) memcpy(_values[i], p, n); else memset(_values[i], 0, n); if (_argumentsRetained) [self _ip_keep:i]; } - (void)getArgument:(void *)p atIndex:(NSInteger)i { size_t n = [self _ip_size:i]; memcpy(p, _values[i], n); }
- (void)getReturnValue:(void *)p { memcpy(p, _result, _methodSignature.methodReturnLength); } - (void)setReturnValue:(void *)p { memcpy(_result, p, _methodSignature.methodReturnLength); if (_argumentsRetained && *start(_methodSignature.methodReturnType) == '@' && *(void **)p) [_kept addObject:(__bridge id)*(void **)p]; }

/// Move the arguments between their values and the places a function expects them in.
- (size_t)_ip_move:(struct frame *)f stack:(unsigned char *)stack in:(BOOL)in {
	NSUInteger x = 0, v = 0; size_t offset = 0;
	#define MOVE(place, value, n) do { void *a_ = (place), *b_ = (value); if (in) memcpy(b_, a_, n); else memcpy(a_, b_, n); } while (0)
	for (NSUInteger i = 0; i < _methodSignature.numberOfArguments; i++) {
		const char *t = start([_methodSignature getArgumentTypeAtIndex:i]); size_t size, align; measure(t, &size, &align); if (*t == '[') { size = align = 8; } if (!size) continue; char kind = 0; int n = floats(t, &kind); unsigned char *value = _values[i];
		if (n > 0) {
			size_t each = kind == 'f' ? 4 : 8;
			if (v + n <= 8) { for (int k = 0; k < n; k++, v++) { if (!in) memset(f->v[v].b, 0, 16); MOVE(f->v[v].b, value + k * each, each); } continue; }
			v = 8;
		} else {
			void *copy = value; if (size > 16) { if (in) value = (void *)&copy; else value = (void *)&copy; }
			size_t moved = size > 16 ? 8 : size; NSUInteger registers = (moved + 7) / 8; if (align == 16 && size <= 16) x = (x + 1) / 2 * 2;
			if (x + registers <= 8) {
				if (!in && moved < 8 && *t != '{' && *t != '(') { int64_t wide = *t == 'c' ? *(signed char *)value : *t == 's' ? *(short *)value : *t == 'i' ? *(int *)value : *t == 'S' ? *(unsigned short *)value : *t == 'I' || *t == 'b' ? *(unsigned *)value : *value; f->x[x] = wide; }
				else { if (!in) f->x[x + registers - 1] = 0; MOVE(&f->x[x], value, moved); }
				x += registers; if (in && size > 16) memcpy(_values[i], copy, size); continue;
			}
			x = 8; if (size > 16) align = 8; offset = (offset + align - 1) / align * align; if (stack) MOVE(stack + offset, value, moved); offset += moved; if (in && size > 16) memcpy(_values[i], copy, size); continue;
		}
		offset = (offset + align - 1) / align * align; if (stack) MOVE(stack + offset, value, size); offset += size;
	}
	return (offset + 15) / 16 * 16;
}
- (void)_ip_result:(struct frame *)f in:(BOOL)in {
	const char *t = start(_methodSignature.methodReturnType); size_t size = _methodSignature.methodReturnLength; char kind = 0; int n = floats(t, &kind); if (!size) return;
	if (n > 0) { size_t each = kind == 'f' ? 4 : 8; for (int k = 0; k < n; k++) { if (!in) memset(f->v[k].b, 0, 16); MOVE(f->v[k].b, (unsigned char *)_result + k * each, each); } }
	else if (size <= 16) { if (!in) { f->x[0] = f->x[1] = 0; if (*t == 'c') f->x[0] = *(signed char *)_result; else if (*t == 's') f->x[0] = *(short *)_result; else if (*t == 'i') f->x[0] = *(int *)_result; else memcpy(f->x, _result, size); } else memcpy(_result, f->x, size); }
	else if (!in) memcpy((void *)f->x[8], _result, size);
}
- (void)invokeUsingIMP:(void *)imp {
	struct frame f; memset(&f, 0, sizeof f); size_t size = [self _ip_move:&f stack:NULL in:NO]; unsigned char *stack = calloc(1, size + 16); [self _ip_move:&f stack:stack in:NO]; f.x[8] = (uint64_t)_result; if (![self target]) { memset(_result, 0, _methodSignature.methodReturnLength); free(stack); return; }
	_ipain_invoke(imp, &f, stack, size); free(stack); [self _ip_result:&f in:YES]; const char *t = start(_methodSignature.methodReturnType); if (_argumentsRetained && *t == '@' && *(void **)_result) [_kept addObject:(__bridge id)*(void **)_result];
}
- (void)invoke { [self invokeUsingIMP:(void *)objc_msgSend]; } - (void)invokeWithTarget:(id)t { [self setTarget:t]; [self invoke]; }
@end

// === Messages without a method ===
@implementation NSObject (IPForwarding)
+ (void)load {} + (BOOL)resolveInstanceMethod:(SEL)s { return NO; } + (BOOL)resolveClassMethod:(SEL)s { return NO; } - (id)forwardingTargetForSelector:(SEL)s { return nil; } + (id)forwardingTargetForSelector:(SEL)s { return nil; }
static NSMethodSignature *signatureOf(Class c, SEL s) { void *m = s ? class_getInstanceMethod(c, s) : NULL; const char *t = m ? method_getTypeEncoding(m) : NULL; return t && *t ? [NSMethodSignature signatureWithObjCTypes:t] : nil; }
- (NSMethodSignature *)methodSignatureForSelector:(SEL)s { return signatureOf(object_getClass(self), s); } + (NSMethodSignature *)methodSignatureForSelector:(SEL)s { return signatureOf(object_getClass(self), s); } + (NSMethodSignature *)instanceMethodSignatureForSelector:(SEL)s { return signatureOf(self, s); }
static void complain(id self, SEL s) { char t[400]; Class c = object_getClass(self); snprintf(t, sizeof t, "%c[%s %s]", class_isMetaClass(c) ? '+' : '-', class_getName(c), sel_getName(s)); _ipain_missing_function(t); }
- (void)doesNotRecognizeSelector:(SEL)s { complain(self, s); } + (void)doesNotRecognizeSelector:(SEL)s { complain(self, s); } - (void)forwardInvocation:(NSInvocation *)i { [self doesNotRecognizeSelector:i.selector]; } + (void)forwardInvocation:(NSInvocation *)i { [self doesNotRecognizeSelector:i.selector]; }
@end
/// The emulator goes here (through the code above) for objects that have their own forwardInvocation:.
__attribute__((used)) void _ipain_forwarded(struct frame *f, unsigned char *stack) {
	__unsafe_unretained id self; memcpy(&self, f->x, 8); SEL s = (SEL)f->x[1]; Class c = object_getClass(self); NSMethodSignature *signature = nil; uint64_t result = f->x[8];
	if (class_getInstanceMethod(c, @selector(forwardingTargetForSelector:))) { id other = [self forwardingTargetForSelector:s]; if (other && other != self && class_getInstanceMethod(object_getClass(other), s)) { NSMethodSignature *m = signatureOf(object_getClass(other), s); if (m) { NSInvocation *i = [NSInvocation invocationWithMethodSignature:m]; [i _ip_move:f stack:stack in:YES]; [i setTarget:other]; [i invoke]; [i _ip_result:f in:NO]; return; } } }
	if (class_getInstanceMethod(c, @selector(methodSignatureForSelector:))) signature = [self methodSignatureForSelector:s];
	if (!signature) { if (class_getInstanceMethod(c, @selector(doesNotRecognizeSelector:))) [self doesNotRecognizeSelector:s]; else complain(self, s); memset(f, 0, sizeof *f); return; }
	NSInvocation *i = [NSInvocation invocationWithMethodSignature:signature]; [i _ip_move:f stack:stack in:YES]; f->x[8] = result; [self forwardInvocation:i]; f->x[8] = result; [i _ip_result:f in:NO];
	// A result that's an object has to outlive the invocation.
	if (*start(signature.methodReturnType) == '@') { extern void *objc_retainAutorelease(void *); f->x[0] = (uint64_t)objc_retainAutorelease((void *)f->x[0]); }
}
