/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The window that opens when iPain is started without an app: a library of
//! apps that can be added, started and removed.
//!
//! Every app runs in its own process. That way, one that crashes can't take
//! this window with it, and its log can be used to explain what happened.

mod canvas;
mod library;

use crate::image::Image;
use canvas::{mix, Canvas, Color, Fonts, Picture, Rect};
use library::{App, LastRun, Verdict};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};

// The home screen has the blue of the phone in iPain's icon, and the bar and
// the sheet look like the ones that apps had in the time of such phones.
const HOME_TOP: Color = (58, 116, 189);
const HOME_BOTTOM: Color = (22, 52, 104);
const LABEL_SHADOW: Color = (13, 32, 68);
const BAR_TOP: Color = (178, 191, 208);
const BAR_BOTTOM: Color = (108, 131, 161);
const BAR_LINE: Color = (43, 57, 78);
const STEEL: Color = (84, 111, 148);
const SHEET: Color = (203, 210, 219);
const SHEET_STRIPE: Color = (197, 204, 214);
const SHEET_TEXT: Color = (64, 76, 98);
const ROW_LINE: Color = (171, 175, 181);
const ROW_VALUE: Color = (50, 79, 133);
const WHITE: Color = (255, 255, 255);
const TEXT: Color = (20, 22, 26);
const GREEN: Color = (66, 145, 46);
const RED: Color = (178, 44, 32);
const GREY: Color = (138, 146, 158);

const BAR_HEIGHT: f32 = 48.0;
const MESSAGE_HEIGHT: f32 = 38.0;
const SHEET_WIDTH: f32 = 308.0;
const CELL: (f32, f32) = (122.0, 134.0);
const ICON: f32 = 76.0;
const LARGE_ICON: f32 = 88.0;
/// How round the corners of icons are, relative to their size
const ICON_RADIUS: f32 = 0.175;
/// Space around the icons on the home screen
const MARGIN: f32 = 18.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Add,
    Select(usize),
    Play,
    Stop,
    ShowLog,
    Remove,
    CloseMessage,
}

enum Request {
    Inspect(Vec<PathBuf>),
    Add(PathBuf, Vec<(String, PathBuf)>),
}
enum Response {
    Found(Box<App>),
    Added(Box<App>),
    Failed(String),
    Idle,
}

struct Library {
    fonts: Fonts,
    apps: Vec<App>,
    /// Icons in both sizes, by path
    pictures: HashMap<PathBuf, [Picture; 2]>,
    selected: Option<PathBuf>,
    last_run: Option<LastRun>,
    running: HashMap<PathBuf, Child>,
    /// What went wrong or is happening
    message: Option<String>,
    is_busy: bool,
    scroll: f32,
    mouse: (f32, f32),
    buttons: Vec<(Rect, Action)>,
    pressed: Option<Action>,
    /// The empty home screen, because it takes a while to draw
    home: Option<Canvas>,
    requests: Sender<Request>,
    responses: Receiver<Response>,
}

/// Reads apps in the background, because they can be large.
fn worker(requests: Receiver<Request>, responses: Sender<Response>) {
    while let Ok(request) = requests.recv() {
        match request {
            Request::Inspect(paths) => {
                for path in paths {
                    let _ = responses.send(match library::inspect(&path) {
                        Ok(app) => Response::Found(Box::new(app)),
                        Err(e) => Response::Failed(format!(
                            "{}: {e}",
                            path.file_name().unwrap_or_default().to_string_lossy()
                        )),
                    });
                }
            }
            Request::Add(path, existing) => {
                let _ = responses.send(match library::add(&path, &existing) {
                    Ok(app) => Response::Added(Box::new(app)),
                    Err(e) => Response::Failed(e),
                });
            }
        }
        let _ = responses.send(Response::Idle);
    }
}

/// Let the user pick a file, if there is a way to do that.
fn choose_files() -> Result<Vec<PathBuf>, String> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        Ok(rfd::FileDialog::new()
            .set_title("Add app")
            .add_filter("iPhone apps", &["ipa"])
            .pick_files()
            .unwrap_or_default())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let output = Command::new("zenity")
            .args(["--file-selection", "--multiple", "--separator=\n"])
            .args(["--title=Add app", "--file-filter=iPhone apps | *.ipa"])
            .output()
            .map_err(|_| "Drag an .ipa file into this window to add it.".to_string())?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(PathBuf::from)
            .collect())
    }
}

