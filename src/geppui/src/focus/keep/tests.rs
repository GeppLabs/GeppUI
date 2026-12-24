//! What has the keyboard when the focused element leaves the screen, and when it comes back.
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, Modifiers, MouseButton,
    ParentElement, Render, Styled, Subscription, TestAppContext, Window, div,
    prelude::FluentBuilder, px,
};

use super::super::handle;
use super::keep;
use crate::button;
use crate::testing::ViewTest;

/// A window with a button beside a frame, and in the frame a box with a button. The window and
/// the frame can have the focus and note each Escape they hear, the frame each press as well.
struct Room {
    home: FocusHandle,
    frame: FocusHandle,
    framed: bool,
    boxed: bool,
    /// The button in the box is turned off.
    off: bool,
    /// The window has one more button while it has the focus itself.
    shy: bool,
    kept: bool,
    heard: Vec<&'static str>,
    /// How often a frame was drawn with the focus just come to the frame.
    came: usize,
    _came: Subscription,
}

impl Room {
    fn new(kept: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let frame = cx.focus_handle();
        Self {
            home: cx.focus_handle(),
            framed: true,
            boxed: true,
            off: false,
            shy: false,
            kept,
            heard: Vec::new(),
            came: 0,
            _came: cx.on_focus(&frame, window, |this, _, _| this.came += 1),
            frame,
        }
    }
}

impl Render for Room {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.kept {
            keep(&self.home, window, cx);
        }
        let hears = |name| {
            cx.listener(move |this: &mut Self, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    this.heard.push(name);
                    cx.stop_propagation();
                }
            })
        };
        let shy = self.shy && self.home.is_focused(window);
        let inside = button("inside").label("Inside").disabled(self.off);
        let pressed = cx.listener(|this, _, _, _| this.heard.push("press"));
        let frame = div()
            .size(px(120.0))
            .track_focus(&self.frame)
            .on_key_down(hears("frame"))
            .on_mouse_down(MouseButton::Left, pressed)
            .when(self.boxed, |el| el.child(inside));
        div()
            .track_focus(&self.home)
            .on_key_down(hears("home"))
            .child(button("beside").label("Beside"))
            .when(shy, |el| el.child(button("shy").label("Shy")))
            .when(self.framed, |el| el.child(frame))
    }
}

/// The window, the active one, with the focus on the button in the box.
fn open(cx: &mut TestAppContext, kept: bool) -> ViewTest<Room> {
    let mut view = ViewTest::open(cx, (320.0, 200.0), |window, cx| Room::new(kept, window, cx));
    view.activate();
    view.click("inside");
    view.update(|room, _, _| room.heard.clear());
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
    view
}

fn show(view: &mut ViewTest<Room>, framed: bool, boxed: bool) {
    view.update(|room, _, cx| {
        (room.framed, room.boxed) = (framed, boxed);
        cx.notify();
    });
}

fn heard(view: &mut ViewTest<Room>) -> Vec<&'static str> {
    view.update(|room, _, _| std::mem::take(&mut room.heard))
}

/// Who hears an Escape now.
fn escape(view: &mut ViewTest<Room>) -> Vec<&'static str> {
    view.press("escape");
    heard(view)
}

#[gpui::test]
fn without_it_the_keys_reach_nothing(cx: &mut TestAppContext) {
    let mut view = open(cx, false);
    assert_eq!(escape(&mut view), ["frame"]);
    show(&mut view, true, false);
    assert_eq!(escape(&mut view), [""; 0]);
}

#[gpui::test]
fn the_nearest_place_still_on_screen_takes_the_focus(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, true, false);
    assert!(view.update(|room, window, _| room.frame.is_focused(window)));
    // A frame was drawn that shows where the focus is.
    assert_eq!(view.read(|room, _| room.came), 1);
    assert_eq!(escape(&mut view), ["frame"]);
}

#[gpui::test]
fn the_window_takes_it_when_nothing_around_is_left(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, false, false);
    assert!(view.update(|room, window, _| room.home.is_focused(window)));
    assert_eq!(escape(&mut view), ["home"]);
}

/// What stands in goes before a frame was drawn with the focus on it, which the framework tells
/// nobody.
#[gpui::test]
fn the_window_takes_it_when_what_stands_in_goes_at_once(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    view.update(|room, window, cx| {
        room.boxed = false;
        cx.notify();
        // One frame is drawn between the two.
        cx.on_next_frame(window, |room, _, cx| {
            room.framed = false;
            cx.notify();
        });
    });
    assert_eq!(view.read(|room, _| room.came), 0);
    assert!(view.update(|room, window, _| room.home.is_focused(window)));
    assert_eq!(escape(&mut view), ["home"]);
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
}

