/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Metal. All of the drawing happens in the emulator (src/metal). What's here
// keeps track of objects and settings, and turns what apps do with command
// encoders into a list of numbers. Its format is described in
// src/metal/render.rs.
#import "internal.h"
#import "ipain_metal.h"

BOOL _ipm_available(void);
void _ipm_delete(uint32_t object);
uint32_t _ipm_buffer(const void *address, uint32_t size, BOOL is_private);
uint32_t _ipm_texture(const uint32_t *settings);
uint32_t _ipm_texture_view(uint32_t texture, const uint32_t *settings);
void _ipm_upload(uint32_t texture, const uint32_t *args, const void *bytes);
void _ipm_download(uint32_t texture, const uint32_t *args, void *bytes);
uint32_t _ipm_sampler(const uint32_t *args);
uint32_t _ipm_library(const void *data, uint32_t size, char *error, uint32_t error_size);
uint32_t _ipm_compile(const char *source, char *error, uint32_t error_size);
uint32_t _ipm_specialize(uint32_t library, const uint32_t *values, uint32_t count, const char *names, const uint32_t *named);
uint32_t _ipm_function(uint32_t library, uint32_t index, char *name, uint32_t name_size);
uint32_t _ipm_compute_pipeline(uint32_t library, uint32_t index, char *error, uint32_t error_size);
uint32_t _ipm_pipeline(const uint32_t *vertex, const uint32_t *fragment, const uint32_t *settings, uint32_t count, char *error, uint32_t error_size);
uint32_t _ipm_depth_stencil(const uint32_t *settings, uint32_t count);
void _ipm_commit(const uint32_t *commands, uint32_t count);
void _ipm_present(uint32_t texture, id layer);
void _ipm_missing(const char *what);

enum { BEGIN_RENDER = 1, END_RENDER, PIPELINE, BUFFER, BYTES, TEXTURE, SAMPLER, VIEWPORT, SCISSOR, CULL_MODE, WINDING, FILL_MODE, DEPTH_STENCIL, STENCIL_REFERENCE, BLEND_COLOR, DEPTH_BIAS, DEPTH_CLIP, DRAW, DRAW_INDEXED, DRAW_INDIRECT, DRAW_INDEXED_INDIRECT, COPY_BUFFER_TO_TEXTURE = 30, COPY_TEXTURE_TO_BUFFER, COPY_TEXTURE, COPY_BUFFER, GENERATE_MIPMAPS, FILL_BUFFER, BEGIN_COMPUTE, SHARED_LENGTH, DISPATCH, DISPATCH_INDIRECT };

static inline uint32_t bits(float value) { union { float f; uint32_t u; } convert = {value}; return convert.u; }
static NSError *IPMetalError(NSString *domain, const char *message) {
	return [NSError errorWithDomain:domain code:1 userInfo:@{@"NSLocalizedDescription": [NSString stringWithUTF8String:message]}];
}

// === Descriptors ===

@interface IPDescriptorArray ()
- (instancetype)initWithClass:(Class)c; - (id)existing:(NSUInteger)i;
@end
@implementation IPDescriptorArray { NSMutableDictionary *_items; Class _class; }
- (instancetype)initWithClass:(Class)c { if ((self = [super init])) { _items = [NSMutableDictionary new]; _class = c; } return self; }
- (id)existing:(NSUInteger)i { return _items[@(i)]; }
- (id)objectAtIndexedSubscript:(NSUInteger)i { id item = _items[@(i)]; if (!item) _items[@(i)] = item = [_class new]; return item; }
- (void)setObject:(id)o atIndexedSubscript:(NSUInteger)i { if (o) _items[@(i)] = [o copy]; else [_items removeObjectForKey:@(i)]; }
- (void)reset { [_items removeAllObjects]; }
- (id)copyWithZone:(void *)z { IPDescriptorArray *c = [[IPDescriptorArray alloc] initWithClass:_class]; for (NSNumber *key in _items) c->_items[key] = [_items[key] copy]; return c; }
@end
#define COPY(...) - (id)copyWithZone:(void *)z { __typeof(self) c = [[self class] new]; __VA_ARGS__ return c; }
#define P(name) c.name = self.name;

