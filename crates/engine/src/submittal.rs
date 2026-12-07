//! BMCE submittal packages: a cover sheet, an index, the items in order with a bookmark each, and
//! a numbered footer on every page — one PDF ready to transmit.
//!
//! The package is built from upstream's own pieces: the front pages are drawn here
//! (`pdfcraft_create::from_contents_with_image`), the items are combined by [`Session::combine`]
//! (one bookmark per item), the footer is a header-and-footer edit, and the project and submittal
//! numbers are saved in the document's custom properties, where the review stamps read them.

use std::sync::Arc;

use pdfcraft_cos::{Dict, Object};
use pdfcraft_fonts::{Std14, literal, win_ansi, wrap_with};

use crate::{DocId, Edit, EditError, HeaderFooter, Session};

/// BMCE's logo, sized for print (docs/brand/bold-logo-print.png; a BMCE trademark).
const LOGO_PNG: &[u8] = include_bytes!("../../../docs/brand/bold-logo-print.png");

/// Who submits, when the package doesn't say.
pub const DEFAULT_SUBMITTED_BY: &str = "Bold Mechanical & Controls Enterprise, Inc. · 89 Spruce St, Paterson, NJ 07501 · (862) 281-0333";

/// The most items one package takes.
pub const MAX_ITEMS: usize = 500;

/// How long one field may be, in characters (the description may be four times as long).
pub const MAX_FIELD: usize = 200;

/// US Letter, portrait: the front pages' size.
const PAGE: (f64, f64) = (612.0, 792.0);
const MARGIN: f64 = 54.0;
/// Index rows per page.
const INDEX_ROWS: usize = 34;

/// What the cover sheet says. Empty fields are left off (the date: today's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Submittal {
    pub project_name: String,
    pub project_no: String,
    pub location: String,
    pub general_contractor: String,
    pub architect: String,
    pub engineer: String,
    pub spec_section: String,
    /// Such as SUB-030.
    pub submittal_no: String,
    /// Such as 0 or 1.
    pub revision: String,
    /// As it should be printed; empty for today's date.
    pub date: String,
    pub description: String,
    /// Empty for [`DEFAULT_SUBMITTED_BY`].
    pub submitted_by: String,
}

/// One item of a package: its title (the index line and bookmark) and its PDF bytes.
#[derive(Clone, Debug)]
pub struct SubmittalItem {
    pub title: String,
    pub bytes: Arc<Vec<u8>>,
}

impl Submittal {
    /// "SUB-030 Rev 0", or what of it is given.
    pub fn number(&self) -> String {
        let no = clean(&self.submittal_no, MAX_FIELD);
        let rev = clean(&self.revision, MAX_FIELD);
        match (no.is_empty(), rev.is_empty()) {
            (false, false) => format!("{no} Rev {rev}"),
            (false, true) => no,
            (true, false) => format!("Rev {rev}"),
            (true, true) => String::new(),
        }
    }
}

impl Session {
    /// Build a submittal package from `items`, in order. Returns the new PDF's bytes; the session's
    /// open documents are left as they were.
    pub fn build_submittal(&mut self, package: &Submittal, items: &[SubmittalItem]) -> Result<Arc<Vec<u8>>, EditError> {
        if items.is_empty() {
            return Err(EditError::Source("a submittal package needs at least one item".into()));
        }
        if items.len() > MAX_ITEMS {
            return Err(EditError::Source(format!("a submittal package takes at most {MAX_ITEMS} items")));
        }
        // Each item's page count, for the index (and an early, named error for a file that isn't a PDF).
        let mut counts = Vec::with_capacity(items.len());
        for item in items {
            let doc = crate::sources::open_source(&item.title, &item.bytes)?;
            counts.push(pdfcraft_organize::page_count(&doc)?);
        }
        let date = match clean(&package.date, MAX_FIELD) {
            d if d.is_empty() => self.stamp_date(),
            d => d,
        };
        let titles: Vec<String> = items.iter().map(|i| clean(&i.title, MAX_FIELD)).collect();
        let index_pages = titles.len().div_ceil(INDEX_ROWS).max(1);
        let front = pdfcraft_create::from_contents_with_image("Logo", LOGO_PNG, |logo| {
            let mut pages = vec![cover_page(package, &date, logo, &counts, index_pages)];
            pages.extend(index_page_set(&titles, &counts, 1 + index_pages));
            pages
        })?;
        let front = self.write_new(&front)?;
        let mut sources = Vec::with_capacity(items.len() + 1);
        sources.push(("Cover and index".to_string(), front));
        sources.extend(titles.iter().cloned().zip(items.iter().map(|i| i.bytes.clone())));
        let combined = self.combine(&sources)?;
        let id = self.open("submittal.pdf", None, combined, None).map_err(|e| EditError::Source(e.to_string()))?;
        let result = self.finish_submittal(id, package);
        self.close(id);
        result
    }

