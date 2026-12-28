/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Demo for Metal: 3D with depth, lighting, a texture and instances
#import "ipasim_metal.h"
typedef struct { float p[3], n[3]; } Packed;
typedef struct { float mvp[16], rot[16], light[4], ambient, unused[3]; } Uniforms;
@interface CubeView : UIView { id<MTLDevice> _device; id<MTLCommandQueue> _queue; id<MTLRenderPipelineState> _pipeline; id<MTLDepthStencilState> _depthState; id<MTLBuffer> _vertices, _uniforms; id<MTLTexture> _texture, _depth; int _frame; float _spin; } @end
@implementation CubeView
+ (Class)layerClass { return [CAMetalLayer class]; }
- (instancetype)initWithFrame:(CGRect)f {
	if (!(self = [super initWithFrame:f])) return nil;
	CAMetalLayer *l = (CAMetalLayer *)self.layer; _device = MTLCreateSystemDefaultDevice(); l.device = _device; l.pixelFormat = MTLPixelFormatBGRA8Unorm_sRGB; l.framebufferOnly = YES; l.contentsScale = 2;
	_queue = [_device newCommandQueue]; id<MTLLibrary> lib = [_device newDefaultLibrary]; NSError *e = nil;
	MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new]; d.vertexFunction = [lib newFunctionWithName:@"cube_vertex"]; d.fragmentFunction = [lib newFunctionWithName:@"cube_fragment"]; d.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm_sRGB; d.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
	_pipeline = [_device newRenderPipelineStateWithDescriptor:d error:&e]; if (!_pipeline) NSLog(@"FAIL %@", e);
	MTLDepthStencilDescriptor *z = [MTLDepthStencilDescriptor new]; z.depthCompareFunction = MTLCompareFunctionLess; z.depthWriteEnabled = YES; _depthState = [_device newDepthStencilStateWithDescriptor:z];
	Packed v[36]; int n = 0; static const float corners[6][2] = {{-1,-1},{-1,1},{1,1},{-1,-1},{1,1},{1,-1}};
	for (int axis = 0; axis < 3; axis++) for (int side = -1; side < 2; side += 2) for (int c = 0; c < 6; c++) { Packed p = {{0}}; p.n[axis] = side; p.p[axis] = side; p.p[(axis + 1) % 3] = corners[c][0] * side; p.p[(axis + 2) % 3] = corners[c][1]; v[n++] = p; }
	_vertices = [_device newBufferWithBytes:v length:sizeof v options:0]; _uniforms = [_device newBufferWithLength:sizeof(Uniforms) options:0];
	uint32_t px[256]; for (int i = 0; i < 256; i++) px[i] = ((i ^ i >> 4) & 4) ? 0xffffffff : 0xffb0b0b0; _texture = [_device newTextureWithDescriptor:[MTLTextureDescriptor texture2DDescriptorWithPixelFormat:70 width:16 height:16 mipmapped:NO]]; [_texture replaceRegion:MTLRegionMake2D(0, 0, 16, 16) mipmapLevel:0 withBytes:px bytesPerRow:64];
	[[CADisplayLink displayLinkWithTarget:self selector:@selector(render)] addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes]; return self;
}
- (void)touchesMoved:(id)t withEvent:(id)e { _spin += 0.1; }
- (void)render { @autoreleasepool {
	CAMetalLayer *l = (CAMetalLayer *)self.layer; id<CAMetalDrawable> drawable = [l nextDrawable]; if (!drawable) return; id<MTLTexture> t = drawable.texture;
	if (_depth.width != t.width || _depth.height != t.height) { MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatDepth32Float width:t.width height:t.height mipmapped:NO]; d.usage = 4; d.storageMode = 2; _depth = [_device newTextureWithDescriptor:d]; }
	float a = _frame++ * 0.015 + _spin, c = cosf(a), s = sinf(a), k = 0.9, q = 0.43, aspect = (float)t.width / t.height, f = 1.8, n = 0.1, z = 100, zs = z / (n - z);
	float rot[16] = {c, s * q, -s * k, 0, 0, k, q, 0, s, -c * q, c * k, 0, 0, 0, -9, 1}; // rotation, then moved away
	float mvp[16] = {f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, zs, -1, 0, 0, n * zs, 0};
	Uniforms *u = _uniforms.contents; memcpy(u->mvp, mvp, 64); memcpy(u->rot, rot, 64); u->light[0] = 0.37; u->light[1] = 0.74; u->light[2] = 0.56; u->ambient = 0.15;
	MTLRenderPassDescriptor *p = [MTLRenderPassDescriptor renderPassDescriptor]; p.colorAttachments[0].texture = t; p.colorAttachments[0].loadAction = MTLLoadActionClear; p.colorAttachments[0].clearColor = MTLClearColorMake(0.02, 0.02, 0.03, 1); p.depthAttachment.texture = _depth; p.depthAttachment.clearDepth = 1;
	id<MTLCommandBuffer> b = [_queue commandBuffer]; id<MTLRenderCommandEncoder> e = [b renderCommandEncoderWithDescriptor:p]; [e setRenderPipelineState:_pipeline]; [e setDepthStencilState:_depthState];
	[e setVertexBuffer:_vertices offset:0 atIndex:0]; [e setVertexBuffer:_uniforms offset:0 atIndex:1]; [e setFragmentBuffer:_uniforms offset:0 atIndex:1]; [e setFragmentTexture:_texture atIndex:0];
	[e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:36 instanceCount:2]; [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:36 instanceCount:1 baseInstance:2]; [e endEncoding]; [b presentDrawable:drawable]; [b commit];
	if (_frame % 60 == 0) NSLog(@"frame %d at %g", _frame, CACurrentMediaTime());
} }
@end
@interface AppDelegate : UIResponder @property(retain) UIWindow *window; @end
@implementation AppDelegate
- (BOOL)application:(id)a didFinishLaunchingWithOptions:(id)o { self.window = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds]; UIViewController *c = [UIViewController new]; c.view = [[CubeView alloc] initWithFrame:[UIScreen mainScreen].bounds]; self.window.rootViewController = c; [self.window makeKeyAndVisible]; return YES; }
@end
int main(int c, char **v) { return UIApplicationMain(c, v, nil, @"AppDelegate"); }
