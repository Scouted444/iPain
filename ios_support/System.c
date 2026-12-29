/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The part of iOS's C library that newer apps and libraries need. Most of it
// either builds on functions of the emulator, or tells the app politely that
// something can't be done.
#include <stdarg.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
typedef __builtin_va_list valist; typedef int bool32; typedef long ssize_t; typedef int wint; typedef void *locale_t; typedef __WCHAR_TYPE__ wchar; typedef struct FILE FILE;
#define EXPORT __attribute__((visibility("default")))
#define ENOSYS 78
#define EINVAL 22
#define ENOMEM 12

// Provided by the emulator, see src/modern/system.rs
const void *_ipain_image(uint32_t index, char *name, uint32_t size);
const void *_ipain_tls_image(uint32_t key);
void _ipain_abort(const char *message);
void _ipain_random(void *buffer, uint32_t size);
void _ipain_arguments(int *argc, char ***argv, char ***envp);
void _ipain_missing_function(const char *name);

int *__error(void); void *malloc(size_t); void *calloc(size_t, size_t); void *realloc(void *, size_t); void free(void *); size_t malloc_size(const void *); void *valloc(size_t);
void *memcpy(void *, const void *, size_t); void *memset(void *, int, size_t); void *memmove(void *, const void *, size_t); int memcmp(const void *, const void *, size_t); size_t strlen(const char *); int strcmp(const char *, const char *); int strncmp(const char *, const char *, size_t); char *strcpy(char *, const char *); size_t strlcpy(char *, const char *, size_t); char *strrchr(const char *, int); char *strdup(const char *);
int printf(const char *, ...); int snprintf(char *, size_t, const char *, ...); int vsnprintf(char *, size_t, const char *, valist); int vsscanf(const char *, const char *, valist); int fputc(int, FILE *); int fgetc(FILE *); size_t fwrite(const void *, size_t, size_t, FILE *);
typedef struct { long tv_sec; long tv_nsec; } timespec; typedef struct { long tv_sec; int tv_usec; } timeval;
int gettimeofday(timeval *, void *); uint64_t mach_absolute_time(void); int usleep(unsigned); int sched_yield(void); double pow(double, double); double strtod(const char *, char **); long strtol(const char *, char **, int); unsigned long strtoul(const char *, char **, int);
void *pthread_self(void); int pthread_key_create(unsigned long *, void (*)(void *)); int pthread_setspecific(unsigned long, const void *); void *pthread_getspecific(unsigned long); unsigned pthread_mach_thread_np(void *); int pthread_main_np(void);
int getpid(void); void *opendir(const char *); int close(int); int unlink(const char *); int rename(const char *, const char *); long read(int, void *, size_t); long write(int, const void *, size_t); int open(const char *, int, ...); int stat(const char *, void *); int access(const char *, int); int mkdir(const char *, unsigned short); int remove(const char *); char *getcwd(char *, size_t); int fcntl(int, int, ...);
int toupper(int); int tolower(int); int strcoll(const char *, const char *); size_t strxfrm(char *, const char *, size_t); size_t strftime(char *, size_t, const char *, const void *); size_t mbstowcs(wchar *, const char *, size_t); size_t wcslen(const wchar *); char *strerror(int);

static int fail(int error) { *__error() = error; return -1; }
#define FAILS(name, ...) EXPORT int name(__VA_ARGS__) { _ipain_missing_function(#name); return fail(ENOSYS); }
#define QUIET(name, result, ...) EXPORT int name(__VA_ARGS__) { return result; }

// === Loaded programs and libraries ===
struct mach_header { uint32_t magic, cputype, cpusubtype, filetype, ncmds, sizeofcmds, flags, reserved; };
struct command { uint32_t cmd, size; };
struct segment { uint32_t cmd, size; char name[16]; uint64_t vmaddr, vmsize, fileoff, filesize; uint32_t maxprot, initprot, nsects, flags; };
struct section { char name[16], segment[16]; uint64_t addr, size; uint32_t offset, align, reloff, nreloc, flags, reserved[3]; };
static const struct section *findSection(const struct mach_header *h, const char *segment, const char *name, intptr_t *slide, int type) {
	const struct section *found = 0; uint64_t base = 0; const char *p = (const char *)(h + 1);
	for (uint32_t i = 0; i < h->ncmds; i++, p += ((struct command *)p)->size) {
		const struct segment *s = (void *)p; if (s->cmd != 0x19) continue;
		if (!strncmp(s->name, "__TEXT", 16)) base = s->vmaddr;
		const struct section *x = (void *)(s + 1);
		for (uint32_t j = 0; j < s->nsects; j++) if (!found && (type ? (int)(x[j].flags & 0xff) == type : (!segment || !strncmp(x[j].segment, segment, 16)) && !strncmp(x[j].name, name, 16))) found = &x[j];
	}
	*slide = (intptr_t)h - (intptr_t)base; return found;
}
static uint64_t imageSize(const struct mach_header *h) {
	uint64_t base = 0, end = 0; const char *p = (const char *)(h + 1);
	for (uint32_t i = 0; i < h->ncmds; i++, p += ((struct command *)p)->size) { const struct segment *s = (void *)p; if (s->cmd != 0x19 || !strncmp(s->name, "__PAGEZERO", 16) || !strncmp(s->name, "__LINKEDIT", 16)) continue; if (!strncmp(s->name, "__TEXT", 16)) base = s->vmaddr; if (s->vmaddr + s->vmsize > end) end = s->vmaddr + s->vmsize; }
	return end - base;
}
static const struct mach_header *imageFor(const void *address, uint32_t *index) {
	const struct mach_header *h; for (uint32_t i = 0; (h = _ipain_image(i, 0, 0)); i++) if (address >= (void *)h && (uint64_t)address < (uint64_t)h + imageSize(h)) { if (index) *index = i; return h; }
	return 0;
}
static const char *imageName(uint32_t i) { static char *names[1024]; if (i >= 1024) return 0; if (!names[i]) { char n[1024]; if (!_ipain_image(i, n, sizeof n)) return 0; names[i] = strdup(n); } return names[i]; }
EXPORT uint32_t _dyld_image_count(void) { uint32_t i = 0; while (_ipain_image(i, 0, 0)) i++; return i; }
EXPORT const struct mach_header *_dyld_get_image_header(uint32_t i) { return _ipain_image(i, 0, 0); }
EXPORT const char *_dyld_get_image_name(uint32_t i) { return imageName(i); }
EXPORT intptr_t _dyld_get_image_vmaddr_slide(uint32_t i) { const struct mach_header *h = _ipain_image(i, 0, 0); intptr_t slide = 0; if (h) findSection(h, "", "", &slide, 0); return slide; }
EXPORT void _dyld_register_func_for_add_image(void (*f)(const struct mach_header *, intptr_t)) { for (uint32_t i = 0, n = _dyld_image_count(); i < n; i++) f(_ipain_image(i, 0, 0), _dyld_get_image_vmaddr_slide(i)); }
EXPORT void _dyld_register_func_for_remove_image(void *f) {}
EXPORT int _dyld_is_objc_constant(int kind, const void *p) { return 0; } EXPORT int _dyld_is_memory_immutable(const void *p, size_t l) { return 0; }
EXPORT const struct mach_header *_NSGetMachExecuteHeader(void) { return _ipain_image(0, 0, 0); }
EXPORT uint8_t *getsectiondata(const struct mach_header *h, const char *segment, const char *name, unsigned long *size) { intptr_t slide; const struct section *s = findSection(h, segment, name, &slide, 0); *size = s ? s->size : 0; return s ? (uint8_t *)(s->addr + slide) : 0; }
EXPORT uint8_t *getsegmentdata(const struct mach_header *h, const char *name, unsigned long *size) {
	intptr_t slide; findSection(h, "", "", &slide, 0); const char *p = (const char *)(h + 1);
	for (uint32_t i = 0; i < h->ncmds; i++, p += ((struct command *)p)->size) { const struct segment *s = (void *)p; if (s->cmd == 0x19 && !strncmp(s->name, name, 16)) { *size = s->vmsize; return (uint8_t *)(s->vmaddr + slide); } }
	*size = 0; return 0;
}
struct unwind { const void *header; const void *dwarf; uintptr_t dwarfLength; const void *compact; uintptr_t compactLength; };
EXPORT int _dyld_find_unwind_sections(void *address, struct unwind *u) {
	const struct mach_header *h = imageFor(address, 0); if (!h) return 0;
	unsigned long n; u->header = h; u->dwarf = getsectiondata(h, "__TEXT", "__eh_frame", &n); u->dwarfLength = n; u->compact = getsectiondata(h, "__TEXT", "__unwind_info", &n); u->compactLength = n; return 1;
}
EXPORT int dladdr(const void *a, struct { const char *file; const void *base; const char *symbol; const void *address; } *info) { uint32_t i; const struct mach_header *h = imageFor(a, &i); if (!h) return 0; info->file = imageName(i); info->base = h; info->symbol = 0; info->address = 0; return 1; }
EXPORT char *dlerror(void) { return "not found"; }
// Classes that aren't in any library are those of the emulator.
EXPORT const char *class_getImageName(const void *class) { uint32_t i; if (!class) return 0; return imageFor(class, &i) ? imageName(i) : "/System/Library/Frameworks/Foundation.framework/Foundation"; }
// What debuggers, crash reporters and CydiaSubstrate read. The start is the same
// in every version of iOS, and version 15 is what iOS 12 and later have at least.
struct imageInfo { const struct mach_header *header; const char *path; uintptr_t modified; };
struct allImageInfos {
	uint32_t version, count; const struct imageInfo *images; void (*notification)(int mode, uint32_t count, const struct imageInfo *images);
	uint8_t detached, initialized; const struct mach_header *dyld; void *jit; const char *dyldVersion, *error; uintptr_t terminationFlags; void *symbolication; uintptr_t systemOrder, uuidCount; const void *uuids; struct allImageInfos *self;
	uintptr_t initialCount, errorKind; const char *errorClient, *errorTarget, *errorSymbol; uintptr_t cacheSlide; uint8_t cacheUUID[16]; uintptr_t cacheBase; uint64_t changed; const char *dyldPath; uint32_t ports[8]; uintptr_t reserved[16];
};
static void imagesChanged(int mode, uint32_t count, const struct imageInfo *images) {}
// There's no dyld, because the emulator does its work. But CydiaSubstrate finds
// out from its header what kind of processor this is, so there has to be one.
static const struct { struct mach_header header; struct segment text; } dyldImage = {{0xfeedfacf, 0x100000c, 0, 7, 1, sizeof(struct segment), 0, 0}, {0x19, sizeof(struct segment), "__TEXT", 0, 0x4000, 0, 0x4000, 5, 5, 0, 0}};
EXPORT const struct allImageInfos *_dyld_get_all_image_infos(void) {
	static struct allImageInfos all = {15, 0, 0, imagesChanged, 0, 1, &dyldImage.header, .dyldVersion = "1.0", .self = &all, .dyldPath = "/usr/lib/dyld"}; static _Atomic uint32_t lock;
	uint32_t zero = 0; while (!atomic_compare_exchange_strong(&lock, &zero, 1)) { zero = 0; sched_yield(); }
	uint32_t n = _dyld_image_count();
	if (n != all.count) {
		struct imageInfo *images = calloc(n, sizeof *images); for (uint32_t i = 0; i < n; i++) { images[i].header = _ipain_image(i, 0, 0); images[i].path = imageName(i); }
		// Somebody could still be reading the old list, so it stays.
		all.images = images; all.count = n; if (!all.initialCount) all.initialCount = n; all.changed = mach_absolute_time();
	}
	atomic_store(&lock, 0); return &all;
}

