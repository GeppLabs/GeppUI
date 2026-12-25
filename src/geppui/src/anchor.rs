//! Records where a trigger was laid out so overlays can anchor to it.
use std::{cell::Cell, rc::Rc};

use gpui::{Bounds, IntoElement, Pixels, Point, Styled, canvas};

/// Shared, last-prepainted bounds of an element.
#[derive(Clone, Default, Debug)]
pub struct AnchorHandle(Rc<Cell<Option<Place>>>);

/// Where an element is, and the part of it that nothing around it cuts.
#[derive(Clone, Copy, Debug)]
struct Place {
    whole: Bounds<Pixels>,
    seen: Bounds<Pixels>,
}

impl AnchorHandle {
    /// The element's bounds from its last prepaint, or `None` before it is laid out.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get().map(|place| place.whole)
    }

    /// Whether the element is seen at `at`.
    pub(crate) fn seen_at(&self, at: Point<Pixels>) -> bool {
        self.0.get().is_some_and(|place| place.seen.contains(&at))
    }
}

/// An invisible child that fills its parent and records the parent's bounds.
/// The parent must be `relative()`.
pub fn anchor_probe(handle: &AnchorHandle) -> impl IntoElement {
    let cell = handle.0.clone();
    let record = move |whole: Bounds<Pixels>, window: &mut gpui::Window, _: &mut gpui::App| {
        let seen = whole.intersect(&window.content_mask().bounds);
        cell.set(Some(Place { whole, seen }));
    };
    canvas(record, |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}
