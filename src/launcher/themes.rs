/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! How the library window looks.

use super::canvas::{mix, Canvas, Color, Rect};
use crate::paths;

/// What's behind the icons
#[derive(Clone, Copy, PartialEq)]
pub enum Background {
    /// Large round squares, like in iPain's first icon
    Squares,
    /// Dark cloth
    Linen,
    /// A bookcase. The icons stand on shelves.
    Wood,
    /// Light behind glass
    Glow,
    /// Pine trees in the evening
    Forest,
    Flat,
    /// Black and white pixels
    Dots,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Buttons {
    /// Round, with light from above
    Glossy,
    /// With a sharp reflection in the middle
    Glass,
    Flat,
    /// Black lines on white
    Outline,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Labels {
    /// Text with a shadow in this color
    Shadow(Color),
    Plain,
    /// Text in a box
    Box(Color),
}

pub struct Theme {
    pub name: &'static str,
    pub background: Background,
    pub top: Color,
    pub bottom: Color,
    pub label: Color,
    pub labels: Labels,
    /// Whether icons have a shadow
    pub has_shadows: bool,
    /// Around the selected icon
    pub selection: Color,

    pub bar_top: Color,
    pub bar_bottom: Color,
    pub bar_line: Color,
    pub bar_text: Color,
    pub bar_text_shadow: Option<Color>,
    pub bar_button: Color,

    pub buttons: Buttons,
    pub play: Color,
    pub stop: Color,
    pub other: Color,

    pub sheet: Color,
    pub sheet_stripe: Option<Color>,
    pub sheet_title: Color,
    pub sheet_text: Color,
    /// Boxes on the sheet
    pub group: Color,
    pub group_line: Color,
    pub group_text: Color,
    pub group_value: Color,
}

const WHITE: Color = (255, 255, 255);
const BLACK: Color = (0, 0, 0);

pub const THEMES: &[Theme] = &[
    // The home screen has the blue of the phone in iPain's first icon, and the
    // bar and the sheet look like the ones that apps had in the time of such
    // phones.
    Theme {
        name: "Classic",
        background: Background::Squares,
        top: (58, 116, 189),
        bottom: (22, 52, 104),
        label: WHITE,
        labels: Labels::Shadow((13, 32, 68)),
        has_shadows: true,
        selection: WHITE,
        bar_top: (178, 191, 208),
        bar_bottom: (108, 131, 161),
        bar_line: (43, 57, 78),
        bar_text: WHITE,
        bar_text_shadow: Some((62, 80, 108)),
        bar_button: (84, 111, 148),
        buttons: Buttons::Glossy,
        play: (66, 145, 46),
        stop: (178, 44, 32),
        other: (138, 146, 158),
        sheet: (203, 210, 219),
        sheet_stripe: Some((197, 204, 214)),
        sheet_title: (20, 22, 26),
        sheet_text: (64, 76, 98),
        group: (251, 252, 253),
        group_line: (171, 175, 181),
        group_text: (20, 22, 26),
        group_value: (50, 79, 133),
    },
    Theme {
        name: "Linen",
        background: Background::Linen,
        top: (74, 76, 82),
        bottom: (50, 51, 56),
        label: WHITE,
        labels: Labels::Shadow((12, 12, 14)),
        has_shadows: true,
        selection: (228, 232, 238),
        bar_top: (72, 74, 79),
        bar_bottom: (22, 23, 26),
        bar_line: (4, 4, 5),
        bar_text: (238, 239, 241),
        bar_text_shadow: Some(BLACK),
        bar_button: (52, 54, 59),
        buttons: Buttons::Glossy,
        play: (58, 128, 58),
        stop: (166, 40, 30),
        other: (116, 119, 126),
        sheet: (226, 227, 229),
        sheet_stripe: None,
        sheet_title: (24, 24, 27),
        sheet_text: (86, 88, 95),
        group: WHITE,
        group_line: (184, 185, 189),
        group_text: (24, 24, 27),
        group_value: (104, 106, 114),
    },
    Theme {
        name: "Bookcase",
        background: Background::Wood,
        top: (190, 137, 82),
        bottom: (150, 98, 54),
        label: (255, 246, 228),
        labels: Labels::Shadow((58, 30, 10)),
        has_shadows: true,
        selection: (255, 236, 190),
        bar_top: (142, 94, 56),
        bar_bottom: (92, 54, 28),
        bar_line: (44, 23, 10),
        bar_text: (252, 238, 214),
        bar_text_shadow: Some((46, 24, 10)),
        bar_button: (116, 70, 38),
        buttons: Buttons::Glossy,
        play: (94, 124, 44),
        stop: (158, 52, 30),
        other: (148, 118, 84),
        // Paper
        sheet: (240, 230, 208),
        sheet_stripe: None,
        sheet_title: (56, 34, 18),
        sheet_text: (112, 84, 56),
        group: (251, 246, 233),
        group_line: (208, 190, 156),
        group_text: (56, 34, 18),
        group_value: (140, 84, 38),
    },
    Theme {
        name: "Aero",
        background: Background::Glow,
        top: (20, 74, 140),
        bottom: (74, 164, 206),
        label: WHITE,
        labels: Labels::Shadow((8, 30, 60)),
        has_shadows: true,
        selection: (190, 230, 255),
        bar_top: (196, 218, 238),
        bar_bottom: (140, 178, 212),
        bar_line: (52, 86, 122),
        bar_text: (18, 34, 54),
        bar_text_shadow: None,
        bar_button: (96, 148, 198),
        buttons: Buttons::Glass,
        play: (62, 150, 62),
        stop: (196, 64, 42),
        other: (128, 152, 178),
        sheet: (239, 245, 251),
        sheet_stripe: None,
        sheet_title: (16, 50, 100),
        sheet_text: (76, 92, 112),
        group: WHITE,
        group_line: (186, 205, 224),
        group_text: (30, 38, 50),
        group_value: (24, 94, 168),
    },
    Theme {
        name: "Pines",
        background: Background::Forest,
        top: (54, 92, 86),
        bottom: (150, 170, 124),
        label: (250, 250, 238),
        labels: Labels::Shadow((14, 34, 28)),
        has_shadows: true,
        selection: (246, 206, 96),
        bar_top: (30, 56, 46),
        bar_bottom: (30, 56, 46),
        bar_line: (16, 34, 27),
        bar_text: (240, 236, 214),
        bar_text_shadow: None,
        bar_button: (58, 94, 76),
        buttons: Buttons::Flat,
        play: (206, 124, 40),
        stop: (166, 60, 40),
        other: (112, 130, 104),
        sheet: (236, 234, 216),
        sheet_stripe: None,
        sheet_title: (28, 46, 36),
        sheet_text: (86, 100, 82),
        group: (248, 247, 236),
        group_line: (208, 208, 184),
        group_text: (28, 46, 36),
        group_value: (168, 92, 24),
    },
    Theme {
        name: "Plain",
        background: Background::Flat,
        top: (241, 242, 244),
        bottom: (241, 242, 244),
        label: (38, 40, 44),
        labels: Labels::Plain,
        has_shadows: false,
        selection: (22, 104, 220),
        bar_top: (252, 252, 253),
        bar_bottom: (252, 252, 253),
        bar_line: (204, 206, 211),
        bar_text: (28, 30, 34),
        bar_text_shadow: None,
        bar_button: (22, 104, 220),
        buttons: Buttons::Flat,
        play: (22, 104, 220),
        stop: (206, 48, 40),
        other: (118, 122, 130),
        sheet: WHITE,
        sheet_stripe: None,
        sheet_title: (28, 30, 34),
        sheet_text: (98, 102, 110),
        group: (246, 247, 248),
        group_line: (222, 224, 228),
        group_text: (28, 30, 34),
        group_value: (98, 102, 110),
    },
    Theme {
        name: "Night",
        background: Background::Flat,
        top: (19, 19, 21),
        bottom: (19, 19, 21),
        label: (214, 211, 204),
        labels: Labels::Plain,
        has_shadows: false,
        selection: (226, 162, 62),
        bar_top: (30, 30, 33),
        bar_bottom: (30, 30, 33),
        bar_line: (52, 52, 56),
        bar_text: (226, 223, 216),
        bar_text_shadow: None,
        bar_button: (62, 62, 67),
        buttons: Buttons::Flat,
        play: (176, 112, 22),
        stop: (158, 50, 40),
        other: (72, 72, 78),
        sheet: (28, 28, 31),
        sheet_stripe: None,
        sheet_title: (232, 229, 222),
        sheet_text: (160, 157, 150),
        group: (38, 38, 42),
        group_line: (58, 58, 63),
        group_text: (222, 219, 212),
        group_value: (226, 162, 62),
    },
    Theme {
        name: "1-bit",
        background: Background::Dots,
        top: WHITE,
        bottom: BLACK,
        label: BLACK,
        labels: Labels::Box(WHITE),
        has_shadows: false,
        selection: BLACK,
        bar_top: WHITE,
        bar_bottom: WHITE,
        bar_line: BLACK,
        bar_text: BLACK,
        bar_text_shadow: None,
        bar_button: WHITE,
        buttons: Buttons::Outline,
        play: WHITE,
        stop: WHITE,
        other: WHITE,
        sheet: WHITE,
        sheet_stripe: None,
        sheet_title: BLACK,
        sheet_text: BLACK,
        group: WHITE,
        group_line: BLACK,
        group_text: BLACK,
        group_value: BLACK,
    },
];

fn settings_file() -> std::path::PathBuf {
    paths::user_data_base_path().join("iPain_theme.txt")
}
/// The index of the theme that was chosen last
pub fn load() -> usize {
    let name = std::fs::read_to_string(settings_file()).unwrap_or_default();
    let is_it = |theme: &Theme| theme.name.eq_ignore_ascii_case(name.trim());
    THEMES.iter().position(is_it).unwrap_or(0)
}
pub fn save(index: usize) {
    if let Err(e) = std::fs::write(settings_file(), THEMES[index].name) {
        log!("Warning: can't save the theme: {}", e);
    }
}

fn picture_file() -> std::path::PathBuf {
    paths::user_data_base_path().join("iPain_picture.txt")
}
/// Whether the fast picture has been chosen instead of the sharp one
pub fn load_picture() -> bool {
    std::fs::read_to_string(picture_file()).is_ok_and(|text| text.trim() == "fast")
}
pub fn save_picture(is_fast: bool) {
    let text = if is_fast { "fast" } else { "sharp" };
    if let Err(e) = std::fs::write(picture_file(), text) {
        log!("Warning: can't save the setting: {}", e);
    }
}

/// A number from 0 to 1 that always is the same for the same arguments
fn random(x: i32, y: i32, seed: u32) -> f32 {
    let mut hash = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x2c1b_3c6d);
    hash = (hash ^ (hash >> 12)).wrapping_mul(0x297a_2d39);
    ((hash ^ (hash >> 15)) & 0xffff) as f32 / 65535.0
}
/// Like [random], but it changes slowly.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (across, down) = (smooth(x - left), smooth(y - top));
    let at = |dx: i32, dy: i32| random(left as i32 + dx, top as i32 + dy, seed);
    let row = |dy| at(0, dy) + (at(1, dy) - at(0, dy)) * across;
    row(0) + (row(1) - row(0)) * down
}

