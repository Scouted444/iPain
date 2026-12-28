/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Demo for UIKit as it is since iOS 13
#import "ipasim.h"
@interface Store : NSObject @property(nonatomic, strong) NSMutableArray<NSMutableDictionary*> *items; + (Store*)shared; @end
@implementation Store
+ (Store*)shared { static Store *s; static dispatch_once_t once; dispatch_once(&once, ^{ s = [Store new]; }); return s; }
- (instancetype)init { if ((self = [super init])) { NSData *d = [@"[{\"title\":\"Buy milk\",\"done\":true},{\"title\":\"Walk the dog \\u2014 twice\",\"done\":false},{\"title\":\"Fix emulator\",\"done\":false,\"n\":12.5}]" dataUsingEncoding:4];
  NSError *e; NSArray *a = [NSJSONSerialization JSONObjectWithData:d options:1 error:&e]; NSLog(@"json %@ err %@ n=%.2f", a, e, [a[2][@"n"] doubleValue]); _items = [a mutableCopy]; } return self; }
@end
@interface Dial : UIView @property(nonatomic) CGFloat level; @end
@implementation Dial
- (void)setLevel:(CGFloat)l { _level = l; [self setNeedsDisplay]; }
- (void)drawRect:(CGRect)r { [[UIColor systemGray5Color] setFill]; [[UIBezierPath bezierPathWithOvalInRect:self.bounds] fill]; CGFloat s = self.bounds.size.width * _level, o = (self.bounds.size.width - s) / 2; [[UIColor systemOrangeColor] setFill]; [[UIBezierPath bezierPathWithOvalInRect:CGRectMake(o,o,s,s)] fill]; }
- (CGSize)intrinsicContentSize { return CGSizeMake(60,60); }
@end
@interface Controls : UIViewController @end
@implementation Controls { UILabel *_count; Dial *_dial; UIView *_box; NSInteger _n; CADisplayLink *_link; UILabel *_fps; int _frames; }
- (void)viewDidLoad { [super viewDidLoad]; self.view.backgroundColor = [UIColor systemBackgroundColor]; self.title = @"Controls";
  UILabel *title = [UILabel new]; title.text = @"Hello from iOS 15"; title.font = [UIFont systemFontOfSize:28 weight:UIFontWeightBold]; title.textAlignment = 1;
  _count = [UILabel new]; _count.text = @"0 taps"; _count.textColor = [UIColor secondaryLabelColor]; _count.textAlignment = 1;
  UIButton *b = [UIButton buttonWithType:1]; [b setTitle:@"Tap me" forState:0]; b.backgroundColor = [UIColor systemBlueColor]; [b setTitleColor:[UIColor whiteColor] forState:0]; b.layer.cornerRadius = 12; [b addTarget:self action:@selector(tapped:) forControlEvents:1<<6]; [b.heightAnchor constraintEqualToConstant:50].active = YES;
  UISlider *s = [UISlider new]; s.value = 0.5; [s addTarget:self action:@selector(slid:) forControlEvents:1<<12];
  UISwitch *w = [UISwitch new]; w.on = YES; [w addTarget:self action:@selector(flip:) forControlEvents:1<<12];
  UILabel *wl = [UILabel new]; wl.text = @"Show the box"; UIStackView *row = [[UIStackView alloc] initWithArrangedSubviews:@[wl, w]]; row.alignment = 3;
  _dial = [Dial new]; _dial.level = 0.5; _dial.backgroundColor = [UIColor systemBackgroundColor]; UIStackView *mid = [[UIStackView alloc] initWithArrangedSubviews:@[_dial]]; mid.axis = 1; mid.alignment = 3;
  UISegmentedControl *seg = [[UISegmentedControl alloc] initWithItems:@[@"One", @"Two", @"Three"]]; seg.selectedSegmentIndex = 1;
  UILabel *para = [UILabel new]; para.numberOfLines = 0; para.text = @"This paragraph is long enough that it needs more than one line, and Auto Layout has to work out how tall it is."; para.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
  UIStackView *st = [[UIStackView alloc] initWithArrangedSubviews:@[title, _count, b, s, row, mid, seg, para]]; st.axis = 1; st.spacing = 14; st.translatesAutoresizingMaskIntoConstraints = NO; [self.view addSubview:st];
  UILayoutGuide *g = self.view.safeAreaLayoutGuide; [NSLayoutConstraint activateConstraints:@[[st.topAnchor constraintEqualToAnchor:g.topAnchor constant:20], [st.leadingAnchor constraintEqualToAnchor:g.leadingAnchor constant:20], [st.trailingAnchor constraintEqualToAnchor:g.trailingAnchor constant:-20]]];
  _box = [UIView new]; _box.backgroundColor = [UIColor systemGreenColor]; _box.layer.cornerRadius = 10; _box.translatesAutoresizingMaskIntoConstraints = NO; [self.view addSubview:_box];
  [NSLayoutConstraint activateConstraints:@[[_box.widthAnchor constraintEqualToConstant:60], [_box.heightAnchor constraintEqualToAnchor:_box.widthAnchor multiplier:1], [_box.centerXAnchor constraintEqualToAnchor:self.view.centerXAnchor], [_box.bottomAnchor constraintEqualToAnchor:g.bottomAnchor constant:-16]]];
  [_box addGestureRecognizer:[[UIPanGestureRecognizer alloc] initWithTarget:self action:@selector(drag:)]]; [_box addGestureRecognizer:[[UITapGestureRecognizer alloc] initWithTarget:self action:@selector(spin:)]];
  _fps = [UILabel new]; _link = [CADisplayLink displayLinkWithTarget:self selector:@selector(frame:)]; [_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes];
  __weak typeof(self) me = self; dispatch_async(dispatch_get_global_queue(0,0), ^{ double x = 0; for (int i = 1; i < 100000; i++) x += sin(i) / i; dispatch_async(MAINQ, ^{ NSLog(@"background sum %.6f alive=%d", x, me != nil); }); });
  NSLog(@"iOS %@ avail13=%d avail16=%d scale=%.1f", [UIDevice currentDevice].systemVersion, AVAIL(13.0) ? 1 : 0, AVAIL(16.0) ? 1 : 0, [UIScreen mainScreen].scale); }
