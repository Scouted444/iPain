/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Controls in the style of iOS 7 and later.
#import "internal.h"
static UILabel *label(CGFloat size, BOOL bold) { UILabel *l = [UILabel new]; l.font = bold ? [UIFont boldSystemFontOfSize:size] : [UIFont systemFontOfSize:size]; l.textAlignment = 1; return l; }
// Unlike most views, these have a fixed size.
static void fixed(UIView *v) { [v setContentHuggingPriority:750 forAxis:0]; [v setContentHuggingPriority:750 forAxis:1]; }
static UIView *box(UIColor *c, CGFloat radius) { UIView *v = [UIView new]; v.backgroundColor = c; v.layer.cornerRadius = radius; v.userInteractionEnabled = NO; return v; }

@implementation UIAction { @public void (^_handler)(UIAction *); }
+ (instancetype)actionWithTitle:(NSString *)t image:(UIImage *)i identifier:(NSString *)d handler:(void (^)(UIAction *))h { UIAction *a = [self new]; a.title = t; a.image = i; a->_handler = h; return a; }
+ (instancetype)actionWithHandler:(void (^)(UIAction *))h { return [self actionWithTitle:@"" image:nil identifier:nil handler:h]; }
- (void)_ip_run:(id)sender { _sender = sender; if (_handler) _handler(self); _sender = nil; }
@end
@implementation UIControl (Modern)
- (void)addAction:(UIAction *)a forControlEvents:(NSUInteger)e { NSMutableArray *l = objc_getAssociatedObject(self, @selector(addAction:forControlEvents:)); if (!l) { l = [NSMutableArray array]; objc_setAssociatedObject(self, @selector(addAction:forControlEvents:), l, 1); } [l addObject:a]; [self addTarget:a action:@selector(_ip_run:) forControlEvents:e]; }
- (void)setContentHorizontalAlignment:(NSInteger)a {} - (void)setContentVerticalAlignment:(NSInteger)a {}
@end
@implementation UIButton (Modern)
+ (instancetype)buttonWithType:(NSInteger)t primaryAction:(UIAction *)a { UIButton *b = [self buttonWithType:t]; if (a) { [b setTitle:a.title forState:0]; if (a.image) [b setImage:a.image forState:0]; [b addAction:a forControlEvents:1 << 6]; } return b; }
+ (instancetype)systemButtonWithPrimaryAction:(UIAction *)a { return [self buttonWithType:1 primaryAction:a]; }
+ (instancetype)systemButtonWithImage:(UIImage *)i target:(id)t action:(SEL)s { UIButton *b = [self buttonWithType:1]; [b setImage:i forState:0]; [b addTarget:t action:s forControlEvents:1 << 6]; return b; }
@end

