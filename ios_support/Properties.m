/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Properties of system classes that iPain has no use for (yet). They only keep
// what an app sets, so that the app gets the same value back: they don't change
// how anything looks or works. The first part is for properties that have a
// setter elsewhere, which still gets called.
#import "full.h"
typedef struct { CGFloat a, b; } UIOffset; typedef struct { CGFloat m[16]; } CATransform3D;
typedef void *IMP_; IMP_ class_getMethodImplementation(Class, SEL), method_setImplementation(void *, IMP_); void *class_getInstanceMethod(Class, SEL); BOOL class_addMethod(Class, SEL, IMP_, const char *); Class objc_getClass(const char *); const char *method_getTypeEncoding(void *);
/// Keeps an object without owning it.
@interface _IPKeptWeak : NSObject { @public __weak id object; }
@end
@implementation _IPKeptWeak
@end
@interface _IPBytes : NSObject { @public char bytes[128]; }
@end
@implementation _IPBytes
@end
static void *stored(id o, SEL key) { _IPBytes *b = objc_getAssociatedObject(o, key); return b ? b->bytes : NULL; }
static void store(id o, SEL key, const void *p, size_t n) { _IPBytes *b = [_IPBytes new]; memcpy(b->bytes, p, n); objc_setAssociatedObject(o, key, b, 1); }
static id storedWeak(id o, SEL key) { _IPKeptWeak *w = objc_getAssociatedObject(o, key); return w ? w->object : nil; }
static void storeWeak(id o, SEL key, id v) { _IPKeptWeak *w = [_IPKeptWeak new]; w->object = v; objc_setAssociatedObject(o, key, w, 1); }
#define KEY(name) sel_registerName("_ip_" #name)
#define GET(T, get, key, ...) - (T)get { T *p = stored(self, KEY(key)); return p ? *p : __VA_ARGS__; }
#define GET_ID(get, key, ...) - (id)get { id o = objc_getAssociatedObject(self, KEY(key)); return o ?: __VA_ARGS__; }
#define GET_WEAK(get, key) - (id)get { return storedWeak(self, KEY(key)); }
// Property with both parts.
#define P(T, get, set, ...) GET(T, get, get, __VA_ARGS__) - (void)set:(T)v { store(self, KEY(get), &v, sizeof v); }
#define P_ID(get, set, ...) GET_ID(get, get, __VA_ARGS__) - (void)set:(id)v { objc_setAssociatedObject(self, KEY(get), v, 0x301); }
#define P_COPY(get, set, ...) GET_ID(get, get, __VA_ARGS__) - (void)set:(id)v { objc_setAssociatedObject(self, KEY(get), [v copy], 0x301); }
#define P_WEAK(get, set) GET_WEAK(get, get) - (void)set:(id)v { storeWeak(self, KEY(get), v); }
// Setter that keeps the value and calls the one that was there.
#define W(C, T, get, set) static void (*C##_##set)(id, SEL, T); static void C##_##set##_(id o, SEL s, T v) { store(o, KEY(get), &v, sizeof v); C##_##set(o, s, v); }
#define W_ID(C, get, set) static void (*C##_##set)(id, SEL, id); static void C##_##set##_(id o, SEL s, id v) { objc_setAssociatedObject(o, KEY(get), v, 0x301); C##_##set(o, s, v); }
#define W_WEAK(C, get, set) static void (*C##_##set)(id, SEL, id); static void C##_##set##_(id o, SEL s, id v) { storeWeak(o, KEY(get), v); C##_##set(o, s, v); }
static void wrap(const char *name, const char *set, void *new, void **old) { Class c = objc_getClass(name); SEL s = sel_registerName(set); void *m = c ? class_getInstanceMethod(c, s) : NULL; if (!m) return; *old = class_getMethodImplementation(c, s); if (!class_addMethod(c, s, new, method_getTypeEncoding(m))) method_setImplementation(m, new); }
#define WRAP(C, set) wrap(#C, #set ":", (void *)C##_##set##_, (void **)&C##_##set);
#define IDENTITY (CATransform3D){{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}}
@interface CAEAGLLayer : CALayer
@end @interface CAEmitterCell : NSObject
@end @interface CAEmitterLayer : CALayer
@end @interface CAAnimation : NSObject
@end
@interface CAPropertyAnimation : CAAnimation
@end @interface CAKeyframeAnimation : CAPropertyAnimation
@end @interface CAReplicatorLayer : CALayer
@end
@interface CAScrollLayer : CALayer
@end @interface CATiledLayer : CALayer
@end @interface CATransition : CAAnimation
@end
@interface NSBundleResourceRequest : NSObject
@end @interface NSFormatter : NSObject
@end @interface NSDateComponentsFormatter : NSFormatter
@end
@interface NSDateFormatter : NSFormatter
@end @interface NSFileHandle : NSObject
@end @interface NSItemProvider : NSObject
@end @interface NSCoder : NSObject
@end
@interface NSKeyedArchiver : NSCoder
@end @interface NSLayoutManager : NSObject
@end @interface NSParagraphStyle : NSObject
@end
@interface NSMutableParagraphStyle : NSParagraphStyle
@end @interface NSURLRequest : NSObject
@end @interface NSMutableURLRequest : NSURLRequest
@end
@interface NSNumberFormatter : NSFormatter
@end @interface NSProgress : NSObject
@end @interface NSStringDrawingContext : NSObject
@end
@interface NSTextContainer : NSObject
@end @interface NSAttributedString : NSObject
@end @interface NSMutableAttributedString : NSAttributedString
@end
@interface NSTextStorage : NSMutableAttributedString
@end @interface NSThread : NSObject
@end @interface NSURLCache : NSObject
@end
@interface NSURLSessionConfiguration : NSObject
@end @interface NSURLSessionTask : NSObject
@end @interface NSURLSessionWebSocketTask : NSURLSessionTask
@end
@interface NSUndoManager : NSObject
@end @interface NSUserActivity : NSObject
@end @interface NSXMLParser : NSObject
@end @interface UIActivityIndicatorView : UIView
@end
@interface UIActivityViewController : UIViewController
@end @interface UIAlertView : UIView
@end @interface UICollectionView : UIScrollView
@end
@interface UICollectionReusableView : UIView
@end @interface UICollectionViewCell : UICollectionReusableView
@end @interface UICollectionViewPlaceholder : NSObject
@end
@interface UICollectionViewDropPlaceholder : UICollectionViewPlaceholder
@end @interface UICollectionViewLayout : NSObject
@end
@interface UICollectionViewFlowLayout : UICollectionViewLayout
@end @interface UICollectionViewLayoutInvalidationContext : NSObject
@end
@interface UICollectionViewFlowLayoutInvalidationContext : UICollectionViewLayoutInvalidationContext
@end @interface UICommand : NSObject
@end
@interface UIKeyCommand : UICommand
@end @interface UIMenuController : NSObject
@end @interface UIPageControl : UIControl
@end @interface UIPickerView : UIView
@end
@interface UIPresentationController : NSObject
@end @interface UIPopoverPresentationController : UIPresentationController
@end
@interface UISceneSizeRestrictions : NSObject
@end @interface UISearchBar : UIView
@end @interface UITableViewPlaceholder : NSObject
@end
@interface UITableViewDropPlaceholder : UITableViewPlaceholder
@end @interface UITableViewRowAction : NSObject
@end @interface UITextView : UIScrollView
@end
@interface UIToolbar : UIView
@end @interface UIViewPropertyAnimator : NSObject
@end @interface UISceneDestructionRequestOptions : NSObject
@end
@interface UIWindowSceneDestructionRequestOptions : UISceneDestructionRequestOptions
@end

