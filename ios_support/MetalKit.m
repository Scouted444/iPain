/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// MetalKit
#import "internal.h"
#import "ipain_metal.h"

@interface MTKView (IPInternal)
- (void)_ip_tick;
@end
/// The display link holds on to its target, so that can't be the view itself.
@interface _IPTicker : NSObject { @public __weak MTKView *_view; }
@end
@implementation _IPTicker
- (void)tick:(id)link { [_view _ip_tick]; }
@end

@implementation MTKView { CADisplayLink *_link; id<CAMetalDrawable> _drawable; id<MTLTexture> _depth, _multisample; CGSize _reported; BOOL _needsDisplay; }
+ (Class)layerClass { return [CAMetalLayer class]; }
- (void)_ip_setUp {
	_colorPixelFormat = MTLPixelFormatBGRA8Unorm; _sampleCount = 1; _clearColor.alpha = 1; _clearDepth = 1; _preferredFramesPerSecond = 60; _autoResizeDrawable = _framebufferOnly = YES;
	self.layer.contentsScale = [UIScreen mainScreen].scale;
}
- (instancetype)initWithFrame:(CGRect)f { return [self initWithFrame:f device:nil]; }
- (instancetype)initWithFrame:(CGRect)f device:(id<MTLDevice>)d { if ((self = [super initWithFrame:f])) { [self _ip_setUp]; self.device = d; } return self; }
- (instancetype)initWithCoder:(id)c { if ((self = [super initWithCoder:c])) [self _ip_setUp]; return self; }
- (void)dealloc { [_link invalidate]; }
- (CAMetalLayer *)metalLayer { return (CAMetalLayer *)self.layer; }
- (id)preferredDevice { return MTLCreateSystemDefaultDevice(); }
- (void)setDevice:(id<MTLDevice>)d { _device = d; [self metalLayer].device = d; }
- (void)setColorPixelFormat:(NSUInteger)f { _colorPixelFormat = f; [self metalLayer].pixelFormat = f; _multisample = nil; }
- (void)setDepthStencilPixelFormat:(NSUInteger)f { _depthStencilPixelFormat = f; _depth = nil; }
- (void)setSampleCount:(NSUInteger)c { _sampleCount = MAX(c, 1ul); _depth = nil; _multisample = nil; }
- (CGSize)drawableSize { return [self metalLayer].drawableSize; }
- (void)setDrawableSize:(CGSize)s { _autoResizeDrawable = NO; [self metalLayer].drawableSize = s; }
- (void)releaseDrawables { _depth = nil; _multisample = nil; _drawable = nil; }

