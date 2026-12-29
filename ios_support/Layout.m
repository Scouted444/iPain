/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Auto Layout: constraints, anchors, layout guides and stack views.
#import "internal.h"

enum { Left = 1, Right, Top, Bottom, Leading, Trailing, Width, Height, CenterX, CenterY, LastBaseline, FirstBaseline, LeftMargin, RightMargin, TopMargin, BottomMargin, LeadingMargin, TrailingMargin, CenterXMargin, CenterYMargin };
enum { GuideCustom, GuideSafeArea, GuideMargins, GuideContent, GuideFrame };

const CGSize UILayoutFittingCompressedSize = {0, 0}, UILayoutFittingExpandedSize = {10000, 10000};
const CGFloat UIViewNoIntrinsicMetric = -1, UIStackViewSpacingUseDefault = 3.4e38, UIStackViewSpacingUseSystem = 1.17e-38, UITableViewAutomaticDimension = -1;

static NSMutableArray *gActive; // All active constraints

@interface UILayoutGuide () { @public int _kind; CGRect _frame; int _slot; }
@end
@interface NSLayoutConstraint ()
@property(nonatomic, weak) id firstItem, secondItem; @property(nonatomic) NSInteger firstAttribute, secondAttribute, relation; @property(nonatomic) CGFloat multiplier; @property(nonatomic) BOOL hasSecond;
@end
@implementation NSLayoutConstraint
+ (instancetype)constraintWithItem:(id)a attribute:(NSInteger)x relatedBy:(NSInteger)r toItem:(id)b attribute:(NSInteger)y multiplier:(CGFloat)m constant:(CGFloat)c {
    NSLayoutConstraint *res = [self new];
    res.firstItem = a; res.firstAttribute = x; res.relation = r; res.secondItem = b; res.secondAttribute = b ? y : 0; res.hasSecond = b != nil; res.multiplier = m;
    res->_constant = c; res->_priority = 1000;
    return res;
}
- (void)setConstant:(CGFloat)c { if (c != _constant) { _constant = c; if (_active) _ipain_set_needs_layout(); } }
- (void)setPriority:(float)p { _priority = p; if (_active) _ipain_set_needs_layout(); }
- (void)setActive:(BOOL)active {
    if (active == _active) return;
    _active = active;
    if (!gActive) gActive = [NSMutableArray new];
    if (active) [gActive addObject:self]; else { NSUInteger i = [gActive indexOfObjectIdenticalTo:self]; if (i != NSNotFound) [gActive removeObjectAtIndex:i]; }
    _ipain_set_needs_layout();
}
+ (void)activateConstraints:(NSArray *)a { for (NSLayoutConstraint *c in a) c.active = YES; }
+ (void)deactivateConstraints:(NSArray *)a { for (NSLayoutConstraint *c in a) c.active = NO; }
- (NSString *)description { return [NSString stringWithFormat:@"<NSLayoutConstraint %@.%d %s %@.%d * %.2f + %.2f @%.0f>", [_firstItem class], (int)_firstAttribute, _relation < 0 ? "<=" : _relation ? ">=" : "==", [_secondItem class], (int)_secondAttribute, (double)_multiplier, (double)_constant, (double)_priority]; }

