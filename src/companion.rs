/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! A second screen for games, for handhelds that have one below the main one.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! `ios_support/Companion.c` asks the game what's going on, and lets it draw a
//! few images with its own graphics. Everything else happens here, on another
//! thread, so it doesn't slow the game down. See `SecondScreen.java` for the
//! rest.

use crate::abi::CallFromHost;
use crate::dyld::{export_c_func, FunctionExports};
use crate::font::Font;
use crate::launcher::canvas::{Canvas, Color, Rect};
use crate::mem::ConstPtr;
use crate::Environment;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Games that `ios_support/Companion.c` knows
const SUPPORTED: &[&str] = &["com.rac7.SneakySasquatch"];

/// How many frames of the game there are between two questions about it
const INTERVAL: u32 = 15;

/// Whether there's a screen to draw on.
static IS_WANTED: AtomicBool = AtomicBool::new(false);
/// Whether the running app is supported.
static IS_SUPPORTED: AtomicBool = AtomicBool::new(false);
/// What the game said since the last time the screen was drawn. This is only
/// locked for moments, so the game never waits for the drawing.
static NEWS: Mutex<News> = Mutex::new(News {
    facts: None,
    images: Vec::new(),
});
/// Only the thread that draws uses this.
static STATE: Mutex<State> = Mutex::new(State::new());

struct News {
    facts: Option<Facts>,
    images: Vec<(i32, usize, usize, Vec<u8>)>,
}

/// The image of all items is a grid with this many of them in a row.
const COLUMNS: usize = 6;
/// Items next to each other in the large view of the bag
const LARGE_COLUMNS: usize = 5;

struct Picture {
    width: usize,
    height: usize,
    /// Red, green, blue and alpha, from the top
    pixels: Vec<[u8; 4]>,
}

#[derive(Default, PartialEq, Clone)]
struct Facts {
    /// The player isn't in the world yet.
    is_waiting: bool,
    has_no_map: bool,
    /// How many of each item, and its name
    items: Vec<(u32, String)>,
    coins: Option<i32>,
    place: String,
    /// Where the player is on the map, from 0 to 1
    pin: Option<(f32, f32)>,
}
impl Facts {
    const fn new() -> Facts {
        Facts {
            is_waiting: true,
            has_no_map: false,
            items: Vec::new(),
            coins: None,
            place: String::new(),
            pin: None,
        }
    }
    /// See `ios_support/Companion.c`.
    fn parse(text: &str) -> Facts {
        let mut facts = Facts {
            is_waiting: false,
            ..Facts::new()
        };
        for line in text.lines() {
            let mut parts = line.splitn(3, '\t');
            let mut next = || parts.next().unwrap_or_default();
            match next() {
                "waiting" => facts.is_waiting = true,
                "nomap" => facts.has_no_map = true,
                "item" => {
                    let count = next().parse().unwrap_or(1);
                    facts.items.push((count, next().to_string()));
                }
                "coins" => facts.coins = next().parse().ok(),
                "place" => facts.place = next().trim().to_string(),
                "pin" => {
                    let mut coordinate = || Some(next().parse::<f32>().ok()? / 10000.0);
                    facts.pin = coordinate()
                        .zip(coordinate())
                        .filter(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y));
                }
                _ => (),
            }
        }
        facts
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    /// The map at the top, the bag below
    Both,
    Bag,
    /// A larger map. The point in the middle is from 0 to 1.
    Map(f32, f32),
}

struct Touch {
    start: (f32, f32),
    last: (f32, f32),
    is_drag: bool,
}

struct State {
    facts: Facts,
    items: Option<Picture>,
    map: Option<Picture>,
    view: View,
    /// First row of the bag that's visible
    row: usize,
    touch: Option<Touch>,
    has_changed: bool,
    waiting_since: Option<Instant>,
    /// The map in the sizes that are in use
    scaled_maps: Vec<Picture>,
    /// Where the map and the bag are, for touches
    map_place: Option<Rect>,
    bag_place: Option<Rect>,
    fonts: Option<(Font, Font)>,
}
impl State {
    const fn new() -> State {
        State {
            facts: Facts::new(),
            items: None,
            map: None,
            view: View::Both,
            row: 0,
            touch: None,
            has_changed: true,
            waiting_since: None,
            scaled_maps: Vec::new(),
            map_place: None,
            bag_place: None,
            fonts: None,
        }
    }
}

