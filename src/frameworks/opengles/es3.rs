/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! OpenGL ES 2 and 3.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Unlike OpenGL ES 1.1, these are nearly a subset of desktop OpenGL's
//! compatibility profile, so most functions simply call that. What's different:
//!
//! - Shaders, see [super::es3_shaders]
//! - Names of some texture formats, and compressed ones that desktop graphics
//!   cards don't support. Those get decoded.
//! - Pointers, because the app has its own address space
//!
//! Apps can have contexts for OpenGL ES 1.1 as well. The functions that both
//! have are in [super::gles_guest] too, and [dispatching] decides which of them
//! gets called.

use super::eagl::EAGLContextHostObject;
use super::es3_shaders::to_desktop;
use crate::abi::CallFromGuest;
use crate::abi64::is_64bit;
use crate::dyld::{export_c_func, export_c_func_aliased, FunctionExports, HostFunction};
use crate::frameworks::core_animation::ca_eagl_layer::present_pixels;
use crate::mem::{ConstPtr, ConstVoidPtr, MutPtr, MutVoidPtr, Ptr};
use crate::gles::es;
use crate::metal::formats::{pixel_format, Format};
use crate::modern::report_missing;
use crate::objc::{id, msg, nil};
use crate::window::{GLContext, GLVersion};
use crate::Environment;
use std::collections::HashMap;
use std::ffi::{c_void, CStr};
use touchHLE_gl_bindings::gl33core as gl;
use touchHLE_gl_bindings::gl33core::types::*;

/// What has to be remembered for a context besides what OpenGL does.
pub struct Context {
    context: GLContext,
    api: u32,
    vertex_array: GLuint,
    /// `GL_ELEMENT_ARRAY_BUFFER` is part of vertex arrays.
    element_buffers: HashMap<GLuint, GLuint>,
    /// The other kinds of buffers
    buffers: HashMap<GLenum, GLuint>,
    /// Memory of the app that takes the place of a buffer's. By target.
    mappings: HashMap<GLenum, Mapping>,
    syncs: HashMap<u32, GLsync>,
    next_sync: u32,
    strings: HashMap<GLenum, ConstPtr<u8>>,
    /// For reading the picture that gets shown
    present_framebuffer: GLuint,
}

struct Mapping {
    memory: MutVoidPtr,
    size: u32,
    /// Where it is in the buffer, for reading and writing
    offset: GLintptr,
    write: bool,
    explicit_flush: bool,
}

const VERTEX_PROGRAM_POINT_SIZE: GLenum = 0x8642;
const POINT_SPRITE: GLenum = 0x8861;

impl Context {
    /// Create a context that shares its objects with another one.
    pub fn new(env: &mut Environment, api: u32, share: Option<&Context>) -> Option<Context> {
        struct Wrapper<T>(T);
        // SAFETY: It's still the same thread.
        unsafe impl<T> Send for Wrapper<T> {}
        impl<T> Wrapper<T> {
            fn into_inner(self) -> T {
                self.0
            }
        }
        let share = Wrapper(share);
        let context = env.on_parent_stack_in_coroutine(move |window, _| {
            if let Some(share) = share.into_inner() {
                unsafe { window.make_gl_context_current(&share.context) };
                window.set_share_with_current_context(true);
            }
            let context = if es::is_es() {
                window.create_gl_context(GLVersion::GLES32)
            } else {
                window
                    .create_gl_context(GLVersion::GL43Compat)
                    .or_else(|_| window.create_gl_context(GLVersion::GL33Compat))
                    // Some drivers create the newest one when asked for this.
                    .or_else(|_| window.create_gl_context(GLVersion::GL21Compat))
            };
            window.set_share_with_current_context(false);
            let context = match context {
                Ok(context) => context,
                Err(e) => {
                    log!("Couldn't create a context for OpenGL ES {api}: {e}");
                    return Wrapper(None);
                }
            };
            unsafe {
                window.make_gl_context_current(&context);
                es::load(window);
                gl::Enable(VERTEX_PROGRAM_POINT_SIZE);
                gl::Enable(POINT_SPRITE);
                if gl::GenSamplers::is_loaded() {
                    gl::Enable(gl::TEXTURE_CUBE_MAP_SEAMLESS);
                    gl::Enable(gl::FRAMEBUFFER_SRGB);
                }
                while gl::GetError() != 0 {}
                log!(
                    "OpenGL ES {api} is running on OpenGL {} ({})",
                    CStr::from_ptr(gl::GetString(gl::VERSION).cast()).to_string_lossy(),
                    CStr::from_ptr(gl::GetString(gl::RENDERER).cast()).to_string_lossy()
                );
            }
            Wrapper(Some(context))
        });
        Some(Context {
            context: context.into_inner()?,
            api,
            vertex_array: 0,
            element_buffers: HashMap::new(),
            buffers: HashMap::new(),
            mappings: HashMap::new(),
            syncs: HashMap::new(),
            next_sync: 1,
            strings: HashMap::new(),
            present_framebuffer: 0,
        })
    }

    pub fn api(&self) -> u32 {
        self.api
    }

    fn buffer(&self, target: GLenum) -> GLuint {
        let buffer = if target == gl::ELEMENT_ARRAY_BUFFER {
            self.element_buffers.get(&self.vertex_array)
        } else {
            self.buffers.get(&target)
        };
        buffer.copied().unwrap_or(0)
    }
}

// === Calling OpenGL ===

fn current_object(env: &mut Environment) -> Option<id> {
    let thread = env.current_thread;
    *env.framework_state.opengles.current_ctx_for_thread(thread)
}

/// Whether the app's current context is one of these, rather than for OpenGL ES
/// 1.1.
fn is_used(env: &mut Environment) -> bool {
    current_object(env).is_some_and(|object| {
        let object = env.objc.borrow::<EAGLContextHostObject>(object);
        object.es3.is_some()
    })
}

/// Get what the current context has, after making sure that it's also the one
/// that OpenGL uses. Without one, functions don't do anything.
fn context(env: &mut Environment) -> Option<&mut Context> {
    let object = current_object(env)?;
    let context = env
        .objc
        .borrow_mut::<EAGLContextHostObject>(object)
        .es3
        .as_mut()?;
    if !context.context.is_current() {
        let window = env.window.as_ref().unwrap();
        unsafe { window.make_gl_context_current(&context.context) };
    }
    Some(context)
}

/// Drivers need a lot of stack space for some things, like compiling shaders,
/// which can also happen while drawing. The stacks of emulated threads are too
/// small for that.
fn with_large_stack<R>(env: &mut Environment, function: impl FnOnce() -> R) -> R {
    struct Wrapper<T>(T);
    // SAFETY: It's still the same thread.
    unsafe impl<T> Send for Wrapper<T> {}
    impl<T> Wrapper<T> {
        fn into_inner(self) -> T {
            self.0
        }
    }
    let function = Wrapper(function);
    env.on_parent_stack_in_coroutine(move |_, _| Wrapper(function.into_inner()()))
        .into_inner()
}

/// Something that can be passed on to OpenGL.
trait Argument {
    type Host;
    fn to_host(self, env: &mut Environment) -> Self::Host;
}
macro_rules! same {
    ($($t:ty),*) => { $(impl Argument for $t {
        type Host = $t;
        fn to_host(self, _: &mut Environment) -> $t {
            self
        }
    })* };
}
same!(u32, i32, f32, u8);
impl<T> Argument for ConstPtr<T> {
    type Host = *const T;
    fn to_host(self, env: &mut Environment) -> *const T {
        host_pointer(env, self.cast_void()).cast()
    }
}
impl<T> Argument for MutPtr<T> {
    type Host = *mut T;
    fn to_host(self, env: &mut Environment) -> *mut T {
        host_pointer(env, self.cast_const().cast_void())
            .cast_mut()
            .cast()
    }
}

/// Where the memory at an address of the app really is
fn host_pointer(env: &mut Environment, pointer: ConstVoidPtr) -> *const c_void {
    if pointer.is_null() {
        return std::ptr::null();
    }
    // SAFETY: It's just used for calculating the address. The app is trusted
    // with passing something that makes sense.
    unsafe {
        env.mem
            .direct_memory_access_ptr()
            .cast_const()
            .byte_add(pointer.to_bits() as usize)
    }
}
/// The same for a pointer that's an offset instead if there is a buffer.
fn pointer_or_offset(env: &mut Environment, target: GLenum, pointer: ConstVoidPtr) -> *const c_void {
    match context(env) {
        Some(context) if context.buffer(target) != 0 => {
            // Small numbers aren't changed on the way here, larger ones could
            // only be the lower half of an address.
            pointer.to_bits() as usize as *const c_void
        }
        _ => host_pointer(env, pointer),
    }
}

/// Read an array of pointers.
fn read_pointers(env: &Environment, array: ConstVoidPtr, count: GLsizei) -> Vec<ConstVoidPtr> {
    (0..count.max(0) as u32)
        .map(|i| {
            let bits = if is_64bit() {
                env.mem.read(array.cast::<u64>() + i) as u32
            } else {
                env.mem.read(array.cast::<u32>() + i)
            };
            Ptr::from_bits(bits)
        })
        .collect()
}

/// Functions that are the same on the desktop
macro_rules! functions {
    ($($table:ident { $($name:ident = $gl:ident ($($arg:ident: $t:ty),*) $(-> $r:ty)?;)* })*) => {
        $($(
            #[allow(clippy::too_many_arguments)]
            fn $name(env: &mut Environment, $($arg: $t),*) $(-> $r)? {
                if context(env).is_none() || !gl::$gl::is_loaded() {
                    return Default::default();
                }
                $(let $arg = $arg.to_host(env);)*
                #[allow(clippy::macro_metavars_in_unsafe)]
                unsafe { gl::$gl($($arg.into_gl()),*) }
            }
        )*
        const $table: FunctionExports = &[$(functions!(@export $name ($($t),*))),*];)*
    };
    (@export $name:ident ($($t:ty),*)) => {
        (
            concat!("_", stringify!($name)),
            &($name as fn(&mut Environment, $($t),*) -> _)
        )
    };
}
/// The bindings distinguish between `char` and `unsigned char`.
trait IntoGl<T> {
    fn into_gl(self) -> T;
}
macro_rules! into_same {
    ($($t:ty),*) => { $(impl IntoGl<$t> for $t { fn into_gl(self) -> $t { self } })* };
}
into_same!(u32, i32, f32, u8);
impl<T, U> IntoGl<*const U> for *const T {
    fn into_gl(self) -> *const U {
        self.cast()
    }
}
impl<T, U> IntoGl<*mut U> for *mut T {
    fn into_gl(self) -> *mut U {
        self.cast()
    }
}

