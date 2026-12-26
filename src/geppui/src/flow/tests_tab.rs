//! Tab through the controls of a flow, those of the parts that are not built too.
use std::rc::Rc;

use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Styled,
    TestAppContext, Window, div, px,
};

use super::tests::{Page, Parts, assert_full, page, state, top_of, wheel};
use super::{FlowState, flow};
use crate::layers;
use crate::testing::ViewTest;

/// Forty parts of 30px, seven of them in a view, with two buttons in each of `acts`.
fn buttons_in(cx: &mut TestAppContext, acts: &[u64]) -> ViewTest<Page> {
    let parts = Parts::new(40, 30.0);
    parts.acts.borrow_mut().extend(acts);
    page(cx, &parts)
}

fn focus(view: &mut ViewTest<Page>) -> String {
    view.focused_control().map_or_else(String::new, Into::into)
}

/// The control that has the focus after each press of `key`, until it is on `last`.
pub(super) fn walk(view: &mut ViewTest<Page>, key: &str, last: &str) -> Vec<String> {
    let mut on = Vec::new();
    while on.last().is_none_or(|on| on != last) {
        view.press(key);
        on.push(focus(view));
        assert!(on.len() < 100, "{on:?}");
        assert!(view.exists(on.last().expect("one was pushed")), "{on:?}");
        assert_full(view);
    }
    on
}

/// The buttons that are walked through, in the order of the parts; the flow itself, which has no
/// registered name, between them and the first button.
fn all(acts: &[u64]) -> Vec<String> {
    let inside = acts
        .iter()
        .flat_map(|key| ["first", "last"].map(|which| format!("{which}-{key}")));
    inside.collect()
}

const FAR: [u64; 6] = [0, 1, 12, 25, 26, 39];

#[gpui::test]
fn tab_goes_through_every_control_in_order(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &FAR);
    view.click("before");
    // The flow is a stop itself, before its parts.
    view.press("tab");
    let on = walk(&mut view, "tab", "after");
    assert_eq!(on[..12], all(&FAR));
    assert_eq!(on.len(), 13);
    let mut back = walk(&mut view, "shift-tab", "first-0");
    back.reverse();
    assert_eq!(back, all(&FAR));
}

#[gpui::test]
fn a_second_key_goes_on_from_the_control(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &FAR);
    view.click("last-1");
    // No frame is drawn between them but those that a key draws itself.
    let tab = gpui::Keystroke::parse("tab").expect("a key");
    for _ in 0..3 {
        let tab = tab.clone();
        view.cx().update(|window, cx| {
            window.dispatch_keystroke(tab, cx);
        });
    }
    view.settle();
    assert_eq!(focus(&mut view), "first-25");
}

#[gpui::test]
fn a_mark_never_keeps_the_focus(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &FAR);
    view.click("last-1");
    // The control that the key was to come to goes before the next frame.
    let key = |view: &mut ViewTest<Page>, name: &'static str, stay: &[u64]| {
        let key = gpui::Keystroke::parse(name).expect("a key");
        let parts = view.read(|page, _| page.parts.clone());
        view.cx().update(|window, cx| {
            window.dispatch_keystroke(key, cx);
            *parts.acts.borrow_mut() = stay.iter().copied().collect();
            window.refresh();
        });
        view.settle();
        focus(view)
    };
    assert_eq!(
        key(&mut view, "tab", &[0, 1, 39]),
        "first-39",
        "the next one there"
    );
    view.click("before");
    wheel(&mut view, 9_000.0);
    view.click("last-1");
    assert_eq!(
        key(&mut view, "tab", &[0, 1]),
        "after",
        "what is after the flow"
    );
    // Backward, from below a gap that is empty by then.
    let mut view = buttons_in(cx, &[5]);
    view.press("end");
    wheel(&mut view, -9_000.0);
    view.click("after");
    assert_ne!(key(&mut view, "shift-tab", &[]), "after");
    assert!(!view.exists("first-5"));
}

#[gpui::test]
fn tab_brings_no_more_into_view_than_it_has_to(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &[0, 12]);
    view.click("last-0");
    view.press("tab");
    assert_eq!(focus(&mut view), "first-12");
    assert_eq!(top_of(&mut view, 12), px(170.0));
    view.press("shift-tab");
    assert_eq!(focus(&mut view), "last-0");
    assert_eq!(top_of(&mut view, 0), px(0.0));
}

