/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Functions that the Objective-C side of Metal calls.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! All objects are represented by a number. 0 always means that creating
//! something failed, or that there is nothing.

use super::render::{RenderSettings, Renderer, SamplerSettings};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_animation::ca_eagl_layer::{present_pixels, present_texture};
use crate::frameworks::core_animation::recomposite_soon;
use crate::mem::{ConstPtr, ConstVoidPtr, Mem, MutPtr};
use crate::modern::report_missing;
use crate::objc::id;
use crate::window::{GLContext, GLVersion, Window};
use crate::gles::{es, present::FpsCounter};
use crate::Environment;
use touchHLE_gl_bindings::gl33core as gl;

pub struct State {
    context: GLContext,
    /// Whether the context for the user interface can use our textures
    is_shared: bool,
    renderer: Renderer,
    fps_counter: Option<FpsCounter>,
}

/// Call a function with the OpenGL context for Metal being current. Returns the
/// default value if Metal isn't available.
fn with_renderer<T: Default>(
    env: &mut Environment,
    function: impl FnOnce(&mut Renderer, &mut Mem) -> T,
) -> T {
    // Graphics drivers need a lot of stack space for compiling shaders, so none
    // of this can happen on the small stack of an emulated thread.
    struct Wrapper<T>(T);
    // SAFETY: It's still the same thread.
    unsafe impl<T> Send for Wrapper<T> {}
    impl<T> Wrapper<T> {
        fn into_inner(self) -> T {
            self.0
        }
    }
    let mut state = env.framework_state.modern.metal.take();
    let mem: *mut Mem = &mut *env.mem;
    let wrapper = Wrapper((&mut state, mem, function));
    let res = env.on_parent_stack_in_coroutine(move |window, options| {
        let (state, mem, function) = wrapper.into_inner();
        if state.is_none() {
            // The newer one is only needed for some things, like compute shaders.
            let create = |window: &mut Window, is_shared: bool| {
                if is_shared {
                    std::mem::drop(window.make_internal_gl_ctx_current());
                }
                window.set_share_with_current_context(is_shared);
                let context = if es::is_es() {
                    window.create_gl_context(GLVersion::GLES32)
                } else {
                    window
                        .create_gl_context(GLVersion::GL43Core)
                        .or_else(|_| window.create_gl_context(GLVersion::GL33Core))
                };
                window.set_share_with_current_context(false);
                context.map(|context| (context, is_shared))
            };
            // Some graphics drivers can't share between such different contexts.
            let created = create(window, true).or_else(|_| create(window, false));
            let (context, is_shared) = match created {
                Ok(created) => created,
                Err(e) => {
                    report_missing(format!(
                        "Metal needs OpenGL 3.3, but this computer's graphics driver doesn't \
                         support it ({e})"
                    ));
                    return T::default();
                }
            };
            let renderer = unsafe {
                window.make_gl_context_current(&context);
                es::load(window);
                let mut version = [0; 2];
                gl::GetIntegerv(gl::MAJOR_VERSION, &mut version[0]);
                gl::GetIntegerv(gl::MINOR_VERSION, &mut version[1]);
                if es::is_es() && version < [3, 2] {
                    report_missing(format!(
                        "Metal needs OpenGL ES 3.2, but this device only has {}.{}",
                        version[0], version[1]
                    ));
                    return T::default();
                }
                Renderer::new(RenderSettings {
                    samples: options.antialiasing,
                    upscales_textures: options.upscales_textures,
                    has_best_textures: options.has_best_textures,
                })
            };
            *state = Some(State {
                context,
                is_shared,
                renderer,
                fps_counter: None,
            });
        }
        let state = state.as_mut().unwrap();
        // SAFETY: Nothing else can access the memory in the meantime.
        let mem = unsafe {
            window.make_gl_context_current(&state.context);
            &mut *mem
        };
        function(&mut state.renderer, mem)
    });
    env.framework_state.modern.metal = state;
    res
}

