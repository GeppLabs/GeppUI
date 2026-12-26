//! What a view costs: which frames a move asks for, and when a place draws the content.
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, StyleRefinement, Styled,
    TestAppContext, Window, div, px,
};

use super::tests_program::{
    Desk, Leaf, change, close, desk, focus_field, move_to, names, open, probes, set, text,
};
use super::{View, in_place, modal};
use crate::AutomationId;
use crate::testing::{RenderProbe, ViewTest};

/// Draws the window again and nothing of the view.
fn repeat(view: &mut ViewTest<Desk>, (window, content): &(RenderProbe, RenderProbe)) {
    window.take();
    content.take();
    view.update(|_, _, cx| cx.notify());
    assert_eq!((window.take(), content.take()), (1, 0));
}

#[gpui::test]
fn a_parent_drawn_again_does_not_draw_the_view(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for modal in [false, true] {
        if modal {
            open(&mut view);
        }
        let probes = probes(&mut view);
        repeat(&mut view, &probes);
        assert!(view.exists("notes-content"));
        // Its own change draws it once.
        change(&mut view, |_| {});
        assert_eq!(probes.1.take(), 1, "a modal: {modal}");
    }
}

/// The framework repeats what stands where it stood with the opacity it had, so an entrance draws
/// the content in each of its frames.
#[gpui::test]
fn the_entrance_of_a_modal_draws_the_view_in_each_frame(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.update_appearance(|appearance| appearance.reduced_motion = false);
    open(&mut view);
    let (_, content) = probes(&mut view);
    for step in 1..7 {
        view.elapse(Duration::from_millis(20));
        assert!(content.take() > 0, "step {step}");
    }
    view.elapse(Duration::from_secs(1));
    let probes = probes(&mut view);
    repeat(&mut view, &probes);
}

/// What a place repeats hears the keyboard and the pointer as what it drew does.
#[gpui::test]
fn a_repeated_view_hears_the_person(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for (modal, typed) in [(false, "ab"), (true, "abab")] {
        if modal {
            open(&mut view);
        }
        view.click("notes-field");
        view.type_text("a");
        let probes = probes(&mut view);
        repeat(&mut view, &probes);
        view.type_text("b");
        assert_eq!(text(&view), typed);
        // The pointer is on the control already, so the press is the first that it hears.
        view.hover("notes-first");
        repeat(&mut view, &probes);
        view.click("notes-first");
        assert!(view.exists("other-modal"), "a modal: {modal}");
        view.press("escape");
        assert!(!view.exists("other-modal"));
    }
}

#[gpui::test]
fn a_view_at_rest_requests_no_frame(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.assert_quiet();
    move_to(&mut view, "right");
    view.assert_quiet();
    open(&mut view);
    view.assert_quiet();
    close(&mut view);
    view.assert_quiet();
}

#[gpui::test]
fn a_move_draws_the_window_once(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    let (window, _) = probes(&mut view);
    move_to(&mut view, "right");
    assert_eq!(window.take(), 1);
    move_to(&mut view, "right");
    assert_eq!(window.take(), 0, "it is there already");
    open(&mut view);
    assert_eq!(window.take(), 2, "the second frame has the focus inside");
    open(&mut view);
    assert_eq!(window.take(), 0, "it is a modal already");
    close(&mut view);
    assert_eq!(window.take(), 1, "the focus goes back in the same frame");
    close(&mut view);
    assert_eq!(window.take(), 0, "it is no modal");
    // With the focus in the view there is none to move.
    view.update(|desk, window, cx| focus_field(desk, window, cx));
    window.take();
    open(&mut view);
    assert_eq!(window.take(), 1);
    close(&mut view);
    assert_eq!(window.take(), 1);
}

#[gpui::test]
fn a_view_is_at_rest_after_the_entrance_of_its_modal(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.update_appearance(|appearance| appearance.reduced_motion = false);
    open(&mut view);
    let entering = view.bounds("notes-modal");
    view.advance(Duration::from_secs(1));
    assert_ne!(view.bounds("notes-modal"), entering, "it came in moving");
    view.assert_quiet();
    let probes = probes(&mut view);
    repeat(&mut view, &probes);
}

