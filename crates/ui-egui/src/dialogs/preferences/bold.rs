//! BoldPDF's Preferences pages: Company, AI, Save & export, OCR and Print. Each row edits a value the app already
//! uses: the company details Header & Footer types into a page, the AI provider and model, and the choices the Export,
//! Recognize Text and Print dialogs open with.

use craft::ui::contract::Entry;
use craft::ui::patterns::preferences::{GroupSpec, PageSpec, PrefValue, RowKind, RowSpec};
use pdfcraft_ai::ProviderId;
use pdfcraft_engine::export::ImageFormat;
use pdfcraft_engine::ocr::{EngineChoice, LANGUAGES, OutputMode};
use pdfcraft_engine::print::names as print_names;
use pdfcraft_engine::print::{Content, SizeMode, spool::Duplex};

use crate::PdfCraftApp;
use crate::company::{self, Company, MAX_FIELD_CHARS};

/// The pages BoldPDF adds, by the id each `PageSpec` has.
pub(super) const COMPANY: &str = "company";
pub(super) const SAVE: &str = "save";
pub(super) const OCR: &str = "ocr";
pub(super) const PRINT: &str = "print";
pub(super) const AI: &str = "ai";

/// The longest API key the key field takes; real keys are a few hundred characters at most.
#[cfg(not(target_arch = "wasm32"))]
const MAX_KEY_CHARS: usize = 400;

/// A plain page made of `groups`.
fn page<'a>(id: &'a str, title: &'a str, groups: Vec<GroupSpec<'a>>) -> PageSpec<'a> {
    let mut page = PageSpec::new(id, title, Vec::new());
    page.groups = groups;
    page
}

/// What the BoldPDF pages edit, copied from the app when the window opens.
#[derive(Clone, PartialEq)]
pub(super) struct BoldDraft {
    company: Company,
    export_format: ImageFormat,
    export_dpi: f64,
    export_min_side: u32,
    ocr_language: String,
    ocr_engine: EngineChoice,
    ocr_output: OutputMode,
    ocr_auto_rotate: bool,
    ocr_deskew: bool,
    ocr_denoise: bool,
    ocr_binarize: bool,
    ocr_skip_text_pages: bool,
    print_duplex: Option<Duplex>,
    print_size: SizeMode,
    print_grayscale: bool,
    print_collate: bool,
    print_content: Content,
    ai_provider: ProviderId,
    /// The model chosen for each provider, in [`ProviderId::ALL`]'s order.
    ai_models: [String; 3],
}

impl BoldDraft {
    pub(super) fn from_app(app: &PdfCraftApp) -> Self {
        Self::of(&app.company, &app.export_draft, &app.ocr_draft, &app.print_draft, &app.ai)
    }

    /// The values a fresh install starts with.
    pub(super) fn defaults() -> Self {
        Self::of(&Company::default(), &Default::default(), &Default::default(), &Default::default(), &Default::default())
    }

