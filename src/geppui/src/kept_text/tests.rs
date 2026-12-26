//! What is laid out of a text when the view that it is in is drawn again, counted in lines, and how
//! it is cut. The text system of the tests makes each letter six pixels wide at this size.
use std::cell::Cell;

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    StyleRefinement, Styled, TestAppContext, Window, div, prelude::FluentBuilder, px, rgb,
};

use super::kept_text;
use crate::AutomationId;
use crate::testing::{ViewTest, counted};
use crate::wrapped_text;

thread_local! {
    /// How often a line was asked for its size.
    pub(super) static SIZES: Cell<usize> = const { Cell::new(0) };
}

/// Where the text is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// On one line, whole.
    Fits,
    /// On one line, cut at the width of its box.
    Cut,
    /// Cut at the width of its box, which does not say that it is one line.
    Ellipsis,
    /// On one line, cut where another part of the row begins.
    InRow,
    /// On one line, in an element that is as wide as what is left of it.
    AsWide,
    /// On as many lines as it needs.
    Wraps,
    /// On two lines, with a sign for the rest.
    TwoLines,
    /// On one line, with a number of them that says nothing then.
    Twice,
    /// The same in an element that is as wide as its text, which may be as long as two lines.
    TwiceAsWide,
}

/// Those where what is drawn is all that is laid out.
const PLACES: [Place; 8] = [
    Place::Fits,
    Place::Cut,
    Place::Ellipsis,
    Place::InRow,
    Place::AsWide,
    Place::Wraps,
    Place::TwoLines,
    Place::Twice,
];

/// How the text is made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Made {
    Kept,
    /// The same of a text that can go to a second line.
    Wrapped,
    /// By the framework.
    Plain,
}

/// A view with a text.
struct Words {
    text: SharedString,
    place: Place,
    made: Made,
    width: f32,
    size: f32,
    /// How many letters have a color of their own.
    red: usize,
    shown: bool,
}

impl Words {
    fn text(&self, window: &Window) -> AnyElement {
        let mut style = window.text_style();
        style.font_size = px(self.size).into();
        let mut runs = vec![
            style.to_run(self.red),
            style.to_run(self.text.len() - self.red),
        ];
        runs[0].color = rgb(0xff0000).into();
        runs.retain(|run| run.len > 0);
        let runs = (self.red > 0).then_some(runs);
        let text = self.text.clone();
        match self.made {
            Made::Kept => {
                let text = kept_text("text", text);
                match runs {
                    Some(runs) => text.runs(runs).into_any_element(),
                    None => text.into_any_element(),
                }
            }
            Made::Wrapped => wrapped_text(text).kept().into_any_element(),
            Made::Plain => match runs {
                Some(runs) => gpui::StyledText::new(text)
                    .with_runs(runs)
                    .into_any_element(),
                None => text.into_any_element(),
            },
        }
    }
}

impl Render for Words {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let place = div().automation_id("place");
        let place = match self.place {
            Place::Fits => place.w(px(2000.0)).whitespace_nowrap(),
            Place::Cut => place.w(px(self.width)).truncate(),
            Place::Ellipsis => place.w(px(self.width)).text_ellipsis(),
            Place::InRow => place.flex_1().min_w_0().truncate(),
            Place::AsWide => {
                let place = place.w(px(self.width)).truncate();
                place.flex().flex_col().items_start()
            }
            Place::Wraps => place.w(px(self.width)),
            Place::TwoLines => place.w(px(self.width)).line_clamp(2).text_ellipsis(),
            Place::Twice => place.w(px(self.width)).line_clamp(2).truncate(),
            Place::TwiceAsWide => {
                let place = place.w(px(self.width)).line_clamp(2).truncate();
                place.flex().flex_col().items_start()
            }
        };
        let text = self.shown.then(|| self.text(window));
        let place = place.child(div().automation_id("text").children(text));
        let beside = || div().w(px(40.0)).h(px(20.0)).flex_none();
        let row = self.place == Place::InRow;
        div()
            .size_full()
            .text_size(px(self.size))
            .line_height(px(20.0))
            .child(
                div()
                    .when(row, |el| el.flex().w(px(self.width + 40.0)))
                    .child(place)
                    .when(row, |el| el.child(beside())),
            )
    }
}

struct Beside;

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

/// The view with another one beside it, each drawn again only when something in it changed.
struct Page {
    words: Entity<Words>,
    beside: Entity<Beside>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let filled = || StyleRefinement::default().size_full();
        let half = || div().w(px(300.0)).h(px(200.0));
        div()
            .size_full()
            .flex()
            .child(half().child(self.words.clone().cached(filled())))
            .child(half().child(self.beside.clone().cached(filled())))
    }
}

