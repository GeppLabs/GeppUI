//! A flow that stays at its end while parts come there: what ends that, and what begins it again.
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, Pixels, TestAppContext, point, px};

use super::tests::{Page, Parts, assert_full, page, state, top_of, wheel};
use crate::automation::Shown;
use crate::list::ScrollTo;
use crate::testing::ViewTest;

const TO_END: &str = "items-to-end";

/// What a person does.
type Act = dyn Fn(&mut ViewTest<Page>);

/// So many parts of 60px in a flow that stays at its end, which has not changed yet.
fn follows(cx: &mut TestAppContext, count: usize) -> (ViewTest<Page>, Rc<Parts>) {
    let parts = Parts::new(count, 60.0);
    let own = parts.clone();
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.news = Some(0);
        page.state.scroll_to_end();
        cx.notify();
    });
    assert!(state(&view).is_following());
    parts.take_frames();
    (view, own)
}

/// Another part comes at the end, or the last one is another height, and the program says so.
fn comes(view: &mut ViewTest<Page>, change: impl FnOnce(&Parts)) {
    view.update(|page, _, cx| {
        change(&page.parts);
        page.news = page.news.map(|news| news + 1);
        cx.notify();
    });
}

fn to_end(view: &mut ViewTest<Page>) -> Option<Shown> {
    let shown = view.elements();
    shown.into_iter().find(|own| own.id == TO_END)
}

#[gpui::test]
fn it_stays_at_its_end(cx: &mut TestAppContext) {
    let (mut view, parts) = follows(cx, 500);
    comes(&mut view, |parts| parts.edit(|keys| keys.push(600)));
    assert_eq!(top_of(&mut view, 600), px(140.0));
    for height in [90.0, 250.0, 251.0] {
        comes(&mut view, |parts| {
            parts.are(move |key| if key == 600 { height } else { 60.0 });
        });
        assert_eq!(top_of(&mut view, 600), px(200.0 - height));
        assert_full(&mut view);
    }
    assert_eq!(parts.take_frames().len(), 4, "a frame for each");
    view.assert_quiet();
    // A view that gets lower, as when the field below it gets higher, shows it too.
    view.update(|page, _, cx| {
        page.height = Some(120.0);
        cx.notify();
    });
    assert_eq!(top_of(&mut view, 600), px(120.0 - 251.0));
    assert!(to_end(&mut view).is_none(), "the end is in view");
}

/// Nobody sent it to the end: it was in view from the first frame on.
#[gpui::test]
fn a_short_one_is_followed_from_its_beginning(cx: &mut TestAppContext) {
    let parts = Parts::new(2, 60.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.news = Some(0);
        cx.notify();
    });
    for last in 2..6 {
        comes(&mut view, |parts| parts.edit(|keys| keys.push(last)));
        let bottom = top_of(&mut view, last) + px(60.0);
        assert_eq!(bottom, px(200.0).min(px(60.0 * (last as f32 + 1.0))));
    }
    // One that begins away from its end is not, and nothing came there since.
    let parts = Parts::new(500, 60.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.news = Some(7);
        cx.notify();
    });
    assert!(!state(&view).is_following());
    let control = to_end(&mut view).expect("the end is out of view");
    assert_eq!(control.description, None);
}

/// After `act` nothing in view moves: neither when something comes at the end, nor when a part above
/// it gets another height.
fn leaves(cx: &mut TestAppContext, act: impl FnOnce(&mut ViewTest<Page>)) {
    let (mut view, _) = follows(cx, 500);
    act(&mut view);
    assert!(!state(&view).is_following());
    let first = state(&view).visible_range().start as u64;
    let top = top_of(&mut view, first);
    for height in [90.0, 250.0] {
        comes(&mut view, |parts| {
            parts.are(move |key| if key >= 499 { height } else { 60.0 });
            parts.edit(|keys| {
                let news = 1_000 + keys.len() as u64;
                keys.push(news);
                keys.insert(0, news + 1_000);
            });
        });
        assert_eq!(top_of(&mut view, first), top);
    }
    assert!(!state(&view).is_following());
    let control = to_end(&mut view).expect("the end is out of view");
    assert_eq!(control.description.as_deref(), Some("New below"));
    view.assert_quiet();
}