type In<T> = ConstPtr<T>;
type Out<T> = MutPtr<T>;

functions! {
    STATE_FUNCTIONS {
        glActiveTexture = ActiveTexture(texture: u32);
        glBlendColor = BlendColor(r: f32, g: f32, b: f32, a: f32);
        glBlendEquation = BlendEquation(mode: u32);
        glBlendEquationSeparate = BlendEquationSeparate(rgb: u32, alpha: u32);
        glBlendFunc = BlendFunc(source: u32, destination: u32);
        glBlendFuncSeparate = BlendFuncSeparate(source: u32, destination: u32, source_alpha: u32, destination_alpha: u32);
        glClearColor = ClearColor(r: f32, g: f32, b: f32, a: f32);
        glClearStencil = ClearStencil(value: i32);
        glColorMask = ColorMask(r: u8, g: u8, b: u8, a: u8);
        glCullFace = CullFace(mode: u32);
        glDepthFunc = DepthFunc(function: u32);
        glDepthMask = DepthMask(flag: u8);
        glDisable = Disable(cap: u32);
        glEnable = Enable(cap: u32);
        glFinish = Finish();
        glFlush = Flush();
        glFrontFace = FrontFace(mode: u32);
        glGetBooleanv = GetBooleanv(name: u32, out: Out<u8>);
        glGetError = GetError() -> u32;
        glGetFloatv = GetFloatv(name: u32, out: Out<f32>);
        glHint = Hint(target: u32, mode: u32);
        glIsEnabled = IsEnabled(cap: u32) -> u8;
        glLineWidth = LineWidth(width: f32);
        glPixelStorei = PixelStorei(name: u32, value: i32);
        glPolygonOffset = PolygonOffset(factor: f32, units: f32);
        glSampleCoverage = SampleCoverage(value: f32, invert: u8);
        glScissor = Scissor(x: i32, y: i32, width: i32, height: i32);
        glStencilFunc = StencilFunc(function: u32, reference: i32, mask: u32);
        glStencilFuncSeparate = StencilFuncSeparate(face: u32, function: u32, reference: i32, mask: u32);
        glStencilMask = StencilMask(mask: u32);
        glStencilMaskSeparate = StencilMaskSeparate(face: u32, mask: u32);
        glStencilOp = StencilOp(fail: u32, depth_fail: u32, pass: u32);
        glStencilOpSeparate = StencilOpSeparate(face: u32, fail: u32, depth_fail: u32, pass: u32);
        glViewport = Viewport(x: i32, y: i32, width: i32, height: i32);
        glGetIntegeri_v = GetIntegeri_v(target: u32, index: u32, out: Out<i32>);
        glGetInteger64v = GetInteger64v(name: u32, out: Out<i64>);
        glGetInteger64i_v = GetInteger64i_v(target: u32, index: u32, out: Out<i64>);
    }
    PROGRAM_FUNCTIONS {
        glAttachShader = AttachShader(program: u32, shader: u32);
        glBindAttribLocation = BindAttribLocation(program: u32, index: u32, name: In<u8>);
        glCreateProgram = CreateProgram() -> u32;
        glCreateShader = CreateShader(kind: u32) -> u32;
        glDeleteProgram = DeleteProgram(program: u32);
        glDeleteShader = DeleteShader(shader: u32);
        glDetachShader = DetachShader(program: u32, shader: u32);
        glGetActiveAttrib = GetActiveAttrib(program: u32, index: u32, capacity: i32, length: Out<i32>, size: Out<i32>, kind: Out<u32>, name: Out<u8>);
        glGetActiveUniform = GetActiveUniform(program: u32, index: u32, capacity: i32, length: Out<i32>, size: Out<i32>, kind: Out<u32>, name: Out<u8>);
        glGetAttachedShaders = GetAttachedShaders(program: u32, capacity: i32, count: Out<i32>, shaders: Out<u32>);
        glGetAttribLocation = GetAttribLocation(program: u32, name: In<u8>) -> i32;
        glGetProgramInfoLog = GetProgramInfoLog(program: u32, capacity: i32, length: Out<i32>, log: Out<u8>);
        glGetProgramiv = GetProgramiv(program: u32, name: u32, out: Out<i32>);
        glGetShaderInfoLog = GetShaderInfoLog(shader: u32, capacity: i32, length: Out<i32>, log: Out<u8>);
        glGetShaderSource = GetShaderSource(shader: u32, capacity: i32, length: Out<i32>, source: Out<u8>);
        glGetShaderiv = GetShaderiv(shader: u32, name: u32, out: Out<i32>);
        glGetUniformLocation = GetUniformLocation(program: u32, name: In<u8>) -> i32;
        glGetUniformfv = GetUniformfv(program: u32, location: i32, out: Out<f32>);
        glGetUniformiv = GetUniformiv(program: u32, location: i32, out: Out<i32>);
        glGetUniformuiv = GetUniformuiv(program: u32, location: i32, out: Out<u32>);
        glIsProgram = IsProgram(program: u32) -> u8;
        glIsShader = IsShader(shader: u32) -> u8;
        glUseProgram = UseProgram(program: u32);
        glUniform1f = Uniform1f(location: i32, x: f32);
        glUniform2f = Uniform2f(location: i32, x: f32, y: f32);
        glUniform3f = Uniform3f(location: i32, x: f32, y: f32, z: f32);
        glUniform4f = Uniform4f(location: i32, x: f32, y: f32, z: f32, w: f32);
        glUniform1i = Uniform1i(location: i32, x: i32);
        glUniform2i = Uniform2i(location: i32, x: i32, y: i32);
        glUniform3i = Uniform3i(location: i32, x: i32, y: i32, z: i32);
        glUniform4i = Uniform4i(location: i32, x: i32, y: i32, z: i32, w: i32);
        glUniform1ui = Uniform1ui(location: i32, x: u32);
        glUniform2ui = Uniform2ui(location: i32, x: u32, y: u32);
        glUniform3ui = Uniform3ui(location: i32, x: u32, y: u32, z: u32);
        glUniform4ui = Uniform4ui(location: i32, x: u32, y: u32, z: u32, w: u32);
        glUniform1fv = Uniform1fv(location: i32, count: i32, v: In<f32>);
        glUniform2fv = Uniform2fv(location: i32, count: i32, v: In<f32>);
        glUniform3fv = Uniform3fv(location: i32, count: i32, v: In<f32>);
        glUniform4fv = Uniform4fv(location: i32, count: i32, v: In<f32>);
        glUniform1iv = Uniform1iv(location: i32, count: i32, v: In<i32>);
        glUniform2iv = Uniform2iv(location: i32, count: i32, v: In<i32>);
        glUniform3iv = Uniform3iv(location: i32, count: i32, v: In<i32>);
        glUniform4iv = Uniform4iv(location: i32, count: i32, v: In<i32>);
        glUniform1uiv = Uniform1uiv(location: i32, count: i32, v: In<u32>);
        glUniform2uiv = Uniform2uiv(location: i32, count: i32, v: In<u32>);
        glUniform3uiv = Uniform3uiv(location: i32, count: i32, v: In<u32>);
        glUniform4uiv = Uniform4uiv(location: i32, count: i32, v: In<u32>);
        glUniformMatrix2fv = UniformMatrix2fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix3fv = UniformMatrix3fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix4fv = UniformMatrix4fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix2x3fv = UniformMatrix2x3fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix3x2fv = UniformMatrix3x2fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix2x4fv = UniformMatrix2x4fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix4x2fv = UniformMatrix4x2fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix3x4fv = UniformMatrix3x4fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glUniformMatrix4x3fv = UniformMatrix4x3fv(location: i32, count: i32, transpose: u8, v: In<f32>);
        glGetUniformBlockIndex = GetUniformBlockIndex(program: u32, name: In<u8>) -> u32;
        glGetActiveUniformBlockiv = GetActiveUniformBlockiv(program: u32, index: u32, name: u32, out: Out<i32>);
        glGetActiveUniformBlockName = GetActiveUniformBlockName(program: u32, index: u32, capacity: i32, length: Out<i32>, name: Out<u8>);
        glGetActiveUniformsiv = GetActiveUniformsiv(program: u32, count: i32, indices: In<u32>, name: u32, out: Out<i32>);
        glUniformBlockBinding = UniformBlockBinding(program: u32, index: u32, binding: u32);
        glGetFragDataLocation = GetFragDataLocation(program: u32, name: In<u8>) -> i32;
        glProgramParameteri = ProgramParameteri(program: u32, name: u32, value: i32);
        glGenProgramPipelines = GenProgramPipelines(count: i32, out: Out<u32>);
        glBindProgramPipeline = BindProgramPipeline(pipeline: u32);
        glDeleteProgramPipelines = DeleteProgramPipelines(count: i32, pipelines: In<u32>);
        glUseProgramStages = UseProgramStages(pipeline: u32, stages: u32, program: u32);
        glActiveShaderProgram = ActiveShaderProgram(pipeline: u32, program: u32);
        glValidateProgramPipeline = ValidateProgramPipeline(pipeline: u32);
        glGetProgramPipelineiv = GetProgramPipelineiv(pipeline: u32, name: u32, out: Out<i32>);
        glProgramUniform1i = ProgramUniform1i(program: u32, location: i32, x: i32);
        glProgramUniform1f = ProgramUniform1f(program: u32, location: i32, x: f32);
        glProgramUniform1fv = ProgramUniform1fv(program: u32, location: i32, count: i32, v: In<f32>);
        glProgramUniform2fv = ProgramUniform2fv(program: u32, location: i32, count: i32, v: In<f32>);
        glProgramUniform3fv = ProgramUniform3fv(program: u32, location: i32, count: i32, v: In<f32>);
        glProgramUniform4fv = ProgramUniform4fv(program: u32, location: i32, count: i32, v: In<f32>);
        glProgramUniformMatrix4fv = ProgramUniformMatrix4fv(program: u32, location: i32, count: i32, transpose: u8, v: In<f32>);
    }
    VERTEX_FUNCTIONS {
        glDisableVertexAttribArray = DisableVertexAttribArray(index: u32);
        glEnableVertexAttribArray = EnableVertexAttribArray(index: u32);
        glGetVertexAttribfv = GetVertexAttribfv(index: u32, name: u32, out: Out<f32>);
        glGetVertexAttribiv = GetVertexAttribiv(index: u32, name: u32, out: Out<i32>);
        glGetVertexAttribIiv = GetVertexAttribIiv(index: u32, name: u32, out: Out<i32>);
        glGetVertexAttribIuiv = GetVertexAttribIuiv(index: u32, name: u32, out: Out<u32>);
        glVertexAttrib1f = VertexAttrib1f(index: u32, x: f32);
        glVertexAttrib2f = VertexAttrib2f(index: u32, x: f32, y: f32);
        glVertexAttrib3f = VertexAttrib3f(index: u32, x: f32, y: f32, z: f32);
        glVertexAttrib4f = VertexAttrib4f(index: u32, x: f32, y: f32, z: f32, w: f32);
        glVertexAttrib1fv = VertexAttrib1fv(index: u32, v: In<f32>);
        glVertexAttrib2fv = VertexAttrib2fv(index: u32, v: In<f32>);
        glVertexAttrib3fv = VertexAttrib3fv(index: u32, v: In<f32>);
        glVertexAttrib4fv = VertexAttrib4fv(index: u32, v: In<f32>);
        glVertexAttribI4i = VertexAttribI4i(index: u32, x: i32, y: i32, z: i32, w: i32);
        glVertexAttribI4ui = VertexAttribI4ui(index: u32, x: u32, y: u32, z: u32, w: u32);
        glVertexAttribI4iv = VertexAttribI4iv(index: u32, v: In<i32>);
        glVertexAttribI4uiv = VertexAttribI4uiv(index: u32, v: In<u32>);
        glVertexAttribDivisor = VertexAttribDivisor(index: u32, divisor: u32);
        glGenVertexArrays = GenVertexArrays(count: i32, out: Out<u32>);
        glIsVertexArray = IsVertexArray(array: u32) -> u8;
        glGenBuffers = GenBuffers(count: i32, out: Out<u32>);
        glIsBuffer = IsBuffer(buffer: u32) -> u8;
        glGetBufferParameteriv = GetBufferParameteriv(target: u32, name: u32, out: Out<i32>);
        glBeginQuery = BeginQuery(target: u32, query: u32);
        glEndQuery = EndQuery(target: u32);
        glGenQueries = GenQueries(count: i32, out: Out<u32>);
        glDeleteQueries = DeleteQueries(count: i32, queries: In<u32>);
        glIsQuery = IsQuery(query: u32) -> u8;
        glGetQueryiv = GetQueryiv(target: u32, name: u32, out: Out<i32>);
        glGetQueryObjectuiv = GetQueryObjectuiv(query: u32, name: u32, out: Out<u32>);
        glBeginTransformFeedback = BeginTransformFeedback(mode: u32);
        glEndTransformFeedback = EndTransformFeedback();
        glPauseTransformFeedback = PauseTransformFeedback();
        glResumeTransformFeedback = ResumeTransformFeedback();
        glGenTransformFeedbacks = GenTransformFeedbacks(count: i32, out: Out<u32>);
        glDeleteTransformFeedbacks = DeleteTransformFeedbacks(count: i32, names: In<u32>);
        glBindTransformFeedback = BindTransformFeedback(target: u32, name: u32);
        glIsTransformFeedback = IsTransformFeedback(name: u32) -> u8;
        glGetTransformFeedbackVarying = GetTransformFeedbackVarying(program: u32, index: u32, capacity: i32, length: Out<i32>, size: Out<i32>, kind: Out<u32>, name: Out<u8>);
    }
    TEXTURE_FUNCTIONS {
        glBindTexture = BindTexture(target: u32, texture: u32);
        glCopyTexSubImage2D = CopyTexSubImage2D(target: u32, level: i32, x: i32, y: i32, from_x: i32, from_y: i32, width: i32, height: i32);
        glCopyTexSubImage3D = CopyTexSubImage3D(target: u32, level: i32, x: i32, y: i32, z: i32, from_x: i32, from_y: i32, width: i32, height: i32);
        glDeleteTextures = DeleteTextures(count: i32, textures: In<u32>);
        glGenTextures = GenTextures(count: i32, out: Out<u32>);
        glGenerateMipmap = GenerateMipmap(target: u32);
        glGetTexParameterfv = GetTexParameterfv(target: u32, name: u32, out: Out<f32>);
        glGetTexParameteriv = GetTexParameteriv(target: u32, name: u32, out: Out<i32>);
        glIsTexture = IsTexture(texture: u32) -> u8;
        glTexParameterf = TexParameterf(target: u32, name: u32, value: f32);
        glTexParameterfv = TexParameterfv(target: u32, name: u32, values: In<f32>);
        glTexParameteri = TexParameteri(target: u32, name: u32, value: i32);
        glTexParameteriv = TexParameteriv(target: u32, name: u32, values: In<i32>);
        glGenSamplers = GenSamplers(count: i32, out: Out<u32>);
        glDeleteSamplers = DeleteSamplers(count: i32, samplers: In<u32>);
        glIsSampler = IsSampler(sampler: u32) -> u8;
        glBindSampler = BindSampler(unit: u32, sampler: u32);
        glSamplerParameteri = SamplerParameteri(sampler: u32, name: u32, value: i32);
        glSamplerParameteriv = SamplerParameteriv(sampler: u32, name: u32, values: In<i32>);
        glSamplerParameterf = SamplerParameterf(sampler: u32, name: u32, value: f32);
        glSamplerParameterfv = SamplerParameterfv(sampler: u32, name: u32, values: In<f32>);
        glGetSamplerParameteriv = GetSamplerParameteriv(sampler: u32, name: u32, out: Out<i32>);
        glGetSamplerParameterfv = GetSamplerParameterfv(sampler: u32, name: u32, out: Out<f32>);
    }
    FRAMEBUFFER_FUNCTIONS {
        glBindFramebuffer = BindFramebuffer(target: u32, framebuffer: u32);
        glBindRenderbuffer = BindRenderbuffer(target: u32, renderbuffer: u32);
        glCheckFramebufferStatus = CheckFramebufferStatus(target: u32) -> u32;
        glClear = Clear(mask: u32);
        glClearBufferfi = ClearBufferfi(buffer: u32, draw_buffer: i32, depth: f32, stencil: i32);
        glClearBufferfv = ClearBufferfv(buffer: u32, draw_buffer: i32, value: In<f32>);
        glClearBufferiv = ClearBufferiv(buffer: u32, draw_buffer: i32, value: In<i32>);
        glClearBufferuiv = ClearBufferuiv(buffer: u32, draw_buffer: i32, value: In<u32>);
        glDeleteFramebuffers = DeleteFramebuffers(count: i32, framebuffers: In<u32>);
        glDeleteRenderbuffers = DeleteRenderbuffers(count: i32, renderbuffers: In<u32>);
        glFramebufferRenderbuffer = FramebufferRenderbuffer(target: u32, attachment: u32, renderbuffer_target: u32, renderbuffer: u32);
        glFramebufferTexture2D = FramebufferTexture2D(target: u32, attachment: u32, texture_target: u32, texture: u32, level: i32);
        glFramebufferTextureLayer = FramebufferTextureLayer(target: u32, attachment: u32, texture: u32, level: i32, layer: i32);
        glGenFramebuffers = GenFramebuffers(count: i32, out: Out<u32>);
        glGenRenderbuffers = GenRenderbuffers(count: i32, out: Out<u32>);
        glGetFramebufferAttachmentParameteriv = GetFramebufferAttachmentParameteriv(target: u32, attachment: u32, name: u32, out: Out<i32>);
        glGetRenderbufferParameteriv = GetRenderbufferParameteriv(target: u32, name: u32, out: Out<i32>);
        glIsFramebuffer = IsFramebuffer(framebuffer: u32) -> u8;
        glIsRenderbuffer = IsRenderbuffer(renderbuffer: u32) -> u8;
        glDrawBuffers = DrawBuffers(count: i32, buffers: In<u32>);
        glReadBuffer = ReadBuffer(buffer: u32);
    }
}

