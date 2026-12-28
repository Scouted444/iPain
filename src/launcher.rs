/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The window that opens when ipasim is started without an app: a library of
//! apps that can be added, started and removed.
//!
//! Every app runs in its own process. That way, one that crashes can't take
//! this window with it, and its log can be used to explain what happened.

mod canvas;
mod library;

use crate::image::Image;
use canvas::{Canvas, Color, Fonts, Picture, Rect};
use library::{App, LastRun, Verdict};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender};

const BAR: Color = (232, 230, 224);
const BAR_LINE: Color = (190, 186, 177);
const PANEL: Color = (245, 244, 240);
const PANEL_LINE: Color = (212, 209, 202);
const WHITE: Color = (255, 255, 255);
const TEXT: Color = (34, 32, 29);
const FAINT: Color = (112, 108, 101);
const SELECTED: Color = (43, 95, 168);
const BAD: Color = (158, 47, 32);
const DOUBTFUL: Color = (133, 90, 10);
const GOOD: Color = (54, 107, 50);
const MESSAGE: Color = (253, 243, 209);
const MESSAGE_LINE: Color = (222, 201, 135);

const BAR_HEIGHT: f32 = 46.0;
const MESSAGE_HEIGHT: f32 = 34.0;
const PANEL_WIDTH: f32 = 276.0;
const CELL: (f32, f32) = (116.0, 128.0);
const ICON: f32 = 64.0;
const LARGE_ICON: f32 = 80.0;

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

/// An icon for apps that don't have one: a grey square
fn placeholder_icon() -> Image {
    let mut image = Image::from_pixel_vec([176, 173, 166, 255].repeat(120 * 120), (120, 120));
    image.round_corners(21.0, true, false);
    image
}