@implementation MTLTextureDescriptor
- (instancetype)init { if ((self = [super init])) { _textureType = 2; _pixelFormat = MTLPixelFormatRGBA8Unorm; _width = _height = _depth = _mipmapLevelCount = _sampleCount = _arrayLength = 1; _usage = MTLTextureUsageShaderRead; _allowGPUOptimizedContents = YES; } return self; }
static NSUInteger levels(NSUInteger size) { NSUInteger n = 1; while (size >>= 1) n++; return n; }
+ (MTLTextureDescriptor *)texture2DDescriptorWithPixelFormat:(NSUInteger)f width:(NSUInteger)w height:(NSUInteger)h mipmapped:(BOOL)m { MTLTextureDescriptor *d = [self new]; d.pixelFormat = f; d.width = w; d.height = h; if (m) d.mipmapLevelCount = levels(MAX(w, h)); return d; }
+ (MTLTextureDescriptor *)textureCubeDescriptorWithPixelFormat:(NSUInteger)f size:(NSUInteger)s mipmapped:(BOOL)m { MTLTextureDescriptor *d = [self texture2DDescriptorWithPixelFormat:f width:s height:s mipmapped:m]; d.textureType = 5; return d; }
+ (MTLTextureDescriptor *)textureBufferDescriptorWithPixelFormat:(NSUInteger)f width:(NSUInteger)w resourceOptions:(NSUInteger)o usage:(NSUInteger)u { MTLTextureDescriptor *d = [self new]; d.textureType = 9; d.pixelFormat = f; d.width = w; return d; }
COPY(P(textureType) P(pixelFormat) P(width) P(height) P(depth) P(mipmapLevelCount) P(sampleCount) P(arrayLength) P(resourceOptions) P(storageMode) P(usage))
- (void)setSwizzle:(uint32_t)s {}
@end
@implementation MTLSamplerDescriptor
- (instancetype)init { if ((self = [super init])) { _maxAnisotropy = 1; _lodMaxClamp = 1000; _normalizedCoordinates = YES; } return self; }
COPY(P(minFilter) P(magFilter) P(mipFilter) P(maxAnisotropy) P(sAddressMode) P(tAddressMode) P(rAddressMode) P(borderColor) P(compareFunction) P(lodMinClamp) P(lodMaxClamp) P(normalizedCoordinates) P(label))
@end
@implementation MTLStencilDescriptor
- (instancetype)init { if ((self = [super init])) { _stencilCompareFunction = MTLCompareFunctionAlways; _readMask = _writeMask = ~0u; } return self; }
COPY(P(stencilCompareFunction) P(stencilFailureOperation) P(depthFailureOperation) P(depthStencilPassOperation) P(readMask) P(writeMask))
@end
@implementation MTLDepthStencilDescriptor { @public MTLStencilDescriptor *_front, *_back; }
- (instancetype)init { if ((self = [super init])) _depthCompareFunction = MTLCompareFunctionAlways; return self; }
- (MTLStencilDescriptor *)frontFaceStencil { return _front ?: (_front = [MTLStencilDescriptor new]); } - (void)setFrontFaceStencil:(MTLStencilDescriptor *)s { _front = [s copy]; }
- (MTLStencilDescriptor *)backFaceStencil { return _back ?: (_back = [MTLStencilDescriptor new]); } - (void)setBackFaceStencil:(MTLStencilDescriptor *)s { _back = [s copy]; }
COPY(P(depthCompareFunction) P(depthWriteEnabled) P(label) c->_front = [_front copy]; c->_back = [_back copy];)
@end
@implementation MTLVertexAttributeDescriptor
COPY(P(format) P(offset) P(bufferIndex))
@end
@implementation MTLVertexBufferLayoutDescriptor
- (instancetype)init { if ((self = [super init])) _stepFunction = _stepRate = 1; return self; }
COPY(P(stride) P(stepFunction) P(stepRate))
@end
@implementation MTLVertexDescriptor
+ (MTLVertexDescriptor *)vertexDescriptor { return [self new]; }
- (instancetype)init { if ((self = [super init])) [self reset]; return self; }
- (void)reset { _attributes = [[IPDescriptorArray alloc] initWithClass:[MTLVertexAttributeDescriptor class]]; _layouts = [[IPDescriptorArray alloc] initWithClass:[MTLVertexBufferLayoutDescriptor class]]; }
COPY(c->_attributes = [_attributes copy]; c->_layouts = [_layouts copy];)
@end
@implementation MTLRenderPipelineColorAttachmentDescriptor
- (instancetype)init { if ((self = [super init])) { _sourceRGBBlendFactor = _sourceAlphaBlendFactor = 1; _writeMask = 15; } return self; }
COPY(P(pixelFormat) P(sourceRGBBlendFactor) P(destinationRGBBlendFactor) P(rgbBlendOperation) P(sourceAlphaBlendFactor) P(destinationAlphaBlendFactor) P(alphaBlendOperation) P(writeMask) P(blendingEnabled))
@end
@interface MTLPipelineBufferDescriptor : NSObject
@property NSUInteger mutability;
@end
@implementation MTLPipelineBufferDescriptor
COPY(P(mutability))
@end
@implementation MTLRenderPipelineDescriptor
- (instancetype)init { if ((self = [super init])) [self reset]; return self; }
- (void)reset {
	_label = nil; _vertexFunction = _fragmentFunction = nil; _vertexDescriptor = nil; _sampleCount = _rasterSampleCount = 1; _rasterizationEnabled = YES; _alphaToCoverageEnabled = _alphaToOneEnabled = NO; _depthAttachmentPixelFormat = _stencilAttachmentPixelFormat = 0;
	_colorAttachments = [[IPDescriptorArray alloc] initWithClass:[MTLRenderPipelineColorAttachmentDescriptor class]];
	_vertexBuffers = [[IPDescriptorArray alloc] initWithClass:[MTLPipelineBufferDescriptor class]]; _fragmentBuffers = [[IPDescriptorArray alloc] initWithClass:[MTLPipelineBufferDescriptor class]];
}
COPY(P(label) P(vertexFunction) P(fragmentFunction) P(vertexDescriptor) P(sampleCount) P(rasterSampleCount) P(depthAttachmentPixelFormat) P(stencilAttachmentPixelFormat) P(inputPrimitiveTopology) P(alphaToCoverageEnabled) P(rasterizationEnabled) c->_colorAttachments = [_colorAttachments copy];)
@end
#define ATTACHMENT P(texture) P(resolveTexture) P(level) P(slice) P(depthPlane) P(resolveLevel) P(resolveSlice) P(resolveDepthPlane) P(loadAction) P(storeAction)
@implementation MTLRenderPassAttachmentDescriptor
COPY(ATTACHMENT)
@end
@implementation MTLRenderPassColorAttachmentDescriptor
- (instancetype)init { if ((self = [super init])) { _clearColor.alpha = 1; self.storeAction = 1; } return self; }
COPY(ATTACHMENT P(clearColor))
@end
@implementation MTLRenderPassDepthAttachmentDescriptor
- (instancetype)init { if ((self = [super init])) { _clearDepth = 1; self.loadAction = 2; } return self; }
COPY(ATTACHMENT P(clearDepth))
@end
@implementation MTLRenderPassStencilAttachmentDescriptor
- (instancetype)init { if ((self = [super init])) self.loadAction = 2; return self; }
COPY(ATTACHMENT P(clearStencil))
@end
@implementation MTLRenderPassDescriptor { MTLRenderPassDepthAttachmentDescriptor *_depth; MTLRenderPassStencilAttachmentDescriptor *_stencil; }
+ (MTLRenderPassDescriptor *)renderPassDescriptor { return [self new]; }
- (instancetype)init { if ((self = [super init])) _colorAttachments = [[IPDescriptorArray alloc] initWithClass:[MTLRenderPassColorAttachmentDescriptor class]]; return self; }
- (MTLRenderPassDepthAttachmentDescriptor *)depthAttachment { return _depth ?: (_depth = [MTLRenderPassDepthAttachmentDescriptor new]); } - (void)setDepthAttachment:(MTLRenderPassDepthAttachmentDescriptor *)d { _depth = [d copy]; }
- (MTLRenderPassStencilAttachmentDescriptor *)stencilAttachment { return _stencil ?: (_stencil = [MTLRenderPassStencilAttachmentDescriptor new]); } - (void)setStencilAttachment:(MTLRenderPassStencilAttachmentDescriptor *)d { _stencil = [d copy]; }
COPY(c->_colorAttachments = [_colorAttachments copy]; c->_depth = [_depth copy]; c->_stencil = [_stencil copy];)
@end
@interface MTLCompileOptions : NSObject
@property(copy) NSDictionary *preprocessorMacros; @property BOOL fastMathEnabled, preserveInvariance; @property NSUInteger languageVersion, libraryType; @property(copy) NSString *installName; @property(copy) NSArray *libraries;
@end
@implementation MTLCompileOptions
@end
@interface MTLFunctionConstantValues : NSObject
@end
@implementation MTLFunctionConstantValues { @public NSMutableDictionary *_indexes, *_names; }
- (instancetype)init { if ((self = [super init])) [self reset]; return self; } - (void)reset { _indexes = [NSMutableDictionary dictionary]; _names = [NSMutableDictionary dictionary]; }
/// Sizes and values of MTLDataType: 3 and up are float, 16 half, 29 int, 33 uint, 37 short, 41 ushort, 45 char, 49 uchar, 53 bool. Only single numbers work.
static long long constant(const void *v, NSUInteger t, NSUInteger i) {
	if (t >= 53) return ((const uint8_t *)v)[i] != 0; if (t >= 49) return ((const uint8_t *)v)[i]; if (t >= 45) return ((const int8_t *)v)[i]; if (t >= 41) return ((const uint16_t *)v)[i]; if (t >= 37) return ((const short *)v)[i];
	if (t >= 16 && t < 29) { unsigned h = ((const uint16_t *)v)[i], x = h >> 10 & 31, m = h & 1023; float f = x ? (1 + m / 1024.f) * (x > 15 ? (float)(1 << (x - 15)) : 1.f / (1 << (15 - x))) : m / 16777216.f; return bits(h >> 15 ? -f : f); }
	return ((const uint32_t *)v)[i];
}
- (void)setConstantValue:(const void *)v type:(NSUInteger)t atIndex:(NSUInteger)i { _indexes[@(i)] = @(constant(v, t, 0)); } - (void)setConstantValue:(const void *)v type:(NSUInteger)t withName:(NSString *)n { _names[n] = @(constant(v, t, 0)); } - (void)setConstantValues:(const void *)v type:(NSUInteger)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) _indexes[@(r.location + i)] = @(constant(v, t, i)); }
- (id)copyWithZone:(void *)z { MTLFunctionConstantValues *c = [MTLFunctionConstantValues new]; for (id k in _indexes) c->_indexes[k] = _indexes[k]; for (id k in _names) c->_names[k] = _names[k]; return c; }
@end
@interface MTLHeapDescriptor : NSObject
@property NSUInteger size, storageMode, cpuCacheMode, hazardTrackingMode, resourceOptions, type;
@end
@implementation MTLHeapDescriptor
@end
@interface MTLComputePipelineDescriptor : NSObject
@property(copy) NSString *label; @property(retain) id computeFunction; @property BOOL threadGroupSizeIsMultipleOfThreadExecutionWidth; @property NSUInteger maxTotalThreadsPerThreadgroup;
@end
@implementation MTLComputePipelineDescriptor
@end
@interface MTLSharedEventListener : NSObject
@end
@implementation MTLSharedEventListener
- (instancetype)initWithDispatchQueue:(id)q { return [self init]; }
@end

// === Objects ===

/// Everything that is represented by a number in the emulator
@interface IPMetalObject : NSObject { @public uint32_t _handle; }
@property(copy) NSString *label; @property(readonly) id device;
@end
@interface IPBuffer : IPMetalObject <MTLBuffer> { @public void *_contents; NSUInteger _length, _storage; BOOL _owned; void (^_deallocator)(void *, NSUInteger); }
@end
@interface IPTexture : IPMetalObject <MTLTexture> { @public MTLTextureDescriptor *_descriptor; id _parent; BOOL _is_same; }
@end
@interface IPFunction : IPMetalObject <MTLFunction> { @public uint32_t _index, _kind; NSString *_name; IPMetalObject *_library; }
@end
@interface IPLibrary : IPMetalObject <MTLLibrary>
@end
@interface IPDevice : NSObject <MTLDevice>
+ (IPDevice *)shared;
@end