// === Thread-local variables ===
// Each thread has a table of blocks, one for each library that uses this. The
// address of the table is in a register that's meant for this.
struct tlv { void *thunk; unsigned long key; unsigned long offset; };
enum { TLS_MAX = 256 };
__attribute__((used)) static void *tlvSlow(struct tlv *v) {
	void **table; __asm__("mrs %0, tpidr_el0" : "=r"(table));
	if (!table) { table = calloc(TLS_MAX, sizeof *table); __asm__("msr tpidr_el0, %0" :: "r"(table)); }
	if (!table[v->key]) {
		const struct mach_header *h = _ipain_tls_image(v->key); intptr_t slide; uint64_t start = ~0ull, end = 0, size = 0;
		const struct section *d = findSection(h, 0, "", &slide, 0x11), *z = findSection(h, 0, "", &slide, 0x12);
		if (d) { start = d->addr; end = d->addr + d->size; } if (z) { if (z->addr < start) start = z->addr; if (z->addr + z->size > end) end = z->addr + z->size; }
		size = end - start; char *block = calloc(1, size + 16);
		if (d) memcpy(block + (d->addr - start), (void *)(d->addr + slide), d->size);
		table[v->key] = block;
	}
	return (char *)table[v->key] + v->offset;
}
// Has to keep all registers except for x0, x16 and x17.
__asm__(".globl __tlv_bootstrap\n.p2align 2\n__tlv_bootstrap:\n"
	"	ldr x16, [x0, #8]\n	mrs x17, tpidr_el0\n	cbz x17, 1f\n	ldr x17, [x17, x16, lsl #3]\n	cbz x17, 1f\n	ldr x16, [x0, #16]\n	add x0, x17, x16\n	ret\n"
	"1:	stp x29, x30, [sp, #-16]!\n	mov x29, sp\n	stp x1, x2, [sp, #-16]!\n	stp x3, x4, [sp, #-16]!\n	stp x5, x6, [sp, #-16]!\n	stp x7, x8, [sp, #-16]!\n	stp x9, x10, [sp, #-16]!\n	stp x11, x12, [sp, #-16]!\n	stp x13, x14, [sp, #-16]!\n	str x15, [sp, #-16]!\n"
	"	stp q0, q1, [sp, #-32]!\n	stp q2, q3, [sp, #-32]!\n	stp q4, q5, [sp, #-32]!\n	stp q6, q7, [sp, #-32]!\n	stp q16, q17, [sp, #-32]!\n	stp q18, q19, [sp, #-32]!\n	stp q20, q21, [sp, #-32]!\n	stp q22, q23, [sp, #-32]!\n	stp q24, q25, [sp, #-32]!\n	stp q26, q27, [sp, #-32]!\n	stp q28, q29, [sp, #-32]!\n	stp q30, q31, [sp, #-32]!\n"
	"	bl _tlvSlow\n"
	"	ldp q30, q31, [sp], #32\n	ldp q28, q29, [sp], #32\n	ldp q26, q27, [sp], #32\n	ldp q24, q25, [sp], #32\n	ldp q22, q23, [sp], #32\n	ldp q20, q21, [sp], #32\n	ldp q18, q19, [sp], #32\n	ldp q16, q17, [sp], #32\n	ldp q6, q7, [sp], #32\n	ldp q4, q5, [sp], #32\n	ldp q2, q3, [sp], #32\n	ldp q0, q1, [sp], #32\n"
	"	ldr x15, [sp], #16\n	ldp x13, x14, [sp], #16\n	ldp x11, x12, [sp], #16\n	ldp x9, x10, [sp], #16\n	ldp x7, x8, [sp], #16\n	ldp x5, x6, [sp], #16\n	ldp x3, x4, [sp], #16\n	ldp x1, x2, [sp], #16\n	ldp x29, x30, [sp], #16\n	ret\n"
	// These have to keep even more, but they also have nothing to do.
	".globl ___chkstk_darwin\n.p2align 2\n___chkstk_darwin:\n	ret\n");
struct atexit { void (*function)(void *); void *object; struct atexit *next; }; static unsigned long atexitKey; static _Atomic int atexitReady;
static void runAtexit(void *p) { for (struct atexit *a = p; a;) { struct atexit *next = a->next; a->function(a->object); free(a); a = next; } }
EXPORT void _tlv_atexit(void (*f)(void *), void *object) {
	int zero = 0; if (atomic_compare_exchange_strong(&atexitReady, &zero, 1)) { pthread_key_create(&atexitKey, runAtexit); atomic_store(&atexitReady, 2); } while (atomic_load(&atexitReady) != 2) sched_yield();
	struct atexit *a = malloc(sizeof *a); a->function = f; a->object = object; a->next = pthread_getspecific(atexitKey); pthread_setspecific(atexitKey, a);
}

