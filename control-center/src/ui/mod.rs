//! Bausteine des Designsytems «Yozakura».
//!
//! Alles Sichtbare entsteht hier: Graphitblöcke mit Eckmarken, Bento-Raster,
//! segmentierte Messbalken, Datentabellen, Preset-Kacheln und Code-Blöcke.

pub mod arch;
pub mod diagnose;
pub mod gaming;
pub mod graphics;
pub mod logs;
pub mod overview;
pub mod performance;
pub mod presets;
pub mod services;
pub mod tuning;
pub mod updates;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Pos2, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::app::ControlCenter;
use crate::icons::{self, Icon};
use crate::theme;

/// Abstand zwischen Bento-Zellen.
pub const GAP: f32 = 10.0;

// ---------------------------------------------------------------- Text

pub fn mono_label(ui: &mut Ui, text: &str, color: Color32, size: f32) -> Response {
    ui.label(RichText::new(text).font(theme::mono(size)).color(color))
}

/// Kapitälchen-Zeile in Monospace, wie ein Feldname in einem Terminal.
pub fn kicker(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .font(theme::mono(9.0))
            .color(theme::FAINT),
    );
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(theme::sans(12.0))
                .color(theme::MUTED),
        )
        .wrap(),
    );
}

/// Abschnittstitel mit Punktnote und Haarlinie.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(5.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 2.6, theme::ACCENT);
        ui.add_space(4.0);
        kicker(ui, title);
    });
    ui.add_space(8.0);
    hairline(ui);
    ui.add_space(12.0);
}

/// Dämmerungsverlauf unter dem Inhalt: zwei Nachttöne, weich geblendet,
/// damit die Fläche Tiefe bekommt. Vor allen Panels zeichnen.
pub fn background_wash(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let clip = rect.intersect(painter.clip_rect());
    if clip.width() <= 0.0 || clip.height() <= 0.0 {
        return;
    }
    let bands = 40.0;
    let height = clip.height() / bands;
    for index in 0..bands as usize {
        let t = index as f32 / (bands - 1.0);
        let y = clip.top() + index as f32 * height;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(clip.left(), y), Vec2::new(clip.width(), height + 1.0)),
            CornerRadius::same(0),
            theme::mix(top, bottom, t),
        );
    }
}

// ---------------------------------------------------------------- Karten

fn glass() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
        .corner_radius(CornerRadius::same(theme::CARD_RADIUS))
        .shadow(theme::shadow())
        .inner_margin(Margin::symmetric(18, 15))
}

/// Lichtkante oben auf der Karte – weich, statt harter Eckmarken.
fn top_highlight(ui: &Ui, rect: Rect) {
    let inset = f32::from(theme::CARD_RADIUS) + 4.0;
    let y = rect.top() + 1.0;
    ui.painter().line_segment(
        [Pos2::new(rect.left() + inset, y), Pos2::new(rect.right() - inset, y)],
        Stroke::new(1.5_f32, theme::alpha(theme::PANEL_TOP, 90)),
    );
}

/// Sanfter Schein um eine aktive Karte – der Ersatz für harte Rahmen.
fn halo(ui: &Ui, rect: Rect, color: Color32) {
    for step in 1..=3 {
        let grow = step as f32 * 1.6;
        let expanded = rect.expand(grow).shrink(0.5);
        ui.painter().rect_stroke(
            expanded,
            CornerRadius::same(theme::CARD_RADIUS + step as u8),
            Stroke::new(1.0_f32, theme::alpha(color, 70 - step * 20)),
            StrokeKind::Middle,
        );
    }
}

pub fn panel(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let inner = glass().show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    top_highlight(ui, inner.response.rect);
}

/// Karte mit Rückmeldung beim Überfahren: Kante wird heller, ein sanfter
/// Schein legt sich um den Block. Aktive Karten sind warm getönt.
pub fn panel_hover(ui: &mut Ui, id: u64, active: bool, add: impl FnOnce(&mut Ui)) -> Response {
    let frame = egui::Frame::new()
        .fill(if active {
            theme::mix(theme::PANEL, theme::ACCENT, 0.14)
        } else {
            theme::PANEL
        })
        .stroke(Stroke::new(
            1.0_f32,
            if active {
                theme::alpha(theme::ACCENT, 150)
            } else {
                theme::HAIRLINE
            },
        ))
        .corner_radius(CornerRadius::same(theme::CARD_RADIUS))
        .shadow(theme::shadow())
        .inner_margin(Margin::symmetric(18, 15));
    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    let rect = inner.response.rect;
    top_highlight(ui, rect);
    if active {
        halo(ui, rect, theme::ACCENT);
    }
    let response = ui.interact(rect, ui.id().with(("panel-hover", id)), Sense::hover());
    if response.hovered() && !active {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(theme::CARD_RADIUS),
            Stroke::new(1.0_f32, theme::HAIRLINE_STRONG),
            StrokeKind::Inside,
        );
        halo(ui, rect, theme::ACCENT);
    }
    response
}

