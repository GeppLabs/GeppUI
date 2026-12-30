//! Where Tab stops in a text whose parts are not all built, and the code that nobody can copy yet.
use gpui::{Bounds, TestAppContext, px, size};

use super::RichText;
use super::tests_code::{Page, name, open, open_flow, paragraphs};
use super::tests_parts::{code, read};
use crate::TabWay::{Backward, Forward};
use crate::testing::ViewTest;

/// A text with these blocks: a paragraph, a code, two paragraphs, a long code, a table and a paragraph.
fn text() -> RichText {
    let text = RichText::new("text");
    let table = "| a |\n| b |\n\nd\n";
    text.set_from(
        0,
        read(&format!("a\n\n{}b\n\nc\n\n{}{table}", code(2), code(30))),
    );
    assert_eq!(text.count(), 7);
    text
}

/// The table or the code at this block was shown, and is wider than its place.
fn widen(text: &RichText, block: usize) {
    let mut shown = text.shown.borrow_mut();
    let room = Bounds::new(Default::default(), size(px(100.0), px(20.0)));
    let side = &shown.codes.entry(block).or_default().side;
    side.shows(room, px(12.0), px(300.0));
}

#[test]
fn tab_stops_at_the_parts_that_have_a_control() {
    let text = text();
    assert_eq!(text.stop(0..7, Forward), Some(1));
    assert_eq!(text.stop(0..7, Backward), Some(4));
    assert_eq!(text.stop(2..7, Forward), Some(4));
    assert_eq!(text.stop(2..4, Forward), None);
    assert_eq!(text.stop(2..4, Backward), None);
    assert_eq!(text.stop(0..4, Backward), Some(1));
    // A table has none but the keys that move it, when it is wider than its place.
    assert_eq!(text.stop(5..7, Forward), None);
    widen(&text, 5);
    assert_eq!(text.stop(5..7, Forward), Some(5));
    assert_eq!(text.stop(0..7, Backward), Some(5));
    assert_eq!(text.stop(0..7, Forward), Some(1));
    assert_eq!(text.stop(6..7, Backward), None);
    // No more than there is.
    assert_eq!(text.stop(6..90, Forward), None);
    assert_eq!(text.stop(7..7, Forward), None);
    assert_eq!(text.stop(90..99, Forward), None);
}

#[test]
fn a_code_of_more_than_one_part_has_its_controls_at_both_ends() {
    let text = RichText::new("text");
    text.set_from(0, read(&code(200)));
    text.shown.borrow_mut().codes.entry(0).or_default().is_open = true;
    // Any change makes the parts again.
    text.set_cut(true);
    text.set_cut(false);
    assert_eq!(text.count(), 4);
    assert_eq!(text.stop(0..5, Forward), Some(0));
    assert_eq!(text.stop(1..5, Forward), Some(3));
    assert_eq!(text.stop(0..5, Backward), Some(3));
    assert_eq!(text.stop(0..3, Backward), Some(0));
    assert_eq!(text.stop(1..3, Forward), None);
    // The keys that move it are at its last part alone.
    widen(&text, 0);
    let stops = [0..5, 1..5, 1..3, 0..3].map(|among| text.stop(among, Backward));
    assert_eq!(stops, [Some(3), Some(3), None, Some(0)]);
}

/// Half of a code can be another command than the whole of it.
#[test]
fn a_code_that_still_comes_has_no_copy() {
    let text = RichText::new("text");
    let stop = |piece: &str| {
        text.set_from(0, read(piece));
        text.stop(0..9, Forward)
    };
    assert_eq!(stop("```sh\nrm -r a"), Some(0));
    text.set_growing(true);
    assert_eq!(stop("```sh\nrm -r a"), None);
    assert_eq!(stop("```sh\nrm -r a\n```\n"), None);
    // Something after it is there, so no more of it comes.
    assert_eq!(stop("```sh\nrm -r a\n```\nb"), Some(0));
    assert_eq!(stop("```sh\na\n```\n```sh\nb"), Some(0));
    assert_eq!(text.stop(1..9, Forward), None);
    text.set_growing(false);
    assert_eq!(text.stop(1..9, Forward), Some(1));
    // Nor has one at the end of a text that goes on where nobody reads it.
    text.set_cut(true);
    assert_eq!(text.stop(1..9, Forward), None);
    assert_eq!(text.stop(0..9, Forward), Some(0));
    text.set_cut(false);
    assert_eq!(text.stop(1..9, Forward), Some(1));
}