/// The handle of the last call is the one that counts, also for a window that got another
/// outermost element while the first one stood in.
#[gpui::test]
fn the_window_s_own_handle_may_change(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    let moves = |view: &mut ViewTest<Room>| {
        view.update(|room, _, cx| {
            room.home = cx.focus_handle();
            cx.notify();
        });
    };
    moves(&mut view);
    show(&mut view, false, false);
    assert_eq!(escape(&mut view), ["home"]);
    moves(&mut view);
    assert_eq!(escape(&mut view), ["home"]);
}

/// A button that is there only while the window itself has the focus goes as it takes it. It is
/// given the focus back once, and not again and again.
#[gpui::test]
fn what_goes_with_the_focus_does_not_come_and_go(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    view.update(|room, window, cx| {
        room.shy = true;
        window.focus(&room.home.clone(), cx);
    });
    assert!(view.exists("shy"));
    view.click("shy");
    assert!(view.update(|room, window, _| room.home.is_focused(window)));
    view.assert_quiet();
    assert_eq!(escape(&mut view), ["home"]);
}

/// The button is still there to see, and hears no key while it is off.
#[gpui::test]
fn a_control_turned_off_has_the_focus_again_when_it_is_on(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    let turn = |view: &mut ViewTest<Room>, off| {
        view.update(|room, _, cx| {
            room.off = off;
            cx.notify();
        });
    };
    turn(&mut view, true);
    assert!(view.exists("inside"));
    assert_eq!(escape(&mut view), ["frame"]);
    turn(&mut view, false);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
}

#[gpui::test]
fn a_press_on_what_stands_in_is_no_move(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    let at = view.bounds("inside").center();
    show(&mut view, true, false);
    view.cx().simulate_click(at, Modifiers::none());
    view.settle();
    assert_eq!(heard(&mut view), ["press"]);
    assert!(view.update(|room, window, _| room.frame.is_focused(window)));
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
}

#[gpui::test]
fn a_window_always_has_a_focus(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    view.update(|_, window, cx| window.blur(cx));
    assert_eq!(escape(&mut view), ["frame"]);
    view.assert_quiet();
}

#[gpui::test]
fn what_left_takes_the_focus_back_when_it_comes_again(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, true, false);
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
    // What stood in for it leaves too, and is back before it.
    show(&mut view, true, false);
    show(&mut view, false, false);
    show(&mut view, true, false);
    assert!(view.update(|room, window, _| room.home.is_focused(window)));
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
}

#[gpui::test]
fn a_focus_moved_meanwhile_stays(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, true, false);
    view.click("beside");
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("beside"));
    // It is over: the place that stood in has the focus for itself now.
    view.update(|room, window, cx| window.focus(&room.frame.clone(), cx));
    assert!(view.update(|room, window, _| room.frame.is_focused(window)));
}

#[gpui::test]
fn a_control_given_the_focus_before_it_comes_has_it_then(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    view.update(|room, window, cx| window.focus(&room.home.clone(), cx));
    show(&mut view, true, false);
    let home = view.read(|room, _| room.home.clone());
    let cx = view.cx();
    cx.update(|window, cx| window.focus(&handle("inside", window, cx), cx));
    // The window has it in that very frame.
    assert!(cx.update(|window, _| home.is_focused(window)));
    view.settle();
    assert_eq!(escape(&mut view), ["home"]);
    show(&mut view, true, true);
    assert_eq!(view.focused_control().as_deref(), Some("inside"));
}

/// Another element was given the focus while neither was on screen.
#[gpui::test]
fn the_last_one_given_the_focus_has_it_when_both_come(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, false, false);
    view.update(|room, window, cx| window.focus(&room.frame.clone(), cx));
    assert_eq!(escape(&mut view), ["home"]);
    show(&mut view, true, true);
    assert!(view.update(|room, window, _| room.frame.is_focused(window)));
}

#[gpui::test]
fn a_window_at_rest_asks_for_no_frame_while_something_is_away(cx: &mut TestAppContext) {
    let mut view = open(cx, true);
    show(&mut view, true, false);
    view.assert_quiet();
}