fn lighten(color: Color, amount: f32) -> Color {
    if amount > 0.0 {
        mix(color, WHITE, amount.min(1.0))
    } else {
        mix(color, BLACK, (-amount).min(1.0))
    }
}

impl Theme {
    /// Draw what's behind the icons.
    pub fn draw_background(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let all = Rect::new(0.0, 0.0, width, height);
        match self.background {
            Background::Squares => {
                canvas.gradient(all, 0.0, self.top, self.bottom, 1.0);
                self.draw_squares(canvas);
                roughen(canvas);
            }
            Background::Linen => canvas.each_pixel(|x, y| {
                // Threads in both directions
                let across = noise(x / 11.0, y * 1.4, 1) + noise(x / 23.0, y * 1.4, 2);
                let down = noise(x * 1.4, y / 11.0, 3) + noise(x * 1.4, y / 23.0, 4);
                let base = mix(self.top, self.bottom, (y / height).sqrt());
                lighten(base, (across + down - 2.0) * 0.055)
            }),
            Background::Wood => {
                canvas.each_pixel(|x, y| self.wood(x, y, 0));
                // It's darker inside.
                for (edge, strength) in [(0.0, 0.45), (width, 0.45)] {
                    canvas.shadow(
                        Rect::new(edge - 6.0, -40.0, 12.0, height + 80.0),
                        6.0,
                        46.0,
                        (50, 24, 6),
                        strength,
                    );
                }
            }
            Background::Glow => {
                canvas.each_pixel(|x, y| {
                    let (x, y) = (x / width, y / height);
                    let mut color = mix(self.top, self.bottom, y.powf(1.3));
                    // Broad beams that bend a bit
                    for (start, slope, bend, size, strength) in [
                        (0.92_f32, -0.55_f32, 0.30_f32, 0.10_f32, 0.34_f32),
                        (1.10, -0.80, 0.38, 0.05, 0.26),
                        (0.66, -0.30, 0.22, 0.16, 0.20),
                        (1.34, -0.95, 0.30, 0.09, 0.20),
                    ] {
                        let middle = start + slope * x + bend * x * x;
                        let distance = (y - middle) / size;
                        // One side is sharper than the other.
                        let distance = if distance > 0.0 { distance * 2.6 } else { distance };
                        let light = (-distance * distance).exp() * strength;
                        color = mix(color, (206, 246, 255), light * (0.35 + 0.65 * x));
                    }
                    color
                });
                roughen(canvas);
            }
            Background::Forest => self.draw_forest(canvas),
            Background::Flat => canvas.gradient(all, 0.0, self.top, self.bottom, 1.0),
            Background::Dots => {
                let size = canvas.scale.round().max(1.0) as i32;
                canvas.each_physical_pixel(|x, y| {
                    if (x / size + y / size) % 2 == 0 {
                        self.top
                    } else {
                        self.bottom
                    }
                });
            }
        }
    }

