//! What keeps a list's view still when its rows change by themselves: the next row in view that
//! is still there, when the top one went, whatever was asked of the list in the same turn, and
//! a cursor moved without a scroll.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Pixels, Render, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use super::tests::wheel;
use super::{ListRows, ListState, RowHeights, RowKey, RowState, ScrollTo, SelectionMode, list};
use crate::testing::ViewTest;

/// Rows of these keys. Where rows have heights of their own, one of them is three rows tall.
pub(super) struct Keys {
    keys: RefCell<Vec<RowKey>>,
    tall: RowKey,
    revision: Cell<u64>,
    /// How many times the list asked where one row is, and how many rows it asked about each
    /// time it asked about several.
    asked: Cell<usize>,
    asked_together: RefCell<Vec<usize>>,
}

impl Keys {
    fn new(keys: Vec<RowKey>, tall: RowKey) -> Rc<Self> {
        Rc::new(Self {
            keys: RefCell::new(keys),
            tall,
            revision: Cell::default(),
            asked: Cell::default(),
            asked_together: RefCell::default(),
        })
    }
    fn height_of(&self, key: RowKey) -> f32 {
        if key == self.tall { 60.0 } else { 20.0 }
    }
    fn place(&self, key: RowKey) -> Option<usize> {
        self.keys.borrow().iter().position(|k| *k == key)
    }
}

impl ListRows for Keys {
    fn count(&self) -> usize {
        self.keys.borrow().len()
    }
    fn key(&self, index: usize) -> RowKey {
        self.keys.borrow()[index]
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Row {}", self.key(index)).into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        rows.iter()
            .map(|row| {
                let content = div().child(format!("{}", row.key));
                content.h(px(self.height_of(row.key))).into_any_element()
            })
            .collect()
    }
    fn height(&self, index: usize) -> f32 {
        self.height_of(self.key(index))
    }
    fn revision(&self) -> u64 {
        self.revision.get()
    }
    fn index_of(&self, key: RowKey, _: usize) -> Option<usize> {
        self.asked.set(self.asked.get() + 1);
        self.place(key)
    }
    fn indices_of(&self, rows: &[(RowKey, usize)]) -> Vec<Option<usize>> {
        self.asked_together.borrow_mut().push(rows.len());
        rows.iter().map(|(key, _)| self.place(*key)).collect()
    }
}

pub(super) struct Host {
    pub state: ListState,
    rows: Rc<Keys>,
}

impl Host {
    /// The rows change, and the next frame hears it.
    pub fn edit(&self, f: impl FnOnce(&mut Vec<RowKey>)) {
        f(&mut self.rows.keys.borrow_mut());
        self.rows.revision.set(self.rows.revision.get() + 1);
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = list("items", &self.state, self.rows.clone()).name("Items");
        div().p(px(10.0)).child(items.w(px(300.0)).h(px(200.0)))
    }
}

/// A list 200px tall of 1,000 rows with the keys 0..1000, scrolled 405px: 5px into row 20.
fn open(cx: &mut TestAppContext, heights: RowHeights) -> ViewTest<Host> {
    open_with(cx, heights, 21)
}

/// [`open`], where the row of key `tall` is three rows tall if rows have their own heights.
pub(super) fn open_with(
    cx: &mut TestAppContext,
    heights: RowHeights,
    tall: RowKey,
) -> ViewTest<Host> {
    let mut view = ViewTest::open(cx, (400.0, 300.0), move |_, _| Host {
        state: ListState::new(heights, SelectionMode::Multiple),
        rows: Keys::new((0..1000).collect(), tall),
    });
    wheel(&mut view, -405.0);
    assert_eq!(state(&view).scroll_top(), 405.0);
    assert_eq!(state(&view).visible_range().start, 20);
    view
}

pub(super) fn state(view: &ViewTest<Host>) -> ListState {
    view.read(|h, _| h.state.clone())
}

/// Another program changes the rows, and the next frame shows them.
pub(super) fn change(view: &mut ViewTest<Host>, f: impl FnOnce(&mut Vec<RowKey>)) {
    change_after(view, |_| {}, f);
}

/// `asked` of the list, then the rows change, before a frame shows either.
pub(super) fn change_after(
    view: &mut ViewTest<Host>,
    asked: impl FnOnce(&ListState),
    f: impl FnOnce(&mut Vec<RowKey>),
) {
    view.update(|h, _, cx| {
        asked(&h.state);
        h.edit(f);
        cx.notify();
    });
}

/// How far below the list's top the row of `key` is on screen.
pub(super) fn below_the_top(view: &mut ViewTest<Host>, key: RowKey) -> Pixels {
    view.bounds(&format!("items-row-{key}")).top() - view.bounds("items").top()
}