/// The framework tells assistive technology only of what a frame draws.
#[gpui::test]
fn assistive_technology_finds_a_view_that_did_not_change(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.cx().simulate_accessibility_activation();
    set(&mut view, |_| {});
    let told = |view: &mut ViewTest<Desk>| {
        let tree = view.cx().update(|window, _| window.debug_a11y_tree_json());
        tree.expect("the window tells assistive technology what it shows")
    };
    assert!(told(&mut view).contains("notes-first"));
    view.update(|_, _, cx| cx.notify());
    let told = told(&mut view);
    for id in ["opener", "Notes", "notes-first"] {
        assert!(told.contains(id), "{id} is missing");
    }
}

/// A part of the window that repeats what it drew, with the area `side`.
struct Side(View);

impl Render for Side {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let place = in_place(&self.0, "side").elsewhere(|_, _, _| {
            let stands_in = div().automation_id("side-elsewhere");
            stands_in.size_full()
        });
        div().size_full().child(place)
    }
}

type Act = Box<dyn FnOnce(&View, &mut Window, &mut App)>;

/// A window that acts on its view as it draws, with the areas `side` and `main`.
struct Shell {
    view: View,
    side: Entity<Side>,
    act: Option<Act>,
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(act) = self.act.take() {
            act(&self.view, window, cx);
        }
        let area = |id: &'static str| div().automation_id(id).w(px(100.0)).h(px(100.0));
        let side = self.side.clone();
        let side = side.cached(StyleRefinement::default().size_full());
        div()
            .size_full()
            .child(area("side").child(side))
            .child(area("main").child(in_place(&self.view, "main")))
            .child(modal(&self.view))
    }
}

fn shell(cx: &mut TestAppContext) -> ViewTest<Shell> {
    ViewTest::open(cx, (320.0, 300.0), |_, cx| {
        let leaf = cx.new(|_| Leaf);
        let view = View::new("leaf", "Leaf", leaf, "side", cx);
        let side = cx.new(|_| Side(view.clone()));
        Shell {
            view,
            side,
            act: None,
        }
    })
}

/// Has the program do `act` while the window is drawn. The framework hears nothing then of what is
/// to be drawn again.
fn in_a_draw(view: &mut ViewTest<Shell>, act: impl FnOnce(&View, &mut Window, &mut App) + 'static) {
    view.update(|shell, _, cx| {
        shell.act = Some(Box::new(act));
        cx.notify();
    });
    view.assert_quiet();
}

#[gpui::test]
fn a_view_that_moves_while_the_window_is_drawn_leaves_its_old_place(cx: &mut TestAppContext) {
    let mut view = shell(cx);
    type Move = fn(&View, &mut Window, &mut App);
    let ways: [(Move, &str); 3] = [
        (|view, window, cx| view.open_modal(window, cx), "leaf-modal"),
        (|view, window, cx| view.close_modal(window, cx), "side"),
        (|view, window, cx| view.move_to("main", window, cx), "main"),
    ];
    for (moves, to) in ways {
        in_a_draw(&mut view, moves);
        assert_eq!(names(&mut view, "leaf").len(), 1, "{to}");
        let shown = view.bounds("leaf").center();
        assert!(view.bounds(to).contains(&shown), "{to}");
        assert_eq!(view.exists("side-elsewhere"), to != "side", "{to}");
    }
}

/// The area would not draw the view for the change around it.
#[gpui::test]
fn a_title_that_changes_while_the_window_is_drawn_is_the_views_name(cx: &mut TestAppContext) {
    let mut view = shell(cx);
    in_a_draw(&mut view, |view, _, cx| view.set_title("One", cx));
    assert_eq!(names(&mut view, "leaf"), ["One"]);
    view.update(|shell, window, cx| shell.view.clone().open_modal(window, cx));
    in_a_draw(&mut view, |view, _, cx| view.set_title("Two", cx));
    assert_eq!(names(&mut view, "leaf-modal"), ["Two"]);
}