pub fn card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    panel_titled(ui, title, "", add);
}

pub fn panel_titled(ui: &mut Ui, title: &str, meta: &str, add: impl FnOnce(&mut Ui)) {
    panel(ui, |ui| {
        card_header(ui, title, meta);
        add(ui);
    });
}

pub fn card_header(ui: &mut Ui, title: &str, meta: &str) {
    ui.horizontal(|ui| {
        let (mark, _) = ui.allocate_exact_size(Vec2::new(3.5, 15.0), Sense::hover());
        ui.painter()
            .rect_filled(mark, CornerRadius::same(theme::PILL_RADIUS), theme::ACCENT);
        ui.add_space(6.0);
        ui.label(
            RichText::new(title)
                .font(theme::display(15.0))
                .color(theme::TEXT),
        );
        if !meta.is_empty() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(meta.to_uppercase())
                        .font(theme::mono(9.0))
                        .color(theme::FAINT),
                );
            });
        }
    });
    ui.add_space(10.0);
}

// ---------------------------------------------------------------- Raster

pub fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        add(ui);
    });
}

/// Bento-Raster: teilt die Breite im Verhältnis der Gewichte auf.
pub fn grid(ui: &mut Ui, weights: &[f32], mut add: impl FnMut(&mut Ui, usize)) {
    let widths = spread(ui.available_width(), weights);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (index, width) in widths.iter().enumerate() {
            cell(ui, *width, |ui| add(ui, index));
        }
    });
}

fn spread(total: f32, weights: &[f32]) -> Vec<f32> {
    let gaps = GAP * weights.len().saturating_sub(1) as f32;
    let usable = (total - gaps).max(80.0);
    let sum: f32 = weights.iter().sum::<f32>().max(0.001);
    weights
        .iter()
        .map(|weight| (usable * weight / sum).max(60.0))
        .collect()
}

// ---------------------------------------------------------------- Kennzahlen

pub fn metric(ui: &mut Ui, label: &str, value: &str, sub: &str, accent: Color32) {
    panel(ui, |ui| {
        ui.set_min_height(84.0);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().circle_filled(mark.center(), 3.2, accent);
            ui.add_space(4.0);
            ui.label(
                RichText::new(label)
                    .font(theme::sans(11.5))
                    .color(theme::MUTED),
            );
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new(value)
                .font(theme::display(25.0))
                .color(theme::TEXT),
        );
        ui.add_space(2.0);
        ui.add(
            egui::Label::new(
                RichText::new(sub)
                    .font(theme::mono(9.0))
                    .color(theme::FAINT),
            )
            .wrap(),
        );
    });
}

// ---------------------------------------------------------------- Zeilen

const LABEL_WIDTH: f32 = 158.0;

pub fn kv(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_WIDTH, 18.0), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            label,
            theme::mono(10.0),
            theme::FAINT,
        );
        ui.add(
            egui::Label::new(
                RichText::new(value)
                    .font(theme::sans(12.5))
                    .color(theme::TEXT),
            )
            .wrap(),
        );
    });
}

pub fn kv_grid(ui: &mut Ui, rows: &[(&str, String)]) {
    let half = rows.len().div_ceil(2);
    ui.columns(2, |columns| {
        for (index, (label, value)) in rows.iter().enumerate() {
            let column = if index < half { 0 } else { 1 };
            kv(&mut columns[column], label, value);
        }
    });
}

/// Zeile für Preset-Diffs: Schlüssel links, Wert rechts.
pub fn diff_row(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(key)
                .font(theme::sans(11.0))
                .color(theme::MUTED),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(theme::mono(10.0))
                    .color(theme::TEXT),
            );
        });
    });
}

