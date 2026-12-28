/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Declarations for Metal and MetalKit. See ipain.h.
#pragma once
#import "ipain.h"

// === Values ===
typedef struct { NSUInteger x, y, z; } MTLOrigin;
typedef struct { NSUInteger width, height, depth; } MTLSize;
typedef struct { MTLOrigin origin; MTLSize size; } MTLRegion;
typedef struct { double originX, originY, width, height, znear, zfar; } MTLViewport;
typedef struct { NSUInteger x, y, width, height; } MTLScissorRect;
typedef struct { NSUInteger size, align; } MTLSizeAndAlign;
typedef struct { double red, green, blue, alpha; } MTLClearColor;
static inline MTLSize MTLSizeMake(NSUInteger w, NSUInteger h, NSUInteger d) { return (MTLSize){w, h, d}; }
static inline MTLRegion MTLRegionMake2D(NSUInteger x, NSUInteger y, NSUInteger w, NSUInteger h) { return (MTLRegion){{x, y, 0}, {w, h, 1}}; }
static inline MTLClearColor MTLClearColorMake(double r, double g, double b, double a) { return (MTLClearColor){r, g, b, a}; }

enum { MTLPixelFormatRGBA8Unorm = 70, MTLPixelFormatBGRA8Unorm = 80, MTLPixelFormatBGRA8Unorm_sRGB = 81, MTLPixelFormatDepth32Float = 252, MTLPixelFormatDepth32Float_Stencil8 = 260 };
enum { MTLPrimitiveTypePoint, MTLPrimitiveTypeLine, MTLPrimitiveTypeLineStrip, MTLPrimitiveTypeTriangle, MTLPrimitiveTypeTriangleStrip };
enum { MTLVertexFormatUChar4Normalized = 9, MTLVertexFormatFloat = 28, MTLVertexFormatFloat2, MTLVertexFormatFloat3, MTLVertexFormatFloat4 };
enum { MTLLoadActionDontCare, MTLLoadActionLoad, MTLLoadActionClear };
enum { MTLStoreActionDontCare, MTLStoreActionStore, MTLStoreActionMultisampleResolve };
enum { MTLCompareFunctionNever, MTLCompareFunctionLess, MTLCompareFunctionEqual, MTLCompareFunctionLessEqual, MTLCompareFunctionGreater, MTLCompareFunctionNotEqual, MTLCompareFunctionGreaterEqual, MTLCompareFunctionAlways };
enum { MTLBlendFactorZero, MTLBlendFactorOne, MTLBlendFactorSourceColor, MTLBlendFactorOneMinusSourceColor, MTLBlendFactorSourceAlpha, MTLBlendFactorOneMinusSourceAlpha };
enum { MTLVertexStepFunctionConstant, MTLVertexStepFunctionPerVertex, MTLVertexStepFunctionPerInstance };
enum { MTLTextureUsageShaderRead = 1, MTLTextureUsageRenderTarget = 4 };

@protocol MTLComputePipelineState, MTLComputeCommandEncoder, MTLDevice, MTLCommandQueue, MTLCommandBuffer, MTLRenderCommandEncoder, MTLBlitCommandEncoder, MTLBuffer, MTLTexture, MTLSamplerState, MTLDepthStencilState, MTLRenderPipelineState, MTLLibrary, MTLFunction, MTLDrawable, CAMetalDrawable;
@class CAMetalLayer, MTKView;

