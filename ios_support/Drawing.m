/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Fonts, colors, images and layers with content of their own.
#import "internal.h"
#define STYLE(name) NSString *const UIFontTextStyle##name = @"UICTFontTextStyle" #name;
STYLE(LargeTitle) STYLE(Title1) STYLE(Title2) STYLE(Title3) STYLE(Headline) STYLE(Subheadline) STYLE(Body) STYLE(Callout) STYLE(Footnote) STYLE(Caption1) STYLE(Caption2)
const CGFloat UIFontWeightUltraLight = -0.8, UIFontWeightThin = -0.6, UIFontWeightLight = -0.4, UIFontWeightRegular = 0, UIFontWeightMedium = 0.23, UIFontWeightSemibold = 0.3, UIFontWeightBold = 0.4, UIFontWeightHeavy = 0.56, UIFontWeightBlack = 0.62;
@implementation UIFont (Modern)
+ (UIFont *)systemFontOfSize:(CGFloat)s weight:(CGFloat)w { return w >= 0.29 ? [self boldSystemFontOfSize:s] : [self systemFontOfSize:s]; }
+ (UIFont *)monospacedDigitSystemFontOfSize:(CGFloat)s weight:(CGFloat)w { return [self systemFontOfSize:s weight:w]; }
+ (UIFont *)monospacedSystemFontOfSize:(CGFloat)s weight:(CGFloat)w { return [self fontWithName:@"Courier" size:s] ?: [self systemFontOfSize:s weight:w]; }
+ (UIFont *)preferredFontForTextStyle:(NSString *)s {
    struct { __unsafe_unretained NSString *name; CGFloat size; } t[] = {{UIFontTextStyleLargeTitle, 34}, {UIFontTextStyleTitle1, 28}, {UIFontTextStyleTitle2, 22}, {UIFontTextStyleTitle3, 20}, {UIFontTextStyleHeadline, -17}, {UIFontTextStyleSubheadline, 15}, {UIFontTextStyleBody, 17}, {UIFontTextStyleCallout, 16}, {UIFontTextStyleFootnote, 13}, {UIFontTextStyleCaption1, 12}, {UIFontTextStyleCaption2, 11}};
    for (int i = 0; i < 11; i++) if ([s isEqualToString:t[i].name]) return t[i].size < 0 ? [self boldSystemFontOfSize:-t[i].size] : [self systemFontOfSize:t[i].size]; return [self systemFontOfSize:17];
}
- (UIFont *)fontWithSize:(CGFloat)s { return [UIFont systemFontOfSize:s]; }
@end
#define COLOR(name, r, g, b, a) + (UIColor *)name { static UIColor *c; if (!c) c = [UIColor colorWithRed:r / 255.0 green:g / 255.0 blue:b / 255.0 alpha:a]; return c; }
@implementation UIColor (Modern)
COLOR(systemBackgroundColor, 255, 255, 255, 1) COLOR(secondarySystemBackgroundColor, 242, 242, 247, 1) COLOR(tertiarySystemBackgroundColor, 255, 255, 255, 1) COLOR(systemGroupedBackgroundColor, 242, 242, 247, 1) COLOR(secondarySystemGroupedBackgroundColor, 255, 255, 255, 1) COLOR(tertiarySystemGroupedBackgroundColor, 242, 242, 247, 1)
COLOR(labelColor, 0, 0, 0, 1) COLOR(secondaryLabelColor, 60, 60, 67, 0.6) COLOR(tertiaryLabelColor, 60, 60, 67, 0.3) COLOR(quaternaryLabelColor, 60, 60, 67, 0.18) COLOR(placeholderTextColor, 60, 60, 67, 0.3) COLOR(separatorColor, 60, 60, 67, 0.29) COLOR(opaqueSeparatorColor, 198, 198, 200, 1) COLOR(linkColor, 0, 122, 255, 1)
COLOR(systemFillColor, 120, 120, 128, 0.2) COLOR(secondarySystemFillColor, 120, 120, 128, 0.16) COLOR(tertiarySystemFillColor, 118, 118, 128, 0.12) COLOR(quaternarySystemFillColor, 116, 116, 128, 0.08) COLOR(darkTextColor, 0, 0, 0, 1) COLOR(lightTextColor, 255, 255, 255, 0.6)
COLOR(systemBlueColor, 0, 122, 255, 1) COLOR(systemRedColor, 255, 59, 48, 1) COLOR(systemGreenColor, 52, 199, 89, 1) COLOR(systemOrangeColor, 255, 149, 0, 1) COLOR(systemYellowColor, 255, 204, 0, 1) COLOR(systemPinkColor, 255, 45, 85, 1) COLOR(systemPurpleColor, 175, 82, 222, 1) COLOR(systemTealColor, 48, 176, 199, 1) COLOR(systemIndigoColor, 88, 86, 214, 1) COLOR(systemBrownColor, 162, 132, 94, 1) COLOR(systemMintColor, 0, 199, 190, 1) COLOR(systemCyanColor, 50, 173, 230, 1) COLOR(tintColor, 0, 122, 255, 1)
COLOR(systemGrayColor, 142, 142, 147, 1) COLOR(systemGray2Color, 174, 174, 178, 1) COLOR(systemGray3Color, 199, 199, 204, 1) COLOR(systemGray4Color, 209, 209, 214, 1) COLOR(systemGray5Color, 229, 229, 234, 1) COLOR(systemGray6Color, 242, 242, 247, 1)
+ (UIColor *)colorWithDynamicProvider:(UIColor * (^)(id))p { return p(nil) ?: [self blackColor]; }
- (UIColor *)initWithDynamicProvider:(UIColor * (^)(id))p { return p(nil) ?: [UIColor blackColor]; }
- (UIColor *)resolvedColorWithTraitCollection:(id)t { return self; }
@end
@implementation UIImage (Modern)
+ (UIImage *)systemImageNamed:(NSString *)n { static BOOL told; if (!told) { told = YES; NSLog(@"SF Symbols aren't available, so some icons will be missing"); } return nil; }
- (UIImage *)imageWithRenderingMode:(NSInteger)m { return self; } - (UIImage *)imageWithTintColor:(id)c { return self; } - (UIImage *)imageWithConfiguration:(id)c { return self; }
@end

