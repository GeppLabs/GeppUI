//! A question whose answer gives something to somebody, such as access to a folder: one that a
//! person has to mean.
//!
//! ```text
//! question("share", "Share this folder?", answer("Not now", close), answer("Share", share))
//!     .asks(icon("logo", m), "The program asks")
//!     .subject("notes", "/home/ana/notes")
//!     .fact("Whoever it is shared with can change any file in it.")
//! ```
//!
//! It hangs from the top of the window and darkens all the rest, the bars of the window with it. Who
//! asks and the title stay above, the buttons below, and what is between them scrolls when the
//! window is too low for it, so that the buttons are always in view.
//!
//! - **What it is about is seen first.** The answer that gives something waits until the name, the
//!   place and the facts have been in view, each part of them once; what the person chooses below
//!   them does not count. Where all of it fits that is at once. Elsewhere the program's own words
//!   say what is missing ([`Question::see_first`]), and the person scrolls with the wheel, the bar
//!   or the keys, also with the focus on the answer that gives nothing. Other words in the question
//!   are seen anew, and so are the same ones in less room than before, as long as some were not.
//! - **That answer waits a second then**, and looks like it. Each key and each press
//!   starts the second again, and so do a button that moved, a focus that was taken back, a window
//!   that becomes the active one and another choice in it ([`Question::revision`]); nothing else
//!   does. The press or the key has to begin when it is over, in the active window, with the button
//!   shown as one that can be pressed. The key that opened the question, one that is held down, a
//!   second press of a double click, a press with another button of the pointer down, one that
//!   waited while the program did something else: none of them is an answer. A click of assistive
//!   technology is a press at the middle of the button and goes the same way, and the button says
//!   that it is not available. A tap of a finger is a press and its end at once.
//! - **The other answer does not wait.** Its button has the focus when the question comes, and Escape
//!   gives it too. One key is an exception: after a question that a key brought, the first one that
//!   goes down in its first second may be that key, still held, and is no answer unless it is Escape.
//!   A press outside does nothing. Of two answers in one frame the first counts.
//! - **No answer gives nothing.** A question that the program draws no more, or whose window closes,
//!   calls neither: the program takes that as the answer that gives nothing.
//! - **Nothing covers it** in its window, whichever opened later: no layer of any
//!   [`crate::Band`], no tooltip, no picture of something that is dragged. What is behind takes no
//!   press, no wheel and no key ([`crate::keymap::controls::question`]), and the focus comes back
//!   from there.
//! - **One at a time.** A question that is asked while another one shows is not drawn. It comes when
//!   the other is gone, and has its whole second then.
//! - Assistive technology finds the question alone, and no listener behind it hears a key, when the
//!   root of the window stands in a [`crate::layers::ground`].
//!
//! What it asks about does not change under one id: another question is another id. A program
//! answers with a new look at that, since it may have changed in the meantime.
//!
//! "Seen" and "shown" are of the window: that a frame with it was given to the screen. Whether the
//! window of another program was over it nobody says.
//!
//! **What the framework leaves to the program.** Its own prompt is above the question, which takes
//! no answer that gives something until that is gone. A listener that a program puts on the window
//! itself, and not on an element, hears every press and every wheel: it has to ask whether its
//! place is under the pointer (`Hitbox::is_hovered`) and not only whether the position is in its
//! bounds. One of keys that hears them for the whole program hears those of a question too.
use std::rc::Rc;

use gpui::{
    AnyElement, App, Canvas, ClickEvent, Div, Element, ElementId, Empty, Entity,
    InteractiveElement, IntoElement, KeyUpEvent, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, canvas, div, point,
    prelude::FluentBuilder, px,
};

use crate::keymap::controls::question::{CONTEXT, FocusNext, FocusPrevious, MORE, Refuse};
use crate::layers::{self, focus_next, focus_previous};
use crate::{
    Accessible, Announce, AutomationId, Band, DialogButtonKind, Metrics, css_weight, dialog_button,
    fonts, layer, metrics, scroll_area, theme, wrapped_text,
};

use asked::{Asked, Look};
use subject::{shown_name, shown_place};