    /// The provider the AI page shows.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn ai_provider(&self) -> ProviderId {
        self.ai_provider
    }

    fn of(
        company: &Company,
        e: &crate::export_ui::ExportDraft,
        o: &crate::ocr_ui::OcrDraft,
        p: &crate::PrintDraft,
        ai: &crate::ai_state::AiState,
    ) -> Self {
        Self {
            company: company.clone(),
            export_format: e.format,
            export_dpi: e.dpi,
            export_min_side: e.min_side,
            ocr_language: o.language.clone(),
            ocr_engine: o.engine,
            ocr_output: o.output_mode,
            ocr_auto_rotate: o.auto_rotate,
            ocr_deskew: o.deskew,
            ocr_denoise: o.denoise,
            ocr_binarize: o.binarize,
            ocr_skip_text_pages: o.skip_text_pages,
            print_duplex: p.duplex,
            print_size: p.size,
            print_grayscale: p.grayscale,
            print_collate: p.collate,
            print_content: p.content,
            ai_provider: ai.provider,
            ai_models: ProviderId::ALL.map(|provider| ai.model(provider).to_string()),
        }
    }

    /// Writes the draft into the app. Company text is cleaned here, not while it is typed, so a space typed at the
    /// end of a word stays in the field.
    pub(super) fn apply(&self, app: &mut PdfCraftApp) {
        let c = &self.company;
        app.company = Company {
            name: Company::clean(&c.name),
            address: Company::clean(&c.address),
            phone: Company::clean(&c.phone),
            email: Company::clean(&c.email),
            website: Company::clean(&c.website),
        };
        let e = &mut app.export_draft;
        e.format = self.export_format;
        e.dpi = self.export_dpi;
        e.min_side = self.export_min_side;
        let o = &mut app.ocr_draft;
        o.language.clone_from(&self.ocr_language);
        if o.engine != self.ocr_engine {
            o.engine = self.ocr_engine;
            o.strategy = self.ocr_engine.default_strategy();
        }
        o.output_mode = self.ocr_output;
        o.auto_rotate = self.ocr_auto_rotate;
        o.deskew = self.ocr_deskew;
        o.denoise = self.ocr_denoise;
        o.binarize = self.ocr_binarize;
        o.skip_text_pages = self.ocr_skip_text_pages;
        let p = &mut app.print_draft;
        p.duplex = self.print_duplex;
        p.size = self.print_size;
        p.grayscale = self.print_grayscale;
        p.collate = self.print_collate;
        p.content = self.print_content;
        app.ai.provider = self.ai_provider;
        for (provider, model) in ProviderId::ALL.into_iter().zip(&self.ai_models) {
            app.ai.set_model(provider, model);
        }
    }

    /// Takes the value a row edited; `false` when `key` is not one of these pages' rows.
    pub(super) fn set(&mut self, key: &str, value: PrefValue) -> bool {
        let text = |v: String| v.chars().take(MAX_FIELD_CHARS).collect::<String>();
        match (key, value) {
            ("company.name", PrefValue::Text(v)) => self.company.name = text(v),
            ("company.address", PrefValue::Text(v)) => self.company.address = text(v),
            ("company.phone", PrefValue::Text(v)) => self.company.phone = text(v),
            ("company.email", PrefValue::Text(v)) => self.company.email = text(v),
            ("company.website", PrefValue::Text(v)) => self.company.website = text(v),
            ("save.format", PrefValue::Choice(id)) => self.export_format = company::format_of(&id).unwrap_or(self.export_format),
            ("save.dpi", PrefValue::Choice(id)) => self.export_dpi = id.parse::<f64>().unwrap_or(self.export_dpi),
            ("save.min_side", PrefValue::Choice(id)) => self.export_min_side = id.parse::<u32>().unwrap_or(self.export_min_side),
            ("ocr.language", PrefValue::Choice(id)) => {
                if LANGUAGES.iter().any(|(code, _)| *code == id) {
                    self.ocr_language = id;
                }
            }
            ("ocr.engine", PrefValue::Choice(id)) => self.ocr_engine = EngineChoice::parse(&id),
            ("ocr.output", PrefValue::Choice(id)) => self.ocr_output = OutputMode::parse(&id),
            ("ocr.auto_rotate", PrefValue::Bool(v)) => self.ocr_auto_rotate = v,
            ("ocr.deskew", PrefValue::Bool(v)) => self.ocr_deskew = v,
            ("ocr.denoise", PrefValue::Bool(v)) => self.ocr_denoise = v,
            ("ocr.binarize", PrefValue::Bool(v)) => self.ocr_binarize = v,
            ("ocr.skip_text_pages", PrefValue::Bool(v)) => self.ocr_skip_text_pages = v,
            ("print.duplex", PrefValue::Choice(id)) => self.print_duplex = print_names::parse_duplex(&id).unwrap_or(self.print_duplex),
            ("print.size", PrefValue::Choice(id)) => {
                let scale = if let SizeMode::Custom(s) = self.print_size { s } else { 100.0 };
                self.print_size = print_names::parse_size_mode(&id, scale).unwrap_or(self.print_size);
            }
            ("print.grayscale", PrefValue::Bool(v)) => self.print_grayscale = v,
            ("print.collate", PrefValue::Bool(v)) => self.print_collate = v,
            ("print.content", PrefValue::Choice(id)) => self.print_content = print_names::parse_content(&id).unwrap_or(self.print_content),
            ("ai.provider", PrefValue::Choice(id)) => self.ai_provider = ProviderId::parse(&id).unwrap_or(self.ai_provider),
            ("ai.model", PrefValue::Choice(id)) => {
                if let Some(slot) = ProviderId::ALL.iter().position(|p| *p == self.ai_provider).and_then(|i| self.ai_models.get_mut(i)) {
                    *slot = id;
                }
            }
            _ => return false,
        }
        true
    }

    /// Resets `page` to the fresh-install values; `false` when it is not one of these pages.
    pub(super) fn reset(&mut self, page: &str) -> bool {
        let fresh = Self::defaults();
        match page {
            COMPANY => self.company = fresh.company,
            SAVE => {
                self.export_format = fresh.export_format;
                self.export_dpi = fresh.export_dpi;
                self.export_min_side = fresh.export_min_side;
            }
            OCR => {
                self.ocr_language = fresh.ocr_language;
                self.ocr_engine = fresh.ocr_engine;
                self.ocr_output = fresh.ocr_output;
                self.ocr_auto_rotate = fresh.ocr_auto_rotate;
                self.ocr_deskew = fresh.ocr_deskew;
                self.ocr_denoise = fresh.ocr_denoise;
                self.ocr_binarize = fresh.ocr_binarize;
                self.ocr_skip_text_pages = fresh.ocr_skip_text_pages;
            }
            PRINT => {
                self.print_duplex = fresh.print_duplex;
                self.print_size = fresh.print_size;
                self.print_grayscale = fresh.print_grayscale;
                self.print_collate = fresh.print_collate;
                self.print_content = fresh.print_content;
            }
            AI => {
                self.ai_provider = fresh.ai_provider;
                self.ai_models = fresh.ai_models;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn company_page(&self) -> PageSpec<'_> {
        let c = &self.company;
        let rows = vec![
            RowSpec::new("company.name", tl!("Company name"), RowKind::Text(c.name.as_str())),
            RowSpec::new("company.address", tl!("Address"), RowKind::Text(c.address.as_str())),
            RowSpec::new("company.phone", tl!("Phone"), RowKind::Text(c.phone.as_str())),
            RowSpec::new("company.email", tl!("Email"), RowKind::Text(c.email.as_str())),
            RowSpec::new("company.website", tl!("Website"), RowKind::Text(c.website.as_str())),
        ];
        page(COMPANY, tl!("Company"), vec![GroupSpec::new(None, rows)])
            .footnote(tl!("Header & Footer can insert these details into a document's pages."))
            .keywords(tl!("Business, contractor, letterhead"))
    }

    pub(super) fn save_page(&self) -> PageSpec<'_> {
        const DPI_IDS: [&str; 5] = ["72", "96", "150", "300", "600"];
        const SIDE_IDS: [&str; 6] = ["0", "16", "32", "64", "128", "256"];
        let formats = vec![
            Entry::new("png", ImageFormat::Png.label().to_string()),
            Entry::new("jpeg", company::format_of("jpeg").map_or_else(String::new, |f| f.label().to_string())),
            Entry::new("tiff", ImageFormat::Tiff.label().to_string()),
        ];
        let dpis = DPI_IDS.iter().map(|id| Entry::new(*id, crate::i18n::fmt(tl!("{dpi} pixels/inch"), &[("dpi", id)]))).collect();
        let dpi = DPI_IDS.iter().copied().find(|id| id.parse::<f64>().is_ok_and(|d| d == self.export_dpi)).unwrap_or("150");
        let sides = SIDE_IDS
            .iter()
            .map(|id| {
                let n = id.parse::<u64>().unwrap_or(0);
                let label = if n == 0 { tl!("No limit").to_string() } else { crate::i18n::trn(crate::i18n::current(), n, "{n} pixel", "{n} pixels") };
                Entry::new(*id, label)
            })
            .collect();
        let side = SIDE_IDS.iter().copied().find(|id| id.parse::<u32>().is_ok_and(|n| n == self.export_min_side)).unwrap_or("0");
        let rows = vec![
            RowSpec::new("save.format", tl!("Image format"), RowKind::choice(company::format_id(self.export_format), formats)).pills(true),
            RowSpec::new("save.dpi", tl!("Image resolution"), RowKind::choice(dpi, dpis)),
            RowSpec::new("save.min_side", tl!("Skip images smaller than"), RowKind::choice(side, sides))
                .help(tl!("For Export all images: pictures with fewer pixels than this on their shorter side are left out.")),
        ];
        page(SAVE, tl!("Save & export"), vec![GroupSpec::new(Some(tl!("Export as image")), rows)])
            .footnote(tl!("The Export dialog starts with these choices."))
            .keywords(tl!("PNG, JPEG, TIFF, DPI"))
    }

    pub(super) fn ocr_page(&self) -> PageSpec<'_> {
        let languages = LANGUAGES.iter().map(|(code, name)| Entry::new(*code, tl!(*name).to_string())).collect();
        let engines = [EngineChoice::Auto, EngineChoice::Ocrs, EngineChoice::Tesseract]
            .into_iter()
            .map(|e| {
                let label = match e {
                    EngineChoice::Auto => tl!("Automatic"),
                    EngineChoice::Ocrs => tl!("Built-in"),
                    EngineChoice::Tesseract => tl!("Tesseract"),
                };
                Entry::new(e.name(), label.to_string())
            })
            .collect();
        let outputs = vec![
            Entry::new(OutputMode::Searchable.name(), tl!("Searchable Image (Exact)").to_string()),
            Entry::new(OutputMode::EditableText.name(), tl!("Editable text").to_string()),
        ];
        let settings = vec![
            RowSpec::new("ocr.language", tl!("Document language"), RowKind::choice(self.ocr_language.as_str(), languages)),
            RowSpec::new("ocr.engine", tl!("Engine"), RowKind::choice(self.ocr_engine.name(), engines))
                .help(tl!("Automatic reads with both engines and combines what they find.")),
            RowSpec::new("ocr.output", tl!("Output"), RowKind::choice(self.ocr_output.name(), outputs))
                .help(tl!("Searchable adds invisible text over each word; Editable text writes a new document of visible text.")),
            RowSpec::new("ocr.skip_text_pages", tl!("Leave pages that already have text alone"), RowKind::Bool(self.ocr_skip_text_pages)),
        ];
        let cleanup = vec![
            RowSpec::new("ocr.auto_rotate", tl!("Straighten pages scanned sideways or upside down"), RowKind::Bool(self.ocr_auto_rotate)),
            RowSpec::new("ocr.deskew", tl!("Straighten skewed text lines"), RowKind::Bool(self.ocr_deskew)),
            RowSpec::new("ocr.denoise", tl!("Remove specks"), RowKind::Bool(self.ocr_denoise)),
            RowSpec::new("ocr.binarize", tl!("Convert to black and white"), RowKind::Bool(self.ocr_binarize)),
        ];
        page(OCR, "OCR", vec![GroupSpec::new(None, settings), GroupSpec::new(Some(tl!("Clean up scans")), cleanup)])
            .footnote(tl!("Recognize Text starts with these choices."))
            .keywords(tl!("Recognize text, scan"))
    }

    pub(super) fn print_page(&self) -> PageSpec<'_> {
        let duplexes = vec![
            Entry::new(print_names::duplex(None), tl!("Printer's setting").to_string()),
            Entry::new(print_names::duplex(Some(Duplex::Off)), tl!("One-sided").to_string()),
            Entry::new(print_names::duplex(Some(Duplex::LongEdge)), tl!("Flip on long edge").to_string()),
            Entry::new(print_names::duplex(Some(Duplex::ShortEdge)), tl!("Flip on short edge").to_string()),
        ];
        let sizes = vec![
            Entry::new(print_names::size_mode(SizeMode::Fit), tl!("Fit").to_string()),
            Entry::new(print_names::size_mode(SizeMode::Actual), tl!("Actual size").to_string()),
            Entry::new(print_names::size_mode(SizeMode::Shrink), tl!("Shrink oversized pages").to_string()),
            Entry::new(print_names::size_mode(SizeMode::Custom(100.0)), tl!("Custom scale").to_string()),
        ];
        let contents = vec![
            Entry::new(print_names::content(Content::DocumentAndMarkups), tl!("Document and markups").to_string()),
            Entry::new(print_names::content(Content::Document), tl!("Document").to_string()),
            Entry::new(print_names::content(Content::DocumentAndStamps), tl!("Document and stamps").to_string()),
            Entry::new(print_names::content(Content::FormFieldsOnly), tl!("Form fields only").to_string()),
        ];
        let rows = vec![
            RowSpec::new("print.duplex", tl!("Two-sided"), RowKind::choice(print_names::duplex(self.print_duplex), duplexes)),
            RowSpec::new("print.size", tl!("Page sizing"), RowKind::choice(print_names::size_mode(self.print_size), sizes)),
            RowSpec::new("print.content", tl!("Comments & forms"), RowKind::choice(print_names::content(self.print_content), contents)),
            RowSpec::new("print.grayscale", tl!("Print in grayscale"), RowKind::Bool(self.print_grayscale)),
            RowSpec::new("print.collate", tl!("Collate copies"), RowKind::Bool(self.print_collate)),
        ];
        page(PRINT, tl!("Print"), vec![GroupSpec::new(None, rows)])
            .footnote(tl!("Print starts with these choices. A printer you've set up before keeps its own paper, sizing and two-sided choice."))
            .keywords(tl!("Printer, duplex, grayscale"))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl BoldDraft {
    /// The AI page. `models` are the model ids to offer for the shown provider ([`crate::ai_state::AiState::model_options`]).
    pub(super) fn ai_page<'a>(&'a self, models: &'a [String]) -> PageSpec<'a> {
        let providers = ProviderId::ALL.into_iter().map(|p| Entry::new(p.id(), p.label().to_string())).collect();
        let chosen = ProviderId::ALL.iter().position(|p| *p == self.ai_provider).and_then(|i| self.ai_models.get(i)).map_or("", String::as_str);
        let models = models.iter().map(|m| Entry::new(m.as_str(), m.clone())).collect();
        let rows = vec![
            RowSpec::new("ai.provider", tl!("Provider"), RowKind::choice(self.ai_provider.id(), providers)),
            RowSpec::new("ai.key", tl!("API key"), RowKind::Custom).help(tl!(
                "Paste a key from your account with the provider, then Save. It is kept in the system keychain, not in BoldPDF's settings."
            )),
            RowSpec::new("ai.model", tl!("Model"), RowKind::choice(chosen, models)).help(tl!("Test connection lists the models your key can use.")),
            RowSpec::new("ai.test", tl!("Connection"), RowKind::Custom),
        ];
        page(AI, "AI", vec![GroupSpec::new(None, rows)])
            .footnote(tl!(
                "Nothing is sent until you use an AI feature. Then the text of the document goes to the chosen provider, under your account's terms with them."
            ))
            .keywords(tl!("Claude, ChatGPT, Gemini, Anthropic, OpenAI, Google, API key"))
    }
}