- (void)viewDidLayoutSubviews { NSLog(@"layout box %@", NSStringFromCGRect(_box.frame)); }
- (void)frame:(CADisplayLink*)l { if (++_frames == 30) NSLog(@"30 frames, dt=%.4f", l.duration); }
- (void)tapped:(UIButton*)b { _n++; _count.text = [NSString stringWithFormat:@"%ld tap%@", (long)_n, _n == 1 ? @"" : @"s"]; NSLog(@"tapped %ld", (long)_n); if (_n == 3) { UIAlertController *a = [UIAlertController alertControllerWithTitle:@"Three!" message:@"You tapped it three times." preferredStyle:1]; [a addAction:[UIAlertAction actionWithTitle:@"Reset" style:2 handler:^(UIAlertAction *x) { self->_n = 0; self->_count.text = @"0 taps"; NSLog(@"reset"); }]]; [a addAction:[UIAlertAction actionWithTitle:@"OK" style:1 handler:nil]]; [self presentViewController:a animated:YES completion:nil]; } }
- (void)slid:(UISlider*)s { _dial.level = s.value; }
- (void)flip:(UISwitch*)w { BOOL on = w.on; NSLog(@"switch %d", on); [UIView animateWithDuration:0.3 animations:^{ self->_box.alpha = on ? 1 : 0; }]; }
- (void)drag:(UIPanGestureRecognizer*)g { CGPoint t = [g translationInView:self.view]; CGPoint c = _box.center; c.x += t.x; c.y += t.y; _box.center = c; [g setTranslation:CGPointMake(0,0) inView:self.view]; if (g.state == 3) NSLog(@"dragged to %@", NSStringFromCGRect(_box.frame)); }
- (void)spin:(id)g { NSLog(@"spin"); [UIView animateWithDuration:0.4 animations:^{ self->_box.transform = CGAffineTransformMakeRotation(0.785); } completion:^(BOOL f) { [UIView animateWithDuration:0.4 animations:^{ self->_box.transform = CGAffineTransformIdentity; }]; }]; }
@end
@interface Detail : UIViewController @property(copy) NSString *text; @end
@implementation Detail - (void)viewDidLoad { [super viewDidLoad]; self.view.backgroundColor = [UIColor systemBackgroundColor]; UILabel *l = [UILabel new]; l.text = self.text; l.translatesAutoresizingMaskIntoConstraints = NO; [self.view addSubview:l]; [l.centerXAnchor constraintEqualToAnchor:self.view.centerXAnchor].active = YES; [l.centerYAnchor constraintEqualToAnchor:self.view.centerYAnchor].active = YES; } @end
@interface List : UIViewController @end
@implementation List { UITableView *_table; }
- (void)viewDidLoad { [super viewDidLoad]; self.title = @"List"; _table = [[UITableView alloc] initWithFrame:self.view.bounds style:0]; _table.dataSource = self; _table.delegate = self; _table.translatesAutoresizingMaskIntoConstraints = NO; [_table registerClass:[UITableViewCell class] forCellReuseIdentifier:@"c"]; [self.view addSubview:_table];
  [NSLayoutConstraint activateConstraints:[NSLayoutConstraint constraintsWithVisualFormat:@"H:|[t]|" options:0 metrics:nil views:@{@"t": _table}]]; [NSLayoutConstraint activateConstraints:[NSLayoutConstraint constraintsWithVisualFormat:@"V:|[t]|" options:0 metrics:nil views:@{@"t": _table}]];
  self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:4 target:self action:@selector(add)]; }