- (void)didMoveToWindow {
	[super didMoveToWindow];
	[_link invalidate]; _link = nil;
	if (!self.window) return;
	_IPTicker *ticker = [_IPTicker new]; ticker->_view = self; _needsDisplay = YES;
	_link = [CADisplayLink displayLinkWithTarget:ticker selector:@selector(tick:)]; _link.preferredFramesPerSecond = _preferredFramesPerSecond;
	[_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes];
}
- (void)setPreferredFramesPerSecond:(NSInteger)f { _preferredFramesPerSecond = f; _link.preferredFramesPerSecond = f; }
- (void)setNeedsDisplay { _needsDisplay = YES; }
- (void)_ip_tick {
	if (_enableSetNeedsDisplay ? !_needsDisplay : _paused) return;
	_needsDisplay = NO; [self draw];
}
- (void)draw {
	CGSize s = self.drawableSize;
	if (s.width < 1 || s.height < 1) return;
	id<MTKViewDelegate> delegate = _delegate;
	if (s.width != _reported.width || s.height != _reported.height) { _reported = s; _depth = nil; _multisample = nil; [delegate mtkView:self drawableSizeWillChange:s]; }
	if (delegate) [delegate drawInMTKView:self]; else [self drawRect:self.bounds];
	_drawable = nil;
}
- (void)drawRect:(CGRect)r {}
- (void)displayLayer:(CALayer *)l {}
- (id<CAMetalDrawable>)currentDrawable { return _drawable ?: (_drawable = [[self metalLayer] nextDrawable]); }
- (id<MTLTexture>)texture:(NSUInteger)format { CGSize s = self.drawableSize; MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:format width:s.width height:s.height mipmapped:NO]; d.usage = MTLTextureUsageRenderTarget; d.storageMode = 2; if (_sampleCount > 1) { d.textureType = 4; d.sampleCount = _sampleCount; } return [MTLCreateSystemDefaultDevice() newTextureWithDescriptor:d]; }
- (id<MTLTexture>)depthStencilTexture { if (!_depth && _depthStencilPixelFormat) _depth = [self texture:_depthStencilPixelFormat]; return _depth; }
- (id<MTLTexture>)multisampleColorTexture { if (!_multisample && _sampleCount > 1) _multisample = [self texture:_colorPixelFormat]; return _multisample; }
- (MTLRenderPassDescriptor *)currentRenderPassDescriptor {
	id<CAMetalDrawable> drawable = self.currentDrawable;
	if (!drawable || !_device) return nil;
	MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor]; MTLRenderPassColorAttachmentDescriptor *c = d.colorAttachments[0];
	c.loadAction = MTLLoadActionClear; c.clearColor = _clearColor; c.texture = drawable.texture; c.storeAction = MTLStoreActionStore;
	if (_sampleCount > 1) { c.texture = self.multisampleColorTexture; c.resolveTexture = drawable.texture; c.storeAction = MTLStoreActionMultisampleResolve; }
	NSUInteger f = _depthStencilPixelFormat;
	if (f && f != 253) { d.depthAttachment.texture = self.depthStencilTexture; d.depthAttachment.clearDepth = _clearDepth; }
	if (f == 253 || f == 255 || f == 260) { d.stencilAttachment.texture = self.depthStencilTexture; d.stencilAttachment.clearStencil = _clearStencil; }
	return d;
}
@end

NSString *const MTKTextureLoaderOptionAllocateMipmaps = @"MTKTextureLoaderOptionAllocateMipmaps", *const MTKTextureLoaderOptionGenerateMipmaps = @"MTKTextureLoaderOptionGenerateMipmaps", *const MTKTextureLoaderOptionSRGB = @"MTKTextureLoaderOptionSRGB", *const MTKTextureLoaderOptionTextureUsage = @"MTKTextureLoaderOptionTextureUsage", *const MTKTextureLoaderOptionTextureCPUCacheMode = @"MTKTextureLoaderOptionTextureCPUCacheMode", *const MTKTextureLoaderOptionTextureStorageMode = @"MTKTextureLoaderOptionTextureStorageMode", *const MTKTextureLoaderOptionCubeLayout = @"MTKTextureLoaderOptionCubeLayout", *const MTKTextureLoaderOptionOrigin = @"MTKTextureLoaderOptionOrigin", *const MTKTextureLoaderCubeLayoutVertical = @"MTKTextureLoaderCubeLayoutVertical", *const MTKTextureLoaderOriginTopLeft = @"MTKTextureLoaderOriginTopLeft", *const MTKTextureLoaderOriginBottomLeft = @"MTKTextureLoaderOriginBottomLeft", *const MTKTextureLoaderOriginFlippedVertically = @"MTKTextureLoaderOriginFlippedVertically", *const MTKTextureLoaderErrorDomain = @"MTKTextureLoaderErrorDomain", *const MTKTextureLoaderErrorKey = @"MTKTextureLoaderErrorKey";

typedef struct CGColorSpace *CGColorSpaceRef; CGColorSpaceRef CGColorSpaceCreateDeviceRGB(void); void CGColorSpaceRelease(CGColorSpaceRef);
CGContextRef CGBitmapContextCreate(void *, size_t, size_t, size_t, size_t, CGColorSpaceRef, uint32_t); void CGContextRelease(CGContextRef); void CGContextDrawImage(CGContextRef, CGRect, CGImageRef); size_t CGImageGetWidth(CGImageRef); size_t CGImageGetHeight(CGImageRef);

