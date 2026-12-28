/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// Demo for OpenGL ES. The upper half draws with OpenGL ES 2 in the way that 2D
// engines do it (sprites in client memory, additive particles), the lower half
// with OpenGL ES 3 in a GLKView (instancing, uniform buffers). It also checks
// what many functions do, and logs the results.
#import "ipain_gl.h"
@interface UIView (Scale)
@property CGFloat contentScaleFactor;
@end
static int strncmp_(const char *a, const char *b, size_t n) { for (; n--; a++, b++) if (*a != *b) return 1; return 0; }
static void result(const char *what, BOOL ok) { NSLog(@"%s: %s", what, ok ? "ok" : "WRONG"); }
static GLuint program(const char *v, const char *f, const char *feedback) {
	const char *sources[] = {v, f}; GLenum types[] = {0x8B31, 0x8B30}; GLuint p = glCreateProgram(); int ok; char log[600];
	for (int i = 0; i < 2; i++) { GLuint s = glCreateShader(types[i]); glShaderSource(s, 1, &sources[i], NULL); glCompileShader(s); glGetShaderiv(s, 0x8B81, &ok); if (!ok) { glGetShaderInfoLog(s, 600, NULL, log); NSLog(@"shader: %s", log); } glAttachShader(p, s); }
	const char *names[] = {"a_position", "a_color", "a_texCoord"}; for (int i = 0; i < 3; i++) if (strncmp_("#version", v, 8)) glBindAttribLocation(p, i, names[i]);
	if (feedback) glTransformFeedbackVaryings(p, 1, &feedback, 0x8C8C);
	glLinkProgram(p); glGetProgramiv(p, 0x8B82, &ok); if (!ok) { glGetProgramInfoLog(p, 600, NULL, log); NSLog(@"program: %s", log); }
	return p;
}
static BOOL pixel(int x, int y, int r, int g, int b, int a) { uint8_t p[4] = {1, 2, 3, 4}; glReadPixels(x, y, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, p); int d[] = {p[0] - r, p[1] - g, p[2] - b, p[3] - a}; for (int i = 0; i < 4; i++) if (d[i] > 3 || d[i] < -3) { NSLog(@"pixel %d,%d is %d %d %d %d instead of %d %d %d %d", x, y, p[0], p[1], p[2], p[3], r, g, b, a); return NO; } return YES; }

