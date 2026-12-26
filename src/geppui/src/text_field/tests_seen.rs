//! What a person writes in a field is seen: it comes back when they scrolled it away, in everything
//! that scrolls. Nothing else moves it.
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Entity, EntityInputHandler, IntoElement,
    Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, ScrollHandle, SharedString,
    Styled, TestAppContext, Window, div, point, px,
};

use super::TextField;
use crate::flow::{FlowPart, FlowParts, FlowState, PartKey, flow};
use crate::list::{ListRows, ListState, RowHeights, RowKey, RowState, SelectionMode, list};
use crate::scroll::scroll_area;
use crate::testing::ViewTest;

/// The row that has the field. A view shows five, and a list builds three more at each end.
const OWN: usize = 4;

/// Forty rows 20px high.
struct Rows(Entity<TextField>);

impl Rows {
    fn row(&self, at: usize) -> AnyElement {
        let row = div().flex_none().w_full().h(px(20.0));
        let row = match at {
            OWN => row.child(self.0.clone()),
            _ => row.child(format!("Row {at}")),
        };
        row.into_any_element()
    }
}

impl ListRows for Rows {
    fn count(&self) -> usize {
        40
    }
    fn key(&self, index: usize) -> RowKey {
        index as RowKey
    }
    fn name(&self, index: usize) -> SharedString {
        format!("Row {index}").into()
    }
    fn render(&self, rows: &[RowState], _: &mut Window, _: &mut App) -> Vec<AnyElement> {
        rows.iter().map(|row| self.row(row.index)).collect()
    }
}

impl FlowParts for Rows {
    fn count(&self) -> usize {
        40
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        20.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(self.row(part.index))
    }
}

/// What the rows are in.
enum Around {
    Area(ScrollHandle),
    List(ListState),
    Flow(FlowState),
}

/// The rows in something 200px wide and 100px high.
struct Page {
    rows: Rc<Rows>,
    around: Around,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.clone();
        let items = match &self.around {
            Around::Area(own) => scroll_area("items", own)
                .children((0..40).map(|at| rows.row(at)))
                .into_any_element(),
            Around::List(own) => list("items", own, rows).size_full().into_any_element(),
            Around::Flow(own) => flow("items", own, rows).holds(Some(OWN)).into_any_element(),
        };
        div().w(px(200.0)).h(px(100.0)).child(items)
    }
}

/// The page with the rows in an area, in a list and in a flow, with the focus in the field.
fn pages(cx: &mut TestAppContext) -> [(&'static str, ViewTest<Page>); 3] {
    ["area", "list", "flow"].map(|name| {
        let mut view = ViewTest::open(cx, (400.0, 200.0), |_, cx| Page {
            rows: Rc::new(Rows(cx.new(|cx| TextField::new("field", cx)))),
            around: match name {
                "area" => Around::Area(ScrollHandle::new()),
                "list" => {
                    let heights = RowHeights::Uniform(20.0);
                    Around::List(ListState::new(heights, SelectionMode::Single))
                }
                _ => Around::Flow(FlowState::new()),
            },
        });
        view.activate();
        view.click("field");
        (name, view)
    })
}

/// How far the top of the field is from that of the view.
fn top(view: &mut ViewTest<Page>) -> Pixels {
    view.bounds("field").top() - view.bounds("items").top()
}

/// Scrolls by the wheel until the field is so far from the top of the view.
fn put(view: &mut ViewTest<Page>, at: f32) {
    let by = px(at) - top(view);
    let position = view.bounds("items").center();
    view.cx().simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), by)),
        modifiers: Modifiers::none(),
        ..Default::default()
    });
    view.settle();
    assert_eq!(top(view), px(at));
}

fn field(
    view: &mut ViewTest<Page>,
    change: impl FnOnce(&mut TextField, &mut Window, &mut Context<TextField>),
) {
    view.update(|page, window, cx| {
        let field = page.rows.0.clone();
        field.update(cx, |field, cx| change(field, window, cx));
    });
    view.settle();
}

/// What the person does in the field.
type Edit = fn(&mut ViewTest<Page>);

#[gpui::test]
fn what_a_person_writes_out_of_view_is_seen(cx: &mut TestAppContext) {
    for (name, mut view) in pages(cx) {
        view.cx()
            .write_to_clipboard(ClipboardItem::new_string("more".into()));
        let edits: [(&str, Edit); 7] = [
            ("a letter", |view| view.type_text("a")),
            ("a paste", |view| view.press("ctrl-v")),
            ("a deletion", |view| view.press("backspace")),
            ("undo", |view| view.press("ctrl-z")),
            ("redo", |view| view.press("ctrl-y")),
            ("the program clears it", |view| {
                field(view, |field, _, cx| field.clear(cx));
            }),
            ("a word that is being composed", |view| {
                field(view, |field, window, cx| {
                    field.replace_and_mark_text_in_range(None, "\u{304b}", None, window, cx);
                });
            }),
        ];
        for (edit, make) in edits {
            put(&mut view, -30.0);
            make(&mut view);
            // As much as shows it, with the room of a ring.
            assert_eq!(top(&mut view), px(4.0), "{edit} in {name}");
        }
    }
}

#[gpui::test]
fn nothing_moves_for_what_is_in_view_nor_for_the_program(cx: &mut TestAppContext) {
    for (name, mut view) in pages(cx) {
        for edge in [0.0, 80.0] {
            put(&mut view, edge);
            view.type_text("a");
            assert_eq!(top(&mut view), px(edge), "it is whole in view in {name}");
        }
        put(&mut view, -30.0);
        field(&mut view, |field, _, cx| field.set_text("other", cx));
        assert_eq!(top(&mut view), px(-30.0), "the program's text in {name}");
        view.press("left");
        assert_eq!(top(&mut view), px(-30.0), "no text changed in {name}");
        view.update(|_, window, cx| window.blur(cx));
        field(&mut view, |field, _, cx| field.clear(cx));
        assert_eq!(top(&mut view), px(-30.0), "nobody writes in {name}");
    }
}
