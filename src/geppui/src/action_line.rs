//! Something that was done, or goes on, in one line: what it is, and its state in words. When there is
//! more to say, the line opens and shows it below.
//!
//! It is for what a person may pass over, such as each step that led to an answer. What they have to
//! answer is a [`crate::card`](mod@crate::card).
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::FluentBuilder,
};

use crate::focus::ControlFocus;
use crate::pressable::ClickHandler;
use crate::{Accessible, AutomationId, fonts, icon, metrics, own_order, pressable, theme};

#[cfg(test)]
mod tests;

/// Hears whether the line is to be open.
type Toggled = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A line that opens; build it with [`action_line`].
#[derive(IntoElement)]
pub struct ActionLine {
    id: SharedString,
    text: SharedString,
    state: SharedString,
    color: Option<Hsla>,
    is_open: bool,
    on_toggle: Option<Toggled>,
    focus: Option<ControlFocus>,
    children: Vec<AnyElement>,
}

/// The line whose automation id is `id`, about what `text` says, with its `state` in words at the end,
/// such as "Done". Both are in their [`own_order`]; the text is cut at its end, the state never.
pub fn action_line(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    state: impl Into<SharedString>,
) -> ActionLine {
    ActionLine {
        id: id.into(),
        text: own_order(text),
        state: own_order(state),
        color: None,
        is_open: false,
        on_toggle: None,
        focus: None,
        children: Vec::new(),
    }
}

impl ActionLine {
    /// The colour of the state; that of secondary text without it.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
    /// Whether it is open, and shows its children below. A program gives it children only when it is: those
    /// of one that is not are made in each frame, and shown in none.
    pub fn open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }
    /// Called with whether it is to be open when the person presses the line. A line without this does
    /// not open: it is text.
    pub fn on_toggle(mut self, heard: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(heard));
        self
    }
    /// Uses a focus handle of the program, which can put the focus on the line, say that Tab passes it over,
    /// and tell that it has the focus also while it is not drawn. A line that is text has no focus.
    pub fn focus(mut self, handle: impl Into<ControlFocus>) -> Self {
        self.focus = Some(handle.into());
        self
    }
}

impl ParentElement for ActionLine {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ActionLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t, is_open) = (metrics(window, cx), theme(cx), self.is_open);
        let turns = if is_open { 0.5 } else { 0.0 };
        let sign = icon("chevron-right", m).size(14.0).color(t.text_muted);
        let sign = self
            .on_toggle
            .is_some()
            .then(|| sign.rotate_half_turns(turns));
        let text = div().min_w_0().truncate().child(self.text.clone());
        let state = div()
            .flex_none()
            .text_color(self.color.unwrap_or(t.text_muted))
            .child(self.state.clone());
        let line = div()
            .flex()
            .items_center()
            .gap(m.px(6.0))
            .h(m.px(28.0))
            .px(m.px(6.0))
            .font_family(fonts(cx).ui.name.clone())
            .text_size(m.px(12.0))
            .line_height(m.px(18.0))
            .text_color(t.text)
            .children(sign)
            .child(text)
            .child(div().flex_1())
            .child(state);
        let line = match self.on_toggle {
            None => div()
                .automation_id(self.id)
                .accessible(Role::Label, self.text)
                .accessible_description(self.state)
                .child(line)
                .into_any_element(),
            Some(toggled) => {
                let heard: ClickHandler = Rc::new(move |_: &ClickEvent, window, cx| {
                    toggled(&!is_open, window, cx);
                });
                pressable(self.id)
                    .role(Role::DisclosureTriangle)
                    .name(self.text)
                    .description(Some(self.state))
                    .expanded(Some(is_open))
                    .hover_style(move |style| style.bg(t.control_hover))
                    .click_handler(Some(heard))
                    .focus(self.focus)
                    .rounded(m.px(6.0))
                    .child(line)
                    .into_any_element()
            }
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(line)
            .when(is_open, |el| {
                let inside = div().w_full().pl(m.px(26.0)).pr(m.px(6.0)).pb(m.px(6.0));
                el.child(inside.children(self.children))
            })
    }
}
