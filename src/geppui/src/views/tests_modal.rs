//! A view as a modal: its dialog, the keyboard in it, and two of them at once.
use std::time::Duration;

use gpui::{
    AppContext, Context, FocusHandle, InteractiveElement, IntoElement, KeyBinding, Modifiers,
    ParentElement, Pixels, Render, Role, Styled, TestAppContext, Window, actions, div, point, px,
};

use super::tests_program::{Desk, area, change, close, desk, focused, names, open, place, set};
use super::{Place, View, modal};
use crate::AutomationId;
use crate::testing::ViewTest;

actions!(views_tests, [NextCell]);

fn walk(view: &mut ViewTest<Desk>, key: &str, presses: usize) -> Vec<String> {
    let step = |_| {
        view.press(key);
        focused(view)
    };
    (0..presses).map(step).collect()
}

fn layers(view: &mut ViewTest<Desk>) -> Vec<String> {
    let layers = view.layers().into_iter();
    layers.map(|(id, _)| id.to_string()).collect()
}

#[gpui::test]
fn tab_stays_in_the_modal_of_a_view(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.click("opener");
    let round = ["notes-first", "notes-field", "notes-modal-close"];
    assert_eq!(walk(&mut view, "tab", 3), round);
    let back = ["notes-field", "notes-first", "notes-modal-close"];
    assert_eq!(walk(&mut view, "shift-tab", 3), back);
}

/// The dialog's Tab comes before a listener of keys in the content, and a binding in a key context
/// of the content comes before the dialog's.
#[gpui::test]
fn a_content_that_binds_tab_keeps_it_in_the_modal(cx: &mut TestAppContext) {
    struct Grid {
        focus: FocusHandle,
        /// How often it heard Tab as a key, and as its own action.
        heard: (usize, usize),
    }
    impl Render for Grid {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let cell = div().automation_id("cell").size(px(40.0));
            cell.track_focus(&self.focus)
                .key_context("Grid")
                .on_key_down(cx.listener(|grid, _, _, _| grid.heard.0 += 1))
                .on_action(cx.listener(|grid, _: &NextCell, _, _| grid.heard.1 += 1))
        }
    }
    struct Page(View);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(modal(&self.0))
        }
    }
    let mut grid = None;
    let mut view = ViewTest::open(cx, (500.0, 300.0), |_, cx| {
        let own = cx.new(|cx| Grid {
            focus: cx.focus_handle(),
            heard: (0, 0),
        });
        grid = Some(own.clone());
        Page(View::new("grid", "Grid", own, "nowhere", cx))
    });
    let grid = grid.expect("the window made it");
    view.update(|page, window, cx| page.0.clone().open_modal(window, cx));
    for bound in [false, true] {
        if bound {
            let own = KeyBinding::new("tab", NextCell, Some("Grid"));
            view.cx().update(|_, cx| cx.bind_keys([own]));
        }
        view.click("cell");
        view.press("tab");
        assert_eq!(view.focused_control().is_none(), bound, "it is in the cell");
        let heard = view.read(|_, cx| grid.read(cx).heard);
        assert_eq!(heard, (0, usize::from(bound)));
    }
}

/// Opens the notes as a modal, and from there the other view as one.
fn both(view: &mut ViewTest<Desk>) {
    view.click("opener");
    view.click("notes-first");
    assert_eq!(layers(view), ["notes-modal", "other-modal"]);
    assert_eq!(focused(view), "other-modal-close");
}

#[gpui::test]
fn escape_closes_the_innermost_modal_only(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    both(&mut view);
    view.press("escape");
    assert_eq!(layers(&mut view), ["notes-modal"]);
    assert_eq!(focused(&mut view), "notes-first");
    view.press("escape");
    assert_eq!(layers(&mut view), [""; 0]);
    assert_eq!(focused(&mut view), "opener");
}

