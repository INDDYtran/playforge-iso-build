//! Updates: pacman, GitHub-Systemupdate, ISO-Download und Automatik.

use std::path::PathBuf;

use eframe::egui::{self, Align, Layout, RichText, Vec2};

use crate::app::ControlCenter;
use crate::icons::Icon;
use crate::model::{fmt_age, Snapshot, SystemUpdate};
use crate::theme;
use crate::ui;

pub fn show(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let Some(snap) = cc.snapshot.clone() else {
        ui::skeleton(ui);
        return;
    };

    ui::helper_notice(cc, ui);

    status_card(cc, ui);
    ui.add_space(ui::GAP);

    github_card(cc, ui, &snap);
    ui.add_space(ui::GAP);

    ui::grid(ui, &[1.0, 1.0], |ui, column| {
        if column == 0 {
            iso_card(cc, ui);
        } else {
            auto_card(cc, ui, &snap);
        }
    });
}

fn status_card(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let report = cc.update_report.clone();
    let pending = cc.update_check_pending();

    ui::panel_titled(ui, "Paketquellen", "pacman · aur · flatpak", |ui| {
        ui.horizontal(|ui| {
            ui::hint(
                ui,
                "Prüft pacman, den AUR-Helfer und Flatpak, ohne etwas zu installieren.",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!pending, |ui| {
                    if ui::icon_button(ui, Icon::Refresh, "Jetzt prüfen", theme::ACCENT).clicked() {
                        cc.start_update_check();
                    }
                });
                if pending {
                    ui.spinner();
                }
            });
        });

        ui.add_space(12.0);

        match &report {
            None => {
                ui::mono_label(ui, "NOCH KEINE PRÜFUNG DURCHGEFÜHRT", theme::FAINT, 9.0);
            }
            Some(report) => {
                if let Some(error) = &report.error {
                    ui::notice(ui, Icon::Warn, theme::WARN, error);
                    ui.add_space(10.0);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    count_badge(ui, "pacman", report.pacman.len(), theme::ACCENT);
                    count_badge(
                        ui,
                        report.aur_helper.as_deref().unwrap_or("AUR"),
                        report.aur.len(),
                        theme::STEEL,
                    );
                    if report.flatpak_available {
                        count_badge(ui, "Flatpak", report.flatpak, theme::OK);
                    } else {
                        ui::badge(ui, "Flatpak nicht installiert", theme::MUTED);
                    }
                    if let Some(checked) = report.checked {
                        ui::badge(ui, &format!("geprüft {}", fmt_age(checked)), theme::FAINT);
                    }
                });

                if !report.pacman.is_empty() {
                    ui.add_space(10.0);
                    egui::CollapsingHeader::new(
                        RichText::new(format!("pacman-Pakete ({})", report.pacman.len()))
                            .font(theme::mono(10.0))
                            .color(theme::MUTED),
                    )
                    .id_salt("update-pacman")
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        ui::code_block(
                            ui,
                            "update-pacman-list",
                            "pacman -Qu",
                            &report.pacman.join("\n"),
                            190.0,
                        );
                    });
                }

                if !report.aur.is_empty() {
                    ui.add_space(8.0);
                    egui::CollapsingHeader::new(
                        RichText::new(format!("AUR-Pakete ({})", report.aur.len()))
                            .font(theme::mono(10.0))
                            .color(theme::MUTED),
                    )
                    .id_salt("update-aur")
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        ui::code_block(
                            ui,
                            "update-aur-list",
                            "aur -Qua",
                            &report.aur.join("\n"),
                            190.0,
                        );
                    });
                }

                if report.pacman.is_empty() && report.aur.is_empty() && report.flatpak == 0 {
                    ui.add_space(10.0);
                    ui::notice(ui, Icon::Check, theme::OK, "Alles aktuell.");
                }
            }
        }
    });
}

fn count_badge(ui: &mut egui::Ui, label: &str, count: usize, color: egui::Color32) {
    if count == 0 {
        ui::badge(ui, &format!("{label}: aktuell"), theme::OK);
    } else {
        ui::badge(ui, &format!("{label}: {count}"), color);
    }
}

// ---------------------------------------------------------------- GitHub

