//! Where a text with right-to-left words goes on to the next line. The text system of the tests
//! lays every script out from the left to the right, each character six pixels wide at this size.
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use gpui::{
    Context, IntoElement, ParentElement, Pixels, Render, SharedString, Styled, TestAppContext,
    TextRun, Window, div, font, prelude::FluentBuilder, px,
};

use super::breaks::Breaks;
use super::{End, Known, LONG, Lines, Shape, WrappedLine, wrapped_text};
use crate::AutomationId;
use crate::testing::ViewTest;

thread_local! {
    /// How often a text was looked at.
    pub(super) static LOOKS: Cell<usize> = const { Cell::new(0) };
}

/// "Do not delete the file": five words of 2, 5, 2, 5 and 3 letters.
pub(super) const WORDS: &str = concat!(
    "\u{5dc}\u{5d0} \u{5dc}\u{5de}\u{5d7}\u{5d5}\u{5e7} ",
    "\u{5d0}\u{5ea} \u{5d4}\u{5e7}\u{5d5}\u{5d1}\u{5e5} ",
    "\u{5d4}\u{5d6}\u{5d4}",
);
/// Words of as many letters.
const LATIN: &str = "do erase it files now";

/// A text in a box.
struct Page {
    text: SharedString,
    width: f32,
    nowrap: bool,
    clamp: bool,
    ellipsis: bool,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().text_size(px(10.0)).line_height(px(20.0)).child(
            div()
                .automation_id("box")
                .w(px(self.width))
                .when(self.nowrap, |el| el.whitespace_nowrap())
                .when(self.clamp, |el| el.line_clamp(2))
                .when(self.ellipsis, |el| el.text_ellipsis())
                .child(wrapped_text(self.text.clone())),
        )
    }
}

fn page(cx: &mut TestAppContext) -> ViewTest<Page> {
    ViewTest::open(cx, (600.0, 400.0), |_, _| Page {
        text: WORDS.into(),
        width: 60.0,
        nowrap: false,
        clamp: false,
        ellipsis: false,
    })
}