fn read_words(mem: &Mem, words: ConstPtr<u32>, count: u32) -> Vec<u32> {
    mem.bytes_at(words.cast::<u8>(), count * 4)
        .chunks_exact(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
        .collect()
}
fn read_array<const N: usize>(mem: &Mem, words: ConstPtr<u32>) -> [u32; N] {
    read_words(mem, words, N as u32).try_into().unwrap()
}
/// Write a string that ends with a null byte. It's shortened if necessary.
fn write_string(mem: &mut Mem, out: MutPtr<u8>, size: u32, string: &str) {
    let bytes = &string.as_bytes()[..string.len().min(size as usize - 1)];
    let out = mem.bytes_at_mut(out, bytes.len() as u32 + 1);
    out[..bytes.len()].copy_from_slice(bytes);
    out[bytes.len()] = 0;
}

fn _ipm_available(env: &mut Environment) -> bool {
    with_renderer(env, |_, _| true)
}
fn _ipm_delete(env: &mut Environment, object: u32) {
    with_renderer(env, |renderer, _| unsafe { renderer.delete(object) })
}

/// `private` means that the app won't access the memory.
fn _ipm_buffer(env: &mut Environment, address: ConstVoidPtr, size: u32, private: bool) -> u32 {
    with_renderer(env, |renderer, _| unsafe {
        renderer.new_buffer(address.to_bits(), size, private)
    })
}

/// `settings`: type, format, width, height, depth, layers, levels, samples
fn _ipm_texture(env: &mut Environment, settings: ConstPtr<u32>) -> u32 {
    with_renderer(env, |renderer, mem| {
        let [kind, format, width, height, depth, layers, levels, samples] =
            read_array(mem, settings);
        unsafe {
            renderer.new_texture(kind, format, width, height, depth, layers, levels, samples)
        }
    })
}
/// Make something that shares its content with a texture. `settings`: type,
/// format, first level, levels, first layer, layers
fn _ipm_texture_view(env: &mut Environment, texture: u32, settings: ConstPtr<u32>) -> u32 {
    with_renderer(env, |renderer, mem| {
        let [kind, format, level, levels, layer, layers] = read_array(mem, settings);
        unsafe { renderer.new_texture_view(texture, kind, format, (level, levels), (layer, layers)) }
    })
}
/// `args`: level, layer, x, y, z, width, height, depth, bytes per row, bytes
/// per image
fn _ipm_upload(env: &mut Environment, texture: u32, args: ConstPtr<u32>, bytes: ConstVoidPtr) {
    with_renderer(env, |renderer, mem| {
        let [level, layer, x, y, z, width, height, depth, bytes_per_row, bytes_per_image] =
            read_array(mem, args);
        unsafe {
            renderer.upload(
                mem,
                texture,
                level,
                layer,
                [x, y, z],
                [width, height, depth],
                bytes.to_bits(),
                bytes_per_row,
                bytes_per_image,
            )
        }
    })
}
/// `args` are the same as for [_ipm_upload].
fn _ipm_download(env: &mut Environment, texture: u32, args: ConstPtr<u32>, bytes: MutPtr<u8>) {
    with_renderer(env, |renderer, mem| {
        let [level, layer, x, y, z, width, height, depth, bytes_per_row, bytes_per_image] =
            read_array(mem, args);
        for i in 0..depth {
            unsafe {
                renderer.download(
                    mem,
                    texture,
                    level,
                    layer + z + i,
                    [x, y, width, height],
                    bytes.to_bits() + i * bytes_per_image,
                    bytes_per_row,
                )
            }
        }
    })
}

/// `args` are the members of [SamplerSettings], in order.
fn _ipm_sampler(env: &mut Environment, args: ConstPtr<u32>) -> u32 {
    with_renderer(env, |renderer, mem| {
        let [min_filter, mag_filter, mip_filter, s, t, r, anisotropy, min_lod, max_lod, compare, border] =
            read_array(mem, args);
        let settings = SamplerSettings {
            min_filter,
            mag_filter,
            mip_filter,
            address_modes: [s, t, r],
            anisotropy,
            min_lod: f32::from_bits(min_lod),
            max_lod: f32::from_bits(max_lod),
            compare,
            border,
        };
        unsafe { renderer.new_sampler(&settings) }
    })
}

fn _ipm_library(
    env: &mut Environment,
    data: ConstPtr<u8>,
    size: u32,
    error: MutPtr<u8>,
    error_size: u32,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        let result = renderer.new_library(mem.bytes_at(data, size));
        result.unwrap_or_else(|e| {
            report_missing(format!("Metal shader library: {}", e));
            write_string(mem, error, error_size, &e);
            0
        })
    })
}
/// Compile source code. This is allowed to take some time.
fn _ipm_compile(
    env: &mut Environment,
    source: ConstPtr<u8>,
    error: MutPtr<u8>,
    error_size: u32,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        let source = String::from_utf8_lossy(mem.cstr_at(source)).into_owned();
        if let Ok(folder) = std::env::var("IPAIN_DUMP_SHADERS") {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            source.hash(&mut hasher);
            let _ = std::fs::write(format!("{folder}/{:x}.metal", hasher.finish()), &source);
        }
        renderer.compile_library(&source).unwrap_or_else(|e| {
            report_missing(format!("Metal shader source: {}", e));
            write_string(mem, error, error_size, &format!("program_source:{e}"));
            0
        })
    })
}
/// `values` consists of pairs of index and bits, and `names` of the names
/// for the ones after that.
fn _ipm_specialize(
    env: &mut Environment,
    library: u32,
    values: ConstPtr<u32>,
    count: u32,
    names: ConstPtr<u8>,
    named_values: ConstPtr<u32>,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        let mut constants = super::msl::FunctionConstants::default();
        for pair in read_words(mem, values, count * 2).chunks_exact(2) {
            constants.by_index.insert(pair[0], pair[1]);
        }
        // Names are separated by newlines.
        let names = String::from_utf8_lossy(mem.cstr_at(names)).into_owned();
        for (i, name) in names.lines().enumerate() {
            constants
                .by_name
                .insert(name.to_string(), mem.read(named_values + i as u32));
        }
        renderer.specialize_library(library, constants)
    })
}
/// Get the name of a function in a library. Returns its `MTLFunctionType`, or 0
/// if there are no more.
fn _ipm_function(
    env: &mut Environment,
    library: u32,
    index: u32,
    name: MutPtr<u8>,
    name_size: u32,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        match renderer.library_function(library, index as usize) {
            Some((string, kind)) => {
                write_string(mem, name, name_size, string);
                kind
            }
            None => 0,
        }
    })
}