// === Descriptors ===
/// Metal has a class for each kind of array, but all of them are the same here.
@interface IPDescriptorArray<T> : NSObject
- (T)objectAtIndexedSubscript:(NSUInteger)i; - (void)setObject:(T)o atIndexedSubscript:(NSUInteger)i; - (void)reset;
@end
@interface MTLTextureDescriptor : NSObject
@property NSUInteger textureType, pixelFormat, width, height, depth, mipmapLevelCount, sampleCount, arrayLength, resourceOptions, cpuCacheMode, storageMode, hazardTrackingMode, usage; @property BOOL allowGPUOptimizedContents;
+ (MTLTextureDescriptor *)texture2DDescriptorWithPixelFormat:(NSUInteger)f width:(NSUInteger)w height:(NSUInteger)h mipmapped:(BOOL)m; + (MTLTextureDescriptor *)textureCubeDescriptorWithPixelFormat:(NSUInteger)f size:(NSUInteger)s mipmapped:(BOOL)m;
@end
@interface MTLSamplerDescriptor : NSObject
@property NSUInteger minFilter, magFilter, mipFilter, maxAnisotropy, sAddressMode, tAddressMode, rAddressMode, borderColor, compareFunction; @property float lodMinClamp, lodMaxClamp; @property BOOL normalizedCoordinates, lodAverage, supportArgumentBuffers; @property(copy) NSString *label;
@end
@interface MTLStencilDescriptor : NSObject
@property NSUInteger stencilCompareFunction, stencilFailureOperation, depthFailureOperation, depthStencilPassOperation; @property uint32_t readMask, writeMask;
@end
@interface MTLDepthStencilDescriptor : NSObject
@property NSUInteger depthCompareFunction; @property(getter=isDepthWriteEnabled) BOOL depthWriteEnabled; @property(copy, null_resettable) MTLStencilDescriptor *frontFaceStencil, *backFaceStencil; @property(copy) NSString *label;
@end
@interface MTLVertexAttributeDescriptor : NSObject
@property NSUInteger format, offset, bufferIndex;
@end
@interface MTLVertexBufferLayoutDescriptor : NSObject
@property NSUInteger stride, stepFunction, stepRate;
@end
@interface MTLVertexDescriptor : NSObject
@property(readonly) IPDescriptorArray<MTLVertexAttributeDescriptor *> *attributes; @property(readonly) IPDescriptorArray<MTLVertexBufferLayoutDescriptor *> *layouts; + (MTLVertexDescriptor *)vertexDescriptor; - (void)reset;
@end
@interface MTLRenderPipelineColorAttachmentDescriptor : NSObject
@property NSUInteger pixelFormat, sourceRGBBlendFactor, destinationRGBBlendFactor, rgbBlendOperation, sourceAlphaBlendFactor, destinationAlphaBlendFactor, alphaBlendOperation, writeMask; @property(getter=isBlendingEnabled) BOOL blendingEnabled;
@end
@interface MTLRenderPipelineDescriptor : NSObject
@property(copy) NSString *label; @property(retain) id<MTLFunction> vertexFunction, fragmentFunction; @property(copy) MTLVertexDescriptor *vertexDescriptor; @property NSUInteger sampleCount, rasterSampleCount, depthAttachmentPixelFormat, stencilAttachmentPixelFormat, inputPrimitiveTopology, maxTessellationFactor, tessellationPartitionMode, tessellationFactorFormat, tessellationControlPointIndexType, tessellationFactorStepFunction, tessellationOutputWindingOrder, maxVertexAmplificationCount; @property(getter=isAlphaToCoverageEnabled) BOOL alphaToCoverageEnabled; @property(getter=isAlphaToOneEnabled) BOOL alphaToOneEnabled; @property(getter=isRasterizationEnabled) BOOL rasterizationEnabled; @property BOOL tessellationFactorScaleEnabled, supportIndirectCommandBuffers; @property(copy) NSArray *binaryArchives; @property(readonly) IPDescriptorArray<MTLRenderPipelineColorAttachmentDescriptor *> *colorAttachments; @property(readonly) IPDescriptorArray *vertexBuffers, *fragmentBuffers;
- (void)reset;
@end
@interface MTLRenderPassAttachmentDescriptor : NSObject
@property(retain) id<MTLTexture> texture, resolveTexture; @property NSUInteger level, slice, depthPlane, resolveLevel, resolveSlice, resolveDepthPlane, loadAction, storeAction, storeActionOptions;
@end
@interface MTLRenderPassColorAttachmentDescriptor : MTLRenderPassAttachmentDescriptor
@property MTLClearColor clearColor;
@end
@interface MTLRenderPassDepthAttachmentDescriptor : MTLRenderPassAttachmentDescriptor
@property double clearDepth; @property NSUInteger depthResolveFilter;
@end
@interface MTLRenderPassStencilAttachmentDescriptor : MTLRenderPassAttachmentDescriptor
@property uint32_t clearStencil; @property NSUInteger stencilResolveFilter;
@end
@interface MTLRenderPassDescriptor : NSObject
+ (MTLRenderPassDescriptor *)renderPassDescriptor; @property(readonly) IPDescriptorArray<MTLRenderPassColorAttachmentDescriptor *> *colorAttachments; @property(copy, null_resettable) MTLRenderPassDepthAttachmentDescriptor *depthAttachment; @property(copy, null_resettable) MTLRenderPassStencilAttachmentDescriptor *stencilAttachment; @property(retain) id<MTLBuffer> visibilityResultBuffer; @property NSUInteger renderTargetArrayLength, imageblockSampleLength, threadgroupMemoryLength, tileWidth, tileHeight, defaultRasterSampleCount, renderTargetWidth, renderTargetHeight;
@end

