/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Larger versions of textures, so that they're still sharp on screens with
//! more pixels than an iPhone.
//!
//! This is for pictures made of areas with a single color, like icons, letters
//! and cartoon characters. The edges between areas are made as sharp as the
//! larger size permits. Everything else, like photos and tables of numbers for
//! shaders, stays the way it is.

use super::*;

/// Textures that are larger than this are sharp enough.
const MAX_SIZE: u32 = 2048;
/// How much memory all of them can use, and with the best picture
const MAX_BYTES: [usize; 2] = [512 << 20, 1 << 30];
/// Larger ones only get twice as large instead of four times.
const MAX_SIZE_FOR_4: [u32; 2] = [512, 1024];
/// How many pixels are processed per frame at most, so games don't stutter
const PIXELS_PER_FRAME: u32 = 4 << 20;
/// Textures that change more often than this aren't pictures.
const MAX_CHANGES: u32 = 6;

const VERTEX_SHADER: &str = "
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
";
const FRAGMENT_SHADER: &str = "
uniform sampler2D source;
uniform float factor;
uniform ivec2 repeats;
uniform bool is_premultiplied;
uniform float gamma;
out vec4 color;

vec4 get(ivec2 at) {
    ivec2 size = textureSize(source, 0);
    ivec2 wrapped = (at % size + size) % size;
    at = clamp(at, ivec2(0), size - 1);
    at = ivec2(repeats.x != 0 ? wrapped.x : at.x, repeats.y != 0 ? wrapped.y : at.y);
    vec4 res = texelFetch(source, at, 0);
    return vec4(pow(res.rgb, vec3(1.0 / gamma)), res.a);
}
// The filter by Mitchell and Netravali
vec4 weights(float x) {
    vec4 d = vec4(1.0 + x, x, 1.0 - x, 2.0 - x);
    vec4 near = ((7.0 * d - 12.0) * d * d + 16.0 / 3.0) / 6.0;
    vec4 far = (((-7.0 / 3.0 * d + 12.0) * d - 20.0) * d + 32.0 / 3.0) / 6.0;
    return vec4(far.x, near.y, near.z, far.w);
}
void main() {
    vec2 position = gl_FragCoord.xy / factor - 0.5;
    ivec2 base = ivec2(floor(position));
    vec4 horizontal = weights(fract(position.x));
    vec4 vertical = weights(fract(position.y));
    vec4 sum = vec4(0.0), plain = vec4(0.0);
    // The range of colors nearby, and in a larger area. The color of what's
    // transparent can be anything, so it doesn't count.
    vec4 low = vec4(9.0), high = vec4(-9.0), wide_low = vec4(9.0), wide_high = vec4(-9.0);
    for (int y = -2; y < 4; y++) {
        for (int x = -2; x < 4; x++) {
            vec4 pixel = get(base + ivec2(x, y));
            float alpha = is_premultiplied ? 1.0 : pixel.a;
            bool is_visible = alpha > 0.02;
            vec4 lower = vec4(is_visible ? pixel.rgb : vec3(9.0), pixel.a);
            vec4 upper = vec4(is_visible ? pixel.rgb : vec3(-9.0), pixel.a);
            wide_low = min(wide_low, lower);
            wide_high = max(wide_high, upper);
            if (x >= -1 && x <= 2 && y >= -1 && y <= 2) {
                float weight = horizontal[x + 1] * vertical[y + 1];
                plain += pixel * weight;
                sum += vec4(pixel.rgb * alpha, pixel.a) * weight;
                low = min(low, lower);
                high = max(high, upper);
            }
        }
    }
    vec4 smooth_color = plain;
    if (!is_premultiplied && sum.a > 0.02) {
        smooth_color = vec4(sum.rgb / sum.a, sum.a);
    }
    vec4 range = max(high - low, 0.0), wide_range = max(wide_high - wide_low, 0.0001);
    vec4 along = clamp((smooth_color - low) / max(range, 0.0001), 0.0, 1.0);
    vec4 steep = clamp((along - 0.5) * factor * 0.75 + 0.5, 0.0, 1.0);
    steep = mix(steep, steep * steep * (3.0 - 2.0 * steep), 0.5);
    // If the range is wider further away, this isn't an edge, but a gradient or
    // a soft shadow.
    vec4 amount = clamp((range - 0.02) / 0.08, 0.0, 1.0)
        * clamp((range / wide_range - 0.7) / 0.25, 0.0, 1.0);
    vec4 res = low + range * mix(along, steep, amount);
    res = clamp(mix(smooth_color, res, step(0.0001, range)), 0.0, 1.0);
    color = vec4(pow(res.rgb, vec3(gamma)), res.a);
}
";