@implementation MTKTextureLoader { id<MTLDevice> _device; }
- (instancetype)initWithDevice:(id<MTLDevice>)d { if ((self = [super init])) _device = d; return self; }
- (id<MTLDevice>)device { return _device; }
- (id<MTLTexture>)newTextureWithCGImage:(CGImageRef)i options:(NSDictionary *)o error:(NSError **)e {
	NSUInteger w = i ? CGImageGetWidth(i) : 0, h = i ? CGImageGetHeight(i) : 0;
	if (!w || !h) { if (e) *e = [NSError errorWithDomain:MTKTextureLoaderErrorDomain code:0 userInfo:@{@"NSLocalizedDescription": @"Image decoding failed"}]; return nil; }
	uint8_t *pixels = calloc(h, w * 4); CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
	CGContextRef context = CGBitmapContextCreate(pixels, w, h, 8, w * 4, space, 1);
	CGContextDrawImage(context, CGRectMake(0, 0, w, h), i); CGContextRelease(context); CGColorSpaceRelease(space);
	NSString *origin = o[MTKTextureLoaderOptionOrigin];
	if ([origin isEqual:MTKTextureLoaderOriginBottomLeft] || [origin isEqual:MTKTextureLoaderOriginFlippedVertically]) {
		uint32_t *rows = (uint32_t *)pixels;
		for (NSUInteger y = 0; y < h / 2; y++) for (NSUInteger x = 0; x < w; x++) { uint32_t p = rows[y * w + x]; rows[y * w + x] = rows[(h - 1 - y) * w + x]; rows[(h - 1 - y) * w + x] = p; }
	}
	NSNumber *srgb = o[MTKTextureLoaderOptionSRGB]; BOOL mipmaps = [o[MTKTextureLoaderOptionGenerateMipmaps] boolValue];
	MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:srgb && !srgb.boolValue ? 70 : 71 width:w height:h mipmapped:mipmaps || [o[MTKTextureLoaderOptionAllocateMipmaps] boolValue]];
	id<MTLTexture> t = [_device newTextureWithDescriptor:d]; [t replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:pixels bytesPerRow:w * 4]; free(pixels);
	if (mipmaps) { id<MTLCommandBuffer> b = [[_device newCommandQueue] commandBuffer]; id<MTLBlitCommandEncoder> c = [b blitCommandEncoder]; [c generateMipmapsForTexture:t]; [c endEncoding]; [b commit]; }
	return t;
}
- (id)newTextureWithData:(NSData *)d options:(NSDictionary *)o error:(NSError **)e { return [self newTextureWithCGImage:[UIImage imageWithData:d].CGImage options:o error:e]; }
- (id)newTextureWithContentsOfURL:(id)u options:(NSDictionary *)o error:(NSError **)e { return [self newTextureWithCGImage:[UIImage imageWithContentsOfFile:[u path]].CGImage options:o error:e]; }
- (NSArray *)newTexturesWithContentsOfURLs:(NSArray *)a options:(NSDictionary *)o error:(NSError **)e { NSMutableArray *r = [NSMutableArray new]; for (id u in a) { id t = [self newTextureWithContentsOfURL:u options:o error:e]; [r addObject:t ?: [NSNull null]]; } return r; }
- (id)newTextureWithName:(NSString *)n scaleFactor:(CGFloat)s bundle:(NSBundle *)b options:(NSDictionary *)o error:(NSError **)e { return [self newTextureWithCGImage:[UIImage imageNamed:n].CGImage options:o error:e]; }
#define LATER(...) { NSError *e = nil; id t = __VA_ARGS__; dispatch_async(MAINQ, ^{ b(t, e); }); }
- (void)newTextureWithCGImage:(CGImageRef)i options:(NSDictionary *)o completionHandler:(void (^)(id, NSError *))b LATER([self newTextureWithCGImage:i options:o error:&e])
- (void)newTextureWithData:(NSData *)d options:(NSDictionary *)o completionHandler:(void (^)(id, NSError *))b LATER([self newTextureWithData:d options:o error:&e])
- (void)newTextureWithContentsOfURL:(id)u options:(NSDictionary *)o completionHandler:(void (^)(id, NSError *))b LATER([self newTextureWithContentsOfURL:u options:o error:&e])
- (void)newTextureWithName:(NSString *)n scaleFactor:(CGFloat)s bundle:(NSBundle *)u options:(NSDictionary *)o completionHandler:(void (^)(id, NSError *))b LATER([self newTextureWithName:n scaleFactor:s bundle:u options:o error:&e])
@end
