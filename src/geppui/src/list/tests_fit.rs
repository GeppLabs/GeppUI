//! A list as high as its rows: a short one ends at its last row, with what comes after it right
//! below, and one with more rows than there is room for scrolls in the room there is.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Pixels, Render, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use super::{ListRows, ListState, RowHeights, RowKey, RowState, SelectionMode, list};
use crate::AutomationId;
use crate::testing::ViewTest;

/// Rows of these keys, each of them as high as [`height`] says.
#[derive(Clone)]
struct Rows {
    keys: Vec<RowKey>,
    revision: u64,
}

/// Every fifteenth row is three rows tall.
fn height(key: RowKey) -> Pixels {
    px(if key % 15 == 14 { 60.0 } else { 20.0 })
}

impl ListRows for Rows {
    fn count(&self) -> usize {
        self.keys.len()
    }
    fn key(&self, index: usize) -> RowKey {
        self.keys[index]
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Row {}", self.keys[index]).into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        let row = |row: &RowState| div().h(height(row.key)).child(format!("{}", row.key));
        rows.iter()
            .map(|state| row(state).into_any_element())
            .collect()
    }
    fn revision(&self) -> u64 {
        self.revision
    }
}

/// A column 300px high: 20px, a list of rows that count 20px until they are measured, and 20px.
struct Page {
    state: ListState,
    rows: Rows,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = list("items", &self.state, Rc::new(self.rows.clone()));
        div()
            .flex()
            .flex_col()
            .w(px(300.0))
            .h(px(300.0))
            .child(div().flex_none().h(px(20.0)))
            .child(items.name("Items").fits_rows())
            .child(div().automation_id("after").flex_none().h(px(20.0)))
    }
}

fn open(cx: &mut TestAppContext, keys: impl IntoIterator<Item = RowKey>) -> ViewTest<Page> {
    let keys = keys.into_iter().collect();
    let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Page {
        state: ListState::new(RowHeights::Measured(20.0), SelectionMode::Single),
        rows: Rows { keys, revision: 0 },
    });
    view.settle();
    view
}

/// The rows change, and the first frame after that is drawn.
fn edit(view: &mut ViewTest<Page>, edit: impl FnOnce(&mut Vec<RowKey>)) {
    view.update(|page, _, cx| {
        edit(&mut page.rows.keys);
        page.rows.revision += 1;
        cx.notify();
    });
}

/// The top and the bottom of the element `id`.
fn span<V: Render>(view: &mut ViewTest<V>, id: &str) -> (Pixels, Pixels) {
    let bounds = view.bounds(id);
    (bounds.top(), bounds.bottom())
}

#[gpui::test]
fn a_short_list_ends_at_its_last_row(cx: &mut TestAppContext) {
    let mut view = open(cx, 13..16);
    assert_eq!(span(&mut view, "items"), (px(20.0), px(120.0)));
    assert_eq!(span(&mut view, "items-row-15"), (px(100.0), px(120.0)));
    assert_eq!(span(&mut view, "after"), (px(120.0), px(140.0)));
    assert_eq!(view.read(|page, _| page.state.max_scroll()), 0.0);
}

#[gpui::test]
fn a_list_with_more_rows_than_room_scrolls(cx: &mut TestAppContext) {
    let mut view = open(cx, 0..1_000);
    assert_eq!(span(&mut view, "items"), (px(20.0), px(280.0)));
    assert_eq!(span(&mut view, "after"), (px(280.0), px(300.0)));
    view.click("items-row-3");
    view.press("end");
    view.settle();
    let (_, bottom) = span(&mut view, "items-row-999");
    assert_eq!(bottom, px(280.0), "the last row is whole in view");
}

#[gpui::test]
fn a_row_that_comes_or_goes_moves_what_is_below_at_once(cx: &mut TestAppContext) {
    let mut view = open(cx, 0..3);
    assert_eq!(span(&mut view, "after").0, px(80.0));
    edit(&mut view, |keys| keys.push(3));
    assert_eq!(span(&mut view, "after").0, px(100.0));
    edit(&mut view, |keys| keys.truncate(1));
    assert_eq!(span(&mut view, "after").0, px(40.0));
    edit(&mut view, Vec::clear);
    assert_eq!(span(&mut view, "after").0, px(20.0), "no row, no room");
}

#[gpui::test]
fn the_row_that_holds_the_view_stays_while_others_are_measured(cx: &mut TestAppContext) {
    let mut view = open(cx, 0..1_000);
    // Row 44, three rows tall, is above the view and was never drawn.
    view.update(|page, _, cx| {
        page.state.0.borrow_mut().scroll = 1_100.0;
        cx.notify();
    });
    view.settle();
    let drawn = view.read(|page, _| page.state.rendered_range());
    assert!(!drawn.contains(&44), "{drawn:?}");
    let stays = drawn.end as RowKey - 5;
    let before = span(&mut view, &format!("items-row-{stays}"));
    // Every row in view above that one goes, and those above the view come down.
    edit(&mut view, |keys| {
        keys.retain(|key| !(47..stays).contains(key))
    });
    for _ in 0..2 {
        assert_eq!(span(&mut view, &format!("items-row-{stays}")), before);
        view.settle();
    }
    let drawn = view.read(|page, _| page.state.rendered_range());
    assert!(drawn.contains(&44), "a taller row was measured: {drawn:?}");
}
