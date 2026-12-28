/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Declarations for OpenGL ES and GLKit, as far as iPain and its demos use them.
#pragma once
#import "ipain.h"
typedef unsigned int GLuint, GLenum, GLbitfield; typedef int GLint, GLsizei; typedef float GLfloat; typedef unsigned char GLubyte, GLboolean; typedef long GLsizeiptr, GLintptr;
enum { GL_TRIANGLES = 4, GL_TRIANGLE_STRIP = 5, GL_FRAMEBUFFER = 0x8D40, GL_RENDERBUFFER = 0x8D41, GL_COLOR_ATTACHMENT0 = 0x8CE0, GL_DEPTH_ATTACHMENT = 0x8D00, GL_STENCIL_ATTACHMENT = 0x8D20, GL_TEXTURE_2D = 0xDE1, GL_TEXTURE_MAG_FILTER = 0x2800, GL_TEXTURE_MIN_FILTER, GL_TEXTURE_WRAP_S, GL_TEXTURE_WRAP_T, GL_LINEAR = 0x2601, GL_NEAREST = 0x2600, GL_CLAMP_TO_EDGE = 0x812F, GL_RGBA = 0x1908, GL_UNSIGNED_BYTE = 0x1401, GL_UNSIGNED_SHORT = 0x1403, GL_FLOAT = 0x1406, GL_ARRAY_BUFFER = 0x8892, GL_ELEMENT_ARRAY_BUFFER, GL_STATIC_DRAW = 0x88E4, GL_DEPTH_TEST = 0xB71, GL_BLEND = 0xBE2, GL_COLOR_BUFFER_BIT = 0x4000, GL_DEPTH_BUFFER_BIT = 0x100 };
void glDeleteFramebuffers(GLsizei, const GLuint *); void glDeleteRenderbuffers(GLsizei, const GLuint *); void glGenFramebuffers(GLsizei, GLuint *); void glGenRenderbuffers(GLsizei, GLuint *); void glBindFramebuffer(GLenum, GLuint); void glBindRenderbuffer(GLenum, GLuint); void glFramebufferRenderbuffer(GLenum, GLenum, GLenum, GLuint); void glFramebufferTexture2D(GLenum, GLenum, GLenum, GLuint, GLint); GLenum glCheckFramebufferStatus(GLenum);
void glRenderbufferStorage(GLenum, GLenum, GLsizei, GLsizei); void glRenderbufferStorageMultisampleAPPLE(GLenum, GLsizei, GLenum, GLsizei, GLsizei); void glResolveMultisampleFramebufferAPPLE(void);
void glViewport(GLint, GLint, GLsizei, GLsizei); void glClear(GLbitfield); void glClearColor(GLfloat, GLfloat, GLfloat, GLfloat); void glEnable(GLenum); void glDisable(GLenum); void glBlendFunc(GLenum, GLenum); void glFlush(void); void glFinish(void); GLenum glGetError(void); const GLubyte *glGetString(GLenum); void glGetIntegerv(GLenum, GLint *); void glPixelStorei(GLenum, GLint); void glReadPixels(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, void *);
void glGenTextures(GLsizei, GLuint *); void glDeleteTextures(GLsizei, const GLuint *); void glBindTexture(GLenum, GLuint); void glActiveTexture(GLenum); void glTexParameteri(GLenum, GLenum, GLint); void glTexImage2D(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *); void glTexSubImage2D(GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, const void *); void glCompressedTexImage2D(GLenum, GLint, GLenum, GLsizei, GLsizei, GLint, GLsizei, const void *); void glGenerateMipmap(GLenum);
GLuint glCreateShader(GLenum); void glShaderSource(GLuint, GLsizei, const char *const *, const GLint *); void glCompileShader(GLuint); void glGetShaderiv(GLuint, GLenum, GLint *); void glGetShaderInfoLog(GLuint, GLsizei, GLsizei *, char *); GLuint glCreateProgram(void); void glDeleteProgram(GLuint); void glAttachShader(GLuint, GLuint); void glBindAttribLocation(GLuint, GLuint, const char *); void glLinkProgram(GLuint); void glGetProgramiv(GLuint, GLenum, GLint *); void glGetProgramInfoLog(GLuint, GLsizei, GLsizei *, char *); void glUseProgram(GLuint); GLint glGetUniformLocation(GLuint, const char *); GLint glGetAttribLocation(GLuint, const char *);
void glUniform1i(GLint, GLint); void glUniform1f(GLint, GLfloat); void glUniform2f(GLint, GLfloat, GLfloat); void glUniform3f(GLint, GLfloat, GLfloat, GLfloat); void glUniform4f(GLint, GLfloat, GLfloat, GLfloat, GLfloat); void glUniform1iv(GLint, GLsizei, const GLint *); void glUniform3fv(GLint, GLsizei, const GLfloat *); void glUniform4fv(GLint, GLsizei, const GLfloat *); void glUniformMatrix3fv(GLint, GLsizei, GLboolean, const GLfloat *); void glUniformMatrix4fv(GLint, GLsizei, GLboolean, const GLfloat *);
void glGenBuffers(GLsizei, GLuint *); void glBindBuffer(GLenum, GLuint); void glBufferData(GLenum, GLsizeiptr, const void *, GLenum); void glBufferSubData(GLenum, GLintptr, GLsizeiptr, const void *); void glEnableVertexAttribArray(GLuint); void glDisableVertexAttribArray(GLuint); void glVertexAttribPointer(GLuint, GLint, GLenum, GLboolean, GLsizei, const void *); void glVertexAttrib4f(GLuint, GLfloat, GLfloat, GLfloat, GLfloat); void glDrawArrays(GLenum, GLint, GLsizei); void glDrawElements(GLenum, GLsizei, GLenum, const void *); void glGenVertexArraysOES(GLsizei, GLuint *); void glBindVertexArrayOES(GLuint); void *glMapBufferOES(GLenum, GLenum); GLboolean glUnmapBufferOES(GLenum);
// OpenGL ES 3
void glGenVertexArrays(GLsizei, GLuint *); void glBindVertexArray(GLuint); void glVertexAttribDivisor(GLuint, GLuint); void glDrawArraysInstanced(GLenum, GLint, GLsizei, GLsizei); void glDrawElementsInstanced(GLenum, GLsizei, GLenum, const void *, GLsizei); GLuint glGetUniformBlockIndex(GLuint, const char *); void glUniformBlockBinding(GLuint, GLuint, GLuint); void glBindBufferBase(GLenum, GLuint, GLuint); void *glMapBufferRange(GLenum, GLintptr, GLsizeiptr, GLbitfield); GLboolean glUnmapBuffer(GLenum); void glFlushMappedBufferRange(GLenum, GLintptr, GLsizeiptr); void glTransformFeedbackVaryings(GLuint, GLsizei, const char *const *, GLenum); void glBeginTransformFeedback(GLenum); void glEndTransformFeedback(void);
void glTexStorage2D(GLenum, GLsizei, GLenum, GLsizei, GLsizei); void glTexImage3D(GLenum, GLint, GLint, GLsizei, GLsizei, GLsizei, GLint, GLenum, GLenum, const void *); void glBlitFramebuffer(GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLint, GLbitfield, GLenum); void glDrawBuffers(GLsizei, const GLenum *); void glReadBuffer(GLenum); void *glFenceSync(GLenum, GLbitfield); GLenum glClientWaitSync(void *, GLbitfield, unsigned long long); void glDeleteSync(void *);

