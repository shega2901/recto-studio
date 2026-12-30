//! Footnotes as InDesign writes them: the note's own paragraphs are nested inside the paragraph
//! that refers to it, and its number is a marker at the start of the note.
//!
//! The packages built here are small and written the way InDesign 21.4 writes IDML.

use recto_core::model::types::{CanvasElement, ProjectState, TextElement};
use recto_importers::parse_idml_package;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn build_zip(entries: &[(String, String)]) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        for (name, text) in entries {
            zip.start_file(name.as_str(), SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }
    cursor.into_inner()
}

/// A paragraph that refers to a footnote between two runs of text.
fn with_footnote(before: &str, note: &str, after: &str) -> String {
    format!(
        r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/Text">
  <CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]">
    <Content>{before}</Content>
  </CharacterStyleRange>
  <CharacterStyleRange AppliedCharacterStyle="CharacterStyle/footnote reference">
    <Footnote>
      <ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/Footnote">
        <CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]">
          <Content><?ACE 4?> {note}</Content>
        </CharacterStyleRange>
      </ParagraphStyleRange>
    </Footnote>
  </CharacterStyleRange>
  <CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]">
    <Content>{after}</Content>
  </CharacterStyleRange>
</ParagraphStyleRange>"#
    )
}

/// One page with a frame per story, stacked from the top in the order given.
fn book(stories: &[(&str, String)]) -> Vec<u8> {
    book_with(stories, &[])
}

fn book_with(stories: &[(&str, String)], resources: &[(&str, &str)]) -> Vec<u8> {
    let frames: String = stories
        .iter()
        .enumerate()
        .map(|(i, (id, _))| {
            let top = 60 + i * 200;
            format!(
                r#"<TextFrame Self="frame-{id}" ParentStory="{id}" ItemTransform="1 0 0 1 0 -311.81"
      GeometricBounds="{top} 40 {} 400"/>"#,
                top + 150
            )
        })
        .collect();
    let spread = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">
    <Page Self="page" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81"/>
    {frames}
  </Spread>
</idPkg:Spread>"#
    );
    let mut entries = vec![
        (
            "designmap.xml".to_string(),
            r#"<Document><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#.to_string(),
        ),
        ("Spreads/Spread_one.xml".to_string(), spread),
    ];
    for (name, text) in resources {
        entries.push((name.to_string(), text.to_string()));
    }
    for (id, body) in stories {
        entries.push((
            format!("Stories/Story_{id}.xml"),
            format!(r#"<Story Self="{id}">{body}</Story>"#),
        ));
    }
    build_zip(&entries)
}