    fn draw_squares(&self, canvas: &mut Canvas) {
        const RADIUS: f32 = super::ICON_RADIUS;
        let (width, height) = canvas.size();
        let (size, step) = (196.0, 232.0);
        let line = canvas.hairline();
        for column in 0..=(width / step) as usize {
            for row in 0..=(height / step + 1.0) as usize {
                // Every second column is lower, or it would look like a table.
                let offset = if column % 2 == 0 { -150.0 } else { -34.0 };
                let x = column as f32 * step - 56.0;
                let square = Rect::new(x, row as f32 * step + offset, size, size);
                let strength = [0.05, 0.085, 0.035][(column * 2 + row) % 3];
                canvas.fill_round(square, size * RADIUS, WHITE, strength);
                let inner = Rect::new(x, square.y + line, size, size);
                canvas.fill_round(inner, size * RADIUS, self.bottom, 0.10);
            }
        }
    }

    /// The color of wood at a certain place. The grain is horizontal.
    fn wood(&self, x: f32, y: f32, plank: u32) -> Color {
        let bend = noise(x / 260.0, y / 90.0, 11 + plank) * 26.0;
        let grain = noise(x / 340.0, (y + bend) / 3.2, 12 + plank);
        let fine = noise(x / 90.0, (y + bend) * 1.3, 13 + plank);
        let broad = noise(x / 500.0, (y + bend) / 34.0, 14 + plank);
        let base = mix(self.top, self.bottom, broad);
        lighten(base, (grain - 0.55) * 0.16 + (fine - 0.5) * 0.10)
    }
    /// The board that a row of icons stands on. `y` is the upper edge.
    pub fn draw_shelf(&self, canvas: &mut Canvas, y: f32, width: f32) {
        const THICKNESS: f32 = 13.0;
        let (_, height) = canvas.size();
        if y > height || y + 40.0 < 0.0 {
            return;
        }
        // What's below is in its shadow.
        let shade = (52, 26, 8);
        let bottom = y + THICKNESS;
        canvas.fade(Rect::new(0.0, bottom, width, 26.0), shade, 0.5, 0.0);
        // The upper side is seen from slightly above.
        canvas.fade(Rect::new(0.0, y - 9.0, width, 9.0), (255, 226, 170), 0.10, 0.34);
        let plank = (y * 7.0).abs() as u32 % 5 + 1;
        canvas.each_pixel_in(Rect::new(0.0, y, width, THICKNESS), |x, py| {
            let down = (py - y) / THICKNESS;
            lighten(self.wood(x, py - y, plank * 8), 0.22 - down * 0.24)
        });
        let line = canvas.hairline();
        canvas.fill_round(Rect::new(0.0, y, width, line), 0.0, (255, 232, 188), 0.55);
        let edge = Rect::new(0.0, bottom - line, width, line);
        canvas.fill_round(edge, 0.0, shade, 0.7);
    }

