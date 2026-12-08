//! Startseite: Systemstatus, Spielbereitschaft und Schnellaktionen.

use eframe::egui::{self, Align, Layout, RichText, Vec2};

use crate::app::{ControlCenter, Tab};
use crate::icons::Icon;
use crate::model::{fmt_age, fmt_kb, fmt_uptime, load_color};
use crate::theme;
use crate::ui;

pub fn show(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let Some(snap) = cc.snapshot.clone() else {
        ui::skeleton(ui);
        return;
    };

    ui::helper_notice(cc, ui);

    let gpu = snap
        .gpus
        .first()
        .map(|gpu| gpu.name.clone())
        .unwrap_or_else(|| "—".to_string());
    let updates = snap.packages.updates.unwrap_or(0);

    ui::grid(ui, &[1.0, 1.0, 1.0, 1.0], |ui, column| match column {
        0 => ui::metric(
            ui,
            "CPU",
            &snap.cpu.freq_text(),
            &format!("{} · {}", snap.cpu.temp_text(), snap.cpu.governor),
            load_color(snap.cpu.load.map(|load| load[0]).unwrap_or(0.0) / 4.0),
        ),
        1 => ui::metric(
            ui,
            "Arbeitsspeicher",
            &fmt_kb(snap.mem.used_kb()),
            &format!("von {} · {}", fmt_kb(snap.mem.total_kb), snap.mem.zram),
            load_color(snap.mem.ram_fraction()),
        ),
        2 => ui::metric(
            ui,
            "Grafik",
            &ui::truncate(&gpu, 22),
            &snap
                .gpus
                .first()
                .and_then(|gpu| gpu.driver.clone())
                .unwrap_or_else(|| "Treiber unbekannt".to_string()),
            theme::STEEL,
        ),
        3 => ui::metric(
            ui,
            "Updates",
            &updates.to_string(),
            &if updates == 0 {
                "System aktuell".to_string()
            } else {
                "Pakete warten".to_string()
            },
            if updates == 0 { theme::OK } else { theme::ACCENT },
        ),
        _ => {}
    });

    ui.add_space(ui::GAP);

    ui::grid(ui, &[1.25, 1.0], |ui, column| {
        if column == 0 {
            readiness(ui, &snap);
        } else {
            basis(cc, ui);
        }
    });

    ui.add_space(ui::GAP);
    quick_presets(cc, ui);
    ui.add_space(ui::GAP);

    ui::grid(ui, &[1.0, 1.0, 1.0, 1.0], |ui, column| {
        quick_actions(cc, ui, column);
    });

    ui.add_space(ui::GAP);

    ui::grid(ui, &[1.0, 1.0], |ui, column| {
        if column == 0 {
            services(ui, &snap);
        } else {
            system(ui, &snap);
        }
    });
}

fn readiness(ui: &mut egui::Ui, snap: &crate::model::Snapshot) {
    let status = &snap.system_update;
    ui::panel_titled(ui, "Spielbereitschaft", "steam · gamemode · mangohud", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui::chip(ui, snap.gaming.steam, "Steam");
            ui::chip(ui, snap.gaming.gamemode, "GameMode");
            ui::chip(ui, snap.gaming.mangohud, "MangoHud");
            ui::chip(ui, snap.gaming.gamescope, "Gamescope");
            ui::chip(ui, snap.gaming.lutris, "Lutris");
            ui::chip(ui, snap.gaming.goverlay, "Goverlay");
            ui::chip(ui, snap.gaming.wine, "Wine");
            ui::chip(ui, snap.gaming.lact, "LACT");
        });

        ui.add_space(12.0);
        ui::hairline(ui);
        ui.add_space(10.0);

        if status.update_available {
            ui::notice(
                ui,
                Icon::Refresh,
                theme::ACCENT,
                &format!(
                    "Neue Playforge-Systemdateien: {} → {}",
                    status.installed.as_deref().unwrap_or("unbekannt"),
                    status.available.as_deref().unwrap_or("neu")
                ),
            );
        } else if status.installed.is_some() {
            ui::notice(
                ui,
                Icon::Check,
                theme::OK,
                &format!(
                    "Playforge {} installiert – Systemdateien sind aktuell.",
                    status.installed.as_deref().unwrap_or("")
                ),
            );
        } else {
            ui::hint(ui, "Noch keine Version gemeldet. Unter Updates prüfen.");
        }
    });
}

fn basis(cc: &ControlCenter, ui: &mut egui::Ui) {
    let kernel = cc
        .snapshot
        .as_ref()
        .map(|snap| snap.os.kernel.clone())
        .unwrap_or_else(|| "—".to_string());
    let facts = cc.arch.facts.clone();

    ui::panel_titled(ui, "Arch-Basis", "kernel · keyring · spiegel", |ui| {
        ui::kv(ui, "kernel", &kernel);
        if let Some(facts) = &facts {
            ui::kv(ui, "arch", &facts.arch);
            ui::kv(
                ui,
                "keyring",
                facts.keyring.as_deref().unwrap_or("unbekannt"),
            );
            ui::kv(
                ui,
                "spiegelliste",
                &match facts.mirror_days {
                    Some(days) => format!("{days} Tage alt"),
                    None => "unbekannt".to_string(),
                },
            );
            ui.add_space(8.0);
            if facts.reboot {
                ui::badge(ui, "Neustart offen", theme::WARN);
            } else {
                ui::badge(ui, "kein Neustart nötig", theme::OK);
            }
        } else {
            ui::hint(ui, "Arch-Daten werden gelesen …");
        }
    });
}

