//! Two frames around a content among others, such as the turns of a conversation.
//!
//! A [`card`] says what it is about: a line with a title and a state, its content, and its buttons at
//! the end below. A [`bubble`] says whose it is by its place: a soft frame at the end side, as wide as
//! its content and at most 85% of the place. One with a long content is drawn in slices
//! ([`bubble_slice`]).
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Styled, WeakFocusHandle, Window, div, prelude::FluentBuilder,
    relative,
};

use crate::focus::{self, ControlFocus};
use crate::{Accessible, AutomationId, Button, Ring, css_weight, fonts, metrics, own_order, theme};
use offered::Offered;

mod offered;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_around;
#[cfg(test)]
mod tests_asks;
#[cfg(test)]
mod tests_offered;
#[cfg(test)]
mod tests_press;
#[cfg(test)]
mod tests_slices;

/// The most of its place that a bubble takes.
const WIDEST: f32 = 0.85;

/// A frame with a title; build it with [`card`].
#[derive(IntoElement)]
pub struct Card {
    id: SharedString,
    title: SharedString,
    state: Option<AnyElement>,
    asks: Option<u64>,
    children: Vec<AnyElement>,
    buttons: Vec<Button>,
}

/// A card whose automation id is `id`, about what `title` says: a group with that name for assistive
/// technology. The title is one line in its [`own_order`], cut at its end; the whole of it is the name.
///
/// **What a card asks.** What a person decides by goes in the content, since a title is cut. What it asks
/// never changes under one id, nor under one [`crate::PartKey`] in a flow: another question is another
/// card, or another number of this one ([`Card::asks`]). A card without a number has no such rule for its
/// title: its buttons may take a press where the title never was in view. So a program gives a number to
/// each card whose buttons give something.
pub fn card(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Card {
    Card {
        id: id.into(),
        title: own_order(title),
        state: None,
        asks: None,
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
    /// Which question it asks, by a `number` of the program. Another number is another question under the same
    /// id, and a number is never used again for another one. A press that began on the former question answers
    /// nothing when it ends, and the half second before the buttons take a press begins again
    /// ([`Card::button`]).
    ///
    /// **What a button calls has to take its number with it, and the program has to drop the press when
    /// another number is the current one.** The program may have gone on to another question that no frame
    /// has shown yet: the press is one for the question that the person saw.
    ///
    /// **Its title comes first.** The buttons take no press, by pointer, key or assistive technology, before
    /// all of the line of the title was in view for half a second for this number, with nothing over its
    /// beginning. One that is out of view again sooner, or under something, was not seen. While it was not, and
    /// is out of view or under something, the buttons look turned off. In a window that is not the active one
    /// it counts only for as long as it is in view: the person may be looking at another program. This half
    /// second and the one of the buttons run side by side: a card that comes into view as a whole takes a
    /// press as soon as any other.
    ///
    /// So what the question is about goes right under the title, and what is long after that: whether the
    /// person saw the content the card does not know. What was seen once counts for as long as the card is
    /// drawn. One that was not drawn for a frame, as one that a flow left out, begins anew. In a place that is
    /// lower than the line a person scrolls over it, and each part counts once it was in view. Where a card
    /// never shows all of it the buttons stay off: the program has to give the card that room.
    ///
    /// What was over the buttons the card knows only where the pointer is. A finger has no place before its
    /// tap, so a tap that was meant for something that just went from there can still answer.
    ///
    /// **Such a card does not go in a cached view** ([`gpui::Entity::cached`]). While such a view is drawn as it
    /// was, nothing in it is looked at: not what comes over the title, nor what goes.
    ///
    /// The frame and the content stay what they were: what is open in the content stays open, and assistive
    /// technology keeps its place. So a control in the content keeps the focus and takes a press at once, also
    /// for another question: nothing that widens an answer goes there.
    ///
    /// **The focus.** An answer that has it gives it to the card when the question changes, so that the next
    /// Enter answers nothing. Tab goes on from there. The card has a focus for this alone: it is no stop of
    /// Tab, and a press does not give it one. Assistive technology reads the card when the focus comes to it,
    /// and hears nothing of a change when the focus is there already or elsewhere: the program announces the
    /// question ([`crate::Announcer`]).
    ///
    /// The handles are those of the window's registry ([`crate::focus::handle`]), so that no answer has the
    /// one of an answer to another question. That of an answer has the id of its button, `::` and the
    /// number. That of the card has the id of the card, each `:` in it written `:.`, and `:asks`. Of what a
    /// program gives with [`Button::focus()`] the card takes only whether Tab stops there.
    pub fn asks(mut self, number: u64) -> Self {
        self.asks = Some(number);
        self
    }
    /// The next one of the buttons below the content. They stand at the end side, and go on in another
    /// line where they have no room. One that is wider than the card is as wide as the card, and its label
    /// is cut at its end. Its automation id is that of the card, `::` and its own, so that the buttons of
    /// two cards are apart. A `:` in that of the card is written `:.` in it.
    ///
    /// The buttons take no press, by pointer or key, for half a second after they come into view or to
    /// another place, or after something went that was over them under the pointer: a person may be about to
    /// press something else. They look the same all the while. The second press of a double click they never
    /// take.
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button.within(&self.id));
        self
    }
}

/// Which question a card asked in the last frame, and the focus of each answer to it.
#[derive(Default)]
struct Asked {
    number: Option<u64>,
    answers: Vec<WeakFocusHandle>,
}

