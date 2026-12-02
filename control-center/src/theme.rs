//! Designsytem «Red Sector» – Brutalismus in Schwarz, Grau und Rot.
//!
//! Grundfläche ist tiefes Schwarz, Karten sind Graphitblöcke mit harter
//! 1-px-Kante. Einziger Akzent ist Signalrot; Grau trägt die Struktur,
//! Status tragen eigene Signalfarben.
//!
//! Rundungen bleiben knapp: 6 px auf Karten, 4 px innen, 3 px an Knöpfen.
//! Genug, dass nichts bricht – zu wenig für Weichspüler.
//!
//! Typografie in drei Rollen:
//! * `display` – Geist Mono: Überschriften und Kennzahlen, terminalartig
//! * `sans`    – Geist: Fließtext und Beschriftungen
//! * `mono`    – Geist Mono: technische Daten, Tabellen, Code, Zeitstempel

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Vec2,
};

// --------------------------------------------------------------- Flächen
pub const INK: Color32 = Color32::from_rgb(5, 5, 6);
pub const PANEL: Color32 = Color32::from_rgb(11, 11, 13);
pub const RAISED: Color32 = Color32::from_rgb(20, 20, 23);
pub const WELL: Color32 = Color32::from_rgb(8, 8, 10);

// --------------------------------------------------------------- Linien
pub const HAIRLINE: Color32 = Color32::from_rgb(36, 36, 42);
pub const HAIRLINE_STRONG: Color32 = Color32::from_rgb(58, 58, 66);
pub const RING: Color32 = Color32::from_rgb(74, 74, 84);
pub const GLASS: Color32 = Color32::from_rgb(16, 16, 19);
pub const STEEL: Color32 = Color32::from_rgb(198, 198, 206);

// --------------------------------------------------------------- Text
pub const TEXT: Color32 = Color32::from_rgb(244, 243, 239);
pub const MUTED: Color32 = Color32::from_rgb(160, 160, 168);
pub const FAINT: Color32 = Color32::from_rgb(106, 106, 116);

// --------------------------------------------------------------- Signale
pub const ACCENT: Color32 = Color32::from_rgb(255, 43, 43);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(158, 16, 16);
pub const OK: Color32 = Color32::from_rgb(47, 224, 139);
pub const WARN: Color32 = Color32::from_rgb(255, 195, 61);
pub const ERROR: Color32 = Color32::from_rgb(255, 82, 82);
pub const INFO: Color32 = Color32::from_rgb(143, 163, 184);

// --------------------------------------------------------------- Kanten
pub const CARD_RADIUS: u8 = 6;
pub const INNER_RADIUS: u8 = 4;
pub const BUTTON_RADIUS: u8 = 3;

const DISPLAY: &str = "display";
const SANS: &str = "geist";

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SANS.into()))
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn alpha(color: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
    )
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "geist".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Geist-Variable.ttf"
        ))),
    );
    fonts.font_data.insert(
        "geist-mono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/GeistMono-Variable.ttf"
        ))),
    );

    let mono = vec!["geist-mono".to_owned(), "Hack".to_owned()];
    let sans = vec!["geist".to_owned(), "Ubuntu-Light".to_owned()];

    fonts
        .families
        .insert(FontFamily::Name(DISPLAY.into()), mono.clone());
    fonts
        .families
        .insert(FontFamily::Name(SANS.into()), sans.clone());
    fonts.families.insert(FontFamily::Proportional, sans);
    fonts.families.insert(FontFamily::Monospace, mono);

    fonts
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());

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

    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 30, 34);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(30, 30, 34);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.weak_bg_fill = RAISED;
    visuals.widgets.open.bg_fill = RAISED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, HAIRLINE_STRONG);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);

    style.visuals = visuals;
    style.animation_time = 0.08;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.menu_margin = Margin::same(8);
    style.spacing.indent = 18.0;
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = false;

    style.text_styles.insert(TextStyle::Heading, display(24.0));
    style.text_styles.insert(TextStyle::Body, sans(13.5));
    style.text_styles.insert(TextStyle::Button, mono(12.0));
    style.text_styles.insert(TextStyle::Small, sans(11.5));
    style.text_styles.insert(TextStyle::Monospace, mono(11.5));

    ctx.set_style(style);
}
