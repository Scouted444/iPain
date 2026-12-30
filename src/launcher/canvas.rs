/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Drawing for the library window: rectangles, text and images.

use crate::font::{Font, TextAlignment, WrapMode};
use crate::image::Image;

pub type Color = (u8, u8, u8);

/// A color between two others
pub fn mix(from: Color, to: Color, amount: f32) -> Color {
    let channel =
        |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * amount) as u8;
    (
        channel(from.0, to.0),
        channel(from.1, to.1),
        channel(from.2, to.2),
    )
}

/// Position and size, before scaling for the display
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
    pub fn inset(&self, by: f32) -> Rect {
        Rect::new(
            self.x + by,
            self.y + by,
            self.width - by * 2.0,
            self.height - by * 2.0,
        )
    }
}

pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
    /// The text of different fonts isn't equally large at the same size.
    pub size_factor: f32,
}
impl Fonts {
    pub fn load() -> Fonts {
        // Look like other programs on Windows.
        if let Some(windows) = std::env::var_os("WINDIR") {
            let fonts = std::path::Path::new(&windows).join("Fonts");
            let read = |name| std::fs::read(fonts.join(name)).ok();
            if let (Some(regular), Some(bold)) = (read("segoeui.ttf"), read("seguisb.ttf")) {
                return Fonts {
                    regular: Font::from_vec(regular),
                    bold: Font::from_vec(bold),
                    size_factor: 1.33,
                };
            }
        }
        Fonts {
            regular: Font::sans_regular(),
            bold: Font::sans_bold(),
            size_factor: 1.0,
        }
    }
}

/// An image that has been scaled down to the size it's needed in.
pub struct Picture {
    size: usize,
    /// Red, green, blue and alpha, premultiplied
    pixels: Vec<[u8; 4]>,
}
impl Picture {
    /// Scale a square image. Every pixel is the average of an area.
    pub fn new(image: &Image, size: usize) -> Picture {
        let (width, height) = image.dimensions();
        let (width, height) = (width as usize, height as usize);
        let source = image.pixels();
        let mut pixels = Vec::with_capacity(size * size);
        if size > width || size > height {
            // There are no areas to average, so blend the nearest four pixels.
            let place = |i: usize, length: usize| {
                let place = (i as f32 + 0.5) * length as f32 / size as f32 - 0.5;
                let place = place.clamp(0.0, (length - 1) as f32);
                let first = place as usize;
                (first, (first + 1).min(length - 1), place.fract())
            };
            for y in 0..size {
                let (top, bottom, down) = place(y, height);
                for x in 0..size {
                    let (left, right, across) = place(x, width);
                    pixels.push(std::array::from_fn(|channel| {
                        let at = |x, y| f32::from(source[(y * width + x) * 4 + channel]);
                        let row = |y| at(left, y) + (at(right, y) - at(left, y)) * across;
                        (row(top) + (row(bottom) - row(top)) * down).round() as u8
                    }));
                }
            }
            return Picture { size, pixels };
        }
        for y in 0..size {
            for x in 0..size {
                let columns = x * width / size..((x + 1) * width).div_ceil(size).max(1);
                let rows = y * height / size..((y + 1) * height).div_ceil(size).max(1);
                let mut sums = [0u32; 4];
                let count = (columns.len() * rows.len()) as u32;
                for row in rows {
                    for column in columns.clone() {
                        let offset = (row * width + column) * 4;
                        for (sum, &value) in sums.iter_mut().zip(&source[offset..offset + 4]) {
                            *sum += u32::from(value);
                        }
                    }
                }
                pixels.push(sums.map(|sum| (sum / count) as u8));
            }
        }
        Picture { size, pixels }
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Pixels per unit
    pub scale: f32,
    /// How strong text is, for shadows
    pub text_strength: f32,
    /// Blue, green, red and an unused byte
    pub pixels: Vec<u8>,
}
impl Canvas {
    pub fn new(width: usize, height: usize, scale: f32) -> Canvas {
        Canvas {
            width,
            height,
            scale,
            text_strength: 1.0,
            pixels: vec![255; width * height * 4],
        }
    }
    /// Size in units
    pub fn size(&self) -> (f32, f32) {
        (
            self.width as f32 / self.scale,
            self.height as f32 / self.scale,
        )
    }

    pub fn blend(&mut self, x: i32, y: i32, color: Color, alpha: f32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let offset = (y as usize * self.width + x as usize) * 4;
        let pixel = &mut self.pixels[offset..offset + 3];
        for (out, new) in pixel.iter_mut().zip([color.2, color.1, color.0]) {
            *out = (f32::from(*out) + (f32::from(new) - f32::from(*out)) * alpha).round() as u8;
        }
    }