#[gpui::test]
fn the_copy_of_a_code_comes_when_it_is_whole(cx: &mut TestAppContext) {
    let mut view = open(cx, "```\nrm -r a");
    let grows = |view: &mut ViewTest<Page>, grows: bool| {
        view.update(|page, _, cx| {
            page.text.set_growing(grows);
            cx.notify();
        });
        (view.exists("page-copy-0"), view.bounds("page-lines-0"))
    };
    // The code stays where it is.
    let (has_copy, place) = grows(&mut view, true);
    assert!(!has_copy);
    assert_eq!(grows(&mut view, false), (true, place));
    assert_eq!(name(&mut view, "page-copy-0"), "Copy");
}

/// The list builds what is in view, and Tab goes through what has a control wherever it is.
#[gpui::test]
fn tab_goes_to_the_controls_out_of_view(cx: &mut TestAppContext) {
    let far = paragraphs(60);
    let wide = format!("```\n{}\n```\n", "x".repeat(300));
    let mut view = open_flow(cx, &format!("{}{far}{}{far}{wide}{far}", code(2), code(30)));
    view.update(|page, _, cx| {
        page.tells = true;
        cx.notify();
    });
    let all = [
        "page-copy-0",
        "page-copy-61",
        "page-fold-61",
        "page-copy-122",
        "page-lines-122",
    ];
    view.click("before");
    for (key, end, mut own) in [
        ("tab", "after", all.to_vec()),
        ("shift-tab", "before", all.iter().rev().copied().collect()),
    ] {
        own.push(end);
        // What it comes to is not built, whichever way it comes from.
        view.update(|page, _, cx| {
            page.state.scroll_to_start();
            cx.notify();
        });
        for own in own {
            view.press(key);
            assert_eq!(view.focused_control().as_deref(), Some(own), "{key}");
            let (place, room) = (view.bounds(own), view.bounds("flow"));
            assert!(
                own == end || room.intersects(&place),
                "{own} is not in view"
            );
        }
    }
}

/// In a place that only shows a text Tab goes past it, and a press does what it says.
#[gpui::test]
fn a_text_that_only_shows_is_no_stop(cx: &mut TestAppContext) {
    let wide = format!("```\n{}\n```\n", "x".repeat(300));
    for (mut view, last) in [
        (open(cx, &wide), "page-lines-0"),
        (open(cx, &code(30)), "page-fold-0"),
        (open_flow(cx, &code(30)), "page-fold-0"),
    ] {
        let mut goes = |stops: bool| {
            view.update(|page, _, cx| {
                page.tells = true;
                page.text.set_tab_stop(stops);
                cx.notify();
            });
            ["before", "after"].map(|from| {
                view.click(from);
                view.press(if from == "before" { "tab" } else { "shift-tab" });
                view.focused_control().expect("a control").to_string()
            })
        };
        assert_eq!(goes(true), ["page-copy-0", last]);
        assert_eq!(goes(false), ["after", "before"]);
        if last == "page-fold-0" {
            view.click(last);
            assert!(view.read(|page, _| page.text.shown.borrow().codes[&0].is_open));
        }
    }
    let text = RichText::new("text");
    text.set_from(0, read(&code(2)));
    text.set_tab_stop(false);
    assert_eq!(text.stop(0..9, Forward), None);
}
