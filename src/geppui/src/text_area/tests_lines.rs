//! The lines of a text area: where they begin after any edit, how high they are, and what is drawn of them.
use gpui::{Pixels, TestAppContext, px};

use super::place::Row;
use super::rows::Rows;
use super::shown::Shown;
use super::tests::{Page, area, caret, height, page, paste, rows, set, text, widen};
use super::{Fit, TextArea};
use crate::placed_line::tests::placed;
use crate::testing::{ViewTest, counted_uneven};

/// Where the lines begin that the area has.
pub(super) fn starts(area: &TextArea) -> Vec<usize> {
    let text = area.state.buffer();
    let rows = 0..area.rows.count();
    rows.map(|row| area.rows.range(row, text).start).collect()
}

/// A number that follows `seed`, for choices that are the same in each run.
pub(super) fn next(seed: &mut u64) -> usize {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 8) as usize
}

/// After any edit the lines are those of the text cut from its beginning, though only a part of them was
/// cut again.
#[gpui::test]
fn after_any_edits_the_lines_are_those_of_the_text(cx: &mut TestAppContext) {
    edit_at_random(cx);
}

/// What goes from the beginning of a line leaves room at its end.
#[gpui::test]
fn a_line_that_loses_its_beginning_is_cut_again(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    set(&mut view, &"\u{4e2d}".repeat(100));
    area(&mut view, |area, _, cx| {
        assert_eq!(starts(area), [0, 72, 144, 216, 288]);
        area.state.set_selection(72, 72);
        area.moved(cx);
    });
    view.press("delete");
    area(&mut view, |area, _, _| {
        assert_eq!(starts(area), [0, 72, 144, 216, 288]);
    });
}

/// So they are where letters are not all as wide, and one after another is not as wide as the first.
#[gpui::test]
fn after_any_edits_they_are_so_with_any_letters(cx: &mut TestAppContext) {
    edit_at_random(&mut counted_uneven(cx));
}

fn edit_at_random(cx: &mut TestAppContext) {
    let joined = "\u{645}\u{631}\u{62d}".repeat(15);
    let parts = [
        joined.as_str(),
        "\t\t\t\t\t\t\t\t\t\t\t",
        "\u{645}\u{200c}",
        "a",
        "word ",
        "two words ",
        "\n",
        "\n\n",
        " ",
        "      ",
        ", ",
        ".",
        "\t",
        "1,234.5 ",
        "averyveryverylongwordthatdoesnotfitinone",
        "\u{4e2d}\u{6587}\u{5b57}",
        "\u{ff0c}",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} ",
        "e\u{301}",
        "\u{1f600}",
        "\u{1f468}\u{200d}\u{1f469}",
        "\u{1f1e7}\u{1f1f7}",
        "https://example.com/a-b?c=d ",
        "\u{200b}",
        "\u{645}\u{631}\u{62d}",
    ];
    let mut view = page(cx, |area| area);
    let mut seed = 0x9e37_79b9_7f4a_7c15;
    for step in 0..1_000 {
        area(&mut view, |area, window, cx| {
            let long = area.text().len();
            let at = area.state.buffer().clip(next(&mut seed) % (long + 1));
            let removed = match next(&mut seed) % 4 {
                0 => next(&mut seed) % 60,
                1 => next(&mut seed) % 400,
                _ => 0,
            };
            let range = area.state.buffer().span(at, at + removed);
            let new: String = match next(&mut seed) % 5 {
                0 => String::new(),
                1 => (0..40)
                    .map(|_| parts[next(&mut seed) % parts.len()])
                    .collect(),
                _ => parts[next(&mut seed) % parts.len()].to_owned(),
            };
            let change = match next(&mut seed) % 10 {
                0 => area.state.undo(),
                1 => area.state.redo(),
                _ => area.state.replace(range, &new),
            };
            area.edited(change, cx);
            // Some of them come two in a frame.
            if next(&mut seed) % 3 > 0 {
                assert!(area.is_fit(window, cx));
                let after = starts(area);
                area.rows = Rows::default();
                assert!(area.is_fit(window, cx));
                assert_eq!(after, starts(area), "after {step} edits: {:?}", area.text());
            }
        });
        if text(&view).len() > 4_000 {
            set(&mut view, "");
        }
    }
}

