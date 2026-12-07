//! BMCE submittal packages: a cover sheet and an index come before the items, each item gets a
//! bookmark at its first page, every page carries the numbered footer, and the project and
//! submittal numbers are saved where the review stamps read them.

use std::sync::Arc;

use pdfcraft_engine::{REVIEW_PROJECT_KEY, REVIEW_SUBMITTAL_KEY, Session, Submittal, SubmittalItem};

fn item(session: &Session, title: &str, pages: usize) -> SubmittalItem {
    let text = (1..=pages).map(|p| format!("{title} sheet {p}")).collect::<Vec<_>>().join("\u{c}");
    SubmittalItem { title: title.to_string(), bytes: session.create_from_text(title, &text).expect("item") }
}

fn page_text(session: &Session, id: pdfcraft_engine::DocId, page: usize) -> String {
    let doc = session.get(id).expect("open");
    doc.text_lines(page).into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_package_puts_cover_and_index_first_and_numbers_every_page() {
    let mut session = Session::new();
    // A small page (a label or a photo) sits between letter pages.
    let small = SubmittalItem { title: "Nameplate photo".into(), bytes: session.create_blank(200.0, 300.0, 1).expect("small") };
    let items = [item(&session, "Rooftop unit cut sheet", 2), small, item(&session, "Adapter curb drawing", 1)];
    let item_pages: usize = items.iter().map(|i| session.page_count_of("i.pdf", &i.bytes).expect("count")).sum();
    let package = Submittal {
        project_name: "Sephora Greenvale".into(),
        project_no: "24-117".into(),
        submittal_no: "SUB-030".into(),
        revision: "0".into(),
        spec_section: "23 74 13".into(),
        ..Submittal::default()
    };
    let bytes = session.build_submittal(&package, &items).expect("builds");
    let total = session.page_count_of("p.pdf", &bytes).expect("count");
    assert!(total > item_pages, "the cover and index come on top of the items");

    let id = session.open("package.pdf", None, Arc::new(bytes.to_vec()), None).expect("opens");
    let cover = page_text(&session, id, 0);
    assert!(cover.contains("Sephora Greenvale") && cover.contains("SUB-030"), "cover names the project and submittal: {cover}");
    let index = page_text(&session, id, 1);
    assert!(index.contains("Rooftop unit cut sheet") && index.contains("Adapter curb drawing"), "index lists the items: {index}");
    for page in 0..total {
        let text = page_text(&session, id, page);
        assert!(text.contains(&format!("of {total}")) && text.contains("SUB-030"), "page {} has the footer: {text}", page + 1);
    }
    let last = page_text(&session, id, total - 1);
    assert!(last.contains("Adapter curb drawing sheet 1"), "the items keep their order");
    assert!(last.contains(&format!("Page {total} of {total}")), "numbering carries on past the small page: {last}");
    let narrow = page_text(&session, id, total - 2);
    assert!(narrow.contains("SUB-030") && !narrow.contains("Bold Mechanical"), "a narrow page keeps only the number: {narrow}");

    let tree = session.outline_tree(id, &[]).expect("editable").expect("outline");
    let titles: Vec<&str> = tree.nodes.iter().map(|n| n.title.as_str()).collect();
    let rtu = tree.nodes.iter().find(|n| n.title == "Rooftop unit cut sheet").expect("item bookmark");
    let curb = tree.nodes.iter().find(|n| n.title == "Adapter curb drawing").expect("item bookmark");
    assert!(rtu.page < curb.page && rtu.page > Some(0), "bookmarks go to each item's first page: {titles:?}");

    let doc = session.get(id).expect("open");
    assert_eq!(doc.info_value(REVIEW_PROJECT_KEY).as_deref(), Some("24-117"));
    assert_eq!(doc.info_value(REVIEW_SUBMITTAL_KEY).as_deref(), Some("SUB-030"));
}

#[test]
fn a_package_needs_items() {
    let mut session = Session::new();
    assert!(session.build_submittal(&Submittal::default(), &[]).is_err());
}