@implementation UISlider { UIView *_low, *_high, *_thumb; }
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _maximumValue = 1; _continuous = YES; _high = box([UIColor systemGray5Color], 2); _low = box(nil, 2); _thumb = box([UIColor whiteColor], 14); _thumb.layer.borderWidth = 0.5; _thumb.layer.borderColor = [UIColor colorWithWhite:0 alpha:0.12].CGColor; [self addSubview:_high]; [self addSubview:_low]; [self addSubview:_thumb]; } return self; }
- (CGSize)intrinsicContentSize { return CGSizeMake(-1, 31); } - (CGSize)sizeThatFits:(CGSize)s { return CGSizeMake(s.width, 31); }
- (void)layoutSubviews { CGSize s = self.bounds.size; CGFloat y = s.height / 2, range = _maximumValue - _minimumValue, x = range > 0 ? (s.width - 28) * (_value - _minimumValue) / range : 0; _low.backgroundColor = _minimumTrackTintColor ?: self.tintColor; if (_maximumTrackTintColor) _high.backgroundColor = _maximumTrackTintColor; if (_thumbTintColor) _thumb.backgroundColor = _thumbTintColor; _high.frame = CGRectMake(2, y - 2, s.width - 4, 4); _low.frame = CGRectMake(2, y - 2, x + 12, 4); _thumb.frame = CGRectMake(x, y - 14, 28, 28); }
- (void)setValue:(float)v { v = MAX(_minimumValue, MIN(_maximumValue, v)); if (v != _value) { _value = v; [self setNeedsLayout]; } } - (void)setValue:(float)v animated:(BOOL)a { self.value = v; }
- (void)setMinimumValue:(float)v { _minimumValue = v; self.value = _value; [self setNeedsLayout]; } - (void)setMaximumValue:(float)v { _maximumValue = v; self.value = _value; [self setNeedsLayout]; }
- (void)_track:(NSSet *)t { CGFloat w = self.bounds.size.width - 28; if (w <= 0) return; self.value = _minimumValue + (_maximumValue - _minimumValue) * ([(UITouch *)t.anyObject locationInView:self].x - 14) / w; }
- (void)touchesBegan:(id)t withEvent:(id)e { [self _track:t]; if (_continuous) [self sendActionsForControlEvents:1 << 12]; } - (void)touchesMoved:(id)t withEvent:(id)e { [self _track:t]; if (_continuous) [self sendActionsForControlEvents:1 << 12]; }
- (void)touchesEnded:(id)t withEvent:(id)e { if (!_continuous) [self sendActionsForControlEvents:1 << 12]; [self sendActionsForControlEvents:1 << 6]; } - (void)touchesCancelled:(id)t withEvent:(id)e {}
@end

@implementation UISwitch { UIView *_track, *_knob; }
- (instancetype)initWithFrame:(CGRect)f { f.size = CGSizeMake(51, 31); if ((self = [super initWithFrame:f])) { _track = box([UIColor systemGray5Color], 15.5); _knob = box([UIColor whiteColor], 13.5); _track.frame = CGRectMake(0, 0, 51, 31); [self addSubview:_track]; [self addSubview:_knob]; [self _update]; fixed(self); } return self; }
- (CGSize)intrinsicContentSize { return CGSizeMake(51, 31); } - (CGSize)sizeThatFits:(CGSize)s { return CGSizeMake(51, 31); }
- (void)_update { _track.backgroundColor = _on ? (_onTintColor ?: [UIColor systemGreenColor]) : [UIColor systemGray5Color]; _knob.frame = CGRectMake(_on ? 22 : 2, 2, 27, 27); if (_thumbTintColor) _knob.backgroundColor = _thumbTintColor; }
- (void)setOn:(BOOL)o { [self setOn:o animated:NO]; } - (void)setOnTintColor:(UIColor *)c { _onTintColor = c; [self _update]; } - (void)setThumbTintColor:(UIColor *)c { _thumbTintColor = c; [self _update]; }
- (void)setOn:(BOOL)o animated:(BOOL)a { _on = o; if (a) [UIView animateWithDuration:0.2 animations:^{ [self _update]; }]; else [self _update]; }
- (void)touchesBegan:(id)t withEvent:(id)e {} - (void)touchesMoved:(id)t withEvent:(id)e {} - (void)touchesCancelled:(id)t withEvent:(id)e {}
- (void)touchesEnded:(id)t withEvent:(id)e { if (!self.enabled) return; [self setOn:!_on animated:YES]; [self sendActionsForControlEvents:1 << 12]; }
@end