mod asked;
mod between;
mod frames;
mod hush;
mod keys;
mod seen;
mod subject;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_frames;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_over;
#[cfg(test)]
mod tests_press;
#[cfg(test)]
mod tests_rings;
#[cfg(test)]
mod tests_seen;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The width of the panel, in CSS pixels.
const WIDTH: f32 = 420.0;
/// How far the panel reaches over the bar that it hangs from, where nothing but the program draws.
const HOLDS: f32 = 6.0;
/// The least room, in CSS pixels, in which who asks and the title stay above what scrolls.
const LOW: f32 = 260.0;

/// One answer to a question: what its button says, and what it does. Build it with [`answer`].
pub struct Answer {
    label: SharedString,
    does: Handler,
}

/// The answer `label`, which does `does`.
pub fn answer(
    label: impl Into<SharedString>,
    does: impl Fn(&mut Window, &mut App) + 'static,
) -> Answer {
    Answer {
        label: label.into(),
        does: Rc::new(does),
    }
}

/// A question; build it with [`question`].
#[derive(IntoElement)]
pub struct Question {
    id: SharedString,
    title: SharedString,
    refuse: Answer,
    accept: Answer,
    asks: Option<(AnyElement, SharedString)>,
    subject: Option<(SharedString, SharedString)>,
    facts: Vec<SharedString>,
    ready: Option<SharedString>,
    see_first: Option<SharedString>,
    revision: u64,
    hangs_from: f32,
    children: Vec<AnyElement>,
}

/// A question whose automation id is `id`. `refuse` gives nothing, and is what Escape does;
/// `accept` gives something, and waits. The buttons have the ids `{id}-refuse` and `{id}-accept`.
///
/// It shows for as long as the program draws it, so both answers take it away. The focus then goes
/// where the program puts it.
pub fn question(
    id: impl Into<SharedString>,
    title: impl Into<SharedString>,
    refuse: Answer,
    accept: Answer,
) -> Question {
    Question {
        id: id.into(),
        title: title.into(),
        refuse,
        accept,
        asks: None,
        subject: None,
        facts: Vec::new(),
        ready: None,
        see_first: None,
        revision: 0,
        hangs_from: 0.0,
        children: Vec::new(),
    }
}

impl Question {
    /// Who asks, above the title: the mark of the program and a line of text.
    pub fn asks(mut self, mark: impl IntoElement, who: impl Into<SharedString>) -> Self {
        self.asks = Some((mark.into_any_element(), who.into()));
        self
    }
    /// What the question is about: its name and its place, such as a path, both as they came from
    /// outside. They stand apart from the words of the program, whole, on as many lines as they
    /// take. A character that is not seen, that looks like a space and is none, that covers its
    /// neighbours or that turns the direction of others is a mark, and so is a space where nobody
    /// would see it or count it: at an end of the name or of a part of the place, or beside another
    /// one. Where a line ends at any other space, that is room at the beginning of the next line. The
    /// parts of a path keep their order. Two ways to write what looks the same have no mark: letters of
    /// two scripts, or one letter with its accent in it and with the accent after it. What tells two
    /// such places apart is for the program to say in a [`Question::fact`].
    pub fn subject(
        mut self,
        name: impl Into<SharedString>,
        place: impl Into<SharedString>,
    ) -> Self {
        self.subject = Some((shown_name(name.into()), shown_place(place.into())));
        self
    }
    /// The next thing that the person is to know before the answer, a paragraph of its own. It is
    /// shown as it is: a program marks what in it comes from outside ([`crate::own_order`]).
    pub fn fact(mut self, text: impl Into<SharedString>) -> Self {
        self.facts.push(text.into());
        self
    }
    /// What assistive technology says when `accept` can be given: once, however often the wait
    /// starts again after that. The button says at any time whether it is available.
    pub fn ready(mut self, text: impl Into<SharedString>) -> Self {
        self.ready = Some(text.into());
        self
    }
    /// What the person has to do before `accept` when the window has no room for the name, the place
    /// and the facts at once: to scroll. It stands above the buttons, and assistive technology says
    /// it of the button, only until all of that has been in view. A program gives it to each
    /// question: without it nothing says why the button waits.
    pub fn see_first(mut self, text: impl Into<SharedString>) -> Self {
        self.see_first = Some(text.into());
        self
    }
    /// The number of what the person chose in the question: with another one the wait starts again,
    /// so that `accept` is never given to more than they had a second to see.
    pub fn revision(mut self, revision: u64) -> Self {
        self.revision = revision;
        self
    }
    /// The height of the bar at the top of the window that the question hangs from, in CSS pixels.
    /// The panel reaches a little over it. Without a bar it hangs from the edge of the window.
    pub fn hangs_from(mut self, height: f32) -> Self {
        self.hangs_from = height;
        self
    }

