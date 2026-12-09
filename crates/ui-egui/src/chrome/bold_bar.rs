//! BoldPDF's top bar (its look, `PdfCraftApp::use_boldpdf_look`), in place of upstream's
//! [`super::mode_bar`]: one row holding the menu titles, the modes as a segmented control, a few
//! labelled tools while a document is open, then the command search and the document buttons. Also
//! its status bar and the accent on the shown document tab. Upstream's bars stay as they are for
//! everything else (tests included).

use craft::behavior::IconId;
use craft::theme::TypeRole;
use craft::theme::variant::Variant;
use craft::ui::buttons::{Button, CommandSearch, IconButton};
use craft::ui::contract::{Bind, Props as _, Show as _};
use craft::ui::display::{Shade, Text};
use craft::ui::patterns::panels::CommandPalette;
use craft::ui::runtime::env::Env;

use super::mode_bar::{MODES, palette_entries};
use crate::PdfCraftApp;

/// Below this much room in the bar, the labelled tools give way to the search and the buttons.
const TOOLS_ROOM: f32 = 760.0;
/// The room kept at the end for the search and the three document buttons.
const TRAILING_ROOM: f32 = 380.0;
/// A labelled tool's width beyond its label: the icon, the gaps and the padding.
const TOOL_CHROME: f32 = 50.0;

/// The labelled tools: label, icon, command. Each is also in the menus and the tool panels.
fn quick_tools() -> [(&'static str, &'static str, &'static str); 5] {
    [
        (tl!("Edit text"), "text-cursor-input", "edit.edit_text"),
        (tl!("Image"), "image-plus", "edit.image"),
        (tl!("Comment"), "sticky-note", "comment.note"),
        (tl!("Stamp"), "stamp", "comment.stamp"),
        (tl!("Measure"), "ruler", "measure.distance"),
    ]
}

/// Draw the bar, then the command palette over it.
pub(super) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let hidden = app.hidden_interface();
    let menus = app.native_menu.is_none() && !hidden.menubar;
    let tools = app.active.is_some() && !hidden.toolbar && ui.available_width() >= TOOLS_ROOM + 400.0;
    let compact_search = ui.available_width() < 900.0;
    ui.horizontal(|ui| {
        ui.set_min_height(BAR_HEIGHT);
        ui.spacing_mut().item_spacing.x = 6.0;
        if menus {
            app.menu_bar_ui(ui);
            ui.add_space(6.0);
        }
        if hidden.toolbar {
            return;
        }
        modes(app, ui);
        if tools {
            ui.add_space(6.0);
            // As many tools as fit before the search and the buttons; the rest stay in the menus and panels.
            let font = egui::TextStyle::Button.resolve(ui.style());
            let mut room = ui.available_width() - TRAILING_ROOM;
            for (label, icon, command) in quick_tools() {
                let width = ui.painter().layout_no_wrap(label.to_string(), font.clone(), egui::Color32::WHITE).size().x + TOOL_CHROME;
                if width > room {
                    break;
                }
                room -= width;
                if Button::new(label).icon(IconId::new(icon)).variant(Variant::GHOST).show(ui).clicked() {
                    app.run_command(ui.ctx(), command);
                }
            }
        }
        // The search and the document buttons at the end, laid from the end edge inward.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            IconButton::command(IconId::new("printer"), "print.dialog").show(ui);
            IconButton::command(IconId::new("save"), "file.save").show(ui);
            IconButton::command(IconId::new("info"), "file.properties").show(ui);
            if compact_search {
                IconButton::command(IconId::new("search"), "view.palette").label(tl!("Find tools and commands")).show(ui);
            } else {
                CommandSearch::new("view.palette", tl!("Find tools and commands")).show(ui);
            }
        });
    });
    if app.palette_open {
        let ctx = ui.ctx().clone();
        let entries = palette_entries(app, &ctx);
        CommandPalette::new(tl!("Find tools and commands"), &entries, Bind::bound(&mut app.palette_open)).show(ui);
    }
}