// Visual format language, e.g. "H:|-[a(>=20)]-10-[b(==a)]-|"
static NSInteger parse_relation(const char **p) { NSInteger r = 0; if ((*p)[0] == '=' && (*p)[1] == '=') *p += 2; else if ((*p)[0] == '>' && (*p)[1] == '=') { r = 1; *p += 2; } else if ((*p)[0] == '<' && (*p)[1] == '=') { r = -1; *p += 2; } return r; }
static NSString *parse_name(const char **p) { const char *s = *p; while ((**p >= 'a' && **p <= 'z') || (**p >= 'A' && **p <= 'Z') || (**p >= '0' && **p <= '9') || **p == '_' || **p == '.' || (**p == '-' && *p == s)) (*p)++; char buf[64]; int n = MIN((int)(*p - s), 63); memcpy(buf, s, n); buf[n] = 0; return [NSString stringWithUTF8String:buf]; }
struct Pred { NSInteger relation; CGFloat constant; float priority; __unsafe_unretained id view; };
static struct Pred parse_pred(const char **p, NSDictionary *metrics, NSDictionary *views) {
    struct Pred r = {parse_relation(p), 0, 1000, nil}; NSString *name = parse_name(p);
    r.view = views[name]; if (!r.view) { id m = metrics[name]; r.constant = m ? [m doubleValue] : [name doubleValue]; }
    if (**p == '@') { (*p)++; name = parse_name(p); id m = metrics[name]; r.priority = m ? [m doubleValue] : [name doubleValue]; }
    return r;
}
static int parse_preds(const char **p, NSDictionary *metrics, NSDictionary *views, struct Pred *out) {
    if (**p != '(') { out[0] = parse_pred(p, metrics, views); return 1; }
    int n = 0; do { (*p)++; if (n < 8) out[n++] = parse_pred(p, metrics, views); } while (**p == ','); if (**p == ')') (*p)++; return n;
}
+ (NSArray *)constraintsWithVisualFormat:(NSString *)format options:(NSUInteger)options metrics:(NSDictionary *)metrics views:(NSDictionary *)views {
    NSMutableArray *res = [NSMutableArray array]; const char *p = format.UTF8String; BOOL vertical = NO;
    if (p[0] == 'V' && p[1] == ':') { vertical = YES; p += 2; } else if (p[0] == 'H' && p[1] == ':') p += 2;
    NSInteger start = vertical ? Top : Leading, end = vertical ? Bottom : Trailing, size = vertical ? Height : Width;
    UIView *previous = nil, *super_view = [[views allValues].firstObject superview]; BOOL from_super = NO; struct Pred gap[8]; int gaps = 0; NSMutableArray *in_order = [NSMutableArray array];
    for (id v in [views allValues]) if ([v respondsToSelector:@selector(superview)] && [v superview]) super_view = [v superview];
    while (*p) {
        if (*p == '|') {
            p++;
            if (!previous) { from_super = YES; continue; }
            if (gaps < 0) { gap[0] = (struct Pred){0, 20, 1000}; gaps = 1; } if (!gaps) { gap[0] = (struct Pred){0, 0, 1000}; gaps = 1; }
            for (int i = 0; i < gaps; i++) { NSLayoutConstraint *c = [self constraintWithItem:previous.superview ?: super_view attribute:end relatedBy:gap[i].relation toItem:previous attribute:end multiplier:1 constant:gap[i].constant]; c.priority = gap[i].priority; [res addObject:c]; }
        } else if (*p == '-') {
            p++; if (*p == '[' || *p == '|') gaps = -1; else { gaps = parse_preds(&p, metrics, views, gap); if (*p == '-') p++; }
        } else if (*p == '[') {
            p++; NSString *name = parse_name(&p); UIView *view = views[name];
            if (!view) { NSLog(@"Unknown view \"%@\" in layout format \"%@\"", name, format); return res; }
            [in_order addObject:view];
            if (*p == '(') { struct Pred sizes[8]; int n = parse_preds(&p, metrics, views, sizes); for (int i = 0; i < n; i++) { NSLayoutConstraint *c = [self constraintWithItem:view attribute:size relatedBy:sizes[i].relation toItem:sizes[i].view attribute:size multiplier:1 constant:sizes[i].constant]; c.priority = sizes[i].priority; [res addObject:c]; } }
            if (*p == ']') p++;
            if (previous || from_super) {
                if (gaps < 0) { gap[0] = (struct Pred){0, previous ? 8 : 20, 1000}; gaps = 1; } if (!gaps) { gap[0] = (struct Pred){0, 0, 1000}; gaps = 1; }
                for (int i = 0; i < gaps; i++) { NSLayoutConstraint *c = [self constraintWithItem:view attribute:start relatedBy:gap[i].relation toItem:previous ?: (view.superview ?: super_view) attribute:previous ? end : start multiplier:1 constant:gap[i].constant]; c.priority = gap[i].priority; [res addObject:c]; }
            }
            previous = view; from_super = NO; gaps = 0;
        } else p++;
    }
    for (int bit = 1; bit < 13; bit++) if (options & (1ul << bit)) for (NSUInteger i = 1; i < in_order.count; i++) [res addObject:[self constraintWithItem:in_order[i - 1] attribute:bit relatedBy:0 toItem:in_order[i] attribute:bit multiplier:1 constant:0]];
    return res;
}
@end

