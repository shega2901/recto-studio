//! The parent (master) of a page. InDesign writes it on each `<Page>` (`AppliedMaster`), not on
//! the spread, so a spread has to take it from its pages.
//!
//! `layout-cases.idml` is a real InDesign 21.4 document (10 pages); every page uses "B-Parent".

use recto_core::model::types::CanvasElement;
use recto_importers::parse_idml_package;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn build_zip(entries: &[(&str, String)]) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        for (name, text) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

fn package(pages: &str) -> Vec<u8> {
    let master = r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:MasterSpread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <MasterSpread Self="m1" Name="B-Parent" NamePrefix="B" BaseName="Parent">
    <Page Self="mp" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81"/>
  </MasterSpread>
</idPkg:MasterSpread>"#;
    let spread = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">{pages}</Spread>
</idPkg:Spread>"#
    );
    build_zip(&[
        (
            "designmap.xml",
            r#"<Document><idPkg:MasterSpread src="MasterSpreads/MasterSpread_m1.xml"/><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#.into(),
        ),
        ("MasterSpreads/MasterSpread_m1.xml", master.into()),
        ("Spreads/Spread_one.xml", spread),
    ])
}

#[test]
fn spread_takes_the_parent_from_its_page() {
    let bytes = package(
        r#"<Page Self="p" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81" AppliedMaster="m1"/>"#,
    );
    let project = parse_idml_package(&bytes).unwrap();
    assert_eq!(project.master_spreads.len(), 1);
    assert_eq!(project.spreads[0].master_spread_id.as_deref(), Some("m1"));
}

#[test]
fn a_page_without_a_parent_stays_without_one() {
    // "n" is InDesign's "None".
    let bytes = package(
        r#"<Page Self="p" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81" AppliedMaster="n"/>"#,
    );
    let project = parse_idml_package(&bytes).unwrap();
    assert_eq!(project.spreads[0].master_spread_id, None);
}

#[test]
fn every_spread_of_the_real_document_has_its_parent() {
    let bytes = include_bytes!("fixtures/idml/layout-cases.idml");
    let project = parse_idml_package(bytes).unwrap();
    assert_eq!(project.spreads.len(), 6);
    for spread in &project.spreads {
        assert_eq!(
            spread.master_spread_id.as_deref(),
            Some("u125"),
            "{}",
            spread.id
        );
    }
    let parent = project
        .master_spreads
        .iter()
        .find(|m| m.id == "u125")
        .expect("B-Parent is imported");
    assert!(
        parent
            .elements
            .iter()
            .any(|e| matches!(e, CanvasElement::Text(_))),
        "the parent carries the running head and the folio"
    );
}
