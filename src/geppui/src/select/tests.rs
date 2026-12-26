use gpui::{Bounds, Context, Pixels, Render, TestAppContext, point, px};

use super::list::{Place, ROW, SHOWN, place};
use super::*;
use crate::testing::ViewTest;

/// A page with one select of so many options, each valued by its place.
struct Page {
    count: usize,
    /// How far down the control is.
    top: f32,
    unavailable: Vec<usize>,
    chosen: String,
    disabled: bool,
    caption: Option<&'static str>,
    picks: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let option = |at| {
            let pair = (format!("{at}").into(), format!("Option {at}").into());
            SelectOption::from(pair).disabled(self.unavailable.contains(&at))
        };
        let choice = select(
            "choice",
            (0..self.count).map(option).collect(),
            self.chosen.clone(),
        )
        .disabled(self.disabled)
        .on_change(cx.listener(|page, value: &SharedString, _, cx| {
            page.chosen = value.to_string();
            page.picks += 1;
            cx.notify();
        }));
        let choice = match self.caption {
            Some(caption) => choice.caption(caption),
            None => choice,
        };
        // The button is at the bottom, where no list reaches.
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .child(div().pt(px(self.top)).w(px(200.0)).child(choice))
            .child(crate::button("after").label("After"))
    }
}

fn page(cx: &mut TestAppContext, change: impl FnOnce(&mut Page)) -> ViewTest<Page> {
    page_in(cx, 600.0, change)
}

/// The page in a window of this height.
fn page_in(cx: &mut TestAppContext, height: f32, change: impl FnOnce(&mut Page)) -> ViewTest<Page> {
    let mut page = Page {
        count: 4,
        top: 0.0,
        unavailable: Vec::new(),
        chosen: "0".into(),
        disabled: false,
        caption: None,
        picks: 0,
    };
    change(&mut page);
    ViewTest::open(cx, (600.0, height), |_, _| page)
}

fn chosen(view: &ViewTest<Page>) -> String {
    view.read(|page, _| page.chosen.clone())
}

/// Gives the control the focus without a press on it.
fn focus(view: &mut ViewTest<Page>) {
    view.update(|_, window, cx| window.focus_next(cx));
    view.settle();
}

fn is_open(view: &mut ViewTest<Page>) -> bool {
    view.layers().iter().any(|(id, _)| id == "choice::list")
}

/// The places of the options on screen.
fn shown(view: &mut ViewTest<Page>) -> Vec<usize> {
    let ids = view.elements().into_iter();
    ids.filter_map(|own| own.id.strip_prefix("choice-option-")?.parse().ok())
        .collect()
}

#[gpui::test]
fn the_keys_pass_over_what_nobody_can_choose(cx: &mut TestAppContext) {
    let mut view = page(cx, |page| {
        page.count = 6;
        page.unavailable = vec![0, 2, 3, 5];
        page.chosen = "1".into();
    });
    focus(&mut view);
    // Closed, they choose.
    view.press("down");
    assert_eq!(chosen(&view), "4");
    view.press("down");
    assert_eq!(chosen(&view), "4", "none after it can be chosen");
    view.press("home");
    assert_eq!(chosen(&view), "1");
    view.press("up");
    assert_eq!(chosen(&view), "1", "nor before it");
    // Open, they point.
    view.press("enter");
    view.press("down");
    assert_eq!(chosen(&view), "1");
    view.press("enter");
    assert_eq!(chosen(&view), "4");
    // A press on one that cannot be chosen does nothing, and the list stays.
    view.click("choice");
    let picks = view.read(|page, _| page.picks);
    view.click("choice-option-2");
    assert_eq!(view.read(|page, _| page.picks), picks);
    assert!(is_open(&mut view));
    let of = |view: &mut ViewTest<Page>, id: &str| {
        let mut all = view.elements().into_iter();
        all.find(|own| own.id == id).expect("it is drawn").states
    };
    assert_eq!(of(&mut view, "choice-option-2"), ["disabled"]);
    assert_eq!(of(&mut view, "choice-option-1"), [""; 0]);
}

#[gpui::test]
fn with_nothing_chosen_the_keys_start_at_an_end(cx: &mut TestAppContext) {
    for (key, first) in [("down", "0"), ("up", "3"), ("home", "0"), ("end", "3")] {
        let mut view = page(cx, |page| page.chosen = "none".into());
        focus(&mut view);
        view.press(key);
        assert_eq!(chosen(&view), first, "{key}");
    }
    let mut view = page(cx, |page| page.chosen = "none".into());
    focus(&mut view);
    view.press("enter");
    view.press("enter");
    assert_eq!(chosen(&view), "0", "an open list points at the first");
}