fn github_card(cc: &mut ControlCenter, ui: &mut egui::Ui, snap: &Snapshot) {
    let installed = cc
        .github
        .installed
        .clone()
        .or_else(|| snap.system_update.installed.clone());
    let loading = cc.github.loading;
    let busy = cc.github.busy();
    let error = cc.github.error.clone();
    let download = cc.github.download.clone();
    let ready = cc.github.ready_update();
    let releases: Vec<(String, String, String, bool, bool)> = cc
        .github
        .releases
        .iter()
        .take(4)
        .map(|release| {
            (
                release.tag.clone(),
                release.name.clone(),
                release.published.clone(),
                release.system_update().is_some(),
                release.has_iso(),
            )
        })
        .collect();
    let has_update = releases.iter().any(|(_, _, _, system, _)| *system);

    let mut fetch = false;
    let mut load = false;
    let mut apply_path: Option<PathBuf> = None;
    let mut rollback = false;
    let mut clear = false;

    ui::panel_titled(ui, "GitHub-Systemupdate", "releases · signiert", |ui| {
        ui::hint(
            ui,
            "Lädt Skripte, Theme, Konfiguration und das Control Center direkt aus dem \
             GitHub-Release des Projekts – ohne Terminal. Kernel, Pakete und eigene \
             Dateien bleiben unangetastet.",
        );

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui::badge(
                ui,
                &format!("installiert {}", installed.as_deref().unwrap_or("—")),
                theme::INFO,
            );
            if let Some((tag, _, _, system, _)) = releases.first() {
                if *system {
                    ui::badge(ui, &format!("Release {tag}"), theme::ACCENT);
                }
            }
            if snap.system_update.update_available {
                ui::badge(ui, "Update verfügbar", theme::ACCENT);
            } else if !releases.is_empty() {
                ui::badge(ui, "aktuell", theme::OK);
            }
            ui::badge(ui, "sha256 + Ed25519", theme::FAINT);
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!loading, |ui| {
                if ui::ghost(ui, if loading { "Lädt …" } else { "Releases prüfen" }).clicked() {
                    fetch = true;
                }
            });
            ui.add_enabled_ui(!busy && has_update && cc.helper_available, |ui| {
                if ui::primary(ui, "Systemupdate laden").clicked() {
                    load = true;
                }
            });
            if loading || busy {
                ui.spinner();
            }
            if ui
                .add_enabled(cc.helper_available && !busy, egui::Button::new(
                    RichText::new("ROLLBACK")
                        .font(theme::mono(9.0))
                        .color(theme::MUTED),
                ))
                .clicked()
            {
                rollback = true;
            }
        });

        if let Some(error) = &error {
            ui.add_space(10.0);
            ui::notice(ui, Icon::Warn, theme::WARN, error);
        }

        if let Some(download) = &download {
            ui.add_space(12.0);
            ui::progress_row(
                ui,
                &download.label,
                &format!("{:.0} %", download.fraction * 100.0),
                download.fraction,
            );
            if !download.message.is_empty() {
                ui.add_space(6.0);
                ui::mono_label(ui, &download.message.to_uppercase(), theme::FAINT, 8.0);
            }
            if download.finished {
                ui.add_space(10.0);
                match download.ok {
                    Some(true) => ui::notice(ui, Icon::Check, theme::OK, "Geprüft und bereit zur Installation."),
                    _ => ui::notice(ui, Icon::Warn, theme::ERROR, "Download unbrauchbar – nichts wird installiert."),
                };
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if let Some(path) = &ready {
                        if ui::primary(ui, "Jetzt installieren").clicked() {
                            apply_path = Some(path.clone());
                        }
                    }
                    if ui::ghost(ui, "Verwerfen").clicked() {
                        clear = true;
                    }
                });
            }
        }

        if !releases.is_empty() {
            ui.add_space(12.0);
            ui::hairline(ui);
            ui.add_space(8.0);
            for (tag, name, date, system, iso) in &releases {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tag)
                            .font(theme::mono(10.0))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(ui::truncate(name, 34))
                            .font(theme::sans(11.5))
                            .color(theme::MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(date)
                                .font(theme::mono(9.0))
                                .color(theme::FAINT),
                        );
                        if *system {
                            ui::badge(ui, "System", theme::ACCENT);
                        }
                        if *iso {
                            ui::badge(ui, "ISO", theme::STEEL);
                        }
                    });
                });
                ui.add_space(2.0);
            }
        } else if !loading {
            ui.add_space(10.0);
            ui::mono_label(ui, "NOCH KEINE RELEASE-DATEN", theme::FAINT, 9.0);
        }
    });

    if fetch {
        cc.github.start_fetch();
    }
    if load {
        cc.github.start_update();
    }
    if let Some(path) = apply_path {
        cc.apply_helper(
            vec![
                "update-archive".to_string(),
                path.to_string_lossy().to_string(),
            ],
            "GitHub-Update",
        );
    }
    if rollback {
        cc.apply_helper(vec!["update-rollback".to_string()], "Rollback");
    }
    if clear {
        cc.github.download = None;
    }
}

