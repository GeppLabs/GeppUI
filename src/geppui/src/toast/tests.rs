//! The toast: how its message is said, and what a press on it does.
use gpui::{
    Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, Role, ScrollDelta,
    ScrollEvent, ScrollHandle, StatefulInteractiveElement, Styled, TestAppContext, Window,
    accesskit::Live, div, point, px,
};

use super::toast;
use crate::testing::ViewTest;
use crate::{Announce, button};

/// A window with a toast of this message, or with none, and how it is asked to be said.
struct Page(Option<&'static str>, Option<Announce>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let note = self.0.map(|message| {
            let note = toast("note", message, 0.0);
            match self.1 {
                Some(how) => note.announce(how),
                None => note,
            }
        });
        div().size_full().children(note)
    }
}

#[gpui::test]
fn a_toast_is_a_status_that_is_said_when_it_comes_or_changes(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (800.0, 600.0), |_, _| Page(None, None));
    assert!(!view.exists("note"));
    for message in ["Saved", "Copied"] {
        view.update(|page, _, cx| {
            page.0 = Some(message);
            cx.notify();
        });
        let shown = view.elements();
        let note = shown.iter().find(|e| e.id == "note").expect("the toast");
        assert_eq!(note.name.as_deref(), Some(message));
        assert_eq!(
            (note.role, note.live),
            (Some(Role::Status), Some(Live::Polite))
        );
    }
    // Another element says it.
    view.update(|page, _, cx| {
        page.1 = Some(Announce::Quiet);
        cx.notify();
    });
    let shown = view.elements();
    let note = shown.iter().find(|e| e.id == "note").expect("the toast");
    assert_eq!(note.live, Some(Live::Off));
}

/// A list that scrolls, with a button at its top, and a toast over a part of both.
struct Under {
    pressed: usize,
    scroll: ScrollHandle,
}

impl Render for Under {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = button("wide").label("Wide").width(700.0).height(60.0, 8.0);
        let wide = wide.on_click(cx.listener(|page, _, _, _| page.pressed += 1));
        let list = div().id("list").size_full().overflow_y_scroll();
        let list = list.track_scroll(&self.scroll).child(wide);
        div()
            .size_full()
            .child(list.child(div().h(px(2_000.0))))
            .child(toast("note", "Saved", 540.0))
    }
}

#[gpui::test]
fn a_press_on_a_toast_goes_to_nothing_under_it(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (800.0, 600.0), |_, _| Under {
        pressed: 0,
        scroll: ScrollHandle::new(),
    });
    let (note, wide) = (view.bounds("note"), view.bounds("wide"));
    let on_both = note.intersect(&wide).center();
    assert!(note.contains(&on_both) && wide.contains(&on_both));
    view.cx().simulate_click(on_both, Modifiers::none());
    assert_eq!(view.read(|page, _| page.pressed), 0);
    // All around it the button is there.
    let (left, right) = (note.left() - px(1.0), note.right() + px(1.0));
    for x in [left, right] {
        let beside = point(x, on_both.y);
        assert!(wide.contains(&beside));
        view.cx().simulate_click(beside, Modifiers::none());
    }
    assert_eq!(view.read(|page, _| page.pressed), 2);
    // The wheel scrolls the list with the pointer on the toast.
    view.cx().simulate_event(ScrollEvent {
        position: on_both,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-30.0))),
        ..Default::default()
    });
    view.settle();
    assert_eq!(view.read(|page, _| page.scroll.offset().y), px(-30.0));
}