    /// The footer and the document information, then the bytes.
    fn finish_submittal(&mut self, id: DocId, package: &Submittal) -> Result<Arc<Vec<u8>>, EditError> {
        let pages: Vec<usize> = (0..self.get(id).map_or(0, |d| d.info.pages.len())).collect();
        let number = package.number();
        let project = clean(&package.project_name, MAX_FIELD);
        // Left: who and what; right: the number and the page.
        let left = format!("Bold Mechanical & Controls Ent.{}", if project.is_empty() { String::new() } else { format!(" — {project}") });
        let right = if number.is_empty() { "<<Page 1 of n>>".to_string() } else { format!("{number} — <<Page 1 of n>>") };
        let total = pages.len();
        let widest_right = right.replace("<<Page 1 of n>>", &format!("Page {total} of {total}"));
        let (size, side) = (8.0, 36.0);
        let room = width(false, &left, size) + width(false, &widest_right, size) + 18.0 + 2.0 * side;
        // A page too narrow for both keeps only the number side, so the two never overlap. Page
        // numbers count within each range the footer is added to, so it goes on in runs of pages
        // of one kind, each starting at its own page number.
        let widths: Vec<f64> = self.get(id).map(|d| d.info.pages.iter().map(|p| f64::from(p.width)).collect()).unwrap_or_default();
        let mut edits = Vec::new();
        let mut start = 0;
        while start < total {
            let both = widths.get(start).is_some_and(|w| *w >= room);
            let end = (start..total).find(|&i| widths.get(i).is_some_and(|w| *w >= room) != both).unwrap_or(total);
            let footer = HeaderFooter {
                text: [String::new(), String::new(), String::new(), if both { left.clone() } else { String::new() }, String::new(), right.clone()],
                font_size: size,
                margins: [36.0, 24.0, side, side],
                start_number: u32::try_from(start + 1).map_err(|_| EditError::Source("too many pages".into()))?,
                ..HeaderFooter::default()
            };
            edits.push(Edit::AddHeaderFooter { pages: pages[start..end].to_vec(), settings: footer, replace: true });
            start = end;
        }
        self.apply(id, Edit::Batch { label: "Add footer".into(), edits })?;
        let description = clean(&package.description, MAX_FIELD);
        let title = [number.as_str(), description.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" — ");
        let mut info =
            vec![("Title", title), ("Subject", "Submittal".to_string()), ("Author", "Bold Mechanical & Controls Enterprise, Inc.".to_string())];
        info.push((crate::REVIEW_PROJECT_KEY, clean(&package.project_no, MAX_FIELD)));
        info.push((crate::REVIEW_SUBMITTAL_KEY, clean(&package.submittal_no, MAX_FIELD)));
        for (key, value) in info.into_iter().filter(|(_, v)| !v.is_empty()) {
            self.apply(id, Edit::SetInfo { key: key.to_string(), value })?;
        }
        self.save_bytes(id)
    }
}