#[gpui::test]
fn a_control_that_is_cut_comes_into_view(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &[1, 7]);
    wheel(&mut view, -15.0);
    assert_eq!(top_of(&mut view, 7), px(195.0));
    view.click("last-1");
    view.press("tab");
    assert_eq!(focus(&mut view), "first-7");
    let (button, items) = (view.bounds("first-7"), view.bounds("items"));
    assert!(button.bottom() <= items.bottom(), "{button:?}");
    assert!(top_of(&mut view, 7) > px(150.0), "and no farther than that");
}

#[gpui::test]
fn the_held_part_has_its_place_in_the_order(cx: &mut TestAppContext) {
    let acts = [2, 20, 38];
    let mut view = buttons_in(cx, &acts);
    // The keyboard is in part 20, and the view is at the end, then at the start.
    let far = |view: &mut ViewTest<Page>, wheel_by: f32| {
        view.update(|page, _, cx| {
            page.state.scroll_to(20, crate::list::ScrollTo::Top);
            page.held = Some(20);
            cx.notify();
        });
        view.click("first-20");
        wheel(view, wheel_by);
        assert_eq!(focus(view), "first-20", "it is built");
        assert!(!state(view).visible_range().contains(&20));
    };
    for (away, key, next) in [
        (-9_000.0, "tab", "last-20"),
        (-9_000.0, "shift-tab", "last-2"),
        (9_000.0, "shift-tab", "last-2"),
    ] {
        far(&mut view, away);
        view.press(key);
        assert_eq!(focus(&mut view), next);
    }
    far(&mut view, 9_000.0);
    view.press("tab");
    view.press("tab");
    assert_eq!(focus(&mut view), "first-38");
    assert_full(&mut view);
}

#[gpui::test]
fn a_part_left_for_later_is_on_the_way(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &[0, 2, 4]);
    view.update(|page, _, cx| {
        page.parts.later.borrow_mut().insert(2);
        cx.notify();
    });
    view.click("last-0");
    assert!(!view.exists("first-2"));
    view.press("tab");
    view.update(|page, _, cx| {
        page.parts.later.borrow_mut().clear();
        cx.notify();
    });
    assert_eq!(focus(&mut view), "first-2");
    view.press("tab");
    view.press("tab");
    assert_eq!(focus(&mut view), "first-4");
}

#[gpui::test]
fn without_controls_no_mark_is_in_the_way(cx: &mut TestAppContext) {
    let mut view = buttons_in(cx, &[]);
    view.click("before");
    view.press("tab");
    view.press("tab");
    assert_eq!(focus(&mut view), "after");
}

/// Nothing but a flow, which is no stop of Tab itself, in something that hears the keys.
struct Alone {
    state: FlowState,
    parts: Rc<Parts>,
    heard: usize,
}

impl Render for Alone {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let around = div()
            .on_key_down(cx.listener(|page, e: &KeyDownEvent, window, cx| {
                match e.keystroke.key.as_str() {
                    "tab" => layers::focus_next(window, cx),
                    _ => page.heard += 1,
                }
            }))
            .size_full()
            .child(flow("items", &self.state, self.parts.clone()));
        div().size_full().child(around)
    }
}

/// The only control of a window goes before the key comes to it: the keyboard stays in the flow, and
/// goes on from there when there is a control again.
#[gpui::test]
fn the_flow_has_the_focus_that_nothing_else_takes(cx: &mut TestAppContext) {
    let parts = Parts::new(40, 30.0);
    parts.acts.borrow_mut().insert(25);
    let own = parts.clone();
    let mut view = ViewTest::open(cx, (300.0, 200.0), move |_, _| Alone {
        state: FlowState::new(),
        parts: own,
        heard: 0,
    });
    view.cx().update(|window, cx| {
        layers::focus_next(window, cx);
        parts.acts.borrow_mut().clear();
        window.refresh();
    });
    view.settle();
    assert!(view.update(|_, window, cx| window.focused(cx).is_some()));
    assert_eq!(view.focused_control(), None);
    view.press("x");
    assert_eq!(view.read(|page, _| page.heard), 1, "what it is in hears it");
    parts.acts.borrow_mut().insert(30);
    view.update(|_, _, cx| cx.notify());
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("first-30"));
    view.assert_quiet();
}
