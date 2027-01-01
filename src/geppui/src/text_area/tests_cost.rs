//! What a key costs: how much of the text is laid out again, in counts.
use std::cell::Cell;
use std::time::Duration;

use gpui::TestAppContext;

use super::UNITS_MAX;
use super::cut::stretch;
use super::tests::{Page, area, caret, page, set, text};
use super::tests_lines::next;
use crate::keymap::text_area::MoveUp;
use crate::testing::{ViewTest, counted};

thread_local! {
    /// The bytes that were laid out to find where the lines begin.
    pub(super) static LAID: Cell<usize> = const { Cell::new(0) };
}

/// The bytes that `act` had laid out to cut lines, and the lines that were shaped in all.
fn cost(view: &mut ViewTest<Page>, act: impl FnOnce(&mut ViewTest<Page>)) -> (usize, usize) {
    let before = view.shaped_lines();
    LAID.set(0);
    act(view);
    (LAID.get(), view.shaped_lines() - before)
}

/// As many units of words as an area holds, with the caret in the middle.
fn full(cx: &TestAppContext) -> ViewTest<Page> {
    let words = "lorem ipsum dolor sit amet, consectetur ";
    let mut long = words.repeat(UNITS_MAX / words.len());
    long.truncate(UNITS_MAX - 100);
    with(&long, cx)
}

/// An area with `long`, and the caret in the middle of it.
fn with(long: &str, cx: &TestAppContext) -> ViewTest<Page> {
    let mut view = page(&mut counted(cx), |area| area.rows(10));
    set(&mut view, long);
    area(&mut view, |area, _, cx| {
        let middle = long.floor_char_boundary(long.len() / 2);
        area.state.set_selection(middle, middle);
        area.asks = true;
        area.moved(cx);
    });
    view
}

/// What each of `keys` costs, with a frame before it in which nothing is cut: the window keeps what it laid
/// out for a frame alone.
fn costs<'a>(view: &mut ViewTest<Page>, keys: &[&'a str]) -> Vec<(&'a str, usize, usize)> {
    let each = keys.iter().map(|key| {
        view.update(|page, _, cx| page.area.update(cx, |_, cx| cx.notify()));
        view.settle();
        let (laid, shaped) = cost(view, |view| view.press(key));
        (*key, laid, shaped)
    });
    each.collect()
}

/// The first piece that is laid out has 512 bytes, which are more than three lines. What is shaped beside
/// the pieces are the lines in view that are new.
#[gpui::test]
fn a_key_in_the_middle_of_a_full_area_cuts_a_few_lines(cx: &mut TestAppContext) {
    let mut view = full(cx);
    let keys = ["a", "space", "b", "backspace", "delete", "shift-enter"];
    let expected = [
        ("a", 512, 2),
        ("space", 512, 3),
        ("b", 512, 2),
        ("backspace", 512, 2),
        ("delete", 512, 2),
        ("shift-enter", 540, 6),
    ];
    assert_eq!(costs(&mut view, &keys), expected);
    for key in ["left", "up", "end", "shift-down", "pageup"] {
        let (laid, _) = cost(&mut view, |view| view.press(key));
        assert_eq!(laid, 0, "{key} changes no line");
    }
}

/// Some hundreds of different letters of a script, with the signs that end its sentences and no blank.
fn without_blanks(letters: std::ops::Range<u32>, count: usize) -> String {
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    let span = letters.end - letters.start;
    let any = (0..count).map(|_| match next(&mut seed) {
        any if any % 12 == 0 => '\u{3001}',
        any if any % 23 == 0 => '\u{3002}',
        any => char::from_u32(letters.start + any as u32 % span).unwrap_or('\u{3042}'),
    });
    any.collect()
}

/// Without blanks a key moves the beginning of each line that comes after it in the paragraph, until one
/// begins where a line did. A letter is measured alone once, and not again in each frame.
#[gpui::test]
fn a_key_in_a_paragraph_without_blanks_can_cut_the_rest_of_it(cx: &mut TestAppContext) {
    let scripts = [("Han", 0x4e00..0x5000), ("kana", 0x3041..0x3097)];
    let costs = scripts.map(|(script, letters)| {
        // The caret is in the middle of the second paragraph.
        let text = without_blanks(letters, 2_000);
        let mut view = with(&format!("{text}\n{text}\n{text}"), cx);
        (script, costs(&mut view, &["a", "b", "backspace"]))
    });
    let expected = [
        (
            "Han",
            vec![("a", 3_298, 85), ("b", 512, 7), ("backspace", 511, 7)],
        ),
        (
            "kana",
            vec![("a", 511, 4), ("b", 512, 5), ("backspace", 511, 3)],
        ),
    ];
    assert_eq!(costs, expected);
}