/// Call this when an app starts.
pub fn start_app(bundle_identifier: &str) {
    IS_SUPPORTED.store(SUPPORTED.contains(&bundle_identifier), Ordering::Relaxed);
}

/// Call this on the main thread, between two frames of the app.
pub fn frame(env: &mut Environment) {
    if !IS_WANTED.load(Ordering::Relaxed) || !IS_SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    if !crate::abi64::is_64bit() {
        return;
    }
    let count = &mut env.framework_state.companion_frames;
    *count = (*count + 1) % INTERVAL;
    if *count != 0 {
        return;
    }
    if let Some(function) = env.guest_symbol("__ipain_companion_frame") {
        let () = function.call_from_host(env, ());
    }
}

fn _ipain_companion_text(env: &mut Environment, text: ConstPtr<u8>) {
    let facts = Facts::parse(env.mem.cstr_at_utf8(text).unwrap_or_default());
    NEWS.lock().unwrap().facts = Some(facts);
}

fn _ipain_companion_image(
    env: &mut Environment,
    kind: i32,
    width: i32,
    height: i32,
    pixels: ConstPtr<u8>,
) {
    let bytes = env.mem.bytes_at(pixels, (width * height * 4) as u32);
    let image = (kind, width as usize, height as usize, bytes.to_vec());
    NEWS.lock().unwrap().images.push(image);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_ipain_companion_text(_)),
    export_c_func!(_ipain_companion_image(_, _, _, _)),
];

// The colors of the game's own backpack, map and buttons
const GRASS: Color = (0x3d, 0x9b, 0x40);
const FOREST: Color = (0x2d, 0x71, 0x33);
const OUTLINE: Color = (0x27, 0x37, 0x2a);
const PAPER: Color = (0xf7, 0xf7, 0xf2);
const CLOTH: Color = (0xd1, 0x50, 0x4e);
const DARK_CLOTH: Color = (0xa8, 0x3b, 0x3c);
const LIGHT_CLOTH: Color = (0xe2, 0x6f, 0x66);
const COIN: Color = (0xff, 0xcc, 0x3d);
const DARK_COIN: Color = (0xd9, 0x95, 0x1f);

/// This many units fit side by side, no matter how many pixels there are.
const WIDTH: f32 = 620.0;

impl Picture {
    /// The first row of Unity's images is the one at the bottom.
    fn from_unity(width: usize, height: usize, bytes: &[u8]) -> Picture {
        let rows = bytes.chunks_exact(width * 4).rev();
        Picture {
            width,
            height,
            pixels: rows
                .flat_map(|row| row.chunks_exact(4))
                .map(|pixel| pixel.try_into().unwrap())
                .collect(),
        }
    }

    /// Draw a part of this, without scaling it. Everything is in pixels.
    fn copy(
        &self,
        canvas: &mut Canvas,
        (left, top): (usize, usize),
        to: (i32, i32),
        size: (i32, i32),
    ) {
        for y in 0..size.1.min((self.height - top) as i32) {
            for x in 0..size.0.min((self.width - left) as i32) {
                let index = (top + y as usize) * self.width + left + x as usize;
                let [r, g, b, a] = self.pixels[index];
                canvas.blend(to.0 + x, to.1 + y, (r, g, b), f32::from(a) / 255.0);
            }
        }
    }

    fn scaled(&self, width: usize, height: usize) -> Picture {
        let mut canvas = Canvas::new(width, height, 1.0);
        canvas.fill(Rect::new(0.0, 0.0, width as f32, height as f32), FOREST);
        let part = Rect::new(0.0, 0.0, self.width as f32, self.height as f32);
        self.draw(
            &mut canvas,
            part,
            Rect::new(0.0, 0.0, width as f32, height as f32),
        );
        let pixels = canvas.pixels.chunks_exact(4);
        Picture {
            width,
            height,
            pixels: pixels.map(|p| [p[2], p[1], p[0], 255]).collect(),
        }
    }