typedef struct { float x, y, z; uint8_t c[4]; float u, v; } Vertex;
static const char spriteV[] = "attribute vec4 a_position; attribute vec2 a_texCoord; attribute vec4 a_color; uniform mat4 CC_MVPMatrix;\n#ifdef GL_ES\nvarying lowp vec4 v_fragmentColor; varying mediump vec2 v_texCoord;\n#else\nvarying vec4 v_fragmentColor; varying vec2 v_texCoord;\n#endif\nvoid main() { gl_Position = CC_MVPMatrix * a_position; v_fragmentColor = a_color; v_texCoord = a_texCoord; }";
static const char spriteF[] = "#ifdef GL_ES\nprecision lowp float;\n#endif\nvarying vec4 v_fragmentColor; varying vec2 v_texCoord; uniform sampler2D CC_Texture0;\nvoid main() { gl_FragColor = v_fragmentColor * texture2D(CC_Texture0, v_texCoord); }";
@interface SpriteView : UIView { EAGLContext *_context; GLuint _framebuffer, _color, _depth, _program, _texture, _target, _targetFramebuffer; int _w, _h, _frame; float _squash; CADisplayLink *_link; Vertex _quads[4 * 400]; unsigned short _indices[6 * 400]; } @end
@implementation SpriteView
+ (Class)layerClass { return [CAEAGLLayer class]; }
- (instancetype)initWithFrame:(CGRect)f {
	self = [super initWithFrame:f]; self.contentScaleFactor = [UIScreen mainScreen].scale;
	CAEAGLLayer *l = (CAEAGLLayer *)self.layer; l.opaque = YES; l.drawableProperties = @{kEAGLDrawablePropertyRetainedBacking: @NO, kEAGLDrawablePropertyColorFormat: kEAGLColorFormatRGBA8};
	_context = [[EAGLContext alloc] initWithAPI:2]; [EAGLContext setCurrentContext:_context];
	NSLog(@"%s, %s, API %d", glGetString(0x1F02), glGetString(0x1F00), (int)_context.API);
	glGenFramebuffers(1, &_framebuffer); glGenRenderbuffers(1, &_color); glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer); glBindRenderbuffer(GL_RENDERBUFFER, _color);
	result("layer storage", [_context renderbufferStorage:GL_RENDERBUFFER fromDrawable:l]);
	glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, _color); glGetIntegerv_(0x8D42, &_w); glGetIntegerv_(0x8D43, &_h);
	glGenRenderbuffers(1, &_depth); glBindRenderbuffer(GL_RENDERBUFFER, _depth); glRenderbufferStorage(GL_RENDERBUFFER, 0x88F0, _w, _h); glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, _depth); glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, _depth); glBindRenderbuffer(GL_RENDERBUFFER, _color);
	NSLog(@"size %d x %d", _w, _h); result("framebuffer", glCheckFramebufferStatus(GL_FRAMEBUFFER) == 0x8CD5 && _w == f.size.width * self.contentScaleFactor);
	_program = program(spriteV, spriteF, NULL);
	uint32_t *pixels = malloc(64 * 64 * 4);
	for (int y = 0; y < 64; y++) for (int x = 0; x < 64; x++) { int edge = MIN(MIN(x, 63 - x), MIN(y, 63 - y)); int v = edge < 3 ? 90 : edge < 7 ? 255 : 170 + (63 - y); pixels[y * 64 + x] = edge < 1 ? 0 : 0xff000000 | v << 16 | v << 8 | v; }
	glGenTextures(1, &_texture); glBindTexture(GL_TEXTURE_2D, _texture); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 64, 64, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels); free(pixels); glGenerateMipmap(GL_TEXTURE_2D);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, 0x2701); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
	for (int i = 0; i < 400; i++) { unsigned short q[] = {0, 1, 2, 3, 2, 1}; for (int k = 0; k < 6; k++) _indices[i * 6 + k] = i * 4 + q[k]; }
	[self check];
	_link = [CADisplayLink displayLinkWithTarget:self selector:@selector(draw)]; [_link addToRunLoop:[NSRunLoop mainRunLoop] forMode:NSRunLoopCommonModes];
	return self;
}
static void glGetIntegerv_(GLenum what, int *v) { extern void glGetRenderbufferParameteriv(GLenum, GLenum, int *); glGetRenderbufferParameteriv(GL_RENDERBUFFER, what, v); }
static void quad(Vertex *q, float x, float y, float w, float h, uint32_t color) { for (int i = 0; i < 4; i++) { q[i].x = x + (i & 1) * w; q[i].y = y + (i >> 1) * h; q[i].z = 0; memcpy(q[i].c, &color, 4); q[i].u = i & 1; q[i].v = 1 - (i >> 1); } }
- (void)attributes:(const Vertex *)v { for (int i = 0; i < 3; i++) glEnableVertexAttribArray(i); glVertexAttribPointer(0, 3, GL_FLOAT, 0, sizeof *v, &v->x); glVertexAttribPointer(1, 4, GL_UNSIGNED_BYTE, 1, sizeof *v, v->c); glVertexAttribPointer(2, 2, GL_FLOAT, 0, sizeof *v, &v->u); }
- (void)use:(int)w height:(int)h { glViewport(0, 0, w, h); float m[16] = {2.0f / w, 0, 0, 0, 0, 2.0f / h, 0, 0, 0, 0, -1, 0, -1, -1, 0, 1}; glUseProgram(_program); glUniformMatrix4fv(glGetUniformLocation(_program, "CC_MVPMatrix"), 1, 0, m); glUniform1i(glGetUniformLocation(_program, "CC_Texture0"), 0); }
- (void)check {
	GLuint white; uint32_t one = ~0u; glGenTextures(1, &white); glBindTexture(GL_TEXTURE_2D, white); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &one); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
	glGenTextures(1, &_target); glBindTexture(GL_TEXTURE_2D, _target); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 64, 64, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
	glGenFramebuffers(1, &_targetFramebuffer); glBindFramebuffer(GL_FRAMEBUFFER, _targetFramebuffer); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, _target, 0);
	glClearColor(0, 0, 0, 1); glClear(GL_COLOR_BUFFER_BIT); [self use:64 height:64]; glBindTexture(GL_TEXTURE_2D, white);
	Vertex q[8]; quad(q, 0, 0, 32, 32, 0xff0000ff); quad(q + 4, 32, 0, 32, 32, 0xff00ff00);
	[self attributes:q]; glDrawElements(GL_TRIANGLES, 12, GL_UNSIGNED_SHORT, _indices);
	result("arrays in client memory", pixel(10, 10, 255, 0, 0, 255) && pixel(40, 10, 0, 255, 0, 255) && pixel(10, 40, 0, 0, 0, 255));
	GLuint array, buffers[2]; quad(q, 0, 32, 32, 32, 0xffff0000); quad(q + 4, 32, 32, 32, 32, 0xff00ffff);
	glGenVertexArraysOES(1, &array); glBindVertexArrayOES(array); glGenBuffers(2, buffers); glBindBuffer(GL_ARRAY_BUFFER, buffers[0]); glBufferData(GL_ARRAY_BUFFER, sizeof q, NULL, 0x88E8);
	void *mapped = glMapBufferOES(GL_ARRAY_BUFFER, 0x88B9); if (mapped) memcpy(mapped, q, sizeof q); glUnmapBufferOES(GL_ARRAY_BUFFER);
	[self attributes:NULL]; glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, buffers[1]); glBufferData(GL_ELEMENT_ARRAY_BUFFER, 24, _indices, GL_STATIC_DRAW); glBindVertexArrayOES(0); glBindBuffer(GL_ARRAY_BUFFER, 0);
	glBindVertexArrayOES(array); glDrawElements(GL_TRIANGLES, 12, GL_UNSIGNED_SHORT, 0); glBindVertexArrayOES(0);
	result("mapped buffer and vertex array", mapped && pixel(10, 40, 0, 0, 255, 255) && pixel(40, 40, 255, 255, 0, 255));
	// PVRTC, 4 bits per pixel: every block has one color
	uint8_t blocks[32]; for (int i = 0; i < 4; i++) { uint32_t b[] = {0, 0xfc00fc00 /* opaque red twice */}; memcpy(blocks + i * 8, b, 8); }
	GLuint compressed; glGenTextures(1, &compressed); glBindTexture(GL_TEXTURE_2D, compressed); glCompressedTexImage2D(GL_TEXTURE_2D, 0, 0x8C02, 8, 8, 0, 32, blocks); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
	quad(q, 0, 0, 64, 64, ~0u); [self attributes:q]; glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, _indices); result("compressed texture", pixel(20, 20, 255, 0, 0, 255));
	// BGRA and alpha only
	uint32_t bgra = 0xff112233; uint8_t alpha = 128; glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, 0x80E1, GL_UNSIGNED_BYTE, &bgra); glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, _indices); result("BGRA texture", pixel(20, 20, 0x11, 0x22, 0x33, 255));
	glPixelStorei(0x0CF5, 1); glTexImage2D(GL_TEXTURE_2D, 0, 0x1906, 1, 1, 0, 0x1906, GL_UNSIGNED_BYTE, &alpha); glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, _indices); result("alpha texture", pixel(20, 20, 0, 0, 0, 128));
	// Shared with another context
	EAGLContext *other = [[EAGLContext alloc] initWithAPI:2 sharegroup:_context.sharegroup]; [EAGLContext setCurrentContext:other];
	GLuint shared; uint32_t blue = 0xffff8000; glGenTextures(1, &shared); glBindTexture(GL_TEXTURE_2D, shared); glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &blue); glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST); glFlush();
	[EAGLContext setCurrentContext:_context]; glBindTexture(GL_TEXTURE_2D, shared); glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, _indices); result("shared texture", pixel(20, 20, 0, 0x80, 255, 255));
	GLenum e = glGetError(); if (e) NSLog(@"error %x", e); result("no errors", !e);
}
- (void)touchesBegan:(id)t withEvent:(id)e { _squash = 1; }
- (void)draw {
	[EAGLContext setCurrentContext:_context]; glBindFramebuffer(GL_FRAMEBUFFER, _framebuffer); [self use:_w height:_h]; _frame++; _squash *= 0.94;
	glClearColor(0.93, 0.89, 0.8, 1); glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT | 0x400); glEnable(GL_BLEND); glBlendFunc(1, 0x303); glBindTexture(GL_TEXTURE_2D, _texture);
	static const uint32_t colors[] = {0xff3f5fd8, 0xff4aa8f0, 0xff6bb36a, 0xffa0803c}; int n = 0; float size = _w / 11.0f; int rows = _h / size + 1;
	for (int y = 0; y < rows; y++) for (int x = 0; x < 11 && n < 400; x++) { float wave = sinf(_frame * 0.05f + x * 0.6f + y * 0.9f), s = size * (0.72f + 0.12f * wave) * (1 - _squash * 0.6f); quad(_quads + n++ * 4, x * size + (size - s) / 2, y * size + (size - s) / 2, s, s, colors[(x * 3 + y * 5 + x * y) & 3]); }
	[self attributes:_quads]; glDrawElements(GL_TRIANGLES, n * 6, GL_UNSIGNED_SHORT, _indices);
	[_context presentRenderbuffer:GL_RENDERBUFFER];
	if (_frame == 60) result("no errors while drawing", !glGetError());
}
@end