    fn set(&mut self, x: usize, y: usize, (r, g, b): Color) {
        let offset = (y * self.width + x) * 4;
        self.pixels[offset..offset + 3].copy_from_slice(&[b, g, r]);
    }
    /// Compute every pixel from its position in units.
    pub fn each_pixel(&mut self, color: impl Fn(f32, f32) -> Color) {
        let (width, height) = self.size();
        self.each_pixel_in(Rect::new(0.0, 0.0, width, height), color)
    }
    pub fn each_pixel_in(&mut self, rect: Rect, color: impl Fn(f32, f32) -> Color) {
        let scale = self.scale;
        let end = |at: f32, limit: usize| ((at * scale).round().max(0.0) as usize).min(limit);
        for y in end(rect.y, self.height)..end(rect.y + rect.height, self.height) {
            for x in end(rect.x, self.width)..end(rect.x + rect.width, self.width) {
                let color = color((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                self.set(x, y, color);
            }
        }
    }
    pub fn each_physical_pixel(&mut self, color: impl Fn(i32, i32) -> Color) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.set(x, y, color(x as i32, y as i32));
            }
        }
    }
    /// A round spot, which can be smaller than a pixel
    pub fn dot(&mut self, (x, y): (f32, f32), radius: f32, color: Color, alpha: f32) {
        let (x, y, radius) = (x * self.scale, y * self.scale, radius * self.scale);
        for py in (y - radius - 1.0).floor() as i32..(y + radius + 1.0).ceil() as i32 {
            for px in (x - radius - 1.0).floor() as i32..(x + radius + 1.0).ceil() as i32 {
                let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let covered = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                self.blend(px, py, color, covered * alpha);
            }
        }
    }
    /// Fill a part of a row of physical pixels.
    pub fn span(&mut self, y: i32, from: f32, to: f32, color: Color) {
        for x in from.floor() as i32..to.ceil() as i32 {
            let covered = (to.min(x as f32 + 1.0) - from.max(x as f32)).clamp(0.0, 1.0);
            self.blend(x, y, color, covered);
        }
    }
    /// Fill a rectangle with a color that gets stronger or weaker from the top
    /// to the bottom.
    pub fn fade(&mut self, rect: Rect, color: Color, top: f32, bottom: f32) {
        let scale = self.scale;
        let (y0, y1) = ((rect.y * scale).round(), ((rect.y + rect.height) * scale).round());
        for y in y0 as i32..y1 as i32 {
            let alpha = top + (bottom - top) * (y as f32 + 0.5 - y0) / (y1 - y0);
            for x in (rect.x * scale).round() as i32..((rect.x + rect.width) * scale).round() as i32 {
                self.blend(x, y, color, alpha);
            }
        }
    }
    /// Copy another canvas to this one.
    pub fn copy(&mut self, from: &Canvas, x: f32, y: f32) {
        let (x, y) = ((x * self.scale).round() as usize, (y * self.scale).round() as isize);
        let width = from.width.min(self.width.saturating_sub(x));
        for row in 0..from.height {
            // It can be partly outside when it's scrolled.
            let Some(line) = y.checked_add_unsigned(row).and_then(|y| usize::try_from(y).ok()) else {
                continue;
            };
            if line >= self.height {
                break;
            }
            let to = (line * self.width + x) * 4;
            let source = row * from.width * 4;
            self.pixels[to..to + width * 4]
                .copy_from_slice(&from.pixels[source..source + width * 4]);
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.fill_round(rect, 0.0, color, 1.0);
    }
    /// Fill a rectangle with round corners.
    pub fn fill_round(&mut self, rect: Rect, radius: f32, color: Color, alpha: f32) {
        self.gradient(rect, radius, color, color, alpha);
    }
    /// Fill a rectangle with round corners, from one color at the top to
    /// another one at the bottom.
    pub fn gradient(&mut self, rect: Rect, radius: f32, from: Color, to: Color, alpha: f32) {
        let scale = self.scale;
        // Straight edges should be sharp.
        let (x0, y0) = ((rect.x * scale).round(), (rect.y * scale).round());
        let x1 = ((rect.x + rect.width) * scale).round();
        let y1 = ((rect.y + rect.height) * scale).round();
        let radius = (radius * scale).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
        for y in y0.max(0.0) as i32..y1.min(self.height as f32) as i32 {
            let color = mix(from, to, (y as f32 + 0.5 - y0) / (y1 - y0));
            for x in x0.max(0.0) as i32..x1.min(self.width as f32) as i32 {
                let mut coverage = 1.0;
                if radius > 0.0 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let dx = (x0 + radius - px).max(px - (x1 - radius)).max(0.0);
                    let dy = (y0 + radius - py).max(py - (y1 - radius)).max(0.0);
                    if dx > 0.0 && dy > 0.0 {
                        coverage = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                    }
                }
                self.blend(x, y, color, coverage * alpha);
            }
        }
    }
    /// A filled rectangle with a border that's as thin as possible
    pub fn bordered(&mut self, rect: Rect, radius: f32, fill: Color, border: Color) {
        self.fill_round(rect, radius, border, 1.0);
        let line = self.hairline();
        self.fill_round(rect.inset(line), radius - line, fill, 1.0);
    }
    /// The thinnest line that's still sharp
    pub fn hairline(&self) -> f32 {
        self.scale.round().max(1.0) / self.scale
    }
    /// A soft shadow (or glow) around a rectangle with round corners
    pub fn shadow(&mut self, rect: Rect, radius: f32, blur: f32, color: Color, alpha: f32) {
        let scale = self.scale;
        let (half_x, half_y) = (rect.width * scale / 2.0, rect.height * scale / 2.0);
        let (center_x, center_y) = (rect.x * scale + half_x, rect.y * scale + half_y);
        let (radius, blur) = (radius * scale, blur * scale);
        let rows = (center_y - half_y - blur) as i32..=(center_y + half_y + blur) as i32;
        for y in rows {
            for x in (center_x - half_x - blur) as i32..=(center_x + half_x + blur) as i32 {
                let dx = (x as f32 + 0.5 - center_x).abs() - half_x + radius;
                let dy = (y as f32 + 0.5 - center_y).abs() - half_y + radius;
                let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let distance = outside + dx.max(dy).min(0.0) - radius;
                let strength = (0.5 - distance / (blur * 2.0)).clamp(0.0, 1.0);
                self.blend(
                    x,
                    y,
                    color,
                    strength * strength * (3.0 - 2.0 * strength) * alpha,
                );
            }
        }
    }