fn quick_presets(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let current = cc.profile_choice.clone();
    let helper = cc.helper_available;
    let active = crate::presets::ALL
        .iter()
        .position(|preset| crate::presets::profile_matches(preset.id, &current));
    let mut choice: Option<&'static str> = None;

    ui::panel_titled(ui, "Presets", "ein klick · viele werte", |ui| {
        ui::hint(
            ui,
            "Setzt Leistung, HUD, shader-Cache und Kernel-Parameter in einem Zug.",
        );
        ui.add_space(10.0);
        if let Some(index) = ui::preset_bar(
            ui,
            &crate::presets::ALL.iter().map(|p| p.name).collect::<Vec<_>>(),
            active,
            helper,
        ) {
            choice = Some(crate::presets::ALL[index].id);
        }
        ui.add_space(10.0);
        if let Some(index) = active {
            let preset = &crate::presets::ALL[index];
            ui::kv(ui, "aktiv", preset.name);
            ui::kv(ui, "wirkt auf", &format!("{} Werte", preset.rows.len()));
        } else {
            ui::hint(
                ui,
                "Noch kein Preset gesetzt – der aktuelle Stand bleibt, bis du eines anwendest.",
            );
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui::ghost(ui, "Alle Presets").clicked() {
                cc.tab = crate::app::Tab::Presets;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui::mono_label(
                    ui,
                    if active.is_some() {
                        "PROFIL GESETZT"
                    } else {
                        "KEIN PRESET GESETZT"
                    },
                    if active.is_some() {
                        theme::ACCENT_GLOW
                    } else {
                        theme::FAINT
                    },
                    8.5,
                );
            });
        });
    });

    if let Some(id) = choice {
        cc.apply_preset(id);
    }
}

fn quick_actions(cc: &mut ControlCenter, ui: &mut egui::Ui, column: usize) {
    let mut go: Option<usize> = None;
    match column {
        0 => {
            if ui::action_tile(
                ui,
                Icon::Refresh,
                "System aktualisieren",
                "pacman, Flatpak und Playforge-Dateien auf den neuesten Stand.",
                theme::ACCENT,
            )
            .clicked()
            {
                go = Some(0);
            }
        }
        1 => {
            if ui::action_tile(
                ui,
                Icon::Cpu,
                "GitHub-Updates",
                "Releases laden, prüfen und direkt aus der App installieren.",
                theme::STEEL,
            )
            .clicked()
            {
                go = Some(1);
            }
        }
        2 => {
            if ui::action_tile(
                ui,
                Icon::Gamepad,
                "Spiel starten",
                "Startoptionen mit GameMode, MangoHud und Gamescope bauen.",
                theme::ACCENT,
            )
            .clicked()
            {
                go = Some(2);
            }
        }
        _ => {
            if ui::action_tile(
                ui,
                Icon::Shield,
                "Systemcheck",
                "playforge-doctor prüft Treiber, Vulkan, 32-Bit und Tuning.",
                theme::OK,
            )
            .clicked()
            {
                go = Some(3);
            }
        }
    }

    if let Some(index) = go {
        match index {
            0 => cc.tab = Tab::Updates,
            1 => {
                cc.tab = Tab::Updates;
                cc.github.start_fetch();
            }
            2 => cc.tab = Tab::Gaming,
            _ => cc.tab = Tab::Diagnose,
        }
    }
}

fn services(ui: &mut egui::Ui, snap: &crate::model::Snapshot) {
    ui::panel_titled(ui, "Dienste", "systemd", |ui| {
        if snap.services.is_empty() {
            ui::hint(ui, "Keine Dienste gemeldet.");
            return;
        }
        for service in snap.services.iter().take(6) {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(ui::truncate(&service.label, 22))
                        .font(theme::sans(12.0))
                        .color(theme::TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui::badge(ui, service.state.label(), service.state.color());
                });
            });
        }
    });
}

fn system(ui: &mut egui::Ui, snap: &crate::model::Snapshot) {
    ui::panel_titled(ui, "System", "os · session · laufzeit", |ui| {
        ui::kv(ui, "Distribution", &snap.os.distro);
        ui::kv(ui, "Kernel", &snap.os.kernel);
        ui::kv(ui, "Sitzung", &snap.os.session);
        ui::kv(ui, "Start", &snap.os.boot_mode);
        ui::kv(
            ui,
            "Laufzeit",
            &snap
                .os
                .uptime_secs
                .map(fmt_uptime)
                .unwrap_or_else(|| "—".to_string()),
        );
        ui::kv(ui, "Hostname", &snap.os.hostname);
        if let Some(checked) = snap.system_update.checked {
            ui::kv(ui, "Update-Prüfung", &fmt_age(checked));
        }
    });
}
