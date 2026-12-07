//! File ▸ Build submittal package… (BMCE): the files to send, in order, and the cover sheet's
//! fields; Build makes one PDF (cover, index, the files with a bookmark each, a numbered footer)
//! and opens it as a new, unsaved tab. The package itself is the engine's
//! ([`pdfcraft_engine::Session::build_submittal`]); the `submittal_build` tool makes the same.

use std::path::PathBuf;
use std::sync::Arc;

use craft::ui::contract::{Bind, Show as _};
use craft::ui::dialog::dialog_id;
use craft::ui::display::{Shade, Text};
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, Param, ParamDialog, ParamKind};
use pdfcraft_engine::{Submittal, SubmittalItem};

use crate::PdfCraftApp;

/// The dialog's key.
const KEY: &str = "file.submittal";

/// The cover sheet's text rows: field key, label.
fn rows() -> [(&'static str, &'static str); 11] {
    [
        ("project_name", tl!("Project")),
        ("project_no", tl!("Project No.")),
        ("location", tl!("Location")),
        ("general_contractor", tl!("General contractor")),
        ("architect", tl!("Architect")),
        ("engineer", tl!("Engineer")),
        ("spec_section", tl!("Spec section")),
        ("submittal_no", tl!("Submittal No.")),
        ("revision", tl!("Revision")),
        ("description", tl!("Description")),
        ("submitted_by", tl!("Submitted by")),
    ]
}

/// The paths in the dialog's file list, in the order shown.
fn paths(fields: &DialogFields) -> Vec<PathBuf> {
    fields
        .list("items")
        .map(|list| list.iter().filter_map(|v| if let FieldValue::Text(t) = v { Some(PathBuf::from(t)) } else { None }).collect())
        .unwrap_or_default()
}

/// The dialog: the file list first, then the cover sheet's rows. Build waits for a file.
fn dialog(fields: &mut DialogFields) -> ParamDialog<'_> {
    let ready = !paths(fields).is_empty();
    let mut params = vec![Param::files("items", tl!("Files, in order")), Param::section(tl!("Cover sheet"))];
    for (key, label) in rows() {
        let mut row = Param::new(key, label, ParamKind::text("")).full_width();
        if key == "submitted_by" {
            row = row.hint(tl!("Bold Mechanical & Controls Enterprise, Inc. (default)"));
        }
        if key == "submittal_no" {
            row = row.hint("SUB-030");
        }
        params.push(row);
    }
    let dialog = ParamDialog::new(KEY, tl!("Build submittal package"), params)
        .values(Bind::bound(fields))
        .ok_label(tl!("Build").into())
        .ok_enabled(ready)
        .below(|ui, _| {
            Text::new(tl!(
                "Each file gets a bookmark and an index line named after the file. PDFs, images and text files can be added; the date is today's."
            ))
            .shade(Shade::Muted)
            .show(ui);
        });
    if ready { dialog } else { dialog.ok_reason(tl!("Add the files to send first").into()) }
}

impl PdfCraftApp {
    /// File ▸ Build submittal package…: opens with the cover rows as last built, and the review
    /// stamps' project and submittal numbers where those are empty.
    pub(crate) fn open_submittal(&mut self, ctx: &egui::Context) {
        let mut fields = self.submittal_fields.clone().unwrap_or_default();
        if fields.text("project_no").unwrap_or_default().is_empty() && !self.review_project.is_empty() {
            fields.set("project_no", self.review_project.as_str());
        }
        if fields.text("submittal_no").unwrap_or_default().is_empty() && !self.review_submittal.is_empty() {
            fields.set("submittal_no", self.review_submittal.as_str());
        }
        let dialog = HostedParamDialog::new(ctx, KEY, fields, dialog);
        crate::dialogs::host::open(self, dialog);
    }

    /// Takes the dialog's answer: Build reads the files, makes the package and opens it.
    pub(crate) fn submittal_pass(&mut self, _ctx: &egui::Context) {
        let Some(answer) = self.dialogs.take_by_id::<HostedParamDialog>(dialog_id(KEY)) else { return };
        let Some(result) = answer.ok() else { return };
        let fields = result.fields;
        let text = |key: &str| fields.text(key).unwrap_or_default().trim().to_owned();
        let package = Submittal {
            project_name: text("project_name"),
            project_no: text("project_no"),
            location: text("location"),
            general_contractor: text("general_contractor"),
            architect: text("architect"),
            engineer: text("engineer"),
            spec_section: text("spec_section"),
            submittal_no: text("submittal_no"),
            revision: text("revision"),
            date: String::new(),
            description: text("description"),
            submitted_by: text("submitted_by"),
        };
        // The cover rows open the next package; the files do not.
        let mut kept = fields.clone();
        kept.set("items", FieldValue::List(Vec::new()));
        self.submittal_fields = Some(kept);
        match self.build_submittal(&package, &paths(&fields)) {
            Ok(()) => {}
            Err(e) => self.notify_fmt("Couldn't build the submittal package: {e}", &[("e", &e)]),
        }
    }