/// Preset-Werte in zwei Spalten: kompakt, gleichmäßig, ohne Zickzackkante.
pub fn diff_grid(ui: &mut Ui, rows: &[(&str, &str)]) {
    let half = rows.len().div_ceil(2);
    ui.columns(2, |columns| {
        for (index, (key, value)) in rows.iter().enumerate() {
            let column = if index < half { 0 } else { 1 };
            diff_row(&mut columns[column], key, value);
            if index + 2 <= rows.len() {
                columns[column].add_space(4.0);
            }
        }
    });
}

// ---------------------------------------------------------------- Marken

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let label = text.to_uppercase();
    let galley = ui.painter().layout_no_wrap(label, theme::mono(9.0), color);
    let padding = Vec2::new(9.0, 4.0);
    let size = galley.size() + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);
    painter.rect_filled(rect, radius, theme::alpha(color, 40));
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0_f32, theme::alpha(color, 150)),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + padding, galley, color);
    response
}

/// Prüfpunkt als Punkt + Text in einer Pille.
pub fn chip(ui: &mut Ui, positive: bool, text: &str) {
    let color = if positive {
        theme::ACCENT
    } else {
        theme::FAINT
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::sans(11.0),
        if positive { theme::TEXT } else { theme::MUTED },
    );
    let padding = Vec2::new(11.0, 6.0);
    let glyph = 14.0;
    let size = Vec2::new(
        galley.size().x + glyph + padding.x * 2.0,
        galley.size().y + padding.y * 2.0,
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);
    painter.rect_filled(rect, radius, theme::GLASS);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.0_f32,
            if positive {
                theme::alpha(theme::ACCENT, 120)
            } else {
                theme::HAIRLINE
            },
        ),
        StrokeKind::Inside,
    );

    let dot = Pos2::new(rect.left() + padding.x + 3.0, rect.center().y);
    if positive {
        painter.circle_filled(dot, 3.2, color);
    } else {
        painter.circle_stroke(dot, 3.0, Stroke::new(1.0_f32, color));
    }
    painter.galley(
        rect.left_top() + Vec2::new(padding.x + glyph, padding.y),
        galley,
        theme::TEXT,
    );
}

/// Auswahlfläche als Pille: ausgewählt füllt Kirschblüte.
pub fn choice(ui: &mut Ui, selected: bool, label: &str) -> Response {
    let foreground = if selected { theme::INK } else { theme::MUTED };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::sans(11.5), foreground);
    let padding = Vec2::new(12.0, 6.0);
    let size = galley.size() + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);
    let fill = if selected {
        theme::ACCENT
    } else if response.hovered() {
        theme::RAISED
    } else {
        theme::GLASS
    };
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.0_f32,
            if selected {
                theme::ACCENT_DEEP
            } else {
                theme::HAIRLINE
            },
        ),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + padding, galley, foreground);

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

// ---------------------------------------------------------------- Messbalken

/// Weicher Balken mit Lichtkante am Füllstand; die letzten Bereiche warnen.
pub fn meter(ui: &mut Ui, caption: &str, value: &str, fraction: f32, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(caption).font(theme::sans(11.5)).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            mono_label(ui, value, theme::FAINT, 10.0);
        });
    });
    ui.add_space(6.0);

    let width = ui.available_width();
    let height = 8.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if rect.width() <= 1.0 {
        return;
    }
    let fraction = fraction.clamp(0.0, 1.0);
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);
    painter.rect_filled(rect, radius, theme::WELL);
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, theme::HAIRLINE), StrokeKind::Inside);
    if fraction > 0.001 {
        let tone = if fraction > 0.85 {
            theme::ERROR
        } else if fraction > 0.65 {
            theme::mix(color, theme::WARN, 0.5)
        } else {
            color
        };
        let fill = Rect::from_min_size(rect.min, Vec2::new((rect.width() * fraction).max(6.0), rect.height()));
        painter.rect_filled(fill, radius, tone);
        painter.circle_filled(
            Pos2::new(fill.right(), rect.center().y),
            rect.height() * 0.75,
            theme::alpha(theme::ACCENT_GLOW, 160),
        );
    }
}

// ---------------------------------------------------------------- Tabelle

pub fn table_header(ui: &mut Ui, columns: &[(&str, f32)]) {
    let weights: Vec<f32> = columns.iter().map(|(_, weight)| *weight).collect();
    let widths = spread(ui.available_width(), &weights);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (index, (label, _)) in columns.iter().enumerate() {
            cell(ui, widths[index], |ui| {
                ui.label(
                    RichText::new(*label)
                        .font(theme::sans(11.0))
                        .color(theme::FAINT),
                );
            });
        }
    });
    ui.add_space(6.0);
    hairline(ui);
}

