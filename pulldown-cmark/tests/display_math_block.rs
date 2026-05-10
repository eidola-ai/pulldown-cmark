//! Tests for the block-level `$$ .. $$` display math construct.
//!
//! Block-level display math mirrors the structure of a fenced code block: a
//! line whose only non-whitespace content is `$$` opens the construct, every
//! subsequent line (including blank lines) is content, and a matching
//! `$$`-only line (or EOF) closes it. The construct emits a single
//! `Event::DisplayMath`, identical to the inline path, so the existing
//! consumer surface is unchanged. Gated on `Options::ENABLE_MATH`.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

fn collect(input: &str, opts: Options) -> Vec<Event<'_>> {
    Parser::new_ext(input, opts).collect()
}

fn math_opts() -> Options {
    Options::ENABLE_MATH
}

/// Return the `(content, was_inside_paragraph)` for the first DisplayMath
/// event in `events`, asserting there is exactly one.
fn single_display_math<'a>(events: &'a [Event<'a>]) -> (&'a str, bool) {
    let mut found: Option<(&str, bool)> = None;
    let mut paragraph_depth = 0;
    for e in events {
        match e {
            Event::Start(Tag::Paragraph) => paragraph_depth += 1,
            Event::End(TagEnd::Paragraph) => paragraph_depth -= 1,
            Event::DisplayMath(c) => {
                assert!(found.is_none(), "expected a single DisplayMath event");
                found = Some((c.as_ref(), paragraph_depth > 0));
            }
            _ => {}
        }
    }
    found.expect("expected one DisplayMath event")
}

#[test]
fn simplest_block() {
    // `$$\nx\n$$` → block, content `x\n`.
    let events = collect("$$\nx\n$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(
        !inside_paragraph,
        "block math must not be wrapped in a paragraph: {:?}",
        events
    );
    assert_eq!(content, "x\n");
}

#[test]
fn empty_body() {
    // Opener and closer on adjacent lines.
    let events = collect("$$\n$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "");
}

#[test]
fn blank_line_inside_body_is_content() {
    // The key divergence from inline math: a blank line does *not* terminate.
    let events = collect("$$\nx\n\n$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n\n");
}

#[test]
fn multiple_lines_with_blank() {
    let events = collect("$$\nx\n\ny\n$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n\ny\n");
}

#[test]
fn unterminated_runs_to_eof() {
    // Mirrors unterminated fenced code: take the content as-is.
    let events = collect("$$\nx", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x");
}

#[test]
fn unterminated_runs_to_eof_with_trailing_newline() {
    let events = collect("$$\nx\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n");
}

#[test]
fn inline_on_one_line_still_inline() {
    // `$$x$$` on its own does NOT match the block opener (the line has
    // content beyond `$$`), so the existing inline path should fire.
    let events = collect("$$x$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(
        inside_paragraph,
        "inline display math should sit inside a paragraph: {:?}",
        events
    );
    assert_eq!(content, "x");
}

#[test]
fn inline_in_sentence_still_inline() {
    let events = collect("Hello $$x$$ world\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(inside_paragraph);
    assert_eq!(content, "x");
    // Surrounding text should still be present.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "Hello ")));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == " world")));
}

#[test]
fn inside_blockquote() {
    // `> $$\nx\n$$` → block math inside the blockquote, content `x\n`.
    let events = collect("> $$\n> x\n> $$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Start(Tag::BlockQuote(_)))));
}

#[test]
fn three_space_indent_opens_block() {
    // 0–3 spaces of indent on the opener are tolerated, mirroring fenced code.
    let events = collect("   $$\nx\n   $$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n");
}

#[test]
fn four_space_indent_is_indented_code_not_math() {
    // 4 spaces of indent should be an indented code block, not display math.
    let events = collect("    $$\n    x\n    $$\n", math_opts());
    assert!(
        !events.iter().any(|e| matches!(e, Event::DisplayMath(_))),
        "4-space indent must not open block math: {:?}",
        events
    );
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Start(Tag::CodeBlock(pulldown_cmark::CodeBlockKind::Indented))
    )));
}

#[test]
fn interrupts_paragraph_like_fenced_code() {
    // A paragraph followed immediately by `$$\n…\n$$` should break out of
    // the paragraph and open a block, mirroring how ```` ``` ```` interrupts.
    let events = collect("para\n$$\nx\n$$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(
        !inside_paragraph,
        "math block following a paragraph must not be inline: {:?}",
        events
    );
    assert_eq!(content, "x\n");
    // The preceding paragraph must still be present and closed.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "para")));
}

#[test]
fn closer_only_at_block_opener_position() {
    // A `$$` line followed by another `$$` line closes immediately; the
    // resulting two adjacent `$$` lines form one empty-body block, not two
    // empty blocks.
    let events = collect("$$\n$$\n$$\n$$\n", math_opts());
    let math_count = events
        .iter()
        .filter(|e| matches!(e, Event::DisplayMath(_)))
        .count();
    assert_eq!(math_count, 2, "two blocks expected: {:?}", events);
}

#[test]
fn disabled_without_math_flag() {
    // With ENABLE_MATH off, `$$` lines are plain text (paragraphs).
    let events = collect("$$\nx\n$$\n", Options::empty());
    assert!(
        !events.iter().any(|e| matches!(e, Event::DisplayMath(_))),
        "no math events expected without ENABLE_MATH: {:?}",
        events
    );
    // The content should appear as paragraph text.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Start(Tag::Paragraph))));
}

#[test]
fn closer_allows_trailing_whitespace() {
    let events = collect("$$\nx\n$$   \n", math_opts());
    let (content, _) = single_display_math(&events);
    assert_eq!(content, "x\n");
}

#[test]
fn opener_allows_trailing_whitespace() {
    let events = collect("$$   \nx\n$$\n", math_opts());
    let (content, _) = single_display_math(&events);
    assert_eq!(content, "x\n");
}

#[test]
fn inside_list_item() {
    // `- $$\n  x\n  $$` should produce a block math node inside the list
    // item, with content `x\n` after stripping the 2-space indent that
    // accompanies the list marker.
    let events = collect("- $$\n  x\n  $$\n", math_opts());
    let (content, inside_paragraph) = single_display_math(&events);
    assert!(!inside_paragraph);
    assert_eq!(content, "x\n");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Start(Tag::List(_)))));
    assert!(events.iter().any(|e| matches!(e, Event::Start(Tag::Item))));
}

#[test]
fn three_dollar_signs_do_not_open_block() {
    // `$$$` is not a valid block opener (the opener requires exactly `$$`
    // followed by whitespace/EOL). The inline scanner is free to match it
    // however it likes; we only require that no block-level math is
    // emitted (the math event, if any, lives inside a paragraph).
    let events = collect("$$$\nx\n$$$\n", math_opts());
    let mut paragraph_depth = 0;
    for e in &events {
        match e {
            Event::Start(Tag::Paragraph) => paragraph_depth += 1,
            Event::End(TagEnd::Paragraph) => paragraph_depth -= 1,
            Event::DisplayMath(_) => assert!(
                paragraph_depth > 0,
                "`$$$` should not open a block-level math node: {:?}",
                events
            ),
            _ => {}
        }
    }
}