// === Anchors ===
@interface NSLayoutAnchor () { @public __unsafe_unretained id _item; NSInteger _attribute; }
@end
@implementation NSLayoutAnchor
static NSLayoutConstraint *make(NSLayoutAnchor *a, NSInteger relation, NSLayoutAnchor *b, CGFloat m, CGFloat c) { return [NSLayoutConstraint constraintWithItem:a->_item attribute:a->_attribute relatedBy:relation toItem:b ? b->_item : nil attribute:b ? b->_attribute : 0 multiplier:m constant:c]; }
- (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a { return make(self, 0, a, 1, 0); }
- (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c { return make(self, 0, a, 1, c); }
- (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a { return make(self, 1, a, 1, 0); }
- (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c { return make(self, 1, a, 1, c); }
- (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a { return make(self, -1, a, 1, 0); }
- (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c { return make(self, -1, a, 1, c); }
- (NSLayoutConstraint *)constraintEqualToSystemSpacingAfterAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m { return make(self, 0, a, 1, 8 * m); }
- (NSLayoutConstraint *)constraintEqualToSystemSpacingBelowAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m { return make(self, 0, a, 1, 8 * m); }
@end
@implementation NSLayoutXAxisAnchor
@end
@implementation NSLayoutYAxisAnchor
@end
@implementation NSLayoutDimension
- (NSLayoutConstraint *)constraintEqualToConstant:(CGFloat)c { return make(self, 0, nil, 1, c); }
- (NSLayoutConstraint *)constraintGreaterThanOrEqualToConstant:(CGFloat)c { return make(self, 1, nil, 1, c); }
- (NSLayoutConstraint *)constraintLessThanOrEqualToConstant:(CGFloat)c { return make(self, -1, nil, 1, c); }
- (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m { return make(self, 0, a, m, 0); }
- (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m constant:(CGFloat)c { return make(self, 0, a, m, c); }
- (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m { return make(self, 1, a, m, 0); }
- (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m { return make(self, -1, a, m, 0); }
- (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m constant:(CGFloat)c { return make(self, -1, a, m, c); }
@end
static id anchor(id item, Class cls, NSInteger attribute) { NSLayoutAnchor *a = [cls new]; a->_item = item; a->_attribute = attribute; return a; }
#define ANCHOR(cls, name, attribute) - (cls *)name { return anchor(self, [cls class], attribute); }
#define ANCHORS ANCHOR(NSLayoutXAxisAnchor, leftAnchor, Left) ANCHOR(NSLayoutXAxisAnchor, rightAnchor, Right) ANCHOR(NSLayoutXAxisAnchor, leadingAnchor, Leading) ANCHOR(NSLayoutXAxisAnchor, trailingAnchor, Trailing) ANCHOR(NSLayoutXAxisAnchor, centerXAnchor, CenterX) ANCHOR(NSLayoutYAxisAnchor, topAnchor, Top) ANCHOR(NSLayoutYAxisAnchor, bottomAnchor, Bottom) ANCHOR(NSLayoutYAxisAnchor, centerYAnchor, CenterY) ANCHOR(NSLayoutDimension, widthAnchor, Width) ANCHOR(NSLayoutDimension, heightAnchor, Height)

@implementation UILayoutGuide
ANCHORS
- (CGRect)layoutFrame { return _frame; }
@end

// === UIView ===
static char kInsets, kMargins, kGuides, kSlot, kWidth;
void IPSetInsets(UIView *view, UIEdgeInsets i) {
    NSArray *a = objc_getAssociatedObject(view, &kInsets); if (a && [a[0] doubleValue] == i.top && [a[1] doubleValue] == i.left && [a[2] doubleValue] == i.bottom && [a[3] doubleValue] == i.right) return;
    objc_setAssociatedObject(view, &kInsets, @[@(i.top), @(i.left), @(i.bottom), @(i.right)], 1); _ipain_set_needs_layout(); }
static UIEdgeInsets from_array(NSArray *a) { return UIEdgeInsetsMake([a[0] doubleValue], [a[1] doubleValue], [a[2] doubleValue], [a[3] doubleValue]); }

@implementation UIView (Modern)
ANCHORS
ANCHOR(NSLayoutYAxisAnchor, firstBaselineAnchor, FirstBaseline)
ANCHOR(NSLayoutYAxisAnchor, lastBaselineAnchor, LastBaseline)
- (NSArray *)_ip_guides { return objc_getAssociatedObject(self, &kGuides) ?: @[]; }
- (NSArray *)layoutGuides { NSMutableArray *r = [NSMutableArray array]; for (UILayoutGuide *g in [self _ip_guides]) if (g->_kind == GuideCustom) [r addObject:g]; return r; }
- (void)addLayoutGuide:(UILayoutGuide *)g { g.owningView = self; objc_setAssociatedObject(self, &kGuides, [[self _ip_guides] arrayByAddingObject:g], 1); }
- (void)removeLayoutGuide:(UILayoutGuide *)g { NSMutableArray *a = [[self _ip_guides] mutableCopy]; [a removeObject:g]; g.owningView = nil; objc_setAssociatedObject(self, &kGuides, a, 1); }
- (UILayoutGuide *)_ip_guide:(int)kind { for (UILayoutGuide *g in [self _ip_guides]) if (g->_kind == kind) return g; UILayoutGuide *g = [UILayoutGuide new]; g->_kind = kind; [self addLayoutGuide:g]; return g; }
- (UILayoutGuide *)safeAreaLayoutGuide { return [self _ip_guide:GuideSafeArea]; }
- (UILayoutGuide *)layoutMarginsGuide { return [self _ip_guide:GuideMargins]; }
- (UILayoutGuide *)readableContentGuide { return [self _ip_guide:GuideMargins]; }
- (UIEdgeInsets)safeAreaInsets {
    for (UIView *v = self; v; v = v.superview) {
        NSArray *a = objc_getAssociatedObject(v, &kInsets); if (!a) continue;
        UIEdgeInsets i = from_array(a); if (v == self) return i;
        CGSize s = v.bounds.size; CGRect r = [self convertRect:self.bounds toView:v];
        return UIEdgeInsetsMake(MAX(0, i.top - r.origin.y), MAX(0, i.left - r.origin.x), MAX(0, r.origin.y + r.size.height - (s.height - i.bottom)), MAX(0, r.origin.x + r.size.width - (s.width - i.right)));
    }
    return UIEdgeInsetsMake(0, 0, 0, 0);
}
- (UIEdgeInsets)layoutMargins { NSArray *a = objc_getAssociatedObject(self, &kMargins); if (a) return from_array(a); if ([self isKindOfClass:[UIStackView class]]) return UIEdgeInsetsMake(0, 0, 0, 0); if (objc_getAssociatedObject(self, &kInsets)) return UIEdgeInsetsMake(0, 16, 0, 16); return UIEdgeInsetsMake(8, 8, 8, 8); }
- (void)setLayoutMargins:(UIEdgeInsets)i { objc_setAssociatedObject(self, &kMargins, @[@(i.top), @(i.left), @(i.bottom), @(i.right)], 1); _ipain_set_needs_layout(); }
- (void)setDirectionalLayoutMargins:(UIEdgeInsets)i { self.layoutMargins = i; }
- (UIEdgeInsets)directionalLayoutMargins { return self.layoutMargins; }
- (void)setPreservesSuperviewLayoutMargins:(BOOL)b {}
- (void)setInsetsLayoutMarginsFromSafeArea:(BOOL)b {}
- (NSArray *)constraints { NSMutableArray *r = [NSMutableArray array]; for (NSLayoutConstraint *c in gActive) if (c.firstItem == self || c.secondItem == self) [r addObject:c]; return r; }
- (void)addConstraint:(NSLayoutConstraint *)c { c.active = YES; }
- (void)addConstraints:(NSArray *)a { [NSLayoutConstraint activateConstraints:a]; }
- (void)removeConstraint:(NSLayoutConstraint *)c { c.active = NO; }
- (void)removeConstraints:(NSArray *)a { [NSLayoutConstraint deactivateConstraints:a]; }
- (void)invalidateIntrinsicContentSize { _ipain_set_needs_layout(); }
- (void)setContentHuggingPriority:(float)p forAxis:(NSInteger)a { _ipain_set_priority(self, a ? 1 : 0, p); }
- (void)setContentCompressionResistancePriority:(float)p forAxis:(NSInteger)a { _ipain_set_priority(self, a ? 3 : 2, p); }
- (float)contentHuggingPriorityForAxis:(NSInteger)a { return _ipain_priority(self, a ? 1 : 0); }
- (float)contentCompressionResistancePriorityForAxis:(NSInteger)a { return _ipain_priority(self, a ? 3 : 2); }
- (void)updateConstraintsIfNeeded { [self performSelector:@selector(updateConstraints)]; }
- (void)_ip_addStackConstraints {}
@end
@implementation UIScrollView (Guides)
- (UILayoutGuide *)contentLayoutGuide { return [(id)self performSelector:@selector(_ip_contentGuide)]; }
- (UILayoutGuide *)_ip_contentGuide { return [self _ip_guide:GuideContent]; }
- (UILayoutGuide *)frameLayoutGuide { return [self _ip_guide:GuideFrame]; }
@end

// === Solving ===

// Every view and guide that takes part has a slot, with four values: position
// relative to the root view, and size. Each is either a known constant, or a
// variable (if its index isn't negative).
struct Slot { int var[4]; double value[4]; __unsafe_unretained id item; __unsafe_unretained UIView *view; int parent, content, touched; };
static struct Slot *slots; static int slot_count, slot_capacity, var_count;
static struct IPConstraint *list; static int list_count, list_capacity;
static __unsafe_unretained UIView *solve_root;

@interface _IPSlot : NSObject { @public int index; unsigned generation; }
@end
@implementation _IPSlot
@end
static unsigned generation;

static int new_slot(id item, UIView *view, int parent) { if (slot_count == slot_capacity) { slot_capacity = slot_capacity * 2 + 64; slots = realloc(slots, slot_capacity * sizeof *slots); } struct Slot *s = &slots[slot_count]; memset(s, 0, sizeof *s); s->item = item; s->view = view; s->parent = parent; s->content = -1; for (int i = 0; i < 4; i++) s->var[i] = -1; return slot_count++; }
static int slot_of(id item) { _IPSlot *s = objc_getAssociatedObject(item, &kSlot); return s && s->generation == generation ? s->index : -1; }
static void set_slot(id item, int index) { _IPSlot *s = objc_getAssociatedObject(item, &kSlot); if (!s) { s = [_IPSlot new]; objc_setAssociatedObject(item, &kSlot, s, 1); } s->index = index; s->generation = generation; }
static struct IPConstraint *new_constraint(int relation, double constant, double priority) { if (list_count == list_capacity) { list_capacity = list_capacity * 2 + 256; list = realloc(list, list_capacity * sizeof *list); } struct IPConstraint *c = &list[list_count++]; c->count = 0; c->relation = relation; c->constant = constant; c->priority = priority; return c; }
static void drop_if_constant(struct IPConstraint *c) { if (!c->count) list_count--; }
static void term(struct IPConstraint *c, int slot, int which, double coef) { struct Slot *s = &slots[slot]; if (s->var[which] < 0) { c->constant += coef * s->value[which]; return; } for (int i = 0; i < c->count; i++) if (c->terms[i].var == s->var[which]) { c->terms[i].coef += coef; return; } c->terms[c->count++] = (struct IPTerm){s->var[which], 0, coef}; }

static double baseline_offset(UIView *v, BOOL last) { // from the bottom, or the top
    UIFont *font = [v isKindOfClass:[UILabel class]] ? [(UILabel *)v font] : [v isKindOfClass:[UIButton class]] ? [(UIButton *)v titleLabel].font : nil; if (!font) return 0;
    CGFloat pad = [v isKindOfClass:[UIButton class]] ? MAX(0, (v.bounds.size.height - font.lineHeight) / 2) : 0; return last ? pad + fabs(font.descender) : pad + font.ascender;
}
static BOOL add_attribute(struct IPConstraint *c, id item, NSInteger attribute, double coef, BOOL inside) {
    int s = slot_of(item); if (s < 0) return NO; UIView *view = slots[s].view; BOOL is_guide = slots[s].item != view;
    UIEdgeInsets m = {0, 0, 0, 0}; if (attribute >= LeftMargin) { if (!is_guide) m = view.layoutMargins; attribute = (NSInteger[]){Left, Right, Top, Bottom, Leading, Trailing, CenterX, CenterY}[attribute - LeftMargin]; }
    if (slots[s].content >= 0 && inside && attribute != Width && attribute != Height) { s = slots[s].content; slots[s].touched = 1; }
    if (is_guide && ((UILayoutGuide *)slots[s].item)->_kind == GuideContent) slots[s].touched = 1;
    switch (attribute) {
    case Left: case Leading: term(c, s, 0, coef); c->constant += coef * m.left; break;
    case Right: case Trailing: term(c, s, 0, coef); term(c, s, 2, coef); c->constant -= coef * m.right; break;
    case Top: term(c, s, 1, coef); c->constant += coef * m.top; break;
    case Bottom: term(c, s, 1, coef); term(c, s, 3, coef); c->constant -= coef * m.bottom; break;
    case Width: term(c, s, 2, coef); break;
    case Height: term(c, s, 3, coef); break;
    case CenterX: term(c, s, 0, coef); term(c, s, 2, coef / 2); break;
    case CenterY: term(c, s, 1, coef); term(c, s, 3, coef / 2); break;
    case LastBaseline: term(c, s, 1, coef); term(c, s, 3, coef); c->constant -= coef * (is_guide ? 0 : baseline_offset(view, YES)); break;
    case FirstBaseline: term(c, s, 1, coef); c->constant += coef * (is_guide ? 0 : baseline_offset(view, NO)); break;
    }
    return YES;
}
static UIView *view_of(id item) { int s = slot_of(item); return s < 0 ? nil : slots[s].view; }
void IPRaw(id a, NSInteger x, NSInteger relation, id b, NSInteger y, double multiplier, double constant, double priority) {
    struct IPConstraint *c = new_constraint((int)relation, -constant, priority); UIView *va = view_of(a), *vb = b ? view_of(b) : nil;
    BOOL a_in_b = b && va != vb && [va isDescendantOfView:vb], b_in_a = b && va != vb && [vb isDescendantOfView:va];
    if (!add_attribute(c, a, x, 1, b_in_a) || (b && !add_attribute(c, b, y, -multiplier, a_in_b))) { list_count--; return; }
    drop_if_constant(c);
}
void IPRawGap(id a, NSInteger x, id b, NSInteger y, id c_, NSInteger z, id d, NSInteger w, double priority) { // a.x - b.y == c.z - d.w
    struct IPConstraint *c = new_constraint(0, 0, priority);
    if (!add_attribute(c, a, x, 1, NO) || !add_attribute(c, b, y, -1, NO) || !add_attribute(c, c_, z, -1, NO) || !add_attribute(c, d, w, 1, NO)) { list_count--; return; }
    drop_if_constant(c);
}
static void intrinsic(int s, int which, double size, UIView *v) {
    if (size < 0) return;
    struct IPConstraint *c = new_constraint(-1, -size, _ipain_priority(v, which)); term(c, s, 2 + which, 1); drop_if_constant(c);
    c = new_constraint(1, -size, _ipain_priority(v, 2 + which)); term(c, s, 2 + which, 1); drop_if_constant(c);
}
static void weak_value(int s, int which, double value, double priority) { struct IPConstraint *c = new_constraint(0, -value, priority); term(c, s, which, 1); if (slots[s].parent >= 0 && which < 2) term(c, slots[s].parent, which, -1); drop_if_constant(c); }

static BOOL anything_to_do;
/// Give a view and everything below it slots.
static void collect(UIView *view, int parent) {
    BOOL automatic = parent >= 0 && !view.translatesAutoresizingMaskIntoConstraints, is_label = [view isKindOfClass:[UILabel class]];
    int s = new_slot(view, view, parent); set_slot(view, s);
    if (automatic) { anything_to_do = YES; for (int i = 0; i < 4; i++) slots[s].var[i] = var_count++; for (int i = 2; i < 4; i++) term(new_constraint(1, 0, 1000), s, i, 1); }
    else {
        CGRect f = parent < 0 ? view.bounds : view.frame; if (parent < 0) f.origin = CGPointMake(0, 0); CGFloat v[4] = {f.origin.x, f.origin.y, f.size.width, f.size.height};
        for (int i = 0; i < 4; i++) {
            slots[s].value[i] = v[i]; if (i >= 2 || parent < 0) continue;
            if (slots[parent].var[i] < 0) slots[s].value[i] += slots[parent].value[i];
            else { slots[s].var[i] = var_count++; struct IPConstraint *c = new_constraint(0, -v[i], 1000); term(c, s, i, 1); term(c, parent, i, -1); }
        }
    }
    if ([view isKindOfClass:[UIScrollView class]]) { int c = new_slot(nil, view, s); slots[s].content = c; for (int i = 0; i < 4; i++) { slots[c].var[i] = var_count++; if (i < 2) { struct IPConstraint *k = new_constraint(0, 0, 1000); term(k, c, i, 1); term(k, s, i, -1); } else { term(new_constraint(1, 0, 1000), c, i, 1); weak_value(c, i, 0, 1); } } }
    for (UILayoutGuide *g in [view _ip_guides]) {
        int kind = g->_kind; if (kind == GuideContent) { set_slot(g, slots[s].content); slots[slots[s].content].item = g; continue; }
        int k = new_slot(g, view, s); set_slot(g, k); for (int i = 0; i < 4; i++) slots[k].var[i] = var_count++;
        if (kind == GuideCustom) { for (int i = 2; i < 4; i++) { term(new_constraint(1, 0, 1000), k, i, 1); weak_value(k, i, 0, 1); } weak_value(k, 0, 0, 1); weak_value(k, 1, 0, 1); continue; }
        UIEdgeInsets i = {0, 0, 0, 0}; if (kind == GuideSafeArea || kind == GuideMargins) i = view.safeAreaInsets; if (kind == GuideMargins) { UIEdgeInsets m = view.layoutMargins; i.top += m.top; i.left += m.left; i.bottom += m.bottom; i.right += m.right; }
        struct IPConstraint *c = new_constraint(0, -i.left, 1000); term(c, k, 0, 1); term(c, s, 0, -1); c = new_constraint(0, -i.top, 1000); term(c, k, 1, 1); term(c, s, 1, -1);
        c = new_constraint(0, i.left + i.right, 1000); term(c, k, 2, 1); term(c, s, 2, -1); c = new_constraint(0, i.top + i.bottom, 1000); term(c, k, 3, 1); term(c, s, 3, -1);
    }
    if (automatic) {
        CGSize size; NSNumber *known = is_label && [(UILabel *)view numberOfLines] != 1 ? objc_getAssociatedObject(view, &kWidth) : nil;
        if (known) { size = [view sizeThatFits:CGSizeMake([known doubleValue], 0)]; CGSize full = [view sizeThatFits:CGSizeMake(0, 0)]; size.width = MIN(full.width, [known doubleValue]); } else size = view.intrinsicContentSize;
        intrinsic(s, 0, known ? MAX(size.width, 0) : ceil(size.width), view); intrinsic(s, 1, ceil(size.height), view);
        // Without enough constraints, prefer being empty over staying where it is.
        // Otherwise, a view that only has a bottom edge would cover everything.
        CGRect f = view.frame; weak_value(s, 0, f.origin.x, 0.01); weak_value(s, 1, f.origin.y, 0.01); weak_value(s, 2, 0, 0.1); weak_value(s, 3, 0, 0.1);
    }
    for (UIView *child in view.subviews) collect(child, s);
}
static double value_of(int s, int which, const double *values) { return slots[s].var[which] < 0 ? slots[s].value[which] : values[slots[s].var[which]]; }
static double snap(double v) { return floor(v * 2 + 0.5) / 2; }

/// Returns YES if another round is needed.
static BOOL solve_once(UIView *root, CGSize *fitting, BOOL apply) {
    generation++; slot_count = var_count = list_count = 0; anything_to_do = NO; solve_root = root;
    collect(root, -1);
    if (fitting) for (int i = 2; i < 4; i++) { slots[0].var[i] = var_count++; double wanted = i == 2 ? fitting->width : fitting->height; weak_value(0, i, wanted > 0 && wanted < 9999 ? wanted : 0, i == 2 && wanted > 0 ? 999 : 50); }
    if (!anything_to_do && !fitting) return NO;
    for (int i = 0; i < slot_count; i++) if (slots[i].item == slots[i].view) [slots[i].view _ip_addStackConstraints];
    NSMutableArray *stale = nil;
    for (NSLayoutConstraint *c in gActive) {
        id a = c.firstItem, b = c.secondItem;
        if (!a || (c.hasSecond && !b)) { if (!stale) stale = [NSMutableArray array]; [stale addObject:c]; continue; }
        IPRaw(a, c.firstAttribute, c.relation, b, c.secondAttribute, c.multiplier, c.constant, c.priority);
    }
    for (NSLayoutConstraint *c in stale) c.active = NO;
    double *values = calloc(var_count + 1, sizeof *values);
    int broken = _ipain_solve(list, list_count, values, var_count);
    static BOOL warned; if (broken && !warned) { warned = YES; NSLog(@"Auto Layout: had to ignore %d contradicting constraint(s) in %@", broken, [root class]); }
    if (fitting) *fitting = CGSizeMake(value_of(0, 2, values), value_of(0, 3, values));
    BOOL again = NO;
    if (apply) for (int i = 1; i < slot_count; i++) {
        struct Slot *s = &slots[i]; int p = s->parent; double v[4]; for (int j = 0; j < 4; j++) v[j] = value_of(i, j, values);
        CGRect f = CGRectMake(snap(v[0]) - snap(value_of(p, 0, values)), snap(v[1]) - snap(value_of(p, 1, values)), snap(v[2]), snap(v[3]));
        if (slots[p].content == i) { if (s->touched && [s->view isKindOfClass:[UIScrollView class]]) { UIScrollView *sv = (UIScrollView *)s->view; CGSize old = sv.contentSize; if (fabs(old.width - f.size.width) > 0.01 || fabs(old.height - f.size.height) > 0.01) sv.contentSize = f.size; } if (s->item) ((UILayoutGuide *)s->item)->_frame = f; continue; }
        if (s->item != s->view) { ((UILayoutGuide *)s->item)->_frame = f; continue; }
        if (s->var[2] < 0) continue;
        UIView *view = s->view;
        if ([view isKindOfClass:[UILabel class]] && [(UILabel *)view numberOfLines] != 1) { NSNumber *known = objc_getAssociatedObject(view, &kWidth); if (!known || fabs([known doubleValue] - f.size.width) > 0.6) { CGSize want = [view sizeThatFits:CGSizeMake(f.size.width, 0)]; objc_setAssociatedObject(view, &kWidth, @(f.size.width), 1); if (fabs(want.height - f.size.height) > 0.6) again = YES; } }
        CGRect b = view.bounds; CGPoint center = CGPointMake(f.origin.x + f.size.width / 2, f.origin.y + f.size.height / 2), old = view.center;
        if (fabs(b.size.width - f.size.width) > 0.01 || fabs(b.size.height - f.size.height) > 0.01 || fabs(old.x - center.x) > 0.01 || fabs(old.y - center.y) > 0.01) [view.superview setNeedsLayout];
        if (fabs(b.size.width - f.size.width) > 0.01 || fabs(b.size.height - f.size.height) > 0.01) { b.size = f.size; view.bounds = b; }
        if (fabs(old.x - center.x) > 0.01 || fabs(old.y - center.y) > 0.01) view.center = center;
    }
    free(values);
    return again;
}
@implementation _IPLayout
+ (void)solveRoot:(UIView *)root { for (int i = 0; i < 3 && solve_once(root, NULL, YES); i++); }
@end
@implementation UIView (Fitting)
- (CGSize)systemLayoutSizeFittingSize:(CGSize)s { CGSize r = s; if (solve_once(self, &r, YES)) { r = s; solve_once(self, &r, YES); } return CGSizeMake(ceil(r.width), ceil(r.height)); }
- (CGSize)systemLayoutSizeFittingSize:(CGSize)s withHorizontalFittingPriority:(float)h verticalFittingPriority:(float)v { return [self systemLayoutSizeFittingSize:s]; }
@end

// === Stack views ===
@implementation UIStackView { NSMutableArray *_arranged; NSMutableDictionary *_custom; }
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) _arranged = [NSMutableArray new]; return self; }
- (instancetype)initWithArrangedSubviews:(NSArray *)views { if ((self = [self initWithFrame:CGRectMake(0, 0, 0, 0)])) for (UIView *v in views) [self addArrangedSubview:v]; return self; }
- (NSArray *)arrangedSubviews { return [_arranged copy]; }
- (void)insertArrangedSubview:(UIView *)v atIndex:(NSUInteger)i { [_arranged removeObject:v]; [_arranged insertObject:v atIndex:MIN(i, _arranged.count)]; v.translatesAutoresizingMaskIntoConstraints = NO; if (v.superview != self) [self addSubview:v]; _ipain_set_needs_layout(); }
- (void)addArrangedSubview:(UIView *)v { [self insertArrangedSubview:v atIndex:_arranged.count]; }
- (void)removeArrangedSubview:(UIView *)v { [_arranged removeObject:v]; _ipain_set_needs_layout(); }
- (void)setCustomSpacing:(CGFloat)s afterView:(UIView *)v { if (!_custom) _custom = [NSMutableDictionary new]; _custom[@((unsigned long)(__bridge void *)v)] = @(s); _ipain_set_needs_layout(); }
#define CHANGED(Type, name, Setter) - (void)Setter:(Type)v { name = v; _ipain_set_needs_layout(); }
CHANGED(NSInteger, _axis, setAxis) CHANGED(NSInteger, _alignment, setAlignment) CHANGED(NSInteger, _distribution, setDistribution) CHANGED(CGFloat, _spacing, setSpacing) CHANGED(BOOL, _layoutMarginsRelativeArrangement, setLayoutMarginsRelativeArrangement)
- (void)_ip_addStackConstraints {
    BOOL v = _axis == 1; NSInteger start = v ? Top : Left, end = v ? Bottom : Right, size = v ? Height : Width, across_start = v ? Left : Top, across_end = v ? Right : Bottom, across_size = v ? Width : Height;
    UIEdgeInsets m = _layoutMarginsRelativeArrangement ? self.layoutMargins : UIEdgeInsetsMake(0, 0, 0, 0); CGFloat before = v ? m.top : m.left, after = v ? m.bottom : m.right, abefore = v ? m.left : m.top, aafter = v ? m.right : m.bottom;
    NSMutableArray *views = [NSMutableArray array]; for (UIView *a in _arranged) if (!a.hidden && a.superview == self) [views addObject:a];
    IPRaw(self, size, 0, nil, 0, 1, 0, 5); IPRaw(self, across_size, 0, nil, 0, 1, 0, 5); // stay small
    if (!views.count) return;
    UIView *previous = nil, *before_previous = nil, *first = views[0]; double total = 0; if (_distribution == 2) for (UIView *a in views) { CGSize s = a.intrinsicContentSize; total += MAX(v ? s.height : s.width, 0); }
    for (UIView *a in views) {
        if (!previous) IPRaw(a, start, 0, self, start, 1, before, 1000);
        else {
            NSNumber *custom = _custom[@((unsigned long)(__bridge void *)previous)]; CGFloat gap = custom ? [custom doubleValue] : _spacing;
            IPRaw(a, start, _distribution >= 3 ? 1 : 0, previous, end, 1, gap, 1000); if (_distribution >= 3) IPRaw(a, start, 0, previous, end, 1, gap, 4);
            if (_distribution == 1) IPRaw(a, size, 0, first, size, 1, 0, 1000);
            if (_distribution == 3 && before_previous) IPRawGap(a, start, previous, end, previous, start, before_previous, end, 900);
            if (_distribution == 4 && before_previous) IPRawGap(a, v ? CenterY : CenterX, previous, v ? CenterY : CenterX, previous, v ? CenterY : CenterX, before_previous, v ? CenterY : CenterX, 900);
        }
        if (_distribution == 2 && total > 0) { CGSize s = a.intrinsicContentSize; double mine = MAX(v ? s.height : s.width, 0); IPRaw(a, size, 0, self, size, mine / total, -_spacing * (views.count - 1) * mine / total, 999); }
        if (_alignment == 0) { IPRaw(a, across_start, 0, self, across_start, 1, abefore, 1000); IPRaw(a, across_end, 0, self, across_end, 1, -aafter, 1000); }
        else {
            IPRaw(a, across_start, 1, self, across_start, 1, abefore, 1000); IPRaw(a, across_end, -1, self, across_end, 1, -aafter, 1000);
            if (_alignment == 1) IPRaw(a, across_start, 0, self, across_start, 1, abefore, 1000);
            else if (_alignment == 3) IPRaw(a, v ? CenterX : CenterY, 0, self, v ? CenterX : CenterY, 1, (abefore - aafter) / 2, 1000);
            else if (_alignment == 4) IPRaw(a, across_end, 0, self, across_end, 1, -aafter, 1000);
            else if (a != first) IPRaw(a, _alignment == 2 ? FirstBaseline : LastBaseline, 0, first, _alignment == 2 ? FirstBaseline : LastBaseline, 1, 0, 1000);
        }
        before_previous = previous; previous = a;
    }
    IPRaw(previous, end, 0, self, end, 1, -after, 1000);
}
- (CGSize)sizeThatFits:(CGSize)s { return [self systemLayoutSizeFittingSize:s]; }
@end