pub fn table_row(ui: &mut Ui, weights: &[f32], mut add: impl FnMut(&mut Ui, usize)) {
    let widths = spread(ui.available_width(), weights);
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (index, width) in widths.iter().enumerate() {
            cell(ui, *width, |ui| add(ui, index));
        }
    });
    ui.add_space(8.0);
    hairline(ui);
}

// ---------------------------------------------------------------- Timeline

pub struct Entry {
    pub time: String,
    pub text: String,
    pub color: Color32,
    pub mono: bool,
}

impl Entry {
    pub fn new(time: impl Into<String>, text: impl Into<String>, color: Color32) -> Self {
        Self {
            time: time.into(),
            text: text.into(),
            color,
            mono: false,
        }
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
}

pub fn timeline(ui: &mut Ui, id: &str, entries: &[Entry]) {
    if entries.is_empty() {
        hint(ui, "Keine Einträge.");
        return;
    }

    let mut first: Option<Pos2> = None;
    let mut last: Option<Pos2> = None;

    for entry in entries {
        let mut rail = Rect::NOTHING;
        let inner = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let (gutter, _) = ui.allocate_exact_size(Vec2::new(54.0, 15.0), Sense::hover());
            ui.painter().text(
                gutter.right_top(),
                Align2::RIGHT_TOP,
                &entry.time,
                theme::mono(9.0),
                theme::FAINT,
            );
            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 15.0), Sense::hover());
            rail = rect;
            let font = if entry.mono {
                theme::mono(10.0)
            } else {
                theme::sans(12.0)
            };
            ui.add(egui::Label::new(RichText::new(&entry.text).font(font).color(theme::TEXT)).wrap());
        });

        let rect = inner.response.rect;
        let rail_x = rail.center().x;
        let top = Pos2::new(rail_x, rect.top() + 5.0);
        let bottom = Pos2::new(rail_x, rect.bottom() + 6.0);
        first.get_or_insert(top);
        last = Some(bottom);

        ui.painter()
            .line_segment([top, bottom], Stroke::new(1.0_f32, theme::HAIRLINE));
        ui.painter().circle_filled(top, 2.6, entry.color);
        let _ = id;
    }

    if let (Some(top), Some(bottom)) = (first, last) {
        ui.painter()
            .line_segment([top, bottom], Stroke::new(1.0_f32, theme::HAIRLINE));
    }
}

// ---------------------------------------------------------------- Code

pub fn code_block(ui: &mut Ui, id: &str, label: &str, text: &str, max_height: f32) {
    egui::Frame::new()
        .fill(theme::WELL)
        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
        .corner_radius(CornerRadius::same(theme::INNER_RADIUS))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            egui::Frame::new()
                .fill(theme::PANEL)
                .inner_margin(Margin::symmetric(11, 6))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(label.to_uppercase())
                                .font(theme::mono(9.0))
                                .color(theme::FAINT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Copy, "", theme::ACCENT)
                                .on_hover_text("In die Zwischenablage kopieren")
                                .clicked()
                            {
                                ui.ctx().copy_text(text.to_string());
                            }
                        });
                    });
                });

            hairline(ui);

            egui::Frame::new()
                .inner_margin(Margin::symmetric(11, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::both()
                        .id_salt(id)
                        .max_height(max_height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            if text.is_empty() {
                                mono_label(ui, "—", theme::FAINT, 10.0);
                                return;
                            }
                            for (index, line) in text.lines().enumerate() {
                                ui.horizontal_top(|ui| {
                                    let (gutter, _) = ui
                                        .allocate_exact_size(Vec2::new(22.0, 14.0), Sense::hover());
                                    ui.painter().text(
                                        gutter.right_top(),
                                        Align2::RIGHT_TOP,
                                        format!("{:>2}", index + 1),
                                        theme::mono(9.0),
                                        theme::FAINT,
                                    );
                                    ui.label(
                                        RichText::new(line)
                                            .font(theme::mono(10.0))
                                            .color(theme::MUTED),
                                    );
                                });
                            }
                        });
                });
        });
}

// ---------------------------------------------------------------- Knöpfe

pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let enabled = ui.is_enabled();
    let (fill, foreground, edge) = if enabled {
        (theme::ACCENT, theme::INK, theme::ACCENT_DEEP)
    } else {
        (theme::RAISED, theme::FAINT, theme::HAIRLINE)
    };
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(theme::sans(12.5))
                .color(foreground),
        )
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, edge))
        .corner_radius(CornerRadius::same(theme::PILL_RADIUS))
        .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn ghost(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(theme::sans(12.5))
                .color(theme::TEXT),
        )
        .fill(theme::GLASS)
        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE_STRONG))
        .corner_radius(CornerRadius::same(theme::PILL_RADIUS))
        .min_size(Vec2::new(0.0, 34.0)),
    )
}

pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, accent: Color32) -> Response {
    let galley = if label.is_empty() {
        None
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(label.to_string(), theme::sans(11.5), theme::TEXT),
        )
    };
    let icon_size = 15.0;
    let text_width = galley.as_ref().map(|g| g.size().x + 7.0).unwrap_or(0.0);
    let size = Vec2::new(icon_size + text_width + 20.0, 30.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);

    painter.rect_filled(
        rect,
        radius,
        if hovered {
            theme::RAISED
        } else {
            Color32::TRANSPARENT
        },
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.0_f32,
            if hovered {
                theme::alpha(accent, 160)
            } else {
                theme::HAIRLINE
            },
        ),
        StrokeKind::Inside,
    );

    let icon_rect =
        Rect::from_center_size(rect.left_center() + Vec2::new(9.0 + icon_size * 0.5, 0.0), Vec2::splat(icon_size));
    icons::paint(painter, icon_rect, icon, accent);
    if let Some(galley) = galley {
        let position = icon_rect.right_center() + Vec2::new(7.0, -galley.size().y * 0.5);
        painter.galley(position, galley, theme::TEXT);
    }
    response
}

pub fn copy_button(ui: &mut Ui, text: &str, label: &str) {
    if icon_button(ui, Icon::Copy, label, theme::ACCENT).clicked() {
        ui.ctx().copy_text(text.to_string());
    }
}

// ---------------------------------------------------------------- Hinweise

pub fn notice(ui: &mut Ui, icon: Icon, color: Color32, text: &str) {
    let frame = egui::Frame::new()
        .fill(theme::mix(theme::PANEL, color, 0.10))
        .stroke(Stroke::new(1.0_f32, theme::alpha(color, 90)))
        .corner_radius(CornerRadius::same(theme::INNER_RADIUS))
        .inner_margin(Margin::symmetric(16, 13));
    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
            icons::paint(ui.painter(), rect, icon, color);
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(text).font(theme::sans(12.5)).color(theme::TEXT))
                    .wrap(),
            );
        });
    });
    // Farbige Linkskante: liest sich als Hinweis, nicht als Warnwand.
    let rect = inner.response.rect;
    let bar = Rect::from_min_max(
        Pos2::new(rect.left() + 3.0, rect.top() + 8.0),
        Pos2::new(rect.left() + 6.0, rect.bottom() - 8.0),
    );
    ui.painter().rect_filled(bar, CornerRadius::same(theme::PILL_RADIUS), color);
}

pub fn helper_notice(cc: &ControlCenter, ui: &mut Ui) {
    if cc.helper_available {
        return;
    }
    notice(
        ui,
        Icon::Warn,
        theme::WARN,
        "Systemänderungen sind nur unter Playforge Linux möglich – der Helfer \
         /usr/local/lib/playforge/control-helper.sh ist nicht vorhanden. Anzeigen funktioniert weiterhin.",
    );
    ui.add_space(12.0);
}

// ---------------------------------------------------------------- Linien

pub fn hairline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0_f32, theme::HAIRLINE));
}

pub fn divider(ui: &mut Ui) {
    hairline(ui);
}

// ---------------------------------------------------------------- Fortschritt

pub fn progress_bar(ui: &mut Ui, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(theme::PILL_RADIUS);
    painter.rect_filled(rect, radius, theme::WELL);
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, theme::HAIRLINE), StrokeKind::Inside);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let fill = Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * fraction).max(6.0), rect.height()),
        );
        painter.rect_filled(fill, radius, color);
    }
}

pub fn progress_row(ui: &mut Ui, caption: &str, value: &str, fraction: f32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(caption).font(theme::sans(11.5)).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            mono_label(ui, value, theme::TEXT, 10.0);
        });
    });
    ui.add_space(6.0);
    progress_bar(ui, fraction, theme::ACCENT);
}

