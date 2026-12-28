/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// View controllers that contain others, alerts and scenes.
#import "internal.h"
static UIView *line(void) { UIView *v = [UIView new]; v.backgroundColor = [UIColor colorWithWhite:0.78 alpha:1]; return v; }
static CGFloat top_inset(UIViewController *c) { if (c.parentViewController) return c.view.safeAreaInsets.top; return [UIApplication sharedApplication].isStatusBarHidden ? 0 : 20; }

// === Bar items ===
@implementation UIBarButtonItem { NSInteger _system; }
- (instancetype)init { if ((self = [super init])) { _enabled = YES; _system = -1; } return self; }
- (instancetype)initWithTitle:(NSString *)t style:(NSInteger)s target:(id)a action:(SEL)b { if ((self = [self init])) { _title = [t copy]; _style = s; _target = a; _action = b; } return self; }
- (instancetype)initWithImage:(UIImage *)i style:(NSInteger)s target:(id)a action:(SEL)b { if ((self = [self init])) { _image = i; _style = s; _target = a; _action = b; } return self; }
- (instancetype)initWithBarButtonSystemItem:(NSInteger)i target:(id)a action:(SEL)b { NSString *names[] = {@"Done", @"Cancel", @"Edit", @"Save", @"+", @"", @"", @"Compose", @"Reply", @"Action", @"Organize", @"Bookmarks", @"Search", @"Refresh", @"Stop", @"Camera", @"Trash", @"Play", @"Pause", @"Rewind", @"Next", @"Undo", @"Redo"}; if ((self = [self initWithTitle:i >= 0 && i < 23 ? names[i] : @"" style:i == 0 || i == 3 ? 2 : 0 target:a action:b])) _system = i; return self; }
- (instancetype)initWithCustomView:(UIView *)v { if ((self = [self init])) _customView = v; return self; }
- (instancetype)initWithPrimaryAction:(UIAction *)a { if ((self = [self initWithTitle:a.title style:0 target:a action:@selector(_ip_run:)])) objc_setAssociatedObject(self, _cmd, a, 1); return self; }
- (void)_press { if (_target && _action) [_target performSelector:_action withObject:self]; }
- (UIView *)_view {
    if (_customView) return _customView; UIButton *b = [UIButton buttonWithType:1]; if (_image) [b setImage:_image forState:0]; else [b setTitle:_title forState:0];
    b.titleLabel.font = _system == 4 ? [UIFont systemFontOfSize:28] : _style == 2 ? [UIFont boldSystemFontOfSize:17] : [UIFont systemFontOfSize:17]; if (_tintColor) [b setTitleColor:_tintColor forState:0]; b.enabled = _enabled; if (!_enabled) b.alpha = 0.35; [b addTarget:self action:@selector(_press) forControlEvents:1 << 6]; CGSize s = [b sizeThatFits:CGSizeMake(0, 0)]; b.frame = CGRectMake(0, 0, MAX(s.width, 30), 44); return b;
}
- (void)setEnabled:(BOOL)e { _enabled = e; [[NSNotificationCenter defaultCenter] postNotificationName:@"_IPBarItemChanged" object:self]; } - (void)setTitle:(NSString *)t { _title = [t copy]; [[NSNotificationCenter defaultCenter] postNotificationName:@"_IPBarItemChanged" object:self]; }
@end
@implementation UINavigationItem
- (instancetype)initWithTitle:(NSString *)t { if ((self = [super init])) _title = [t copy]; return self; }
static void changed(void) { [[NSNotificationCenter defaultCenter] postNotificationName:@"_IPBarItemChanged" object:nil]; }
- (void)setTitle:(NSString *)t { _title = [t copy]; changed(); } - (void)setTitleView:(UIView *)v { _titleView = v; changed(); } - (void)setHidesBackButton:(BOOL)h { _hidesBackButton = h; changed(); } - (void)setHidesBackButton:(BOOL)h animated:(BOOL)a { self.hidesBackButton = h; }
- (UIBarButtonItem *)rightBarButtonItem { return _rightBarButtonItems.firstObject; } - (UIBarButtonItem *)leftBarButtonItem { return _leftBarButtonItems.firstObject; }
- (void)setRightBarButtonItem:(UIBarButtonItem *)i { self.rightBarButtonItems = i ? @[i] : nil; } - (void)setLeftBarButtonItem:(UIBarButtonItem *)i { self.leftBarButtonItems = i ? @[i] : nil; } - (void)setRightBarButtonItem:(UIBarButtonItem *)i animated:(BOOL)a { self.rightBarButtonItem = i; } - (void)setLeftBarButtonItem:(UIBarButtonItem *)i animated:(BOOL)a { self.leftBarButtonItem = i; }
- (void)setRightBarButtonItems:(NSArray *)a { _rightBarButtonItems = [a copy]; changed(); } - (void)setLeftBarButtonItems:(NSArray *)a { _leftBarButtonItems = [a copy]; changed(); }
@end