    /// Draw a part of this, scaled to a size. `part` is in pixels.
    fn draw(&self, canvas: &mut Canvas, part: Rect, to: Rect) {
        let scale = canvas.scale;
        let (left, top) = ((to.x * scale).round() as i32, (to.y * scale).round() as i32);
        let width = (to.width * scale).round().max(1.0) as i32;
        let height = (to.height * scale).round().max(1.0) as i32;
        let step = (part.width / width as f32, part.height / height as f32);
        // Average what's below each pixel, or blend if it's enlarged.
        let samples = |step: f32| (step.ceil() as i32).clamp(1, 6);
        let (across, down) = (samples(step.0), samples(step.1));
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0f32; 4];
                for i in 0..down {
                    for j in 0..across {
                        let place = |i: i32, samples: i32, at: i32, start: f32, step: f32| {
                            start + (at as f32 + (i as f32 + 0.5) / samples as f32) * step - 0.5
                        };
                        let at_x = place(j, across, x, part.x, step.0);
                        let at_y = place(i, down, y, part.y, step.1);
                        let (first_x, first_y) = (at_x.floor(), at_y.floor());
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let (part_x, part_y) = (at_x - first_x, at_y - first_y);
                            let weight = (if dx == 0 { 1.0 - part_x } else { part_x })
                                * (if dy == 0 { 1.0 - part_y } else { part_y });
                            let column = first_x as i32 + dx;
                            let row = first_y as i32 + dy;
                            if column < 0
                                || row < 0
                                || column >= self.width as i32
                                || row >= self.height as i32
                            {
                                continue;
                            }
                            let pixel = self.pixels[row as usize * self.width + column as usize];
                            let alpha = f32::from(pixel[3]) * weight;
                            for channel in 0..3 {
                                sum[channel] += f32::from(pixel[channel]) * alpha;
                            }
                            sum[3] += alpha;
                        }
                    }
                }
                if sum[3] > 0.0 {
                    let [r, g, b] = [0, 1, 2].map(|i| (sum[i] / sum[3]).round() as u8);
                    let alpha = sum[3] / 255.0 / (across * down) as f32;
                    canvas.blend(left + x, top + y, (r, g, b), alpha.min(1.0));
                }
            }
        }
    }
}

fn circle(canvas: &mut Canvas, (x, y): (f32, f32), radius: f32, color: Color) {
    let rect = Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
    canvas.fill_round(rect, radius, color, 1.0);
}

/// Where the player is
fn draw_pin(canvas: &mut Canvas, (x, y): (f32, f32), size: f32) {
    circle(canvas, (x, y), size * 1.9, (0xff, 0xff, 0xff));
    circle(canvas, (x, y), size * 1.6, OUTLINE);
    circle(canvas, (x, y), size * 1.15, PAPER);
    circle(canvas, (x, y), size * 0.75, CLOTH);
}

impl State {
    /// Take what the game said.
    fn update(&mut self, news: News) {
        for (kind, width, height, bytes) in news.images {
            let picture = Some(Picture::from_unity(width, height, &bytes));
            match kind {
                0 => self.items = picture,
                _ => {
                    self.map = picture;
                    self.scaled_maps.clear();
                }
            }
            self.has_changed = true;
        }
        let Some(facts) = news.facts else {
            return;
        };
        if facts.is_waiting {
            // It's just a door most of the time.
            let since = *self.waiting_since.get_or_insert_with(Instant::now);
            if !self.facts.is_waiting && since.elapsed() < Duration::from_secs(20) {
                return;
            }
        } else {
            self.waiting_since = None;
        }
        if self.facts != facts {
            self.facts = facts;
            self.has_changed = true;
        }
    }