#[gpui::test]
fn the_first_thing_done_in_it_ends_that(cx: &mut TestAppContext) {
    leaves(cx, |view| wheel(view, 0.25));
    leaves(cx, |view| {
        view.update(|page, window, cx| window.focus(&page.focus, cx));
        view.press("up");
    });
    // The arrow of the bar.
    leaves(cx, |view| {
        let bar = view.bounds("items");
        let at = point(bar.right() - px(7.0), bar.top() + px(4.0));
        view.cx().simulate_click(at, Modifiers::none());
        view.settle();
    });
    // A press on a part, though it does nothing.
    leaves(cx, |view| view.click("part-498"));
    // The keyboard comes to a control in it.
    leaves(cx, |view| {
        view.update(|page, _, cx| {
            page.parts.acts.borrow_mut().insert(499);
            cx.notify();
        });
        view.click("after");
        view.press("shift-tab");
        assert_eq!(view.focused_control().as_deref(), Some("last-499"));
    });
    // A key for a control that had the keyboard before.
    leaves(cx, |view| {
        view.update(|page, _, cx| {
            page.parts.acts.borrow_mut().insert(499);
            cx.notify();
        });
        view.click("first-499");
        wheel(view, -10.0);
        assert!(state(view).is_following());
        view.press("a");
    });
    // The program goes elsewhere.
    leaves(cx, |view| {
        view.update(|page, _, cx| {
            page.state.scroll_to_key(490, ScrollTo::Top);
            assert!(!page.state.is_following());
            cx.notify();
        });
        assert_eq!(top_of(view, 490), px(0.0));
    });
}

#[gpui::test]
fn what_is_done_elsewhere_does_not(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    let acts: [&Act; 4] = [
        &|view| view.click("after"),
        &|view| view.press("a enter"),
        &|view| view.hover("part-498"),
        // Already there, and further down.
        &|view| wheel(view, -10.0),
    ];
    for act in acts {
        act(&mut view);
        assert!(state(&view).is_following());
    }
    // The flow itself has the keyboard, and the key is not for it.
    view.update(|page, window, cx| window.focus(&page.focus, cx));
    view.press("a");
    assert!(state(&view).is_following());
    comes(&mut view, |parts| parts.edit(|keys| keys.push(600)));
    assert_eq!(top_of(&mut view, 600), px(140.0));
}

#[gpui::test]
fn whoever_comes_back_to_the_end_follows_again(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    let mut last = 600;
    let mut follows_after = |view: &mut ViewTest<Page>, act: &Act| {
        wheel(view, 500.0);
        // They say 100px and are 60: less is below than it seems.
        comes(view, |parts| parts.edit(|keys| keys.extend(last..last + 3)));
        assert!(!state(view).is_following());
        assert!(to_end(view).is_some());
        act(view);
        assert!(state(view).is_following());
        assert!(to_end(view).is_none());
        last += 3;
        assert_eq!(top_of(view, last - 1), px(140.0));
        comes(view, |parts| parts.edit(|keys| keys.push(last)));
        assert_eq!(top_of(view, last), px(140.0));
        last += 1;
    };
    follows_after(&mut view, &|view| {
        // One that goes past what is built shows what comes next, and does not leap over it.
        wheel(view, -400.0);
        wheel(view, -9_000.0);
    });
    follows_after(&mut view, &|view| {
        view.update(|page, window, cx| window.focus(&page.focus, cx));
        view.press("end");
    });
    follows_after(&mut view, &|view| view.click(TO_END));
    follows_after(&mut view, &|view| {
        view.update(|page, _, cx| {
            page.state.scroll_to_end();
            cx.notify();
        });
    });
}

/// The person reads down past what was built, and what comes next is there: the end by the estimates
/// is no end.
#[gpui::test]
fn the_end_by_the_estimates_is_not_the_end(cx: &mut TestAppContext) {
    let (mut view, parts) = follows(cx, 500);
    parts.are(|key| if key > 499 { 1_000.0 } else { 60.0 });
    wheel(&mut view, 60.0);
    comes(&mut view, |parts| parts.edit(|keys| keys.push(600)));
    wheel(&mut view, -1_000.0);
    assert!(!state(&view).is_following());
    let top = top_of(&mut view, 600);
    assert!(top >= px(0.0), "its beginning was passed over: {top:?}");
}

