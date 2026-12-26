//! A select over a source of its own options: how many of them are made.
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use super::list::SHOWN;
use super::{SelectOption, SelectOptions, select_from};
use crate::testing::ViewTest;

/// So many options, each valued by its place, counted from `first`; the odd ones cannot be chosen now.
struct Numbers {
    first: Cell<usize>,
    count: Cell<usize>,
    made: Cell<usize>,
}

impl SelectOptions for Numbers {
    fn count(&self) -> usize {
        self.count.get()
    }
    fn option(&self, index: usize) -> SelectOption {
        assert!(index < self.count.get());
        self.made.update(|made| made + 1);
        let own = index + self.first.get();
        let pair = (format!("{own}").into(), format!("Option {own}").into());
        SelectOption::from(pair).disabled(own % 2 == 1)
    }
    fn index_of(&self, value: &SharedString) -> Option<usize> {
        let index = value.parse::<usize>().ok()?.checked_sub(self.first.get());
        index.filter(|index| *index < self.count.get())
    }
}

struct Page {
    numbers: Rc<Numbers>,
    chosen: SharedString,
    draws: usize,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draws += 1;
        let numbers = self.numbers.clone();
        let choice = select_from("choice", numbers, self.chosen.clone());
        let choice = choice.on_change(cx.listener(|page, value: &SharedString, _, cx| {
            page.chosen = value.clone();
            cx.notify();
        }));
        div().w(px(200.0)).child(choice)
    }
}

fn page(cx: &mut TestAppContext, count: usize) -> ViewTest<Page> {
    ViewTest::open(cx, (600.0, 600.0), |_, _| Page {
        numbers: Rc::new(Numbers {
            first: Cell::default(),
            count: Cell::new(count),
            made: Cell::default(),
        }),
        chosen: "4000".into(),
        draws: 0,
    })
}

/// The options that were made and the frames that were drawn since the last look.
fn take(view: &mut ViewTest<Page>) -> (usize, usize) {
    view.update(|page, _, _| (page.numbers.made.take(), std::mem::take(&mut page.draws)))
}

#[gpui::test]
fn a_closed_select_makes_one_option(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    let (made, draws) = take(&mut view);
    assert_eq!(made, draws, "the chosen one, for each frame");
    // With nothing chosen, none.
    view.update(|page, _, cx| {
        page.chosen = "none of them".into();
        cx.notify();
    });
    let (made, draws) = take(&mut view);
    assert_eq!((made, draws > 0), (0, true));
}

#[gpui::test]
fn an_open_select_makes_the_options_in_view(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    view.click("choice");
    assert!(view.exists("choice-option-4000"));
    take(&mut view);
    view.update(|_, _, cx| cx.notify());
    let (made, draws) = take(&mut view);
    // The chosen one, the first one, which is measured twice for the height of all, and those in
    // view, of which one more is there in part.
    assert!(made <= draws * (SHOWN + 4), "{made} in {draws}");
}

#[gpui::test]
fn the_keys_ask_for_the_options_that_they_pass(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    view.update(|_, window, cx| window.focus_next(cx));
    view.press("down");
    assert_eq!(view.read(|page, _| page.chosen.clone()), "4002");
    view.press("up up");
    assert_eq!(view.read(|page, _| page.chosen.clone()), "3998");
    let (made, draws) = take(&mut view);
    // Two that were passed and the one that is told, for each key.
    assert!(made <= draws + 9, "{made} in {draws}");
}

/// The options change after a frame, and the person presses what they see.
#[gpui::test]
fn a_press_chooses_the_option_that_was_drawn(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    view.click("choice");
    let at = view.bounds("choice-option-4002").center();
    view.hover("choice-option-4002");
    let left = MouseButton::Left;
    view.cx().simulate_mouse_down(at, left, Modifiers::none());
    // Nothing is drawn from here until the button is up.
    view.read(|page, _| page.numbers.first.set(100));
    view.cx().simulate_mouse_up(at, left, Modifiers::none());
    view.settle();
    assert_eq!(view.read(|page, _| page.chosen.clone()), "4002");
}

/// Most of the options go after a frame, the chosen one with them, and the person opens the list of
/// that frame.
#[gpui::test]
fn a_list_opens_over_the_options_that_are_left(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    let at = view.bounds("choice").center();
    view.hover("choice");
    let left = MouseButton::Left;
    view.cx().simulate_mouse_down(at, left, Modifiers::none());
    view.read(|page, _| page.numbers.count.set(100));
    view.cx().simulate_mouse_up(at, left, Modifiers::none());
    view.settle();
    assert!(view.exists("choice-option-0") && !view.exists("choice-option-4000"));
}

#[gpui::test]
fn a_key_goes_on_from_where_the_chosen_option_is_now(cx: &mut TestAppContext) {
    let mut view = page(cx, 5_000);
    view.update(|_, window, cx| window.focus_next(cx));
    // The window is drawn again as the keyboard comes into use, so the key that counts is a later one.
    view.press("f1");
    let draws = view.read(|page, _| page.draws);
    view.read(|page, _| page.numbers.first.set(100));
    view.press("down");
    assert_eq!(view.read(|page, _| page.draws), draws + 1);
    assert_eq!(view.read(|page, _| page.chosen.clone()), "4002");
}
