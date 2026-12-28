/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// GLKit: a view and a view controller for OpenGL ES, loading textures, a
// replacement for the fixed-function pipeline, and maths.
#import "internal.h"
#import "ipain_gl.h"

@interface UIView (IPScale)
@property CGFloat contentScaleFactor;
@end
@interface NSObject (IPCancel)
+ (void)cancelPreviousPerformRequestsWithTarget:(id)t selector:(SEL)s object:(id)o;
@end
@interface UIViewController (IPCoder)
- (instancetype)initWithCoder:(id)c;
@end
@interface UIImage (IPLoad)
- (instancetype)initWithContentsOfFile:(NSString *)p; - (instancetype)initWithData:(NSData *)d;
@end
extern struct dispatch_queue_s _dispatch_main_q;
@implementation GLKView { GLuint _framebuffer, _color, _depth, _msFramebuffer, _msColor; CGSize _size; BOOL _inDisplay; }
+ (Class)layerClass { return [CAEAGLLayer class]; }
- (void)_ip_setUp { self.opaque = YES; self.enableSetNeedsDisplay = YES; self.contentScaleFactor = [UIScreen mainScreen].scale; }
- (instancetype)initWithFrame:(CGRect)f { return [self initWithFrame:f context:nil]; }
- (instancetype)initWithFrame:(CGRect)f context:(EAGLContext *)c { if ((self = [super initWithFrame:f])) { [self _ip_setUp]; _context = c; } return self; }
- (instancetype)initWithCoder:(id)c { if ((self = [super initWithCoder:c])) [self _ip_setUp]; return self; }
- (void)dealloc { [self deleteDrawable]; }
- (void)setContext:(EAGLContext *)c { if (c == _context) return; [self deleteDrawable]; _context = c; [self setNeedsDisplay]; }
- (NSInteger)drawableWidth { return _size.width; }
- (NSInteger)drawableHeight { return _size.height; }
- (void)deleteDrawable {
	if (!_framebuffer) return;
	EAGLContext *old = [EAGLContext currentContext]; [EAGLContext setCurrentContext:_context];
	glDeleteFramebuffers(1, &_framebuffer); glDeleteRenderbuffers(1, &_color); if (_depth) glDeleteRenderbuffers(1, &_depth);
	if (_msFramebuffer) { glDeleteFramebuffers(1, &_msFramebuffer); glDeleteRenderbuffers(1, &_msColor); }
	_framebuffer = _color = _depth = _msFramebuffer = _msColor = 0; _size = CGSizeMake(0, 0);
	[EAGLContext setCurrentContext:old == _context ? _context : old];
}
- (void)bindDrawable {
	if (!_context) return;
	[EAGLContext setCurrentContext:_context];
	CGSize s = self.bounds.size; CGFloat scale = self.contentScaleFactor; s.width = floor(s.width * scale); s.height = floor(s.height * scale);
	if (_framebuffer && (s.width != _size.width || s.height != _size.height)) [self deleteDrawable];
	[EAGLContext setCurrentContext:_context];
	if (!_framebuffer && s.width >= 1 && s.height >= 1) {
		_size = s;
		CAEAGLLayer *layer = (CAEAGLLayer *)self.layer;
		layer.drawableProperties = @{kEAGLDrawablePropertyRetainedBacking: @NO, kEAGLDrawablePropertyColorFormat: _drawableColorFormat == 1 ? kEAGLColorFormatRGB565 : _drawableColorFormat == 2 ? kEAGLColorFormatSRGBA8 : kEAGLColorFormatRGBA8};
		glGenFramebuffers(1, &_framebuffer); glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer);
		glGenRenderbuffers(1, &_color); glBindRenderbuffer(GL_RENDERBUFFER, _color);
		[_context renderbufferStorage:GL_RENDERBUFFER fromDrawable:layer];
		glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, _color);
		int samples = _drawableMultisample ? 4 : 0;
		if (samples) {
			glGenFramebuffers(1, &_msFramebuffer); glBindFramebuffer(GL_FRAMEBUFFER, _msFramebuffer);
			glGenRenderbuffers(1, &_msColor); glBindRenderbuffer(GL_RENDERBUFFER, _msColor);
			glRenderbufferStorageMultisampleAPPLE(GL_RENDERBUFFER, samples, 0x8058, s.width, s.height);
			glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, _msColor);
		}
		if (_drawableDepthFormat || _drawableStencilFormat) {
			glGenRenderbuffers(1, &_depth); glBindRenderbuffer(GL_RENDERBUFFER, _depth);
			GLenum format = _drawableStencilFormat ? 0x88F0 : _drawableDepthFormat == 1 ? 0x81A5 : 0x81A6;
			if (samples) glRenderbufferStorageMultisampleAPPLE(GL_RENDERBUFFER, samples, format, s.width, s.height); else glRenderbufferStorage(GL_RENDERBUFFER, format, s.width, s.height);
			glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, _depth);
			if (_drawableStencilFormat) glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, _depth);
		}
		glBindRenderbuffer(GL_RENDERBUFFER, _color);
	}
	glBindFramebuffer(GL_FRAMEBUFFER, _msFramebuffer ?: _framebuffer); glViewport(0, 0, _size.width, _size.height);
}
- (void)setNeedsDisplay { [super setNeedsDisplay]; if (_enableSetNeedsDisplay && self.window) { [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(display) object:nil]; [self performSelector:@selector(display) withObject:nil afterDelay:0]; } }
- (void)didMoveToWindow { [super didMoveToWindow]; [self setNeedsDisplay]; }
- (void)layoutSubviews { [super layoutSubviews]; [self setNeedsDisplay]; }
- (void)display {
	if (_inDisplay || !_context) return;
	_inDisplay = YES; [self bindDrawable];
	if (_framebuffer) {
		id<GLKViewDelegate> delegate = _delegate;
		if (delegate) [delegate glkView:self drawInRect:self.bounds]; else [self drawRect:self.bounds];
		[EAGLContext setCurrentContext:_context];
		if (_msFramebuffer) { glBindFramebuffer(0x8CA8, _msFramebuffer); glBindFramebuffer(0x8CA9, _framebuffer); glResolveMultisampleFramebufferAPPLE(); glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer); }
		glBindRenderbuffer(GL_RENDERBUFFER, _color); [_context presentRenderbuffer:GL_RENDERBUFFER];
	}
	_inDisplay = NO;
}
// UIKit mustn't do any drawing of its own.
- (void)displayLayer:(CALayer *)l {}
- (void)drawRect:(CGRect)r {}
- (UIImage *)snapshot { return nil; }
@end

