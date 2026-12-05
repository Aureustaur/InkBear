//! Dark studio palette and widget styling.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals, vec2};

pub const BG: Color32 = Color32::from_rgb(0x12, 0x13, 0x17);
pub const CANVAS_BG: Color32 = Color32::from_rgb(0x0D, 0x0E, 0x11);
pub const PANEL: Color32 = Color32::from_rgb(0x1A, 0x1C, 0x21);
pub const RAISED: Color32 = Color32::from_rgb(0x24, 0x27, 0x2E);
pub const HOVER: Color32 = Color32::from_rgb(0x2F, 0x33, 0x3C);
pub const LINE: Color32 = Color32::from_rgb(0x31, 0x35, 0x3E);
pub const TEXT: Color32 = Color32::from_rgb(0xD3, 0xD6, 0xDD);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x86, 0x8C, 0x99);
pub const ACCENT: Color32 = Color32::from_rgb(0xE8, 0xA2, 0x5C);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0x3A, 0x2C, 0x1E);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        let v: &mut Visuals = &mut style.visuals;

        v.dark_mode = true;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.extreme_bg_color = BG;
        v.faint_bg_color = RAISED;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(6);
        v.menu_corner_radius = CornerRadius::same(4);
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT_SOFT;
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;

        let widgets = &mut v.widgets;
        widgets.noninteractive.bg_fill = PANEL;
        widgets.noninteractive.weak_bg_fill = PANEL;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
        widgets.noninteractive.corner_radius = CornerRadius::same(3);
        widgets.noninteractive.expansion = 0.0;

        widgets.inactive.bg_fill = RAISED;
        widgets.inactive.weak_bg_fill = RAISED;
        widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.inactive.corner_radius = CornerRadius::same(4);
        widgets.inactive.expansion = 0.0;

        widgets.hovered.bg_fill = HOVER;
        widgets.hovered.weak_bg_fill = HOVER;
        widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x4A, 0x4F, 0x5A));
        widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        widgets.hovered.corner_radius = CornerRadius::same(4);
        widgets.hovered.expansion = 0.0;

        widgets.active.bg_fill = ACCENT_SOFT;
        widgets.active.weak_bg_fill = ACCENT_SOFT;
        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        widgets.active.corner_radius = CornerRadius::same(4);
        widgets.active.expansion = 0.0;

        widgets.open.bg_fill = RAISED;
        widgets.open.weak_bg_fill = RAISED;
        widgets.open.bg_stroke = Stroke::new(1.0, LINE);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.corner_radius = CornerRadius::same(4);

        style.spacing.item_spacing = vec2(6.0, 5.0);
        style.spacing.button_padding = vec2(7.0, 3.0);
        style.spacing.slider_width = 132.0;
        style.spacing.interact_size = vec2(24.0, 20.0);
        style.spacing.window_margin = egui::Margin::same(10);
        style.spacing.indent = 12.0;

        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(16.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(12.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(12.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(10.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(11.0, FontFamily::Monospace),
            ),
        ]
        .into();
    });
}

/// Small dimmed section heading used across the inspector.
pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(10.0)
            .color(TEXT_DIM)
            .strong(),
    );
    ui.add_space(1.0);
}