    /// Draw a part of the map that `map_part` returned. Scaling takes a while,
    /// so the result is kept for the next time.
    fn draw_map(&mut self, canvas: &mut Canvas, part: Rect, to: Rect) {
        let Some(map) = &self.map else {
            return;
        };
        let scale = canvas.scale;
        let zoom = to.width * scale / part.width;
        let width = (map.width as f32 * zoom).round() as usize;
        let height = (map.height as f32 * zoom).round() as usize;
        let same = |map: &Picture| (map.width, map.height) == (width, height);
        if !self.scaled_maps.iter().any(same) {
            self.scaled_maps.truncate(1);
            self.scaled_maps.insert(0, map.scaled(width, height));
        }
        let map = self.scaled_maps.iter().find(|map| same(map)).unwrap();
        let start = (
            ((part.x * zoom).round() as usize).min(width),
            ((part.y * zoom).round() as usize).min(height),
        );
        let place = ((to.x * scale).round() as i32, (to.y * scale).round() as i32);
        let size = (
            (to.width * scale).round() as i32,
            (to.height * scale).round() as i32,
        );
        map.copy(canvas, start, place, size);
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let size = canvas.size();
        canvas.fill(Rect::new(0.0, 0.0, size.0, size.1), FOREST);
        let (slab, other) = self.fonts.take().unwrap_or_else(|| {
            let slab = include_bytes!("../fonts/CompanionSlab.ttf");
            (Font::from_vec(slab.to_vec()), Font::sans_bold_ja())
        });
        let font = |text: &str| {
            let has_all = text
                .encode_utf16()
                .all(|c| slab.glyph_id_for_char(c).0 != 0);
            if has_all {
                &slab
            } else {
                &other
            }
        };
        (self.map_place, self.bag_place) = (None, None);

        if self.facts.is_waiting {
            let text = "Your bag and the map show up here once you're in the game.";
            let place = (size.0 * 0.15, size.1 * 0.44);
            canvas.text(&slab, 24.0, text, place, size.0 * 0.7, true, PAPER, 3);
            self.fonts = Some((slab, other));
            return;
        }

        const MARGIN: f32 = 10.0;
        const BAR: f32 = 44.0;
        let wide = size.0 - MARGIN * 2.0;
        let mut y = MARGIN;
        let map_size = self.map.as_ref().map(|map| (map.width, map.height));
        match (self.view, map_size) {
            (View::Bag, _) => (),
            (View::Map(x, y), Some(map)) => {
                let place = Rect::new(0.0, 0.0, size.0, size.1 - BAR);
                let part = map_part(map, place, (x, y));
                self.draw_map(canvas, part, place);
                if let Some(pin) = self.facts.pin {
                    let zoom = place.width / part.width;
                    let at = (
                        (pin.0 * map.0 as f32 - part.x) * zoom + place.x,
                        (pin.1 * map.1 as f32 - part.y) * zoom + place.y,
                    );
                    if place.inset(8.0).contains(at) {
                        draw_pin(canvas, at, 9.0);
                    }
                }
                self.map_place = Some(place);
            }
            (_, Some(map)) if !self.facts.has_no_map => {
                // Leave enough space for the bag.
                let shape = map.1 as f32 / map.0 as f32;
                let width = wide.min(size.1 * 0.65 / shape);
                let place = Rect::new((size.0 - width) / 2.0, MARGIN, width, width * shape);
                canvas.fill_round(place.inset(-3.0), 9.0, OUTLINE, 1.0);
                let part = Rect::new(0.0, 0.0, map.0 as f32, map.1 as f32);
                self.draw_map(canvas, part, place);
                if let Some((x, y)) = self.facts.pin {
                    let at = (place.x + x * place.width, place.y + y * place.height);
                    draw_pin(canvas, at, 6.5);
                }
                y += place.height + 3.0;
                self.map_place = Some(place);
            }
            _ => {
                let place = Rect::new(MARGIN, MARGIN, wide, (wide * 0.5).min(size.1 * 0.6));
                canvas.fill_round(place.inset(-3.0), 9.0, OUTLINE, 1.0);
                canvas.fill_round(place, 7.0, GRASS, 1.0);
                let text = if self.facts.has_no_map {
                    "You don't have a map yet"
                } else {
                    "Unfolding the map…"
                };
                let text_place = (place.x, place.y + place.height / 2.0 - 16.0);
                canvas.text(font(text), 26.0, text, text_place, wide, true, PAPER, 1);
                y += place.height + 3.0;
            }
        }

        // The place and the money
        let bar = if matches!(self.view, View::Map(..)) {
            size.1 - BAR
        } else {
            y
        };
        let place = match (self.view, self.facts.place.as_str()) {
            (View::Bag, _) => "Backpack",
            (_, place) => place,
        };
        canvas.text(
            font(place),
            25.0,
            place,
            (MARGIN + 6.0, bar + 6.0),
            wide * 0.65,
            false,
            PAPER,
            1,
        );
        if let Some(coins) = self.facts.coins {
            let text = group_digits(coins);
            let (width, _) = canvas.measure(&slab, 25.0, &text, wide);
            let x = size.0 - MARGIN - 6.0 - width;
            canvas.text(&slab, 25.0, &text, (x, bar + 6.0), wide, false, PAPER, 1);
            let coin = (x - 20.0, bar + BAR / 2.0);
            circle(canvas, coin, 13.0, OUTLINE);
            circle(canvas, coin, 11.0, DARK_COIN);
            circle(canvas, coin, 9.0, COIN);
            let mark = Rect::new(coin.0 - 1.8, coin.1 - 5.0, 3.6, 10.0);
            canvas.fill_round(mark, 1.6, DARK_COIN, 1.0);
        }
        y = bar + BAR;

        if !matches!(self.view, View::Map(..)) {
            let place = Rect::new(MARGIN, y, wide, size.1 - y - MARGIN);
            self.draw_bag(canvas, place, &font);
            self.bag_place = Some(place);
        }
        self.fonts = Some((slab, other));
    }