// === Navigation ===
@implementation UINavigationBar { UILabel *_title, *_large; UIView *_line; NSMutableArray *_shown; @public __weak UINavigationController *_owner; UIView *_back; }
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _translucent = YES; _shown = [NSMutableArray new]; self.backgroundColor = [UIColor colorWithRed:0.976 green:0.976 blue:0.976 alpha:1]; _title = [UILabel new]; _title.font = [UIFont boldSystemFontOfSize:17]; _title.textAlignment = 1; _large = [UILabel new]; _large.font = [UIFont boldSystemFontOfSize:34]; _line = line(); [self addSubview:_title]; [self addSubview:_large]; [self addSubview:_line]; [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(setNeedsLayout) name:@"_IPBarItemChanged" object:nil]; } return self; }
- (void)dealloc { [[NSNotificationCenter defaultCenter] removeObserver:self]; }
- (void)setBarTintColor:(UIColor *)c { _barTintColor = c; self.backgroundColor = c ?: [UIColor colorWithRed:0.976 green:0.976 blue:0.976 alpha:1]; } - (void)setPrefersLargeTitles:(BOOL)p { _prefersLargeTitles = p; [_owner.view setNeedsLayout]; [self setNeedsLayout]; } - (void)setTitleTextAttributes:(NSDictionary *)d { _titleTextAttributes = [d copy]; [self setNeedsLayout]; } - (void)setTitleVerticalPositionAdjustment:(CGFloat)a forBarMetrics:(NSInteger)m {} - (void)setBackgroundImage:(id)i forBarMetrics:(NSInteger)m {} - (void)setShadowImage:(id)i { _line.hidden = i != nil; } - (void)setStandardAppearance:(id)a {} - (void)setScrollEdgeAppearance:(id)a {} - (void)setCompactAppearance:(id)a {}
- (BOOL)_usesLarge { NSInteger m = _owner.topViewController.navigationItem.largeTitleDisplayMode; return _prefersLargeTitles && m != 2 && (m == 1 || _owner.viewControllers.count < 2); }
- (void)layoutSubviews {
    for (UIView *v in _shown) [v removeFromSuperview]; [_shown removeAllObjects]; UIViewController *top = _owner.topViewController; UINavigationItem *item = top.navigationItem; BOOL large = [self _usesLarge]; CGFloat w = self.bounds.size.width, h = self.bounds.size.height, y = h - 44 - (large ? 52 : 0), left = 8, right = w - 8;
    _line.frame = CGRectMake(0, h - 0.5, w, 0.5); NSArray *vcs = _owner.viewControllers;
    if (vcs.count > 1 && !item.hidesBackButton && !item.leftBarButtonItems.count) { UIViewController *p = vcs[vcs.count - 2]; NSString *t = p.navigationItem.backBarButtonItem.title ?: p.navigationItem.title ?: p.title; if (!t.length || t.length > 14) t = @"Back"; UIBarButtonItem *b = [[UIBarButtonItem alloc] initWithTitle:[@"\u2039 " stringByAppendingString:t] style:0 target:_owner action:@selector(_back)]; _back = (UIView *)b; UIView *v = [b performSelector:@selector(_view)]; [self addSubview:v]; [_shown addObject:v]; v.frame = CGRectMake(left, y, v.bounds.size.width, 44); left += v.bounds.size.width + 8; }
    for (UIBarButtonItem *i in item.leftBarButtonItems) { UIView *v = [i performSelector:@selector(_view)]; [self addSubview:v]; [_shown addObject:v]; CGSize s = v.bounds.size; v.frame = CGRectMake(left, y + (44 - s.height) / 2, s.width, s.height); left += s.width + 8; }
    for (UIBarButtonItem *i in item.rightBarButtonItems) { UIView *v = [i performSelector:@selector(_view)]; [self addSubview:v]; [_shown addObject:v]; CGSize s = v.bounds.size; right -= s.width; v.frame = CGRectMake(right, y + (44 - s.height) / 2, s.width, s.height); right -= 8; }
    NSString *t = item.title ?: top.title; UIColor *c = _titleTextAttributes[@"NSColor"]; _title.textColor = _large.textColor = c ?: [UIColor blackColor]; _title.text = large ? @"" : t; _large.text = large ? t : @""; _large.frame = CGRectMake(16, h - 50, w - 32, 42); CGFloat side = MAX(left, w - right); _title.frame = CGRectMake(side, y, MAX(0, w - 2 * side), 44); _title.hidden = item.titleView != nil;
    if (item.titleView) { UIView *v = item.titleView; CGSize s = v.bounds.size; if (!s.width) s = [v sizeThatFits:CGSizeMake(w - 2 * side, 44)]; v.frame = CGRectMake((w - s.width) / 2, y + (44 - s.height) / 2, s.width, s.height); [self addSubview:v]; [_shown addObject:v]; }
}
@end
@interface _IPContainerView : UIView { @public __weak UIViewController *_controller; }
@end
@implementation _IPContainerView
- (void)layoutSubviews { [_controller performSelector:@selector(_ip_layout)]; }
@end
static UIView *container_view(UIViewController *c) { _IPContainerView *v = [[_IPContainerView alloc] initWithFrame:[UIScreen mainScreen].bounds]; v->_controller = c; v.autoresizingMask = 18; v.backgroundColor = [UIColor whiteColor]; return v; }

