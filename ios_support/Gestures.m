/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Gesture recognizers.
#import "internal.h"
enum { Possible, Began, Changed, Ended, Cancelled, Failed };

@interface _IPTarget : NSObject { @public __weak id target; SEL action; }
@end
@implementation _IPTarget
@end
@interface UIGestureRecognizer () { @public NSMutableArray *_targets, *_touches, *_waitingFor; BOOL _finished, _pending; }
@property(nonatomic, weak) UIView *view;
@end

static NSMutableArray *gCurrent; // Recognizers for the touches in progress
static BOOL gCancelled; // Whether the view was told to forget about them

@implementation UIGestureRecognizer
- (instancetype)init { return [self initWithTarget:nil action:NULL]; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super init])) { _targets = [NSMutableArray new]; _touches = [NSMutableArray new]; _enabled = _cancelsTouchesInView = _delaysTouchesEnded = YES; if (t) [self addTarget:t action:a]; } return self; }
- (void)addTarget:(id)t action:(SEL)a { _IPTarget *x = [_IPTarget new]; x->target = t; x->action = a; [_targets addObject:x]; }
- (void)removeTarget:(id)t action:(SEL)a { for (_IPTarget *x in [_targets copy]) if ((!t || x->target == t) && (!a || x->action == a)) [_targets removeObject:x]; }
- (NSUInteger)numberOfTouches { return _touches.count; }
- (CGPoint)_center:(UIView *)v { CGPoint r = {0, 0}; for (UITouch *t in _touches) { CGPoint p = [t locationInView:v]; r.x += p.x / _touches.count; r.y += p.y / _touches.count; } return r; }
- (CGPoint)locationInView:(UIView *)v { return [self _center:v]; }
- (CGPoint)locationOfTouch:(NSUInteger)i inView:(UIView *)v { return [(UITouch *)_touches[i] locationInView:v]; }
- (void)requireGestureRecognizerToFail:(UIGestureRecognizer *)g { if (!_waitingFor) _waitingFor = [NSMutableArray new]; [_waitingFor addObject:g]; }
- (void)_fire { if (_state == Ended || _state == Cancelled) [self performSelector:@selector(_didFinish)]; for (_IPTarget *x in [_targets copy]) { id t = x->target; if (t) [t performSelector:x->action withObject:self]; } }
- (void)_didFinish {}
- (BOOL)_mayBegin { id d = _delegate; if ([d respondsToSelector:@selector(gestureRecognizerShouldBegin:)]) return (BOOL)(((unsigned long)(__bridge void *)[d performSelector:@selector(gestureRecognizerShouldBegin:) withObject:self]) & 0xff); return YES; }
- (void)gestureRecognizerShouldBegin:(id)g {}
- (void)_tryPending { if (!_pending) return; for (UIGestureRecognizer *g in _waitingFor) if (g.enabled && g->_state == Possible && !g->_finished) return; _pending = NO; BOOL blocked = NO; for (UIGestureRecognizer *g in _waitingFor) if (g->_state != Possible && g->_state != Failed) blocked = YES; if (!blocked) [self _fire]; [self _finish]; }
- (void)_finish { _finished = YES; _state = Possible; [self reset]; }
- (void)setState:(NSInteger)state {
    if (state == Failed) { _state = Failed; for (UIGestureRecognizer *g in [gCurrent copy]) if (g != self) [g _tryPending]; return; }
    BOOL starting = _state == Possible && state != Cancelled;
    if (starting) {
        if (![self _mayBegin]) { _state = Failed; return; }
        // Only one recognizer gets to act at a time, unless a delegate says so.
        for (UIGestureRecognizer *g in [gCurrent copy]) if (g != self && !g->_finished && g->_state != Failed && ![self _alongside:g]) { if (g->_state == Possible && !g->_pending && [g->_waitingFor indexOfObjectIdenticalTo:self] == NSNotFound) g->_state = Failed; else if (g->_state == Began || g->_state == Changed) { _state = Failed; return; } }
        if (_cancelsTouchesInView) gCancelled = YES;
        if (state == Ended && _waitingFor.count) { _state = Ended; _pending = YES; [self performSelector:@selector(_tryPending) withObject:nil afterDelay:0.32]; [self _tryPending]; return; }
    }
    _state = state; [self _fire];
}
- (BOOL)_alongside:(UIGestureRecognizer *)g { SEL s = @selector(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:); for (int i = 0; i < 2; i++) { UIGestureRecognizer *a = i ? g : self, *b = i ? self : g; id d = a.delegate; if ([d respondsToSelector:s] && ((unsigned long)(__bridge void *)[d performSelector:s withObject:a withObject:b] & 0xff)) return YES; } return NO; }
- (void)gestureRecognizer:(id)a shouldRecognizeSimultaneouslyWithGestureRecognizer:(id)b {}
- (void)touchesBegan:(id)t withEvent:(id)e {} - (void)touchesMoved:(id)t withEvent:(id)e {} - (void)touchesEnded:(id)t withEvent:(id)e {} - (void)touchesCancelled:(id)t withEvent:(id)e { if (_state == Began || _state == Changed) self.state = Cancelled; }
- (void)reset {}

