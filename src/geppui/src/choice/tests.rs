//! The lines that a person chooses: by pointer over all of a line and by key, what each is to
//! assistive technology, and words that wrap in a narrow place.
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};

use super::{any_of, choices, one_of};
use crate::testing::ViewTest;

const LONG: &str = "Everybody, also those who come later and who are not here yet";

/// Who may come: nobody, some of two, or everybody.
struct Guests {
    width: f32,
    who: usize,
    some: [bool; 2],
    off: bool,
    heard: Vec<(usize, bool)>,
}

impl Render for Guests {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let one = |n: usize, id: &'static str, label: &'static str| {
            let chosen = cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                this.who = n;
                this.heard.push((n, *on));
                cx.notify();
            });
            one_of(id, label, self.who == n).on_choose(move |on, w, cx| chosen(&on, w, cx))
        };
        let any = |n: usize, id: &'static str, label: &'static str| {
            let chosen = cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                this.some[n] = *on;
                this.heard.push((10 + n, *on));
                cx.notify();
            });
            any_of(id, label, self.some[n]).on_choose(move |on, w, cx| chosen(&on, w, cx))
        };
        let some = one(1, "some", "Some of them").disabled(self.off);
        div().w(px(self.width)).child(
            choices("guests", "Who may come")
                .child(one(0, "nobody", "Nobody"))
                .child(some.detail("Choose below."))
                .child(any(0, "ana", "Ana"))
                .child(any(1, "bia", "Bia"))
                .child(one(2, "everybody", LONG)),
        )
    }
}

fn open(cx: &mut TestAppContext) -> ViewTest<Guests> {
    ViewTest::open(cx, (640.0, 300.0), |_, _| Guests {
        width: 600.0,
        who: 0,
        some: [false; 2],
        off: false,
        heard: Vec::new(),
    })
}

fn heard(view: &mut ViewTest<Guests>) -> Vec<(usize, bool)> {
    view.update(|guests, _, _| std::mem::take(&mut guests.heard))
}

#[gpui::test]
fn a_press_anywhere_in_a_line_chooses_it(cx: &mut TestAppContext) {
    let mut view = open(cx);
    // The middle of the line is over its words or past them, not over the mark.
    for (id, does) in [
        ("some", vec![(1, true)]),
        ("ana", vec![(10, true)]),
        ("ana", vec![(10, false)]),
        ("bia", vec![(11, true)]),
        ("everybody", vec![(2, true)]),
        ("everybody", vec![]),
    ] {
        view.click(id);
        assert_eq!(heard(&mut view), does, "{id}");
    }
    let (line, group) = (view.bounds("some"), view.bounds("guests"));
    assert_eq!(line.size.width, group.size.width);
}

#[gpui::test]
fn a_key_chooses_the_line_that_has_the_focus(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.update(|_, window, cx| window.focus_next(cx));
    for (id, key, does) in [
        ("nobody", "enter", vec![]),
        ("some", "space", vec![(1, true)]),
        ("ana", "enter", vec![(10, true)]),
        ("bia", "space", vec![(11, true)]),
        ("everybody", "enter", vec![(2, true)]),
    ] {
        assert_eq!(view.focused_control().as_deref(), Some(id));
        view.press(key);
        assert_eq!(heard(&mut view), does, "{id}");
        view.update(|_, window, cx| window.focus_next(cx));
    }
}

#[gpui::test]
fn each_line_says_what_it_is_and_whether_it_is_chosen(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.click("ana");
    let shown = view.elements();
    let of = |id: &str| {
        let one = shown.iter().find(|one| one.id.as_ref() == id).unwrap();
        let name = one.name.clone().unwrap_or_default().to_string();
        (one.role, name, one.states.contains(&"on"))
    };
    use gpui::Role::{CheckBox, Group, RadioButton};
    assert_eq!(of("guests"), (Some(Group), "Who may come".into(), false));
    assert_eq!(of("nobody"), (Some(RadioButton), "Nobody".into(), true));
    assert_eq!(of("everybody"), (Some(RadioButton), LONG.into(), false));
    assert_eq!(of("ana"), (Some(CheckBox), "Ana".into(), true));
    assert_eq!(of("bia"), (Some(CheckBox), "Bia".into(), false));
    let some = shown.iter().find(|one| one.id.as_ref() == "some").unwrap();
    assert_eq!(some.description.as_deref(), Some("Choose below."));
}

#[gpui::test]
fn a_line_that_is_off_takes_no_press_and_no_focus(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.update(|guests, _, cx| {
        guests.off = true;
        cx.notify();
    });
    view.click("some");
    assert_eq!(heard(&mut view), []);
    view.click("nobody");
    view.update(|_, window, cx| window.focus_next(cx));
    assert_eq!(view.focused_control().as_deref(), Some("ana"));
    let shown = view.elements();
    let some = shown.iter().find(|one| one.id.as_ref() == "some").unwrap();
    assert!(some.states.contains(&"disabled"), "{:?}", some.states);
}

#[gpui::test]
fn the_words_wrap_in_a_narrow_place(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let (one, all) = (view.bounds("nobody"), view.bounds("everybody"));
    assert_eq!(one.size.height, all.size.height);
    view.update(|guests, _, cx| {
        guests.width = 160.0;
        cx.notify();
    });
    let all = view.bounds("everybody");
    assert!(all.size.height > one.size.height * 2.0, "{all:?}");
    assert_eq!(all.size.width, view.bounds("guests").size.width);
}
