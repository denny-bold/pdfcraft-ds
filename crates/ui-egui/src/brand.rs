//! The BoldPDF mark: the app icon, made from the BOLD logo (a Bold Mechanical & Controls
//! Enterprise trademark, not open source: docs/brand/LICENSE-brand.txt). The framework's pictures
//! draw SVG without raster images, so the PNG is decoded here and shown as an egui texture.

/// The 256 px app icon.
const MARK_PNG: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/nyc.boldmechanical.boldpdf.png");

/// The square mark, `size` points wide. Decoded once and kept as a texture; if the embedded image
/// can't be decoded nothing is drawn but the space it would take.
pub(crate) fn mark(ui: &mut egui::Ui, size: f32) {
    let id = egui::Id::unique("boldpdf-mark");
    let cached = ui.ctx().data(|d| d.get_temp::<Option<egui::TextureHandle>>(id));
    let texture = cached.unwrap_or_else(|| {
        let texture = image::load_from_memory_with_format(MARK_PNG, image::ImageFormat::Png).ok().map(|img| {
            let rgba = img.to_rgba8();
            let px = [rgba.width() as usize, rgba.height() as usize];
            ui.ctx().load_texture("boldpdf-mark", egui::ColorImage::from_rgba_unmultiplied(px, rgba.as_raw()), egui::TextureOptions::LINEAR)
        });
        ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let size = egui::vec2(size, size);
    match texture {
        Some(t) => {
            ui.add(egui::Image::new((t.id(), size)).alt_text("BoldPDF"));
        }
        None => {
            ui.allocate_space(size);
        }
    }
}