/// Each line, as it is drawn, has room in its place, but for one of a single sign.
fn assert_all_fit(view: &mut ViewTest<Page>) {
    area(view, |area, window, _| {
        let fit = area.fit.clone().expect("it was drawn");
        for (number, start) in starts(area).into_iter().enumerate() {
            let range = area.rows.range(number, area.state.buffer());
            let held = area.text()[range.clone()].trim_end_matches([' ', '\t']);
            let wide = area.x_in(number, start + held.len(), window);
            let is_one = crate::signs::after(held, 0) == held.len();
            let most = fit.width + px(0.5);
            assert!(wide <= most || is_one, "{held:?} is {wide:?} wide");
        }
    });
}

#[gpui::test]
fn no_line_is_wider_than_its_place(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let text = "Some words, a longer-one and\thttps://example.com/a/path?with=signs \
                \u{4e2d}\u{6587}\u{5b57}\u{ff0c}\u{4e2d}\u{6587} \u{1f468}\u{200d}\u{1f469} \
                \u{5e9}\u{5dc}\u{5d5}\u{5dd} e\u{301}e\u{301}";
    set(&mut view, text);
    for width in [600.0, 200.0, 100.0, 40.0, 18.0, 11.0, 5.0] {
        widen(&mut view, width);
        assert_all_fit(&mut view);
        let all = rows(&view);
        assert_eq!(all.concat(), text, "nothing is lost at {width}");
        assert!(all.iter().all(|row| !row.is_empty()));
    }
    // With letters of twice the size too.
    widen(&mut view, 200.0);
    let before = rows(&view).len();
    view.update_appearance(|appearance| appearance.zoom = 2.0);
    assert_all_fit(&mut view);
    assert!(rows(&view).len() > before);
}

#[gpui::test]
fn a_line_ends_between_words(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    for (text, lines) in [
        ("", vec![""]),
        ("\n", vec!["", ""]),
        ("a\n\nb\n", vec!["a", "", "b", ""]),
        // 24 letters have room, and the blank after them.
        (
            "123456789012345678901234 5",
            vec!["123456789012345678901234 ", "5"],
        ),
        (
            "one two three four fives, and",
            vec!["one two three four ", "fives, and"],
        ),
        (
            "one 1234567890123456789012345",
            vec!["one ", "123456789012345678901234", "5"],
        ),
        // A sign that ends what is before it does not begin a line, also after a blank.
        (
            "Voici la liste des mots : a",
            vec!["Voici la liste des ", "mots : a"],
        ),
        (
            "123456789 123456789 1234 ; a",
            vec!["123456789 123456789 ", "1234 ; a"],
        ),
        // Blanks before a word that is longer than a line stay with it.
        (
            "  1234567890123456789012345",
            vec!["  1234567890123456789012", "345"],
        ),
    ] {
        set(&mut view, text);
        assert_eq!(rows(&view), lines);
    }
}

#[gpui::test]
fn it_is_as_high_as_its_text_up_to_a_most_and_never_higher_than_its_place(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.rows(4));
    assert_eq!(height(&mut view), px(20.0), "empty");
    for (lines, high) in [(1, 20.0), (3, 60.0), (4, 80.0), (5, 80.0), (100, 80.0)] {
        set(&mut view, &vec!["x"; lines].join("\n"));
        assert_eq!(height(&mut view), px(high), "{lines} lines");
        let below = view.read(|page, cx| page.area.read(cx).scroll.max_offset().y);
        assert_eq!(below, px(lines as f32 * 20.0 - high), "{lines} lines");
    }
    view.update(|page, _, cx| {
        page.height = 50.0;
        cx.notify();
    });
    assert_eq!(height(&mut view), px(50.0));
    // The bar takes no room from the text when it comes: the lines stay as they were.
    let widths = |view: &ViewTest<Page>| {
        view.read(|page, cx| {
            let fit: Option<&Fit> = page.area.read(cx).fit.as_ref();
            fit.map(|fit| fit.width)
        })
    };
    let before = widths(&view);
    set(&mut view, "x");
    assert_eq!((widths(&view), before), (Some(px(190.0)), Some(px(190.0))));
}

