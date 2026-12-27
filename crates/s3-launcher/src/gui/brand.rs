use super::*;
use super::palette::{GOLD, PANEL};

/// The original Trivarda artwork used in the README and launcher.
pub(super) const TRIVARDA_LOGO: &[u8] = include_bytes!("../../../../assets/branding/trivarda.png");

pub(super) const START_BRAND_TIME: std::time::Duration = std::time::Duration::from_millis(1200);

pub(super) fn logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let image = eframe::icon_data::from_png_bytes(TRIVARDA_LOGO).ok()?;
    let size = [image.width as usize, image.height as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &image.rgba);
    Some(ctx.load_texture("trivarda-logo", pixels, egui::TextureOptions::LINEAR))
}

pub(super) fn show_logo(ui: &mut egui::Ui, logo: &egui::TextureHandle, max: egui::Vec2) {
    let size = logo.size_vec2();
    let scale = (max.x / size.x).min(max.y / size.y);
    ui.image((logo.id(), size * scale));
}

/// The crest of the project, drawn by the window itself.
pub(super) fn crest(ui: &mut egui::Ui) {
    let (rect, _response) =
        ui.allocate_exact_size(egui::vec2(42.0, 50.0), egui::Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let (w, h) = (rect.width(), rect.height());
    let shield = vec![
        egui::pos2(center.x - w / 2.0, center.y - h / 2.0),
        egui::pos2(center.x + w / 2.0, center.y - h / 2.0),
        egui::pos2(center.x + w / 2.0, center.y + h * 0.12),
        egui::pos2(center.x, center.y + h / 2.0),
        egui::pos2(center.x - w / 2.0, center.y + h * 0.12),
    ];
    painter.add(egui::Shape::convex_polygon(
        shield,
        PANEL,
        egui::Stroke::new(2.0, GOLD),
    ));
    // the little branch in the middle
    let gold = egui::Stroke::new(2.0, GOLD);
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - h * 0.28),
            egui::pos2(center.x, center.y + h * 0.28),
        ],
        gold,
    );
    for step in [-0.16f32, 0.0, 0.16] {
        let y = center.y + h * step;
        painter.line_segment(
            [
                egui::pos2(center.x, y),
                egui::pos2(center.x - w * 0.22, y - h * 0.14),
            ],
            gold,
        );
        painter.line_segment(
            [
                egui::pos2(center.x, y),
                egui::pos2(center.x + w * 0.22, y - h * 0.14),
            ],
            gold,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_logo_decodes() {
        let logo = eframe::icon_data::from_png_bytes(TRIVARDA_LOGO).unwrap();
        assert!(logo.width > 0 && logo.height > 0);
        assert_eq!(logo.rgba.len(), (logo.width * logo.height * 4) as usize);
    }
}
