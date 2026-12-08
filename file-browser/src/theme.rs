//! Designsytem «Yozakura» des Dateibrowsers – dieselbe Sprache wie das
//! Control Center: Nachtindigo, Kirschblüte, Mondlicht, weiche Rundungen.
//!
//! Anders als dort werden die mitgelieferten egui-Schriften verwendet
//! (Ubuntu-Light und Hack). Das spart dem kleinen Werkzeug eigene Fontdaten.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2,
};

// --------------------------------------------------------------- Flächen
pub const INK: Color32 = Color32::from_rgb(18, 15, 36);
pub const NIGHT: Color32 = Color32::from_rgb(28, 23, 54);
pub const PANEL: Color32 = Color32::from_rgb(34, 27, 60);
pub const RAISED: Color32 = Color32::from_rgb(46, 38, 76);
pub const WELL: Color32 = Color32::from_rgb(22, 18, 42);
/// Hervorgehobene Fläche: einen Stufe über RAISED.
pub const HOVER: Color32 = Color32::from_rgb(58, 48, 92);

// --------------------------------------------------------------- Linien
pub const HAIRLINE: Color32 = Color32::from_rgb(58, 50, 90);
pub const HAIRLINE_STRONG: Color32 = Color32::from_rgb(84, 74, 124);

// --------------------------------------------------------------- Text
pub const TEXT: Color32 = Color32::from_rgb(255, 246, 238);
pub const MUTED: Color32 = Color32::from_rgb(198, 188, 214);
pub const FAINT: Color32 = Color32::from_rgb(140, 130, 164);

// --------------------------------------------------------------- Signale
pub const ACCENT: Color32 = Color32::from_rgb(242, 166, 184);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(176, 92, 120);
pub const GOLD: Color32 = Color32::from_rgb(246, 214, 150);
pub const OK: Color32 = Color32::from_rgb(150, 216, 178);
pub const WARN: Color32 = Color32::from_rgb(240, 200, 130);
pub const ERROR: Color32 = Color32::from_rgb(236, 130, 140);
pub const INFO: Color32 = Color32::from_rgb(158, 186, 226);

// --------------------------------------------------------------- Kanten
pub const CARD_RADIUS: u8 = 14;
pub const INNER_RADIUS: u8 = 10;
pub const BUTTON_RADIUS: u8 = 11;

/// Überschriften und Namen.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Fließtext und Beschriftungen.
pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Technische Daten, Größen, Zeitstempel.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Setzt Alpha auf eine deckende Farbe.
pub fn alpha(color: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(lerp(from.r(), to.r()), lerp(from.g(), to.g()), lerp(from.b(), to.b()))
}

pub fn install(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = INK;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = WELL;
    visuals.faint_bg_color = RAISED;
    visuals.window_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(INNER_RADIUS);
    visuals.selection.bg_fill = alpha(ACCENT, 90);
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.striped = false;

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(BUTTON_RADIUS);
    }

    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);

    visuals.widgets.inactive.weak_bg_fill = RAISED;
    visuals.widgets.inactive.bg_fill = RAISED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_DEEP);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.weak_bg_fill = RAISED;
    visuals.widgets.open.bg_fill = RAISED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);

    style.visuals = visuals;
    style.animation_time = 0.16;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.menu_margin = Margin::same(10);
    style.spacing.indent = 18.0;
    style.spacing.interact_size.y = 28.0;
    style.spacing.scroll.bar_width = 9.0;
    style.spacing.scroll.floating = true;

    style.text_styles.insert(TextStyle::Heading, display(22.0));
    style.text_styles.insert(TextStyle::Body, sans(13.0));
    style.text_styles.insert(TextStyle::Button, sans(12.5));
    style.text_styles.insert(TextStyle::Small, sans(11.0));
    style.text_styles.insert(TextStyle::Monospace, mono(11.0));

    ctx.set_style(style);
}