@implementation UISegmentedControl { NSMutableArray<UILabel *> *_labels; UIView *_pill; }
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _labels = [NSMutableArray new]; _selectedSegmentIndex = -1; self.backgroundColor = [UIColor colorWithRed:0.93 green:0.93 blue:0.94 alpha:1]; self.layer.cornerRadius = 8; _pill = box([UIColor whiteColor], 7); _pill.layer.borderWidth = 0.5; _pill.layer.borderColor = [UIColor colorWithWhite:0 alpha:0.06].CGColor; [self addSubview:_pill]; } return self; }
- (instancetype)initWithItems:(NSArray *)items { if ((self = [self initWithFrame:CGRectMake(0, 0, 0, 0)])) { for (id i in items) [self insertSegmentWithTitle:[i isKindOfClass:[NSString class]] ? i : @"" atIndex:_labels.count animated:NO]; [self sizeToFit]; } return self; }
- (void)insertSegmentWithTitle:(NSString *)t atIndex:(NSUInteger)i animated:(BOOL)a { UILabel *l = label(13, NO); l.text = t; [_labels insertObject:l atIndex:MIN(i, _labels.count)]; [self addSubview:l]; [self setNeedsLayout]; }
- (void)removeAllSegments { for (UILabel *l in _labels) [l removeFromSuperview]; [_labels removeAllObjects]; _selectedSegmentIndex = -1; [self setNeedsLayout]; }
- (NSUInteger)numberOfSegments { return _labels.count; } - (NSString *)titleForSegmentAtIndex:(NSUInteger)i { return _labels[i].text; } - (void)setTitle:(NSString *)t forSegmentAtIndex:(NSUInteger)i { _labels[i].text = t; }
- (CGSize)intrinsicContentSize { CGFloat w = 0; for (UILabel *l in _labels) w = MAX(w, l.intrinsicContentSize.width + 20); return CGSizeMake(w * _labels.count, 32); } - (CGSize)sizeThatFits:(CGSize)s { return self.intrinsicContentSize; }
- (void)layoutSubviews { CGSize s = self.bounds.size; NSUInteger n = _labels.count; if (!n) return; CGFloat w = s.width / n; for (NSUInteger i = 0; i < n; i++) { _labels[i].frame = CGRectMake(i * w, 0, w, s.height); _labels[i].font = (NSInteger)i == _selectedSegmentIndex ? [UIFont boldSystemFontOfSize:13] : [UIFont systemFontOfSize:13]; } _pill.hidden = _selectedSegmentIndex < 0; _pill.frame = CGRectMake(_selectedSegmentIndex * w + 2, 2, w - 4, s.height - 4); }
- (void)setSelectedSegmentIndex:(NSInteger)i { _selectedSegmentIndex = i; [self setNeedsLayout]; }
- (void)touchesBegan:(id)t withEvent:(id)e {} - (void)touchesMoved:(id)t withEvent:(id)e {} - (void)touchesCancelled:(id)t withEvent:(id)e {}
- (void)touchesEnded:(id)t withEvent:(id)e { CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:self]; if (!_labels.count || ![self pointInside:p withEvent:e]) return; NSInteger i = p.x / (self.bounds.size.width / _labels.count); if (i == _selectedSegmentIndex) return; self.selectedSegmentIndex = i; [self sendActionsForControlEvents:1 << 12]; }
@end

@implementation UIStepper { UILabel *_minus, *_plus; UIView *_line; }
- (instancetype)initWithFrame:(CGRect)f { f.size = CGSizeMake(94, 32); if ((self = [super initWithFrame:f])) { _maximumValue = 100; _stepValue = 1; self.backgroundColor = [UIColor colorWithRed:0.93 green:0.93 blue:0.94 alpha:1]; self.layer.cornerRadius = 8; _minus = label(22, NO); _minus.text = @"\u2212"; _plus = label(22, NO); _plus.text = @"+"; _line = box([UIColor systemGrayColor], 0); _minus.frame = CGRectMake(0, 0, 47, 30); _plus.frame = CGRectMake(47, 0, 47, 30); _line.frame = CGRectMake(46.5, 8, 1, 16); [self addSubview:_minus]; [self addSubview:_plus]; [self addSubview:_line]; fixed(self); } return self; }
- (CGSize)intrinsicContentSize { return CGSizeMake(94, 32); } - (CGSize)sizeThatFits:(CGSize)s { return CGSizeMake(94, 32); }
- (void)setValue:(double)v { _value = MAX(_minimumValue, MIN(_maximumValue, v)); _minus.alpha = _value > _minimumValue ? 1 : 0.3; _plus.alpha = _value < _maximumValue ? 1 : 0.3; }
- (void)touchesBegan:(id)t withEvent:(id)e {} - (void)touchesMoved:(id)t withEvent:(id)e {} - (void)touchesCancelled:(id)t withEvent:(id)e {}
- (void)touchesEnded:(id)t withEvent:(id)e { CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:self]; double old = _value; self.value = _value + (p.x < 47 ? -_stepValue : _stepValue); if (_value != old) [self sendActionsForControlEvents:1 << 12]; }
@end

