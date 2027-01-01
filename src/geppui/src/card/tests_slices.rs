//! A bubble in slices, in a flow, looks like one bubble and is one group.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, IntoElement, ParentElement, Pixels, Render, Role,
    ScrollDelta, ScrollEvent, Stateful, Styled, TestAppContext, Window, div, point, px,
};

use super::{BubbleSlice, bubble, bubble_slice};
use crate::testing::ViewTest;
use crate::{Accessible, AutomationId, FlowPart, FlowParts, FlowState, GroupKey, PartKey, flow};

/// The heights of what is in the slices, which are no whole pixels at most scales.
const INSIDE: [f32; 5] = [21.0, 33.0, 20.3, 47.7, 25.0];

/// So many of them, one or all.
struct Slices(usize);

impl FlowParts for Slices {
    fn count(&self) -> usize {
        self.0
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        30.0
    }
    fn render(&self, part: &FlowPart, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let slice = match part.index {
            0 if self.0 == 1 => BubbleSlice::Only,
            0 => BubbleSlice::First,
            4 => BubbleSlice::Last,
            _ => BubbleSlice::Middle,
        };
        let high = crate::metrics(window, cx).px(INSIDE[part.index]);
        let inside = div()
            .automation_id(format!("inside-{}", part.index))
            .h(high);
        let slice = bubble_slice(format!("slice-{}", part.index), slice).child(inside);
        Some(slice.into_any_element())
    }
    fn groups(&self, _: usize) -> Vec<GroupKey> {
        vec![7]
    }
    fn group(&self, _: GroupKey, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div()
            .automation_id("message")
            .accessible(Role::Group, "You")
    }
}

/// The slices in a flow of a height, and below it a whole bubble with a content that is as wide as it can
/// be.
struct Page {
    state: FlowState,
    count: usize,
    height: f32,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let whole = div().automation_id("inside").w(px(900.0)).h(px(40.0));
        let place = div().w(px(500.0)).h(px(self.height));
        let slices = Rc::new(Slices(self.count));
        div()
            .child(place.child(flow("flow", &self.state, slices).gutter(0.0, 0.0)))
            .child(
                div()
                    .w(px(500.0))
                    .child(bubble("whole", "You").child(whole)),
            )
    }
}

fn open(cx: &mut TestAppContext, height: f32) -> ViewTest<Page> {
    ViewTest::open(cx, (640.0, 700.0), move |_, _| Page {
        state: FlowState::new(),
        count: INSIDE.len(),
        height,
    })
}

fn slices(view: &mut ViewTest<Page>) -> Vec<Bounds<Pixels>> {
    let there = (0..INSIDE.len()).map(|index| format!("slice-{index}"));
    let there: Vec<_> = there.filter(|id| view.exists(id)).collect();
    there.iter().map(|id| view.bounds(id)).collect()
}

#[gpui::test]
fn slices_have_the_frame_and_the_spaces_of_a_bubble(cx: &mut TestAppContext) {
    let mut view = open(cx, 400.0);
    let (whole, inside) = (view.bounds("whole"), view.bounds("inside"));
    let all = slices(&mut view);
    assert_eq!(all.len(), 5);
    for (index, slice) in all.iter().enumerate() {
        assert_eq!((slice.left(), slice.right()), (whole.left(), whole.right()));
        let own = view.bounds(&format!("inside-{index}"));
        assert_eq!(own.left(), inside.left());
        // Space above the first and below the last, and none between two of them.
        let (above, below) = (own.top() - slice.top(), slice.bottom() - own.bottom());
        let space = |is_edge: bool| if is_edge { px(9.0) } else { px(0.0) };
        assert_eq!((above, below), (space(index == 0), space(index == 4)));
    }
}

/// A message that grows begins with one, and does not get wider with the next.
#[gpui::test]
fn the_only_slice_has_both_spaces_and_the_width_of_all(cx: &mut TestAppContext) {
    let mut view = open(cx, 400.0);
    let all = slices(&mut view);
    view.update(|page, _, cx| {
        (page.state, page.count) = (FlowState::new(), 1);
        cx.notify();
    });
    let only = slices(&mut view);
    assert_eq!(only.len(), 1);
    assert_eq!(
        (only[0].left(), only[0].right()),
        (all[0].left(), all[0].right())
    );
    let own = view.bounds("inside-0");
    let (above, below) = (own.top() - only[0].top(), only[0].bottom() - own.bottom());
    assert_eq!((above, below), (px(9.0), px(9.0)));
    // It is the group that says whose it is.
    let shown = view.elements();
    let named = shown
        .iter()
        .filter(|own| own.name.as_deref() == Some("You"));
    assert_eq!(named.count(), 2, "the group and the whole bubble");
}

