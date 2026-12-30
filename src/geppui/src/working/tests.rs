use std::time::Duration;

use gpui::{
    Context, IntoElement, ParentElement, Pixels, Render, Role, Styled, TestAppContext, Window, div,
    px,
};

use super::{fades, moves, working};
use crate::testing::{ViewTest, appearance};

/// Ten marks in a place this high, of which each takes 18px, and how often they were drawn.
struct Ten(usize, Pixels);

impl Render for Ten {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0 += 1;
        let place = div().h(self.1).overflow_hidden();
        place.children((0..10).map(|index| working(format!("mark-{index}"), "Working")))
    }
}

/// Ten marks in the active window, with the motion that the appearance of the tests is without.
fn open(cx: &mut TestAppContext) -> ViewTest<Ten> {
    let mut view = ViewTest::open(cx, (200.0, 400.0), |_, _| Ten(0, px(200.0)));
    view.activate();
    view.update_appearance(|own| own.reduced_motion = false);
    assert!(view.update(|_, window, cx| moves(window, cx)));
    view
}

#[gpui::test]
fn ten_marks_draw_nothing_again(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let shown = view.elements();
    let own = shown.iter().find(|own| own.id == "mark-9").expect("shown");
    assert_eq!(own.role, Some(Role::Status));
    assert_eq!(own.name.as_deref(), Some("Working"));
    still_quiet(&mut view);
}

/// Nor do those that are out of view, which the framework leaves out of a frame.
#[gpui::test]
fn marks_out_of_view_draw_nothing_again(cx: &mut TestAppContext) {
    let mut view = open(cx);
    view.update(|page, _, cx| {
        page.1 = px(0.0);
        cx.notify();
    });
    still_quiet(&mut view);
}

/// Nothing is drawn or asked for in two seconds.
fn still_quiet(view: &mut ViewTest<Ten>) {
    let draws = view.read(|page, _| page.0);
    for _ in 0..20 {
        // No timer and no frame of a view: the framework moves them in the frame that it has.
        view.assert_quiet();
        view.cx()
            .executor()
            .advance_clock(Duration::from_millis(100));
        view.settle();
    }
    assert_eq!(view.read(|page, _| page.0), draws);
}

#[gpui::test]
fn they_are_still_where_motion_is_not_for(cx: &mut TestAppContext) {
    let mut view = open(cx);
    let moves = |view: &mut ViewTest<Ten>| view.update(|_, window, cx| moves(window, cx));
    let draws = view.read(|page, _| page.0);
    view.deactivate();
    assert!(!moves(&mut view));
    assert!(
        view.read(|page, _| page.0) > draws,
        "drawn as they are then"
    );
    view.activate();
    assert!(moves(&mut view));
    view.update_appearance(|own| own.reduced_motion = true);
    assert!(!moves(&mut view));
    view.update_appearance(|own| {
        *own = appearance();
        own.reduced_motion = false;
        own.clock.freeze(Some(0.0));
    });
    assert!(!moves(&mut view));
}

#[test]
fn a_window_shows_them_ten_times_in_a_second_at_the_most() {
    for index in 0..3 {
        let fades = format!("{:?}", fades(index));
        assert!(fades.contains("min_frame_interval: Some(100ms)"), "{fades}");
    }
}