#[gpui::test]
fn at_rest_nothing_is_laid_out(cx: &mut TestAppContext) {
    let mut view = full(cx);
    view.update_appearance(|appearance| appearance.reduced_motion = false);
    let drawn = |view: &ViewTest<Page>| view.read(|page, cx| page.area.read(cx).caret_shown());
    let before = drawn(&view);
    // The caret blinks, and the lines are those of the frame before.
    let done = cost(&mut view, |view| {
        view.fire_timers();
    });
    assert_eq!(done, (0, 0));
    assert_ne!(drawn(&view), before);
}

/// Another width cuts all of it, and once: the layout asks for the size more than once in a frame.
#[gpui::test]
fn another_width_cuts_it_once(cx: &mut TestAppContext) {
    let mut view = full(cx);
    let long = text(&view).len();
    let (laid, _) = cost(&mut view, |view| {
        view.update(|page, _, cx| {
            page.width = 300.0;
            cx.notify();
        });
    });
    // Each piece begins with the last line of the one before it.
    assert!(
        laid >= long && laid < long * 5 / 4,
        "{laid} bytes for {long}"
    );
    let (laid, _) = cost(&mut view, |view| {
        view.update(|_, _, cx| cx.notify());
    });
    assert_eq!(laid, 0, "the same width");
}

/// So is it beside a button: the row asks for more than one size, and for one alone the text is cut.
#[gpui::test]
fn beside_a_button_it_is_cut_once_too(cx: &mut TestAppContext) {
    let mut view = full(cx);
    let long = text(&view).len();
    for width in [200.0, 300.0] {
        let (laid, _) = cost(&mut view, |view| {
            view.update(|page, _, cx| {
                (page.in_row, page.width) = (true, width);
                cx.notify();
            });
        });
        assert!(
            laid >= long && laid < long * 5 / 4,
            "{laid} bytes for {long}"
        );
    }
}

#[gpui::test]
fn in_a_place_without_a_width_nothing_is_cut_or_drawn(cx: &mut TestAppContext) {
    let mut view = full(cx);
    let long = text(&view);
    super::tests::widen(&mut view, 0.0);
    assert_eq!(cost(&mut view, |view| set(view, &long)), (0, 0));
}

/// A long stretch of letters of Han is laid out in parts, and nothing is parted that belongs together.
#[test]
fn letters_of_han_are_laid_out_in_parts() {
    let parts = |text: &str| {
        let (mut parts, mut from) = (Vec::new(), 0);
        while from < text.len() {
            let len = stretch(&text[from..]);
            parts.push(text[from..from + len].chars().count());
            from += len;
        }
        parts
    };
    for letter in ["\u{4e2d}", "\u{3400}"] {
        assert_eq!(parts(&letter.repeat(150)), [64, 64, 22], "{letter}");
    }
    // Neither the mark nor the letter after it begins a part.
    let marked = "\u{4e2d}".repeat(63) + "\u{845b}\u{e0100}" + "\u{4e2d}\u{4e2d}";
    assert_eq!(parts(&marked), [66, 1]);
    for sign in [
        "\u{845b}\u{e0100}",
        "\u{304b}\u{3099}",
        "\u{d55c}",
        "\u{1f468}\u{200d}\u{1f469}",
        "lorem ",
        "\u{645}\u{631}\u{62d}",
    ] {
        assert_eq!(parts(&sign.repeat(100)).len(), 1, "{sign}");
    }
}

/// Keys that come in one frame each find the lines that the one before left, and so does an action without
/// a key, which has no new frame before it.
#[gpui::test]
fn many_keys_in_a_frame_go_by_the_lines_of_now(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, "aaaa bbbb cccc dddd ee\nzz");
    view.press("up end");
    view.cx().update(|window, cx| {
        for key in ["e", "e", "e"] {
            let key = gpui::Keystroke::parse(key).expect("a key");
            window.dispatch_keystroke(key, cx);
        }
        window.dispatch_action(Box::new(MoveUp), cx);
    });
    view.settle();
    assert_eq!(caret(&view), "aaaa |bbbb cccc dddd eeeee\nzz");
}

/// Scrolled out of view the caret wakes nobody, and the area is as quiet as any other.
#[gpui::test]
fn a_caret_out_of_view_wakes_nobody(cx: &mut TestAppContext) {
    let mut view = full(cx);
    view.update_appearance(|appearance| appearance.reduced_motion = false);
    area(&mut view, |area, _, cx| {
        area.scroll.set_offset(gpui::Point::default());
        cx.notify();
    });
    assert!(!view.read(|page, cx| page.area.read(cx).caret_shown()));
    view.advance(Duration::from_millis(600));
    view.assert_quiet();
}