#[gpui::test]
fn the_next_row_in_view_that_stays_holds_the_view(cx: &mut TestAppContext) {
    // Where row 22 is on screen, how far the list is scrolled in the end, and the rows it asks
    // about together: the row measured at a height of its own, then the ones in view below the
    // top one, which it asked about alone.
    let cases = [
        (RowHeights::Uniform(20.0), 35.0, 425.0, vec![10]),
        (RowHeights::Known, 75.0, 385.0, vec![8]),
        (RowHeights::Measured(20.0), 75.0, 385.0, vec![1, 8]),
    ];
    for (heights, place, scrolled, together) in cases {
        let mut view = open(cx, heights);
        assert_eq!(below_the_top(&mut view, 22), px(place), "{heights:?}");
        view.read(|h, _| h.rows.asked.set(0));
        view.read(|h, _| h.rows.asked_together.take());
        // The top row and the one after it go, one above the view too, and four come above it.
        change(&mut view, |keys| {
            keys.retain(|key| ![3, 20, 21].contains(key));
            keys.splice(10..10, 2000..2004);
        });
        let asked = view.read(|h, _| (h.rows.asked.get(), h.rows.asked_together.take()));
        assert_eq!(asked, (1, together), "{heights:?}");
        assert_eq!(below_the_top(&mut view, 22), px(place), "{heights:?}");
        assert_eq!(state(&view).scroll_top(), scrolled, "{heights:?}");
    }
}

#[gpui::test]
fn a_scroll_in_the_same_turn_as_a_change_is_not_lost(cx: &mut TestAppContext) {
    let mut view = open(cx, RowHeights::Uniform(20.0));
    // The wheel moves two rows down, then the top row of the last frame goes: row 22, 5px above
    // the view's top after the wheel, is there still.
    let wheel = |s: &ListState| s.0.borrow_mut().scroll += 40.0;
    change_after(&mut view, wheel, |keys| keys.retain(|key| *key != 20));
    assert_eq!(state(&view).scroll_top(), 425.0);
    assert_eq!(below_the_top(&mut view, 22), px(-5.0));
}

#[gpui::test]
fn a_view_whose_rows_all_went_keeps_its_distance_from_the_top(cx: &mut TestAppContext) {
    let mut view = open(cx, RowHeights::Uniform(20.0));
    assert_eq!(state(&view).visible_range(), 20..31);
    // Row 31, drawn below the view, stays: a person did not see it, so it holds nothing.
    change(&mut view, |keys| keys.retain(|key| !(20..31).contains(key)));
    assert_eq!(state(&view).scroll_top(), 405.0);
    assert_eq!(below_the_top(&mut view, 31), px(-5.0));
    // Every row goes, then all come back.
    change(&mut view, Vec::clear);
    assert_eq!((state(&view).total(), state(&view).scroll_top()), (0, 0.0));
    change(&mut view, |keys| keys.extend(0..1000));
    assert_eq!(state(&view).visible_range(), 0..10);
}

#[gpui::test]
fn a_view_near_the_top_stops_there_when_rows_above_it_go(cx: &mut TestAppContext) {
    let mut view = open(cx, RowHeights::Uniform(20.0));
    // Row 22 is 35px below the top, and nothing is left to show above it.
    change(&mut view, |keys| keys.retain(|key| *key >= 22));
    assert_eq!(state(&view).scroll_top(), 0.0);
    assert_eq!(below_the_top(&mut view, 22), px(0.0));
}

#[gpui::test]
fn a_scroll_asked_for_follows_its_row_through_a_change(cx: &mut TestAppContext) {
    let select = |s: &ListState| s.select(900, 900);
    let then_elsewhere = |s: &ListState| {
        s.select(900, 900);
        s.set_cursor(25, 25);
    };
    let twenty_more = |keys: &mut Vec<RowKey>| {
        keys.splice(0..0, 2000..2020);
    };
    // The cursor went elsewhere meanwhile: the scroll still goes to row 900, at the bottom.
    let mut view = open(cx, RowHeights::Uniform(20.0));
    change_after(&mut view, then_elsewhere, twenty_more);
    assert_eq!(state(&view).cursor(), Some((25, 45)));
    assert_eq!(below_the_top(&mut view, 900), px(180.0));
    // Row 900 went, and the row that takes its place takes the cursor: it is shown.
    let mut view = open(cx, RowHeights::Uniform(20.0));
    change_after(&mut view, select, |keys| keys.retain(|key| *key != 900));
    assert_eq!(state(&view).cursor(), Some((901, 900)));
    assert_eq!(below_the_top(&mut view, 901), px(180.0));
    // It went and the cursor is elsewhere: there is nothing to scroll to, and row 22 stays.
    let mut view = open(cx, RowHeights::Uniform(20.0));
    change_after(&mut view, then_elsewhere, |keys| {
        keys.retain(|key| ![20, 900].contains(key));
    });
    assert_eq!(below_the_top(&mut view, 22), px(35.0));
}

