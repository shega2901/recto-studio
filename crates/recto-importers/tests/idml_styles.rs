//! Paragraph styles as InDesign writes them: built-in names without their prefix in `BasedOn`,
//! Auto leading as a percentage, justified variants, grid alignment, font style and tracking.
//!
//! The package built here is small and written the way InDesign writes IDML. `layout-cases.idml`
//! is a real InDesign 21.4 document with the styles of two Russian-language books.

use recto_core::model::types::{ParagraphStyle, StoryParagraph, TextElement};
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

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Styles xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <RootParagraphStyleGroup>
    <ParagraphStyle Self="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[No paragraph style]" PointSize="12"
      Leading="Auto" AutoLeading="120" GridAlignment="None" FontStyle="Regular" Tracking="0"
      Hyphenation="true" AppliedLanguage="$ID/Russian">
      <Properties><AppliedFont type="string">Minion Pro</AppliedFont></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/$ID/NormalParagraphStyle" Name="$ID/NormalParagraphStyle">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedFont type="string">Arial</AppliedFont></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Text" Name="Text" AutoLeading="130" Justification="LeftJustified">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedFont type="string">Arial</AppliedFont></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Story" Name="Story" Hyphenation="false" FontStyle="Bold" PointSize="18" Justification="CenterAlign" Tracking="50">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedFont type="string">Arial</AppliedFont></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Subtitle" Name="Subtitle" FontStyle="Bold Italic" PointSize="13">
      <Properties><BasedOn type="string">ParagraphStyle/Story</BasedOn></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Epigraph source " Name="Epigraph source " FontStyle="Italic" PointSize="10">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedFont type="string">Arial</AppliedFont></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Hebrew" Name="Text Hebrew" Justification="RightJustified">
      <Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn><AppliedLanguage type="string">$ID/Hebrew</AppliedLanguage></Properties>
    </ParagraphStyle>
    <ParagraphStyle Self="ParagraphStyle/Gridded" Name="Gridded" GridAlignment="AlignBaseline" Leading="14">
      <Properties><BasedOn type="string">ParagraphStyle/Text</BasedOn></Properties>
    </ParagraphStyle>
  </RootParagraphStyleGroup>
</idPkg:Styles>"#;

const SPREAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<idPkg:Spread xmlns:idPkg="http://ns.adobe.com/AdobeInDesign/idml/1.0/packaging">
  <Spread Self="one">
    <Page Self="page" GeometricBounds="0 0 623.62 453.54" ItemTransform="1 0 0 1 0 -311.81"/>
    <TextFrame Self="chapter" ParentStory="chapter-story" ItemTransform="1 0 0 1 0 -311.81"
      GeometricBounds="60 40 560 400"/>
  </Spread>
</idPkg:Spread>"#;

fn range(style: &str, text: &str, local: &str) -> String {
    format!(
        r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/{style}"{local}><CharacterStyleRange><Content>{text}</Content><Br/></CharacterStyleRange></ParagraphStyleRange>"#
    )
}

/// The last paragraph of a story: InDesign writes no <Br/> after it.
fn last_range(style: &str, text: &str) -> String {
    range(style, text, "").replace("<Br/>", "")
}

fn book(story: &str) -> Vec<u8> {
    build_zip(&[
        (
            "designmap.xml",
            r#"<Document><idPkg:Spread src="Spreads/Spread_one.xml"/></Document>"#.into(),
        ),
        ("Resources/Styles.xml", STYLES.into()),
        ("Spreads/Spread_one.xml", SPREAD.into()),
        (
            "Stories/Story_chapter-story.xml",
            format!(r#"<Story Self="chapter-story">{story}</Story>"#),
        ),
    ])
}

fn default_book() -> Vec<u8> {
    book(
        &(range("Story", "Heading", "")
            + &range("Epigraph source ", "(Exodus 21:24)", "")
            + &last_range("Text", "Body")),
    )
}

fn style<'a>(
    project: &'a recto_core::model::types::ProjectState,
    name: &str,
) -> &'a ParagraphStyle {
    project
        .paragraph_styles
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no paragraph style named {name:?}"))
}

