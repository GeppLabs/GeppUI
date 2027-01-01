//! Where a line ends, held against the framework's wrapper, and that it ends there however the text came to
//! be what it is.
use gpui::{IndentAdjustment, LineFragment, TestAppContext, Window, px};

use super::Fit;
use super::cut::{LETTERS_MAX, Letters, SLACK};
use super::tests::{Page, area, page, rows, set, widen};
use super::tests_lines::{next, starts};
use crate::testing::{ViewTest, counted_uneven};

/// Where the wrapper ends the line of `text` that begins at `start`, if it is not the last one.
///
/// Three things are not as the wrapper alone has them, on purpose. The blanks at the end of a line take no
/// room in it, unless they are as wide as the place once more: so the wrapper is asked with the room until the
/// first letter that has none. A line may be half a pixel wider than its place. And one that parts two letters
/// that join each other ends a letter earlier; no such letters are in the texts here.
fn by_the_wrapper(text: &str, start: usize, fit: &Fit, window: &Window) -> Option<usize> {
    let system = window.text_system();
    let font = system.resolve_font(&fit.font);
    let mut taken = px(0.0);
    for (at, c) in text[start..].char_indices() {
        let width = system.layout_width(font, fit.size, c);
        taken += width;
        if at == 0 {
            continue;
        }
        if c == ' ' && taken > fit.width * 2.0 {
            return Some(start + at);
        }
        if c != ' ' && taken > fit.width + SLACK {
            let mut wrapper = system.line_wrapper(fit.font.clone(), fit.size);
            let rest = [LineFragment::text(&text[start..])];
            let room = taken - width / 2.0;
            let mut ends = wrapper.wrap_line(&rest, room, IndentAdjustment::NoIndent);
            return ends.next().map(|end| start + end.ix);
        }
    }
    None
}

/// The fast ways to know where a line ends give what the wrapper does, for signs and blanks in any order.
#[gpui::test]
fn a_line_ends_where_the_wrapper_ends_it(cx: &mut TestAppContext) {
    let parts = [
        "a",
        "word ",
        "two words",
        " ",
        "      ",
        ", ",
        " :",
        " ; ",
        ".",
        " .5",
        "(",
        ") ",
        " \u{bb}",
        "\u{ab} ",
        "1,234.5 ",
        "50 %",
        "-",
        " - ",
        "/",
        "!",
        " ?",
        "\u{2014}",
        "a\u{a0}b",
        "averyveryverylongwordthatdoesnotfitinone",
        "\u{4e2d}\u{6587}\u{5b57}",
        "\u{ff0c}",
        " \u{3002}",
        "\u{306e}\u{30fc}",
        "\u{d55c}\u{ad6d} ",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} ",
        "e\u{301}",
        "\u{1f600}",
        "\u{1f468}\u{200d}\u{1f469}",
        "\u{1f1e7}\u{1f1f7}",
        "https://example.com/a-b?c=d ",
    ];
    for cx in [&mut cx.clone(), &mut counted_uneven(cx)] {
        let mut view = page(cx, |area| area);
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..200 {
            let count = 1 + next(&mut seed) % 40;
            let text: String = (0..count)
                .map(|_| parts[next(&mut seed) % parts.len()])
                .collect();
            set(&mut view, &text);
            area(&mut view, |area, window, _| {
                let fit = area.fit.clone().expect("it was drawn");
                let starts = starts(area);
                for (number, start) in starts.iter().enumerate() {
                    let end = by_the_wrapper(&text, *start, &fit, window);
                    let own = starts.get(number + 1).copied();
                    assert_eq!(own, end, "line {number} of {text:?}");
                }
            });
        }
    }
}

/// The lines are where they were when a letter came in the third one and went again.
fn assert_an_edit_leaves_them(view: &mut ViewTest<Page>) {
    let of = |view: &mut ViewTest<Page>| area(view, |area, _, _| starts(area));
    let before = of(view);
    let third = rows(view)[..2].concat() + &rows(view)[2].chars().take(1).collect::<String>();
    area(view, |area, _, cx| {
        area.state.set_selection(third.len(), third.len());
        area.moved(cx);
    });
    view.type_text("x");
    view.press("backspace");
    assert_eq!(of(view), before);
}

/// Of a tab that a line would end in, the next line has all the blanks.
#[gpui::test]
fn a_line_that_begins_with_a_tab_has_all_of_it(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    widen(&mut view, 210.0);
    set(&mut view, &"\t".repeat(60));
    let tabs: Vec<usize> = rows(&view).iter().map(|row| row.len()).collect();
    assert_eq!(tabs, [13, 13, 13, 13, 8]);
    assert_an_edit_leaves_them(&mut view);
}

/// A word that is longer than a line is parted, and its next letter has the form that begins one.
#[gpui::test]
fn a_letter_that_joined_the_one_before_begins_a_line_anew(cx: &mut TestAppContext) {
    let mut view = page(&mut counted_uneven(cx), |area| area);
    set(&mut view, &"\u{644}".repeat(400));
    let letters: Vec<usize> = rows(&view).iter().map(|row| row.chars().count()).collect();
    // Each has the first letter as wide as one alone, and the others as those that join.
    assert!(letters.len() > 3);
    let last = letters.len() - 1;
    assert!(letters[..last].iter().all(|count| *count == letters[0]));
    assert_an_edit_leaves_them(&mut view);
}

/// The last letter of a line has another form there, which can be the wider one: it goes with the next.
#[gpui::test]
fn a_line_that_parts_joined_letters_has_room_for_one_more(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let mut first = |letter: &str| {
        set(&mut view, &letter.repeat(60));
        rows(&view)[0].chars().count()
    };
    assert_eq!(first("\u{628}") + 1, first("a"));
}

/// A letter is measured once while its width is kept, and there is a most for those that are.
#[test]
fn the_widths_of_letters_are_kept_up_to_a_most() {
    let (mut letters, mut measured) = (Letters::default(), 0);
    for _ in 0..3 {
        for letter in ('\u{4e00}'..).take(LETTERS_MAX) {
            letters.width(letter, || {
                measured += 1;
                px(1.0)
            });
        }
    }
    assert_eq!(measured, LETTERS_MAX);
    letters.width('a', || px(2.0));
    assert_eq!(letters.0.len(), 1);
}

/// The width of a letter is that of the font that the area has now.
#[gpui::test]
fn another_size_has_other_letters(cx: &mut TestAppContext) {
    let mut view = page(cx, |area| area);
    let text =
        "Voici la liste des mots : a \u{306e}\u{306e}\u{306e}, \u{306e}\u{306e}\u{306e}\u{306e} b";
    set(&mut view, text);
    let ends = |view: &mut ViewTest<Page>| {
        area(view, |area, window, _| {
            let fit = area.fit.clone().expect("it was drawn");
            let own = starts(area);
            let ends = own
                .iter()
                .map(|start| by_the_wrapper(text, *start, &fit, window));
            let ends: Vec<usize> = ends.flatten().collect();
            assert_eq!(own[1..], ends);
            own.len()
        })
    };
    let before = ends(&mut view);
    view.update_appearance(|appearance| appearance.zoom = 2.0);
    assert!(ends(&mut view) > before);
}