// === Locks and waiting ===
EXPORT void os_unfair_lock_lock(_Atomic uint32_t *l) { uint32_t zero = 0; while (!atomic_compare_exchange_strong(l, &zero, 1)) { zero = 0; sched_yield(); } }
EXPORT int os_unfair_lock_trylock(_Atomic uint32_t *l) { uint32_t zero = 0; return atomic_compare_exchange_strong(l, &zero, 1); }
EXPORT void os_unfair_lock_unlock(_Atomic uint32_t *l) { atomic_store(l, 0); }
EXPORT void os_unfair_lock_lock_with_options(_Atomic uint32_t *l, uint32_t o) { os_unfair_lock_lock(l); }
EXPORT void os_unfair_lock_assert_owner(void *l) {} EXPORT void os_unfair_lock_assert_not_owner(void *l) {}
// Waking up too early is always allowed, so there's no need to really wait.
EXPORT int __ulock_wait(uint32_t op, void *a, uint64_t value, uint32_t timeout) { int same = (op & 0xff) == 3 ? *(volatile uint64_t *)a == value : *(volatile uint32_t *)a == (uint32_t)value; if (same) usleep(timeout && timeout < 1000 ? timeout : 1000); return 0; }
EXPORT int __ulock_wake(uint32_t op, void *a, uint64_t value) { return 0; }
EXPORT int os_sync_wait_on_address(void *a, uint64_t value, size_t size, uint32_t flags) { return __ulock_wait(size == 8 ? 3 : 1, a, value, 0); } EXPORT int os_sync_wake_by_address_any(void *a, size_t s, uint32_t f) { return 0; } EXPORT int os_sync_wake_by_address_all(void *a, size_t s, uint32_t f) { return 0; }

// === Program ===
static int argc_; static char **argv_, **envp_; EXPORT char **environ; EXPORT const char *__progname = "app";
extern void *pthread_self(void); static void *mainThread; EXPORT int pthread_main_np(void) { return pthread_self() == mainThread; }
__attribute__((constructor)) static void setUp(void) { mainThread = pthread_self(); _ipain_arguments(&argc_, &argv_, &envp_); environ = envp_; if (argc_) { const char *slash = strrchr(argv_[0], '/'); __progname = slash ? slash + 1 : argv_[0]; } }
EXPORT int *_NSGetArgc(void) { return &argc_; } EXPORT char ***_NSGetArgv(void) { return &argv_; } EXPORT char ***_NSGetEnviron(void) { return &environ; } EXPORT const char *getprogname(void) { return __progname; }
EXPORT _Noreturn void abort(void) { _ipain_abort("the app gave up (abort)"); __builtin_unreachable(); }
EXPORT _Noreturn void __assert_rtn(const char *function, const char *file, int line, const char *what) { char m[1024]; snprintf(m, sizeof m, "%s (%s:%d)", what, file ? file : "?", line); _ipain_abort(m); __builtin_unreachable(); }
EXPORT _Noreturn void __stack_chk_fail(void) { _ipain_abort("a buffer on the stack has overflowed"); __builtin_unreachable(); }
EXPORT _Noreturn void _exit(int status) { extern _Noreturn void exit(int); exit(status); }
EXPORT int raise(int s) { char m[40]; snprintf(m, sizeof m, "signal %d", s); if (s == 6 || s == 5 || s == 4) _ipain_abort(m); return 0; } EXPORT int kill(int pid, int s) { return s ? raise(s) : 0; }
EXPORT int backtrace(void **out, int size) { void **frame = __builtin_frame_address(0); int n = 0; while (frame && n < size && frame[1]) { out[n++] = frame[1]; if ((void **)frame[0] <= frame) break; frame = frame[0]; } return n; }
EXPORT char **backtrace_symbols(void *const *p, int n) { char **r = malloc(n * 32 + 8); char *s = (char *)(r + n); for (int i = 0; i < n; i++, s += 24) { r[i] = s; snprintf(s, 24, "%p", p[i]); } return r; }
EXPORT int os_system_version_get_current_version(struct { uint32_t a, b, c; } *v) { v->a = 15; v->b = 0; v->c = 0; return 0; }
QUIET(getuid, 501) QUIET(geteuid, 501) QUIET(getegid, 501) QUIET(getsid, 1, int p) EXPORT int getpgrp(void) { return getpid(); } QUIET(issetugid, 0) QUIET(setuid, 0, int u) QUIET(setgid, 0, int g) QUIET(seteuid, 0, int u) QUIET(setgroups, 0, int n, void *g) QUIET(getpriority, 0, int a, int b) QUIET(setpriority, 0, int a, int b, int c)
FAILS(fork) FAILS(execve, const char *p, void *a, void *e) FAILS(waitid, int a, int b, void *c, int d)
EXPORT int getrlimit(int r, uint64_t *l) { l[0] = r == 8 ? 256 : r == 3 ? 1 << 20 : ~0ull >> 1; l[1] = l[0]; return 0; } QUIET(setrlimit, 0, int r, void *l)
EXPORT int getrusage(int w, struct { timeval u, s; long rest[14]; } *r) { memset(r, 0, sizeof *r); uint64_t t = mach_absolute_time(); r->u.tv_sec = t / 1000000000; r->u.tv_usec = t % 1000000000 / 1000; return 0; }
QUIET(sigaltstack, 0, void *a, void *b) QUIET(pthread_sigmask, 0, int h, void *a, void *b) QUIET(pthread_atfork, 0, void *a, void *b, void *c) QUIET(pthread_setcancelstate, 0, int a, int *b) QUIET(pthread_mutexattr_setprotocol, 0, void *a, int b) QUIET(pthread_setname_np, 0, const char *n)
EXPORT int pthread_threadid_np(void *t, uint64_t *id) { *id = pthread_mach_thread_np(t ? t : pthread_self()); return 0; }
QUIET(sched_get_priority_max, 47, int p) QUIET(sched_get_priority_min, 15, int p) QUIET(qos_class_self, 0x15) QUIET(qos_class_main, 0x21)

// === Memory ===
EXPORT size_t malloc_good_size(size_t s) { return (s + 15) & ~15ul; } extern void *malloc_default_zone(void); EXPORT void *malloc_zone_from_ptr(const void *p) { return malloc_default_zone(); } EXPORT void malloc_zone_statistics(void *z, struct { unsigned blocks; size_t used, max, allocated; } *s) { memset(s, 0, sizeof *s); }
EXPORT unsigned long vm_page_mask = 16383; EXPORT unsigned long vm_kernel_page_mask = 16383; QUIET(msync, 0, void *a, size_t l, int f)
EXPORT int memset_s(void *d, size_t m, int c, size_t n) { memset(d, c, n < m ? n : m); return 0; }

// === Randomness, time ===
EXPORT void arc4random_buf(void *p, size_t n) { _ipain_random(p, n); } EXPORT int CCRandomGenerateBytes(void *p, size_t n) { _ipain_random(p, n); return 0; } EXPORT int getentropy(void *p, size_t n) { _ipain_random(p, n); return 0; } EXPORT int SecRandomCopyBytes(void *r, size_t n, void *p) { _ipain_random(p, n); return 0; }
EXPORT int clock_gettime(int id, timespec *t) { if (id == 0) { timeval v; gettimeofday(&v, 0); t->tv_sec = v.tv_sec; t->tv_nsec = v.tv_usec * 1000l; } else { uint64_t n = mach_absolute_time(); t->tv_sec = n / 1000000000; t->tv_nsec = n % 1000000000; } return 0; }
EXPORT uint64_t clock_gettime_nsec_np(int id) { timespec t; clock_gettime(id, &t); return t.tv_sec * 1000000000ull + t.tv_nsec; } EXPORT int clock_getres(int id, timespec *t) { if (t) { t->tv_sec = 0; t->tv_nsec = id ? 1 : 1000; } return 0; } EXPORT uint64_t mach_continuous_time(void) { return mach_absolute_time(); } EXPORT uint64_t mach_approximate_time(void) { return mach_absolute_time(); }