    fn draw_forest(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let all = Rect::new(0.0, 0.0, width, height);
        canvas.gradient(all, 0.0, self.top, self.bottom, 1.0);
        // The sun is nearly gone.
        let sun = (width * 0.50, height * 0.62);
        let place = Rect::new(sun.0 - 34.0, sun.1 - 34.0, 68.0, 68.0);
        canvas.fill_round(place, 34.0, (244, 214, 134), 1.0);
        let near = (20, 42, 35);
        for (layer, (ground, size, amount)) in [
            (0.70, 78.0, 0.42_f32),
            (0.78, 118.0, 0.64),
            (0.88, 176.0, 0.84),
            (1.02, 268.0, 1.0),
        ]
        .into_iter()
        .enumerate()
        {
            let seed = layer as u32 * 31 + 5;
            let color = mix(mix(self.top, self.bottom, 0.5), near, amount);
            let hill = |x: f32| height * ground + (noise(x / 210.0, 0.0, seed) - 0.5) * size * 0.5;
            let mut x = -size * 0.3;
            let mut i = 0;
            while x < width + size * 0.4 {
                let tall = size * (0.72 + 0.5 * random(i, 1, seed));
                draw_pine(canvas, (x, hill(x) + size * 0.06), tall, color, seed + i as u32);
                x += size * (0.17 + 0.24 * random(i, 2, seed));
                i += 1;
            }
            let scale = canvas.scale;
            for column in 0..canvas.width {
                let y = hill((column as f32 + 0.5) / scale);
                let rect = Rect::new(column as f32 / scale, y, 1.0 / scale, height - y + 1.0);
                canvas.fill(rect, color);
            }
        }
    }
}

