//! The box around a [`TextArea`]: its border, its ground and the ring of the focus, with a row above the text and
//! one below it for the program, such as what goes with a message and the button that sends it.
//!
//! The frame is decoration: the area keeps its own id, role and name. A press in it goes to the text, but for one
//! on a control in a row that takes the focus itself or is turned off.
use gpui::{
    AnyElement, App, Entity, Focusable, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, StyleRefinement, Styled, Window, div,
    prelude::{FluentBuilder, Refineable},
};

use crate::{Ring, TextArea, metrics, theme};

#[cfg(test)]
mod tests;

/// The frame of a text area; build it with [`area_frame`]. The styles of the program refine its own.
#[derive(IntoElement)]
pub struct AreaFrame {
    area: Entity<TextArea>,
    style: StyleRefinement,
    above: Option<AnyElement>,
    below: Option<AnyElement>,
}

/// The frame of `area`: a radius of 8px, and a padding of 11px beside the text and 8px above and below. It is as
/// high as what is in it. In a place that is lower the text scrolls, and the rows stay.
pub fn area_frame(area: &Entity<TextArea>) -> AreaFrame {
    AreaFrame {
        area: area.clone(),
        style: StyleRefinement::default(),
        above: None,
        below: None,
    }
}

impl AreaFrame {
    /// What stands above the text, 8px from it.
    pub fn above(mut self, row: impl IntoElement) -> Self {
        self.above = Some(row.into_any_element());
        self
    }
    /// What stands below the text, 8px from it.
    pub fn below(mut self, row: impl IntoElement) -> Self {
        self.below = Some(row.into_any_element());
        self
    }
}

impl Styled for AreaFrame {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The ring of the frame of `area`: as its caret, whatever the last input was.
fn ring_of(area: &TextArea, window: &Window, cx: &App) -> Ring {
    let width = metrics(window, cx).px(2.0);
    Ring::whatever_came(&area.focus_handle(cx), width, window, cx).enabled(!area.is_disabled())
}

impl RenderOnce for AreaFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (t, m) = (theme(cx), metrics(window, cx));
        let area = self.area.read(cx);
        let (ring, focus) = (ring_of(area, window, cx), area.focus_handle(cx));
        let disabled = area.is_disabled();
        let row = |row: AnyElement| div().flex_none().child(row);
        let mut frame = div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap(m.px(8.0))
            .px(m.px(11.0))
            .py(m.px(8.0))
            .rounded(m.px(8.0))
            .border(m.border(1.0))
            .border_color(t.input_border)
            .bg(t.input)
            .when(disabled, crate::focus::takes_press)
            .when(!disabled, |el| {
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // The text itself, or a control in a row, took it.
                        if !window.default_prevented() {
                            window.focus(&focus, cx);
                            window.prevent_default();
                        }
                    })
            })
            .children(self.above.map(row))
            .child(self.area)
            .children(self.below.map(row));
        frame.style().refine(&self.style);
        ring.around(frame)
    }
}
