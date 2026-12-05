//! The parent (master) pages of an imported InDesign document reach the PDF.
//!
//! A facing-page document whose parent has a black bar on each of its two pages. The bars are
//! shapes, so the check does not depend on installed fonts: each page of the PDF has ink where
//! its parent's bar is, and has none when the spread has no parent.

use recto_core::model::types::ProjectState;
use recto_export::{export_document_to_pdf_bytes, render_pdf_page_png, PdfExportOptions};
use recto_importers::parse_idml_package;
use recto_layout::fonts::FontManager;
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

/// Two 200 x 300 pt pages side by side; InDesign's spread origin is the middle of the pair
/// vertically, so the pages run from y = -150 to 150 and the left one from x = -200 to 0.
fn pages(applied_master: &str) -> String {
    format!(
        r#"<Page Self="left" GeometricBounds="0 0 300 200" ItemTransform="1 0 0 1 -200 -150"{applied_master}/>
    <Page Self="right" GeometricBounds="0 0 300 200" ItemTransform="1 0 0 1 0 -150"{applied_master}/>"#
    )
}

fn package() -> Vec<u8> {
    let master = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:MasterSpread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <MasterSpread Self="parent" Name="A-Parent" NamePrefix="A" BaseName="Parent">
    {}
    <Rectangle Self="bar-left" FillColor="Color/Ink" GeometricBounds="-100 -180 -60 -20" ItemTransform="1 0 0 1 0 0"/>
    <Rectangle Self="bar-right" FillColor="Color/Ink" GeometricBounds="-100 20 -60 180" ItemTransform="1 0 0 1 0 0"/>
  </MasterSpread>
</idPkg:MasterSpread>"#,
        pages("")
    );
    let spread = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">
    {}
  </Spread>
</idPkg:Spread>"#,
        pages(r#" AppliedMaster="parent""#)
    );
    let graphic = r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Graphic xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Color Self="Color/Ink" Model="Process" Space="CMYK" ColorValue="0 0 0 100"/>
</idPkg:Graphic>"#;
    build_zip(&[
        (
            "designmap.xml",
            r#"<Document xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging"><idPkg:Graphic src="Resources/Graphic.xml"/><idPkg:MasterSpread src="MasterSpreads/MasterSpread_parent.xml"/><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#.into(),
        ),
        ("Resources/Graphic.xml", graphic.into()),
        ("MasterSpreads/MasterSpread_parent.xml", master),
        ("Spreads/Spread_one.xml", spread),
    ])
}

fn ink(project: &ProjectState, page_index: usize) -> usize {
    let pdf =
        export_document_to_pdf_bytes(project, &PdfExportOptions::default(), &FontManager::new())
            .unwrap()
            .bytes;
    let png = render_pdf_page_png(pdf, page_index, 1.0).unwrap();
    let image = image::load_from_memory(&png).unwrap().to_luma8();
    image.pixels().filter(|p| p.0[0] < 128).count()
}

#[test]
fn the_parent_of_each_facing_page_is_in_the_pdf() {
    let project = parse_idml_package(&package()).unwrap();
    assert_eq!(project.spreads[0].pages.len(), 2, "a facing pair");
    assert_eq!(
        project.spreads[0].master_spread_id.as_deref(),
        Some("parent")
    );

    let mut without_parent = project.clone();
    without_parent.spreads[0].master_spread_id = None;

    for page_index in [0, 1] {
        // A 160 x 40 pt bar on a 200 x 300 pt page, about 6400 pt^2 at 1 pixel per point.
        let with = ink(&project, page_index);
        assert!(
            with > 3000,
            "page {} has no parent bar in the PDF ({with} dark pixels)",
            page_index + 1
        );
        assert_eq!(
            ink(&without_parent, page_index),
            0,
            "page {}",
            page_index + 1
        );
    }
}