@implementation UIProgressView { UIView *_bar; }
- (instancetype)initWithFrame:(CGRect)f { if (!f.size.height) f.size.height = 4; if ((self = [super initWithFrame:f])) { self.backgroundColor = [UIColor systemGray5Color]; self.layer.cornerRadius = 2; _bar = box(nil, 2); [self addSubview:_bar]; } return self; }
- (instancetype)initWithProgressViewStyle:(NSInteger)s { return [self initWithFrame:CGRectMake(0, 0, 150, 4)]; }
- (CGSize)intrinsicContentSize { return CGSizeMake(-1, 4); } - (CGSize)sizeThatFits:(CGSize)s { return CGSizeMake(s.width, 4); }
- (void)layoutSubviews { _bar.backgroundColor = _progressTintColor ?: self.tintColor; if (_trackTintColor) self.backgroundColor = _trackTintColor; _bar.frame = CGRectMake(0, 0, self.bounds.size.width * _progress, self.bounds.size.height); }
- (void)setProgress:(float)p { _progress = MAX(0, MIN(1, p)); [self setNeedsLayout]; } - (void)setProgress:(float)p animated:(BOOL)a { if (a) [UIView animateWithDuration:0.25 animations:^{ self.progress = p; [self layoutIfNeeded]; }]; else self.progress = p; }
@end

@interface _IPPlaceholder : UILabel
@end
@implementation _IPPlaceholder
@end
@implementation UITextField (Modern)
- (_IPPlaceholder *)_ip_placeholder { return objc_getAssociatedObject(self, @selector(_ip_placeholder)); }
- (NSString *)placeholder { return [self _ip_placeholder].text; }
- (void)setPlaceholder:(NSString *)s { _IPPlaceholder *l = [self _ip_placeholder]; if (!l) { l = [_IPPlaceholder new]; l.textColor = [UIColor colorWithRed:0.77 green:0.77 blue:0.78 alpha:1]; l.userInteractionEnabled = NO; objc_setAssociatedObject(self, @selector(_ip_placeholder), l, 1); [self addSubview:l]; } l.text = s; [self setNeedsLayout]; }
- (void)_ip_layoutPlaceholder { _IPPlaceholder *l = [self _ip_placeholder]; if (!l) return; CGRect b = self.bounds; CGFloat pad = self.borderStyle ? 7 : 0; l.frame = CGRectMake(pad, 0, MAX(0, b.size.width - 2 * pad), b.size.height); l.font = self.font; l.hidden = self.text.length > 0; }
- (NSInteger)borderStyle { return [objc_getAssociatedObject(self, @selector(borderStyle)) integerValue]; }
- (void)setBorderStyle:(NSInteger)s { objc_setAssociatedObject(self, @selector(borderStyle), @(s), 1); self.layer.borderWidth = s ? 0.5 : 0; self.layer.borderColor = [UIColor colorWithWhite:0.8 alpha:1].CGColor; self.layer.cornerRadius = s == 3 ? 6 : 0; if (s == 3 && !self.backgroundColor) self.backgroundColor = [UIColor whiteColor]; [self setNeedsLayout]; }
- (CGSize)intrinsicContentSize { CGFloat h = (self.font ?: [UIFont systemFontOfSize:17]).lineHeight; return CGSizeMake(-1, ceil(h) + (self.borderStyle ? 14 : 2)); }
@end