/// Ten words of six letters and a space: 70 letters.
const TEXT: &str = "abcdef abcdef abcdef abcdef abcdef abcdef abcdef abcdef abcdef abcdef ";

fn page(cx: &mut TestAppContext, place: Place, made: Made) -> ViewTest<Page> {
    ViewTest::open(&mut counted(cx), (600.0, 200.0), |_, cx| Page {
        words: cx.new(|_| Words {
            text: TEXT.into(),
            place,
            made,
            width: 100.0,
            size: 10.0,
            red: 0,
            shown: true,
        }),
        beside: cx.new(|_| Beside),
    })
}

/// The lines that are laid out for a frame of the view after this change of it.
fn changed(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Words)) -> usize {
    let before = view.shaped_lines();
    view.update(|page, _, cx| {
        page.words.update(cx, |words, cx| {
            change(words);
            cx.notify();
        });
    });
    view.shaped_lines() - before
}

/// The same for a frame that only the other view has.
fn beside(view: &mut ViewTest<Page>) -> usize {
    let before = view.shaped_lines();
    view.update(|page, _, cx| page.beside.update(cx, |_, cx| cx.notify()));
    view.shaped_lines() - before
}

/// The lines of a view that is drawn, drawn again, passed over in a frame and drawn once more.
fn again(view: &mut ViewTest<Page>) -> [usize; 4] {
    let still = |view: &mut ViewTest<Page>| changed(view, |_| ());
    [still(view), still(view), beside(view), still(view)]
}

/// A view that is drawn again lays out nothing of what it had, whatever was drawn in between.
#[gpui::test]
fn what_did_not_change_is_not_laid_out_again(cx: &mut TestAppContext) {
    for place in PLACES {
        let most = page(cx, place, Made::Plain).shaped_lines();
        for made in [Made::Kept, Made::Wrapped] {
            let mut view = page(cx, place, made);
            // The first time it takes no more than the framework does.
            assert!((1..=most).contains(&view.shaped_lines()), "{place:?}");
            assert_eq!(again(&mut view), [0; 4], "{place:?}, {made:?}");
            view.assert_quiet();
        }
    }
    // The framework's own text is laid out again after a frame without the view, and that is what
    // this is for.
    let mut plain = page(cx, Place::Cut, Made::Plain);
    assert_eq!(again(&mut plain), [0, 0, 0, 2]);
}

/// What a view is laid out by is not asked for again either.
#[gpui::test]
fn a_line_that_did_not_change_is_not_asked_for_its_size(cx: &mut TestAppContext) {
    for place in [Place::Cut, Place::InRow, Place::AsWide] {
        let mut view = page(cx, place, Made::Kept);
        let mut asked = |change: fn(&mut Words)| {
            let before = SIZES.get();
            changed(&mut view, change);
            SIZES.get() - before
        };
        assert_eq!([asked(|_| ()), asked(|_| ())], [0, 0], "{place:?}");
        assert!(asked(|words| words.width = 90.0) > 0, "{place:?}");
        assert!(
            asked(|words| words.text = "another".into()) > 0,
            "{place:?}"
        );
        assert_eq!(asked(|_| ()), 0, "{place:?}");
    }
}

/// One with a letter from the right is cut by the framework, or by `wrapped_text` on more lines.
#[gpui::test]
fn neither_is_one_from_the_right(cx: &mut TestAppContext) {
    let text = SharedString::from("\u{5d0}\u{5d1}\u{5d2} ".repeat(20));
    for (place, made) in [
        (Place::Cut, Made::Kept),
        (Place::Cut, Made::Wrapped),
        (Place::Wraps, Made::Wrapped),
        (Place::TwoLines, Made::Wrapped),
    ] {
        let mut view = page(cx, place, made);
        assert!(changed(&mut view, |words| words.text = text.clone()) > 0);
        assert_eq!(again(&mut view), [0; 4], "{place:?}, {made:?}");
        assert!(changed(&mut view, |words| words.width = 60.0) > 0);
        assert_eq!(again(&mut view), [0; 4], "{place:?}, {made:?}");
    }
}