@implementation IPMetalObject
- (id)device { return [IPDevice shared]; }
- (void)dealloc { if (_handle) _ipm_delete(_handle); }
// Of resources
- (NSUInteger)setPurgeableState:(NSUInteger)s { return 2; } - (NSUInteger)storageMode { return 0; } - (NSUInteger)cpuCacheMode { return 0; } - (NSUInteger)hazardTrackingMode { return 0; } - (NSUInteger)resourceOptions { return 0; } - (id)heap { return nil; } - (BOOL)isAliasable { return NO; } - (void)makeAliasable {}
// Of pipelines
- (NSUInteger)maxTotalThreadsPerThreadgroup { return 512; } - (NSUInteger)threadExecutionWidth { return 32; }
@end
@interface IPComputePipeline : IPMetalObject
@end
@implementation IPComputePipeline
- (NSUInteger)staticThreadgroupMemoryLength { return 0; }
@end
/// Memory that an app manages by itself. Resources get their own memory here.
@interface IPHeap : IPMetalObject { @public NSUInteger _size, _used, _storage, _type; }
@end
/// Fences and events. Everything happens in order, so these never have to wait.
@interface IPEvent : IPMetalObject
@property uint64_t signaledValue;
@end
@implementation IPEvent
- (void)notifyListener:(id)l atValue:(uint64_t)v block:(void (^)(id, uint64_t))b { if (_signaledValue >= v) b(self, v); }
@end
@implementation IPHeap
- (NSUInteger)size { return _size; } - (NSUInteger)usedSize { return _used; } - (NSUInteger)currentAllocatedSize { return _size; } - (NSUInteger)storageMode { return _storage; } - (NSUInteger)type { return _type; } - (NSUInteger)maxAvailableSizeWithAlignment:(NSUInteger)a { return _size > _used ? _size - _used : 0; }
- (id)newBufferWithLength:(NSUInteger)l options:(NSUInteger)o { return [[IPDevice shared] newBufferWithLength:l options:o]; } - (id)newBufferWithLength:(NSUInteger)l options:(NSUInteger)o offset:(NSUInteger)f { return [self newBufferWithLength:l options:o]; }
- (id)newTextureWithDescriptor:(MTLTextureDescriptor *)d { return [[IPDevice shared] newTextureWithDescriptor:d]; } - (id)newTextureWithDescriptor:(MTLTextureDescriptor *)d offset:(NSUInteger)f { return [self newTextureWithDescriptor:d]; }
@end
@implementation IPBuffer
- (void)dealloc { if (_deallocator) _deallocator(_contents, _length); else if (_owned) free(_contents); }
- (void *)contents { return _storage == 2 ? NULL : _contents; } - (NSUInteger)storageMode { return _storage; } - (NSUInteger)resourceOptions { return _storage << 4; } - (NSUInteger)length { return _length; } - (NSUInteger)allocatedSize { return _length; }
- (void)didModifyRange:(NSRange)r {} - (void)addDebugMarker:(NSString *)m range:(NSRange)r {} - (void)removeAllDebugMarkers {}
- (id)newTextureWithDescriptor:(MTLTextureDescriptor *)d offset:(NSUInteger)o bytesPerRow:(NSUInteger)r { _ipm_missing("textures that share memory with a buffer"); return nil; }
@end
@implementation IPTexture
- (NSUInteger)textureType { return _descriptor.textureType; } - (NSUInteger)pixelFormat { return _descriptor.pixelFormat; } - (NSUInteger)width { return _descriptor.width; } - (NSUInteger)height { return _descriptor.height; } - (NSUInteger)depth { return _descriptor.depth; } - (NSUInteger)mipmapLevelCount { return _descriptor.mipmapLevelCount; } - (NSUInteger)sampleCount { return _descriptor.sampleCount; } - (NSUInteger)arrayLength { return _descriptor.arrayLength; } - (NSUInteger)usage { return _descriptor.usage; } - (NSUInteger)storageMode { return _descriptor.storageMode; } - (NSUInteger)allocatedSize { return self.width * self.height * 4; }
- (BOOL)isFramebufferOnly { return NO; } - (id)parentTexture { return _parent; } - (id)buffer { return nil; } - (id)rootResource { return nil; } - (void *)iosurface { return NULL; } - (BOOL)isShareable { return NO; }
- (void)dealloc { if (_is_same) _handle = 0; }
- (void)replaceRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l slice:(NSUInteger)s withBytes:(const void *)b bytesPerRow:(NSUInteger)p bytesPerImage:(NSUInteger)i {
	uint32_t args[] = {l, s, r.origin.x, r.origin.y, r.origin.z, r.size.width, r.size.height, r.size.depth, p, i};
	_ipm_upload(_handle, args, b);
}
- (void)replaceRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l withBytes:(const void *)b bytesPerRow:(NSUInteger)p { [self replaceRegion:r mipmapLevel:l slice:0 withBytes:b bytesPerRow:p bytesPerImage:0]; }
- (void)getBytes:(void *)b bytesPerRow:(NSUInteger)p bytesPerImage:(NSUInteger)i fromRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l slice:(NSUInteger)s {
	uint32_t args[] = {l, s, r.origin.x, r.origin.y, r.origin.z, r.size.width, r.size.height, r.size.depth, p, i};
	_ipm_download(_handle, args, b);
}
- (void)getBytes:(void *)b bytesPerRow:(NSUInteger)p fromRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l { [self getBytes:b bytesPerRow:p bytesPerImage:0 fromRegion:r mipmapLevel:l slice:0]; }
- (id)newTextureViewWithPixelFormat:(NSUInteger)f { return [self newTextureViewWithPixelFormat:f textureType:self.textureType levels:NSMakeRange(0, self.mipmapLevelCount) slices:NSMakeRange(0, self.arrayLength * (self.textureType == 5 || self.textureType == 6 ? 6 : 1))]; }
- (id)newTextureViewWithPixelFormat:(NSUInteger)f textureType:(NSUInteger)t levels:(NSRange)l slices:(NSRange)s {
	// OpenGL doesn't have this for everything. If it's just the same texture,
	// there's no need for it.
	BOOL same = f == self.pixelFormat && t == self.textureType && !l.location && !s.location && l.length == self.mipmapLevelCount;
	uint32_t settings[] = {t, f, l.location, l.length, s.location, s.length}, handle = same ? 0 : _ipm_texture_view(_handle, settings);
	if (!same && !handle) { static char text[100]; snprintf(text, 100, "texture views from kind %d, format %d to kind %d, format %d", (int)self.textureType, (int)self.pixelFormat, (int)t, (int)f); _ipm_missing(text); }
	IPTexture *view = [IPTexture new]; view->_parent = self;
	if (!handle) { view->_handle = _handle; view->_descriptor = _descriptor; view->_is_same = YES; return view; }
	MTLTextureDescriptor *d = [_descriptor copy]; d.pixelFormat = f; d.textureType = t; d.width = MAX(d.width >> l.location, 1ul); d.height = MAX(d.height >> l.location, 1ul); d.depth = MAX(d.depth >> l.location, 1ul); d.mipmapLevelCount = l.length; d.arrayLength = t == 3 ? s.length : t == 6 ? s.length / 6 : 1;
	view->_handle = handle; view->_descriptor = d; return view;
}
@end
@implementation IPFunction
- (NSString *)name { return _name; } - (NSUInteger)functionType { return _kind; } - (NSArray *)vertexAttributes { return @[]; } - (NSArray *)stageInputAttributes { return @[]; } - (NSDictionary *)functionConstantsDictionary { return @{}; } - (NSUInteger)patchType { return 0; }
@end
@implementation IPLibrary { NSMutableDictionary *_functions; }
- (NSMutableDictionary *)functions {
	if (_functions) return _functions;
	_functions = [NSMutableDictionary new];
	char name[512];
	for (uint32_t i = 0, kind; (kind = _ipm_function(_handle, i, name, sizeof name)); i++) {
		IPFunction *function = [IPFunction new]; function->_index = i; function->_kind = kind; function->_name = [NSString stringWithUTF8String:name];
		_functions[function->_name] = function;
	}
	return _functions;
}
- (NSArray *)functionNames { return [[self functions] allKeys]; }
- (id<MTLFunction>)newFunctionWithName:(NSString *)n {
	IPFunction *found = n ? [self functions][n] : nil;
	if (!found) return nil;
	// The one in the dictionary doesn't refer to the library, because that would
	// be a circle.
	IPFunction *res = [IPFunction new]; res->_index = found->_index; res->_kind = found->_kind; res->_name = found->_name; res->_library = self; return res;
}
- (id)newFunctionWithName:(NSString *)n constantValues:(id)v error:(NSError **)e {
	IPFunction *function = (IPFunction *)[self newFunctionWithName:n];
	if (!function) { if (e) *e = IPMetalError(@"MTLLibraryErrorDomain", "function not found"); return nil; } if (e) *e = nil;
	if (!v) return function;
	MTLFunctionConstantValues *values = v; NSUInteger count = values->_indexes.count, i = 0; uint32_t pairs[count * 2 + 2], named[values->_names.count + 1]; NSMutableString *names = [NSMutableString string];
	for (NSNumber *k in values->_indexes) { pairs[i++] = k.integerValue; pairs[i++] = [values->_indexes[k] longLongValue]; } i = 0;
	for (NSString *k in values->_names) { [names appendString:k]; [names appendString:@"\n"]; named[i++] = [values->_names[k] longLongValue]; }
	IPLibrary *library = [IPLibrary new]; library->_handle = _ipm_specialize(_handle, pairs, count, names.UTF8String, named); function->_library = library;
	return function;
}
- (void)newFunctionWithName:(NSString *)n constantValues:(id)v completionHandler:(void (^)(id, NSError *))b { NSError *e = nil; id f = [self newFunctionWithName:n constantValues:v error:&e]; b(f, e); }
@end