// === State ===

fn glClearDepthf(env: &mut Environment, depth: f32) {
    if context(env).is_some() {
        unsafe { gl::ClearDepth(depth as f64) }
    }
}
fn glDepthRangef(env: &mut Environment, near: f32, far: f32) {
    if context(env).is_some() {
        unsafe { gl::DepthRange(near as f64, far as f64) }
    }
}

const EXTENSION_NAMES: &str = "GL_OES_depth_texture GL_OES_depth24 GL_OES_element_index_uint \
    GL_OES_fbo_render_mipmap GL_OES_mapbuffer GL_OES_packed_depth_stencil GL_OES_rgb8_rgba8 \
    GL_OES_standard_derivatives GL_OES_texture_float GL_OES_texture_half_float \
    GL_OES_texture_half_float_linear GL_OES_vertex_array_object GL_EXT_blend_minmax \
    GL_EXT_color_buffer_half_float GL_EXT_debug_label GL_EXT_debug_marker \
    GL_EXT_discard_framebuffer GL_EXT_draw_instanced GL_EXT_instanced_arrays \
    GL_EXT_map_buffer_range GL_EXT_occlusion_query_boolean GL_EXT_read_format_bgra \
    GL_EXT_shader_texture_lod GL_EXT_shadow_samplers GL_EXT_sRGB \
    GL_EXT_texture_filter_anisotropic GL_EXT_texture_rg GL_EXT_texture_storage \
    GL_APPLE_framebuffer_multisample GL_APPLE_texture_format_BGRA8888 \
    GL_APPLE_texture_max_level GL_IMG_read_format GL_IMG_texture_compression_pvrtc \
    GL_KHR_texture_compression_astc_ldr";

fn glGetString(env: &mut Environment, name: u32) -> ConstPtr<u8> {
    let Some(context) = context(env) else {
        return Ptr::null();
    };
    if let Some(&string) = context.strings.get(&name) {
        return string;
    }
    let string = match (name, context.api) {
        (gl::VENDOR, _) => "Apple Inc.",
        (gl::RENDERER, _) => "Apple A9 GPU",
        (gl::VERSION, 2) => "OpenGL ES 2.0 Apple A9 GPU - 77.14",
        (gl::VERSION, _) => "OpenGL ES 3.0 Apple A9 GPU - 77.14",
        (gl::SHADING_LANGUAGE_VERSION, 2) => "OpenGL ES GLSL ES 1.00",
        (gl::SHADING_LANGUAGE_VERSION, _) => "OpenGL ES GLSL ES 3.00",
        (gl::EXTENSIONS, _) => EXTENSION_NAMES,
        _ => return Ptr::null(),
    };
    let string = env.mem.alloc_and_write_cstr(string.as_bytes()).cast_const();
    self::context(env).unwrap().strings.insert(name, string);
    string
}
fn glGetStringi(env: &mut Environment, name: u32, index: u32) -> ConstPtr<u8> {
    let Some(string) = EXTENSION_NAMES.split_whitespace().nth(index as usize) else {
        return Ptr::null();
    };
    let Some(context) = context(env) else {
        return Ptr::null();
    };
    if name != gl::EXTENSIONS {
        return Ptr::null();
    }
    // These aren't names of anything else.
    let key = 0x8000_0000 + index;
    if let Some(&string) = context.strings.get(&key) {
        return string;
    }
    let string = env.mem.alloc_and_write_cstr(string.as_bytes()).cast_const();
    self::context(env).unwrap().strings.insert(key, string);
    string
}

