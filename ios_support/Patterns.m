/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// NSRegularExpression (a backtracking matcher for the syntax of ICU) and
// NSPredicate (with a parser for its format strings).
#import "internal.h"
typedef unsigned short unichar;
@interface NSString (IPPattern)
- (void)getCharacters:(unichar *)c range:(NSRange)r; - (float)floatValue; - (BOOL)boolValue; - (NSString *)capitalizedString; - (NSRange)rangeOfString:(NSString *)s options:(NSUInteger)o;
@end

// === Compiling ===
enum { CHAR, ANY, SET, START, END, BOUNDARY, NOTBOUNDARY, GROUP, REPEAT, BACKREF, LOOK, BEGIN, FINISH, FINISHLINE };
struct node {
	int type, value, minimum, maximum, group, count; BOOL lazy, possessive, negative, behind, ignoreCase, multiline, dotAll;
	uint32_t *ranges; // SET: pairs, or class letters with the highest bit set
	struct node ***branches; int *lengths; // GROUP, LOOK: alternatives
	struct node *inner; // REPEAT
};
struct compiler { const unichar *p, *end; int groups; BOOL ignoreCase, multiline, dotAll, comments, failed; NSMutableDictionary *names; };
static struct node *new(struct compiler *c, int type) { struct node *n = calloc(1, sizeof *n); n->type = type; n->ignoreCase = c->ignoreCase; n->multiline = c->multiline; n->dotAll = c->dotAll; return n; }
static BOOL isLower(uint32_t c) { return (c >= 'a' && c <= 'z') || (c >= 0xdf && c <= 0xff && c != 0xf7) || (c >= 0x430 && c <= 0x45f) || (c >= 0x3b1 && c <= 0x3c9); }
static uint32_t lower(uint32_t c) { return (c >= 'A' && c <= 'Z') || (c >= 0xc0 && c <= 0xde && c != 0xd7) || (c >= 0x391 && c <= 0x3a9) || (c >= 0x410 && c <= 0x42f) ? c + 32 : c >= 0x400 && c <= 0x40f ? c + 80 : c; }
static BOOL isUpper(uint32_t c) { return lower(c) != c; }
static BOOL isDigit(uint32_t c) { return c >= '0' && c <= '9'; }
static BOOL isSpace(uint32_t c) { return c == ' ' || (c >= 9 && c <= 13) || c == 0x85 || c == 0xa0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200a) || c == 0x2028 || c == 0x2029 || c == 0x202f || c == 0x205f || c == 0x3000; }
static BOOL isLetter(uint32_t c) { return (lower(c) >= 'a' && lower(c) <= 'z') || c == 0xaa || c == 0xb5 || c == 0xba || (c >= 0xc0 && c != 0xd7 && c != 0xf7 && c < 0x2000) || (c >= 0x2c00 && c < 0x2e00) || (c >= 0x3041 && c < 0xa000) || (c >= 0xa000 && c < 0xd7ff) || (c >= 0xf900 && c < 0xfe00) || (c >= 0xfe70 && c < 0xfeff) || (c >= 0xff66 && c < 0xffdd); }
static BOOL isWord(uint32_t c) { return isLetter(c) || isDigit(c) || c == '_'; }
static BOOL isPunctuation(uint32_t c) { return (c > 32 && c < 127 && !isLetter(c) && !isDigit(c)) || (c >= 0x2010 && c <= 0x2027) || (c >= 0x2030 && c <= 0x205e) || (c >= 0x3001 && c <= 0x3003) || c == 0xa1 || c == 0xbf; }
static BOOL inClass(uint32_t c, int k) { switch (k) { case 'd': return isDigit(c); case 'D': return !isDigit(c); case 'w': return isWord(c); case 'W': return !isWord(c); case 's': return isSpace(c); case 'S': return !isSpace(c); case 'h': return c == ' ' || c == 9 || c == 0xa0; case 'L': return isLetter(c); case 'l': return isLower(c); case 'u': return isUpper(c); case 'P': return isPunctuation(c); case 'N': return isDigit(c); case 'A': return c < 128; case 'a': return isLetter(c) || isDigit(c); case 'x': return isDigit(c) || (lower(c) >= 'a' && lower(c) <= 'f'); case 'C': return c < 32 || (c >= 127 && c < 160); } return NO; }
static void add(struct node *n, uint32_t a, uint32_t b) { n->ranges = realloc(n->ranges, (n->count + 1) * 8); n->ranges[n->count * 2] = a; n->ranges[n->count * 2 + 1] = b; n->count++; }
#define CLASS 0x80000000u
#define NEGATED 0x40000000u
static uint32_t hex(struct compiler *c, int digits) { uint32_t v = 0; for (int i = 0; i < digits && c->p < c->end && inClass(*c->p, 'x'); i++) { unichar d = *c->p++; v = v * 16 + (isDigit(d) ? d - '0' : lower(d) - 'a' + 10); } return v; }
static int property(struct compiler *c, BOOL posix) { char name[24]; int n = 0; while (c->p < c->end && *c->p != (posix ? ':' : '}')) { if (n < 23) name[n++] = *c->p; c->p++; } name[n] = 0; c->p += posix ? 2 : 1; static const struct { const char *name; int k; } names[] = {{"L", 'L'}, {"Letter", 'L'}, {"Alphabetic", 'L'}, {"alpha", 'L'}, {"Ll", 'l'}, {"Lower", 'l'}, {"lower", 'l'}, {"Lu", 'u'}, {"Upper", 'u'}, {"upper", 'u'}, {"P", 'P'}, {"Punct", 'P'}, {"punct", 'P'}, {"S", 'P'}, {"N", 'N'}, {"Nd", 'N'}, {"digit", 'N'}, {"Digit", 'N'}, {"Z", 's'}, {"Zs", 's'}, {"space", 's'}, {"White_Space", 's'}, {"ASCII", 'A'}, {"alnum", 'a'}, {"Alnum", 'a'}, {"xdigit", 'x'}, {"word", 'w'}, {"C", 'C'}, {"Cc", 'C'}, {"cntrl", 'C'}}; for (int i = 0; i < sizeof names / sizeof *names; i++) if (!strcmp(names[i].name, name)) return names[i].k; return 'L'; }
/// After a backslash. Returns a character, or a class with the CLASS bit.
static uint32_t escaped(struct compiler *c) {
	if (c->p >= c->end) { c->failed = YES; return 0; } unichar e = *c->p++;
	switch (e) { case 'n': return 10; case 't': return 9; case 'r': return 13; case 'f': return 12; case 'a': return 7; case 'e': return 27; case 'v': return 11; case '0': return 0; case 'x': if (c->p < c->end && *c->p == '{') { c->p++; uint32_t v = hex(c, 8); c->p++; return v; } return hex(c, 2); case 'u': return hex(c, 4); case 'U': return hex(c, 8); case 'd': case 'D': case 'w': case 'W': case 's': case 'S': case 'h': return CLASS | e; case 'p': case 'P': if (c->p < c->end && *c->p == '{') { c->p++; BOOL no = e == 'P'; if (c->p < c->end && *c->p == '^') { no = !no; c->p++; } return CLASS | (no ? NEGATED : 0) | property(c, NO); } return CLASS | 'L'; }
	return e;
}
static struct node *set(struct compiler *c) {
	struct node *n = new(c, SET); if (c->p < c->end && *c->p == '^') { n->negative = YES; c->p++; } BOOL first = YES;
	while (c->p < c->end && (*c->p != ']' || first)) {
		first = NO; uint32_t a = *c->p++;
		if (a == '[') { if (c->p < c->end && *c->p == ':') { c->p++; add(n, CLASS | property(c, YES), 0); continue; } c->p--; c->p++; struct node *s = set(c); if (s->negative) { add(n, CLASS | NEGATED | 0, 0); n->inner = s; } else for (int i = 0; i < s->count; i++) add(n, s->ranges[i * 2], s->ranges[i * 2 + 1]); continue; }
		if (a == '\\') { a = escaped(c); if (a == 'b' && c->p[-1] == 'b') a = 8; } if (a & CLASS) { add(n, a, 0); continue; } uint32_t b = a;
		if (c->p + 1 < c->end && *c->p == '-' && c->p[1] != ']') { c->p++; b = *c->p++; if (b == '\\') b = escaped(c); if (b & CLASS) { add(n, a, a); add(n, '-', '-'); a = b; b = 0; } } add(n, a, b);
	}
	if (c->p >= c->end) c->failed = YES; else c->p++; return n;
}
static struct node *alternatives(struct compiler *c, struct node *n);
static struct node *atom(struct compiler *c) {
	unichar ch = *c->p++; struct node *n;
	switch (ch) {
		case '.': return new(c, ANY); case '^': return new(c, START); case '$': return new(c, END); case '[': return set(c);
		case '(': {
			BOOL ic = c->ignoreCase, ml = c->multiline, da = c->dotAll, co = c->comments; n = new(c, GROUP);
			if (c->p < c->end && *c->p == '?') {
				c->p++; unichar k = c->p < c->end ? *c->p++ : 0; n->group = 0;
				if (k == '=' || k == '!') { n->type = LOOK; n->negative = k == '!'; } else if (k == '<' && c->p < c->end && (*c->p == '=' || *c->p == '!')) { n->type = LOOK; n->behind = YES; n->negative = *c->p++ == '!'; } else if (k == '>') n->possessive = YES;
				else if (k == '<') { const unichar *s = c->p; while (c->p < c->end && *c->p != '>') c->p++; NSString *name = [NSString stringWithCharacters:s length:c->p - s]; c->p++; n->group = ++c->groups; c->names[name] = @(n->group); }
				else if (k == '#') { while (c->p < c->end && *c->p++ != ')'); return NULL; }
				else if (k != ':') { BOOL on = YES; c->p--; while (c->p < c->end && *c->p != ')' && *c->p != ':') { unichar f = *c->p++; if (f == '-') on = NO; else if (f == 'i') c->ignoreCase = on; else if (f == 'm') c->multiline = on; else if (f == 's') c->dotAll = on; else if (f == 'x') c->comments = on; else if (f != 'w' && f != 'u') { c->failed = YES; break; } } if (c->p < c->end && *c->p++ == ')') { free(n); return NULL; } }
			} else n->group = ++c->groups;
			alternatives(c, n); if (c->p >= c->end || *c->p != ')') c->failed = YES; else c->p++; c->ignoreCase = ic; c->multiline = ml; c->dotAll = da; c->comments = co; return n;
		}
		case '*': case '+': case '?': case ')': c->failed = YES; return NULL;
		case '\\': {
			if (c->p < c->end) { unichar e = *c->p; if (e == 'Q') { c->p++; n = new(c, GROUP); n->count = 1; n->branches = malloc(8); n->lengths = malloc(4); struct node **l = NULL; int k = 0; while (c->p < c->end && !(*c->p == '\\' && c->p + 1 < c->end && c->p[1] == 'E')) { l = realloc(l, (k + 1) * 8); l[k] = new(c, CHAR); l[k++]->value = *c->p++; } if (c->p < c->end) c->p += 2; n->branches[0] = l; n->lengths[0] = k; return n; } int t = e == 'b' ? BOUNDARY : e == 'B' ? NOTBOUNDARY : e == 'A' ? BEGIN : e == 'z' ? FINISH : e == 'Z' ? FINISHLINE : -1; if (t >= 0) { c->p++; return new(c, t); } if (e >= '1' && e <= '9') { c->p++; n = new(c, BACKREF); n->value = e - '0'; return n; } if (e == 'k' && c->p + 1 < c->end && c->p[1] == '<') { c->p += 2; const unichar *s = c->p; while (c->p < c->end && *c->p != '>') c->p++; n = new(c, BACKREF); n->value = [c->names[[NSString stringWithCharacters:s length:c->p - s]] intValue]; c->p++; return n; } if (e == 'R') { c->p++; n = new(c, SET); add(n, 10, 13); add(n, 0x85, 0x85); add(n, 0x2028, 0x2029); return n; } }
			uint32_t v = escaped(c); if (v & CLASS) { n = new(c, SET); add(n, v, 0); return n; } n = new(c, CHAR); n->value = v; return n;
		}
	}
	n = new(c, CHAR); n->value = ch; return n;
}
static struct node *alternatives(struct compiler *c, struct node *n) {
	for (;;) {
		struct node **list = NULL; int count = 0;
		while (c->p < c->end && *c->p != '|' && *c->p != ')' && !c->failed) {
			if (c->comments) { if (isSpace(*c->p)) { c->p++; continue; } if (*c->p == '#') { while (c->p < c->end && *c->p != '\n') c->p++; continue; } }
			struct node *a = atom(c); if (!a) continue;
			while (c->p < c->end && !c->failed) {
				int lo = 0, hi = -1; unichar q = *c->p; const unichar *back = c->p; if (q == '*') c->p++; else if (q == '+') { lo = 1; c->p++; } else if (q == '?') { hi = 1; c->p++; }
				else if (q == '{' && c->p + 1 < c->end && isDigit(c->p[1])) { c->p++; while (c->p < c->end && isDigit(*c->p)) lo = lo * 10 + *c->p++ - '0'; if (c->p < c->end && *c->p == ',') { c->p++; if (c->p < c->end && isDigit(*c->p)) { hi = 0; while (c->p < c->end && isDigit(*c->p)) hi = hi * 10 + *c->p++ - '0'; } } else hi = lo; if (c->p >= c->end || *c->p != '}') { c->p = back; break; } c->p++; } else break;
				struct node *r = new(c, REPEAT); r->minimum = lo; r->maximum = hi; r->inner = a; if (c->p < c->end && *c->p == '?') { r->lazy = YES; c->p++; } else if (c->p < c->end && *c->p == '+') { r->possessive = YES; c->p++; } a = r;
			}
			list = realloc(list, (count + 1) * 8); list[count++] = a;
		}
		n->branches = realloc(n->branches, (n->count + 1) * 8); n->lengths = realloc(n->lengths, (n->count + 1) * 4); n->branches[n->count] = list; n->lengths[n->count++] = count;
		if (c->p < c->end && *c->p == '|') c->p++; else return n;
	}
}