/// A tree that stands at `(x, bottom)`
fn draw_pine(canvas: &mut Canvas, (x, bottom): (f32, f32), size: f32, color: Color, seed: u32) {
    let scale = canvas.scale;
    let top = bottom - size;
    let lean = (random(seed as i32, 3, 9) - 0.5) * 0.03;
    // Large trees have more levels of branches.
    let levels = (size / 17.0 + 3.0 * random(seed as i32, 4, 9)).clamp(5.0, 15.0).round();
    // How far the branches on one side reach
    let reach = |down: f32, side: i32| {
        let level = (down / 0.94).powf(0.86) * levels + 0.4 * side as f32 * (down * 4.0).min(1.0);
        let (number, within) = (level.floor(), level.fract());
        let widest = 0.215 * ((number + 1.0) / levels).powf(0.92);
        let longer = 0.78 + 0.34 * random(number as i32, 5 + side, seed);
        // Each level is over the one below, whose branches begin inside. They get
        // steeper towards the tip.
        let inside = if number == 0.0 { 0.0 } else { 0.42 };
        size * widest * longer * (inside + (1.0 - inside) * within.powf(1.25))
    };
    for row in (top * scale) as i32..(bottom * scale) as i32 {
        let down = ((row as f32 + 0.5) / scale - top) / size;
        if down < 0.0 {
            continue;
        }
        let trunk = size * 0.014;
        let (left, right) = if down > 0.94 {
            (trunk, trunk)
        } else {
            (reach(down, 0), reach(down, 1))
        };
        let middle = x + lean * size * (1.0 - down);
        canvas.span(row, (middle - left) * scale, (middle + right) * scale, color);
    }
}

/// Add a bit of noise, so that gradients don't have visible steps.
fn roughen(canvas: &mut Canvas) {
    let mut noise = 0x2545_f491_u32;
    for pixel in canvas.pixels.chunks_exact_mut(4) {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        let change = [-2, -1, 0, 0, 1, 2, 1, -1][(noise >> 13) as usize % 8];
        for channel in &mut pixel[..3] {
            *channel = channel.saturating_add_signed(change);
        }
    }
}
