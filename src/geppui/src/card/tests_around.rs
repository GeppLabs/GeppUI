//! What is around a card that asks: the flow that it is in, and a toast over it.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled,
    TestAppContext, Window, div, point, px,
};

use super::card;
use crate::testing::ViewTest;
use crate::{AutomationId, FlowPart, FlowParts, FlowState, PartKey, button, flow, toast};

const LONG: Duration = Duration::from_millis(500);
const NOT_YET: Duration = Duration::from_millis(499);
const REST: Duration = Duration::from_millis(1);

/// Lines of 40px, and a card after the first ten of them.
struct Lines {
    count: Cell<usize>,
    answered: Rc<Cell<bool>>,
}

impl FlowParts for Lines {
    fn count(&self) -> usize {
        self.count.get()
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        40.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        if part.index != 10 {
            return Some(div().h(px(40.0)).child("A line").into_any_element());
        }
        let answered = self.answered.clone();
        let yes = button("yes").label("Yes").width(260.0).height(40.0, 8.0);
        let yes = yes.on_click(move |_, _, _| answered.set(true));
        let content = div().h(px(200.0));
        let own = card("card", "Go on?").asks(2).child(content).button(yes);
        Some(own.into_any_element())
    }
}

/// A flow that stays at its end, a little higher than the card.
struct Talk {
    state: FlowState,
    lines: Rc<Lines>,
}

impl Render for Talk {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let news = self.lines.count.get() as u64;
        let own = flow("talk", &self.state, self.lines.clone()).follows_end(news);
        let place = div().w(px(300.0)).h(px(320.0));
        place.automation_id("place").child(own)
    }
}

/// A line comes below the card, and the flow goes on to its end: the title goes at the top, and the button
/// stays in view.
#[gpui::test]
fn a_title_that_the_flow_takes_away_was_not_seen(cx: &mut TestAppContext) {
    for (in_view, is_answered) in [(Duration::ZERO, false), (NOT_YET, false), (LONG, true)] {
        let lines = Rc::new(Lines {
            count: Cell::new(10),
            answered: Rc::default(),
        });
        let own = lines.clone();
        let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Talk {
            state: FlowState::new(),
            lines: own,
        });
        view.activate();
        for count in [11, 12] {
            view.update(|page, _, cx| {
                page.state.scroll_to_end();
                page.lines.count.set(count);
                cx.notify();
            });
            view.settle();
            let (place, card) = (view.bounds("place"), view.bounds("card"));
            let below = f32::from(place.bottom() - card.bottom());
            assert_eq!(below, if count == 11 { 0.0 } else { 40.0 });
            view.advance(if count == 11 { in_view } else { LONG });
        }
        view.click("card::yes");
        assert_eq!(lines.answered.get(), is_answered, "{in_view:?}");
    }
}

/// A card at the right, and a toast over it, in a window of 400 by 400px.
struct Noted {
    number: u64,
    /// So much is below the toast.
    note: Option<f32>,
    answered: Rc<RefCell<Vec<u64>>>,
}

impl Render for Noted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (number, answered) = (self.number, self.answered.clone());
        let yes = button("yes").label("Yes").width(200.0).height(40.0, 8.0);
        let yes = yes.on_click(move |_, _, _| answered.borrow_mut().push(number));
        let content = div().h(px(200.0));
        let own = card("card", "Go on?").asks(number).child(content);
        let place = div().absolute().top_0().left(px(150.0)).w(px(250.0));
        // As wide as a toast may be here: from 100 to 300px.
        let says = "The file was written, and a copy of it is beside the first one";
        let note = self.note.map(|below| toast("note", says, below));
        div()
            .size_full()
            .child(place.child(own.button(yes)))
            .children(note)
    }
}

fn notes(view: &mut ViewTest<Noted>, number: u64, note: Option<f32>) {
    view.update(|page, _, cx| {
        (page.number, page.note) = (number, note);
        cx.notify();
    });
    view.settle();
}

/// Presses the button at `x`, whatever is there, and gives the answers since the last time.
fn press_at(view: &mut ViewTest<Noted>, x: f32) -> Vec<u64> {
    let at = point(px(x), view.bounds("card::yes").center().y);
    view.cx().simulate_click(at, Modifiers::none());
    view.settle();
    view.read(|page, _| page.answered.take())
}

#[gpui::test]
fn a_toast_over_a_card_answers_nothing(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 400.0), |_, _| Noted {
        number: 1,
        note: None,
        answered: Rc::default(),
    });
    view.activate();
    view.advance(LONG);
    let button = view.bounds("card::yes");
    assert!(button.left() < px(250.0) && px(350.0) < button.right());
    assert_eq!(press_at(&mut view, 250.0), [1]);
    notes(&mut view, 1, Some(100.0));
    let note = view.bounds("note");
    assert!(note.contains(&point(px(250.0), button.center().y)));
    view.advance(LONG);
    assert!(press_at(&mut view, 250.0).is_empty());
    // Beside it the button is there, and takes a press.
    assert!(note.right() < px(350.0));
    let beside = point(px(350.0), button.center().y);
    view.cx()
        .simulate_mouse_move(beside, None::<MouseButton>, Modifiers::none());
    view.advance(LONG);
    assert_eq!(press_at(&mut view, 350.0), [1]);
}

/// Of another question the title is under the toast, and the buttons are not.
#[gpui::test]
fn a_title_under_a_toast_is_not_seen(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (400.0, 400.0), |_, _| Noted {
        number: 1,
        note: None,
        answered: Rc::default(),
    });
    view.activate();
    notes(&mut view, 2, Some(350.0));
    let title = view.bounds("card").origin + point(px(14.0), px(23.0));
    assert!(view.bounds("note").contains(&title));
    view.advance(LONG);
    assert!(press_at(&mut view, 350.0).is_empty());
    notes(&mut view, 2, None);
    view.advance(NOT_YET);
    assert!(press_at(&mut view, 350.0).is_empty());
    view.advance(REST);
    assert_eq!(press_at(&mut view, 350.0), [2]);
}
