//! The window: the game folder, and a card for every repo that can start it.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextStyle, Ui, Vec2, text::LayoutJob, vec2,
};

use crate::fetch;
use crate::icons::{self, Icon};
use crate::launch;
use crate::model::Settings;
use crate::repos::{self, Repo};
use crate::storage;

// ---------- palette ----------
const BG: Color32 = Color32::from_rgb(13, 15, 20);
const CARD: Color32 = Color32::from_rgb(24, 28, 37);
const FIELD: Color32 = Color32::from_rgb(15, 18, 24);
const BORDER: Color32 = Color32::from_rgb(38, 44, 57);
const TEXT: Color32 = Color32::from_rgb(230, 233, 240);
const MUTED: Color32 = Color32::from_rgb(140, 148, 165);
const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
const ACCENT_HOVER: Color32 = Color32::from_rgb(145, 118, 255);
const GREEN: Color32 = Color32::from_rgb(52, 199, 123);
const RED: Color32 = Color32::from_rgb(240, 90, 100);
const AMBER: Color32 = Color32::from_rgb(245, 180, 70);

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Launcher")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([860.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native("Launcher", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))))
}

pub fn apply_theme(ctx: &egui::Context) {
    icons::install(ctx);
    ctx.set_visuals(egui::Visuals::dark());
    ctx.all_styles_mut(|style| {
        use FontId as F;
        style.text_styles = [
            (TextStyle::Heading, F::proportional(28.0)),
            (TextStyle::Body, F::proportional(15.0)),
            (TextStyle::Button, F::proportional(15.0)),
            (TextStyle::Small, F::proportional(12.5)),
            (TextStyle::Monospace, F::monospace(14.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;

        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = FIELD;
        v.text_edit_bg_color = Some(FIELD);
        v.faint_bg_color = CARD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = ACCENT_HOVER;
        v.window_corner_radius = CornerRadius::same(12);
        let r = CornerRadius::same(8);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = r;
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(34, 39, 51);
        v.widgets.inactive.bg_fill = Color32::from_rgb(34, 39, 51);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(44, 50, 65);
        v.widgets.hovered.bg_fill = Color32::from_rgb(44, 50, 65);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(70, 78, 98));
        v.widgets.active.weak_bg_fill = Color32::from_rgb(52, 58, 75);
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Info,
    Good,
    Bad,
}

struct Toast {
    text: String,
    tone: Tone,
    at: Instant,
}

enum Event {
    /// A line of progress from a download.
    Status(String),
    /// A repo was fetched (or not) by the Update button.
    Updated { repo: String, error: Option<String> },
    /// A repo was fetched and started the game (or not).
    Launched { repo: String, error: Option<String> },
    Exited { repo: String, code: Option<i32> },
}

enum Action {
    /// Start the game with this repo.
    Play(String),
    UpdateRepo(String),
}

pub struct App {
    settings: Settings,
    dirty_since: Option<Instant>,
    toast: Option<Toast>,
    /// The repos whose game is running right now.
    running: Vec<String>,
    events_tx: Sender<Event>,
    events_rx: Receiver<Event>,
    /// What a worker thread is doing right now, if anything.
    busy: Option<String>,
    repos: Vec<Repo>,
    ctx: egui::Context,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        apply_theme(ctx);
        let (settings, toast) = match storage::load() {
            Ok(s) => (s, None),
            Err(e) => (
                Settings::default(),
                Some(Toast { text: format!("Could not read your settings: {e:#}"), tone: Tone::Bad, at: Instant::now() }),
            ),
        };
        let (repo_list, repo_error) = repos::load();
        let toast = toast.or(repo_error.map(|text| Toast { text, tone: Tone::Bad, at: Instant::now() }));
        let (events_tx, events_rx) = channel();
        Self {
            settings,
            dirty_since: None,
            toast,
            running: vec![],
            events_tx,
            events_rx,
            busy: None,
            repos: repo_list,
            ctx: ctx.clone(),
        }
    }

    fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        self.toast = Some(Toast { text: text.into(), tone, at: Instant::now() });
    }

    fn mark_dirty(&mut self) {
        self.dirty_since.get_or_insert_with(Instant::now);
    }

    fn save_now(&mut self) {
        self.dirty_since = None;
        if let Err(e) = storage::save(&self.settings) {
            self.toast(format!("Could not save: {e:#}"), Tone::Bad);
        }
    }

    fn is_running(&self, repo_id: &str) -> bool {
        self.running.iter().any(|r| r == repo_id)
    }

    /// A repo's name from its id, for messages.
    fn repo_name(&self, id: &str) -> String {
        self.repos.iter().find(|r| r.id == id).map(|r| r.name.clone()).unwrap_or_else(|| id.to_string())
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Play(id) => self.play(&id),
            Action::UpdateRepo(id) => {
                if let Some(repo) = self.repos.iter().find(|r| r.id == id).cloned() {
                    self.update_repo(repo);
                }
            }
        }
    }

    /// Fetch whatever `repo_id` needs, then start the game with it.
    ///
    /// Both happen on a worker thread: a first launch clones a repo or
    /// downloads a release, which is far too slow to do between frames.
    fn play(&mut self, repo_id: &str) {
        let Some(repo) = self.repos.iter().find(|r| r.id == repo_id).cloned() else {
            self.toast(format!("'{repo_id}' is not in the repo list any more"), Tone::Bad);
            return;
        };
        // the repo it starts with is the one it offers next time
        if self.settings.last_repo != repo.id {
            self.settings.last_repo = repo.id.clone();
            self.mark_dirty();
        }
        self.save_now();

        let game_dir = self.settings.game_dir.clone();
        let tx = self.events_tx.clone();
        let ctx = self.ctx.clone();
        self.busy = Some(format!("Starting with {}…", repo.name));

        std::thread::spawn(move || {
            let say = |line: String| {
                let _ = tx.send(Event::Status(line));
                ctx.request_repaint();
            };
            let error = match fetch::ensure(&repo, false, &say) {
                Err(e) => Some(format!("{e:#}")),
                Ok(_) => {
                    let (exit_tx, exit_ctx) = (tx.clone(), ctx.clone());
                    let id = repo.id.clone();
                    launch::launch(&game_dir, &repo, false, move |code| {
                        let _ = exit_tx.send(Event::Exited { repo: id, code });
                        exit_ctx.request_repaint();
                    })
                    .err()
                    .map(|e| format!("{e:#}"))
                }
            };
            let _ = tx.send(Event::Launched { repo: repo.id, error });
            ctx.request_repaint();
        });
    }

    /// Fetch a repo again, newest version, on a worker thread.
    fn update_repo(&mut self, repo: Repo) {
        let tx = self.events_tx.clone();
        let ctx = self.ctx.clone();
        self.busy = Some(format!("Updating {}…", repo.name));
        std::thread::spawn(move || {
            let say = |line: String| {
                let _ = tx.send(Event::Status(line));
                ctx.request_repaint();
            };
            let error = fetch::ensure(&repo, true, &say).err().map(|e| format!("{e:#}"));
            let _ = tx.send(Event::Updated { repo: repo.name, error });
            ctx.request_repaint();
        });
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            match event {
                Event::Status(line) => {
                    self.busy = Some(line.clone());
                    self.toast(line, Tone::Info);
                }
                Event::Updated { repo, error } => {
                    self.busy = None;
                    match error {
                        Some(e) => self.toast(e, Tone::Bad),
                        None => self.toast(format!("{repo} is up to date"), Tone::Good),
                    }
                }
                Event::Launched { repo, error } => {
                    self.busy = None;
                    match error {
                        Some(e) => self.toast(e, Tone::Bad),
                        None => {
                            self.toast(format!("Starting with {}", self.repo_name(&repo)), Tone::Good);
                            self.running.push(repo);
                        }
                    }
                }
                Event::Exited { repo, code } => {
                    self.running.retain(|r| *r != repo);
                    let name = self.repo_name(&repo);
                    if let Some(code) = code.filter(|c| *c != 0) {
                        self.toast(format!("{name} closed with exit code {code}"), Tone::Bad);
                    } else {
                        self.toast(format!("{name} closed"), Tone::Info);
                    }
                }
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.dirty_since.is_some() {
            let _ = storage::save(&self.settings);
        }
    }
}

// ---------- small widgets ----------

fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(17.0).strong());
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(MUTED).small());
    }
    ui.add_space(4.0);
}