static BOOL in_control(UIView *touched, UIView *view) { for (UIView *v = touched; v && v != view; v = v.superview) if ([v isKindOfClass:[UIControl class]]) return YES; return NO; }
/// Called by the emulator before it gives touches to a view. If this returns
/// YES, the view should stop getting them.
+ (BOOL)_ip_touches:(NSSet *)touches phase:(NSInteger)phase event:(id)event view:(UIView *)view {
    if (!gCurrent) gCurrent = [NSMutableArray new];
    if (phase == 0) {
        BOOL fresh = YES; for (UIGestureRecognizer *g in gCurrent) if (g->_touches.count) fresh = NO;
        if (fresh) { for (UIGestureRecognizer *g in [gCurrent copy]) if (!g->_pending && !g->_finished && g->_state != Possible) [g _finish]; [gCurrent removeAllObjects]; gCancelled = NO; }
        for (UIView *v = view; v; v = v.superview) for (UIGestureRecognizer *g in v.gestureRecognizers) { if (!g.enabled || (in_control(view, v) && [g isKindOfClass:[UITapGestureRecognizer class]])) continue; id d = g.delegate; SEL s = @selector(gestureRecognizer:shouldReceiveTouch:); if ([d respondsToSelector:s] && !((unsigned long)(__bridge void *)[d performSelector:s withObject:g withObject:touches.anyObject] & 0xff)) continue; if ([gCurrent indexOfObjectIdenticalTo:g] == NSNotFound) { [gCurrent addObject:g]; g->_finished = NO; } }
    }
    for (UIGestureRecognizer *g in [gCurrent copy]) {
        if (g->_finished || g->_pending) continue;
        if (phase == 0) { for (id t in touches) if ([view isDescendantOfView:g.view]) [g->_touches addObject:t]; }
        if (g->_state != Failed) { if (phase == 0) [g touchesBegan:touches withEvent:event]; else if (phase == 1) [g touchesMoved:touches withEvent:event]; else if (phase == 3) [g touchesEnded:touches withEvent:event]; else [g touchesCancelled:touches withEvent:event]; }
        if (phase >= 3) for (id t in touches) [g->_touches removeObject:t];
        if (!g->_pending && (g->_state == Ended || g->_state == Cancelled || (g->_state == Failed && !g->_touches.count))) { NSInteger s = g->_state; [g _finish]; if (s == Failed) for (UIGestureRecognizer *o in [gCurrent copy]) [o _tryPending]; }
    }
    BOOL res = gCancelled;
    if (phase >= 3) { BOOL any = NO; for (UIGestureRecognizer *g in gCurrent) if (g->_touches.count) any = YES; if (!any) gCancelled = NO; }
    return res;
}
- (void)gestureRecognizer:(id)g shouldReceiveTouch:(id)t {}
@end

@implementation UITapGestureRecognizer { CGPoint _start; NSUInteger _count; NSTimeInterval _last; NSUInteger _most; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super initWithTarget:t action:a])) _numberOfTapsRequired = _numberOfTouchesRequired = 1; return self; }
- (void)touchesBegan:(id)t withEvent:(id)e { CGPoint p = [self locationInView:nil]; if (_count && (CACurrentMediaTime() - _last > 0.35 || fabs(p.x - _start.x) > 30 || fabs(p.y - _start.y) > 30)) _count = 0; _start = p; _most = MAX(_most, _touches.count); }
- (void)touchesMoved:(id)t withEvent:(id)e { CGPoint p = [self locationInView:nil]; if (fabs(p.x - _start.x) > 12 || fabs(p.y - _start.y) > 12) { _count = 0; self.state = Failed; } }
- (void)touchesEnded:(id)t withEvent:(id)e {
    if (_touches.count > 1) return; // more to come
    if (_most < _numberOfTouchesRequired) { self.state = Failed; return; }
    if (++_count >= _numberOfTapsRequired) { _count = 0; self.state = Ended; } else { _last = CACurrentMediaTime(); [self performSelector:@selector(_expire) withObject:nil afterDelay:0.35]; }
}
- (void)_expire { if (_count && CACurrentMediaTime() - _last >= 0.3) { _count = 0; self.state = Failed; _finished = YES; _state_reset(self); for (UIGestureRecognizer *g in [gCurrent copy]) [g _tryPending]; } }
static void _state_reset(UIGestureRecognizer *g) { [g performSelector:@selector(_finish)]; }
- (void)reset { _most = 0; }
@end