extern CGFloat *CGColorGetComponents(id); static void rgba(id color, CGFloat *out) { UIColor *c = [NSClassFromString(@"UIColor") performSelector:@selector(colorWithCGColor:) withObject:color]; [c getRed:&out[0] green:&out[1] blue:&out[2] alpha:&out[3]]; }
@implementation CAGradientLayer
- (instancetype)init { if ((self = [super init])) { _startPoint = CGPointMake(0.5, 0); _endPoint = CGPointMake(0.5, 1); self.needsDisplayOnBoundsChange = YES; } return self; }
- (void)setColors:(NSArray *)c { _colors = [c copy]; [self setNeedsDisplay]; } - (void)setLocations:(NSArray *)l { _locations = [l copy]; [self setNeedsDisplay]; } - (void)setStartPoint:(CGPoint)p { _startPoint = p; [self setNeedsDisplay]; } - (void)setEndPoint:(CGPoint)p { _endPoint = p; [self setNeedsDisplay]; }
- (void)drawInContext:(CGContextRef)c {
    CGSize s = self.bounds.size; NSUInteger n = _colors.count; if (!n || s.width <= 0 || s.height <= 0) return; CGFloat *colors = malloc(n * 4 * sizeof *colors); for (NSUInteger i = 0; i < n; i++) rgba(_colors[i], colors + i * 4);
    double dx = _endPoint.x - _startPoint.x, dy = _endPoint.y - _startPoint.y, len = dx * dx + dy * dy; if (len == 0) len = 1; BOOL vertical = fabs(dx) < 0.001, horizontal = fabs(dy) < 0.001;
    double step_x = vertical ? s.width : horizontal ? 0.5 : MAX(1, s.width / 128), step_y = horizontal ? s.height : vertical ? 0.5 : MAX(1, s.height / 128);
    for (double y = 0; y < s.height; y += step_y) for (double x = 0; x < s.width; x += step_x) {
        double t = (((x + step_x / 2) / s.width - _startPoint.x) * dx + ((y + step_y / 2) / s.height - _startPoint.y) * dy) / len; t = MAX(0, MIN(1, t));
        NSUInteger i = 0; double a = 0, b = 1; for (; i + 1 < n; i++) { a = _locations.count > i ? [_locations[i] doubleValue] : (double)i / (n - 1); b = _locations.count > i + 1 ? [_locations[i + 1] doubleValue] : (double)(i + 1) / (n - 1); if (t <= b) break; } if (i + 1 >= n) { i = n > 1 ? n - 2 : 0; }
        double f = n > 1 ? MAX(0, MIN(1, b > a ? (t - a) / (b - a) : 1)) : 0; CGFloat *p = colors + i * 4, *q = n > 1 ? p + 4 : p;
        CGContextSetRGBFillColor(c, p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, p[2] + (q[2] - p[2]) * f, p[3] + (q[3] - p[3]) * f); CGContextFillRect(c, CGRectMake(x, y, step_x + 0.01, step_y + 0.01));
    }
    free(colors);
}
@end
CGRect CGPathGetBoundingBox(id);
@implementation CAShapeLayer { BOOL _fitted; }
- (instancetype)init { if ((self = [super init])) { _lineWidth = 1; _fillColor = [UIColor blackColor].CGColor; self.needsDisplayOnBoundsChange = YES; } return self; }
- (void)setPath:(id)p { _path = p; [self setNeedsDisplay]; [self _fit]; }
// Apps often don't bother giving these a size, because Core Animation doesn't
// clip the shape.
- (void)_fit { CGRect b = self.bounds; if (!_path || (b.size.width > 0 && b.size.height > 0 && !_fitted)) return; _fitted = YES; CGRect r = CGPathGetBoundingBox(_path); b.size = CGSizeMake(MAX(1, ceil(r.origin.x + r.size.width + _lineWidth)), MAX(1, ceil(r.origin.y + r.size.height + _lineWidth))); CGPoint o = self.frame.origin; self.bounds = b; self.frame = CGRectMake(o.x, o.y, b.size.width, b.size.height); } - (void)setFillColor:(id)c { _fillColor = c; [self setNeedsDisplay]; } - (void)setStrokeColor:(id)c { _strokeColor = c; [self setNeedsDisplay]; } - (void)setLineWidth:(CGFloat)w { _lineWidth = w; [self setNeedsDisplay]; }
- (void)drawInContext:(CGContextRef)c { if (!_path) return; if (_fillColor) { CGContextAddPath(c, _path); CGContextSetFillColorWithColor(c, _fillColor); CGContextFillPath(c); } if (_strokeColor && _lineWidth > 0) { CGContextAddPath(c, _path); CGContextSetStrokeColorWithColor(c, _strokeColor); CGContextSetLineWidth(c, _lineWidth); CGContextStrokePath(c); } }
@end