    /// What assistive technology says of the question after its title.
    fn description(&self) -> SharedString {
        let who = self.asks.iter().map(|(_, who)| who);
        let subject = self.subject.iter().flat_map(|(name, place)| [name, place]);
        let all = who.chain(subject).chain(&self.facts);
        let all: Vec<&str> = all.map(|text| text.as_ref()).collect();
        all.join("\n").into()
    }
}

/// What the person chooses in the question, below its facts: controls of the library, a few of them,
/// since each is drawn in each frame; many lines stand in a [`crate::list()`]. An element of the
/// program's own gets the keys that it binds in the keymap for contexts within the question, and no
/// others. A field of text gets no letters.
impl ParentElement for Question {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Question {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::Name(format!("{}::asked", self.id).into());
        let asked = window.use_keyed_state(key, cx, Asked::new);
        if !layers::claim(&asked, Asked::goes_up, window, cx) {
            // Another one shows.
            asked.update(cx, |asked, _| asked.frames.is_left_out());
            return Empty.into_any_element();
        }
        let safe = crate::focus::handle(format!("{}-refuse", self.id), window, cx);
        let refuse = self.refuse.does.clone();
        asked.update(cx, |asked, _| asked.refuse = refuse);
        let description = self.description();
        let words = [self.title.clone(), description.clone()];
        let look = Asked::drawn(&asked, &safe, self.revision, words, window, cx);

        let (m, view) = (metrics(window, cx), window.viewport_size());
        let top = m.px((self.hangs_from - HOLDS).max(0.0));
        let most = view.height - top - m.px(9.0);
        let width = m.px(WIDTH).min(view.width - m.px(22.0));
        let mut heading = Some(self.heading(m, cx));
        let above = heading.take_if(|_| most >= m.px(LOW));
        let scrolls = self.between(heading, &asked, m, window, cx);
        let buttons = self.buttons(&asked, &look, m, cx);
        let ready = self.ready.take().filter(|_| look.was_open);
        let ready = ready.map(|text| {
            // It stays for as long as the question, so its words are said once.
            let says = div().automation_id(format!("{}-ready", self.id));
            Announce::Status.say(says.absolute().size(px(1.0)), text)
        });
        let panel = self
            .panel(&asked, description, m, cx)
            .w(width)
            .max_h(most)
            .children(above)
            .child(scrolls)
            .child(buttons)
            .children(ready);
        let cover = div()
            .w(view.width)
            .h(view.height)
            .occlude()
            .cursor_default()
            .bg(theme(cx).dialog_backdrop)
            .pt(top)
            .flex()
            .flex_col()
            .items_center()
            .child(hush::hush(&asked, cx))
            .child(panel);
        // It covers the window, wherever the program draws it.
        let cover = anchored().position(point(px(0.0), px(0.0))).child(cover);
        let refuse = gives(&asked, &self.refuse);
        let panel = asked.read(cx).panel.clone();
        layer(self.id, Band::GUARD, cover)
            .exclusive(&panel)
            .on_escape(refuse)
            .into_any_element()
    }
}

