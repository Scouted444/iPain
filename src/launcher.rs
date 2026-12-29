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

#[cfg(target_os = "android")]
mod android;
mod canvas;
mod library;
mod themes;

use crate::image::Image;
use canvas::{mix, Canvas, Color, Fonts, Picture, Rect};
use library::{App, LastRun};
use themes::{Background, Buttons, Labels, Theme, THEMES};
use sdl2::controller::{Axis, Button};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};

const WHITE: Color = (255, 255, 255);
const BLACK: Color = (0, 0, 0);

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
/// Size of the pictures of themes, and of the window that shows them
const PREVIEW: (f32, f32) = (164.0, 100.0);
const PREVIEW_STEP: (f32, f32) = (182.0, 138.0);
const CHOOSER: (f32, f32) = (182.0 * 3.0 + 22.0, 138.0 * 3.0 + 22.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Add,
    Select(usize),
    Play,
    Stop,
    ShowLog,
    Remove,
    CloseMessage,
    ShowThemes,
    /// Change between the sharp picture and the fast one.
    ChangePicture,
    CloseThemes,
    UseTheme(usize),
    /// For places where a click shouldn't do anything
    Nothing,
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
    theme: usize,
    /// Whether apps look like on an iPhone, which is easier for slow computers
    has_fast_picture: bool,
    was_playing: bool,
    /// Show which buttons of a gamepad do something.
    has_gamepad: bool,
    /// Where a finger has touched the home screen, and how far it was scrolled
    /// then
    drag: Option<(f32, f32)>,
    is_dragging: bool,
    /// The selected app could be somewhere outside of the window.
    needs_to_be_visible: bool,
    is_choosing_theme: bool,
    /// Pictures of all themes
    previews: Vec<Canvas>,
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
    #[cfg(target_os = "android")]
    {
        // The files appear in a folder that update() looks at.
        android::send(android::PICK_FILES, &[]);
        Ok(Vec::new())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android")))]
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
            theme: themes::load(),
            has_fast_picture: themes::load_picture(),
            was_playing: false,
            has_gamepad: false,
            drag: None,
            is_dragging: false,
            needs_to_be_visible: false,
            is_choosing_theme: false,
            previews: Vec::new(),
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
        #[cfg(target_os = "android")]
        {
            let log = format!("--log-file={}", log.display());
            let mut args = vec![app.path.to_string_lossy().into_owned(), log];
            args.extend(self.has_fast_picture.then(|| "--fast-picture".to_string()));
            android::send(android::PLAY, &args);
            self.last_run = None;
            self.message = None;
            self.was_playing = true;
            return Ok(());
        }
        #[cfg(not(target_os = "android"))]
        {
        let child = Command::new(std::env::current_exe().map_err(failed)?)
            .arg(&app.path)
            .arg("--no-error-popup")
            .args(self.has_fast_picture.then_some("--fast-picture"))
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
    }

    /// The window is in front again. On Android, that's how we know that an app
    /// has ended.
    fn come_back(&mut self) {
        if std::mem::take(&mut self.was_playing) {
            self.select(self.selected.clone());
            let crashed = self.last_run.as_ref().is_some_and(|run| run.crash.is_some());
            if let Some(app) = self.selected_app().filter(|_| crashed) {
                self.message = Some(format!("{} has stopped unexpectedly.", app.name));
            }
        }
    }

    /// Check for apps that aren't running anymore, and news from [worker].
    fn update(&mut self) -> bool {
        let mut changed = false;
        #[cfg(target_os = "android")]
        for file in android::new_files() {
            self.add(file);
            changed = true;
        }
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
            Action::ShowThemes => {
                self.is_choosing_theme = true;
                Ok(())
            }
            Action::CloseThemes => {
                self.is_choosing_theme = false;
                Ok(())
            }
            Action::UseTheme(i) => {
                self.theme = i;
                self.home = None;
                themes::save(i);
                Ok(())
            }
            Action::ChangePicture => {
                self.has_fast_picture = !self.has_fast_picture;
                themes::save_picture(self.has_fast_picture);
                Ok(())
            }
            Action::Nothing => Ok(()),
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
        #[cfg(target_os = "android")]
        {
            android::send(android::SHOW_TEXT, &[path.into_owned()]);
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        {
        // Other programs on Windows don't understand this prefix.
        let path = path.strip_prefix("\\\\?\\").unwrap_or(&path);
        sdl2::url::open_url(&format!("file:///{}", path.trim_start_matches('/')))
            .map_err(|e| format!("Couldn't open {path}: {e}"))
        }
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

    fn theme(&self) -> &'static Theme {
        &THEMES[self.theme]
    }

    fn button(&mut self, canvas: &mut Canvas, rect: Rect, text: &str, action: Action, base: Color) {
        let hover = rect.contains(self.mouse) && self.action_at_is_allowed(action);
        let pressed = hover && self.pressed == Some(action);
        let line = canvas.hairline();
        let is_large = rect.height > 36.0;
        let radius = if is_large { 8.0 } else { 5.0 };
        let mut text_color = WHITE;
        let mut text_shadow = None;
        let style = self.theme().buttons;
        if style == Buttons::Outline {
            // Like buttons on early computers with a mouse: black if pressed
            let (fill, ink) = if pressed { (BLACK, WHITE) } else { (WHITE, BLACK) };
            if is_large || hover {
                canvas.fill_round(rect, radius + 2.0, BLACK, 1.0);
                canvas.fill_round(rect.inset(line * 2.0), radius, fill, 1.0);
            } else {
                canvas.bordered(rect, radius, fill, BLACK);
            }
            text_color = ink;
        } else {
            let base = match (pressed, hover) {
                (true, _) => mix(base, BLACK, 0.28),
                (_, true) => mix(base, WHITE, 0.10),
                _ => base,
            };
            let inner = rect.inset(line);
            let half = Rect::new(
                inner.x,
                inner.y + inner.height / 2.0,
                inner.width,
                inner.height / 2.0,
            );
            match style {
                Buttons::Glossy => {
                    // It's pressed into what's around it, so there's light on the
                    // lower edge.
                    let below = Rect::new(rect.x, rect.y + line, rect.width, rect.height);
                    let is_bar = rect.y + rect.height <= BAR_HEIGHT;
                    let around = if is_bar { self.theme().bar_bottom } else { self.theme().sheet };
                    let light = mix(around, WHITE, 0.45);
                    canvas.fill_round(below, radius, light, 0.8);
                    canvas.fill_round(rect, radius, mix(base, BLACK, 0.45), 1.0);
                    let light = mix(base, WHITE, if pressed { 0.05 } else { 0.38 });
                    canvas.gradient(inner, radius - line, light, base, 1.0);
                    canvas.fill_round(half, radius - line, mix(base, BLACK, 0.5), 0.13);
                    text_shadow = Some(mix(base, BLACK, 0.5));
                }
                Buttons::Glass => {
                    canvas.fill_round(rect, 4.0, mix(base, BLACK, 0.5), 1.0);
                    canvas.fill_round(inner, 3.5, mix(base, WHITE, 0.62), 1.0);
                    let core = inner.inset(line);
                    let (upper, lower) = (mix(base, WHITE, 0.46), mix(base, WHITE, 0.24));
                    canvas.gradient(core, 3.0, upper, lower, 1.0);
                    let half = Rect::new(
                        core.x,
                        core.y + core.height / 2.0,
                        core.width,
                        core.height / 2.0,
                    );
                    canvas.gradient(half, 2.0, base, mix(base, WHITE, 0.22), 1.0);
                    text_shadow = Some(mix(base, BLACK, 0.45));
                }
                Buttons::Flat => canvas.fill_round(rect, radius - 1.0, base, 1.0),
                Buttons::Outline => unreachable!(),
            }
        }

        let font = &self.fonts.bold;
        let size = if is_large { 16.0 } else { 12.5 } * self.fonts.size_factor;
        let height = canvas.measure(font, size, text, rect.width).1;
        let y = rect.y + (rect.height - height) / 2.0;
        if let Some(shadow) = text_shadow {
            canvas.text(font, size, text, (rect.x, y - 1.0), rect.width, true, shadow, 1);
        }
        canvas.text(font, size, text, (rect.x, y), rect.width, true, text_color, 1);
        self.buttons.push((rect, action));
    }
    /// What the buttons of a gamepad do
    fn draw_legend(&self, canvas: &mut Canvas, height: f32) {
        let theme = self.theme();
        let size = self.fonts.size_factor;
        let mut x = MARGIN + 6.0;
        let y = height - 34.0;
        for (letter, meaning) in [("A", "Play"), ("X", "Add app"), ("Y", "Theme")] {
            let badge = Rect::new(x, y, 22.0, 22.0);
            canvas.fill_round(badge, 11.0, theme.label, 1.0);
            let ink = mix(theme.bottom, if theme.label == BLACK { WHITE } else { BLACK }, 0.5);
            let bold = &self.fonts.bold;
            let text_height = canvas.measure(bold, 12.5 * size, letter, 22.0).1;
            let at = (x, y + (22.0 - text_height) / 2.0);
            canvas.text(bold, 12.5 * size, letter, at, 22.0, true, ink, 1);
            let width = canvas.measure(bold, 13.0 * size, meaning, 200.0).0 + 10.0;
            self.label(canvas, 13.0, meaning, (x + 25.0, at.1), width);
            x += 25.0 + width + 18.0;
        }
    }

    /// While themes are being chosen, everything else can't be used.
    fn action_at_is_allowed(&self, action: Action) -> bool {
        !self.is_choosing_theme || matches!(action, Action::CloseThemes)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let (width, _) = canvas.size();
        let size = self.fonts.size_factor;
        self.buttons.clear();
        let is_right_size =
            |home: &Canvas| (home.width, home.height) == (canvas.width, canvas.height);
        if !self.home.as_ref().is_some_and(is_right_size) {
            let mut home = Canvas::new(canvas.width, canvas.height, canvas.scale);
            self.theme().draw_background(&mut home);
            self.home = Some(home);
        }
        canvas
            .pixels
            .copy_from_slice(&self.home.as_ref().unwrap().pixels);
        self.draw_icons(canvas);
        if self.has_gamepad {
            self.draw_legend(canvas, canvas.size().1);
        }
        self.draw_sheet(canvas);

        let theme = self.theme();
        let line = canvas.hairline();
        self.buttons
            .retain(|(rect, _)| rect.y + rect.height > BAR_HEIGHT);
        self.draw_bar(canvas, theme, width, 20.0 * size, "iPain");
        let bar_button = |x| Rect::new(x, 9.0, 84.0, 30.0);
        let rect = bar_button(10.0);
        self.button(canvas, rect, "Add app", Action::Add, theme.bar_button);
        let rect = bar_button(width - 94.0);
        self.button(canvas, rect, "Theme", Action::ShowThemes, theme.bar_button);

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
                self.button(canvas, rect, "OK", Action::CloseMessage, theme.other);
            }
        }
        if self.is_choosing_theme {
            self.draw_themes(canvas);
        }
    }

    /// The bar at the top. This is also used for the pictures of themes.
    fn draw_bar(&self, canvas: &mut Canvas, theme: &Theme, width: f32, size: f32, title: &str) {
        let line = canvas.hairline();
        let height = if title.is_empty() { 14.0 } else { BAR_HEIGHT };
        let bar = Rect::new(0.0, 0.0, width, height);
        if theme.has_shadows {
            canvas.fade(Rect::new(0.0, height, width, 7.0), BLACK, 0.34, 0.0);
        }
        canvas.gradient(bar, 0.0, theme.bar_top, theme.bar_bottom, 1.0);
        match theme.buttons {
            Buttons::Glossy => canvas.fill(
                Rect::new(0.0, 0.0, width, line),
                mix(theme.bar_top, WHITE, 0.4),
            ),
            Buttons::Glass => {
                let upper = Rect::new(0.0, 0.0, width, height * 0.48);
                canvas.fade(upper, WHITE, 0.55, 0.28);
                let under = Rect::new(0.0, height - line * 2.0, width, line);
                canvas.fill_round(under, 0.0, WHITE, 0.5);
            }
            Buttons::Outline => {
                // Lines, like in the title of an old window
                let mut y = height * 0.25;
                while y < height * 0.78 {
                    canvas.fill(Rect::new(0.0, y, width, line), BLACK);
                    y += (4.0 * height / BAR_HEIGHT).max(line * 2.0);
                }
            }
            Buttons::Flat => (),
        }
        canvas.fill(Rect::new(0.0, height - line, width, line), theme.bar_line);
        if title.is_empty() {
            return;
        }
        let font = &self.fonts.bold;
        let (text_width, text_height) = canvas.measure(font, size, title, width);
        let y = (height - text_height) / 2.0;
        if theme.buttons == Buttons::Outline {
            let place = (width - text_width) / 2.0 - 10.0;
            let rect = Rect::new(place, 4.0, text_width + 20.0, height - 8.0);
            canvas.fill(rect, theme.bar_top);
        }
        if let Some(shadow) = theme.bar_text_shadow {
            canvas.text(font, size, title, (0.0, y - 1.0), width, true, shadow, 1);
        }
        canvas.text(font, size, title, (0.0, y), width, true, theme.bar_text, 1);
    }

    fn draw_preview(&self, theme: &Theme, scale: f32) -> Canvas {
        // Everything is half as large as in the real window.
        let pixels = |size: f32| (size * scale).round() as usize;
        let mut canvas = Canvas::new(pixels(PREVIEW.0), pixels(PREVIEW.1), scale * 0.5);
        let (width, height) = canvas.size();
        theme.draw_background(&mut canvas);
        if theme.background == Background::Wood {
            for y in [102.0, 184.0] {
                theme.draw_shelf(&mut canvas, y, width);
            }
        }
        let colors = [(204, 88, 58), (232, 180, 70), (86, 140, 190)];
        for (i, color) in colors.into_iter().enumerate() {
            let x = 24.0 + 54.0 * i as f32;
            let icon = Rect::new(x, 64.0, 38.0, 38.0);
            if theme.has_shadows {
                canvas.shadow(Rect::new(x, 66.0, 38.0, 38.0), 7.0, 5.0, BLACK, 0.5);
            }
            canvas.fill_round(icon, 38.0 * ICON_RADIUS, color, 1.0);
        }
        canvas.scale = scale;
        self.draw_bar(&mut canvas, theme, width * 0.5, 0.0, "");
        canvas.scale = scale * 0.5;
        let play = Rect::new(width - 96.0, height - 56.0, 74.0, 32.0);
        let sheet = Rect::new(width - 118.0, 28.0, 118.0, height);
        canvas.fill(sheet, theme.sheet);
        let line = canvas.hairline();
        canvas.fill(Rect::new(sheet.x, 28.0, line, height), theme.group_line);
        for (y, length) in [(52.0, 74.0), (68.0, 48.0)] {
            let text = Rect::new(play.x, y, length, 7.0);
            canvas.fill_round(text, 2.0, theme.sheet_text, 0.75);
        }
        if theme.buttons == Buttons::Outline {
            canvas.bordered(play, 7.0, WHITE, BLACK);
        } else {
            canvas.fill_round(play, 7.0, theme.play, 1.0);
        }
        canvas
    }

    fn draw_themes(&mut self, canvas: &mut Canvas) {
        if self.previews.is_empty() {
            self.previews = THEMES
                .iter()
                .map(|theme| self.draw_preview(theme, canvas.scale))
                .collect();
        }
        let theme = self.theme();
        let size = self.fonts.size_factor;
        let line = canvas.hairline();
        let (width, height) = canvas.size();
        let all = Rect::new(0.0, 0.0, width, height);
        canvas.fill_round(all, 0.0, BLACK, 0.42);
        self.buttons.push((all, Action::CloseThemes));

        let place = Rect::new(
            ((width - CHOOSER.0) / 2.0).round(),
            ((height - CHOOSER.1) / 2.0).round(),
            CHOOSER.0,
            CHOOSER.1,
        );
        let radius = if theme.buttons == Buttons::Outline { 0.0 } else { 9.0 };
        if theme.has_shadows {
            canvas.shadow(place, radius, 18.0, BLACK, 0.6);
        }
        canvas.bordered(place, radius, theme.sheet, theme.group_line);
        self.buttons.push((place, Action::Nothing));

        for (i, other) in THEMES.iter().enumerate() {
            let (column, row) = ((i % 3) as f32, (i / 3) as f32);
            let picture = Rect::new(
                (place.x + 20.0 + PREVIEW_STEP.0 * column).round(),
                (place.y + 20.0 + PREVIEW_STEP.1 * row).round(),
                PREVIEW.0,
                PREVIEW.1,
            );
            let cell = Rect::new(picture.x, picture.y, PREVIEW.0, PREVIEW.1 + 28.0);
            let is_used = i == self.theme;
            let edge = if is_used { 3.0 } else { line };
            let color = match (is_used, cell.contains(self.mouse)) {
                (true, _) => theme.play,
                (_, true) => theme.sheet_text,
                _ => theme.group_line,
            };
            // White on white wouldn't show which one it is.
            let color = if is_used && theme.buttons == Buttons::Outline { BLACK } else { color };
            canvas.fill(picture.inset(-edge), color);
            canvas.copy(&self.previews[i], picture.x, picture.y);
            let at = (picture.x, picture.y + PREVIEW.1 + 7.0);
            let font = if is_used { &self.fonts.bold } else { &self.fonts.regular };
            canvas.text(font, 13.0 * size, other.name, at, PREVIEW.0, true, theme.sheet_title, 1);
            self.buttons.push((cell, Action::UseTheme(i)));
        }
        let done = Rect::new(
            place.x + 20.0 + PREVIEW_STEP.0 * 2.0 + (PREVIEW.0 - 84.0) / 2.0,
            place.y + 20.0 + PREVIEW_STEP.1 * 2.0 + (PREVIEW.1 - 30.0) / 2.0,
            84.0,
            30.0,
        );
        self.button(canvas, done, "Done", Action::CloseThemes, theme.play);
    }

    fn switch(&self, canvas: &mut Canvas, rect: Rect, is_on: bool) {
        let theme = self.theme();
        let radius = rect.height / 2.0;
        let line = canvas.hairline();
        let is_outline = theme.buttons == Buttons::Outline;
        let color = match (is_on, is_outline) {
            (true, true) => BLACK,
            (false, true) => WHITE,
            (true, false) => theme.play,
            (false, false) => mix(theme.group, theme.group_text, 0.28),
        };
        let edge = if is_outline { BLACK } else { mix(color, BLACK, 0.18) };
        canvas.fill_round(rect, radius, edge, 1.0);
        canvas.fill_round(rect.inset(line), radius - line, color, 1.0);
        let size = rect.height - 4.0;
        let x = if is_on { rect.x + rect.width - size - 2.0 } else { rect.x + 2.0 };
        let knob = Rect::new(x, rect.y + 2.0, size, size);
        if is_outline && !is_on {
            canvas.fill_round(knob, size / 2.0, BLACK, 1.0);
        } else {
            canvas.fill_round(knob, size / 2.0, WHITE, 1.0);
        }
    }

    /// Text on the home screen
    fn label(&self, canvas: &mut Canvas, size: f32, text: &str, at: (f32, f32), width: f32) {
        let theme = self.theme();
        let size = size * self.fonts.size_factor;
        let font = &self.fonts.bold;
        match theme.labels {
            Labels::Shadow(shadow) => {
                for (down, strength) in [(2.0, 0.35), (1.5, 0.35), (1.0, 0.6)] {
                    canvas.text_strength = strength;
                    let at = (at.0, at.1 + down);
                    canvas.text(font, size, text, at, width, true, shadow, 1);
                }
                canvas.text_strength = 1.0;
            }
            Labels::Plain => (),
            Labels::Box(color) => {
                let (needed, height) = canvas.measure(font, size, text, 10000.0);
                let needed = (needed + 8.0).min(width);
                let x = at.0 + (width - needed) / 2.0;
                if !text.is_empty() {
                    canvas.fill(Rect::new(x, at.1 - 1.0, needed, height + 2.0), color);
                }
            }
        }
        canvas.text(font, size, text, at, width, true, theme.label, 1);
    }

    fn draw_icons(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let top = self.top();
        let (columns, space) = self.grid(width);
        let theme = self.theme();
        let shadow = mix(theme.bottom, BLACK, 0.55);
        if self.apps.is_empty() {
            // Places for apps, to drop them on
            let middle = (space / 2.0, top + (height - top) * 0.40);
            for i in 0..3 {
                let x = middle.0 + (i as f32 - 1.5) * (ICON + 22.0) + 11.0;
                let place = Rect::new(x, middle.1 - ICON, ICON, ICON);
                let radius = ICON * ICON_RADIUS;
                let line = canvas.hairline();
                if theme.buttons == Buttons::Outline {
                    canvas.bordered(place, radius, WHITE, BLACK);
                    continue;
                }
                if theme.has_shadows {
                    let below = Rect::new(x, place.y + line, ICON, ICON);
                    canvas.fill_round(below, radius, WHITE, 0.25);
                }
                let (upper, lower) = if theme.has_shadows {
                    (mix(theme.top, BLACK, 0.60), mix(theme.top, BLACK, 0.34))
                } else {
                    // Flat, but it still has to be visible.
                    let color = mix(theme.top, theme.label, 0.10);
                    (color, color)
                };
                canvas.gradient(place, radius, upper, lower, 0.9);
            }
            let (title, help) = if self.is_busy {
                ("Reading your apps…", "")
            } else {
                if cfg!(target_os = "android") {
                    (
                        "No apps yet",
                        "Tap Add app and pick an .ipa file. iPain keeps its own copy.",
                    )
                } else {
                    (
                        "Drop an .ipa file here",
                        "or click Add app. iPain keeps its own copy.",
                    )
                }
            };
            self.label(canvas, 21.0, title, (0.0, middle.1 + 28.0), space);
            self.label(canvas, 13.0, help, (0.0, middle.1 + 62.0), space);
            return;
        }
        let rows = self.apps.len().div_ceil(columns);
        let largest = (rows as f32 * CELL.1 + MARGIN * 2.0 - (height - top)).max(0.0);
        if std::mem::take(&mut self.needs_to_be_visible) {
            let is_selected = |app: &App| Some(&app.path) == self.selected.as_ref();
            if let Some(i) = self.apps.iter().position(is_selected) {
                let row = MARGIN + (i / columns) as f32 * CELL.1;
                let lowest = row + CELL.1 + MARGIN - (height - top);
                self.scroll = self.scroll.clamp(lowest.min(row), row.max(lowest));
            }
        }
        self.scroll = self.scroll.clamp(0.0, largest);
        let cell_width = (space - MARGIN * 2.0) / columns as f32;
        if theme.background == Background::Wood {
            // Also for rows without icons, or it wouldn't look like a bookcase.
            let visible = ((height - top + self.scroll) / CELL.1).ceil() as usize + 1;
            for row in 0..visible {
                let y = top + MARGIN + row as f32 * CELL.1 - self.scroll;
                theme.draw_shelf(canvas, y + 10.0 + ICON, space);
            }
        }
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
                if theme.has_shadows {
                    canvas.shadow(icon.inset(-5.0), radius + 5.0, 9.0, theme.selection, 0.55);
                } else {
                    // Some icons have the same color.
                    canvas.fill_round(icon.inset(-6.0), radius + 6.0, theme.selection, 1.0);
                    canvas.fill_round(icon.inset(-3.0), radius + 3.0, theme.top, 1.0);
                }
                if theme.has_shadows {
                    canvas.fill_round(icon.inset(-3.0), radius + 3.0, theme.selection, 1.0);
                }
            } else if theme.has_shadows {
                let below = Rect::new(icon.x, icon.y + 3.0, ICON, ICON);
                canvas.shadow(below, radius, 6.0, shadow, 0.65);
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
            // On a shelf, the name is on the board's front and below it.
            let is_shelf = theme.background == Background::Wood;
            let below = icon.y + ICON + if is_shelf { 17.0 } else { 7.0 };
            self.label(canvas, 12.5, &app.name, (x + 4.0, below), cell_width - 8.0);
            if is_running {
                // Like the badges on a phone's home screen
                let badge = Rect::new(icon.x + ICON - 13.0, icon.y - 9.0, 22.0, 22.0);
                let under = Rect::new(badge.x, badge.y + 2.0, badge.width, badge.height);
                if theme.has_shadows {
                    canvas.shadow(under, 11.0, 3.0, shadow, 0.6);
                }
                canvas.fill_round(badge, 11.0, WHITE, 1.0);
                let green = (66, 145, 46);
                canvas.gradient(badge.inset(2.0), 9.0, (128, 205, 96), green, 1.0);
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
        if self.theme().buttons == Buttons::Glossy {
            let light = mix(self.theme().sheet, WHITE, 0.75);
            let at = (x, y + line);
            canvas.text(font, size, text, at, width, false, light, max_lines);
        }
        canvas.text(font, size, text, (x, y), width, false, color, max_lines)
    }

    /// A white box for rows
    fn group(&self, canvas: &mut Canvas, rect: Rect) {
        let line = canvas.hairline();
        let theme = self.theme();
        let radius = if theme.buttons == Buttons::Outline { 0.0 } else { 9.0 };
        if theme.buttons == Buttons::Glossy {
            let below = Rect::new(rect.x, rect.y + line, rect.width, rect.height);
            canvas.fill_round(below, radius, WHITE, 0.7);
        }
        canvas.bordered(rect, radius, theme.group, theme.group_line);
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
        let theme = self.theme();
        if theme.has_shadows {
            canvas.shadow(sheet, 0.0, 12.0, mix(theme.bottom, BLACK, 0.6), 0.9);
        }
        canvas.fill(sheet, theme.sheet);
        if !theme.has_shadows {
            let line = canvas.hairline();
            canvas.fill(Rect::new(left, 0.0, line, height), theme.group_line);
        }
        if let Some(color) = theme.sheet_stripe {
            let mut stripe = left;
            while stripe < width {
                canvas.fill(Rect::new(stripe, top, 2.0, height - top), color);
                stripe += 7.0;
            }
        }
        let (x, inner) = (left + 16.0, SHEET_WIDTH - 32.0);
        let mut y = top + 18.0;

        let icon = Rect::new(x, y, LARGE_ICON, LARGE_ICON);
        let radius = LARGE_ICON * ICON_RADIUS;
        let below = Rect::new(x, y + 3.0, LARGE_ICON, LARGE_ICON);
        if theme.has_shadows {
            let shadow = mix(theme.sheet_text, BLACK, 0.4);
            canvas.shadow(below, radius, 6.0, shadow, 0.55);
        }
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
            (theme.sheet_title, 2),
        );
        let at = (beside.0, at + used + 4.0);
        self.sheet_text(
            canvas,
            (12.5, false),
            &version,
            at,
            beside.1,
            (theme.sheet_text, 1),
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
            facts.push(("Sharp picture", String::new()));
            let rect = Rect::new(x, y, inner, 42.0);
            if is_running {
                self.button(canvas, rect, "Stop", Action::Stop, theme.stop);
            } else {
                self.button(canvas, rect, "Play", Action::Play, theme.play);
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
                (theme.sheet_text, 6),
            );
            y += 14.0;
        }

        let row_height = 34.0;
        let rect = Rect::new(x, y, inner, row_height * facts.len() as f32);
        if y + rect.height < bottom {
            self.group(canvas, rect);
            for (i, (name, value)) in facts.iter().enumerate() {
                let row = y + row_height * i as f32;
                if value.is_empty() {
                    let place = Rect::new(x + inner - 52.0, row + 7.0, 40.0, 20.0);
                    self.switch(canvas, place, !self.has_fast_picture);
                    let row = Rect::new(x, row, inner, row_height);
                    self.buttons.push((row, Action::ChangePicture));
                }
                if i > 0 {
                    canvas.fill(Rect::new(x, row, inner, canvas.hairline()), theme.group_line);
                }
                let at = row + (row_height - line_height) / 2.0;
                let (regular, bold) = (&self.fonts.regular, &self.fonts.bold);
                let font_size = 12.5 * size;
                let ink = theme.group_text;
                canvas.text(bold, font_size, name, (x + 12.0, at), inner, false, ink, 1);
                let used = canvas.measure(regular, font_size, value, inner).0;
                let at = (x + inner - 12.0 - used, at);
                canvas.text(
                    regular,
                    font_size,
                    value,
                    at,
                    used + 2.0,
                    false,
                    theme.group_value,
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
                y += self.sheet_text(canvas, (13.5, true), title, at, inner, (theme.sheet_text, 1)) + 7.0;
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
                    canvas.text(font, 12.5 * size, &text, at, width, false, theme.group_text, space);
                    y += used + 28.0;
                }
            }
        }

        let half = (inner - 10.0) / 2.0;
        let mut rect = Rect::new(x, height - 44.0, half, 30.0);
        if has_log {
            self.button(canvas, rect, "Show log", Action::ShowLog, theme.other);
            rect.x += half + 10.0;
        }
        if !is_running {
            self.button(canvas, rect, "Remove", Action::Remove, theme.other);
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
            self.needs_to_be_visible = true;
        }
    }

    /// React to a button of a gamepad.
    fn press(&mut self, button: Button, window: &sdl2::video::Window, columns: isize) {
        if self.is_choosing_theme {
            let count = THEMES.len();
            let by = match button {
                Button::DPadLeft => count - 1,
                Button::DPadRight => 1,
                Button::DPadUp => count - 3,
                Button::DPadDown => 3,
                Button::A | Button::B | Button::Y | Button::Start => {
                    self.is_choosing_theme = false;
                    return;
                }
                _ => return,
            };
            self.perform(Action::UseTheme((self.theme + by) % count), window);
            return;
        }
        match button {
            Button::DPadLeft => self.move_selection(-1),
            Button::DPadRight => self.move_selection(1),
            Button::DPadUp => self.move_selection(-columns),
            Button::DPadDown => self.move_selection(columns),
            Button::A | Button::Start => self.perform(Action::Play, window),
            Button::B => self.perform(Action::CloseMessage, window),
            Button::X => self.perform(Action::Add, window),
            Button::Y => self.perform(Action::ShowThemes, window),
            _ => (),
        }
    }
}