@interface GLKViewController (IPInternal)
- (void)_ip_tick:(CADisplayLink *)link;
@end
@interface _IPGLKTicker : NSObject { @public __weak GLKViewController *_controller; }
@end
@implementation _IPGLKTicker
- (void)tick:(id)link { [_controller _ip_tick:link]; }
@end
@implementation GLKViewController { CADisplayLink *_link; NSTimeInterval _firstTime, _lastResume, _lastUpdate, _lastDraw, _now; BOOL _visible; }
- (void)_ip_setUp { _preferredFramesPerSecond = 30; _pauseOnWillResignActive = _resumeOnDidBecomeActive = YES; }
- (instancetype)initWithNibName:(NSString *)n bundle:(NSBundle *)b { if ((self = [super initWithNibName:n bundle:b])) [self _ip_setUp]; return self; }
- (instancetype)initWithCoder:(id)c { if ((self = [super initWithCoder:c])) [self _ip_setUp]; return self; }
- (void)dealloc { [_link invalidate]; }
- (void)loadView { [super loadView]; if (![self.view isKindOfClass:[GLKView class]]) { GLKView *v = [[GLKView alloc] initWithFrame:self.view.frame]; v.delegate = (id)self; self.view = v; } }
- (void)viewDidLoad { [super viewDidLoad]; GLKView *v = (GLKView *)self.view; if ([v isKindOfClass:[GLKView class]]) { v.enableSetNeedsDisplay = NO; if (!v.delegate) v.delegate = (id)self; } }
- (void)viewWillAppear:(BOOL)a { [super viewWillAppear:a]; _visible = YES; [self _ip_start]; }
- (void)viewDidDisappear:(BOOL)a { [super viewDidDisappear:a]; _visible = NO; [_link invalidate]; _link = nil; }
- (void)_ip_start {
	[_link invalidate]; _link = nil; if (!_visible) return;
	_IPGLKTicker *t = [_IPGLKTicker new]; t->_controller = self;
	_link = [CADisplayLink displayLinkWithTarget:t selector:@selector(tick:)]; _link.preferredFramesPerSecond = _preferredFramesPerSecond; [_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes];
}
- (void)setPreferredFramesPerSecond:(NSInteger)f { _preferredFramesPerSecond = f; _link.preferredFramesPerSecond = f; }
- (NSInteger)framesPerSecond { return _preferredFramesPerSecond ?: 60; }
- (void)setPaused:(BOOL)p { if (_paused && !p) _lastResume = _lastUpdate = _lastDraw = 0; _paused = p; }
- (NSTimeInterval)timeSinceFirstResume { return _firstTime ? _now - _firstTime : 0; }
- (NSTimeInterval)timeSinceLastResume { return _lastResume ? _now - _lastResume : 0; }
- (NSTimeInterval)timeSinceLastUpdate { return _lastUpdate ? _now - _lastUpdate : 0; }
- (NSTimeInterval)timeSinceLastDraw { return _lastDraw ? _now - _lastDraw : 0; }
- (void)_ip_tick:(CADisplayLink *)link {
	 if (_paused) return;
	_now = link.timestamp; if (!_firstTime) _firstTime = _now; if (!_lastResume) _lastResume = _now;
	id<GLKViewControllerDelegate> delegate = _delegate;
	if (delegate) [delegate glkViewControllerUpdate:self]; else if ([self respondsToSelector:@selector(update)]) [self performSelector:@selector(update)];
	_lastUpdate = _now; _framesDisplayed++;
	if ([self.view isKindOfClass:[GLKView class]]) [(GLKView *)self.view display];
	_lastDraw = _now;
}
- (void)glkView:(GLKView *)v drawInRect:(CGRect)r {}
@end

