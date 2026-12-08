//! Arch-Basis: Kernel, Paketstand und Wartung.

use eframe::egui::{self, Layout, Align, RichText, Vec2};

use crate::app::ControlCenter;
use crate::archinfo::Facts;
use crate::icons::Icon;
use crate::model::Snapshot;
use crate::theme;
use crate::ui;

pub fn show(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    let Some(snap) = cc.snapshot.clone() else {
        ui::skeleton(ui);
        return;
    };

    ui::helper_notice(cc, ui);

    let facts = cc.arch.facts.clone();
    let running = facts
        .as_ref()
        .map(|facts| facts.running.clone())
        .unwrap_or_else(|| snap.os.kernel.clone());
    let keyring = facts
        .as_ref()
        .and_then(|facts| facts.keyring.clone())
        .unwrap_or_else(|| "—".to_string());
    let pacman = facts
        .as_ref()
        .and_then(|facts| facts.pacman.clone())
        .unwrap_or_else(|| "—".to_string());
    let mirrors = facts
        .as_ref()
        .and_then(|facts| facts.mirror_days)
        .map(|days| format!("{days} Tage"))
        .unwrap_or_else(|| "—".to_string());

    ui::grid(ui, &[1.0, 1.0, 1.0, 1.0], |ui, column| match column {
        0 => ui::metric(
            ui,
            "Laufender Kernel",
            &ui::truncate(&running, 16),
            "aus /usr/lib/modules",
            theme::ACCENT,
        ),
        1 => ui::metric(
            ui,
            "Keyring",
            &ui::truncate(&keyring, 14),
            "archlinux-keyring",
            theme::STEEL,
        ),
        2 => ui::metric(
            ui,
            "Pacman",
            &ui::truncate(&pacman, 20),
            "Paketverwaltung",
            theme::OK,
        ),
        3 => ui::metric(ui, "Spiegelliste", &mirrors, "pacman.d/mirrorlist", theme::MUTED),
        _ => {}
    });

    ui.add_space(ui::GAP);
    ui::grid(ui, &[1.35, 1.0], |ui, column| {
        if column == 0 {
            upgrade(cc, ui, &snap);
        } else {
            kernels(cc, ui, facts.as_ref());
        }
    });

    ui.add_space(ui::GAP);
    maintenance(cc, ui, facts.as_ref());

    ui.add_space(ui::GAP);
    session(cc, ui, &snap);
}

/// Sitzung: Hyprland ist die einzige mitgelieferte Sitzung.
fn session(cc: &mut ControlCenter, ui: &mut egui::Ui, snap: &Snapshot) {
    let running = snap.os.session.clone();
    let preferred = snap.os.default_session.clone();

    ui::panel_titled(ui, "Sitzung", "hyprland · sddm", |ui| {
        ui::kv(ui, "Läuft gerade", &running);
        ui::kv(
            ui,
            "Anmeldung",
            if preferred == "hyprland" { "Hyprland" } else { "freie Auswahl" },
        );
        ui.add_space(10.0);
        ui::grid(ui, &[1.0], |ui, column| {
            if column != 0 {
                return;
            }
            let active = preferred == "hyprland";
            let response = ui::action_tile(
                ui,
                if active { Icon::Check } else { Icon::Monitor },
                "Hyprland",
                "Kachel-Compositor, kurz und schnell",
                if active { theme::OK } else { theme::ACCENT },
            );
            if response.clicked() && cc.helper_available && !active {
                cc.apply_helper(
                    vec!["session".to_string(), "hyprland".to_string()],
                    "Hyprland",
                );
            }
        });
        ui.add_space(10.0);
        ui::mono_label(
            ui,
            "DIE ÄNDERUNG WIRKT BEIM NÄCHSTEN START – ABMELDEN UND NEU ANMELDEN REICHT NICHT",
            theme::FAINT,
            8.5,
        );
    });
}

fn upgrade(cc: &mut ControlCenter, ui: &mut egui::Ui, snap: &Snapshot) {
    let pending = cc.update_pending();
    let log = cc.update_log.join("\n");
    let done = cc.update_done.clone();
    let status = &snap.system_update;

    ui::panel_titled(ui, "Arch-Basis aktualisieren", "pacman -syu", |ui| {
        ui::hint(
            ui,
            "Arch ist ein Rolling Release: Ein vollständiges Upgrade bringt Kernel, \
             Pakete und Bibliotheken auf den neuesten Stand. Danach ist meist ein \
             Neustart sinnvoll.",
        );

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            if let Some(installed) = &status.installed {
                ui::badge(ui, &format!("Playforge {installed}"), theme::INFO);
            }
            match snap.packages.updates {
                Some(0) => ui::badge(ui, "keine Paketupdates", theme::OK),
                Some(count) => ui::badge(ui, &format!("{count} Paketupdates"), theme::ACCENT),
                None => ui::badge(ui, "Paketstand unbekannt", theme::FAINT),
            };
            if let Some(sync) = snap.packages.last_sync {
                ui::badge(ui, &format!("Sync {}", crate::model::fmt_age(sync)), theme::FAINT);
            }
            if !snap.packages.multilib {
                ui::badge(ui, "multilib fehlt", theme::WARN);
            }
        });

        ui.add_space(12.0);
        ui.checkbox(&mut cc.update_flatpak, "Flatpak mit aktualisieren");
        ui.checkbox(&mut cc.update_mirrors, "Spiegelserver mit reflector erneuern");

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!pending && cc.helper_available, |ui| {
                if ui::primary(ui, "Upgrade starten").clicked() {
                    cc.start_update();
                }
            });
            if pending {
                ui.spinner();
                ui::mono_label(ui, "LÄUFT …", theme::ACCENT, 9.0);
            } else if let Some(result) = &done {
                ui::badge(
                    ui,
                    if result.ok { "abgeschlossen" } else { "abgebrochen" },
                    if result.ok { theme::OK } else { theme::ERROR },
                );
            }
        });

        if !log.is_empty() {
            ui.add_space(12.0);
            ui::code_block(ui, "arch-upgrade-log", "ausgabe", &log, 220.0);
        }
    });
}