    fn draw_bag<'a>(&self, canvas: &mut Canvas, place: Rect, font: &dyn Fn(&str) -> &'a Font) {
        canvas.fill_round(place.inset(-3.0), 25.0, OUTLINE, 1.0);
        canvas.fill_round(place, 22.0, DARK_CLOTH, 1.0);
        let front = Rect::new(place.x, place.y, place.width, place.height - 5.0);
        canvas.fill_round(front, 22.0, CLOTH, 1.0);
        // A seam
        let seam = front.inset(9.0);
        let mut x = seam.x + 14.0;
        while x < seam.x + seam.width - 20.0 {
            for y in [seam.y, seam.y + seam.height - 2.5] {
                canvas.fill_round(Rect::new(x, y, 9.0, 2.5), 1.2, LIGHT_CLOTH, 1.0);
            }
            x += 17.0;
        }

        let is_large = self.view == View::Bag;
        let inner = front.inset(if is_large { 18.0 } else { 14.0 });
        if self.facts.items.is_empty() {
            let text = "Your backpack is empty";
            let at = (inner.x, front.y + front.height / 2.0 - 15.0);
            canvas.text(font(text), 24.0, text, at, inner.width, true, PAPER, 1);
            return;
        }
        let (columns, rows) = if is_large {
            (LARGE_COLUMNS, ((inner.height / 122.0) as usize).max(1))
        } else {
            // Smaller if there's a lot in it
            let is_full = self.facts.items.len() > 8;
            let height = if is_full { 48.0 } else { 90.0 };
            let rows = ((inner.height / height) as usize).max(1);
            (if is_full { 11 } else { 8 }, rows)
        };
        let cell_height = inner.height / rows as f32;
        let cell_width = inner.width / columns as f32;
        let all_rows = self.facts.items.len().div_ceil(columns);
        let first = if is_large {
            self.row.min(all_rows.saturating_sub(rows))
        } else {
            0
        };
        let capacity = rows * columns;
        let hidden = self.facts.items.len().saturating_sub(capacity);
        for (i, (count, name)) in self
            .facts
            .items
            .iter()
            .enumerate()
            .skip(first * columns)
            .take(capacity)
        {
            let slot = i - first * columns;
            let (column, row) = (slot % columns, slot / columns);
            let cell = Rect::new(
                inner.x + column as f32 * cell_width,
                inner.y + row as f32 * cell_height,
                cell_width,
                cell_height,
            );
            let center = cell.x + cell.width / 2.0;
            // The last place says how many more there are.
            if !is_large && hidden > 0 && slot + 1 == capacity {
                let text = format!("+{}", hidden + 1);
                let at = (cell.x, cell.y + cell.height / 2.0 - 15.0);
                canvas.text(font(&text), 24.0, &text, at, cell.width, true, PAPER, 1);
                break;
            }
            let size = if is_large {
                78.0
            } else {
                cell.height.min(cell.width) - 4.0
            };
            let top = if is_large {
                cell.y + 2.0
            } else {
                cell.y + (cell.height - size) / 2.0
            };
            if let Some(items) = &self.items {
                let side = (items.width / COLUMNS) as f32;
                let part = Rect::new(
                    (i % COLUMNS) as f32 * side,
                    (i / COLUMNS) as f32 * side,
                    side,
                    side,
                );
                items.draw(
                    canvas,
                    part,
                    Rect::new(center - size / 2.0, top, size, size),
                );
            }
            if *count > 1 {
                let text = format!("{count}");
                let (width, _) = canvas.measure(font(&text), 16.0, &text, 90.0);
                let width = (width + 12.0).max(22.0);
                let badge = Rect::new(
                    (center + size / 2.0 - width + 5.0).min(cell.x + cell.width - width),
                    top + size - 20.0,
                    width,
                    22.0,
                );
                canvas.fill_round(badge, 11.0, OUTLINE, 1.0);
                let at = (badge.x, badge.y + 1.0);
                canvas.text(font(&text), 16.0, &text, at, width, true, PAPER, 1);
            }
            if is_large {
                let at = (cell.x + 3.0, top + size + 5.0);
                let width = cell.width - 6.0;
                canvas.text(font(name), 15.0, name, at, width, true, PAPER, 2);
            }
        }
        if is_large && all_rows > rows {
            // How far down this is
            let track = Rect::new(front.x + front.width - 9.0, inner.y, 4.0, inner.height);
            canvas.fill_round(track, 2.0, DARK_CLOTH, 1.0);
            let part = track.height / all_rows as f32;
            let thumb = Rect::new(
                track.x,
                track.y + part * first as f32,
                4.0,
                part * rows as f32,
            );
            canvas.fill_round(thumb, 2.0, PAPER, 1.0);
        }
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn touch(&mut self, action: i32, at: (f32, f32)) {
        const DOWN: i32 = 0;
        const UP: i32 = 1;
        const MOVE: i32 = 2;
        match action {
            DOWN => {
                self.touch = Some(Touch {
                    start: at,
                    last: at,
                    is_drag: false,
                });
            }
            MOVE => {
                let Some(touch) = &mut self.touch else {
                    return;
                };
                let moved = (at.0 - touch.last.0, at.1 - touch.last.1);
                if !touch.is_drag && (at.0 - touch.start.0).hypot(at.1 - touch.start.1) < 9.0 {
                    return;
                }
                touch.is_drag = true;
                match &mut self.view {
                    View::Map(x, y) => {
                        touch.last = at;
                        if let (Some(map), Some(place)) = (&self.map, self.map_place) {
                            let part = map_part((map.width, map.height), place, (*x, *y));
                            let zoom = place.width / part.width;
                            // Start from what's visible, not from beyond the edge.
                            let middle = |start: f32, length: f32, moved: f32, all: usize| {
                                (start + length / 2.0 - moved / zoom) / all as f32
                            };
                            *x = middle(part.x, part.width, moved.0, map.width);
                            *y = middle(part.y, part.height, moved.1, map.height);
                            self.has_changed = true;
                        }
                    }
                    View::Bag => {
                        const ROW: f32 = 60.0;
                        if moved.1.abs() >= ROW {
                            touch.last = at;
                            let last = self
                                .facts
                                .items
                                .len()
                                .div_ceil(LARGE_COLUMNS)
                                .saturating_sub(1);
                            self.row = if moved.1 < 0.0 {
                                (self.row + 1).min(last)
                            } else {
                                self.row.saturating_sub(1)
                            };
                            self.has_changed = true;
                        }
                    }
                    View::Both => (),
                }
            }
            UP => {
                let Some(touch) = self.touch.take() else {
                    return;
                };
                if touch.is_drag {
                    return;
                }
                let is_in = |place: Option<Rect>| place.is_some_and(|place| place.contains(at));
                self.view = match self.view {
                    View::Both if is_in(self.map_place) => {
                        let (x, y) = self.facts.pin.unwrap_or((0.5, 0.5));
                        View::Map(x, y)
                    }
                    View::Both if is_in(self.bag_place) && !self.facts.items.is_empty() => {
                        self.row = 0;
                        View::Bag
                    }
                    _ => View::Both,
                };
                self.has_changed = true;
            }
            _ => self.touch = None,
        }
    }
}

