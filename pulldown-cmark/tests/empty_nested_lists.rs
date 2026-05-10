//! Tests for the opt-in `Options::ENABLE_EMPTY_NESTED_LISTS` flag.
//!
//! With the flag off, behavior must match CommonMark / pulldown's default
//! parsing. With the flag on, an empty nested list marker line opens a
//! nested list with one empty item.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

fn collect(input: &str, opts: Options) -> Vec<Event<'_>> {
    Parser::new_ext(input, opts).collect()
}

fn count_lists(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Start(Tag::List(_))))
        .count()
}

fn count_items(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Start(Tag::Item)))
        .count()
}

fn has_setext_heading(events: &[Event]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::Start(Tag::Heading { .. })))
}

#[test]
fn ordered_empty_marker_off_is_paragraph_text() {
    // Default behavior: the `   1. ` line is consumed as paragraph text.
    let events = collect("1. one  \n   1. ", Options::empty());
    assert_eq!(count_lists(&events), 1);
    assert_eq!(count_items(&events), 1);
    assert!(events.iter().any(|e| matches!(e, Event::HardBreak)));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "1.")));
}

#[test]
fn ordered_empty_marker_on_opens_nested_list() {
    let events = collect("1. one  \n   1. ", Options::ENABLE_EMPTY_NESTED_LISTS);
    assert_eq!(count_lists(&events), 2, "expected outer + nested list");
    assert_eq!(
        count_items(&events),
        2,
        "expected one outer + one inner item"
    );
    // The inner item must be empty (no Text events after the inner Item start).
    let inner_start = events
        .iter()
        .rposition(|e| matches!(e, Event::Start(Tag::Item)))
        .unwrap();
    let inner_end = events[inner_start..]
        .iter()
        .position(|e| matches!(e, Event::End(TagEnd::Item)))
        .unwrap();
    let inner = &events[inner_start..inner_start + inner_end + 1];
    assert!(
        !inner.iter().any(|e| matches!(e, Event::Text(_))),
        "inner item should be empty: {:?}",
        inner
    );
}

#[test]
fn ordered_empty_then_content_on_creates_two_items() {
    let events = collect(
        "1. one  \n   1. \n   2. Second level",
        Options::ENABLE_EMPTY_NESTED_LISTS,
    );
    assert_eq!(count_lists(&events), 2, "outer + nested");
    assert_eq!(count_items(&events), 3, "one outer + two inner");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "Second level")));
}

#[test]
fn ordered_empty_mid_list() {
    let events = collect(
        "1. one\n   1. \n   2. two",
        Options::ENABLE_EMPTY_NESTED_LISTS,
    );
    assert_eq!(count_lists(&events), 2);
    assert_eq!(count_items(&events), 3);
}

#[test]
fn unordered_empty_marker_off_is_setext_heading() {
    // Default behavior: the `  - ` line is parsed as a setext H2 underline.
    let events = collect("- one\n  - ", Options::empty());
    assert!(
        has_setext_heading(&events),
        "expected setext H2 misparse, got {:?}",
        events
    );
}

#[test]
fn unordered_empty_marker_on_opens_nested_list() {
    let events = collect("- one\n  - ", Options::ENABLE_EMPTY_NESTED_LISTS);
    assert!(
        !has_setext_heading(&events),
        "should not produce a setext heading: {:?}",
        events
    );
    assert_eq!(count_lists(&events), 2, "outer + nested");
    assert_eq!(count_items(&events), 2, "one outer + one empty inner");
}

#[test]
fn unordered_empty_then_content_on() {
    let events = collect(
        "- one\n  - \n  - Second level",
        Options::ENABLE_EMPTY_NESTED_LISTS,
    );
    assert!(!has_setext_heading(&events));
    assert_eq!(count_lists(&events), 2);
    assert_eq!(count_items(&events), 3);
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Text(t) if t.as_ref() == "Second level")));
}

#[test]
fn real_setext_h1_still_works_with_flag_on() {
    let events = collect("title\n====\n", Options::ENABLE_EMPTY_NESTED_LISTS);
    assert!(matches!(
        events.first(),
        Some(Event::Start(Tag::Heading { .. }))
    ));
}

#[test]
fn real_setext_h2_still_works_with_flag_on() {
    // A real setext H2: a paragraph followed by `----` at top level (no
    // surrounding list, no list-marker shape).
    let events = collect("paragraph\n----\n", Options::ENABLE_EMPTY_NESTED_LISTS);
    assert!(matches!(
        events.first(),
        Some(Event::Start(Tag::Heading { .. }))
    ));
}

#[test]
fn top_level_empty_marker_does_not_change_with_flag() {
    // Spec: a top-level empty marker is *not* a paragraph interrupt. The flag
    // only affects nested-context interrupts, so a bare `1. ` should still
    // parse the same with and without the flag.
    let off = collect("para\n1. ", Options::empty());
    let on = collect("para\n1. ", Options::ENABLE_EMPTY_NESTED_LISTS);
    assert_eq!(count_lists(&off), count_lists(&on));
    assert_eq!(count_items(&off), count_items(&on));
}

#[test]
fn ordered_multiple_empty_markers() {
    // Three nested empty items.
    let events = collect("1. \n   1. \n   1. ", Options::ENABLE_EMPTY_NESTED_LISTS);
    // Outer list (with empty first item) plus a nested list under that item.
    assert!(count_lists(&events) >= 1);
    // Should not panic; structural details vary, but parser must terminate.
    assert!(!events.is_empty());
}