/// The modes as one segmented control: a sunken track holding a button per mode, the current one
/// raised on the panel colour with a border and its label in bold. Painted from the theme's tokens;
/// each segment is a real button, so it takes keyboard focus and reads as selected or not.
fn modes(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let color = &Env::of(ui).tokens.color;
    let rgba = |c: [u8; 4]| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
    let (track, raised, border, text, muted, hover, focus) = (
        rgba(color.surface.sunken.0),
        rgba(color.surface.raised.0),
        rgba(color.line.border.0),
        rgba(color.text.normal.0),
        rgba(color.text.muted.0),
        rgba(color.state.hover.0),
        rgba(color.line.focus.0),
    );
    let font = egui::TextStyle::Button.resolve(ui.style());
    let strong = egui::FontId::new(font.size, font.family.clone());
    let pad = egui::vec2(14.0, 0.0);
    let height = SEGMENT_HEIGHT;
    let galleys: Vec<_> = MODES
        .iter()
        .map(|(mode, label)| {
            let color = if app.mode == *mode { text } else { muted };
            ui.painter().layout_no_wrap(tl!(*label).to_string(), strong.clone(), color)
        })
        .collect();
    let width: f32 = galleys.iter().map(|g| g.size().x + pad.x * 2.0).sum::<f32>() + 4.0 + 2.0 * (MODES.len() as f32 - 1.0);
    let (track_rect, _) = ui.allocate_exact_size(egui::vec2(width, height + 4.0), egui::Sense::hover());
    ui.painter().rect_filled(track_rect, 8.0, track);
    let mut x = track_rect.left() + 2.0;
    for ((mode, label), galley) in MODES.iter().zip(galleys) {
        let w = galley.size().x + pad.x * 2.0;
        let rect = egui::Rect::from_min_size(egui::pos2(x, track_rect.top() + 2.0), egui::vec2(w, height));
        x += w + 2.0;
        let current = app.mode == *mode;
        let response = ui.interact(rect, ui.scope_id().with(("bold-mode", *label)), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, tl!(*label)));
        if current {
            ui.painter().rect(rect, 6.0, raised, egui::Stroke::new(1.0, border), egui::StrokeKind::Inside);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 6.0, hover);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(rect.expand(1.0), 7.0, egui::Stroke::new(2.0, focus), egui::StrokeKind::Outside);
        }
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, text);
        if response.clicked() && !current {
            app.switch_mode(ui.ctx(), *mode, true);
        }
    }
}

/// The bar's least height, and one segment's height.
const BAR_HEIGHT: f32 = 40.0;
const SEGMENT_HEIGHT: f32 = 28.0;

/// BoldPDF's status bar, while a document is open: the page and the page count, the zoom, the page's
/// size in inches, and whether the document has unsaved changes.
pub(super) fn status(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let Some(view) = app.views.get(index) else { return };
    let (current, count) = (view.current(), doc.info.pages.len());
    let shown = if current < count { current + 1 } else { count };
    let mut parts = vec![crate::i18n::fmt(crate::i18n::t("Page {p} of {n}"), &[("p", &shown.to_string()), ("n", &count.to_string())])];
    if let Some(canvas) = view.canvas_view() {
        parts.push(format!("{:.0}%", canvas.zoom * 100.0));
    }
    if let Some(page) = doc.info.pages.get(current) {
        let inches = |points: f32| format!("{:.2}", points / 72.0).trim_end_matches('0').trim_end_matches('.').to_string();
        parts.push(crate::i18n::fmt(tl!("{w} × {h} in"), &[("w", &inches(page.width)), ("h", &inches(page.height))]));
    }
    parts.push(if doc.dirty { tl!("Unsaved changes") } else { tl!("Saved") }.to_string());
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.x = 18.0;
        for part in parts {
            Text::new(part).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
        }
    });
}

/// The accent line BoldPDF draws along the top of the shown document tab, over the strip upstream draws.
pub(crate) fn tab_accent(ui: &egui::Ui, rect: egui::Rect) {
    let [r, g, b, a] = Env::of(ui).tokens.color.accent.solid.0;
    let line = egui::Rect::from_min_size(rect.left_top() + egui::vec2(2.0, 0.0), egui::vec2((rect.width() - 4.0).max(0.0), 2.0));
    ui.painter().rect_filled(line, 1.0, egui::Color32::from_rgba_unmultiplied(r, g, b, a));
}