@implementation UINavigationController { NSMutableArray<UIViewController *> *_stack; UIViewController *_shown; BOOL _appeared; }
- (void)_ip_managesAppearance {}
- (instancetype)initWithNibName:(NSString *)n bundle:(NSBundle *)b { if ((self = [super initWithNibName:nil bundle:nil])) { _stack = [NSMutableArray new]; _navigationBar = [[UINavigationBar alloc] initWithFrame:CGRectMake(0, 0, 320, 64)]; _navigationBar->_owner = self; } return self; }
- (instancetype)init { return [self initWithNibName:nil bundle:nil]; }
- (instancetype)initWithRootViewController:(UIViewController *)v { if ((self = [self initWithNibName:nil bundle:nil])) [self pushViewController:v animated:NO]; return self; }
- (instancetype)initWithNavigationBarClass:(Class)n toolbarClass:(Class)t { return [self initWithNibName:nil bundle:nil]; }
- (void)loadView { self.view = container_view(self); [self.view addSubview:_navigationBar]; }
- (void)viewDidLoad { [super viewDidLoad]; [self _show:NO forward:YES]; }
- (NSArray *)viewControllers { return [_stack copy]; } - (UIViewController *)topViewController { return _stack.lastObject; } - (UIViewController *)visibleViewController { return self.presentedViewController ?: _stack.lastObject; }
- (void)viewWillAppear:(BOOL)a { [super viewWillAppear:a]; [_shown viewWillAppear:a]; } - (void)viewDidAppear:(BOOL)a { [super viewDidAppear:a]; _appeared = YES; [_shown viewDidAppear:a]; } - (void)viewWillDisappear:(BOOL)a { [super viewWillDisappear:a]; [_shown viewWillDisappear:a]; } - (void)viewDidDisappear:(BOOL)a { [super viewDidDisappear:a]; _appeared = NO; [_shown viewDidDisappear:a]; }
- (void)_show:(BOOL)animated forward:(BOOL)forward {
    if (![self isViewLoaded]) return; UIViewController *old = _shown, *top = _stack.lastObject; if (old == top) { [_navigationBar setNeedsLayout]; return; } animated = animated && _appeared;
    id d = _delegate; if (top && [d respondsToSelector:@selector(navigationController:willShowViewController:animated:)]) [d navigationController:self willShowViewController:top animated:animated];
    UIView *in_ = top.view, *out = old.isViewLoaded ? old.view : nil; if (_appeared) { [old viewWillDisappear:animated]; [top viewWillAppear:animated]; } _shown = top; if (in_) { if (forward || !out) [self.view insertSubview:in_ belowSubview:_navigationBar]; else [self.view insertSubview:in_ belowSubview:out]; } [self _ip_layout]; [_navigationBar setNeedsLayout];
    BOOL appeared = _appeared; UINavigationController *me = self; void (^finish)(void) = ^{ if (me->_shown != old) [out removeFromSuperview]; if (appeared) { [old viewDidDisappear:animated]; [top viewDidAppear:animated]; } if (top && [d respondsToSelector:@selector(navigationController:didShowViewController:animated:)]) [d navigationController:me didShowViewController:top animated:animated]; };
    if (!animated || !out || !in_) { finish(); return; }
    CGRect f = in_.frame, a = f, b = out.frame; CGFloat w = f.size.width; a.origin.x += forward ? w : -w / 3; b.origin.x += forward ? -w / 3 : w; in_.frame = a; [UIView animateWithDuration:0.3 delay:0 options:2 << 16 animations:^{ in_.frame = f; out.frame = b; } completion:^(BOOL x) { finish(); }];
}
- (void)navigationController:(id)n willShowViewController:(id)v animated:(BOOL)a {} - (void)navigationController:(id)n didShowViewController:(id)v animated:(BOOL)a {}
- (void)_ip_layout { UIView *v = self.view; CGSize s = v.bounds.size; CGFloat t = top_inset(self), bar = _navigationBarHidden ? 0 : t + 44 + ([_navigationBar _usesLarge] ? 52 : 0); UIEdgeInsets i = self.parentViewController ? v.safeAreaInsets : UIEdgeInsetsMake(t, 0, 0, 0); _navigationBar.hidden = _navigationBarHidden; _navigationBar.frame = CGRectMake(0, 0, s.width, bar); UIView *c = _shown.view; if (!c) return; CGRect f = CGRectMake(0, 0, s.width, s.height); if (!IPRectEqual(c.frame, f)) c.frame = f; if (!_navigationBarHidden) i.top = bar; IPSetInsets(c, i); }
- (void)pushViewController:(UIViewController *)v animated:(BOOL)a { if (!v || [_stack containsObject:v]) return; [_stack addObject:v]; [self addChildViewController:v]; [v didMoveToParentViewController:self]; [self _show:a forward:YES]; }
- (UIViewController *)popViewControllerAnimated:(BOOL)a { if (_stack.count < 2) return nil; UIViewController *v = _stack.lastObject; [self popToViewController:_stack[_stack.count - 2] animated:a]; return v; }
- (NSArray *)popToRootViewControllerAnimated:(BOOL)a { return _stack.count ? [self popToViewController:_stack[0] animated:a] : nil; }
- (NSArray *)popToViewController:(UIViewController *)v animated:(BOOL)a { NSUInteger i = [_stack indexOfObjectIdenticalTo:v]; if (i == NSNotFound || i + 1 == _stack.count) return @[]; NSArray *gone = [_stack subarrayWithRange:NSMakeRange(i + 1, _stack.count - i - 1)]; while (_stack.count > i + 1) [_stack removeLastObject]; [self _show:a forward:NO]; for (UIViewController *g in gone) [g removeFromParentViewController]; return gone; }
- (void)_back { [self popViewControllerAnimated:YES]; }
- (void)setViewControllers:(NSArray *)v animated:(BOOL)a { for (UIViewController *c in _stack) if (![v containsObject:c]) [c removeFromParentViewController]; for (UIViewController *c in v) if (![_stack containsObject:c]) [self addChildViewController:c]; _stack = [v mutableCopy]; [self _show:a forward:YES]; } - (void)setViewControllers:(NSArray *)v { [self setViewControllers:v animated:NO]; }
- (void)setNavigationBarHidden:(BOOL)h { _navigationBarHidden = h; if (self.isViewLoaded) [self _ip_layout]; } - (void)setNavigationBarHidden:(BOOL)h animated:(BOOL)a { self.navigationBarHidden = h; }
- (UIView *)toolbar { return nil; } - (void)setToolbarHidden:(BOOL)h {} - (void)setToolbarHidden:(BOOL)h animated:(BOOL)a {} - (id)interactivePopGestureRecognizer { return nil; }
@end

