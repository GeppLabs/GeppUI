//! A control in a row: a press on it is its own, and the row is as it was.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, Styled, TestAppContext, Window, div, px,
};

use super::tests::press_at;
use super::{ListRows, ListState, RowHeights, RowKey, RowState, SelectionMode, list};
use crate::button;
use crate::testing::ViewTest;

/// Three rows, each with a button that has a focus of its own.
struct Rows {
    buttons: Vec<FocusHandle>,
    /// Nobody can press the buttons.
    off: Cell<bool>,
    pressed: Rc<RefCell<Vec<RowKey>>>,
}

impl ListRows for Rows {
    fn count(&self) -> usize {
        self.buttons.len()
    }
    fn key(&self, index: usize) -> RowKey {
        index as RowKey
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Row {index}").into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        let row = |state: &RowState| {
            let (key, pressed) = (state.key, self.pressed.clone());
            let own = button(format!("button-{key}"))
                .label("Go")
                .height(20.0, 5.0)
                .focus(&self.buttons[state.index])
                .disabled(self.off.get())
                .on_click(move |_, _, _| pressed.borrow_mut().push(key));
            div().h(px(30.0)).flex().child(own).into_any_element()
        };
        rows.iter().map(row).collect()
    }
}

struct Page {
    state: ListState,
    rows: Rc<Rows>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (selected, activated) = (self.told.clone(), self.told.clone());
        let items = list("items", &self.state, self.rows.clone())
            .on_select(move |key, _, _, _| selected.borrow_mut().push(format!("select {key}")))
            .on_activate(move |key, _, _, _| {
                activated.borrow_mut().push(format!("activate {key}"))
            });
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "tab" {
                    window.focus_next(cx);
                }
            })
            .flex()
            .w(px(300.0))
            .h(px(200.0))
            .child(items.size_full())
    }
}

#[gpui::test]
fn a_press_on_a_control_in_a_row_is_the_control_s_alone(cx: &mut TestAppContext) {
    let pressed = Rc::default();
    let told = Rc::default();
    let (own_pressed, own_told) = (Rc::clone(&pressed), Rc::clone(&told));
    let mut view = ViewTest::open(cx, (400.0, 300.0), move |_, cx| Page {
        state: ListState::new(RowHeights::Uniform(30.0), SelectionMode::Single),
        rows: Rc::new(Rows {
            buttons: (0..3).map(|_| cx.focus_handle()).collect(),
            off: Cell::default(),
            pressed: own_pressed,
        }),
        told: own_told,
    });
    view.click("items-row-0");
    assert_eq!(told.take(), ["select 0"]);
    for _ in 0..2 {
        view.click("button-2");
    }
    assert_eq!(pressed.take(), [2, 2]);
    assert_eq!(
        told.take(),
        [""; 0],
        "the row was neither chosen nor activated"
    );
    assert_eq!(view.read(|page, _| page.state.selected()), [0]);
    let own = |page: &mut Page, window: &mut Window, _: &mut Context<Page>| {
        page.rows.buttons[2].is_focused(window)
    };
    assert!(view.update(own), "it keeps the focus");
    view.click("items-row-2");
    assert_eq!(
        told.take(),
        ["select 2"],
        "beside the button the row answers"
    );
    // One that nobody can press has its press all the same, and nothing comes of it.
    view.update(|page, _, cx| {
        page.rows.off.set(true);
        cx.notify();
    });
    for _ in 0..2 {
        view.click("button-1");
    }
    assert_eq!((pressed.take(), told.take()), (vec![], vec![]));
    assert_eq!(view.read(|page, _| page.state.selected()), [2]);
    assert_eq!(view.focused_control().as_deref(), Some("items"));
}

/// A page of so many rows in a list 200px high.
fn page(cx: &mut TestAppContext, count: usize) -> ViewTest<Page> {
    ViewTest::open(cx, (400.0, 300.0), move |_, cx| Page {
        state: ListState::new(RowHeights::Uniform(30.0), SelectionMode::Single),
        rows: Rc::new(Rows {
            buttons: (0..count).map(|_| cx.focus_handle()).collect(),
            off: Cell::default(),
            pressed: Rc::default(),
        }),
        told: Rc::default(),
    })
}

/// The list scrolls to a control in a row when the keyboard comes to it, as far as that needs, and
/// its cursor stays.
#[gpui::test]
fn a_control_that_tab_comes_to_is_in_view(cx: &mut TestAppContext) {
    let mut view = page(cx, 100);
    view.click("items-row-0");
    for at in 0..20 {
        view.press("tab");
        let on = |page: &mut Page, window: &mut Window, _: &mut Context<Page>| {
            page.rows.buttons[at].is_focused(window)
        };
        assert!(view.update(on), "Tab goes to {at}");
        let (list, own) = (view.bounds("items"), view.bounds(&format!("button-{at}")));
        assert!(
            own.top() >= list.top() && own.bottom() <= list.bottom(),
            "{at}"
        );
    }
    assert_eq!(view.read(|page, _| page.state.cursor()), Some((0, 0)));
    view.assert_quiet();
}

/// A press that a control took is between the two on the row: they are no double click.
#[gpui::test]
fn a_press_on_a_control_starts_anew(cx: &mut TestAppContext) {
    let mut view = page(cx, 3);
    let told = view.read(|page, _| page.told.clone());
    for (id, clicks) in [("items-row-1", 1), ("button-1", 1), ("items-row-1", 2)] {
        press_at(&mut view, id, clicks);
    }
    assert_eq!(told.take(), ["select 1"]);
    press_at(&mut view, "items-row-1", 1);
    press_at(&mut view, "items-row-1", 2);
    assert_eq!(told.take(), ["activate 1"]);
}
