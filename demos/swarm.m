/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Demo for compute shaders: particles that follow fingers. It also checks some
// other things that games do with them, and logs the results.
#import "ipain_metal.h"
#define COUNT 20000
enum { MTLResourceStorageModePrivate = 32, MTLDataTypeInt = 29 };
@interface MTLFunctionConstantValues : NSObject
- (void)setConstantValue:(const void *)v type:(NSUInteger)t atIndex:(NSUInteger)i;
@end
static const char source[] =
"#include <metal_stdlib>\n"
"using namespace metal;\n"
"struct Particle { float2 position; float2 velocity; };\n"
"struct Settings { float2 target; float time; uint count; };\n"
"kernel void move(device Particle *particles [[buffer(0)]], constant Settings &settings [[buffer(1)]], uint i [[thread_position_in_grid]]) {\n"
"	Particle p = particles[i];\n"
"	float part = float(i) / float(settings.count), other = fract(float(i) * 0.75488);\n"
"	float radius = (0.12 + 0.62 * sqrt(part)) * (1.0 + 0.22 * sin(settings.time * 0.8 - part * 9.0));\n"
"	float angle = float(i) * 2.39996 + settings.time * (0.75 - 0.5 * part) + other;\n"
"	float2 home = settings.target + float2(cos(angle), sin(angle)) * radius;\n"
"	float2 d = home - p.position;\n"
"	float strength = 0.35 + 0.65 * other;\n"
"	p.velocity += (d * 0.6 + float2(-d.y, d.x) * 0.08) * strength * 0.006;\n"
"	p.velocity *= 0.985;\n"
"	p.position += p.velocity;\n"
"	particles[i] = p;\n"
"}\n"
"struct Varying { float4 position [[position]]; float size [[point_size]]; float4 color; };\n"
"vertex Varying draw(const device Particle *particles [[buffer(0)]], constant float &aspect [[buffer(1)]], uint i [[vertex_id]]) {\n"
"	Varying v; Particle p = particles[i];\n"
"	v.position = float4(p.position.x, p.position.y * aspect, 0, 1); v.size = 3.5;\n"
"	float s = saturate(length(p.velocity) * 30);\n"
"	v.color = float4(mix(float3(0.1, 0.25, 0.6), float3(1.0, 0.55, 0.2), s), 1) * 0.5; return v;\n"
"}\n"
"fragment float4 dot_color(Varying v [[stage_in]]) { return v.color; }\n"
// Checks
"kernel void sums(device const uint *in [[buffer(0)]], device uint *out [[buffer(1)]], device atomic_uint &total [[buffer(2)]], threadgroup uint *shared [[threadgroup(0)]], uint i [[thread_position_in_grid]], uint l [[thread_index_in_threadgroup]], uint n [[threads_per_threadgroup]]) {\n"
"	shared[l] = in[i];\n"
"	threadgroup_barrier(mem_flags::mem_threadgroup);\n"
"	uint sum = 0; for (uint k = 0; k < n; k++) sum += shared[k];\n"
"	out[i] = sum; atomic_fetch_add_explicit(&total, in[i], memory_order_relaxed);\n"
"}\n"
"constant int step_size [[function_constant(0)]];\n"
"kernel void gradient(texture2d<float, access::write> t [[texture(0)]], uint2 p [[thread_position_in_grid]]) {\n"
"	t.write(float4(float(p.x * step_size) / 255.0, float(p.y) / 255.0, 0.5, 1), p);\n"
"}\n"
"kernel void read_back(texture2d<float> t [[texture(0)]], device uchar4 *out [[buffer(0)]], uint2 p [[thread_position_in_grid]], uint2 size [[threads_per_grid]]) {\n"
"	out[p.y * size.x + p.x] = uchar4(round(t.read(p) * 255.0));\n"
"}\n";