// === Tabs ===
@implementation UITabBarItem
- (instancetype)initWithTitle:(NSString *)t image:(UIImage *)i tag:(NSInteger)n { if ((self = [super init])) { _title = [t copy]; _image = i; _tag = n; } return self; }
- (instancetype)initWithTitle:(NSString *)t image:(UIImage *)i selectedImage:(UIImage *)s { if ((self = [self initWithTitle:t image:i tag:0])) _selectedImage = s; return self; }
- (instancetype)initWithTabBarSystemItem:(NSInteger)i tag:(NSInteger)n { NSString *t[] = {@"More", @"Favorites", @"Featured", @"Top Rated", @"Recents", @"Contacts", @"History", @"Bookmarks", @"Search", @"Downloads", @"Most Recent", @"Most Viewed"}; return [self initWithTitle:i >= 0 && i < 12 ? t[i] : @"" image:nil tag:n]; }
@end
@implementation UITabBar { @public __weak UITabBarController *_owner; NSMutableArray *_parts; UIView *_line; }
- (instancetype)initWithFrame:(CGRect)f { if ((self = [super initWithFrame:f])) { _translucent = YES; _parts = [NSMutableArray new]; self.backgroundColor = [UIColor colorWithRed:0.976 green:0.976 blue:0.976 alpha:1]; _line = line(); [self addSubview:_line]; } return self; }
- (void)setBarTintColor:(UIColor *)c { _barTintColor = c; if (c) self.backgroundColor = c; } - (void)setStandardAppearance:(id)a {} - (void)setScrollEdgeAppearance:(id)a {}
- (void)layoutSubviews {
    for (UIView *v in _parts) [v removeFromSuperview]; [_parts removeAllObjects]; NSArray *vcs = _owner.viewControllers; CGSize s = self.bounds.size; _line.frame = CGRectMake(0, 0, s.width, 0.5); CGFloat w = vcs.count ? s.width / vcs.count : 0;
    for (NSUInteger i = 0; i < vcs.count; i++) { UITabBarItem *item = [(UIViewController *)vcs[i] tabBarItem]; UIColor *c = i == _owner.selectedIndex ? self.tintColor : _unselectedItemTintColor ?: [UIColor systemGrayColor]; UIImage *image = i == _owner.selectedIndex ? item.selectedImage ?: item.image : item.image;
        UILabel *l = [UILabel new]; l.text = item.title ?: [(UIViewController *)vcs[i] title]; l.font = [UIFont systemFontOfSize:image ? 10 : 15]; l.textColor = c; l.textAlignment = 1; l.frame = CGRectMake(i * w, image ? 34 : 0, w, image ? 14 : 49); [self addSubview:l]; [_parts addObject:l];
        if (image) { UIImageView *v = [[UIImageView alloc] initWithImage:image]; CGSize z = image.size; CGFloat k = MIN(1, 28 / MAX(z.width, z.height)); v.frame = CGRectMake(i * w + (w - z.width * k) / 2, 5 + (28 - z.height * k) / 2, z.width * k, z.height * k); [self addSubview:v]; [_parts addObject:v]; } }
}
- (void)touchesBegan:(id)t withEvent:(id)e {} - (void)touchesMoved:(id)t withEvent:(id)e {}
- (void)touchesEnded:(id)t withEvent:(id)e { NSUInteger n = _owner.viewControllers.count; CGPoint p = [(UITouch *)[(NSSet *)t anyObject] locationInView:self]; if (!n || ![self pointInside:p withEvent:e]) return; NSUInteger i = MIN(n - 1, (NSUInteger)(p.x / (self.bounds.size.width / n))); UIViewController *v = _owner.viewControllers[i]; if (i == _owner.selectedIndex) { if ([v isKindOfClass:[UINavigationController class]]) [(UINavigationController *)v popToRootViewControllerAnimated:YES]; return; } _owner.selectedIndex = i; id d = _owner.delegate; if ([d respondsToSelector:@selector(tabBarController:didSelectViewController:)]) [d performSelector:@selector(tabBarController:didSelectViewController:) withObject:_owner withObject:v]; }
- (void)tabBarController:(id)c didSelectViewController:(id)v {}
@end
@implementation UITabBarController { UIViewController *_shown; BOOL _appeared; }
- (void)_ip_managesAppearance {}
- (instancetype)initWithNibName:(NSString *)n bundle:(NSBundle *)b { if ((self = [super initWithNibName:nil bundle:nil])) { _tabBar = [[UITabBar alloc] initWithFrame:CGRectMake(0, 0, 320, 49)]; _tabBar->_owner = self; } return self; } - (instancetype)init { return [self initWithNibName:nil bundle:nil]; }
- (void)loadView { self.view = container_view(self); [self.view addSubview:_tabBar]; } - (void)viewDidLoad { [super viewDidLoad]; [self _show]; }
- (void)setViewControllers:(NSArray *)v { for (UIViewController *c in _viewControllers) [c removeFromParentViewController]; _viewControllers = [v copy]; for (UIViewController *c in v) { [self addChildViewController:c]; [c didMoveToParentViewController:self]; } if (_selectedIndex >= v.count) _selectedIndex = 0; [self _show]; [_tabBar setNeedsLayout]; } - (void)setViewControllers:(NSArray *)v animated:(BOOL)a { self.viewControllers = v; }
- (void)setSelectedIndex:(NSUInteger)i { if (i >= _viewControllers.count) return; _selectedIndex = i; [self _show]; [_tabBar setNeedsLayout]; }
- (UIViewController *)selectedViewController { return _selectedIndex < _viewControllers.count ? _viewControllers[_selectedIndex] : nil; } - (void)setSelectedViewController:(UIViewController *)v { self.selectedIndex = [_viewControllers indexOfObjectIdenticalTo:v]; }
- (void)viewWillAppear:(BOOL)a { [super viewWillAppear:a]; [_shown viewWillAppear:a]; } - (void)viewDidAppear:(BOOL)a { [super viewDidAppear:a]; _appeared = YES; [_shown viewDidAppear:a]; } - (void)viewWillDisappear:(BOOL)a { [super viewWillDisappear:a]; [_shown viewWillDisappear:a]; } - (void)viewDidDisappear:(BOOL)a { [super viewDidDisappear:a]; _appeared = NO; [_shown viewDidDisappear:a]; }
- (void)_show { if (!self.isViewLoaded) return; UIViewController *old = _shown, *v = self.selectedViewController; if (old == v) return; UIView *view = v.view; if (_appeared) { [old viewWillDisappear:NO]; [v viewWillAppear:NO]; } if (old.isViewLoaded) [old.view removeFromSuperview]; _shown = v; if (view) [self.view insertSubview:view belowSubview:_tabBar]; [self _ip_layout]; if (_appeared) { [old viewDidDisappear:NO]; [v viewDidAppear:NO]; } }
- (void)_ip_layout { CGSize s = self.view.bounds.size; CGFloat h = _tabBar.hidden ? 0 : 49; _tabBar.frame = CGRectMake(0, s.height - 49, s.width, 49); UIView *v = _shown.view; if (!v) return; CGRect f = CGRectMake(0, 0, s.width, s.height); if (!IPRectEqual(v.frame, f)) v.frame = f; IPSetInsets(v, UIEdgeInsetsMake(top_inset(self), 0, h, 0)); }
@end