// === Textures ===
NSString *const GLKTextureLoaderApplyPremultiplication = @"GLKTextureLoaderApplyPremultiplication", *const GLKTextureLoaderGenerateMipmaps = @"GLKTextureLoaderGenerateMipmaps", *const GLKTextureLoaderOriginBottomLeft = @"GLKTextureLoaderOriginBottomLeft", *const GLKTextureLoaderSRGB = @"GLKTextureLoaderSRGB", *const GLKTextureLoaderGrayscaleAsAlpha = @"GLKTextureLoaderGrayscaleAsAlpha", *const GLKTextureLoaderErrorDomain = @"GLKTextureLoaderErrorDomain", *const GLKTextureLoaderErrorKey = @"GLKTextureLoaderErrorKey", *const GLKTextureLoaderGLErrorKey = @"GLKTextureLoaderGLErrorKey";
typedef struct CGColorSpace *CGColorSpaceRef; CGColorSpaceRef CGColorSpaceCreateDeviceRGB(void); void CGColorSpaceRelease(CGColorSpaceRef);
CGContextRef CGBitmapContextCreate(void *, size_t, size_t, size_t, size_t, CGColorSpaceRef, uint32_t); void CGContextRelease(CGContextRef); void CGContextDrawImage(CGContextRef, CGRect, CGImageRef); size_t CGImageGetWidth(CGImageRef); size_t CGImageGetHeight(CGImageRef); uint32_t CGImageGetAlphaInfo(CGImageRef);
void CGContextTranslateCTM(CGContextRef, CGFloat, CGFloat); void CGContextScaleCTM(CGContextRef, CGFloat, CGFloat);
@implementation GLKTextureInfo { @public GLuint _name; GLenum _target; GLuint _width, _height, _depth, _arrayLength, _mimapLevelCount; int _alphaState; int _textureOrigin; BOOL _containsMipmaps; }
- (GLuint)name { return _name; } - (GLenum)target { return _target; } - (GLuint)width { return _width; } - (GLuint)height { return _height; } - (GLuint)depth { return _depth; } - (GLuint)arrayLength { return _arrayLength; } - (GLuint)mimapLevelCount { return _mimapLevelCount; } - (int)alphaState { return _alphaState; } - (int)textureOrigin { return _textureOrigin; } - (BOOL)containsMipmaps { return _containsMipmaps; }
@end
static BOOL option(NSDictionary *o, NSString *k) { return [[o objectForKey:k] boolValue]; }
/// Pixels in the order that OpenGL wants them, with the first row first.
static uint8_t *pixels_of(CGImageRef image, size_t w, size_t h, NSDictionary *options) {
	uint8_t *pixels = calloc(w * h, 4); CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
	CGContextRef c = CGBitmapContextCreate(pixels, w, h, 8, w * 4, space, 1);
	if (option(options, GLKTextureLoaderOriginBottomLeft)) { CGContextTranslateCTM(c, 0, h); CGContextScaleCTM(c, 1, -1); }
	CGContextDrawImage(c, CGRectMake(0, 0, w, h), image); CGContextRelease(c); CGColorSpaceRelease(space);
	if (!option(options, GLKTextureLoaderApplyPremultiplication)) for (size_t i = 0; i < w * h; i++) { uint8_t *p = pixels + i * 4; if (p[3] && p[3] != 255) for (int k = 0; k < 3; k++) { int v = (p[k] * 255 + p[3] / 2) / p[3]; p[k] = v > 255 ? 255 : v; } }
	return pixels;
}
@implementation GLKTextureLoader { EAGLContext *_context; }
- (instancetype)initWithSharegroup:(EAGLSharegroup *)g { if ((self = [super init])) _context = [[EAGLContext alloc] initWithAPI:2 sharegroup:g]; return self; }
+ (GLKTextureInfo *)_ip_fail:(NSError **)e { if (e) *e = [NSError errorWithDomain:GLKTextureLoaderErrorDomain code:0 userInfo:nil]; return nil; }
+ (GLKTextureInfo *)textureWithCGImage:(CGImageRef)image options:(NSDictionary *)options error:(NSError **)e {
	if (e) *e = nil;
	if (!image) return [self _ip_fail:e];
	size_t w = CGImageGetWidth(image), h = CGImageGetHeight(image);
	GLKTextureInfo *t = [GLKTextureInfo new]; t->_target = GL_TEXTURE_2D; t->_width = w; t->_height = h; t->_depth = 1; t->_mimapLevelCount = 1;
	uint32_t alpha = CGImageGetAlphaInfo(image); t->_alphaState = alpha == 0 || alpha > 4 ? 0 : option(options, GLKTextureLoaderApplyPremultiplication) ? 2 : 1;
	t->_textureOrigin = option(options, GLKTextureLoaderOriginBottomLeft) ? 2 : 1;
	uint8_t *pixels = pixels_of(image, w, h, options);
	glGenTextures(1, &t->_name); glBindTexture(GL_TEXTURE_2D, t->_name);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
	glPixelStorei(0x0CF5, 4); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels); free(pixels);
	if (option(options, GLKTextureLoaderGenerateMipmaps)) { glGenerateMipmap(GL_TEXTURE_2D); t->_containsMipmaps = YES; for (size_t s = MAX(w, h); s > 1; s /= 2) t->_mimapLevelCount++; }
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, t->_containsMipmaps ? 0x2703 : GL_LINEAR);
	return t;
}
+ (GLKTextureInfo *)textureWithContentsOfFile:(NSString *)p options:(NSDictionary *)o error:(NSError **)e { return [self textureWithCGImage:[[UIImage alloc] initWithContentsOfFile:p].CGImage options:o error:e]; }
+ (GLKTextureInfo *)textureWithContentsOfURL:(NSURL *)u options:(NSDictionary *)o error:(NSError **)e { return [self textureWithContentsOfFile:u.path options:o error:e]; }
+ (GLKTextureInfo *)textureWithContentsOfData:(NSData *)d options:(NSDictionary *)o error:(NSError **)e { return [self textureWithCGImage:[[UIImage alloc] initWithData:d].CGImage options:o error:e]; }
+ (GLKTextureInfo *)textureWithName:(NSString *)n scaleFactor:(CGFloat)s bundle:(NSBundle *)b options:(NSDictionary *)o error:(NSError **)e { return [self textureWithCGImage:[UIImage imageNamed:n].CGImage options:o error:e]; }
+ (GLKTextureInfo *)cubeMapWithContentsOfFiles:(NSArray *)paths options:(NSDictionary *)options error:(NSError **)e {
	if (e) *e = nil;
	if (paths.count != 6) return [self _ip_fail:e];
	GLKTextureInfo *t = [GLKTextureInfo new]; t->_target = 0x8513; t->_depth = 1; t->_mimapLevelCount = 1; t->_textureOrigin = 1;
	glGenTextures(1, &t->_name); glBindTexture(0x8513, t->_name);
	for (int i = 0; i < 6; i++) {
		id p = paths[i]; UIImage *image = [[UIImage alloc] initWithContentsOfFile:[p isKindOfClass:[NSURL class]] ? [(NSURL *)p path] : p];
		if (!image) return [self _ip_fail:e];
		size_t w = CGImageGetWidth(image.CGImage), h = CGImageGetHeight(image.CGImage); t->_width = w; t->_height = h;
		uint8_t *pixels = pixels_of(image.CGImage, w, h, options); glTexImage2D(0x8515 + i, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels); free(pixels);
	}
	BOOL mipmaps = option(options, GLKTextureLoaderGenerateMipmaps); if (mipmaps) { glGenerateMipmap(0x8513); t->_containsMipmaps = YES; }
	glTexParameteri(0x8513, GL_TEXTURE_MIN_FILTER, mipmaps ? 0x2703 : GL_LINEAR); glTexParameteri(0x8513, GL_TEXTURE_MAG_FILTER, GL_LINEAR); glTexParameteri(0x8513, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE); glTexParameteri(0x8513, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
	return t;
}
- (void)_ip_do:(GLKTextureInfo *(^)(NSError **))work done:(void (^)(GLKTextureInfo *, NSError *))done {
	EAGLContext *old = [EAGLContext currentContext]; [EAGLContext setCurrentContext:_context];
	NSError *e = nil; GLKTextureInfo *t = work(&e); glFlush(); [EAGLContext setCurrentContext:old];
	dispatch_async(MAINQ, ^{ done(t, e); });
}
- (void)textureWithContentsOfFile:(NSString *)p options:(NSDictionary *)o queue:(id)q completionHandler:(void (^)(GLKTextureInfo *, NSError *))h { [self _ip_do:^(NSError **e) { return [GLKTextureLoader textureWithContentsOfFile:p options:o error:e]; } done:h]; }
- (void)textureWithContentsOfURL:(NSURL *)p options:(NSDictionary *)o queue:(id)q completionHandler:(void (^)(GLKTextureInfo *, NSError *))h { [self _ip_do:^(NSError **e) { return [GLKTextureLoader textureWithContentsOfURL:p options:o error:e]; } done:h]; }
- (void)textureWithContentsOfData:(NSData *)p options:(NSDictionary *)o queue:(id)q completionHandler:(void (^)(GLKTextureInfo *, NSError *))h { [self _ip_do:^(NSError **e) { return [GLKTextureLoader textureWithContentsOfData:p options:o error:e]; } done:h]; }
- (void)textureWithCGImage:(CGImageRef)p options:(NSDictionary *)o queue:(id)q completionHandler:(void (^)(GLKTextureInfo *, NSError *))h { [self _ip_do:^(NSError **e) { return [GLKTextureLoader textureWithCGImage:p options:o error:e]; } done:h]; }
@end

// === Maths ===
const GLKMatrix4 GLKMatrix4Identity = {{1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}};
const GLKMatrix3 GLKMatrix3Identity = {{1, 0, 0, 0, 1, 0, 0, 0, 1}};
const GLKQuaternion GLKQuaternionIdentity = {{0, 0, 0, 1}};
GLKMatrix4 GLKMatrix4Invert(GLKMatrix4 matrix, _Bool *ok) {
	// Gauss-Jordan elimination
	double a[4][8]; for (int r = 0; r < 4; r++) for (int c = 0; c < 8; c++) a[r][c] = c < 4 ? matrix.m[c * 4 + r] : c - 4 == r;
	for (int i = 0; i < 4; i++) {
		int p = i; for (int r = i + 1; r < 4; r++) if (fabs(a[r][i]) > fabs(a[p][i])) p = r;
		if (a[p][i] == 0) { if (ok) *ok = NO; return GLKMatrix4Identity; }
		for (int c = 0; c < 8; c++) { double t = a[i][c]; a[i][c] = a[p][c]; a[p][c] = t; }
		double d = a[i][i]; for (int c = 0; c < 8; c++) a[i][c] /= d;
		for (int r = 0; r < 4; r++) if (r != i) { double f = a[r][i]; for (int c = 0; c < 8; c++) a[r][c] -= f * a[i][c]; }
	}
	GLKMatrix4 res; for (int r = 0; r < 4; r++) for (int c = 0; c < 4; c++) res.m[c * 4 + r] = a[r][c + 4];
	if (ok) *ok = YES; return res;
}
GLKMatrix4 GLKMatrix4InvertAndTranspose(GLKMatrix4 m, _Bool *ok) { GLKMatrix4 i = GLKMatrix4Invert(m, ok), r; for (int a = 0; a < 4; a++) for (int b = 0; b < 4; b++) r.m[a * 4 + b] = i.m[b * 4 + a]; return r; }
GLKMatrix3 GLKMatrix3Invert(GLKMatrix3 m, _Bool *ok) {
	GLKMatrix4 l = {{m.m[0], m.m[1], m.m[2], 0, m.m[3], m.m[4], m.m[5], 0, m.m[6], m.m[7], m.m[8], 0, 0, 0, 0, 1}}; l = GLKMatrix4Invert(l, ok);
	return (GLKMatrix3){{l.m[0], l.m[1], l.m[2], l.m[4], l.m[5], l.m[6], l.m[8], l.m[9], l.m[10]}};
}
GLKMatrix3 GLKMatrix3InvertAndTranspose(GLKMatrix3 m, _Bool *ok) { GLKMatrix3 i = GLKMatrix3Invert(m, ok); return (GLKMatrix3){{i.m[0], i.m[3], i.m[6], i.m[1], i.m[4], i.m[7], i.m[2], i.m[5], i.m[8]}}; }
float acosf(float); double atan2(double, double);
GLKQuaternion GLKQuaternionMakeWithMatrix3(GLKMatrix3 a) {
	const float *m = a.m; double t = m[0] + m[4] + m[8]; GLKQuaternion q;
	if (t > 0) { double s = sqrt(t + 1) * 2; q = (GLKQuaternion){{(m[5] - m[7]) / s, (m[6] - m[2]) / s, (m[1] - m[3]) / s, s / 4}}; }
	else if (m[0] > m[4] && m[0] > m[8]) { double s = sqrt(1.0 + m[0] - m[4] - m[8]) * 2; q = (GLKQuaternion){{s / 4, (m[3] + m[1]) / s, (m[6] + m[2]) / s, (m[5] - m[7]) / s}}; }
	else if (m[4] > m[8]) { double s = sqrt(1.0 + m[4] - m[0] - m[8]) * 2; q = (GLKQuaternion){{(m[3] + m[1]) / s, s / 4, (m[7] + m[5]) / s, (m[6] - m[2]) / s}}; }
	else { double s = sqrt(1.0 + m[8] - m[0] - m[4]) * 2; q = (GLKQuaternion){{(m[6] + m[2]) / s, (m[7] + m[5]) / s, s / 4, (m[1] - m[3]) / s}}; }
	return q;
}
GLKQuaternion GLKQuaternionMakeWithMatrix4(GLKMatrix4 m) { return GLKQuaternionMakeWithMatrix3((GLKMatrix3){{m.m[0], m.m[1], m.m[2], m.m[4], m.m[5], m.m[6], m.m[8], m.m[9], m.m[10]}}); }
float GLKQuaternionAngle(GLKQuaternion q) { return 2 * atan2(sqrt(q.q[0] * q.q[0] + q.q[1] * q.q[1] + q.q[2] * q.q[2]), q.q[3]); }
GLKVector3 GLKQuaternionAxis(GLKQuaternion q) { float l = sqrt(q.q[0] * q.q[0] + q.q[1] * q.q[1] + q.q[2] * q.q[2]); return l > 0 ? (GLKVector3){{q.q[0] / l, q.q[1] / l, q.q[2] / l}} : (GLKVector3){{0, 0, 0}}; }
GLKQuaternion GLKQuaternionSlerp(GLKQuaternion a, GLKQuaternion b, float t) {
	float d = 0; for (int i = 0; i < 4; i++) d += a.q[i] * b.q[i];
	float sign = d < 0 ? -1 : 1; d *= sign; float x = 1 - t, y = t;
	if (d < 0.9995f) { double angle = acosf(d), s = sin(angle); x = sin(x * angle) / s; y = sin(y * angle) / s; }
	GLKQuaternion r; float l = 0; for (int i = 0; i < 4; i++) { r.q[i] = a.q[i] * x + b.q[i] * y * sign; l += r.q[i] * r.q[i]; } l = sqrt(l); for (int i = 0; i < 4; i++) r.q[i] /= l; return r;
}
static void rotate(const float *q, float *v) { float x = 2 * (q[1] * v[2] - q[2] * v[1]), y = 2 * (q[2] * v[0] - q[0] * v[2]), z = 2 * (q[0] * v[1] - q[1] * v[0]); v[0] += q[3] * x + q[1] * z - q[2] * y; v[1] += q[3] * y + q[2] * x - q[0] * z; v[2] += q[3] * z + q[0] * y - q[1] * x; }
GLKVector3 GLKQuaternionRotateVector3(GLKQuaternion q, GLKVector3 v) { rotate(q.q, v.v); return v; }
GLKVector4 GLKQuaternionRotateVector4(GLKQuaternion q, GLKVector4 v) { rotate(q.q, v.v); return v; }
void GLKQuaternionRotateVector3Array(GLKQuaternion q, GLKVector3 *v, size_t n) { for (size_t i = 0; i < n; i++) rotate(q.q, v[i].v); }
void GLKQuaternionRotateVector4Array(GLKQuaternion q, GLKVector4 *v, size_t n) { for (size_t i = 0; i < n; i++) rotate(q.q, v[i].v); }
static GLKMatrix4 times(GLKMatrix4 a, GLKMatrix4 b) { GLKMatrix4 r; for (int c = 0; c < 4; c++) for (int i = 0; i < 4; i++) { float s = 0; for (int k = 0; k < 4; k++) s += a.m[k * 4 + i] * b.m[c * 4 + k]; r.m[c * 4 + i] = s; } return r; }
static void apply(GLKMatrix4 m, const float *v, float *r) { for (int i = 0; i < 4; i++) r[i] = m.m[i] * v[0] + m.m[4 + i] * v[1] + m.m[8 + i] * v[2] + m.m[12 + i] * v[3]; }
GLKVector3 GLKMathProject(GLKVector3 o, GLKMatrix4 model, GLKMatrix4 projection, int *viewport) { float a[4] = {o.v[0], o.v[1], o.v[2], 1}, b[4]; apply(times(projection, model), a, b); return (GLKVector3){{viewport[0] + viewport[2] * (b[0] / b[3] + 1) / 2, viewport[1] + viewport[3] * (b[1] / b[3] + 1) / 2, (b[2] / b[3] + 1) / 2}}; }
GLKVector3 GLKMathUnproject(GLKVector3 w, GLKMatrix4 model, GLKMatrix4 projection, int *viewport, _Bool *ok) { float a[4] = {(w.v[0] - viewport[0]) / viewport[2] * 2 - 1, (w.v[1] - viewport[1]) / viewport[3] * 2 - 1, w.v[2] * 2 - 1, 1}, b[4]; apply(GLKMatrix4Invert(times(projection, model), ok), a, b); return (GLKVector3){{b[0] / b[3], b[1] / b[3], b[2] / b[3]}}; }
static NSString *numbers(const float *f, int n) { NSMutableString *s = [NSMutableString string]; for (int i = 0; i < n; i++) [s appendFormat:i ? @", %f" : @"{%f", f[i]]; [s appendString:@"}"]; return s; }
NSString *NSStringFromGLKMatrix4(GLKMatrix4 m) { return numbers(m.m, 16); } NSString *NSStringFromGLKMatrix3(GLKMatrix3 m) { return numbers(m.m, 9); } NSString *NSStringFromGLKVector2(GLKVector2 v) { return numbers(v.v, 2); } NSString *NSStringFromGLKVector3(GLKVector3 v) { return numbers(v.v, 3); } NSString *NSStringFromGLKVector4(GLKVector4 v) { return numbers(v.v, 4); } NSString *NSStringFromGLKQuaternion(GLKQuaternion v) { return numbers(v.q, 4); }

// === Effects ===
@implementation GLKEffectProperty
@end
@implementation GLKEffectPropertyTransform
- (instancetype)init { if ((self = [super init])) _modelviewMatrix = _projectionMatrix = GLKMatrix4Identity; return self; }
- (GLKMatrix3)normalMatrix { GLKMatrix4 m = _modelviewMatrix; return GLKMatrix3InvertAndTranspose((GLKMatrix3){{m.m[0], m.m[1], m.m[2], m.m[4], m.m[5], m.m[6], m.m[8], m.m[9], m.m[10]}}, NULL); }
@end
@implementation GLKEffectPropertyTexture
- (instancetype)init { if ((self = [super init])) { _enabled = YES; _target = GL_TEXTURE_2D; } return self; }
@end
@implementation GLKEffectPropertyLight
- (instancetype)init { if ((self = [super init])) { _enabled = NO; _position = (GLKVector4){{0, 0, 1, 0}}; _ambientColor = (GLKVector4){{0, 0, 0, 1}}; _diffuseColor = _specularColor = (GLKVector4){{1, 1, 1, 1}}; _spotCutoff = 180; _constantAttenuation = 1; _transform = [GLKEffectPropertyTransform new]; } return self; }
@end
@implementation GLKEffectPropertyMaterial
- (instancetype)init { if ((self = [super init])) { _ambientColor = (GLKVector4){{0.2, 0.2, 0.2, 1}}; _diffuseColor = (GLKVector4){{0.8, 0.8, 0.8, 1}}; _specularColor = _emissiveColor = (GLKVector4){{0, 0, 0, 1}}; } return self; }
@end
@implementation GLKEffectPropertyFog
- (instancetype)init { if ((self = [super init])) { _mode = 0x0800; _density = 1; _end = 1; } return self; }
@end
static const char vertexSource[] =
"attribute vec4 position; attribute vec3 normal; attribute vec4 color; attribute vec2 uv0, uv1; uniform mat4 modelview, projection; uniform mat3 normalMatrix; uniform bool useConstant, colorMaterial; uniform vec4 constant, ambient, emissive, diffuse, specular; uniform float shininess; uniform bool lights[3]; uniform vec4 lightPosition[3], lightAmbient[3], lightDiffuse[3], lightSpecular[3]; uniform vec3 attenuation[3]; varying vec4 c; varying vec2 t0, t1; varying float distance;\n"
"void main() {\n"
"	vec4 p = modelview * position; gl_Position = projection * p; t0 = uv0; t1 = uv1; distance = abs(p.z); c = useConstant ? constant : color;\n"
"	if (lights[0] || lights[1] || lights[2]) {\n"
"		vec4 d = colorMaterial ? c : diffuse, a = colorMaterial ? c : ambient; vec3 n = normalize(normalMatrix * normal); vec3 sum = emissive.rgb + a.rgb * ambientModel_PLACE;\n"
"		for (int i = 0; i < 3; i++) if (lights[i]) {\n"
"			vec3 l = lightPosition[i].xyz - p.xyz * lightPosition[i].w; float r = length(l); l /= r; float f = lightPosition[i].w == 0.0 ? 1.0 : 1.0 / (attenuation[i].x + attenuation[i].y * r + attenuation[i].z * r * r);\n"
"			sum += f * a.rgb * lightAmbient[i].rgb + f * max(dot(n, l), 0.0) * d.rgb * lightDiffuse[i].rgb;\n"
"			if (dot(n, l) > 0.0 && specular.rgb != vec3(0.0)) sum += f * pow(max(dot(n, normalize(l - normalize(p.xyz))), 0.0), max(shininess, 0.0001)) * specular.rgb * lightSpecular[i].rgb;\n"
"		}\n"
"		c = vec4(min(sum, 1.0), d.a);\n"
"	}\n"
"}\n";
static const char fragmentSource[] =
"precision highp float; varying vec4 c; varying vec2 t0, t1; varying float distance; uniform sampler2D s0, s1; uniform int mode0, mode1, fogMode; uniform vec4 fogColor; uniform vec3 fog;\n"
"vec4 mixTexture(vec4 a, vec4 t, int mode) { return mode == 0 ? t : mode == 1 ? a * t : mode == 2 ? vec4(mix(a.rgb, t.rgb, t.a), a.a) : a; }\n"
"void main() {\n"
"	vec4 o = c; if (mode0 >= 0) o = mixTexture(o, texture2D(s0, t0), mode0); if (mode1 >= 0) o = mixTexture(o, texture2D(s1, t1), mode1);\n"
"	if (fogMode >= 0) { float f = fogMode == 0 ? exp(-fog.x * distance) : fogMode == 1 ? exp(-fog.x * fog.x * distance * distance) : (fog.z - distance) / (fog.z - fog.y); o.rgb = mix(fogColor.rgb, o.rgb, clamp(f, 0.0, 1.0)); }\n"
"	gl_FragColor = o;\n"
"}\n";
@implementation GLKBaseEffect { GLuint _program; __weak EAGLContext *_context; }
- (instancetype)init {
	if ((self = [super init])) {
		_transform = [GLKEffectPropertyTransform new]; _light0 = [GLKEffectPropertyLight new]; _light1 = [GLKEffectPropertyLight new]; _light2 = [GLKEffectPropertyLight new]; _material = [GLKEffectPropertyMaterial new]; _fog = [GLKEffectPropertyFog new];
		_texture2d0 = [GLKEffectPropertyTexture new]; _texture2d1 = [GLKEffectPropertyTexture new]; _constantColor = (GLKVector4){{1, 1, 1, 1}}; _lightModelAmbientColor = (GLKVector4){{0.2, 0.2, 0.2, 1}}; _useConstantColor = YES;
	}
	return self;
}
- (void)dealloc { if (_program && _context && [EAGLContext currentContext] == _context) glDeleteProgram(_program); }
static GLuint shader(GLenum type, NSString *source) { const char *s = source.UTF8String; GLuint r = glCreateShader(type); glShaderSource(r, 1, &s, NULL); glCompileShader(r); int ok; glGetShaderiv(r, 0x8B81, &ok); if (!ok) { char log[500]; glGetShaderInfoLog(r, 500, NULL, log); NSLog(@"GLKBaseEffect: %s", log); } return r; }
#define U(name) glGetUniformLocation(_program, #name)
- (void)prepareToDraw {
	if (!_program) {
		_context = [EAGLContext currentContext]; _program = glCreateProgram();
		NSString *v = [[NSString stringWithUTF8String:vertexSource] stringByReplacingOccurrencesOfString:@"ambientModel_PLACE" withString:@"ambientModel"];
		glAttachShader(_program, shader(0x8B31, [@"uniform vec3 ambientModel;" stringByAppendingString:v])); glAttachShader(_program, shader(0x8B30, [NSString stringWithUTF8String:fragmentSource]));
		const char *names[] = {"position", "normal", "color", "uv0", "uv1"}; for (int i = 0; i < 5; i++) glBindAttribLocation(_program, i, names[i]);
		glLinkProgram(_program);
	}
	glUseProgram(_program);
	GLKMatrix4 m = _transform.modelviewMatrix, p = _transform.projectionMatrix; GLKMatrix3 n = _transform.normalMatrix;
	glUniformMatrix4fv(U(modelview), 1, 0, m.m); glUniformMatrix4fv(U(projection), 1, 0, p.m); glUniformMatrix3fv(U(normalMatrix), 1, 0, n.m);
	glUniform1i(U(useConstant), _useConstantColor); glUniform1i(U(colorMaterial), _colorMaterialEnabled); glUniform4fv(U(constant), 1, _constantColor.v); glUniform3fv(U(ambientModel), 1, _lightModelAmbientColor.v);
	GLKVector4 a = _material.ambientColor, d = _material.diffuseColor, s = _material.specularColor, e = _material.emissiveColor;
	glUniform4fv(U(ambient), 1, a.v); glUniform4fv(U(diffuse), 1, d.v); glUniform4fv(U(specular), 1, s.v); glUniform4fv(U(emissive), 1, e.v); glUniform1f(U(shininess), _material.shininess);
	GLKEffectPropertyLight *lights[] = {_light0, _light1, _light2}; int on[3]; float position[12], values[3][12], attenuation[9];
	for (int i = 0; i < 3; i++) {
		GLKEffectPropertyLight *l = lights[i]; on[i] = l.enabled; GLKVector4 lp = l.position, c[3] = {l.ambientColor, l.diffuseColor, l.specularColor}; memcpy(position + i * 4, lp.v, 16);
		for (int k = 0; k < 3; k++) memcpy(values[k] + i * 4, c[k].v, 16);
		attenuation[i * 3] = l.constantAttenuation; attenuation[i * 3 + 1] = l.linearAttenuation; attenuation[i * 3 + 2] = l.quadraticAttenuation;
	}
	glUniform1iv(U(lights), 3, on); glUniform4fv(U(lightPosition), 3, position); glUniform4fv(U(lightAmbient), 3, values[0]); glUniform4fv(U(lightDiffuse), 3, values[1]); glUniform4fv(U(lightSpecular), 3, values[2]); glUniform3fv(U(attenuation), 3, attenuation);
	GLKEffectPropertyTexture *textures[] = {_texture2d0, _texture2d1};
	for (int i = 0; i < 2; i++) {
		GLKEffectPropertyTexture *t = textures[i]; BOOL used = t.enabled && t.name; glUniform1i(i ? U(s1) : U(s0), i); glUniform1i(i ? U(mode1) : U(mode0), used ? t.envMode : -1);
		if (used) { glActiveTexture(0x84C0 + i); glBindTexture(GL_TEXTURE_2D, t.name); }
	}
	glActiveTexture(0x84C0);
	GLKVector4 fog = _fog.color; glUniform1i(U(fogMode), !_fog.enabled ? -1 : _fog.mode == 0x0800 ? 0 : _fog.mode == 0x0801 ? 1 : 2); glUniform4fv(U(fogColor), 1, fog.v); glUniform3f(U(fog), _fog.density, _fog.start, _fog.end);
}
@end