// === Commands ===

/// A list of commands, and everything that has to exist until they're executed
@interface IPCommands : NSObject { @public uint32_t *_words; NSUInteger _count, _capacity; NSMutableArray *_objects; __unsafe_unretained id _last; }
@end
@implementation IPCommands
- (instancetype)init { if ((self = [super init])) _objects = [NSMutableArray new]; return self; }
- (void)dealloc { free(_words); }
/// Add a command and get where its arguments go.
static uint32_t *emit(__unsafe_unretained IPCommands *list, uint32_t command, NSUInteger count) {
	if (list->_count + count + 1 > list->_capacity) {
		list->_capacity = (list->_count + count + 1) * 2 + 256;
		list->_words = realloc(list->_words, list->_capacity * 4);
	}
	uint32_t *words = list->_words + list->_count;
	list->_count += count + 1;
	words[0] = command | (uint32_t)count << 8;
	return words + 1;
}
static void keep(__unsafe_unretained IPCommands *list, __unsafe_unretained id object) {
	if (!object || object == list->_last) return;
	[list->_objects addObject:object]; list->_last = object;
}
static uint32_t handle(__unsafe_unretained id object) { return object ? ((__bridge IPMetalObject *)(__bridge void *)object)->_handle : 0; }
@end
#define EMIT(command, ...) ({ uint32_t _args[] = {__VA_ARGS__}; uint32_t *_out = emit(_commands, command, sizeof _args / 4); for (NSUInteger _i = 0; _i < sizeof _args / 4; _i++) _out[_i] = _args[_i]; })

@interface IPEncoder : IPMetalObject <MTLCommandEncoder> { @public IPCommands *_commands; IPCommands *_target; __unsafe_unretained id _buffers[3][31]; }
@end
@implementation IPEncoder
- (void)endEncoding {} - (void)insertDebugSignpost:(NSString *)s {} - (void)pushDebugGroup:(NSString *)s {} - (void)popDebugGroup {}
// The last argument is 0 for vertex shaders, 1 for fragment shaders and 2 for
// compute shaders.
- (void)setBuffer:(id)b offset:(NSUInteger)o atIndex:(NSUInteger)i stage:(int)s { if (i > 30) return; keep(_commands, b); _buffers[s][i] = b; EMIT(BUFFER, s, i, handle(b), o); }
- (void)setBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i stage:(int)s {
	if (i > 30 || !b) return;
	uint32_t *args = emit(_commands, BYTES, 2 + (l + 3) / 4); args[0] = s; args[1] = i; _buffers[s][i] = nil;
	memcpy(args + 2, b, l);
}
- (void)setTexture:(id)t atIndex:(NSUInteger)i stage:(int)s { keep(_commands, t); EMIT(TEXTURE, s, i, handle(t)); }
- (void)setSampler:(id)t atIndex:(NSUInteger)i stage:(int)s { keep(_commands, t); EMIT(SAMPLER, s, i, handle(t)); }
- (void)updateFence:(id)f {} - (void)waitForFence:(id)f {} - (void)updateFence:(id)f afterStages:(NSUInteger)s {} - (void)waitForFence:(id)f beforeStages:(NSUInteger)s {}
@end

@interface IPRenderEncoder : IPEncoder <MTLRenderCommandEncoder> { @public BOOL _is_child; }
@end
@implementation IPRenderEncoder
static void begin(__unsafe_unretained IPCommands *_commands, MTLRenderPassDescriptor *d) {
	uint32_t *args = emit(_commands, BEGIN_RENDER, 1 + 8 * 12 + 10);
	*args++ = 8;
	for (int i = 0; i < 8; i++) {
		MTLRenderPassColorAttachmentDescriptor *a = [d.colorAttachments existing:i];
		MTLClearColor c = a ? a.clearColor : (MTLClearColor){0};
		keep(_commands, a.texture); keep(_commands, a.resolveTexture);
		uint32_t values[] = {handle(a.texture), a.level, a.slice + a.depthPlane, a.loadAction, a.storeAction, handle(a.resolveTexture), a.resolveLevel, a.resolveSlice + a.resolveDepthPlane, bits(c.red), bits(c.green), bits(c.blue), bits(c.alpha)};
		for (int j = 0; j < 12; j++) *args++ = values[j];
	}
	MTLRenderPassDepthAttachmentDescriptor *z = d.depthAttachment; MTLRenderPassStencilAttachmentDescriptor *s = d.stencilAttachment;
	keep(_commands, z.texture); keep(_commands, s.texture);
	uint32_t values[] = {handle(z.texture), z.level, z.slice + z.depthPlane, z.loadAction, bits(z.clearDepth), handle(s.texture), s.level, s.slice + s.depthPlane, s.loadAction, s.clearStencil};
	for (int j = 0; j < 10; j++) *args++ = values[j];
}
- (void)endEncoding { if (!_is_child) emit(_commands, END_RENDER, 0); }
- (void)setRenderPipelineState:(id)p { keep(_commands, p); EMIT(PIPELINE, handle(p)); }

- (void)setVertexBuffer:(id)b offset:(NSUInteger)o atIndex:(NSUInteger)i { [self setBuffer:b offset:o atIndex:i stage:0]; } - (void)setFragmentBuffer:(id)b offset:(NSUInteger)o atIndex:(NSUInteger)i { [self setBuffer:b offset:o atIndex:i stage:1]; }
- (void)setVertexBufferOffset:(NSUInteger)o atIndex:(NSUInteger)i { [self setBuffer:_buffers[0][i] offset:o atIndex:i stage:0]; } - (void)setFragmentBufferOffset:(NSUInteger)o atIndex:(NSUInteger)i { [self setBuffer:_buffers[1][i] offset:o atIndex:i stage:1]; }
- (void)setVertexBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i { [self setBytes:b length:l atIndex:i stage:0]; } - (void)setFragmentBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i { [self setBytes:b length:l atIndex:i stage:1]; }
- (void)setVertexBuffers:(const id __unsafe_unretained *)b offsets:(const NSUInteger *)o withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setBuffer:b[i] offset:o[i] atIndex:r.location + i stage:0]; } - (void)setFragmentBuffers:(const id __unsafe_unretained *)b offsets:(const NSUInteger *)o withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setBuffer:b[i] offset:o[i] atIndex:r.location + i stage:1]; }

- (void)setVertexTexture:(id)t atIndex:(NSUInteger)i { [self setTexture:t atIndex:i stage:0]; } - (void)setFragmentTexture:(id)t atIndex:(NSUInteger)i { [self setTexture:t atIndex:i stage:1]; }
- (void)setVertexTextures:(const id __unsafe_unretained *)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setTexture:t[i] atIndex:r.location + i stage:0]; } - (void)setFragmentTextures:(const id __unsafe_unretained *)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setTexture:t[i] atIndex:r.location + i stage:1]; }
- (void)setVertexSamplerState:(id)t atIndex:(NSUInteger)i { [self setSampler:t atIndex:i stage:0]; } - (void)setFragmentSamplerState:(id)t atIndex:(NSUInteger)i { [self setSampler:t atIndex:i stage:1]; }
- (void)setFragmentSamplerState:(id)t lodMinClamp:(float)a lodMaxClamp:(float)b atIndex:(NSUInteger)i { [self setSampler:t atIndex:i stage:1]; } - (void)setVertexSamplerState:(id)t lodMinClamp:(float)a lodMaxClamp:(float)b atIndex:(NSUInteger)i { [self setSampler:t atIndex:i stage:0]; }
- (void)setVertexSamplerStates:(const id __unsafe_unretained *)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setSampler:t[i] atIndex:r.location + i stage:0]; } - (void)setFragmentSamplerStates:(const id __unsafe_unretained *)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setSampler:t[i] atIndex:r.location + i stage:1]; }