impl Card {
    /// Gives each answer to the question `number` a focus of its own, and the card the one that an answer to
    /// another question had. The handle of the card, while it has the focus.
    fn own_focus(&mut self, number: u64, window: &mut Window, cx: &mut App) -> Option<FocusHandle> {
        let mut answers = Vec::new();
        for button in &mut self.buttons {
            let own = focus::handle(format!("{}::{number}", button.id), window, cx);
            answers.push(own.downgrade());
            // A handle of the program could be that of an answer to another question too.
            let said = button.focus.take();
            let stops = said.is_none_or(|said| said.is_tab_stop());
            button.focus = Some(ControlFocus::from(own).tab_stop(stops));
        }
        let key = ElementId::Name(format!("{}::asked", self.id).into());
        let asked = window.use_keyed_state(key, cx, |_, _| Asked::default());
        let now = Asked {
            number: Some(number),
            answers,
        };
        let last = asked.update(cx, |asked, _| std::mem::replace(asked, now));
        // The id of no button has a `:` alone in it.
        let own = format!("{}:asks", self.id.replace(':', ":."));
        let own = focus::handle(own, window, cx);
        let focused = window.focused(cx);
        let had_it = focused.is_some_and(|focused| last.answers.iter().any(|own| *own == focused));
        if had_it && last.number != Some(number) {
            window.focus(&own, cx);
        }
        Some(own).filter(|own| own.is_focused(window))
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let number = self.asks;
        let own = number.and_then(|number| self.own_focus(number, window, cx));
        let (m, t) = (metrics(window, cx), theme(cx));
        let ring = own.as_ref();
        let ring = ring.map(|own| Ring::of(own, m.px(2.0), window, cx));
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
        let has_buttons = !self.buttons.is_empty();
        let offered = has_buttons.then(|| Offered::of(&self.id, self.asks, window, cx));
        let asks = offered.as_ref().filter(|_| number.is_some());
        let line = div()
            .relative()
            .flex()
            .items_center()
            .gap(m.px(8.0))
            .children(asks.map(Offered::sees_title))
            .child(title)
            .children(self.state.map(|state| div().flex_none().child(state)));
        let has_content = !self.children.is_empty();
        let card = div()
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
            .children(offered.map(|offered| {
                let lacks = offered.lacks();
                let buttons = self.buttons.into_iter();
                let buttons = buttons.map(|button| button.fits().waits(lacks));
                let line = offered.line().flex().flex_wrap().justify_end();
                line.gap(m.px(8.0)).children(buttons)
            }))
            .when_some(own, |el, own| el.track_focus(&own));
        ring.unwrap_or_default().around(card)
    }
}

/// Which part of a bubble a [`bubble_slice`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleSlice {
    /// The one at the top, with the upper corners and the space above the content.
    First,
    /// One between two others.
    Middle,
    /// The one at the bottom, with the lower corners and the space below the content.
    Last,
    /// The one of a bubble that has no other, yet or at all: with all the corners and both spaces.
    Only,
}

/// A soft frame at the end side; build it with [`bubble`] or [`bubble_slice`].
#[derive(IntoElement)]
pub struct Bubble {
    id: SharedString,
    /// None for a slice: the group that it is in has the name.
    name: Option<SharedString>,
    slice: Option<BubbleSlice>,
    children: Vec<AnyElement>,
}

/// A bubble whose automation id is `id`. `name` says whose it is, such as "You", since assistive
/// technology does not see its place.
pub fn bubble(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Bubble {
    Bubble {
        id: id.into(),
        name: Some(name.into()),
        slice: None,
        children: Vec::new(),
    }
}

/// A part of a bubble that is laid out part by part, each a part of a [`crate::flow()`], so that a frame
/// costs what is in view of it. One right below the other, from a [`BubbleSlice::First`] to a
/// [`BubbleSlice::Last`], they look like one [`bubble`] that is as wide as a bubble may be, whatever is in
/// them: a frame that is as wide as its content would need all of it. A [`BubbleSlice::Only`] is as wide,
/// so that a bubble keeps its width when a second part comes.
///
/// The space between two parts of the content goes inside a slice, since the frame ends where the slice
/// does. A slice is nothing of its own for assistive technology: the group of the flow that they are in
/// ([`crate::FlowParts::group`]) says whose the bubble is.
pub fn bubble_slice(id: impl Into<SharedString>, slice: BubbleSlice) -> Bubble {
    Bubble {
        id: id.into(),
        name: None,
        slice: Some(slice),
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
        let (space, corner) = (m.px(9.0), m.px(14.0));
        let is_first = matches!(
            self.slice,
            None | Some(BubbleSlice::First | BubbleSlice::Only)
        );
        let is_last = matches!(
            self.slice,
            None | Some(BubbleSlice::Last | BubbleSlice::Only)
        );
        let own = div()
            .automation_id(self.id)
            .when_some(self.name, |el, name| el.accessible(Role::Group, name))
            .max_w(relative(WIDEST))
            .when(self.slice.is_some(), |el| el.w(relative(WIDEST)))
            .min_w_0()
            .px(m.px(14.0))
            .when(is_first, |el| el.pt(space).rounded_t(corner))
            .when(is_last, |el| el.pb(space).rounded_b(corner))
            .bg(t.accent_soft)
            .text_color(t.text)
            .children(self.children);
        div().w_full().flex().justify_end().child(own)
    }
}