// === Matching ===
struct matcher { const unichar *s; int start, end, steps; int *groups; int count; BOOL notStart, notEnd; };
/// What has to match afterwards
struct next { struct node **nodes; int count; struct next *next; int kind; struct node *owner; int from, times; };
static BOOL match(struct matcher *m, struct node **nodes, int count, int at, struct next *next);
static BOOL setHas(const struct node *n, uint32_t c) { BOOL r = NO; for (int i = 0; i < n->count && !r; i++) { uint32_t a = n->ranges[i * 2], b = n->ranges[i * 2 + 1]; if (a & CLASS) r = a == (CLASS | NEGATED) ? setHas(n->inner, c) : inClass(c, a & 0xffff) != ((a & NEGATED) != 0); else r = c >= a && c <= b; } if (!r && n->ignoreCase) { uint32_t o = lower(c), u = c >= 'a' && c <= 'z' ? c - 32 : c; for (int i = 0; i < n->count && !r; i++) { uint32_t a = n->ranges[i * 2], b = n->ranges[i * 2 + 1]; if (!(a & CLASS)) r = (o >= a && o <= b) || (u >= a && u <= b); } } return r != n->negative; }
static BOOL newline(uint32_t c) { return (c >= 10 && c <= 13) || c == 0x85 || c == 0x2028 || c == 0x2029; }
/// If the node matches exactly one character: whether it's this one.
static int single(const struct node *n, uint32_t c) { switch (n->type) { case CHAR: return c == n->value || (n->ignoreCase && lower(c) == lower(n->value)); case ANY: return n->dotAll || !newline(c); case SET: return setHas(n, c); } return -1; }
static BOOL resume(struct matcher *m, struct next *n, int at);
static BOOL repeat(struct matcher *m, struct node *r, int times, int from, int at, struct next *after) {
	if (times >= r->minimum && at == from && times) return resume(m, after, at); // Nothing more would happen
	struct next again = {NULL, 0, after, 1, r, at, times + 1}; BOOL more = r->maximum < 0 || times < r->maximum;
	if (times < r->minimum) return match(m, &r->inner, 1, at, &again);
	if (r->lazy) return resume(m, after, at) || (more && match(m, &r->inner, 1, at, &again));
	return (more && match(m, &r->inner, 1, at, &again)) || resume(m, after, at);
}
static BOOL resume(struct matcher *m, struct next *n, int at) {
	if (!n) { m->groups[1] = at; return YES; }
	switch (n->kind) {
		case 1: return repeat(m, n->owner, n->times, n->from, at, n->next);
		case 2: { int g = n->owner->group, a = m->groups[g * 2], b = m->groups[g * 2 + 1]; m->groups[g * 2] = n->from; m->groups[g * 2 + 1] = at; if (match(m, n->nodes, n->count, at, n->next)) return YES; m->groups[g * 2] = a; m->groups[g * 2 + 1] = b; return NO; }
		case 3: m->groups[1] = at; return n->from < 0 || n->from == at;
	}
	return match(m, n->nodes, n->count, at, n->next);
}
static BOOL alternative(struct matcher *m, struct node *g, int at, struct next *n) { for (int i = 0; i < g->count; i++) if (match(m, g->branches[i], g->lengths[i], at, n)) return YES; return NO; }
static BOOL match(struct matcher *m, struct node **nodes, int count, int at, struct next *next) {
	if (++m->steps > 20000000) return NO;
	for (; count; nodes++, count--) {
		struct node *n = *nodes;
		switch (n->type) {
			case CHAR: case ANY: case SET: if (at >= m->end || !single(n, m->s[at])) return NO; at++; break;
			case START: if (!(at == m->start || (n->multiline && newline(m->s[at - 1])))) return NO; break;
			case END: if (!(at == m->end || (at == m->end - 1 && newline(m->s[at])) || (n->multiline && newline(m->s[at])))) return NO; break;
			case BEGIN: if (at != m->start) return NO; break; case FINISH: if (at != m->end) return NO; break; case FINISHLINE: if (at != m->end && !(at == m->end - 1 && newline(m->s[at]))) return NO; break;
			case BOUNDARY: case NOTBOUNDARY: { BOOL a = at > m->start && isWord(m->s[at - 1]), b = at < m->end && isWord(m->s[at]); if ((a != b) != (n->type == BOUNDARY)) return NO; break; }
			case BACKREF: { if (n->value >= m->count) return NO; int a = m->groups[n->value * 2], b = m->groups[n->value * 2 + 1]; if (a < 0) return NO; for (; a < b; a++, at++) if (at >= m->end || (n->ignoreCase ? lower(m->s[a]) != lower(m->s[at]) : m->s[a] != m->s[at])) return NO; break; }
			case GROUP: {
				if (n->possessive) { int whole = m->groups[1]; struct next stop = {.kind = 3, .from = -1}; if (!alternative(m, n, at, &stop)) return NO; at = m->groups[1]; m->groups[1] = whole; break; }
				struct next rest = {nodes + 1, count - 1, next, n->group ? 2 : 0, n, at}; return alternative(m, n, at, &rest);
			}
			case LOOK: { int whole = m->groups[1]; BOOL found = NO; struct next stop = {.kind = 3, .from = n->behind ? at : -1}; if (n->behind) for (int s = at; s >= m->start && !found; s--) found = alternative(m, n, s, &stop); else found = alternative(m, n, at, &stop); m->groups[1] = whole; if (found == n->negative) return NO; break; }
			case REPEAT: {
				struct node *i = n->inner;
				if (i->type <= SET) { // The common case doesn't need recursion.
					int k = 0, most = n->maximum < 0 ? m->end - at : MIN(n->maximum, m->end - at);
					if (n->lazy) { while (k < n->minimum) { if (k >= most || !single(i, m->s[at + k])) return NO; k++; } for (;;) { if (match(m, nodes + 1, count - 1, at + k, next)) return YES; if (k >= most || !single(i, m->s[at + k])) return NO; k++; } }
					while (k < most && single(i, m->s[at + k])) k++; if (k < n->minimum) return NO;
					if (n->possessive) { at += k; break; }
					struct node *f = count > 1 ? nodes[1] : NULL; BOOL quick = f && f->type <= SET;
					for (; k >= n->minimum; k--) if ((!quick || (at + k < m->end && single(f, m->s[at + k]))) && match(m, nodes + 1, count - 1, at + k, next)) return YES;
					return NO;
				}
				if (n->possessive) { int whole = m->groups[1]; struct next stop = {.kind = 3, .from = -1}; if (!repeat(m, n, 0, -1, at, &stop)) return NO; at = m->groups[1]; m->groups[1] = whole; break; }
				struct next rest = {nodes + 1, count - 1, next, 0}; return repeat(m, n, 0, -1, at, &rest);
			}
		}
	}
	return resume(m, next, at);
}