/// How far the text is scrolled.
fn scrolled(view: &ViewTest<Page>) -> Pixels {
    view.read(|page, cx| -page.area.read(cx).scroll.offset().y)
}

#[gpui::test]
fn the_caret_is_in_view_after_each_key(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.rows(3));
    for _ in 0..5 {
        view.type_text("x");
        view.press("shift-enter");
    }
    assert_eq!(scrolled(&view), px(60.0), "the last three of six lines");
    view.press("up up");
    assert_eq!(scrolled(&view), px(60.0), "it is in view");
    view.press("up");
    assert_eq!(scrolled(&view), px(40.0), "as little as shows it");
    view.press("ctrl-home");
    assert_eq!(scrolled(&view), px(0.0));
    paste(&mut view, "1\n2\n3\n4\n5\n6");
    assert!(caret(&view).contains("6|"));
    assert_eq!(scrolled(&view), px(60.0));
    set(&mut view, &["line"; 40].join("\n"));
    assert_eq!(
        scrolled(&view),
        px(740.0),
        "the end of what the program sets"
    );
    set(&mut view, "");
    assert_eq!((scrolled(&view), height(&mut view)), (px(0.0), px(20.0)));
}

#[test]
fn places_in_what_is_drawn_and_in_what_is_held() {
    // A tab is four blanks, and a mark is one sign of three bytes.
    let held = "a\tb\u{202e}\u{e9}\u{feff}c";
    let shown = Shown::of(held, 0..held.len());
    assert_eq!(shown.text, "a    b\u{fffd}\u{e9}\u{fffd}c");
    let ends = held.char_indices().map(|(at, _)| at).chain([held.len()]);
    let places: Vec<(usize, usize)> = ends.map(|at| (at, shown.to_shown(at))).collect();
    let expected = [
        (0, 0),
        (1, 1),
        (2, 5),
        (3, 6),
        (6, 9),
        (8, 11),
        (11, 14),
        (12, 15),
    ];
    assert_eq!(places, expected);
    for (held, drawn) in expected {
        assert_eq!(shown.to_held(drawn), held);
    }
    // In the blanks of a tab, the nearer side.
    assert_eq!([2, 3, 4].map(|at| shown.to_held(at)), [1, 1, 2]);
    for plain in ["", "plain", "caf\u{e9} \u{5e9}\u{5dc}"] {
        let shown = Shown::of(plain, 0..plain.len());
        assert_eq!(shown.text, plain);
        assert!((0..=plain.len()).all(|at| shown.to_shown(at) == at && shown.to_held(at) == at));
    }
}

/// A line can end after any sign, and what stands beside that says of it, and of the next one, whether it is
/// a mark: it is the same one wherever the line ends.
#[test]
fn a_mark_is_one_wherever_a_line_ends() {
    let text = "a\u{200b}b\u{ad}\u{ad}c \u{200b}d\u{3164}\u{200b}d\u{6cc}\u{200c}\u{62e}\u{200c} \
                \u{1f468}\u{200d}\u{1f469}\u{200d}\u{e01}\u{e49}\u{200b}\u{e02}\u{a0}\u{2003}\u{a0}\
                e\u{301}\u{301}\u{301}\u{301}\u{301}\u{301}\u{fe0f}\u{301}\u{a0}o";
    let whole = Shown::of(text, 0..text.len()).text;
    // Of the last ones three blanks, three marks over a letter that has four, and what chooses no look.
    assert_eq!(whole.matches('\u{fffd}').count(), 7 + 3 + 3 + 1);
    let mut end = 0;
    while end < text.len() {
        end = crate::signs::after(text, end);
        let [first, rest] = [0..end, end..text.len()].map(|part| Shown::of(text, part).text);
        assert_eq!(first + &rest, whole, "at {end}");
    }
}