/// An icon for apps that don't have one: plain blue, with a letter on it later
fn placeholder_icon() -> Image {
    let mut pixels = Vec::with_capacity(120 * 120 * 4);
    for y in 0..120 {
        let (r, g, b) = mix((120, 146, 184), (62, 86, 126), y as f32 / 119.0);
        pixels.extend([r, g, b, 255].repeat(120));
    }
    let mut image = Image::from_pixel_vec(pixels, (120, 120));
    image.round_corners(120.0 * ICON_RADIUS, true, false);
    image
}

/// Put the first letter of an app's name on a placeholder.
fn draw_initial(canvas: &mut Canvas, fonts: &Fonts, name: &str, (x, y): (f32, f32), size: f32) {
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    let font_size = size * 0.5 * fonts.size_factor;
    let height = canvas.measure(&fonts.bold, font_size, &initial, size).1;
    let y = y + (size - height) / 2.0;
    for (y, color) in [(y - 1.0, (44, 62, 94)), (y, WHITE)] {
        canvas.text(
            &fonts.bold,
            font_size,
            &initial,
            (x, y),
            size,
            true,
            color,
            1,
        );
    }
}

/// Text about missing things, with the names of the first few
fn list_missing(missing: &[String], shown: usize) -> String {
    let more = missing.len() - shown;
    if shown == 0 {
        let things = if more == 1 { "thing" } else { "things" };
        return format!("iPain doesn't have {more} {things} it asked for. The log has a list.");
    }
    let mut text = format!("iPain doesn't have:\n{}", missing[..shown].join("\n"));
    match more {
        0 => (),
        1 => text.push_str("\n(1 more is in the log)"),
        more => text.push_str(&format!("\n({more} more are in the log)")),
    }
    text
}