// === Foundation's classes ===
static BOOL isOneOf(const char *s, int c) { for (; *s; s++) if (*s == c) return YES; return NO; }
@interface NSTextCheckingResult : NSObject { @public NSRange *_ranges; NSUInteger _count; NSUInteger _type; id _expression, _value; }
@end
@interface NSRegularExpression : NSObject
@property(readonly) NSString *pattern; @property(readonly) NSUInteger options, numberOfCaptureGroups;
- (instancetype)initWithPattern:(NSString *)p options:(NSUInteger)o error:(NSError **)e; - (NSArray *)matchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r; - (void)enumerateMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r usingBlock:(void (^)(NSTextCheckingResult *, NSUInteger, BOOL *))b;
- (NSString *)replacementStringForResult:(NSTextCheckingResult *)r inString:(NSString *)s offset:(NSInteger)o template:(NSString *)t;
@end
@implementation NSTextCheckingResult
- (void)dealloc { free(_ranges); } - (NSRange)range { return _ranges[0]; } - (NSUInteger)numberOfRanges { return _count; } - (NSRange)rangeAtIndex:(NSUInteger)i { return i < _count ? _ranges[i] : NSMakeRange(NSNotFound, 0); } - (NSUInteger)resultType { return _type; } - (id)regularExpression { return _expression; }
- (NSRange)rangeWithName:(NSString *)n { NSNumber *i = [[_expression valueForKey:@"_ip_names"] objectForKey:n]; return i ? _ranges[i.intValue] : NSMakeRange(NSNotFound, 0); } - (NSURL *)URL { return _type == 1 << 5 ? _value : nil; } - (NSString *)phoneNumber { return _type == 1 << 11 ? _value : nil; } - (NSDate *)date { return nil; }
- (NSTextCheckingResult *)resultByAdjustingRangesWithOffset:(NSInteger)o { NSTextCheckingResult *r = [NSTextCheckingResult new]; r->_count = _count; r->_type = _type; r->_expression = _expression; r->_value = _value; r->_ranges = malloc(_count * sizeof(NSRange)); for (NSUInteger i = 0; i < _count; i++) r->_ranges[i] = _ranges[i].location == NSNotFound ? _ranges[i] : NSMakeRange(_ranges[i].location + o, _ranges[i].length); return r; }
@end
@implementation NSRegularExpression { struct node *_root; NSMutableDictionary *_names; }
+ (instancetype)regularExpressionWithPattern:(NSString *)p options:(NSUInteger)o error:(NSError **)e { return [[self alloc] initWithPattern:p options:o error:e]; }
- (id)_ip_names { return _names; }
- (instancetype)initWithPattern:(NSString *)p options:(NSUInteger)o error:(NSError **)e {
	if (!(self = [super init])) return nil; if (e) *e = nil; if (o & 4) p = [NSRegularExpression escapedPatternForString:p]; _pattern = [p copy]; _options = o; _names = [NSMutableDictionary dictionary]; NSUInteger n = p.length; unichar *text = malloc(n * 2 + 2); [p getCharacters:text range:NSMakeRange(0, n)];
	struct compiler c = {text, text + n, 0, (o & 1) != 0, (o & 16) != 0, (o & 8) != 0, (o & 2) != 0, NO, _names}; _root = alternatives(&c, new(&c, GROUP)); BOOL bad = c.failed || c.p != c.end; free(text); _numberOfCaptureGroups = c.groups;
	if (bad) { if (e) *e = [NSError errorWithDomain:@"NSCocoaErrorDomain" code:2048 userInfo:@{@"NSInvalidValue": p}]; return nil; } return self;
}
- (void)enumerateMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)range usingBlock:(void (^)(NSTextCheckingResult *, NSUInteger, BOOL *))b {
	NSUInteger length = s.length; unichar *text = malloc(length * 2 + 2); [s getCharacters:text range:NSMakeRange(0, length)]; int count = _numberOfCaptureGroups + 1, *groups = malloc(count * 8); struct matcher m = {text, range.location, range.location + range.length, 0, groups, count}; BOOL stop = NO; int at = m.start;
	while (at <= m.end && !stop) {
		for (int i = 0; i < count * 2; i++) groups[i] = -1; m.steps = 0;
		if (!alternative(&m, _root, at, NULL)) { if (o & 4) break; at++; continue; }
		groups[0] = at; NSTextCheckingResult *r = [NSTextCheckingResult new]; r->_count = count; r->_type = 1 << 10; r->_expression = self; r->_ranges = malloc(count * sizeof(NSRange)); for (int i = 0; i < count; i++) r->_ranges[i] = groups[i * 2] < 0 ? NSMakeRange(NSNotFound, 0) : NSMakeRange(groups[i * 2], groups[i * 2 + 1] - groups[i * 2]);
		b(r, 0, &stop); at = groups[1] > at ? groups[1] : at + 1; if (o & 4 && groups[1] == groups[0]) break;
	}
	free(groups); free(text);
}
- (NSArray *)matchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r { NSMutableArray *a = [NSMutableArray array]; [self enumerateMatchesInString:s options:o range:r usingBlock:^(NSTextCheckingResult *t, NSUInteger f, BOOL *stop) { [a addObject:t]; }]; return a; }
- (NSUInteger)numberOfMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r { return [self matchesInString:s options:o range:r].count; }
- (NSTextCheckingResult *)firstMatchInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r { __block NSTextCheckingResult *f = nil; [self enumerateMatchesInString:s options:o range:r usingBlock:^(NSTextCheckingResult *t, NSUInteger g, BOOL *stop) { f = t; *stop = YES; }]; return f; }
- (NSRange)rangeOfFirstMatchInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r { NSTextCheckingResult *t = [self firstMatchInString:s options:o range:r]; return t ? t.range : NSMakeRange(NSNotFound, 0); }
- (NSString *)replacementStringForResult:(NSTextCheckingResult *)r inString:(NSString *)s offset:(NSInteger)o template:(NSString *)t {
	NSMutableString *res = [NSMutableString string]; NSUInteger n = t.length; for (NSUInteger i = 0; i < n; i++) { unichar c = [t characterAtIndex:i]; if (c == '\\' && i + 1 < n) c = [t characterAtIndex:++i]; else if (c == '$' && i + 1 < n && isDigit([t characterAtIndex:i + 1])) { NSUInteger g = [t characterAtIndex:++i] - '0'; while (i + 1 < n && isDigit([t characterAtIndex:i + 1]) && g * 10 + [t characterAtIndex:i + 1] - '0' < r->_count) g = g * 10 + [t characterAtIndex:++i] - '0'; if (g < r->_count && r->_ranges[g].location != NSNotFound) [res appendString:[s substringWithRange:NSMakeRange(r->_ranges[g].location + o, r->_ranges[g].length)]]; continue; } [res appendString:[NSString stringWithCharacters:&c length:1]]; }
	return res;
}
- (NSString *)stringByReplacingMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r withTemplate:(NSString *)t { NSMutableString *res = [NSMutableString string]; NSUInteger last = 0; for (NSTextCheckingResult *m in [self matchesInString:s options:o range:r]) { [res appendString:[s substringWithRange:NSMakeRange(last, m.range.location - last)]]; [res appendString:[self replacementStringForResult:m inString:s offset:0 template:t]]; last = m.range.location + m.range.length; } [res appendString:[s substringFromIndex:last]]; return res; }
- (NSUInteger)replaceMatchesInString:(NSMutableString *)s options:(NSUInteger)o range:(NSRange)r withTemplate:(NSString *)t { NSUInteger n = [self numberOfMatchesInString:s options:o range:r]; if (n) [s performSelector:@selector(setString:) withObject:[self stringByReplacingMatchesInString:s options:o range:r withTemplate:t]]; return n; }
+ (NSString *)escapedPatternForString:(NSString *)s { NSMutableString *r = [NSMutableString string]; for (NSUInteger i = 0; i < s.length; i++) { unichar c[2] = {'\\', [s characterAtIndex:i]}; BOOL special = c[1] < 128 && isOneOf("*?+[(){}^$|\\./", c[1]); [r appendString:[NSString stringWithCharacters:special ? c : c + 1 length:special ? 2 : 1]]; } return r; } + (NSString *)escapedTemplateForString:(NSString *)s { return [[s stringByReplacingOccurrencesOfString:@"\\" withString:@"\\\\"] stringByReplacingOccurrencesOfString:@"$" withString:@"\\$"]; }
- (id)copyWithZone:(void *)z { return self; } - (id)copy { return self; } - (BOOL)isEqual:(id)o { return o == self || ([o isKindOfClass:[NSRegularExpression class]] && [[o pattern] isEqualToString:_pattern] && [(NSRegularExpression *)o options] == _options); } - (NSUInteger)hash { return _pattern.hash; } - (NSString *)description { return _pattern; }
@end
@interface NSDataDetector : NSRegularExpression @end
@implementation NSDataDetector { NSUInteger _types; } + (instancetype)dataDetectorWithTypes:(NSUInteger)t error:(NSError **)e { return [[self alloc] initWithTypes:t error:e]; } - (instancetype)initWithTypes:(NSUInteger)t error:(NSError **)e { if ((self = [super initWithPattern:@"\\b(?:https?://|www\\.)[^\\s<>\"]+[^\\s<>\".,;:!?)]" options:1 error:e])) _types = t; return self; } - (NSUInteger)checkingTypes { return _types; }
- (void)enumerateMatchesInString:(NSString *)s options:(NSUInteger)o range:(NSRange)r usingBlock:(void (^)(NSTextCheckingResult *, NSUInteger, BOOL *))b { if (_types & 1 << 5) [super enumerateMatchesInString:s options:o range:r usingBlock:^(NSTextCheckingResult *t, NSUInteger f, BOOL *stop) { NSString *u = [s substringWithRange:t.range]; t->_type = 1 << 5; t->_value = [NSURL URLWithString:[u hasPrefix:@"www"] ? [@"http://" stringByAppendingString:u] : u]; b(t, f, stop); }]; }
@end

