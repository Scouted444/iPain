/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Formats of textures and vertices.
//!
//! Part of iPain, not of upstream touchHLE.

use touchHLE_gl_bindings::gl33core as gl;
use touchHLE_gl_bindings::gl33core::types::*;

type Decoder = fn(&[u8], usize, usize, &mut [u32]) -> Result<(), &'static str>;

#[derive(Clone, Copy)]
pub struct Format {
    pub internal: GLenum,
    pub format: GLenum,
    pub ty: GLenum,
    /// Per block, or per pixel if it's not compressed
    pub bytes: usize,
    pub block: (usize, usize),
    /// Turns compressed textures into BGRA.
    pub decoder: Option<Decoder>,
    /// The only channel is alpha.
    pub alpha_only: bool,
}
impl Format {
    pub fn is_srgb(&self) -> bool {
        self.internal == gl::SRGB8_ALPHA8
    }
    pub fn is_depth(&self) -> bool {
        matches!(self.format, gl::DEPTH_COMPONENT | gl::DEPTH_STENCIL)
    }
    pub fn has_stencil(&self) -> bool {
        self.format == gl::DEPTH_STENCIL
    }
    /// Decompress a texture.
    pub fn decode(
        &self,
        data: &[u8],
        width: usize,
        height: usize,
        pixels: &mut [u32],
    ) -> Result<(), &'static str> {
        self.decoder.ok_or("It isn't compressed")?(data, width, height, pixels)
    }
    pub fn is_integer(&self) -> bool {
        matches!(
            self.format,
            gl::RED_INTEGER | gl::RG_INTEGER | gl::RGBA_INTEGER
        )
    }
}