/// The home screen without apps: iPain's icon has round squares on blue, and
/// so does this, but large and faint.
fn draw_home(canvas: &mut Canvas) {
    let (width, height) = canvas.size();
    let all = Rect::new(0.0, 0.0, width, height);
    canvas.gradient(all, 0.0, HOME_TOP, HOME_BOTTOM, 1.0);
    let (size, step) = (196.0, 232.0);
    let line = canvas.hairline();
    for column in 0..=(width / step) as usize {
        for row in 0..=(height / step + 1.0) as usize {
            // Every second column is lower, or it would look like a table.
            let offset = if column % 2 == 0 { -150.0 } else { -34.0 };
            let x = column as f32 * step - 56.0;
            let square = Rect::new(x, row as f32 * step + offset, size, size);
            let strength = [0.05, 0.085, 0.035][(column * 2 + row) % 3];
            canvas.fill_round(square, size * ICON_RADIUS, WHITE, strength);
            let inner = Rect::new(x, square.y + line, size, size);
            canvas.fill_round(inner, size * ICON_RADIUS, HOME_BOTTOM, 0.10);
        }
    }
    // A bit of noise, so that the gradient doesn't have visible steps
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

impl Library {
    fn new() -> Library {
        let (requests, receiver) = std::sync::mpsc::channel();
        let (sender, responses) = std::sync::mpsc::channel();
        std::thread::spawn(move || worker(receiver, sender));
        let paths = library::list();
        let is_busy = !paths.is_empty();
        if is_busy {
            requests.send(Request::Inspect(paths)).unwrap();
        }
        Library {
            fonts: Fonts::load(),
            apps: Vec::new(),
            pictures: HashMap::new(),
            selected: None,
            last_run: None,
            running: HashMap::new(),
            message: None,
            is_busy,
            scroll: 0.0,
            mouse: (-1.0, -1.0),
            buttons: Vec::new(),
            pressed: None,
            home: None,
            requests,
            responses,
        }
    }

    fn selected_app(&self) -> Option<&App> {
        let selected = self.selected.as_ref()?;
        self.apps.iter().find(|app| app.path == *selected)
    }
    fn select(&mut self, path: Option<PathBuf>) {
        self.selected = path;
        self.last_run = self.selected_app().and_then(library::last_run);
    }

    fn select_last_played(&mut self) {
        let played = |app: &&App| {
            let modified = std::fs::metadata(library::log_path(app)).and_then(|log| log.modified());
            modified.ok()
        };
        // max_by_key() would prefer the last one if none was played.
        let path = self.apps.iter().rev().max_by_key(played);
        self.select(path.map(|app| app.path.clone()));
    }

    fn insert(&mut self, app: App) {
        self.pictures.remove(&app.path);
        self.apps
            .retain(|other| other.path != app.path && other.identifier != app.identifier);
        self.apps.push(app);
        self.apps
            .sort_by_key(|app| (app.name.to_lowercase(), app.identifier.clone()));
    }

    fn add(&mut self, path: PathBuf) {
        let existing = self
            .apps
            .iter()
            .map(|app| (app.identifier.clone(), app.path.clone()))
            .collect();
        self.is_busy = true;
        self.message = Some(format!(
            "Adding {}…",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        self.requests.send(Request::Add(path, existing)).unwrap();
    }

    fn play(&mut self) -> Result<(), String> {
        let Some(app) = self.selected_app() else {
            return Ok(());
        };
        if app.is_encrypted || self.running.contains_key(&app.path) {
            return Ok(());
        }
        let failed = |e: std::io::Error| format!("Couldn't start {}: {e}", app.name);
        let log = library::log_path(app);
        std::fs::create_dir_all(log.parent().unwrap()).map_err(failed)?;
        let child = Command::new(std::env::current_exe().map_err(failed)?)
            .arg(&app.path)
            .arg("--no-error-popup")
            .env(crate::log::LOG_FILE_VARIABLE, &log)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let path = app.path.clone();
        self.running.insert(path, child);
        self.last_run = None;
        self.message = None;
        Ok(())
    }

    /// Check for apps that aren't running anymore, and news from [worker].
    fn update(&mut self) -> bool {
        let mut changed = false;
        let mut ended = Vec::new();
        self.running.retain(|path, child| match child.try_wait() {
            Ok(None) => true,
            result => {
                let success = result.is_ok_and(|status| status.is_some_and(|s| s.success()));
                ended.push((path.clone(), success));
                false
            }
        });
        for (path, success) in ended {
            changed = true;
            let Some(app) = self.apps.iter().find(|app| app.path == path) else {
                continue;
            };
            let name = app.name.clone();
            let mut last_run = library::last_run(app).unwrap_or_default();
            if success {
                last_run.crash = None;
            } else {
                self.message = Some(format!("{name} has stopped unexpectedly."));
                last_run
                    .crash
                    .get_or_insert("iPain itself has crashed.".to_string());
                self.selected = Some(path.clone());
            }
            if self.selected.as_ref() == Some(&path) {
                self.last_run = Some(last_run);
            }
        }
        while let Ok(response) = self.responses.try_recv() {
            changed = true;
            match response {
                Response::Found(app) => self.insert(*app),
                Response::Added(app) => {
                    let path = app.path.clone();
                    self.message = None;
                    self.insert(*app);
                    self.select(Some(path));
                }
                Response::Failed(e) => self.message = Some(e),
                Response::Idle => {
                    self.is_busy = false;
                    // Clicking an icon shouldn't move the others, so the sheet
                    // is always there. Start with what was played last.
                    if self.selected_app().is_none() {
                        self.select_last_played();
                    }
                }
            }
        }
        changed
    }

    fn perform(&mut self, action: Action, window: &sdl2::video::Window) {
        let result = match action {
            Action::Add => choose_files().map(|files| {
                for file in files {
                    self.add(file);
                }
            }),
            Action::Select(i) => {
                let path = self.apps.get(i).map(|app| app.path.clone());
                self.select(path);
                Ok(())
            }
            Action::Play => self.play(),
            Action::Stop => {
                if let Some(child) = self
                    .selected
                    .as_ref()
                    .and_then(|path| self.running.remove(path))
                {
                    let mut child = child;
                    let _ = child.kill();
                    let _ = child.wait();
                    self.select(self.selected.clone());
                }
                Ok(())
            }
            Action::ShowLog => self.show_log(),
            Action::Remove => self.remove(window),
            Action::CloseMessage => {
                self.message = None;
                Ok(())
            }
        };
        if let Err(e) = result {
            self.message = Some(e);
        }
    }

    fn show_log(&self) -> Result<(), String> {
        let Some(app) = self.selected_app() else {
            return Ok(());
        };
        let path = library::log_path(app)
            .canonicalize()
            .map_err(|_| "There's no log yet.".to_string())?;
        let path = path.to_string_lossy();
        // Other programs on Windows don't understand this prefix.
        let path = path.strip_prefix("\\\\?\\").unwrap_or(&path);
        sdl2::url::open_url(&format!("file:///{}", path.trim_start_matches('/')))
            .map_err(|e| format!("Couldn't open {path}: {e}"))
    }

    fn remove(&mut self, window: &sdl2::video::Window) -> Result<(), String> {
        use sdl2::messagebox::*;
        let Some(app) = self.selected_app() else {
            return Ok(());
        };
        let button = |id, text, flags| ButtonData {
            flags,
            button_id: id,
            text,
        };
        let buttons = [
            button(1, "Remove", MessageBoxButtonFlag::NOTHING),
            button(0, "Cancel", MessageBoxButtonFlag::ESCAPEKEY_DEFAULT),
        ];
        let clicked = show_message_box(
            MessageBoxFlag::WARNING,
            &buttons,
            "Remove app",
            &format!(
                "Remove {} from iPain? The file you added it from stays where it is, and so do \
                 saved games.",
                app.name
            ),
            Some(window),
            None,
        );
        if !matches!(clicked, Ok(ClickedButton::CustomButton(button)) if button.button_id == 1) {
            return Ok(());
        }
        library::remove(app)?;
        let path = app.path.clone();
        self.apps.retain(|app| app.path != path);
        self.select_last_played();
        Ok(())
    }

    /// Number of columns, and how much space they have
    fn grid(&self, width: f32) -> (usize, f32) {
        let space = width
            - if self.selected_app().is_some() {
                SHEET_WIDTH
            } else {
                0.0
            };
        (((space - MARGIN * 2.0) / CELL.0).max(1.0) as usize, space)
    }
    fn top(&self) -> f32 {
        BAR_HEIGHT
            + if self.message.is_some() {
                MESSAGE_HEIGHT
            } else {
                0.0
            }
    }

    fn button(&mut self, canvas: &mut Canvas, rect: Rect, text: &str, action: Action, base: Color) {
        let hover = rect.contains(self.mouse);
        let pressed = hover && self.pressed == Some(action);
        let base = match (pressed, hover) {
            (true, _) => mix(base, (0, 0, 0), 0.28),
            (_, true) => mix(base, WHITE, 0.10),
            _ => base,
        };
        let line = canvas.hairline();
        let radius = if rect.height > 36.0 { 8.0 } else { 5.0 };
        // It's pressed into what's around it, so there's light on the lower edge.
        let below = Rect::new(rect.x, rect.y + line, rect.width, rect.height);
        canvas.fill_round(below, radius, WHITE, 0.45);
        canvas.fill_round(rect, radius, mix(base, (0, 0, 0), 0.45), 1.0);
        let inner = rect.inset(line);
        let light = mix(base, WHITE, if pressed { 0.05 } else { 0.38 });
        canvas.gradient(inner, radius - line, light, base, 1.0);
        let half = Rect::new(
            inner.x,
            inner.y + inner.height / 2.0,
            inner.width,
            inner.height / 2.0,
        );
        canvas.fill_round(half, radius - line, mix(base, (0, 0, 0), 0.5), 0.13);

        let font = &self.fonts.bold;
        let size = if rect.height > 36.0 { 16.0 } else { 12.5 } * self.fonts.size_factor;
        let height = canvas.measure(font, size, text, rect.width).1;
        let y = rect.y + (rect.height - height) / 2.0;
        for (y, color) in [(y - 1.0, mix(base, (0, 0, 0), 0.5)), (y, WHITE)] {
            canvas.text(font, size, text, (rect.x, y), rect.width, true, color, 1);
        }
        self.buttons.push((rect, action));
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let (width, _) = canvas.size();
        let size = self.fonts.size_factor;
        self.buttons.clear();
        let is_right_size =
            |home: &Canvas| (home.width, home.height) == (canvas.width, canvas.height);
        if !self.home.as_ref().is_some_and(is_right_size) {
            let mut home = Canvas::new(canvas.width, canvas.height, canvas.scale);
            draw_home(&mut home);
            self.home = Some(home);
        }
        canvas
            .pixels
            .copy_from_slice(&self.home.as_ref().unwrap().pixels);
        self.draw_icons(canvas);
        self.draw_sheet(canvas);

        // Bar at the top
        let line = canvas.hairline();
        let bar = Rect::new(0.0, 0.0, width, BAR_HEIGHT);
        canvas.shadow(bar, 0.0, 7.0, LABEL_SHADOW, 0.7);
        canvas.gradient(bar, 0.0, BAR_TOP, BAR_BOTTOM, 1.0);
        canvas.fill(Rect::new(0.0, 0.0, width, line), mix(BAR_TOP, WHITE, 0.5));
        canvas.fill(Rect::new(0.0, BAR_HEIGHT - line, width, line), BAR_LINE);
        self.buttons
            .retain(|(rect, _)| rect.y + rect.height > BAR_HEIGHT);
        let title_size = 20.0 * size;
        let title_height = canvas
            .measure(&self.fonts.bold, title_size, "iPain", width)
            .1;
        let y = (BAR_HEIGHT - title_height) / 2.0;
        for (y, color) in [(y - 1.0, (62, 80, 108)), (y, WHITE)] {
            canvas.text(
                &self.fonts.bold,
                title_size,
                "iPain",
                (0.0, y),
                width,
                true,
                color,
                1,
            );
        }
        self.button(
            canvas,
            Rect::new(10.0, 9.0, 84.0, 30.0),
            "Add app",
            Action::Add,
            STEEL,
        );

        if let Some(message) = self.message.clone() {
            let rect = Rect::new(0.0, BAR_HEIGHT, width, MESSAGE_HEIGHT);
            canvas.gradient(rect, 0.0, (52, 58, 68), (28, 32, 40), 0.95);
            canvas.fill(Rect::new(0.0, self.top() - line, width, line), (8, 10, 14));
            let font = &self.fonts.regular;
            let font_size = 13.0 * size;
            let height = canvas.measure(font, font_size, "A", width).1;
            let y = BAR_HEIGHT + (MESSAGE_HEIGHT - height) / 2.0;
            canvas.text(
                font,
                font_size,
                &message,
                (16.0, y),
                width - 100.0,
                false,
                WHITE,
                1,
            );
            if !self.is_busy {
                let rect = Rect::new(width - 66.0, BAR_HEIGHT + 6.0, 54.0, 26.0);
                self.button(canvas, rect, "OK", Action::CloseMessage, (84, 92, 106));
            }
        }
    }

    /// Text on the home screen: white, with a shadow
    fn label(&self, canvas: &mut Canvas, size: f32, text: &str, at: (f32, f32), width: f32) {
        let size = size * self.fonts.size_factor;
        for (down, strength, color) in [
            (2.0, 0.35, LABEL_SHADOW),
            (1.5, 0.35, LABEL_SHADOW),
            (1.0, 0.6, LABEL_SHADOW),
            (0.0, 1.0, WHITE),
        ] {
            canvas.text_strength = strength;
            let at = (at.0, at.1 + down);
            canvas.text(&self.fonts.bold, size, text, at, width, true, color, 1);
        }
    }

    fn draw_icons(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let top = self.top();
        let (columns, space) = self.grid(width);
        if self.apps.is_empty() {
            // Places for apps, to drop them on
            let middle = (space / 2.0, top + (height - top) * 0.40);
            for i in 0..3 {
                let x = middle.0 + (i as f32 - 1.5) * (ICON + 22.0) + 11.0;
                let place = Rect::new(x, middle.1 - ICON, ICON, ICON);
                let radius = ICON * ICON_RADIUS;
                let line = canvas.hairline();
                canvas.fill_round(
                    Rect::new(x, place.y + line, ICON, ICON),
                    radius,
                    WHITE,
                    0.25,
                );
                canvas.gradient(place, radius, (20, 46, 92), (38, 78, 138), 0.9);
            }
            let (title, help) = if self.is_busy {
                ("Reading your apps…", "")
            } else {
                (
                    "Drop an .ipa file here",
                    "or click Add app. iPain keeps its own copy.",
                )
            };
            self.label(canvas, 21.0, title, (0.0, middle.1 + 28.0), space);
            self.label(canvas, 13.0, help, (0.0, middle.1 + 62.0), space);
            return;
        }
        let rows = self.apps.len().div_ceil(columns);
        let largest = (rows as f32 * CELL.1 + MARGIN * 2.0 - (height - top)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, largest);
        let cell_width = (space - MARGIN * 2.0) / columns as f32;
        for i in 0..self.apps.len() {
            let x = MARGIN + (i % columns) as f32 * cell_width;
            let y = top + MARGIN + (i / columns) as f32 * CELL.1 - self.scroll;
            let cell = Rect::new(x, y, cell_width, CELL.1);
            self.buttons.push((cell, Action::Select(i)));
            if y > height || y + CELL.1 < 0.0 {
                continue;
            }
            let app = &self.apps[i];
            let scale = canvas.scale;
            self.pictures.entry(app.path.clone()).or_insert_with(|| {
                let placeholder;
                let icon = match &app.icon {
                    Some(icon) => icon,
                    None => {
                        placeholder = placeholder_icon();
                        &placeholder
                    }
                };
                [ICON, LARGE_ICON].map(|size| Picture::new(icon, (size * scale).round() as usize))
            });
            let is_running = self.running.contains_key(&app.path);
            let is_pressed = self.pressed == Some(Action::Select(i));
            let icon = Rect::new(x + (cell_width - ICON) / 2.0, y + 10.0, ICON, ICON);
            let radius = ICON * ICON_RADIUS;
            if self.selected.as_ref() == Some(&app.path) {
                canvas.shadow(icon.inset(-5.0), radius + 5.0, 9.0, WHITE, 0.55);
                canvas.fill_round(icon.inset(-3.0), radius + 3.0, WHITE, 1.0);
            } else {
                let below = Rect::new(icon.x, icon.y + 3.0, ICON, ICON);
                canvas.shadow(below, radius, 6.0, LABEL_SHADOW, 0.65);
            }
            // iOS puts icons with transparent parts on black.
            canvas.fill_round(icon.inset(1.0), radius + 1.0, (0, 0, 0), 1.0);
            canvas.picture(&self.pictures[&app.path][0], icon.x, icon.y, 1.0);
            if app.icon.is_none() {
                draw_initial(canvas, &self.fonts, &app.name, (icon.x, icon.y), ICON);
            }
            if is_pressed || (app.is_encrypted && !is_running) {
                canvas.fill_round(icon, radius, (0, 0, 0), 0.45);
            }
            let below = icon.y + ICON + 7.0;
            self.label(canvas, 12.5, &app.name, (x + 4.0, below), cell_width - 8.0);
            if is_running {
                // Like the badges on a phone's home screen
                let badge = Rect::new(icon.x + ICON - 13.0, icon.y - 9.0, 22.0, 22.0);
                let under = Rect::new(badge.x, badge.y + 2.0, badge.width, badge.height);
                canvas.shadow(under, 11.0, 3.0, LABEL_SHADOW, 0.6);
                canvas.fill_round(badge, 11.0, WHITE, 1.0);
                canvas.gradient(badge.inset(2.0), 9.0, (128, 205, 96), GREEN, 1.0);
                self.triangle(canvas, (badge.x + 8.5, badge.y + 6.5), 9.0, WHITE);
            }
        }
    }

    /// A triangle that points to the right
    fn triangle(&self, canvas: &mut Canvas, (x, y): (f32, f32), size: f32, color: Color) {
        let line = canvas.hairline();
        let mut row = 0.0;
        while row < size {
            let width = size * 0.85 * (1.0 - ((row + line / 2.0) / size * 2.0 - 1.0).abs());
            canvas.fill(Rect::new(x, y + row, width, line), color);
            row += line;
        }
    }

    /// Text on the sheet, with light on its lower edge
    fn sheet_text(
        &self,
        canvas: &mut Canvas,
        (size, is_bold): (f32, bool),
        text: &str,
        (x, y): (f32, f32),
        width: f32,
        (color, max_lines): (Color, usize),
    ) -> f32 {
        let font = if is_bold {
            &self.fonts.bold
        } else {
            &self.fonts.regular
        };
        let size = size * self.fonts.size_factor;
        let line = canvas.hairline();
        let light = mix(SHEET, WHITE, 0.75);
        canvas.text(
            font,
            size,
            text,
            (x, y + line),
            width,
            false,
            light,
            max_lines,
        );
        canvas.text(font, size, text, (x, y), width, false, color, max_lines)
    }

    /// A white box for rows
    fn group(&self, canvas: &mut Canvas, rect: Rect) {
        let line = canvas.hairline();
        let below = Rect::new(rect.x, rect.y + line, rect.width, rect.height);
        canvas.fill_round(below, 9.0, WHITE, 0.7);
        canvas.bordered(rect, 9.0, (251, 252, 253), ROW_LINE);
    }

    fn draw_sheet(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let size = self.fonts.size_factor;
        let top = self.top();
        let left = width - SHEET_WIDTH;
        let Some(app) = self.selected_app() else {
            return;
        };
        let sheet = Rect::new(left, 0.0, SHEET_WIDTH, height);
        canvas.shadow(sheet, 0.0, 12.0, LABEL_SHADOW, 0.9);
        canvas.fill(sheet, SHEET);
        let mut stripe = left;
        while stripe < width {
            canvas.fill(Rect::new(stripe, top, 2.0, height - top), SHEET_STRIPE);
            stripe += 7.0;
        }
        let (x, inner) = (left + 16.0, SHEET_WIDTH - 32.0);
        let mut y = top + 18.0;

        let icon = Rect::new(x, y, LARGE_ICON, LARGE_ICON);
        let radius = LARGE_ICON * ICON_RADIUS;
        let below = Rect::new(x, y + 3.0, LARGE_ICON, LARGE_ICON);
        canvas.shadow(below, radius, 6.0, (40, 50, 70), 0.55);
        if let Some([_, picture]) = self.pictures.get(&app.path) {
            canvas.fill_round(icon.inset(1.0), radius + 1.0, (0, 0, 0), 1.0);
            canvas.picture(picture, x, y, 1.0);
        }
        if app.icon.is_none() {
            draw_initial(canvas, &self.fonts, &app.name, (icon.x, icon.y), LARGE_ICON);
        }
        let beside = (x + LARGE_ICON + 14.0, inner - LARGE_ICON - 14.0);
        let name_height = canvas
            .measure(&self.fonts.bold, 18.0 * size, &app.name, beside.1)
            .1;
        let version = format!("Version {}", app.version);
        let line_height = canvas
            .measure(&self.fonts.regular, 12.5 * size, "A", inner)
            .1;
        let used = name_height.min(line_height * 3.2) + 4.0 + line_height;
        let at = y + ((LARGE_ICON - used) / 2.0).max(0.0);
        let used = self.sheet_text(
            canvas,
            (18.0, true),
            &app.name,
            (beside.0, at),
            beside.1,
            (TEXT, 2),
        );
        let at = (beside.0, at + used + 4.0);
        self.sheet_text(
            canvas,
            (12.5, false),
            &version,
            at,
            beside.1,
            (SHEET_TEXT, 1),
        );
        y += LARGE_ICON + 18.0;

        let is_running = self.running.contains_key(&app.path);
        let is_encrypted = app.is_encrypted;
        let reason = app.reason.clone();
        let mut facts = vec![("Processor", app.kind.to_string())];
        if !app.minimum_os.is_empty() {
            facts.push(("Made for", format!("iOS {} or later", app.minimum_os)));
        }
        if !is_encrypted {
            let rect = Rect::new(x, y, inner, 42.0);
            if is_running {
                self.button(canvas, rect, "Stop", Action::Stop, RED);
            } else {
                self.button(canvas, rect, "Play", Action::Play, GREEN);
            }
            y += 54.0;
        }
        let bottom = height - 54.0;
        if !reason.is_empty() {
            let at = (x + 4.0, y);
            y += self.sheet_text(
                canvas,
                (12.5, false),
                &reason,
                at,
                inner - 8.0,
                (SHEET_TEXT, 6),
            );
            y += 14.0;
        }

        let row_height = 34.0;
        let rect = Rect::new(x, y, inner, row_height * facts.len() as f32);
        if y + rect.height < bottom {
            self.group(canvas, rect);
            for (i, (name, value)) in facts.iter().enumerate() {
                let row = y + row_height * i as f32;
                if i > 0 {
                    canvas.fill(Rect::new(x, row, inner, canvas.hairline()), ROW_LINE);
                }
                let at = row + (row_height - line_height) / 2.0;
                let (regular, bold) = (&self.fonts.regular, &self.fonts.bold);
                let font_size = 12.5 * size;
                canvas.text(bold, font_size, name, (x + 12.0, at), inner, false, TEXT, 1);
                let used = canvas.measure(regular, font_size, value, inner).0;
                let at = (x + inner - 12.0 - used, at);
                canvas.text(
                    regular,
                    font_size,
                    value,
                    at,
                    used + 2.0,
                    false,
                    ROW_VALUE,
                    1,
                );
            }
            y += rect.height + 16.0;
        }

        let last_run = self.last_run.as_ref().filter(|_| !is_running);
        let has_log = last_run.is_some();
        // What's missing only matters if it didn't work.
        if let Some((crash, last_run)) =
            last_run.and_then(|last_run| Some((last_run.crash.clone()?, last_run)))
        {
            let missing = last_run.readable_missing();
            let title = "Why it stopped last time";
            if y + line_height * 3.0 + 30.0 < bottom {
                let at = (x + 4.0, y);
                y += self.sheet_text(canvas, (13.5, true), title, at, inner, (SHEET_TEXT, 1)) + 7.0;
                for is_list in [false, true] {
                    let font = &self.fonts.regular;
                    let space = ((bottom - y - 18.0) / line_height).max(0.0) as usize;
                    let most = space as f32 * line_height + 1.0;
                    let measure =
                        |text: &str| canvas.measure(font, 12.5 * size, text, inner - 24.0).1;
                    let text = if is_list {
                        // As many as there's space for
                        let lists = (0..=missing.len().min(8))
                            .rev()
                            .map(|n| list_missing(&missing, n));
                        match lists.into_iter().find(|text| measure(text) <= most) {
                            Some(text) if !missing.is_empty() => text,
                            _ => break,
                        }
                    } else {
                        crash.clone()
                    };
                    if space == 0 {
                        break;
                    }
                    let used = measure(&text).min(space as f32 * line_height);
                    self.group(canvas, Rect::new(x, y, inner, used + 18.0));
                    let (at, width) = ((x + 12.0, y + 9.0), inner - 24.0);
                    canvas.text(font, 12.5 * size, &text, at, width, false, TEXT, space);
                    y += used + 28.0;
                }
            }
        }

        let half = (inner - 10.0) / 2.0;
        let mut rect = Rect::new(x, height - 44.0, half, 30.0);
        if has_log {
            self.button(canvas, rect, "Show log", Action::ShowLog, GREY);
            rect.x += half + 10.0;
        }
        if !is_running {
            self.button(canvas, rect, "Remove", Action::Remove, GREY);
        }
    }

    fn action_at(&self, position: (f32, f32)) -> Option<Action> {
        self.buttons
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(position))
            .map(|&(_, action)| action)
    }

    fn move_selection(&mut self, by: isize) {
        let current = self
            .apps
            .iter()
            .position(|app| Some(&app.path) == self.selected.as_ref());
        let new = match current {
            Some(current) => current as isize + by,
            None => 0,
        };
        if let Some(app) = usize::try_from(new).ok().and_then(|new| self.apps.get(new)) {
            let path = app.path.clone();
            self.select(Some(path));
        }
    }
}

pub fn run() -> Result<(), String> {
    // Without this, Windows scales the window up, which makes it blurry.
    sdl2::hint::set("SDL_WINDOWS_DPI_AWARENESS", "permonitorv2");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let scale = if cfg!(target_os = "windows") {
        video
            .display_dpi(0)
            .map_or(1.0, |(_, horizontal, _)| {
                (horizontal / 96.0 * 4.0).round() / 4.0
            })
            .clamp(1.0, 4.0)
    } else {
        std::env::var("IPAIN_SCALE")
            .ok()
            .and_then(|scale| scale.parse().ok())
            .unwrap_or(1.0)
    };
    let pixels = |size: f32| (size * scale) as u32;
    let mut window = video
        .window("iPain", pixels(980.0), pixels(640.0))
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = window.set_minimum_size(pixels(640.0), pixels(480.0));
    if let Ok(icon) = Image::from_bytes(include_bytes!("../res/icon.png")) {
        crate::window::set_window_icon(&mut window, icon);
    }
    let mut events = sdl.event_pump()?;
    let mut library = Library::new();
    let mut needs_drawing = true;

    loop {
        let first = events.wait_event_timeout(100);
        let waiting: Vec<Event> = first.into_iter().chain(events.poll_iter()).collect();
        for event in waiting {
            needs_drawing = true;
            let position = |x: i32, y: i32| (x as f32 / scale, y as f32 / scale);
            match event {
                Event::Quit { .. } => return Ok(()),
                Event::MouseMotion { x, y, .. } => library.mouse = position(x, y),
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    clicks,
                    ..
                } => {
                    library.mouse = position(x, y);
                    let action = library.action_at(library.mouse);
                    library.pressed = action;
                    match action {
                        Some(Action::Select(_)) if clicks == 2 => {
                            library.perform(Action::Play, &window)
                        }
                        Some(Action::Select(_)) => library.perform(action.unwrap(), &window),
                        _ => (),
                    }
                }
                Event::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    x,
                    y,
                    ..
                } => {
                    let action = library.action_at(position(x, y));
                    let pressed = library.pressed.take();
                    if let Some(action) = action.filter(|_| action == pressed) {
                        if !matches!(action, Action::Select(_)) {
                            library.perform(action, &window);
                        }
                    }
                }
                Event::MouseWheel { y, .. } => library.scroll -= y as f32 * 48.0,
                Event::KeyDown {
                    keycode: Some(key), ..
                } => match key {
                    Keycode::Return => library.perform(Action::Play, &window),
                    Keycode::Delete => library.perform(Action::Remove, &window),
                    Keycode::Left => library.move_selection(-1),
                    Keycode::Right => library.move_selection(1),
                    Keycode::Up | Keycode::Down => {
                        let (width, _) = window.size();
                        let columns = library.grid(width as f32 / scale).0 as isize;
                        library.move_selection(if key == Keycode::Up {
                            -columns
                        } else {
                            columns
                        });
                    }
                    _ => (),
                },
                Event::DropFile { filename, .. } => library.add(PathBuf::from(filename)),
                Event::Window {
                    win_event: WindowEvent::Leave,
                    ..
                } => library.mouse = (-1.0, -1.0),
                _ => (),
            }
        }
        needs_drawing |= library.update();
        if !std::mem::take(&mut needs_drawing) {
            continue;
        }
        let mut surface = window.surface(&events)?;
        let (width, height) = surface.size();
        let mut canvas = Canvas::new(width as usize, height as usize, scale);
        library.draw(&mut canvas);
        let mut drawn = sdl2::surface::Surface::from_data(
            &mut canvas.pixels,
            width,
            height,
            width * 4,
            sdl2::pixels::PixelFormatEnum::RGB888,
        )?;
        let _ = drawn.set_blend_mode(sdl2::render::BlendMode::None);
        drawn.blit(None, &mut surface, None)?;
        surface.finish()?;
    }
}
