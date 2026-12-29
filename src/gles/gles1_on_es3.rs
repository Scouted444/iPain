/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The part of OpenGL ES 1.1 that iPain itself uses, on top of OpenGL ES 3.2.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! This is for putting together the user interface and showing it on Android.
//! With a context of the same kind, Metal and this can share textures, which
//! isn't certain to work between OpenGL ES 1.1 and later versions. It isn't
//! meant for apps, and has just what's needed for
//! [crate::frameworks::core_animation] and [super::present].

use super::es;
use super::gles11_raw as gles11; // constants only
use super::gles11_raw::types::*;
use super::gles_generic::GLES;
use super::GLESContext;
use crate::matrix::Matrix;
use crate::window::{GLContext, GLVersion, Window};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_void, CStr};
use touchHLE_gl_bindings::gl33core as gl;

const GENERATE_MIPMAP: GLenum = gles11::GENERATE_MIPMAP;

const VERTEX_SHADER: &str = "
layout(location = 0) in vec2 position;
layout(location = 1) in vec2 coordinates;
uniform mat4 transform;
uniform mat4 texture_transform;
out vec2 place;
void main() {
    gl_Position = transform * vec4(position, 0.0, 1.0);
    place = (texture_transform * vec4(coordinates, 0.0, 1.0)).xy;
}
";
/// The sharp filter is the same as in [super::gles1_on_gl2].
const FRAGMENT_SHADER: &str = "
in vec2 place;
uniform sampler2D image;
uniform vec4 tint;
uniform int kind;
uniform bool is_linear;
out vec4 color;
vec4 weights(float x) {
    return vec4(
        ((-0.5 * x + 1.0) * x - 0.5) * x,
        (1.5 * x - 2.5) * x * x + 1.0,
        ((-1.5 * x + 2.0) * x + 0.5) * x,
        (0.5 * x - 0.5) * x * x
    );
}
vec4 sharp() {
    ivec2 size = textureSize(image, 0);
    vec2 position = place * vec2(size) - 0.5;
    ivec2 base = ivec2(floor(position));
    vec4 horizontal = weights(fract(position.x)), vertical = weights(fract(position.y));
    vec3 sum = vec3(0.0), low = vec3(1.0), high = vec3(0.0);
    for (int y = 0; y < 4; y++) {
        vec3 row = vec3(0.0);
        for (int x = 0; x < 4; x++) {
            ivec2 at = clamp(base + ivec2(x, y) - 1, ivec2(0), size - 1);
            vec3 pixel = texelFetch(image, at, 0).rgb;
            row += pixel * horizontal[x];
            if ((x == 1 || x == 2) && (y == 1 || y == 2)) {
                low = min(low, pixel);
                high = max(high, pixel);
            }
        }
        sum += row * vertical[y];
    }
    return vec4(clamp(sum, low, high), 1.0);
}
void main() {
    color = tint;
    if (kind == 1) {
        vec4 pixel = texture(image, place);
        if (is_linear) {
            // Textures with sRGB get decoded, but the screen needs it encoded.
            vec3 dark = pixel.rgb * 12.92;
            vec3 bright = 1.055 * pow(pixel.rgb, vec3(1.0 / 2.4)) - 0.055;
            pixel.rgb = mix(bright, dark, lessThanEqual(pixel.rgb, vec3(0.0031308)));
        }
        color *= pixel;
    } else if (kind == 2) {
        color = sharp();
    }
}
";

struct State {
    program: GLuint,
    /// Locations of the uniforms, in the order they're in the shaders
    transform: GLint,
    texture_transform: GLint,
    tint: GLint,
    kind: GLint,
    is_linear: GLint,
    /// For vertices that aren't in a buffer
    own_buffers: [GLuint; 2],

    matrix_mode: GLenum,
    /// Model view, projection and texture
    matrices: [Matrix<4>; 3],
    color: [f32; 4],
    is_textured: bool,
    has_vertices: bool,
    has_coordinates: bool,
    /// The buffer that's currently bound
    buffer: GLuint,
    /// Buffer and offset, or 0 and where it is in memory
    vertices: (GLuint, *const c_void),
    coordinates: (GLuint, *const c_void),
    texture: GLuint,
    sizes: HashMap<GLuint, (u32, u32)>,
    has_mipmaps: HashSet<GLuint>,
    /// Size of the result while the sharp filter is used
    sharp_size: Option<(u32, u32)>,
}