#[gpui::test]
fn a_scroll_to_an_index_goes_to_the_row_that_has_it_at_the_next_frame(cx: &mut TestAppContext) {
    // The index of the cursor's row, which moves: the scroll does not go with it.
    let mut view = open(cx, RowHeights::Uniform(20.0));
    let ask = |s: &ListState| {
        s.set_cursor(900, 900);
        s.scroll_to(900, ScrollTo::Nearest);
    };
    change_after(&mut view, ask, |keys| {
        keys.splice(0..0, 2000..2020);
    });
    assert_eq!(state(&view).cursor(), Some((900, 920)));
    assert_eq!(below_the_top(&mut view, 880), px(180.0));
    // The row that has it is in view already: nothing moves.
    let mut view = open(cx, RowHeights::Uniform(20.0));
    let ask = |s: &ListState| s.scroll_to(25, ScrollTo::Nearest);
    change_after(&mut view, ask, |keys| keys.retain(|key| *key != 20));
    assert_eq!(below_the_top(&mut view, 22), px(35.0));
}

#[gpui::test]
fn a_cursor_set_before_the_first_frame_follows_its_row_too(cx: &mut TestAppContext) {
    // The host chose row 500, then row 3 went, or row 500 itself; then the first frame comes.
    for (gone, cursor) in [(3, (500, 499)), (500, (501, 500))] {
        let mut view = ViewTest::open(cx, (400.0, 300.0), move |_, _| {
            let state = ListState::new(RowHeights::Uniform(20.0), SelectionMode::Single);
            state.select(500, 500);
            let keys = (0..1000).filter(|key| *key != gone).collect();
            Host {
                state,
                rows: Keys::new(keys, 21),
            }
        });
        let s = state(&view);
        // The row that came to the place of the one that went was not chosen.
        let chosen: &[RowKey] = if gone == 500 { &[] } else { &[500] };
        assert_eq!((s.cursor(), &*s.selected()), (Some(cursor), chosen));
        assert_eq!(below_the_top(&mut view, cursor.0), px(180.0));
    }
}

#[gpui::test]
fn a_view_at_the_end_stays_at_the_end_when_rows_go(cx: &mut TestAppContext) {
    let mut view = open(cx, RowHeights::Uniform(20.0));
    wheel(&mut view, -1_000_000.0);
    assert_eq!(state(&view).visible_range(), 990..1000);
    // The top row and the last five: too few are left below row 991 to fill the view.
    change(&mut view, |keys| {
        keys.retain(|key| *key != 990 && *key < 995);
    });
    let s = state(&view);
    assert_eq!((s.scroll_top(), s.max_scroll()), (19_680.0, 19_680.0));
    assert_eq!(below_the_top(&mut view, 994), px(180.0));
}

/// The selected rows' keys, in order.
fn selected(view: &ViewTest<Host>) -> Vec<RowKey> {
    let mut selected = state(view).selected();
    selected.sort();
    selected
}

#[test]
fn a_moved_cursor_is_the_selected_row_only_where_one_row_is_selected() {
    for (mode, selected) in [
        (SelectionMode::Single, vec![7]),
        (SelectionMode::Multiple, vec![3]),
    ] {
        let state = ListState::new(RowHeights::Uniform(20.0), mode);
        state.select(3, 3);
        state.set_cursor(7, 7);
        assert_eq!(state.cursor(), Some((7, 7)));
        assert_eq!(state.selected(), selected, "{mode:?}");
    }
}

#[gpui::test]
fn a_cursor_moved_without_a_scroll_leaves_the_view(cx: &mut TestAppContext) {
    let mut view = open(cx, RowHeights::Uniform(20.0));
    view.click("items-row-25");
    view.press("shift-down");
    view.update(|h, _, cx| {
        h.state.set_cursor(700, 700);
        cx.notify();
    });
    let s = state(&view);
    assert_eq!((s.cursor(), s.scroll_top()), (Some((700, 700)), 405.0));
    assert_eq!(selected(&view), [25, 26], "the rows the person selected");
    // It follows its row, still out of view.
    change(&mut view, |keys| keys.retain(|key| *key != 3));
    assert_eq!(s.cursor(), Some((700, 699)));
    assert_eq!((s.scroll_top(), s.visible_range()), (385.0, 19..30));
    // The keys go on from it: the range starts there, and its end is shown.
    view.press("shift-down");
    assert_eq!(selected(&view), [700, 701]);
    assert!(s.visible_range().contains(&700));
}