static const char towerV[] = "#version 300 es\nlayout(std140) uniform Scene { mat4 view; vec4 light; float time; };\nlayout(location = 0) in vec3 position; layout(location = 1) in vec3 normal; layout(location = 2) in vec4 place;\nout mediump vec3 color; flat out int kind;\nvoid main() { float h = place.w * (0.7 + 0.3 * sin(time * 1.5 + place.x * 1.3 + place.z)); vec3 p = position * vec3(0.42, h, 0.42) + vec3(place.x, 0.0, place.z); gl_Position = view * vec4(p, 1.0); kind = gl_InstanceID % 3; color = vec3(max(dot(normal, light.xyz), 0.0) * 0.65 + 0.35); }";
static const char towerF[] = "#version 300 es\nprecision highp float;\nin mediump vec3 color; flat in int kind; layout(location = 0) out vec4 o;\nconst vec3 colors[3] = vec3[3](vec3(0.93, 0.47, 0.31), vec3(0.96, 0.75, 0.36), vec3(0.28, 0.55, 0.62));\nvoid main() { o = vec4(color * colors[kind], 1.0); }";
@interface TowerController : GLKViewController <GLKViewDelegate> { EAGLContext *_context; GLuint _program, _array, _uniforms; float _turn; } @end
@implementation TowerController
- (void)viewDidLoad {
	[super viewDidLoad]; GLKView *v = (GLKView *)self.view; _context = [[EAGLContext alloc] initWithAPI:3]; result("OpenGL ES 3 context", _context != nil);
	v.context = _context; v.drawableDepthFormat = 2; v.drawableMultisample = 1; self.preferredFramesPerSecond = 60; [EAGLContext setCurrentContext:_context]; NSLog(@"%s", glGetString(0x1F02));
	_program = program(towerV, towerF, NULL); glUniformBlockBinding(_program, glGetUniformBlockIndex(_program, "Scene"), 1);
	float vertices[36 * 6]; int n = 0;
	for (int side = 0; side < 6; side++) { int axis = side / 2; float s = side & 1 ? 1 : -1; for (int k = 0; k < 6; k++) { static const float corner[6][2] = {{-1, -1}, {1, -1}, {1, 1}, {1, 1}, {-1, 1}, {-1, -1}}; float p[3]; p[axis] = s; p[(axis + 1) % 3] = corner[k][0] * s; p[(axis + 2) % 3] = corner[k][1]; for (int i = 0; i < 3; i++) vertices[n++] = i == 1 ? (p[1] + 1) / 2 : p[i]; for (int i = 0; i < 3; i++) vertices[n++] = i == axis ? s : 0; } }
	float places[49 * 4]; for (int i = 0; i < 49; i++) { int x = i % 7 - 3, z = i / 7 - 3; places[i * 4] = x; places[i * 4 + 1] = 0; places[i * 4 + 2] = z; places[i * 4 + 3] = 0.6 + ((i * 37) % 11) * 0.2; }
	GLuint b[3]; glGenVertexArrays(1, &_array); glBindVertexArray(_array); glGenBuffers(3, b);
	glBindBuffer(GL_ARRAY_BUFFER, b[0]); glBufferData(GL_ARRAY_BUFFER, sizeof vertices, vertices, GL_STATIC_DRAW); glEnableVertexAttribArray(0); glVertexAttribPointer(0, 3, GL_FLOAT, 0, 24, 0); glEnableVertexAttribArray(1); glVertexAttribPointer(1, 3, GL_FLOAT, 0, 24, (void *)12);
	glBindBuffer(GL_ARRAY_BUFFER, b[1]); glBufferData(GL_ARRAY_BUFFER, sizeof places, places, GL_STATIC_DRAW); glEnableVertexAttribArray(2); glVertexAttribPointer(2, 4, GL_FLOAT, 0, 16, 0); glVertexAttribDivisor(2, 1); glBindVertexArray(0);
	_uniforms = b[2]; glBindBuffer(0x8A11, _uniforms); glBufferData(0x8A11, 96, NULL, 0x88E8); [self check];
}
- (void)check {
	GLuint p = program("#version 300 es\nin vec2 value; out vec2 res; void main() { res = value * 2.0 + float(gl_VertexID); gl_Position = vec4(0.0); }", "#version 300 es\nprecision mediump float; out vec4 o; void main() { o = vec4(1.0); }", "res");
	float in[] = {1, 2, 3, 4, 5, 6}, out[6] = {0}; GLuint b[2], a; glGenVertexArrays(1, &a); glBindVertexArray(a); glGenBuffers(2, b); glBindBuffer(GL_ARRAY_BUFFER, b[0]); glBufferData(GL_ARRAY_BUFFER, 24, in, GL_STATIC_DRAW); int l = glGetAttribLocation(p, "value"); glEnableVertexAttribArray(l); glVertexAttribPointer(l, 2, GL_FLOAT, 0, 0, 0);
	glBindBufferBase(0x8C8E, 0, b[1]); glBufferData(0x8C8E, 24, NULL, 0x88E8); glUseProgram(p); glEnable(0x8C89); glBeginTransformFeedback(0); glDrawArrays(0, 0, 3); glEndTransformFeedback(); glDisable(0x8C89);
	void *sync = glFenceSync(0x9117, 0); GLenum w = glClientWaitSync(sync, 1, 1000000000ull); glDeleteSync(sync);
	float *m = glMapBufferRange(0x8C8E, 0, 24, 1); if (m) memcpy(out, m, 24); glUnmapBuffer(0x8C8E); result("transform feedback and reading buffers", out[0] == 2 && out[1] == 4 && out[2] == 7 && out[5] == 14 && (w == 0x911A || w == 0x911C)); glBindBufferBase(0x8C8E, 0, 0);
	// Several targets, a 3D texture and copying
	GLuint t[3], f[2]; glGenTextures(3, t); glGenFramebuffers(2, f); glBindFramebuffer(GL_FRAMEBUFFER, f[0]);
	for (int i = 0; i < 2; i++) { glBindTexture(GL_TEXTURE_2D, t[i]); glTexStorage2D(GL_TEXTURE_2D, 1, i ? 0x881A : 0x8058, 16, 16); glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0 + i, GL_TEXTURE_2D, t[i], 0); }
	GLenum both[] = {GL_COLOR_ATTACHMENT0, GL_COLOR_ATTACHMENT0 + 1}; glDrawBuffers(2, both); result("two targets", glCheckFramebufferStatus(GL_FRAMEBUFFER) == 0x8CD5);
	uint32_t texels[8] = {~0u, ~0u, ~0u, ~0u, 0xff00ff00, 0xff00ff00, 0xff00ff00, 0xff00ff00}; glBindTexture(0x806F, t[2]); glTexImage3D(0x806F, 0, 0x8058, 2, 2, 2, 0, GL_RGBA, GL_UNSIGNED_BYTE, texels); glTexParameteri(0x806F, GL_TEXTURE_MIN_FILTER, GL_NEAREST); glTexParameteri(0x806F, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
	GLuint q = program("#version 300 es\nvoid main() { gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0); }", "#version 300 es\nprecision highp float; uniform mediump sampler3D s; layout(location = 0) out vec4 a; layout(location = 1) out vec4 b; void main() { a = textureLod(s, vec3(0.5, 0.5, 0.9), 0.0); b = vec4(0.25, 2.0, 0.5, 1.0); }", NULL);
	glUseProgram(q); glViewport(0, 0, 16, 16); glBindVertexArray(0); glDrawArrays(GL_TRIANGLES, 0, 3); result("3D texture", pixel(5, 5, 0, 255, 0, 255)); glReadBuffer(GL_COLOR_ATTACHMENT0 + 1); float hdr[4]; glReadPixels(5, 5, 1, 1, GL_RGBA, GL_FLOAT, hdr); result("second target", hdr[0] == 0.25f && hdr[1] == 2);
	glReadBuffer(GL_COLOR_ATTACHMENT0); glBindFramebuffer(0x8CA9, f[1]); GLuint r; glGenRenderbuffers(1, &r); glBindRenderbuffer(GL_RENDERBUFFER, r); glRenderbufferStorage(GL_RENDERBUFFER, 0x8058, 8, 8); glFramebufferRenderbuffer(0x8CA9, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, r); glBlitFramebuffer(0, 0, 16, 16, 0, 0, 8, 8, GL_COLOR_BUFFER_BIT, GL_LINEAR); glBindFramebuffer(GL_FRAMEBUFFER, f[1]); result("copying", pixel(3, 3, 0, 255, 0, 255));
	// GLKit
	GLKMatrix4 i = {{2, 0, 0, 0, 0, 4, 0, 0, 0, 0, 1, 0, 3, 0, 0, 1}}; extern GLKMatrix4 GLKMatrix4Invert(GLKMatrix4, _Bool *); _Bool ok; i = GLKMatrix4Invert(i, &ok); result("GLKMatrix4Invert", ok && i.m[0] == 0.5f && i.m[12] == -1.5f);
	GLKBaseEffect *effect = [GLKBaseEffect new]; effect.constantColor = (GLKVector4){{1, 0.5, 0, 1}}; [effect prepareToDraw]; GLuint e; float big[] = {-1, -1, 3, -1, -1, 3}; glGenBuffers(1, &e); glBindBuffer(GL_ARRAY_BUFFER, e); glBufferData(GL_ARRAY_BUFFER, 24, big, GL_STATIC_DRAW); glBindVertexArray(a); glVertexAttribPointer(0, 2, GL_FLOAT, 0, 0, 0); glEnableVertexAttribArray(0); glViewport(0, 0, 8, 8); glDrawArrays(GL_TRIANGLES, 0, 3); result("GLKBaseEffect", pixel(4, 4, 255, 128, 0, 255));
	glBindVertexArray(0); GLenum error = glGetError(); if (error) NSLog(@"error %x", error); result("no errors with OpenGL ES 3", !error);
}
- (void)update { _turn += self.timeSinceLastUpdate * 0.4; }
- (void)glkView:(GLKView *)v drawInRect:(CGRect)r {
	glClearColor(0.12, 0.14, 0.2, 1); glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT); glEnable(GL_DEPTH_TEST);
	float c = cosf(_turn), s = sinf(_turn), tilt = 0.6, ct = cosf(tilt), st = sinf(tilt), aspect = (float)v.drawableWidth / v.drawableHeight, f = 2.1, d = 10, n = 1, z = 30;
	float data[24] = {f / aspect * c, f * s * st, 0, s * ct, 0, f * ct, 0, -st, f / aspect * -s, f * c * st, 0, c * ct, 0, -0.4f * f, 0, d};
	// Depth from the distance, which is the last row
	for (int i = 0; i < 4; i++) data[i * 4 + 2] = data[i * 4 + 3] * (z + n) / (z - n) - (i == 3 ? 2 * z * n / (z - n) : 0);
	data[16] = 0.45; data[17] = 0.8; data[18] = 0.4; data[20] = self.timeSinceFirstResume;
	glBindBuffer(0x8A11, _uniforms); void *m = glMapBufferRange(0x8A11, 0, 96, 2 | 8); if (m) memcpy(m, data, 96); glUnmapBuffer(0x8A11); glBindBufferBase(0x8A11, 1, _uniforms);
	glUseProgram(_program); glBindVertexArray(_array); glDrawArraysInstanced(GL_TRIANGLES, 0, 36, 49); glBindVertexArray(0);
	if (self.framesDisplayed == 60) result("no errors in GLKView", !glGetError());
}
@end
@interface AppDelegate : UIResponder @property(strong) UIWindow *window; @end
@implementation AppDelegate
- (BOOL)application:(id)a didFinishLaunchingWithOptions:(id)o {
	self.window = [[UIWindow alloc] initWithFrame:[UIScreen mainScreen].bounds]; UIViewController *root = [UIViewController new]; self.window.rootViewController = root; [self.window makeKeyAndVisible];
	CGRect r = root.view.bounds; CGFloat h = floor(r.size.height / 2); [root.view addSubview:[[SpriteView alloc] initWithFrame:CGRectMake(0, 0, r.size.width, h)]];
	TowerController *t = [TowerController new]; [root addChildViewController:t]; t.view.frame = CGRectMake(0, h, r.size.width, r.size.height - h); [root.view addSubview:t.view]; [t didMoveToParentViewController:root];
	return YES;
}
@end
int main(int argc, char **argv) { @autoreleasepool { return UIApplicationMain(argc, argv, nil, @"AppDelegate"); } }