- (void)add { [[Store shared].items addObject:[@{@"title": [NSString stringWithFormat:@"Item %lu", [Store shared].items.count + 1], @"done": @NO} mutableCopy]]; [_table insertRowsAtIndexPaths:@[[NSIndexPath indexPathForRow:[Store shared].items.count - 1 inSection:0]] withRowAnimation:0]; }
- (NSInteger)tableView:(id)t numberOfRowsInSection:(NSInteger)s { return [Store shared].items.count; }
- (UITableViewCell*)tableView:(id)t cellForRowAtIndexPath:(NSIndexPath*)p { UITableViewCell *c = [t dequeueReusableCellWithIdentifier:@"c" forIndexPath:p]; NSDictionary *i = [Store shared].items[p.row]; c.textLabel.text = i[@"title"]; c.accessoryType = [i[@"done"] boolValue] ? 3 : 0; return c; }
- (void)tableView:(UITableView*)t didSelectRowAtIndexPath:(NSIndexPath*)p { [t deselectRowAtIndexPath:p animated:YES]; NSMutableDictionary *i = [Store shared].items[p.row]; if (p.row == 0) { Detail *d = [Detail new]; d.text = i[@"title"]; d.title = @"Detail"; [self.navigationController pushViewController:d animated:YES]; return; } i[@"done"] = @(![i[@"done"] boolValue]); [t reloadData]; NSLog(@"toggled %@", i[@"title"]); }
@end
@interface SceneDelegate : UIResponder @property(strong, nonatomic) UIWindow *window; @end
@implementation SceneDelegate - (void)scene:(id)scene willConnectToSession:(id)s options:(id)o { NSLog(@"scene connect %d", [scene isKindOfClass:[UIWindowScene class]]); self.window = [[UIWindow alloc] initWithWindowScene:scene]; UITabBarController *t = [UITabBarController new]; UIViewController *a = [Controls new], *b = [[UINavigationController alloc] initWithRootViewController:[List new]]; [a setValue:[[UITabBarItem alloc] initWithTitle:@"Controls" image:nil tag:0] forKey:@"tabBarItem"]; [b setValue:[[UITabBarItem alloc] initWithTitle:@"List" image:nil tag:1] forKey:@"tabBarItem"]; t.viewControllers = @[a, b]; self.window.rootViewController = t; [self.window makeKeyAndVisible]; }
- (void)sceneDidBecomeActive:(id)s { NSLog(@"scene active"); } @end
@interface AppDelegate : UIResponder @end
@implementation AppDelegate - (BOOL)application:(id)a didFinishLaunchingWithOptions:(id)o { NSLog(@"launched"); return YES; } @end
int main(int c, char **v) { @autoreleasepool { return UIApplicationMain(c, v, nil, NSStringFromClass([AppDelegate class])); } }