fn text_frames(project: &recto_core::model::types::ProjectState) -> Vec<&TextElement> {
    project
        .spreads
        .iter()
        .flat_map(|spread| spread.elements.iter())
        .filter_map(|element| match element {
            recto_core::model::types::CanvasElement::Text(text) => Some(&**text),
            _ => None,
        })
        .collect()
}

#[test]
fn inherits_from_the_root_style_that_based_on_names_without_its_prefix() {
    let project = parse_idml_package(&default_book()).unwrap();
    let text = style(&project, "Text");
    // Self is "ParagraphStyle/$ID/[No paragraph style]", BasedOn says "$ID/[No paragraph style]".
    assert_eq!(text.font_size_pt, 12.0);
    assert_eq!(text.font_family, "Arial");
    assert_eq!(text.alignment, "justify");
}

#[test]
fn keeps_every_justified_variant_justified() {
    let project = parse_idml_package(&default_book()).unwrap();
    // "RightJustified" is justified text with its last line set right, not right-aligned text.
    assert_eq!(style(&project, "Text Hebrew").alignment, "justify");
    assert_eq!(style(&project, "Text").alignment, "justify");
    assert_eq!(style(&project, "Story").alignment, "center");
}

#[test]
fn reads_auto_leading_as_the_percentage_indesign_uses() {
    let project = parse_idml_package(&default_book()).unwrap();
    // Leading="Auto" is a percentage of the type size: 120 unless the style says otherwise.
    assert_eq!(style(&project, "Story").line_height, 1.2);
    assert_eq!(style(&project, "Text").line_height, 1.3);
    // A fixed leading wins: 14 pt on a 12 pt style.
    assert_eq!(style(&project, "Gridded").line_height, 1.17);
}

#[test]
fn snaps_to_the_baseline_grid_only_the_styles_set_to_align_to_it() {
    let project = parse_idml_package(&default_book()).unwrap();
    assert!(style(&project, "Gridded").snap_to_baseline);
    for name in ["Text", "Story", "Subtitle", "Text Hebrew"] {
        assert!(
            !style(&project, name).snap_to_baseline,
            "{name} must not snap"
        );
    }
}

#[test]
fn carries_the_font_style_and_tracking_of_a_paragraph_style() {
    let project = parse_idml_package(&default_book()).unwrap();
    let story = style(&project, "Story");
    assert_eq!(story.bold, Some(true));
    assert_eq!(story.italic, None);
    // Tracking is in thousandths of an em: 50 on 18 pt is 0.9 pt.
    assert_eq!(story.letter_spacing_pt, 0.9);
    let subtitle = style(&project, "Subtitle");
    assert_eq!((subtitle.bold, subtitle.italic), (Some(true), Some(true)));
    // Size is the style's own; alignment and font are inherited from the style it is based on.
    assert_eq!(subtitle.font_size_pt, 13.0);
    assert_eq!(subtitle.alignment, "center");
    assert_eq!(subtitle.font_family, "Arial");
    assert_eq!(style(&project, "Text").bold, None);
}

#[test]
fn imports_basic_paragraph_as_a_style_the_text_using_it_keeps() {
    let story = last_range("$ID/NormalParagraphStyle", "Imprint");
    let project = parse_idml_package(&book(&story)).unwrap();
    let basic = style(&project, "[Basic Paragraph]");
    assert_eq!(basic.font_family, "Arial");
    let frame = text_frames(&project)
        .into_iter()
        .find(|f| f.id == "idml-chapter")
        .unwrap();
    let paragraphs: &Vec<StoryParagraph> = &frame.story_content.as_ref().unwrap().paragraphs;
    assert_eq!(paragraphs[0].style_id.as_deref(), Some(basic.id.as_str()));
}