// === Files ===
EXPORT int pathconf(const char *p, int n) { return n == 4 ? 255 : n == 5 ? 1024 : -1; }
QUIET(chmod, 0, const char *p, int m) QUIET(fchmod, 0, int f, int m) QUIET(fchmodat, 0, int d, const char *p, int m, int f) QUIET(fchflags, 0, int f, int g) QUIET(lchflags, 0, const char *f, int g) QUIET(futimens, 0, int f, void *t) QUIET(utimensat, 0, int d, const char *p, void *t, int f) QUIET(utime, 0, const char *p, void *t) EXPORT void sync(void) {} QUIET(umask, 022, int m)
FAILS(link, const char *a, const char *b) FAILS(symlink, const char *a, const char *b) FAILS(mkfifo, const char *p, int m) FAILS(mknod, const char *p, int m, int d) FAILS(pipe, int *f) FAILS(kqueue) FAILS(kevent, int q, void *a, int n, void *b, int m, void *t) FAILS(getfsstat, void *b, int s, int f)
EXPORT int rmdir(const char *p) { return remove(p); }
EXPORT int openat(int d, const char *p, int f, ...) { valist a; va_start(a, f); int m = va_arg(a, int); va_end(a); return d == -2 || *p == '/' ? open(p, f, m) : fail(ENOSYS); } EXPORT int unlinkat(int d, const char *p, int f) { return d == -2 || *p == '/' ? remove(p) : fail(ENOSYS); } EXPORT void *fdopendir(int f) { fail(ENOSYS); return 0; }
EXPORT int open_dprotected_np(const char *p, int f, int c, int d, ...) { valist a; va_start(a, d); int m = va_arg(a, int); va_end(a); return open(p, f, m); }
EXPORT char *realpath$DARWIN_EXTSN(const char *p, char *out) {
	char full[2048], *o; if (!p) { fail(EINVAL); return 0; } if (*p == '/') strlcpy(full, p, sizeof full); else { getcwd(full, 1000); size_t n = strlen(full); full[n] = '/'; strlcpy(full + n + 1, p, 1000); }
	if (!out) out = malloc(1024); o = out; const char *s = full;
	while (*s) { while (*s == '/') s++; const char *e = s; while (*e && *e != '/') e++; size_t n = e - s; if (n == 2 && s[0] == '.' && s[1] == '.') { while (o > out && *--o != '/'); } else if (n && !(n == 1 && *s == '.')) { *o++ = '/'; memcpy(o, s, n); o += n; } s = e; }
	if (o == out) *o++ = '/'; *o = 0; char st[256]; return stat(out, st) ? (void *)0 : out;
}
static int makeTemporary(char *t, int suffix, int directory) { size_t n = strlen(t) - suffix; for (int tries = 0; tries < 100; tries++) { uint8_t r[6]; _ipain_random(r, 6); for (int i = 0; i < 6; i++) t[n - 6 + i] = "abcdefghijklmnopqrstuvwxyz012345"[r[i] & 31]; int f = directory ? mkdir(t, 0700) : open(t, 0xa02, 0600); if (f >= 0) return f; } return -1; }
EXPORT int mkstemp(char *t) { return makeTemporary(t, 0, 0); } EXPORT int mkstemps(char *t, int s) { return makeTemporary(t, s, 0); } EXPORT char *mkdtemp(char *t) { return makeTemporary(t, 0, 1) < 0 ? 0 : t; }
EXPORT void *copyfile_state_alloc(void) { return calloc(1, 16); } EXPORT int copyfile_state_free(void *s) { free(s); return 0; }
EXPORT int fcopyfile(int a, int b, void *s, uint32_t f) { char *t = malloc(65536); long n; while ((n = read(a, t, 65536)) > 0) if (write(b, t, n) != n) { n = -1; break; } free(t); return n < 0 ? -1 : 0; }
EXPORT long getline(char **line, size_t *size, FILE *f) { size_t n = 0; int c; while ((c = fgetc(f)) >= 0) { if (n + 2 > *size) *line = realloc(*line, *size = *size * 2 + 128); (*line)[n++] = c; if (c == '\n') break; } if (!n) return -1; (*line)[n] = 0; return n; }

// === Signals ===
// Only raise() could send one, so handlers never get called. But apps want to
// find the ones they set, for example to call an older one from a newer one.
struct action { void *handler; uint32_t mask; int flags; }; static struct action actions[32];
EXPORT int sigaction(int n, const struct action *new, struct action *old) { if (n < 1 || n > 31 || (new && (n == 9 || n == 17))) return fail(EINVAL); struct action before = actions[n]; if (new) actions[n] = *new; if (old) *old = before; return 0; }
EXPORT void *signal(int n, void *handler) { struct action a = {handler, 0, 2}, old; return sigaction(n, &a, &old) ? (void *)-1 : old.handler; }
EXPORT int sigemptyset(uint32_t *s) { *s = 0; return 0; } EXPORT int sigfillset(uint32_t *s) { *s = ~0u; return 0; }
#define SIGNAL_SET(name, result, ...) EXPORT int name(__VA_ARGS__, int n) { if (n < 1 || n > 32) return fail(EINVAL); uint32_t bit = 1u << (n - 1); result; }
SIGNAL_SET(sigaddset, *s |= bit; return 0, uint32_t *s) SIGNAL_SET(sigdelset, *s &= ~bit; return 0, uint32_t *s) SIGNAL_SET(sigismember, return (*s & bit) != 0, const uint32_t *s)

// === Users and network ===
struct passwd { char *name, *password; unsigned uid, gid; long change; char *class, *gecos, *dir, *shell; long expire; }; static struct passwd mobile = {"mobile", "*", 501, 501, 0, "", "Mobile User", "/var/mobile", "/bin/sh", 0};
EXPORT struct passwd *getpwuid(unsigned u) { return &mobile; } EXPORT struct passwd *getpwnam(const char *n) { return &mobile; } EXPORT int getpwuid_r(unsigned u, struct passwd *p, char *b, size_t l, struct passwd **r) { *p = mobile; *r = p; return 0; } EXPORT int getpwnam_r(const char *n, struct passwd *p, char *b, size_t l, struct passwd **r) { return getpwuid_r(0, p, b, l, r); } EXPORT int getgrgid_r(unsigned g, void *p, char *b, size_t l, void **r) { *r = 0; return 0; } EXPORT int getgrouplist(const char *n, int g, int *o, int *c) { o[0] = g; *c = 1; return 0; } EXPORT int getgroups$DARWIN_EXTSN(int n, int *g) { return 0; }
EXPORT int getdomainname(char *n, int l) { if (l) *n = 0; return 0; } EXPORT unsigned if_nametoindex(const char *n) { return !strcmp(n, "lo0") ? 1 : !strcmp(n, "en0") ? 2 : 0; } EXPORT char *if_indextoname(unsigned i, char *n) { return i == 1 ? strcpy(n, "lo0") : i == 2 ? strcpy(n, "en0") : 0; } EXPORT const char *gai_strerror(int e) { return "network error"; }
FAILS(getnameinfo, void *a, int l, char *h, int hl, char *s, int sl, int f) FAILS(getpeername, int s, void *a, void *l) FAILS(getpeereid, int s, void *u, void *g) FAILS(connectx, int s) FAILS(disconnectx, int s, int a, int c) FAILS(recvmsg, int s, void *m, int f) FAILS(sendmsg, int s, void *m, int f) EXPORT void *gethostbyaddr(const void *a, int l, int t) { return 0; }

// === Logging ===
EXPORT struct { void *isa; long rest[7]; } _os_log_default; EXPORT void *os_log_create(const char *a, const char *b) { return &_os_log_default; } // Debug and info messages usually aren't shown.
EXPORT int os_log_type_enabled(void *l, uint8_t t) { return t != 1 && t != 2; }
 EXPORT int os_signpost_enabled(void *l) { return 0; } EXPORT uint64_t os_signpost_id_generate(void *l) { return 1; } EXPORT uint64_t os_signpost_id_make_with_pointer(void *l, void *p) { return 1; } EXPORT void _os_signpost_emit_with_name_impl(void) {} EXPORT size_t _os_log_pack_size(size_t s) { return s + 64; } EXPORT void *_os_log_pack_fill(void *p, size_t s, int e, void *d, const char *f) { return (char *)p + 32; } EXPORT void os_log_pack_send(void *p, void *l, uint8_t t) {} EXPORT void *_os_signpost_pack_fill(void *p) { return (char *)p + 32; } EXPORT void _os_signpost_pack_send(void) {}
