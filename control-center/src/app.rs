//! Fenster, Navigation und Zustand des Control Centers.

use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CornerRadius, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};

use crate::actions::{self, ActionEvent, ActionResult};
use crate::archinfo::Probe;
use crate::github::Github;
use crate::icons::{self, Icon};
use crate::model::{GamemodeSettings, Snapshot, UpdateReport};
use crate::system::{self, DoctorReport, LogMode};
use crate::theme;
use crate::ui;

const REFRESH_INTERVAL: Duration = Duration::from_secs(8);
const LOG_LINES: usize = 400;
const RAIL_WIDTH: f32 = 104.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Overview,
    Arch,
    Updates,
    Gaming,
    Performance,
    Graphics,
    Tuning,
    Presets,
    Services,
    Diagnose,
    Logs,
}

impl Tab {
    pub const ALL: [Tab; 11] = [
        Tab::Overview,
        Tab::Arch,
        Tab::Updates,
        Tab::Gaming,
        Tab::Performance,
        Tab::Graphics,
        Tab::Tuning,
        Tab::Presets,
        Tab::Services,
        Tab::Diagnose,
        Tab::Logs,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Overview => "Übersicht",
            Tab::Arch => "Arch-Basis",
            Tab::Updates => "Updates",
            Tab::Gaming => "Gaming",
            Tab::Performance => "Leistung",
            Tab::Graphics => "Grafik",
            Tab::Tuning => "Feintuning",
            Tab::Presets => "Presets",
            Tab::Services => "Dienste",
            Tab::Diagnose => "Diagnose",
            Tab::Logs => "Protokolle",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Tab::Overview => "Systemstatus, Spielbereitschaft und Schnellaktionen",
            Tab::Arch => "Arch-Basis, Kernel und Paketstand aktualisieren",
            Tab::Updates => "pacman, GitHub-Systemupdate und ISO-Download",
            Tab::Gaming => "Steam, GameMode, MangoHud und Startoptionen",
            Tab::Performance => "Leistungsprofile, CPU, GPU und Shader-Cache",
            Tab::Graphics => "Grafikprozessoren, Treiber und Vulkan",
            Tab::Tuning => "CPU, Kernel, Datenträger und Grafik-Umgebung",
            Tab::Presets => "Fertige Setups für Gaming, Kino, Leise und Handheld",
            Tab::Services => "Systemdienste steuern und Autostart setzen",
            Tab::Diagnose => "Systemprüfung mit playforge-doctor",
            Tab::Logs => "Journal des laufenden Boot-Vorgangs",
        }
    }

    /// Laufende Nummer in der Navigationsleiste.
    pub fn index(self) -> &'static str {
        match self {
            Tab::Overview => "01",
            Tab::Arch => "02",
            Tab::Updates => "03",
            Tab::Gaming => "04",
            Tab::Performance => "05",
            Tab::Graphics => "06",
            Tab::Tuning => "07",
            Tab::Presets => "08",
            Tab::Services => "09",
            Tab::Diagnose => "10",
            Tab::Logs => "11",
        }
    }

    /// Technische Kennung für die Kopfzeile.
    pub fn slug(self) -> &'static str {
        match self {
            Tab::Overview => "OVERVIEW",
            Tab::Arch => "ARCH-BASIS",
            Tab::Updates => "UPDATES",
            Tab::Gaming => "GAMING",
            Tab::Performance => "PERFORMANCE",
            Tab::Graphics => "GRAPHICS",
            Tab::Tuning => "TUNING",
            Tab::Presets => "PRESETS",
            Tab::Services => "SERVICES",
            Tab::Diagnose => "DIAGNOSE",
            Tab::Logs => "LOGS",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tab::Overview => Icon::Dashboard,
            Tab::Arch => Icon::Cpu,
            Tab::Updates => Icon::Refresh,
            Tab::Gaming => Icon::Gamepad,
            Tab::Performance => Icon::Gauge,
            Tab::Graphics => Icon::Monitor,
            Tab::Tuning => Icon::Sliders,
            Tab::Presets => Icon::Layers,
            Tab::Services => Icon::Bolt,
            Tab::Diagnose => Icon::Shield,
            Tab::Logs => Icon::Terminal,
        }
    }

    /// Kurzform für die schmale Navigationsleiste.
    pub fn short(self) -> &'static str {
        match self {
            Tab::Overview => "START",
            Tab::Arch => "ARCH",
            Tab::Updates => "UPDATES",
            Tab::Gaming => "GAMING",
            Tab::Performance => "TEMPO",
            Tab::Graphics => "GRAFIK",
            Tab::Tuning => "TUNING",
            Tab::Presets => "PRESETS",
            Tab::Services => "DIENSTE",
            Tab::Diagnose => "CHECK",
            Tab::Logs => "LOGS",
        }
    }
}

