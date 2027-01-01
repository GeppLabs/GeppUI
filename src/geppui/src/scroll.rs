//! Vertical scroll area with a custom scrollbar: a stable gutter (15px by
//! default), a 5px pill thumb (text at 18%; minimum 28px) and end arrow buttons (15×9px
//! with a 5×3px triangle; 14%, cannot scroll 8%).
//! [`ScrollArea::thin`] gives the thin Windows scrollbar used by widget
//! contents: a 10px track that takes space only while the content overflows, a 6px thumb
//! and end arrows; [`ScrollArea::auto_gutter`] gives the custom bar the same behaviour
//! (`overflow: auto`). [`ScrollArea::both_axes`] scrolls horizontally too, with the same thin
//! bars on the right and bottom edges.
//!
//! It is for content that is small enough to build whole. For many parts of any height that are read,
//! or used in their place, there is [`crate::flow`](mod@crate::flow), and for rows that a person
//! chooses among [`crate::list`](mod@crate::list); both build what is in view.
//!
//! The bars are the shared [`crate::scrollbar`](mod@crate::scrollbar): a thumb can be dragged, a press on the track
//! scrolls a page and a press on an arrow a step.
//!
//! A scroll area brings into view what asks for it inside, moving as little as that needs: the
//! cursor of a [`crate::list`](mod@crate::list) when it moves, a control when the keyboard puts the
//! focus on it, a [`crate::TextField`] when the person writes in it, and any element that calls
//! [`Window::request_autoscroll`] while it is prepainted.
//! Of several areas in one another each does its part, and so do a flow and a list for what is in
//! them. A press with the pointer moves nothing, and neither does a [`ScrollArea::locked`] area, nor
//! anything else that scrolls: an element that a program makes scroll by itself, or a popover without
//! [`crate::Popover::scrollbar`].
use std::rc::Rc;

use gpui::{
    AnyElement, App, EntityId, FocusHandle, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, point,
    px,
};

use crate::focus::ControlFocus;
use crate::keymap::controls::scroll_area as scroll_keys;
use crate::scrollbar::ScrollTarget;
pub use crate::scrollbar::thumb_geometry;

pub(crate) mod frame;
pub(crate) mod into_view;
#[cfg(test)]
mod tests_draws;
#[cfg(test)]
mod tests_into_view;

/// A scroll area with a custom scrollbar; build it with [`scroll_area`].
#[derive(IntoElement)]
pub struct ScrollArea {
    frame: frame::Frame,
    handle: ScrollHandle,
    /// Keeps the offset but takes no wheel or drag (inert content while editing).
    locked: bool,
    children: Vec<AnyElement>,
}

/// A scroll area; keep `handle` in the owning view so the offset survives frames. A content that may
/// grow past what is worth building whole changes to a [`crate::flow()`], which says how.
pub fn scroll_area(id: impl Into<SharedString>, handle: &ScrollHandle) -> ScrollArea {
    ScrollArea {
        frame: frame::Frame::new(id.into()),
        handle: handle.clone(),
        locked: false,
        children: Vec::new(),
    }
}

/// One keyboard scroll of a focused scroller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollKey {
    /// One step up.
    Up,
    /// One step down.
    Down,
    /// One step left.
    Left,
    /// One step right.
    Right,
    /// One page up.
    PageUp,
    /// One page down.
    PageDown,
    /// To the top.
    Top,
    /// To the bottom.
    Bottom,
}

/// How much of what is in view a page goes on by: some of it stays.
pub(crate) const PAGE: f32 = 0.875;

/// Keyboard scrolling of a focused scroller: a step moves `step` pixels, a page 87.5% of
/// the viewport, the ends go to the ends. Returns the new offset (`ScrollHandle` offsets
/// are zero or negative).
pub fn keyboard_offset(
    key: ScrollKey,
    offset: (f32, f32),
    max: (f32, f32),
    viewport: (f32, f32),
    step: f32,
) -> (f32, f32) {
    let page = (viewport.1 * PAGE).max(1.0);
    let (x, y) = offset;
    let next = match key {
        ScrollKey::Up => (x, y + step),
        ScrollKey::Down => (x, y - step),
        ScrollKey::Left => (x + step, y),
        ScrollKey::Right => (x - step, y),
        ScrollKey::PageUp => (x, y + page),
        ScrollKey::PageDown => (x, y - page),
        ScrollKey::Top => (x, 0.0),
        ScrollKey::Bottom => (x, -max.1),
    };
    (next.0.clamp(-max.0, 0.0), next.1.clamp(-max.1, 0.0))
}

