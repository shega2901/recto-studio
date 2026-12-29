//! The language and hyphenation a paragraph is composed with come from its InDesign style.
//!
//! `layout-cases.idml` is a real InDesign 21.4 document with Russian, Ukrainian and Hebrew styles.

use recto_core::model::types::{CanvasElement, ParagraphStyle, ProjectState};
use recto_importers::parse_idml_package;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const STYLES: &str = r#"<idPkg:Styles xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <RootParagraphStyleGroup>
    <ParagraphStyle Self="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[No paragraph style]"
      Hyphenation="true" AppliedLanguage="$ID/English: UK"/>
    <ParagraphStyle Self="ParagraphStyle/Russian" Name="Russian">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedLanguage type="string">$ID/Russian</AppliedLanguage></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Child" Name="Child" Hyphenation="false">
      <Properties><BasedOn type="string">ParagraphStyle/Russian</BasedOn></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Polish" Name="Polish" AppliedLanguage="$ID/Polish">
      <Properties><BasedOn type="string">ParagraphStyle/Russian</BasedOn></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/None" Name="None" AppliedLanguage="[No Language]"/>
  </RootParagraphStyleGroup>
</idPkg:Styles>"#;

const STORY: &str = r#"<Story Self="body">
  <ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/Russian" Hyphenation="false">
    <CharacterStyleRange><Content>Text</Content></CharacterStyleRange>
  </ParagraphStyleRange>
</Story>"#;

const SPREAD: &str = r#"<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">
    <Page Self="page" GeometricBounds="0 0 623.62 453.54"/>
    <TextFrame Self="frame" ParentStory="body" GeometricBounds="60 40 300 400"/>
  </Spread>
</idPkg:Spread>"#;

fn package() -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        for (name, text) in [
            (
                "designmap.xml",
                r#"<Document><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#,
            ),
            ("Resources/Styles.xml", STYLES),
            ("Spreads/Spread_one.xml", SPREAD),
            ("Stories/Story_body.xml", STORY),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

fn style<'a>(project: &'a ProjectState, name: &str) -> &'a ParagraphStyle {
    project
        .paragraph_styles
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no style {name}"))
}

fn language_of(project: &ProjectState, name: &str) -> (Option<String>, Option<bool>) {
    let style = style(project, name);
    (style.language.clone(), style.hyphenate)
}

#[test]
fn styles_carry_and_inherit_language_and_hyphenation() {
    let project = parse_idml_package(&package()).unwrap();
    let is = |name: &str, language: &str, hyphenate: bool| {
        assert_eq!(
            language_of(&project, name),
            (Some(language.to_owned()), Some(hyphenate)),
            "{name}"
        );
    };
    is("Russian", "ru", true);
    is("Child", "ru", false);
    // No patterns for it: must not fall back to the parent's or to English.
    is("Polish", "und", true);
    assert_eq!(style(&project, "None").language.as_deref(), Some("zxx"));
}

#[test]
fn a_paragraph_can_switch_its_styles_hyphenation_off() {
    let project = parse_idml_package(&package()).unwrap();
    let frame = project
        .spreads
        .iter()
        .flat_map(|s| &s.elements)
        .find_map(|e| match e {
            CanvasElement::Text(t) => Some(t),
            _ => None,
        })
        .unwrap();
    let paragraph = &frame.story_content.as_ref().unwrap().paragraphs[0];
    let formatting = paragraph.formatting.as_ref().unwrap();
    assert_eq!(formatting["hyphenate"], false);
}

#[test]
fn the_real_document_is_set_in_russian_with_hyphenation() {
    let bytes = include_bytes!("fixtures/idml/layout-cases.idml");
    let project = parse_idml_package(bytes).unwrap();
    assert_eq!(
        language_of(&project, "Text"),
        (Some("ru".to_owned()), Some(true))
    );
}