/// Optionen für den Befehl, den `playforge-run` erzeugen soll.
#[derive(Clone, Debug)]
pub struct RunOptions {
    pub hud: bool,
    pub gamemode: bool,
    pub gamescope: bool,
    pub windowed: bool,
    pub resolution: String,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            hud: true,
            gamemode: true,
            gamescope: false,
            windowed: false,
            resolution: "1920x1080".to_string(),
        }
    }
}

impl RunOptions {
    pub fn command(&self) -> String {
        let mut parts = vec!["playforge-run".to_string()];
        if self.hud {
            parts.push("--hud".to_string());
        }
        if !self.gamemode {
            parts.push("--no-gamemode".to_string());
        }
        if self.gamescope {
            parts.push("--gamescope".to_string());
            if self.windowed {
                parts.push("--windowed".to_string());
            }
            parts.push("--resolution".to_string());
            parts.push(self.resolution.clone());
        }
        parts.push("--".to_string());
        parts.push("%command%".to_string());
        parts.join(" ")
    }
}

#[derive(Clone, Debug)]
pub struct TuneDraft {
    pub governor: String,
    pub epp: String,
    pub swappiness: u32,
    pub cache_pressure: u32,
    pub max_map: u32,
    pub inotify: u32,
    pub io_scheduler: String,
    pub mesa_glthread: bool,
    pub amd_icd: String,
    pub radv_gpl: bool,
}

impl Default for TuneDraft {
    fn default() -> Self {
        Self {
            governor: "performance".to_string(),
            epp: "default".to_string(),
            swappiness: 10,
            cache_pressure: 50,
            max_map: 65_530,
            inotify: 524_288,
            io_scheduler: "mq-deadline".to_string(),
            mesa_glthread: true,
            amd_icd: "RADV".to_string(),
            radv_gpl: false,
        }
    }
}

#[derive(Clone)]
struct StatusMessage {
    ok: bool,
    text: String,
}

pub struct ControlCenter {
    pub tab: Tab,
    pub snapshot: Option<Arc<Snapshot>>,
    refresh_rx: Option<Receiver<Snapshot>>,
    last_refresh: Option<Instant>,

    pub arch: Probe,
    pub github: Github,

    pub doctor: Option<DoctorReport>,
    doctor_rx: Option<Receiver<DoctorReport>>,
    doctor_started: bool,

    pub logs: Option<Result<String, String>>,
    logs_rx: Option<Receiver<Result<String, String>>>,
    pub log_mode: LogMode,
    pub log_filter: String,

    pub profile_choice: String,
    pub shader_choice: String,
    pub gamemode_draft: GamemodeSettings,
    pub mangohud_choice: String,
    pub tune: TuneDraft,
    pub autoupdate_choice: String,
    drafts_ready: bool,

    pub run_options: RunOptions,

    pub update_report: Option<UpdateReport>,
    update_attempted: bool,
    update_check_rx: Option<Receiver<UpdateReport>>,
    update_rx: Option<Receiver<ActionEvent>>,
    pub update_log: Vec<String>,
    pub update_done: Option<ActionResult>,
    pub update_flatpak: bool,
    pub update_mirrors: bool,

    action_rx: Option<Receiver<ActionResult>>,
    action_label: String,
    status: Option<StatusMessage>,

    pub helper_available: bool,

    pub palette_open: bool,
    pub palette_query: String,
}