fn text_field(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> egui::Response {
    ui.add(
        TextEdit::singleline(value)
            .hint_text(RichText::new(hint).color(Color32::from_rgb(90, 97, 115)))
            .margin(Margin::symmetric(10, 8))
            .desired_width(width),
    )
}

/// A text field for a folder, with a Browse button. Returns true if the
/// value changed.
fn folder_field(ui: &mut Ui, value: &mut String, hint: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let w = ui.available_width() - 104.0;
        changed |= text_field(ui, value, hint, w).changed();
        if ui
            .add(Button::new(icons::FOLDER.with_text(14.0, "Browse", FontId::proportional(15.0), TEXT)).min_size(vec2(96.0, 34.0)))
            .clicked()
            && let Some(p) = rfd::FileDialog::new().pick_folder()
        {
            *value = p.to_string_lossy().into_owned();
            changed = true;
        }
    });
    changed
}

/// A filled accent button: an icon, then its label, centred together.
fn primary_button(icon: Icon, text: &str, size: Vec2) -> Button<'static> {
    Button::new(icon.with_text(17.0, text, FontId::proportional(16.0), Color32::WHITE))
        .fill(ACCENT)
        .corner_radius(CornerRadius::same(12))
        .min_size(size)
}

/// A frameless text button, with an icon in front of it if one is given.
fn ghost_button(icon: Icon, text: &str, color: Color32) -> Button<'static> {
    Button::new(icon.with_text(14.0, text, FontId::proportional(15.0), color)).frame(false)
}