/// The letter that U+200C or U+200D joins may still be typed, but at the end of the whole text alone.
#[gpui::test]
fn what_joins_waits_for_its_letter_at_the_end_alone(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let (letter, end, marked) = ("\u{6cc}", "\u{6cc}\u{200c}", "\u{6cc}\u{fffd}");
    let text = format!("{end}\n{end}");
    set(&mut view, &text);
    let row = |view: &mut ViewTest<Page>, row: usize| {
        area(view, |area, _, _| {
            let range = area.rows.range(row, area.state.buffer());
            Shown::of(area.text(), range).text
        })
    };
    assert_eq!([row(&mut view, 0), row(&mut view, 1)], [marked, end]);
    paste(&mut view, letter);
    assert_eq!(row(&mut view, 1), format!("{end}{letter}"));
    view.press("backspace");
    view.type_text(" ");
    assert_eq!(row(&mut view, 1), format!("{marked} "));
}

/// In a line with letters from the right each place of the text is where its letter is drawn, also after a
/// tab and a mark.
#[test]
fn letters_from_the_right_are_in_their_places() {
    // Ten pixels for each: a tab of four blanks, a mark, three letters from the right and one more.
    let held = "\t\u{200b}\u{5d0}\u{5d1}\u{5d2}x";
    let shown = Shown::of(held, 0..held.len());
    let line = placed(
        &shown.text,
        &[(0..7, false), (7..13, true), (13..14, false)],
    );
    let row = Row::of(100..100 + held.len(), shown, line);
    let places = [100, 101, 104, 106, 108].map(|at| f32::from(row.x(at)));
    assert_eq!(places, [0.0, 40.0, 80.0, 70.0, 60.0]);
    let mut found = Vec::new();
    row.each_place(&(104..106), |place| {
        found.push((f32::from(place.start), f32::from(place.end)))
    });
    assert_eq!(found, [(70.0, 80.0)]);
    // A part of another line has no place in it.
    row.each_place(&(0..100), |_| panic!("it is before the line"));
}

/// What nobody sees is drawn as a mark, by the rule of the message that is sent, and what a screen reader
/// hears is what is drawn, of the caret's paragraph alone.
#[gpui::test]
fn what_is_hidden_is_drawn_and_read_as_a_mark(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area.label("Message").placeholder("Write"));
    set(&mut view, "first\nsay \u{202e}this\u{200b}\u{e0041} now");
    let read = |view: &mut ViewTest<Page>| {
        let all = view.elements();
        let area = all.into_iter().find(|shown| shown.id == "area");
        area.and_then(|area| area.value)
            .map(|value| value.to_string())
    };
    let marked = "say \u{fffd}this\u{fffd}\u{fffd} now";
    assert_eq!(read(&mut view).as_deref(), Some(marked));
    let mut message = String::new();
    let held = "say \u{202e}this\u{200b}\u{e0041} now";
    crate::rich_text::mark(held, false, &mut message);
    assert_eq!(message, marked);
    view.press("ctrl-home");
    assert_eq!(read(&mut view).as_deref(), Some("first"));
    // Of a long paragraph the part around the caret: what is typed is heard.
    let words: Vec<String> = (0..2_000).map(|word| word.to_string()).collect();
    set(&mut view, &words.join(" "));
    for (key, beside) in [("ctrl-home", "0 1 2 "), ("ctrl-end", " 1998 1999")] {
        view.press(key);
        let part = read(&mut view).expect("a value");
        assert!(part.contains(beside) && part.len() <= 1_000, "{key}");
    }
    let middle = view.read(|page, cx| page.area.read(cx).text().find(" 1000 "));
    area(&mut view, |area, _, cx| {
        area.state
            .set_selection(middle.expect("a word"), middle.expect("a word"));
        area.moved(cx);
    });
    let before = read(&mut view).expect("a value");
    view.type_text(", typed");
    let after = read(&mut view).expect("a value");
    assert!(after.contains("999, typed 1000") && after.chars().count() == 1_000);
    // Most keys leave its beginning, so not all of it is another one.
    assert_eq!(before[..100], after[..100]);
}
