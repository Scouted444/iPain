/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Declarations for the parts of iOS that iPain's support library and its test
// apps use. Written from scratch, so that neither needs Apple's SDK.
#pragma once

// === C ===
typedef signed char int8_t; typedef unsigned char uint8_t; typedef unsigned short uint16_t; typedef int int32_t; typedef unsigned int uint32_t; typedef unsigned long long uint64_t; typedef unsigned long size_t;
double sin(double); double cos(double); double sqrt(double); double floor(double); double ceil(double); double fabs(double); float sinf(float); float cosf(float); float tanf(float); double pow(double, double);
int printf(const char *, ...); int snprintf(char *, size_t, const char *, ...); void *malloc(size_t); void *calloc(size_t, size_t); void *realloc(void *, size_t); void free(void *); void *memcpy(void *, const void *, size_t); void *memset(void *, int, size_t); double strtod(const char *, char **); size_t strlen(const char *); int strcmp(const char *, const char *); int memcmp(const void *, const void *, size_t);

// === Foundation ===
#if __LP64__
typedef double CGFloat; typedef long NSInteger; typedef unsigned long NSUInteger;
#else
typedef float CGFloat; typedef int NSInteger; typedef unsigned int NSUInteger;
#endif
typedef _Bool BOOL; typedef double NSTimeInterval;
#define YES ((BOOL)1)
#define NO ((BOOL)0)
#define nil ((id)0)
#define NULL ((void *)0)
#define NSNotFound ((NSInteger)(~0ul >> 1))
#define MAX(a, b) ({ __typeof(a) _a = (a); __typeof(b) _b = (b); _a > _b ? _a : _b; })
#define MIN(a, b) ({ __typeof(a) _a = (a); __typeof(b) _b = (b); _a < _b ? _a : _b; })
typedef struct { CGFloat x, y; } CGPoint; typedef struct { CGFloat width, height; } CGSize; typedef struct { CGPoint origin; CGSize size; } CGRect;
typedef struct { CGFloat top, left, bottom, right; } UIEdgeInsets; typedef struct { NSUInteger location, length; } NSRange; typedef struct { CGFloat a, b, c, d, tx, ty; } CGAffineTransform;
static inline CGRect CGRectMake(CGFloat x, CGFloat y, CGFloat w, CGFloat h) { return (CGRect){{x, y}, {w, h}}; }
static inline CGPoint CGPointMake(CGFloat x, CGFloat y) { return (CGPoint){x, y}; }
static inline CGSize CGSizeMake(CGFloat w, CGFloat h) { return (CGSize){w, h}; }
static inline UIEdgeInsets UIEdgeInsetsMake(CGFloat t, CGFloat l, CGFloat b, CGFloat r) { return (UIEdgeInsets){t, l, b, r}; }
static inline NSRange NSMakeRange(NSUInteger a, NSUInteger b) { return (NSRange){a, b}; }
CGAffineTransform CGAffineTransformMakeRotation(CGFloat); CGAffineTransform CGAffineTransformMakeScale(CGFloat, CGFloat); extern const CGAffineTransform CGAffineTransformIdentity;
BOOL CGRectContainsPoint(CGRect, CGPoint); CGFloat CGRectGetMidX(CGRect); CGFloat CGRectGetMaxY(CGRect);
@class NSString, NSArray, NSDictionary, NSData, NSError, NSDate, NSBundle, UIColor, UIFont, UIView, UIImage, UIViewController, UINavigationController, UITabBarController, NSLayoutConstraint, NSIndexPath, CALayer, UIGestureRecognizer, UIWindow, UINavigationItem, UITabBarItem, UIBarButtonItem;
typedef struct { unsigned long state; id __unsafe_unretained *itemsPtr; unsigned long *mutationsPtr; unsigned long extra[5]; } NSFastEnumerationState;