EXPORT int asl_log(void *c, void *m, int l, const char *f, ...) { if (l > 5) return 0; char s[2048]; valist a; va_start(a, f); vsnprintf(s, sizeof s, f, a); va_end(a); printf("%s\n", s); return 0; } EXPORT void syslog(int p, const char *f, ...) { char m[1024]; valist a; va_start(a, f); vsnprintf(m, sizeof m, f, a); va_end(a); printf("%s\n", m); }
EXPORT void os_release(void *o) { extern void objc_release(void *); objc_release(o); } EXPORT void *os_retain(void *o) { extern void *objc_retain(void *); return objc_retain(o); } EXPORT void *voucher_copy(void) { return 0; } EXPORT void *voucher_adopt(void *v) { return 0; }

// === Mach. Crash reporters use this, and it's fine if they can't. ===
#define KERN_FAILURE 5
QUIET(exception_raise, KERN_FAILURE) QUIET(exception_raise_state, KERN_FAILURE) QUIET(exception_raise_state_identity, KERN_FAILURE) QUIET(mach_port_mod_refs, 0) QUIET(mach_port_move_member, 0) QUIET(mach_port_request_notification, KERN_FAILURE) QUIET(mach_make_memory_entry_64, KERN_FAILURE) QUIET(task_get_exception_ports, KERN_FAILURE) QUIET(task_swap_exception_ports, KERN_FAILURE) QUIET(thread_get_exception_ports, KERN_FAILURE) QUIET(thread_swap_exception_ports, KERN_FAILURE) QUIET(vm_map, KERN_FAILURE)
EXPORT int vm_read_overwrite(unsigned t, void *a, size_t n, void *o, size_t *r) { memcpy(o, a, n); *r = n; return 0; } EXPORT int host_statistics64(unsigned h, int f, uint32_t *o, uint32_t *c) { memset(o, 0, *c * 4); o[0] = 65536; return 0; } EXPORT int8_t NDR_record[8] = {0, 0, 0, 0, 1};

// === Text with locales. There is only one. ===
static struct { int x; } theLocale; EXPORT locale_t newlocale(int m, const char *n, locale_t b) { return &theLocale; } EXPORT int freelocale(locale_t l) { return 0; } EXPORT locale_t uselocale(locale_t l) { return &theLocale; } EXPORT locale_t duplocale(locale_t l) { return &theLocale; }
extern void *localeconv(void); EXPORT void *localeconv_l(locale_t l) { return localeconv(); } EXPORT int ___mb_cur_max_l(locale_t l) { return 4; } EXPORT int ___mb_cur_max(void) { return 4; }
extern int __maskrune(int, unsigned long); EXPORT int __maskrune_l(int c, unsigned long m, locale_t l) { return __maskrune(c, m); } EXPORT int ___tolower_l(int c, locale_t l) { return tolower(c); } EXPORT int ___toupper_l(int c, locale_t l) { return toupper(c); }
EXPORT int asprintf(char **o, const char *f, ...); EXPORT int vasprintf(char **o, const char *f, valist a) { valist b; va_copy(b, a); int n = vsnprintf(0, 0, f, b); va_end(b); *o = malloc(n + 1); return vsnprintf(*o, n + 1, f, a); }
EXPORT int asprintf(char **o, const char *f, ...) { valist a; va_start(a, f); int n = vasprintf(o, f, a); va_end(a); return n; } EXPORT int asprintf_l(char **o, locale_t l, const char *f, ...) { valist a; va_start(a, f); int n = vasprintf(o, f, a); va_end(a); return n; } EXPORT int snprintf_l(char *o, size_t s, locale_t l, const char *f, ...) { valist a; va_start(a, f); int n = vsnprintf(o, s, f, a); va_end(a); return n; } EXPORT int vsnprintf_l(char *o, size_t s, locale_t l, const char *f, valist a) { return vsnprintf(o, s, f, a); } EXPORT int sscanf_l(const char *s, locale_t l, const char *f, ...) { valist a; va_start(a, f); int n = vsscanf(s, f, a); va_end(a); return n; }
EXPORT int vdprintf(int d, const char *f, valist a) { char *s; int n = vasprintf(&s, f, a); write(d, s, n); free(s); return n; }
EXPORT int strerror_r(int e, char *b, size_t n) { strlcpy(b, strerror(e), n); return 0; } EXPORT size_t strnlen(const char *s, size_t n) { size_t i = 0; while (i < n && s[i]) i++; return i; }
EXPORT double strtod_l(const char *s, char **e, locale_t l) { return strtod(s, e); } EXPORT float strtof_l(const char *s, char **e, locale_t l) { return strtod(s, e); } EXPORT long double strtold(const char *s, char **e) { return strtod(s, e); } EXPORT long double strtold_l(const char *s, char **e, locale_t l) { return strtod(s, e); }
static uint64_t parseUnsigned(const char *s, char **e, int base, int *negative, int *any) { while (*s == ' ' || (*s >= 9 && *s <= 13)) s++; *negative = 0; if (*s == '-' || *s == '+') *negative = *s++ == '-'; if ((base == 0 || base == 16) && s[0] == '0' && (s[1] | 32) == 'x') { s += 2; base = 16; } else if (!base) base = *s == '0' ? 8 : 10; uint64_t r = 0; *any = 0; for (;; s++) { int d = *s >= '0' && *s <= '9' ? *s - '0' : (*s | 32) >= 'a' && (*s | 32) <= 'z' ? (*s | 32) - 'a' + 10 : 99; if (d >= base) break; r = r * base + d; *any = 1; } if (e) *e = (char *)s; return r; }
EXPORT long long strtoll(const char *s, char **e, int b) { int n, a; uint64_t r = parseUnsigned(s, e, b, &n, &a); if (!a && e) *e = (char *)s; return n ? r > INT64_MAX ? INT64_MIN : -(long long)r : r > INT64_MAX ? INT64_MAX : (long long)r; } EXPORT unsigned long long strtoull(const char *s, char **e, int b) { int n, a; uint64_t r = parseUnsigned(s, e, b, &n, &a); if (!a && e) *e = (char *)s; return n ? -r : r; } EXPORT long strtol(const char *s, char **e, int b) { return strtoll(s, e, b); } EXPORT unsigned long strtoul(const char *s, char **e, int b) { return strtoull(s, e, b); } EXPORT long atol(const char *s) { return strtoll(s, 0, 10); } EXPORT int atoi(const char *s) { return (int)strtoll(s, 0, 10); } EXPORT long long strtoll_l(const char *s, char **e, int b, locale_t l) { return strtoll(s, e, b); } EXPORT unsigned long long strtoull_l(const char *s, char **e, int b, locale_t l) { return strtoull(s, e, b); }
EXPORT int strcoll_l(const char *a, const char *b, locale_t l) { return strcmp(a, b); } EXPORT size_t strxfrm_l(char *a, const char *b, size_t n, locale_t l) { if (n) strlcpy(a, b, n); return strlen(b); } EXPORT size_t strftime_l(char *o, size_t n, const char *f, const void *t, locale_t l) { return strftime(o, n, f, t); }
static int decode(const char *s, size_t n, wchar *o) { if (!n) return -2; uint8_t c = *s; int k = c < 0x80 ? 1 : c < 0xc2 ? -1 : c < 0xe0 ? 2 : c < 0xf0 ? 3 : c < 0xf5 ? 4 : -1; if (k < 0) return -1; if ((size_t)k > n) return -2; wchar w = k == 1 ? c : c & (0x7f >> k); for (int i = 1; i < k; i++) { if ((s[i] & 0xc0) != 0x80) return -1; w = w << 6 | (s[i] & 0x3f); } if (o) *o = w; return w ? k : 0; }
static int encode(char *o, wchar c) { if (c < 0x80) { o[0] = c; return 1; } int k = c < 0x800 ? 2 : c < 0x10000 ? 3 : 4; for (int i = k - 1; i; i--, c >>= 6) o[i] = 0x80 | (c & 0x3f); o[0] = (0xf00 >> k & 0xff) | c; return k; }
EXPORT size_t mbrtowc_l(wchar *o, const char *s, size_t n, void *st, locale_t l) { if (!s) return 0; int k = decode(s, n, o); if (k == -1) *__error() = 92; return (long)k; } EXPORT size_t mbrlen_l(const char *s, size_t n, void *st, locale_t l) { return mbrtowc_l(0, s, n, st, l); } EXPORT int mbtowc_l(wchar *o, const char *s, size_t n, locale_t l) { return s ? (int)mbrtowc_l(o, s, n, 0, l) : 0; } EXPORT size_t wcrtomb_l(char *o, wchar c, void *st, locale_t l) { return o ? encode(o, c) : 1; } EXPORT int btowc_l(int c, locale_t l) { return c >= 0 && c < 0x80 ? c : -1; } EXPORT int wctob_l(int c, locale_t l) { return c >= 0 && c < 0x80 ? c : -1; }
EXPORT size_t mbsnrtowcs_l(wchar *o, const char **s, size_t nms, size_t len, void *st, locale_t l) { size_t n = 0; const char *p = *s, *e = p + nms; while (p < e && (!o || n < len)) { wchar w; int k = decode(p, e - p, &w); if (k < 0) { if (k == -2) break; *__error() = 92; return -1; } if (o) o[n] = w; if (!k) { p = 0; break; } p += k; n++; } if (o) *s = p; return n; } EXPORT size_t mbsrtowcs_l(wchar *o, const char **s, size_t len, void *st, locale_t l) { return mbsnrtowcs_l(o, s, strlen(*s) + 1, len, st, l); }
EXPORT size_t wcsnrtombs_l(char *o, const wchar **s, size_t nwc, size_t len, void *st, locale_t l) { size_t n = 0; const wchar *p = *s; for (; nwc; nwc--, p++) { char b[4]; int k = encode(b, *p); if (o && n + k > len) break; if (o) memcpy(o + n, b, k); if (!*p) { p = 0; break; } n += k; } if (o) *s = p; return n; }
EXPORT int wcscoll_l(const wchar *a, const wchar *b, locale_t l) { while (*a && *a == *b) a++, b++; return *a < *b ? -1 : *a > *b; } EXPORT size_t wcsxfrm_l(wchar *o, const wchar *s, size_t n, locale_t l) { size_t k = wcslen(s); if (n) { size_t m = k < n ? k : n - 1; memcpy(o, s, m * 4); o[m] = 0; } return k; }
static char *narrow(const wchar *s) { static __thread char b[128]; int i = 0; for (; i < 127 && s[i] > 0 && s[i] < 128; i++) b[i] = s[i]; b[i] = 0; return b; }
#define WIDE(T, name, f, ...) EXPORT T name(const wchar *s, wchar **e, ##__VA_ARGS__) { char *b = narrow(s), *x; T r = f; if (e) *e = (wchar *)s + (x - b); return r; }
EXPORT double wcstod(const wchar *s, wchar **e) { char *b = narrow(s), *x; double r = strtod(b, &x); if (e) *e = (wchar *)s + (x - b); return r; } EXPORT float wcstof(const wchar *s, wchar **e) { return wcstod(s, e); } EXPORT long double wcstold(const wchar *s, wchar **e) { return wcstod(s, e); } EXPORT long long wcstoll(const wchar *s, wchar **e, int b) { char *n = narrow(s), *x; long long r = strtoll(n, &x, b); if (e) *e = (wchar *)s + (x - n); return r; } EXPORT unsigned long long wcstoull(const wchar *s, wchar **e, int b) { char *n = narrow(s), *x; unsigned long long r = strtoull(n, &x, b); if (e) *e = (wchar *)s + (x - n); return r; }
EXPORT int getwc(FILE *f) { return fgetc(f); } EXPORT int fputwc(wchar c, FILE *f) { char b[4]; fwrite(b, 1, encode(b, c), f); return c; } extern int ungetc(int, FILE *); EXPORT int ungetwc(int c, FILE *f) { return ungetc(c, f); } EXPORT void *catopen(const char *n, int f) { return (void *)-1; } EXPORT char *catgets(void *c, int s, int m, const char *d) { return (char *)d; } EXPORT int catclose(void *c) { return -1; }
EXPORT int u_toupper(int c) { return toupper(c); } EXPORT int uuid_parse(const char *s, uint8_t *u) { for (int i = 0; i < 16; i++) { if (*s == '-') s++; char b[3] = {s[0], s[0] ? s[1] : 0, 0}; char *e; u[i] = strtol(b, &e, 16); if (e != b + 2) return -1; s += 2; } return *s ? -1 : 0; } EXPORT void uuid_generate_random(uint8_t *u) { _ipain_random(u, 16); u[6] = (u[6] & 15) | 0x40; u[8] = (u[8] & 63) | 0x80; } EXPORT void uuid_generate(uint8_t *u) { uuid_generate_random(u); } EXPORT void uuid_unparse(const uint8_t *u, char *s) { for (int i = 0; i < 16; i++) { if (i == 4 || i == 6 || i == 8 || i == 10) *s++ = '-'; snprintf(s, 3, "%02X", u[i]); s += 2; } }