fn glGetIntegerv(env: &mut Environment, name: u32, out: MutPtr<i32>) {
    let Some(context) = context(env) else {
        return;
    };
    let (vertex_array, element_buffer) = (
        context.vertex_array,
        context.buffer(gl::ELEMENT_ARRAY_BUFFER),
    );
    let formats: Vec<i32> = compressed_formats().map(|format| format as i32).collect();
    let value = match name {
        gl::MAJOR_VERSION => context.api as i32,
        gl::MINOR_VERSION => 0,
        gl::NUM_EXTENSIONS => EXTENSION_NAMES.split_whitespace().count() as i32,
        gl::NUM_COMPRESSED_TEXTURE_FORMATS => formats.len() as i32,
        gl::NUM_PROGRAM_BINARY_FORMATS | gl::NUM_SHADER_BINARY_FORMATS => 0,
        gl::SHADER_COMPILER => 1,
        gl::MAX_VERTEX_UNIFORM_VECTORS => 512,
        gl::MAX_FRAGMENT_UNIFORM_VECTORS => 224,
        gl::MAX_VARYING_VECTORS => 15,
        gl::IMPLEMENTATION_COLOR_READ_FORMAT => gl::RGBA as i32,
        gl::IMPLEMENTATION_COLOR_READ_TYPE => gl::UNSIGNED_BYTE as i32,
        gl::VERTEX_ARRAY_BINDING => vertex_array as i32,
        gl::ELEMENT_ARRAY_BUFFER_BINDING => element_buffer as i32,
        gl::COMPRESSED_TEXTURE_FORMATS => {
            for (i, format) in formats.into_iter().enumerate() {
                env.mem.write(out + i as u32, format);
            }
            return;
        }
        _ => {
            let host = out.to_host(env);
            unsafe { gl::GetIntegerv(name, host) };
            // Some apps make things as large as possible.
            let limit = match name {
                gl::MAX_TEXTURE_SIZE | gl::MAX_CUBE_MAP_TEXTURE_SIZE => 8192,
                gl::MAX_RENDERBUFFER_SIZE => 8192,
                gl::MAX_SAMPLES => 4,
                gl::MAX_VERTEX_ATTRIBS => 16,
                gl::MAX_TEXTURE_IMAGE_UNITS | gl::MAX_VERTEX_TEXTURE_IMAGE_UNITS => 16,
                _ => return,
            };
            env.mem.read(out).min(limit)
        }
    };
    env.mem.write(out, value);
}

fn glGetShaderPrecisionFormat(
    env: &mut Environment,
    _shader: u32,
    kind: u32,
    range: MutPtr<i32>,
    precision: MutPtr<i32>,
) {
    let (bits, precision_bits) = match kind {
        gl::LOW_INT | gl::MEDIUM_INT | gl::HIGH_INT => (31, 0),
        _ => (127, 23),
    };
    env.mem.write(range, bits);
    env.mem.write(range + 1, if precision_bits == 0 { 30 } else { bits });
    env.mem.write(precision, precision_bits);
}

// === Shaders ===

fn glShaderSource(
    env: &mut Environment,
    shader: u32,
    count: i32,
    strings: ConstVoidPtr,
    lengths: ConstPtr<i32>,
) {
    if context(env).is_none() {
        return;
    }
    let mut source = Vec::new();
    for (i, string) in read_pointers(env, strings, count).into_iter().enumerate() {
        if string.is_null() {
            continue;
        }
        let length = if lengths.is_null() {
            -1
        } else {
            env.mem.read(lengths + i as u32)
        };
        let string: ConstPtr<u8> = string.cast();
        source.extend_from_slice(if length < 0 {
            env.mem.cstr_at(string)
        } else {
            env.mem.bytes_at(string, length as u32)
        });
    }
    // The length can include the null byte at the end.
    source.retain(|&byte| byte != 0);
    let source = String::from_utf8_lossy(&source);
    let source = if es::is_es() {
        source.into_owned()
    } else {
        to_desktop(&source)
    };
    let (pointer, length) = (source.as_ptr().cast(), source.len() as GLint);
    unsafe { gl::ShaderSource(shader, 1, &pointer, &length) };
}

/// Show what's wrong with a shader or program. Apps rarely do it themselves.
unsafe fn log_problem(what: &str, name: GLuint, is_program: bool) {
    let mut text = [0u8; 2048];
    let mut length = 0;
    let get = if is_program {
        gl::GetProgramInfoLog
    } else {
        gl::GetShaderInfoLog
    };
    get(name, 2048, &mut length, text.as_mut_ptr().cast());
    let text = String::from_utf8_lossy(&text[..length.clamp(0, 2048) as usize]);
    report_missing(format!(
        "OpenGL ES: a {what} doesn't work: {}",
        text.trim().replace('\n', " / ")
    ));
}

fn glCompileShader(env: &mut Environment, shader: u32) {
    if context(env).is_none() {
        return;
    }
    with_large_stack(env, || unsafe {
        gl::CompileShader(shader);
        let mut ok = 0;
        gl::GetShaderiv(shader, gl::COMPILE_STATUS, &mut ok);
        if ok == 0 {
            log_problem("shader", shader, false);
        }
    });
}
fn glLinkProgram(env: &mut Environment, program: u32) {
    if context(env).is_none() {
        return;
    }
    with_large_stack(env, || unsafe {
        gl::LinkProgram(program);
        let mut ok = 0;
        gl::GetProgramiv(program, gl::LINK_STATUS, &mut ok);
        if ok == 0 {
            log_problem("program", program, true);
        }
    });
}
fn glValidateProgram(env: &mut Environment, program: u32) {
    if context(env).is_some() {
        with_large_stack(env, || unsafe { gl::ValidateProgram(program) });
    }
}
fn glCreateShaderProgramv(env: &mut Environment, kind: u32, count: i32, strings: ConstVoidPtr) -> u32 {
    if context(env).is_none() {
        return 0;
    }
    unsafe {
        let shader = gl::CreateShader(kind);
        glShaderSource(env, shader, count, strings, Ptr::null());
        glCompileShader(env, shader);
        let program = gl::CreateProgram();
        gl::ProgramParameteri(program, gl::PROGRAM_SEPARABLE, 1);
        gl::AttachShader(program, shader);
        glLinkProgram(env, program);
        gl::DetachShader(program, shader);
        gl::DeleteShader(shader);
        program
    }
}
fn glReleaseShaderCompiler(_env: &mut Environment) {}
fn glShaderBinary(_env: &mut Environment, _: i32, _: ConstVoidPtr, _: u32, _: ConstVoidPtr, _: i32) {}
fn glProgramBinary(_env: &mut Environment, _: u32, _: u32, _: ConstVoidPtr, _: i32) {}
fn glGetProgramBinary(env: &mut Environment, _: u32, _: i32, length: MutPtr<i32>, _: MutVoidPtr, _: MutVoidPtr) {
    if !length.is_null() {
        env.mem.write(length, 0);
    }
}

fn c_strings(env: &mut Environment, count: i32, strings: ConstVoidPtr) -> Vec<*const GLchar> {
    read_pointers(env, strings, count)
        .into_iter()
        .map(|string| host_pointer(env, string).cast())
        .collect()
}
fn glTransformFeedbackVaryings(env: &mut Environment, program: u32, count: i32, names: ConstVoidPtr, mode: u32) {
    if context(env).is_some() {
        let names = c_strings(env, count, names);
        unsafe { gl::TransformFeedbackVaryings(program, count, names.as_ptr(), mode) };
    }
}
fn glGetUniformIndices(env: &mut Environment, program: u32, count: i32, names: ConstVoidPtr, out: MutPtr<u32>) {
    if context(env).is_some() {
        let (names, out) = (c_strings(env, count, names), out.to_host(env));
        unsafe { gl::GetUniformIndices(program, count, names.as_ptr(), out) };
    }
}

// === Buffers and drawing ===

fn glBindBuffer(env: &mut Environment, target: u32, buffer: u32) {
    if let Some(context) = context(env) {
        if target == gl::ELEMENT_ARRAY_BUFFER {
            context.element_buffers.insert(context.vertex_array, buffer);
        } else {
            context.buffers.insert(target, buffer);
        }
        unsafe { gl::BindBuffer(target, buffer) };
    }
}
fn glBindBufferBase(env: &mut Environment, target: u32, index: u32, buffer: u32) {
    if let Some(context) = context(env) {
        context.buffers.insert(target, buffer);
        unsafe { gl::BindBufferBase(target, index, buffer) };
    }
}
fn glBindBufferRange(env: &mut Environment, target: u32, index: u32, buffer: u32, offset: i32, size: i32) {
    if let Some(context) = context(env) {
        context.buffers.insert(target, buffer);
        unsafe { gl::BindBufferRange(target, index, buffer, offset as _, size as _) };
    }
}
fn glDeleteBuffers(env: &mut Environment, count: i32, buffers: ConstPtr<u32>) {
    let deleted: Vec<u32> = (0..count.max(0) as u32)
        .map(|i| env.mem.read(buffers + i))
        .collect();
    if let Some(context) = context(env) {
        let all = context
            .buffers
            .values_mut()
            .chain(context.element_buffers.values_mut());
        for bound in all {
            if deleted.contains(bound) {
                *bound = 0;
            }
        }
        unsafe { gl::DeleteBuffers(count, deleted.as_ptr()) };
    }
}
fn glBindVertexArray(env: &mut Environment, array: u32) {
    if let Some(context) = context(env) {
        context.vertex_array = array;
        unsafe { gl::BindVertexArray(array) };
    }
}
fn glDeleteVertexArrays(env: &mut Environment, count: i32, arrays: ConstPtr<u32>) {
    let deleted: Vec<u32> = (0..count.max(0) as u32)
        .map(|i| env.mem.read(arrays + i))
        .filter(|&array| array != 0)
        .collect();
    if let Some(context) = context(env) {
        for array in &deleted {
            context.element_buffers.remove(array);
            if context.vertex_array == *array {
                context.vertex_array = 0;
            }
        }
        unsafe { gl::DeleteVertexArrays(deleted.len() as _, deleted.as_ptr()) };
    }
}
fn glBufferData(env: &mut Environment, target: u32, size: i32, data: ConstVoidPtr, usage: u32) {
    if context(env).is_some() {
        let data = host_pointer(env, data);
        unsafe { gl::BufferData(target, size as _, data, usage) };
    }
}
fn glBufferSubData(env: &mut Environment, target: u32, offset: i32, size: i32, data: ConstVoidPtr) {
    if context(env).is_some() && size > 0 {
        let data = host_pointer(env, data);
        unsafe { gl::BufferSubData(target, offset as _, size as _, data) };
    }
}
fn glCopyBufferSubData(env: &mut Environment, from: u32, to: u32, from_offset: i32, to_offset: i32, size: i32) {
    if context(env).is_some() {
        unsafe { gl::CopyBufferSubData(from, to, from_offset as _, to_offset as _, size as _) };
    }
}

