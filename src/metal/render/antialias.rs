/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Smooth edges for apps that don't ask for them.
//!
//! Render passes of such apps get multisampled buffers instead of the textures
//! that the app has chosen. When a pass ends, the result is put in the textures.

use super::*;

/// Something that's used instead of a texture
struct Buffer {
    renderbuffer: GLuint,
    internal: GLenum,
    size: (u32, u32),
    /// The texture with the same content, and which version of it that is, see
    /// [Renderer::written]
    holds: (u32, u64),
    /// The texture itself, which can be a view of the one above
    texture: u32,
    is_used: bool,
    /// The texture doesn't have the content yet.
    is_ahead: bool,
    last_pass: u64,
}

#[derive(Default)]
pub(super) struct Antialiasing {
    buffers: Vec<Buffer>,
    passes: u64,
}

impl Renderer {
    /// Decide whether a render pass gets smooth edges. `color` and `depth` are
    /// its textures.
    pub(super) fn can_be_smooth(&self, color: &[(u32, u32)], depth: u32) -> bool {
        // More than one means that it isn't really about colors.
        let &[(id, level)] = color else {
            return false;
        };
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return false;
        };
        let size = (texture.width, texture.height);
        let fits = match self.objects.get(&depth) {
            Some(Object::Texture(depth)) => {
                depth.target == gl::TEXTURE_2D && (depth.width, depth.height) == size
            }
            // Without depth, it could be an effect on the whole image.
            _ => self.presented.contains(&texture.root),
        };
        self.settings.samples > 1
            && level == 0
            && fits
            && texture.target == gl::TEXTURE_2D
            && !texture.format.is_integer()
            && size.0.min(size.1) >= 320
    }

    /// Attach a multisampled buffer to the framebuffer for drawing.
    pub(super) unsafe fn attach_smooth(&mut self, attachment: GLenum, id: u32, needs_content: bool) {
        let Some(Object::Texture(texture)) = self.objects.get(&id) else {
            return;
        };
        let (root, gl_texture) = (texture.root, texture.gl_texture);
        let (internal, size) = (texture.format.internal, (texture.width, texture.height));
        let content = (root, self.version_of(root));
        let pass = self.antialiasing.passes;
        let fits = |buffer: &Buffer| {
            !buffer.is_used && buffer.internal == internal && buffer.size == size
        };
        let buffers = &self.antialiasing.buffers;
        let found = buffers
            .iter()
            .position(|buffer| fits(buffer) && buffer.holds.0 == root)
            .or_else(|| {
                // Not one that will be needed for another texture soon
                buffers
                    .iter()
                    .position(|buffer| fits(buffer) && buffer.last_pass + 16 < pass)
            });
        let index = match found {
            Some(index) => index,
            None => {
                let mut renderbuffer = 0;
                gl::GenRenderbuffers(1, &mut renderbuffer);
                gl::BindRenderbuffer(gl::RENDERBUFFER, renderbuffer);
                gl::RenderbufferStorageMultisample(
                    gl::RENDERBUFFER,
                    self.settings.samples as GLsizei,
                    internal,
                    size.0 as GLsizei,
                    size.1 as GLsizei,
                );
                self.antialiasing.buffers.push(Buffer {
                    renderbuffer,
                    internal,
                    size,
                    holds: (0, 0),
                    texture: 0,
                    is_used: false,
                    is_ahead: false,
                    last_pass: 0,
                });
                self.antialiasing.buffers.len() - 1
            }
        };
        if self.antialiasing.buffers[index].holds.0 != root {
            self.settle(index);
        }
        let buffer = &mut self.antialiasing.buffers[index];
        buffer.is_used = true;
        buffer.last_pass = pass;
        let renderbuffer = buffer.renderbuffer;
        if needs_content && buffer.holds != content {
            let attachment = attachment_of(internal, attachment);
            gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.other_framebuffers[2]);
            gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, self.other_framebuffers[3]);
            attach_texture(gl::READ_FRAMEBUFFER, attachment, gl_texture);
            attach_renderbuffer(gl::DRAW_FRAMEBUFFER, attachment, renderbuffer);
            copy(attachment, size);
            detach(attachment);
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.draw_framebuffer);
        }
        attach_renderbuffer(gl::FRAMEBUFFER, attachment, renderbuffer);
        let buffer = &mut self.antialiasing.buffers[index];
        buffer.holds = (root, content.1);
        buffer.texture = id;
    }

    /// The pass is over, so give the textures what has been drawn.
    pub(super) unsafe fn finish_smooth(&mut self) {
        self.antialiasing.passes += 1;
        for index in 0..self.antialiasing.buffers.len() {
            let buffer = &mut self.antialiasing.buffers[index];
            if !std::mem::take(&mut buffer.is_used) {
                continue;
            }
            // begin_render() has already counted this pass.
            buffer.holds.1 = self.written.get(&buffer.holds.0).copied().unwrap_or(0);
            buffer.is_ahead = true;
            // Apps rarely need the depth afterwards.
            if !is_depth(buffer.internal) {
                self.settle(index);
            }
        }
        // For example if the app has changed the resolution
        let passes = self.antialiasing.passes;
        self.antialiasing.buffers.retain(|buffer| {
            let is_needed = buffer.is_ahead || buffer.last_pass + 600 > passes;
            if !is_needed {
                gl::DeleteRenderbuffers(1, &buffer.renderbuffer);
            }
            is_needed
        });
    }

    /// Copy what's in a buffer to the texture, if that hasn't happened yet.
    unsafe fn settle(&mut self, index: usize) {
        let buffer = &mut self.antialiasing.buffers[index];
        if !std::mem::take(&mut buffer.is_ahead) {
            return;
        }
        let (root, written) = buffer.holds;
        if self.version_of(root) != written {
            return;
        }
        let buffer = &self.antialiasing.buffers[index];
        let Some(Object::Texture(texture)) = self.objects.get(&buffer.texture) else {
            return;
        };
        let attachment = attachment_of(buffer.internal, gl::COLOR_ATTACHMENT0);
        gl::BindFramebuffer(gl::READ_FRAMEBUFFER, self.other_framebuffers[3]);
        gl::BindFramebuffer(gl::DRAW_FRAMEBUFFER, self.other_framebuffers[2]);
        attach_renderbuffer(gl::READ_FRAMEBUFFER, attachment, buffer.renderbuffer);
        attach_texture(gl::DRAW_FRAMEBUFFER, attachment, texture.gl_texture);
        copy(attachment, buffer.size);
        detach(attachment);
        gl::BindFramebuffer(gl::FRAMEBUFFER, self.draw_framebuffer);
    }

    pub(super) unsafe fn settle_everything(&mut self) {
        for index in 0..self.antialiasing.buffers.len() {
            self.settle(index);
        }
    }

    /// Make sure that a texture has its latest content, before something reads
    /// it.
    pub(super) unsafe fn settle_texture(&mut self, root: u32) {
        for index in 0..self.antialiasing.buffers.len() {
            let buffer = &self.antialiasing.buffers[index];
            if buffer.is_ahead && buffer.holds.0 == root {
                let had_scissor = gl::IsEnabled(gl::SCISSOR_TEST) != 0;
                gl::Disable(gl::SCISSOR_TEST);
                self.settle(index);
                if had_scissor {
                    gl::Enable(gl::SCISSOR_TEST);
                }
            }
        }
    }
}