impl State {
    unsafe fn new() -> State {
        let program = gl::CreateProgram();
        for (kind, source) in [
            (gl::VERTEX_SHADER, VERTEX_SHADER),
            (gl::FRAGMENT_SHADER, FRAGMENT_SHADER),
        ] {
            let source = es::convert_shader(source);
            let shader = gl::CreateShader(kind);
            let length = source.len() as GLint;
            gl::ShaderSource(shader, 1, &source.as_ptr().cast(), &length);
            gl::CompileShader(shader);
            gl::AttachShader(program, shader);
            gl::DeleteShader(shader);
        }
        gl::LinkProgram(program);
        let mut status = 0;
        gl::GetProgramiv(program, gl::LINK_STATUS, &mut status);
        assert!(status != 0, "The compositor's shaders don't work");
        let location = |name: &CStr| gl::GetUniformLocation(program, name.as_ptr());
        gl::UseProgram(program);
        gl::Uniform1i(location(c"image"), 0);
        let mut vertex_array = 0;
        gl::GenVertexArrays(1, &mut vertex_array);
        gl::BindVertexArray(vertex_array);
        let mut own_buffers = [0; 2];
        gl::GenBuffers(2, own_buffers.as_mut_ptr());
        State {
            program,
            transform: location(c"transform"),
            texture_transform: location(c"texture_transform"),
            tint: location(c"tint"),
            kind: location(c"kind"),
            is_linear: location(c"is_linear"),
            own_buffers,
            matrix_mode: gles11::MODELVIEW,
            matrices: std::array::from_fn(|_| Matrix::identity()),
            color: [1.0; 4],
            is_textured: false,
            has_vertices: false,
            has_coordinates: false,
            buffer: 0,
            vertices: (0, std::ptr::null()),
            coordinates: (0, std::ptr::null()),
            texture: 0,
            sizes: HashMap::new(),
            has_mipmaps: HashSet::new(),
            sharp_size: None,
        }
    }

    fn matrix(&mut self) -> &mut Matrix<4> {
        &mut self.matrices[match self.matrix_mode {
            gles11::PROJECTION => 1,
            gles11::TEXTURE => 2,
            _ => 0,
        }]
    }
    fn set_array(&mut self, array: GLenum, enabled: bool) {
        match array {
            gles11::VERTEX_ARRAY => self.has_vertices = enabled,
            gles11::TEXTURE_COORD_ARRAY => self.has_coordinates = enabled,
            _ => missing("another kind of array"),
        }
    }

    /// Set up everything for drawing. `count` is how many vertices there are, if
    /// they aren't in a buffer.
    unsafe fn prepare(&mut self, count: GLint) {
        gl::UseProgram(self.program);
        let transform = self.matrices[0].multiply(&self.matrices[1]);
        let matrices = [
            (self.transform, &transform),
            (self.texture_transform, &self.matrices[2]),
        ];
        for (location, matrix) in matrices {
            gl::UniformMatrix4fv(location, 1, gl::FALSE, matrix.columns().as_ptr().cast());
        }
        gl::Uniform4fv(self.tint, 1, self.color.as_ptr());
        let is_textured = self.is_textured && self.has_coordinates;
        let kind = match (is_textured, self.sharp_size) {
            (false, _) => 0,
            (true, None) => 1,
            (true, Some(_)) => 2,
        };
        gl::Uniform1i(self.kind, kind);
        // Those of other contexts can have any format.
        let mut internal = 0;
        if kind == 1 && !self.sizes.contains_key(&self.texture) {
            let name = gl::TEXTURE_INTERNAL_FORMAT;
            gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, name, &mut internal);
        }
        let is_linear = internal as GLenum == gl::SRGB8_ALPHA8;
        gl::Uniform1i(self.is_linear, is_linear.into());
        for (index, (enabled, (buffer, pointer))) in [
            (self.has_vertices, self.vertices),
            (is_textured, self.coordinates),
        ]
        .into_iter()
        .enumerate()
        {
            let location = index as GLuint;
            if !enabled {
                gl::DisableVertexAttribArray(location);
                continue;
            }
            let mut offset = pointer;
            if buffer == 0 {
                gl::BindBuffer(gl::ARRAY_BUFFER, self.own_buffers[index]);
                let size = count as GLsizeiptr * 8;
                gl::BufferData(gl::ARRAY_BUFFER, size, pointer, gl::STREAM_DRAW);
                offset = std::ptr::null();
            } else {
                gl::BindBuffer(gl::ARRAY_BUFFER, buffer);
            }
            gl::EnableVertexAttribArray(location);
            gl::VertexAttribPointer(location, 2, gl::FLOAT, gl::FALSE, 0, offset);
        }
        gl::BindBuffer(gl::ARRAY_BUFFER, self.buffer);
    }
}

