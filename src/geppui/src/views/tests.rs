//! A view in the areas of a program: which place has it, and what a move keeps.
use gpui::{
    App, AppContext, Context, Focusable, IntoElement, ParentElement, Render, Styled,
    TestAppContext, Window, div, point, prelude::FluentBuilder, px, uniform_list,
};

use super::tests_program::{
    Desk, Leaf, area, change, close, desk, focused, move_to, names, open, place, set, text,
};
use super::{Place, View, in_place};
use crate::testing::ViewTest;
use crate::{AutomationId, Band, layer};

/// The ids of the places that show something else.
fn elsewhere(view: &mut ViewTest<Desk>) -> Vec<&'static str> {
    let shown = ["left-elsewhere", "right-elsewhere"].into_iter();
    shown.filter(|id| view.exists(id)).collect()
}

fn scrolled(view: &ViewTest<Desk>) -> f32 {
    view.read(|desk, cx| desk.content.read(cx).scroll.offset().y.into())
}

#[gpui::test]
fn moving_a_view_keeps_its_state(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.type_text("one two");
    view.press("shift-left shift-left");
    change(&mut view, |notes| {
        notes.scroll.set_offset(point(px(0.0), px(-70.0)));
    });
    type Move = fn(&mut ViewTest<Desk>);
    let moves: [(Move, Place); 4] = [
        (|view| move_to(view, "right"), area("right")),
        (open, Place::Modal),
        (close, area("right")),
        (|view| move_to(view, "left"), area("left")),
    ];
    for (moves, to) in moves {
        moves(&mut view);
        assert_eq!(place(&view), to);
        assert_eq!((text(&view), scrolled(&view)), ("one two".into(), -70.0));
        // All of it is on screen there, the list with its eighth row at the top.
        let shows = match &to {
            Place::Area(area) => view.bounds(area),
            _ => view.bounds("notes-modal"),
        };
        let (content, list) = (view.bounds("notes-content"), view.bounds("notes-list-box"));
        assert!(shows.contains(&content.center()), "{to:?}");
        assert!(shows.contains(&view.bounds("notes-field").center()));
        assert!(content.contains(&list.center()));
        assert_eq!(view.bounds("notes-row-7").top(), list.top(), "{to:?}");
    }
    // The two letters chosen before the moves are still chosen, and one step brings them back.
    view.type_text("X");
    assert_eq!(text(&view), "one tX");
    view.press("ctrl-z");
    assert_eq!(text(&view), "one two");
}

#[gpui::test]
fn a_view_is_live_in_one_place_only(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    let live = |view: &mut ViewTest<Desk>, area: &str| {
        assert_eq!(names(view, "notes"), ["Notes"]);
        let content = view.bounds("notes-content");
        assert_eq!(view.bounds("notes"), content);
        let area = view.bounds(area);
        assert_eq!(content, area, "the view fills its place");
    };
    live(&mut view, "left");
    move_to(&mut view, "right");
    live(&mut view, "right");
    assert_eq!(elsewhere(&mut view), ["left-elsewhere"]);
    open(&mut view);
    assert_eq!(names(&mut view, "notes"), [""], "the dialog has the name");
    assert_eq!(elsewhere(&mut view), ["left-elsewhere", "right-elsewhere"]);
    let (modal, content) = (view.bounds("notes-modal"), view.bounds("notes-content"));
    assert!(modal.contains(&content.center()));
    close(&mut view);
    live(&mut view, "right");
}

#[gpui::test]
fn of_two_places_of_one_name_the_first_has_the_view(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    for areas in [vec!["left", "left"], vec!["left", "right", "left"]] {
        set(&mut view, |desk| desk.areas = areas.clone());
        assert_eq!(names(&mut view, "notes"), ["Notes"]);
        let shown = view.bounds("notes");
        let others = view.elements().into_iter();
        let others = others.filter(|shown| shown.id == "left-elsewhere");
        let others: Vec<_> = others.map(|other| other.bounds.top()).collect();
        assert_eq!(others.len(), 1);
        assert!(shown.top() < others[0], "the second shows something else");
    }
    // The other has it as soon as the first is gone, in that very frame.
    set(&mut view, |desk| desk.areas = vec!["left"]);
    assert_eq!(names(&mut view, "notes"), ["Notes"]);
    assert_eq!(elsewhere(&mut view), [""; 0]);
}