/// Get what OpenGL calls a certain `MTLPixelFormat`.
pub fn pixel_format(format: u32) -> Option<Format> {
    let plain = |internal, format, ty, bytes| {
        Some(Format {
            internal,
            format,
            ty,
            bytes,
            block: (1, 1),
            decoder: None,
            alpha_only: false,
        })
    };
    let compressed = |is_srgb, bytes, block, decoder: Decoder| {
        Some(Format {
            internal: if is_srgb { gl::SRGB8_ALPHA8 } else { gl::RGBA8 },
            format: gl::BGRA,
            ty: gl::UNSIGNED_BYTE,
            bytes,
            block,
            decoder: Some(decoder),
            alpha_only: false,
        })
    };
    use gl::*;
    use texture2ddecoder as decoder;
    match format {
        1 => plain(R8, RED, UNSIGNED_BYTE, 1).map(|format| Format {
            alpha_only: true,
            ..format
        }),
        10 | 11 => plain(R8, RED, UNSIGNED_BYTE, 1),
        12 => plain(R8_SNORM, RED, BYTE, 1),
        13 => plain(R8UI, RED_INTEGER, UNSIGNED_BYTE, 1),
        14 => plain(R8I, RED_INTEGER, BYTE, 1),
        20 => plain(R16, RED, UNSIGNED_SHORT, 2),
        22 => plain(R16_SNORM, RED, SHORT, 2),
        23 => plain(R16UI, RED_INTEGER, UNSIGNED_SHORT, 2),
        24 => plain(R16I, RED_INTEGER, SHORT, 2),
        25 => plain(R16F, RED, HALF_FLOAT, 2),
        30 | 31 => plain(RG8, RG, UNSIGNED_BYTE, 2),
        32 => plain(RG8_SNORM, RG, BYTE, 2),
        33 => plain(RG8UI, RG_INTEGER, UNSIGNED_BYTE, 2),
        34 => plain(RG8I, RG_INTEGER, BYTE, 2),
        // Desktop OpenGL only has this since version 4.1.
        40 if crate::gles::es::is_es() => plain(RGB565, RGB, UNSIGNED_SHORT_5_6_5, 2),
        40 => plain(RGB8, RGB, UNSIGNED_SHORT_5_6_5, 2),
        41 => plain(RGB5_A1, RGBA, UNSIGNED_SHORT_5_5_5_1, 2),
        42 => plain(RGBA4, RGBA, UNSIGNED_SHORT_4_4_4_4, 2),
        43 => plain(RGB5_A1, BGRA, UNSIGNED_SHORT_1_5_5_5_REV, 2),
        53 => plain(R32UI, RED_INTEGER, UNSIGNED_INT, 4),
        54 => plain(R32I, RED_INTEGER, INT, 4),
        55 => plain(R32F, RED, FLOAT, 4),
        60 => plain(RG16, RG, UNSIGNED_SHORT, 4),
        62 => plain(RG16_SNORM, RG, SHORT, 4),
        63 => plain(RG16UI, RG_INTEGER, UNSIGNED_SHORT, 4),
        64 => plain(RG16I, RG_INTEGER, SHORT, 4),
        65 => plain(RG16F, RG, HALF_FLOAT, 4),
        70 => plain(RGBA8, RGBA, UNSIGNED_BYTE, 4),
        71 => plain(SRGB8_ALPHA8, RGBA, UNSIGNED_BYTE, 4),
        72 => plain(RGBA8_SNORM, RGBA, BYTE, 4),
        73 => plain(RGBA8UI, RGBA_INTEGER, UNSIGNED_BYTE, 4),
        74 => plain(RGBA8I, RGBA_INTEGER, BYTE, 4),
        80 => plain(RGBA8, BGRA, UNSIGNED_BYTE, 4),
        81 => plain(SRGB8_ALPHA8, BGRA, UNSIGNED_BYTE, 4),
        90 => plain(RGB10_A2, RGBA, UNSIGNED_INT_2_10_10_10_REV, 4),
        92 => plain(R11F_G11F_B10F, RGB, UNSIGNED_INT_10F_11F_11F_REV, 4),
        93 => plain(RGB9_E5, RGB, UNSIGNED_INT_5_9_9_9_REV, 4),
        94 => plain(RGB10_A2, BGRA, UNSIGNED_INT_2_10_10_10_REV, 4),
        103 => plain(RG32UI, RG_INTEGER, UNSIGNED_INT, 8),
        104 => plain(RG32I, RG_INTEGER, INT, 8),
        105 => plain(RG32F, RG, FLOAT, 8),
        110 => plain(RGBA16, RGBA, UNSIGNED_SHORT, 8),
        112 => plain(RGBA16_SNORM, RGBA, SHORT, 8),
        113 => plain(RGBA16UI, RGBA_INTEGER, UNSIGNED_SHORT, 8),
        114 => plain(RGBA16I, RGBA_INTEGER, SHORT, 8),
        115 => plain(RGBA16F, RGBA, HALF_FLOAT, 8),
        123 => plain(RGBA32UI, RGBA_INTEGER, UNSIGNED_INT, 16),
        124 => plain(RGBA32I, RGBA_INTEGER, INT, 16),
        125 => plain(RGBA32F, RGBA, FLOAT, 16),
        130 | 131 => compressed(format == 131, 8, (4, 4), decoder::decode_bc1a),
        132 | 133 => compressed(format == 133, 16, (4, 4), decoder::decode_bc2),
        134 | 135 => compressed(format == 135, 16, (4, 4), decoder::decode_bc3),
        140 => compressed(false, 8, (4, 4), decoder::decode_bc4),
        142 => compressed(false, 16, (4, 4), decoder::decode_bc5),
        152 | 153 => compressed(format == 153, 16, (4, 4), decoder::decode_bc7),
        // PVRTC. There are versions with and without alpha.
        160 | 161 | 164 | 165 => {
            compressed(format & 1 == 1, 8, (8, 4), decoder::decode_pvrtc_2bpp)
        }
        162 | 163 | 166 | 167 => {
            compressed(format & 1 == 1, 8, (4, 4), decoder::decode_pvrtc_4bpp)
        }
        170 => compressed(false, 8, (4, 4), decoder::decode_eacr),
        174 => compressed(false, 16, (4, 4), decoder::decode_eacrg),
        178 | 179 => compressed(format == 179, 16, (4, 4), decoder::decode_etc2_rgba8),
        180 | 181 => compressed(format == 181, 8, (4, 4), decoder::decode_etc2_rgb),
        182 | 183 => compressed(format == 183, 8, (4, 4), decoder::decode_etc2_rgba1),
        // ASTC with sRGB, then the same without it
        186..=200 | 204..=218 => {
            let (is_srgb, index) = if format < 204 {
                (true, format - 186)
            } else {
                (false, format - 204)
            };
            let (block, decoder): (_, Decoder) = match index {
                0 => ((4, 4), decoder::decode_astc_4_4),
                1 => ((5, 4), decoder::decode_astc_5_4),
                2 => ((5, 5), decoder::decode_astc_5_5),
                3 => ((6, 5), decoder::decode_astc_6_5),
                4 => ((6, 6), decoder::decode_astc_6_6),
                6 => ((8, 5), decoder::decode_astc_8_5),
                7 => ((8, 6), decoder::decode_astc_8_6),
                8 => ((8, 8), decoder::decode_astc_8_8),
                9 => ((10, 5), decoder::decode_astc_10_5),
                10 => ((10, 6), decoder::decode_astc_10_6),
                11 => ((10, 8), decoder::decode_astc_10_8),
                12 => ((10, 10), decoder::decode_astc_10_10),
                13 => ((12, 10), decoder::decode_astc_12_10),
                14 => ((12, 12), decoder::decode_astc_12_12),
                _ => return None,
            };
            compressed(is_srgb, 16, block, decoder)
        }
        250 => plain(DEPTH_COMPONENT16, DEPTH_COMPONENT, UNSIGNED_SHORT, 2),
        252 => plain(DEPTH_COMPONENT32F, DEPTH_COMPONENT, FLOAT, 4),
        // OpenGL 3.3 has no textures with just a stencil.
        253 | 255 => plain(DEPTH24_STENCIL8, DEPTH_STENCIL, UNSIGNED_INT_24_8, 4),
        260 => plain(
            DEPTH32F_STENCIL8,
            DEPTH_STENCIL,
            FLOAT_32_UNSIGNED_INT_24_8_REV,
            8,
        ),
        _ => None,
    }
}

