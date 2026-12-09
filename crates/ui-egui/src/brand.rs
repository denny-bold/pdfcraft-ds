//! The BoldPDF mark and the BOLD wordmark, made from the BOLD logo (a Bold Mechanical & Controls
//! Enterprise trademark, not open source: docs/brand/LICENSE-brand.txt). The framework's pictures
//! draw SVG without raster images, so the PNGs are decoded here and shown as egui textures.

/// The 256 px app icon.
const MARK_PNG: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/nyc.boldmechanical.boldpdf.png");
/// The full BOLD logo, 720 px wide.
const WORDMARK_PNG: &[u8] = include_bytes!("../../../docs/brand/bold-logo-wordmark.png");

/// The square mark, `size` points wide.
pub(crate) fn mark(ui: &mut egui::Ui, size: f32) {
    picture(ui, "boldpdf-mark", MARK_PNG, size, "BoldPDF");
}

/// The full BOLD logo, `height` points high at its own proportions.
pub(crate) fn wordmark(ui: &mut egui::Ui, height: f32) {
    picture(ui, "boldpdf-wordmark", WORDMARK_PNG, height, "Bold Mechanical & Controls Enterprise");
}

/// `png` drawn `height` points high, keeping its proportions. Decoded once and kept as a texture; if
/// the embedded image can't be decoded nothing is drawn but a square of the space it would take.
fn picture(ui: &mut egui::Ui, key: &str, png: &[u8], height: f32, alt: &str) {
    let id = egui::Id::unique(key);
    let cached = ui.ctx().data(|d| d.get_temp::<Option<egui::TextureHandle>>(id));
    let texture = cached.unwrap_or_else(|| {
        let texture = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok().map(|img| {
            let rgba = img.to_rgba8();
            let px = [rgba.width() as usize, rgba.height() as usize];
            ui.ctx().load_texture(key, egui::ColorImage::from_rgba_unmultiplied(px, rgba.as_raw()), egui::TextureOptions::LINEAR)
        });
        ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    match texture {
        Some(t) => {
            let [w, h] = t.size();
            let width = if h == 0 { height } else { height * w as f32 / h as f32 };
            ui.add(egui::Image::new((t.id(), egui::vec2(width, height))).alt_text(alt));
        }
        None => {
            ui.allocate_space(egui::vec2(height, height));
        }
    }
}