@interface SwarmView : UIView { id<MTLDevice> _device; id<MTLCommandQueue> _queue; id<MTLRenderPipelineState> _pipeline; id<MTLComputePipelineState> _move; id<MTLBuffer> _particles; float _target[2]; int _frame; BOOL _touched; } @end
@implementation SwarmView
+ (Class)layerClass { return [CAMetalLayer class]; }
static id<MTLComputePipelineState> kernel(id device, id library, NSString *name, id constants) {
	NSError *e = nil; id f = constants ? [library newFunctionWithName:name constantValues:constants error:&e] : [library newFunctionWithName:name];
	id p = [device newComputePipelineStateWithFunction:f error:&e]; if (!p) NSLog(@"FAIL %@: %@", name, e); return p;
}
static void result(const char *what, BOOL ok) { NSLog(@"%s: %s", what, ok ? "ok" : "WRONG"); }
- (void)check:(id)library {
	uint32_t in[1000], total = 0; for (int i = 0; i < 1000; i++) total += in[i] = i * 7 % 101;
	id<MTLBuffer> a = [_device newBufferWithBytes:in length:sizeof in options:0], out = [_device newBufferWithLength:sizeof in options:0], sum = [_device newBufferWithLength:4 options:0], hidden = [_device newBufferWithLength:sizeof in options:MTLResourceStorageModePrivate], copy = [_device newBufferWithLength:sizeof in options:0];
	id<MTLCommandBuffer> b = [_queue commandBuffer]; id<MTLComputeCommandEncoder> e = [b computeCommandEncoder]; id sums = kernel(_device, library, @"sums", nil);
	[e setComputePipelineState:sums]; [e setBuffer:a offset:0 atIndex:0]; [e setBuffer:out offset:0 atIndex:1]; [e setBuffer:sum offset:0 atIndex:2]; [e setThreadgroupMemoryLength:400 atIndex:0]; [e dispatchThreadgroups:MTLSizeMake(10, 1, 1) threadsPerThreadgroup:MTLSizeMake(100, 1, 1)];
	// From the result of the first one, to a buffer that only the GPU can access
	[e setBuffer:out offset:0 atIndex:0]; [e setBuffer:hidden offset:0 atIndex:1]; [e setBytes:in length:4 atIndex:2]; [e setThreadgroupMemoryLength:16 atIndex:0]; [e dispatchThreadgroups:MTLSizeMake(250, 1, 1) threadsPerThreadgroup:MTLSizeMake(4, 1, 1)]; [e endEncoding];
	id<MTLBlitCommandEncoder> c = [b blitCommandEncoder]; [c copyFromBuffer:hidden sourceOffset:0 toBuffer:copy destinationOffset:0 size:sizeof in]; [c endEncoding];
	[b commit]; [b waitUntilCompleted];
	uint32_t *o = out.contents, *h = copy.contents; BOOL ok = YES, second = hidden.contents == NULL;
	for (int i = 0; i < 1000; i++) { uint32_t s = 0; for (int k = i / 100 * 100; k < i / 100 * 100 + 100; k++) s += in[k]; ok &= o[i] == s; second &= h[i] == 4 * s; }
	result("shared memory and barriers", ok); result("atomics", *(uint32_t *)sum.contents == total); result("private buffer", second);

	MTLFunctionConstantValues *constants = [MTLFunctionConstantValues new]; int step = 3; [constants setConstantValue:&step type:MTLDataTypeInt atIndex:0];
	// 50 isn't a multiple of 8, so some threads don't exist.
	MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:50 height:30 mipmapped:NO]; d.usage = 3 | 16; id<MTLTexture> t = [_device newTextureWithDescriptor:d]; id<MTLBuffer> pixels = [_device newBufferWithLength:50 * 30 * 4 options:0], pixels2 = [_device newBufferWithLength:50 * 30 * 4 options:0];
	b = [_queue commandBuffer]; e = [b computeCommandEncoder]; [e setComputePipelineState:kernel(_device, library, @"gradient", constants)]; [e setTexture:t atIndex:0]; [e dispatchThreads:MTLSizeMake(50, 30, 1) threadsPerThreadgroup:MTLSizeMake(8, 8, 1)];
	[e setComputePipelineState:kernel(_device, library, @"read_back", nil)]; [e setBuffer:pixels offset:0 atIndex:0]; [e dispatchThreads:MTLSizeMake(50, 30, 1) threadsPerThreadgroup:MTLSizeMake(8, 8, 1)];
	id<MTLTexture> view = [t newTextureViewWithPixelFormat:71]; [e setTexture:view atIndex:0]; [e setBuffer:pixels2 offset:0 atIndex:0]; [e dispatchThreads:MTLSizeMake(50, 30, 1) threadsPerThreadgroup:MTLSizeMake(8, 8, 1)]; [e endEncoding]; [b commit]; [b waitUntilCompleted];
	uint8_t *p = pixels.contents, *q = pixels2.contents, direct[4]; ok = second = YES; [t getBytes:direct bytesPerRow:4 fromRegion:MTLRegionMake2D(49, 29, 1, 1) mipmapLevel:0];
	for (int y = 0; y < 30; y++) for (int x = 0; x < 50; x++) { uint8_t *k = p + (y * 50 + x) * 4; ok &= k[0] == x * 3 && k[1] == y && k[3] == 255; double s = x * 3 / 255.0, l = s <= 0.04045 ? s / 12.92 : pow((s + 0.055) / 1.055, 2.4); second &= fabs(q[(y * 50 + x) * 4] - l * 255) < 1.01; }
	result("writing textures", ok && direct[0] == 147 && direct[1] == 29); result("texture view", second);
}
- (instancetype)initWithFrame:(CGRect)f {
	if (!(self = [super initWithFrame:f])) return nil;
	CAMetalLayer *l = (CAMetalLayer *)self.layer; _device = MTLCreateSystemDefaultDevice(); l.device = _device; l.contentsScale = 2; _queue = [_device newCommandQueue]; NSError *e = nil;
	id<MTLLibrary> library = [_device newLibraryWithSource:[NSString stringWithUTF8String:source] options:nil error:&e]; if (!library) { NSLog(@"FAIL %@", e); return self; }
	[self check:library]; _move = kernel(_device, library, @"move", nil);
	MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new]; d.vertexFunction = [library newFunctionWithName:@"draw"]; d.fragmentFunction = [library newFunctionWithName:@"dot_color"]; MTLRenderPipelineColorAttachmentDescriptor *c = d.colorAttachments[0]; c.pixelFormat = MTLPixelFormatBGRA8Unorm; c.blendingEnabled = YES; c.sourceRGBBlendFactor = c.destinationRGBBlendFactor = c.sourceAlphaBlendFactor = c.destinationAlphaBlendFactor = MTLBlendFactorOne;
	_pipeline = [_device newRenderPipelineStateWithDescriptor:d error:&e]; if (!_pipeline) NSLog(@"FAIL %@", e);
	float (*start)[4] = calloc(COUNT, 16); for (int i = 0; i < COUNT; i++) { float a = i * 2.39996, r = __builtin_sqrtf((float)i / COUNT); start[i][0] = cosf(a) * r; start[i][1] = sinf(a) * r; start[i][2] = -sinf(a) * r * 0.02; start[i][3] = cosf(a) * r * 0.02; }
	_particles = [_device newBufferWithBytes:start length:COUNT * 16 options:0]; free(start);
	[[CADisplayLink displayLinkWithTarget:self selector:@selector(render)] addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes]; return self;
}
- (void)follow:(NSSet *)t { CGPoint p = [[t anyObject] locationInView:self]; CGSize s = self.bounds.size; _touched = YES; _target[0] = p.x / s.width * 2 - 1; _target[1] = (1 - p.y / s.height * 2) * s.height / s.width; }
- (void)touchesBegan:(id)t withEvent:(id)e { [self follow:t]; }
- (void)touchesMoved:(id)t withEvent:(id)e { [self follow:t]; }
- (void)touchesEnded:(id)t withEvent:(id)e { _touched = NO; }
- (void)render { @autoreleasepool {
	id<CAMetalDrawable> drawable = [(CAMetalLayer *)self.layer nextDrawable]; if (!drawable || !_pipeline || !_move) return; id<MTLTexture> t = drawable.texture; _frame++;
	if (!_touched) { _target[0] = cosf(_frame * 0.013) * 0.5; _target[1] = sinf(_frame * 0.021) * 0.8; }
	struct { float target[2], time; uint32_t count; } settings = {{_target[0], _target[1]}, _frame / 60.0, COUNT}; float aspect = (float)t.width / t.height;
	id<MTLCommandBuffer> b = [_queue commandBuffer]; id<MTLComputeCommandEncoder> c = [b computeCommandEncoder]; [c setComputePipelineState:_move]; [c setBuffer:_particles offset:0 atIndex:0]; [c setBytes:&settings length:sizeof settings atIndex:1]; [c dispatchThreadgroups:MTLSizeMake(COUNT / 50, 1, 1) threadsPerThreadgroup:MTLSizeMake(50, 1, 1)]; [c endEncoding];
	MTLRenderPassDescriptor *p = [MTLRenderPassDescriptor renderPassDescriptor]; p.colorAttachments[0].texture = t; p.colorAttachments[0].loadAction = MTLLoadActionClear; p.colorAttachments[0].clearColor = MTLClearColorMake(0.01, 0.01, 0.02, 1);
	id<MTLRenderCommandEncoder> e = [b renderCommandEncoderWithDescriptor:p]; [e setRenderPipelineState:_pipeline]; [e setVertexBuffer:_particles offset:0 atIndex:0]; [e setVertexBytes:&aspect length:4 atIndex:1]; [e drawPrimitives:0 vertexStart:0 vertexCount:COUNT]; [e endEncoding]; [b presentDrawable:drawable]; [b commit];
} }
@end
@interface AppDelegate : UIResponder @property(retain) UIWindow *window; @end
@implementation AppDelegate
- (BOOL)application:(id)a didFinishLaunchingWithOptions:(id)o { self.window = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds]; UIViewController *c = [UIViewController new]; c.view = [[SwarmView alloc] initWithFrame:[UIScreen mainScreen].bounds]; self.window.rootViewController = c; [self.window makeKeyAndVisible]; return YES; }
@end
int main(int c, char **v) { return UIApplicationMain(c, v, nil, @"AppDelegate"); }