/// Draws the AI page's own rows: the key field and the connection test. `None` when `key` is not one of them.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn custom_row(app: &mut PdfCraftApp, ctx: &egui::Context, ui: &mut egui::Ui, key: &str, provider: ProviderId) -> Option<bool> {
    use craft::theme::variant::{Tone, Variant};
    use craft::ui::buttons::Button;
    use craft::ui::contract::{Bind, Props as _, Show as _};
    use craft::ui::notices::{Notice, NoticeLayout};
    use craft::ui::runtime::env::Label;
    use craft::ui::text::TextField;
    match key {
        "ai.key" => {
            let saved = app.ai.key_saved(provider);
            ui.horizontal(|ui| {
                TextField::new(tl!("API key"), Bind::bound(&mut app.ai.key_input)).masked().limit(MAX_KEY_CHARS).show(ui);
                let typed = !app.ai.key_input.trim().is_empty();
                if Button::new(tl!("Save key")).enabled(typed).show(ui).clicked() {
                    app.ai.save_key(provider);
                }
                if matches!(saved, Ok(true)) && Button::new(tl!("Remove key")).show(ui).clicked() {
                    app.ai.remove_key(provider);
                }
                if Button::new(tl!("Get a key")).variant(Variant::GHOST).show(ui).clicked() {
                    app.open_url(provider.keys_url());
                }
            });
            let (tone, line) = match app.ai.key_saved(provider) {
                Ok(true) => (Tone::Good, tl!("A key is saved for this provider.").to_string()),
                Ok(false) => (Tone::Info, tl!("No key saved for this provider yet.").to_string()),
                Err(e) => (Tone::Bad, e),
            };
            Notice::new(tone, Label::from(line)).layout(NoticeLayout::Inline).show(ui);
            Some(false)
        }
        "ai.test" => {
            let testing = app.ai.testing(provider);
            if Button::new(tl!("Test connection")).enabled(!testing).show(ui).clicked() {
                app.ai.start_test(provider, ctx);
            }
            let line = if app.ai.testing(provider) {
                Some((Tone::Info, tl!("Testing…").to_string()))
            } else {
                app.ai.status(provider).map(|s| match s {
                    Ok(m) => (Tone::Good, m.clone()),
                    Err(e) => (Tone::Bad, e.clone()),
                })
            };
            if let Some((tone, line)) = line {
                Notice::new(tone, Label::from(line)).layout(NoticeLayout::Inline).show(ui);
            }
            Some(false)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A choice made on the OCR and Print pages is what Recognize Text and Print open with next.
    #[test]
    fn ocr_and_print_choices_reach_the_dialogs_drafts() {
        let mut app = PdfCraftApp::for_unit_tests();
        let mut draft = BoldDraft::from_app(&app);
        let other_language = LANGUAGES.iter().map(|(code, _)| *code).find(|c| *c != app.ocr_draft.language).unwrap_or("en");
        assert!(draft.set("ocr.language", PrefValue::Choice(other_language.to_string())));
        assert!(draft.set("ocr.deskew", PrefValue::Bool(!app.ocr_draft.deskew)));
        assert!(draft.set("print.grayscale", PrefValue::Bool(!app.print_draft.grayscale)));
        assert!(draft.set("print.duplex", PrefValue::Choice("long-edge".into())));
        let before = (app.ocr_draft.deskew, app.print_draft.grayscale);
        draft.apply(&mut app);
        assert_eq!(app.ocr_draft.language, other_language);
        assert_ne!(app.ocr_draft.deskew, before.0);
        assert_ne!(app.print_draft.grayscale, before.1);
        assert_eq!(app.print_draft.duplex, Some(Duplex::LongEdge));
    }

    /// Choosing a provider and a model on the AI page is what the app uses, and each provider keeps its own model.
    #[test]
    fn ai_provider_and_model_choices_reach_the_app() {
        let mut app = PdfCraftApp::for_unit_tests();
        let mut draft = BoldDraft::from_app(&app);
        assert!(draft.set("ai.provider", PrefValue::Choice("gemini".into())));
        assert!(draft.set("ai.model", PrefValue::Choice("gemini-3.1-pro-preview".into())));
        draft.apply(&mut app);
        assert_eq!(app.ai.provider, ProviderId::Gemini);
        assert_eq!(app.ai.model(ProviderId::Gemini), "gemini-3.1-pro-preview");
        assert_eq!(app.ai.model(ProviderId::Claude), ProviderId::Claude.default_model(), "the other providers keep theirs");
    }

    /// Reset Section puts a page back to a fresh install's values, and leaves the other pages alone.
    #[test]
    fn reset_section_only_touches_its_own_page() {
        let mut draft = BoldDraft::defaults();
        draft.set("company.name", PrefValue::Text("Bold Mechanical".into()));
        draft.set("print.collate", PrefValue::Bool(!draft.print_collate));
        let collate = draft.print_collate;
        assert!(draft.reset(COMPANY));
        assert!(draft.company.name.is_empty());
        assert_eq!(draft.print_collate, collate, "the Print page wasn't reset");
    }
}