/// `s` on one line, trimmed, at most `max` characters.
fn clean(s: &str, max: usize) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// A number as content streams write it.
fn num(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

fn width(bold: bool, text: &str, size: f64) -> f64 {
    if bold { Std14::HelveticaBold.text_width(text, size) } else { Std14::Helvetica.text_width(text, size) }
}

/// A page's drawing: shapes, then text runs, with the two Helvetica faces as resources.
#[derive(Default)]
struct Canvas {
    shapes: String,
    text: Vec<u8>,
}

impl Canvas {
    fn text(&mut self, bold: bool, size: f64, gray: f64, x: f64, y: f64, s: &str) {
        self.text.extend(format!("{} g /{} {} Tf 1 0 0 1 {} {} Tm ", num(gray), if bold { "HB" } else { "H" }, num(size), num(x), num(y)).bytes());
        self.text.extend(literal(&win_ansi(s)));
        self.text.extend_from_slice(b" Tj\n");
    }

    /// `s` cut with "…" to fit `room` points, in `face`: bold, size and gray.
    fn fitted(&mut self, face: (bool, f64, f64), x: f64, y: f64, s: &str, room: f64) {
        let (bold, size, gray) = face;
        if width(bold, s, size) <= room {
            return self.text(bold, size, gray, x, y, s);
        }
        let mut cut: String = s.to_string();
        while !cut.is_empty() && width(bold, &format!("{cut}…"), size) > room {
            cut.pop();
        }
        self.text(bold, size, gray, x, y, &format!("{}…", cut.trim_end()));
    }

    fn right(&mut self, bold: bool, size: f64, gray: f64, x_right: f64, y: f64, s: &str) {
        self.text(bold, size, gray, x_right - width(bold, s, size), y, s);
    }

    fn rule(&mut self, x0: f64, x1: f64, y: f64, w: f64) {
        self.shapes.push_str(&format!("{} w {} {} m {} {} l S\n", num(w), num(x0), num(y), num(x1), num(y)));
    }

    fn page(self, before: &str) -> (f64, f64, Dict, Vec<u8>) {
        let mut content = format!("q\n{before}0.2 G\n{}Q\n", self.shapes).into_bytes();
        content.extend_from_slice(b"BT\n");
        content.extend(self.text);
        content.extend_from_slice(b"ET\n");
        let font = |base: &str| {
            let mut f = Dict::new();
            f.set(b"Type".to_vec(), Object::name("Font"));
            f.set(b"Subtype".to_vec(), Object::name("Type1"));
            f.set(b"BaseFont".to_vec(), Object::name(base));
            f.set(b"Encoding".to_vec(), Object::name("WinAnsiEncoding"));
            Object::Dict(f)
        };
        let mut fonts = Dict::new();
        fonts.set(b"H".to_vec(), font("Helvetica"));
        fonts.set(b"HB".to_vec(), font("Helvetica-Bold"));
        let mut resources = Dict::new();
        resources.set(b"Font".to_vec(), Object::Dict(fonts));
        (PAGE.0, PAGE.1, resources, content)
    }
}

/// The cover sheet: logo and title, the project block, what the package holds, who submits it,
/// and an empty box for the reviewer's stamp.
fn cover_page(p: &Submittal, date: &str, logo: (f64, f64), counts: &[usize], index_pages: usize) -> (f64, f64, Dict, Vec<u8>) {
    let (w, h) = PAGE;
    let (left, right) = (MARGIN, w - MARGIN);
    let mut c = Canvas::default();
    // The logo, 3 in wide, top left.
    let logo_w = 216.0;
    let logo_h = if logo.0 > 0.0 { logo_w * logo.1 / logo.0 } else { 86.0 };
    let top = h - MARGIN;
    let draw_logo = format!("q {} 0 0 {} {} {} cm /Logo Do Q\n", num(logo_w), num(logo_h), num(left), num(top - logo_h));
    // The title block, top right.
    c.right(true, 26.0, 0.1, right, top - 22.0, "SUBMITTAL");
    let number = p.number();
    if !number.is_empty() {
        c.right(true, 15.0, 0.1, right, top - 44.0, &number);
    }
    c.right(false, 10.0, 0.3, right, top - 62.0, &format!("Date: {date}"));
    let mut y = top - logo_h.max(70.0) - 18.0;
    c.rule(left, right, y, 1.2);
    y -= 26.0;
    // The project block: label, value; a long value wraps.
    let rows = [
        ("Project", &p.project_name),
        ("Project No.", &p.project_no),
        ("Location", &p.location),
        ("General Contractor", &p.general_contractor),
        ("Architect", &p.architect),
        ("Engineer", &p.engineer),
        ("Spec Section", &p.spec_section),
    ];
    let value_x = left + 130.0;
    for (label, value) in rows {
        let value = clean(value, MAX_FIELD);
        if value.is_empty() {
            continue;
        }
        c.text(true, 10.5, 0.35, left, y, label);
        c.fitted((false, 11.5, 0.05), value_x, y, &value, right - value_x);
        y -= 20.0;
    }
    let description = clean(&p.description, MAX_FIELD * 4);
    if !description.is_empty() {
        y -= 6.0;
        c.text(true, 10.5, 0.35, left, y, "Description");
        let lines = wrap_with(&description, 11.5, right - value_x, |s, size| Std14::Helvetica.text_width(s, size));
        for line in lines.iter().take(6) {
            c.text(false, 11.5, 0.05, value_x, y, line);
            y -= 15.0;
        }
        y -= 5.0;
    }
    y -= 6.0;
    c.rule(left, right, y, 0.6);
    y -= 24.0;
    // What the package holds.
    let pages: usize = counts.iter().sum::<usize>() + 1 + index_pages;
    c.text(true, 10.5, 0.35, left, y, "Contents");
    c.text(
        false,
        11.5,
        0.05,
        value_x,
        y,
        &format!("{} item{} · {pages} pages · index on page 2", counts.len(), if counts.len() == 1 { "" } else { "s" }),
    );
    y -= 20.0;
    c.text(true, 10.5, 0.35, left, y, "Submitted by");
    let by = match clean(&p.submitted_by, MAX_FIELD) {
        s if s.is_empty() => DEFAULT_SUBMITTED_BY.to_string(),
        s => s,
    };
    // Name, address and phone: wrapped rather than cut, at most three lines.
    let lines: Vec<String> = by
        .split('·')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .flat_map(|part| wrap_with(part, 11.0, right - value_x, |s, size| Std14::Helvetica.text_width(s, size)))
        .collect();
    for (i, line) in lines.iter().take(3).enumerate() {
        c.fitted((false, 11.0, 0.05), value_x, y - 14.0 * i as f64, line, right - value_x);
    }
    // The reviewer's box: empty, for the engineer's or architect's stamp.
    let (box_w, box_h) = (288.0, 170.0);
    let (bx, by_) = (right - box_w, MARGIN + 30.0);
    c.shapes.push_str(&format!("0.8 w {} {} {} {} re S\n", num(bx), num(by_), num(box_w), num(box_h)));
    c.text(true, 9.0, 0.35, bx + 8.0, by_ + box_h - 14.0, "REVIEWER'S STAMP");
    c.text(false, 8.5, 0.45, left, by_ + 52.0, "Submitted for review and approval in accordance");
    c.text(false, 8.5, 0.45, left, by_ + 40.0, "with the contract documents.");
    c.rule(left, left + 190.0, by_ + 12.0, 0.5);
    c.text(false, 8.0, 0.45, left, by_, "Bold Mechanical & Controls Ent. — signature / date");
    c.page(&draw_logo)
}

/// The index: one row per item with its page range, [`INDEX_ROWS`] to a page. `front` is how
/// many pages (cover and index) come before the first item.
fn index_page_set(titles: &[String], counts: &[usize], front: usize) -> Vec<(f64, f64, Dict, Vec<u8>)> {
    let (w, h) = PAGE;
    let (left, right) = (MARGIN, w - MARGIN);
    let mut start = front + 1;
    let mut rows: Vec<(usize, &str, String)> = Vec::with_capacity(titles.len());
    for (i, (title, count)) in titles.iter().zip(counts).enumerate() {
        let end = start + count.saturating_sub(1);
        rows.push((i + 1, title.as_str(), if end > start { format!("{start}–{end}") } else { start.to_string() }));
        start = end + 1;
    }
    let chunks: Vec<&[(usize, &str, String)]> = if rows.is_empty() { vec![&[][..]] } else { rows.chunks(INDEX_ROWS).collect() };
    let total = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(n, chunk)| {
            let mut c = Canvas::default();
            let mut y = h - MARGIN - 20.0;
            let title = if total > 1 { format!("INDEX ({} of {total})", n + 1) } else { "INDEX".to_string() };
            c.text(true, 20.0, 0.1, left, y, &title);
            y -= 26.0;
            c.text(true, 9.5, 0.35, left, y, "No.");
            c.text(true, 9.5, 0.35, left + 40.0, y, "Item");
            c.right(true, 9.5, 0.35, right, y, "Pages");
            y -= 7.0;
            c.rule(left, right, y, 0.8);
            y -= 15.0;
            for (no, title, pages) in chunk {
                c.text(false, 10.5, 0.05, left, y, &no.to_string());
                c.fitted((false, 10.5, 0.05), left + 40.0, y, title, right - left - 40.0 - 70.0);
                c.right(false, 10.5, 0.05, right, y, pages);
                y -= 7.0;
                c.shapes.push_str("0.85 G\n");
                c.rule(left, right, y, 0.4);
                c.shapes.push_str("0.2 G\n");
                y -= 12.0;
            }
            c.page("")
        })
        .collect()
}