/// Which part of the map is visible in the larger view, in pixels
fn map_part((width, height): (usize, usize), place: Rect, middle: (f32, f32)) -> Rect {
    let (width, height) = (width as f32, height as f32);
    // As large as possible without a gap at the top or bottom
    let zoom = (place.height / height).max(place.width / width);
    let size = (place.width / zoom, place.height / zoom);
    Rect::new(
        (middle.0 * width - size.0 / 2.0).clamp(0.0, (width - size.0).max(0.0)),
        (middle.1 * height - size.1 / 2.0).clamp(0.0, (height - size.1).max(0.0)),
        size.0,
        size.1,
    )
}

fn group_digits(number: i32) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if number < 0 {
        text.insert(0, '-');
    }
    text
}

/// Draw the second screen. `pixels` gets red, green, blue and alpha. Returns
/// [false] if nothing has changed.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn draw(width: usize, height: usize, is_new: bool, pixels: &mut [u8]) -> bool {
    let news = {
        let mut news = NEWS.lock().unwrap();
        News {
            facts: news.facts.take(),
            images: std::mem::take(&mut news.images),
        }
    };
    let mut state = STATE.lock().unwrap();
    state.update(news);
    if !std::mem::take(&mut state.has_changed) && !is_new {
        return false;
    }
    let mut canvas = Canvas::new(width, height, width as f32 / WIDTH);
    state.draw(&mut canvas);
    std::mem::drop(state);
    for (to, from) in pixels
        .chunks_exact_mut(4)
        .zip(canvas.pixels.chunks_exact(4))
    {
        to.copy_from_slice(&[from[2], from[1], from[0], 255]);
    }
    true
}