/// What a stick means, if it's used like a D-pad
fn stick_direction(axis: Axis, value: i16) -> Option<Button> {
    match (axis, value) {
        (Axis::LeftX, ..=-20000) => Some(Button::DPadLeft),
        (Axis::LeftX, 20000..) => Some(Button::DPadRight),
        (Axis::LeftY, ..=-20000) => Some(Button::DPadUp),
        (Axis::LeftY, 20000..) => Some(Button::DPadDown),
        _ => None,
    }
}

pub fn run() -> Result<(), String> {
    // Without this, Windows scales the window up, which makes it blurry.
    sdl2::hint::set("SDL_WINDOWS_DPI_AWARENESS", "permonitorv2");
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    if cfg!(target_os = "android") {
        sdl2::hint::set("SDL_IOS_ORIENTATIONS", "LandscapeLeft LandscapeRight");
        sdl2::hint::set("SDL_ANDROID_TRAP_BACK_BUTTON", "1");
        sdl2::hint::set("SDL_ACCELEROMETER_AS_JOYSTICK", "0");
    }
    // For testing on computers: pixels per point
    let handheld = std::env::var("IPAIN_HANDHELD").ok();
    let handheld = handheld.and_then(|density| density.parse::<f32>().ok());
    let is_full_screen = cfg!(target_os = "android") || handheld.is_some();
    let scale = if is_full_screen {
        // Everything should be large enough for fingers, but the picker for
        // themes has to fit too.
        let (width, height) = video.display_bounds(0)?.size();
        let short = width.min(height) as f32;
        let density = handheld
            .unwrap_or_else(|| video.display_dpi(0).map_or(1.0, |dpi| dpi.1 / 160.0));
        density.clamp(short / 700.0, short / 450.0)
    } else if cfg!(target_os = "windows") {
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
    let mut builder = if is_full_screen {
        let (width, height) = video.display_bounds(0)?.size();
        let mut builder = video.window("iPain", width.max(height), width.min(height));
        builder.fullscreen_desktop();
        builder
    } else {
        video.window("iPain", pixels(980.0), pixels(640.0))
    };
    let mut window = builder
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = window.set_minimum_size(pixels(640.0), pixels(480.0));
    if let Ok(icon) = Image::from_bytes(include_bytes!("../res/icon.png")) {
        crate::window::set_window_icon(&mut window, icon);
    }
    // Not having gamepads isn't a problem.
    let gamepad_context = sdl.game_controller();
    let mut gamepads = Vec::new();
    let mut stick = None;
    let mut events = sdl.event_pump()?;
    let mut library = Library::new();
    let mut needs_drawing = true;
    let mut came_back = Instant::now();

    loop {
        let first = events.wait_event_timeout(100);
        let waiting: Vec<Event> = first.into_iter().chain(events.poll_iter()).collect();
        for event in waiting {
            needs_drawing = true;
            let position = |x: i32, y: i32| (x as f32 / scale, y as f32 / scale);
            match event {
                Event::Quit { .. } => return Ok(()),
                Event::MouseMotion { x, y, .. } => {
                    library.mouse = position(x, y);
                    if let Some((start, scroll)) = library.drag {
                        let distance = start - library.mouse.1;
                        library.is_dragging |= distance.abs() > 10.0;
                        if library.is_dragging {
                            library.scroll = scroll + distance;
                        }
                    }
                }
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
                    library.is_dragging = false;
                    if matches!(action, None | Some(Action::Select(_))) {
                        library.drag = Some((library.mouse.1, library.scroll));
                    }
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
                    library.drag = None;
                    let action = library.action_at(position(x, y));
                    let pressed = library.pressed.take();
                    if let Some(action) = action.filter(|_| action == pressed) {
                        if !matches!(action, Action::Select(_)) {
                            library.perform(action, &window);
                        }
                    }
                }
                Event::MouseWheel { y, .. } if !library.is_choosing_theme => library.scroll -= y as f32 * 48.0,
                Event::KeyDown {
                    keycode: Some(key), ..
                } if library.is_choosing_theme => {
                    if matches!(key, Keycode::Escape | Keycode::Return | Keycode::AcBack) {
                        library.is_choosing_theme = false;
                    }
                }
                Event::KeyDown {
                    keycode: Some(key), ..
                } => match key {
                    Keycode::Return => library.perform(Action::Play, &window),
                    Keycode::AcBack => return Ok(()),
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
                Event::ControllerDeviceAdded { which, .. } => {
                    if let Ok(context) = &gamepad_context {
                        gamepads.extend(context.open(which).ok());
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    gamepads.retain(|gamepad| gamepad.instance_id() != which);
                    library.has_gamepad &= !gamepads.is_empty();
                }
                Event::ControllerButtonDown { button, .. } => {
                    library.has_gamepad = true;
                    let columns = library.grid(window.size().0 as f32 / scale).0 as isize;
                    library.press(button, &window, columns);
                }
                Event::ControllerAxisMotion { axis, value, .. }
                    if matches!(axis, Axis::LeftX | Axis::LeftY) =>
                {
                    let direction = stick_direction(axis, value);
                    // It has to be let go before it counts again.
                    if let (Some(button), None) = (direction, stick) {
                        library.has_gamepad = true;
                        let columns = library.grid(window.size().0 as f32 / scale).0 as isize;
                        library.press(button, &window, columns);
                        stick = Some(axis);
                    } else if direction.is_none() && stick == Some(axis) {
                        stick = None;
                    }
                }
                Event::Window {
                    win_event: WindowEvent::FocusGained,
                    ..
                }
                | Event::AppDidEnterForeground { .. } => {
                    library.come_back();
                    came_back = Instant::now();
                }
                Event::DropFile { filename, .. } => library.add(PathBuf::from(filename)),
                Event::Window {
                    win_event: WindowEvent::Leave,
                    ..
                } => library.mouse = (-1.0, -1.0),
                _ => (),
            }
        }
        needs_drawing |= library.update();
        // On Android, it takes a moment until something can be seen again.
        needs_drawing |= is_full_screen && came_back.elapsed() < Duration::from_secs(1);
        if !std::mem::take(&mut needs_drawing) {
            continue;
        }
        if let Err(e) = show(&window, &events, scale, &mut library) {
            // The window can get another size or go away in the meantime.
            log_dbg!("The library couldn't be drawn: {}", e);
            needs_drawing = true;
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Draw the library in the window.
fn show(
    window: &sdl2::video::Window,
    events: &sdl2::EventPump,
    scale: f32,
    library: &mut Library,
) -> Result<(), String> {
    let mut surface = window.surface(events)?;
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
    surface.finish()
}