@implementation UIViewController (Modern)
static id ancestor(UIViewController *c, Class k) { for (c = c.parentViewController; c; c = c.parentViewController) if ([c isKindOfClass:k]) return c; return nil; }
- (UINavigationController *)navigationController { return ancestor(self, [UINavigationController class]); } - (UITabBarController *)tabBarController { return ancestor(self, [UITabBarController class]); } - (id)splitViewController { return nil; }
- (UINavigationItem *)navigationItem { UINavigationItem *i = objc_getAssociatedObject(self, _cmd); if (!i) { i = [UINavigationItem new]; objc_setAssociatedObject(self, _cmd, i, 1); } return i; }
- (UITabBarItem *)tabBarItem { UITabBarItem *i = objc_getAssociatedObject(self, @selector(tabBarItem)); if (!i) { i = [UITabBarItem new]; objc_setAssociatedObject(self, @selector(tabBarItem), i, 1); } return i; } - (void)setTabBarItem:(UITabBarItem *)i { objc_setAssociatedObject(self, @selector(tabBarItem), i, 1); [self.tabBarController.tabBar setNeedsLayout]; }
ASSOC(NSArray *, toolbarItems, setToolbarItems)
- (UIEdgeInsets)additionalSafeAreaInsets { return UIEdgeInsetsMake(0, 0, 0, 0); } - (void)setAdditionalSafeAreaInsets:(UIEdgeInsets)i {}
- (BOOL)isEditing { return [objc_getAssociatedObject(self, @selector(isEditing)) boolValue]; } - (void)setEditing:(BOOL)e { [self setEditing:e animated:NO]; } - (void)setEditing:(BOOL)e animated:(BOOL)a { objc_setAssociatedObject(self, @selector(isEditing), @(e), 1); UIBarButtonItem *b = objc_getAssociatedObject(self, @selector(editButtonItem)); b.title = e ? @"Done" : @"Edit"; b.style = e ? 2 : 0; }
- (void)_ip_toggleEdit { [self setEditing:!self.editing animated:YES]; } - (UIBarButtonItem *)editButtonItem { UIBarButtonItem *b = objc_getAssociatedObject(self, _cmd); if (!b) { b = [[UIBarButtonItem alloc] initWithTitle:@"Edit" style:0 target:self action:@selector(_ip_toggleEdit)]; objc_setAssociatedObject(self, _cmd, b, 1); } return b; }
- (void)showViewController:(UIViewController *)v sender:(id)s { UINavigationController *n = self.navigationController; if (n) [n pushViewController:v animated:YES]; else [self presentViewController:v animated:YES completion:nil]; } - (void)showDetailViewController:(UIViewController *)v sender:(id)s { [self showViewController:v sender:s]; }
- (void)loadViewIfNeeded { (void)self.view; } - (id)traitCollection { return nil; } - (void)setModalInPresentation:(BOOL)b {} - (void)setOverrideUserInterfaceStyle:(NSInteger)s {} - (void)setExtendedLayoutIncludesOpaqueBars:(BOOL)b {} - (id)presentationController { return nil; } - (id)popoverPresentationController { return nil; } - (id)sheetPresentationController { return nil; } - (void)setTransitioningDelegate:(id)d {}
- (void)setNeedsUpdateOfHomeIndicatorAutoHidden {} - (void)viewSafeAreaInsetsDidChange {} - (void)traitCollectionDidChange:(id)t {} - (void)viewWillTransitionToSize:(CGSize)s withTransitionCoordinator:(id)c {} - (UIViewController *)childViewControllerForStatusBarStyle { return nil; }
- (id)topLayoutGuide { return self.view.safeAreaLayoutGuide; } - (id)bottomLayoutGuide { return self.view.safeAreaLayoutGuide; }
@end