fn _ipm_pipeline(
    env: &mut Environment,
    vertex: ConstPtr<u32>,
    fragment: ConstPtr<u32>,
    settings: ConstPtr<u32>,
    settings_count: u32,
    error: MutPtr<u8>,
    error_size: u32,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        let function = |mem: &Mem, ptr: ConstPtr<u32>| {
            let [library, index] = read_array(mem, ptr);
            (library, index as usize)
        };
        let vertex = function(mem, vertex);
        let fragment = (!fragment.is_null()).then(|| function(mem, fragment));
        let settings = read_words(mem, settings, settings_count);
        let result = unsafe { renderer.new_pipeline(vertex, fragment, &settings) };
        result.unwrap_or_else(|e| {
            report_missing(format!("Metal shader: {}", e));
            write_string(mem, error, error_size, &e);
            0
        })
    })
}

fn _ipm_compute_pipeline(
    env: &mut Environment,
    library: u32,
    index: u32,
    error: MutPtr<u8>,
    error_size: u32,
) -> u32 {
    with_renderer(env, |renderer, mem| {
        let result = renderer.new_compute_pipeline((library, index as usize));
        result.unwrap_or_else(|e| {
            report_missing(format!("Metal compute shader: {}", e));
            write_string(mem, error, error_size, &e);
            0
        })
    })
}

fn _ipm_depth_stencil(env: &mut Environment, settings: ConstPtr<u32>, count: u32) -> u32 {
    with_renderer(env, |renderer, mem| {
        renderer.new_depth_stencil(&read_words(mem, settings, count))
    })
}

/// Execute a list of commands, see [super::render::command].
fn _ipm_commit(env: &mut Environment, commands: ConstPtr<u32>, count: u32) {
    with_renderer(env, |renderer, mem| {
        let commands = read_words(mem, commands, count);
        unsafe { renderer.execute(mem, &commands) }
    })
}

/// Make a texture the content of a layer.
fn _ipm_present(env: &mut Environment, texture: u32, layer: id) {
    recomposite_soon(env);
    if env.options.print_fps {
        if let Some(state) = &mut env.framework_state.modern.metal {
            state
                .fps_counter
                .get_or_insert_with(FpsCounter::start)
                .count_frame(format_args!("Metal"));
        }
    }
    let state = env.framework_state.modern.metal.as_ref();
    if state.is_some_and(|state| state.is_shared) {
        let shared = with_renderer(env, |renderer, _| unsafe {
            renderer.share_for_presenting(texture)
        });
        if let Some(texture) = shared {
            present_texture(env, layer, texture);
            return;
        }
    }
    let result = with_renderer(env, |renderer, _| unsafe {
        renderer.read_for_presenting(texture)
    });
    if let Some((pixels, width, height)) = result {
        present_pixels(env, layer, pixels, width, height);
    }
}

/// Tell the user why an app might not work.
fn _ipm_missing(env: &mut Environment, what: ConstPtr<u8>) {
    let what = env.mem.cstr_at_utf8(what).unwrap_or_default().to_string();
    report_missing(format!("Metal: {}", what));
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_ipm_available()),
    export_c_func!(_ipm_delete(_)),
    export_c_func!(_ipm_buffer(_, _, _)),
    export_c_func!(_ipm_texture(_)),
    export_c_func!(_ipm_texture_view(_, _)),
    export_c_func!(_ipm_upload(_, _, _)),
    export_c_func!(_ipm_download(_, _, _)),
    export_c_func!(_ipm_sampler(_)),
    export_c_func!(_ipm_library(_, _, _, _)),
    export_c_func!(_ipm_compile(_, _, _)),
    export_c_func!(_ipm_specialize(_, _, _, _, _)),
    export_c_func!(_ipm_function(_, _, _, _)),
    export_c_func!(_ipm_pipeline(_, _, _, _, _, _)),
    export_c_func!(_ipm_compute_pipeline(_, _, _, _)),
    export_c_func!(_ipm_depth_stencil(_, _)),
    export_c_func!(_ipm_commit(_, _)),
    export_c_func!(_ipm_present(_, _)),
    export_c_func!(_ipm_missing(_)),
];
