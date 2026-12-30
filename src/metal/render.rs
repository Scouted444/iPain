/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Metal implemented with OpenGL 3.3.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! The support library writes commands into a list of 32-bit numbers, which
//! gets executed when the app commits a command buffer. See [command] for what
//! that looks like.

use super::formats::{pixel_format, vertex_format, Format};
use super::metallib::{Entry, Stage};
use super::msl;
use super::translate::{Dimension, SamplerRef, TextureUse};
use super::{bitcode, metallib, translate};
use crate::gles::es;
use crate::mem::{Mem, MutPtr, Ptr};
use crate::modern::report_missing;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CString;
use std::rc::Rc;
use touchHLE_gl_bindings::gl33core as gl;
use touchHLE_gl_bindings::gl33core::types::*;

mod antialias;
mod upscale;

/// Numbers of commands. These have to be the same as in `ios_support/Metal.m`.
///
/// Each command is a number of 32-bit words. The first one has the command in
/// the lower 8 bits, and the number of words that follow in the others.
pub mod command {
    pub const BEGIN_RENDER: u32 = 1;
    pub const END_RENDER: u32 = 2;
    pub const PIPELINE: u32 = 3;
    pub const BUFFER: u32 = 4;
    pub const BYTES: u32 = 5;
    pub const TEXTURE: u32 = 6;
    pub const SAMPLER: u32 = 7;
    pub const VIEWPORT: u32 = 8;
    pub const SCISSOR: u32 = 9;
    pub const CULL_MODE: u32 = 10;
    pub const WINDING: u32 = 11;
    pub const FILL_MODE: u32 = 12;
    pub const DEPTH_STENCIL: u32 = 13;
    pub const STENCIL_REFERENCE: u32 = 14;
    pub const BLEND_COLOR: u32 = 15;
    pub const DEPTH_BIAS: u32 = 16;
    pub const DEPTH_CLIP: u32 = 17;
    pub const DRAW: u32 = 18;
    pub const DRAW_INDEXED: u32 = 19;
    pub const DRAW_INDIRECT: u32 = 20;
    pub const DRAW_INDEXED_INDIRECT: u32 = 21;
    pub const COPY_BUFFER_TO_TEXTURE: u32 = 30;
    pub const COPY_TEXTURE_TO_BUFFER: u32 = 31;
    pub const COPY_TEXTURE: u32 = 32;
    pub const COPY_BUFFER: u32 = 33;
    pub const GENERATE_MIPMAPS: u32 = 34;
    pub const FILL_BUFFER: u32 = 35;
    pub const BEGIN_COMPUTE: u32 = 36;
    pub const SHARED_LENGTH: u32 = 37;
    pub const DISPATCH: u32 = 38;
    pub const DISPATCH_INDIRECT: u32 = 39;
}

const MAX_BUFFERS: usize = 31;

struct Buffer {
    /// Where it is in the app's memory
    address: u32,
    size: u32,
    /// The app never accesses the memory itself.
    private: bool,
    /// A shader has written to it, and that isn't in the app's memory yet.
    is_newer: bool,
    gl_buffer: GLuint,
    gl_texture: GLuint,
    /// What OpenGL has
    uploaded: Vec<u8>,
    /// When it was last compared to what's in memory
    checked: u64,
}

struct Texture {
    gl_texture: GLuint,
    target: GLenum,
    format: Format,
    width: u32,
    height: u32,
    levels: u32,
    /// The texture whose content this is. That's another one for views.
    root: u32,
}
impl Texture {
    fn size(&self, level: u32) -> (u32, u32) {
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }
}

#[derive(Clone, Copy)]
struct Attribute {
    index: u32,
    buffer: usize,
    offset: u32,
    components: GLint,
    ty: GLenum,
    normalized: bool,
    is_integer: bool,
    stride: u32,
    /// 0 means that it's not per instance
    divisor: u32,
}

#[derive(Default)]
struct StageInfo {
    /// Index, texture unit and uniform for the offset
    buffers: Vec<(usize, u32, GLint)>,
    textures: Vec<(TextureUse, u32)>,
}

impl StageInfo {
    fn constant_samplers(&self) -> impl Iterator<Item = u64> + '_ {
        self.textures
            .iter()
            .filter_map(|(texture, _)| match texture.sampler {
                SamplerRef::Constant(bits) => Some(bits),
                _ => None,
            })
    }
}

struct Blending {
    enabled: bool,
    write_mask: u32,
    factors: [GLenum; 4],
    equations: [GLenum; 2],
}

struct Pipeline {
    program: GLuint,
    stages: [StageInfo; 2],
    attributes: Vec<Attribute>,
    base_instance: GLint,
    blending: Vec<Blending>,
    alpha_to_coverage: bool,
    /// Whether the shader can decide to leave out pixels
    discards: bool,
}

struct ComputePipeline {
    shader: translate::Translated,
    /// Metal only says how big a group is when a shader is used, but OpenGL
    /// needs to know it for compiling.
    programs: HashMap<ComputeVariant, Option<ComputeProgram>>,
}
#[derive(Clone, PartialEq, Eq, Hash)]
struct ComputeVariant {
    group: [u32; 3],
    /// Sizes of shared memory in words
    shared: Vec<(u32, u32)>,
    /// Some threads of the last groups don't exist.
    is_partial: bool,
    /// Formats of textures that it writes to, if the shader has to know them
    images: Vec<GLenum>,
}
struct ComputeProgram {
    program: GLuint,
    grid: GLint,
    info: StageInfo,
}

#[derive(Clone, Copy)]
struct StencilSide {
    compare: GLenum,
    operations: [GLenum; 3],
    read_mask: u32,
    write_mask: u32,
}

struct DepthStencil {
    compare: u32,
    write: bool,
    stencil: Option<[StencilSide; 2]>,
}

#[derive(Clone)]
struct Library {
    /// Compiled functions, or just their names if there's a `program`
    entries: Rc<Vec<Entry>>,
    program: Option<Rc<msl::Program>>,
    constants: msl::FunctionConstants,
}

enum Object {
    Buffer(Buffer),
    Texture(Texture),
    Sampler(GLuint),
    Library(Library),
    Pipeline(Pipeline),
    ComputePipeline(ComputePipeline),
    DepthStencil(DepthStencil),
}

#[derive(Clone, Copy, Default)]
struct BufferBinding {
    /// 0 if it's temporary
    id: u32,
    gl_buffer: GLuint,
    gl_texture: GLuint,
    offset: u32,
}

/// How much is done for a picture that's better than on an iPhone
#[derive(Clone, Copy)]
pub struct RenderSettings {
    /// For apps that don't ask for smooth edges. 1 means not to do that.
    pub samples: u32,
    pub upscales_textures: bool,
    /// Use more memory for them.
    pub has_best_textures: bool,
}

/// The settings of a render or compute command encoder
#[derive(Default)]
struct RenderState {
    pipeline: u32,
    buffers: [[BufferBinding; MAX_BUFFERS]; 3],
    textures: [HashMap<u32, u32>; 3],
    samplers: [HashMap<u32, u32>; 3],
    /// Bytes of shared memory for compute shaders
    shared: HashMap<u32, u32>,
    depth_stencil: u32,
    stencil_reference: [u32; 2],
    /// Framebuffer and size of what to resolve in the end
    resolve: Vec<(usize, [u32; 3])>,
    has_depth: bool,
    has_stencil: bool,
    size: (u32, u32),
    /// Whether it draws to other buffers than the app thinks
    is_smooth: bool,
    /// What nobody needs after the pass
    discards: Vec<GLenum>,
}

pub struct Renderer {
    settings: RenderSettings,
    antialiasing: antialias::Antialiasing,
    upscaler: upscale::Upscaler,
    /// How often textures have changed
    written: HashMap<u32, u64>,
    /// Textures that have been drawn to
    rendered: HashSet<u32>,
    /// Textures that have been shown on the screen
    presented: HashSet<u32>,
    /// Samplers with linear filters, and whether they repeat textures
    linear_samplers: HashMap<GLuint, [bool; 2]>,
    objects: HashMap<u32, Object>,
    next_id: u32,
    commit: u64,
    draw_framebuffer: GLuint,
    /// For copying
    other_framebuffers: [GLuint; 4],
    /// For `setVertexBytes` and the like
    temporary_buffers: Vec<(GLuint, GLuint)>,
    temporary_buffers_used: usize,
    /// Samplers that are defined in shaders
    constant_samplers: HashMap<u64, GLuint>,
    fetch_sampler: GLuint,
    max_anisotropy: f32,
    cube_map_arrays: bool,
    /// Whether each sample of a pixel can have a color of its own
    has_sample_shading: bool,
    /// Whether there's at least OpenGL 4.3
    is_43: bool,
    /// Buffers with `is_newer`
    newer_buffers: Vec<u32>,
}

fn blend_factor(factor: u32) -> GLenum {
    const FACTORS: [GLenum; 19] = [
        gl::ZERO,
        gl::ONE,
        gl::SRC_COLOR,
        gl::ONE_MINUS_SRC_COLOR,
        gl::SRC_ALPHA,
        gl::ONE_MINUS_SRC_ALPHA,
        gl::DST_COLOR,
        gl::ONE_MINUS_DST_COLOR,
        gl::DST_ALPHA,
        gl::ONE_MINUS_DST_ALPHA,
        gl::SRC_ALPHA_SATURATE,
        gl::CONSTANT_COLOR,
        gl::ONE_MINUS_CONSTANT_COLOR,
        gl::CONSTANT_ALPHA,
        gl::ONE_MINUS_CONSTANT_ALPHA,
        gl::SRC1_COLOR,
        gl::ONE_MINUS_SRC1_COLOR,
        gl::SRC1_ALPHA,
        gl::ONE_MINUS_SRC1_ALPHA,
    ];
    FACTORS.get(factor as usize).copied().unwrap_or(gl::ONE)
}
fn blend_equation(operation: u32) -> GLenum {
    match operation {
        1 => gl::FUNC_SUBTRACT,
        2 => gl::FUNC_REVERSE_SUBTRACT,
        3 => gl::MIN,
        4 => gl::MAX,
        _ => gl::FUNC_ADD,
    }
}
fn compare_function(function: u32) -> GLenum {
    // These are in the same order.
    gl::NEVER + function.min(7)
}
fn stencil_operation(operation: u32) -> GLenum {
    match operation {
        1 => gl::ZERO,
        2 => gl::REPLACE,
        3 => gl::INCR,
        4 => gl::DECR,
        5 => gl::INVERT,
        6 => gl::INCR_WRAP,
        7 => gl::DECR_WRAP,
        _ => gl::KEEP,
    }
}
/// What GLSL calls a format of a texture that a compute shader can write to
fn image_format(internal: GLenum) -> &'static str {
    match internal {
        gl::RGBA32F => "rgba32f",
        gl::RGBA16F => "rgba16f",
        gl::R32F => "r32f",
        gl::RGBA8_SNORM => "rgba8_snorm",
        gl::RGBA32I => "rgba32i",
        gl::RGBA16I => "rgba16i",
        gl::RGBA8I => "rgba8i",
        gl::R32I => "r32i",
        gl::RGBA32UI => "rgba32ui",
        gl::RGBA16UI => "rgba16ui",
        gl::RGBA8UI => "rgba8ui",
        gl::R32UI => "r32ui",
        _ => "rgba8",
    }
}
fn primitive(primitive: u32) -> GLenum {
    match primitive {
        0 => gl::POINTS,
        1 => gl::LINES,
        2 => gl::LINE_STRIP,
        3 => gl::TRIANGLES,
        _ => gl::TRIANGLE_STRIP,
    }
}
fn stage_index(stage: u32) -> usize {
    stage.min(2) as usize
}

