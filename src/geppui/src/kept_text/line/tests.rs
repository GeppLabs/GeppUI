//! One line and the place that it is cut in. The text system of the tests makes each letter six
//! pixels wide at this size.
use gpui::{TestAppContext, TextRun, Window, font, px, size};

use super::{Line, Look};

fn run(len: usize) -> TextRun {
    TextRun {
        len,
        font: font("any"),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn look(text: &'static str, runs: &[usize]) -> Look {
    Look {
        text: text.into(),
        runs: runs.iter().map(|len| run(*len)).collect(),
        font: font("any"),
        sign: "...".into(),
        font_size: px(10.0),
        line_height: px(20.0),
    }
}

fn line(look: Look, window: &Window) -> Line {
    let whole = look.whole(window).expect("a text of one line");
    Line::new(look, whole)
}

/// A place on the screen has whole pixels, and the line in it is the one that was measured for it: by
/// the width that was asked about, or by the one that it said it takes there.
#[gpui::test]
fn it_is_drawn_as_it_was_measured(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    cx.update(|window, _| {
        let line = line(look("abcdef abcdef abcdef", &[20]), window);
        let wide = |width: f32| line.size(Some(px(width)), window).width;
        let asked = |place: f32| line.asked(px(place));
        assert_eq!(asked(70.0), px(70.0));
        assert_eq!(wide(100.4), px(96.0));
        assert_eq!([asked(100.0), asked(101.0), asked(96.0)], [px(100.4); 3]);
        assert_eq!(asked(102.0), px(102.0));
        // The last one that was asked about, and those before it.
        assert_eq!(wide(99.7), px(96.0));
        assert_eq!([asked(100.0), asked(101.0)], [px(99.7), px(100.4)]);
        for width in [40.0, 50.0, 60.0] {
            wide(width);
        }
        assert_eq!([asked(100.0), asked(101.0)], [px(99.7), px(101.0)]);
        assert_eq!(line.size(None, window), size(px(120.0), px(20.0)));
    });
}

/// A line is held as long as it is what a text of that look is drawn as.
#[gpui::test]
fn another_look_is_another_line(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    cx.update(|window, cx| {
        let first = || look("abcdef abcdef abcdef", &[20]);
        let held = line(first(), window);
        let is = |look: &Look, window: &Window| held.is(look, &look.whole(window).expect("a line"));
        assert!(is(&first(), window));
        let mut other = first();
        other.runs[0].color = gpui::red();
        assert!(!is(&other, window));
        let mut other = first();
        other.line_height = px(21.0);
        assert!(!is(&other, window));
        cx.text_system().add_fonts(vec![]).expect("no font");
        assert!(!is(&first(), window));
    });
}

/// The sign takes the looks of what it stands for, and what is cut off takes its own with it.
#[test]
fn the_sign_looks_like_what_it_stands_for() {
    let cut = |shows| {
        let runs = look("abcdefg", &[3, 0, 4]).cut(shows);
        runs.iter().map(|run| run.len).collect::<Vec<_>>()
    };
    assert_eq!(cut(0), [3]);
    assert_eq!(cut(2), [5]);
    assert_eq!(cut(3), [3, 0, 3]);
    assert_eq!(cut(6), [3, 0, 6]);
}