#[test]
fn finds_a_style_whose_name_ends_in_a_space() {
    let project = parse_idml_package(&default_book()).unwrap();
    let source = style(&project, "Epigraph source");
    let frame = text_frames(&project)
        .into_iter()
        .find(|f| f.id == "idml-chapter")
        .unwrap();
    let paragraphs = &frame.story_content.as_ref().unwrap().paragraphs;
    // InDesign writes the trailing space in Self and in every reference to it.
    assert_eq!(paragraphs[1].style_id.as_deref(), Some(source.id.as_str()));
    assert_eq!(source.italic, Some(true));
}

#[test]
fn the_real_indesign_document_imports_with_the_styles_of_its_books() {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/idml/layout-cases.idml"
    ))
    .unwrap();
    let project = parse_idml_package(&bytes).unwrap();
    let text = style(&project, "Text");
    assert_eq!(
        (text.font_size_pt, text.alignment.as_str(), text.line_height),
        (12.0, "justify", 1.3)
    );
    assert_eq!(text.font_family, "Arial");
    assert!(
        !text.snap_to_baseline,
        "Text does not align to the grid in this document"
    );
    let basic = style(&project, "[Basic Paragraph]");
    assert_eq!(basic.font_family, "Arial");
}

#[test]
fn the_paragraph_ending_br_is_not_an_empty_paragraph() {
    let project = parse_idml_package(&default_book()).unwrap();
    let frame = text_frames(&project)
        .into_iter()
        .find(|f| f.id == "idml-chapter")
        .unwrap();
    let paragraphs = &frame.story_content.as_ref().unwrap().paragraphs;
    // InDesign closes every paragraph with a <Br/>; it must not add a blank paragraph after each.
    let texts: Vec<String> = paragraphs
        .iter()
        .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect();
    assert_eq!(texts, ["Heading", "(Exodus 21:24)", "Body"]);
}

#[test]
fn a_br_inside_a_paragraph_stays_a_break_of_that_paragraph() {
    let story = r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/Text"><CharacterStyleRange><Content>First line</Content><Br/><Content>Second line</Content></CharacterStyleRange></ParagraphStyleRange>"#
        .to_string()
        + &last_range("Text", "Next paragraph");
    let project = parse_idml_package(&book(&story)).unwrap();
    let frame = text_frames(&project)
        .into_iter()
        .find(|f| f.id == "idml-chapter")
        .unwrap();
    let paragraphs = &frame.story_content.as_ref().unwrap().paragraphs;
    // The first paragraph holds two lines (a forced break splits it in the story), the second follows.
    let texts: Vec<String> = paragraphs
        .iter()
        .map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect();
    assert_eq!(texts, ["First line", "Second line", "Next paragraph"]);
}

#[test]
fn reads_the_current_page_number_marker_as_a_page_token() {
    let story = last_range("Text", "Running head <?ACE 18?>");
    let project = parse_idml_package(&book(&story)).unwrap();
    let frame = text_frames(&project)
        .into_iter()
        .find(|f| f.id == "idml-chapter")
        .unwrap();
    // "Current Page Number" is a processing instruction in the story; other markers carry no text.
    assert_eq!(frame.text.trim(), "Running head {{page}}");
}

#[test]
fn carries_the_language_and_hyphenation_of_a_paragraph_style() {
    let project = parse_idml_package(&default_book()).unwrap();
    // Both are inherited from the root style: Russian, hyphenation on.
    let text = style(&project, "Text");
    assert_eq!(text.language.as_deref(), Some("ru"));
    assert_eq!(text.hyphenate, Some(true));
    // A style may switch hyphenation off, and set its own language (here as a property child).
    assert_eq!(style(&project, "Story").hyphenate, Some(false));
    assert_eq!(
        style(&project, "Text Hebrew").language.as_deref(),
        Some("he")
    );
}

#[test]
fn the_real_document_is_set_in_russian_with_hyphenation() {
    let bytes = include_bytes!("fixtures/idml/layout-cases.idml");
    let project = parse_idml_package(bytes).unwrap();
    let text = style(&project, "Text");
    assert_eq!(text.language.as_deref(), Some("ru"));
    assert_eq!(text.hyphenate, Some(true));
}
