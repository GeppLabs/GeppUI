//! A line that a person chooses: a mark, and beside it the words, which take as many lines as they
//! need. The whole of it takes the press.
//!
//! - [`one_of`] is one of several lines of which one is chosen, with a round mark. Its handler is
//!   called as it comes to be the chosen one, and not for the one that is chosen already.
//! - [`any_of`] is chosen or not by itself, with the mark of a check box.
//!
//! The lines that belong together stand in [`choices`], which says to assistive technology what
//! they are about. Which are chosen is the program's to keep: a line shows what it is told. Tab goes
//! from one to the next, Enter and Space choose, also in a [`crate::question`](fn@crate::question).
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Hsla, IntoElement, ParentElement, RenderOnce, Role, SharedString, Styled,
    Window, div, prelude::FluentBuilder,
};

use crate::controls::unchecked;
use crate::pressable::{ClickHandler, pressable};
use crate::{Accessible, AutomationId, Metrics, Theme, icon, metrics, theme, wrapped_text};

type Chosen = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The size of a line's text and its height, and of the mark, in CSS pixels.
const TEXT: (f32, f32) = (13.0, 19.0);
const MARK: f32 = 15.0;

/// A line to choose; build it with [`one_of`] or [`any_of`].
#[derive(IntoElement)]
pub struct Choice {
    id: SharedString,
    label: SharedString,
    chosen: bool,
    /// Whether others may be chosen with it.
    with_others: bool,
    detail: Option<SharedString>,
    disabled: bool,
    on_choose: Option<Chosen>,
}

/// The line `id` that says `label`, of several of which one is chosen; whether it is this one.
pub fn one_of(id: impl Into<SharedString>, label: impl Into<SharedString>, chosen: bool) -> Choice {
    Choice {
        id: id.into(),
        label: label.into(),
        chosen,
        with_others: false,
        detail: None,
        disabled: false,
        on_choose: None,
    }
}

/// The line `id` that says `label`, which is chosen or not whatever the others are.
pub fn any_of(id: impl Into<SharedString>, label: impl Into<SharedString>, chosen: bool) -> Choice {
    Choice {
        with_others: true,
        ..one_of(id, label, chosen)
    }
}

impl Choice {
    /// More about the line, below its label and quieter.
    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.detail = Some(text.into());
        self
    }

    /// Whether nobody can choose it now: dimmed, and neither the focus nor a press goes to it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with whether the line is chosen from now on, which for [`one_of`] it always is.
    pub fn on_choose(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(handler));
        self
    }

    /// What a click does.
    fn click(&self) -> Option<ClickHandler> {
        let choose = self.on_choose.clone()?;
        let (chosen, with_others) = (self.chosen, self.with_others);
        Some(Rc::new(move |_, window, cx| {
            if with_others || !chosen {
                choose(!chosen, window, cx);
            }
        }))
    }

    fn mark(&self, m: Metrics, t: Theme) -> Div {
        let (back, border) = unchecked(t);
        let round = !self.with_others;
        let filled = self.chosen && !round;
        let line: Hsla = if self.chosen { t.accent } else { border };
        div()
            .flex_none()
            .size(m.px(MARK))
            // In the middle of the first line of the words.
            .mt(m.px((TEXT.1 - MARK) / 2.0))
            .flex()
            .items_center()
            .justify_center()
            .map(|el| {
                if round {
                    el.rounded_full()
                } else {
                    el.rounded(m.px(2.0))
                }
            })
            .border(m.border(1.0))
            .border_color(line)
            .bg(if filled { t.accent } else { back })
            .when(filled, |el| {
                let check = icon("check", m).size(MARK - 3.0);
                el.child(check.color(t.primary_foreground))
            })
            .when(self.chosen && round, |el| {
                el.child(div().size(m.px(7.0)).rounded_full().bg(t.accent))
            })
    }
}

impl RenderOnce for Choice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t) = (metrics(window, cx), theme(cx));
        let role = if self.with_others {
            Role::CheckBox
        } else {
            Role::RadioButton
        };
        let mark = self.mark(m, t);
        let (line, _, ring) = pressable(self.id.clone())
            .role(role)
            .name(self.label.clone())
            .description(self.detail.clone())
            .toggled(Some(self.chosen))
            .disabled(self.disabled)
            .click_handler(self.click())
            .build(window, cx);
        let detail = self.detail.map(|detail| {
            div()
                .text_size(m.px(11.0))
                .line_height(m.px(16.0))
                .text_color(t.text_muted)
                .child(wrapped_text(detail))
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .whitespace_normal()
            .child(wrapped_text(self.label))
            .children(detail);
        let line = line
            .flex()
            .gap(m.px(8.0))
            .py(m.px(3.0))
            .rounded(m.px(4.0))
            .text_size(m.px(TEXT.0))
            .line_height(m.px(TEXT.1))
            .text_color(t.text)
            .child(mark)
            .child(words);
        ring.around(line)
    }
}

/// The lines that belong together; build it with [`choices`].
#[derive(IntoElement)]
pub struct Choices {
    id: SharedString,
    about: SharedString,
    children: Vec<AnyElement>,
}

/// A group `id` of lines under the words `about`, which say what they are about.
pub fn choices(id: impl Into<SharedString>, about: impl Into<SharedString>) -> Choices {
    Choices {
        id: id.into(),
        about: about.into(),
        children: Vec::new(),
    }
}

impl ParentElement for Choices {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Choices {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t) = (metrics(window, cx), theme(cx));
        let about = div()
            .text_size(m.px(TEXT.0))
            .line_height(m.px(TEXT.1))
            .font_weight(crate::css_weight(600.0))
            .text_color(t.text)
            .whitespace_normal()
            .child(wrapped_text(self.about.clone()));
        div()
            .automation_id(self.id)
            .accessible(Role::Group, self.about)
            .flex()
            .flex_col()
            .gap(m.px(2.0))
            .child(about)
            .children(self.children)
    }
}

#[cfg(test)]
mod tests;