#[gpui::test]
fn the_old_place_shows_the_callers_placeholder(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    assert_eq!(elsewhere(&mut view), ["right-elsewhere"]);
    assert_eq!(names(&mut view, "right-elsewhere"), [r#"Area("left")"#]);
    open(&mut view);
    assert_eq!(names(&mut view, "left-elsewhere"), ["Modal"]);
    let (stands_in, place) = (view.bounds("left-elsewhere"), view.bounds("left"));
    assert_eq!(stands_in, place, "it is laid out in the place");
    move_to(&mut view, "right");
    assert_eq!(names(&mut view, "left-elsewhere"), [r#"Area("right")"#]);
}

/// Neither an area with the view nor the area it goes to is on screen.
#[gpui::test]
fn a_place_that_is_gone_keeps_the_state(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("notes-field");
    view.type_text("kept");
    set(&mut view, |desk| desk.areas.clear());
    assert!(!view.exists("notes"));
    assert_eq!(place(&view), area("left"));
    move_to(&mut view, "right");
    assert!(!view.exists("notes"));
    set(&mut view, |desk| desk.areas = vec!["right"]);
    assert_eq!(view.bounds("notes"), view.bounds("right"));
    assert_eq!(text(&view), "kept");
    // What had the focus as it left has it again.
    assert_eq!(focused(&mut view), "notes-field");
}

/// The framework scrolls a box no further than it has something to show, in each place.
#[gpui::test]
fn a_list_that_grows_loses_its_scroll(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    change(&mut view, |notes| notes.fills = true);
    change(&mut view, |notes| {
        notes.scroll.set_offset(point(px(0.0), px(-200.0)));
    });
    move_to(&mut view, "right");
    assert_eq!(scrolled(&view), -200.0, "the places are of one size");
    open(&mut view);
    assert_eq!(scrolled(&view), 0.0, "all of the list is on screen");
    close(&mut view);
    assert_eq!(scrolled(&view), 0.0, "it does not come back");
}

/// A panel over the window that the program draws in a layer of its own is an area like any other.
#[gpui::test]
fn a_panel_that_floats_over_the_window_is_a_place(cx: &mut TestAppContext) {
    struct Program(View, bool);
    impl Render for Program {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let docked = div().automation_id("docked").size_full();
            let panel = div().automation_id("floating").absolute();
            let panel = panel.left(px(40.0)).top(px(30.0)).w(px(100.0)).h(px(80.0));
            let panel = panel.child(in_place(&self.0, "floating"));
            let docked = docked.child(in_place(&self.0, "docked"));
            let program = div().size_full().child(docked);
            program.when(self.1, |el| el.child(layer("panel", Band::new(5), panel)))
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let leaf = cx.new(|_| Leaf);
        Program(View::new("leaf", "Leaf", leaf, "docked", cx), false)
    });
    assert_eq!(view.bounds("leaf"), view.bounds("docked"));
    view.update(|program, window, cx| {
        program.1 = true;
        program.0.clone().move_to("floating", window, cx);
    });
    assert_eq!(names(&mut view, "leaf"), ["Leaf"]);
    assert_eq!(view.bounds("leaf"), view.bounds("floating"));
    let layers = view.layers().into_iter();
    let layers: Vec<_> = layers.map(|(id, _)| id.to_string()).collect();
    assert_eq!(layers, ["panel"]);
    view.click("floating");
    let focused = |program: &mut Program, window: &mut Window, cx: &mut Context<Program>| {
        program.0.focus_handle(cx).is_focused(window)
    };
    assert!(view.update(focused), "a press there is in the view");
}

/// The list lays its first row out once more, to measure it.
#[gpui::test]
fn a_place_in_a_list_has_the_view(cx: &mut TestAppContext) {
    struct Rows(View);
    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let view = self.0.clone();
            let rows = uniform_list("rows", 2, move |range, _: &mut Window, _: &mut App| {
                let row = |at: usize| {
                    let row = div().automation_id(format!("row-{at}"));
                    let place = in_place(&view, ["first", "second"][at]);
                    row.h(px(60.0)).w_full().child(place)
                };
                range.map(row).collect::<Vec<_>>()
            });
            div().size_full().child(rows.size_full())
        }
    }
    let mut view = ViewTest::open(cx, (320.0, 200.0), |_, cx| {
        let leaf = cx.new(|_| Leaf);
        Rows(View::new("leaf", "Leaf", leaf, "first", cx))
    });
    for row in ["row-0", "row-1"] {
        let copies = view.elements().into_iter();
        let copies = copies.filter(|shown| shown.id == "leaf");
        let copies: Vec<_> = copies.map(|shown| shown.bounds).collect();
        assert_eq!(copies, [view.bounds(row)]);
        view.update(|rows, window, cx| rows.0.clone().move_to("second", window, cx));
    }
}