W(CALayer, BOOL, allowsEdgeAntialiasing, setAllowsEdgeAntialiasing) W_ID(CALayer, cornerCurve, setCornerCurve)
W(CALayer, NSInteger, edgeAntialiasingMask, setEdgeAntialiasingMask) W_ID(CALayer, magnificationFilter, setMagnificationFilter)
W(CALayer, NSInteger, maskedCorners, setMaskedCorners) W_ID(CALayer, minificationFilter, setMinificationFilter)
W(CALayer, double, rasterizationScale, setRasterizationScale) W_ID(CALayer, shadowColor, setShadowColor) W(CALayer, CGSize, shadowOffset, setShadowOffset)
W(CALayer, float, shadowOpacity, setShadowOpacity) W_ID(CALayer, shadowPath, setShadowPath) W(CALayer, double, shadowRadius, setShadowRadius)
W(CALayer, BOOL, shouldRasterize, setShouldRasterize) W_ID(CATransition, type, setType) W(NSCache, NSInteger, countLimit, setCountLimit) W_ID(NSCache, name, setName)
W(NSCache, NSInteger, totalCostLimit, setTotalCostLimit) W_ID(NSDateFormatter, defaultDate, setDefaultDate)
W(NSDateFormatter, BOOL, doesRelativeDateFormatting, setDoesRelativeDateFormatting) W(NSDateFormatter, NSInteger, formatterBehavior, setFormatterBehavior)
W(NSNumberFormatter, BOOL, isLenient, setLenient) W(NSURLSessionConfiguration, BOOL, isDiscretionary, setDiscretionary)
W(NSUserActivity, BOOL, isEligibleForHandoff, setEligibleForHandoff) W(NSUserActivity, BOOL, isEligibleForPrediction, setEligibleForPrediction)
W(NSUserActivity, BOOL, isEligibleForPublicIndexing, setEligibleForPublicIndexing) W(NSUserActivity, BOOL, isEligibleForSearch, setEligibleForSearch)
W(NSXMLParser, BOOL, shouldProcessNamespaces, setShouldProcessNamespaces) W(NSXMLParser, BOOL, shouldReportNamespacePrefixes, setShouldReportNamespacePrefixes)
W(NSXMLParser, BOOL, shouldResolveExternalEntities, setShouldResolveExternalEntities)
W(UIActivityIndicatorView, NSInteger, activityIndicatorViewStyle, setActivityIndicatorViewStyle) W(UIActivityIndicatorView, BOOL, hidesWhenStopped, setHidesWhenStopped)
W(UIApplication, BOOL, isNetworkActivityIndicatorVisible, setNetworkActivityIndicatorVisible) W(UIBezierPath, double, flatness, setFlatness)
W(UIBezierPath, NSInteger, lineCapStyle, setLineCapStyle) W(UIBezierPath, NSInteger, lineJoinStyle, setLineJoinStyle) W(UIBezierPath, double, miterLimit, setMiterLimit)
W(UIBezierPath, BOOL, usesEvenOddFillRule, setUsesEvenOddFillRule) W(UIButton, BOOL, adjustsImageWhenDisabled, setAdjustsImageWhenDisabled)
W(UIButton, BOOL, adjustsImageWhenHighlighted, setAdjustsImageWhenHighlighted) W_ID(UIButton, font, setFont)
W(UIButton, BOOL, showsTouchWhenHighlighted, setShowsTouchWhenHighlighted) W(UICollectionView, BOOL, allowsMultipleSelection, setAllowsMultipleSelection)
W(UICollectionViewCell, BOOL, isHighlighted, setHighlighted) W(UICollectionViewCell, BOOL, isSelected, setSelected)
W(UIControl, NSInteger, contentHorizontalAlignment, setContentHorizontalAlignment) W(UIImageView, double, animationDuration, setAnimationDuration)
W_ID(UIImageView, animationImages, setAnimationImages) W_ID(UILabel, attributedText, setAttributedText) W(UILabel, NSInteger, baselineAdjustment, setBaselineAdjustment)
W(UILabel, double, minimumFontSize, setMinimumFontSize) W(UILabel, double, minimumScaleFactor, setMinimumScaleFactor) W_ID(UILabel, shadowColor, setShadowColor)
W(UILabel, CGSize, shadowOffset, setShadowOffset) W_ID(UINavigationBar, compactAppearance, setCompactAppearance)
W_ID(UINavigationBar, scrollEdgeAppearance, setScrollEdgeAppearance) W_ID(UINavigationBar, shadowImage, setShadowImage)
W_ID(UINavigationBar, standardAppearance, setStandardAppearance) W(UINavigationController, BOOL, isToolbarHidden, setToolbarHidden)
W(UIPageControl, NSInteger, currentPage, setCurrentPage) W(UIPageControl, NSInteger, numberOfPages, setNumberOfPages) W_WEAK(UIPickerView, delegate, setDelegate)
W(UIPickerView, BOOL, showsSelectionIndicator, setShowsSelectionIndicator) W(UIScrollView, BOOL, isDirectionalLockEnabled, setDirectionalLockEnabled)
W(UIScrollView, BOOL, isPagingEnabled, setPagingEnabled) W_ID(UIScrollView, refreshControl, setRefreshControl) W(UISearchBar, BOOL, isTranslucent, setTranslucent)
W_ID(UITabBar, standardAppearance, setStandardAppearance) W(UITableView, BOOL, allowsMultipleSelection, setAllowsMultipleSelection)
W(UITableView, BOOL, allowsSelectionDuringEditing, setAllowsSelectionDuringEditing)
W(UITableView, BOOL, cellLayoutMarginsFollowReadableWidth, setCellLayoutMarginsFollowReadableWidth)
W(UITableView, double, estimatedSectionFooterHeight, setEstimatedSectionFooterHeight) W(UITableView, double, estimatedSectionHeaderHeight, setEstimatedSectionHeaderHeight)
W_WEAK(UITableView, prefetchDataSource, setPrefetchDataSource) W_ID(UITableView, sectionIndexColor, setSectionIndexColor)
W(UITableView, UIEdgeInsets, separatorInset, setSeparatorInset) W(UITableViewCell, BOOL, isEditing, setEditing)
W(UITableViewCell, UIEdgeInsets, separatorInset, setSeparatorInset) W(UITextField, NSInteger, clearButtonMode, setClearButtonMode)
W(UITextField, BOOL, clearsOnBeginEditing, setClearsOnBeginEditing) W_ID(UITextField, font, setFont) W(UITextField, double, minimumFontSize, setMinimumFontSize)
W(UITextField, NSInteger, textAlignment, setTextAlignment) W_ID(UITextField, textColor, setTextColor) W(UITextView, NSInteger, dataDetectorTypes, setDataDetectorTypes)
W(UIToolbar, NSInteger, barStyle, setBarStyle) W_ID(UIToolbar, barTintColor, setBarTintColor) W(UIToolbar, BOOL, isTranslucent, setTranslucent)
W(UIView, BOOL, isExclusiveTouch, setExclusiveTouch) W(UIView, BOOL, insetsLayoutMarginsFromSafeArea, setInsetsLayoutMarginsFromSafeArea)
W(UIView, BOOL, preservesSuperviewLayoutMargins, setPreservesSuperviewLayoutMargins)
W(UIViewController, BOOL, automaticallyAdjustsScrollViewInsets, setAutomaticallyAdjustsScrollViewInsets)
W(UIViewController, NSInteger, edgesForExtendedLayout, setEdgesForExtendedLayout)
W(UIViewController, BOOL, extendedLayoutIncludesOpaqueBars, setExtendedLayoutIncludesOpaqueBars)
W(UIViewController, BOOL, hidesBottomBarWhenPushed, setHidesBottomBarWhenPushed) W(UIViewController, BOOL, isModalInPresentation, setModalInPresentation)
W(UIViewController, NSInteger, modalPresentationStyle, setModalPresentationStyle) W(UIViewController, NSInteger, modalTransitionStyle, setModalTransitionStyle)
W(UIViewController, NSInteger, overrideUserInterfaceStyle, setOverrideUserInterfaceStyle) W(UIViewController, CGSize, preferredContentSize, setPreferredContentSize)
W_WEAK(UIViewController, transitioningDelegate, setTransitioningDelegate) W(UIViewController, BOOL, wantsFullScreenLayout, setWantsFullScreenLayout)
W(UIViewPropertyAnimator, BOOL, isInterruptible, setInterruptible) W(UIViewPropertyAnimator, BOOL, isUserInteractionEnabled, setUserInteractionEnabled)
__attribute__((constructor)) static void wrapAll(void) {
	WRAP(CALayer, setAllowsEdgeAntialiasing) WRAP(CALayer, setCornerCurve) WRAP(CALayer, setEdgeAntialiasingMask) WRAP(CALayer, setMagnificationFilter)
	WRAP(CALayer, setMaskedCorners) WRAP(CALayer, setMinificationFilter) WRAP(CALayer, setRasterizationScale) WRAP(CALayer, setShadowColor)
	WRAP(CALayer, setShadowOffset) WRAP(CALayer, setShadowOpacity) WRAP(CALayer, setShadowPath) WRAP(CALayer, setShadowRadius) WRAP(CALayer, setShouldRasterize)
	WRAP(CATransition, setType) WRAP(NSCache, setCountLimit) WRAP(NSCache, setName) WRAP(NSCache, setTotalCostLimit) WRAP(NSDateFormatter, setDefaultDate)
	WRAP(NSDateFormatter, setDoesRelativeDateFormatting) WRAP(NSDateFormatter, setFormatterBehavior) WRAP(NSNumberFormatter, setLenient)
	WRAP(NSURLSessionConfiguration, setDiscretionary) WRAP(NSUserActivity, setEligibleForHandoff) WRAP(NSUserActivity, setEligibleForPrediction)
	WRAP(NSUserActivity, setEligibleForPublicIndexing) WRAP(NSUserActivity, setEligibleForSearch) WRAP(NSXMLParser, setShouldProcessNamespaces)
	WRAP(NSXMLParser, setShouldReportNamespacePrefixes) WRAP(NSXMLParser, setShouldResolveExternalEntities)
	WRAP(UIActivityIndicatorView, setActivityIndicatorViewStyle) WRAP(UIActivityIndicatorView, setHidesWhenStopped)
	WRAP(UIApplication, setNetworkActivityIndicatorVisible) WRAP(UIBezierPath, setFlatness) WRAP(UIBezierPath, setLineCapStyle) WRAP(UIBezierPath, setLineJoinStyle)
	WRAP(UIBezierPath, setMiterLimit) WRAP(UIBezierPath, setUsesEvenOddFillRule) WRAP(UIButton, setAdjustsImageWhenDisabled)
	WRAP(UIButton, setAdjustsImageWhenHighlighted) WRAP(UIButton, setFont) WRAP(UIButton, setShowsTouchWhenHighlighted)
	WRAP(UICollectionView, setAllowsMultipleSelection) WRAP(UICollectionViewCell, setHighlighted) WRAP(UICollectionViewCell, setSelected)
	WRAP(UIControl, setContentHorizontalAlignment) WRAP(UIImageView, setAnimationDuration) WRAP(UIImageView, setAnimationImages) WRAP(UILabel, setAttributedText)
	WRAP(UILabel, setBaselineAdjustment) WRAP(UILabel, setMinimumFontSize) WRAP(UILabel, setMinimumScaleFactor) WRAP(UILabel, setShadowColor)
	WRAP(UILabel, setShadowOffset) WRAP(UINavigationBar, setCompactAppearance) WRAP(UINavigationBar, setScrollEdgeAppearance) WRAP(UINavigationBar, setShadowImage)
	WRAP(UINavigationBar, setStandardAppearance) WRAP(UINavigationController, setToolbarHidden) WRAP(UIPageControl, setCurrentPage)
	WRAP(UIPageControl, setNumberOfPages) WRAP(UIPickerView, setDelegate) WRAP(UIPickerView, setShowsSelectionIndicator)
	WRAP(UIScrollView, setDirectionalLockEnabled) WRAP(UIScrollView, setPagingEnabled) WRAP(UIScrollView, setRefreshControl) WRAP(UISearchBar, setTranslucent)
	WRAP(UITabBar, setStandardAppearance) WRAP(UITableView, setAllowsMultipleSelection) WRAP(UITableView, setAllowsSelectionDuringEditing)
	WRAP(UITableView, setCellLayoutMarginsFollowReadableWidth) WRAP(UITableView, setEstimatedSectionFooterHeight) WRAP(UITableView, setEstimatedSectionHeaderHeight)
	WRAP(UITableView, setPrefetchDataSource) WRAP(UITableView, setSectionIndexColor) WRAP(UITableView, setSeparatorInset) WRAP(UITableViewCell, setEditing)
	WRAP(UITableViewCell, setSeparatorInset) WRAP(UITextField, setClearButtonMode) WRAP(UITextField, setClearsOnBeginEditing) WRAP(UITextField, setFont)
	WRAP(UITextField, setMinimumFontSize) WRAP(UITextField, setTextAlignment) WRAP(UITextField, setTextColor) WRAP(UITextView, setDataDetectorTypes)
	WRAP(UIToolbar, setBarStyle) WRAP(UIToolbar, setBarTintColor) WRAP(UIToolbar, setTranslucent) WRAP(UIView, setExclusiveTouch)
	WRAP(UIView, setInsetsLayoutMarginsFromSafeArea) WRAP(UIView, setPreservesSuperviewLayoutMargins) WRAP(UIViewController, setAutomaticallyAdjustsScrollViewInsets)
	WRAP(UIViewController, setEdgesForExtendedLayout) WRAP(UIViewController, setExtendedLayoutIncludesOpaqueBars) WRAP(UIViewController, setHidesBottomBarWhenPushed)
	WRAP(UIViewController, setModalInPresentation) WRAP(UIViewController, setModalPresentationStyle) WRAP(UIViewController, setModalTransitionStyle)
	WRAP(UIViewController, setOverrideUserInterfaceStyle) WRAP(UIViewController, setPreferredContentSize) WRAP(UIViewController, setTransitioningDelegate)
	WRAP(UIViewController, setWantsFullScreenLayout) WRAP(UIViewPropertyAnimator, setInterruptible) WRAP(UIViewPropertyAnimator, setUserInteractionEnabled)
}