impl Question {
    /// The panel, with what it does with the keys that come to it.
    fn panel(
        &self,
        asked: &Entity<Asked>,
        description: SharedString,
        m: Metrics,
        cx: &App,
    ) -> gpui::Stateful<Div> {
        let t = theme(cx);
        let refuse = gives(asked, &self.refuse);
        let goes_up = asked.downgrade();
        let panel = div()
            .automation_id(self.id.clone())
            .accessible(Role::AlertDialog, self.title.clone())
            .accessible_description(description)
            .a11y_synthetic_children(|builder| builder.parent_node().set_modal())
            .track_focus(&asked.read(cx).panel)
            .key_context(CONTEXT)
            .on_action(|_: &FocusNext, window, cx| focus_next(window, cx))
            .on_action(|_: &FocusPrevious, window, cx| focus_previous(window, cx))
            .on_action(move |_: &Refuse, window, cx| refuse(window, cx));
        between::on_keys(panel, asked, f32::from(m.px(40.0)))
            // In a window with a ground no key comes here that nothing in the question took.
            .capture_key_up(move |event: &KeyUpEvent, _, cx| {
                let _ = goes_up.update(cx, |asked, cx| asked.goes_up(event, cx));
            })
            .on_key_up(|_, _, cx| cx.stop_propagation())
            .on_key_down(|_, window, cx| {
                if layers::ends_key(window, cx) {
                    cx.stop_propagation();
                }
            })
            .occlude()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded_b(m.px(14.0))
            .border(m.border(1.0))
            .border_color(t.border)
            .bg(t.elevated)
            .shadow(vec![m.shadow(t.shadow_dialog)])
            // What is around the place where the program draws it has no say in its words.
            .font_family(fonts(cx).ui.name.clone())
            .font_weight(css_weight(400.0))
            .not_italic()
            .text_left()
            .whitespace_normal()
            .text_size(m.px(13.0))
            .line_height(m.px(19.0))
            .text_color(t.text)
    }