/// What the support library passes for a sampler. The numbers are those that
/// Metal uses.
#[derive(Debug, Clone, Copy)]
pub struct SamplerSettings {
    pub min_filter: u32,
    pub mag_filter: u32,
    pub mip_filter: u32,
    pub address_modes: [u32; 3],
    pub anisotropy: u32,
    pub min_lod: f32,
    pub max_lod: f32,
    pub compare: u32,
    pub border: u32,
}
impl SamplerSettings {
    /// Decode the settings of a sampler that's defined in a shader.
    fn from_constant(bits: u64) -> SamplerSettings {
        let field = |start: u32, count: u32| (bits >> start) as u32 & ((1 << count) - 1);
        let address_mode = |start| match field(start, 3) {
            0 => 4,
            1 => 0,
            2 => 2,
            3 => 3,
            _ => 5,
        };
        let half = |start| translate::half_to_f32(field(start, 16) as u16);
        SamplerSettings {
            address_modes: [address_mode(0), address_mode(3), address_mode(6)],
            mag_filter: field(9, 2),
            min_filter: field(11, 2),
            mip_filter: field(13, 2),
            // The order is different here: none, less, less or equal, greater,
            // greater or equal, equal, not equal, always, never
            compare: match field(16, 4) {
                1 => 1,
                2 => 3,
                3 => 4,
                4 => 6,
                5 => 2,
                6 => 5,
                7 => 7,
                _ => 0,
            },
            anisotropy: field(20, 4) + 1,
            min_lod: half(24),
            max_lod: half(40),
            border: field(56, 2),
        }
    }
}

/// Reads the arguments of a command.
struct Args<'a>(&'a [u32], usize);
impl Args<'_> {
    fn next(&mut self) -> u32 {
        self.1 += 1;
        self.0.get(self.1 - 1).copied().unwrap_or(0)
    }
    fn int(&mut self) -> i32 {
        self.next() as i32
    }
    fn float(&mut self) -> f32 {
        f32::from_bits(self.next())
    }
    fn many<const N: usize>(&mut self) -> [u32; N] {
        std::array::from_fn(|_| self.next())
    }
    fn floats<const N: usize>(&mut self) -> [f32; N] {
        std::array::from_fn(|_| self.float())
    }
}

/// All functions need the right OpenGL context to be current.
impl Renderer {
    pub unsafe fn new(settings: RenderSettings) -> Renderer {
        let mut vertex_array = 0;
        gl::GenVertexArrays(1, &mut vertex_array);
        gl::BindVertexArray(vertex_array);
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
        gl::Enable(gl::PROGRAM_POINT_SIZE);
        gl::Enable(gl::FRAMEBUFFER_SRGB);
        gl::Enable(gl::TEXTURE_CUBE_MAP_SEAMLESS);
        let mut framebuffers = [0; 5];
        gl::GenFramebuffers(5, framebuffers.as_mut_ptr());

        let mut extensions = 0;
        gl::GetIntegerv(gl::NUM_EXTENSIONS, &mut extensions);
        let mut max_anisotropy = 1.0;
        let mut cube_map_arrays = false;
        for i in 0..extensions {
            let extension = gl::GetStringi(gl::EXTENSIONS, i as GLuint);
            match std::ffi::CStr::from_ptr(extension.cast()).to_bytes() {
                b"GL_EXT_texture_filter_anisotropic" => {
                    gl::GetFloatv(gl::MAX_TEXTURE_MAX_ANISOTROPY_EXT, &mut max_anisotropy);
                }
                b"GL_ARB_texture_cube_map_array" => cube_map_arrays = true,
                _ => (),
            }
        }
        let (mut major, mut minor) = (0, 0);
        gl::GetIntegerv(gl::MAJOR_VERSION, &mut major);
        gl::GetIntegerv(gl::MINOR_VERSION, &mut minor);
        let version = std::ffi::CStr::from_ptr(gl::GetString(gl::VERSION).cast());
        let renderer = std::ffi::CStr::from_ptr(gl::GetString(gl::RENDERER).cast());
        log!(
            "Metal is running on OpenGL {} ({})",
            version.to_string_lossy(),
            renderer.to_string_lossy()
        );

        let mut max_samples = 0;
        gl::GetIntegerv(gl::MAX_SAMPLES, &mut max_samples);

        let mut res = Renderer {
            settings: RenderSettings {
                samples: settings.samples.min(max_samples as u32),
                ..settings
            },
            antialiasing: Default::default(),
            upscaler: Default::default(),
            written: HashMap::new(),
            rendered: HashSet::new(),
            presented: HashSet::new(),
            linear_samplers: HashMap::new(),
            objects: HashMap::new(),
            next_id: 1,
            commit: 0,
            draw_framebuffer: framebuffers[0],
            other_framebuffers: framebuffers[1..].try_into().unwrap(),
            temporary_buffers: Vec::new(),
            temporary_buffers_used: 0,
            constant_samplers: HashMap::new(),
            fetch_sampler: 0,
            max_anisotropy,
            cube_map_arrays,
            is_43: es::is_es() || (major, minor) >= (4, 3),
            has_sample_shading: es::is_es() || major >= 4,
            newer_buffers: Vec::new(),
        };
        res.fetch_sampler = res.make_sampler(&SamplerSettings {
            min_filter: 0,
            mag_filter: 0,
            mip_filter: 1,
            address_modes: [0; 3],
            anisotropy: 1,
            min_lod: 0.0,
            max_lod: 1000.0,
            compare: 0,
            border: 0,
        });
        if res.settings.upscales_textures {
            res.set_up_upscaler();
        }
        res
    }

    fn version_of(&self, root: u32) -> u64 {
        self.written.get(&root).copied().unwrap_or(0)
    }
    /// This has to be called whenever a texture changes.
    fn count_change(&mut self, id: u32) {
        if let Some(Object::Texture(texture)) = self.objects.get(&id) {
            *self.written.entry(texture.root).or_default() += 1;
        }
    }

