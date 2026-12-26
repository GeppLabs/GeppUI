//! A row that shows its first items that fit whole.
//!
//! It is for what is good to have and can go: it takes the room that the elements beside it leave,
//! and its base width is zero, so none of them gives way to it. Beside an element that grows too it
//! gets only its share of that room. Each item has its own width and is never shortened, and the
//! items stand at the start of the row. The row stops at the first item that does not fit; no item
//! after that one is shown, also when it is narrower. What is left out is not there for the person:
//! it is not painted, no press and no Tab goes to it and assistive technology does not read it.
//!
//! Every item is built and laid out in each frame, also one that is left out. So the row is for few
//! items, and what opens belongs outside it, such as a menu or a `select`: open in an item that is
//! left out, it would be built as open with nothing of it on screen.
//!
//! An item that has the focus takes it along when it stops fitting. In a window that calls
//! [`crate::focus::keep()`] an element around the row has the keyboard meanwhile, and the item has
//! it again when it fits.
//!
//! Where nothing around stretches it, the row is as high as its highest item, a left out one
//! included, so its height stays the same while its width changes.
use gpui::{
    AlignItems, AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, RenderOnce, Style, Styled,
    Window, div, px,
};

use crate::metrics;

#[cfg(test)]
mod tests;

/// How far past the end of the row an item can end and still fit. The ends are sums of parts of a
/// pixel, and those of two elements at one place can differ in their last digit.
const NEAR: Pixels = px(0.01);

/// A row that shows its first items that fit whole; build it with [`fitting_row`].
#[derive(IntoElement)]
pub struct FittingRow {
    items: Vec<AnyElement>,
    gap: f32,
}

/// A row without items, for a place whose elements stand side by side.
pub fn fitting_row() -> FittingRow {
    FittingRow {
        items: Vec::new(),
        gap: 0.0,
    }
}

impl FittingRow {
    /// The space between two items, in CSS pixels (none by default).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl ParentElement for FittingRow {
    fn extend(&mut self, items: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(items);
    }
}

impl RenderOnce for FittingRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // An item is as wide as it is by itself, whatever it would do in a narrow place.
        let own = |item| div().flex_none().child(item).into_any_element();
        Row {
            items: self.items.into_iter().map(own).collect(),
            gap: metrics(window, cx).px(self.gap),
        }
    }
}

/// The element that lays out all the items and goes on with those that fit.
struct Row {
    items: Vec<AnyElement>,
    gap: Pixels,
}

impl Element for Row {
    /// The layout of each item, in their order.
    type RequestLayoutState = Vec<LayoutId>;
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
    ) -> (LayoutId, Vec<LayoutId>) {
        let mut style = Style {
            display: Display::Flex,
            align_items: Some(AlignItems::Center),
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_basis: px(0.0).into(),
            ..Style::default()
        };
        style.min_size.width = px(0.0).into();
        style.gap.width = self.gap.into();
        let items: Vec<LayoutId> = self
            .items
            .iter_mut()
            .map(|item| item.request_layout(window, cx))
            .collect();
        let row = window.request_layout(style, items.iter().copied(), cx);
        (row, items)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        items: &mut Vec<LayoutId>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let end = bounds.right() + NEAR;
        let fits = |item: &&LayoutId| window.layout_bounds(**item).right() <= end;
        let shown = items.iter().take_while(fits).count();
        self.items.truncate(shown);
        for item in &mut self.items {
            item.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for item in &mut self.items {
            item.paint(window, cx);
        }
    }
}