#[gpui::test]
fn a_press_outside_closes_the_innermost_modal_only(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| desk.size = Some((400.0, 300.0)));
    both(&mut view);
    let corner = view.bounds("desk").origin + point(px(2.0), px(2.0));
    for left in [vec!["notes-modal"], vec![]] {
        view.cx().simulate_click(corner, Modifiers::none());
        view.settle();
        assert_eq!(layers(&mut view), left);
    }
    assert_eq!(view.read(|desk, _| desk.closed), 1);
}

/// A dialog that the program draws itself judges each press alone, whatever is above it.
#[gpui::test]
fn a_press_outside_closes_a_dialog_of_the_program_that_is_under_it(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| desk.size = Some((400.0, 300.0)));
    let corner = view.bounds("desk").origin + point(px(2.0), px(2.0));
    let press = |view: &mut ViewTest<Desk>| {
        view.cx().simulate_click(corner, Modifiers::none());
        view.settle();
        layers(view)
    };
    set(&mut view, |desk| desk.asks = true);
    open(&mut view);
    assert_eq!(layers(&mut view), ["ask", "notes-modal"]);
    assert_eq!(press(&mut view), [""; 0], "both hear it");
    // Above the modal it is the one that closes.
    open(&mut view);
    set(&mut view, |desk| desk.asks = true);
    assert_eq!(layers(&mut view), ["notes-modal", "ask"]);
    assert_eq!(press(&mut view), ["notes-modal"]);
    assert_eq!(press(&mut view), [""; 0]);
}

/// The person closes it before it is all there.
#[gpui::test]
fn a_modal_that_is_still_coming_in_can_close(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    view.update_appearance(|appearance| appearance.reduced_motion = false);
    let half = Duration::from_millis(70);
    view.click("opener");
    let first = view.bounds("notes-modal");
    view.advance(half);
    let coming = view.bounds("notes-modal");
    assert_ne!(coming, first);
    // A close that the program refuses does not start it again.
    set(&mut view, |desk| desk.refuses = true);
    view.press("escape");
    assert_eq!(place(&view), Place::Modal);
    assert_eq!(view.bounds("notes-modal"), coming);
    set(&mut view, |desk| desk.refuses = false);
    view.press("escape");
    assert_eq!(layers(&mut view), [""; 0]);
    assert_eq!(focused(&mut view), "opener");
    // The next one comes in from the start.
    view.press("enter");
    assert_eq!(view.bounds("notes-modal"), first);
    view.advance(Duration::from_secs(1));
    assert_ne!(view.bounds("notes-modal"), first);
    view.assert_quiet();
}

#[gpui::test]
fn a_menu_of_a_view_is_above_its_modal(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    set(&mut view, |desk| desk.size = Some((240.0, 70.0)));
    open(&mut view);
    let chosen = |view: &ViewTest<Desk>| view.read(|desk, cx| desk.content.read(cx).chosen);
    change(&mut view, |notes| notes.menu = true);
    assert_eq!(layers(&mut view), ["notes-modal", "notes-menu"]);
    // A press in it is in the modal, also below the edge of the panel.
    let (modal, item) = (view.bounds("notes-modal"), view.bounds("notes-item"));
    assert!(item.center().y > modal.bottom());
    view.click("notes-item");
    assert_eq!((place(&view), chosen(&view)), (Place::Modal, 1));
    // Escape is the menu's first.
    view.press("escape");
    assert_eq!(layers(&mut view), ["notes-modal"]);
    assert_eq!(place(&view), Place::Modal);
    change(&mut view, |notes| notes.menu = true);
    // It goes with the view, and stands in the window again.
    close(&mut view);
    assert_eq!(place(&view), area("left"));
    assert_eq!(layers(&mut view), ["notes-menu"]);
    open(&mut view);
    assert_eq!(layers(&mut view), ["notes-modal", "notes-menu"]);
}

