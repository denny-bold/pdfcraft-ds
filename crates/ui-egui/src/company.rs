//! BoldPDF's own settings: the company details (Preferences ▸ Company), which Header & Footer types into a page,
//! the export defaults (Preferences ▸ Save & export), which the Export dialog starts from, and the AI provider and
//! models (Preferences ▸ AI; the keys themselves stay in the system keychain).

use pdfcraft_ai::ProviderId;
use pdfcraft_engine::export::ImageFormat;

use crate::PdfCraftApp;
use crate::settings::BoldPdf;

/// The longest text kept for one company field.
pub(crate) const MAX_FIELD_CHARS: usize = 200;

/// The JPEG quality the Export dialog starts with.
const JPEG_QUALITY: u8 = 85;

/// The company details Preferences ▸ Company keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Company {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub website: String,
}

impl Company {
    /// `text` as one company field keeps it: one line, trimmed, at most [`MAX_FIELD_CHARS`] characters. `<<` and
    /// `>>` are dropped, because Header & Footer reads text between them as a page number or a date.
    pub(crate) fn clean(text: &str) -> String {
        let one_line = text.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
        one_line.replace("<<", "").replace(">>", "").trim().chars().take(MAX_FIELD_CHARS).collect()
    }

    /// The address, phone, email and website that are filled in, joined into one line.
    pub fn contact_line(&self) -> String {
        [&self.address, &self.phone, &self.email, &self.website].into_iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
    }
}

/// The id a format is saved and chosen under.
pub(crate) fn format_id(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg { .. } => "jpeg",
        ImageFormat::Tiff => "tiff",
    }
}

/// The format a saved or chosen id names; `None` for any other id.
pub(crate) fn format_of(id: &str) -> Option<ImageFormat> {
    match id {
        "png" => Some(ImageFormat::Png),
        "jpeg" => Some(ImageFormat::Jpeg { quality: JPEG_QUALITY }),
        "tiff" => Some(ImageFormat::Tiff),
        _ => None,
    }
}

impl PdfCraftApp {
    /// The `[boldpdf]` table the settings store writes.
    pub(crate) fn boldpdf_settings(&self) -> BoldPdf {
        let c = &self.company;
        let e = &self.export_draft;
        BoldPdf {
            company_name: Some(c.name.clone()),
            company_address: Some(c.address.clone()),
            company_phone: Some(c.phone.clone()),
            company_email: Some(c.email.clone()),
            company_website: Some(c.website.clone()),
            export_format: Some(format_id(e.format).to_string()),
            export_dpi: Some(e.dpi),
            export_min_side: Some(e.min_side),
            ai_provider: Some(self.ai.provider.id().to_string()),
            ai_model_claude: Some(self.ai.model(ProviderId::Claude).to_string()),
            ai_model_chatgpt: Some(self.ai.model(ProviderId::ChatGpt).to_string()),
            ai_model_gemini: Some(self.ai.model(ProviderId::Gemini).to_string()),
        }
    }

    /// Applies a `[boldpdf]` table. Settings are untrusted: each text is cleaned as if it were typed, and a format,
    /// resolution or size the Export dialog doesn't offer keeps the default.
    pub(crate) fn apply_boldpdf(&mut self, s: &BoldPdf) {
        let c = &mut self.company;
        for (saved, field) in [
            (&s.company_name, &mut c.name),
            (&s.company_address, &mut c.address),
            (&s.company_phone, &mut c.phone),
            (&s.company_email, &mut c.email),
            (&s.company_website, &mut c.website),
        ] {
            if let Some(text) = saved {
                *field = Company::clean(text);
            }
        }
        let e = &mut self.export_draft;
        if let Some(format) = s.export_format.as_deref().and_then(format_of) {
            e.format = format;
        }
        if let Some(dpi) = s.export_dpi.filter(|d| crate::export_ui::DPIS.iter().any(|n| f64::from(*n) == *d)) {
            e.dpi = dpi;
        }
        if let Some(side) = s.export_min_side.filter(|n| crate::export_ui::MIN_SIDES.contains(n)) {
            e.min_side = side;
        }
        if let Some(provider) = s.ai_provider.as_deref().and_then(ProviderId::parse) {
            self.ai.provider = provider;
        }
        for (provider, model) in
            [(ProviderId::Claude, &s.ai_model_claude), (ProviderId::ChatGpt, &s.ai_model_chatgpt), (ProviderId::Gemini, &s.ai_model_gemini)]
        {
            if let Some(model) = model {
                self.ai.set_model(provider, model);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A company field is one line a header can show as typed: line breaks become commas, and the
    /// markers Header & Footer would read as a page number or a date are gone.
    #[test]
    fn a_company_field_keeps_one_line_without_header_markers() {
        let cleaned = Company::clean("  89 Spruce St\r\nPaterson <<1>> NJ  \n");
        assert!(!cleaned.contains(['\n', '\r']), "{cleaned}");
        assert!(!cleaned.contains("<<") && !cleaned.contains(">>"), "{cleaned}");
        assert!(cleaned.starts_with("89 Spruce St, Paterson"), "{cleaned}");
    }

    /// What the settings store writes comes back the same in a fresh app, and a value the dialogs
    /// don't offer is refused rather than kept.
    #[test]
    fn company_and_export_defaults_survive_a_restart_and_bad_values_are_refused() {
        let mut first = PdfCraftApp::for_unit_tests();
        first.company = Company { name: "Bold Mechanical".into(), phone: "862-281-0333".into(), ..Company::default() };
        first.export_draft.format = ImageFormat::Tiff;
        first.export_draft.dpi = 300.0;
        let saved = first.boldpdf_settings();

        let mut second = PdfCraftApp::for_unit_tests();
        second.apply_boldpdf(&saved);
        assert_eq!(second.company, first.company);
        assert_eq!(format_id(second.export_draft.format), "tiff");
        assert_eq!(second.export_draft.dpi, first.export_draft.dpi);

        let before = second.export_draft.dpi;
        second.apply_boldpdf(&BoldPdf { export_dpi: Some(123.0), export_format: Some("bmp".into()), ..BoldPdf::default() });
        assert_eq!(second.export_draft.dpi, before, "a resolution the Export dialog doesn't offer is refused");
        assert_eq!(format_id(second.export_draft.format), "tiff", "an unknown format is refused");
    }
}