/// Schalterzeile: links Titel und Notiz, rechts ein Pill-Schalter.
pub fn toggle_row(ui: &mut Ui, title: &str, note: &str, value: &mut bool) -> Response {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .font(theme::sans(12.5))
                    .color(theme::TEXT),
            );
            if !note.is_empty() {
                ui.label(
                    RichText::new(note)
                        .font(theme::mono(9.0))
                        .color(theme::FAINT),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::new(40.0, 20.0), Sense::click());
            let painter = ui.painter();
            let radius = CornerRadius::same(theme::PILL_RADIUS);
            painter.rect_filled(
                rect,
                radius,
                if *value {
                    theme::alpha(theme::ACCENT, 70)
                } else {
                    theme::WELL
                },
            );
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(
                    1.0_f32,
                    if *value {
                        theme::ACCENT
                    } else {
                        theme::HAIRLINE_STRONG
                    },
                ),
                StrokeKind::Inside,
            );
            painter.circle_filled(
                Pos2::new(
                    if *value {
                        rect.right() - 11.0
                    } else {
                        rect.left() + 11.0
                    },
                    rect.center().y,
                ),
                7.0,
                if *value {
                    theme::ACCENT_GLOW
                } else {
                    theme::MUTED
                },
            );
            if response.clicked() {
                *value = !*value;
            }
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            response
        })
        .inner
    })
    .inner
}

// ---------------------------------------------------------------- Kacheln

/// Klickbare Aktionskachel mit Symbol, Titel und Notiz.
pub fn action_tile(ui: &mut Ui, icon: Icon, title: &str, note: &str, accent: Color32) -> Response {
    let inner = egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(Stroke::new(1.0_f32, theme::HAIRLINE))
        .corner_radius(CornerRadius::same(theme::INNER_RADIUS))
        .inner_margin(Margin::symmetric(15, 13))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                icons::paint(ui.painter(), rect, icon, accent);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(title)
                        .font(theme::sans(12.5))
                        .color(theme::TEXT),
                );
            });
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(note)
                        .font(theme::sans(11.0))
                        .color(theme::MUTED),
                )
                .wrap(),
            );
        });
    let response = ui.interact(
        inner.response.rect,
        egui::Id::new(("action", title)),
        Sense::click(),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Kopfzeile einer Preset-Karte: Name, Marke, Kurzbeschreibung. Aktive
/// Presets tragen einen Roséton-Balken und einen Schein um die Karte.
pub fn preset_header(ui: &mut Ui, name: &str, tag: &str, desc: &str, active: bool) {
    ui.horizontal(|ui| {
        if active {
            let (mark, _) = ui.allocate_exact_size(Vec2::new(3.5, 18.0), Sense::hover());
            ui.painter()
                .rect_filled(mark, CornerRadius::same(theme::PILL_RADIUS), theme::ACCENT);
            ui.add_space(6.0);
        }
        ui.label(
            RichText::new(name)
                .font(theme::display(18.0))
                .color(theme::TEXT),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            badge(
                ui,
                if active { "aktiv" } else { tag },
                if active {
                    theme::ACCENT_GLOW
                } else {
                    theme::FAINT
                },
            );
        });
    });
    ui.add_space(6.0);
    ui.add(
        egui::Label::new(
            RichText::new(desc)
                .font(theme::sans(11.5))
                .color(if active { theme::STEEL } else { theme::MUTED }),
        )
        .wrap(),
    );
}

/// Streifen mit allen Presets als Chips: zeigt auf einen Blick, was gesetzt ist.
pub fn preset_bar(
    ui: &mut Ui,
    presets: &[&str],
    active_index: Option<usize>,
    enabled: bool,
) -> Option<usize> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        ui.label(RichText::new("Presets").font(theme::sans(11.0)).color(theme::FAINT));
        for (index, name) in presets.iter().enumerate() {
            let active = active_index == Some(index);
            let tip = if active {
                format!("{name} ist aktuell gesetzt")
            } else if enabled {
                format!("{name} anwenden")
            } else {
                format!("{name} – nur unter Playforge Linux anwendbar")
            };
            let chip = choice(ui, active, name);
            let chip = chip.on_hover_text(tip);
            if chip.clicked() && enabled {
                chosen = Some(index);
            }
        }
    });
    chosen
}

// ---------------------------------------------------------------- Sonstiges

pub fn truncate(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

pub fn skeleton(ui: &mut Ui) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.spinner();
        ui.add_space(10.0);
        mono_label(ui, "SYSTEMDATEN WERDEN GELESEN …", theme::FAINT, 9.0);
    });
}