/// A list of thousands is a dozen rows high, draws those alone and follows the keys.
#[gpui::test]
fn a_long_list_scrolls(cx: &mut TestAppContext) {
    let mut view = page(cx, |page| page.count = 4_000);
    view.click("choice");
    let rows = shown(&mut view);
    assert!(rows.contains(&0) && rows.len() <= SHOWN + 2, "{rows:?}");
    let height = f32::from(view.bounds("choice-option-0").size.height);
    assert_eq!(height, ROW);
    view.press("end");
    let rows = shown(&mut view);
    assert!(rows.contains(&3_999) && !rows.contains(&0), "{rows:?}");
    view.press("up");
    view.press("enter");
    assert_eq!(chosen(&view), "3998");
    // It opens where the chosen one is.
    view.click("choice");
    assert!(shown(&mut view).contains(&3_998));
}

#[test]
fn a_list_goes_where_it_has_room() {
    let at = |count, above: f32, below: f32| {
        let Place { above, shown } = place(count, above * ROW, below * ROW);
        (above, shown)
    };
    assert_eq!(at(3, 20.0, 20.0), (false, 3));
    assert_eq!(at(13, 20.0, 20.0), (false, SHOWN));
    assert_eq!(at(4, 20.0, 4.0), (false, 4), "they fit below");
    assert_eq!(at(4, 20.0, 3.9), (true, 4), "and there no more");
    assert_eq!(at(40, 5.0, 3.0), (true, 5));
    assert_eq!(at(40, 3.0, 5.0), (false, 5));
    assert_eq!(at(40, 5.5, 5.0), (false, 5), "as many on both sides");
    assert_eq!(at(40, 0.5, -1.0), (false, 1), "one, whatever the room");
}

/// A program that gives pairs, made in place or collected, names no type for it.
#[test]
fn a_pair_is_an_option() {
    let listed = select("listed", vec![("a".into(), "A".into())], "a");
    let first = SelectOption::from(("a".into(), "A".into()));
    assert_eq!(listed.options.count(), 1);
    assert_eq!(listed.options.option(0), first);
    let hours = (0..2).map(|at| (at.to_string().into(), format!("{at}:00").into()));
    let collected = select("collected", hours.collect(), "a");
    let second = SelectOption::from(("1".into(), "1:00".into()));
    assert_eq!(collected.options.option(1), second);
}

/// The bounds of the options on screen, together.
fn options(view: &mut ViewTest<Page>) -> Bounds<Pixels> {
    let rows = shown(view).into_iter();
    let all: Vec<_> = rows
        .map(|at| view.bounds(&format!("choice-option-{at}")))
        .collect();
    let (first, rest) = all.split_first().expect("the list is open");
    rest.iter().fold(*first, |all, own| all.union(own))
}

#[gpui::test]
fn near_the_bottom_it_opens_above_its_control(cx: &mut TestAppContext) {
    for (top, above) in [(0.0, false), (500.0, true)] {
        let mut view = page(cx, |page| (page.count, page.top) = (6, top));
        let own = view.bounds("choice");
        view.click("choice");
        let options = options(&mut view);
        assert_eq!(shown(&mut view).len(), 6);
        if above {
            assert!(options.bottom() < own.top(), "{options:?} over {own:?}");
        } else {
            assert!(options.top() > own.bottom(), "{options:?} over {own:?}");
        }
        // A second press on the control is its own.
        view.click("choice");
        assert!(!is_open(&mut view));
        assert_eq!(view.read(|page, _| page.picks), 0);
    }
}

/// With little room on both sides the list is lower, and still leaves the control in sight.
#[gpui::test]
fn in_a_low_window_the_list_is_lower(cx: &mut TestAppContext) {
    // Above the control there are 100px, and below it a little less.
    let mut view = page_in(cx, 200.0, |page| (page.count, page.top) = (40, 100.0));
    let own = view.bounds("choice");
    view.click("choice");
    assert_eq!(shown(&mut view).first(), Some(&0));
    let list = options(&mut view);
    assert!(
        list.bottom() < own.top() || list.top() > own.bottom(),
        "{list:?}"
    );
    view.press("end");
    view.press("enter");
    assert_eq!(chosen(&view), "39", "the keys go through all of them");
    // Too low for one option on either side: one is shown all the same, in the window.
    let mut view = page_in(cx, 50.0, |page| page.count = 40);
    focus(&mut view);
    view.press("enter");
    assert!(!shown(&mut view).is_empty());
    let first = view.bounds("choice-option-0");
    assert!(
        first.top() >= px(0.0) && first.bottom() <= px(50.0),
        "{first:?}"
    );
    view.press("down");
    view.press("enter");
    assert_eq!(chosen(&view), "1");
}

/// The options change while the list is open.
fn change(view: &mut ViewTest<Page>, change: impl FnOnce(&mut Page)) {
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
    view.settle();
}