/// Put the first letter of an app's name on a placeholder.
fn draw_initial(canvas: &mut Canvas, fonts: &Fonts, name: &str, (x, y): (f32, f32), size: f32) {
    let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
    let font_size = size * 0.5 * fonts.size_factor;
    let height = fonts.bold.calculate_text_size(font_size, &initial, None).1;
    let y = y + (size - height) / 2.0;
    canvas.text(&fonts.bold, font_size, &initial, (x, y), size, true, WHITE, 1);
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
                    .get_or_insert("ipasim itself has crashed.".to_string());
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
                Response::Idle => self.is_busy = false,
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
                "Remove {} from ipasim? The file you added it from stays where it is, and so do \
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
        self.select(None);
        Ok(())
    }

    /// Number of columns, and where the icons start
    fn grid(&self, width: f32) -> (usize, f32) {
        let space = width - if self.selected_app().is_some() { PANEL_WIDTH } else { 0.0 };
        (((space - 24.0) / CELL.0).max(1.0) as usize, space)
    }
    fn top(&self) -> f32 {
        BAR_HEIGHT + if self.message.is_some() { MESSAGE_HEIGHT } else { 0.0 }
    }

    fn button(&mut self, canvas: &mut Canvas, rect: Rect, text: &str, action: Action, main: bool) {
        let hover = rect.contains(self.mouse);
        let pressed = hover && self.pressed == Some(action);
        let shade = |color: Color, by: i16| -> Color {
            let shade = |channel: u8| (i16::from(channel) + by).clamp(0, 255) as u8;
            (shade(color.0), shade(color.1), shade(color.2))
        };
        let change = match (pressed, hover) {
            (true, _) => -22,
            (_, true) => -8,
            _ => 0,
        };
        let (fill, border, color) = if main {
            (shade(SELECTED, change), shade(SELECTED, -30), WHITE)
        } else {
            (shade((250, 249, 246), change), (170, 166, 157), TEXT)
        };
        canvas.bordered(rect, 4.0, fill, border);
        let font = &self.fonts.regular;
        let size = 13.0 * self.fonts.size_factor;
        let height = font.calculate_text_size(size, text, None).1;
        canvas.text(
            font,
            size,
            text,
            (rect.x, rect.y + (rect.height - height) / 2.0),
            rect.width,
            true,
            color,
            1,
        );
        self.buttons.push((rect, action));
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let size = self.fonts.size_factor;
        self.buttons.clear();
        canvas.fill(Rect::new(0.0, 0.0, width, height), WHITE);
        self.draw_icons(canvas);

        // Bar at the top
        canvas.fill(Rect::new(0.0, 0.0, width, BAR_HEIGHT), BAR);
        canvas.fill(Rect::new(0.0, BAR_HEIGHT - 1.0, width, 1.0), BAR_LINE);
        self.buttons.retain(|(rect, _)| rect.y + rect.height > BAR_HEIGHT);
        self.button(canvas, Rect::new(12.0, 9.0, 92.0, 28.0), "Add app…", Action::Add, false);
        let count = match self.apps.len() {
            _ if self.is_busy && self.message.is_none() => "Reading apps…".to_string(),
            0 => String::new(),
            1 => "1 app".to_string(),
            count => format!("{count} apps"),
        };
        canvas.text(
            &self.fonts.regular,
            12.0 * size,
            &count,
            (118.0, 15.0),
            200.0,
            false,
            FAINT,
            1,
        );
        if let Some(message) = self.message.clone() {
            canvas.fill(Rect::new(0.0, BAR_HEIGHT, width, MESSAGE_HEIGHT), MESSAGE);
            let line = Rect::new(0.0, BAR_HEIGHT + MESSAGE_HEIGHT - 1.0, width, 1.0);
            canvas.fill(line, MESSAGE_LINE);
            canvas.text(
                &self.fonts.regular,
                12.5 * size,
                &message,
                (14.0, BAR_HEIGHT + 9.0),
                width - 110.0,
                false,
                TEXT,
                1,
            );
            if !self.is_busy {
                let rect = Rect::new(width - 70.0, BAR_HEIGHT + 5.0, 58.0, 23.0);
                self.button(canvas, rect, "OK", Action::CloseMessage, false);
            }
        }
        self.draw_panel(canvas);
    }

    fn draw_icons(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let size = self.fonts.size_factor;
        let top = self.top();
        let (columns, space) = self.grid(width);
        if self.apps.is_empty() {
            if !self.is_busy {
                let y = top + (height - top) * 0.36;
                let bold = &self.fonts.bold;
                canvas.text(bold, 18.0 * size, "No apps yet", (0.0, y), space, true, TEXT, 1);
                canvas.text(
                    &self.fonts.regular,
                    13.0 * size,
                    "Drag an .ipa file into this window, or click Add app.",
                    (0.0, y + 32.0),
                    space,
                    true,
                    FAINT,
                    2,
                );
            }
            return;
        }
        let rows = self.apps.len().div_ceil(columns);
        let largest = (rows as f32 * CELL.1 + 24.0 - (height - top)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, largest);
        for i in 0..self.apps.len() {
            let x = 12.0 + (i % columns) as f32 * CELL.0;
            let y = top + 12.0 + (i / columns) as f32 * CELL.1 - self.scroll;
            let cell = Rect::new(x, y, CELL.0, CELL.1);
            self.buttons.push((cell, Action::Select(i)));
            if y > height || y + CELL.1 < 0.0 {
                continue;
            }
            let app = &self.apps[i];
            let scale = canvas.scale;
            let [picture, _] = self.pictures.entry(app.path.clone()).or_insert_with(|| {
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
            let is_bad = app.verdict == Verdict::Bad;
            let icon_x = x + (CELL.0 - ICON) / 2.0;
            let alpha = if is_bad { 0.45 } else { 1.0 };
            canvas.picture(picture, icon_x, y + 8.0, alpha);
            if app.icon.is_none() {
                draw_initial(canvas, &self.fonts, &app.name, (icon_x, y + 8.0), ICON);
            }
            let font = &self.fonts.regular;
            let font_size = 12.5 * size;
            let text_width = font.calculate_text_size(font_size, &app.name, None).0;
            let text_width = text_width.min(CELL.0 - 14.0);
            let is_selected = self.selected.as_ref() == Some(&app.path);
            if is_selected {
                let rect = Rect::new(
                    x + (CELL.0 - text_width) / 2.0 - 6.0,
                    y + ICON + 14.0,
                    text_width + 12.0,
                    20.0,
                );
                canvas.fill_round(rect, 4.0, SELECTED, 1.0);
            }
            canvas.text(
                font,
                font_size,
                &app.name,
                (x + 5.0, y + ICON + 16.0),
                CELL.0 - 10.0,
                true,
                if is_selected { WHITE } else { TEXT },
                1,
            );
            let (note, color) = if self.running.contains_key(&app.path) {
                ("Running", GOOD)
            } else if is_bad {
                ("Can't run", BAD)
            } else {
                continue;
            };
            canvas.text(
                font,
                11.0 * size,
                note,
                (x, y + ICON + 36.0),
                CELL.0,
                true,
                color,
                1,
            );
        }
    }

    fn draw_panel(&mut self, canvas: &mut Canvas) {
        let (width, height) = canvas.size();
        let size = self.fonts.size_factor;
        let top = self.top();
        let left = width - PANEL_WIDTH;
        if self.selected_app().is_some() {
            self.buttons
                .retain(|(rect, action)| !matches!(action, Action::Select(_)) || rect.x < left);
        }
        let Some(app) = self.selected_app() else {
            return;
        };
        canvas.fill(Rect::new(left, top, PANEL_WIDTH, height - top), PANEL);
        canvas.fill(Rect::new(left, top, 1.0, height - top), PANEL_LINE);
        let (x, inner) = (left + 18.0, PANEL_WIDTH - 36.0);
        let mut y = top + 18.0;
        if let Some([_, picture]) = self.pictures.get(&app.path) {
            canvas.picture(picture, x, y, 1.0);
        }
        if app.icon.is_none() {
            draw_initial(canvas, &self.fonts, &app.name, (x, y), LARGE_ICON);
        }
        let (regular, bold) = (&self.fonts.regular, &self.fonts.bold);
        let beside = (x + LARGE_ICON + 14.0, inner - LARGE_ICON - 14.0);
        let used = canvas.text(
            bold,
            16.0 * size,
            &app.name,
            (beside.0, y + 4.0),
            beside.1,
            false,
            TEXT,
            2,
        );
        canvas.text(
            regular,
            12.0 * size,
            &format!("Version {}", app.version),
            (beside.0, y + used + 8.0),
            beside.1,
            false,
            FAINT,
            1,
        );
        y += LARGE_ICON + 16.0;

        let is_running = self.running.contains_key(&app.path);
        let (is_encrypted, verdict) = (app.is_encrypted, app.verdict);
        let mut sections: Vec<(String, Color)> = Vec::new();
        if !app.reason.is_empty() {
            let color = match verdict {
                Verdict::Bad => BAD,
                _ => DOUBTFUL,
            };
            sections.push((app.reason.clone(), color));
        }
        let kind = app.kind;
        let facts = if app.minimum_os.is_empty() {
            format!("{kind} app\n{}", app.identifier)
        } else {
            format!(
                "{kind} app for iOS {} or later\n{}",
                app.minimum_os, app.identifier
            )
        };
        sections.push((facts, FAINT));
        let mut has_log = false;
        if let Some(last_run) = self.last_run.as_ref().filter(|_| !is_running) {
            has_log = true;
            if let Some(crash) = &last_run.crash {
                sections.push((format!("Last time, it stopped because of this:\n{crash}"), TEXT));
            }
            if !last_run.missing.is_empty() {
                let mut text = "It wanted things that ipasim doesn't have yet:".to_string();
                for missing in last_run.missing.iter().take(6) {
                    text.push_str("\n– ");
                    text.push_str(missing);
                }
                if last_run.missing.len() > 6 {
                    text.push_str(&format!("\nand {} more", last_run.missing.len() - 6));
                }
                sections.push((text, TEXT));
            }
        }

        if !is_encrypted {
            let rect = Rect::new(x, y, inner, 32.0);
            if is_running {
                self.button(canvas, rect, "Stop", Action::Stop, false);
            } else {
                let text = match verdict {
                    Verdict::Bad => "Try anyway",
                    _ => "Play",
                };
                self.button(canvas, rect, text, Action::Play, verdict != Verdict::Bad);
            }
            y += 46.0;
        }
        let bottom = height - 48.0;
        for (text, color) in sections {
            let lines = ((bottom - y) / 17.0).max(0.0) as usize;
            if lines == 0 {
                break;
            }
            y += canvas.text(
                &self.fonts.regular,
                12.5 * size,
                &text,
                (x, y),
                inner,
                false,
                color,
                lines,
            ) + 12.0;
        }
        canvas.fill(Rect::new(left + 1.0, bottom, PANEL_WIDTH, 48.0), PANEL);
        let half = (inner - 10.0) / 2.0;
        if has_log {
            let rect = Rect::new(x, bottom + 6.0, half, 28.0);
            self.button(canvas, rect, "Show log", Action::ShowLog, false);
        }
        if !is_running {
            let rect = Rect::new(x + half + 10.0, bottom + 6.0, half, 28.0);
            self.button(canvas, rect, "Remove…", Action::Remove, false);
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
            .map_or(1.0, |(_, horizontal, _)| (horizontal / 96.0 * 4.0).round() / 4.0)
            .clamp(1.0, 4.0)
    } else {
        std::env::var("IPASIM_SCALE")
            .ok()
            .and_then(|scale| scale.parse().ok())
            .unwrap_or(1.0)
    };
    let pixels = |size: f32| (size * scale) as u32;
    let mut window = video
        .window("ipasim", pixels(880.0), pixels(580.0))
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = window.set_minimum_size(pixels(560.0), pixels(420.0));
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
                        None if library.mouse.1 > library.top() => {
                            let (width, _) = window.size();
                            // Not when it's the side panel
                            if library.mouse.0 < library.grid(width as f32 / scale).1 {
                                library.select(None);
                            }
                        }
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
                    Keycode::Escape => library.select(None),
                    Keycode::Left => library.move_selection(-1),
                    Keycode::Right => library.move_selection(1),
                    Keycode::Up | Keycode::Down => {
                        let (width, _) = window.size();
                        let columns = library.grid(width as f32 / scale).0 as isize;
                        library.move_selection(if key == Keycode::Up { -columns } else { columns });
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