- (void)setViewport:(MTLViewport)v { EMIT(VIEWPORT, bits(v.originX), bits(v.originY), bits(v.width), bits(v.height), bits(v.znear), bits(v.zfar)); } - (void)setViewports:(const MTLViewport *)v count:(NSUInteger)c { if (c) [self setViewport:v[0]]; }
- (void)setScissorRect:(MTLScissorRect)r { EMIT(SCISSOR, r.x, r.y, r.width, r.height); } - (void)setScissorRects:(const MTLScissorRect *)r count:(NSUInteger)c { if (c) [self setScissorRect:r[0]]; }
- (void)setCullMode:(NSUInteger)m { EMIT(CULL_MODE, m); } - (void)setFrontFacingWinding:(NSUInteger)w { EMIT(WINDING, w); } - (void)setTriangleFillMode:(NSUInteger)m { EMIT(FILL_MODE, m); } - (void)setDepthClipMode:(NSUInteger)m { EMIT(DEPTH_CLIP, m); }
- (void)setDepthBias:(float)b slopeScale:(float)s clamp:(float)c { EMIT(DEPTH_BIAS, bits(b), bits(s), bits(c)); }
- (void)setDepthStencilState:(id)d { keep(_commands, d); EMIT(DEPTH_STENCIL, handle(d)); }
- (void)setStencilReferenceValue:(uint32_t)v { EMIT(STENCIL_REFERENCE, v, v); } - (void)setStencilFrontReferenceValue:(uint32_t)f backReferenceValue:(uint32_t)b { EMIT(STENCIL_REFERENCE, f, b); }
- (void)setBlendColorRed:(float)r green:(float)g blue:(float)b alpha:(float)a { EMIT(BLEND_COLOR, bits(r), bits(g), bits(b), bits(a)); }
- (void)setVisibilityResultMode:(NSUInteger)m offset:(NSUInteger)o {} - (void)setColorStoreAction:(NSUInteger)a atIndex:(NSUInteger)i {} - (void)setDepthStoreAction:(NSUInteger)a {} - (void)setStencilStoreAction:(NSUInteger)a {} - (void)useResource:(id)r usage:(NSUInteger)u {} - (void)useResource:(id)r usage:(NSUInteger)u stages:(NSUInteger)s {} - (void)useHeap:(id)h {} - (void)textureBarrier {} - (void)memoryBarrierWithScope:(NSUInteger)s afterStages:(NSUInteger)a beforeStages:(NSUInteger)b {}

- (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c instanceCount:(NSUInteger)i baseInstance:(NSUInteger)b { EMIT(DRAW, p, s, c, i, b); }
- (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c instanceCount:(NSUInteger)i { EMIT(DRAW, p, s, c, i, 0); }
- (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c { EMIT(DRAW, p, s, c, 1, 0); }
- (void)drawIndexedPrimitives:(NSUInteger)p indexCount:(NSUInteger)c indexType:(NSUInteger)t indexBuffer:(id)b indexBufferOffset:(NSUInteger)o instanceCount:(NSUInteger)i baseVertex:(NSInteger)v baseInstance:(NSUInteger)n { keep(_commands, b); EMIT(DRAW_INDEXED, p, c, t, handle(b), o, i, v, n); }
- (void)drawIndexedPrimitives:(NSUInteger)p indexCount:(NSUInteger)c indexType:(NSUInteger)t indexBuffer:(id)b indexBufferOffset:(NSUInteger)o instanceCount:(NSUInteger)i { [self drawIndexedPrimitives:p indexCount:c indexType:t indexBuffer:b indexBufferOffset:o instanceCount:i baseVertex:0 baseInstance:0]; }
- (void)drawIndexedPrimitives:(NSUInteger)p indexCount:(NSUInteger)c indexType:(NSUInteger)t indexBuffer:(id)b indexBufferOffset:(NSUInteger)o { [self drawIndexedPrimitives:p indexCount:c indexType:t indexBuffer:b indexBufferOffset:o instanceCount:1 baseVertex:0 baseInstance:0]; }
- (void)drawPrimitives:(NSUInteger)p indirectBuffer:(id)b indirectBufferOffset:(NSUInteger)o { keep(_commands, b); EMIT(DRAW_INDIRECT, p, handle(b), o); }
- (void)drawIndexedPrimitives:(NSUInteger)p indexType:(NSUInteger)t indexBuffer:(id)i indexBufferOffset:(NSUInteger)f indirectBuffer:(id)b indirectBufferOffset:(NSUInteger)o { keep(_commands, i); keep(_commands, b); EMIT(DRAW_INDEXED_INDIRECT, p, t, handle(i), f, handle(b), o); }
@end

/// Each of its encoders has its own list of commands, which get put together at
/// the end.
@interface IPParallelEncoder : IPEncoder
@end
@implementation IPParallelEncoder { NSMutableArray *_children; }
- (id)renderCommandEncoder {
	IPRenderEncoder *e = [IPRenderEncoder new]; e->_commands = [IPCommands new]; e->_is_child = YES;
	@synchronized(self) { if (!_children) _children = [NSMutableArray new]; [_children addObject:e->_commands]; }
	return e;
}
- (void)endEncoding {
	for (IPCommands *child in _children) {
		memcpy(emit(_commands, 0, child->_count) - 1, child->_words, child->_count * 4); _commands->_count--;
		[_commands->_objects addObjectsFromArray:child->_objects];
	}
	emit(_commands, END_RENDER, 0);
}
- (void)setColorStoreAction:(NSUInteger)a atIndex:(NSUInteger)i {} - (void)setDepthStoreAction:(NSUInteger)a {} - (void)setStencilStoreAction:(NSUInteger)a {}
@end

@interface IPBlitEncoder : IPEncoder <MTLBlitCommandEncoder>
@end
@implementation IPBlitEncoder
- (void)generateMipmapsForTexture:(id)t { keep(_commands, t); EMIT(GENERATE_MIPMAPS, handle(t)); }
- (void)fillBuffer:(id)b range:(NSRange)r value:(uint8_t)v { keep(_commands, b); EMIT(FILL_BUFFER, handle(b), r.location, r.length, v); }
- (void)copyFromBuffer:(id)a sourceOffset:(NSUInteger)o toBuffer:(id)b destinationOffset:(NSUInteger)p size:(NSUInteger)s { keep(_commands, a); keep(_commands, b); EMIT(COPY_BUFFER, handle(a), o, handle(b), p, s); }
- (void)copyFromBuffer:(id)b sourceOffset:(NSUInteger)o sourceBytesPerRow:(NSUInteger)r sourceBytesPerImage:(NSUInteger)i sourceSize:(MTLSize)z toTexture:(id)t destinationSlice:(NSUInteger)s destinationLevel:(NSUInteger)l destinationOrigin:(MTLOrigin)d { keep(_commands, b); keep(_commands, t); EMIT(COPY_BUFFER_TO_TEXTURE, handle(b), o, r, i, handle(t), s, l, d.x, d.y, d.z, z.width, z.height, z.depth); }
- (void)copyFromBuffer:(id)b sourceOffset:(NSUInteger)o sourceBytesPerRow:(NSUInteger)r sourceBytesPerImage:(NSUInteger)i sourceSize:(MTLSize)z toTexture:(id)t destinationSlice:(NSUInteger)s destinationLevel:(NSUInteger)l destinationOrigin:(MTLOrigin)d options:(NSUInteger)n { [self copyFromBuffer:b sourceOffset:o sourceBytesPerRow:r sourceBytesPerImage:i sourceSize:z toTexture:t destinationSlice:s destinationLevel:l destinationOrigin:d]; }
- (void)copyFromTexture:(id)t sourceSlice:(NSUInteger)s sourceLevel:(NSUInteger)l sourceOrigin:(MTLOrigin)o sourceSize:(MTLSize)z toBuffer:(id)b destinationOffset:(NSUInteger)f destinationBytesPerRow:(NSUInteger)r destinationBytesPerImage:(NSUInteger)i { keep(_commands, b); keep(_commands, t); EMIT(COPY_TEXTURE_TO_BUFFER, handle(t), s, l, o.x, o.y, o.z, z.width, z.height, z.depth, handle(b), f, r, i); }
- (void)copyFromTexture:(id)t sourceSlice:(NSUInteger)s sourceLevel:(NSUInteger)l sourceOrigin:(MTLOrigin)o sourceSize:(MTLSize)z toBuffer:(id)b destinationOffset:(NSUInteger)f destinationBytesPerRow:(NSUInteger)r destinationBytesPerImage:(NSUInteger)i options:(NSUInteger)n { [self copyFromTexture:t sourceSlice:s sourceLevel:l sourceOrigin:o sourceSize:z toBuffer:b destinationOffset:f destinationBytesPerRow:r destinationBytesPerImage:i]; }
- (void)copyFromTexture:(id)a sourceSlice:(NSUInteger)s sourceLevel:(NSUInteger)l sourceOrigin:(MTLOrigin)o sourceSize:(MTLSize)z toTexture:(id)b destinationSlice:(NSUInteger)p destinationLevel:(NSUInteger)q destinationOrigin:(MTLOrigin)d { keep(_commands, a); keep(_commands, b); EMIT(COPY_TEXTURE, handle(a), s, l, o.x, o.y, o.z, z.width, z.height, z.depth, handle(b), p, q, d.x, d.y, d.z); }
- (void)copyFromTexture:(IPTexture *)a sourceSlice:(NSUInteger)s sourceLevel:(NSUInteger)l toTexture:(IPTexture *)b destinationSlice:(NSUInteger)p destinationLevel:(NSUInteger)q sliceCount:(NSUInteger)c levelCount:(NSUInteger)n { for (NSUInteger i = 0; i < c; i++) for (NSUInteger j = 0; j < n; j++) [self copyFromTexture:a sourceSlice:s + i sourceLevel:l + j sourceOrigin:(MTLOrigin){0} sourceSize:(MTLSize){MAX(a.width >> (l + j), 1ul), MAX(a.height >> (l + j), 1ul), MAX(a.depth >> (l + j), 1ul)} toTexture:b destinationSlice:p + i destinationLevel:q + j destinationOrigin:(MTLOrigin){0}]; }
- (void)copyFromTexture:(IPTexture *)a toTexture:(IPTexture *)b { [self copyFromTexture:a sourceSlice:0 sourceLevel:0 toTexture:b destinationSlice:0 destinationLevel:0 sliceCount:(a.textureType == 5 ? 6 : a.arrayLength) levelCount:MIN(a.mipmapLevelCount, b.mipmapLevelCount)]; }
- (void)synchronizeResource:(id)r {} - (void)optimizeContentsForGPUAccess:(id)t {} - (void)optimizeContentsForCPUAccess:(id)t {}
@end

@interface IPComputeEncoder : IPEncoder <MTLComputeCommandEncoder>
@end
@implementation IPComputeEncoder
- (void)setComputePipelineState:(id)p { keep(_commands, p); EMIT(PIPELINE, handle(p)); }
- (void)setBuffer:(id)b offset:(NSUInteger)o atIndex:(NSUInteger)i { [self setBuffer:b offset:o atIndex:i stage:2]; } - (void)setBufferOffset:(NSUInteger)o atIndex:(NSUInteger)i { if (i < 31) [self setBuffer:_buffers[2][i] offset:o atIndex:i stage:2]; } - (void)setBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i { [self setBytes:b length:l atIndex:i stage:2]; }
- (void)setBuffers:(const id __unsafe_unretained *)b offsets:(const NSUInteger *)o withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setBuffer:b[i] offset:o[i] atIndex:r.location + i stage:2]; }
- (void)setTexture:(id)t atIndex:(NSUInteger)i { [self setTexture:t atIndex:i stage:2]; } - (void)setTextures:(const id __unsafe_unretained *)t withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setTexture:t[i] atIndex:r.location + i stage:2]; }
- (void)setSamplerState:(id)s atIndex:(NSUInteger)i { [self setSampler:s atIndex:i stage:2]; } - (void)setSamplerState:(id)s lodMinClamp:(float)a lodMaxClamp:(float)b atIndex:(NSUInteger)i { [self setSampler:s atIndex:i stage:2]; } - (void)setSamplerStates:(const id __unsafe_unretained *)s withRange:(NSRange)r { for (NSUInteger i = 0; i < r.length; i++) [self setSampler:s[i] atIndex:r.location + i stage:2]; }
- (void)setThreadgroupMemoryLength:(NSUInteger)l atIndex:(NSUInteger)i { EMIT(SHARED_LENGTH, i, l); }
- (NSUInteger)dispatchType { return 0; } - (void)setStageInRegion:(MTLRegion)r {} - (void)setImageblockWidth:(NSUInteger)w height:(NSUInteger)h {} - (void)useResource:(id)r usage:(NSUInteger)u {} - (void)useResources:(const id __unsafe_unretained *)r count:(NSUInteger)c usage:(NSUInteger)u {} - (void)useHeap:(id)h {} - (void)useHeaps:(const id __unsafe_unretained *)h count:(NSUInteger)c {} - (void)memoryBarrierWithScope:(NSUInteger)s {} - (void)memoryBarrierWithResources:(const id __unsafe_unretained *)r count:(NSUInteger)c {}
- (void)dispatchThreadgroups:(MTLSize)a threadsPerThreadgroup:(MTLSize)b { EMIT(DISPATCH, a.width, a.height, a.depth, b.width, b.height, b.depth, 0); }
- (void)dispatchThreads:(MTLSize)a threadsPerThreadgroup:(MTLSize)b { EMIT(DISPATCH, a.width, a.height, a.depth, b.width, b.height, b.depth, 1); }
- (void)dispatchThreadgroupsWithIndirectBuffer:(id)i indirectBufferOffset:(NSUInteger)o threadsPerThreadgroup:(MTLSize)b { keep(_commands, i); EMIT(DISPATCH_INDIRECT, handle(i), o, b.width, b.height, b.depth); }
@end