pub struct GLES1OnES3Context {
    gl_ctx: GLContext,
    state: Option<State>,
}
impl GLESContext for GLES1OnES3Context {
    fn description() -> &'static str {
        "Compositor using OpenGL ES 3.2"
    }

    fn new(window: &mut Window) -> Result<Self, String> {
        Ok(Self {
            gl_ctx: window.create_gl_context(GLVersion::GLES32)?,
            state: None,
        })
    }

    fn make_current<'gl_ctx, 'win: 'gl_ctx>(
        &'gl_ctx mut self,
        window: &'win mut Window,
    ) -> Box<dyn GLES + 'gl_ctx> {
        unsafe {
            if !self.gl_ctx.is_current() {
                window.make_gl_context_current(&self.gl_ctx);
            }
            if self.state.is_none() {
                es::load(window);
                self.state = Some(State::new());
            }
        }
        Box::new(GLES1OnES3(self.state.as_mut().unwrap()))
    }

    unsafe fn make_current_unchecked_for_window<'gl_ctx>(
        &'gl_ctx mut self,
        make_current_fn: &mut dyn FnMut(&GLContext),
        loader_fn: &mut dyn FnMut(&'static str) -> *const c_void,
    ) -> Box<dyn GLES + 'gl_ctx> {
        if !self.gl_ctx.is_current() {
            make_current_fn(&self.gl_ctx);
        }
        if self.state.is_none() {
            es::load_from(loader_fn);
            self.state = Some(State::new());
        }
        Box::new(GLES1OnES3(self.state.as_mut().unwrap()))
    }
}

fn missing(function: &str) -> ! {
    unimplemented!("the compositor doesn't have {function}")
}

struct GLES1OnES3<'a>(&'a mut State);