// ---------- the page ----------

impl App {
    /// Everything there is: the folder, and a card per repo.
    fn page(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let mut changed = false;
        // a download or a launch is under way, so don't start a second one
        let busy = self.busy.is_some();

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(10), ACCENT);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, icons::GAME.as_str(), icons::font(19.0), Color32::WHITE);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Launcher").size(26.0));
                let n = self.repos.len();
                let text = match self.repos.iter().find(|r| self.settings.was_last(&r.id)) {
                    Some(last) => format!("{n} repos · last played with {}", last.name),
                    None => format!("{n} repo{} to start your game with", if n == 1 { "" } else { "s" }),
                };
                ui.label(RichText::new(text).color(MUTED).small());
            });
        });

        ui.add_space(16.0);

        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // ----- the one folder -----
            card(ui, |ui| {
                section_title(ui, "Game folder", "Where your copy of the game is. Every repo starts it from here.");
                changed |= folder_field(ui, &mut self.settings.game_dir, r"D:\Games\MyDump");
                let dir = self.settings.game_dir.trim();
                if dir.is_empty() {
                    ui.label(RichText::new("Pick the folder before pressing Play.").color(AMBER).small());
                } else if !std::path::Path::new(dir).is_dir() {
                    ui.label(RichText::new("That folder is not there any more.").color(AMBER).small());
                }
            });

            ui.add_space(16.0);
            ui.label(RichText::new("START IT WITH").color(MUTED).small().strong());
            ui.add_space(6.0);

            if self.repos.is_empty() {
                card(ui, |ui| {
                    ui.label(RichText::new("The repo list is empty. Add repos to repos.json.").color(AMBER));
                });
            }
            for repo in &self.repos {
                self.repo_card(ui, repo, busy, actions);
                ui.add_space(10.0);
            }
            ui.add_space(12.0);
        });

        if changed {
            self.mark_dirty();
        }
    }

    /// One repo: what it is, what the launcher has of it, and Play.
    fn repo_card(&self, ui: &mut Ui, repo: &Repo, busy: bool, actions: &mut Vec<Action>) {
        let running = self.is_running(&repo.id);
        let last = self.settings.was_last(&repo.id);
        let ready = fetch::is_ready(repo);

        Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(if last { 1.5 } else { 1.0 }, if last { ACCENT } else { BORDER }))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    // name, and the star for the one it last used
                    let mut title = LayoutJob::default();
                    if last {
                        icons::part(&mut title, icons::STAR_FILL.as_str(), icons::font(13.0), AMBER, 0.0);
                    }
                    let gap = if title.sections.is_empty() { 0.0 } else { 7.0 };
                    icons::part(&mut title, &repo.name, FontId::proportional(17.0), TEXT, gap);
                    ui.label(title);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn = if running {
                            primary_button(icons::DOT, "Running", vec2(132.0, 42.0))
                                .fill(Color32::from_rgb(40, 120, 85))
                        } else {
                            primary_button(icons::PLAY, "Play", vec2(132.0, 42.0))
                        };
                        let resp = ui.add_enabled(!running && !busy, btn).on_hover_text(if ready {
                            format!("Start the game with {}", repo.name)
                        } else {
                            format!("Fetch {} first, then start the game", repo.name)
                        });
                        if resp.clicked() {
                            actions.push(Action::Play(repo.id.clone()));
                        }
                        ui.add_space(4.0);
                        if ui
                            .add_enabled(!busy, ghost_button(icons::REFRESH, "Update", ACCENT_HOVER))
                            .on_hover_text("Download this repo again, newest version")
                            .clicked()
                        {
                            actions.push(Action::UpdateRepo(repo.id.clone()));
                        }
                    });
                });

                let about = repo.summary();
                if !about.trim().is_empty() {
                    ui.label(RichText::new(about).color(MUTED));
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let state = match fetch::stamp(repo) {
                        Some(s) if ready => {
                            RichText::new(format!("{} · downloaded {}", s.version, s.when())).color(MUTED)
                        }
                        _ => RichText::new("Not downloaded yet — Play will fetch it").color(AMBER),
                    };
                    ui.label(state.small());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !repo.url.is_empty() {
                            ui.hyperlink_to(
                                icons::OPEN_IN_NEW.with_text(12.0, "Open on GitHub", FontId::proportional(13.0), ACCENT_HOVER),
                                &repo.url,
                            );
                        }
                    });
                });

                // the long text stays out of the way until it is wanted
                egui::CollapsingHeader::new(RichText::new("How it works").color(MUTED).small())
                    .id_salt(("how", &repo.id))
                    .show(ui, |ui| {
                        ui.label(RichText::new(repo.method.describe()).color(ACCENT_HOVER).small());
                        if !repo.instructions.trim().is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&repo.instructions).color(MUTED).small());
                        }
                    });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if let Some(t) = &self.toast {
                let color = match t.tone {
                    Tone::Info => MUTED,
                    Tone::Good => GREEN,
                    Tone::Bad => RED,
                };
                ui.label(RichText::new(&t.text).color(color));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = if self.dirty_since.is_some() { "Saving…" } else { "All changes saved" };
                ui.label(RichText::new(text).color(MUTED).small());
                if !self.running.is_empty() {
                    let text = format!("{} running", self.running.len());
                    ui.label(icons::DOT.with_text(9.0, &text, FontId::proportional(12.5), GREEN));
                }
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.handle_events();

        // Errors stay up longer than other messages.
        if let Some(t) = &self.toast {
            let ttl = if t.tone == Tone::Bad { 12.0 } else { 5.0 };
            if t.at.elapsed().as_secs_f32() > ttl {
                self.toast = None;
            }
        }

        let mut actions = vec![];

        egui::Panel::bottom("status")
            .exact_size(34.0)
            .show_separator_line(false)
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(24, 6)))
            .show(ui, |ui| self.status_bar(ui));

        egui::CentralPanel::no_frame()
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(28, 22)))
            .show(ui, |ui| self.page(ui, &mut actions));

        for a in actions {
            self.apply(a);
        }

        // Save shortly after the last edit.
        if let Some(since) = self.dirty_since {
            let wait = Duration::from_millis(400);
            if since.elapsed() >= wait {
                self.save_now();
            } else {
                ui.ctx().request_repaint_after(wait - since.elapsed());
            }
        }
        if self.toast.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
    }
}
