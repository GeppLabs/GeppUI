//! The ids of what a part holds: a space of their own for each part, so that one id in two parts
//! names two elements, and a part that leaves takes nothing from the others.
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

use super::PartKey;

/// `child` with its ids in the space that those of the part `key` of a flow have. It changes nothing
/// else: what holds it lays out the child itself.
///
/// It is for a program that draws the same content without a flow while that is small
/// ([`crate::flow()`]).
pub fn part_ids(key: PartKey, child: impl IntoElement) -> PartIds {
    PartIds {
        key,
        child: child.into_any_element(),
    }
}

/// An element with the ids of a part around its own; build it with [`part_ids`].
pub struct PartIds {
    key: PartKey,
    child: AnyElement,
}

/// What stands for the part `key` among the ids of what it holds.
pub(super) fn space(key: PartKey) -> ElementId {
    ElementId::Integer(key)
}

/// Runs `f` where the elements of the part `key` have their ids.
pub(super) fn in_part<R>(key: PartKey, window: &mut Window, f: impl FnOnce(&mut Window) -> R) -> R {
    window.with_element_namespace(space(key), f)
}

impl Element for PartIds {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        let layout = in_part(self.key, window, |window| child.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        in_part(self.key, window, |window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        in_part(self.key, window, |window| child.paint(window, cx));
    }
}