@protocol NSObject
- (BOOL)respondsToSelector:(SEL)s; - (BOOL)isEqual:(id)o; - (NSUInteger)hash; - (Class)class; - (BOOL)isKindOfClass:(Class)c; - (NSString *)description;
- (id)performSelector:(SEL)s; - (id)performSelector:(SEL)s withObject:(id)o; - (id)performSelector:(SEL)s withObject:(id)o withObject:(id)p;
@end
__attribute__((objc_root_class)) @interface NSObject <NSObject> { Class isa; }
+ (instancetype)alloc; + (instancetype)new; - (instancetype)init; - (void)dealloc; + (Class)class; + (BOOL)isSubclassOfClass:(Class)c; + (BOOL)instancesRespondToSelector:(SEL)s; - (id)copy; - (id)mutableCopy;
- (void)performSelector:(SEL)s withObject:(id)o afterDelay:(NSTimeInterval)d; + (void)cancelPreviousPerformRequestsWithTarget:(id)t; - (void)setValue:(id)v forKey:(NSString *)k; - (id)valueForKey:(NSString *)k; - (void)doesNotRecognizeSelector:(SEL)s;
@end
@interface NSString : NSObject
@property(readonly) NSUInteger length;
+ (instancetype)string; + (instancetype)stringWithFormat:(NSString *)f, ...; + (instancetype)stringWithUTF8String:(const char *)s; + (instancetype)stringWithCharacters:(const unsigned short *)c length:(NSUInteger)n; - (instancetype)initWithData:(NSData *)d encoding:(NSUInteger)e; - (instancetype)initWithBytes:(const void *)b length:(NSUInteger)n encoding:(NSUInteger)e;
- (unsigned short)characterAtIndex:(NSUInteger)i; - (const char *)UTF8String; - (NSData *)dataUsingEncoding:(NSUInteger)e;
- (NSString *)stringByAppendingString:(NSString *)s; - (NSString *)substringWithRange:(NSRange)r; - (NSString *)substringFromIndex:(NSUInteger)i; - (NSArray *)componentsSeparatedByString:(NSString *)s; - (NSString *)uppercaseString; - (NSRange)rangeOfString:(NSString *)s; - (NSString *)stringByReplacingOccurrencesOfString:(NSString *)a withString:(NSString *)b;
- (BOOL)isEqualToString:(NSString *)s; - (BOOL)hasPrefix:(NSString *)s; - (BOOL)hasSuffix:(NSString *)s; - (NSInteger)integerValue; - (double)doubleValue; - (NSInteger)compare:(NSString *)s;
@end
@interface NSMutableString : NSString
- (void)appendString:(NSString *)s; - (void)appendFormat:(NSString *)f, ...;
@end
@interface NSNumber : NSObject
+ (NSNumber *)numberWithInt:(int)i; + (NSNumber *)numberWithInteger:(NSInteger)i; + (NSNumber *)numberWithUnsignedInteger:(NSUInteger)i; + (NSNumber *)numberWithLong:(long)i; + (NSNumber *)numberWithUnsignedLong:(unsigned long)i; + (NSNumber *)numberWithLongLong:(long long)i; + (NSNumber *)numberWithDouble:(double)d; + (NSNumber *)numberWithFloat:(float)f; + (NSNumber *)numberWithBool:(BOOL)b;
- (int)intValue; - (NSInteger)integerValue; - (long long)longLongValue; - (double)doubleValue; - (float)floatValue; - (BOOL)boolValue; - (const char *)objCType; - (NSString *)stringValue;
@end
@interface NSNull : NSObject
+ (NSNull *)null;
@end
@interface NSArray<T> : NSObject
@property(readonly) NSUInteger count;
+ (instancetype)array; + (instancetype)arrayWithObjects:(const T __unsafe_unretained *)o count:(NSUInteger)c; + (instancetype)arrayWithObject:(T)o; + (instancetype)arrayWithArray:(NSArray *)a;
- (T)objectAtIndex:(NSUInteger)i; - (T)objectAtIndexedSubscript:(NSUInteger)i; - (T)firstObject; - (T)lastObject; - (BOOL)containsObject:(id)o; - (NSUInteger)indexOfObject:(id)o; - (NSUInteger)indexOfObjectIdenticalTo:(id)o; - (NSString *)componentsJoinedByString:(NSString *)s; - (NSArray *)subarrayWithRange:(NSRange)r; - (NSArray *)arrayByAddingObject:(id)o;
- (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(id __unsafe_unretained *)b count:(NSUInteger)n; - (void)enumerateObjectsUsingBlock:(void (^)(T o, NSUInteger i, BOOL *stop))b; - (NSArray *)sortedArrayUsingComparator:(NSInteger (^)(id a, id b))c;
@end
@interface NSMutableArray<T> : NSArray<T>
- (void)addObject:(T)o; - (void)insertObject:(T)o atIndex:(NSUInteger)i; - (void)removeObject:(id)o; - (void)removeObjectAtIndex:(NSUInteger)i; - (void)removeLastObject; - (void)removeAllObjects; - (void)addObjectsFromArray:(NSArray *)a; - (void)setObject:(T)o atIndexedSubscript:(NSUInteger)i;
@end
@interface NSDictionary : NSObject
@property(readonly) NSUInteger count;
+ (instancetype)dictionary; + (instancetype)dictionaryWithObjects:(const id __unsafe_unretained *)o forKeys:(const id __unsafe_unretained *)k count:(NSUInteger)c; - (id)objectForKey:(id)k; - (id)objectForKeyedSubscript:(id)k; - (NSArray *)allKeys; - (NSArray *)allValues;
- (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(id __unsafe_unretained *)b count:(NSUInteger)n;
@end
@interface NSMutableDictionary : NSDictionary
- (void)setObject:(id)o forKey:(id)k; - (void)setObject:(id)o forKeyedSubscript:(id)k; - (void)removeObjectForKey:(id)k; - (void)removeAllObjects;
@end
@interface NSSet : NSObject
@property(readonly) NSUInteger count;
+ (instancetype)setWithObject:(id)o; - (id)anyObject; - (NSArray *)allObjects;
- (NSUInteger)countByEnumeratingWithState:(NSFastEnumerationState *)s objects:(id __unsafe_unretained *)b count:(NSUInteger)n;
@end
@interface NSData : NSObject
@property(readonly) NSUInteger length;
+ (instancetype)dataWithBytes:(const void *)b length:(NSUInteger)l; + (instancetype)dataWithBytesNoCopy:(void *)b length:(NSUInteger)l; + (instancetype)dataWithContentsOfFile:(NSString *)p; - (const void *)bytes;
@end
@interface NSError : NSObject
@property(nonatomic, readonly) NSString *domain; @property(nonatomic, readonly) NSInteger code; @property(nonatomic, readonly) NSDictionary *userInfo; + (instancetype)errorWithDomain:(NSString *)d code:(NSInteger)c userInfo:(NSDictionary *)u; - (instancetype)initWithDomain:(NSString *)d code:(NSInteger)c userInfo:(NSDictionary *)u; - (NSString *)localizedDescription;
@end
@interface NSJSONSerialization : NSObject
+ (id)JSONObjectWithData:(NSData *)d options:(NSUInteger)o error:(NSError **)e; + (NSData *)dataWithJSONObject:(id)o options:(NSUInteger)n error:(NSError **)e; + (BOOL)isValidJSONObject:(id)o;
@end
@interface NSUserDefaults : NSObject
+ (NSUserDefaults *)standardUserDefaults; - (void)setInteger:(NSInteger)i forKey:(NSString *)k; - (NSInteger)integerForKey:(NSString *)k; - (void)setObject:(id)o forKey:(NSString *)k; - (id)objectForKey:(NSString *)k;
@end
@interface NSTimer : NSObject
+ (NSTimer *)scheduledTimerWithTimeInterval:(NSTimeInterval)t repeats:(BOOL)r block:(void (^)(NSTimer *))b; + (NSTimer *)scheduledTimerWithTimeInterval:(NSTimeInterval)t target:(id)o selector:(SEL)s userInfo:(id)u repeats:(BOOL)r; - (id)userInfo; - (void)invalidate;
@end
@interface NSNotificationCenter : NSObject
+ (NSNotificationCenter *)defaultCenter; - (void)addObserver:(id)o selector:(SEL)s name:(NSString *)n object:(id)x; - (void)removeObserver:(id)o; - (void)postNotificationName:(NSString *)n object:(id)o;
@end
@interface NSDate : NSObject
+ (NSDate *)date; - (NSTimeInterval)timeIntervalSinceDate:(NSDate *)d; - (NSTimeInterval)timeIntervalSince1970;
@end
@interface NSBundle : NSObject
+ (NSBundle *)mainBundle; - (NSString *)pathForResource:(NSString *)n ofType:(NSString *)t; - (NSDictionary *)infoDictionary; - (id)objectForInfoDictionaryKey:(NSString *)k;
@end
@interface NSRunLoop : NSObject
+ (NSRunLoop *)currentRunLoop; + (NSRunLoop *)mainRunLoop;
@end
@interface NSUUID : NSObject
+ (NSUUID *)UUID; - (NSString *)UUIDString;
@end
@interface NSCache : NSObject
- (id)objectForKey:(id)k; - (void)setObject:(id)o forKey:(id)k; - (void)removeObjectForKey:(id)k; - (void)removeAllObjects;
@end
extern NSString *const NSRunLoopCommonModes, *const NSDefaultRunLoopMode;
void NSLog(NSString *f, ...); NSString *NSStringFromCGRect(CGRect); NSString *NSStringFromClass(Class); Class NSClassFromString(NSString *); NSString *NSStringFromSelector(SEL);
id objc_getAssociatedObject(id, const void *); void objc_setAssociatedObject(id, const void *, id, unsigned long);
// Grand Central Dispatch
typedef long dispatch_once_t; void dispatch_async(id q, void (^)(void)); void dispatch_after(unsigned long long t, id q, void (^)(void)); unsigned long long dispatch_time(unsigned long long, long long); id dispatch_get_global_queue(long, unsigned long); void dispatch_once(dispatch_once_t *, void (^)(void)); extern struct dispatch_queue_s _dispatch_main_q;
#define MAINQ ((__bridge id)(void *)&_dispatch_main_q)
#define AVAIL(v) __builtin_available(iOS v, *)

// === Core Graphics and Core Animation ===
typedef struct CGContext *CGContextRef; typedef struct CGImage *CGImageRef; CGContextRef UIGraphicsGetCurrentContext(void); void UIGraphicsPushContext(CGContextRef); void UIGraphicsPopContext(void);
void CGContextSetRGBFillColor(CGContextRef, CGFloat, CGFloat, CGFloat, CGFloat); void CGContextFillRect(CGContextRef, CGRect); void CGContextAddPath(CGContextRef, id); void CGContextFillPath(CGContextRef); void CGContextStrokePath(CGContextRef); void CGContextSetLineWidth(CGContextRef, CGFloat); void CGContextSetFillColorWithColor(CGContextRef, id); void CGContextSetStrokeColorWithColor(CGContextRef, id); void CGContextSaveGState(CGContextRef); void CGContextRestoreGState(CGContextRef); void CGContextTranslateCTM(CGContextRef, CGFloat, CGFloat); void CGContextScaleCTM(CGContextRef, CGFloat, CGFloat); void CGContextClipToRect(CGContextRef, CGRect);
double CACurrentMediaTime(void);
@interface CALayer : NSObject
@property CGFloat cornerRadius, borderWidth, contentsScale, zPosition; @property float opacity, shadowOpacity; @property BOOL masksToBounds, hidden, opaque, needsDisplayOnBoundsChange; @property(retain) id borderColor, backgroundColor, contents; @property(assign) id delegate; @property CGRect frame, bounds; @property CGPoint position;
+ (instancetype)layer; - (instancetype)init; - (void)addSublayer:(CALayer *)l; - (void)insertSublayer:(CALayer *)l atIndex:(unsigned)i; - (void)removeFromSuperlayer; - (void)setNeedsDisplay; - (void)drawInContext:(CGContextRef)c;
@end
@interface CAGradientLayer : CALayer
@property(copy, nonatomic) NSArray *colors, *locations; @property(nonatomic) CGPoint startPoint, endPoint;
@end
@interface CAShapeLayer : CALayer
@property(retain, nonatomic) id path, fillColor, strokeColor; @property(nonatomic) CGFloat lineWidth;
@end
@interface CADisplayLink : NSObject
+ (CADisplayLink *)displayLinkWithTarget:(id)t selector:(SEL)s; - (void)addToRunLoop:(id)r forMode:(NSString *)m; - (void)invalidate; @property(readonly) NSTimeInterval timestamp, targetTimestamp, duration; @property NSInteger preferredFramesPerSecond;
@end

// === UIKit ===
@interface UIResponder : NSObject
- (void)touchesBegan:(id)t withEvent:(id)e; - (void)touchesMoved:(id)t withEvent:(id)e; - (void)touchesEnded:(id)t withEvent:(id)e; - (void)touchesCancelled:(id)t withEvent:(id)e; - (UIResponder *)nextResponder; - (BOOL)becomeFirstResponder; - (BOOL)resignFirstResponder; - (BOOL)isFirstResponder;
@end
@interface UITouch : NSObject
- (CGPoint)locationInView:(UIView *)v; - (CGPoint)previousLocationInView:(UIView *)v; - (NSUInteger)tapCount; - (UIView *)view; - (NSInteger)phase; - (NSTimeInterval)timestamp;
@end
@interface UIColor : NSObject
+ (UIColor *)colorWithRed:(CGFloat)r green:(CGFloat)g blue:(CGFloat)b alpha:(CGFloat)a; + (UIColor *)colorWithWhite:(CGFloat)w alpha:(CGFloat)a; + (UIColor *)clearColor; + (UIColor *)blackColor; + (UIColor *)whiteColor; + (UIColor *)redColor; + (UIColor *)grayColor; + (UIColor *)lightGrayColor;
- (id)CGColor; - (void)set; - (void)setFill; - (void)setStroke; - (UIColor *)colorWithAlphaComponent:(CGFloat)a; - (BOOL)getRed:(CGFloat *)r green:(CGFloat *)g blue:(CGFloat *)b alpha:(CGFloat *)a;
@end
@interface UIColor (Modern)
+ (UIColor *)systemBackgroundColor; + (UIColor *)secondarySystemBackgroundColor; + (UIColor *)labelColor; + (UIColor *)secondaryLabelColor; + (UIColor *)separatorColor; + (UIColor *)systemBlueColor; + (UIColor *)systemRedColor; + (UIColor *)systemGreenColor; + (UIColor *)systemOrangeColor; + (UIColor *)systemGrayColor; + (UIColor *)systemGray5Color; + (UIColor *)colorWithDynamicProvider:(id)p;
@end
@interface UIFont : NSObject
+ (UIFont *)systemFontOfSize:(CGFloat)s; + (UIFont *)boldSystemFontOfSize:(CGFloat)s; + (UIFont *)fontWithName:(NSString *)n size:(CGFloat)s; - (CGFloat)ascender; - (CGFloat)descender; - (CGFloat)lineHeight; - (CGFloat)pointSize;
@end
@interface UIFont (Modern)
+ (UIFont *)systemFontOfSize:(CGFloat)s weight:(CGFloat)w; + (UIFont *)monospacedDigitSystemFontOfSize:(CGFloat)s weight:(CGFloat)w; + (UIFont *)preferredFontForTextStyle:(NSString *)s;
@end
extern NSString *const UIFontTextStyleHeadline, *const UIFontTextStyleBody, *const UIFontTextStyleLargeTitle, *const UIFontTextStyleCaption1; extern const CGFloat UIFontWeightBold, UIFontWeightSemibold, UIFontWeightRegular;
@interface UIBezierPath : NSObject
+ (instancetype)bezierPath; + (instancetype)bezierPathWithOvalInRect:(CGRect)r; + (instancetype)bezierPathWithRoundedRect:(CGRect)r cornerRadius:(CGFloat)c; - (void)moveToPoint:(CGPoint)p; - (void)addLineToPoint:(CGPoint)p; - (void)fill; - (void)stroke; - (id)CGPath; @property CGFloat lineWidth;
@end
@interface UIImage : NSObject
@property(readonly) CGSize size;
+ (UIImage *)imageNamed:(NSString *)n; - (void)drawInRect:(CGRect)r;
@end
@interface UIImage (Modern)
- (CGImageRef)CGImage; + (UIImage *)imageWithData:(NSData *)d; + (UIImage *)imageWithContentsOfFile:(NSString *)p;
+ (UIImage *)systemImageNamed:(NSString *)n;
@end
@interface UIScreen : NSObject
+ (UIScreen *)mainScreen; @property(readonly) CGRect bounds; @property(readonly) CGFloat scale, nativeScale;
@end
@interface UIDevice : NSObject
+ (UIDevice *)currentDevice; @property(readonly) NSString *systemVersion, *model; @property(readonly) NSInteger userInterfaceIdiom;
@end
@interface UIApplication : UIResponder
+ (UIApplication *)sharedApplication; @property(assign) id delegate; - (UIWindow *)keyWindow; - (NSArray *)windows; - (BOOL)isStatusBarHidden;
@end
@interface NSLayoutAnchor : NSObject
- (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a; - (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c; - (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a; - (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c; - (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a; - (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a constant:(CGFloat)c;
- (NSLayoutConstraint *)constraintEqualToSystemSpacingAfterAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m; - (NSLayoutConstraint *)constraintEqualToSystemSpacingBelowAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m;
@end
@interface NSLayoutXAxisAnchor : NSLayoutAnchor
@end
@interface NSLayoutYAxisAnchor : NSLayoutAnchor
@end
@interface NSLayoutDimension : NSLayoutAnchor
- (NSLayoutConstraint *)constraintEqualToConstant:(CGFloat)c; - (NSLayoutConstraint *)constraintGreaterThanOrEqualToConstant:(CGFloat)c; - (NSLayoutConstraint *)constraintLessThanOrEqualToConstant:(CGFloat)c; - (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m; - (NSLayoutConstraint *)constraintEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m constant:(CGFloat)c; - (NSLayoutConstraint *)constraintGreaterThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m; - (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m; - (NSLayoutConstraint *)constraintLessThanOrEqualToAnchor:(NSLayoutAnchor *)a multiplier:(CGFloat)m constant:(CGFloat)c;
@end
@interface NSLayoutConstraint : NSObject
@property(nonatomic) CGFloat constant; @property(nonatomic, getter=isActive) BOOL active; @property(nonatomic) float priority; @property(nonatomic, copy) NSString *identifier; @property(nonatomic, readonly, weak) id firstItem, secondItem; @property(nonatomic, readonly) NSInteger firstAttribute, secondAttribute, relation; @property(nonatomic, readonly) CGFloat multiplier;
+ (void)activateConstraints:(NSArray *)a; + (void)deactivateConstraints:(NSArray *)a; + (instancetype)constraintWithItem:(id)a attribute:(NSInteger)x relatedBy:(NSInteger)r toItem:(id)b attribute:(NSInteger)y multiplier:(CGFloat)m constant:(CGFloat)c; + (NSArray *)constraintsWithVisualFormat:(NSString *)f options:(NSUInteger)o metrics:(NSDictionary *)m views:(NSDictionary *)v;
@end
@protocol LayoutItem
@property(readonly, strong) NSLayoutXAxisAnchor *leadingAnchor, *trailingAnchor, *leftAnchor, *rightAnchor, *centerXAnchor; @property(readonly, strong) NSLayoutYAxisAnchor *topAnchor, *bottomAnchor, *centerYAnchor; @property(readonly, strong) NSLayoutDimension *widthAnchor, *heightAnchor;
@end
@interface UILayoutGuide : NSObject <LayoutItem>
@property(nonatomic, unsafe_unretained) UIView *owningView; @property(nonatomic, readonly) CGRect layoutFrame; @property(nonatomic, copy) NSString *identifier;
@end
@interface UIView : UIResponder
@property CGRect frame, bounds; @property CGPoint center; @property CGAffineTransform transform; @property(retain) UIColor *backgroundColor; @property CGFloat alpha; @property(getter=isHidden) BOOL hidden; @property(readonly) CALayer *layer; @property BOOL clipsToBounds, opaque; @property(getter=isUserInteractionEnabled) BOOL userInteractionEnabled; @property NSInteger tag, contentMode; @property NSUInteger autoresizingMask; @property(readonly) UIView *superview; @property(readonly) UIWindow *window; @property(readonly) NSArray *subviews; @property(retain) UIColor *tintColor; @property BOOL translatesAutoresizingMaskIntoConstraints;
+ (Class)layerClass; - (instancetype)init; - (instancetype)initWithFrame:(CGRect)f; - (void)addSubview:(UIView *)v; - (void)insertSubview:(UIView *)v atIndex:(NSInteger)i; - (void)insertSubview:(UIView *)v belowSubview:(UIView *)w; - (void)insertSubview:(UIView *)v aboveSubview:(UIView *)w; - (void)bringSubviewToFront:(UIView *)v; - (void)sendSubviewToBack:(UIView *)v; - (void)removeFromSuperview; - (void)didMoveToSuperview; - (void)didMoveToWindow; - (void)tintColorDidChange; - (BOOL)isDescendantOfView:(UIView *)v; - (UIView *)viewWithTag:(NSInteger)t;
- (void)setNeedsLayout; - (void)layoutIfNeeded; - (void)layoutSubviews; - (void)setNeedsDisplay; - (void)drawRect:(CGRect)r; - (CGSize)sizeThatFits:(CGSize)s; - (void)sizeToFit; - (CGSize)intrinsicContentSize; - (CGPoint)convertPoint:(CGPoint)p toView:(UIView *)v; - (CGPoint)convertPoint:(CGPoint)p fromView:(UIView *)v; - (CGRect)convertRect:(CGRect)r toView:(UIView *)v; - (CGRect)convertRect:(CGRect)r fromView:(UIView *)v; - (UIView *)hitTest:(CGPoint)p withEvent:(id)e; - (BOOL)pointInside:(CGPoint)p withEvent:(id)e;
+ (void)animateWithDuration:(NSTimeInterval)d animations:(void (^)(void))a; + (void)animateWithDuration:(NSTimeInterval)d animations:(void (^)(void))a completion:(void (^)(BOOL))c; + (void)animateWithDuration:(NSTimeInterval)d delay:(NSTimeInterval)y options:(NSUInteger)o animations:(void (^)(void))a completion:(void (^)(BOOL))c; + (void)animateWithDuration:(NSTimeInterval)d delay:(NSTimeInterval)y usingSpringWithDamping:(CGFloat)p initialSpringVelocity:(CGFloat)v options:(NSUInteger)o animations:(void (^)(void))a completion:(void (^)(BOOL))c;
@end
@interface UIView (Modern) <LayoutItem>
@property(readonly) UILayoutGuide *safeAreaLayoutGuide, *layoutMarginsGuide, *readableContentGuide; @property(readonly) UIEdgeInsets safeAreaInsets; @property UIEdgeInsets layoutMargins; @property(readonly) NSLayoutYAxisAnchor *firstBaselineAnchor, *lastBaselineAnchor; @property(copy) NSArray *gestureRecognizers; @property(readonly) NSArray *constraints, *layoutGuides;
- (void)addConstraint:(NSLayoutConstraint *)c; - (void)addConstraints:(NSArray *)a; - (void)removeConstraint:(NSLayoutConstraint *)c; - (void)removeConstraints:(NSArray *)a; - (void)invalidateIntrinsicContentSize; - (void)setContentHuggingPriority:(float)p forAxis:(NSInteger)a; - (void)setContentCompressionResistancePriority:(float)p forAxis:(NSInteger)a; - (float)contentHuggingPriorityForAxis:(NSInteger)a; - (float)contentCompressionResistancePriorityForAxis:(NSInteger)a; - (CGSize)systemLayoutSizeFittingSize:(CGSize)s; - (void)addLayoutGuide:(UILayoutGuide *)g; - (void)addGestureRecognizer:(UIGestureRecognizer *)g; - (void)removeGestureRecognizer:(UIGestureRecognizer *)g;
@end
@interface UIGestureRecognizer : NSObject
@property(nonatomic, readonly, weak) UIView *view; @property(nonatomic) NSInteger state; @property(nonatomic, weak) id delegate; @property(nonatomic, getter=isEnabled) BOOL enabled; @property(nonatomic) BOOL cancelsTouchesInView, delaysTouchesBegan, delaysTouchesEnded; @property(nonatomic, readonly) NSUInteger numberOfTouches;
- (instancetype)initWithTarget:(id)t action:(SEL)a; - (void)addTarget:(id)t action:(SEL)a; - (void)removeTarget:(id)t action:(SEL)a; - (CGPoint)locationInView:(UIView *)v; - (CGPoint)locationOfTouch:(NSUInteger)i inView:(UIView *)v; - (void)requireGestureRecognizerToFail:(UIGestureRecognizer *)g; - (void)touchesBegan:(id)t withEvent:(id)e; - (void)touchesMoved:(id)t withEvent:(id)e; - (void)touchesEnded:(id)t withEvent:(id)e; - (void)touchesCancelled:(id)t withEvent:(id)e; - (void)reset;
@end
@interface UITapGestureRecognizer : UIGestureRecognizer
@property(nonatomic) NSUInteger numberOfTapsRequired, numberOfTouchesRequired;
@end
@interface UIPanGestureRecognizer : UIGestureRecognizer
@property(nonatomic) NSUInteger minimumNumberOfTouches, maximumNumberOfTouches; - (CGPoint)translationInView:(UIView *)v; - (void)setTranslation:(CGPoint)p inView:(UIView *)v; - (CGPoint)velocityInView:(UIView *)v;
@end
@interface UILongPressGestureRecognizer : UIGestureRecognizer
@property(nonatomic) NSTimeInterval minimumPressDuration; @property(nonatomic) CGFloat allowableMovement;
@end
@interface UISwipeGestureRecognizer : UIGestureRecognizer
@property(nonatomic) NSUInteger direction;
@end
@interface UIPinchGestureRecognizer : UIGestureRecognizer
@property(nonatomic) CGFloat scale; @property(nonatomic, readonly) CGFloat velocity;
@end
@interface UILabel : UIView
@property(copy) NSString *text; @property(retain) UIFont *font; @property(retain) UIColor *textColor; @property NSInteger textAlignment, numberOfLines, lineBreakMode; @property BOOL adjustsFontForContentSizeCategory; @property CGFloat preferredMaxLayoutWidth;
@end
@interface UIImageView : UIView
@property(retain) UIImage *image; - (instancetype)initWithImage:(UIImage *)i;
@end
@interface UIAction : NSObject
@property(nonatomic, copy) NSString *title; @property(nonatomic, retain) UIImage *image; @property(nonatomic, readonly) id sender; + (instancetype)actionWithTitle:(NSString *)t image:(UIImage *)i identifier:(NSString *)d handler:(void (^)(UIAction *))h; + (instancetype)actionWithHandler:(void (^)(UIAction *))h;
@end
@interface UIControl : UIView
@property(getter=isEnabled) BOOL enabled; @property(getter=isSelected) BOOL selected; @property(getter=isHighlighted) BOOL highlighted; - (void)addTarget:(id)t action:(SEL)a forControlEvents:(NSUInteger)e; - (void)removeTarget:(id)t action:(SEL)a forControlEvents:(NSUInteger)e; - (void)sendActionsForControlEvents:(NSUInteger)e;
@end
@interface UIControl (Modern)
- (void)addAction:(UIAction *)a forControlEvents:(NSUInteger)e;
@end
@interface UIButton : UIControl
@property(readonly) UILabel *titleLabel; @property(readonly) UIImageView *imageView; @property UIEdgeInsets contentEdgeInsets; + (instancetype)buttonWithType:(NSInteger)t; - (void)setTitle:(NSString *)t forState:(NSUInteger)s; - (void)setTitleColor:(UIColor *)c forState:(NSUInteger)s; - (void)setImage:(UIImage *)i forState:(NSUInteger)s; - (NSString *)currentTitle; - (NSString *)titleForState:(NSUInteger)s;
@end
@interface UIButton (Modern)
+ (instancetype)systemButtonWithPrimaryAction:(UIAction *)a; + (instancetype)buttonWithType:(NSInteger)t primaryAction:(UIAction *)a;
@end
@interface UISlider : UIControl
@property(nonatomic) float value, minimumValue, maximumValue; @property(nonatomic, getter=isContinuous) BOOL continuous; @property(nonatomic, retain) UIColor *minimumTrackTintColor, *maximumTrackTintColor, *thumbTintColor; - (void)setValue:(float)v animated:(BOOL)a;
@end
@interface UISwitch : UIControl
@property(nonatomic, getter=isOn) BOOL on; @property(nonatomic, retain) UIColor *onTintColor, *thumbTintColor; - (void)setOn:(BOOL)o animated:(BOOL)a;
@end
@interface UISegmentedControl : UIControl
@property(nonatomic) NSInteger selectedSegmentIndex; @property(nonatomic, readonly) NSUInteger numberOfSegments; - (instancetype)initWithItems:(NSArray *)i; - (void)setTitle:(NSString *)t forSegmentAtIndex:(NSUInteger)i; - (NSString *)titleForSegmentAtIndex:(NSUInteger)i; - (void)insertSegmentWithTitle:(NSString *)t atIndex:(NSUInteger)i animated:(BOOL)a; - (void)removeAllSegments;
@end
@interface UIStepper : UIControl
@property(nonatomic) double value, minimumValue, maximumValue, stepValue;
@end
@interface UIProgressView : UIView
@property(nonatomic) float progress; @property(nonatomic, retain) UIColor *progressTintColor, *trackTintColor; - (void)setProgress:(float)p animated:(BOOL)a; - (instancetype)initWithProgressViewStyle:(NSInteger)s;
@end
@interface UITextField : UIControl
@property(copy) NSString *text; @property(retain) UIFont *font; @property(retain) UIColor *textColor; @property(assign) id delegate; @property(readonly, getter=isEditing) BOOL editing; @property NSInteger textAlignment;
@end
@interface UITextField (Modern)
@property(copy) NSString *placeholder; @property NSInteger borderStyle;
@end
@interface UIStackView : UIView
@property(nonatomic, readonly, copy) NSArray *arrangedSubviews; @property(nonatomic) NSInteger axis, alignment, distribution; @property(nonatomic) CGFloat spacing; @property(nonatomic, getter=isLayoutMarginsRelativeArrangement) BOOL layoutMarginsRelativeArrangement; - (instancetype)initWithArrangedSubviews:(NSArray *)v; - (void)addArrangedSubview:(UIView *)v; - (void)insertArrangedSubview:(UIView *)v atIndex:(NSUInteger)i; - (void)removeArrangedSubview:(UIView *)v; - (void)setCustomSpacing:(CGFloat)s afterView:(UIView *)v;
@end
@interface UIScrollView : UIView
@property CGSize contentSize; @property CGPoint contentOffset; @property UIEdgeInsets contentInset; @property(assign) id delegate; @property BOOL scrollEnabled; - (void)setContentOffset:(CGPoint)p animated:(BOOL)a;
@end
@interface UIScrollView (Modern)
@property(readonly) UILayoutGuide *contentLayoutGuide, *frameLayoutGuide;
@end
@interface NSIndexPath : NSObject
- (NSUInteger)length; - (NSUInteger)indexAtPosition:(NSUInteger)i; + (NSIndexPath *)indexPathForRow:(NSInteger)r inSection:(NSInteger)s; @property(readonly) NSInteger row, section;
@end
@interface NSIndexPath ()
@property(readonly) NSInteger item; + (instancetype)indexPathWithIndexes:(const NSUInteger *)i length:(NSUInteger)n; - (NSInteger)compare:(NSIndexPath *)o; + (NSIndexPath *)indexPathForItem:(NSInteger)i inSection:(NSInteger)s;
@end
@interface UITableViewCell : UIView
@property(nonatomic, readonly) UILabel *textLabel, *detailTextLabel; @property(nonatomic, readonly) UIImageView *imageView; @property(nonatomic, readonly) UIView *contentView; @property(nonatomic) NSInteger accessoryType, selectionStyle; @property(nonatomic, retain) UIView *accessoryView, *backgroundView, *selectedBackgroundView; @property(nonatomic, copy) NSString *reuseIdentifier; @property(nonatomic, getter=isSelected) BOOL selected; @property(nonatomic, getter=isHighlighted) BOOL highlighted; - (instancetype)initWithStyle:(NSInteger)s reuseIdentifier:(NSString *)r; - (void)setSelected:(BOOL)s animated:(BOOL)a; - (void)setHighlighted:(BOOL)s animated:(BOOL)a; - (void)prepareForReuse;
@end
@interface UITableView : UIScrollView
@property(nonatomic, weak) id dataSource; @property(nonatomic, readonly) NSInteger style; @property(nonatomic) CGFloat rowHeight, estimatedRowHeight, sectionHeaderHeight, sectionFooterHeight; @property(nonatomic) NSInteger separatorStyle; @property(nonatomic, retain) UIColor *separatorColor; @property(nonatomic, retain) UIView *tableHeaderView, *tableFooterView, *backgroundView; @property(nonatomic) BOOL allowsSelection; @property(nonatomic, getter=isEditing) BOOL editing;
- (instancetype)initWithFrame:(CGRect)f style:(NSInteger)s; - (void)reloadData; - (void)registerClass:(Class)c forCellReuseIdentifier:(NSString *)r; - (id)dequeueReusableCellWithIdentifier:(NSString *)r; - (id)dequeueReusableCellWithIdentifier:(NSString *)r forIndexPath:(NSIndexPath *)p; - (UITableViewCell *)cellForRowAtIndexPath:(NSIndexPath *)p; - (NSIndexPath *)indexPathForCell:(UITableViewCell *)c; - (NSIndexPath *)indexPathForRowAtPoint:(CGPoint)p; - (NSIndexPath *)indexPathForSelectedRow; - (NSArray *)visibleCells; - (NSArray *)indexPathsForVisibleRows; - (CGRect)rectForRowAtIndexPath:(NSIndexPath *)p; - (void)selectRowAtIndexPath:(NSIndexPath *)p animated:(BOOL)a scrollPosition:(NSInteger)s; - (void)deselectRowAtIndexPath:(NSIndexPath *)p animated:(BOOL)a; - (void)scrollToRowAtIndexPath:(NSIndexPath *)p atScrollPosition:(NSInteger)s animated:(BOOL)a; - (void)insertRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n; - (void)deleteRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n; - (void)reloadRowsAtIndexPaths:(NSArray *)a withRowAnimation:(NSInteger)n; - (void)beginUpdates; - (void)endUpdates;
@end
@interface UIBarButtonItem : NSObject
@property(nonatomic, copy) NSString *title; @property(nonatomic, retain) UIImage *image; @property(nonatomic, retain) UIView *customView; @property(nonatomic, weak) id target; @property(nonatomic) SEL action; @property(nonatomic) NSInteger style, tag; @property(nonatomic, getter=isEnabled) BOOL enabled; @property(nonatomic, retain) UIColor *tintColor; - (instancetype)initWithTitle:(NSString *)t style:(NSInteger)s target:(id)a action:(SEL)b; - (instancetype)initWithImage:(UIImage *)i style:(NSInteger)s target:(id)a action:(SEL)b; - (instancetype)initWithBarButtonSystemItem:(NSInteger)i target:(id)a action:(SEL)b; - (instancetype)initWithCustomView:(UIView *)v;
@end
@interface UINavigationItem : NSObject
@property(nonatomic, copy) NSString *title, *prompt; @property(nonatomic, retain) UIView *titleView; @property(nonatomic, retain) UIBarButtonItem *rightBarButtonItem, *leftBarButtonItem, *backBarButtonItem; @property(nonatomic, copy) NSArray *rightBarButtonItems, *leftBarButtonItems; @property(nonatomic) BOOL hidesBackButton; @property(nonatomic) NSInteger largeTitleDisplayMode; - (instancetype)initWithTitle:(NSString *)t;
@end
@interface UINavigationBar : UIView
@property(nonatomic) BOOL prefersLargeTitles; @property(nonatomic, getter=isTranslucent) BOOL translucent; @property(nonatomic, retain) UIColor *barTintColor; @property(nonatomic) NSInteger barStyle; @property(nonatomic, copy) NSDictionary *titleTextAttributes; @property(nonatomic, copy) NSArray *items;
@end
@interface UITabBarItem : NSObject
@property(nonatomic, copy) NSString *title, *badgeValue; @property(nonatomic, retain) UIImage *image, *selectedImage; @property(nonatomic) NSInteger tag; - (instancetype)initWithTitle:(NSString *)t image:(UIImage *)i tag:(NSInteger)n; - (instancetype)initWithTitle:(NSString *)t image:(UIImage *)i selectedImage:(UIImage *)s;
@end
@interface UIViewController : UIResponder
@property(retain) UIView *view; @property(copy) NSString *title; @property(readonly) UIViewController *parentViewController, *presentingViewController, *presentedViewController; @property NSInteger modalPresentationStyle; - (instancetype)init; - (instancetype)initWithNibName:(NSString *)n bundle:(NSBundle *)b; - (void)loadView; - (void)viewDidLoad; - (void)viewWillAppear:(BOOL)a; - (void)viewDidAppear:(BOOL)a; - (void)viewWillDisappear:(BOOL)a; - (void)viewDidDisappear:(BOOL)a; - (void)viewWillLayoutSubviews; - (void)viewDidLayoutSubviews; - (void)addChildViewController:(UIViewController *)v; - (void)willMoveToParentViewController:(UIViewController *)v; - (void)didMoveToParentViewController:(UIViewController *)v; - (void)removeFromParentViewController; - (void)presentViewController:(UIViewController *)v animated:(BOOL)a completion:(void (^)(void))c; - (void)dismissViewControllerAnimated:(BOOL)a completion:(void (^)(void))c; - (BOOL)isViewLoaded;
@end
@interface UIViewController (Modern)
@property(readonly) UINavigationController *navigationController; @property(readonly) UITabBarController *tabBarController; @property(readonly) UINavigationItem *navigationItem; @property(retain) UITabBarItem *tabBarItem; @property(copy) NSArray *toolbarItems; @property UIEdgeInsets additionalSafeAreaInsets; - (UIBarButtonItem *)editButtonItem; - (void)setEditing:(BOOL)e animated:(BOOL)a; @property(getter=isEditing) BOOL editing; - (void)showViewController:(UIViewController *)v sender:(id)s;
@end
@interface UINavigationController : UIViewController
@property(nonatomic, copy) NSArray *viewControllers; @property(nonatomic, readonly) UINavigationBar *navigationBar; @property(nonatomic, weak) id delegate; @property(nonatomic, getter=isNavigationBarHidden) BOOL navigationBarHidden; - (instancetype)initWithRootViewController:(UIViewController *)v; - (void)pushViewController:(UIViewController *)v animated:(BOOL)a; - (UIViewController *)popViewControllerAnimated:(BOOL)a; - (NSArray *)popToRootViewControllerAnimated:(BOOL)a; - (NSArray *)popToViewController:(UIViewController *)v animated:(BOOL)a; - (UIViewController *)topViewController; - (UIViewController *)visibleViewController; - (void)setNavigationBarHidden:(BOOL)h animated:(BOOL)a; - (void)setViewControllers:(NSArray *)v animated:(BOOL)a;
@end
@interface UITabBar : UIView
@property(nonatomic, retain) UIColor *barTintColor, *unselectedItemTintColor; @property(nonatomic, getter=isTranslucent) BOOL translucent;
@end
@interface UITabBarController : UIViewController
@property(nonatomic, copy) NSArray *viewControllers; @property(nonatomic) NSUInteger selectedIndex; @property(nonatomic, weak) UIViewController *selectedViewController; @property(nonatomic, readonly) UITabBar *tabBar; @property(nonatomic, weak) id delegate; - (void)setViewControllers:(NSArray *)v animated:(BOOL)a;
@end
@interface UITableViewController : UIViewController
@property(nonatomic, retain) UITableView *tableView; - (instancetype)initWithStyle:(NSInteger)s;
@end
@interface UIAlertAction : NSObject
@property(nonatomic, copy, readonly) NSString *title; @property(nonatomic, readonly) NSInteger style; @property(nonatomic, getter=isEnabled) BOOL enabled; + (instancetype)actionWithTitle:(NSString *)t style:(NSInteger)s handler:(void (^)(UIAlertAction *))h;
@end
@interface UIAlertController : UIViewController
@property(nonatomic, copy) NSString *message; @property(nonatomic, readonly) NSArray *actions, *textFields; @property(nonatomic, readonly) NSInteger preferredStyle; @property(nonatomic, retain) UIAlertAction *preferredAction; + (instancetype)alertControllerWithTitle:(NSString *)t message:(NSString *)m preferredStyle:(NSInteger)s; - (void)addAction:(UIAlertAction *)a; - (void)addTextFieldWithConfigurationHandler:(void (^)(UITextField *))h;
@end
@interface UISceneConfiguration : NSObject
@property(nonatomic, readonly, copy) NSString *name, *role; @property(nonatomic) Class delegateClass, sceneClass; + (instancetype)configurationWithName:(NSString *)n sessionRole:(NSString *)r; - (instancetype)initWithName:(NSString *)n sessionRole:(NSString *)r;
@end
@interface UISceneSession : NSObject
@property(nonatomic, weak) id scene; @property(nonatomic, readonly) NSString *role, *persistentIdentifier; @property(nonatomic, readonly) UISceneConfiguration *configuration;
@end
@interface UIScene : UIResponder
@property(nonatomic, readonly) UISceneSession *session; @property(nonatomic, retain) id delegate; @property(nonatomic) NSInteger activationState; @property(nonatomic, copy) NSString *title;
@end
@interface UIWindowScene : UIScene
@property(nonatomic, readonly) UIScreen *screen; @property(nonatomic, readonly) NSArray *windows; @property(nonatomic, readonly) NSInteger interfaceOrientation; - (id)statusBarManager;
@end
@interface UIWindow : UIView
@property(retain) UIViewController *rootViewController; - (void)makeKeyAndVisible; - (BOOL)isKeyWindow;
@end
@interface UIWindow (Modern)
@property(assign) UIWindowScene *windowScene; - (instancetype)initWithWindowScene:(UIWindowScene *)s;
@end
int UIApplicationMain(int, char **, NSString *, NSString *);
@interface UIFeedbackGenerator : NSObject
- (void)prepare;
@end
@interface UIImpactFeedbackGenerator : UIFeedbackGenerator
- (instancetype)initWithStyle:(NSInteger)s; - (void)impactOccurred; - (void)impactOccurredWithIntensity:(CGFloat)i;
@end
@interface UISelectionFeedbackGenerator : UIFeedbackGenerator
- (void)selectionChanged;
@end
@interface UINotificationFeedbackGenerator : UIFeedbackGenerator
- (void)notificationOccurred:(NSInteger)t;
@end
