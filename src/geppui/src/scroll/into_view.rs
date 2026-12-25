//! Bringing into view what asks for it.
//!
//! An element asks while it is prepainted, by its bounds, with the framework's
//! [`Window::request_autoscroll`]. What scrolls takes what comes from inside it, moves as little as
//! shows that, and asks in its turn for the place where it shows it: of several in one another each
//! does its part. Everything has its place in the frame by then, so the move is seen in the next
//! one, which is asked for only when something moves.
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, ScrollHandle, Size, Window, point, px,
};

/// A scroller that brings into view what asks for it inside.
pub(crate) struct IntoView {
    scroller: AnyElement,
    handle: ScrollHandle,
    /// The width and the height that its bars take from its view.
    bars: Size<Pixels>,
    /// It scrolls sideways too.
    both: bool,
}

/// `scroller`, which scrolls by `handle` (down, and sideways when `both`), as one that brings into
/// view what asks for it inside. It is laid out as it is without this.
pub(crate) fn into_view(
    scroller: impl IntoElement,
    handle: &ScrollHandle,
    bars: Size<Pixels>,
    both: bool,
) -> IntoView {
    IntoView {
        scroller: scroller.into_any_element(),
        handle: handle.clone(),
        bars,
        both,
    }
}

/// How far what lies from `from` to `to` moves to be seen between `start` and `end`, as little as
/// can be. What is longer than that shows its beginning.
pub(crate) fn nearest((from, to): (Pixels, Pixels), (start, end): (Pixels, Pixels)) -> Pixels {
    if from < start {
        start - from
    } else if to > end {
        (end - to).max(start - from)
    } else {
        px(0.0)
    }
}

impl IntoView {
    /// Scrolls so that `asked` is seen in `bounds`, the scroller's own, and gives the place where
    /// it is seen then.
    fn show(
        &self,
        asked: Bounds<Pixels>,
        bounds: Bounds<Pixels>,
        window: &Window,
    ) -> Bounds<Pixels> {
        let view = Bounds::new(bounds.origin, bounds.size - self.bars);
        let (offset, most) = (self.handle.offset(), self.handle.max_offset());
        let y = nearest((asked.top(), asked.bottom()), (view.top(), view.bottom()));
        let x = nearest((asked.left(), asked.right()), (view.left(), view.right()));
        let to = point(
            if self.both {
                (offset.x + x).clamp(-most.x, px(0.0))
            } else {
                offset.x
            },
            (offset.y + y).clamp(-most.y, px(0.0)),
        );
        let moved = to - offset;
        if to != offset {
            self.handle.set_offset(to);
            window.request_animation_frame();
        }
        Bounds::new(asked.origin + moved, asked.size).intersect(&view)
    }
}

impl Element for IntoView {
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
        (self.scroller.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        crate::focus::look(window, cx);
        // What was asked before this one was not asked inside it: it is for what is around both.
        let before = window.take_autoscroll();
        self.scroller.prepaint(window, cx);
        let inside = window.take_autoscroll();
        let asked = inside.map(|asked| self.show(asked, bounds, window));
        if let Some(asked) = asked.or(before) {
            window.request_autoscroll(asked);
        }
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
        self.scroller.paint(window, cx);
    }
}
