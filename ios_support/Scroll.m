/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Scroll views.
#import "internal.h"
@interface UIScrollView ()
@property(nonatomic) BOOL pagingEnabled, bounces, alwaysBounceVertical, alwaysBounceHorizontal, showsVerticalScrollIndicator, showsHorizontalScrollIndicator, directionalLockEnabled, scrollsToTop, delaysContentTouches, canCancelContentTouches; @property(nonatomic) NSInteger contentInsetAdjustmentBehavior, keyboardDismissMode, indicatorStyle; @property(nonatomic) CGFloat decelerationRate, minimumZoomScale, maximumZoomScale, zoomScale; @property(nonatomic) UIEdgeInsets scrollIndicatorInsets; @property(nonatomic, readonly) UIPanGestureRecognizer *panGestureRecognizer;
@end
const CGFloat UIScrollViewDecelerationRateNormal = 0.998, UIScrollViewDecelerationRateFast = 0.99;
@protocol _IPScrollDelegate
- (void)scrollViewDidScroll:(id)s; - (void)scrollViewWillBeginDragging:(id)s; - (void)scrollViewDidEndDragging:(id)s willDecelerate:(BOOL)d; - (void)scrollViewDidEndDecelerating:(id)s; - (void)scrollViewDidEndScrollingAnimation:(id)s;
@end
#define TELL(s, call) if ([_delegate respondsToSelector:@selector(s)]) [_delegate call]