impl ControlCenter {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self {
            tab: Tab::Overview,
            snapshot: None,
            refresh_rx: None,
            last_refresh: None,
            arch: Probe::new(),
            github: Github::new(),
            doctor: None,
            doctor_rx: None,
            doctor_started: false,
            logs: None,
            logs_rx: None,
            log_mode: LogMode::Playforge,
            log_filter: String::new(),
            profile_choice: "balanced".to_string(),
            shader_choice: "12G".to_string(),
            gamemode_draft: GamemodeSettings::default(),
            mangohud_choice: "standard".to_string(),
            tune: TuneDraft::default(),
            autoupdate_choice: "off".to_string(),
            drafts_ready: false,
            run_options: RunOptions::default(),
            update_report: None,
            update_attempted: false,
            update_check_rx: None,
            update_rx: None,
            update_log: Vec::new(),
            update_done: None,
            update_flatpak: true,
            update_mirrors: false,
            action_rx: None,
            action_label: String::new(),
            status: None,
            helper_available: cfg!(target_os = "linux") && Path::new(actions::HELPER).exists(),
            palette_open: false,
            palette_query: String::new(),
        };
        app.schedule_refresh();
        app.arch.start();
        app
    }

    // ------------------------------------------------------------- Hintergrund

    pub fn schedule_refresh(&mut self) {
        if self.refresh_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(system::collect());
        });
        self.refresh_rx = Some(rx);
    }

    pub fn apply_helper(&mut self, args: Vec<String>, label: &str) {
        if self.action_rx.is_some() {
            return;
        }
        self.action_label = label.to_string();
        self.action_rx = Some(actions::spawn_helper(args, label.to_string()));
    }

    /// Wendet ein eingebautes Preset über den Helfer an.
    pub fn apply_preset(&mut self, id: &str) {
        self.apply_helper(
            vec!["preset-apply".to_string(), id.to_string()],
            "Preset",
        );
    }

    pub fn apply_theme(&mut self) {
        if self.action_rx.is_some() {
            return;
        }
        self.action_label = "Theme".to_string();
        self.action_rx = Some(actions::spawn_command(
            "playforge-theme".to_string(),
            Vec::new(),
        ));
    }

    pub fn start_doctor(&mut self) {
        if self.doctor_rx.is_some() {
            return;
        }
        self.doctor_started = true;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(system::run_doctor());
        });
        self.doctor_rx = Some(rx);
    }

    pub fn doctor_pending(&self) -> bool {
        self.doctor_rx.is_some()
    }

    /// Prüft im Hintergrund, ob pacman, AUR und Flatpak Updates anbieten.
    pub fn start_update_check(&mut self) {
        if self.update_check_rx.is_some() {
            return;
        }
        self.update_attempted = true;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(system::collect_updates());
        });
        self.update_check_rx = Some(rx);
    }

    pub fn update_check_pending(&self) -> bool {
        self.update_check_rx.is_some()
    }

    /// Startet das Systemupdate und zeigt die Ausgabe live an.
    pub fn start_update(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let mut args = vec!["updates".to_string(), "apply".to_string()];
        if self.update_flatpak {
            args.push("--flatpak".to_string());
        }
        if self.update_mirrors {
            args.push("--mirrors".to_string());
        }
        self.update_log.clear();
        self.update_done = None;
        self.update_rx = Some(actions::spawn_stream(args, "Systemupdate".to_string()));
    }

    pub fn update_pending(&self) -> bool {
        self.update_rx.is_some()
    }

    /// Schaltet den systemd-Timer für automatische Updates.
    pub fn apply_autoupdate(&mut self) {
        let args = vec!["autoupdate".to_string(), self.autoupdate_choice.clone()];
        self.apply_helper(args, "Auto-Update");
    }

    fn push_update_line(&mut self, line: String) {
        if line.trim().is_empty() {
            return;
        }
        self.update_log.push(line);
        if self.update_log.len() > 400 {
            let excess = self.update_log.len() - 400;
            self.update_log.drain(..excess);
        }
    }

    pub fn load_logs(&mut self) {
        if self.logs_rx.is_some() {
            return;
        }
        let mode = self.log_mode;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(system::read_logs(mode, LOG_LINES));
        });
        self.logs_rx = Some(rx);
        self.logs = None;
    }

    pub fn logs_pending(&self) -> bool {
        self.logs_rx.is_some()
    }

    pub fn action_pending(&self) -> bool {
        self.action_rx.is_some() || self.update_rx.is_some()
    }

    fn poll(&mut self) {
        self.arch.poll();
        self.github.poll();

        if let Some(rx) = &self.refresh_rx {
            match rx.try_recv() {
                Ok(snapshot) => {
                    let snapshot = Arc::new(snapshot);
                    if !self.drafts_ready {
                        self.init_drafts(&snapshot);
                    }
                    self.snapshot = Some(snapshot);
                    self.last_refresh = Some(Instant::now());
                    self.refresh_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.refresh_rx = None;
                    self.last_refresh = Some(Instant::now());
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if let Some(rx) = &self.action_rx {
            match rx.try_recv() {
                Ok(result) => {
                    let succeeded = result.ok;
                    self.status = Some(StatusMessage {
                        ok: succeeded,
                        text: result.message,
                    });
                    self.action_rx = None;
                    if succeeded {
                        self.drafts_ready = false;
                        self.schedule_refresh();
                        self.arch.refresh();
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = Some(StatusMessage {
                        ok: false,
                        text: "Die Aktion wurde unerwartet beendet.".to_string(),
                    });
                    self.action_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if let Some(rx) = self.update_check_rx.take() {
            match rx.try_recv() {
                Ok(report) => {
                    self.update_report = Some(report);
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = Some(StatusMessage {
                        ok: false,
                        text: "Die Update-Prüfung wurde unerwartet beendet.".to_string(),
                    });
                }
                Err(TryRecvError::Empty) => {
                    self.update_check_rx = Some(rx);
                }
            }
        }

        if let Some(rx) = self.update_rx.take() {
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(ActionEvent::Line(line)) => self.push_update_line(line),
                    Ok(ActionEvent::Done(result)) => {
                        let ok = result.ok;
                        self.status = Some(StatusMessage {
                            ok,
                            text: result.message.clone(),
                        });
                        self.update_done = Some(result);
                        finished = true;
                        self.drafts_ready = false;
                        self.start_update_check();
                        self.schedule_refresh();
                        self.arch.refresh();
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        if self.update_done.is_none() {
                            self.status = Some(StatusMessage {
                                ok: false,
                                text: "Die Aktualisierung wurde unerwartet beendet.".to_string(),
                            });
                        }
                        finished = true;
                        break;
                    }
                }
            }
            if !finished {
                self.update_rx = Some(rx);
            }
        }

        if let Some(rx) = &self.doctor_rx {
            match rx.try_recv() {
                Ok(report) => {
                    self.doctor = Some(report);
                    self.doctor_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.doctor_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if let Some(rx) = &self.logs_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.logs = Some(result);
                    self.logs_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.logs = Some(Err("Protokoll konnte nicht gelesen werden.".to_string()));
                    self.logs_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    fn init_drafts(&mut self, snapshot: &Snapshot) {
        let profile = snapshot.tuning.profile_saved.to_lowercase();
        self.profile_choice = if profile.starts_with("perf") {
            "performance".to_string()
        } else if profile.starts_with("reset") {
            "reset".to_string()
        } else {
            "balanced".to_string()
        };

        self.shader_choice = if snapshot.settings.shader_cache.is_empty() {
            "12G".to_string()
        } else {
            snapshot.settings.shader_cache.clone()
        };

        self.gamemode_draft = snapshot.settings.gamemode.clone();

        self.mangohud_choice = match snapshot.settings.mangohud_preset.as_str() {
            "compact" => "compact",
            "detailed" => "detailed",
            "off" => "off",
            _ => "standard",
        }
        .to_string();

        let governor = if snapshot.tuning.governor == "—" {
            snapshot
                .tuning
                .governors
                .first()
                .cloned()
                .unwrap_or_else(|| "performance".to_string())
        } else {
            snapshot.tuning.governor.clone()
        };
        let epp = if snapshot.tuning.epp == "—" {
            snapshot
                .tuning
                .epps
                .first()
                .cloned()
                .unwrap_or_else(|| "default".to_string())
        } else {
            snapshot.tuning.epp.clone()
        };
        let io_scheduler = snapshot
            .tuning
            .io_devices
            .iter()
            .map(|device| device.scheduler.clone())
            .find(|scheduler| !scheduler.is_empty())
            .unwrap_or_else(|| "mq-deadline".to_string());

        self.tune = TuneDraft {
            governor,
            epp,
            swappiness: snapshot.tuning.swappiness.unwrap_or(10).min(200) as u32,
            cache_pressure: snapshot.tuning.vfs_cache_pressure.unwrap_or(50).min(1000) as u32,
            max_map: snapshot
                .tuning
                .max_map_count
                .filter(|value| *value > 0)
                .unwrap_or(65_530)
                .min(u32::MAX as u64) as u32,
            inotify: snapshot
                .tuning
                .inotify_watches
                .unwrap_or(524_288)
                .clamp(8192, 1_048_576) as u32,
            io_scheduler,
            mesa_glthread: snapshot.tuning.graphics_env.mesa_glthread.unwrap_or(true),
            amd_icd: snapshot
                .tuning
                .graphics_env
                .amd_icd
                .clone()
                .unwrap_or_else(|| "RADV".to_string()),
            radv_gpl: snapshot.tuning.graphics_env.radv_gpl,
        };

        self.autoupdate_choice = match snapshot.tuning.autoupdate.mode.as_str() {
            "daily" => "daily",
            "weekly" => "weekly",
            _ => "off",
        }
        .to_string();

        self.drafts_ready = true;
    }

    // ------------------------------------------------------------- Oberfläche

    fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("rail")
            .resizable(false)
            .exact_width(RAIL_WIDTH)
            .frame(
                egui::Frame::new()
                    .fill(theme::INK)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .inner_margin(Margin::symmetric(10, 14)),
            )
            .show(ctx, |ui| {
                self.brand(ui);

                ui.add_space(16.0);
                ui::hairline(ui);
                ui.add_space(10.0);

                for tab in Tab::ALL {
                    self.nav_item(ui, tab);
                    ui.add_space(4.0);
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui::mono_label(ui, "YOZAKURA · 2026", theme::FAINT, 8.0);
                    ui.add_space(8.0);
                    ui::hairline(ui);
                    ui.add_space(8.0);
                    if let Some(snapshot) = &self.snapshot {
                        let profile = snapshot.tuning.profile_saved.to_lowercase();
                        let (label, color) = if profile.starts_with("perf") {
                            ("TEMPO", theme::ACCENT)
                        } else if profile.starts_with("reset") {
                            ("RESET", theme::MUTED)
                        } else {
                            ("BALANCE", theme::OK)
                        };
                        ui::badge(ui, label, color);
                    }
                });
            });
    }

    fn brand(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            let painter = ui.painter();
            let radius = CornerRadius::same(theme::INNER_RADIUS);
            painter.rect_filled(rect, radius, theme::mix(theme::NIGHT, theme::RAISED, 0.5));
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, theme::alpha(theme::ACCENT, 170)),
                egui::StrokeKind::Inside,
            );
            // Mondaufgang über zwei Bergzügen – dasselbe Emblem wie die Bildmarke
            let c = rect.center();
            let moon = Rect::from_center_size(c + Vec2::new(-1.0, -4.0), Vec2::splat(15.0));
            painter.circle_filled(moon.center(), moon.width() * 0.5, theme::STEEL);
            painter.circle_filled(
                moon.center() + Vec2::new(4.5, -2.5),
                moon.width() * 0.46,
                theme::mix(theme::NIGHT, theme::RAISED, 0.5),
            );
            for (dx, peak) in [(-8.0, 5.0), (2.0, 8.0), (9.0, 4.0)] {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(c.x + dx - 5.0, c.y + 14.0 - peak),
                        Pos2::new(c.x + dx + 5.0, c.y + 14.0),
                    ),
                    CornerRadius::same(2),
                    theme::RAISED,
                );
            }
            painter.circle_filled(c + Vec2::new(10.0, -10.0), 2.0, theme::ACCENT);

            ui.add_space(6.0);
            ui.label(
                RichText::new("PLAYFORGE")
                    .font(theme::mono(8.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new("yozakura")
                    .font(theme::mono(8.0))
                    .color(theme::ACCENT),
            );
        });
    }

    fn nav_item(&mut self, ui: &mut egui::Ui, tab: Tab) {
        let selected = self.tab == tab;
        let height = 46.0;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
        let painter = ui.painter();
        let radius = CornerRadius::same(theme::INNER_RADIUS);

        if selected {
            painter.rect_filled(rect, radius, theme::alpha(theme::ACCENT, 34));
            let bar = Rect::from_min_size(
                rect.left_top() + Vec2::new(1.0, 9.0),
                Vec2::new(2.5, height - 18.0),
            );
            painter.rect_filled(bar, CornerRadius::same(theme::PILL_RADIUS), theme::ACCENT);
        } else if response.hovered() {
            painter.rect_filled(rect, radius, theme::RAISED);
        }

        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 26.0, rect.center().y - 6.0),
            Vec2::splat(16.0),
        );
        icons::paint(
            painter,
            icon_rect,
            tab.icon(),
            if selected { theme::ACCENT } else { theme::MUTED },
        );

        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            tab.short(),
            theme::mono(8.0),
            if selected { theme::TEXT } else { theme::FAINT },
        );

        painter.text(
            rect.right_top() + Vec2::new(-7.0, 7.0),
            Align2::RIGHT_TOP,
            tab.index(),
            theme::mono(8.0),
            if selected {
                theme::ACCENT
            } else {
                theme::alpha(theme::FAINT, 140)
            },
        );

        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            self.tab = tab;
        }
    }

    fn topbar(&mut self, ctx: &egui::Context) {
        let mut refresh_now = false;
        let refreshing = self.refresh_rx.is_some();
        let pending = self.action_pending();
        let kernel = self
            .snapshot
            .as_ref()
            .map(|s| s.os.kernel.clone())
            .unwrap_or_else(|| "—".to_string());
        let ram = self
            .snapshot
            .as_ref()
            .map(|s| {
                format!(
                    "{} / {}",
                    crate::model::fmt_kb(s.mem.used_kb()),
                    crate::model::fmt_kb(s.mem.total_kb)
                )
            })
            .unwrap_or_else(|| "—".to_string());
        let ram_fraction = self
            .snapshot
            .as_ref()
            .map(|s| s.mem.ram_fraction())
            .unwrap_or(0.0);
        let temp = self
            .snapshot
            .as_ref()
            .map(|s| s.cpu.temp_text())
            .unwrap_or_else(|| "—".to_string());
        let updates = self
            .snapshot
            .as_ref()
            .map(|s| s.packages.updates.unwrap_or(0))
            .unwrap_or(0);
        let installed = self
            .github
            .installed
            .clone()
            .or_else(|| {
                self.snapshot
                    .as_ref()
                    .and_then(|s| s.system_update.installed.clone())
            })
            .unwrap_or_else(|| "—".to_string());

        egui::TopBottomPanel::top("topbar")
            .exact_height(48.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::INK)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui::kicker(
                        ui,
                        &format!("PLAYFORGE {} · {}", installed, kernel),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::icon_button(ui, Icon::Refresh, "", theme::ACCENT)
                            .on_hover_text("Systemdaten neu einlesen")
                            .clicked()
                        {
                            refresh_now = true;
                        }
                        if refreshing || pending {
                            ui.spinner();
                        }
                        if updates > 0 {
                            ui::badge(ui, &format!("{updates} Updates"), theme::ACCENT);
                        } else {
                            ui::badge(ui, "System aktuell", theme::OK);
                        }
                        ui.label(
                            RichText::new(format!("CPU {temp}"))
                                .font(theme::mono(9.0))
                                .color(theme::MUTED),
                        );
                        ui.label(
                            RichText::new(format!("RAM {ram}"))
                                .font(theme::mono(9.0))
                                .color(theme::MUTED),
                        );
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(52.0, 5.0), Sense::hover());
                        let painter = ui.painter();
                        let radius = CornerRadius::same(theme::PILL_RADIUS);
                        painter.rect_filled(rect, radius, theme::WELL);
                        painter.rect_stroke(
                            rect,
                            radius,
                            Stroke::new(1.0_f32, theme::HAIRLINE),
                            egui::StrokeKind::Inside,
                        );
                        let fill = Rect::from_min_size(
                            rect.min,
                            Vec2::new(
                                (rect.width() * ram_fraction.clamp(0.0, 1.0)).max(3.0),
                                rect.height(),
                            ),
                        );
                        painter.rect_filled(fill, radius, theme::ACCENT);
                        ui::badge(ui, "STRG K", theme::FAINT);
                    });
                });
            });

        if refresh_now {
            self.schedule_refresh();
        }
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let status = self.status.clone();
        let pending = self.action_pending();
        let label = self.action_label.clone();

        egui::TopBottomPanel::bottom("status")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::INK)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                    .inner_margin(Margin::symmetric(16, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (color, text) = match &status {
                        Some(message) if message.ok => (theme::OK, message.text.clone()),
                        Some(message) => (theme::ERROR, message.text.clone()),
                        None => (
                            theme::ACCENT,
                            "Systemdaten werden alle 8 Sekunden neu eingelesen.".to_string(),
                        ),
                    };
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(3), color);
                    ui.label(
                        RichText::new(text)
                            .font(theme::mono(9.0))
                            .color(theme::MUTED),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pending {
                            ui.spinner();
                            ui.label(
                                RichText::new(format!("{} LÄUFT …", label.to_uppercase()))
                                    .font(theme::mono(9.0))
                                    .color(theme::ACCENT),
                            );
                        } else {
                            ui.label(
                                RichText::new("PKEXEC · SYSTEMÄNDERUNGEN AUTORISIERT")
                                    .font(theme::mono(9.0))
                                    .color(theme::FAINT),
                            );
                        }
                    });
                });
            });
    }

    fn palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let mut chosen: Option<PaletteItem> = None;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        egui::Window::new("befehlspalette")
            .id(egui::Id::new("palette"))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 92.0))
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::HAIRLINE_STRONG))
                    .corner_radius(CornerRadius::same(theme::CARD_RADIUS))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.horizontal(|ui| {
                    ui::mono_label(ui, "BEFEHLSPALETTE", theme::ACCENT, 9.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui::mono_label(ui, "ESC ZUM SCHLIESSEN", theme::FAINT, 8.0);
                    });
                });
                ui.add_space(6.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_query)
                        .hint_text("Tab, Preset oder Aktion suchen …")
                        .desired_width(f32::INFINITY)
                        .font(theme::mono(12.5)),
                );
                if !response.has_focus() {
                    response.request_focus();
                }
                ui.add_space(10.0);

                let query = self.palette_query.to_lowercase();
                let mut rows: Vec<(String, PaletteItem)> = Vec::new();
                for tab in Tab::ALL {
                    rows.push((
                        format!("{}   {}", tab.index(), tab.title()),
                        PaletteItem::Tab(tab),
                    ));
                }
                for preset in crate::presets::ALL.iter() {
                    rows.push((
                        format!("PRESET · {}", preset.name),
                        PaletteItem::Preset(preset.id),
                    ));
                }
                rows.push((
                    "AKTION · System aktualisieren".to_string(),
                    PaletteItem::Action("update"),
                ));
                rows.push((
                    "AKTION · GitHub-Updates laden".to_string(),
                    PaletteItem::Action("github"),
                ));
                rows.push((
                    "AKTION · Theme neu anwenden".to_string(),
                    PaletteItem::Action("theme"),
                ));

                let mut shown = 0;
                for (label, item) in rows {
                    if shown >= 9 {
                        break;
                    }
                    if !query.is_empty() && !label.to_lowercase().contains(&query) {
                        continue;
                    }
                    shown += 1;
                    let button = ui.add(
                        egui::Button::new(
                            RichText::new(label)
                                .font(theme::mono(11.0))
                                .color(theme::TEXT),
                        )
                        .fill(theme::GLASS)
                        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
                        .corner_radius(CornerRadius::same(theme::BUTTON_RADIUS))
                        .min_size(Vec2::new(ui.available_width(), 30.0)),
                    );
                    if button.clicked() {
                        chosen = Some(item);
                    }
                }
                if shown == 0 {
                    ui::hint(ui, "Kein Treffer.");
                }
            });

        if let Some(item) = chosen {
            match item {
                PaletteItem::Tab(tab) => self.tab = tab,
                PaletteItem::Preset(id) => self.apply_preset(id),
                PaletteItem::Action("update") => {
                    self.tab = Tab::Updates;
                    self.start_update();
                }
                PaletteItem::Action("github") => {
                    self.tab = Tab::Updates;
                    self.github.start_fetch();
                }
                PaletteItem::Action(_) => self.apply_theme(),
            }
            close = true;
        }

        if close {
            self.palette_open = false;
            self.palette_query.clear();
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        match self.tab {
            Tab::Overview => ui::overview::show(self, ui),
            Tab::Arch => ui::arch::show(self, ui),
            Tab::Updates => {
                if !self.update_attempted
                    && self.update_report.is_none()
                    && !self.update_check_pending()
                {
                    self.start_update_check();
                }
                ui::updates::show(self, ui);
            }
            Tab::Gaming => ui::gaming::show(self, ui),
            Tab::Performance => ui::performance::show(self, ui),
            Tab::Graphics => ui::graphics::show(self, ui),
            Tab::Tuning => ui::tuning::show(self, ui),
            Tab::Presets => ui::presets::show(self, ui),
            Tab::Services => ui::services::show(self, ui),
            Tab::Diagnose => {
                if !self.doctor_started && self.doctor_rx.is_none() {
                    self.start_doctor();
                }
                ui::diagnose::show(self, ui);
            }
            Tab::Logs => {
                if self.logs.is_none() && self.logs_rx.is_none() {
                    self.load_logs();
                }
                ui::logs::show(self, ui);
            }
        }
    }

    fn central(&mut self, ctx: &egui::Context) {
        let tab = self.tab;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::INK).inner_margin(Margin {
                left: 22,
                right: 18,
                top: 16,
                bottom: 10,
            }))
            .show(ctx, |ui| {
                // Dämmerungsverlauf unter dem Inhalt – Indigo nach Violett.
                let canvas = ui.max_rect();
                ui::background_wash(
                    ui.painter(),
                    canvas,
                    theme::INK,
                    theme::mix(theme::NIGHT, theme::RAISED, 0.25),
                );

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui::kicker(ui, &format!("{} / {}", tab.index(), tab.slug()));
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(tab.title())
                                .font(theme::display(28.0))
                                .color(theme::TEXT),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(tab.subtitle())
                                .font(theme::sans(12.0))
                                .color(theme::MUTED),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::ghost(ui, "Befehl").clicked() {
                            self.palette_open = true;
                        }
                        if let Some(last) = self.last_refresh {
                            ui.label(
                                RichText::new(format!("AKTUALISIERT VOR {:.0} S", last.elapsed().as_secs_f32()))
                                    .font(theme::mono(9.0))
                                    .color(theme::FAINT),
                            );
                        }
                    });
                });

                ui.add_space(12.0);
                ui::hairline(ui);
                ui.add_space(12.0);

                egui::ScrollArea::vertical()
                    .id_salt("page-content")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(2.0);
                        self.content(ui);
                        ui.add_space(18.0);
                    });
            });
    }
}

/// Ein Eintrag der Befehlspalette.
#[derive(Clone, Copy)]
enum PaletteItem {
    Tab(Tab),
    Preset(&'static str),
    Action(&'static str),
}

impl eframe::App for ControlCenter {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();

        if ctx.input(|i| i.key_pressed(egui::Key::K) && i.modifiers.command) {
            self.palette_open = !self.palette_open;
            self.palette_query.clear();
        }

        let due = self
            .last_refresh
            .map(|last| last.elapsed() >= REFRESH_INTERVAL)
            .unwrap_or(true);
        if due {
            self.schedule_refresh();
        }

        self.rail(ctx);
        self.topbar(ctx);
        self.status_bar(ctx);
        self.central(ctx);
        self.palette(ctx);

        if self.refresh_rx.is_some()
            || self.action_rx.is_some()
            || self.doctor_rx.is_some()
            || self.logs_rx.is_some()
            || self.update_rx.is_some()
            || self.update_check_rx.is_some()
            || self.github.busy()
            || self.palette_open
        {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
}