#[gpui::test]
fn the_control_leaves_the_keyboard_where_it_is(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    view.click("before");
    wheel(&mut view, 500.0);
    let (list, control) = (view.bounds("items"), view.bounds(TO_END));
    assert_eq!(control.size.width, px(32.0));
    assert!((control.center().x - (list.left() + px(142.5))).abs() < px(1.0));
    assert_eq!(control.bottom(), list.bottom() - px(12.0));
    view.click(TO_END);
    assert_eq!(view.focused_control().as_deref(), Some("before"));
    // One that the keyboard came to is gone when it has done what it does: the flow has the keys.
    wheel(&mut view, 500.0);
    view.click("after");
    view.press("shift-tab");
    assert_eq!(view.focused_control().as_deref(), Some(TO_END));
    view.press("enter");
    assert!(state(&view).is_following());
    let has_it = view.update(|page, window, _| page.focus.is_focused(window));
    assert!(has_it);
    // The wheel goes on over it.
    wheel(&mut view, 500.0);
    view.hover(TO_END);
    let first = state(&view).visible_range().start as u64;
    let was = top_of(&mut view, first);
    let at = view.bounds(TO_END).center();
    super::tests::wheel_at(&mut view, at, 30.0);
    assert_eq!(top_of(&mut view, first), was + px(30.0));
}

/// Presses the button at its middle, has `change` happen while it is down, and lets it go there.
fn press_while(view: &mut ViewTest<Page>, id: &str, change: impl FnOnce(&Parts)) -> Pixels {
    let at = view.bounds(id).center();
    let (held, none) = (MouseButton::Left, Modifiers::none());
    view.cx().simulate_mouse_down(at, held, none);
    comes(view, change);
    let top = view.bounds(id).center().y - at.y;
    view.cx().simulate_mouse_up(at, held, none);
    view.settle();
    top
}

#[gpui::test]
fn a_press_ends_on_what_it_began_on(cx: &mut TestAppContext) {
    let (mut view, parts) = follows(cx, 500);
    parts.acts.borrow_mut().extend([497, 498, 499]);
    view.update(|_, _, cx| cx.notify());
    // What is above it in view gets higher, some goes there, and more comes below.
    let moved = press_while(&mut view, "last-498", |parts| {
        parts.are(|key| if key == 497 { 95.0 } else { 60.0 });
        parts.edit(|keys| {
            keys.push(600);
            keys.remove(496);
        });
    });
    assert_eq!(moved, px(0.0));
    assert_eq!(parts.clicked.take(), ["last-498"]);
    // It holds that part no longer: the first in view stays again.
    let first = state(&view).visible_range().start;
    let first = view.read(|page, _| page.parts.keys.borrow()[first]);
    let top = top_of(&mut view, first);
    comes(&mut view, |parts| {
        parts.are(|key| if key == 497 { 120.0 } else { 60.0 })
    });
    assert_eq!(top_of(&mut view, first), top);
    // Something comes between the first one in view and the one that is pressed.
    let moved = press_while(&mut view, "last-498", |parts| {
        parts.edit(|keys| {
            let at = keys
                .iter()
                .position(|key| *key == 498)
                .expect("it is there");
            keys.insert(at, 700);
        });
    });
    assert_eq!(moved, px(0.0));
    assert_eq!(parts.clicked.take(), ["last-498"]);
    // It goes itself, and what is there instead is not pressed.
    let was = view.bounds("last-498").center();
    view.cx()
        .simulate_mouse_down(was, MouseButton::Left, Modifiers::none());
    comes(&mut view, |parts| {
        parts.edit(|keys| keys.retain(|key| *key != 498))
    });
    let there = view.bounds("last-499");
    assert!(there.contains(&was) || !view.exists("last-498"));
    view.cx()
        .simulate_mouse_up(was, MouseButton::Left, Modifiers::none());
    view.settle();
    assert!(parts.clicked.take().is_empty());
}

#[gpui::test]
fn a_part_comes_into_view_by_its_key(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    let mut goes = |key, to| {
        view.update(|page, _, cx| {
            // It is elsewhere by the time of the frame.
            page.parts
                .edit(|keys| keys.insert(0, 10_000 + keys.len() as u64));
            page.state.scroll_to_key(key, to);
            cx.notify();
        });
        view.exists(&format!("part-{key}"))
            .then(|| top_of(&mut view, key))
    };
    assert_eq!(goes(20, ScrollTo::Top), Some(px(0.0)));
    assert_eq!(goes(300, ScrollTo::Center), Some(px(70.0)));
    assert_eq!(goes(301, ScrollTo::Nearest), Some(px(130.0)));
    // There is none, and nothing moves.
    assert_eq!(goes(9_999, ScrollTo::Top), None);
    assert_eq!(top_of(&mut view, 301), px(130.0));
}