// ---------------------------------------------------------------- ISO

fn iso_card(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let release = cc
        .github
        .releases
        .iter()
        .find(|release| release.has_iso())
        .cloned();
    let download = cc.github.download.clone();
    let busy = cc.github.busy();
    let mut start = false;

    ui::panel_titled(ui, "ISO herunterladen", "release · teile", |ui| {
        ui::hint(
            ui,
            "Zieht das neueste ISO aus dem Release, setzt die Teile zusammen und prüft \
             die SHA-256-Summe. Ablage: ~/.cache/playforge.",
        );
        ui.add_space(10.0);

        match &release {
            None => {
                ui::mono_label(ui, "KEIN ISO-RELEASE GELADEN", theme::FAINT, 9.0);
            }
            Some(release) => {
                let parts = release.iso_parts();
                let size: u64 = parts.iter().map(|part| part.size).sum();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    ui::badge(ui, &release.tag, theme::ACCENT);
                    ui::badge(ui, &format!("{} Teile", parts.len()), theme::STEEL);
                    ui::badge(ui, &format!("{:.1} GB", size as f64 / 1_000_000_000.0), theme::MUTED);
                });
                if let Some(name) = release.iso_name() {
                    ui.add_space(6.0);
                    ui::mono_label(ui, &name, theme::MUTED, 9.0);
                }
                ui.add_space(10.0);
                ui.add_enabled_ui(!busy && cc.helper_available, |ui| {
                    if ui::primary(ui, "ISO laden").clicked() {
                        start = true;
                    }
                });
            }
        }

        if let Some(download) = &download {
            if download.finished {
                ui.add_space(10.0);
                ui::mono_label(
                    ui,
                    &download.path.to_string_lossy(),
                    theme::FAINT,
                    8.5,
                );
            }
        }
    });

    if start {
        cc.github.start_iso();
    }
}

// ---------------------------------------------------------------- Automatik

fn auto_card(cc: &mut ControlCenter, ui: &mut egui::Ui, snap: &Snapshot) {
    let auto = snap.tuning.autoupdate.clone();
    let status: &SystemUpdate = &snap.system_update;

    ui::panel_titled(ui, "Automatik", "systemd-timer", |ui| {
        ui::hint(
            ui,
            "Aktualisiert pacman und Flatpak ohne geöffnetes Control Center – als \
             systemd-Timer, nicht als Hintergrunddienst.",
        );
        ui.add_space(10.0);

        ui::kicker(ui, "Intervall");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for (value, label) in [("off", "Aus"), ("daily", "Täglich"), ("weekly", "Wöchentlich")] {
                if ui::choice(ui, cc.autoupdate_choice == value, label).clicked() {
                    cc.autoupdate_choice = value.to_string();
                }
            }
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            if auto.timer_active {
                ui::badge(ui, "Timer aktiv", theme::OK);
            } else {
                ui::badge(ui, "Timer aus", theme::MUTED);
            }
            match auto.last_update {
                Some(time) => ui::badge(ui, &format!("zuletzt {}", fmt_age(time)), theme::INFO),
                None => ui::badge(ui, "noch nie gelaufen", theme::FAINT),
            };
            if status.timer_active {
                ui::badge(ui, "Update-Prüfung aktiv", theme::OK);
            }
        });

        ui.add_space(12.0);
        ui::hairline(ui);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!cc.action_pending() && cc.helper_available, |ui| {
                if ui::primary(ui, "Automatik übernehmen").clicked() {
                    cc.apply_autoupdate();
                }
            });
            if cc.action_pending() {
                ui.spinner();
            }
        });
    });
}