@interface IPCommandBuffer : IPMetalObject <MTLCommandBuffer> { @public IPCommands *_commands; id _queue; }
@end
@implementation IPCommandBuffer { NSMutableArray *_drawables, *_scheduled, *_completed; NSUInteger _status; double _time; }
- (id)commandQueue { return _queue; } - (NSUInteger)status { return _status; } - (NSError *)error { return nil; } - (BOOL)retainedReferences { return YES; } - (NSUInteger)errorOptions { return 0; } - (id)logs { return @[]; }
- (double)GPUStartTime { return _time; } - (double)GPUEndTime { return _time; } - (double)kernelStartTime { return _time; } - (double)kernelEndTime { return _time; }
- (void)enqueue { if (!_status) _status = 1; } - (void)waitUntilScheduled {} - (void)waitUntilCompleted {} - (void)pushDebugGroup:(NSString *)s {} - (void)popDebugGroup {}
- (void)encodeWaitForEvent:(id)e value:(uint64_t)v {} - (void)encodeSignalEvent:(IPEvent *)e value:(uint64_t)v { [self addCompletedHandler:^(id b) { e.signaledValue = v; }]; }
- (id)encoder:(Class)c { IPEncoder *e = [c new]; e->_commands = _commands; return e; }
- (id)renderCommandEncoderWithDescriptor:(MTLRenderPassDescriptor *)d { begin(_commands, d); return [self encoder:[IPRenderEncoder class]]; }
- (id)parallelRenderCommandEncoderWithDescriptor:(MTLRenderPassDescriptor *)d { begin(_commands, d); return [self encoder:[IPParallelEncoder class]]; }
- (id)blitCommandEncoder { return [self encoder:[IPBlitEncoder class]]; } - (id)blitCommandEncoderWithDescriptor:(id)d { return [self blitCommandEncoder]; }
- (id)computeCommandEncoder { emit(_commands, BEGIN_COMPUTE, 0); return [self encoder:[IPComputeEncoder class]]; } - (id)computeCommandEncoderWithDispatchType:(NSUInteger)t { return [self computeCommandEncoder]; } - (id)computeCommandEncoderWithDescriptor:(id)d { return [self computeCommandEncoder]; }
- (void)presentDrawable:(id)d { if (!d) return; if (!_drawables) _drawables = [NSMutableArray new]; [_drawables addObject:d]; } - (void)presentDrawable:(id)d atTime:(double)t { [self presentDrawable:d]; } - (void)presentDrawable:(id)d afterMinimumDuration:(double)t { [self presentDrawable:d]; }
- (void)addScheduledHandler:(void (^)(id))b { if (!_scheduled) _scheduled = [NSMutableArray new]; [_scheduled addObject:[b copy]]; } - (void)addCompletedHandler:(void (^)(id))b { if (!_completed) _completed = [NSMutableArray new]; [_completed addObject:[b copy]]; }
- (void)commit {
	if (_status >= 2) return;
	_status = 2; _time = CACurrentMediaTime();
	if (_commands->_count) _ipm_commit(_commands->_words, _commands->_count);
	for (id<MTLDrawable> d in _drawables) [d present];
	_status = 3; for (void (^b)(id) in _scheduled) b(self);
	_status = 4; for (void (^b)(id) in _completed) b(self);
	_scheduled = _completed = _drawables = nil; _commands = nil;
}
@end
@interface IPCommandQueue : IPMetalObject <MTLCommandQueue>
@end
@implementation IPCommandQueue
- (id)commandBuffer { IPCommandBuffer *b = [IPCommandBuffer new]; b->_commands = [IPCommands new]; b->_queue = self; return b; }
- (id)commandBufferWithUnretainedReferences { return [self commandBuffer]; } - (id)commandBufferWithDescriptor:(id)d { return [self commandBuffer]; } - (void)insertDebugCaptureBoundary {}
@end

// === Device ===

