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
    /// The table of a card game
    Felt,
    /// A pin board
    Cork,
    /// A school's blackboard that has been wiped
    Chalk,
    /// Cloth of trousers, with a seam
    Denim,
    /// Brushed metal
    Steel,
    /// A technical drawing
    Blueprint,
    /// The night sky
    Stars,
    /// Mountains behind each other in the morning
    Mountains,
    /// A beach from above
    Beach,
    /// The screen of an old handheld
    Lcd,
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
    Theme {
        name: "Felt",
        background: Background::Felt,
        top: (38, 112, 66),
        bottom: (18, 70, 42),
        label: (250, 246, 228),
        labels: Labels::Shadow((6, 34, 20)),
        has_shadows: true,
        selection: (244, 214, 132),
        bar_top: (120, 66, 36),
        bar_bottom: (74, 36, 18),
        bar_line: (34, 15, 7),
        bar_text: (250, 232, 200),
        bar_text_shadow: Some((40, 18, 8)),
        bar_button: (104, 56, 30),
        buttons: Buttons::Glossy,
        play: (156, 38, 34),
        stop: (96, 92, 88),
        other: (132, 120, 98),
        sheet: (238, 231, 211),
        sheet_stripe: None,
        sheet_title: (44, 30, 18),
        sheet_text: (104, 88, 66),
        group: (250, 246, 234),
        group_line: (204, 190, 158),
        group_text: (44, 30, 18),
        group_value: (140, 36, 32),
    },
    Theme {
        name: "Cork",
        background: Background::Cork,
        top: (206, 162, 108),
        bottom: (188, 142, 90),
        label: (52, 36, 22),
        labels: Labels::Box((250, 246, 232)),
        has_shadows: true,
        selection: (196, 52, 40),
        bar_top: (246, 240, 224),
        bar_bottom: (232, 222, 200),
        bar_line: (168, 138, 98),
        bar_text: (62, 42, 26),
        bar_text_shadow: None,
        bar_button: (150, 104, 60),
        buttons: Buttons::Flat,
        play: (40, 112, 142),
        stop: (186, 54, 40),
        other: (140, 116, 88),
        sheet: (250, 246, 234),
        sheet_stripe: None,
        sheet_title: (48, 34, 22),
        sheet_text: (112, 92, 70),
        group: (255, 253, 246),
        group_line: (218, 204, 176),
        group_text: (48, 34, 22),
        group_value: (32, 100, 130),
    },
    Theme {
        name: "Chalkboard",
        background: Background::Chalk,
        top: (46, 66, 58),
        bottom: (36, 53, 47),
        label: (238, 240, 230),
        labels: Labels::Plain,
        has_shadows: false,
        selection: (244, 220, 130),
        bar_top: (128, 88, 54),
        bar_bottom: (128, 88, 54),
        bar_line: (66, 42, 24),
        bar_text: (250, 240, 222),
        bar_text_shadow: None,
        bar_button: (94, 62, 36),
        buttons: Buttons::Flat,
        play: (74, 124, 150),
        stop: (176, 84, 70),
        other: (92, 108, 98),
        sheet: (54, 74, 66),
        sheet_stripe: None,
        sheet_title: (242, 242, 232),
        sheet_text: (184, 198, 186),
        group: (44, 62, 55),
        group_line: (96, 118, 106),
        group_text: (236, 238, 228),
        group_value: (244, 220, 130),
    },
    Theme {
        name: "Denim",
        background: Background::Denim,
        top: (66, 92, 134),
        bottom: (46, 66, 102),
        label: WHITE,
        labels: Labels::Shadow((18, 28, 50)),
        has_shadows: true,
        selection: (232, 168, 84),
        bar_top: (150, 92, 48),
        bar_bottom: (112, 64, 30),
        bar_line: (56, 30, 12),
        bar_text: (252, 236, 212),
        bar_text_shadow: Some((60, 32, 14)),
        bar_button: (132, 78, 38),
        buttons: Buttons::Glossy,
        play: (182, 104, 34),
        stop: (150, 48, 38),
        other: (112, 122, 140),
        sheet: (232, 230, 222),
        sheet_stripe: None,
        sheet_title: (30, 38, 56),
        sheet_text: (88, 96, 114),
        group: (250, 249, 245),
        group_line: (198, 196, 186),
        group_text: (30, 38, 56),
        group_value: (158, 88, 26),
    },
    Theme {
        name: "Steel",
        background: Background::Steel,
        top: (196, 199, 203),
        bottom: (160, 164, 170),
        label: (34, 37, 42),
        labels: Labels::Shadow((226, 229, 233)),
        has_shadows: true,
        selection: (74, 134, 204),
        bar_top: (214, 216, 220),
        bar_bottom: (166, 170, 176),
        bar_line: (92, 96, 102),
        bar_text: (40, 43, 48),
        bar_text_shadow: Some((232, 234, 237)),
        bar_button: (122, 128, 138),
        buttons: Buttons::Glass,
        play: (58, 120, 196),
        stop: (192, 70, 52),
        other: (134, 139, 147),
        sheet: (226, 228, 231),
        sheet_stripe: None,
        sheet_title: (32, 35, 40),
        sheet_text: (88, 93, 101),
        group: (247, 248, 249),
        group_line: (180, 184, 190),
        group_text: (32, 35, 40),
        group_value: (44, 100, 172),
    },
    Theme {
        name: "Blueprint",
        background: Background::Blueprint,
        top: (34, 82, 150),
        bottom: (28, 70, 132),
        label: (236, 243, 252),
        labels: Labels::Plain,
        has_shadows: false,
        selection: WHITE,
        bar_top: (24, 60, 114),
        bar_bottom: (24, 60, 114),
        bar_line: (150, 184, 226),
        bar_text: (236, 243, 252),
        bar_text_shadow: None,
        bar_button: (48, 98, 168),
        buttons: Buttons::Flat,
        play: (206, 92, 44),
        stop: (176, 52, 44),
        other: (98, 122, 156),
        sheet: (238, 243, 249),
        sheet_stripe: None,
        sheet_title: (20, 50, 98),
        sheet_text: (72, 98, 136),
        group: WHITE,
        group_line: (172, 194, 222),
        group_text: (20, 50, 98),
        group_value: (34, 86, 158),
    },
    Theme {
        name: "Stars",
        background: Background::Stars,
        top: (7, 10, 20),
        bottom: (20, 28, 42),
        label: (226, 230, 236),
        labels: Labels::Shadow((2, 3, 8)),
        has_shadows: true,
        selection: (152, 190, 226),
        bar_top: (22, 28, 40),
        bar_bottom: (12, 16, 25),
        bar_line: (2, 3, 6),
        bar_text: (222, 227, 234),
        bar_text_shadow: Some((2, 3, 6)),
        bar_button: (44, 54, 72),
        buttons: Buttons::Flat,
        play: (46, 104, 148),
        stop: (150, 52, 46),
        other: (70, 80, 98),
        sheet: (24, 30, 41),
        sheet_stripe: None,
        sheet_title: (232, 236, 241),
        sheet_text: (150, 161, 177),
        group: (33, 41, 54),
        group_line: (54, 64, 81),
        group_text: (222, 227, 234),
        group_value: (236, 200, 128),
    },
    Theme {
        name: "Mountains",
        background: Background::Mountains,
        top: (108, 146, 176),
        bottom: (236, 176, 136),
        label: WHITE,
        labels: Labels::Shadow((32, 46, 66)),
        has_shadows: true,
        selection: (255, 232, 176),
        bar_top: (52, 72, 96),
        bar_bottom: (38, 54, 76),
        bar_line: (20, 30, 46),
        bar_text: (246, 238, 226),
        bar_text_shadow: None,
        bar_button: (84, 108, 134),
        buttons: Buttons::Flat,
        play: (204, 102, 66),
        stop: (158, 52, 50),
        other: (116, 128, 142),
        sheet: (243, 237, 228),
        sheet_stripe: None,
        sheet_title: (34, 46, 64),
        sheet_text: (98, 108, 122),
        group: (252, 249, 244),
        group_line: (212, 204, 192),
        group_text: (34, 46, 64),
        group_value: (178, 80, 48),
    },
    Theme {
        name: "Seaside",
        background: Background::Beach,
        top: (28, 140, 158),
        bottom: (236, 212, 162),
        label: (18, 58, 68),
        labels: Labels::Box((252, 252, 248)),
        has_shadows: true,
        selection: (255, 244, 196),
        bar_top: (250, 250, 246),
        bar_bottom: (228, 238, 238),
        bar_line: (120, 170, 176),
        bar_text: (22, 70, 82),
        bar_text_shadow: None,
        bar_button: (40, 142, 158),
        buttons: Buttons::Glossy,
        play: (226, 106, 62),
        stop: (184, 58, 50),
        other: (124, 150, 152),
        sheet: (250, 244, 228),
        sheet_stripe: Some((246, 238, 218)),
        sheet_title: (24, 62, 72),
        sheet_text: (92, 112, 114),
        group: (255, 253, 247),
        group_line: (216, 206, 180),
        group_text: (24, 62, 72),
        group_value: (20, 122, 140),
    },
    Theme {
        name: "Pocket",
        background: Background::Lcd,
        top: (198, 207, 161),
        bottom: (139, 149, 109),
        label: (31, 34, 24),
        labels: Labels::Box((198, 207, 161)),
        has_shadows: false,
        selection: (31, 34, 24),
        bar_top: (139, 149, 109),
        bar_bottom: (139, 149, 109),
        bar_line: (31, 34, 24),
        bar_text: (31, 34, 24),
        bar_text_shadow: None,
        bar_button: (77, 83, 60),
        buttons: Buttons::Flat,
        play: (77, 83, 60),
        stop: (31, 34, 24),
        other: (108, 116, 84),
        sheet: (198, 207, 161),
        sheet_stripe: None,
        sheet_title: (31, 34, 24),
        sheet_text: (77, 83, 60),
        group: (212, 220, 178),
        group_line: (139, 149, 109),
        group_text: (31, 34, 24),
        group_value: (77, 83, 60),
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
/// How good games look, and how much the graphics card has to do for that
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    /// About what an iPhone does
    Fast,
    /// As many pixels as the screen has
    Sharp,
    /// More pixels than the screen has
    Best,
}
impl Quality {
    pub fn name(self) -> &'static str {
        match self {
            Quality::Fast => "Fast",
            Quality::Sharp => "Sharp",
            Quality::Best => "Best",
        }
    }
    pub fn next(self) -> Quality {
        match self {
            Quality::Fast => Quality::Sharp,
            Quality::Sharp => Quality::Best,
            Quality::Best => Quality::Fast,
        }
    }
    /// See [crate::options::Options].
    pub fn option(self) -> Option<&'static str> {
        match self {
            Quality::Fast => Some("--fast-picture"),
            Quality::Sharp => None,
            Quality::Best => Some("--best-picture"),
        }
    }
}
/// `ShortcutActivity.java` reads this too.
pub fn load_picture() -> Quality {
    let text = std::fs::read_to_string(picture_file()).unwrap_or_default();
    match text.trim() {
        "fast" => Quality::Fast,
        "best" => Quality::Best,
        _ => Quality::Sharp,
    }
}
pub fn save_picture(quality: Quality) {
    if let Err(e) = std::fs::write(picture_file(), quality.name().to_lowercase()) {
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

/// Noise with details in several sizes
fn rough_noise(x: f32, y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    for octave in 0..4_u32 {
        let finer = (1 << octave) as f32;
        sum += noise(x * finer, y * finer, seed + octave) / finer;
    }
    sum / 1.875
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
            Background::Felt => {
                canvas.each_pixel(|x, y| {
                    let fibers = noise(x * 1.3, y * 1.3, 1) + noise(x / 1.7, y / 1.7, 2);
                    let worn = noise(x / 60.0, y / 60.0, 3);
                    // A lamp hangs over the table.
                    let (across, down) = (x / width - 0.42, y / height - 0.30);
                    let distance = (across * across * 1.6 + down * down).sqrt();
                    let base = mix(self.top, self.bottom, (distance * 1.25).min(1.0));
                    lighten(base, (fibers - 1.0) * 0.10 + (worn - 0.5) * 0.05)
                });
            }
            Background::Cork => canvas.each_pixel(|x, y| {
                let base = mix(self.top, self.bottom, noise(x / 38.0, y / 38.0, 1));
                let grain = noise(x / 1.5, y / 1.5, 2);
                // Crumbs lie in all directions. The noise alone would follow the
                // edges of the screen.
                let (bend_x, bend_y) = (noise(x / 5.0, y / 5.0, 5), noise(x / 5.0, y / 5.0, 6));
                let (x, y) = (x + bend_x * 7.0, y + bend_y * 7.0);
                let crumbs = noise((x * 0.8 + y * 0.6) / 5.4, (y * 0.8 - x * 0.6) / 4.0, 3);
                let small = noise((x * 0.5 - y * 0.87) / 2.6, (y * 0.5 + x * 0.87) / 2.0, 4);
                let color = lighten(base, (grain - 0.5) * 0.12 + (small - 0.5) * 0.16);
                // Some crumbs are bark, others are lighter.
                let bark = ((crumbs - 0.74) * 6.0).clamp(0.0, 1.0);
                let light = ((0.26 - crumbs) * 5.0).clamp(0.0, 1.0);
                mix(mix(color, (120, 76, 40), bark * 0.55), (236, 202, 152), light * 0.45)
            }),
            Background::Chalk => canvas.each_pixel(|x, y| {
                let base = mix(self.top, self.bottom, y / height);
                // The sponge went over it, mostly from one side to the other.
                let bend = noise(x / 420.0, y / 260.0, 1) * 46.0;
                let along = x + y * 0.4;
                let across = y + bend - x * 0.16;
                let strokes = noise(along / 520.0, across / 62.0, 2);
                let lines = rough_noise(along / 330.0, across / 7.0, 3);
                let clouds = rough_noise(x / 210.0, y / 150.0, 4);
                let dust = noise(x * 1.2, y * 1.2, 7);
                let strength = strokes * lines * 0.17 + (clouds - 0.4).max(0.0) * 0.22;
                lighten(base, strength + (dust - 0.5) * 0.03)
            }),
            Background::Denim => self.draw_denim(canvas),
            Background::Steel => canvas.each_pixel(|x, y| {
                let streaks = noise(x / 150.0, y * 1.7, 1) + noise(x / 46.0, y * 1.1, 2) * 0.6;
                // Light from a window
                let shine = ((x / width * 1.5 + y / height * 0.35) * std::f32::consts::PI).sin();
                let base = mix(self.top, self.bottom, y / height);
                lighten(base, (streaks - 0.8) * 0.13 + shine * 0.10)
            }),
            Background::Blueprint => self.draw_blueprint(canvas),
            Background::Stars => self.draw_stars(canvas),
            Background::Mountains => self.draw_mountains(canvas),
            Background::Beach => canvas.each_pixel(|x, y| {
                let shore = height * 0.60 + (noise(x / 170.0, 0.0, 1) - 0.5) * 84.0
                    + (noise(x / 46.0, 0.0, 2) - 0.5) * 16.0 - x * 0.06;
                let depth = shore - y;
                if depth < 0.0 {
                    let grain = noise(x * 1.4, y * 1.4, 3);
                    let dunes = noise(x / 120.0, y / 16.0 + noise(x / 60.0, y / 60.0, 4) * 2.0, 5);
                    // It's still wet where the last wave was.
                    let reach = 26.0 + noise(x / 90.0, 0.0, 6) * 26.0;
                    let wet = ((depth + reach) / 5.0).clamp(0.0, 1.0);
                    let sand = mix(self.bottom, (190, 156, 106), wet * 0.55);
                    return lighten(sand, (grain - 0.5) * 0.10 + (dunes - 0.5) * 0.07);
                }
                let shallow = mix((126, 206, 200), self.top, (depth / 150.0).min(1.0).sqrt());
                let sea = mix(shallow, (14, 92, 122), (depth / height * 1.5).min(1.0) * 0.8);
                // Light that the waves bend into a net
                let (a, b) = (noise(x / 34.0, y / 19.0, 8), noise(x / 27.0 + 9.0, y / 15.0, 9));
                let net = (1.0 - (a - b).abs() * 7.0).max(0.0);
                let sea = lighten(sea, net * net * 0.16);
                // Foam at the edge, and one wave that's coming in
                let holes = rough_noise(x / 9.0, y / 7.0, 10);
                let wave = 58.0 + noise(x / 110.0, 0.0, 14) * 30.0;
                let edge = (1.0 - depth / 13.0).max(0.0) * 1.7;
                let next = (1.0 - (depth - wave).abs() / 6.0).max(0.0) * 1.2;
                let foam = ((edge.max(next) + holes - 0.92) * 3.4).clamp(0.0, 1.0);
                mix(sea, (250, 253, 250), foam * 0.92)
            }),
            Background::Lcd => self.draw_lcd(canvas),
        }
    }

    fn draw_denim(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        canvas.each_pixel(|x, y| {
            // Threads go down in steps, which looks like diagonal lines.
            let twill = ((x * 0.62 + y * 1.05) * 1.55).sin() * 0.5 + 0.5;
            let threads = noise(x * 1.1, y / 7.0, 1) + noise(x * 0.9, y * 0.9, 2) * 0.7;
            let worn = rough_noise(x / 150.0, y / 220.0, 3);
            let base = mix(self.top, self.bottom, y / height);
            lighten(base, twill * 0.13 + (threads - 0.85) * 0.17 + (worn - 0.56) * 0.42)
        });
        // Two rows of stitches below the bar
        let top = super::BAR_HEIGHT + 5.0;
        canvas.fade(Rect::new(0.0, top + 9.0, width, 6.0), (14, 22, 42), 0.30, 0.0);
        for y in [top, top + 5.5] {
            let mut x = -4.0;
            let mut i = 0;
            while x < width {
                let length = 8.6 + random(i, y as i32, 5) * 1.2;
                let stitch = Rect::new(x, y, length, 1.9);
                let below = Rect::new(x, y + 1.0, length, 1.9);
                canvas.fill_round(below, 0.9, (16, 24, 44), 0.55);
                let light = random(i, 7, 6) * 0.16;
                canvas.fill_round(stitch, 0.9, lighten((214, 142, 62), light), 1.0);
                x += length + 3.0;
                i += 1;
            }
        }
    }

    /// Squared paper with a phone on it
    fn draw_blueprint(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        canvas.each_pixel(|x, y| {
            let base = mix(self.top, self.bottom, y / height);
            let folds = rough_noise(x / 190.0, y / 190.0, 1);
            lighten(base, (folds - 0.5) * 0.10 + (noise(x, y, 6) - 0.5) * 0.025)
        });
        let line = canvas.hairline();
        let ink = (214, 230, 250);
        for i in 1..(width.max(height) / 16.0) as i32 + 1 {
            let at = i as f32 * 16.0;
            let strength = if i % 5 == 0 { 0.20 } else { 0.075 };
            canvas.fill_round(Rect::new(at, 0.0, line, height), 0.0, ink, strength);
            canvas.fill_round(Rect::new(0.0, at, width, line), 0.0, ink, strength);
        }
        // Lines that may be round at the corners, because of what's inside
        let frame = |canvas: &mut Canvas, rect: Rect, radius: f32, thickness: f32| {
            let scale = canvas.scale;
            let inside = |x: f32, y: f32, rect: Rect, radius: f32| {
                let dx = (rect.x + radius - x).max(x - rect.x - rect.width + radius).max(0.0);
                let dy = (rect.y + radius - y).max(y - rect.y - rect.height + radius).max(0.0);
                ((radius - (dx * dx + dy * dy).sqrt()) * scale + 0.5).clamp(0.0, 1.0)
            };
            let inner = rect.inset(thickness);
            for y in (rect.y * scale) as i32..((rect.y + rect.height) * scale) as i32 + 1 {
                for x in (rect.x * scale) as i32..((rect.x + rect.width) * scale) as i32 + 1 {
                    let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                    let covered = inside(px, py, rect, radius)
                        - inside(px, py, inner, (radius - thickness).max(0.1));
                    canvas.blend(x, y, ink, covered.max(0.0) * 0.42);
                }
            }
        };
        // It's where there are no icons yet, unless there are many.
        let size = (height * 0.50).min(320.0);
        let phone = Rect::new(80.0, height - size * 0.86, size * 0.51, size);
        frame(canvas, phone, size * 0.075, 1.4);
        let screen = Rect::new(
            phone.x + size * 0.032,
            phone.y + size * 0.145,
            phone.width - size * 0.064,
            size * 0.71,
        );
        frame(canvas, screen, 1.0, 1.0);
        let speaker = Rect::new(phone.x + phone.width * 0.39, phone.y + size * 0.07, phone.width * 0.22, 4.0);
        frame(canvas, speaker, 2.0, 1.0);
        // How wide it is
        let y = phone.y - 18.0;
        for x in [phone.x, phone.x + phone.width] {
            canvas.fill_round(Rect::new(x, y - 7.0, line, 20.0), 0.0, ink, 0.42);
        }
        canvas.fill_round(Rect::new(phone.x, y, phone.width, line), 0.0, ink, 0.42);
        for (x, direction) in [(phone.x, 1.0), (phone.x + phone.width, -1.0)] {
            for i in 0..7 {
                let half = i as f32 * 0.32;
                let at = Rect::new(x + direction * i as f32, y - half, 1.0, half * 2.0 + line);
                canvas.fill_round(at, 0.0, ink, 0.42);
            }
        }
    }

    fn draw_stars(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        // How close something is to the middle of the Milky Way
        let band = |x: f32, y: f32| {
            let bend = (noise(x / 260.0, y / 260.0, 1) - 0.5) * 90.0;
            let distance = (y + x * 0.52 - height * 0.94 + bend) / 118.0;
            (-distance * distance).exp()
        };
        canvas.each_pixel(|x, y| {
            let base = mix(self.top, self.bottom, (y / height).powf(1.4));
            let near = band(x, y);
            let clouds = rough_noise(x / 105.0, y / 78.0, 2);
            let dark = ((rough_noise(x / 70.0 + 5.0, y / 44.0, 8) - 0.50) * 4.5).clamp(0.0, 1.0);
            let light = near * (0.10 + clouds * 0.40) * (1.0 - dark * near * 0.78);
            mix(base, mix((116, 128, 150), (206, 184, 158), clouds), light)
        });
        roughen(canvas);
        let step = 11.0;
        for row in 0..(height / step) as i32 + 1 {
            for column in 0..(width / step) as i32 + 1 {
                let x = (column as f32 + random(column, row, 20)) * step;
                let y = (row as f32 + random(column, row, 21)) * step;
                // Most stars are hardly visible, and there are more in the band.
                let chance = random(column, row, 22);
                if chance > 0.36 + band(x, y) * 0.46 {
                    continue;
                }
                let bright = random(column, row, 23).powi(9);
                let size = 0.55 + bright * 1.5;
                let warmth = random(column, row, 24);
                let color = mix((176, 204, 255), (255, 222, 184), warmth);
                let color = mix(color, WHITE, 0.45);
                if bright > 0.45 {
                    let glow = Rect::new(x - 3.6, y - 3.6, 7.2, 7.2);
                    canvas.shadow(glow, 3.6, 3.4, color, 0.30 * bright);
                }
                let dot = Rect::new(x - size, y - size, size * 2.0, size * 2.0);
                canvas.dot((x, y), dot.width / 2.0, color, 0.26 + 0.74 * bright.sqrt());
            }
        }
    }

    fn draw_mountains(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        canvas.gradient(Rect::new(0.0, 0.0, width, height * 0.70), 0.0, self.top, self.bottom, 1.0);
        roughen(canvas);
        let near = (34, 50, 70);
        for (layer, (ground, size, wide, amount)) in [
            (0.50, 150.0, 190.0, 0.20_f32),
            (0.63, 150.0, 150.0, 0.40),
            (0.77, 160.0, 175.0, 0.64),
            (0.93, 150.0, 130.0, 0.96),
        ]
        .into_iter()
        .enumerate()
        {
            let seed = layer as u32 * 17 + 3;
            let haze = mix((214, 158, 142), (142, 148, 170), layer as f32 / 3.0);
            let color = mix(haze, near, amount);
            let ridge = |x: f32| {
                // Sharp at the top, and round in the valleys
                let mut sum = 0.0;
                for octave in 0..5_u32 {
                    let finer = 2.03_f32.powi(octave as i32);
                    let part = noise(x / wide * finer + layer as f32 * 7.3, 0.0, seed + octave);
                    sum += (1.0 - (part * 2.0 - 1.0).abs()) / finer.powf(1.12);
                }
                height * ground - (sum / 1.9 - 0.42) * size
            };
            let scale = canvas.scale;
            for column in 0..canvas.width {
                let top = ridge((column as f32 + 0.5) / scale);
                let x = column as i32;
                let start = (top * scale).max(0.0);
                for y in start as i32..canvas.height as i32 {
                    let covered = (y as f32 + 1.0 - start).clamp(0.0, 1.0);
                    // Mist lies between the mountains.
                    let deep = ((y as f32 / scale - top) / 170.0).clamp(0.0, 1.0);
                    let mist = mix(color, haze, deep * 0.62 * (1.0 - amount * 0.55));
                    canvas.blend(x, y, mist, covered);
                }
            }
        }
    }

    /// Everything here consists of large pixels in four colors.
    fn draw_lcd(&self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let size = (3.0 * canvas.scale).round().max(2.0) as i32;
        let point = size as f32 / canvas.scale;
        let (columns, rows) = ((width / point) as i32 + 1, (height / point) as i32 + 1);
        let shades = [self.top, (168, 178, 135), self.bottom, (77, 83, 60)];
        let hill = |x: i32, ground: f32, size: f32, seed: u32| {
            (rows as f32 * ground - noise(x as f32 / 44.0, 0.0, seed) * size) as i32
        };
        // Clouds are made of a few balls each.
        let clouds: Vec<(f32, f32, f32)> = (0..columns / 52 + 1)
            .flat_map(|i| {
                let x = i as f32 * 52.0 + random(i, 1, 1) * 24.0;
                let y = rows as f32 * (0.16 + 0.26 * random(i, 2, 1));
                [(x, y, 4.0), (x + 6.0, y - 2.5, 5.5), (x + 13.0, y, 4.5), (x + 19.0, y + 1.0, 3.0)]
            })
            .collect();
        let shade = |x: i32, y: i32| {
            // Trees on the hill in front
            let front = hill(x, 0.92, 15.0, 5);
            let tree = (x + 400) / 13;
            let middle = tree * 13 - 400 + 6;
            let has_tree = random(tree, 3, 2) > 0.42;
            let foot = hill(middle, 0.92, 15.0, 5) + 1;
            let above = foot - y;
            let tall = 13 + (random(tree, 4, 2) * 7.0) as i32;
            let reach = if above < 3 { 0 } else { (tall - above) % 5 / 2 + (tall - above) / 4 + 1 };
            if y >= front || (has_tree && (0..tall).contains(&above) && (x - middle).abs() < reach.max(1)) {
                return 3;
            }
            if y >= hill(x, 0.80, 22.0, 9) {
                return if (x + y) % 2 == 0 { 2 } else { 1 };
            }
            let is_cloud = clouds.iter().any(|&(cx, cy, r)| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                dx * dx + dy * dy < r * r && dy < 2.0
            });
            if is_cloud { 1 } else { 0 }
        };
        let map: Vec<usize> = (0..rows)
            .flat_map(|y| (0..columns).map(move |x| (x, y)))
            .map(|(x, y)| shade(x, y))
            .collect();
        canvas.each_physical_pixel(|x, y| {
            let color = shades[map[(y / size * columns + x / size) as usize]];
            // The gaps between the pixels of the screen
            if x % size == size - 1 || y % size == size - 1 {
                mix(color, self.top, 0.30)
            } else {
                color
            }
        });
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