// === Maths ===
double exp(double); double log(double); double sin(double); double sqrt(double); double fabs(double); double floor(double); double fmod(double, double); double nearbyint(double); double cbrt(double); double hypot(double, double);
EXPORT double __exp10(double x) { return pow(10, x); } EXPORT float __exp10f(float x) { return pow(10, x); } EXPORT double cbrt(double x) { if (!x || x != x) return x; double a = fabs(x), r = pow(a, 1.0 / 3); r -= (r * r * r - a) / (3 * r * r); return x < 0 ? -r : r; } EXPORT float cbrtf(float x) { return cbrt(x); } EXPORT double fdim(double a, double b) { return a > b ? a - b : 0; } EXPORT float fdimf(float a, float b) { return a > b ? a - b : 0; } EXPORT float hypotf(float a, float b) { return sqrt((double)a * a + (double)b * b); }
EXPORT double erf(double x) { double t = 1 / (1 + 0.5 * fabs(x)), r = 1 - t * exp(-x * x - 1.26551223 + t * (1.00002368 + t * (0.37409196 + t * (0.09678418 + t * (-0.18628806 + t * (0.27886807 + t * (-1.13520398 + t * (1.48851587 + t * (-0.82215223 + t * 0.17087277))))))))); return x < 0 ? -r : r; } EXPORT double erfc(double x) { return 1 - erf(x); } EXPORT float erff(float x) { return erf(x); } EXPORT float erfcf(float x) { return erfc(x); }
EXPORT double lgamma_r(double x, int *s) { *s = 1; if (x < 0.5) { double y = sin(3.14159265358979324 * x); if (y < 0) *s = -1; int t; return log(3.14159265358979324 / fabs(y)) - lgamma_r(1 - x, &t); } static const double c[] = {676.5203681218851, -1259.1392167224028, 771.32342877765313, -176.61502916214059, 12.507343278686905, -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7}; double a = 0.99999999999980993, t = x + 6.5; x -= 1; for (int i = 0; i < 8; i++) a += c[i] / (x + i + 1); return 0.91893853320467274 + (x + 0.5) * log(t) - t + log(a); } EXPORT float lgammaf_r(float x, int *s) { return lgamma_r(x, s); } EXPORT double lgamma(double x) { int s; return lgamma_r(x, &s); } EXPORT double tgamma(double x) { int s; double r = exp(lgamma_r(x, &s)); return s * r; } EXPORT float tgammaf(float x) { return tgamma(x); }
EXPORT double logb(double x) { union { double d; uint64_t u; } v = {x}; int e = v.u >> 52 & 0x7ff; return x == 0 ? -1.0 / 0 : e == 0x7ff ? x * x : e ? e - 1023 : logb(x * 0x1p52) - 52; } EXPORT float logbf(float x) { return logb(x); } EXPORT double nextafter(double x, double y) { if (x != x || y != y || x == y) return y; union { double d; uint64_t u; } v = {x}; if (!x) { v.u = 1; return y > 0 ? v.d : -v.d; } v.u += (x < y) == (x > 0) ? 1 : -1; return v.d; } EXPORT float nextafterf(float x, float y) { if (x != x || y != y || x == y) return y; union { float d; uint32_t u; } v = {x}; if (!x) { v.u = 1; return y > 0 ? v.d : -v.d; } v.u += (x < y) == (x > 0) ? 1 : -1; return v.d; }
EXPORT double remquo(double x, double y, int *q) { double n = nearbyint(x / y); *q = (int)fmod(n, 0x1p31); return x - n * y; } EXPORT float remquof(float x, float y, int *q) { return remquo(x, y, q); } EXPORT double remainder(double x, double y) { int q; return remquo(x, y, &q); } EXPORT float remainderf(float x, float y) { return remainder(x, y); } EXPORT float nanf(const char *t) { return __builtin_nanf(""); }
typedef unsigned __int128 u128; typedef __int128 i128;
static u128 divide(u128 a, u128 b, u128 *rest) { if (!(a >> 64) && !(b >> 64)) { *rest = (uint64_t)a % (uint64_t)b; return (uint64_t)a / (uint64_t)b; } u128 q = 0, r = 0; for (int i = 127; i >= 0; i--) { r = r << 1 | (a >> i & 1); if (r >= b) { r -= b; q |= (u128)1 << i; } } *rest = r; return q; }
EXPORT u128 __udivti3(u128 a, u128 b) { u128 r; return divide(a, b, &r); } EXPORT u128 __umodti3(u128 a, u128 b) { u128 r; divide(a, b, &r); return r; } EXPORT i128 __divti3(i128 a, i128 b) { u128 r, q = divide(a < 0 ? -(u128)a : a, b < 0 ? -(u128)b : b, &r); return (a < 0) != (b < 0) ? -q : q; } EXPORT i128 __modti3(i128 a, i128 b) { u128 r; divide(a < 0 ? -(u128)a : a, b < 0 ? -(u128)b : b, &r); return a < 0 ? -r : r; }