    fn add(&mut self, object: Object) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.objects.insert(id, object);
        id
    }

    pub unsafe fn delete(&mut self, id: u32) {
        match self.objects.remove(&id) {
            Some(Object::Buffer(buffer)) => {
                gl::DeleteTextures(1, &buffer.gl_texture);
                gl::DeleteBuffers(1, &buffer.gl_buffer);
            }
            Some(Object::Texture(texture)) => {
                gl::DeleteTextures(1, &texture.gl_texture);
                self.forget_upscaled(id);
                self.written.remove(&id);
                self.rendered.remove(&id);
                self.presented.remove(&id);
            }
            Some(Object::Sampler(sampler)) => {
                gl::DeleteSamplers(1, &sampler);
                self.linear_samplers.remove(&sampler);
            }
            Some(Object::Pipeline(pipeline)) => gl::DeleteProgram(pipeline.program),
            Some(Object::ComputePipeline(pipeline)) => {
                for program in pipeline.programs.values().flatten() {
                    gl::DeleteProgram(program.program);
                }
            }
            Some(Object::Library(_) | Object::DepthStencil(_)) | None => (),
        }
    }

    // === Buffers ===

    /// Create a buffer, and a texture that makes it possible to access it from
    /// shaders.
    unsafe fn make_gl_buffer() -> (GLuint, GLuint) {
        let (mut buffer, mut texture) = (0, 0);
        gl::GenBuffers(1, &mut buffer);
        gl::GenTextures(1, &mut texture);
        gl::BindBuffer(gl::COPY_WRITE_BUFFER, buffer);
        gl::BufferData(
            gl::COPY_WRITE_BUFFER,
            4,
            [0u32].as_ptr().cast(),
            gl::STREAM_DRAW,
        );
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(gl::TEXTURE_BUFFER, texture);
        gl::TexBuffer(gl::TEXTURE_BUFFER, gl::R32UI, buffer);
        (buffer, texture)
    }

    pub unsafe fn new_buffer(&mut self, address: u32, size: u32, private: bool) -> u32 {
        let (gl_buffer, gl_texture) = Self::make_gl_buffer();
        self.add(Object::Buffer(Buffer {
            address,
            size,
            private,
            is_newer: false,
            gl_buffer,
            gl_texture,
            uploaded: Vec::new(),
            checked: 0,
        }))
    }

    /// Make sure that OpenGL has the current content of a buffer.
    unsafe fn sync_buffer(&mut self, mem: &Mem, id: u32) -> Option<&mut Buffer> {
        let Some(Object::Buffer(buffer)) = self.objects.get_mut(&id) else {
            return None;
        };
        if buffer.checked == self.commit || buffer.is_newer {
            return Some(buffer);
        }
        buffer.checked = self.commit;
        let current = mem.bytes_at::<false>(Ptr::from_bits(buffer.address), buffer.size);
        gl::BindBuffer(gl::COPY_WRITE_BUFFER, buffer.gl_buffer);
        if buffer.uploaded.is_empty() {
            buffer.uploaded = current.to_vec();
            // Shaders access it as a list of words.
            buffer
                .uploaded
                .resize(current.len().max(4).next_multiple_of(4), 0);
            gl::BufferData(
                gl::COPY_WRITE_BUFFER,
                buffer.uploaded.len() as GLsizeiptr,
                buffer.uploaded.as_ptr().cast(),
                gl::DYNAMIC_DRAW,
            );
            return Some(buffer);
        }
        // Apps usually only change a part of it.
        const CHUNK: usize = 4096;
        let mut start = None;
        let chunks = current.len().div_ceil(CHUNK);
        for i in 0..=chunks {
            let range = i * CHUNK..((i + 1) * CHUNK).min(current.len());
            let changed = i < chunks && current[range.clone()] != buffer.uploaded[range];
            match (changed, start) {
                (true, None) => start = Some(i * CHUNK),
                (false, Some(from)) => {
                    let to = (i * CHUNK).min(current.len());
                    buffer.uploaded[from..to].copy_from_slice(&current[from..to]);
                    gl::BufferSubData(
                        gl::COPY_WRITE_BUFFER,
                        from as GLintptr,
                        (to - from) as GLsizeiptr,
                        current[from..].as_ptr().cast(),
                    );
                    start = None;
                }
                _ => (),
            }
        }
        Some(buffer)
    }
    /// Get what shaders have written to a buffer, if there's anything.
    unsafe fn update_memory(&mut self, mem: &mut Mem, id: u32) {
        let Some(Object::Buffer(buffer)) = self.objects.get_mut(&id) else {
            return;
        };
        if !std::mem::take(&mut buffer.is_newer) {
            return;
        }
        gl::BindBuffer(gl::COPY_READ_BUFFER, buffer.gl_buffer);
        gl::GetBufferSubData(
            gl::COPY_READ_BUFFER,
            0,
            buffer.uploaded.len() as GLsizeiptr,
            buffer.uploaded.as_mut_ptr().cast(),
        );
        mem.bytes_at_mut(Ptr::from_bits(buffer.address), buffer.size)
            .copy_from_slice(&buffer.uploaded[..buffer.size as usize]);
        buffer.checked = self.commit;
    }
    /// Get where something in a buffer is in the app's memory, for commands
    /// that access it there.
    unsafe fn buffer_address(
        &mut self,
        mem: &mut Mem,
        id: u32,
        offset: u32,
        size: u32,
    ) -> Option<u32> {
        self.update_memory(mem, id);
        match self.objects.get(&id) {
            Some(Object::Buffer(buffer)) if u64::from(offset) + u64::from(size) <= u64::from(buffer.size) => {
                Some(buffer.address + offset)
            }
            _ => {
                log!("Warning: buffer {} is too small to copy from or to it", id);
                None
            }
        }
    }
    /// Called after changing the content of a buffer.
    fn buffer_changed(&mut self, id: u32) {
        if let Some(Object::Buffer(buffer)) = self.objects.get_mut(&id) {
            buffer.checked = 0;
        }
    }

    unsafe fn temporary_buffer(&mut self, data: &[u32]) -> (GLuint, GLuint) {
        if self.temporary_buffers_used == self.temporary_buffers.len() {
            self.temporary_buffers.push(Self::make_gl_buffer());
        }
        let res = self.temporary_buffers[self.temporary_buffers_used];
        self.temporary_buffers_used += 1;
        gl::BindBuffer(gl::COPY_WRITE_BUFFER, res.0);
        gl::BufferData(
            gl::COPY_WRITE_BUFFER,
            (data.len() * 4) as GLsizeiptr,
            data.as_ptr().cast(),
            gl::STREAM_DRAW,
        );
        res
    }

    // === Textures and samplers ===

    /// `kind` is a `MTLTextureType`. Returns 0 if it's not supported.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn new_texture(
        &mut self,
        kind: u32,
        format_id: u32,
        width: u32,
        height: u32,
        depth: u32,
        layers: u32,
        levels: u32,
        samples: u32,
    ) -> u32 {
        let Some(format) = pixel_format(format_id) else {
            report_missing(format!("Metal pixel format {}", format_id));
            return 0;
        };
        let (target, depth) = match kind {
            0 | 2 => (gl::TEXTURE_2D, 1),
            1 | 3 => (gl::TEXTURE_2D_ARRAY, layers),
            4 => (gl::TEXTURE_2D_MULTISAMPLE, 1),
            5 => (gl::TEXTURE_CUBE_MAP, 6),
            6 if self.cube_map_arrays => (gl::TEXTURE_CUBE_MAP_ARRAY_ARB, layers * 6),
            7 => (gl::TEXTURE_3D, depth),
            _ => {
                report_missing(format!("Metal texture type {}", kind));
                return 0;
            }
        };
        let mut gl_texture = 0;
        gl::GenTextures(1, &mut gl_texture);
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(target, gl_texture);
        let texture = Texture {
            gl_texture,
            target,
            format,
            width,
            height,
            levels: levels.max(1),
            root: self.next_id,
        };
        if target == gl::TEXTURE_2D_MULTISAMPLE {
            let create = if self.is_43 {
                // This is needed for views.
                gl::TexStorage2DMultisample
            } else {
                gl::TexImage2DMultisample
            };
            create(
                target,
                samples as GLsizei,
                format.internal,
                width as GLsizei,
                height as GLsizei,
                gl::TRUE,
            );
            return self.add(Object::Texture(texture));
        }
        if self.is_43 {
            // This is needed for views.
            let (levels, width, height) =
                (texture.levels as GLint, width as GLsizei, height as GLsizei);
            if matches!(target, gl::TEXTURE_2D | gl::TEXTURE_CUBE_MAP) {
                gl::TexStorage2D(target, levels, format.internal, width, height);
            } else {
                let depth = depth as GLsizei;
                gl::TexStorage3D(target, levels, format.internal, width, height, depth);
            }
            Self::set_texture_defaults(&texture);
            return self.add(Object::Texture(texture));
        }
        for level in 0..texture.levels {
            let (width, height) = texture.size(level);
            let faces = match target {
                gl::TEXTURE_2D => gl::TEXTURE_2D..gl::TEXTURE_2D + 1,
                gl::TEXTURE_CUBE_MAP => {
                    gl::TEXTURE_CUBE_MAP_POSITIVE_X..gl::TEXTURE_CUBE_MAP_POSITIVE_X + 6
                }
                _ => 0..0,
            };
            for face in faces {
                gl::TexImage2D(
                    face,
                    level as GLint,
                    format.internal as GLint,
                    width as GLsizei,
                    height as GLsizei,
                    0,
                    format.format,
                    format.ty,
                    std::ptr::null(),
                );
            }
            if matches!(
                target,
                gl::TEXTURE_2D_ARRAY | gl::TEXTURE_3D | gl::TEXTURE_CUBE_MAP_ARRAY_ARB
            ) {
                let depth = if target == gl::TEXTURE_3D {
                    (depth >> level).max(1)
                } else {
                    depth
                };
                gl::TexImage3D(
                    target,
                    level as GLint,
                    format.internal as GLint,
                    width as GLsizei,
                    height as GLsizei,
                    depth as GLsizei,
                    0,
                    format.format,
                    format.ty,
                    std::ptr::null(),
                );
            }
        }
        Self::set_texture_defaults(&texture);
        self.add(Object::Texture(texture))
    }
    unsafe fn set_texture_defaults(texture: &Texture) {
        gl::TexParameteri(
            texture.target,
            gl::TEXTURE_MAX_LEVEL,
            texture.levels as GLint - 1,
        );
        if texture.format.alpha_only {
            // OpenGL ES can't set all four at once. Mesa accepts it anyway, but
            // with other drivers, all letters would be solid boxes.
            for (component, source) in [
                (gl::TEXTURE_SWIZZLE_R, gl::ZERO),
                (gl::TEXTURE_SWIZZLE_G, gl::ZERO),
                (gl::TEXTURE_SWIZZLE_B, gl::ZERO),
                (gl::TEXTURE_SWIZZLE_A, gl::RED),
            ] {
                gl::TexParameteri(texture.target, component, source as GLint);
            }
        }
    }

    /// Create a texture that shares its content with another one. Returns 0 if
    /// that isn't possible.
    pub unsafe fn new_texture_view(
        &mut self,
        id: u32,
        kind: u32,
        format_id: u32,
        (level, levels): (u32, u32),
        (layer, layers): (u32, u32),
    ) -> u32 {
        let Some(Object::Texture(original)) = self.objects.get(&id) else {
            return 0;
        };
        // Formats that give access to the stencil of a texture that has both
        let is_stencil = matches!(format_id, 261 | 262) && original.format.has_stencil();
        let format = if is_stencil {
            original.format
        } else {
            let Some(format) = pixel_format(format_id) else {
                return 0;
            };
            format
        };
        let target = match kind {
            0 | 2 => gl::TEXTURE_2D,
            1 | 3 => gl::TEXTURE_2D_ARRAY,
            4 => gl::TEXTURE_2D_MULTISAMPLE,
            5 => gl::TEXTURE_CUBE_MAP,
            6 => gl::TEXTURE_CUBE_MAP_ARRAY_ARB,
            7 => gl::TEXTURE_3D,
            _ => return 0,
        };
        if !self.is_43 || !gl::TextureView::is_loaded() {
            return 0;
        }
        let (width, height) = original.size(level);
        while gl::GetError() != gl::NO_ERROR {}
        let mut gl_texture = 0;
        gl::GenTextures(1, &mut gl_texture);
        gl::TextureView(
            gl_texture,
            target,
            original.gl_texture,
            format.internal,
            level,
            levels,
            layer,
            layers,
        );
        if gl::GetError() != gl::NO_ERROR {
            gl::DeleteTextures(1, &gl_texture);
            return 0;
        }
        let texture = Texture {
            gl_texture,
            target,
            format,
            width,
            height,
            levels,
            root: original.root,
        };
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(target, gl_texture);
        // Those have no filters, wrapping or levels.
        let is_multisample = target == gl::TEXTURE_2D_MULTISAMPLE;
        if !is_multisample {
            Self::set_texture_defaults(&texture);
        }
        if is_stencil {
            const DEPTH_STENCIL_TEXTURE_MODE: GLenum = 0x90ea;
            const STENCIL_INDEX: GLint = 0x1901;
            gl::TexParameteri(target, DEPTH_STENCIL_TEXTURE_MODE, STENCIL_INDEX);
        }
        if is_stencil && !is_multisample {
            gl::TexParameteri(target, gl::TEXTURE_MIN_FILTER, gl::NEAREST as GLint);
            gl::TexParameteri(target, gl::TEXTURE_MAG_FILTER, gl::NEAREST as GLint);
        }
        self.add(Object::Texture(texture))
    }

    /// Set a part of a texture. `position` and `size` are in pixels.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn upload(
        &mut self,
        mem: &Mem,
        id: u32,
        level: u32,
        layer: u32,
        position: [u32; 3],
        size: [u32; 3],
        address: u32,
        bytes_per_row: u32,
        bytes_per_image: u32,
    ) {
        self.count_change(id);
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return;
        };
        let format = texture.format;
        let [width, height, depth] = size.map(|size| size as usize);
        if width == 0 || height == 0 || depth == 0 || level >= texture.levels {
            return;
        }
        let row = width.div_ceil(format.block.0) * format.bytes;
        let rows = height.div_ceil(format.block.1);
        // For PVRTC, this has to be 0.
        let bytes_per_row = if bytes_per_row == 0 { row } else { bytes_per_row as usize };
        let mut data = Vec::with_capacity(row * rows * depth);
        for image in 0..depth {
            for y in 0..rows {
                let offset = image * bytes_per_image as usize + y * bytes_per_row;
                let ptr = Ptr::<u8, false>::from_bits(address + offset as u32);
                data.extend_from_slice(mem.bytes_at(ptr, row as u32));
            }
        }
        if let Some(decoder) = format.decoder {
            let mut pixels = vec![0u32; width * height * depth];
            for (compressed, pixels) in data
                .chunks_exact(row * rows)
                .zip(pixels.chunks_exact_mut(width * height))
            {
                if let Err(e) = decoder(compressed, width, height, pixels) {
                    log!("Warning: couldn't decompress a texture: {}", e);
                }
            }
            data = pixels.into_iter().flat_map(u32::to_le_bytes).collect();
        }
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(texture.target, texture.gl_texture);
        let level = level as GLint;
        let [x, y, z] = position.map(|position| position as GLint);
        let [width, height, depth] = size.map(|size| size as GLsizei);
        let data = data.as_ptr().cast();
        match texture.target {
            gl::TEXTURE_2D => gl::TexSubImage2D(
                gl::TEXTURE_2D,
                level,
                x,
                y,
                width,
                height,
                format.format,
                format.ty,
                data,
            ),
            gl::TEXTURE_CUBE_MAP => gl::TexSubImage2D(
                gl::TEXTURE_CUBE_MAP_POSITIVE_X + layer.min(5),
                level,
                x,
                y,
                width,
                height,
                format.format,
                format.ty,
                data,
            ),
            gl::TEXTURE_2D_MULTISAMPLE => (),
            target => gl::TexSubImage3D(
                target,
                level,
                x,
                y,
                if target == gl::TEXTURE_3D {
                    z
                } else {
                    layer as GLint
                },
                width,
                height,
                depth,
                format.format,
                format.ty,
                data,
            ),
        }
    }

    unsafe fn attach(target: GLenum, attachment: GLenum, texture: &Texture, level: u32, layer: u32) {
        let level = level as GLint;
        match texture.target {
            gl::TEXTURE_2D | gl::TEXTURE_2D_MULTISAMPLE => gl::FramebufferTexture2D(
                target,
                attachment,
                texture.target,
                texture.gl_texture,
                level,
            ),
            gl::TEXTURE_CUBE_MAP => gl::FramebufferTexture2D(
                target,
                attachment,
                gl::TEXTURE_CUBE_MAP_POSITIVE_X + layer.min(5),
                texture.gl_texture,
                level,
            ),
            _ => gl::FramebufferTextureLayer(
                target,
                attachment,
                texture.gl_texture,
                level,
                layer as GLint,
            ),
        }
    }

    /// Get pixels from a texture. This can also change the order of colors.
    unsafe fn read(
        &self,
        texture: &Texture,
        level: u32,
        layer: u32,
        rect: [u32; 4],
        format: (GLenum, GLenum, usize),
    ) -> Vec<u8> {
        let [x, y, width, height] = rect;
        let mut res = vec![0; width as usize * height as usize * format.2];
        if texture.format.is_depth() || texture.target == gl::TEXTURE_2D_MULTISAMPLE {
            report_missing(format!("Metal: reading a depth or multisample texture"));
            return res;
        }
        let target = gl::READ_FRAMEBUFFER;
        gl::BindFramebuffer(target, self.other_framebuffers[0]);
        Self::attach(target, gl::COLOR_ATTACHMENT0, texture, level, layer);
        gl::ReadBuffer(gl::COLOR_ATTACHMENT0);
        gl::BindBuffer(gl::PIXEL_PACK_BUFFER, 0);
        gl::ReadPixels(
            x as GLint,
            y as GLint,
            width as GLsizei,
            height as GLsizei,
            format.0,
            format.1,
            res.as_mut_ptr().cast(),
        );
        res
    }

    /// Copy a part of a texture to the app's memory.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn download(
        &mut self,
        mem: &mut Mem,
        id: u32,
        level: u32,
        layer: u32,
        rect: [u32; 4],
        address: u32,
        bytes_per_row: u32,
    ) {
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return;
        };
        let format = texture.format;
        if format.decoder.is_some() {
            report_missing(format!("Metal: reading a compressed texture"));
            return;
        }
        if rect[2] == 0 || rect[3] == 0 {
            return;
        }
        let pixels = self.read(
            texture,
            level,
            layer,
            rect,
            (format.format, format.ty, format.bytes),
        );
        let row = rect[2] as usize * format.bytes;
        for (y, pixels) in pixels.chunks_exact(row).enumerate() {
            let ptr = MutPtr::<u8>::from_bits(address + y as u32 * bytes_per_row);
            mem.bytes_at_mut(ptr, row as u32).copy_from_slice(pixels);
        }
    }

    /// Prepare a texture for being drawn on the screen by the context for the
    /// user interface, which shares its objects with ours. Returns [None] if
    /// that isn't possible.
    pub unsafe fn share_for_presenting(&mut self, id: u32) -> Option<GLuint> {
        const TEXTURE_SRGB_DECODE_EXT: GLenum = 0x8A48;
        const SKIP_DECODE_EXT: GLenum = 0x8A4A;
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return None;
        };
        if texture.target != gl::TEXTURE_2D {
            return None;
        }
        self.presented.insert(texture.root);
        // Metal always uses separate sampler objects, so none of this matters
        // for it.
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(gl::TEXTURE_2D, texture.gl_texture);
        for (name, value) in [
            (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
            (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
            (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
            (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
        ] {
            gl::TexParameteri(gl::TEXTURE_2D, name, value as GLint);
        }
        // On Android, the compositor takes care of this.
        if texture.format.is_srgb() && !es::is_es() {
            let (name, value) = (TEXTURE_SRGB_DECODE_EXT, SKIP_DECODE_EXT);
            gl::TexParameteri(gl::TEXTURE_2D, name, value as GLint);
        }
        // The other context only sees what has been sent to the graphics card.
        gl::Flush();
        Some(texture.gl_texture)
    }

    /// Get the content of a texture that should be shown on the screen.
    pub unsafe fn read_for_presenting(&mut self, id: u32) -> Option<(Vec<u8>, u32, u32)> {
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return None;
        };
        self.presented.insert(texture.root);
        let (width, height) = (texture.width, texture.height);
        let format = (gl::RGBA, gl::UNSIGNED_BYTE, 4);
        let pixels = self.read(texture, 0, 0, [0, 0, width, height], format);
        // OpenGL ES apps draw their images the other way around, and that's
        // what is expected here too.
        let row = width as usize * 4;
        let pixels = pixels.rchunks_exact(row).flatten().copied().collect();
        Some((pixels, width, height))
    }

    unsafe fn make_sampler(&mut self, settings: &SamplerSettings) -> GLuint {
        let mut sampler = 0;
        gl::GenSamplers(1, &mut sampler);
        let set = |name, value: GLenum| gl::SamplerParameteri(sampler, name, value as GLint);
        let filters = [
            [
                gl::NEAREST,
                gl::NEAREST_MIPMAP_NEAREST,
                gl::NEAREST_MIPMAP_LINEAR,
            ],
            [
                gl::LINEAR,
                gl::LINEAR_MIPMAP_NEAREST,
                gl::LINEAR_MIPMAP_LINEAR,
            ],
        ];
        set(
            gl::TEXTURE_MIN_FILTER,
            filters[settings.min_filter.min(1) as usize][settings.mip_filter.min(2) as usize],
        );
        set(
            gl::TEXTURE_MAG_FILTER,
            filters[settings.mag_filter.min(1) as usize][0],
        );
        let names = [
            gl::TEXTURE_WRAP_S,
            gl::TEXTURE_WRAP_T,
            gl::TEXTURE_WRAP_R,
        ];
        for (name, mode) in names.into_iter().zip(settings.address_modes) {
            set(
                name,
                match mode {
                    2 => gl::REPEAT,
                    1 | 3 => gl::MIRRORED_REPEAT,
                    4 | 5 => gl::CLAMP_TO_BORDER,
                    _ => gl::CLAMP_TO_EDGE,
                },
            );
        }
        let border: [f32; 4] = match settings.border {
            1 => [0.0, 0.0, 0.0, 1.0],
            2 => [1.0; 4],
            _ => [0.0; 4],
        };
        gl::SamplerParameterfv(sampler, gl::TEXTURE_BORDER_COLOR, border.as_ptr());
        gl::SamplerParameterf(sampler, gl::TEXTURE_MIN_LOD, settings.min_lod);
        gl::SamplerParameterf(sampler, gl::TEXTURE_MAX_LOD, settings.max_lod.min(1000.0));
        if settings.min_filter == 1 && settings.mag_filter == 1 {
            let repeats = [settings.address_modes[0], settings.address_modes[1]];
            self.linear_samplers
                .insert(sampler, repeats.map(|mode| mode == 2));
        }
        let mut anisotropy = settings.anisotropy;
        if self.settings.upscales_textures && settings.min_filter == 1 && settings.mip_filter == 2 {
            // Otherwise the ground gets blurry further away.
            anisotropy = anisotropy.max(if self.settings.has_best_textures { 16 } else { 8 });
        }
        if anisotropy > 1 && self.max_anisotropy > 1.0 {
            gl::SamplerParameterf(
                sampler,
                gl::TEXTURE_MAX_ANISOTROPY_EXT,
                (anisotropy as f32).min(self.max_anisotropy),
            );
        }
        if settings.compare != 0 {
            // This only has an effect on textures with a depth format, but
            // shaders that don't expect it to compare would get garbage.
            // There's a check for that when drawing.
            set(gl::TEXTURE_COMPARE_MODE, gl::COMPARE_REF_TO_TEXTURE);
            set(
                gl::TEXTURE_COMPARE_FUNC,
                compare_function(settings.compare),
            );
        }
        sampler
    }
    pub unsafe fn new_sampler(&mut self, settings: &SamplerSettings) -> u32 {
        let sampler = self.make_sampler(settings);
        self.add(Object::Sampler(sampler))
    }

    // === Shaders and pipelines ===

    pub fn new_library(&mut self, data: &[u8]) -> Result<u32, String> {
        let entries = metallib::parse(data)?;
        Ok(self.add(Object::Library(Library {
            entries: Rc::new(entries),
            program: None,
            constants: Default::default(),
        })))
    }
    /// Same, but from source code
    pub fn compile_library(&mut self, source: &str) -> Result<u32, String> {
        let program = msl::compile(source)?;
        let entries = program
            .functions()
            .into_iter()
            .map(|(name, stage)| Entry {
                name,
                stage,
                code: vec![],
            })
            .collect();
        Ok(self.add(Object::Library(Library {
            entries: Rc::new(entries),
            program: Some(Rc::new(program)),
            constants: Default::default(),
        })))
    }
    /// Get a version of a library with values for function constants.
    pub fn specialize_library(&mut self, id: u32, constants: msl::FunctionConstants) -> u32 {
        let Some(Object::Library(library)) = self.objects.get(&id) else {
            return 0;
        };
        let library = Library {
            constants,
            ..library.clone()
        };
        self.add(Object::Library(library))
    }
    pub fn library_function(&self, id: u32, index: usize) -> Option<(&str, u32)> {
        let Some(Object::Library(library)) = self.objects.get(&id) else {
            return None;
        };
        let entry = library.entries.get(index)?;
        let kind = match entry.stage {
            Stage::Vertex => 1,
            Stage::Fragment => 2,
            Stage::Compute => 3,
        };
        Some((&entry.name, kind))
    }

    fn translate(
        &self,
        (library, index): (u32, usize),
        varyings: &BTreeMap<String, translate::Varying>,
    ) -> Result<translate::Translated, String> {
        let Some(Object::Library(library)) = self.objects.get(&library) else {
            return Err("the shader library doesn't exist".to_string());
        };
        let entry = library.entries.get(index).ok_or("no such function")?;
        if let Some(program) = &library.program {
            return program
                .translate(&entry.name, &library.constants, varyings)
                .map_err(|e| format!("{}: {e}", entry.name));
        }
        let module = bitcode::parse(&entry.code)?;
        translate::translate(&module, &entry.name, entry.stage, varyings, &library.constants)
            .map_err(|e| format!("{}: {e}", entry.name))
    }

    unsafe fn compile(stage: GLenum, source: &str) -> Result<GLuint, String> {
        let source = &*es::convert_shader(source);
        let shader = gl::CreateShader(stage);
        let length = source.len() as GLint;
        gl::ShaderSource(shader, 1, &source.as_ptr().cast(), &length);
        gl::CompileShader(shader);
        let mut status = 0;
        gl::GetShaderiv(shader, gl::COMPILE_STATUS, &mut status);
        if status != 0 {
            return Ok(shader);
        }
        let mut log = vec![0u8; 4096];
        let mut length = 0;
        gl::GetShaderInfoLog(shader, 4096, &mut length, log.as_mut_ptr().cast());
        gl::DeleteShader(shader);
        log.truncate(length as usize);
        let log = String::from_utf8_lossy(&log);
        log!("Translated shader:\n{}\n{}", source, log);
        Err(format!("the translated shader has an error: {log}"))
    }

    /// `settings` are what's in the `MTLRenderPipelineDescriptor`, see
    /// `ios_support/Metal.m`.
    pub unsafe fn new_pipeline(
        &mut self,
        vertex: (u32, usize),
        fragment: Option<(u32, usize)>,
        settings: &[u32],
    ) -> Result<u32, String> {
        let fragment = fragment
            .map(|fragment| self.translate(fragment, &BTreeMap::new()))
            .transpose()?;
        let varyings = fragment
            .as_ref()
            .map(|fragment| fragment.varyings.clone())
            .unwrap_or_default();
        let vertex = self.translate(vertex, &varyings)?;

        let program = gl::CreateProgram();
        let mut shaders = vec![Self::compile(gl::VERTEX_SHADER, &vertex.source)?];
        let fragment_source = match &fragment {
            Some(fragment) => &fragment.source,
            None => &format!("{}void main() {{}}\n", translate::GLSL_HEADER),
        };
        shaders.push(Self::compile(gl::FRAGMENT_SHADER, fragment_source)?);
        for &shader in &shaders {
            gl::AttachShader(program, shader);
        }
        gl::LinkProgram(program);
        for shader in shaders {
            gl::DeleteShader(shader);
        }
        let mut status = 0;
        gl::GetProgramiv(program, gl::LINK_STATUS, &mut status);
        if status == 0 {
            let mut log = vec![0u8; 4096];
            let mut length = 0;
            gl::GetProgramInfoLog(program, 4096, &mut length, log.as_mut_ptr().cast());
            log.truncate(length as usize);
            let log = String::from_utf8_lossy(&log).into_owned();
            log!("{}\n{}\n{}", vertex.source, fragment_source, log);
            gl::DeleteProgram(program);
            return Err(format!("the translated shaders don't fit together: {log}"));
        }

        // Each texture and buffer always has the same texture unit.
        gl::UseProgram(program);
        let location = |name: String| {
            let name = CString::new(name).unwrap();
            gl::GetUniformLocation(program, name.as_ptr())
        };
        let mut unit = 0;
        let mut stages = Vec::new();
        for (prefix, translated) in [("vs_", Some(&vertex)), ("fs_", fragment.as_ref())] {
            let mut info = StageInfo::default();
            for &index in translated.iter().flat_map(|shader| &shader.buffers) {
                gl::Uniform1i(location(format!("{prefix}buf_{index}")), unit as GLint);
                let offset = location(format!("{prefix}off_{index}"));
                info.buffers.push((index as usize, unit, offset));
                unit += 1;
            }
            let textures = translated.iter().flat_map(|shader| &shader.textures);
            for (i, texture) in textures.enumerate() {
                gl::Uniform1i(location(format!("{prefix}tex_{i}")), unit as GLint);
                info.textures.push((texture.clone(), unit));
                unit += 1;
            }
            stages.push(info);
        }
        let base_instance = location("vs_base_instance".to_string());

        // Settings
        let mut args = Args(settings, 0);
        let alpha_to_coverage = args.next() != 0;
        let blending = (0..args.next())
            .map(|_| {
                let [enabled, write_mask, rgb_op, alpha_op] = args.many();
                let [src_rgb, dst_rgb, src_alpha, dst_alpha] = args.many();
                Blending {
                    enabled: enabled != 0,
                    write_mask,
                    factors: [src_rgb, dst_rgb, src_alpha, dst_alpha].map(blend_factor),
                    equations: [rgb_op, alpha_op].map(blend_equation),
                }
            })
            .collect();
        let mut attributes = Vec::new();
        for _ in 0..args.next() {
            let [index, format, offset, buffer, stride, step, rate] = args.many();
            let Some(&is_integer) = vertex.attributes.get(&index) else {
                continue;
            };
            let Some((components, ty, normalized)) = vertex_format(format) else {
                gl::DeleteProgram(program);
                return Err(format!("vertex format {format} isn't supported"));
            };
            attributes.push(Attribute {
                index,
                buffer: (buffer as usize).min(MAX_BUFFERS - 1),
                offset,
                components,
                ty,
                normalized,
                is_integer,
                stride,
                divisor: match step {
                    // Constant
                    0 => u32::MAX,
                    2 => rate.max(1),
                    _ => 0,
                },
            });
        }
        Ok(self.add(Object::Pipeline(Pipeline {
            program,
            stages: stages.try_into().ok().unwrap(),
            attributes,
            base_instance,
            blending,
            alpha_to_coverage,
            discards: fragment_source.contains("discard"),
        })))
    }

    // === Compute shaders ===

    pub fn new_compute_pipeline(&mut self, function: (u32, usize)) -> Result<u32, String> {
        if !self.is_43 {
            return Err(
                "this needs OpenGL 4.3, but this computer's graphics driver only has an older \
                 version"
                    .to_string(),
            );
        }
        let shader = self.translate(function, &BTreeMap::new())?;
        Ok(self.add(Object::ComputePipeline(ComputePipeline {
            shader,
            programs: HashMap::new(),
        })))
    }

    unsafe fn compile_compute(
        shader: &translate::Translated,
        variant: &ComputeVariant,
    ) -> Result<ComputeProgram, String> {
        let [x, y, z] = variant.group;
        let mut source = shader.source.replace(
            "LOCAL_SIZE",
            &format!("local_size_x = {x}, local_size_y = {y}, local_size_z = {z}"),
        );
        for (index, words) in &variant.shared {
            source = source.replace(&format!("SHARED_SIZE_{index}]"), &format!("{words}]"));
        }
        if variant.is_partial {
            source = source.replace(
                "void main() {\n",
                "void main() {\nif (any(greaterThanEqual(gl_GlobalInvocationID, cs_grid))) return;\n",
            );
        }
        for (i, &format) in variant.images.iter().enumerate() {
            source = source.replace(
                &format!("layout(binding = {i}) writeonly"),
                &format!("layout({}, binding = {i}) writeonly", image_format(format)),
            );
        }
        let compiled = Self::compile(gl::COMPUTE_SHADER, &source)?;
        let program = gl::CreateProgram();
        gl::AttachShader(program, compiled);
        gl::LinkProgram(program);
        gl::DeleteShader(compiled);
        let mut status = 0;
        gl::GetProgramiv(program, gl::LINK_STATUS, &mut status);
        if status == 0 {
            gl::DeleteProgram(program);
            return Err("the translated compute shader can't be linked".to_string());
        }
        gl::UseProgram(program);
        let location = |name: String| {
            let name = CString::new(name).unwrap();
            gl::GetUniformLocation(program, name.as_ptr())
        };
        let mut info = StageInfo::default();
        for (binding, &index) in shader.buffers.iter().enumerate() {
            let offset = location(format!("cs_off_{index}"));
            info.buffers.push((index as usize, binding as u32, offset));
        }
        for (i, texture) in shader.textures.iter().enumerate() {
            gl::Uniform1i(location(format!("cs_tex_{i}")), i as GLint);
            info.textures.push((texture.clone(), i as u32));
        }
        Ok(ComputeProgram {
            program,
            grid: location("cs_grid".to_string()),
            info,
        })
    }

    /// `size` is the number of groups, or of threads if `is_threads`.
    unsafe fn dispatch(
        &mut self,
        state: &RenderState,
        size: [u32; 3],
        group: [u32; 3],
        is_threads: bool,
    ) {
        if size.contains(&0) || group.contains(&0) {
            return;
        }
        self.settle_everything();
        let commit = self.commit;
        let mut images = Vec::new();
        if let Some(Object::ComputePipeline(pipeline)) =
            self.objects.get(&state.pipeline).filter(|_| es::is_es())
        {
            for image in &pipeline.shader.images {
                let id = state.textures[2].get(&image.texture).unwrap_or(&0);
                images.push(match self.objects.get(id) {
                    Some(Object::Texture(texture)) => texture.format.internal,
                    _ => gl::RGBA8,
                });
            }
        }
        let Some(Object::ComputePipeline(pipeline)) = self.objects.get_mut(&state.pipeline) else {
            log!("Warning: Metal dispatch without a pipeline");
            return;
        };
        let (groups, threads) = if is_threads {
            (std::array::from_fn(|i| size[i].div_ceil(group[i])), size)
        } else {
            (size, std::array::from_fn(|i| size[i] * group[i]))
        };
        let variant = ComputeVariant {
            group,
            shared: pipeline
                .shader
                .shared
                .iter()
                .map(|index| {
                    let bytes = state.shared.get(index).copied().unwrap_or(0);
                    (*index, bytes.div_ceil(4).max(1))
                })
                .collect(),
            is_partial: (0..3).any(|i| threads[i] % group[i] != 0),
            images,
        };
        if !pipeline.programs.contains_key(&variant) {
            let program = Self::compile_compute(&pipeline.shader, &variant);
            let program = program
                .inspect_err(|e| report_missing(format!("Metal compute shader: {e}")))
                .ok();
            pipeline.programs.insert(variant.clone(), program);
        }
        let Some(program) = &pipeline.programs[&variant] else {
            return;
        };
        let samplers = program.info.constant_samplers().collect();
        let written = pipeline.shader.written_buffers.clone();
        let images: Vec<_> = (pipeline.shader.images.iter())
            .filter_map(|image| state.textures[2].get(&image.texture).copied())
            .collect();
        for id in images {
            self.count_change(id);
        }
        self.make_constant_samplers(samplers);
        let Some(Object::ComputePipeline(pipeline)) = self.objects.get(&state.pipeline) else {
            return;
        };
        let Some(program) = &pipeline.programs[&variant] else {
            return;
        };

        gl::UseProgram(program.program);
        gl::Uniform3ui(program.grid, threads[0], threads[1], threads[2]);
        for &(index, binding, offset) in &program.info.buffers {
            let buffer = state.buffers[2].get(index).copied().unwrap_or_default();
            gl::BindBufferBase(gl::SHADER_STORAGE_BUFFER, binding, buffer.gl_buffer);
            gl::Uniform1i(offset, buffer.offset as GLint);
        }
        self.bind_textures(state, 2, &program.info.textures);
        for (i, image) in pipeline.shader.images.iter().enumerate() {
            let id = state.textures[2].get(&image.texture).unwrap_or(&0);
            if let Some(Object::Texture(texture)) = self.objects.get(id) {
                gl::BindImageTexture(
                    i as GLuint,
                    texture.gl_texture,
                    0,
                    gl::TRUE,
                    0,
                    gl::WRITE_ONLY,
                    match texture.format.internal {
                        gl::SRGB8_ALPHA8 => gl::RGBA8,
                        internal => internal,
                    },
                );
            }
        }
        gl::DispatchCompute(groups[0], groups[1], groups[2]);
        gl::MemoryBarrier(gl::ALL_BARRIER_BITS);

        for index in written {
            let id = state.buffers[2]
                .get(index as usize)
                .map_or(0, |buffer| buffer.id);
            if let Some(Object::Buffer(buffer)) = self.objects.get_mut(&id) {
                buffer.checked = commit;
                if !std::mem::replace(&mut buffer.is_newer, true) {
                    self.newer_buffers.push(id);
                }
            }
        }
    }

    unsafe fn make_constant_samplers(&mut self, samplers: Vec<u64>) {
        for bits in samplers {
            if !self.constant_samplers.contains_key(&bits) {
                let sampler = self.make_sampler(&SamplerSettings::from_constant(bits));
                self.constant_samplers.insert(bits, sampler);
            }
        }
    }

    pub fn new_depth_stencil(&mut self, settings: &[u32]) -> u32 {
        let mut args = Args(settings, 0);
        let (compare, write) = (args.next(), args.next() != 0);
        let mut stencil = None;
        if args.next() != 0 {
            stencil = Some(std::array::from_fn(|_| {
                let [compare, fail, depth_fail, pass, read_mask, write_mask] = args.many();
                StencilSide {
                    compare: compare_function(compare),
                    operations: [fail, depth_fail, pass].map(stencil_operation),
                    read_mask,
                    write_mask,
                }
            }));
        }
        self.add(Object::DepthStencil(DepthStencil {
            compare: compare_function(compare),
            write,
            stencil,
        }))
    }

    // === Commands ===

    pub unsafe fn execute(&mut self, mem: &mut Mem, commands: &[u32]) {
        self.commit += 1;
        self.temporary_buffers_used = 0;
        let mut state = RenderState::default();
        let mut position = 0;
        while let Some(&word) = commands.get(position) {
            let size = (word >> 8) as usize;
            let args = commands.get(position + 1..position + 1 + size);
            position += 1 + size;
            let Some(args) = args else {
                log!("Warning: Metal command is incomplete");
                break;
            };
            self.command(mem, &mut state, word & 0xff, args);
        }
        for id in std::mem::take(&mut self.newer_buffers) {
            match self.objects.get(&id) {
                Some(Object::Buffer(buffer)) if !buffer.private => self.update_memory(mem, id),
                _ => (),
            }
        }
        self.make_upscaled();
        // Otherwise things could be delayed until the next frame.
        gl::Flush();
        let error = gl::GetError();
        if error != gl::NO_ERROR {
            log!("Warning: OpenGL error {:#x} while executing Metal commands", error);
            while gl::GetError() != gl::NO_ERROR {}
        }
    }

    unsafe fn command(&mut self, mem: &mut Mem, state: &mut RenderState, command: u32, all: &[u32]) {
        let mut args = Args(all, 0);
        match command {
            command::BEGIN_RENDER => *state = self.begin_render(args),
            command::BEGIN_COMPUTE => *state = RenderState::default(),
            command::END_RENDER => self.end_render(state),
            command::PIPELINE => state.pipeline = args.next(),
            command::BUFFER => {
                let [stage, index, id, offset] = args.many();
                let binding = match self.sync_buffer(mem, id) {
                    Some(buffer) => BufferBinding {
                        id,
                        gl_buffer: buffer.gl_buffer,
                        gl_texture: buffer.gl_texture,
                        offset,
                    },
                    None => BufferBinding::default(),
                };
                if let Some(slot) = state.buffers[stage_index(stage)].get_mut(index as usize) {
                    *slot = binding;
                }
            }
            command::BYTES => {
                let [stage, index] = args.many();
                let (gl_buffer, gl_texture) = self.temporary_buffer(&all[2..]);
                if let Some(slot) = state.buffers[stage_index(stage)].get_mut(index as usize) {
                    *slot = BufferBinding {
                        id: 0,
                        gl_buffer,
                        gl_texture,
                        offset: 0,
                    };
                }
            }
            command::TEXTURE => {
                let [stage, index, id] = args.many();
                state.textures[stage_index(stage)].insert(index, id);
            }
            command::SAMPLER => {
                let [stage, index, id] = args.many();
                state.samplers[stage_index(stage)].insert(index, id);
            }
            command::VIEWPORT => {
                let [x, y, width, height, near, far] = args.floats();
                gl::Viewport(
                    x.round() as GLint,
                    y.round() as GLint,
                    width.round() as GLsizei,
                    height.round() as GLsizei,
                );
                gl::DepthRange(near.into(), far.into());
            }
            command::SCISSOR => {
                let [x, y, width, height] = args.many();
                gl::Scissor(
                    x as GLint,
                    y as GLint,
                    width as GLsizei,
                    height as GLsizei,
                );
            }
            command::CULL_MODE => match args.next() {
                0 => gl::Disable(gl::CULL_FACE),
                mode => {
                    gl::Enable(gl::CULL_FACE);
                    gl::CullFace(if mode == 1 { gl::FRONT } else { gl::BACK });
                }
            },
            // This is the opposite of what Metal says, because the image is
            // upside down.
            command::WINDING => gl::FrontFace(if args.next() == 0 { gl::CCW } else { gl::CW }),
            command::FILL_MODE => gl::PolygonMode(
                gl::FRONT_AND_BACK,
                if args.next() == 0 { gl::FILL } else { gl::LINE },
            ),
            command::DEPTH_STENCIL => state.depth_stencil = args.next(),
            command::STENCIL_REFERENCE => state.stencil_reference = args.many(),
            command::BLEND_COLOR => {
                let [r, g, b, a] = args.floats();
                gl::BlendColor(r, g, b, a);
            }
            command::DEPTH_BIAS => {
                let [bias, slope, _clamp] = args.floats();
                for mode in [gl::POLYGON_OFFSET_FILL, gl::POLYGON_OFFSET_LINE] {
                    if bias != 0.0 || slope != 0.0 {
                        gl::Enable(mode);
                    } else {
                        gl::Disable(mode);
                    }
                }
                gl::PolygonOffset(slope, bias);
            }
            command::DEPTH_CLIP => match args.next() {
                0 => gl::Disable(gl::DEPTH_CLAMP),
                _ => gl::Enable(gl::DEPTH_CLAMP),
            },
            command::DRAW => {
                let [kind, start, count, instances, base_instance] = args.many();
                if self.prepare_draw(state, base_instance) {
                    gl::DrawArraysInstanced(
                        primitive(kind),
                        start as GLint,
                        count as GLsizei,
                        instances as GLsizei,
                    );
                }
            }
            command::DRAW_INDEXED => {
                let [kind, count, index_type, buffer, offset, instances] = args.many();
                let (base_vertex, base_instance) = (args.int(), args.next());
                self.draw_indexed(
                    mem,
                    state,
                    (kind, count),
                    (index_type, buffer, offset),
                    (instances, base_vertex, base_instance),
                );
            }
            command::DRAW_INDIRECT => {
                let [kind, buffer, offset] = args.many();
                let Some(address) = self.buffer_address(mem, buffer, offset, 16) else {
                    return;
                };
                let [count, instances, start, base] = std::array::from_fn(|i| {
                    mem.read(Ptr::<u32, false>::from_bits(address + i as u32 * 4))
                });
                let args = [kind, start, count, instances, base];
                self.command(mem, state, command::DRAW, &args);
            }
            command::DRAW_INDEXED_INDIRECT => {
                let [kind, index_type, index_buffer, index_offset, buffer, offset] = args.many();
                let Some(address) = self.buffer_address(mem, buffer, offset, 20) else {
                    return;
                };
                let [count, instances, start, base_vertex, base_instance] =
                    std::array::from_fn(|i| {
                        mem.read(Ptr::<u32, false>::from_bits(address + i as u32 * 4))
                    });
                let size = if index_type == 0 { 2 } else { 4 };
                self.draw_indexed(
                    mem,
                    state,
                    (kind, count),
                    (index_type, index_buffer, index_offset + start * size),
                    (instances, base_vertex as i32, base_instance),
                );
            }
            command::COPY_BUFFER_TO_TEXTURE => {
                let [buffer, offset, bytes_per_row, bytes_per_image, texture, layer, level] =
                    args.many();
                let (position, size) = (args.many(), args.many());
                if let Some(address) = self.buffer_address(mem, buffer, offset, 0) {
                    self.upload(
                        mem,
                        texture,
                        level,
                        layer,
                        position,
                        size,
                        address,
                        bytes_per_row,
                        bytes_per_image,
                    );
                }
            }
            command::COPY_TEXTURE_TO_BUFFER => {
                let [texture, layer, level] = args.many();
                let ([x, y, z], [width, height, depth]) = (args.many(), args.many());
                let [buffer, offset, bytes_per_row, bytes_per_image] = args.many();
                for i in 0..depth {
                    if let Some(address) =
                        self.buffer_address(mem, buffer, offset + i * bytes_per_image, 0)
                    {
                        let rect = [x, y, width, height];
                        self.download(
                            mem,
                            texture,
                            level,
                            layer + z + i,
                            rect,
                            address,
                            bytes_per_row,
                        );
                    }
                }
                self.buffer_changed(buffer);
            }
            command::COPY_TEXTURE => {
                let [from, from_layer, from_level] = args.many();
                let ([x, y, z], [width, height, depth]) = (args.many(), args.many());
                let [to, to_layer, to_level, to_x, to_y, to_z] = args.many();
                for i in 0..depth {
                    self.blit(
                        (from, from_level, from_layer + z + i),
                        (to, to_level, to_layer + to_z + i),
                        [x, y, width, height],
                        [to_x, to_y, width, height],
                    );
                }
            }
            command::COPY_BUFFER => {
                let [from, from_offset, to, to_offset, size] = args.many();
                if let (Some(from), Some(to_address)) = (
                    self.buffer_address(mem, from, from_offset, size),
                    self.buffer_address(mem, to, to_offset, size),
                ) {
                    mem.memmove(
                        Ptr::<std::ffi::c_void, true>::from_bits(to_address),
                        Ptr::<std::ffi::c_void, false>::from_bits(from),
                        size,
                    );
                    self.buffer_changed(to);
                }
            }
            command::GENERATE_MIPMAPS => {
                if let Some(Object::Texture(texture)) = self.objects.get(&args.next()) {
                    gl::ActiveTexture(gl::TEXTURE0);
                    gl::BindTexture(texture.target, texture.gl_texture);
                    gl::GenerateMipmap(texture.target);
                }
            }
            command::FILL_BUFFER => {
                let [buffer, offset, size, value] = args.many();
                if let Some(address) = self.buffer_address(mem, buffer, offset, size) {
                    mem.bytes_at_mut(Ptr::from_bits(address), size)
                        .fill(value as u8);
                    self.buffer_changed(buffer);
                }
            }
            command::SHARED_LENGTH => {
                let [index, length] = args.many();
                state.shared.insert(index, length);
            }
            command::DISPATCH => {
                let (size, group, is_threads) = (args.many(), args.many(), args.next() != 0);
                self.dispatch(state, size, group, is_threads);
            }
            command::DISPATCH_INDIRECT => {
                let [buffer, offset] = args.many();
                let group = args.many();
                if let Some(address) = self.buffer_address(mem, buffer, offset, 12) {
                    let groups = std::array::from_fn(|i| {
                        mem.read(Ptr::<u32, false>::from_bits(address + i as u32 * 4))
                    });
                    self.dispatch(state, groups, group, false);
                }
            }
            _ => {
                log!("Warning: unknown Metal command {}", command);
            }
        }
    }

    unsafe fn begin_render(&mut self, mut args: Args) -> RenderState {
        let mut state = RenderState::default();
        let target = gl::FRAMEBUFFER;

        // First find out what the textures are.
        let words = args.0;
        let word = |at: usize| words.get(at).copied().unwrap_or(0);
        let depth_at = 1 + word(0) as usize * 12;
        let color: Vec<_> = (0..word(0).min(8) as usize)
            .map(|i| (word(1 + i * 12), word(2 + i * 12)))
            .filter(|(id, _)| *id != 0)
            .collect();
        let [depth, stencil] = [word(depth_at), word(depth_at + 5)];
        let is_same = stencil == 0 || stencil == depth;
        gl::Disable(gl::SCISSOR_TEST);
        state.is_smooth = is_same && self.can_be_smooth(&color, depth);
        // Graphics chips of phones can do it without other buffers.
        let smooth_textures = es::smooth_textures().filter(|_| state.is_smooth);
        let needs_content = (0..color.len()).any(|i| word(4 + i * 12) == 1)
            || depth != 0 && word(depth_at + 3) == 1;
        if smooth_textures.is_some() || es::is_es() && needs_content {
            // OpenGL ES can't copy to multisampled buffers.
            state.is_smooth = false;
        }
        let samples = self.settings.samples as GLsizei;
        for id in color.iter().map(|color| color.0).chain([depth, stencil]) {
            let Some(Object::Texture(texture)) = self.objects.get(&id) else {
                continue;
            };
            let root = texture.root;
            if !state.is_smooth {
                self.settle_texture(root);
            }
            if self.rendered.insert(root) {
                self.forget_upscaled(id);
            }
        }
        gl::BindFramebuffer(target, self.draw_framebuffer);
        for i in 0..8 {
            gl::FramebufferTexture(target, gl::COLOR_ATTACHMENT0 + i, 0, 0);
        }
        gl::FramebufferTexture(target, gl::DEPTH_STENCIL_ATTACHMENT, 0, 0);
        gl::FramebufferTexture(target, gl::DEPTH_ATTACHMENT, 0, 0);
        gl::FramebufferTexture(target, gl::STENCIL_ATTACHMENT, 0, 0);
        gl::Disable(gl::SCISSOR_TEST);
        gl::ColorMask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
        gl::DepthMask(gl::TRUE);
        gl::StencilMask(!0);

        let count = args.next() as usize;
        let mut draw_buffers = [gl::NONE; 8];
        let mut clears = Vec::new();
        // What doesn't have to be read from memory
        let mut unneeded = Vec::new();
        for i in 0..count.min(8) {
            let [id, level, layer, load, store] = args.many();
            let resolve = args.many();
            let color: [f32; 4] = args.floats();
            let Some(Object::Texture(texture)) = self.objects.get(&id) else {
                continue;
            };
            let attachment = gl::COLOR_ATTACHMENT0 + i as GLenum;
            draw_buffers[i] = attachment;
            if load == 2 {
                clears.push((i, color, texture.format.is_integer()));
            }
            if store >= 2 && resolve[0] != 0 {
                state.resolve.push((i, resolve));
            }
            state.size = texture.size(level);
            if state.is_smooth {
                self.attach_smooth(attachment, id, load == 1);
            } else {
                Self::attach(target, attachment, texture, level, layer);
                if let Some(attach) = smooth_textures {
                    attach(target, attachment, gl::TEXTURE_2D, texture.gl_texture, 0, samples);
                }
            }
            if load == 0 {
                unneeded.push(attachment);
            }
            if store == 0 {
                state.discards.push(attachment);
            }
            self.count_change(id);
        }
        gl::DrawBuffers(8, draw_buffers.as_ptr());

        let [depth, depth_level, depth_layer, depth_load] = args.many();
        let clear_depth = args.float();
        let [stencil, stencil_level, stencil_layer, stencil_load, clear_stencil] = args.many();
        let find = |id| match self.objects.get(&id) {
            Some(Object::Texture(texture)) => Some(texture),
            _ => None,
        };
        if let Some(texture) = find(depth) {
            state.has_depth = true;
            state.size = texture.size(depth_level);
            state.has_stencil = stencil == depth && texture.format.has_stencil();
            let attachment = if state.has_stencil {
                gl::DEPTH_STENCIL_ATTACHMENT
            } else {
                gl::DEPTH_ATTACHMENT
            };
            if state.is_smooth {
                self.attach_smooth(attachment, depth, depth_load == 1);
            } else {
                Self::attach(target, attachment, texture, depth_level, depth_layer);
                if let Some(attach) = smooth_textures {
                    attach(target, attachment, gl::TEXTURE_2D, texture.gl_texture, 0, samples);
                }
            }
            if depth_load == 0 {
                unneeded.push(attachment);
            }
            self.count_change(depth);
        }
        let find = |id| match self.objects.get(&id) {
            Some(Object::Texture(texture)) => Some(texture),
            _ => None,
        };
        if let Some(texture) = find(stencil).filter(|_| !state.has_stencil) {
            Self::attach(
                target,
                gl::STENCIL_ATTACHMENT,
                texture,
                stencil_level,
                stencil_layer,
            );
            state.has_stencil = true;
            if gl::CheckFramebufferStatus(target) != gl::FRAMEBUFFER_COMPLETE {
                // Many graphics drivers can't have them in separate textures.
                log_once!("Warning: ignoring a stencil that's separate from the depth");
                gl::FramebufferTexture(target, gl::STENCIL_ATTACHMENT, 0, 0);
                state.has_stencil = false;
            }
        }
        let mut status = gl::CheckFramebufferStatus(target);
        if status != gl::FRAMEBUFFER_COMPLETE && smooth_textures.is_some() {
            log!("Warning: this graphics driver can't draw smooth edges ({:#x})", status);
            self.settings.samples = 1;
            if let (Some(&(id, _)), Some(Object::Texture(depth_texture))) =
                (color.first(), self.objects.get(&depth))
            {
                if let Some(Object::Texture(texture)) = self.objects.get(&id) {
                    Self::attach(target, gl::COLOR_ATTACHMENT0, texture, 0, 0);
                }
                let attachment = if state.has_stencil {
                    gl::DEPTH_STENCIL_ATTACHMENT
                } else {
                    gl::DEPTH_ATTACHMENT
                };
                Self::attach(target, attachment, depth_texture, 0, 0);
            }
            status = gl::CheckFramebufferStatus(target);
        }
        if es::is_es() && !unneeded.is_empty() {
            gl::InvalidateFramebuffer(target, unneeded.len() as GLsizei, unneeded.as_ptr());
        }
        if status != gl::FRAMEBUFFER_COMPLETE {
            log!("Warning: Metal render pass can't be set up ({:#x})", status);
        }

        for (i, color, is_integer) in clears {
            if is_integer {
                let color = color.map(|component| component as GLint);
                gl::ClearBufferiv(gl::COLOR, i as GLint, color.as_ptr());
            } else {
                gl::ClearBufferfv(gl::COLOR, i as GLint, color.as_ptr());
            }
        }
        if state.has_depth && depth_load == 2 {
            gl::ClearBufferfv(gl::DEPTH, 0, &clear_depth);
        }
        if state.has_stencil && stencil_load == 2 {
            gl::ClearBufferiv(gl::STENCIL, 0, &(clear_stencil as GLint));
        }

        // What a new encoder has by default
        let (width, height) = (state.size.0 as GLsizei, state.size.1 as GLsizei);
        gl::Viewport(0, 0, width, height);
        gl::DepthRange(0.0, 1.0);
        gl::Scissor(0, 0, width, height);
        gl::Enable(gl::SCISSOR_TEST);
        gl::Disable(gl::CULL_FACE);
        gl::FrontFace(gl::CCW);
        gl::PolygonMode(gl::FRONT_AND_BACK, gl::FILL);
        gl::Disable(gl::POLYGON_OFFSET_FILL);
        gl::Disable(gl::POLYGON_OFFSET_LINE);
        gl::Disable(gl::DEPTH_CLAMP);
        gl::BlendColor(0.0, 0.0, 0.0, 0.0);
        state
    }

    unsafe fn end_render(&mut self, state: &mut RenderState) {
        gl::Disable(gl::SCISSOR_TEST);
        if state.is_smooth {
            self.finish_smooth();
        }
        if es::is_es() && !state.discards.is_empty() && state.resolve.is_empty() {
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.draw_framebuffer);
            let discards = std::mem::take(&mut state.discards);
            let count = discards.len() as GLsizei;
            gl::InvalidateFramebuffer(gl::FRAMEBUFFER, count, discards.as_ptr());
        }
        for (i, [id, level, layer]) in std::mem::take(&mut state.resolve) {
            self.count_change(id);
            let Some(Object::Texture(texture)) = self.objects.get(&id) else {
                continue;
            };
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.draw_framebuffer);
            gl::ReadBuffer(gl::COLOR_ATTACHMENT0 + i as GLenum);
            gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, self.other_framebuffers[1]);
            Self::attach(
                gl::DRAW_FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                texture,
                level,
                layer,
            );
            let (width, height) = (state.size.0 as GLint, state.size.1 as GLint);
            gl::BlitFramebuffer(
                0,
                0,
                width,
                height,
                0,
                0,
                width,
                height,
                gl::COLOR_BUFFER_BIT,
                gl::NEAREST,
            );
        }
    }

    unsafe fn blit(
        &mut self,
        (from, from_level, from_layer): (u32, u32, u32),
        (to, to_level, to_layer): (u32, u32, u32),
        from_rect: [u32; 4],
        to_rect: [u32; 4],
    ) {
        self.count_change(to);
        if let Some(Object::Texture(texture)) = self.objects.get(&from) {
            self.settle_texture(texture.root);
        }
        let (Some(Object::Texture(from)), Some(Object::Texture(to))) =
            (self.objects.get(&from), self.objects.get(&to))
        else {
            return;
        };
        let (attachment, mask) = if from.format.has_stencil() {
            (
                gl::DEPTH_STENCIL_ATTACHMENT,
                gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT,
            )
        } else if from.format.is_depth() {
            (gl::DEPTH_ATTACHMENT, gl::DEPTH_BUFFER_BIT)
        } else {
            (gl::COLOR_ATTACHMENT0, gl::COLOR_BUFFER_BIT)
        };
        let mut framebuffers = [0; 2];
        gl::GenFramebuffers(2, framebuffers.as_mut_ptr());
        gl::BindFramebuffer(gl::READ_FRAMEBUFFER, framebuffers[0]);
        gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, framebuffers[1]);
        Self::attach(gl::READ_FRAMEBUFFER, attachment, from, from_level, from_layer);
        Self::attach(gl::DRAW_FRAMEBUFFER, attachment, to, to_level, to_layer);
        gl::Disable(gl::SCISSOR_TEST);
        gl::ColorMask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
        gl::DepthMask(gl::TRUE);
        let corners = |[x, y, width, height]: [u32; 4]| {
            [x, y, x + width, y + height].map(|coordinate| coordinate as GLint)
        };
        let ([x0, y0, x1, y1], [to_x0, to_y0, to_x1, to_y1]) =
            (corners(from_rect), corners(to_rect));
        // The bits are supposed to be copied without changing them.
        gl::Disable(gl::FRAMEBUFFER_SRGB);
        gl::BlitFramebuffer(
            x0,
            y0,
            x1,
            y1,
            to_x0,
            to_y0,
            to_x1,
            to_y1,
            mask,
            gl::NEAREST,
        );
        gl::Enable(gl::FRAMEBUFFER_SRGB);
        gl::DeleteFramebuffers(2, framebuffers.as_ptr());
    }

    unsafe fn draw_indexed(
        &mut self,
        mem: &mut Mem,
        state: &mut RenderState,
        (kind, count): (u32, u32),
        (index_type, buffer, offset): (u32, u32, u32),
        (instances, base_vertex, base_instance): (u32, i32, u32),
    ) {
        let Some(gl_buffer) = self.sync_buffer(mem, buffer).map(|buffer| buffer.gl_buffer) else {
            log!("Warning: Metal draw call without an index buffer");
            return;
        };
        if !self.prepare_draw(state, base_instance) {
            return;
        }
        gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, gl_buffer);
        let (index_type, restart) = match index_type {
            0 => (gl::UNSIGNED_SHORT, 0xffff),
            _ => (gl::UNSIGNED_INT, !0),
        };
        // Metal always has this, but it only matters here.
        if matches!(kind, 2 | 4) {
            gl::Enable(gl::PRIMITIVE_RESTART);
            gl::PrimitiveRestartIndex(restart);
        } else {
            gl::Disable(gl::PRIMITIVE_RESTART);
        }
        gl::DrawElementsInstancedBaseVertex(
            primitive(kind),
            count as GLsizei,
            index_type,
            offset as usize as *const _,
            instances as GLsizei,
            base_vertex,
        );
    }

    /// Set up everything that's needed for drawing. Returns whether it worked.
    unsafe fn prepare_draw(&mut self, state: &RenderState, base_instance: u32) -> bool {
        if let Some(Object::Pipeline(pipeline)) = self.objects.get(&state.pipeline) {
            let samplers = pipeline.stages.iter().flat_map(StageInfo::constant_samplers);
            self.make_constant_samplers(samplers.collect());
        }
        self.prepare_textures(state);
        let Some(Object::Pipeline(pipeline)) = self.objects.get(&state.pipeline) else {
            log!("Warning: Metal draw call without a pipeline");
            return false;
        };
        gl::UseProgram(pipeline.program);
        gl::Uniform1i(pipeline.base_instance, base_instance as GLint);

        // Blending
        for (i, blending) in pipeline.blending.iter().enumerate() {
            let i = i as GLuint;
            let mask = |bit| ((blending.write_mask & bit) != 0) as GLboolean;
            gl::ColorMaski(i, mask(8), mask(4), mask(2), mask(1));
            if blending.enabled {
                gl::Enablei(gl::BLEND, i);
            } else {
                gl::Disablei(gl::BLEND, i);
            }
        }
        if self.is_43 {
            for (i, blending) in pipeline.blending.iter().enumerate() {
                let (i, [src_rgb, dst_rgb, src_alpha, dst_alpha]) = (i as GLuint, blending.factors);
                gl::BlendFuncSeparatei(i, src_rgb, dst_rgb, src_alpha, dst_alpha);
                gl::BlendEquationSeparatei(i, blending.equations[0], blending.equations[1]);
            }
        } else if let Some(blending) = pipeline.blending.iter().find(|blending| blending.enabled) {
            // Having different ones isn't possible.
            let [src_rgb, dst_rgb, src_alpha, dst_alpha] = blending.factors;
            gl::BlendFuncSeparate(src_rgb, dst_rgb, src_alpha, dst_alpha);
            gl::BlendEquationSeparate(blending.equations[0], blending.equations[1]);
        }
        if pipeline.alpha_to_coverage {
            gl::Enable(gl::SAMPLE_ALPHA_TO_COVERAGE);
        } else {
            gl::Disable(gl::SAMPLE_ALPHA_TO_COVERAGE);
        }

        if self.has_sample_shading {
            if state.is_smooth && pipeline.discards {
                // Shapes that are cut out of a texture need smooth edges too.
                gl::Enable(gl::SAMPLE_SHADING);
                gl::MinSampleShading(1.0);
            } else {
                gl::Disable(gl::SAMPLE_SHADING);
            }
        }

        // Depth and stencil
        let depth_stencil = match self.objects.get(&state.depth_stencil) {
            Some(Object::DepthStencil(depth_stencil)) => depth_stencil,
            _ => &DepthStencil {
                compare: gl::ALWAYS,
                write: false,
                stencil: None,
            },
        };
        if state.has_depth {
            gl::Enable(gl::DEPTH_TEST);
            gl::DepthFunc(depth_stencil.compare);
            gl::DepthMask(depth_stencil.write as GLboolean);
        } else {
            gl::Disable(gl::DEPTH_TEST);
        }
        match &depth_stencil.stencil {
            Some(sides) if state.has_stencil => {
                gl::Enable(gl::STENCIL_TEST);
                for ((face, side), reference) in [gl::FRONT, gl::BACK]
                    .into_iter()
                    .zip(sides)
                    .zip(state.stencil_reference)
                {
                    gl::StencilFuncSeparate(
                        face,
                        side.compare,
                        reference as GLint,
                        side.read_mask,
                    );
                    let [fail, depth_fail, pass] = side.operations;
                    gl::StencilOpSeparate(face, fail, depth_fail, pass);
                    gl::StencilMaskSeparate(face, side.write_mask);
                }
            }
            _ => gl::Disable(gl::STENCIL_TEST),
        }

        // Vertices
        let mut enabled = 0u32;
        for attribute in &pipeline.attributes {
            let binding = &state.buffers[0][attribute.buffer];
            if binding.gl_buffer == 0 {
                log_once!("Warning: vertex buffer is missing");
                continue;
            }
            enabled |= 1 << attribute.index;
            gl::BindBuffer(gl::ARRAY_BUFFER, binding.gl_buffer);
            gl::EnableVertexAttribArray(attribute.index);
            let mut offset = binding.offset + attribute.offset;
            if !matches!(attribute.divisor, 0 | u32::MAX) {
                offset += base_instance / attribute.divisor * attribute.stride;
            }
            let pointer = offset as usize as *const _;
            let stride = attribute.stride as GLsizei;
            if attribute.is_integer {
                gl::VertexAttribIPointer(
                    attribute.index,
                    attribute.components,
                    attribute.ty,
                    stride,
                    pointer,
                );
            } else {
                gl::VertexAttribPointer(
                    attribute.index,
                    attribute.components,
                    attribute.ty,
                    attribute.normalized as GLboolean,
                    stride,
                    pointer,
                );
            }
            gl::VertexAttribDivisor(attribute.index, attribute.divisor);
        }
        for index in 0..16 {
            if enabled & (1 << index) == 0 {
                gl::DisableVertexAttribArray(index);
            }
        }

        // Buffers and textures
        for (i, stage) in pipeline.stages.iter().enumerate() {
            for &(index, unit, offset) in &stage.buffers {
                let binding = state.buffers[i].get(index).copied().unwrap_or_default();
                gl::ActiveTexture(gl::TEXTURE0 + unit);
                gl::BindTexture(gl::TEXTURE_BUFFER, binding.gl_texture);
                gl::BindSampler(unit, 0);
                gl::Uniform1i(offset, binding.offset as GLint);
            }
            self.bind_textures(state, i, &stage.textures);
        }
        true
    }

    fn sampler(&self, state: &RenderState, i: usize, texture_use: &TextureUse) -> GLuint {
        match texture_use.sampler {
            SamplerRef::None => self.fetch_sampler,
            SamplerRef::Constant(bits) => self.constant_samplers[&bits],
            SamplerRef::Index(index) => {
                let id = state.samplers[i].get(&index).unwrap_or(&0);
                match self.objects.get(id) {
                    Some(&Object::Sampler(sampler)) => sampler,
                    _ => self.fetch_sampler,
                }
            }
        }
    }

    /// Do what's necessary before textures can be used for drawing.
    unsafe fn prepare_textures(&mut self, state: &RenderState) {
        let Some(Object::Pipeline(pipeline)) = self.objects.get(&state.pipeline) else {
            return;
        };
        let mut depth = Vec::new();
        let mut requests = Vec::new();
        for (i, stage) in pipeline.stages.iter().enumerate() {
            for (texture_use, _) in &stage.textures {
                let id = *state.textures[i].get(&texture_use.texture).unwrap_or(&0);
                let Some(Object::Texture(texture)) = self.objects.get(&id) else {
                    continue;
                };
                if texture.format.is_depth() {
                    depth.push(texture.root);
                } else if self.settings.upscales_textures && texture_use.dimension == Dimension::D2 {
                    let sampler = self.sampler(state, i, texture_use);
                    if let Some(&repeats) = self.linear_samplers.get(&sampler) {
                        if self.find_upscaled(id, texture.root).is_none() {
                            requests.push((id, repeats));
                        }
                    }
                }
            }
        }
        for root in depth {
            self.settle_texture(root);
        }
        for (id, repeats) in requests {
            self.request_upscaled(id, repeats);
        }
    }

    unsafe fn bind_textures(&self, state: &RenderState, i: usize, textures: &[(TextureUse, u32)]) {
        for (texture_use, unit) in textures {
            gl::ActiveTexture(gl::TEXTURE0 + unit);
            let id = state.textures[i].get(&texture_use.texture).unwrap_or(&0);
            let texture = match self.objects.get(id) {
                Some(Object::Texture(texture)) => Some(texture),
                _ => None,
            };
            let expected = match texture_use.dimension {
                Dimension::D1 | Dimension::D2 => gl::TEXTURE_2D,
                Dimension::D2Array => gl::TEXTURE_2D_ARRAY,
                Dimension::D3 => gl::TEXTURE_3D,
                Dimension::Cube => gl::TEXTURE_CUBE_MAP,
                Dimension::CubeArray => gl::TEXTURE_CUBE_MAP_ARRAY_ARB,
                Dimension::D2Multisample => gl::TEXTURE_2D_MULTISAMPLE,
                Dimension::Buffer => gl::TEXTURE_BUFFER,
            };
            let sampler = self.sampler(state, i, texture_use);
            let gl_texture = texture
                .filter(|texture| texture.target == expected)
                .map_or(0, |texture| {
                    Some(texture)
                        .filter(|_| self.linear_samplers.contains_key(&sampler))
                        .and_then(|texture| self.find_upscaled(*id, texture.root))
                        .unwrap_or(texture.gl_texture)
                });
            gl::BindTexture(expected, gl_texture);
            gl::BindSampler(*unit, sampler);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_sampler() {
        // Linear filters, repeats, no mipmaps
        let max_lod = 0x7bff_u64 << 40;
        let settings = SamplerSettings::from_constant(max_lod | 1 << 11 | 1 << 9 | 0b010_010_010);
        assert_eq!(settings.address_modes, [2, 2, 2]);
        assert_eq!((settings.min_filter, settings.mag_filter), (1, 1));
        assert_eq!((settings.mip_filter, settings.compare), (0, 0));
        assert_eq!(settings.max_lod, 65504.0);
    }
}