// === Objects ===
@protocol MTLDevice <NSObject>
@property(readonly) NSString *name;
- (id<MTLCommandQueue>)newCommandQueue; - (id<MTLBuffer>)newBufferWithLength:(NSUInteger)l options:(NSUInteger)o; - (id<MTLBuffer>)newBufferWithBytes:(const void *)b length:(NSUInteger)l options:(NSUInteger)o; - (id<MTLTexture>)newTextureWithDescriptor:(MTLTextureDescriptor *)d; - (id<MTLSamplerState>)newSamplerStateWithDescriptor:(MTLSamplerDescriptor *)d; - (id<MTLDepthStencilState>)newDepthStencilStateWithDescriptor:(MTLDepthStencilDescriptor *)d; - (id<MTLLibrary>)newDefaultLibrary; - (id<MTLLibrary>)newLibraryWithFile:(NSString *)f error:(NSError **)e; - (id<MTLLibrary>)newLibraryWithSource:(NSString *)s options:(id)o error:(NSError **)e; - (id<MTLRenderPipelineState>)newRenderPipelineStateWithDescriptor:(MTLRenderPipelineDescriptor *)d error:(NSError **)e; - (id<MTLComputePipelineState>)newComputePipelineStateWithFunction:(id<MTLFunction>)f error:(NSError **)e; - (BOOL)supportsFamily:(NSInteger)f;
@end
@protocol MTLCommandQueue <NSObject>
@property(copy) NSString *label; - (id<MTLCommandBuffer>)commandBuffer;
@end
@protocol MTLCommandBuffer <NSObject>
@property(copy) NSString *label; - (id<MTLRenderCommandEncoder>)renderCommandEncoderWithDescriptor:(MTLRenderPassDescriptor *)d; - (id<MTLBlitCommandEncoder>)blitCommandEncoder; - (id<MTLComputeCommandEncoder>)computeCommandEncoder; - (void)presentDrawable:(id<MTLDrawable>)d; - (void)addCompletedHandler:(void (^)(id<MTLCommandBuffer>))b; - (void)commit; - (void)waitUntilCompleted;
@end
@protocol MTLCommandEncoder <NSObject>
@property(copy) NSString *label; - (void)endEncoding;
@end
@protocol MTLRenderCommandEncoder <MTLCommandEncoder>
- (void)setRenderPipelineState:(id<MTLRenderPipelineState>)p; - (void)setVertexBuffer:(id<MTLBuffer>)b offset:(NSUInteger)o atIndex:(NSUInteger)i; - (void)setVertexBufferOffset:(NSUInteger)o atIndex:(NSUInteger)i; - (void)setVertexBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i; - (void)setFragmentBuffer:(id<MTLBuffer>)b offset:(NSUInteger)o atIndex:(NSUInteger)i; - (void)setFragmentBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i; - (void)setFragmentTexture:(id<MTLTexture>)t atIndex:(NSUInteger)i; - (void)setFragmentSamplerState:(id<MTLSamplerState>)s atIndex:(NSUInteger)i; - (void)setViewport:(MTLViewport)v; - (void)setScissorRect:(MTLScissorRect)r; - (void)setCullMode:(NSUInteger)m; - (void)setFrontFacingWinding:(NSUInteger)w; - (void)setDepthStencilState:(id<MTLDepthStencilState>)d;
- (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c; - (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c instanceCount:(NSUInteger)i; - (void)drawPrimitives:(NSUInteger)p vertexStart:(NSUInteger)s vertexCount:(NSUInteger)c instanceCount:(NSUInteger)i baseInstance:(NSUInteger)b; - (void)drawIndexedPrimitives:(NSUInteger)p indexCount:(NSUInteger)c indexType:(NSUInteger)t indexBuffer:(id<MTLBuffer>)b indexBufferOffset:(NSUInteger)o; - (void)drawIndexedPrimitives:(NSUInteger)p indexCount:(NSUInteger)c indexType:(NSUInteger)t indexBuffer:(id<MTLBuffer>)b indexBufferOffset:(NSUInteger)o instanceCount:(NSUInteger)i;
@end
@protocol MTLBlitCommandEncoder <MTLCommandEncoder>
- (void)generateMipmapsForTexture:(id<MTLTexture>)t; - (void)copyFromTexture:(id<MTLTexture>)t sourceSlice:(NSUInteger)s sourceLevel:(NSUInteger)l sourceOrigin:(MTLOrigin)o sourceSize:(MTLSize)z toBuffer:(id<MTLBuffer>)b destinationOffset:(NSUInteger)f destinationBytesPerRow:(NSUInteger)r destinationBytesPerImage:(NSUInteger)i; - (void)copyFromBuffer:(id<MTLBuffer>)a sourceOffset:(NSUInteger)o toBuffer:(id<MTLBuffer>)b destinationOffset:(NSUInteger)p size:(NSUInteger)s; - (void)fillBuffer:(id<MTLBuffer>)b range:(NSRange)r value:(uint8_t)v;
@end
@protocol MTLComputePipelineState <NSObject>
@property(readonly) NSUInteger maxTotalThreadsPerThreadgroup, threadExecutionWidth;
@end
@protocol MTLComputeCommandEncoder <MTLCommandEncoder>
- (void)setComputePipelineState:(id<MTLComputePipelineState>)p; - (void)setBuffer:(id<MTLBuffer>)b offset:(NSUInteger)o atIndex:(NSUInteger)i; - (void)setBytes:(const void *)b length:(NSUInteger)l atIndex:(NSUInteger)i; - (void)setTexture:(id<MTLTexture>)t atIndex:(NSUInteger)i; - (void)setSamplerState:(id<MTLSamplerState>)s atIndex:(NSUInteger)i; - (void)setThreadgroupMemoryLength:(NSUInteger)l atIndex:(NSUInteger)i;
- (void)dispatchThreadgroups:(MTLSize)a threadsPerThreadgroup:(MTLSize)b; - (void)dispatchThreads:(MTLSize)a threadsPerThreadgroup:(MTLSize)b; - (void)dispatchThreadgroupsWithIndirectBuffer:(id<MTLBuffer>)i indirectBufferOffset:(NSUInteger)o threadsPerThreadgroup:(MTLSize)b;
@end
@protocol MTLBuffer <NSObject>
@property(readonly) NSUInteger length; - (void *)contents;
@end
@protocol MTLTexture <NSObject>
@property(readonly) NSUInteger width, height, pixelFormat, mipmapLevelCount; - (id<MTLTexture>)newTextureViewWithPixelFormat:(NSUInteger)f; - (void)replaceRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l withBytes:(const void *)b bytesPerRow:(NSUInteger)p; - (void)getBytes:(void *)b bytesPerRow:(NSUInteger)p fromRegion:(MTLRegion)r mipmapLevel:(NSUInteger)l;
@end
@protocol MTLSamplerState <NSObject> @end
@protocol MTLDepthStencilState <NSObject> @end
@protocol MTLRenderPipelineState <NSObject> @end
@protocol MTLFunction <NSObject>
@property(readonly) NSString *name;
@end
@protocol MTLLibrary <NSObject>
@property(readonly) NSArray *functionNames; - (id<MTLFunction>)newFunctionWithName:(NSString *)n; - (id<MTLFunction>)newFunctionWithName:(NSString *)n constantValues:(id)v error:(NSError **)e;
@end
@protocol MTLDrawable <NSObject>
- (void)present;
@end
@protocol CAMetalDrawable <MTLDrawable>
@property(readonly) id<MTLTexture> texture; @property(readonly) CAMetalLayer *layer;
@end
@interface CAMetalLayer : CALayer
@property(retain) id<MTLDevice> device; @property NSUInteger pixelFormat, maximumDrawableCount; @property BOOL framebufferOnly, presentsWithTransaction, allowsNextDrawableTimeout, wantsExtendedDynamicRangeContent; @property CGSize drawableSize; @property void *colorspace; - (id<CAMetalDrawable>)nextDrawable;
@end
@protocol MTKViewDelegate <NSObject>
- (void)mtkView:(MTKView *)v drawableSizeWillChange:(CGSize)s; - (void)drawInMTKView:(MTKView *)v;
@end
@interface MTKView : UIView
@property(nonatomic, retain) id<MTLDevice> device; @property(nonatomic, weak) id<MTKViewDelegate> delegate; @property(nonatomic) NSUInteger colorPixelFormat, depthStencilPixelFormat, sampleCount, depthStencilAttachmentTextureUsage, multisampleColorAttachmentTextureUsage; @property(nonatomic) MTLClearColor clearColor; @property(nonatomic) double clearDepth; @property(nonatomic) uint32_t clearStencil; @property(nonatomic) NSInteger preferredFramesPerSecond; @property(nonatomic) BOOL enableSetNeedsDisplay, autoResizeDrawable, framebufferOnly, presentsWithTransaction; @property(nonatomic, getter=isPaused) BOOL paused; @property(nonatomic) CGSize drawableSize; @property(nonatomic) void *colorspace;
@property(nonatomic, readonly) id<CAMetalDrawable> currentDrawable; @property(nonatomic, readonly) MTLRenderPassDescriptor *currentRenderPassDescriptor; @property(nonatomic, readonly) id<MTLTexture> depthStencilTexture, multisampleColorTexture; @property(nonatomic, readonly) id preferredDevice;
- (instancetype)initWithFrame:(CGRect)f device:(id<MTLDevice>)d; - (void)draw; - (void)releaseDrawables;
@end
@interface MTKTextureLoader : NSObject
- (instancetype)initWithDevice:(id<MTLDevice>)d; - (id<MTLTexture>)newTextureWithCGImage:(CGImageRef)i options:(NSDictionary *)o error:(NSError **)e;
@end
__attribute__((ns_returns_retained)) id<MTLDevice> MTLCreateSystemDefaultDevice(void);
