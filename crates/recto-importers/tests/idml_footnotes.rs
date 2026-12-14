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