// === Reference counting with the object in any register ===
// The compiler uses these to make code smaller. They keep all registers, except
// that retaining also returns the object.
#define RETAIN(n) ".globl _objc_retain_x" #n "\n.p2align 2\n_objc_retain_x" #n ":\n	mov x16, x" #n "\n	b _ipainRetain\n.globl _objc_release_x" #n "\n.p2align 2\n_objc_release_x" #n ":\n	mov x16, x" #n "\n	b _ipainRelease\n"
#define KEEP(first) "	stp x29, x30, [sp, #-16]!\n	mov x29, sp\n	stp " first ", x1, [sp, #-16]!\n	stp x2, x3, [sp, #-16]!\n	stp x4, x5, [sp, #-16]!\n	stp x6, x7, [sp, #-16]!\n	stp x8, x9, [sp, #-16]!\n	stp x10, x11, [sp, #-16]!\n	stp x12, x13, [sp, #-16]!\n	stp x14, x15, [sp, #-16]!\n	mov x0, x16\n"
#define RESTORE "	ldp x14, x15, [sp], #16\n	ldp x12, x13, [sp], #16\n	ldp x10, x11, [sp], #16\n	ldp x8, x9, [sp], #16\n	ldp x6, x7, [sp], #16\n	ldp x4, x5, [sp], #16\n	ldp x2, x3, [sp], #16\n	ldp x0, x1, [sp], #16\n	ldp x29, x30, [sp], #16\n	ret\n"
__asm__(RETAIN(1) RETAIN(2) RETAIN(3) RETAIN(4) RETAIN(5) RETAIN(6) RETAIN(7) RETAIN(8) RETAIN(9) RETAIN(10) RETAIN(11) RETAIN(12) RETAIN(13) RETAIN(14) RETAIN(15) RETAIN(19) RETAIN(20) RETAIN(21) RETAIN(22) RETAIN(23) RETAIN(24) RETAIN(25) RETAIN(26) RETAIN(27) RETAIN(28)
	".p2align 2\n_ipainRetain:\n" KEEP("x16") "	bl _objc_retain\n" RESTORE ".p2align 2\n_ipainRelease:\n" KEEP("x0") "	bl _objc_release\n" RESTORE);
EXPORT void *objc_claimAutoreleasedReturnValue(void *o) { extern void *objc_retain(void *); return objc_retain(o); }

// === More that game engines use ===
// Registers that functions have to keep: x19 to x30, sp, d8 to d15
__asm__(".globl _setjmp\n.globl __setjmp\n.globl _sigsetjmp\n.p2align 2\n_setjmp:\n__setjmp:\n_sigsetjmp:\n"
	"	stp x19, x20, [x0]\n	stp x21, x22, [x0, #16]\n	stp x23, x24, [x0, #32]\n	stp x25, x26, [x0, #48]\n	stp x27, x28, [x0, #64]\n	stp x29, x30, [x0, #80]\n	mov x9, sp\n	str x9, [x0, #96]\n	stp d8, d9, [x0, #112]\n	stp d10, d11, [x0, #128]\n	stp d12, d13, [x0, #144]\n	stp d14, d15, [x0, #160]\n	mov w0, #0\n	ret\n"
	".globl _longjmp\n.globl __longjmp\n.globl _siglongjmp\n_longjmp:\n__longjmp:\n_siglongjmp:\n"
	"	ldp x19, x20, [x0]\n	ldp x21, x22, [x0, #16]\n	ldp x23, x24, [x0, #32]\n	ldp x25, x26, [x0, #48]\n	ldp x27, x28, [x0, #64]\n	ldp x29, x30, [x0, #80]\n	ldr x9, [x0, #96]\n	mov sp, x9\n	ldp d8, d9, [x0, #112]\n	ldp d10, d11, [x0, #128]\n	ldp d12, d13, [x0, #144]\n	ldp d14, d15, [x0, #160]\n	cmp w1, #0\n	csinc w0, w1, wzr, ne\n	ret\n");
EXPORT double difftime(long a, long b) { return a - b; } EXPORT double scalbn(double x, int n) { extern double ldexp(double, int); return ldexp(x, n); } EXPORT float scalbnf(float x, int n) { return scalbn(x, n); }
struct fenv { uint64_t fpsr, fpcr; }; EXPORT const struct fenv _FE_DFL_ENV = {0, 0};
EXPORT int fegetenv(struct fenv *e) { __asm__("mrs %0, fpsr\n mrs %1, fpcr" : "=r"(e->fpsr), "=r"(e->fpcr)); return 0; } EXPORT int fesetenv(const struct fenv *e) { __asm__("msr fpsr, %0\n msr fpcr, %1" :: "r"(e->fpsr), "r"(e->fpcr)); return 0; } QUIET(fesetround, 0, int r) QUIET(fegetround, 0) QUIET(feclearexcept, 0, int e) QUIET(fetestexcept, 0, int e)
EXPORT void OSSpinLockLock(_Atomic uint32_t *l) { os_unfair_lock_lock(l); } EXPORT void OSSpinLockUnlock(_Atomic uint32_t *l) { atomic_store(l, 0); } EXPORT int OSSpinLockTry(_Atomic uint32_t *l) { return os_unfair_lock_trylock(l); }
EXPORT int64_t OSAtomicAdd64Barrier(int64_t a, _Atomic int64_t *p) { return atomic_fetch_add(p, a) + a; } EXPORT int64_t OSAtomicAdd64(int64_t a, _Atomic int64_t *p) { return atomic_fetch_add(p, a) + a; }