const MAP_WRITE: u32 = gl::MAP_WRITE_BIT;

/// The app gets a copy, because it can't access other memory than its own.
fn map(env: &mut Environment, target: u32, offset: i32, size: i32, access: u32) -> MutVoidPtr {
    if context(env).is_none() || size <= 0 {
        return Ptr::null();
    }
    let memory = env.mem.alloc(size as u32);
    let discards = access & (gl::MAP_INVALIDATE_RANGE_BIT | gl::MAP_INVALIDATE_BUFFER_BIT) != 0;
    if !discards {
        let host = memory.to_host(env);
        unsafe { gl::GetBufferSubData(target, offset as _, size as _, host) };
    }
    let mapping = Mapping {
        memory,
        size: size as u32,
        offset: offset as _,
        write: access & MAP_WRITE != 0,
        explicit_flush: access & gl::MAP_FLUSH_EXPLICIT_BIT != 0,
    };
    let old = context(env).unwrap().mappings.insert(target, mapping);
    if let Some(old) = old {
        env.mem.free(old.memory);
    }
    memory
}
fn glMapBufferRange(env: &mut Environment, target: u32, offset: i32, size: i32, access: u32) -> MutVoidPtr {
    map(env, target, offset, size, access)
}
fn glMapBufferOES(env: &mut Environment, target: u32, _access: u32) -> MutVoidPtr {
    let mut size = 0;
    if context(env).is_some() {
        unsafe { gl::GetBufferParameteriv(target, gl::BUFFER_SIZE, &mut size) };
    }
    map(env, target, 0, size, MAP_WRITE)
}
fn glFlushMappedBufferRange(env: &mut Environment, target: u32, offset: i32, size: i32) {
    let Some(context) = context(env) else {
        return;
    };
    if let Some(mapping) = context.mappings.get(&target) {
        let (from, to) = (mapping.memory, mapping.offset + offset as GLintptr);
        let from = host_pointer(env, (from.cast::<u8>() + offset as u32).cast_const().cast_void());
        unsafe { gl::BufferSubData(target, to, size as _, from) };
    }
}
fn glUnmapBuffer(env: &mut Environment, target: u32) -> u8 {
    let Some(mapping) = context(env).and_then(|context| context.mappings.remove(&target)) else {
        return 0;
    };
    if mapping.write && !mapping.explicit_flush {
        let from = host_pointer(env, mapping.memory.cast_const());
        unsafe { gl::BufferSubData(target, mapping.offset, mapping.size as _, from) };
    }
    env.mem.free(mapping.memory);
    1
}
fn glGetBufferPointerv(env: &mut Environment, target: u32, _name: u32, out: MutPtr<MutVoidPtr>) {
    let memory = context(env)
        .and_then(|context| context.mappings.get(&target))
        .map_or(Ptr::null(), |mapping| mapping.memory);
    env.mem.write(out, memory);
}

fn glVertexAttribPointer(env: &mut Environment, index: u32, size: i32, kind: u32, normalized: u8, stride: i32, pointer: ConstVoidPtr) {
    let pointer = pointer_or_offset(env, gl::ARRAY_BUFFER, pointer);
    let kind = if kind == HALF_FLOAT_OES {
        gl::HALF_FLOAT
    } else {
        kind
    };
    if context(env).is_some() {
        unsafe { gl::VertexAttribPointer(index, size, kind, normalized, stride, pointer) };
    }
}
fn glVertexAttribIPointer(env: &mut Environment, index: u32, size: i32, kind: u32, stride: i32, pointer: ConstVoidPtr) {
    let pointer = pointer_or_offset(env, gl::ARRAY_BUFFER, pointer);
    if context(env).is_some() {
        unsafe { gl::VertexAttribIPointer(index, size, kind, stride, pointer) };
    }
}
fn glDrawArrays(env: &mut Environment, mode: u32, first: i32, count: i32) {
    if context(env).is_some() {
        with_large_stack(env, || unsafe { gl::DrawArrays(mode, first, count) });
    }
}
fn glDrawArraysInstanced(env: &mut Environment, mode: u32, first: i32, count: i32, instances: i32) {
    if context(env).is_some() {
        with_large_stack(env, || unsafe {
            gl::DrawArraysInstanced(mode, first, count, instances)
        });
    }
}
fn glDrawElements(env: &mut Environment, mode: u32, count: i32, kind: u32, indices: ConstVoidPtr) {
    let indices = pointer_or_offset(env, gl::ELEMENT_ARRAY_BUFFER, indices);
    if context(env).is_some() {
        with_large_stack(env, || unsafe { gl::DrawElements(mode, count, kind, indices) });
    }
}
fn glDrawElementsInstanced(env: &mut Environment, mode: u32, count: i32, kind: u32, indices: ConstVoidPtr, instances: i32) {
    let indices = pointer_or_offset(env, gl::ELEMENT_ARRAY_BUFFER, indices);
    if context(env).is_some() {
        with_large_stack(env, || unsafe {
            gl::DrawElementsInstanced(mode, count, kind, indices, instances)
        });
    }
}
fn glDrawRangeElements(env: &mut Environment, mode: u32, _start: u32, _end: u32, count: i32, kind: u32, indices: ConstVoidPtr) {
    glDrawElements(env, mode, count, kind, indices);
}

// === Synchronization ===

fn glFenceSync(env: &mut Environment, condition: u32, flags: u32) -> ConstVoidPtr {
    let Some(context) = context(env) else {
        return Ptr::null();
    };
    let sync = unsafe { gl::FenceSync(condition, flags) };
    let name = context.next_sync;
    context.next_sync += 1;
    context.syncs.insert(name, sync);
    Ptr::from_bits(name)
}
fn glIsSync(env: &mut Environment, sync: ConstVoidPtr) -> u8 {
    context(env).is_some_and(|context| context.syncs.contains_key(&sync.to_bits())) as u8
}
fn glDeleteSync(env: &mut Environment, sync: ConstVoidPtr) {
    if let Some(sync) = context(env).and_then(|context| context.syncs.remove(&sync.to_bits())) {
        unsafe { gl::DeleteSync(sync) };
    }
}
fn glClientWaitSync(env: &mut Environment, sync: ConstVoidPtr, flags: u32, timeout: u64) -> u32 {
    match context(env).and_then(|context| context.syncs.get(&sync.to_bits()).copied()) {
        Some(sync) => unsafe { gl::ClientWaitSync(sync, flags, timeout) },
        None => gl::ALREADY_SIGNALED,
    }
}
fn glWaitSync(env: &mut Environment, sync: ConstVoidPtr, flags: u32, timeout: u64) {
    if let Some(sync) = context(env).and_then(|context| context.syncs.get(&sync.to_bits()).copied()) {
        unsafe { gl::WaitSync(sync, flags, timeout) };
    }
}
fn glGetSynciv(env: &mut Environment, sync: ConstVoidPtr, name: u32, capacity: i32, length: MutPtr<i32>, out: MutPtr<i32>) {
    let (length, out) = (length.to_host(env), out.to_host(env));
    if let Some(sync) = context(env).and_then(|context| context.syncs.get(&sync.to_bits()).copied()) {
        unsafe { gl::GetSynciv(sync, name, capacity, length, out) };
    }
}

// === Textures ===

const HALF_FLOAT_OES: GLenum = 0x8d61;
const BGRA8_EXT: GLenum = 0x93a1;
const ALPHA: GLenum = 0x1906;
const LUMINANCE: GLenum = 0x1909;
const LUMINANCE_ALPHA: GLenum = 0x190a;

/// Get the desktop's internal format, format and type.
fn texture_format(internal: GLenum, format: GLenum, kind: GLenum) -> (GLenum, GLenum, GLenum) {
    if es::is_es() && matches!(internal, ALPHA | LUMINANCE | LUMINANCE_ALPHA) {
        return (internal, format, kind);
    }
    let kind = if kind == HALF_FLOAT_OES {
        gl::HALF_FLOAT
    } else {
        kind
    };
    let internal = match (internal, kind) {
        (gl::RGBA, gl::FLOAT) => gl::RGBA32F,
        (gl::RGBA, gl::HALF_FLOAT) => gl::RGBA16F,
        (gl::RGB, gl::FLOAT) => gl::RGB32F,
        (gl::RGB, gl::HALF_FLOAT) => gl::RGB16F,
        (gl::RG, gl::FLOAT) => gl::RG32F,
        (gl::RG, gl::HALF_FLOAT) => gl::RG16F,
        (gl::RED, gl::FLOAT) => gl::R32F,
        (gl::RED, gl::HALF_FLOAT) => gl::R16F,
        (ALPHA, gl::FLOAT) => 0x8816,
        (ALPHA, gl::HALF_FLOAT) => 0x881c,
        (LUMINANCE, gl::FLOAT) => 0x8818,
        (LUMINANCE, gl::HALF_FLOAT) => 0x881e,
        (LUMINANCE_ALPHA, gl::FLOAT) => 0x8819,
        (LUMINANCE_ALPHA, gl::HALF_FLOAT) => 0x881f,
        (gl::RG, _) => gl::RG8,
        (gl::RED, _) => gl::R8,
        _ => sized_format(internal),
    };
    let format = match format {
        gl::SRGB => gl::RGB,
        gl::SRGB_ALPHA => gl::RGBA,
        _ => format,
    };
    (internal, format, kind)
}
/// Replace internal formats that don't exist on the desktop.
fn sized_format(internal: GLenum) -> GLenum {
    match internal {
        gl::BGRA | BGRA8_EXT => gl::RGBA8,
        // Only newer versions have it.
        gl::RGB565 if !es::is_es() => gl::RGB8,
        _ => internal,
    }
}