pub(super) fn run(len: usize, name: &'static str) -> TextRun {
    TextRun {
        len,
        font: font(name),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

pub(super) fn shape(text: &str, runs: Vec<TextRun>) -> Shape {
    Shape {
        text: text.to_owned().into(),
        runs,
        font_size: px(10.0),
        line_height: px(20.0),
        end: None,
        whole: OnceCell::new(),
        laid: RefCell::default(),
    }
}

/// The lines of `text` at `width`.
fn lines(view: &mut ViewTest<Page>, text: &str, width: Option<f32>) -> Vec<String> {
    let shape = shape(text, vec![run(text.len(), "any")]);
    view.update(|_, window, _| {
        let lines = shape.cut_lines(width.map(px), window.text_system());
        lines.iter().map(|line| line.text.to_string()).collect()
    })
}

#[gpui::test]
fn each_line_goes_on_where_the_one_before_it_ended(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let words: Vec<&str> = WORDS.split_inclusive(' ').collect();
    // Ten characters: the space at the end of a line has room too.
    let cut = lines(&mut view, WORDS, Some(60.0));
    assert_eq!(
        cut,
        [words[..2].concat(), words[2..4].concat(), words[4].into()]
    );
    assert_eq!(cut.concat(), WORDS);
    // Without a limit, and where it fits, it is one line.
    for width in [None, Some(126.0), Some(400.0)] {
        assert_eq!(lines(&mut view, WORDS, width), [WORDS], "{width:?}");
    }
    // With two lines at most it has its beginning, and a sign for the rest.
    let limited = |view: &mut ViewTest<Page>, text: &str, count| {
        let mut shape = shape(text, vec![run(text.len(), "any")]);
        shape.end = Some(End {
            lines: count,
            sign: "\u{2026}".into(),
        });
        view.update(|_, window, _| {
            let lines = shape.cut_lines(Some(px(60.0)), window.text_system());
            let lines = lines.iter().map(|line| line.text.to_string());
            lines.collect::<Vec<_>>()
        })
    };
    let two = limited(&mut view, WORDS, 2);
    assert_eq!((two.len(), &two[0]), (2, &cut[0]));
    let beginning = two[1].strip_suffix('\u{2026}').expect("the sign");
    assert!(cut[1].starts_with(beginning) && beginning.len() > 4);
    assert_eq!(limited(&mut view, WORDS, 3), cut);
    let own = limited(&mut view, "\u{5d0}\nb\nc", 2);
    assert_eq!(own, ["\u{5d0}", "b\u{2026}"]);
    // Its own line breaks stay, and a line that fits is not cut.
    let text = format!("{WORDS}\nno\n\n{WORDS}");
    let mut expected = cut.clone();
    expected.extend(["no".into(), String::new()]);
    expected.extend(cut);
    assert_eq!(lines(&mut view, &text, Some(60.0)), expected);
}

#[gpui::test]
fn the_looks_of_a_text_stay_with_their_parts(cx: &mut TestAppContext) {
    let mut view = page(cx);
    // Two words with their spaces, one more with its own, and what is left. The looks can also
    // change after a line break of the text.
    let second = WORDS.len() + 1;
    for (text, from) in [(WORDS.to_owned(), 0), (format!("{WORDS}\n{WORDS}"), second)] {
        let ends = [from + 14 + 2, from + 14 + 2 + 5, text.len()];
        let runs = vec![
            run(ends[0], "first"),
            run(ends[1] - ends[0], "second"),
            run(ends[2] - ends[1], "third"),
        ];
        let shape = shape(&text, runs);
        let (cut, runs) = view.update(|_, window, _| {
            let system = window.text_system();
            let mut breaks = Breaks::new(&font("first"), px(10.0), system);
            let whole = shape.shaped(text.clone().into(), &shape.runs, system);
            shape.cut(&whole, px(60.0), &mut breaks, system)
        });
        let words = |text: &str| text.replace('\n', "");
        assert_eq!(words(&cut), words(&text));
        let lens: Vec<usize> = runs.iter().map(|run| run.len).collect();
        assert_eq!(lens.iter().sum::<usize>(), cut.len());
        let mut parts = Vec::new();
        let mut rest = cut.as_str();
        for len in lens {
            let (part, after) = rest.split_at(len);
            parts.push(words(part));
            rest = after;
        }
        let expected = [0..ends[0], ends[0]..ends[1], ends[1]..ends[2]];
        assert_eq!(parts, expected.map(|part| words(&text[part])));
    }
}

#[gpui::test]
fn it_takes_the_room_that_the_framework_s_text_takes(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let mut height = |text: &str, width: f32, [nowrap, clamp, ellipsis]: [bool; 3]| {
        view.update(|page, _, cx| {
            *page = Page {
                text: text.to_owned().into(),
                width,
                nowrap,
                clamp,
                ellipsis,
            };
            cx.notify();
        });
        view.bounds("box").size.height
    };
    for text in [WORDS, LATIN] {
        for (width, rows) in [
            (400.0, 1.0),
            (126.0, 1.0),
            (120.0, 2.0),
            (60.0, 3.0),
            (36.0, 5.0),
        ] {
            let tall: Pixels = height(text, width, [false; 3]);
            assert_eq!(tall, px(20.0 * rows), "{text} at {width}");
        }
        // Where the element that it is in keeps it on one line, or on two at most.
        assert_eq!(height(text, 60.0, [true, false, false]), px(20.0), "{text}");
        assert_eq!(height(text, 60.0, [false, true, false]), px(40.0), "{text}");
        assert_eq!(height(text, 60.0, [false, true, true]), px(40.0), "{text}");
        assert_eq!(height(text, 126.0, [false, true, true]), px(20.0), "{text}");
        assert_eq!(height(text, 60.0, [false, false, true]), px(20.0), "{text}");
    }
}

/// Only a text with such a letter is laid out here; any other one is the framework's own.
#[test]
fn a_text_without_a_right_to_left_letter_is_the_framework_s() {
    let ours = |text: &'static str| {
        let mut element = wrapped_text(text).into_element();
        element.downcast_mut::<Lines>().is_some()
    };
    assert!(ours(WORDS) && ours("a \u{5d0}"));
    for text in ["", LATIN, "\u{e7}\u{e3}o \u{4e2d}\u{fffd}"] {
        assert!(!ours(text), "{text:?}");
        let looks = wrapped_text(text).runs(vec![run(text.len(), "any")]);
        assert!(looks.into_element().downcast_mut::<Lines>().is_none());
    }
}

/// The layout can ask for the size at a width that is only tried, after the one it settles on.
#[gpui::test]
fn what_is_drawn_is_cut_for_the_place_it_has(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let shape = shape(WORDS, vec![run(WORDS.len(), "any")]);
    view.update(|_, window, _| {
        let rows = |lines: Rc<Vec<WrappedLine>>| lines.len();
        // It takes all the width that it was cut for.
        let tall = gpui::size(px(60.0), px(60.0));
        assert_eq!(shape.measure(Some(px(60.0)), window), tall);
        let lines = shape.lines(px(60.4), window);
        assert_eq!(lines.len(), 3);
        // The same width again gives the same lines.
        shape.measure(None, window);
        shape.measure(Some(px(60.0)), window);
        assert!(Rc::ptr_eq(&lines, &shape.lines(px(60.4), window)));
        assert_eq!(shape.measure(None, window).height, px(20.0));
        assert_eq!(rows(shape.lines(px(60.4), window)), 3);
        // Only the last widths are kept.
        for width in 40..60 {
            shape.measure(Some(px(width as f32)), window);
        }
        assert_eq!(shape.laid.borrow().len(), super::WIDTHS);
    });
}

/// How often the page's text is looked at in a frame that draws it again.
fn looks(view: &mut ViewTest<Page>) -> usize {
    let before = LOOKS.with(Cell::get);
    view.update(|_, _, cx| cx.notify());
    view.settle();
    LOOKS.with(Cell::get) - before
}

#[gpui::test]
fn a_long_text_is_looked_at_once(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let accents = "\u{e7}\u{e3}o ".repeat(LONG);
    let hebrew = WORDS.repeat(LONG);
    for text in [accents, hebrew] {
        let set = |view: &mut ViewTest<Page>, text: String| {
            let before = LOOKS.with(Cell::get);
            view.update(|page, _, cx| {
                page.text = text.into();
                cx.notify();
            });
            view.settle();
            LOOKS.with(Cell::get) - before
        };
        assert_eq!(set(&mut view, text.clone()), 1);
        assert_eq!(looks(&mut view), 0);
        // The program made the text anew, and it is the same one.
        assert_eq!(set(&mut view, text.clone()), 0);
        assert_eq!(set(&mut view, format!("{text}.")), 1);
    }
    // One of plain letters is not looked at.
    view.update(|page, _, _| page.text = LATIN.repeat(LONG).into());
    assert_eq!(looks(&mut view), 0);
}

/// What was laid out stays until the text or its looks change.
#[test]
fn a_text_is_laid_out_again_only_when_it_changes() {
    let text = SharedString::from(WORDS);
    let mut known = Known::of(&text, None);
    let shape = |known: &mut Known, family, size: f32, height: f32| {
        known.shape(vec![run(WORDS.len(), family)], px(size), px(height), None)
    };
    let first = shape(&mut known, "any", 10.0, 20.0);
    let mut known = Known::of(&WORDS.to_owned().into(), Some(known));
    assert!(known.turned);
    let same = shape(&mut known, "any", 10.0, 20.0);
    assert!(Rc::ptr_eq(&first, &same));
    for (family, size, height) in [
        ("other", 10.0, 20.0),
        ("any", 11.0, 20.0),
        ("any", 10.0, 21.0),
    ] {
        let before = shape(&mut known, "any", 10.0, 20.0);
        let after = shape(&mut known, family, size, height);
        assert!(!Rc::ptr_eq(&before, &after), "{family} {size} {height}");
    }
    let before = shape(&mut known, "any", 10.0, 20.0);
    let end = Some(End {
        lines: 2,
        sign: "\u{2026}".into(),
    });
    let runs = vec![run(WORDS.len(), "any")];
    let after = known.shape(runs, px(10.0), px(20.0), end);
    assert!(!Rc::ptr_eq(&before, &after));
    let known = Known::of(&LATIN.into(), Some(known));
    assert!(!known.turned && known.shape.is_none());
}
