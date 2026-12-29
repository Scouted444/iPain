/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Using OpenGL ES 3.2 as if it were OpenGL 4.3.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Android only has OpenGL ES. Nearly everything that the implementations of
//! Metal and OpenGL ES 3 need from desktop OpenGL exists there too, with the
//! same names and numbers. This has replacements for the few functions that
//! don't, or that have less features. [load] puts them where the others are, so
//! the rest of the code doesn't have to know about it.

use crate::window::Window;
use std::ffi::{c_void, CStr};
use std::sync::OnceLock;
use touchHLE_gl_bindings::gl33core as gl;
use touchHLE_gl_bindings::gl33core::types::*;

/// Whether OpenGL ES is used instead of desktop OpenGL. For testing, that's
/// also possible on computers.
pub fn is_es() -> bool {
    static IS_ES: OnceLock<bool> = OnceLock::new();
    *IS_ES.get_or_init(|| {
        cfg!(target_os = "android") || std::env::var_os("IPAIN_OPENGL_ES").is_some()
    })
}

type Pixels = *const c_void;
#[rustfmt::skip]
struct Originals {
    enable: unsafe extern "system" fn(GLenum),
    disable: unsafe extern "system" fn(GLenum),
    depth_range: unsafe extern "system" fn(f32, f32),
    clear_depth: unsafe extern "system" fn(f32),
    draw_buffers: unsafe extern "system" fn(GLsizei, *const GLenum),
    read_pixels: unsafe extern "system" fn(GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, *mut c_void),
    tex_image_2d: unsafe extern "system" fn(GLenum, GLint, GLint, GLsizei, GLsizei, GLint, GLenum, GLenum, Pixels),
    tex_image_3d: unsafe extern "system" fn(GLenum, GLint, GLint, GLsizei, GLsizei, GLsizei, GLint, GLenum, GLenum, Pixels),
    tex_sub_image_2d: unsafe extern "system" fn(GLenum, GLint, GLint, GLint, GLsizei, GLsizei, GLenum, GLenum, Pixels),
    tex_sub_image_3d: unsafe extern "system" fn(GLenum, GLint, GLint, GLint, GLint, GLsizei, GLsizei, GLsizei, GLenum, GLenum, Pixels),
    max_draw_buffers: GLint,
    has_depth_clamp: bool,
}
static ORIGINALS: OnceLock<Originals> = OnceLock::new();
fn originals() -> &'static Originals {
    ORIGINALS.get().unwrap()
}

/// `glFramebufferTexture2DMultisampleEXT`: draw with smooth edges into a normal
/// texture. Graphics chips in phones can do that without using more memory.
pub type FramebufferTexture2DMultisample =
    unsafe extern "system" fn(GLenum, GLenum, GLenum, GLuint, GLint, GLsizei);
static SMOOTH_TEXTURES: OnceLock<Option<FramebufferTexture2DMultisample>> = OnceLock::new();
pub fn smooth_textures() -> Option<FramebufferTexture2DMultisample> {
    SMOOTH_TEXTURES.get().copied().flatten()
}

