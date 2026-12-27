use super::*;

// The colours of the window: earth, brass and parchment.
pub(super) const EARTH: egui::Color32 = egui::Color32::from_rgb(0x1d, 0x19, 0x17);

pub(super) const PANEL: egui::Color32 = egui::Color32::from_rgb(0x30, 0x26, 0x21);

pub(super) const EDGE: egui::Color32 = egui::Color32::from_rgb(0x86, 0x70, 0x5e);

pub(super) const GOLD: egui::Color32 = egui::Color32::from_rgb(0xe9, 0xab, 0x60);

pub(super) const GOLD_LIGHT: egui::Color32 = egui::Color32::from_rgb(0xff, 0xcf, 0x8c);

pub(super) const PARCHMENT: egui::Color32 = egui::Color32::from_rgb(0xfb, 0xef, 0xdc);

pub(super) const DARK: egui::Color32 = egui::Color32::from_rgb(0x24, 0x17, 0x0d);

pub(super) const DARKEST: egui::Color32 = egui::Color32::from_rgb(0x14, 0x11, 0x10);

pub(super) const MUTED: egui::Color32 = egui::Color32::from_rgb(0xc8, 0xb8, 0xa7);

const HOVER: egui::Color32 = egui::Color32::from_rgb(0x4d, 0x39, 0x2b);

const SELECTED: egui::Color32 = egui::Color32::from_rgb(0x69, 0x47, 0x2f);

/// The look of the window: earth, brass and parchment.
pub(super) fn theme(ctx: &egui::Context) {
    // The colours of the launcher, from scratch: the game wears its own
    // colours and they must not stay in the window of the launcher.
    let mut visuals = egui::Visuals::light();
    // The window is dark: the words of egui are dark too, and they would
    // not be read on the panel. The words of the launcher are light.
    visuals.override_text_color = Some(PARCHMENT);
    visuals.panel_fill = EARTH;
    visuals.window_fill = PANEL;
    visuals.window_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.extreme_bg_color = DARKEST;
    visuals.faint_bg_color = PANEL;
    visuals.hyperlink_color = GOLD_LIGHT;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.active.bg_fill = SELECTED;
    visuals.widgets.active.weak_bg_fill = SELECTED;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    visuals.widgets.open.bg_fill = HOVER;
    visuals.widgets.open.weak_bg_fill = HOVER;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, GOLD_LIGHT);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, PARCHMENT);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(26.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(16.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::proportional(13.0));
    ctx.set_style(style);
}

/// Gold is reserved for the main action. Keyboard focus keeps a visible outline.
pub(super) fn play_button(ui: &mut egui::Ui, label: String) -> egui::Response {
    ui.scope(|ui| {
        // The words of this button are dark: they are on gold.
        ui.visuals_mut().override_text_color = Some(DARK);
        let widgets = &mut ui.visuals_mut().widgets;
        for (visual, fill) in [
            (&mut widgets.inactive, GOLD),
            (&mut widgets.hovered, GOLD_LIGHT),
            (&mut widgets.active, GOLD_LIGHT),
            (&mut widgets.open, GOLD_LIGHT),
        ] {
            visual.bg_fill = fill;
            visual.weak_bg_fill = fill;
            visual.fg_stroke = egui::Stroke::new(1.0, DARK);
        }
        // On this light button, use a dark focus border rather than gold on gold.
        widgets.active.bg_stroke = egui::Stroke::new(2.0, DARK);
        ui.add_sized([168.0, 42.0], egui::Button::new(egui::RichText::new(label).strong()))
    }).inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_launcher_are_light_on_the_dark_panel() {
        // The words of egui are dark, and the panel of the launcher is
        // dark too: without this they would not be read.
        let ctx = egui::Context::default();
        theme(&ctx);
        assert_eq!(ctx.style().visuals.override_text_color, Some(PARCHMENT));
        assert_eq!(ctx.style().visuals.text_color(), PARCHMENT);
    }
}
