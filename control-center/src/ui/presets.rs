//! Presets: fertige Bündel aus Leistung, HUD und Kernel-Parametern.

use eframe::egui::{self, Layout, Align, RichText};

use crate::app::ControlCenter;
use crate::icons::Icon;
use crate::theme;
use crate::ui;

pub fn show(cc: &mut ControlCenter, ui: &mut egui::Ui) {
    ui::helper_notice(cc, ui);

    let current = cc.profile_choice.clone();
    let helper = cc.helper_available;

    ui::notice(
        ui,
        Icon::Bolt,
        theme::ACCENT,
        "Ein Preset setzt mehrere Werte gleichzeitig – Profil, CPU, Shader-Cache, \
         GameMode, MangoHud und Kernel-Parameter. Jeder Wert bleibt im Feintuning \
         einzeln änderbar.",
    );
    ui.add_space(12.0);

    let mut choice: Option<&'static str> = None;

    ui::grid(ui, &[1.0, 1.0], |ui, column| {
        for (index, preset) in crate::presets::ALL.iter().enumerate() {
            if index % 2 != column {
                continue;
            }
            let active = crate::presets::profile_matches(preset.id, &current);
            ui::panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(preset.name.to_uppercase())
                            .font(theme::display(19.0))
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui::badge(
                            ui,
                            if active { "profil aktiv" } else { preset.tag },
                            if active { theme::ACCENT } else { theme::FAINT },
                        );
                    });
                });
                ui.add_space(4.0);
                ui::hint(ui, preset.desc);
                ui.add_space(10.0);
                ui::hairline(ui);
                ui.add_space(8.0);

                for (key, value) in preset.rows.iter() {
                    ui::diff_row(ui, key, value);
                    ui.add_space(2.0);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(helper, |ui| {
                        if ui::primary(ui, if active { "Neu anwenden" } else { "Anwenden" })
                            .clicked()
                        {
                            choice = Some(preset.id);
                        }
                    });
                    if active {
                        ui::mono_label(ui, "AKTIVES PRESET", theme::ACCENT, 8.5);
                    }
                });
            });
            ui.add_space(ui::GAP);
        }
    });

    ui.add_space(4.0);
    ui::panel_titled(ui, "Eigene Werte", "feintuning", |ui| {
        ui::hint(
            ui,
            "Presets sind Startpunkte. Dauerhafte eigene Kombinationen entstehen im \
             Feintuning: dort lassen sich Governor, sysctl-Werte, Scheduler und \
             Grafik-Umgebung einzeln setzen.",
        );
        ui.add_space(8.0);
        if ui::ghost(ui, "Zum Feintuning").clicked() {
            cc.tab = crate::app::Tab::Tuning;
        }
    });

    if let Some(id) = choice {
        cc.apply_preset(id);
    }
}