/// Neither a line of what is behind them nor one drawn twice, wherever the flow was scrolled to.
#[gpui::test]
fn two_slices_have_one_edge_at_any_scale(cx: &mut TestAppContext) {
    let mut view = open(cx, 60.0);
    for (system, zoom) in [
        (1.0, 1.0),
        (1.25, 1.0),
        (1.5, 1.0),
        (2.0, 1.0),
        (1.0, 1.25),
        (1.25, 1.1),
    ] {
        view.cx().simulate_scale_factor_change(system);
        view.update_appearance(|appearance| appearance.zoom = zoom);
        // By halves and quarters of a pixel of the screen, and by what is neither.
        for step in 0..60 {
            let by = f64::from(step) * if step % 3 == 0 { 0.5 } else { 1.0 / 12.0 };
            view.update(|page, _, cx| {
                page.state = FlowState::scrolled(by / f64::from(system * zoom));
                cx.notify();
            });
            view.settle();
            let all = slices(&mut view);
            assert!(all.len() > 1);
            for two in all.windows(2) {
                let between = f32::from(two[1].top() - two[0].bottom()) * system;
                assert!(
                    between.abs() < 0.01,
                    "{between} at {system} x {zoom}, by {by}"
                );
                let edge = f32::from(two[1].top()) * system;
                assert!((edge - edge.round()).abs() < 0.01, "not on a pixel: {edge}");
            }
        }
    }
}

#[gpui::test]
fn slices_are_one_group(cx: &mut TestAppContext) {
    let mut view = open(cx, 400.0);
    let shown = view.elements();
    let named = |own: &&crate::automation::Shown| own.name.as_deref() == Some("You");
    let groups: Vec<_> = shown
        .iter()
        .filter(named)
        .map(|own| own.id.clone())
        .collect();
    assert_eq!(groups, ["message", "whole"]);
    let slices = shown.iter().filter(|own| own.id.starts_with("slice-"));
    assert!(
        slices
            .clone()
            .all(|own| own.role.is_none() && own.name.is_none())
    );
    assert_eq!(slices.count(), 5);
}

/// A message of 5,000 slices of 20px, of which the last one grows.
struct Long {
    last: Cell<f32>,
    asked: Cell<usize>,
    /// The slices that were built since the last look.
    built: RefCell<Vec<usize>>,
}

const COUNT: usize = 5_000;

impl FlowParts for Long {
    fn count(&self) -> usize {
        COUNT
    }
    fn key(&self, index: usize) -> PartKey {
        index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        self.asked.update(|asked| asked + 1);
        20.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        self.built.borrow_mut().push(part.index);
        let is_last = part.index + 1 == COUNT;
        let high = if is_last { self.last.get() } else { 20.0 };
        let slice = bubble_slice(format!("slice-{}", part.index), BubbleSlice::Middle);
        let inside = div().h(px(high));
        Some(slice.child(inside).into_any_element())
    }
}

/// The flow of a long one, which stays at its end.
struct LongPage {
    state: FlowState,
    parts: Rc<Long>,
    news: u64,
    width: f32,
}

impl Render for LongPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let own = flow("flow", &self.state, self.parts.clone()).follows_end(self.news);
        let place = div().w(px(self.width)).h(px(100.0));
        place.automation_id("place").child(own)
    }
}

/// A change that the program makes.
type Change = fn(&mut LongPage);

/// What a frame builds of a long message are the slices in view, whatever it is for.
#[gpui::test]
fn a_frame_builds_the_slices_in_view_of_a_long_message(cx: &mut TestAppContext) {
    let parts = Rc::new(Long {
        last: Cell::new(20.0),
        asked: Cell::default(),
        built: RefCell::default(),
    });
    let own = parts.clone();
    let mut view = ViewTest::open(cx, (640.0, 400.0), move |_, _| LongPage {
        state: FlowState::new(),
        parts: own,
        news: 0,
        width: 500.0,
    });
    // Two frames: the second one has the room of the bar.
    assert_eq!(built(&parts), [0, 0, 1, 1, 2, 2, 3, 3, 4, 4]);
    let at_the_end = [4_995, 4_996, 4_997, 4_998, 4_999];
    assert_eq!(parts.asked.take(), COUNT, "each once, so far");
    // At another width, each that was never built: five were at the start, and five at the end.
    let others = COUNT - 10;
    let changes: [(Change, usize); 4] = [
        (|page| page.state.scroll_to_end(), 0),
        // Half a line more of the last one: the first in view is cut then.
        (
            |page| {
                page.news += 1;
                page.parts.last.set(30.0);
            },
            0,
        ),
        (|_| {}, 0),
        (|page| page.width = 400.0, others),
    ];
    for (at, (change, asked)) in changes.into_iter().enumerate() {
        view.update(|page, _, cx| {
            change(page);
            cx.notify();
        });
        view.settle();
        assert_eq!(built(&parts), at_the_end, "change {at}");
        assert_eq!(parts.asked.take(), asked, "change {at}");
    }
    // A turn of the wheel by three lines.
    let position = view.bounds("place").center();
    view.cx().simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(60.0))),
        ..Default::default()
    });
    view.settle();
    let above = [4_992, 4_993, 4_994, 4_995, 4_996, 4_997];
    assert_eq!(built(&parts), above);
    assert_eq!(parts.asked.take(), 0);
}

/// The slices that were built since the last look, each as often as it was.
fn built(parts: &Long) -> Vec<usize> {
    let mut own = parts.built.take();
    own.sort_unstable();
    own
}