fn frame<'a>(project: &'a ProjectState, id: &str) -> &'a TextElement {
    project
        .spreads
        .iter()
        .flat_map(|spread| spread.elements.iter())
        .find_map(|element| match element {
            CanvasElement::Text(text) if text.id.ends_with(id) => Some(&**text),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text frame for {id:?}"))
}

#[test]
fn keeps_the_note_text_out_of_the_paragraph() {
    let project = parse_idml_package(&book(&[(
        "body",
        with_footnote("Coffee", "a note", " is not coffee yet."),
    )]))
    .unwrap();
    let body = frame(&project, "body");
    let content = body.story_content.as_ref().unwrap();
    // Before, the note was read three times: twice inside the paragraph and once as a
    // paragraph of its own.
    assert_eq!(content.paragraphs.len(), 1);
    assert_eq!(body.text, "Coffee1 is not coffee yet.");
    assert!(!body.text.contains("a note"));
}

#[test]
fn imports_the_footnote_as_a_note_of_the_document() {
    let project = parse_idml_package(&book(&[(
        "body",
        with_footnote("Кофе", "примечание", " – это ещё не кофе."),
    )]))
    .unwrap();
    let body = frame(&project, "body");
    let notes = &project.settings.footnotes;
    assert_eq!(notes.len(), 1);
    // The <?ACE 4?> number marker and the space after it are not part of the note.
    assert_eq!(notes[0].text, "примечание");
    assert_eq!(notes[0].number, 1);
    assert_eq!(notes[0].kind.as_deref(), Some("footnote"));
    assert_eq!(notes[0].element_id.as_deref(), Some(body.id.as_str()));
    assert_eq!(notes[0].page_id.as_deref(), Some(body.page_id.as_str()));

    let reference = body
        .story_content
        .as_ref()
        .unwrap()
        .paragraphs
        .iter()
        .flat_map(|p| &p.runs)
        .find(|run| run.note_id.is_some())
        .expect("a reference run");
    assert_eq!(reference.note_id.as_deref(), Some(notes[0].id.as_str()));
    assert_eq!(reference.text, "1");
}

#[test]
fn numbers_notes_in_page_order_whatever_the_story_names() {
    // The story at the top of the page is "z" and comes last by name.
    let project = parse_idml_package(&book(&[
        ("z", with_footnote("Top", "first", ".")),
        ("a", with_footnote("Bottom", "second", ".")),
    ]))
    .unwrap();
    let notes = &project.settings.footnotes;
    let texts: Vec<(u32, &str)> = notes.iter().map(|n| (n.number, n.text.as_str())).collect();
    assert_eq!(texts, [(1, "first"), (2, "second")]);
    assert_eq!(frame(&project, "z").text, "Top1.");
    assert_eq!(frame(&project, "a").text, "Bottom2.");
}

#[test]
fn leaves_editorial_notes_out() {
    let story = r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/Text">
  <CharacterStyleRange><Content>Visible</Content></CharacterStyleRange>
  <CharacterStyleRange><Note><ParagraphStyleRange><CharacterStyleRange>
    <Content>check this</Content>
  </CharacterStyleRange></ParagraphStyleRange></Note></CharacterStyleRange>
  <CharacterStyleRange><Content> text.</Content></CharacterStyleRange>
</ParagraphStyleRange>"#;
    let project = parse_idml_package(&book(&[("body", story.to_string())])).unwrap();
    assert_eq!(frame(&project, "body").text, "Visible text.");
    assert!(project.settings.footnotes.is_empty());
}

#[test]
fn takes_the_note_style_and_rule_from_the_footnote_options() {
    let styles = r#"<idPkg:Styles xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <RootParagraphStyleGroup>
    <ParagraphStyle Self="ParagraphStyle/Footnote" Name="Footnote" PointSize="9">
      <Properties><AppliedFont type="string">Arial</AppliedFont></Properties>
    </ParagraphStyle>
  </RootParagraphStyleGroup>
</idPkg:Styles>"#;
    let preferences = r#"<idPkg:Preferences xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <FootnoteOption FootnoteTextStyle="ParagraphStyle/Footnote" RuleOn="true"
    RuleLineWeight="0.75" RuleWidth="141.73228346456693"/>
</idPkg:Preferences>"#;
    let project = parse_idml_package(&book_with(
        &[("body", with_footnote("Coffee", "a note", "."))],
        &[
            ("Resources/Styles.xml", styles),
            ("Resources/Preferences.xml", preferences),
        ],
    ))
    .unwrap();
    let settings = project.settings.footnote_settings.as_ref().unwrap();
    assert_eq!(settings.font_family.as_deref(), Some("Arial"));
    assert_eq!(settings.font_size_pt, Some(9.0));
    // 141.73 pt is 50 mm.
    assert_eq!(settings.separator_rule_width_mm, Some(50.0));
    assert_eq!(settings.separator_rule_thickness_pt, Some(0.75));
}

#[test]
fn turns_the_rule_off_when_indesign_has_none() {
    let preferences = r#"<idPkg:Preferences xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <FootnoteOption RuleOn="false" RuleLineWeight="1" RuleWidth="72"/>
</idPkg:Preferences>"#;
    let project = parse_idml_package(&book_with(
        &[("body", with_footnote("Coffee", "a note", "."))],
        &[("Resources/Preferences.xml", preferences)],
    ))
    .unwrap();
    let settings = project.settings.footnote_settings.as_ref().unwrap();
    assert_eq!(settings.separator_rule_width_mm, Some(0.0));
}

/// A book's text usually runs through linked frames: the note must survive the distribution.
/// Everything fits in the first frame, so the result does not depend on fonts.
#[test]
fn keeps_the_note_of_a_linked_story() {
    let spread = r#"<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">
    <Page Self="page" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81"/>
    <TextFrame Self="first" ParentStory="body" PreviousTextFrame="n" NextTextFrame="second"
      ItemTransform="1 0 0 1 0 -311.81" GeometricBounds="60 40 300 400"/>
    <TextFrame Self="second" ParentStory="body" PreviousTextFrame="first" NextTextFrame="n"
      ItemTransform="1 0 0 1 0 -311.81" GeometricBounds="320 40 560 400"/>
  </Spread>
</idPkg:Spread>"#;
    let project = parse_idml_package(&build_zip(&[
        (
            "designmap.xml".to_string(),
            r#"<Document><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#.to_string(),
        ),
        ("Spreads/Spread_one.xml".to_string(), spread.to_string()),
        (
            "Stories/Story_body.xml".to_string(),
            format!(
                r#"<Story Self="body">{}</Story>"#,
                with_footnote("Coffee", "a note", ".")
            ),
        ),
    ]))
    .unwrap();
    let first = frame(&project, "first");
    let notes = &project.settings.footnotes;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].element_id.as_deref(), Some(first.id.as_str()));
    assert_eq!(first.text, "Coffee1.");
}

#[test]
fn idml_export_warns_that_footnotes_are_not_written() {
    let project =
        parse_idml_package(&book(&[("body", with_footnote("Coffee", "a note", "."))])).unwrap();
    assert!(recto_export::idml_export::idml_review(&project)
        .iter()
        .any(|warning| warning.starts_with("1 footnote(s) not written")));
}