pub(super) enum Version {
    /// It has been used, but nothing has been done yet.
    Waiting { repeats: [bool; 2] },
    Made {
        gl_texture: GLuint,
        bytes: usize,
        /// Which content of the original this was made from
        written: u64,
    },
    /// The original is better.
    Unsuitable { written: u64 },
}

#[derive(Default)]
pub(super) struct Upscaler {
    program: GLuint,
    versions: HashMap<u32, (Version, u32)>,
    waiting: Vec<u32>,
    bytes: usize,
}

/// Is it made of areas with the same color? The second result is whether the
/// colors have been multiplied with alpha.
fn examine(pixels: &[u8], width: usize) -> Option<bool> {
    let pixel = |x: usize, y: usize| -> [u8; 4] {
        let at = (y * width + x) * 4;
        pixels[at..at + 4].try_into().unwrap()
    };
    let height = pixels.len() / 4 / width;
    let (mut pairs, mut same, mut edges) = (0u32, 0u32, 0u32);
    let (mut translucent, mut too_bright) = (0u32, 0u32);
    for y in 0..height {
        for x in 0..width {
            let color = pixel(x, y);
            if matches!(color[3], 8..=247) {
                translucent += 1;
                too_bright += u32::from(color[..3].iter().any(|&c| c > color[3] + 4));
            }
            for (x, y) in [(x + 1, y), (x, y + 1)] {
                if x == width || y == height {
                    continue;
                }
                let other = pixel(x, y);
                if color[3] < 8 && other[3] < 8 {
                    continue;
                }
                pairs += 1;
                let difference = (0..4).map(|i| color[i].abs_diff(other[i])).max().unwrap();
                same += u32::from(difference <= 5);
                edges += u32::from(difference >= 24);
            }
        }
    }
    let is_flat = pairs != 0 && edges != 0 && same as f32 / pairs as f32 >= 0.6;
    is_flat.then_some(translucent != 0 && too_bright == 0)
}

impl Renderer {
    /// Get the texture to use instead of this one, if there is one already.
    pub(super) fn find_upscaled(&self, id: u32, root: u32) -> Option<GLuint> {
        match self.upscaler.versions.get(&id) {
            Some(&(
                Version::Made {
                    gl_texture, written, ..
                },
                _,
            )) if written == self.version_of(root) => Some(gl_texture),
            _ => None,
        }
    }