// === Kinds of processors ===
struct archInfo { const char *name; int type, subtype, order; const char *description; };
static const struct archInfo archs[] = {{"arm64", 0x100000c, 0, 1, "ARM64"}, {"arm64v8", 0x100000c, 1, 1, "ARM64 v8"}, {"arm64e", 0x100000c, 2, 1, "ARM64E"}, {"armv7", 12, 9, 1, "arm v7"}, {"armv7s", 12, 11, 1, "arm v7s"}, {"armv6", 12, 6, 1, "arm v6"}, {"x86_64", 0x1000007, 3, 1, "Intel x86-64"}, {"i386", 7, 3, 1, "Intel 80x86"}, {0}};
EXPORT const struct archInfo *NXGetAllArchInfos(void) { return archs; } EXPORT const struct archInfo *NXGetLocalArchInfo(void) { return archs; } EXPORT void NXFreeArchInfo(const struct archInfo *a) {}
EXPORT const struct archInfo *NXGetArchInfoFromName(const char *n) { for (const struct archInfo *a = archs; a->name; a++) if (!strcmp(a->name, n)) return a; return 0; }
// The highest byte of a subtype is for flags. -1 means any.
EXPORT const struct archInfo *NXGetArchInfoFromCpuType(int type, int subtype) { for (const struct archInfo *a = archs; a->name; a++) if (a->type == type && (subtype == -1 || a->subtype == (subtype & 0xffffff))) return a; return 0; }
struct fatArch { int type, subtype; uint32_t offset, size, align; }; struct fatArch64 { int type, subtype; uint64_t offset, size; uint32_t align, reserved; };
/// How well code for one processor (`b`) runs on another: 0 if it doesn't
static int archFits(int type, int a, int typeB, int b) {
	a &= 0xffffff; b &= 0xffffff; if (type != typeB) return 0; if (a == b) return 100;
	// arm64e can run the others, but not the other way around.
	if (type == 0x100000c) return b == 1 ? 2 : b == 0 ? 1 : 0;
	if (type == 12) { static const uint8_t order[] = {0, 5, 8, 7, 6, 9, 11}; int x = -1, y = -1; for (int i = 0; i < 7; i++) { if (order[i] == a) x = i; if (order[i] == b) y = i; } return y >= 0 && y < x ? y + 1 : 0; }
	return b == 3 || b == 0;
}
#define BEST(name, T) EXPORT T *name(int type, int subtype, T *archs, uint32_t n) { T *best = 0; int score = 0; for (uint32_t i = 0; i < n; i++) { int s = archFits(type, subtype, archs[i].type, archs[i].subtype); if (s > score) { score = s; best = &archs[i]; } } return best; }
BEST(NXFindBestFatArch, struct fatArch) BEST(NXFindBestFatArch_64, struct fatArch64)
// Before the functions above can be used, the app has to swap what it read.
static void swap32(void *p, unsigned long n) { for (uint32_t *w = p; n--; w++) *w = __builtin_bswap32(*w); }
EXPORT void swap_fat_header(void *h, int order) { swap32(h, 2); } EXPORT void swap_fat_arch(struct fatArch *a, uint32_t n, int order) { swap32(a, n * 5ul); }
EXPORT void swap_fat_arch_64(struct fatArch64 *a, uint32_t n, int order) { for (; n--; a++) { swap32(a, 2); a->offset = __builtin_bswap64(a->offset); a->size = __builtin_bswap64(a->size); swap32(&a->align, 2); } }
EXPORT void swap_mach_header(void *h, int order) { swap32(h, 7); } EXPORT void swap_mach_header_64(void *h, int order) { swap32(h, 8); } EXPORT void swap_load_command(void *c, int order) { swap32(c, 2); } EXPORT int NXHostByteOrder(void) { return 1; }

FAILS(dup2, int a, int b) FAILS(tcgetattr, int f, void *t) FAILS(tcsetattr, int f, int a, void *t) QUIET(tcflush, 0, int f, int a) QUIET(utimes, 0, const char *p, void *t) QUIET(setxattr, 0, const char *p, const char *n, void *v, size_t s, uint32_t o, int f) QUIET(removexattr, 0, const char *p, const char *n, int f) QUIET(__darwin_check_fd_set_overflow, 1, int n, const void *s, int u)
EXPORT int poll(struct { int fd; short events, revents; } *f, unsigned n, int timeout) { int ready = 0; for (unsigned i = 0; i < n; i++) { f[i].revents = f[i].fd < 0 ? 0 : f[i].events & 5; ready += f[i].revents != 0; } if (!ready && timeout) usleep(timeout < 0 || timeout > 10 ? 10000 : timeout * 1000); return ready; }
EXPORT int pthread_cond_timedwait_relative_np(void *c, void *m, const timespec *t) { extern int pthread_cond_timedwait(void *, void *, const timespec *); timeval v; gettimeofday(&v, 0); timespec e = {v.tv_sec + t->tv_sec, v.tv_usec * 1000l + t->tv_nsec}; if (e.tv_nsec >= 1000000000) { e.tv_sec++; e.tv_nsec -= 1000000000; } return pthread_cond_timedwait(c, m, &e); }

// === Read-write locks ===
// The first 8 bytes are a signature. After that, there's the number of readers,
// or -1 if there's a writer. Waiting is rare, so they all share one condition.
struct rwlock { long signature; int state; };
static struct { long signature; char rest[56]; } rwMutex = {0x32AAABA7};
static struct { long signature; char rest[40]; } rwCondition = {0x3CB0B1BB};
int pthread_mutex_lock(void *); int pthread_mutex_unlock(void *); int pthread_cond_wait(void *, void *); int pthread_cond_broadcast(void *);
static int rwTake(struct rwlock *l, int write, int wait) {
	int res = 0; pthread_mutex_lock(&rwMutex);
	while (write ? l->state != 0 : l->state < 0) { if (!wait) { res = 16; break; } pthread_cond_wait(&rwCondition, &rwMutex); }
	if (!res) l->state += write ? -1 : 1;
	pthread_mutex_unlock(&rwMutex); return res;
}
EXPORT int pthread_rwlock_init(struct rwlock *l, const void *a) { l->signature = 0x2DA8B3B4; l->state = 0; return 0; } EXPORT int pthread_rwlock_destroy(struct rwlock *l) { return 0; }
EXPORT int pthread_rwlock_rdlock(struct rwlock *l) { return rwTake(l, 0, 1); } EXPORT int pthread_rwlock_tryrdlock(struct rwlock *l) { return rwTake(l, 0, 0); }
EXPORT int pthread_rwlock_wrlock(struct rwlock *l) { return rwTake(l, 1, 1); } EXPORT int pthread_rwlock_trywrlock(struct rwlock *l) { return rwTake(l, 1, 0); }
EXPORT int pthread_rwlock_unlock(struct rwlock *l) { pthread_mutex_lock(&rwMutex); l->state = l->state < 0 ? 0 : l->state - 1; if (!l->state) pthread_cond_broadcast(&rwCondition); pthread_mutex_unlock(&rwMutex); return 0; }
EXPORT int pthread_rwlockattr_init(void *a) { return 0; } EXPORT int pthread_rwlockattr_destroy(void *a) { return 0; } EXPORT int pthread_rwlockattr_setpshared(void *a, int s) { return 0; }

// === International domain names ===
// Names that are plain ASCII already are the only ones that work.
struct uidnaInfo { int16_t size; int8_t isTransitional, reserved; uint32_t errors; int32_t reserved2, reserved3; };
EXPORT void *uidna_openUTS46(uint32_t options, int *status) { static int it; return &it; } EXPORT void uidna_close(void *u) {}
static int uidnaCopy(const uint16_t *s, int n, uint16_t *o, int capacity, struct uidnaInfo *info, int *status) { if (n < 0) for (n = 0; s[n]; n++); if (info) info->errors = 0; for (int i = 0; i < n; i++) { if (s[i] > 127 && info) info->errors |= 0x80; if (i < capacity) o[i] = s[i] >= 'A' && s[i] <= 'Z' ? s[i] + 32 : s[i]; } if (n < capacity) o[n] = 0; else if (n > capacity) *status = 15; return n; }
EXPORT int uidna_nameToASCII(void *u, const uint16_t *s, int n, uint16_t *o, int c, struct uidnaInfo *i, int *e) { return uidnaCopy(s, n, o, c, i, e); } EXPORT int uidna_nameToUnicode(void *u, const uint16_t *s, int n, uint16_t *o, int c, struct uidnaInfo *i, int *e) { return uidnaCopy(s, n, o, c, i, e); }

// === Functions of Swift libraries that are newer than the ones we have ===
struct frameRates { float minimum, maximum, preferred; };
/// CAFrameRateRange.init(minimum: Float, maximum: Float, preferred: Float?)
EXPORT struct frameRates frameRateRange(float minimum, float maximum, uint64_t preferred) __asm__("_$sSo16CAFrameRateRangeV10QuartzCoreE7minimum7maximum9preferredABSf_S2fSgtcfC");
struct frameRates frameRateRange(float minimum, float maximum, uint64_t preferred) { union { uint32_t i; float f; } p = {(uint32_t)preferred}; struct frameRates r = {minimum, maximum, preferred >> 32 & 1 ? 0 : p.f}; return r; }