@interface EAGLSharegroup : NSObject
@end
@interface EAGLContext : NSObject
- (instancetype)initWithAPI:(NSUInteger)a; - (instancetype)initWithAPI:(NSUInteger)a sharegroup:(EAGLSharegroup *)g; + (BOOL)setCurrentContext:(EAGLContext *)c; + (EAGLContext *)currentContext; - (BOOL)renderbufferStorage:(NSUInteger)t fromDrawable:(id)d; - (BOOL)presentRenderbuffer:(NSUInteger)t; @property(readonly) EAGLSharegroup *sharegroup; @property(readonly) NSUInteger API;
@end
@interface CAEAGLLayer : CALayer
@property(copy) NSDictionary *drawableProperties;
@end
extern NSString *const kEAGLDrawablePropertyRetainedBacking, *const kEAGLDrawablePropertyColorFormat, *const kEAGLColorFormatRGBA8, *const kEAGLColorFormatRGB565, *const kEAGLColorFormatSRGBA8;

typedef union { float m[16]; } __attribute__((aligned(16))) GLKMatrix4; typedef union { float m[9]; } GLKMatrix3; typedef union { float v[2]; } __attribute__((aligned(8))) GLKVector2; typedef union { float v[3]; } GLKVector3; typedef union { float v[4]; } __attribute__((aligned(16))) GLKVector4; typedef union { float q[4]; } __attribute__((aligned(16))) GLKQuaternion;
@class GLKView, GLKViewController;
@protocol GLKViewDelegate
- (void)glkView:(GLKView *)v drawInRect:(CGRect)r;
@end
@protocol GLKViewControllerDelegate
- (void)glkViewControllerUpdate:(GLKViewController *)c;
@end
@interface GLKView : UIView
- (instancetype)initWithFrame:(CGRect)f context:(EAGLContext *)c; - (void)bindDrawable; - (void)deleteDrawable; - (void)display;
@property(weak, nonatomic) id<GLKViewDelegate> delegate; @property(nonatomic) EAGLContext *context; @property(readonly) NSInteger drawableWidth, drawableHeight; @property(nonatomic) int drawableColorFormat, drawableDepthFormat, drawableStencilFormat, drawableMultisample; @property(nonatomic) BOOL enableSetNeedsDisplay; @property(readonly) UIImage *snapshot;
@end
@interface GLKViewController : UIViewController
@property(weak, nonatomic) id<GLKViewControllerDelegate> delegate; @property(nonatomic) NSInteger preferredFramesPerSecond; @property(readonly) NSInteger framesPerSecond, framesDisplayed; @property(nonatomic, getter=isPaused) BOOL paused; @property(nonatomic) BOOL pauseOnWillResignActive, resumeOnDidBecomeActive; @property(readonly) NSTimeInterval timeSinceFirstResume, timeSinceLastResume, timeSinceLastUpdate, timeSinceLastDraw;
@end
@interface GLKTextureInfo : NSObject
@property(readonly) GLuint name, width, height;
@end
@interface GLKTextureLoader : NSObject
+ (GLKTextureInfo *)textureWithCGImage:(CGImageRef)i options:(NSDictionary *)o error:(NSError **)e; + (GLKTextureInfo *)textureWithContentsOfFile:(NSString *)p options:(NSDictionary *)o error:(NSError **)e;
@end
@interface GLKEffectProperty : NSObject
@end
@interface GLKEffectPropertyTransform : GLKEffectProperty
@property(nonatomic) GLKMatrix4 modelviewMatrix, projectionMatrix; @property(readonly) GLKMatrix3 normalMatrix;
@end
@interface GLKEffectPropertyTexture : GLKEffectProperty
@property(nonatomic) BOOL enabled; @property(nonatomic) GLuint name; @property(nonatomic) GLenum target; @property(nonatomic) int envMode;
@end
@interface GLKEffectPropertyLight : GLKEffectProperty
@property(nonatomic) BOOL enabled; @property(nonatomic) GLKVector4 position, ambientColor, diffuseColor, specularColor; @property(nonatomic) GLKVector3 spotDirection; @property(nonatomic) float spotExponent, spotCutoff, constantAttenuation, linearAttenuation, quadraticAttenuation; @property(nonatomic) GLKEffectPropertyTransform *transform;
@end
@interface GLKEffectPropertyMaterial : GLKEffectProperty
@property(nonatomic) GLKVector4 ambientColor, diffuseColor, specularColor, emissiveColor; @property(nonatomic) float shininess;
@end
@interface GLKEffectPropertyFog : GLKEffectProperty
@property(nonatomic) BOOL enabled; @property(nonatomic) int mode; @property(nonatomic) GLKVector4 color; @property(nonatomic) float density, start, end;
@end
@interface GLKBaseEffect : NSObject
- (void)prepareToDraw;
@property(nonatomic) BOOL colorMaterialEnabled, lightModelTwoSided, useConstantColor; @property(readonly) GLKEffectPropertyTransform *transform; @property(readonly) GLKEffectPropertyLight *light0, *light1, *light2; @property(nonatomic) int lightingType; @property(nonatomic) GLKVector4 lightModelAmbientColor, constantColor; @property(readonly) GLKEffectPropertyMaterial *material; @property(readonly) GLKEffectPropertyTexture *texture2d0, *texture2d1; @property(nonatomic) NSArray *textureOrder; @property(readonly) GLKEffectPropertyFog *fog; @property(nonatomic, copy) NSString *label;
@end