/// The program has more after the last part, or not any more.
fn goes_on(view: &mut ViewTest<Page>, name: Option<&'static str>) {
    view.update(|page, _, cx| {
        page.goes_on = name;
        cx.notify();
    });
}

#[gpui::test]
fn where_the_program_has_more_the_control_asks_for_it(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    goes_on(&mut view, Some("To the latest"));
    // It is at the end, and the control is there all the same.
    assert!(!state(&view).is_following());
    assert_eq!(top_of(&mut view, 499), px(140.0));
    let control = to_end(&mut view).expect("it stands at the end too");
    assert_eq!(control.name.as_deref(), Some("To the latest"));
    // What comes below moves nothing and is not told, and a press only calls.
    comes(&mut view, |parts| parts.edit(|keys| keys.push(600)));
    assert_eq!(top_of(&mut view, 499), px(140.0));
    assert_eq!(to_end(&mut view).and_then(|own| own.description), None);
    view.click(TO_END);
    assert_eq!(view.read(|page, _| page.pressed.take()), 1);
    assert_eq!(top_of(&mut view, 499), px(140.0));
    assert!(!state(&view).is_following());
    // The key goes to the end of what is there, and follows nothing from there either.
    view.update(|page, window, cx| window.focus(&page.focus.clone(), cx));
    view.press("end");
    assert_eq!(top_of(&mut view, 600), px(140.0));
    comes(&mut view, |parts| parts.edit(|keys| keys.push(601)));
    assert_eq!(top_of(&mut view, 600), px(140.0));
    assert_eq!(view.read(|page, _| page.pressed.take()), 0);
    // The press ended the wait for the name that the pointer over the control would show.
    view.advance(std::time::Duration::from_millis(500));
    view.assert_quiet();
}

/// The flow stays nowhere then, and a press is one as in any other.
#[gpui::test]
fn where_the_program_has_more_a_press_ends_on_what_it_began_on(cx: &mut TestAppContext) {
    let (mut view, parts) = follows(cx, 500);
    parts.acts.borrow_mut().insert(498);
    goes_on(&mut view, Some("To the latest"));
    let moved = press_while(&mut view, "last-498", |parts| {
        parts.edit(|keys| keys.insert(498, 700));
    });
    assert_eq!(moved, px(0.0));
    assert_eq!(parts.clicked.take(), ["last-498"]);
    // It is held no longer than that: the first in view stays where it is.
    let first = state(&view).visible_range().start;
    let first = view.read(|page, _| page.parts.keys.borrow()[first]);
    let top = top_of(&mut view, first);
    comes(&mut view, |parts| {
        parts.edit(|keys| keys.insert(498, 701));
    });
    assert_eq!(top_of(&mut view, first), top);
}

/// The control may go with what it calls, so the flow has the keyboard from then on.
#[gpui::test]
fn a_key_on_the_control_of_more_leaves_the_focus_in_the_flow(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    goes_on(&mut view, Some("To the latest"));
    view.update(|_, window, cx| {
        let own = crate::focus::handle(TO_END, window, cx);
        window.focus(&own, cx);
    });
    view.press("enter");
    assert_eq!(view.read(|page, _| page.pressed.take()), 1);
    assert!(view.update(|page, window, _| page.focus.is_focused(window)));
}

#[gpui::test]
fn once_the_program_has_no_more_the_end_is_the_end(cx: &mut TestAppContext) {
    let (mut view, _) = follows(cx, 500);
    goes_on(&mut view, Some("To the latest"));
    goes_on(&mut view, None);
    // Its end is in view, so it stays there again.
    assert!(state(&view).is_following());
    assert!(to_end(&mut view).is_none());
    comes(&mut view, |parts| parts.edit(|keys| keys.push(600)));
    assert_eq!(top_of(&mut view, 600), px(140.0));
    // Higher up it is where it was, and the control scrolls.
    wheel(&mut view, 500.0);
    goes_on(&mut view, Some("To the latest"));
    let first = state(&view).visible_range().start as u64;
    let was = top_of(&mut view, first);
    goes_on(&mut view, None);
    assert_eq!(top_of(&mut view, first), was);
    assert!(!state(&view).is_following());
    let control = to_end(&mut view).expect("the end is out of view");
    assert_eq!(control.name.as_deref(), Some("Go to the end"));
    view.click(TO_END);
    assert_eq!(top_of(&mut view, 600), px(140.0));
    assert!(state(&view).is_following());
    assert_eq!(view.read(|page, _| page.pressed.take()), 0);
}