#[cfg(target_os = "android")]
mod java {
    use super::*;
    use std::ffi::c_void;

    #[no_mangle]
    pub extern "C" fn Java_com_scouted444_ipain_SecondScreen_isSupported(
        _env: *mut c_void,
        _class: *mut c_void,
    ) -> bool {
        IS_SUPPORTED.load(Ordering::Relaxed)
    }
    #[no_mangle]
    pub extern "C" fn Java_com_scouted444_ipain_SecondScreen_setWanted(
        _env: *mut c_void,
        _class: *mut c_void,
        is_wanted: bool,
    ) {
        IS_WANTED.store(is_wanted, Ordering::Relaxed);
    }
    #[no_mangle]
    pub extern "C" fn Java_com_scouted444_ipain_SecondScreen_touch(
        _env: *mut c_void,
        _class: *mut c_void,
        action: i32,
        x: f32,
        y: f32,
    ) {
        STATE.lock().unwrap().touch(action, (x * WIDTH, y * WIDTH));
    }
    /// `pixels` is a direct `ByteBuffer`.
    #[no_mangle]
    pub unsafe extern "C" fn Java_com_scouted444_ipain_SecondScreen_draw(
        env: *mut *const *const c_void,
        _class: *mut c_void,
        width: i32,
        height: i32,
        is_new: bool,
        pixels: *mut c_void,
    ) -> bool {
        // See the table of functions in jni.h.
        const GET_DIRECT_BUFFER_ADDRESS: usize = 230;
        type Get = unsafe extern "C" fn(*mut *const *const c_void, *mut c_void) -> *mut u8;
        let get: Get = std::mem::transmute(*(*env).add(GET_DIRECT_BUFFER_ADDRESS));
        let address = get(env, pixels);
        if address.is_null() || width <= 0 || height <= 0 {
            return false;
        }
        let size = (width * height * 4) as usize;
        let pixels = std::slice::from_raw_parts_mut(address, size);
        draw(width as usize, height as usize, is_new, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts() {
        let facts = Facts::parse(
            "item\t2\tHot Dog\nitem\t1\tApple\ncoins\t1234\nplace\tHome\npin\t2770\t7045\n",
        );
        assert_eq!(facts.items, [(2, "Hot Dog".into()), (1, "Apple".into())]);
        assert_eq!((facts.coins, facts.place.as_str()), (Some(1234), "Home"));
        assert_eq!(facts.pin, Some((0.277, 0.7045)));
        assert!(!facts.is_waiting && !facts.has_no_map);
        assert!(Facts::parse("waiting\n").is_waiting);
        // Somewhere that isn't on the map
        assert_eq!(Facts::parse("pin\t-39770\t28187\nnomap").pin, None);
        assert_eq!(group_digits(1234567), "1,234,567");
        assert_eq!(group_digits(-999), "-999");
    }

    #[test]
    fn news() {
        let news = |text: &str| News {
            facts: Some(Facts::parse(text)),
            images: vec![(0, 1, 2, vec![1, 1, 1, 1, 2, 2, 2, 2])],
        };
        let mut state = State::new();
        state.update(news("place\tHome\n"));
        assert_eq!(state.items.as_ref().unwrap().pixels, [[2; 4], [1; 4]]);
        // Loading the next area
        state.update(news("waiting\n"));
        assert_eq!(state.facts.place, "Home");
        state.update(news("place\tTown\n"));
        assert_eq!(state.facts.place, "Town");
        assert!(state.waiting_since.is_none());
    }

    #[test]
    fn views() {
        let mut state = State::new();
        state.facts = Facts::parse("item\t2\tHot Dog\npin\t9000\t9000\n");
        state.map = Some(Picture {
            width: 240,
            height: 136,
            pixels: vec![[1, 2, 3, 255]; 240 * 136],
        });
        let mut canvas = Canvas::new(310, 270, 0.5);
        state.draw(&mut canvas);
        let tap = |state: &mut State, at| {
            state.touch(0, at);
            state.touch(1, at);
        };
        tap(&mut state, (300.0, 100.0));
        assert_eq!(state.view, View::Map(0.9, 0.9));
        state.draw(&mut canvas);
        // Drag it to the right, until its left edge
        state.touch(0, (100.0, 100.0));
        for x in 1..40 {
            state.touch(2, (100.0 + x as f32 * 50.0, 100.0));
        }
        state.touch(1, (2000.0, 100.0));
        let View::Map(x, _) = state.view else {
            panic!();
        };
        assert!(x < 0.5);
        tap(&mut state, (300.0, 100.0));
        assert_eq!(state.view, View::Both);
        state.draw(&mut canvas);
        tap(&mut state, (300.0, 480.0));
        assert_eq!(state.view, View::Bag);
        state.draw(&mut canvas);
        tap(&mut state, (300.0, 480.0));
        assert_eq!(state.view, View::Both);
    }

    /// For looking at it: IPAIN_ITEMS and IPAIN_MAP are raw images like those
    /// from the game, and IPAIN_FACTS is the text.
    #[test]
    #[ignore]
    fn picture() {
        let read = |name: &str, width: usize| {
            let bytes = std::fs::read(std::env::var(name).unwrap()).unwrap();
            let height = bytes.len() / 4 / width;
            Some(Picture::from_unity(width, height, &bytes))
        };
        let mut state = State::new();
        state.facts = Facts::parse(&std::env::var("IPAIN_FACTS").unwrap().replace('|', "\n"));
        state.items = read("IPAIN_ITEMS", 1056);
        state.map = read("IPAIN_MAP", 1200);
        for (name, view) in [
            ("both", View::Both),
            ("bag", View::Bag),
            ("map", View::Map(0.277, 0.7)),
        ] {
            state.view = view;
            let mut canvas = Canvas::new(1240, 1080, 2.0);
            for _ in 0..2 {
                let start = Instant::now();
                state.draw(&mut canvas);
                println!("{name} {:?}", start.elapsed());
            }
            let mut bytes = b"P6 1240 1080 255\n".to_vec();
            for pixel in canvas.pixels.chunks_exact(4) {
                bytes.extend([pixel[2], pixel[1], pixel[0]]);
            }
            std::fs::write(format!("/tmp/second_{name}.ppm"), bytes).unwrap();
        }
    }
}