@implementation UIPanGestureRecognizer { CGPoint _start, _last, _velocity; NSTimeInterval _time; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super initWithTarget:t action:a])) { _minimumNumberOfTouches = 1; _maximumNumberOfTouches = ~0ul; } return self; }
- (void)touchesBegan:(id)t withEvent:(id)e { CGPoint p = [self locationInView:nil]; if (_touches.count > [(NSSet *)t count]) { _start.x += p.x - _last.x; _start.y += p.y - _last.y; } else { _start = p; _velocity = CGPointMake(0, 0); } _last = p; _time = CACurrentMediaTime(); }
- (void)touchesMoved:(id)t withEvent:(id)e {
    CGPoint p = [self locationInView:nil]; NSTimeInterval now = CACurrentMediaTime(), dt = now - _time; if (dt > 0.001) { _velocity = CGPointMake((p.x - _last.x) / dt * 0.6 + _velocity.x * 0.4, (p.y - _last.y) / dt * 0.6 + _velocity.y * 0.4); _last = p; _time = now; }
    if (_touches.count < _minimumNumberOfTouches || _touches.count > _maximumNumberOfTouches) return;
    if (self.state == Possible) { if (fabs(p.x - _start.x) + fabs(p.y - _start.y) > 10) { self.state = Began; } } else if (self.state == Began || self.state == Changed) self.state = Changed;
}
- (void)touchesEnded:(id)t withEvent:(id)e { if (_touches.count > [(NSSet *)t count] && _touches.count - [(NSSet *)t count] >= _minimumNumberOfTouches) return; if (CACurrentMediaTime() - _time > 0.1) _velocity = CGPointMake(0, 0); self.state = self.state == Began || self.state == Changed ? Ended : Failed; }
- (CGPoint)translationInView:(UIView *)v { CGPoint p = [self locationInView:nil]; if (!_touches.count) p = _last; CGPoint a = [v ?: self.view convertPoint:_start fromView:nil], b = [v ?: self.view convertPoint:p fromView:nil]; return CGPointMake(b.x - a.x, b.y - a.y); }
- (void)setTranslation:(CGPoint)t inView:(UIView *)v { CGPoint p = [self locationInView:nil]; _start = CGPointMake(p.x - t.x, p.y - t.y); }
- (CGPoint)velocityInView:(UIView *)v { return _velocity; }
@end
// There's no pointer to hover with
@interface UIHoverGestureRecognizer : UIGestureRecognizer
@end
@implementation UIHoverGestureRecognizer
@end
@interface UIScreenEdgePanGestureRecognizer : UIPanGestureRecognizer
@property(nonatomic) NSUInteger edges;
@end
@implementation UIScreenEdgePanGestureRecognizer
- (void)touchesBegan:(id)t withEvent:(id)e { CGPoint p = [self locationInView:nil]; CGSize s = [UIScreen mainScreen].bounds.size; if (((_edges & 2) && p.x < 20) || ((_edges & 8) && p.x > s.width - 20) || ((_edges & 1) && p.y < 20) || ((_edges & 4) && p.y > s.height - 20)) [super touchesBegan:t withEvent:e]; else self.state = Failed; }
@end

@implementation UILongPressGestureRecognizer { CGPoint _start; int _serial; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super initWithTarget:t action:a])) { _minimumPressDuration = 0.5; _allowableMovement = 10; } return self; }
- (void)touchesBegan:(id)t withEvent:(id)e { _start = [self locationInView:nil]; int serial = ++_serial; __weak UILongPressGestureRecognizer *me = self; dispatch_after(dispatch_time(0, (long long)(_minimumPressDuration * 1e9)), MAINQ, ^{ UILongPressGestureRecognizer *s = me; if (s && s->_serial == serial && s.state == Possible && s->_touches.count) s.state = Began; }); }
- (void)touchesMoved:(id)t withEvent:(id)e { CGPoint p = [self locationInView:nil]; if (self.state == Possible) { if (fabs(p.x - _start.x) > _allowableMovement || fabs(p.y - _start.y) > _allowableMovement) self.state = Failed; } else if (self.state == Began || self.state == Changed) self.state = Changed; }
- (void)touchesEnded:(id)t withEvent:(id)e { _serial++; self.state = self.state == Began || self.state == Changed ? Ended : Failed; }
@end