    fn build_submittal(&mut self, package: &Submittal, paths: &[PathBuf]) -> Result<(), String> {
        let mut items = Vec::with_capacity(paths.len());
        for path in paths {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
            // Images and text files are made into PDFs first, as Combine files does.
            let bytes = self.session.as_pdf(&name, &Arc::new(bytes)).map_err(|e| format!("{name}: {e}"))?;
            let title = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name);
            items.push(SubmittalItem { title, bytes });
        }
        let built = self.session.build_submittal(package, &items).map_err(|e| e.to_string())?;
        let number = package.number();
        let name = if number.is_empty() { "Submittal.pdf".to_string() } else { format!("{number}.pdf") };
        self.open_new_document(&name, built)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use egui::accesskit::Role;
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    /// The menu command opens the dialog with the stamp palette's numbers; Build with two files
    /// opens the package as a new tab with the cover first, and the cover rows are kept.
    #[test]
    fn build_submittal_package_opens_the_package_as_a_new_tab() {
        let dir = std::env::temp_dir().join(format!("pdfcraft-submittal-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let session = pdfcraft_engine::Session::new();
        let files: Vec<PathBuf> = ["01 Product data", "02 Shop drawing"]
            .iter()
            .map(|name| {
                let path = dir.join(format!("{name}.pdf"));
                std::fs::write(&path, session.create_from_text(name, name).unwrap().as_ref()).unwrap();
                path
            })
            .collect();
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 1000.0)).build_eframe(move |cc| {
            PdfCraftApp::install_runtime(&cc.egui_ctx);
            let mut app = PdfCraftApp::for_unit_tests();
            app.set_option(&cc.egui_ctx, "language", "en").unwrap();
            app.review_project = "24-117".into();
            app.review_submittal = "SUB-030".into();
            app.run_command(&cc.egui_ctx, "file.submittal");
            app
        });
        h.run_steps(6);
        let shown = |h: &Harness<'_, PdfCraftApp>, key: &str| {
            h.state().dialogs.get_by_id::<HostedParamDialog>(dialog_id(KEY)).map(|d| d.fields().text(key).unwrap_or_default().to_owned())
        };
        assert_eq!(shown(&h, "project_no").as_deref(), Some("24-117"), "the stamp palette's project number");
        assert_eq!(shown(&h, "submittal_no").as_deref(), Some("SUB-030"));
        assert!(h.get_by_role_and_label(Role::Button, "Build").accesskit_node().is_disabled(), "Build waits for files");
        let ctx = h.ctx.clone();
        let paths: Vec<String> = files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        h.state_mut().dialogs.set_json_field(&ctx, dialog_id(KEY), "items", serde_json::json!({ "files": paths, "useFolder": false })).unwrap();
        h.state_mut().dialogs.set_json_field(&ctx, dialog_id(KEY), "project_name", serde_json::json!("Sephora Greenvale")).unwrap();
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, "Build").click();
        h.run_steps(6);
        let app = h.state();
        let id = app.views.last().expect("the package opened").id;
        let doc = app.session.get(id).unwrap();
        assert_eq!(doc.name, "SUB-030.pdf");
        assert!(doc.info.pages.len() > 2, "cover and index come before the files");
        let cover: String = doc.text_lines(0).into_iter().map(|l| l.text).collect::<Vec<_>>().join(" ");
        assert!(cover.contains("Sephora Greenvale"), "{cover}");
        let index: String = doc.text_lines(1).into_iter().map(|l| l.text).collect::<Vec<_>>().join(" ");
        assert!(index.find("01 Product data") < index.find("02 Shop drawing"), "files in list order: {index}");
        let kept = app.submittal_fields.as_ref().expect("cover rows kept");
        assert_eq!(kept.text("project_name"), Some("Sephora Greenvale"));
        assert!(paths_of(kept).is_empty(), "the files are not kept for the next package");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn paths_of(fields: &DialogFields) -> Vec<PathBuf> {
        paths(fields)
    }
}