@implementation UIScrollView { CGPoint _offset, _start, _velocity, _from, _to; CGSize _size; UIEdgeInsets _inset; __unsafe_unretained id _delegate; CADisplayLink *_link; double _time, _length; int _mode; UIView *_bars[2]; UIPanGestureRecognizer *_pan; int _fade; BOOL _enabled, _placed; }
@dynamic contentSize, contentOffset, contentInset, delegate, scrollEnabled;
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _enabled = _bounces = _showsVerticalScrollIndicator = _showsHorizontalScrollIndicator = _scrollsToTop = YES; _decelerationRate = UIScrollViewDecelerationRateNormal; _zoomScale = _minimumZoomScale = _maximumZoomScale = 1; self.clipsToBounds = YES; _pan = [[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(_dragged:)]; _pan.delegate = self; [self addGestureRecognizer:_pan]; } return self; }
- (void)dealloc { [_link invalidate]; }
- (id)delegate { return _delegate; } - (void)setDelegate:(id)d { _delegate = d; }
- (BOOL)scrollEnabled { return _enabled; } - (BOOL)isScrollEnabled { return _enabled; } - (void)setScrollEnabled:(BOOL)e { _enabled = e; } - (UIPanGestureRecognizer *)panGestureRecognizer { return _pan; }
- (BOOL)isDragging { return _pan.state == 1 || _pan.state == 2; } - (BOOL)isTracking { return self.isDragging; } - (BOOL)isDecelerating { return _mode == 1; } - (void)setZoomScale:(CGFloat)z animated:(BOOL)a {} - (void)flashScrollIndicators { [self _showBars]; } - (void)setRefreshControl:(id)c {}
- (CGSize)contentSize { return _size; }
- (void)setContentSize:(CGSize)s { _size = s; [self setNeedsLayout]; if (_mode != 1 && !self.isDragging) { CGPoint p = [self _limit:_offset]; if ((_offset.y > p.y || _offset.x > p.x) && _offset.y > 0) self.contentOffset = p; } }
- (UIEdgeInsets)contentInset { return _inset; } - (void)setContentInset:(UIEdgeInsets)i { CGFloat old = self.adjustedContentInset.top; BOOL at_top = fabs(_offset.y + old) < 0.5; _inset = i; if (at_top) self.contentOffset = CGPointMake(_offset.x, -self.adjustedContentInset.top); }
/// Content starts below bars, if this is the main view of a screen.
- (UIEdgeInsets)adjustedContentInset { UIEdgeInsets i = _inset; if (_contentInsetAdjustmentBehavior == 2) return i; if (_contentInsetAdjustmentBehavior != 3 && _size.height <= self.bounds.size.height && !_alwaysBounceVertical && ![self isKindOfClass:[UITableView class]]) return i; UIEdgeInsets s = self.safeAreaInsets; i.top += s.top; i.bottom += s.bottom; return i; }
- (CGPoint)contentOffset { return _offset; }
- (void)setContentOffset:(CGPoint)p { if (p.x == _offset.x && p.y == _offset.y) return; _offset = p; CGRect b = self.bounds; b.origin = p; [super setBounds:b]; [self _placeBars]; [self setNeedsLayout]; TELL(scrollViewDidScroll:, scrollViewDidScroll:self); }
- (void)setBounds:(CGRect)b { CGPoint o = b.origin; b.origin = _offset; [super setBounds:b]; if (o.x != _offset.x || o.y != _offset.y) self.contentOffset = o; }
- (void)layoutSubviews { [super layoutSubviews]; CGFloat top = self.adjustedContentInset.top; if (!_placed && self.window && self.bounds.size.height > 0) { _placed = YES; if (_offset.y == 0 && top > 0) self.contentOffset = CGPointMake(_offset.x, -top); } objc_setAssociatedObject(self, @selector(layoutSubviews), @(top), 1); }
- (CGPoint)_limit:(CGPoint)p { UIEdgeInsets i = self.adjustedContentInset; CGSize b = self.bounds.size; return CGPointMake(MAX(-i.left, MIN(p.x, _size.width + i.right - b.width)), MAX(-i.top, MIN(p.y, _size.height + i.bottom - b.height))); }
- (BOOL)_canMove:(BOOL)vertical { UIEdgeInsets i = self.adjustedContentInset; CGSize b = self.bounds.size; return vertical ? _alwaysBounceVertical || _size.height + i.top + i.bottom > b.height + 0.5 : _alwaysBounceHorizontal || _size.width + i.left + i.right > b.width + 0.5; }
- (BOOL)gestureRecognizerShouldBegin:(UIGestureRecognizer *)g { if (g != _pan) return YES; if (!_enabled) return NO; CGPoint t = [_pan translationInView:self]; return fabs(t.y) > fabs(t.x) ? [self _canMove:YES] : [self _canMove:NO]; }
- (void)_stop { _mode = 0; [_link invalidate]; _link = nil; }
- (void)_run:(int)mode { [self _stop]; _mode = mode; _time = CACurrentMediaTime(); _link = [CADisplayLink displayLinkWithTarget:self selector:@selector(_tick:)]; [_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes]; }
- (void)_glide:(CGPoint)to seconds:(double)s { _from = _offset; _to = to; _length = s; [self _run:2]; }
static CGFloat rubber(CGFloat want, CGFloat limit, CGFloat size) { CGFloat over = want - limit; return limit + (over < 0 ? -1 : 1) * (1 - 1 / (fabs(over) * 0.55 / MAX(size, 1) + 1)) * size; }
- (void)_dragged:(UIPanGestureRecognizer *)g {
    if (g.state == 1) { [self _stop]; _start = _offset; TELL(scrollViewWillBeginDragging:, scrollViewWillBeginDragging:self); if (_keyboardDismissMode) [self.window performSelector:@selector(endEditing:) withObject:self]; }
    if (g.state == 1 || g.state == 2) { CGPoint t = [g translationInView:self.superview], p = CGPointMake(_start.x - t.x, _start.y - t.y); if (![self _canMove:NO]) p.x = _start.x; if (![self _canMove:YES]) p.y = _start.y; CGPoint l = [self _limit:p]; CGSize b = self.bounds.size; if (_bounces) { if (l.x != p.x) p.x = rubber(p.x, l.x, b.width); if (l.y != p.y) p.y = rubber(p.y, l.y, b.height); } else p = l; self.contentOffset = p; [self _showBars]; return; }
    CGPoint v = [g velocityInView:self]; _velocity = CGPointMake([self _canMove:NO] ? -v.x / 1000 : 0, [self _canMove:YES] ? -v.y / 1000 : 0); CGPoint l = [self _limit:_offset]; CGSize b = self.bounds.size;
    if (_pagingEnabled && b.width > 0 && b.height > 0) { CGPoint p = CGPointMake(floor(_offset.x / b.width + 0.5) * b.width, floor(_offset.y / b.height + 0.5) * b.height); if (fabs(_velocity.x) > 0.25) p.x = (_velocity.x > 0 ? ceil(_offset.x / b.width) : floor(_offset.x / b.width)) * b.width; if (fabs(_velocity.y) > 0.25) p.y = (_velocity.y > 0 ? ceil(_offset.y / b.height) : floor(_offset.y / b.height)) * b.height; TELL(scrollViewDidEndDragging:willDecelerate:, scrollViewDidEndDragging:self willDecelerate:YES); [self _glide:[self _limit:p] seconds:0.3]; return; }
    BOOL moving = fabs(_velocity.x) > 0.05 || fabs(_velocity.y) > 0.05, outside = l.x != _offset.x || l.y != _offset.y; TELL(scrollViewDidEndDragging:willDecelerate:, scrollViewDidEndDragging:self willDecelerate:moving || outside);
    if (outside) [self _glide:l seconds:0.35]; else if (moving) [self _run:1]; else _fade = 20;
}
- (void)_tick:(CADisplayLink *)k {
    double now = CACurrentMediaTime();
    if (_mode == 2) { double t = MIN(1, (now - _time) / _length), e = 1 - (1 - t) * (1 - t) * (1 - t); self.contentOffset = CGPointMake(_from.x + (_to.x - _from.x) * e, _from.y + (_to.y - _from.y) * e); [self _showBars]; if (t >= 1) { [self _stop]; if (_length == 0.3) TELL(scrollViewDidEndScrollingAnimation:, scrollViewDidEndScrollingAnimation:self); TELL(scrollViewDidEndDecelerating:, scrollViewDidEndDecelerating:self); [self _fadeBars]; } return; }
    double ms = MIN((now - _time) * 1000, 50); _time = now; CGPoint p = _offset, l; for (int i = 0; i < (int)ms; i++) { p.x += _velocity.x; p.y += _velocity.y; _velocity.x *= _decelerationRate; _velocity.y *= _decelerationRate; } l = [self _limit:p];
    if (l.x != p.x || l.y != p.y) { if (!_bounces) { self.contentOffset = l; [self _end]; return; } CGPoint far = CGPointMake(l.x + (p.x - l.x) + _velocity.x * 20, l.y + (p.y - l.y) + _velocity.y * 20); if (fabs(far.y - l.y) > 60) far.y = l.y + (far.y > l.y ? 60 : -60); if (fabs(far.x - l.x) > 60) far.x = l.x + (far.x > l.x ? 60 : -60); self.contentOffset = far; [self _glide:l seconds:0.4]; return; }
    self.contentOffset = p; [self _showBars]; if (fabs(_velocity.x) < 0.02 && fabs(_velocity.y) < 0.02) [self _end];
}
- (void)_end { [self _stop]; TELL(scrollViewDidEndDecelerating:, scrollViewDidEndDecelerating:self); [self _fadeBars]; }
- (void)setContentOffset:(CGPoint)p animated:(BOOL)a { if (a && self.window) [self _glide:p seconds:0.3]; else { [self _stop]; self.contentOffset = p; } }
- (void)scrollRectToVisible:(CGRect)r animated:(BOOL)a { CGPoint p = _offset; CGSize b = self.bounds.size; UIEdgeInsets i = self.adjustedContentInset; if (r.origin.y < p.y + i.top) p.y = r.origin.y - i.top; else if (r.origin.y + r.size.height > p.y + b.height - i.bottom) p.y = r.origin.y + r.size.height - b.height + i.bottom; if (r.origin.x < p.x) p.x = r.origin.x; else if (r.origin.x + r.size.width > p.x + b.width) p.x = r.origin.x + r.size.width - b.width; [self setContentOffset:[self _limit:p] animated:a]; }
// A touch stops the content where it is.
- (void)touchesBegan:(id)t withEvent:(id)e { if (_mode) [self _stop]; [super touchesBegan:t withEvent:e]; }
- (void)_showBars { _fade++; for (int i = 0; i < 2; i++) if (_bars[i]) _bars[i].alpha = 1; [self _placeBars]; }
- (void)_fadeBars { int serial = _fade; __weak UIScrollView *me = self; dispatch_after(dispatch_time(0, 400000000), MAINQ, ^{ UIScrollView *s = me; if (!s || s->_fade != serial) return; [UIView animateWithDuration:0.3 animations:^{ s->_bars[0].alpha = s->_bars[1].alpha = 0; }]; }); }
- (void)_placeBars {
    UIEdgeInsets in_ = self.adjustedContentInset; CGRect b = self.bounds;
    for (int i = 0; i < 2; i++) {
        CGFloat size = i ? _size.width : _size.height, view = i ? b.size.width - 4 : b.size.height - in_.top - in_.bottom - 4, offset = i ? _offset.x : _offset.y + in_.top; if (!(i ? _showsHorizontalScrollIndicator : _showsVerticalScrollIndicator) || size <= view + 4 || view < 20) { _bars[i].hidden = YES; continue; }
        if (!_bars[i]) { UIView *v = _bars[i] = [UIView new]; v.backgroundColor = [UIColor colorWithWhite:0 alpha:0.35]; v.layer.cornerRadius = 1.5; v.userInteractionEnabled = NO; v.alpha = 0; [self addSubview:v]; } UIView *v = _bars[i]; v.hidden = NO; if (self.subviews.lastObject != v && !i) [self bringSubviewToFront:v];
        CGFloat len = MAX(30, view * view / size), pos = 2 + MAX(0, MIN(1, offset / (size - view - 4))) * (view - len); v.frame = i ? CGRectMake(b.origin.x + pos, b.origin.y + b.size.height - 5, len, 3) : CGRectMake(b.origin.x + b.size.width - 5, b.origin.y + in_.top + pos, 3, len);
    }
}
@end