/// Compressed formats that apps can use
fn compressed_formats() -> impl Iterator<Item = GLenum> {
    (0x8c00..=0x8c03)
        .chain(0x9270..=0x9279)
        .chain(0x93b0..=0x93bd)
        .chain(0x93d0..=0x93dd)
}
fn compressed_format(format: GLenum) -> Option<Format> {
    // These use the numbers of Metal.
    pixel_format(match format {
        // PVRTC, first with 4 bits per pixel, then with 2, both without alpha
        0x8c00 => 162,
        0x8c01 => 160,
        0x8c02 => 166,
        0x8c03 => 164,
        // The same with sRGB
        0x8a54 => 161,
        0x8a55 => 163,
        0x8a56 => 165,
        0x8a57 => 167,
        // EAC and ETC. The old ETC1 is a part of ETC2.
        0x9270 => 170,
        0x9272 => 174,
        0x8d64 | 0x9274 => 180,
        0x9275 => 181,
        0x9276 => 182,
        0x9277 => 183,
        0x9278 => 178,
        0x9279 => 179,
        // ASTC. Metal has numbers for two sizes that don't exist.
        0x93b0..=0x93b4 => 204 + (format - 0x93b0),
        0x93b5..=0x93bd => 204 + (format - 0x93b0) + 1,
        0x93d0..=0x93d4 => 186 + (format - 0x93d0),
        0x93d5..=0x93dd => 186 + (format - 0x93d0) + 1,
        _ => return None,
    })
}
/// Get the bytes of a compressed texture, wherever they are.
fn compressed_data(env: &mut Environment, size: i32, data: ConstVoidPtr) -> Vec<u8> {
    let size = size.max(0) as u32;
    let buffer = context(env).map_or(0, |context| context.buffer(gl::PIXEL_UNPACK_BUFFER));
    if buffer != 0 {
        let mut bytes = vec![0; size as usize];
        let offset = data.to_bits() as GLintptr;
        unsafe {
            gl::GetBufferSubData(gl::PIXEL_UNPACK_BUFFER, offset, size as _, bytes.as_mut_ptr().cast());
        }
        bytes
    } else if data.is_null() {
        vec![0; size as usize]
    } else {
        env.mem.bytes_at(data.cast::<u8>(), size).to_vec()
    }
}
/// Decompress a texture and upload it with a function that takes the pointer.
/// There can be several layers, one after another. The pixels are BGRA.
fn upload_compressed(
    env: &mut Environment,
    format: Format,
    (width, height, layers): (i32, i32, i32),
    data: Vec<u8>,
    upload: impl FnOnce(*const c_void),
) {
    let (width, height) = (width.max(1) as usize, height.max(1) as usize);
    let layers = layers.max(1) as usize;
    let mut pixels = vec![0u32; width * height * layers];
    let size = data.len() / layers;
    for (pixels, data) in pixels
        .chunks_exact_mut(width * height)
        .zip(data.chunks_exact(size.max(1)))
    {
        if let Err(e) = format.decode(data, width, height, pixels) {
            log!("Couldn't decompress a texture: {e}");
        }
    }
    with_plain_unpacking(env, || upload(pixels.as_ptr().cast()));
}
/// Do something without the app's settings for how pixels are stored.
fn with_plain_unpacking(env: &mut Environment, function: impl FnOnce()) {
    let buffer = context(env).map_or(0, |context| context.buffer(gl::PIXEL_UNPACK_BUFFER));
    let names = [
        gl::UNPACK_ALIGNMENT,
        gl::UNPACK_ROW_LENGTH,
        gl::UNPACK_IMAGE_HEIGHT,
        gl::UNPACK_SKIP_PIXELS,
        gl::UNPACK_SKIP_ROWS,
        gl::UNPACK_SKIP_IMAGES,
    ];
    unsafe {
        let old = names.map(|name| {
            let mut value = 0;
            gl::GetIntegerv(name, &mut value);
            gl::PixelStorei(name, if name == gl::UNPACK_ALIGNMENT { 4 } else { 0 });
            value
        });
        if buffer != 0 {
            gl::BindBuffer(gl::PIXEL_UNPACK_BUFFER, 0);
        }
        function();
        if buffer != 0 {
            gl::BindBuffer(gl::PIXEL_UNPACK_BUFFER, buffer);
        }
        for (name, value) in names.into_iter().zip(old) {
            gl::PixelStorei(name, value);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn glTexImage2D(env: &mut Environment, target: u32, level: i32, internal: i32, width: i32, height: i32, border: i32, format: u32, kind: u32, pixels: ConstVoidPtr) {
    let pixels = pointer_or_offset(env, gl::PIXEL_UNPACK_BUFFER, pixels);
    if context(env).is_some() {
        let (internal, format, kind) = texture_format(internal as u32, format, kind);
        unsafe {
            gl::TexImage2D(target, level, internal as _, width, height, border, format, kind, pixels)
        };
    }
}
#[allow(clippy::too_many_arguments)]
fn glTexSubImage2D(env: &mut Environment, target: u32, level: i32, x: i32, y: i32, width: i32, height: i32, format: u32, kind: u32, pixels: ConstVoidPtr) {
    let pixels = pointer_or_offset(env, gl::PIXEL_UNPACK_BUFFER, pixels);
    if context(env).is_some() {
        let (_, format, kind) = texture_format(format, format, kind);
        unsafe { gl::TexSubImage2D(target, level, x, y, width, height, format, kind, pixels) };
    }
}
#[allow(clippy::too_many_arguments)]
fn glTexImage3D(env: &mut Environment, target: u32, level: i32, internal: i32, width: i32, height: i32, depth: i32, border: i32, format: u32, kind: u32, pixels: ConstVoidPtr) {
    let pixels = pointer_or_offset(env, gl::PIXEL_UNPACK_BUFFER, pixels);
    if context(env).is_some() {
        let (internal, format, kind) = texture_format(internal as u32, format, kind);
        unsafe {
            gl::TexImage3D(target, level, internal as _, width, height, depth, border, format, kind, pixels)
        };
    }
}
/// There are too many arguments for a normal function.
struct TexSubImage3D;
impl CallFromGuest for TexSubImage3D {
    fn call_from_guest(&self, env: &mut Environment) {
        let [target, level, x, y, z, width, height, depth, format, kind, pixels] = arguments(env, true);
        let pixels = pointer_or_offset(env, gl::PIXEL_UNPACK_BUFFER, Ptr::from_bits(pixels));
        if context(env).is_some() {
            let (_, format, kind) = texture_format(format, format, kind);
            unsafe {
                gl::TexSubImage3D(
                    target, level as _, x as _, y as _, z as _, width as _, height as _,
                    depth as _, format, kind, pixels,
                )
            };
        }
    }
}
struct CompressedTexSubImage3D;
impl CallFromGuest for CompressedTexSubImage3D {
    fn call_from_guest(&self, env: &mut Environment) {
        let [target, level, x, y, z, width, height, depth, format, size, data] = arguments(env, true);
        let Some(format) = compressed_format(format) else {
            return;
        };
        let data = compressed_data(env, size as i32, Ptr::from_bits(data));
        let size = (width as i32, height as i32, depth as i32);
        upload_compressed(env, format, size, data, |pixels| unsafe {
            gl::TexSubImage3D(
                target, level as _, x as _, y as _, z as _, width as _, height as _, depth as _,
                gl::BGRA, gl::UNSIGNED_BYTE, pixels,
            )
        });
    }
}
/// Read arguments that are all integers or pointers. In 64-bit apps, those that
/// don't fit in registers only take as much space as they need, so it has to be
/// known which of them are pointers.
fn arguments<const N: usize>(env: &Environment, is_last_a_pointer: bool) -> [u32; N] {
    let (stack, registers) = if is_64bit() {
        let reader = crate::abi64::ArgReader::new(&env.cpu, &env.mem);
        (reader.stack(), 8)
    } else {
        (env.cpu.regs()[crate::cpu::Cpu::SP], 4)
    };
    std::array::from_fn(|i| {
        if i < registers {
            return if is_64bit() {
                env.cpu.x()[i] as u32
            } else {
                env.cpu.regs()[i]
            };
        }
        let mut offset = (i - registers) as u32 * 4;
        if is_64bit() && is_last_a_pointer && i + 1 == N {
            offset = offset.next_multiple_of(8);
        }
        env.mem.read(ConstPtr::<u32>::from_bits(stack + offset))
    })
}

#[allow(clippy::too_many_arguments)]
fn glCompressedTexImage2D(env: &mut Environment, target: u32, level: i32, internal: u32, width: i32, height: i32, border: i32, size: i32, data: ConstVoidPtr) {
    if context(env).is_none() {
        return;
    }
    let Some(format) = compressed_format(internal) else {
        report_missing(format!("OpenGL ES: compressed texture format {internal:#x}"));
        return;
    };
    let data = compressed_data(env, size, data);
    upload_compressed(env, format, (width, height, 1), data, |pixels| unsafe {
        gl::TexImage2D(
            target, level, format.internal as _, width, height, border, gl::BGRA,
            gl::UNSIGNED_BYTE, pixels,
        )
    });
}
#[allow(clippy::too_many_arguments)]
fn glCompressedTexSubImage2D(env: &mut Environment, target: u32, level: i32, x: i32, y: i32, width: i32, height: i32, format: u32, size: i32, data: ConstVoidPtr) {
    if context(env).is_none() {
        return;
    }
    let Some(format) = compressed_format(format) else {
        return;
    };
    let data = compressed_data(env, size, data);
    upload_compressed(env, format, (width, height, 1), data, |pixels| unsafe {
        gl::TexSubImage2D(target, level, x, y, width, height, gl::BGRA, gl::UNSIGNED_BYTE, pixels)
    });
}
#[allow(clippy::too_many_arguments)]
fn glCompressedTexImage3D(env: &mut Environment, target: u32, level: i32, internal: u32, width: i32, height: i32, depth: i32, border: i32, size: i32, data: ConstVoidPtr) {
    if context(env).is_none() {
        return;
    }
    let Some(format) = compressed_format(internal) else {
        return;
    };
    let data = compressed_data(env, size, data);
    upload_compressed(env, format, (width, height, depth), data, |pixels| unsafe {
        gl::TexImage3D(
            target, level, format.internal as _, width, height, depth, border, gl::BGRA,
            gl::UNSIGNED_BYTE, pixels,
        )
    });
}
#[allow(clippy::too_many_arguments)]
fn glCopyTexImage2D(env: &mut Environment, target: u32, level: i32, internal: u32, x: i32, y: i32, width: i32, height: i32, border: i32) {
    if context(env).is_some() {
        let internal = sized_format(internal);
        unsafe { gl::CopyTexImage2D(target, level, internal, x, y, width, height, border) };
    }
}
fn storage_format(internal: GLenum) -> GLenum {
    compressed_format(internal).map_or(sized_format(internal), |format| format.internal)
}
/// A format and type that go with an internal format, for making a texture
/// without any pixels.
fn upload_format(internal: GLenum) -> (GLenum, GLenum) {
    match internal {
        gl::DEPTH_COMPONENT16 | gl::DEPTH_COMPONENT24 | gl::DEPTH_COMPONENT32F => {
            (gl::DEPTH_COMPONENT, gl::FLOAT)
        }
        gl::DEPTH24_STENCIL8 => (gl::DEPTH_STENCIL, gl::UNSIGNED_INT_24_8),
        gl::DEPTH32F_STENCIL8 => (gl::DEPTH_STENCIL, gl::FLOAT_32_UNSIGNED_INT_24_8_REV),
        gl::R8UI | gl::R16UI | gl::R32UI | gl::RG8UI | gl::RG16UI | gl::RG32UI | gl::RGBA8UI
        | gl::RGBA16UI | gl::RGBA32UI | gl::R8I | gl::R16I | gl::R32I | gl::RG8I | gl::RG16I
        | gl::RG32I | gl::RGBA8I | gl::RGBA16I | gl::RGBA32I => {
            (gl::RGBA_INTEGER, gl::UNSIGNED_INT)
        }
        _ => (gl::RGBA, gl::UNSIGNED_BYTE),
    }
}
fn glTexStorage2D(env: &mut Environment, target: u32, levels: i32, internal: u32, width: i32, height: i32) {
    if context(env).is_none() {
        return;
    }
    if es::is_es() {
        unsafe { gl::TexStorage2D(target, levels, sized_format(internal), width, height) };
        return;
    }
    let internal = storage_format(internal);
    // Like this, it works with older versions too, and also with the older
    // formats.
    with_plain_unpacking(env, || unsafe {
        let (format, kind) = upload_format(internal);
        for level in 0..levels {
            let (width, height) = ((width >> level).max(1), (height >> level).max(1));
            let targets = if target == gl::TEXTURE_CUBE_MAP {
                gl::TEXTURE_CUBE_MAP_POSITIVE_X..=gl::TEXTURE_CUBE_MAP_NEGATIVE_Z
            } else {
                target..=target
            };
            for target in targets {
                gl::TexImage2D(target, level, internal as _, width, height, 0, format, kind, std::ptr::null());
            }
        }
        gl::TexParameteri(target, gl::TEXTURE_MAX_LEVEL, levels - 1);
    });
}
fn glTexStorage3D(env: &mut Environment, target: u32, levels: i32, internal: u32, width: i32, height: i32, depth: i32) {
    if context(env).is_none() {
        return;
    }
    if es::is_es() {
        let internal = sized_format(internal);
        unsafe { gl::TexStorage3D(target, levels, internal, width, height, depth) };
        return;
    }
    let internal = storage_format(internal);
    with_plain_unpacking(env, || unsafe {
        let (format, kind) = upload_format(internal);
        for level in 0..levels {
            let (width, height) = ((width >> level).max(1), (height >> level).max(1));
            let depth = if target == gl::TEXTURE_3D {
                (depth >> level).max(1)
            } else {
                depth
            };
            gl::TexImage3D(target, level, internal as _, width, height, depth, 0, format, kind, std::ptr::null());
        }
        gl::TexParameteri(target, gl::TEXTURE_MAX_LEVEL, levels - 1);
    });
}

// === Framebuffers ===

#[allow(clippy::too_many_arguments)]
fn glReadPixels(env: &mut Environment, x: i32, y: i32, width: i32, height: i32, format: u32, kind: u32, pixels: MutVoidPtr) {
    let pixels = pointer_or_offset(env, gl::PIXEL_PACK_BUFFER, pixels.cast_const());
    if context(env).is_some() {
        let (_, format, kind) = texture_format(format, format, kind);
        unsafe { gl::ReadPixels(x, y, width, height, format, kind, pixels.cast_mut()) };
    }
}
struct BlitFramebuffer;
impl CallFromGuest for BlitFramebuffer {
    fn call_from_guest(&self, env: &mut Environment) {
        let [x0, y0, x1, y1, to_x0, to_y0, to_x1, to_y1, mask, filter] = arguments(env, false);
        if context(env).is_some() {
            unsafe {
                gl::BlitFramebuffer(
                    x0 as _, y0 as _, x1 as _, y1 as _, to_x0 as _, to_y0 as _, to_x1 as _,
                    to_y1 as _, mask, filter,
                )
            };
        }
    }
}
fn renderbuffer_format(internal: GLenum) -> GLenum {
    match internal {
        // Desktop graphics cards don't always support the smaller ones.
        gl::RGBA4 | gl::RGB5_A1 => gl::RGBA8,
        // Some apps attach this together with a separate depth buffer. That
        // only works if both are the same.
        _ => sized_format(internal),
    }
}
fn glRenderbufferStorage(env: &mut Environment, target: u32, internal: u32, width: i32, height: i32) {
    if context(env).is_some() {
        unsafe { gl::RenderbufferStorage(target, renderbuffer_format(internal), width, height) };
    }
}
fn glRenderbufferStorageMultisample(env: &mut Environment, target: u32, samples: i32, internal: u32, width: i32, height: i32) {
    if context(env).is_some() {
        let internal = renderbuffer_format(internal);
        unsafe { gl::RenderbufferStorageMultisample(target, samples, internal, width, height) };
    }
}
/// From an extension for OpenGL ES 2: copies everything from one to the other.
fn glResolveMultisampleFramebufferAPPLE(env: &mut Environment) {
    if context(env).is_none() {
        return;
    }
    unsafe {
        let (mut kind, mut name) = (0, 0);
        let get = |what, out: &mut GLint| {
            gl::GetFramebufferAttachmentParameteriv(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, what, out)
        };
        get(gl::FRAMEBUFFER_ATTACHMENT_OBJECT_TYPE, &mut kind);
        get(gl::FRAMEBUFFER_ATTACHMENT_OBJECT_NAME, &mut name);
        if kind as GLenum != gl::RENDERBUFFER {
            return;
        }
        let (width, height) = renderbuffer_size(name as GLuint);
        let scissor = gl::IsEnabled(gl::SCISSOR_TEST);
        gl::Disable(gl::SCISSOR_TEST);
        gl::BlitFramebuffer(0, 0, width, height, 0, 0, width, height, gl::COLOR_BUFFER_BIT, gl::NEAREST);
        if scissor != 0 {
            gl::Enable(gl::SCISSOR_TEST);
        }
    }
}
unsafe fn renderbuffer_size(name: GLuint) -> (i32, i32) {
    let (mut old, mut width, mut height) = (0, 0, 0);
    gl::GetIntegerv(gl::RENDERBUFFER_BINDING, &mut old);
    gl::BindRenderbuffer(gl::RENDERBUFFER, name);
    gl::GetRenderbufferParameteriv(gl::RENDERBUFFER, gl::RENDERBUFFER_WIDTH, &mut width);
    gl::GetRenderbufferParameteriv(gl::RENDERBUFFER, gl::RENDERBUFFER_HEIGHT, &mut height);
    gl::BindRenderbuffer(gl::RENDERBUFFER, old as GLuint);
    (width, height)
}
// These only say that something isn't needed anymore.
fn glInvalidateFramebuffer(_env: &mut Environment, _: u32, _: i32, _: ConstPtr<u32>) {}
fn glInvalidateSubFramebuffer(_env: &mut Environment, _: u32, _: i32, _: ConstPtr<u32>, _: i32, _: i32, _: i32, _: i32) {}

// These are only for tools that developers use.
fn glLabelObjectEXT(_env: &mut Environment, _: u32, _: u32, _: i32, _: ConstPtr<u8>) {}
fn glInsertEventMarkerEXT(_env: &mut Environment, _: i32, _: ConstPtr<u8>) {}
fn glPushGroupMarkerEXT(_env: &mut Environment, _: i32, _: ConstPtr<u8>) {}
fn glPopGroupMarkerEXT(_env: &mut Environment) {}

// === For EAGLContext ===

/// Give the app's current renderbuffer the size of a layer.
pub fn renderbuffer_storage(env: &mut Environment, this: id, layer: id, is_srgb: bool) -> bool {
    let bounds: crate::frameworks::core_graphics::CGRect = msg![env; layer bounds];
    let scale: f32 = msg![env; layer contentsScale];
    let (width, height) = (
        (bounds.size.width * scale).round() as i32,
        (bounds.size.height * scale).round() as i32,
    );
    if width <= 0 || height <= 0 {
        return false;
    }
    with_context_of(env, this, |_| unsafe {
        let format = if is_srgb { gl::SRGB8_ALPHA8 } else { gl::RGBA8 };
        gl::RenderbufferStorage(gl::RENDERBUFFER, format, width, height);
    });
    true
}
/// The renderbuffer that the app has bound
pub fn current_renderbuffer(env: &mut Environment, this: id) -> GLuint {
    with_context_of(env, this, |_| unsafe {
        let mut name = 0;
        gl::GetIntegerv(gl::RENDERBUFFER_BINDING, &mut name);
        name as GLuint
    })
}
/// Methods of a context use that one, even if it's not the current one.
fn with_context_of<R>(env: &mut Environment, this: id, function: impl FnOnce(&mut Context) -> R) -> R {
    let context = env
        .objc
        .borrow_mut::<EAGLContextHostObject>(this)
        .es3
        .as_mut()
        .unwrap();
    if !context.context.is_current() {
        let window = env.window.as_ref().unwrap();
        unsafe { window.make_gl_context_current(&context.context) };
    }
    function(context)
}
/// Show what's in a renderbuffer.
pub fn present(env: &mut Environment, this: id, renderbuffer: GLuint, layer: id) {
    if layer == nil {
        return;
    }
    let (pixels, width, height) = with_context_of(env, this, |context| unsafe {
        let (width, height) = renderbuffer_size(renderbuffer);
        let mut old_framebuffer = 0;
        gl::GetIntegerv(gl::READ_FRAMEBUFFER_BINDING, &mut old_framebuffer);
        if context.present_framebuffer == 0 {
            gl::GenFramebuffers(1, &mut context.present_framebuffer);
        }
        gl::BindFramebuffer(gl::READ_FRAMEBUFFER, context.present_framebuffer);
        gl::FramebufferRenderbuffer(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::RENDERBUFFER, renderbuffer);
        let names = [
            gl::PACK_ALIGNMENT,
            gl::PACK_ROW_LENGTH,
            gl::PACK_SKIP_PIXELS,
            gl::PACK_SKIP_ROWS,
        ];
        let old = names.map(|name| {
            let mut value = 0;
            gl::GetIntegerv(name, &mut value);
            gl::PixelStorei(name, if name == gl::PACK_ALIGNMENT { 4 } else { 0 });
            value
        });
        let buffer = context.buffer(gl::PIXEL_PACK_BUFFER);
        if buffer != 0 {
            gl::BindBuffer(gl::PIXEL_PACK_BUFFER, 0);
        }
        let mut pixels = vec![0; (width * height * 4) as usize];
        gl::ReadPixels(0, 0, width, height, gl::RGBA, gl::UNSIGNED_BYTE, pixels.as_mut_ptr().cast());
        if buffer != 0 {
            gl::BindBuffer(gl::PIXEL_PACK_BUFFER, buffer);
        }
        for (name, value) in names.into_iter().zip(old) {
            gl::PixelStorei(name, value);
        }
        gl::BindFramebuffer(gl::READ_FRAMEBUFFER, old_framebuffer as GLuint);
        (pixels, width as u32, height as u32)
    });
    present_pixels(env, layer, pixels, width, height);
}

// === The list of functions ===

const OTHER_FUNCTIONS: FunctionExports = &[
    export_c_func!(glClearDepthf(_)),
    export_c_func!(glDepthRangef(_, _)),
    export_c_func!(glGetString(_)),
    export_c_func!(glGetStringi(_, _)),
    export_c_func!(glGetIntegerv(_, _)),
    export_c_func!(glGetShaderPrecisionFormat(_, _, _, _)),
    export_c_func!(glShaderSource(_, _, _, _)),
    export_c_func!(glCompileShader(_)),
    export_c_func!(glLinkProgram(_)),
    export_c_func!(glValidateProgram(_)),
    export_c_func!(glCreateShaderProgramv(_, _, _)),
    export_c_func!(glReleaseShaderCompiler()),
    export_c_func!(glShaderBinary(_, _, _, _, _)),
    export_c_func!(glProgramBinary(_, _, _, _)),
    export_c_func!(glGetProgramBinary(_, _, _, _, _)),
    export_c_func!(glTransformFeedbackVaryings(_, _, _, _)),
    export_c_func!(glGetUniformIndices(_, _, _, _)),
    export_c_func!(glBindBuffer(_, _)),
    export_c_func!(glBindBufferBase(_, _, _)),
    export_c_func!(glBindBufferRange(_, _, _, _, _)),
    export_c_func!(glDeleteBuffers(_, _)),
    export_c_func!(glBindVertexArray(_)),
    export_c_func!(glDeleteVertexArrays(_, _)),
    export_c_func!(glBufferData(_, _, _, _)),
    export_c_func!(glBufferSubData(_, _, _, _)),
    export_c_func!(glCopyBufferSubData(_, _, _, _, _)),
    export_c_func!(glMapBufferRange(_, _, _, _)),
    export_c_func!(glMapBufferOES(_, _)),
    export_c_func!(glFlushMappedBufferRange(_, _, _)),
    export_c_func!(glUnmapBuffer(_)),
    export_c_func!(glGetBufferPointerv(_, _, _)),
    export_c_func!(glVertexAttribPointer(_, _, _, _, _, _)),
    export_c_func!(glVertexAttribIPointer(_, _, _, _, _)),
    export_c_func!(glDrawArrays(_, _, _)),
    export_c_func!(glDrawArraysInstanced(_, _, _, _)),
    export_c_func!(glDrawElements(_, _, _, _)),
    export_c_func!(glDrawElementsInstanced(_, _, _, _, _)),
    export_c_func!(glDrawRangeElements(_, _, _, _, _, _)),
    export_c_func!(glFenceSync(_, _)),
    export_c_func!(glIsSync(_)),
    export_c_func!(glDeleteSync(_)),
    export_c_func!(glClientWaitSync(_, _, _)),
    export_c_func!(glWaitSync(_, _, _)),
    export_c_func!(glGetSynciv(_, _, _, _, _)),
    export_c_func!(glTexImage2D(_, _, _, _, _, _, _, _, _)),
    export_c_func!(glTexSubImage2D(_, _, _, _, _, _, _, _, _)),
    export_c_func!(glTexImage3D(_, _, _, _, _, _, _, _, _, _)),
    ("_glTexSubImage3D", &TexSubImage3D),
    export_c_func!(glCompressedTexImage2D(_, _, _, _, _, _, _, _)),
    export_c_func!(glCompressedTexSubImage2D(_, _, _, _, _, _, _, _, _)),
    export_c_func!(glCompressedTexImage3D(_, _, _, _, _, _, _, _, _)),
    ("_glCompressedTexSubImage3D", &CompressedTexSubImage3D),
    export_c_func!(glCopyTexImage2D(_, _, _, _, _, _, _, _)),
    export_c_func!(glTexStorage2D(_, _, _, _, _)),
    export_c_func!(glTexStorage3D(_, _, _, _, _, _)),
    export_c_func!(glReadPixels(_, _, _, _, _, _, _)),
    ("_glBlitFramebuffer", &BlitFramebuffer),
    export_c_func!(glRenderbufferStorage(_, _, _, _)),
    export_c_func!(glRenderbufferStorageMultisample(_, _, _, _, _)),
    export_c_func!(glResolveMultisampleFramebufferAPPLE()),
    export_c_func!(glInvalidateFramebuffer(_, _, _)),
    export_c_func!(glInvalidateSubFramebuffer(_, _, _, _, _, _, _)),
    export_c_func!(glLabelObjectEXT(_, _, _, _)),
    export_c_func!(glInsertEventMarkerEXT(_, _)),
    export_c_func!(glPushGroupMarkerEXT(_, _)),
    export_c_func!(glPopGroupMarkerEXT()),
    // The same functions, from extensions for OpenGL ES 2
    export_c_func_aliased!("glBindVertexArrayOES", glBindVertexArray(_)),
    export_c_func_aliased!("glDeleteVertexArraysOES", glDeleteVertexArrays(_, _)),
    export_c_func_aliased!("glGenVertexArraysOES", glGenVertexArrays(_, _)),
    export_c_func_aliased!("glIsVertexArrayOES", glIsVertexArray(_)),
    export_c_func_aliased!("glMapBufferRangeEXT", glMapBufferRange(_, _, _, _)),
    export_c_func_aliased!("glFlushMappedBufferRangeEXT", glFlushMappedBufferRange(_, _, _)),
    export_c_func_aliased!("glUnmapBufferOES", glUnmapBuffer(_)),
    export_c_func_aliased!("glGetBufferPointervOES", glGetBufferPointerv(_, _, _)),
    export_c_func_aliased!("glDrawArraysInstancedEXT", glDrawArraysInstanced(_, _, _, _)),
    export_c_func_aliased!("glDrawElementsInstancedEXT", glDrawElementsInstanced(_, _, _, _, _)),
    export_c_func_aliased!("glVertexAttribDivisorEXT", glVertexAttribDivisor(_, _)),
    export_c_func_aliased!("glDiscardFramebufferEXT", glInvalidateFramebuffer(_, _, _)),
    export_c_func_aliased!("glTexStorage2DEXT", glTexStorage2D(_, _, _, _, _)),
    export_c_func_aliased!("glRenderbufferStorageMultisampleAPPLE", glRenderbufferStorageMultisample(_, _, _, _, _)),
    export_c_func_aliased!("glFenceSyncAPPLE", glFenceSync(_, _)),
    export_c_func_aliased!("glIsSyncAPPLE", glIsSync(_)),
    export_c_func_aliased!("glDeleteSyncAPPLE", glDeleteSync(_)),
    export_c_func_aliased!("glClientWaitSyncAPPLE", glClientWaitSync(_, _, _)),
    export_c_func_aliased!("glWaitSyncAPPLE", glWaitSync(_, _, _)),
    export_c_func_aliased!("glGetSyncivAPPLE", glGetSynciv(_, _, _, _, _)),
    export_c_func_aliased!("glGenQueriesEXT", glGenQueries(_, _)),
    export_c_func_aliased!("glDeleteQueriesEXT", glDeleteQueries(_, _)),
    export_c_func_aliased!("glIsQueryEXT", glIsQuery(_)),
    export_c_func_aliased!("glBeginQueryEXT", glBeginQuery(_, _)),
    export_c_func_aliased!("glEndQueryEXT", glEndQuery(_)),
    export_c_func_aliased!("glGetQueryivEXT", glGetQueryiv(_, _, _)),
    export_c_func_aliased!("glGetQueryObjectuivEXT", glGetQueryObjectuiv(_, _, _)),
    export_c_func_aliased!("glCreateShaderProgramvEXT", glCreateShaderProgramv(_, _, _)),
    export_c_func_aliased!("glGenProgramPipelinesEXT", glGenProgramPipelines(_, _)),
    export_c_func_aliased!("glBindProgramPipelineEXT", glBindProgramPipeline(_)),
    export_c_func_aliased!("glDeleteProgramPipelinesEXT", glDeleteProgramPipelines(_, _)),
    export_c_func_aliased!("glUseProgramStagesEXT", glUseProgramStages(_, _, _)),
    export_c_func_aliased!("glActiveShaderProgramEXT", glActiveShaderProgram(_, _)),
    export_c_func_aliased!("glProgramParameteriEXT", glProgramParameteri(_, _, _)),
    export_c_func_aliased!("glProgramUniform1iEXT", glProgramUniform1i(_, _, _)),
    export_c_func_aliased!("glProgramUniform1fEXT", glProgramUniform1f(_, _, _)),
    export_c_func_aliased!("glProgramUniformMatrix4fvEXT", glProgramUniformMatrix4fv(_, _, _, _, _)),
];

pub const FUNCTIONS: &[FunctionExports] = &[
    STATE_FUNCTIONS,
    PROGRAM_FUNCTIONS,
    VERTEX_FUNCTIONS,
    TEXTURE_FUNCTIONS,
    FRAMEBUFFER_FUNCTIONS,
    OTHER_FUNCTIONS,
];

struct Dispatching {
    old: HostFunction,
    new: HostFunction,
}
impl CallFromGuest for Dispatching {
    fn call_from_guest(&self, env: &mut Environment) {
        if is_used(env) {
            self.new.call_from_guest(env);
        } else if current_object(env).is_some() {
            self.old.call_from_guest(env);
        } else {
            // Without a context, nothing happens.
            env.cpu.clear_return_value();
        }
    }
}
/// If a function also exists in OpenGL ES 1.1, make something that picks one of
/// both when it gets called.
pub fn dispatching(symbol: &str, function: HostFunction) -> HostFunction {
    if !symbol.starts_with("_gl") {
        return function;
    }
    let (Some((_, old)), Some((_, new))) = (
        super::gles_guest::FUNCTIONS.iter().find(|f| f.0 == symbol),
        FUNCTIONS
            .iter()
            .flat_map(|list| list.iter())
            .find(|f| f.0 == symbol),
    ) else {
        return function;
    };
    Box::leak(Box::new(Dispatching {
        old: *old,
        new: *new,
    }))
}