@implementation IPDevice
+ (IPDevice *)shared { static IPDevice *device; static dispatch_once_t once; dispatch_once(&once, ^{ if (_ipm_available()) device = [self new]; }); return device; }
- (NSString *)name { return @"iPain GPU"; } - (uint64_t)registryID { return 1; } - (BOOL)isLowPower { return NO; } - (BOOL)isHeadless { return NO; } - (BOOL)isRemovable { return NO; } - (BOOL)hasUnifiedMemory { return YES; } - (uint64_t)recommendedMaxWorkingSetSize { return 1ull << 30; } - (NSUInteger)currentAllocatedSize { return 0; } - (NSUInteger)maxBufferLength { return 1ul << 28; } - (NSUInteger)maxThreadgroupMemoryLength { return 16384; } - (MTLSize)maxThreadsPerThreadgroup { return MTLSizeMake(512, 512, 512); } - (NSUInteger)argumentBuffersSupport { return 0; } - (NSUInteger)readWriteTextureSupport { return 0; } - (NSUInteger)maxArgumentBufferSamplerCount { return 16; } - (BOOL)areProgrammableSamplePositionsSupported { return NO; } - (BOOL)areRasterOrderGroupsSupported { return NO; } - (BOOL)supportsShaderBarycentricCoordinates { return NO; } - (BOOL)supportsRaytracing { return NO; } - (BOOL)supportsDynamicLibraries { return NO; } - (BOOL)supportsFunctionPointers { return NO; } - (BOOL)supportsQueryTextureLOD { return NO; } - (BOOL)supports32BitFloatFiltering { return YES; } - (BOOL)supports32BitMSAA { return YES; } - (BOOL)supportsPullModelInterpolation { return NO; } - (BOOL)supportsBCTextureCompression { return YES; } - (NSArray *)counterSets { return nil; }
// What an iPhone 6 can do. Apps then avoid things that aren't supported here.
- (BOOL)supportsFeatureSet:(NSUInteger)s { return s <= 3 || s == 5 || s == 6 || s == 8 || s == 9 || s == 12 || s == 13; } - (BOOL)supportsFamily:(NSInteger)f { return f == 1001 || f == 1002 || f == 3001; } - (BOOL)supportsTextureSampleCount:(NSUInteger)c { return c == 1 || c == 2 || c == 4; } - (BOOL)supportsVertexAmplificationCount:(NSUInteger)c { return c == 1; } - (BOOL)supportsRasterizationRateMapWithLayerCount:(NSUInteger)c { return NO; }
- (BOOL)supportsCounterSampling:(NSUInteger)p { return NO; } - (MTLSizeAndAlign)heapBufferSizeAndAlignWithLength:(NSUInteger)l options:(NSUInteger)o { return (MTLSizeAndAlign){(l + 255) & ~255ul, 256}; } - (MTLSizeAndAlign)heapTextureSizeAndAlignWithDescriptor:(MTLTextureDescriptor *)d { NSUInteger s = d.width * d.height * MAX(d.depth, 1ul) * MAX(d.arrayLength, 1ul) * MAX(d.sampleCount, 1ul) * 16; return (MTLSizeAndAlign){(s * 4 / 3 + 65535) & ~65535ul, 65536}; } - (void)sampleTimestamps:(uint64_t *)c gpuTimestamp:(uint64_t *)g { *c = *g = (uint64_t)(CACurrentMediaTime() * 1e9); }
- (NSUInteger)minimumLinearTextureAlignmentForPixelFormat:(NSUInteger)f { return 64; } - (NSUInteger)minimumTextureBufferAlignmentForPixelFormat:(NSUInteger)f { return 64; } - (void)getDefaultSamplePositions:(void *)p count:(NSUInteger)c {}

- (id<MTLCommandQueue>)newCommandQueue { return [IPCommandQueue new]; } - (id)newCommandQueueWithMaxCommandBufferCount:(NSUInteger)c { return [IPCommandQueue new]; } - (id)newFence { return [IPEvent new]; } - (id)newEvent { return [IPEvent new]; } - (id)newSharedEvent { return [IPEvent new]; } - (id)newHeapWithDescriptor:(MTLHeapDescriptor *)d { IPHeap *h = [IPHeap new]; h->_size = d.size; h->_storage = d.storageMode; h->_type = d.type; return h; }

static IPBuffer *makeBuffer(void *contents, NSUInteger length, NSUInteger options) { IPBuffer *b = [IPBuffer new]; b->_contents = contents; b->_length = length; b->_storage = options >> 4 & 15; b->_handle = _ipm_buffer(contents, length, b->_storage == 2); return b; }
- (id<MTLBuffer>)newBufferWithLength:(NSUInteger)l options:(NSUInteger)o { if (!l) return nil; void *p = calloc(1, l); IPBuffer *b = makeBuffer(p, l, o); b->_owned = YES; return b; }
- (id<MTLBuffer>)newBufferWithBytes:(const void *)d length:(NSUInteger)l options:(NSUInteger)o { IPBuffer *b = (IPBuffer *)[self newBufferWithLength:l options:o]; if (b && d) memcpy(b->_contents, d, l); return b; }
- (id)newBufferWithBytesNoCopy:(void *)d length:(NSUInteger)l options:(NSUInteger)o deallocator:(void (^)(void *, NSUInteger))f { IPBuffer *b = makeBuffer(d, l, o); b->_deallocator = [f copy]; return b; }
- (id<MTLTexture>)newTextureWithDescriptor:(MTLTextureDescriptor *)d {
	uint32_t settings[] = {d.textureType, d.pixelFormat, d.width, d.height, d.depth, d.arrayLength, d.mipmapLevelCount, d.sampleCount};
	uint32_t handle = _ipm_texture(settings); if (!handle) return nil;
	IPTexture *t = [IPTexture new]; t->_handle = handle; t->_descriptor = [d copy]; return t;
}
- (id)newTextureWithDescriptor:(id)d iosurface:(void *)s plane:(NSUInteger)p { _ipm_missing("textures that share memory with other parts of iOS"); return nil; }
- (id<MTLSamplerState>)newSamplerStateWithDescriptor:(MTLSamplerDescriptor *)d {
	uint32_t args[] = {d.minFilter, d.magFilter, d.mipFilter, d.sAddressMode, d.tAddressMode, d.rAddressMode, d.maxAnisotropy, bits(d.lodMinClamp), bits(d.lodMaxClamp), d.compareFunction, d.borderColor};
	IPMetalObject *s = [IPMetalObject new]; s->_handle = _ipm_sampler(args); return (id)s;
}
- (id<MTLDepthStencilState>)newDepthStencilStateWithDescriptor:(MTLDepthStencilDescriptor *)d {
	uint32_t args[15] = {d.depthCompareFunction, d.depthWriteEnabled, d->_front || d->_back}; uint32_t *out = args + 3;
	for (int i = 0; i < 2; i++) {
		MTLStencilDescriptor *s = i ? d.backFaceStencil : d.frontFaceStencil;
		uint32_t values[] = {s.stencilCompareFunction, s.stencilFailureOperation, s.depthFailureOperation, s.depthStencilPassOperation, s.readMask, s.writeMask};
		for (int j = 0; j < 6; j++) *out++ = values[j];
	}
	IPMetalObject *s = [IPMetalObject new]; s->_handle = _ipm_depth_stencil(args, 15); return (id)s;
}

// Libraries
- (id)library:(const void *)bytes length:(NSUInteger)l error:(NSError **)e {
	char message[512] = "file not found"; uint32_t handle = bytes ? _ipm_library(bytes, l, message, sizeof message) : 0;
	if (!handle) { if (e) *e = IPMetalError(@"MTLLibraryErrorDomain", message); return nil; }
	IPLibrary *library = [IPLibrary new]; library->_handle = handle; return library;
}
- (id<MTLLibrary>)newLibraryWithFile:(NSString *)f error:(NSError **)e { NSData *d = f ? [NSData dataWithContentsOfFile:f] : nil; return [self library:d.bytes length:d.length error:e]; }
- (id)newLibraryWithURL:(id)u error:(NSError **)e { return [self newLibraryWithFile:[u path] error:e]; }
- (id)newDefaultLibraryWithBundle:(NSBundle *)b error:(NSError **)e { return [self newLibraryWithFile:[b pathForResource:@"default" ofType:@"metallib"] error:e]; }
- (id<MTLLibrary>)newDefaultLibrary { return [self newDefaultLibraryWithBundle:[NSBundle mainBundle] error:NULL]; }
size_t dispatch_data_get_size(id data); id dispatch_data_create_map(id data, const void **bytes, size_t *size);
- (id)newLibraryWithData:(id)d error:(NSError **)e {
	// This gets a dispatch_data_t, which is usually also NSData.
	if ([d respondsToSelector:@selector(bytes)]) return [self library:[d bytes] length:[d length] error:e];
	const void *bytes = NULL; size_t size = 0; id map = dispatch_data_create_map(d, &bytes, &size);
	id res = [self library:bytes length:size error:e]; map = nil; return res;
}
- (id<MTLLibrary>)newLibraryWithSource:(NSString *)s options:(id)o error:(NSError **)e {
	NSMutableString *all = [NSMutableString string]; NSDictionary *macros = [o preprocessorMacros]; for (id k in [macros allKeys]) [all appendFormat:@"#define %@ %@\n", k, macros[k]]; if (macros.count) { [all appendString:s]; s = all; }
	char message[1024] = "no source code"; uint32_t handle = s ? _ipm_compile(s.UTF8String, message, sizeof message) : 0;
	if (!handle) { if (e) *e = IPMetalError(@"MTLLibraryErrorDomain", message); return nil; } if (e) *e = nil;
	IPLibrary *library = [IPLibrary new]; library->_handle = handle; return library;
}
- (void)newLibraryWithSource:(NSString *)s options:(id)o completionHandler:(void (^)(id, NSError *))b { NSError *e = nil; id l = [self newLibraryWithSource:s options:o error:&e]; b(l, e); }