    /// Who asks, and the title.
    fn heading(&mut self, m: Metrics, cx: &App) -> Div {
        let t = theme(cx);
        let asks = self.asks.take().map(|(mark, who)| {
            div()
                .flex()
                .items_center()
                .gap(m.px(8.0))
                .text_size(m.px(12.0))
                .line_height(m.px(16.0))
                .text_color(t.text_muted)
                .child(div().flex_none().child(mark))
                .child(div().min_w_0().child(wrapped_text(who)))
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(m.px(6.0))
            .pt(m.px(18.0))
            .px(m.px(22.0))
            .children(asks)
            .child(
                div()
                    .text_size(m.px(18.0))
                    .line_height(m.px(24.0))
                    .font_weight(css_weight(600.0))
                    .child(wrapped_text(self.title.clone())),
            )
    }

    /// What scrolls: the subject, the facts and what the person chooses, after the heading in a
    /// window that is too low to keep it above.
    fn between(
        &mut self,
        heading: Option<Div>,
        asked: &Entity<Asked>,
        m: Metrics,
        window: &Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let scroll = asked.read(cx).between.scroll.clone();
        let id = SharedString::from(format!("{}-facts", self.id));
        // Tab stops at what scrolls only while there is more of it than is in view.
        let overflows = asked.read(cx).between.overflows();
        let own = overflows.then(|| crate::focus::handle(id.clone(), window, cx));
        let question = self.id.clone();
        let says = |what: &str, text: SharedString, look: fn(Div, Metrics) -> Div| {
            let line = look(div(), m).automation_id(format!("{question}-{what}"));
            Announce::Quiet.show(line, text)
        };
        let subject = self.subject.take().map(|(name, place)| {
            let t = theme(cx);
            let mono = fonts(cx).mono.name.clone();
            div()
                .flex()
                .flex_col()
                .gap(m.px(2.0))
                .px(m.px(12.0))
                .py(m.px(9.0))
                .rounded(m.px(8.0))
                .border(m.border(1.0))
                .border_color(t.border)
                .bg(t.surface)
                .child(says("subject", name, |line, m| {
                    line.text_size(m.px(14.0))
                        .line_height(m.px(20.0))
                        .font_weight(css_weight(600.0))
                }))
                .child(div().font_family(mono).text_color(t.text_muted).child(says(
                    "place",
                    place,
                    |line, m| line.text_size(m.px(12.0)).line_height(m.px(17.0)),
                )))
        });
        let facts = std::mem::take(&mut self.facts).into_iter().enumerate();
        let facts = facts.map(|(at, fact)| says(&format!("fact-{at}"), fact, |line, _| line));
        let facts: Vec<_> = facts.map(Element::into_any).collect();
        let column = || div().flex().flex_col().gap(m.px(12.0));
        let says_any = subject.is_some() || !facts.is_empty();
        // All that the person is to see before the answer, and what looks how much of it they do.
        let first = says_any.then(|| {
            let first = column().relative().children(subject).children(facts);
            first.child(sees(asked).inset_0())
        });
        let nothing = (!says_any).then(|| sees(asked).size_0());
        let content = column()
            .px(m.px(22.0))
            .pt(m.px(12.0))
            .pb(m.px(4.0))
            .children(first)
            .children(nothing)
            .children(std::mem::take(&mut self.children));
        scroll_area(id, &scroll)
            .gutter(11.0, 5.0)
            .auto_gutter()
            .shrinks()
            .when_some(own, |area, own| {
                area.keyboard(own, Role::ScrollView, self.title.clone())
            })
            .children(heading)
            .child(content)
    }

    /// The two buttons, one below the other where a line has no room for both, and above them what
    /// the person has to do first.
    fn buttons(&mut self, asked: &Entity<Asked>, look: &Look, m: Metrics, cx: &App) -> Div {
        let see_first = self.see_first.take().filter(|_| look.lacks);
        let (refuse, accept) = (gives(asked, &self.refuse), gives(asked, &self.accept));
        let (door, stands) = (asked.downgrade(), asked.downgrade());
        let id = |which: &str| format!("{}-{which}", self.id);
        let refuse = dialog_button(
            id("refuse"),
            self.refuse.label.clone(),
            DialogButtonKind::Secondary,
        )
        .shrink()
        .on_click(move |_, window, cx| refuse(window, cx));
        let accept = dialog_button(
            id("accept"),
            self.accept.label.clone(),
            DialogButtonKind::Primary,
        )
        .shrink()
        .waits(!look.is_open)
        .description(see_first.clone())
        .on_click(move |_: &ClickEvent, window, cx| {
            let takes = door.update(cx, |asked, cx| asked.takes(cx));
            if takes.unwrap_or(false) {
                accept(window, cx);
            }
        });
        let place = canvas(
            move |place, window, cx| {
                let _ = stands.update(cx, |asked, cx| asked.stands(place, window, cx));
            },
            |_, (), _, _| {},
        );
        let slot = || div().relative().min_w_0().max_w_full();
        // An edge where what is above goes on below it. Space scrolls there, too.
        let goes_on = asked.read(cx).between.overflows();
        let edge = if goes_on {
            theme(cx).border
        } else {
            gpui::transparent_black()
        };
        let see_first = see_first.map(|text| {
            let line = div()
                .automation_id(format!("{}-see-first", self.id))
                .text_size(m.px(12.0))
                .line_height(m.px(16.0))
                .text_color(theme(cx).text_muted);
            Announce::Quiet.show(line, text)
        });
        let refuse = slot()
            .when(goes_on, |el| el.key_context(MORE))
            .child(refuse);
        let accept = slot().child(accept).child(place.absolute().inset_0());
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(m.px(8.0))
            .border_t(m.border(1.0))
            .border_color(edge)
            .px(m.px(22.0))
            .pt(m.px(12.0))
            .pb(m.px(18.0))
            .children(see_first)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(m.px(8.0))
                    .child(refuse)
                    .child(accept),
            )
    }
}

/// Does what `answer` does, if it is the first one since the question was shown.
fn gives(
    asked: &Entity<Asked>,
    answer: &Answer,
) -> impl Fn(&mut Window, &mut App) + 'static + use<> {
    let (asked, does) = (asked.downgrade(), answer.does.clone());
    move |window, cx| Asked::gives(&asked, &does, window, cx)
}

/// Fills what the person is to see before the answer that gives something, and tells the question
/// how much of it is in view.
fn sees(asked: &Entity<Asked>) -> Canvas<()> {
    let asked = asked.downgrade();
    let looks = move |place, window: &mut Window, cx: &mut App| {
        let room = window.content_mask().bounds;
        let _ = asked.update(cx, |asked, cx| asked.sees(place, room, window, cx));
    };
    canvas(looks, |_, (), _, _| {}).absolute()
}