// === Predicates ===
@interface NSPredicate : NSObject - (BOOL)evaluateWithObject:(id)o; - (NSString *)predicateFormat; @end
@implementation NSPredicate { @public BOOL (^_test)(id, NSDictionary *); NSString *_format; }
static NSPredicate *made(BOOL (^t)(id, NSDictionary *), NSString *f) { NSPredicate *p = [NSPredicate new]; p->_test = [t copy]; p->_format = f; return p; }
- (BOOL)evaluateWithObject:(id)o { return _test ? _test(o, nil) : YES; } - (BOOL)evaluateWithObject:(id)o substitutionVariables:(NSDictionary *)v { return _test ? _test(o, v) : YES; } - (NSString *)predicateFormat { return _format; } - (NSString *)description { return _format; } - (id)copyWithZone:(void *)z { return self; } - (id)copy { return self; }
+ (NSPredicate *)predicateWithValue:(BOOL)v { return made(^(id o, NSDictionary *d) { return v; }, v ? @"TRUEPREDICATE" : @"FALSEPREDICATE"); } + (NSPredicate *)predicateWithBlock:(BOOL (^)(id, NSDictionary *))b { return made(b, @"BLOCKPREDICATE"); }
typedef id (^Value)(id, NSDictionary *);
@end
typedef BOOL (^Test)(id, NSDictionary *);
/// Parsing happens on a list of these. Values from the arguments are objects.
@interface _IPToken : NSObject { @public int kind; id value; } @end @implementation _IPToken @end
enum { WORD, STRING, NUMBER, OBJECT, KEY, SYMBOL, VARIABLE };
static _IPToken *token(int k, id v) { _IPToken *t = [_IPToken new]; t->kind = k; t->value = v; return t; }
static NSArray *tokens(NSString *f, id (^argument)(NSString *)) {
	NSMutableArray *r = [NSMutableArray array]; NSUInteger n = f.length, i = 0;
	#define AT(k) ((k) < n ? [f characterAtIndex:(k)] : 0)
	while (i < n) {
		unichar c = AT(i); NSUInteger s = i; if (isSpace(c)) { i++; continue; }
		if (c == '\'' || c == '"') { NSMutableString *t = [NSMutableString string]; i++; while (i < n && AT(i) != c) { if (AT(i) == '\\') i++; unichar x = AT(i); i++; [t appendString:[NSString stringWithCharacters:&x length:1]]; } i++; [r addObject:token(STRING, [t copy])]; continue; }
		if (c == '%') { i++; while (i < n && isOneOf("lqhz", AT(i))) i++; unichar k = AT(i); i++; id v = argument([f substringWithRange:NSMakeRange(s, i - s)]); [r addObject:token(k == 'K' ? KEY : OBJECT, v ?: [NSNull null])]; continue; }
		if (isDigit(c) || (c == '-' && isDigit(AT(i + 1))) || (c == '.' && isDigit(AT(i + 1)))) { i++; while (isDigit(AT(i)) || AT(i) == '.' || (AT(i) | 32) == 'x' || (lower(AT(i)) >= 'a' && lower(AT(i)) <= 'f')) i++; NSString *t = [f substringWithRange:NSMakeRange(s, i - s)]; [r addObject:token(NUMBER, [t rangeOfString:@"."].length ? @(t.doubleValue) : @((long long)strtod(t.UTF8String, NULL)))]; continue; }
		if (isWord(c) || c == '@' || c == '#' || c == '$') { i++; while (isWord(AT(i)) || AT(i) == '.' || AT(i) == '@') i++; NSString *t = [f substringWithRange:NSMakeRange(s, i - s)]; [r addObject:c == '$' ? token(VARIABLE, [t substringFromIndex:1]) : token(WORD, t)]; continue; }
		unichar d = AT(i + 1); i += (c == '=' && isOneOf("=<>", d)) || (c == '!' && d == '=') || (c == '<' && (d == '=' || d == '>')) || (c == '>' && d == '=') || (c == '&' && d == '&') || (c == '|' && d == '|') ? 2 : 1; [r addObject:token(SYMBOL, [f substringWithRange:NSMakeRange(s, i - s)])];
	}
	return r;
}
@interface _IPParser : NSObject { @public NSArray *_tokens; NSUInteger _i; BOOL _failed; } @end
@implementation _IPParser
- (_IPToken *)peek { return _i < _tokens.count ? _tokens[_i] : nil; }
/// Skip any of the words, which are separated by spaces.
- (NSString *)take:(NSString *)words { _IPToken *t = [self peek]; if (!t || (t->kind != WORD && t->kind != SYMBOL)) return nil; NSString *u = [t->value uppercaseString]; for (NSString *w in [words componentsSeparatedByString:@" "]) if ([u isEqualToString:w]) { _i++; return w; } return nil; }
- (Value)value {
	Value v = [self primary]; for (;;) { NSString *o = [self take:@"+ - * /"]; if (!o) return v; Value a = v, b = [self primary]; unichar c = [o characterAtIndex:0]; v = ^id(id x, NSDictionary *d) { double p = [a(x, d) doubleValue], q = [b(x, d) doubleValue]; return @(c == '+' ? p + q : c == '-' ? p - q : c == '*' ? p * q : p / q); }; }
}
- (Value)primary {
	_IPToken *t = [self peek]; if (!t) { _failed = YES; return ^id(id o, NSDictionary *d) { return nil; }; } _i++; id v = t->value;
	switch (t->kind) {
		case STRING: case NUMBER: return ^id(id o, NSDictionary *d) { return v; }; case OBJECT: if (v == [NSNull null]) return ^id(id o, NSDictionary *d) { return nil; }; return ^id(id o, NSDictionary *d) { return v; };
		case VARIABLE: return ^id(id o, NSDictionary *d) { return d[v]; };
		case SYMBOL: if ([v isEqualToString:@"("]) { Value r = [self value]; if (![self take:@")"]) _failed = YES; return r; } if ([v isEqualToString:@"{"]) { NSMutableArray *a = [NSMutableArray array]; while (![self take:@"}"] && !_failed) { [a addObject:[self value]]; [self take:@","]; } return ^id(id o, NSDictionary *d) { NSMutableArray *r = [NSMutableArray array]; for (Value x in a) [r addObject:x(o, d) ?: [NSNull null]]; return r; }; } _failed = YES; break;
		case WORD: { NSString *u = [v uppercaseString]; if ([u isEqualToString:@"SELF"]) return ^id(id o, NSDictionary *d) { return o; }; if ([u isEqualToString:@"YES"] || [u isEqualToString:@"TRUE"]) return ^id(id o, NSDictionary *d) { return @YES; }; if ([u isEqualToString:@"NO"] || [u isEqualToString:@"FALSE"]) return ^id(id o, NSDictionary *d) { return @NO; }; if ([u isEqualToString:@"NIL"] || [u isEqualToString:@"NULL"]) return ^id(id o, NSDictionary *d) { return nil; }; if ([u hasPrefix:@"SELF."]) v = [v substringFromIndex:5]; }
		case KEY: return ^id(id o, NSDictionary *d) { return [o performSelector:@selector(valueForKeyPath:) withObject:v]; };
	}
	return ^id(id o, NSDictionary *d) { return nil; };
}
static NSString *folded(id s, BOOL c, BOOL d) { s = [s isKindOfClass:[NSString class]] ? s : [s description]; return c ? [s lowercaseString] : s; }
static BOOL compare(id a, id b, NSString *op, BOOL c, BOOL d) {
	BOOL equal = a == b || (a && b && ((c || d) && [a isKindOfClass:[NSString class]] ? [folded(a, c, d) isEqualToString:folded(b, c, d)] : [a isEqual:b])); unichar k = [op characterAtIndex:0], l = op.length > 1 ? [op characterAtIndex:1] : 0;
	if (k == '=' && l != '<' && l != '>') return equal; if (k == '!' || (k == '<' && l == '>')) return !equal; if (!a || !b) return NO;
	if (k == '<' || k == '>' || k == '=') { NSInteger o = c ? [folded(a, c, d) compare:folded(b, c, d)] : [a compare:b]; return k == '=' ? (l == '<' ? o <= 0 : o >= 0) : k == '<' ? (l ? o <= 0 : o < 0) : (l ? o >= 0 : o > 0); }
	if ([op isEqualToString:@"IN"]) { if ([b isKindOfClass:[NSString class]]) return [folded(b, c, d) rangeOfString:folded(a, c, d)].length > 0; for (id x in b) if (compare(a, x, @"=", c, d)) return YES; return NO; }
	if ([op isEqualToString:@"BETWEEN"]) return [a compare:b[0]] >= 0 && [a compare:b[1]] <= 0;
	if ([op isEqualToString:@"CONTAINS"] && ![a isKindOfClass:[NSString class]]) { for (id x in a) if (compare(x, b, @"=", c, d)) return YES; return NO; }
	NSString *s = folded(a, c, d), *t = folded(b, c, d); if ([op isEqualToString:@"CONTAINS"]) return [s rangeOfString:t].length > 0; if ([op isEqualToString:@"BEGINSWITH"]) return [s hasPrefix:t]; if ([op isEqualToString:@"ENDSWITH"]) return [s hasSuffix:t];
	NSString *pattern = [op isEqualToString:@"LIKE"] ? [[[NSRegularExpression escapedPatternForString:folded(b, NO, NO)] stringByReplacingOccurrencesOfString:@"\\*" withString:@".*"] stringByReplacingOccurrencesOfString:@"\\?" withString:@"."] : b;
	NSRegularExpression *r = [[NSRegularExpression alloc] initWithPattern:[NSString stringWithFormat:@"^(?:%@)\\z", pattern] options:c error:NULL]; s = folded(a, NO, NO); return [r numberOfMatchesInString:s options:0 range:NSMakeRange(0, s.length)] > 0;
}
- (Test)comparison {
	NSString *each = [self take:@"ANY SOME ALL NONE"]; Value a = [self value]; NSString *op = [self take:@"= == != <> < > <= =< >= => CONTAINS BEGINSWITH ENDSWITH LIKE MATCHES IN BETWEEN"]; if (!op) { _failed = YES; return nil; } BOOL c = NO, d = NO;
	if ([self take:@"["]) { _IPToken *t = [self peek]; _i++; NSString *f = [t->value lowercaseString]; c = [f rangeOfString:@"c"].length; d = [f rangeOfString:@"d"].length; [self take:@"]"]; } Value b = [self value];
	if (each) return ^BOOL(id o, NSDictionary *v) { id y = b(o, v); BOOL all = [each isEqualToString:@"ALL"], none = [each isEqualToString:@"NONE"]; for (id x in a(o, v)) if (compare(x, y, op, c, d) != all) return !all && !none; return all || none; };
	return ^BOOL(id o, NSDictionary *v) { return compare(a(o, v), b(o, v), op, c, d); };
}
- (Test)unary {
	if ([self take:@"NOT !"]) { Test t = [self unary]; return ^BOOL(id o, NSDictionary *v) { return !t(o, v); }; } if ([self take:@"TRUEPREDICATE"]) return ^BOOL(id o, NSDictionary *v) { return YES; }; if ([self take:@"FALSEPREDICATE"]) return ^BOOL(id o, NSDictionary *v) { return NO; };
	// A bracket can belong to a value or a condition.
	NSUInteger start = _i; if ([self take:@"("]) { Test t = [self or]; if (t && !_failed && [self take:@")"]) return t; _i = start; _failed = NO; } return [self comparison];
}
- (Test)and { Test a = [self unary]; while (!_failed && [self take:@"AND &&"]) { Test x = a, y = [self unary]; a = ^BOOL(id o, NSDictionary *v) { return x(o, v) && y(o, v); }; } return a; }
- (Test)or { Test a = [self and]; while (!_failed && [self take:@"OR ||"]) { Test x = a, y = [self and]; a = ^BOOL(id o, NSDictionary *v) { return x(o, v) || y(o, v); }; } return a; }
@end
static NSPredicate *parse(NSString *f, id (^argument)(NSString *)) { _IPParser *p = [_IPParser new]; p->_tokens = tokens(f, argument); Test t = [p or]; if (p->_failed || p->_i < p->_tokens.count) [[NSException exceptionWithName:@"NSInvalidArgumentException" reason:[NSString stringWithFormat:@"Unable to parse the format string \"%@\"", f] userInfo:nil] raise]; return made(t, f); }
@implementation NSPredicate (IPFormat)
+ (NSPredicate *)predicateWithFormat:(NSString *)f arguments:(va_list)start {
	va_list a; __builtin_va_copy(a, start); va_list *l = &a;
	return parse(f, ^id(NSString *s) { unichar k = [s characterAtIndex:s.length - 1]; BOOL wide = s.length > 2; if (k == '@' || k == 'K') return va_arg(*l, id); if (k == 'f' || k == 'g' || k == 'e') return @(va_arg(*l, double)); if (k == 's') return [NSString stringWithUTF8String:va_arg(*l, const char *)]; if (wide) return @(va_arg(*l, long long)); int v = va_arg(*l, int); return k == 'u' ? @((long long)(unsigned)v) : @(v); });
}
+ (NSPredicate *)predicateWithFormat:(NSString *)f, ... { va_list a; va_start(a, f); NSPredicate *p = [self predicateWithFormat:f arguments:a]; va_end(a); return p; }
+ (NSPredicate *)predicateWithFormat:(NSString *)f argumentArray:(NSArray *)a { __block NSUInteger i = 0; return parse(f, ^id(NSString *s) { return i < a.count ? a[i++] : nil; }); }
- (NSPredicate *)predicateWithSubstitutionVariables:(NSDictionary *)v { Test t = _test; return made(^(id o, NSDictionary *d) { return t(o, v); }, _format); }
@end
@interface NSCompoundPredicate : NSPredicate @end
@implementation NSCompoundPredicate { NSArray *_subpredicates; NSUInteger _type; }
static id compound(NSUInteger type, NSArray *s) { NSCompoundPredicate *p = [NSCompoundPredicate new]; p->_type = type; p->_subpredicates = s; NSMutableArray *f = [NSMutableArray array]; for (NSPredicate *x in s) [f addObject:[NSString stringWithFormat:@"(%@)", x.predicateFormat]]; p->_format = type ? [f componentsJoinedByString:type == 1 ? @" AND " : @" OR "] : [@"NOT " stringByAppendingString:f.lastObject ?: @""]; p->_test = ^BOOL(id o, NSDictionary *v) { for (NSPredicate *x in s) if (x->_test(o, v) != (type == 1)) return type == 2; return type != 2; }; return p; }
+ (id)andPredicateWithSubpredicates:(NSArray *)s { return compound(1, s); } + (id)orPredicateWithSubpredicates:(NSArray *)s { return compound(2, s); } + (id)notPredicateWithSubpredicate:(NSPredicate *)s { return compound(0, @[s]); } - (instancetype)initWithType:(NSUInteger)t subpredicates:(NSArray *)s { return compound(t, s); } - (NSArray *)subpredicates { return _subpredicates; } - (NSUInteger)compoundPredicateType { return _type; }
@end
@interface NSExpression : NSObject @property(nonatomic) id constantValue; @property(nonatomic) NSString *keyPath; @end @implementation NSExpression + (id)expressionForConstantValue:(id)v { NSExpression *e = [self new]; e.constantValue = v; return e; } + (id)expressionForKeyPath:(NSString *)k { NSExpression *e = [self new]; e.keyPath = k; return e; } + (id)expressionForEvaluatedObject { return [self expressionForKeyPath:nil]; } - (id)expressionValueWithObject:(id)o context:(id)c { return _constantValue ?: _keyPath ? [o performSelector:@selector(valueForKeyPath:) withObject:_keyPath] : o; } @end
@interface NSComparisonPredicate : NSPredicate @end @implementation NSComparisonPredicate + (id)predicateWithLeftExpression:(NSExpression *)l rightExpression:(NSExpression *)r modifier:(NSUInteger)m type:(NSUInteger)t options:(NSUInteger)o { static NSString *const names[] = {@"<", @"<=", @">", @">=", @"=", @"!=", @"MATCHES", @"LIKE", @"BEGINSWITH", @"ENDSWITH", @"IN"}; NSString *op = t < 11 ? names[t] : t == 99 ? @"CONTAINS" : @"BETWEEN"; NSComparisonPredicate *p = [self new]; p->_format = op; p->_test = ^BOOL(id x, NSDictionary *v) { return compare([l expressionValueWithObject:x context:nil], [r expressionValueWithObject:x context:nil], op, o & 1, o & 2); }; return p; } @end
@implementation NSArray (IPPredicate)
- (NSArray *)filteredArrayUsingPredicate:(NSPredicate *)p { NSMutableArray *r = [NSMutableArray array]; for (id o in self) if ([p evaluateWithObject:o]) [r addObject:o]; return r; }
@end
@implementation NSMutableArray (IPPredicate)
- (void)filterUsingPredicate:(NSPredicate *)p { NSArray *r = [self filteredArrayUsingPredicate:p]; [self removeAllObjects]; [self addObjectsFromArray:r]; }
@end
@implementation NSSet (IPPredicate)
- (NSSet *)filteredSetUsingPredicate:(NSPredicate *)p { return [[NSSet alloc] performSelector:@selector(initWithArray:) withObject:[[self allObjects] filteredArrayUsingPredicate:p]]; }
@end