    /// Tell that a texture is going to be drawn. `repeats` tells what's beyond
    /// the edges.
    pub(super) fn request_upscaled(&mut self, id: u32, repeats: [bool; 2]) {
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return;
        };
        let written = self.version_of(texture.root);
        let changes = match self.upscaler.versions.get(&id) {
            Some((Version::Waiting { .. }, _)) => return,
            Some((Version::Unsuitable { written: when }, _)) if *when == u64::MAX => return,
            Some((
                Version::Unsuitable { written: when } | Version::Made { written: when, .. },
                changes,
            )) => {
                if *when == written {
                    return;
                }
                changes + 1
            }
            None => 0,
        };
        let (width, height) = (texture.width, texture.height);
        let (short, long) = (width.min(height), width.max(height));
        let can_be_picture = changes <= MAX_CHANGES
            && texture.target == gl::TEXTURE_2D
            && matches!(texture.format.internal, gl::RGBA8 | gl::SRGB8_ALPHA8)
            && !self.rendered.contains(&texture.root)
            && short >= 8
            && long <= MAX_SIZE
            // Those are usually tables.
            && long <= short * 12;
        self.forget_upscaled(id);
        let version = if can_be_picture {
            self.upscaler.waiting.push(id);
            Version::Waiting { repeats }
        } else {
            Version::Unsuitable { written: u64::MAX }
        };
        self.upscaler.versions.insert(id, (version, changes));
    }

    pub(super) fn forget_upscaled(&mut self, id: u32) {
        let old = self.upscaler.versions.remove(&id);
        if let Some((Version::Made { gl_texture, bytes, .. }, _)) = old {
            self.upscaler.bytes -= bytes;
            unsafe { gl::DeleteTextures(1, &gl_texture) };
        }
    }

    /// Make what [Self::upscaled] has been asked for. This can't be done in a
    /// render pass.
    pub(super) unsafe fn make_upscaled(&mut self) {
        let mut pixels = 0;
        while let Some(&id) = self.upscaler.waiting.last() {
            if pixels > PIXELS_PER_FRAME {
                return;
            }
            self.upscaler.waiting.pop();
            let Some(&(Version::Waiting { repeats }, changes)) = self.upscaler.versions.get(&id)
            else {
                continue;
            };
            let Some(Object::Texture(texture)) = self.objects.get(&id) else {
                self.upscaler.versions.remove(&id);
                continue;
            };
            pixels += texture.width * texture.height;
            let written = self.version_of(texture.root);
            let version = match self.upscale(texture, repeats) {
                Some((gl_texture, bytes)) => {
                    self.upscaler.bytes += bytes;
                    Version::Made {
                        gl_texture,
                        bytes,
                        written,
                    }
                }
                None => Version::Unsuitable { written },
            };
            self.upscaler.versions.insert(id, (version, changes));
        }
    }

    unsafe fn upscale(&self, texture: &Texture, repeats: [bool; 2]) -> Option<(GLuint, usize)> {
        let (width, height) = (texture.width, texture.height);
        let quality = usize::from(self.settings.has_best_textures);
        let factor = if width.max(height) <= MAX_SIZE_FOR_4[quality] { 4 } else { 2 };
        let (new_width, new_height) = (width * factor, height * factor);
        // The smaller versions add a third.
        let bytes = new_width as usize * new_height as usize * 16 / 3;
        if self.upscaler.bytes + bytes > MAX_BYTES[quality] {
            return None;
        }
        let format = (gl::RGBA, gl::UNSIGNED_BYTE, 4);
        let pixels = self.read(texture, 0, 0, [0, 0, width, height], format);
        let is_premultiplied = examine(&pixels, width as usize)?;

        let mut gl_texture = 0;
        gl::GenTextures(1, &mut gl_texture);
        gl::ActiveTexture(gl::TEXTURE0);
        gl::BindTexture(gl::TEXTURE_2D, gl_texture);
        // Down to half the size of the original, or all of them if the original
        // has them too
        let levels = if texture.levels > 1 {
            texture.levels as GLint + factor.ilog2() as GLint
        } else {
            factor.ilog2() as GLint + 1
        };
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAX_LEVEL, levels - 1);
        gl::TexImage2D(
            gl::TEXTURE_2D,
            0,
            texture.format.internal as GLint,
            new_width as GLsizei,
            new_height as GLsizei,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            std::ptr::null(),
        );
        gl::BindFramebuffer(gl::FRAMEBUFFER, self.other_framebuffers[1]);
        gl::FramebufferTexture2D(
            gl::FRAMEBUFFER,
            gl::COLOR_ATTACHMENT0,
            gl::TEXTURE_2D,
            gl_texture,
            0,
        );
        if gl::CheckFramebufferStatus(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
            gl::DeleteTextures(1, &gl_texture);
            return None;
        }

        gl::BindTexture(gl::TEXTURE_2D, texture.gl_texture);
        gl::BindSampler(0, self.fetch_sampler);
        let program = self.upscaler.program;
        gl::UseProgram(program);
        let location = |name: &std::ffi::CStr| gl::GetUniformLocation(program, name.as_ptr());
        gl::Uniform1i(location(c"source"), 0);
        gl::Uniform1f(location(c"factor"), factor as f32);
        gl::Uniform2i(
            location(c"repeats"),
            repeats[0].into(),
            repeats[1].into(),
        );
        gl::Uniform1i(location(c"is_premultiplied"), is_premultiplied.into());
        let gamma = if texture.format.is_srgb() { 2.2 } else { 1.0 };
        gl::Uniform1f(location(c"gamma"), gamma);
        self.draw_everywhere((new_width, new_height));

        gl::BindTexture(gl::TEXTURE_2D, gl_texture);
        gl::GenerateMipmap(gl::TEXTURE_2D);
        Some((gl_texture, bytes))
    }

    /// Draw on the whole framebuffer with the current program.
    unsafe fn draw_everywhere(&self, (width, height): (u32, u32)) {
        for capability in [
            gl::SCISSOR_TEST,
            gl::DEPTH_TEST,
            gl::STENCIL_TEST,
            gl::BLEND,
            gl::CULL_FACE,
            gl::SAMPLE_ALPHA_TO_COVERAGE,
        ] {
            gl::Disable(capability);
        }
        gl::ColorMask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
        gl::PolygonMode(gl::FRONT_AND_BACK, gl::FILL);
        for index in 0..16 {
            gl::DisableVertexAttribArray(index);
        }
        gl::Viewport(0, 0, width as GLsizei, height as GLsizei);
        gl::DrawArrays(gl::TRIANGLES, 0, 3);
    }

    pub(super) unsafe fn set_up_upscaler(&mut self) {
        let compile = |stage, source: &str| {
            Self::compile(stage, &format!("{}{source}", translate::GLSL_HEADER))
        };
        let program = compile(gl::VERTEX_SHADER, VERTEX_SHADER).and_then(|vertex| {
            let fragment = compile(gl::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
            let program = gl::CreateProgram();
            for shader in [vertex, fragment] {
                gl::AttachShader(program, shader);
            }
            gl::LinkProgram(program);
            for shader in [vertex, fragment] {
                gl::DeleteShader(shader);
            }
            let mut status = 0;
            gl::GetProgramiv(program, gl::LINK_STATUS, &mut status);
            if status == 0 {
                return Err("the program can't be linked".to_string());
            }
            Ok(program)
        });
        match program {
            Ok(program) => self.upscaler.program = program,
            Err(e) => {
                log!("Warning: textures can't be upscaled: {}", e);
                self.settings.upscales_textures = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::examine;

    fn picture(color: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..1024).flat_map(|i| color(i % 32, i / 32)).collect()
    }

    #[test]
    fn suitable_textures() {
        // A disc, a gradient, noise, and nothing at all
        let disc = |x: usize, y: usize| (x as i32 - 16).pow(2) + (y as i32 - 16).pow(2) < 100;
        let icon = picture(|x, y| if disc(x, y) { [250, 90, 10, 255] } else { [0; 4] });
        assert_eq!(examine(&icon, 32), Some(false));
        let gradient = picture(|x, y| [x as u8 * 8, y as u8 * 8, 0, 255]);
        assert_eq!(examine(&gradient, 32), None);
        let noise = picture(|x, y| [(x * 97 + y * 57) as u8, (x * y * 31) as u8, 9, 255]);
        assert_eq!(examine(&noise, 32), None);
        assert_eq!(examine(&picture(|_, _| [255; 4]), 32), None);
    }

    #[test]
    fn premultiplied() {
        let edge = |bright: u8| {
            picture(move |x, _| match x {
                0..16 => [255; 4],
                16 => [bright, bright, bright, 100],
                _ => [0; 4],
            })
        };
        assert_eq!(examine(&edge(100), 32), Some(true));
        assert_eq!(examine(&edge(255), 32), Some(false));
    }
}