/// Another color of all of it is another look, but not another line. A font that a program adds
/// later is used, as the framework does.
#[gpui::test]
fn what_it_looks_like_is_what_is_asked_for(cx: &mut TestAppContext) {
    for place in PLACES {
        let mut view = page(cx, place, Made::Kept);
        assert_eq!(
            changed(&mut view, |words| words.red = TEXT.len()),
            0,
            "{place:?}"
        );
        beside(&mut view);
        view.update(|_, _, cx| cx.text_system().add_fonts(vec![]).expect("no font"));
        assert!(changed(&mut view, |_| ()) > 0, "{place:?}");
    }
}

/// What it holds is of the text that is there: the one before is laid out again when it comes back,
/// and so is one that was not shown for a frame.
#[gpui::test]
fn what_is_gone_is_let_go(cx: &mut TestAppContext) {
    for place in PLACES {
        let mut view = page(cx, place, Made::Kept);
        let first = changed(&mut view, |words| words.text = "another".into());
        assert!(first > 0, "{place:?}");
        beside(&mut view);
        assert!(changed(&mut view, |words| words.text = TEXT.into()) > 0);
        beside(&mut view);
        assert_eq!(changed(&mut view, |words| words.shown = false), 0);
        beside(&mut view);
        assert!(changed(&mut view, |words| words.shown = true) > 0);
        // Another size is another look.
        assert!(changed(&mut view, |words| words.size = 12.0) > 0);
        beside(&mut view);
        assert!(changed(&mut view, |words| words.size = 10.0) > 0);
    }
}

/// One line that is cut lays nothing out for another width: a person who drags the edge of a place
/// has every step of it for the price of drawing.
#[gpui::test]
fn another_width_lays_out_nothing(cx: &mut TestAppContext) {
    for place in [Place::Cut, Place::InRow, Place::AsWide, Place::Wraps] {
        let mut view = page(cx, place, Made::Kept);
        for width in [97.0, 60.0, 150.0, 299.0, 100.0] {
            assert_eq!(changed(&mut view, |words| words.width = width), 0);
            assert_eq!(beside(&mut view), 0, "{place:?}, {width}");
        }
    }
}

/// It takes the room that the framework's own text takes, wherever it is.
#[gpui::test]
fn it_takes_the_room_that_the_framework_gives_it(cx: &mut TestAppContext) {
    for place in PLACES.into_iter().chain([Place::TwiceAsWide]) {
        let (mut kept, mut plain) = (page(cx, place, Made::Kept), page(cx, place, Made::Plain));
        let lines = "abcdef\nabcdef abcdef abcdef";
        for (text, width, red, size) in [
            (TEXT, 100.0, 0, 10.0),
            (TEXT, 31.0, 3, 10.0),
            (TEXT, 5.0, 0, 10.0),
            (TEXT, 1_000.0, 0, 10.0),
            // Letters of no whole pixels.
            (TEXT, 100.0, 0, 11.0),
            (TEXT, 1_000.0, 0, 11.0),
            // Less than a pixel narrower than the text: it goes on in another line if it may.
            (TEXT, 474.0, 0, 11.3),
            (lines, 50.0, 0, 10.0),
            ("", 100.0, 0, 10.0),
        ] {
            let change = |words: &mut Words| {
                (words.text, words.width) = (text.into(), width);
                (words.red, words.size) = (red, size);
            };
            changed(&mut kept, change);
            changed(&mut plain, change);
            for id in ["place", "text"] {
                let same = kept.bounds(id) == plain.bounds(id);
                assert!(same, "{place:?}, {width}, {id}: {:?}", kept.bounds(id));
            }
        }
    }
}

/// What a text of 420 pixels shows in a place: this many of its bytes, and the sign after them.
#[gpui::test]
fn a_line_ends_where_its_place_does(cx: &mut TestAppContext) {
    let mut view = page(cx, Place::AsWide, Made::Kept);
    // Fifteen letters and the sign, of six pixels each.
    assert_eq!(view.bounds("text").size.width, px(96.0));
    // The space before the sign goes.
    changed(&mut view, |words| words.width = 50.0);
    assert_eq!(view.bounds("text").size.width, px(42.0));
    changed(&mut view, |words| words.width = 51.0);
    assert_eq!(view.bounds("text").size.width, px(42.0));
    changed(&mut view, |words| words.width = 420.0);
    assert_eq!(view.bounds("text").size.width, px(420.0));
}

#[test]
fn it_has_the_looks_that_it_was_given() {
    let style = gpui::TextStyle::default();
    let given = vec![style.to_run(1), style.to_run(2)];
    assert_eq!(kept_text("text", "abc").looks(&style), [style.to_run(3)]);
    let text = kept_text("text", "abc").runs(given.clone());
    assert_eq!(text.looks(&style), given);
}