impl ScrollArea {
    /// Gutter width and visible thumb width in CSS pixels.
    pub fn gutter(mut self, gutter: f32, thumb: f32) -> Self {
        self.frame.gutter = gutter;
        self.frame.thumb = thumb;
        self
    }
    /// Whether the bar has its end arrow buttons (on by default).
    pub fn arrows(mut self, arrows: bool) -> Self {
        self.frame.arrows = arrows;
        self
    }
    /// The custom bar of an `overflow: auto` box: no gutter and no bar until the content
    /// overflows (read from the previous frame).
    pub fn auto_gutter(mut self) -> Self {
        self.frame.auto = true;
        self
    }
    /// Takes its content's height up to `height` (CSS px are the caller's: pass device
    /// pixels already scaled) and scrolls beyond it, as a `max-height` box does.
    pub fn max_height(mut self, height: Pixels) -> Self {
        self.frame.max_height = Some(height);
        self
    }
    /// Takes its content's height, up to the room that is left in the column that it stands in.
    pub(crate) fn shrinks(mut self) -> Self {
        self.frame.shrinks = true;
        self
    }
    /// The thin platform scrollbar, whose gutter is kept also while the content does not overflow: the
    /// width of the content never depends on its height. It is set after [`ScrollArea::thin`].
    pub(crate) fn keeps_gutter(mut self) -> Self {
        self.frame.bars = Some((true, false));
        self
    }
    /// The thin platform scrollbar (widget contents).
    pub fn thin(mut self) -> Self {
        self.frame.thin = true;
        self.frame.gutter = 10.0;
        self.frame.thumb = 6.0;
        self
    }
    /// Keeps the current offset and bars but ignores the wheel (`inert` content).
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
    /// Makes the scroller a tab stop that scrolls by keyboard (`tabIndex=0` on a scrolling
    /// element), exposed with `role` and `label`.
    pub fn keyboard(
        mut self,
        focus: impl Into<ControlFocus>,
        role: gpui::Role,
        label: impl Into<SharedString>,
    ) -> Self {
        self.frame.keyboard = Some((focus.into(), role, label.into()));
        self
    }
    /// Thin bars on both axes for `content` inside a `viewport` (CSS pixels, width and
    /// height). The bars follow [`bars_needed`], so content that fits exactly never shows one.
    pub fn both_axes(mut self, content: (f32, f32), viewport: (f32, f32)) -> Self {
        self = self.thin();
        self.frame.both = true;
        self.frame.bars = Some(bars_needed(content, viewport, self.frame.gutter));
        self
    }
}

/// Which classic scrollbars a box shows (vertical, horizontal): an
/// axis overflows the full viewport, or overflows what is left once the other bar takes
/// its gutter.
pub fn bars_needed(content: (f32, f32), viewport: (f32, f32), gutter: f32) -> (bool, bool) {
    const EPSILON: f32 = 0.5;
    let (mut vertical, mut horizontal) = (
        content.1 > viewport.1 + EPSILON,
        content.0 > viewport.0 + EPSILON,
    );
    for _ in 0..2 {
        horizontal |= vertical && content.0 > viewport.0 - gutter + EPSILON;
        vertical |= horizontal && content.1 > viewport.1 - gutter + EPSILON;
    }
    (vertical, horizontal)
}

impl ParentElement for ScrollArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (handle, both) = (self.handle, self.frame.both);
        let target: Rc<dyn ScrollTarget> = Rc::new(handle.clone());
        self.frame.around(target, window, cx, |base, covered| {
            if self.locked {
                let offset = handle.offset();
                return base
                    .overflow_hidden()
                    .child(
                        div()
                            .relative()
                            .left(offset.x)
                            .top(offset.y)
                            .children(self.children),
                    )
                    .into_any_element();
            }
            let scroller = base.track_scroll(&handle).children(self.children);
            let scroller = if both {
                scroller.overflow_scroll()
            } else {
                scroller.overflow_y_scroll()
            };
            into_view::into_view(scroller, &handle, covered, both).into_any_element()
        })
    }
}