@implementation CAEAGLLayer (IPKept)
P(BOOL, presentsWithTransaction, setPresentsWithTransaction, NO)
@end
@implementation CAEmitterCell (IPKept)
P(CGRect, contentsRect, setContentsRect, CGRectMake(0, 0, 1, 1)) P(BOOL, isEnabled, setEnabled, YES) P_ID(magnificationFilter, setMagnificationFilter, @"linear")
P_ID(minificationFilter, setMinificationFilter, @"linear") P(float, minificationFilterBias, setMinificationFilterBias, 0) P_ID(style, setStyle, nil)
@end
@implementation CAEmitterLayer (IPKept)
P(double, emitterDepth, setEmitterDepth, 0) P(double, emitterZPosition, setEmitterZPosition, 0) P(BOOL, preservesDepth, setPreservesDepth, NO)
@end
@implementation CAGradientLayer (IPKept)
P_ID(type, setType, nil)
@end
@implementation CAKeyframeAnimation (IPKept)
P_ID(biasValues, setBiasValues, nil) P_ID(continuityValues, setContinuityValues, nil) P_ID(tensionValues, setTensionValues, nil)
@end
@implementation CALayer (IPKept)
P_ID(actions, setActions, nil) GET(BOOL, allowsEdgeAntialiasing, allowsEdgeAntialiasing, NO) P(BOOL, allowsGroupOpacity, setAllowsGroupOpacity, YES)
P(double, anchorPointZ, setAnchorPointZ, 0) P_ID(backgroundFilters, setBackgroundFilters, nil) P_ID(compositingFilter, setCompositingFilter, nil)
P(CGRect, contentsCenter, setContentsCenter, CGRectMake(0, 0, 1, 1)) P_ID(contentsFormat, setContentsFormat, @"RGBA8") P_ID(contentsGravity, setContentsGravity, @"resize")
P(CGRect, contentsRect, setContentsRect, CGRectMake(0, 0, 1, 1)) GET_ID(cornerCurve, cornerCurve, @"circular") P(BOOL, isDoubleSided, setDoubleSided, YES)
P(BOOL, drawsAsynchronously, setDrawsAsynchronously, NO) GET(NSInteger, edgeAntialiasingMask, edgeAntialiasingMask, 15) P_ID(filters, setFilters, nil)
P(BOOL, isGeometryFlipped, setGeometryFlipped, NO) GET_ID(magnificationFilter, magnificationFilter, @"linear") P_ID(mask, setMask, nil)
GET(NSInteger, maskedCorners, maskedCorners, 15) GET_ID(minificationFilter, minificationFilter, @"linear") P(float, minificationFilterBias, setMinificationFilterBias, 0)
P_ID(name, setName, nil) GET(double, rasterizationScale, rasterizationScale, 1) GET_ID(shadowColor, shadowColor, nil)
GET(CGSize, shadowOffset, shadowOffset, CGSizeMake(0, -3)) GET(float, shadowOpacity, shadowOpacity, 0) GET_ID(shadowPath, shadowPath, nil)
GET(double, shadowRadius, shadowRadius, 3) GET(BOOL, shouldRasterize, shouldRasterize, NO) P_ID(style, setStyle, nil)
P(CATransform3D, sublayerTransform, setSublayerTransform, IDENTITY) P_ID(sublayers, setSublayers, nil) P(double, zPosition, setZPosition, 0)
@end
@implementation CAPropertyAnimation (IPKept)
P(BOOL, isAdditive, setAdditive, NO) P(BOOL, isCumulative, setCumulative, NO) P_ID(valueFunction, setValueFunction, nil)
@end
@implementation CAReplicatorLayer (IPKept)
P(float, instanceAlphaOffset, setInstanceAlphaOffset, 0) P(float, instanceBlueOffset, setInstanceBlueOffset, 0) P_ID(instanceColor, setInstanceColor, nil)
P(float, instanceGreenOffset, setInstanceGreenOffset, 0) P(float, instanceRedOffset, setInstanceRedOffset, 0)
P(CATransform3D, instanceTransform, setInstanceTransform, IDENTITY) P(BOOL, preservesDepth, setPreservesDepth, NO)
@end
@implementation CAScrollLayer (IPKept)
P_ID(scrollMode, setScrollMode, nil)
@end
@implementation CAShapeLayer (IPKept)
P_ID(fillRule, setFillRule, @"non-zero") P_ID(lineCap, setLineCap, @"butt") P_ID(lineDashPattern, setLineDashPattern, nil) P(double, lineDashPhase, setLineDashPhase, 0)
P_ID(lineJoin, setLineJoin, @"miter") P(double, miterLimit, setMiterLimit, 10) P(double, strokeEnd, setStrokeEnd, 1) P(double, strokeStart, setStrokeStart, 0)
@end
@implementation CATiledLayer (IPKept)
P(NSInteger, levelsOfDetail, setLevelsOfDetail, 1) P(NSInteger, levelsOfDetailBias, setLevelsOfDetailBias, 0) P(CGSize, tileSize, setTileSize, CGSizeMake(256, 256))
@end
@implementation CATransition (IPKept)
P(float, endProgress, setEndProgress, 1) P(float, startProgress, setStartProgress, 0) P_ID(subtype, setSubtype, nil) GET_ID(type, type, @"fade")
@end
@implementation NSBundleResourceRequest (IPKept)
P(double, loadingPriority, setLoadingPriority, 0)
@end
@implementation NSCache (IPKept)
GET(NSInteger, countLimit, countLimit, 0) P_ID(delegate, setDelegate, nil) P(BOOL, evictsObjectsWithDiscardedContent, setEvictsObjectsWithDiscardedContent, YES)
GET_ID(name, name, nil) GET(NSInteger, totalCostLimit, totalCostLimit, 0)
@end
@implementation NSDateComponentsFormatter (IPKept)
P(NSInteger, formattingContext, setFormattingContext, 0) P_ID(referenceDate, setReferenceDate, nil)
@end
@implementation NSDateFormatter (IPKept)
GET_ID(defaultDate, defaultDate, nil) GET(BOOL, doesRelativeDateFormatting, doesRelativeDateFormatting, NO) GET(NSInteger, formatterBehavior, formatterBehavior, 0)
P(NSInteger, formattingContext, setFormattingContext, 0) P(BOOL, generatesCalendarDates, setGeneratesCalendarDates, NO)
P_ID(gregorianStartDate, setGregorianStartDate, nil) P_ID(quarterSymbols, setQuarterSymbols, nil) P_ID(shortQuarterSymbols, setShortQuarterSymbols, nil)
P_ID(shortStandaloneQuarterSymbols, setShortStandaloneQuarterSymbols, nil) P_ID(standaloneQuarterSymbols, setStandaloneQuarterSymbols, nil)
P_ID(twoDigitStartDate, setTwoDigitStartDate, nil) P_ID(veryShortMonthSymbols, setVeryShortMonthSymbols, nil)
P_ID(veryShortStandaloneMonthSymbols, setVeryShortStandaloneMonthSymbols, nil)
@end
@implementation NSFileHandle (IPKept)
P_ID(readabilityHandler, setReadabilityHandler, nil) P_ID(writeabilityHandler, setWriteabilityHandler, nil)
@end
@implementation NSFileManager (IPKept)
P_ID(delegate, setDelegate, nil)
@end
@implementation NSItemProvider (IPKept)
P_ID(previewImageHandler, setPreviewImageHandler, nil) P_ID(suggestedName, setSuggestedName, nil)
@end
@implementation NSKeyedArchiver (IPKept)
P_ID(delegate, setDelegate, nil) P(NSInteger, outputFormat, setOutputFormat, 0)
@end
@implementation NSLayoutConstraint (IPKept)
P(BOOL, shouldBeArchived, setShouldBeArchived, NO)
@end
@implementation NSMutableParagraphStyle (IPKept)
P(BOOL, allowsDefaultTighteningForTruncation, setAllowsDefaultTighteningForTruncation, NO) P(NSInteger, lineBreakStrategy, setLineBreakStrategy, 0)
@end
@implementation NSMutableURLRequest (IPKept)
P_ID(HTTPBodyStream, setHTTPBodyStream, nil) P(BOOL, HTTPShouldHandleCookies, setHTTPShouldHandleCookies, YES)
P(BOOL, HTTPShouldUsePipelining, setHTTPShouldUsePipelining, NO) P(BOOL, allowsCellularAccess, setAllowsCellularAccess, YES)
P(BOOL, allowsConstrainedNetworkAccess, setAllowsConstrainedNetworkAccess, YES) P(BOOL, allowsExpensiveNetworkAccess, setAllowsExpensiveNetworkAccess, YES)
P(BOOL, assumesHTTP3Capable, setAssumesHTTP3Capable, NO) P_ID(mainDocumentURL, setMainDocumentURL, nil) P(NSInteger, networkServiceType, setNetworkServiceType, 0)
@end
@implementation NSNumberFormatter (IPKept)
P(BOOL, alwaysShowsDecimalSeparator, setAlwaysShowsDecimalSeparator, NO) P_ID(attributedStringForNil, setAttributedStringForNil, nil)
P_ID(attributedStringForNotANumber, setAttributedStringForNotANumber, nil) P_ID(attributedStringForZero, setAttributedStringForZero, nil) P_ID(format, setFormat, nil)
P(NSInteger, formattingContext, setFormattingContext, 0) P(BOOL, hasThousandSeparators, setHasThousandSeparators, NO) GET(BOOL, isLenient, isLenient, NO)
P(BOOL, localizesFormat, setLocalizesFormat, YES) P(NSInteger, paddingPosition, setPaddingPosition, 0)
P(BOOL, isPartialStringValidationEnabled, setPartialStringValidationEnabled, NO) P_ID(roundingBehavior, setRoundingBehavior, nil)
P_ID(textAttributesForNegativeInfinity, setTextAttributesForNegativeInfinity, nil) P_ID(textAttributesForNegativeValues, setTextAttributesForNegativeValues, nil)
P_ID(textAttributesForNil, setTextAttributesForNil, nil) P_ID(textAttributesForNotANumber, setTextAttributesForNotANumber, nil)
P_ID(textAttributesForPositiveInfinity, setTextAttributesForPositiveInfinity, nil) P_ID(textAttributesForPositiveValues, setTextAttributesForPositiveValues, nil)
P_ID(textAttributesForZero, setTextAttributesForZero, nil) P_ID(thousandSeparator, setThousandSeparator, nil)
@end
@implementation NSObject (IPKept)
P(CGPoint, accessibilityActivationPoint, setAccessibilityActivationPoint, (CGPoint){}) P_ID(accessibilityAttributedHint, setAccessibilityAttributedHint, nil)
P_ID(accessibilityAttributedLabel, setAccessibilityAttributedLabel, nil) P_ID(accessibilityAttributedUserInputLabels, setAccessibilityAttributedUserInputLabels, nil)
P_ID(accessibilityAttributedValue, setAccessibilityAttributedValue, nil) P_ID(accessibilityCustomActions, setAccessibilityCustomActions, nil)
P_ID(accessibilityDragSourceDescriptors, setAccessibilityDragSourceDescriptors, nil) P_ID(accessibilityDropPointDescriptors, setAccessibilityDropPointDescriptors, nil)
P(BOOL, accessibilityElementsHidden, setAccessibilityElementsHidden, NO) P(CGRect, accessibilityFrame, setAccessibilityFrame, (CGRect){})
P_ID(accessibilityHint, setAccessibilityHint, nil) P_ID(accessibilityLabel, setAccessibilityLabel, nil) P_ID(accessibilityLanguage, setAccessibilityLanguage, nil)
P(NSInteger, accessibilityNavigationStyle, setAccessibilityNavigationStyle, 0) P_ID(accessibilityPath, setAccessibilityPath, nil)
P(BOOL, accessibilityRespondsToUserInteraction, setAccessibilityRespondsToUserInteraction, NO) P(NSInteger, accessibilityTextualContext, setAccessibilityTextualContext, 0)
P(NSInteger, accessibilityTraits, setAccessibilityTraits, 0) P_ID(accessibilityUserInputLabels, setAccessibilityUserInputLabels, nil)
P_ID(accessibilityValue, setAccessibilityValue, nil) P(BOOL, accessibilityViewIsModal, setAccessibilityViewIsModal, NO)
P(BOOL, isAccessibilityElement, setIsAccessibilityElement, NO) P(BOOL, shouldGroupAccessibilityChildren, setShouldGroupAccessibilityChildren, NO)
@end
@implementation NSProgress (IPKept)
P_ID(estimatedTimeRemaining, setEstimatedTimeRemaining, nil) P_ID(fileCompletedCount, setFileCompletedCount, nil) P_ID(fileOperationKind, setFileOperationKind, nil)
P_ID(fileTotalCount, setFileTotalCount, nil) P_ID(fileURL, setFileURL, nil) P_ID(throughput, setThroughput, nil)
@end
@implementation NSScanner (IPKept)
P(BOOL, caseSensitive, setCaseSensitive, NO) P_ID(locale, setLocale, nil)
@end
@implementation NSStringDrawingContext (IPKept)
P(double, minimumTrackingAdjustment, setMinimumTrackingAdjustment, 0)
@end
@implementation NSThread (IPKept)
P_ID(name, setName, nil) P(NSInteger, qualityOfService, setQualityOfService, 0)
@end
@implementation NSTimer (IPKept)
P(double, tolerance, setTolerance, 0)
@end
@implementation NSURLCache (IPKept)
P(NSInteger, diskCapacity, setDiskCapacity, 0) P(NSInteger, memoryCapacity, setMemoryCapacity, 0)
@end
@implementation NSURLSessionConfiguration (IPKept)
P(NSInteger, TLSMaximumSupportedProtocol, setTLSMaximumSupportedProtocol, 0) P(NSInteger, TLSMaximumSupportedProtocolVersion, setTLSMaximumSupportedProtocolVersion, 0)
P(NSInteger, TLSMinimumSupportedProtocol, setTLSMinimumSupportedProtocol, 0) P(NSInteger, TLSMinimumSupportedProtocolVersion, setTLSMinimumSupportedProtocolVersion, 0)
P(BOOL, allowsConstrainedNetworkAccess, setAllowsConstrainedNetworkAccess, YES) P(BOOL, allowsExpensiveNetworkAccess, setAllowsExpensiveNetworkAccess, YES)
P_ID(connectionProxyDictionary, setConnectionProxyDictionary, nil) GET(BOOL, isDiscretionary, isDiscretionary, NO)
P(NSInteger, multipathServiceType, setMultipathServiceType, 0) P_ID(protocolClasses, setProtocolClasses, nil)
P_ID(sharedContainerIdentifier, setSharedContainerIdentifier, nil) P(BOOL, shouldUseExtendedBackgroundIdleMode, setShouldUseExtendedBackgroundIdleMode, NO)
@end
@implementation NSURLSessionTask (IPKept)
P(NSInteger, countOfBytesClientExpectsToReceive, setCountOfBytesClientExpectsToReceive, 0)
P(NSInteger, countOfBytesClientExpectsToSend, setCountOfBytesClientExpectsToSend, 0) P_ID(earliestBeginDate, setEarliestBeginDate, nil)
P(BOOL, prefersIncrementalDelivery, setPrefersIncrementalDelivery, NO)
@end
@implementation NSUndoManager (IPKept)
P_ID(runLoopModes, setRunLoopModes, nil)
@end
@implementation NSUserActivity (IPKept)
GET(BOOL, isEligibleForHandoff, isEligibleForHandoff, NO) GET(BOOL, isEligibleForPrediction, isEligibleForPrediction, NO)
GET(BOOL, isEligibleForPublicIndexing, isEligibleForPublicIndexing, NO) GET(BOOL, isEligibleForSearch, isEligibleForSearch, NO)
P_ID(expirationDate, setExpirationDate, nil) P_ID(keywords, setKeywords, nil) P_ID(persistentIdentifier, setPersistentIdentifier, nil)
P_ID(referrerURL, setReferrerURL, nil) P_ID(requiredUserInfoKeys, setRequiredUserInfoKeys, nil) P(BOOL, supportsContinuationStreams, setSupportsContinuationStreams, NO)
P_ID(targetContentIdentifier, setTargetContentIdentifier, nil)
@end
@implementation NSXMLParser (IPKept)
P_ID(allowedExternalEntityURLs, setAllowedExternalEntityURLs, nil) P(NSInteger, externalEntityResolvingPolicy, setExternalEntityResolvingPolicy, 0)
GET(BOOL, shouldProcessNamespaces, shouldProcessNamespaces, NO) GET(BOOL, shouldReportNamespacePrefixes, shouldReportNamespacePrefixes, NO)
GET(BOOL, shouldResolveExternalEntities, shouldResolveExternalEntities, NO)
@end
@implementation UIActivityIndicatorView (IPKept)
GET(NSInteger, activityIndicatorViewStyle, activityIndicatorViewStyle, 0) P_ID(color, setColor, nil) GET(BOOL, hidesWhenStopped, hidesWhenStopped, YES)
@end
@implementation UIActivityViewController (IPKept)
P_ID(completionHandler, setCompletionHandler, nil)
@end
@implementation UIAlertView (IPKept)
P(NSInteger, alertViewStyle, setAlertViewStyle, 0) P(NSInteger, cancelButtonIndex, setCancelButtonIndex, 0) P_WEAK(delegate, setDelegate) P_ID(message, setMessage, nil)
P_ID(title, setTitle, nil)
@end
@implementation UIApplication (IPKept)
GET(BOOL, isNetworkActivityIndicatorVisible, isNetworkActivityIndicatorVisible, NO) P(BOOL, isProximitySensingEnabled, setProximitySensingEnabled, NO)
P_ID(scheduledLocalNotifications, setScheduledLocalNotifications, nil) P_ID(shortcutItems, setShortcutItems, nil)
@end
@implementation UIBarButtonItem (IPKept)
P_ID(menu, setMenu, nil) P_ID(possibleTitles, setPossibleTitles, nil) P_ID(primaryAction, setPrimaryAction, nil) P(double, width, setWidth, 0)
@end
@implementation UIBezierPath (IPKept)
GET(double, flatness, flatness, 0.6) GET(NSInteger, lineCapStyle, lineCapStyle, 0) GET(NSInteger, lineJoinStyle, lineJoinStyle, 0) GET(double, miterLimit, miterLimit, 10)
GET(BOOL, usesEvenOddFillRule, usesEvenOddFillRule, NO)
@end
@implementation UIButton (IPKept)
GET(BOOL, adjustsImageWhenDisabled, adjustsImageWhenDisabled, YES) GET(BOOL, adjustsImageWhenHighlighted, adjustsImageWhenHighlighted, YES)
P(UIEdgeInsets, contentEdgeInsets, setContentEdgeInsets, (UIEdgeInsets){}) GET_ID(font, font, nil) P(UIEdgeInsets, imageEdgeInsets, setImageEdgeInsets, (UIEdgeInsets){})
P(NSInteger, lineBreakMode, setLineBreakMode, 0) P_ID(menu, setMenu, nil) P(BOOL, isPointerInteractionEnabled, setPointerInteractionEnabled, NO)
P_ID(pointerStyleProvider, setPointerStyleProvider, nil) P(BOOL, reversesTitleShadowWhenHighlighted, setReversesTitleShadowWhenHighlighted, NO)
P(NSInteger, role, setRole, 0) GET(BOOL, showsTouchWhenHighlighted, showsTouchWhenHighlighted, NO) P(UIEdgeInsets, titleEdgeInsets, setTitleEdgeInsets, (UIEdgeInsets){})
P(CGSize, titleShadowOffset, setTitleShadowOffset, (CGSize){})
@end
@implementation UICollectionView (IPKept)
GET(BOOL, allowsMultipleSelection, allowsMultipleSelection, NO) P(BOOL, allowsMultipleSelectionDuringEditing, setAllowsMultipleSelectionDuringEditing, NO)
P(BOOL, allowsSelection, setAllowsSelection, YES) P(BOOL, allowsSelectionDuringEditing, setAllowsSelectionDuringEditing, NO) P_WEAK(dragDelegate, setDragDelegate)
P(BOOL, dragInteractionEnabled, setDragInteractionEnabled, NO) P_WEAK(dropDelegate, setDropDelegate) P(BOOL, isEditing, setEditing, NO)
P_WEAK(prefetchDataSource, setPrefetchDataSource) P(BOOL, isPrefetchingEnabled, setPrefetchingEnabled, YES)
P(BOOL, remembersLastFocusedIndexPath, setRemembersLastFocusedIndexPath, NO) P(NSInteger, reorderingCadence, setReorderingCadence, 0)
P(BOOL, selectionFollowsFocus, setSelectionFollowsFocus, NO)
@end
@implementation UICollectionViewCell (IPKept)
P(BOOL, automaticallyUpdatesBackgroundConfiguration, setAutomaticallyUpdatesBackgroundConfiguration, YES)
P(BOOL, automaticallyUpdatesContentConfiguration, setAutomaticallyUpdatesContentConfiguration, YES) P_ID(backgroundConfiguration, setBackgroundConfiguration, nil)
P_ID(contentConfiguration, setContentConfiguration, nil) GET(BOOL, isHighlighted, isHighlighted, NO) GET(BOOL, isSelected, isSelected, NO)
@end
@implementation UICollectionViewFlowLayout (IPKept)
P(BOOL, sectionFootersPinToVisibleBounds, setSectionFootersPinToVisibleBounds, NO) P(BOOL, sectionHeadersPinToVisibleBounds, setSectionHeadersPinToVisibleBounds, NO)
P(NSInteger, sectionInsetReference, setSectionInsetReference, 0)
@end
@implementation UIControl (IPKept)
GET(NSInteger, contentHorizontalAlignment, contentHorizontalAlignment, 0) P(BOOL, isContextMenuInteractionEnabled, setContextMenuInteractionEnabled, NO)
P(BOOL, showsMenuAsPrimaryAction, setShowsMenuAsPrimaryAction, NO)
@end
@implementation UIGestureRecognizer (IPKept)
P_ID(allowedPressTypes, setAllowedPressTypes, nil) P_ID(allowedTouchTypes, setAllowedTouchTypes, nil) P_ID(name, setName, nil)
P(BOOL, requiresExclusiveTouchType, setRequiresExclusiveTouchType, NO)
@end
@implementation UIImageView (IPKept)
GET(double, animationDuration, animationDuration, 0) GET_ID(animationImages, animationImages, nil) P(NSInteger, animationRepeatCount, setAnimationRepeatCount, 0)
P(BOOL, isHighlighted, setHighlighted, NO) P_ID(highlightedAnimationImages, setHighlightedAnimationImages, nil) P_ID(highlightedImage, setHighlightedImage, nil)
P_ID(preferredSymbolConfiguration, setPreferredSymbolConfiguration, nil)
@end
@implementation UIKeyCommand (IPKept)
P(NSInteger, attributes, setAttributes, 0) P_ID(discoverabilityTitle, setDiscoverabilityTitle, nil) P_ID(image, setImage, nil) P(NSInteger, state, setState, 0)
P_ID(title, setTitle, nil)
@end
@implementation UILabel (IPKept)
P(BOOL, adjustsLetterSpacingToFitWidth, setAdjustsLetterSpacingToFitWidth, NO) P(BOOL, allowsDefaultTighteningForTruncation, setAllowsDefaultTighteningForTruncation, NO)
GET_ID(attributedText, attributedText, nil) GET(NSInteger, baselineAdjustment, baselineAdjustment, 0) P(BOOL, isEnabled, setEnabled, YES)
P(BOOL, isHighlighted, setHighlighted, NO) P_ID(highlightedTextColor, setHighlightedTextColor, nil) P(NSInteger, lineBreakStrategy, setLineBreakStrategy, 0)
GET(double, minimumFontSize, minimumFontSize, 0) GET(double, minimumScaleFactor, minimumScaleFactor, 0) P(double, preferredMaxLayoutWidth, setPreferredMaxLayoutWidth, 0)
GET_ID(shadowColor, shadowColor, nil) GET(CGSize, shadowOffset, shadowOffset, CGSizeMake(0, -1))
@end
@implementation UILongPressGestureRecognizer (IPKept)
P(NSInteger, numberOfTapsRequired, setNumberOfTapsRequired, 0) P(NSInteger, numberOfTouchesRequired, setNumberOfTouchesRequired, 0)
@end
@implementation UIMenuController (IPKept)
P(NSInteger, arrowDirection, setArrowDirection, 0)
@end
@implementation UINavigationBar (IPKept)
P_ID(backIndicatorImage, setBackIndicatorImage, nil) P_ID(backIndicatorTransitionMaskImage, setBackIndicatorTransitionMaskImage, nil)
GET_ID(compactAppearance, compactAppearance, nil) P_WEAK(delegate, setDelegate) P_ID(largeTitleTextAttributes, setLargeTitleTextAttributes, nil)
GET_ID(scrollEdgeAppearance, scrollEdgeAppearance, nil) GET_ID(shadowImage, shadowImage, nil) GET_ID(standardAppearance, standardAppearance, nil)
@end
@implementation UINavigationController (IPKept)
P(BOOL, hidesBarsOnSwipe, setHidesBarsOnSwipe, NO) P(BOOL, hidesBarsOnTap, setHidesBarsOnTap, NO)
P(BOOL, hidesBarsWhenKeyboardAppears, setHidesBarsWhenKeyboardAppears, NO) P(BOOL, hidesBarsWhenVerticallyCompact, setHidesBarsWhenVerticallyCompact, NO)
GET(BOOL, isToolbarHidden, isToolbarHidden, YES)
@end
@implementation UINavigationItem (IPKept)
P(NSInteger, backButtonDisplayMode, setBackButtonDisplayMode, 0) P_ID(backButtonTitle, setBackButtonTitle, nil) P_ID(compactAppearance, setCompactAppearance, nil)
P(BOOL, hidesSearchBarWhenScrolling, setHidesSearchBarWhenScrolling, YES) P(BOOL, leftItemsSupplementBackButton, setLeftItemsSupplementBackButton, NO)
P_ID(scrollEdgeAppearance, setScrollEdgeAppearance, nil) P_ID(searchController, setSearchController, nil) P_ID(standardAppearance, setStandardAppearance, nil)
@end
@implementation UIPageControl (IPKept)
P(BOOL, allowsContinuousInteraction, setAllowsContinuousInteraction, NO) P(NSInteger, backgroundStyle, setBackgroundStyle, 0) GET(NSInteger, currentPage, currentPage, 0)
P_ID(currentPageIndicatorTintColor, setCurrentPageIndicatorTintColor, nil) P(BOOL, defersCurrentPageDisplay, setDefersCurrentPageDisplay, NO)
P(BOOL, hidesForSinglePage, setHidesForSinglePage, NO) GET(NSInteger, numberOfPages, numberOfPages, 0) P_ID(pageIndicatorTintColor, setPageIndicatorTintColor, nil)
P_ID(preferredIndicatorImage, setPreferredIndicatorImage, nil)
@end
@implementation UIPanGestureRecognizer (IPKept)
P(NSInteger, allowedScrollTypesMask, setAllowedScrollTypesMask, 0)
@end
@implementation UIPickerView (IPKept)
P_WEAK(dataSource, setDataSource) GET_WEAK(delegate, delegate) GET(BOOL, showsSelectionIndicator, showsSelectionIndicator, NO)
@end
@implementation UIPopoverPresentationController (IPKept)
P_ID(popoverBackgroundViewClass, setPopoverBackgroundViewClass, nil)
@end
@implementation UIPresentationController (IPKept)
P_ID(overrideTraitCollection, setOverrideTraitCollection, nil)
@end
@implementation UIProgressView (IPKept)
P_ID(observedProgress, setObservedProgress, nil) P_ID(progressImage, setProgressImage, nil) P(NSInteger, progressViewStyle, setProgressViewStyle, 0)
P_ID(trackImage, setTrackImage, nil)
@end
@implementation UIResponder (IPKept)
P_ID(userActivity, setUserActivity, nil)
@end
@implementation UIScene (IPKept)
P_ID(activationConditions, setActivationConditions, nil)
@end
@implementation UIScrollView (IPKept)
P(BOOL, automaticallyAdjustsScrollIndicatorInsets, setAutomaticallyAdjustsScrollIndicatorInsets, YES) P(BOOL, bouncesZoom, setBouncesZoom, YES)
GET(BOOL, isDirectionalLockEnabled, isDirectionalLockEnabled, NO) P(UIEdgeInsets, horizontalScrollIndicatorInsets, setHorizontalScrollIndicatorInsets, (UIEdgeInsets){})
P(NSInteger, indexDisplayMode, setIndexDisplayMode, 0) GET(BOOL, isPagingEnabled, isPagingEnabled, NO) GET_ID(refreshControl, refreshControl, nil)
P(UIEdgeInsets, verticalScrollIndicatorInsets, setVerticalScrollIndicatorInsets, (UIEdgeInsets){})
@end
@implementation UISearchBar (IPKept)
P_ID(scopeBarBackgroundImage, setScopeBarBackgroundImage, nil)
P(UIOffset, searchFieldBackgroundPositionAdjustment, setSearchFieldBackgroundPositionAdjustment, (UIOffset){})
P(BOOL, isSearchResultsButtonSelected, setSearchResultsButtonSelected, NO) P(UIOffset, searchTextPositionAdjustment, setSearchTextPositionAdjustment, (UIOffset){})
P(BOOL, showsBookmarkButton, setShowsBookmarkButton, NO) P(BOOL, showsSearchResultsButton, setShowsSearchResultsButton, NO) GET(BOOL, isTranslucent, isTranslucent, YES)
@end
@implementation UISegmentedControl (IPKept)
P(BOOL, apportionsSegmentWidthsByContent, setApportionsSegmentWidthsByContent, NO) P(BOOL, isMomentary, setMomentary, NO)
P(NSInteger, segmentedControlStyle, setSegmentedControlStyle, 0) P_ID(selectedSegmentTintColor, setSelectedSegmentTintColor, nil)
@end
@implementation UISlider (IPKept)
P_ID(maximumValueImage, setMaximumValueImage, nil) P_ID(minimumValueImage, setMinimumValueImage, nil)
@end
@implementation UIStackView (IPKept)
P(BOOL, isBaselineRelativeArrangement, setBaselineRelativeArrangement, NO)
@end
@implementation UIStepper (IPKept)
P(BOOL, autorepeat, setAutorepeat, YES) P(BOOL, isContinuous, setContinuous, YES) P(BOOL, wraps, setWraps, NO)
@end
@implementation UISwipeGestureRecognizer (IPKept)
P(NSInteger, numberOfTouchesRequired, setNumberOfTouchesRequired, 0)
@end
@implementation UISwitch (IPKept)
P_ID(offImage, setOffImage, nil) P_ID(onImage, setOnImage, nil) P(NSInteger, preferredStyle, setPreferredStyle, 0) P_ID(title, setTitle, nil)
@end
@implementation UITabBar (IPKept)
P_ID(backgroundImage, setBackgroundImage, nil) P(NSInteger, barStyle, setBarStyle, 0) P_WEAK(delegate, setDelegate) P(NSInteger, itemPositioning, setItemPositioning, 0)
P(double, itemSpacing, setItemSpacing, 0) P(double, itemWidth, setItemWidth, 0) P_ID(items, setItems, nil) P_ID(selectedImageTintColor, setSelectedImageTintColor, nil)
P_WEAK(selectedItem, setSelectedItem) P_ID(selectionIndicatorImage, setSelectionIndicatorImage, nil) P_ID(shadowImage, setShadowImage, nil)
GET_ID(standardAppearance, standardAppearance, nil)
@end
@implementation UITabBarController (IPKept)
P_ID(customizableViewControllers, setCustomizableViewControllers, nil)
@end
@implementation UITableView (IPKept)
GET(BOOL, allowsMultipleSelection, allowsMultipleSelection, NO) P(BOOL, allowsMultipleSelectionDuringEditing, setAllowsMultipleSelectionDuringEditing, NO)
GET(BOOL, allowsSelectionDuringEditing, allowsSelectionDuringEditing, NO) GET(BOOL, cellLayoutMarginsFollowReadableWidth, cellLayoutMarginsFollowReadableWidth, NO)
P_WEAK(dragDelegate, setDragDelegate) P(BOOL, dragInteractionEnabled, setDragInteractionEnabled, NO) P_WEAK(dropDelegate, setDropDelegate)
GET(double, estimatedSectionFooterHeight, estimatedSectionFooterHeight, -1) GET(double, estimatedSectionHeaderHeight, estimatedSectionHeaderHeight, -1)
P(BOOL, insetsContentViewsToSafeArea, setInsetsContentViewsToSafeArea, YES) GET_WEAK(prefetchDataSource, prefetchDataSource)
P(BOOL, remembersLastFocusedIndexPath, setRemembersLastFocusedIndexPath, NO) P_ID(sectionIndexBackgroundColor, setSectionIndexBackgroundColor, nil)
GET_ID(sectionIndexColor, sectionIndexColor, nil) P(NSInteger, sectionIndexMinimumDisplayRowCount, setSectionIndexMinimumDisplayRowCount, 0)
P_ID(sectionIndexTrackingBackgroundColor, setSectionIndexTrackingBackgroundColor, nil) P(BOOL, selectionFollowsFocus, setSelectionFollowsFocus, NO)
P_ID(separatorEffect, setSeparatorEffect, nil) GET(UIEdgeInsets, separatorInset, separatorInset, (UIEdgeInsets){0, 15, 0, 0})
P(NSInteger, separatorInsetReference, setSeparatorInsetReference, 0)
@end
@implementation UITableViewCell (IPKept)
P(NSInteger, accessoryAction, setAccessoryAction, 0) P(BOOL, automaticallyUpdatesBackgroundConfiguration, setAutomaticallyUpdatesBackgroundConfiguration, YES)
P(BOOL, automaticallyUpdatesContentConfiguration, setAutomaticallyUpdatesContentConfiguration, YES) P_ID(backgroundConfiguration, setBackgroundConfiguration, nil)
P_ID(contentConfiguration, setContentConfiguration, nil) P(NSInteger, editAction, setEditAction, 0) GET(BOOL, isEditing, isEditing, NO)
P(NSInteger, editingAccessoryType, setEditingAccessoryType, 0) P_ID(editingAccessoryView, setEditingAccessoryView, nil) P(NSInteger, focusStyle, setFocusStyle, 0)
P_ID(font, setFont, nil) P(BOOL, hidesAccessoryWhenEditing, setHidesAccessoryWhenEditing, NO) P_ID(image, setImage, nil)
P(NSInteger, indentationLevel, setIndentationLevel, 0) P(double, indentationWidth, setIndentationWidth, 10) P(NSInteger, lineBreakMode, setLineBreakMode, 0)
P_ID(multipleSelectionBackgroundView, setMultipleSelectionBackgroundView, nil) P_ID(selectedImage, setSelectedImage, nil)
P_ID(selectedTextColor, setSelectedTextColor, nil) GET(UIEdgeInsets, separatorInset, separatorInset, (UIEdgeInsets){0, 15, 0, 0})
P(BOOL, shouldIndentWhileEditing, setShouldIndentWhileEditing, YES) P_ID(target, setTarget, nil) P_ID(text, setText, nil) P(NSInteger, textAlignment, setTextAlignment, 0)
P_ID(textColor, setTextColor, nil) P(BOOL, userInteractionEnabledWhileDragging, setUserInteractionEnabledWhileDragging, NO)
@end
@implementation UITapGestureRecognizer (IPKept)
P(NSInteger, buttonMaskRequired, setButtonMaskRequired, 0)
@end
@implementation UITextField (IPKept)
P(BOOL, adjustsFontSizeToFitWidth, setAdjustsFontSizeToFitWidth, NO) P(BOOL, allowsEditingTextAttributes, setAllowsEditingTextAttributes, NO)
P_ID(attributedPlaceholder, setAttributedPlaceholder, nil) P_ID(attributedText, setAttributedText, nil) P_ID(background, setBackground, nil)
GET(NSInteger, clearButtonMode, clearButtonMode, 0) GET(BOOL, clearsOnBeginEditing, clearsOnBeginEditing, NO) P(BOOL, clearsOnInsertion, setClearsOnInsertion, NO)
P_ID(defaultTextAttributes, setDefaultTextAttributes, nil) P_ID(disabledBackground, setDisabledBackground, nil) GET_ID(font, font, nil) P_ID(leftView, setLeftView, nil)
P(NSInteger, leftViewMode, setLeftViewMode, 0) GET(double, minimumFontSize, minimumFontSize, 0) P_ID(rightView, setRightView, nil)
P(NSInteger, rightViewMode, setRightViewMode, 0) GET(NSInteger, textAlignment, textAlignment, 0) GET_ID(textColor, textColor, nil)
P_ID(typingAttributes, setTypingAttributes, nil)
@end
// How UITextView lays out its text. Only the values are kept.
@implementation NSTextContainer
P(CGSize, size, setSize, (CGSize){1e7, 1e7}) P(double, lineFragmentPadding, setLineFragmentPadding, 5) P(NSInteger, maximumNumberOfLines, setMaximumNumberOfLines, 0)
P(NSInteger, lineBreakMode, setLineBreakMode, 0) P(BOOL, widthTracksTextView, setWidthTracksTextView, NO) P(BOOL, heightTracksTextView, setHeightTracksTextView, NO)
P_COPY(exclusionPaths, setExclusionPaths, @[]) P_WEAK(layoutManager, setLayoutManager)
- (instancetype)initWithSize:(CGSize)s { if ((self = [super init])) [self setSize:s]; return self; }
@end
@implementation UITextView (IPKept)
- (NSTextContainer *)textContainer {
    NSTextContainer *c = objc_getAssociatedObject(self, KEY(textContainer));
    if (!c) { c = [[NSTextContainer alloc] initWithSize:self.bounds.size]; [c setWidthTracksTextView:YES]; objc_setAssociatedObject(self, KEY(textContainer), c, 1); }
    return c;
}
P(BOOL, allowsEditingTextAttributes, setAllowsEditingTextAttributes, NO) P_ID(attributedText, setAttributedText, nil) P(BOOL, clearsOnInsertion, setClearsOnInsertion, NO)
GET(NSInteger, dataDetectorTypes, dataDetectorTypes, 0) P_ID(linkTextAttributes, setLinkTextAttributes, nil) P(BOOL, isSelectable, setSelectable, YES)
P(NSRange, selectedRange, setSelectedRange, (NSRange){}) P(UIEdgeInsets, textContainerInset, setTextContainerInset, (UIEdgeInsets){8, 0, 8, 0})
P_ID(typingAttributes, setTypingAttributes, nil) P(BOOL, usesStandardTextScaling, setUsesStandardTextScaling, NO)
@end
@implementation UIToolbar (IPKept)
GET(NSInteger, barStyle, barStyle, 0) GET_ID(barTintColor, barTintColor, nil) P_ID(compactAppearance, setCompactAppearance, nil) P_WEAK(delegate, setDelegate)
P_ID(standardAppearance, setStandardAppearance, nil) GET(BOOL, isTranslucent, isTranslucent, YES)
@end
@implementation UIView (IPKept)
P(CGRect, contentStretch, setContentStretch, CGRectMake(0, 0, 1, 1)) GET(BOOL, isExclusiveTouch, isExclusiveTouch, NO)
P_ID(focusGroupIdentifier, setFocusGroupIdentifier, nil) GET(BOOL, insetsLayoutMarginsFromSafeArea, insetsLayoutMarginsFromSafeArea, YES) P_ID(maskView, setMaskView, nil)
P(NSInteger, overrideUserInterfaceStyle, setOverrideUserInterfaceStyle, 0) GET(BOOL, preservesSuperviewLayoutMargins, preservesSuperviewLayoutMargins, NO)
P_ID(restorationIdentifier, setRestorationIdentifier, nil) P(NSInteger, semanticContentAttribute, setSemanticContentAttribute, 0)
P(NSInteger, tintAdjustmentMode, setTintAdjustmentMode, 0) P(CATransform3D, transform3D, setTransform3D, IDENTITY)
@end
@implementation UIViewController (IPKept)
GET(BOOL, automaticallyAdjustsScrollViewInsets, automaticallyAdjustsScrollViewInsets, YES) P(BOOL, definesPresentationContext, setDefinesPresentationContext, NO)
GET(NSInteger, edgesForExtendedLayout, edgesForExtendedLayout, 15) GET(BOOL, extendedLayoutIncludesOpaqueBars, extendedLayoutIncludesOpaqueBars, NO)
GET(BOOL, hidesBottomBarWhenPushed, hidesBottomBarWhenPushed, NO) GET(BOOL, isModalInPresentation, isModalInPresentation, NO)
P(BOOL, modalPresentationCapturesStatusBarAppearance, setModalPresentationCapturesStatusBarAppearance, NO)
GET(NSInteger, modalPresentationStyle, modalPresentationStyle, 1) GET(NSInteger, modalTransitionStyle, modalTransitionStyle, 0)
GET(NSInteger, overrideUserInterfaceStyle, overrideUserInterfaceStyle, 0) GET(CGSize, preferredContentSize, preferredContentSize, (CGSize){})
P(BOOL, providesPresentationContextTransitionStyle, setProvidesPresentationContextTransitionStyle, NO) P_ID(restorationClass, setRestorationClass, nil)
P_ID(restorationIdentifier, setRestorationIdentifier, nil) P(BOOL, restoresFocusAfterTransition, setRestoresFocusAfterTransition, NO)
GET_WEAK(transitioningDelegate, transitioningDelegate) P(BOOL, viewRespectsSystemMinimumLayoutMargins, setViewRespectsSystemMinimumLayoutMargins, YES)
GET(BOOL, wantsFullScreenLayout, wantsFullScreenLayout, NO)
@end
@implementation UIViewPropertyAnimator (IPKept)
GET(BOOL, isInterruptible, isInterruptible, YES) P(BOOL, isManualHitTestingEnabled, setManualHitTestingEnabled, NO)
GET(BOOL, isUserInteractionEnabled, isUserInteractionEnabled, YES)
@end
@implementation UIWindow (IPKept)
P(BOOL, canResizeToFitContent, setCanResizeToFitContent, NO)
@end

// === Some with a meaning ===
@interface CALayer (IPAffine)
- (CGAffineTransform)affineTransform; - (void)setAffineTransform:(CGAffineTransform)t;
@end
/// Only the flat part of a transform has an effect.
@implementation CALayer (IPTransform)
- (void)setTransform:(CATransform3D)t { store(self, KEY(transform), &t, sizeof t); [self setAffineTransform:(CGAffineTransform){t.m[0], t.m[1], t.m[4], t.m[5], t.m[12], t.m[13]}]; }
- (CATransform3D)transform { CGAffineTransform a = [self affineTransform]; CATransform3D *p = stored(self, KEY(transform)), t = p ? *p : IDENTITY; t.m[0] = a.a; t.m[1] = a.b; t.m[4] = a.c; t.m[5] = a.d; t.m[12] = a.tx; t.m[13] = a.ty; return t; }
@end