// Pipelines
- (id<MTLRenderPipelineState>)newRenderPipelineStateWithDescriptor:(MTLRenderPipelineDescriptor *)d error:(NSError **)e {
	IPFunction *vertex = (IPFunction *)d.vertexFunction, *fragment = (IPFunction *)d.fragmentFunction;
	char message[512] = "there's no vertex function"; uint32_t handle = 0;
	if (vertex) {
		uint32_t settings[1 + 1 + 8 * 8 + 1 + 31 * 7], *out = settings;
		*out++ = d.alphaToCoverageEnabled; *out++ = 8;
		for (int i = 0; i < 8; i++) {
			MTLRenderPipelineColorAttachmentDescriptor *a = [d.colorAttachments existing:i];
			uint32_t values[] = {a.blendingEnabled, a.pixelFormat ? a.writeMask : 0, a.rgbBlendOperation, a.alphaBlendOperation, a.sourceRGBBlendFactor, a.destinationRGBBlendFactor, a.sourceAlphaBlendFactor, a.destinationAlphaBlendFactor};
			for (int j = 0; j < 8; j++) *out++ = values[j];
		}
		uint32_t *count = out++; *count = 0;
		for (int i = 0; i < 31; i++) {
			MTLVertexAttributeDescriptor *a = [d.vertexDescriptor.attributes existing:i]; if (!a.format) continue;
			MTLVertexBufferLayoutDescriptor *l = d.vertexDescriptor.layouts[a.bufferIndex];
			uint32_t values[] = {i, a.format, a.offset, a.bufferIndex, l.stride, l.stepFunction, l.stepRate};
			for (int j = 0; j < 7; j++) *out++ = values[j];
			++*count;
		}
		uint32_t v[] = {vertex->_library->_handle, vertex->_index}, f[] = {fragment ? fragment->_library->_handle : 0, fragment ? fragment->_index : 0};
		handle = _ipm_pipeline(v, fragment ? f : NULL, settings, out - settings, message, sizeof message);
	}
	if (!handle) { if (e) *e = IPMetalError(@"MTLRenderPipelineErrorDomain", message); return nil; }
	IPMetalObject *p = [IPMetalObject new]; p->_handle = handle; p.label = d.label; return (id)p;
}
- (id)newRenderPipelineStateWithDescriptor:(id)d options:(NSUInteger)o reflection:(id __autoreleasing *)r error:(NSError **)e { if (r) *r = nil; return [self newRenderPipelineStateWithDescriptor:d error:e]; }
- (void)newRenderPipelineStateWithDescriptor:(id)d completionHandler:(void (^)(id, NSError *))b { NSError *e = nil; id p = [self newRenderPipelineStateWithDescriptor:d error:&e]; b(p, e); }
- (void)newRenderPipelineStateWithDescriptor:(id)d options:(NSUInteger)o completionHandler:(void (^)(id, id, NSError *))b { NSError *e = nil; id p = [self newRenderPipelineStateWithDescriptor:d error:&e]; b(p, nil, e); }
- (id)newComputePipelineStateWithFunction:(IPFunction *)f error:(NSError **)e {
	char message[1024] = "no function"; uint32_t handle = f ? _ipm_compute_pipeline(f->_library->_handle, f->_index, message, sizeof message) : 0;
	if (e) *e = handle ? nil : IPMetalError(@"MTLComputePipelineErrorDomain", message);
	if (!handle) return nil;
	IPComputePipeline *p = [IPComputePipeline new]; p->_handle = handle; return p;
}
- (id)newComputePipelineStateWithFunction:(id)f options:(NSUInteger)o reflection:(id __autoreleasing *)r error:(NSError **)e { if (r) *r = nil; return [self newComputePipelineStateWithFunction:f error:e]; } - (id)newComputePipelineStateWithDescriptor:(MTLComputePipelineDescriptor *)d options:(NSUInteger)o reflection:(id __autoreleasing *)r error:(NSError **)e { if (r) *r = nil; return [self newComputePipelineStateWithFunction:d.computeFunction error:e]; }
- (void)newComputePipelineStateWithFunction:(id)f completionHandler:(void (^)(id, NSError *))b { NSError *e = nil; id p = [self newComputePipelineStateWithFunction:f error:&e]; b(p, e); } - (void)newComputePipelineStateWithFunction:(id)f options:(NSUInteger)o completionHandler:(void (^)(id, id, NSError *))b { NSError *e = nil; id p = [self newComputePipelineStateWithFunction:f error:&e]; b(p, nil, e); } - (void)newComputePipelineStateWithDescriptor:(MTLComputePipelineDescriptor *)d options:(NSUInteger)o completionHandler:(void (^)(id, id, NSError *))b { [self newComputePipelineStateWithFunction:d.computeFunction options:o completionHandler:b]; }
@end
id<MTLDevice> MTLCreateSystemDefaultDevice(void) { return [IPDevice shared]; }

// === Layer ===

@interface IPDrawable : NSObject <CAMetalDrawable> { @public CAMetalLayer *_layer; id _texture; NSUInteger _number; NSMutableArray *_handlers; double _time; }
@end
@implementation IPDrawable
- (id)texture { return _texture; } - (CAMetalLayer *)layer { return _layer; } - (NSUInteger)drawableID { return _number; } - (double)presentedTime { return _time; }
- (void)present { _time = CACurrentMediaTime(); _ipm_present(handle(_texture), _layer); for (void (^b)(id) in _handlers) b(self); _handlers = nil; }
- (void)presentAtTime:(double)t { [self present]; } - (void)presentAfterMinimumDuration:(double)t { [self present]; } - (void)addPresentedHandler:(void (^)(id))b { if (!_handlers) _handlers = [NSMutableArray new]; [_handlers addObject:[b copy]]; }
@end
@implementation CAMetalLayer { CGSize _size; NSMutableArray *_textures; NSUInteger _next; }
@synthesize device = _device, pixelFormat = _pixelFormat, maximumDrawableCount = _maximumDrawableCount, framebufferOnly = _framebufferOnly, presentsWithTransaction = _presentsWithTransaction, allowsNextDrawableTimeout = _allowsNextDrawableTimeout, wantsExtendedDynamicRangeContent = _wantsExtendedDynamicRangeContent, colorspace = _colorspace;
- (instancetype)init { if ((self = [super init])) { _pixelFormat = MTLPixelFormatBGRA8Unorm; _maximumDrawableCount = 3; _framebufferOnly = _allowsNextDrawableTimeout = YES; self.opaque = YES; } return self; }
- (void)setDrawsAsynchronously:(BOOL)b {} - (BOOL)drawsAsynchronously { return NO; } - (BOOL)displaySyncEnabled { return YES; }
- (id)preferredDevice { return [IPDevice shared]; }
- (CGSize)drawableSize { if (_size.width > 0) return _size; CGSize s = self.bounds.size; CGFloat scale = self.contentsScale; return CGSizeMake(s.width * scale, s.height * scale); }
- (void)setDrawableSize:(CGSize)s { _size = s; }
- (id<CAMetalDrawable>)nextDrawable {
	CGSize s = self.drawableSize; NSUInteger w = s.width, h = s.height;
	if (!w || !h) return nil;
	if (!_textures) _textures = [NSMutableArray new];
	NSUInteger i = _next++ % 3; IPTexture *t = i < _textures.count ? _textures[i] : nil;
	if (!t || t.width != w || t.height != h || t.pixelFormat != _pixelFormat) {
		MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:_pixelFormat width:w height:h mipmapped:NO];
		d.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead; t = (IPTexture *)[[IPDevice shared] newTextureWithDescriptor:d];
		if (!t) return nil;
		if (i < _textures.count) _textures[i] = t; else [_textures addObject:t];
	}
	IPDrawable *d = [IPDrawable new]; d->_layer = self; d->_texture = t; d->_number = _next; return d;
}
@end

@interface MTLCommandBufferDescriptor : NSObject
@property(nonatomic) BOOL retainedReferences; @property(nonatomic) NSUInteger errorOptions; @property(nonatomic, retain) id logState;
@end
@implementation MTLCommandBufferDescriptor
@end