#[gpui::test]
fn a_new_title_is_the_modals_name(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    open(&mut view);
    let retitle = |view: &mut ViewTest<Desk>, title: &'static str| {
        view.update(|desk, _, cx| desk.notes.clone().set_title(title, cx));
        assert_eq!(view.read(|desk, cx| desk.notes.title(cx)), title);
    };
    retitle(&mut view, "Two notes");
    let elements = view.elements().into_iter();
    let mut dialogs = elements.filter(|shown| shown.role == Some(Role::Dialog));
    let dialog = dialogs.next().expect("the modal is a dialog");
    assert_eq!(dialog.id, "notes-modal");
    assert_eq!(dialog.name.as_deref(), Some("Two notes"));
    // In it the view has no name of its own, and a role still, since it can have the focus.
    let role = |view: &mut ViewTest<Desk>| {
        let mut elements = view.elements().into_iter();
        let notes = elements.find(|shown| shown.id == "notes");
        let notes = notes.expect("the view is drawn");
        (notes.role, notes.name.map(|name| name.to_string()))
    };
    assert_eq!(role(&mut view), (Some(Role::Group), None));
    // In an area it has, and is not drawn again there but for a new one.
    close(&mut view);
    let named = (Some(Role::Region), Some("Two notes".to_owned()));
    assert_eq!(role(&mut view), named);
    retitle(&mut view, "Three notes");
    assert_eq!(names(&mut view, "notes"), ["Three notes"]);
    let renders = view.read(|desk, _| desk.renders.clone());
    renders.take();
    retitle(&mut view, "Three notes");
    assert_eq!(renders.take(), 0, "it has that title already");
}

#[gpui::test]
fn a_view_fills_the_dialog_under_its_title(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    open(&mut view);
    let window = view.bounds("desk").size;
    for zoom in [1.0, 1.25] {
        view.update_appearance(|appearance| appearance.zoom = zoom);
        // The framework makes every length whole, and half a pixel goes down.
        let whole = |length: Pixels| px((f32::from(length) - 0.5).ceil());
        let css = |length: f32| px(length * zoom);
        let highest = whole(window.height - css(18.0));
        let sizes = [
            // By default as wide as any dialog, and as high as the window allows.
            (None, (css(420.0), highest)),
            (Some((500.0, 300.0)), (css(500.0), css(300.0))),
            (
                Some((5_000.0, 5_000.0)),
                (whole(window.width - css(22.0)), highest),
            ),
        ];
        for (asked, (width, height)) in sizes {
            set(&mut view, |desk| desk.size = asked);
            let (panel, content) = (view.bounds("notes-modal"), view.bounds("notes-content"));
            let size = (panel.size.width, panel.size.height);
            assert_eq!(size, (width, height), "at {zoom}");
            // Widths of borders are whole pixels.
            let border = px(1.0);
            assert_eq!(content.left(), panel.left() + border);
            assert_eq!(content.right(), panel.right() - border);
            assert_eq!(content.bottom(), panel.bottom() - border);
            let title = view.bounds("notes-modal-close");
            assert!(title.bottom() <= content.top(), "the title is above it");
        }
    }
    assert_eq!(names(&mut view, "notes-modal-close"), ["Leave"]);
}

#[gpui::test]
fn a_long_title_leaves_the_view_the_rest(cx: &mut TestAppContext) {
    let mut view = desk(cx);
    open(&mut view);
    let title = "a".repeat(400);
    view.update(|desk, _, cx| desk.notes.clone().set_title(title, cx));
    let (panel, content) = (view.bounds("notes-modal"), view.bounds("notes-content"));
    // The border, the padding, three lines of a title that is longer, and what is under it.
    let top = panel.top() + px(1.0 + 18.0 + 3.0 * 28.0 + 11.0);
    assert_eq!(content.top(), top);
    assert_eq!(content.bottom(), panel.bottom() - px(1.0));
    assert_eq!(
        view.bounds("notes-modal-close").right(),
        panel.right() - px(1.0 + 22.0)
    );
    assert!(
        view.exists("notes-modal-title"),
        "its tooltip has all of it"
    );
}