fn is_depth(internal: GLenum) -> bool {
    matches!(
        internal,
        gl::DEPTH_COMPONENT16
            | gl::DEPTH_COMPONENT24
            | gl::DEPTH_COMPONENT32F
            | gl::DEPTH24_STENCIL8
            | gl::DEPTH32F_STENCIL8
    )
}
fn attachment_of(internal: GLenum, color: GLenum) -> GLenum {
    match internal {
        gl::DEPTH24_STENCIL8 | gl::DEPTH32F_STENCIL8 => gl::DEPTH_STENCIL_ATTACHMENT,
        _ if is_depth(internal) => gl::DEPTH_ATTACHMENT,
        _ => color,
    }
}
unsafe fn attach_texture(target: GLenum, attachment: GLenum, texture: GLuint) {
    gl::FramebufferTexture2D(target, attachment, gl::TEXTURE_2D, texture, 0);
}
unsafe fn attach_renderbuffer(target: GLenum, attachment: GLenum, renderbuffer: GLuint) {
    gl::FramebufferRenderbuffer(target, attachment, gl::RENDERBUFFER, renderbuffer);
}
/// These framebuffers are for all formats, so nothing can stay attached.
unsafe fn detach(attachment: GLenum) {
    for target in [gl::READ_FRAMEBUFFER, gl::DRAW_FRAMEBUFFER] {
        attach_renderbuffer(target, attachment, 0);
    }
}
unsafe fn copy(attachment: GLenum, size: (u32, u32)) {
    let mask = match attachment {
        gl::DEPTH_STENCIL_ATTACHMENT => gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT,
        gl::DEPTH_ATTACHMENT => gl::DEPTH_BUFFER_BIT,
        _ => gl::COLOR_BUFFER_BIT,
    };
    let (width, height) = (size.0 as GLint, size.1 as GLint);
    gl::BlitFramebuffer(0, 0, width, height, 0, 0, width, height, mask, gl::NEAREST);
}