// === Alerts ===
@implementation UIAlertAction { @public void (^_handler)(UIAlertAction *); }
+ (instancetype)actionWithTitle:(NSString *)t style:(NSInteger)s handler:(void (^)(UIAlertAction *))h { UIAlertAction *a = [self new]; a->_title = [t copy]; a->_style = s; a->_handler = h; a.enabled = YES; return a; }
@end
@implementation UIAlertController { NSMutableArray<UIAlertAction *> *_list; NSMutableArray *_fields, *_buttons; UIView *_card, *_cancel; }
+ (instancetype)alertControllerWithTitle:(NSString *)t message:(NSString *)m preferredStyle:(NSInteger)s { UIAlertController *a = [[self alloc] initWithNibName:nil bundle:nil]; a.title = t; a.message = m; a->_preferredStyle = s; a->_list = [NSMutableArray new]; a->_fields = [NSMutableArray new]; return a; }
- (void)addAction:(UIAlertAction *)a { [_list addObject:a]; } - (NSArray *)actions { return [_list copy]; } - (NSArray *)textFields { return [_fields copy]; } - (void)addTextFieldWithConfigurationHandler:(void (^)(UITextField *))h { UITextField *f = [[UITextField alloc] initWithFrame:CGRectMake(0, 0, 238, 30)]; f.borderStyle = 3; f.font = [UIFont systemFontOfSize:15]; [_fields addObject:f]; if (h) h(f); }
- (UIView *)_button:(UIAlertAction *)a { UIButton *b = [UIButton buttonWithType:1]; [b setTitle:a.title forState:0]; b.titleLabel.font = a.style == 1 || a == _preferredAction ? [UIFont boldSystemFontOfSize:17] : [UIFont systemFontOfSize:17]; [b setTitleColor:a.style == 2 ? [UIColor systemRedColor] : [UIColor systemBlueColor] forState:0]; b.tag = [_list indexOfObjectIdenticalTo:a]; b.enabled = a.enabled; [b addTarget:self action:@selector(_pressed:) forControlEvents:1 << 6]; [_buttons addObject:b]; return b; }
- (void)_pressed:(UIButton *)b { UIAlertAction *a = _list[b.tag]; UIAlertController *me = self; [self dismissViewControllerAnimated:NO completion:^{ if (a->_handler) a->_handler(a); (void)me; }]; }
- (void)loadView {
    UIView *v = [[UIView alloc] initWithFrame:[UIScreen mainScreen].bounds]; self.view = v; v.backgroundColor = [UIColor colorWithWhite:0 alpha:0.35]; _buttons = [NSMutableArray new]; BOOL sheet = _preferredStyle == 0; CGSize s = v.bounds.size; CGFloat w = sheet ? MIN(s.width, 420) - 16 : 270, y = 18, pad = 16;
    _card = [UIView new]; _card.backgroundColor = [UIColor colorWithWhite:0.97 alpha:1]; _card.layer.cornerRadius = 14; _card.clipsToBounds = YES; [v addSubview:_card];
    NSString *texts[] = {self.title, _message}; for (int i = 0; i < 2; i++) { if (!texts[i].length) continue; UILabel *l = [UILabel new]; l.numberOfLines = 0; l.textAlignment = 1; l.text = texts[i]; l.font = i ? [UIFont systemFontOfSize:13] : [UIFont boldSystemFontOfSize:sheet ? 13 : 17]; if (sheet) l.textColor = [UIColor systemGrayColor]; CGSize z = [l sizeThatFits:CGSizeMake(w - 2 * pad, 0)]; l.frame = CGRectMake(pad, y, w - 2 * pad, ceil(z.height)); y += ceil(z.height) + 4; [_card addSubview:l]; }
    if (y == 18) y = 0; else y += 14; for (UITextField *f in _fields) { f.frame = CGRectMake(pad, y, w - 2 * pad, 32); [_card addSubview:f]; y += 40; }
    NSMutableArray *normal = [NSMutableArray array]; UIAlertAction *cancel = nil; for (UIAlertAction *a in _list) if (a.style == 1 && !cancel) cancel = a; else [normal addObject:a]; if (cancel && !sheet) { if (_list.count == 2) [normal insertObject:cancel atIndex:0]; else [normal addObject:cancel]; }
    CGFloat h = sheet ? 56 : 44; if (!sheet && normal.count == 2) { for (int i = 0; i < 2; i++) { UIView *b = [self _button:normal[i]]; b.frame = CGRectMake(i * w / 2, y, w / 2, h); [_card addSubview:b]; } UIView *a = line(), *b = line(); a.frame = CGRectMake(0, y, w, 0.5); b.frame = CGRectMake(w / 2, y, 0.5, h); [_card addSubview:a]; [_card addSubview:b]; y += h; } else for (UIAlertAction *a in normal) { UIView *b = [self _button:a]; b.frame = CGRectMake(0, y, w, h); [_card addSubview:b]; if (y > 0) { UIView *l = line(); l.frame = CGRectMake(0, y, w, 0.5); [_card addSubview:l]; } y += h; }
    if (sheet) { CGFloat bottom = s.height - 8; if (cancel) { _cancel = [self _button:cancel]; _cancel.backgroundColor = [UIColor whiteColor]; _cancel.layer.cornerRadius = 14; _cancel.frame = CGRectMake((s.width - w) / 2, bottom - h, w, h); [v addSubview:_cancel]; bottom -= h + 8; } _card.frame = CGRectMake((s.width - w) / 2, bottom - y, w, y); } else _card.frame = CGRectMake((s.width - w) / 2, (s.height - y) / 2, w, y);
}
@end