/// Number of components, their type, and whether they are from 0 to 1.
///
/// Takes a `MTLVertexFormat`.
pub fn vertex_format(format: u32) -> Option<(GLint, GLenum, bool)> {
    Some(match format {
        1..=3 => (format as GLint + 1, gl::UNSIGNED_BYTE, false),
        4..=6 => (format as GLint - 2, gl::BYTE, false),
        7..=9 => (format as GLint - 5, gl::UNSIGNED_BYTE, true),
        10..=12 => (format as GLint - 8, gl::BYTE, true),
        13..=15 => (format as GLint - 11, gl::UNSIGNED_SHORT, false),
        16..=18 => (format as GLint - 14, gl::SHORT, false),
        19..=21 => (format as GLint - 17, gl::UNSIGNED_SHORT, true),
        22..=24 => (format as GLint - 20, gl::SHORT, true),
        25..=27 => (format as GLint - 23, gl::HALF_FLOAT, false),
        28..=31 => (format as GLint - 27, gl::FLOAT, false),
        32..=35 => (format as GLint - 31, gl::INT, false),
        36..=39 => (format as GLint - 35, gl::UNSIGNED_INT, false),
        40 => (4, gl::INT_2_10_10_10_REV, true),
        41 => (4, gl::UNSIGNED_INT_2_10_10_10_REV, true),
        42 => (gl::BGRA as GLint, gl::UNSIGNED_BYTE, true),
        45 => (1, gl::UNSIGNED_BYTE, false),
        46 => (1, gl::BYTE, false),
        47 => (1, gl::UNSIGNED_BYTE, true),
        48 => (1, gl::BYTE, true),
        49 => (1, gl::UNSIGNED_SHORT, false),
        50 => (1, gl::SHORT, false),
        51 => (1, gl::UNSIGNED_SHORT, true),
        52 => (1, gl::SHORT, true),
        53 => (1, gl::HALF_FLOAT, false),
        _ => return None,
    })
}