/// Makes `element` scroll `target` with the scroll area's keys
/// ([`crate::keymap::controls::scroll_area`]) while it holds the focus through `focus`: a
/// step moves `step` window pixels, a page seven eighths of the viewport, the ends go to the
/// ends. With the focus on a control inside, the keys go on. `view` is the one that draws what
/// scrolls ([`Window::current_view`] while it is drawn), and is drawn again after a step.
pub fn on_scroll_keys<E: InteractiveElement>(
    element: E,
    focus: &FocusHandle,
    target: Rc<dyn ScrollTarget>,
    step: f32,
    view: EntityId,
) -> E {
    let key = |key: ScrollKey| (focus.clone(), target.clone(), step, view, key);
    element
        .key_context(scroll_keys::CONTEXT)
        .on_action(scrolls::<scroll_keys::ScrollUp>(key(ScrollKey::Up)))
        .on_action(scrolls::<scroll_keys::ScrollDown>(key(ScrollKey::Down)))
        .on_action(scrolls::<scroll_keys::ScrollLeft>(key(ScrollKey::Left)))
        .on_action(scrolls::<scroll_keys::ScrollRight>(key(ScrollKey::Right)))
        .on_action(scrolls::<scroll_keys::PageUp>(key(ScrollKey::PageUp)))
        .on_action(scrolls::<scroll_keys::PageDown>(key(ScrollKey::PageDown)))
        .on_action(scrolls::<scroll_keys::Top>(key(ScrollKey::Top)))
        .on_action(scrolls::<scroll_keys::Bottom>(key(ScrollKey::Bottom)))
}

/// A scroll key of the scroller focused through `own`: scrolls the target and redraws its view.
/// With the focus elsewhere (a control inside) the key goes on.
fn scrolls<A: gpui::Action>(
    (own, target, step, view, key): (FocusHandle, Rc<dyn ScrollTarget>, f32, EntityId, ScrollKey),
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        if !own.is_focused(window) {
            cx.propagate();
            return;
        }
        let (o, max, seen) = (target.offset(), target.max_offset(), target.viewport().size);
        let (x, y) = keyboard_offset(
            key,
            (f32::from(o.x), f32::from(o.y)),
            (f32::from(max.x), f32::from(max.y)),
            (f32::from(seen.width), f32::from(seen.height)),
            step,
        );
        let to = point(px(x), px(y));
        match key {
            ScrollKey::Top => target.scroll_to_start(to),
            ScrollKey::Bottom => target.scroll_to_end(to),
            _ => target.set_offset(to),
        }
        cx.notify(view);
    }
}

#[cfg(test)]
mod tests {
    use super::{ScrollKey, bars_needed, keyboard_offset};

    #[test]
    fn keyboard_scrolls_like_a_focused_scroller() {
        let at = |key, y| keyboard_offset(key, (0.0, y), (0.0, 600.0), (300.0, 400.0), 40.0);
        assert_eq!(at(ScrollKey::Down, 0.0), (0.0, -40.0));
        assert_eq!(at(ScrollKey::Up, 0.0), (0.0, 0.0));
        assert_eq!(at(ScrollKey::PageDown, 0.0), (0.0, -350.0));
        assert_eq!(at(ScrollKey::PageDown, -350.0), (0.0, -600.0));
        assert_eq!(at(ScrollKey::PageUp, -350.0), (0.0, 0.0));
        assert_eq!(at(ScrollKey::Bottom, 0.0), (0.0, -600.0));
        assert_eq!(at(ScrollKey::Top, -600.0), (0.0, 0.0));
    }

    #[test]
    fn bars_appear_only_for_real_overflow() {
        // Exactly fitting content shows nothing (no self-sustaining gutter).
        assert_eq!(
            bars_needed((949.0, 512.0), (949.0, 512.0), 10.0),
            (false, false)
        );
        assert_eq!(
            bars_needed((949.0, 600.0), (949.0, 512.0), 10.0),
            (true, true)
        );
        assert_eq!(
            bars_needed((930.0, 600.0), (949.0, 512.0), 10.0),
            (true, false)
        );
        assert_eq!(
            bars_needed((1200.0, 505.0), (949.0, 512.0), 10.0),
            (true, true)
        );
        assert_eq!(
            bars_needed((1200.0, 400.0), (949.0, 512.0), 10.0),
            (false, true)
        );
    }
}