impl GLES for GLES1OnES3<'_> {
    unsafe fn driver_description(&self) -> String {
        format!(
            "{} ({})",
            CStr::from_ptr(gl::GetString(gl::VERSION).cast()).to_string_lossy(),
            CStr::from_ptr(gl::GetString(gl::RENDERER).cast()).to_string_lossy()
        )
    }
    unsafe fn set_sharp_filter(&mut self, _size: Option<(u32, u32)>) {
        self.0.sharp_size = _size.filter(|&(width, height)| {
            let (source_width, source_height) =
                self.0.sizes.get(&self.0.texture).copied().unwrap_or((width, height));
            let ratio =
                width.max(height) as f32 / source_width.max(source_height) as f32;
            (ratio - 1.0).abs() >= 0.0005 && ratio >= 0.6
        });
    }
    unsafe fn GetError(&mut self) -> GLenum {
        gl::GetError()
    }
    unsafe fn Enable(&mut self, cap: GLenum) {
        if cap == gl::TEXTURE_2D {
            self.0.is_textured = true;
        } else {
            gl::Enable(cap);
        }
    }
    unsafe fn IsEnabled(&mut self, _cap: GLenum) -> GLboolean {
        missing("IsEnabled")
    }
    unsafe fn Disable(&mut self, cap: GLenum) {
        if cap == gl::TEXTURE_2D {
            self.0.is_textured = false;
        } else {
            gl::Disable(cap);
        }
    }
    unsafe fn ClientActiveTexture(&mut self, _texture: GLenum) {
        missing("ClientActiveTexture")
    }
    unsafe fn EnableClientState(&mut self, array: GLenum) {
        self.0.set_array(array, true)
    }
    unsafe fn DisableClientState(&mut self, array: GLenum) {
        self.0.set_array(array, false)
    }
    unsafe fn GetBooleanv(&mut self, _pname: GLenum, _params: *mut GLboolean) {
        missing("GetBooleanv")
    }
    unsafe fn GetFloatv(&mut self, _pname: GLenum, _params: *mut GLfloat) {
        missing("GetFloatv")
    }
    unsafe fn GetIntegerv(&mut self, _pname: GLenum, _params: *mut GLint) {
        missing("GetIntegerv")
    }
    unsafe fn GetTexEnviv(&mut self, _target: GLenum, _pname: GLenum, _params: *mut GLint) {
        missing("GetTexEnviv")
    }
    unsafe fn GetTexEnvfv(&mut self, _target: GLenum, _pname: GLenum, _params: *mut GLfloat) {
        missing("GetTexEnvfv")
    }
    unsafe fn GetPointerv(&mut self, _pname: GLenum, _params: *mut *const GLvoid) {
        missing("GetPointerv")
    }
    unsafe fn Hint(&mut self, _target: GLenum, _mode: GLenum) {
        missing("Hint")
    }
    unsafe fn Finish(&mut self) {
        gl::Finish()
    }
    unsafe fn Flush(&mut self) {
        gl::Flush()
    }
    unsafe fn GetString(&mut self, _name: GLenum) -> *const GLubyte {
        missing("GetString")
    }
    unsafe fn AlphaFunc(&mut self, _func: GLenum, _ref_: GLclampf) {
        missing("AlphaFunc")
    }
    unsafe fn AlphaFuncx(&mut self, _func: GLenum, _ref_: GLclampx) {
        missing("AlphaFuncx")
    }
    unsafe fn BlendFunc(&mut self, sfactor: GLenum, dfactor: GLenum) {
        gl::BlendFunc(sfactor, dfactor)
    }
    unsafe fn BlendEquationOES(&mut self, _mode: GLenum) {
        missing("BlendEquationOES")
    }
    unsafe fn ColorMask(
        &mut self,
        _red: GLboolean,
        _green: GLboolean,
        _blue: GLboolean,
        _alpha: GLboolean,
    ) {
        missing("ColorMask")
    }
    unsafe fn ClipPlanef(&mut self, _plane: GLenum, _equation: *const GLfloat) {
        missing("ClipPlanef")
    }
    unsafe fn ClipPlanex(&mut self, _plane: GLenum, _equation: *const GLfixed) {
        missing("ClipPlanex")
    }
    unsafe fn CullFace(&mut self, _mode: GLenum) {
        missing("CullFace")
    }
    unsafe fn DepthFunc(&mut self, _func: GLenum) {
        missing("DepthFunc")
    }
    unsafe fn DepthMask(&mut self, _flag: GLboolean) {
        missing("DepthMask")
    }
    unsafe fn DepthRangef(&mut self, _near: GLclampf, _far: GLclampf) {
        missing("DepthRangef")
    }
    unsafe fn DepthRangex(&mut self, _near: GLclampx, _far: GLclampx) {
        missing("DepthRangex")
    }
    unsafe fn FrontFace(&mut self, _mode: GLenum) {
        missing("FrontFace")
    }
    unsafe fn PolygonOffset(&mut self, _factor: GLfloat, _units: GLfloat) {
        missing("PolygonOffset")
    }
    unsafe fn PolygonOffsetx(&mut self, _factor: GLfixed, _units: GLfixed) {
        missing("PolygonOffsetx")
    }
    unsafe fn SampleCoverage(&mut self, _value: GLclampf, _invert: GLboolean) {
        missing("SampleCoverage")
    }
    unsafe fn SampleCoveragex(&mut self, _value: GLclampx, _invert: GLboolean) {
        missing("SampleCoveragex")
    }
    unsafe fn ShadeModel(&mut self, _mode: GLenum) {
        missing("ShadeModel")
    }
    unsafe fn Scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        gl::Scissor(x, y, width, height)
    }
    unsafe fn Viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        gl::Viewport(x, y, width, height)
    }
    unsafe fn LineWidth(&mut self, _val: GLfloat) {
        missing("LineWidth")
    }
    unsafe fn LineWidthx(&mut self, _val: GLfixed) {
        missing("LineWidthx")
    }
    unsafe fn StencilFunc(&mut self, _func: GLenum, _ref_: GLint, _mask: GLuint) {
        missing("StencilFunc")
    }
    unsafe fn StencilOp(&mut self, _sfail: GLenum, _dpfail: GLenum, _dppass: GLenum) {
        missing("StencilOp")
    }
    unsafe fn StencilMask(&mut self, _mask: GLuint) {
        missing("StencilMask")
    }
    unsafe fn LogicOp(&mut self, _opcode: GLenum) {
        missing("LogicOp")
    }
    unsafe fn PointSize(&mut self, _size: GLfloat) {
        missing("PointSize")
    }
    unsafe fn PointSizex(&mut self, _size: GLfixed) {
        missing("PointSizex")
    }
    unsafe fn PointParameterf(&mut self, _pname: GLenum, _param: GLfloat) {
        missing("PointParameterf")
    }
    unsafe fn PointParameterx(&mut self, _pname: GLenum, _param: GLfixed) {
        missing("PointParameterx")
    }
    unsafe fn PointParameterfv(&mut self, _pname: GLenum, _params: *const GLfloat) {
        missing("PointParameterfv")
    }
    unsafe fn PointParameterxv(&mut self, _pname: GLenum, _params: *const GLfixed) {
        missing("PointParameterxv")
    }
    unsafe fn Fogf(&mut self, _pname: GLenum, _param: GLfloat) {
        missing("Fogf")
    }
    unsafe fn Fogx(&mut self, _pname: GLenum, _param: GLfixed) {
        missing("Fogx")
    }
    unsafe fn Fogfv(&mut self, _pname: GLenum, _params: *const GLfloat) {
        missing("Fogfv")
    }
    unsafe fn Fogxv(&mut self, _pname: GLenum, _params: *const GLfixed) {
        missing("Fogxv")
    }
    unsafe fn Lightf(&mut self, _light: GLenum, _pname: GLenum, _param: GLfloat) {
        missing("Lightf")
    }
    unsafe fn Lightx(&mut self, _light: GLenum, _pname: GLenum, _param: GLfixed) {
        missing("Lightx")
    }
    unsafe fn Lightfv(&mut self, _light: GLenum, _pname: GLenum, _params: *const GLfloat) {
        missing("Lightfv")
    }
    unsafe fn Lightxv(&mut self, _light: GLenum, _pname: GLenum, _params: *const GLfixed) {
        missing("Lightxv")
    }
    unsafe fn LightModelf(&mut self, _pname: GLenum, _param: GLfloat) {
        missing("LightModelf")
    }
    unsafe fn LightModelx(&mut self, _pname: GLenum, _param: GLfixed) {
        missing("LightModelx")
    }
    unsafe fn LightModelfv(&mut self, _pname: GLenum, _params: *const GLfloat) {
        missing("LightModelfv")
    }
    unsafe fn LightModelxv(&mut self, _pname: GLenum, _params: *const GLfixed) {
        missing("LightModelxv")
    }
    unsafe fn Materialf(&mut self, _face: GLenum, _pname: GLenum, _param: GLfloat) {
        missing("Materialf")
    }
    unsafe fn Materialx(&mut self, _face: GLenum, _pname: GLenum, _param: GLfixed) {
        missing("Materialx")
    }
    unsafe fn Materialfv(&mut self, _face: GLenum, _pname: GLenum, _params: *const GLfloat) {
        missing("Materialfv")
    }
    unsafe fn Materialxv(&mut self, _face: GLenum, _pname: GLenum, _params: *const GLfixed) {
        missing("Materialxv")
    }
    unsafe fn IsBuffer(&mut self, _buffer: GLuint) -> GLboolean {
        missing("IsBuffer")
    }
    unsafe fn GenBuffers(&mut self, n: GLsizei, buffers: *mut GLuint) {
        gl::GenBuffers(n, buffers)
    }
    unsafe fn DeleteBuffers(&mut self, _n: GLsizei, _buffers: *const GLuint) {
        missing("DeleteBuffers")
    }
    unsafe fn BindBuffer(&mut self, target: GLenum, buffer: GLuint) {
        gl::BindBuffer(target, buffer);
        if target == gl::ARRAY_BUFFER {
            self.0.buffer = buffer;
        }
    }
    unsafe fn BufferData(
        &mut self,
        target: GLenum,
        size: GLsizeiptr,
        data: *const GLvoid,
        usage: GLenum,
    ) {
        gl::BufferData(target, size, data, usage)
    }
    unsafe fn BufferSubData(
        &mut self,
        target: GLenum,
        offset: GLintptr,
        size: GLsizeiptr,
        data: *const GLvoid,
    ) {
        gl::BufferSubData(target, offset, size, data)
    }
    unsafe fn Color4f(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
        self.0.color = [red, green, blue, alpha]
    }
    unsafe fn Color4x(&mut self, _red: GLfixed, _green: GLfixed, _blue: GLfixed, _alpha: GLfixed) {
        missing("Color4x")
    }
    unsafe fn Color4ub(&mut self, _red: GLubyte, _green: GLubyte, _blue: GLubyte, _alpha: GLubyte) {
        missing("Color4ub")
    }
    unsafe fn Normal3f(&mut self, _nx: GLfloat, _ny: GLfloat, _nz: GLfloat) {
        missing("Normal3f")
    }
    unsafe fn Normal3x(&mut self, _nx: GLfixed, _ny: GLfixed, _nz: GLfixed) {
        missing("Normal3x")
    }
    unsafe fn ColorPointer(
        &mut self,
        _size: GLint,
        _type_: GLenum,
        _stride: GLsizei,
        _pointer: *const GLvoid,
    ) {
        missing("ColorPointer")
    }
    unsafe fn NormalPointer(&mut self, _type_: GLenum, _stride: GLsizei, _pointer: *const GLvoid) {
        missing("NormalPointer")
    }
    unsafe fn TexCoordPointer(
        &mut self,
        size: GLint,
        type_: GLenum,
        stride: GLsizei,
        pointer: *const GLvoid,
    ) {
        assert!(size == 2 && type_ == gl::FLOAT && stride == 0);
        self.0.coordinates = (self.0.buffer, pointer);
    }
    unsafe fn VertexPointer(
        &mut self,
        size: GLint,
        type_: GLenum,
        stride: GLsizei,
        pointer: *const GLvoid,
    ) {
        assert!(size == 2 && type_ == gl::FLOAT && stride == 0);
        self.0.vertices = (self.0.buffer, pointer);
    }
    unsafe fn DrawArrays(&mut self, mode: GLenum, first: GLint, count: GLsizei) {
        self.0.prepare(first + count);
        gl::DrawArrays(mode, first, count);
    }
    unsafe fn DrawElements(
        &mut self,
        mode: GLenum,
        count: GLsizei,
        type_: GLenum,
        indices: *const GLvoid,
    ) {
        // Only used with buffers
        self.0.prepare(0);
        gl::DrawElements(mode, count, type_, indices);
    }
    unsafe fn Clear(&mut self, mask: GLbitfield) {
        gl::Clear(mask)
    }
    unsafe fn ClearColor(
        &mut self,
        red: GLclampf,
        green: GLclampf,
        blue: GLclampf,
        alpha: GLclampf,
    ) {
        gl::ClearColor(red, green, blue, alpha)
    }
    unsafe fn ClearColorx(
        &mut self,
        _red: GLclampx,
        _green: GLclampx,
        _blue: GLclampx,
        _alpha: GLclampx,
    ) {
        missing("ClearColorx")
    }
    unsafe fn ClearDepthf(&mut self, _depth: GLclampf) {
        missing("ClearDepthf")
    }
    unsafe fn ClearDepthx(&mut self, _depth: GLclampx) {
        missing("ClearDepthx")
    }
    unsafe fn ClearStencil(&mut self, _s: GLint) {
        missing("ClearStencil")
    }
    unsafe fn PixelStorei(&mut self, pname: GLenum, param: GLint) {
        gl::PixelStorei(pname, param)
    }
    unsafe fn ReadPixels(
        &mut self,
        x: GLint,
        y: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        type_: GLenum,
        pixels: *mut GLvoid,
    ) {
        gl::ReadPixels(x, y, width, height, format, type_, pixels)
    }
    unsafe fn GenTextures(&mut self, n: GLsizei, textures: *mut GLuint) {
        gl::GenTextures(n, textures)
    }
    unsafe fn DeleteTextures(&mut self, n: GLsizei, textures: *const GLuint) {
        gl::DeleteTextures(n, textures)
    }
    unsafe fn ActiveTexture(&mut self, _texture: GLenum) {
        missing("ActiveTexture")
    }
    unsafe fn IsTexture(&mut self, _texture: GLuint) -> GLboolean {
        missing("IsTexture")
    }
    unsafe fn BindTexture(&mut self, target: GLenum, texture: GLuint) {
        gl::BindTexture(target, texture);
        self.0.texture = texture;
    }
    unsafe fn TexParameteri(&mut self, target: GLenum, pname: GLenum, param: GLint) {
        if pname == GENERATE_MIPMAP {
            self.0.has_mipmaps.insert(self.0.texture);
        } else {
            gl::TexParameteri(target, pname, param);
        }
    }
    unsafe fn TexParameterf(&mut self, _target: GLenum, _pname: GLenum, _param: GLfloat) {
        missing("TexParameterf")
    }
    unsafe fn TexParameterx(&mut self, _target: GLenum, _pname: GLenum, _param: GLfixed) {
        missing("TexParameterx")
    }
    unsafe fn TexParameteriv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLint) {
        missing("TexParameteriv")
    }
    unsafe fn TexParameterfv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLfloat) {
        missing("TexParameterfv")
    }
    unsafe fn TexParameterxv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLfixed) {
        missing("TexParameterxv")
    }
    unsafe fn TexImage2D(
        &mut self,
        target: GLenum,
        level: GLint,
        internalformat: GLint,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        type_: GLenum,
        pixels: *const GLvoid,
    ) {
        let internal = match internalformat as GLenum {
            gl::RGBA => gl::RGBA8 as GLint,
            _ => internalformat,
        };
        gl::TexImage2D(target, level, internal, width, height, border, format, type_, pixels);
        let texture = self.0.texture;
        self.0.sizes.insert(texture, (width as u32, height as u32));
        if self.0.has_mipmaps.contains(&texture) {
            gl::GenerateMipmap(target);
        }
    }
    unsafe fn TexSubImage2D(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _xoffset: GLint,
        _yoffset: GLint,
        _width: GLsizei,
        _height: GLsizei,
        _format: GLenum,
        _type_: GLenum,
        _pixels: *const GLvoid,
    ) {
        missing("TexSubImage2D")
    }
    unsafe fn CompressedTexImage2D(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _internalformat: GLenum,
        _width: GLsizei,
        _height: GLsizei,
        _border: GLint,
        _image_size: GLsizei,
        _data: *const GLvoid,
    ) {
        missing("CompressedTexImage2D")
    }
    unsafe fn CopyTexImage2D(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _internalformat: GLenum,
        _x: GLint,
        _y: GLint,
        _width: GLsizei,
        _height: GLsizei,
        _border: GLint,
    ) {
        missing("CopyTexImage2D")
    }
    unsafe fn CopyTexSubImage2D(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _xoffset: GLint,
        _yoffset: GLint,
        _x: GLint,
        _y: GLint,
        _width: GLsizei,
        _height: GLsizei,
    ) {
        missing("CopyTexSubImage2D")
    }
    unsafe fn TexEnvf(&mut self, _target: GLenum, _pname: GLenum, _param: GLfloat) {
        missing("TexEnvf")
    }
    unsafe fn TexEnvx(&mut self, _target: GLenum, _pname: GLenum, _param: GLfixed) {
        missing("TexEnvx")
    }
    unsafe fn TexEnvi(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {
        missing("TexEnvi")
    }
    unsafe fn TexEnvfv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLfloat) {
        missing("TexEnvfv")
    }
    unsafe fn TexEnvxv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLfixed) {
        missing("TexEnvxv")
    }
    unsafe fn TexEnviv(&mut self, _target: GLenum, _pname: GLenum, _params: *const GLint) {
        missing("TexEnviv")
    }
    unsafe fn MultiTexCoord4f(
        &mut self,
        _target: GLenum,
        _s: GLfloat,
        _t: GLfloat,
        _r: GLfloat,
        _q: GLfloat,
    ) {
        missing("MultiTexCoord4f")
    }
    unsafe fn MultiTexCoord4x(
        &mut self,
        _target: GLenum,
        _s: GLfixed,
        _t: GLfixed,
        _r: GLfixed,
        _q: GLfixed,
    ) {
        missing("MultiTexCoord4x")
    }
    unsafe fn MatrixMode(&mut self, mode: GLenum) {
        self.0.matrix_mode = mode
    }
    unsafe fn LoadIdentity(&mut self) {
        *self.0.matrix() = Matrix::identity()
    }
    unsafe fn LoadMatrixf(&mut self, m: *const GLfloat) {
        let columns = std::slice::from_raw_parts(m, 16);
        *self.0.matrix() = Matrix::from_columns(std::array::from_fn(|column| {
            std::array::from_fn(|row| columns[column * 4 + row])
        }));
    }
    unsafe fn LoadMatrixx(&mut self, _m: *const GLfixed) {
        missing("LoadMatrixx")
    }
    unsafe fn MultMatrixf(&mut self, _m: *const GLfloat) {
        missing("MultMatrixf")
    }
    unsafe fn MultMatrixx(&mut self, _m: *const GLfixed) {
        missing("MultMatrixx")
    }
    unsafe fn PushMatrix(&mut self) {
        missing("PushMatrix")
    }
    unsafe fn PopMatrix(&mut self) {
        missing("PopMatrix")
    }
    unsafe fn Orthof(
        &mut self,
        _left: GLfloat,
        _right: GLfloat,
        _bottom: GLfloat,
        _top: GLfloat,
        _near: GLfloat,
        _far: GLfloat,
    ) {
        missing("Orthof")
    }
    unsafe fn Orthox(
        &mut self,
        _left: GLfixed,
        _right: GLfixed,
        _bottom: GLfixed,
        _top: GLfixed,
        _near: GLfixed,
        _far: GLfixed,
    ) {
        missing("Orthox")
    }
    unsafe fn Frustumf(
        &mut self,
        _left: GLfloat,
        _right: GLfloat,
        _bottom: GLfloat,
        _top: GLfloat,
        _near: GLfloat,
        _far: GLfloat,
    ) {
        missing("Frustumf")
    }
    unsafe fn Frustumx(
        &mut self,
        _left: GLfixed,
        _right: GLfixed,
        _bottom: GLfixed,
        _top: GLfixed,
        _near: GLfixed,
        _far: GLfixed,
    ) {
        missing("Frustumx")
    }
    unsafe fn Rotatef(&mut self, _angle: GLfloat, _x: GLfloat, _y: GLfloat, _z: GLfloat) {
        missing("Rotatef")
    }
    unsafe fn Rotatex(&mut self, _angle: GLfixed, _x: GLfixed, _y: GLfixed, _z: GLfixed) {
        missing("Rotatex")
    }
    unsafe fn Scalef(&mut self, _x: GLfloat, _y: GLfloat, _z: GLfloat) {
        missing("Scalef")
    }
    unsafe fn Scalex(&mut self, _x: GLfixed, _y: GLfixed, _z: GLfixed) {
        missing("Scalex")
    }
    unsafe fn Translatef(&mut self, _x: GLfloat, _y: GLfloat, _z: GLfloat) {
        missing("Translatef")
    }
    unsafe fn Translatex(&mut self, _x: GLfixed, _y: GLfixed, _z: GLfixed) {
        missing("Translatex")
    }
    unsafe fn GenFramebuffersOES(&mut self, n: GLsizei, framebuffers: *mut GLuint) {
        gl::GenFramebuffers(n, framebuffers)
    }
    unsafe fn GenRenderbuffersOES(&mut self, _n: GLsizei, _renderbuffers: *mut GLuint) {
        missing("GenRenderbuffersOES")
    }
    unsafe fn IsFramebufferOES(&mut self, _framebuffer: GLuint) -> GLboolean {
        missing("IsFramebufferOES")
    }
    unsafe fn IsRenderbufferOES(&mut self, _renderbuffer: GLuint) -> GLboolean {
        missing("IsRenderbufferOES")
    }
    unsafe fn BindFramebufferOES(&mut self, target: GLenum, framebuffer: GLuint) {
        gl::BindFramebuffer(target, framebuffer)
    }
    unsafe fn BindRenderbufferOES(&mut self, _target: GLenum, _renderbuffer: GLuint) {
        missing("BindRenderbufferOES")
    }
    unsafe fn RenderbufferStorageOES(
        &mut self,
        _target: GLenum,
        _internalformat: GLenum,
        _width: GLsizei,
        _height: GLsizei,
    ) {
        missing("RenderbufferStorageOES")
    }
    unsafe fn FramebufferRenderbufferOES(
        &mut self,
        _target: GLenum,
        _attachment: GLenum,
        _renderbuffertarget: GLenum,
        _renderbuffer: GLuint,
    ) {
        missing("FramebufferRenderbufferOES")
    }
    unsafe fn FramebufferTexture2DOES(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        textarget: GLenum,
        texture: GLuint,
        level: i32,
    ) {
        gl::FramebufferTexture2D(target, attachment, textarget, texture, level)
    }
    unsafe fn GetFramebufferAttachmentParameterivOES(
        &mut self,
        _target: GLenum,
        _attachment: GLenum,
        _pname: GLenum,
        _params: *mut GLint,
    ) {
        missing("GetFramebufferAttachmentParameterivOES")
    }
    unsafe fn GetRenderbufferParameterivOES(
        &mut self,
        _target: GLenum,
        _pname: GLenum,
        _params: *mut GLint,
    ) {
        missing("GetRenderbufferParameterivOES")
    }
    unsafe fn CheckFramebufferStatusOES(&mut self, target: GLenum) -> GLenum {
        gl::CheckFramebufferStatus(target)
    }
    unsafe fn DeleteFramebuffersOES(&mut self, _n: GLsizei, _framebuffers: *const GLuint) {
        missing("DeleteFramebuffersOES")
    }
    unsafe fn DeleteRenderbuffersOES(&mut self, _n: GLsizei, _renderbuffers: *const GLuint) {
        missing("DeleteRenderbuffersOES")
    }
    unsafe fn GenerateMipmapOES(&mut self, _target: GLenum) {
        missing("GenerateMipmapOES")
    }
    unsafe fn GetBufferParameteriv(&mut self, _target: GLenum, _pname: GLenum, _params: *mut GLint) {
        missing("GetBufferParameteriv")
    }
    unsafe fn MapBufferOES(&mut self, _target: GLenum, _access: GLenum) -> *mut GLvoid {
        missing("MapBufferOES")
    }
    unsafe fn UnmapBufferOES(&mut self, _target: GLenum) -> GLboolean {
        missing("UnmapBufferOES")
    }
}