    pub fn picture(&mut self, picture: &Picture, x: f32, y: f32, alpha: f32) {
        let (x, y) = (
            (x * self.scale).round() as i32,
            (y * self.scale).round() as i32,
        );
        for (i, &[r, g, b, a]) in picture.pixels.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let undo = |channel: u8| (u32::from(channel) * 255 / u32::from(a)).min(255) as u8;
            self.blend(
                x + (i % picture.size) as i32,
                y + (i / picture.size) as i32,
                (undo(r), undo(g), undo(b)),
                f32::from(a) / 255.0 * alpha,
            );
        }
    }

    /// Width and height that text needs in a certain width
    pub fn measure(&self, font: &Font, size: f32, text: &str, width: f32) -> (f32, f32) {
        let wrap = Some((width * self.scale, WrapMode::Word));
        let (width, height) = font.calculate_text_size(size * self.scale, text, wrap);
        (width / self.scale, height / self.scale)
    }

    /// Draw text in at most `max_lines` lines. Returns how much vertical space
    /// it needs.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        font: &Font,
        size: f32,
        text: &str,
        (x, y): (f32, f32),
        width: f32,
        centered: bool,
        color: Color,
        max_lines: usize,
    ) -> f32 {
        let (scale, strength) = (self.scale, self.text_strength);
        let size = size * scale;
        let wrap = Some((width * scale, WrapMode::Word));
        // Shorten it if necessary.
        let mut text = text.to_string();
        let lines = font.break_lines(size, &text, wrap);
        if lines.len() > max_lines {
            let mut kept: Vec<String> = lines[..max_lines]
                .iter()
                .map(|(_, line)| line.to_string())
                .collect();
            let last = kept.last_mut().unwrap();
            last.push('…');
            while font.calculate_text_size(size, last, None).0 > width * scale && last.len() > 4 {
                last.pop();
                last.pop();
                last.push('…');
            }
            text = kept.join("\n");
        }
        let (_, height) = font.calculate_text_size(size, &text, wrap);
        let (x, alignment) = if centered {
            (x + width / 2.0, TextAlignment::Center)
        } else {
            (x, TextAlignment::Left)
        };
        // The clipping of draw() doesn't know about alignment, but the text is
        // already split into lines that fit.
        let mut top = (y * scale).round();
        let count = font.break_lines(size, &text, wrap).len().max(1) as f32;
        for (_, line) in font.break_lines(size, &text, wrap) {
            let alignment = match alignment {
                TextAlignment::Center => TextAlignment::Center,
                _ => TextAlignment::Left,
            };
            let origin = ((x * scale).round(), top);
            font.draw(size, line, origin, None, alignment, |glyph| {
                let (left, top) = glyph.origin();
                let (glyph_width, glyph_height) = glyph.dimensions();
                for row in 0..glyph_height {
                    for column in 0..glyph_width {
                        let coverage = glyph.pixel_at((column, row));
                        if coverage > 0.0 {
                            self.blend(
                                left as i32 + column,
                                top as i32 + row,
                                color,
                                // Makes thin text a bit easier to read.
                                coverage.min(1.0).powf(0.8) * strength,
                            );
                        }
                    }
                }
            });
            top += (height / count).ceil();
        }
        height / scale
    }
}