// === Scenes ===
@interface UISceneSession () { @public UISceneConfiguration *_conf; }
@end
@interface UIScene () { @public UISceneSession *_sess; }
@end
NSString *const UIWindowSceneSessionRoleApplication = @"UIWindowSceneSessionRoleApplication", *const UISceneWillConnectNotification = @"UISceneWillConnectNotification", *const UISceneDidActivateNotification = @"UISceneDidActivateNotification", *const UISceneWillDeactivateNotification = @"UISceneWillDeactivateNotification", *const UISceneWillEnterForegroundNotification = @"UISceneWillEnterForegroundNotification", *const UISceneDidEnterBackgroundNotification = @"UISceneDidEnterBackgroundNotification";
@implementation UISceneConfiguration
- (instancetype)initWithName:(NSString *)n sessionRole:(NSString *)r { if ((self = [super init])) { _name = [n copy]; _role = [r copy]; } return self; } + (instancetype)configurationWithName:(NSString *)n sessionRole:(NSString *)r { return [[self alloc] initWithName:n sessionRole:r]; }
@end
@implementation UISceneSession
- (UISceneConfiguration *)configuration { return _conf; } - (NSString *)role { return UIWindowSceneSessionRoleApplication; } - (NSString *)persistentIdentifier { return @"iPain"; }
@end
@interface UISceneConnectionOptions : NSObject
@end
@implementation UISceneConnectionOptions
- (NSSet *)URLContexts { return nil; } - (NSSet *)userActivities { return nil; } - (id)shortcutItem { return nil; } - (id)notificationResponse { return nil; }
@end
@implementation UIScene
- (UISceneSession *)session { return _sess; }
@end
static UIWindowScene *gScene;
@implementation UIWindowScene
- (UIScreen *)screen { return [UIScreen mainScreen]; } - (NSArray *)windows { return [UIApplication sharedApplication].windows; } - (NSInteger)interfaceOrientation { return 1; } - (id)statusBarManager { return nil; } - (id)traitCollection { return nil; } - (id)coordinateSpace { return [UIScreen mainScreen]; } - (UIWindow *)keyWindow { return [UIApplication sharedApplication].keyWindow; } - (id)sizeRestrictions { return nil; }
@end
@implementation UIWindow (Modern)
- (instancetype)initWithWindowScene:(UIWindowScene *)s { return [self initWithFrame:[UIScreen mainScreen].bounds]; } - (UIWindowScene *)windowScene { return gScene; } - (void)setWindowScene:(UIWindowScene *)s {}
- (UIEdgeInsets)safeAreaInsets { return UIEdgeInsetsMake([UIApplication sharedApplication].isStatusBarHidden ? 0 : 20, 0, 0, 0); }
@end
@implementation UIApplication (Scenes)
- (NSInteger)applicationState { return 0; } - (void)registerForRemoteNotifications {} - (BOOL)isRegisteredForRemoteNotifications { return NO; } - (NSTimeInterval)backgroundTimeRemaining { return 1e300; }
- (NSArray *)_ip_scenes { return gScene ? @[gScene] : @[]; } - (NSSet *)connectedScenes { return gScene ? [NSSet setWithObject:gScene] : [NSSet new]; } - (NSSet *)openSessions { return gScene ? [NSSet setWithObject:gScene.session] : [NSSet new]; } - (BOOL)supportsMultipleScenes { return NO; } - (id)preferredContentSizeCategory { return @"UICTContentSizeCategoryL"; } - (NSInteger)userInterfaceLayoutDirection { return 0; }
- (id)application:(id)a configurationForConnectingSceneSession:(id)s options:(id)o { return nil; } - (void)scene:(id)s willConnectToSession:(id)t options:(id)o {} - (void)sceneWillEnterForeground:(id)s {} - (void)sceneDidBecomeActive:(id)s {}
/// Called by the emulator once the app has launched.
+ (void)_ip_connectScenes {
    NSDictionary *m = [[NSBundle mainBundle] objectForInfoDictionaryKey:@"UIApplicationSceneManifest"]; UIApplication *app = [self sharedApplication]; id d = app.delegate; SEL ask = @selector(application:configurationForConnectingSceneSession:options:); if (!m && ![d respondsToSelector:ask]) return;
    NSDictionary *c = [m[@"UISceneConfigurations"][UIWindowSceneSessionRoleApplication] firstObject]; UISceneSession *session = [UISceneSession new]; UISceneConfiguration *conf = [UISceneConfiguration configurationWithName:c[@"UISceneConfigurationName"] sessionRole:UIWindowSceneSessionRoleApplication]; if (c[@"UISceneDelegateClassName"]) conf.delegateClass = NSClassFromString(c[@"UISceneDelegateClassName"]) ?: NSClassFromString([[(NSString *)c[@"UISceneDelegateClassName"] componentsSeparatedByString:@"."] lastObject]); session->_conf = conf;
    UISceneConnectionOptions *options = [UISceneConnectionOptions new]; gScene = [UIWindowScene new]; gScene->_sess = session; session.scene = gScene; if ([d respondsToSelector:ask]) { UISceneConfiguration *x = [d application:app configurationForConnectingSceneSession:session options:options]; if (x) { if (!x.delegateClass) x.delegateClass = conf.delegateClass; session->_conf = conf = x; } }
    id delegate = conf.delegateClass ? [conf.delegateClass new] : nil; gScene.delegate = delegate; NSNotificationCenter *nc = [NSNotificationCenter defaultCenter]; NSString *story = c[@"UISceneStoryboardFile"];
    if (story) { UIViewController *root = [[NSClassFromString(@"UIStoryboard") performSelector:@selector(storyboardWithName:bundle:) withObject:story withObject:nil] performSelector:@selector(instantiateInitialViewController)]; if (root) { UIWindow *w = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds]; w.rootViewController = root; if ([delegate respondsToSelector:@selector(setWindow:)]) [delegate performSelector:@selector(setWindow:) withObject:w]; objc_setAssociatedObject(gScene, @selector(windows), w, 1); } }
    [nc postNotificationName:UISceneWillConnectNotification object:gScene]; if ([delegate respondsToSelector:@selector(scene:willConnectToSession:options:)]) [delegate scene:gScene willConnectToSession:session options:options]; [(UIWindow *)objc_getAssociatedObject(gScene, @selector(windows)) makeKeyAndVisible];
    gScene.activationState = 1; [nc postNotificationName:UISceneWillEnterForegroundNotification object:gScene]; if ([delegate respondsToSelector:@selector(sceneWillEnterForeground:)]) [delegate sceneWillEnterForeground:gScene]; gScene.activationState = 0; if ([delegate respondsToSelector:@selector(sceneDidBecomeActive:)]) [delegate sceneDidBecomeActive:gScene]; [nc postNotificationName:UISceneDidActivateNotification object:gScene];
}
@end
@interface UIStoryboard : NSObject
@end
@implementation UIStoryboard
+ (instancetype)storyboardWithName:(NSString *)n bundle:(NSBundle *)b { NSLog(@"[missing] storyboards (%@)", n); return [self new]; } - (id)instantiateInitialViewController { return nil; } - (id)instantiateViewControllerWithIdentifier:(NSString *)i { return nil; }
@end
