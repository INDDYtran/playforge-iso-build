//! Presets: fertige Bündel aus Leistung, HUD und Kernel-Parametern.
//!
//! Oben sitzt ein Streifen mit allen Presets als Chips – er zeigt auf einen
//! Blick, was gesetzt ist, und wendet eines mit einem Klick an. Darunter
//! erklärt eine Karte pro Preset, welche Werte sich ändern.

use eframe::egui::{self, Align, Layout};

use crate::app::ControlCenter;
use crate::icons::Icon;
use crate::theme;
use crate::ui;

pub fn show(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    ui::helper_notice(cc, ui);

    let current = cc.profile_choice.clone();
    let helper = cc.helper_available;
    let active = crate::presets::ALL
        .iter()
        .position(|preset| crate::presets::profile_matches(preset.id, &current));

    ui::notice(
        ui,
        Icon::Bolt,
        theme::ACCENT,
        "Ein Preset setzt mehrere Werte gleichzeitig – Profil, CPU, Shader-Cache, \
         GameMode, MangoHud und Kernel-Parameter. Jeder Wert bleibt im Feintuning \
         einzeln änderbar.",
    );
    ui.add_space(12.0);

    let bar = ui::preset_bar(
        ui,
        &crate::presets::ALL.iter().map(|p| p.name).collect::<Vec<_>>(),
        active,
        helper,
    );
    let mut choice = bar.map(|index| crate::presets::ALL[index].id);

    ui.add_space(14.0);
    ui::section(ui, "Preset-Karten");
    ui::grid(ui, &[1.0, 1.0], |ui, column| {
        for (index, preset) in crate::presets::ALL.iter().enumerate() {
            if index % 2 != column {
                continue;
            }
            let is_active = active == Some(index);
            ui::panel_hover(ui, index as u64, is_active, |ui| {
                ui::preset_header(ui, preset.name, preset.tag, preset.desc, is_active);
                ui.add_space(12.0);
                ui::hairline(ui);
                ui.add_space(12.0);
                ui::diff_grid(ui, preset.rows);
                ui.add_space(12.0);
                ui::hairline(ui);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(helper, |ui| {
                        if ui::primary(ui, if is_active { "Neu anwenden" } else { "Anwenden" })
                            .clicked()
                        {
                            choice = Some(preset.id);
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let note = if is_active {
                            "aktives preset".to_string()
                        } else {
                            format!("{} werte", preset.rows.len())
                        };
                        ui::mono_label(
                            ui,
                            &note,
                            if is_active { theme::ACCENT } else { theme::FAINT },
                            9.0,
                        );
                    });
                });
            });
            ui.add_space(ui::GAP);
        }
    });

    ui.add_space(6.0);
    ui::panel_titled(ui, "Eigene Werte", "feintuning", |ui| {
        ui::hint(
            ui,
            "Presets sind Startpunkte. Dauerhafte eigene Kombinationen entstehen im \
             Feintuning: dort lassen sich Governor, sysctl-Werte, Scheduler und \
             Grafik-Umgebung einzeln setzen.",
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui::ghost(ui, "Zum Feintuning").clicked() {
                cc.tab = crate::app::Tab::Tuning;
            }
            ui.add_enabled_ui(helper, |ui| {
                if ui::ghost(ui, "Auf Balanced zurück").clicked() {
                    choice = Some("balanced");
                }
            });
        });
    });

    if let Some(id) = choice {
        cc.apply_preset(id);
    }
}