#[gpui::test]
fn enter_chooses_only_what_can_be_chosen(cx: &mut TestAppContext) {
    let pointing_at_3 = |cx: &mut TestAppContext| {
        let mut view = page(cx, |_| {});
        focus(&mut view);
        view.press("enter");
        view.press("end");
        view
    };
    // Nobody can choose it any more: it stays pointed at, and Enter does nothing.
    let mut view = pointing_at_3(cx);
    change(&mut view, |page| page.unavailable = vec![3]);
    view.press("enter");
    assert_eq!((chosen(&view), is_open(&mut view)), ("0".into(), true));
    change(&mut view, |page| page.unavailable.clear());
    view.press("enter");
    assert_eq!((chosen(&view), is_open(&mut view)), ("3".into(), false));
    // It went: nothing is pointed at until a key does.
    let mut view = pointing_at_3(cx);
    change(&mut view, |page| page.count = 2);
    view.press("enter");
    assert_eq!((chosen(&view), is_open(&mut view)), ("0".into(), true));
    view.press("up");
    view.press("enter");
    assert_eq!(chosen(&view), "1");
}

#[gpui::test]
fn a_list_whose_options_all_go_closes(cx: &mut TestAppContext) {
    let mut view = page(cx, |_| {});
    view.click("choice");
    assert!(is_open(&mut view));
    change(&mut view, |page| page.count = 0);
    assert!(!is_open(&mut view));
    change(&mut view, |page| page.count = 4);
    assert!(!is_open(&mut view), "it does not come back by itself");
}

#[gpui::test]
fn an_option_says_its_place_among_all(cx: &mut TestAppContext) {
    let mut view = page(cx, |page| page.count = 4_000);
    view.click("choice");
    let mut all = view.elements().into_iter();
    let own = all.find(|own| own.id == "choice-option-3").expect("drawn");
    assert_eq!(own.position, Some((4, 4_000)));
}

/// What is drawn over the part of the control that a scroller cuts is not the control.
#[gpui::test]
fn a_press_where_the_control_is_cut_closes_its_list(cx: &mut TestAppContext) {
    struct Cut;
    impl Render for Cut {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let options: Vec<(SharedString, SharedString)> = vec![("a".into(), "A".into())];
            let inside = div()
                .absolute()
                .w(px(200.0))
                .child(select("choice", options, "a"));
            div()
                .size_full()
                .child(div().relative().h(px(20.0)).overflow_hidden().child(inside))
        }
    }
    let mut view = ViewTest::open(cx, (600.0, 600.0), |_, _| Cut);
    let open = |view: &mut ViewTest<Cut>| view.layers().len();
    for (y, closes) in [(10.0, true), (30.0, true)] {
        if open(&mut view) == 0 {
            let at = point(px(50.0), px(10.0));
            view.cx().simulate_click(at, gpui::Modifiers::none());
            view.settle();
        }
        assert_eq!(open(&mut view), 1);
        let at = point(px(50.0), px(y));
        view.cx().simulate_click(at, gpui::Modifiers::none());
        view.settle();
        assert_eq!(open(&mut view) == 0, closes, "at {y}");
    }
}

#[gpui::test]
fn a_disabled_select_takes_neither_a_press_nor_the_focus(cx: &mut TestAppContext) {
    let mut view = page(cx, |_| {});
    view.click("choice");
    assert!(is_open(&mut view));
    let set = |view: &mut ViewTest<Page>, disabled: bool| {
        view.update(|page, _, cx| {
            page.disabled = disabled;
            cx.notify();
        });
        view.settle();
    };
    set(&mut view, true);
    assert!(!is_open(&mut view), "its list goes");
    view.click("choice");
    assert!(!is_open(&mut view));
    view.update(|_, window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    view.settle();
    assert_eq!(view.focused_control().as_deref(), Some("after"));
    let mut all = view.elements().into_iter();
    let own = all.find(|own| own.id == "choice").expect("it is drawn");
    assert_eq!(own.states, ["collapsed", "disabled"]);
    set(&mut view, false);
    assert!(!is_open(&mut view), "and does not come back by itself");
    view.click("choice");
    assert!(is_open(&mut view));
}

#[gpui::test]
fn a_caption_stands_above_the_options(cx: &mut TestAppContext) {
    let mut view = page(cx, |page| page.caption = Some("Whose it is"));
    view.click("choice");
    let mut all = view.elements().into_iter();
    let own = all.find(|own| own.id == "choice-caption").expect("drawn");
    assert_eq!(own.name.as_deref(), Some("Whose it is"));
    assert_eq!(own.role, Some(Role::Label));
    assert!(own.bounds.bottom() <= view.bounds("choice-option-0").top());
}

#[gpui::test]
fn a_press_on_the_control_of_an_open_list_closes_it(cx: &mut TestAppContext) {
    let mut view = page(cx, |_| {});
    view.click("choice");
    assert!(is_open(&mut view));
    view.click("choice");
    assert!(!is_open(&mut view));
    // One anywhere else does too.
    view.click("choice");
    view.click("after");
    assert!(!is_open(&mut view));
}

#[gpui::test]
fn a_select_without_options_does_not_open(cx: &mut TestAppContext) {
    let mut view = page(cx, |page| page.count = 0);
    view.click("choice");
    assert!(!is_open(&mut view));
    for key in ["down", "up", "enter"] {
        view.press(key);
    }
    assert!(!is_open(&mut view));
    assert_eq!(view.read(|page, _| page.picks), 0);
}