/// Get the functions of the current context.
///
/// # Safety
/// There has to be a current context.
pub unsafe fn load(window: &Window) {
    load_from(&mut |name| window.gl_get_proc_address(name));
}
/// Same as [load], for when the window can't be passed.
///
/// # Safety
/// There has to be a current context, and `get` has to return its functions.
pub unsafe fn load_from(get: &mut dyn FnMut(&'static str) -> *const c_void) {
    if !is_es() {
        gl::load_with(get);
        return;
    }
    if ORIGINALS.get().is_none() {
        // This is needed for getting the names of extensions.
        gl::load_with(&mut *get);
        let mut extensions = Vec::new();
        let mut count = 0;
        gl::GetIntegerv(gl::NUM_EXTENSIONS, &mut count);
        for i in 0..count {
            let name = gl::GetStringi(gl::EXTENSIONS, i as GLuint);
            extensions.push(CStr::from_ptr(name.cast()).to_bytes().to_vec());
        }
        let has = |name: &[u8]| extensions.iter().any(|extension| extension == name);
        let mut max_draw_buffers = 4;
        gl::GetIntegerv(gl::MAX_DRAW_BUFFERS, &mut max_draw_buffers);
        macro_rules! original {
            ($name:literal) => {
                std::mem::transmute::<*const c_void, _>(get($name))
            };
        }
        let _ = ORIGINALS.set(Originals {
            enable: original!("glEnable"),
            disable: original!("glDisable"),
            depth_range: original!("glDepthRangef"),
            clear_depth: original!("glClearDepthf"),
            draw_buffers: original!("glDrawBuffers"),
            read_pixels: original!("glReadPixels"),
            tex_image_2d: original!("glTexImage2D"),
            tex_image_3d: original!("glTexImage3D"),
            tex_sub_image_2d: original!("glTexSubImage2D"),
            tex_sub_image_3d: original!("glTexSubImage3D"),
            max_draw_buffers,
            has_depth_clamp: has(b"GL_EXT_depth_clamp"),
        });
        // The second version can also do it with depth.
        let smooth = if has(b"GL_EXT_multisampled_render_to_texture2") {
            get("glFramebufferTexture2DMultisampleEXT")
        } else {
            std::ptr::null()
        };
        let _ = SMOOTH_TEXTURES.set(
            (!smooth.is_null())
                .then(|| std::mem::transmute::<*const c_void, FramebufferTexture2DMultisample>(smooth)),
        );
    }
    gl::load_with(|name| match name {
        "glEnable" => enable as *const c_void,
        "glDisable" => disable as *const c_void,
        "glDepthRange" => depth_range as *const c_void,
        "glClearDepth" => clear_depth as *const c_void,
        "glDrawBuffers" => draw_buffers as *const c_void,
        "glReadPixels" => read_pixels as *const c_void,
        "glTexImage2D" => tex_image_2d as *const c_void,
        "glTexImage3D" => tex_image_3d as *const c_void,
        "glTexSubImage2D" => tex_sub_image_2d as *const c_void,
        "glTexSubImage3D" => tex_sub_image_3d as *const c_void,
        "glPolygonMode" => polygon_mode as *const c_void,
        "glPrimitiveRestartIndex" => primitive_restart_index as *const c_void,
        "glGetBufferSubData" => get_buffer_sub_data as *const c_void,
        "glTexImage2DMultisample" => tex_image_2d_multisample as *const c_void,
        "glTextureView" => {
            let function = get("glTextureViewOES");
            if function.is_null() {
                get("glTextureViewEXT")
            } else {
                function
            }
        }
        _ => get(name),
    });
}

// === Replacements ===

/// Get what a capability is called here. Some things are always enabled.
fn capability(capability: GLenum) -> Option<GLenum> {
    const POINT_SPRITE: GLenum = 0x8861;
    match capability {
        gl::PROGRAM_POINT_SIZE
        | POINT_SPRITE
        | gl::FRAMEBUFFER_SRGB
        | gl::TEXTURE_CUBE_MAP_SEAMLESS
        | gl::POLYGON_OFFSET_LINE
        | gl::MULTISAMPLE => None,
        gl::DEPTH_CLAMP if !originals().has_depth_clamp => None,
        gl::PRIMITIVE_RESTART => Some(gl::PRIMITIVE_RESTART_FIXED_INDEX),
        _ => Some(capability),
    }
}
unsafe extern "system" fn enable(name: GLenum) {
    if let Some(name) = capability(name) {
        (originals().enable)(name);
    }
}
unsafe extern "system" fn disable(name: GLenum) {
    if let Some(name) = capability(name) {
        (originals().disable)(name);
    }
}
unsafe extern "system" fn depth_range(near: f64, far: f64) {
    (originals().depth_range)(near as f32, far as f32);
}
unsafe extern "system" fn clear_depth(depth: f64) {
    (originals().clear_depth)(depth as f32);
}
unsafe extern "system" fn polygon_mode(_face: GLenum, _mode: GLenum) {}
unsafe extern "system" fn primitive_restart_index(_index: GLuint) {}
unsafe extern "system" fn draw_buffers(count: GLsizei, buffers: *const GLenum) {
    (originals().draw_buffers)(count.min(originals().max_draw_buffers), buffers);
}
unsafe extern "system" fn get_buffer_sub_data(
    target: GLenum,
    offset: GLintptr,
    size: GLsizeiptr,
    data: *mut c_void,
) {
    let from = gl::MapBufferRange(target, offset, size, gl::MAP_READ_BIT);
    if !from.is_null() {
        std::ptr::copy_nonoverlapping(from.cast::<u8>(), data.cast(), size as usize);
        gl::UnmapBuffer(target);
    }
}
unsafe extern "system" fn tex_image_2d_multisample(
    target: GLenum,
    samples: GLsizei,
    internal: GLenum,
    width: GLsizei,
    height: GLsizei,
    fixed: GLboolean,
) {
    gl::TexStorage2DMultisample(target, samples, internal, width, height, fixed);
}

/// Pixels in a format that OpenGL ES accepts
struct Converted {
    format: GLenum,
    ty: GLenum,
    /// If it's empty, the original ones can be used.
    pixels: Vec<u8>,
}
impl Converted {
    fn pointer(&self, original: Pixels) -> Pixels {
        if self.pixels.is_empty() {
            original
        } else {
            self.pixels.as_ptr().cast()
        }
    }
}
/// Change the order of colors if that's necessary. OpenGL ES always has red
/// first.
unsafe fn convert(format: GLenum, ty: GLenum, count: usize, pixels: Pixels) -> Converted {
    // An offset into a buffer can't be converted.
    let mut buffer = 0;
    if !pixels.is_null() && format == gl::BGRA {
        gl::GetIntegerv(gl::PIXEL_UNPACK_BUFFER_BINDING, &mut buffer);
    }
    let has_pixels = !pixels.is_null() && buffer == 0;
    let words = |change: fn(u32) -> u32| -> Vec<u8> {
        if !has_pixels {
            return Vec::new();
        }
        let pixels = std::slice::from_raw_parts(pixels.cast::<[u8; 4]>(), count);
        pixels
            .iter()
            .flat_map(|&pixel| change(u32::from_le_bytes(pixel)).to_le_bytes())
            .collect()
    };
    match (format, ty) {
        (gl::BGRA, gl::UNSIGNED_BYTE | gl::UNSIGNED_INT_8_8_8_8_REV) => Converted {
            format: gl::RGBA,
            ty: gl::UNSIGNED_BYTE,
            pixels: words(swap_bytes),
        },
        (gl::BGRA, gl::UNSIGNED_INT_2_10_10_10_REV) => Converted {
            format: gl::RGBA,
            ty,
            pixels: words(|pixel| {
                pixel & 0xc00f_fc00 | (pixel & 0x3ff) << 20 | pixel >> 20 & 0x3ff
            }),
        },
        (gl::BGRA, gl::UNSIGNED_SHORT_1_5_5_5_REV) => Converted {
            format: gl::RGBA,
            ty: gl::UNSIGNED_SHORT_5_5_5_1,
            pixels: if has_pixels {
                let pixels = std::slice::from_raw_parts(pixels.cast::<[u8; 2]>(), count);
                pixels
                    .iter()
                    .flat_map(|&pixel| u16::from_le_bytes(pixel).rotate_left(1).to_le_bytes())
                    .collect()
            } else {
                Vec::new()
            },
        },
        _ => Converted {
            format,
            ty,
            pixels: Vec::new(),
        },
    }
}
fn swap_bytes(pixel: u32) -> u32 {
    pixel & 0xff00_ff00 | (pixel & 0xff) << 16 | pixel >> 16 & 0xff
}
fn count(sizes: &[GLsizei]) -> usize {
    sizes.iter().map(|&size| size.max(0) as usize).product()
}

unsafe extern "system" fn tex_image_2d(
    target: GLenum,
    level: GLint,
    internal: GLint,
    width: GLsizei,
    height: GLsizei,
    border: GLint,
    format: GLenum,
    ty: GLenum,
    pixels: Pixels,
) {
    let new = convert(format, ty, count(&[width, height]), pixels);
    let pixels = new.pointer(pixels);
    let function = originals().tex_image_2d;
    function(target, level, internal, width, height, border, new.format, new.ty, pixels);
}
unsafe extern "system" fn tex_image_3d(
    target: GLenum,
    level: GLint,
    internal: GLint,
    width: GLsizei,
    height: GLsizei,
    depth: GLsizei,
    border: GLint,
    format: GLenum,
    ty: GLenum,
    pixels: Pixels,
) {
    let new = convert(format, ty, count(&[width, height, depth]), pixels);
    let pixels = new.pointer(pixels);
    let function = originals().tex_image_3d;
    function(target, level, internal, width, height, depth, border, new.format, new.ty, pixels);
}
unsafe extern "system" fn tex_sub_image_2d(
    target: GLenum,
    level: GLint,
    x: GLint,
    y: GLint,
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    ty: GLenum,
    pixels: Pixels,
) {
    let new = convert(format, ty, count(&[width, height]), pixels);
    let pixels = new.pointer(pixels);
    let function = originals().tex_sub_image_2d;
    function(target, level, x, y, width, height, new.format, new.ty, pixels);
}
unsafe extern "system" fn tex_sub_image_3d(
    target: GLenum,
    level: GLint,
    x: GLint,
    y: GLint,
    z: GLint,
    width: GLsizei,
    height: GLsizei,
    depth: GLsizei,
    format: GLenum,
    ty: GLenum,
    pixels: Pixels,
) {
    let new = convert(format, ty, count(&[width, height, depth]), pixels);
    let pixels = new.pointer(pixels);
    let function = originals().tex_sub_image_3d;
    function(target, level, x, y, z, width, height, depth, new.format, new.ty, pixels);
}

/// In OpenGL ES, reading is only certain to work with all four components.
unsafe extern "system" fn read_pixels(
    x: GLint,
    y: GLint,
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    ty: GLenum,
    pixels: *mut c_void,
) {
    let read = originals().read_pixels;
    let components = match (format, ty) {
        (gl::BGRA, gl::UNSIGNED_BYTE | gl::UNSIGNED_INT_8_8_8_8_REV) => 4,
        (gl::RED, gl::UNSIGNED_BYTE) => 1,
        (gl::RG, gl::UNSIGNED_BYTE) => 2,
        _ => {
            read(x, y, width, height, format, ty, pixels);
            return;
        }
    };
    let mut buffer = vec![0u8; count(&[width, height, 4])];
    let out = buffer.as_mut_ptr().cast();
    read(x, y, width, height, gl::RGBA, gl::UNSIGNED_BYTE, out);
    let pixels: *mut u8 = pixels.cast();
    for (i, pixel) in buffer.chunks_exact(4).enumerate() {
        if components == 4 {
            let swapped = [pixel[2], pixel[1], pixel[0], pixel[3]];
            pixels.add(i * 4).cast::<[u8; 4]>().write_unaligned(swapped);
        } else {
            for component in 0..components {
                *pixels.add(i * components + component) = pixel[component];
            }
        }
    }
}

// === Shaders ===

/// What GLSL ES shaders need at the beginning. It has no default precision for
/// most things.
const HEAD: &str = "#version VERSION es
#extension GL_EXT_blend_func_extended : enable
#extension GL_EXT_clip_cull_distance : enable
#extension GL_EXT_conservative_depth : enable
#extension GL_EXT_texture_shadow_lod : enable
precision highp float;
precision highp int;
";
const SAMPLERS: &[&str] = &[
    "sampler2D",
    "sampler3D",
    "samplerCube",
    "sampler2DArray",
    "samplerCubeArray",
    "samplerBuffer",
    "sampler2DMS",
];
const SHADOW_SAMPLERS: &[&str] = &[
    "sampler2DShadow",
    "samplerCubeShadow",
    "sampler2DArrayShadow",
    "samplerCubeArrayShadow",
];
const IMAGES: &[&str] = &["image2D", "image3D", "imageCube", "image2DArray", "imageBuffer"];

/// Turn a shader for desktop OpenGL into one for OpenGL ES, if that's what is
/// used.
pub fn convert_shader(source: &str) -> std::borrow::Cow<'_, str> {
    if !is_es() {
        return source.into();
    }
    // Older versions don't have everything that Metal needs, but it's enough for
    // the compositor.
    static VERSION: OnceLock<GLint> = OnceLock::new();
    let version = *VERSION.get_or_init(|| {
        let mut minor = 0;
        // SAFETY: Shaders are only needed if there's a context.
        unsafe { gl::GetIntegerv(gl::MINOR_VERSION, &mut minor) };
        300 + minor.clamp(0, 2) * 10
    });
    let mut res = HEAD.replace("VERSION", &version.to_string());
    let mut add = |ty: &str| {
        res.push_str("precision highp ");
        res.push_str(ty);
        res.push_str(";\n");
    };
    let types = if version == 320 { SAMPLERS.len() } else { 4 };
    let images = if version == 320 { IMAGES } else { &[] };
    for ty in SAMPLERS[..types].iter().chain(images) {
        for prefix in ["", "i", "u"] {
            add(&format!("{prefix}{ty}"));
        }
    }
    if version == 320 {
        SHADOW_SAMPLERS.iter().for_each(|ty| add(ty));
    }
    for line in source.lines() {
        if !line.starts_with("#version") && !line.starts_with("#extension GL_ARB") {
            res.push_str(line);
            res.push('\n');
        }
    }
    res.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn colors() {
        assert_eq!(super::swap_bytes(0x11223344), 0x11443322);
    }
}