@implementation UISwipeGestureRecognizer { CGPoint _start; NSTimeInterval _time; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super initWithTarget:t action:a])) _direction = 1; return self; }
- (void)touchesBegan:(id)t withEvent:(id)e { _start = [self locationInView:nil]; _time = CACurrentMediaTime(); }
- (void)touchesMoved:(id)t withEvent:(id)e {
    CGPoint p = [self locationInView:nil]; CGFloat x = p.x - _start.x, y = p.y - _start.y; if (CACurrentMediaTime() - _time > 0.5) { self.state = Failed; return; }
    if (fabs(x) < 40 && fabs(y) < 40) return; NSUInteger d = fabs(x) > fabs(y) ? (x > 0 ? 1 : 2) : (y < 0 ? 4 : 8); self.state = (d & _direction) ? Ended : Failed;
}
- (void)touchesEnded:(id)t withEvent:(id)e { self.state = Failed; }
@end

static CGFloat spread(NSArray *touches, CGFloat *angle) { if (touches.count < 2) return 0; CGPoint a = [touches[0] locationInView:nil], b = [touches[1] locationInView:nil]; extern double atan2(double, double); if (angle) *angle = atan2(b.y - a.y, b.x - a.x); return sqrt((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)); }
@implementation UIPinchGestureRecognizer { CGFloat _base; }
- (instancetype)initWithTarget:(id)t action:(SEL)a { if ((self = [super initWithTarget:t action:a])) _scale = 1; return self; }
- (void)touchesBegan:(id)t withEvent:(id)e { if (_touches.count == 2) { _base = spread(_touches, NULL); _scale = 1; } }
- (void)setScale:(CGFloat)s { _scale = s; if (_touches.count >= 2) _base = spread(_touches, NULL) / MAX(s, 0.0001); }
- (void)touchesMoved:(id)t withEvent:(id)e { if (_touches.count < 2 || _base <= 0) return; CGFloat s = spread(_touches, NULL) / _base; if (self.state == Possible) { if (fabs(s - 1) * _base > 8) { _scale = s; self.state = Began; } } else { _scale = s; self.state = Changed; } }
- (void)touchesEnded:(id)t withEvent:(id)e { self.state = self.state == Began || self.state == Changed ? Ended : Failed; }
- (CGFloat)velocity { return 0; }
@end
@interface UIRotationGestureRecognizer : UIGestureRecognizer
@property(nonatomic) CGFloat rotation;
@end
@implementation UIRotationGestureRecognizer { CGFloat _base; }
- (void)touchesBegan:(id)t withEvent:(id)e { if (_touches.count == 2) { spread(_touches, &_base); _rotation = 0; } }
- (void)setRotation:(CGFloat)r { CGFloat now; _rotation = r; if (_touches.count >= 2) { spread(_touches, &now); _base = now - r; } }
- (void)touchesMoved:(id)t withEvent:(id)e { if (_touches.count < 2) return; CGFloat now; spread(_touches, &now); CGFloat r = now - _base; while (r > 3.14159265) r -= 6.2831853; while (r < -3.14159265) r += 6.2831853; if (self.state == Possible) { if (fabs(r) > 0.05) { _rotation = r; self.state = Began; } } else { _rotation = r; self.state = Changed; } }
- (void)touchesEnded:(id)t withEvent:(id)e { self.state = self.state == Began || self.state == Changed ? Ended : Failed; }
@end

@implementation UIView (Gestures)
- (NSArray *)gestureRecognizers { return objc_getAssociatedObject(self, @selector(gestureRecognizers)); }
- (void)setGestureRecognizers:(NSArray *)a { for (UIGestureRecognizer *g in self.gestureRecognizers) g.view = nil; for (UIGestureRecognizer *g in a) g.view = self; objc_setAssociatedObject(self, @selector(gestureRecognizers), [a copy], 1); }
- (void)addGestureRecognizer:(UIGestureRecognizer *)g { [g.view removeGestureRecognizer:g]; self.gestureRecognizers = [self.gestureRecognizers ?: @[] arrayByAddingObject:g]; }
- (void)removeGestureRecognizer:(UIGestureRecognizer *)g { NSMutableArray *a = [self.gestureRecognizers mutableCopy]; [a removeObject:g]; g.view = nil; self.gestureRecognizers = a; }
@end
