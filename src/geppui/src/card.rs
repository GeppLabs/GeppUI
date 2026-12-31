//! Two frames around a content among others, such as the turns of a conversation.
//!
//! A [`card`] says what it is about: a line with a title and a state, its content, and its buttons at
//! the end below. A [`bubble`] says whose it is by its place: a soft frame at the end side, as wide as
//! its content and at most 85% of the place.
use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, Styled, Window, canvas, div, prelude::FluentBuilder,
    relative,
};

use crate::keymap::controls::pressable::Activate;
use crate::wait::Wait;
use crate::{
    Accessible, AutomationId, Button, appearance, css_weight, fonts, metrics, own_order, theme,
};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_press;

/// The most of its place that a bubble takes.
const WIDEST: f32 = 0.85;
/// How long the buttons of a card are in view before they take a press, in milliseconds.
const TAKES_AFTER: f64 = 500.0;

/// A frame with a title; build it with [`card`].
#[derive(IntoElement)]
pub struct Card {
    id: SharedString,
    title: SharedString,
    state: Option<AnyElement>,
    children: Vec<AnyElement>,
    buttons: Vec<Button>,
}

/// A card whose automation id is `id`, about what `title` says: a group with that name for assistive
/// technology. The title is one line in its [`own_order`], cut at its end; the whole of it is the name.
///
/// **What a card asks.** What a person decides by goes in the content, since a title is cut. What it asks
/// never changes under one id, nor under one [`crate::PartKey`] in a flow: another question is another
/// card.
pub fn card(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Card {
    Card {
        id: id.into(),
        title: own_order(title),
        state: None,
        children: Vec::new(),
        buttons: Vec::new(),
    }
}

impl Card {
    /// The state at the end of the line of the title, such as a [`crate::badge`](mod@crate::badge).
    pub fn state(mut self, state: impl IntoElement) -> Self {
        self.state = Some(state.into_any_element());
        self
    }
    /// The next one of the buttons below the content. They stand at the end side, and go on in another
    /// line where they have no room. Its automation id is that of the card, `-` and its own, so that the
    /// buttons of two cards are apart.
    ///
    /// The buttons take no press, by pointer or key, for half a second after they come into view or to
    /// another place: a card may come where a person is about to press something else. They look the same
    /// all the while.
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button.within(&self.id));
        self
    }
}

/// The line of the buttons of the card with this id, which take a press when they were in view, in the same
/// place, for long enough.
fn buttons(id: &str, window: &mut Window, cx: &mut App) -> Div {
    let key = ElementId::Name(format!("{id}::since").into());
    let since = window.use_keyed_state(key, cx, |_, _| {
        Rc::new(Cell::new(None::<(Wait, Bounds<Pixels>)>))
    });
    let since = since.read(cx).clone();
    let too_early = {
        let since = since.clone();
        move |cx: &App| {
            let clock = appearance(cx).clock;
            let is_long = |(wait, _): (Wait, _)| wait.is_over(clock.now());
            !clock.frozen() && !since.get().is_some_and(is_long)
        }
    };
    let of_key = too_early.clone();
    let sees = canvas(
        move |bounds, window, cx| {
            let is_seen = bounds.intersects(&window.content_mask().bounds);
            let here = since.get().filter(|(_, place)| *place == bounds);
            let new = || Wait::new(appearance(cx).clock.now(), TAKES_AFTER);
            let first = here.unwrap_or_else(|| (new(), bounds));
            since.set(is_seen.then_some(first));
        },
        |_, (), _, _| {},
    );
    div()
        .relative()
        .child(sees.absolute().inset_0())
        // Before the button hears of it. A press of assistive technology is one of the pointer.
        .capture_any_mouse_down(move |_, _, cx| {
            if too_early(cx) {
                cx.stop_propagation();
            }
        })
        .capture_action::<Activate>(move |_, _, cx| {
            if of_key(cx) {
                cx.stop_propagation();
            }
        })
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t) = (metrics(window, cx), theme(cx));
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .font_family(fonts(cx).ui.name.clone())
            .font_weight(css_weight(600.0))
            .text_size(m.px(13.0))
            .line_height(m.px(20.0))
            .text_color(t.text)
            .child(self.title.clone());
        let line = div()
            .flex()
            .items_center()
            .gap(m.px(8.0))
            .child(title)
            .children(self.state.map(|state| div().flex_none().child(state)));
        let has_content = !self.children.is_empty();
        let has_buttons = !self.buttons.is_empty();
        let buttons = has_buttons.then(|| buttons(&self.id, window, cx));
        div()
            .automation_id(self.id)
            .accessible(Role::Group, self.title)
            .w_full()
            .flex()
            .flex_col()
            .gap(m.px(10.0))
            .p(m.px(12.0))
            .rounded(m.px(10.0))
            .border(m.border(1.0))
            .border_color(t.border)
            .bg(t.surface)
            .child(line)
            .when(has_content, |el| {
                let content = div().w_full().flex().flex_col().children(self.children);
                el.child(content)
            })
            .children(buttons.map(|line| {
                let line = line.flex().flex_wrap().justify_end().gap(m.px(8.0));
                line.children(self.buttons)
            }))
    }
}

/// A soft frame at the end side; build it with [`bubble`].
#[derive(IntoElement)]
pub struct Bubble {
    id: SharedString,
    name: SharedString,
    children: Vec<AnyElement>,
}

/// A bubble whose automation id is `id`. `name` says whose it is, such as "You", since assistive
/// technology does not see its place.
pub fn bubble(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Bubble {
    Bubble {
        id: id.into(),
        name: name.into(),
        children: Vec::new(),
    }
}

impl ParentElement for Bubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Bubble {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, t) = (metrics(window, cx), theme(cx));
        let own = div()
            .automation_id(self.id)
            .accessible(Role::Group, self.name)
            .max_w(relative(WIDEST))
            .min_w_0()
            .px(m.px(14.0))
            .py(m.px(9.0))
            .rounded(m.px(14.0))
            .bg(t.accent_soft)
            .text_color(t.text)
            .children(self.children);
        div().w_full().flex().justify_end().child(own)
    }
}