fn kernels(cc: &mut ControlCenter, ui: &mut egui::Ui, facts: Option<&Facts>) {
    ui::panel_titled(ui, "Kernel", "auswahl · installiert", |ui| {
        ui::hint(
            ui,
            "Der Gaming-Kernel (zen) ist voreingestellt. Ein zweiter Kernel bleibt \
             als Rettungsweg installiert.",
        );
        ui.add_space(10.0);

        let Some(facts) = facts else {
            ui::hint(ui, "Kernel-Liste wird gelesen …");
            return;
        };

        for kernel in &facts.kernels {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(crate::archinfo::kernel_label(kernel.package))
                            .font(theme::sans(12.0))
                            .color(theme::TEXT),
                    );
                    ui.label(
                        RichText::new(match &kernel.version {
                            Some(version) => format!("{} · {version}", kernel.package),
                            None => format!("{} · nicht installiert", kernel.package),
                        })
                        .font(theme::mono(9.0))
                        .color(theme::FAINT),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let running = facts.running.starts_with(
                        kernel
                            .version
                            .as_deref()
                            .unwrap_or("")
                            .split('.')
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(".")
                            .as_str(),
                    );
                    if running && kernel.installed() {
                        ui::badge(ui, "läuft", theme::ACCENT);
                    } else if kernel.installed() {
                        ui::badge(ui, "installiert", theme::OK);
                    } else if ui
                        .add_enabled(
                            cc.helper_available,
                            egui::Button::new(
                                RichText::new("INSTALLIEREN")
                                    .font(theme::mono(9.0))
                                    .color(theme::TEXT),
                            )
                            .fill(theme::RAISED)
                            .min_size(Vec2::new(96.0, 24.0)),
                        )
                        .clicked()
                    {
                        cc.apply_helper(
                            vec!["kernel".to_string(), kernel.package.to_string()],
                            "Kernel",
                        );
                    }
                });
            });
            if kernel.package != "linux-lts" {
                ui.add_space(6.0);
                ui::hairline(ui);
                ui.add_space(6.0);
            }
        }
    });
}

fn maintenance(cc: &mut ControlCenter, ui: &mut egui::Ui, facts: Option<&Facts>) {
    let db_lock = facts.map(|facts| facts.db_lock).unwrap_or(false);
    let reboot = facts.map(|facts| facts.reboot).unwrap_or(false);
    let mut action: Option<&'static str> = None;

    ui::panel_titled(ui, "Wartung", "keyring · spiegel · initramfs", |ui| {
        if db_lock {
            ui::notice(
                ui,
                Icon::Warn,
                theme::WARN,
                "Die pacman-Datenbank ist gesperrt (/var/lib/pacman/db.lck). \
                 Läuft gerade ein Update, warte einfach ab.",
            );
            ui.add_space(10.0);
        }
        if reboot {
            ui::notice(
                ui,
                Icon::Refresh,
                theme::ACCENT,
                "Ein neuer Kernel liegt bereit. Ein Neustart aktiviert ihn.",
            );
            ui.add_space(10.0);
        }

        ui::grid(ui, &[1.0, 1.0, 1.0], |ui, column| {
            let (icon, title, note, key) = match column {
                0 => (
                    Icon::Shield,
                    "Keyring erneuern",
                    "archlinux-keyring und Paketschlüssel neu laden.",
                    "keyring",
                ),
                1 => (
                    Icon::Refresh,
                    "Spiegel erneuern",
                    "reflector wählt schnelle HTTPS-Spiegel.",
                    "mirrors",
                ),
                _ => (
                    Icon::Bolt,
                    "Initramfs bauen",
                    "mkinitcpio -P nach Kernel- oder Treiberwechsel.",
                    "initramfs",
                ),
            };
            let response = ui::action_tile(ui, icon, title, note, theme::ACCENT);
            if response.clicked() && cc.helper_available {
                action = Some(key);
            }
        });

        ui.add_space(10.0);
        ui::mono_label(
            ui,
            "ALLE AKTIONEN LAUFEN ÜBER PKEXEC UND WERDEN VORHER GEPRÜFT",
            theme::FAINT,
            8.5,
        );
    });

    if let Some(key) = action {
        let label = match key {
            "keyring" => "Keyring",
            "mirrors" => "Spiegel",
            _ => "Initramfs",
        };
        cc.apply_helper(vec![key.to_string()], label);
    }
}