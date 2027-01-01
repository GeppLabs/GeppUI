//! A text field of several lines ([`TextArea`]), such as the one where a message is written.
//!
//! - It is as high as its text, up to a most that the program says, and never higher than its place;
//!   then it scrolls ([`crate::scroll`]). Its place is a column, or any element that gives it a width.
//! - Enter sends the text and Shift with Enter starts a line ([`crate::keymap::text_area`]).
//! - The keys, the caret, the composing of words and the clipboard are those of a [`crate::TextField`].
//!   Up and Down go by the lines as they are drawn. A press goes over a whole sign, or deletes it: a
//!   letter with its accents, or a picture of several parts.
//! - Undo and redo go by words, and take a paste or a composed word as one step.
//! - The text is held as it was given. What nobody sees of it is drawn as a mark, by the rule by which
//!   [`crate::rich_text`](mod@crate::rich_text) shows a message.
//! - What is typed goes in as far as there is room ([`TextArea::max_units`]), and a paste whole or not at
//!   all. The program hears by how much a text was too long ([`TextAreaEvent::TooLong`]).
//!
//! The box around it, with the ring of the focus, is [`crate::area_frame`](mod@crate::area_frame), or one
//! of the program's own. The program subscribes to [`TextAreaEvent`]. The text leaves the process only
//! through the clipboard, by an explicit copy or cut. To give it the focus, the program calls
//! `window.focus(&area.focus_handle(cx), cx)`.
//!
//! A key lays out again the lines that it changes and those in view, not the text. Among words these are
//! most often one or two. In a paragraph without blanks, such as one of Han, they can be all that come after
//! the key, to its end ([`UNITS_MAX`] says what that takes). The place where each line begins is all that is
//! kept of those out of view.
use std::ops::Range;

use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, Font, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, ParentElement, Pixels, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
    prelude::FluentBuilder, px,
};

use crate::editor::buffer::{normalize, utf16_len};
use crate::editor::state::{EditorChange, EditorState};
use crate::text_field::units_within;
use crate::{Accessible, AutomationId, metrics, scroll_area};
use cut::{Cutter, Letters};
use rows::Rows;

mod cut;
mod input;
mod keys;
mod lines;
mod place;
mod pointer;
mod rows;
mod shown;

/// What a text area reports to its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextAreaEvent {
    /// The text changed by what the person did, also because it was sent and the area emptied itself. A
    /// word that is being composed is told when it ends.
    Changed,
    /// The text was sent, and here it is.
    Submitted(SharedString),
    /// There is no room: the text would be longer than the area holds. Of a paste nothing went in. Of what
    /// was typed or composed, what has room did, and [`TextAreaEvent::Changed`] told it before. A key that
    /// is held down tells this once.
    TooLong {
        /// By how many UTF-16 units.
        over: usize,
    },
}

/// The state of the area. Create it with `cx.new(|cx| TextArea::new("message", cx))`.
pub struct TextArea {
    /// The automation id, unique in the window; what scrolls in it is `{id}-scroll`.
    id: SharedString,
    focus: FocusHandle,
    /// The text, with one selection, and its undo.
    state: EditorState,
    /// The caret is where a line ends and the next one begins, and is drawn at the end.
    upstream: bool,
    /// The place in the line that Up and Down keep.
    goal: Option<Pixels>,
    rows: Rows,
    /// What the lines were cut for.
    fit: Option<Fit>,
    /// How wide single letters are in it.
    letters: Letters,
    placeholder: SharedString,
    label: Option<SharedString>,
    most_units: usize,
    most_rows: usize,
    empties: bool,
    disabled: bool,
    size: f32,
    line_height: f32,
    weight: FontWeight,
    scroll: ScrollHandle,
    selecting: Option<pointer::Selecting>,
    /// The key that goes down is bound to sending the text.
    asked: bool,
    /// What writes is a key that was down already, or that may have been.
    held: bool,
    /// For how many units there was no room, as it was told since a key went up.
    told: usize,
    stand: crate::stand::Stand,
    blink: crate::blink::CaretBlink,
    focused: bool,
    /// The next frame asks for the caret to be seen.
    asks: bool,
    /// Hears that the focus is gone also when the area is not drawn again.
    blur: Option<Subscription>,
    /// Whether the last frame drew the caret.
    #[cfg(test)]
    caret_shown: bool,
}

/// The place that the lines were cut for, and the look of the text.
#[derive(Clone, PartialEq)]
struct Fit {
    width: Pixels,
    size: Pixels,
    font: Font,
}

/// The most UTF-16 units that an area holds.
///
/// All of a text is cut in lines when it is set or pasted, and when the width or the letters change, and a
/// key does it for the lines that it changes. How long that takes depends on the script, since the system
/// lays each out in its own time. For so many units it was 30 to 50 ms in an alphabet from the left, 50 to
/// 70 ms in Thai and Hebrew, 0.2 to 0.5 seconds in Korean, Hindi and Japanese, 0.8 to 1 in Chinese, and 1.6
/// seconds for pictures; for 2,000 units it was less than 80 ms in each. In one long paragraph a key can take
/// more than half of that time.
/// Where such paragraphs are expected, say a smaller most ([`TextArea::max_units`]).
pub const UNITS_MAX: usize = 65_536;

/// How many lines an area shows at most, when the program does not say it.
const ROWS: usize = 10;

/// The undo of an area: so many steps, and so many bytes of what they changed.
const UNDO_STEPS: usize = 1_000;
const UNDO_BYTES: usize = 1024 * 1024;

/// How many characters of a paragraph are told to assistive technology, and by how many bytes that part
/// goes on with the caret: the caret is in it, and most keys leave its beginning where it is.
const READ_MAX: usize = 1_000;
const READ_STEP: usize = READ_MAX / 2;

/// Two widths that are nearer than this are one: an element's sides are put on whole pixels.
const SAME: Pixels = px(1.0);

impl EventEmitter<TextAreaEvent> for TextArea {}

impl Focusable for TextArea {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextArea {
    /// An empty area whose automation id is `id`.
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let mut state = EditorState::default();
        state.doc.history_mut().set_limits(UNDO_STEPS, UNDO_BYTES);
        Self {
            id: id.into(),
            focus: cx.focus_handle().tab_stop(true),
            state,
            upstream: false,
            goal: None,
            rows: Rows::default(),
            fit: None,
            letters: Letters::default(),
            placeholder: SharedString::default(),
            label: None,
            most_units: UNITS_MAX,
            most_rows: ROWS,
            empties: false,
            disabled: false,
            size: 13.0,
            line_height: 20.0,
            weight: FontWeight::NORMAL,
            scroll: ScrollHandle::new(),
            selecting: None,
            asked: false,
            held: false,
            told: 0,
            stand: Default::default(),
            blink: Default::default(),
            focused: false,
            asks: false,
            blur: None,
            #[cfg(test)]
            caret_shown: false,
        }
    }

    /// The muted text shown while the area is empty, in one line.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// Accessible name (`aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// The font size and the height of a line, in CSS pixels.
    pub fn font(mut self, size: f32, line_height: f32) -> Self {
        self.size = size;
        self.line_height = line_height;
        self
    }
    /// The weight of the text.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
    /// How many lines are in view at most; a longer text scrolls. It is 10 when nothing is said.
    pub fn rows(mut self, most: usize) -> Self {
        self.most_rows = most.max(1);
        self
    }
    /// The most UTF-16 units that the area holds, a line break being one of them; never more than
    /// [`UNITS_MAX`], which it is when nothing is said, and which says when a smaller one is better.
    pub fn max_units(mut self, max: usize) -> Self {
        self.most_units = max.min(UNITS_MAX);
        self
    }
    /// Empties itself when the text is sent, before anything else is typed. Undo does not bring back what
    /// was sent.
    pub fn empties_itself(mut self) -> Self {
        self.empties = true;
        self
    }

    /// Replaces the accessible name and the placeholder together, for an owner whose texts follow a
    /// language that can change. They are seen when the area is drawn again, which the caller asks for
    /// (`cx.notify()`).
    pub fn relabel(&mut self, label: SharedString, placeholder: impl Into<SharedString>) {
        self.label = Some(label);
        self.placeholder = placeholder.into();
    }

    /// Replaces the muted text that stands in the area while it is empty. It is seen when the area is drawn
    /// again, which the caller asks for (`cx.notify()`).
    pub fn set_placeholder(&mut self, text: impl Into<SharedString>) {
        self.placeholder = text.into();
    }

    /// The text as it is held, with a line feed for each line break. A word that is being composed is in it,
    /// and may lose its end when it ends, if there is no room for all of it.
    pub fn text(&self) -> &str {
        self.state.text()
    }

    /// Replaces the text by what the program has (no [`TextAreaEvent::Changed`]), up to the most that the
    /// area holds, and gives by how many UTF-16 units it was too long: 0 when all of it went in. The caret is
    /// at its end, nothing is left to undo, and a word that was being composed is gone.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) -> usize {
        let whole = normalize(text);
        let text = &whole[..units_within(&whole, self.most_units)];
        self.state.set_text(text);
        self.state.set_selection(text.len(), text.len());
        self.rows = Rows::default();
        self.scroll.scroll_to_bottom();
        self.asks = false;
        self.moved(cx);
        utf16_len(&whole).saturating_sub(self.most_units)
    }

    /// Sends the text, as the key does, unless it is blank: for a button beside the area, or a menu. A word
    /// that is being composed ends first; when there is no room for all of it, that is told and nothing is
    /// sent, so nobody sends a text without its end.
    ///
    /// The key does it once for a press, however long it is held. A program that binds two keys one after the
    /// other of which the first is Enter gets that Enter back as one that is not held.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.end_composition(cx) || self.text().trim().is_empty() {
            return;
        }
        let text = SharedString::from(self.text().to_owned());
        if self.empties {
            self.set_text("", cx);
        }
        cx.emit(TextAreaEvent::Submitted(text));
        if self.empties {
            cx.emit(TextAreaEvent::Changed);
        }
    }

    /// Whether nobody can write in it.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Whether nobody can write in it now: dimmed, and neither the focus nor a press goes to it. What was
    /// written stays, and the program can still change it. A word that was being composed ends as if the
    /// person had ended it: [`TextAreaEvent::Changed`] tells it. When it is on again it has the focus that it
    /// had, unless the person or the program gave that to something else.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled == disabled {
            return;
        }
        self.disabled = disabled;
        self.end_composition(cx);
        self.selecting = None;
        cx.notify();
    }

    /// Whether it holds `window`'s focus.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Its automation id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
    /// Gives it another automation id, for a host whose ids follow what it shows. It is the same area: the
    /// text, the caret, the focus and what can be undone stay. It has the id from when it is drawn again,
    /// which the caller asks for (`cx.notify()`).
    pub fn set_id(&mut self, id: impl Into<SharedString>) {
        self.id = id.into();
    }

    /// Whether the last frame drew the caret.
    #[cfg(test)]
    pub(crate) fn caret_shown(&self) -> bool {
        self.caret_shown
    }

    /// The caret is somewhere else, or the text is another one.
    fn moved(&mut self, cx: &mut Context<Self>) {
        (self.upstream, self.goal) = (false, None);
        self.blink.restart(cx);
        cx.notify();
    }

    /// Takes in what a command did to the text; false when it did nothing.
    fn edited(&mut self, change: Option<EditorChange>, cx: &mut Context<Self>) -> bool {
        let Some(change) = change else {
            return false;
        };
        // Each is a place in the text that the one before it left.
        for edit in &change.edits {
            self.rows.edited(&edit.range, edit.text.len());
        }
        self.asks = true;
        self.moved(cx);
        true
    }

    /// [`TextArea::edited`] for what the person did, which the program hears.
    fn changed(&mut self, change: Option<EditorChange>, cx: &mut Context<Self>) {
        if self.edited(change, cx) {
            cx.emit(TextAreaEvent::Changed);
        }
    }

    /// How many units there is room for in place of `range`.
    fn room(&self, range: &Range<usize>) -> usize {
        let text = self.state.buffer();
        let taken = text.to_utf16(range.end) - text.to_utf16(range.start);
        (self.most_units + taken).saturating_sub(text.len_utf16())
    }

    /// Puts what was typed, or composed, in place of `range`, as far as there is room; false when something
    /// was left out.
    fn write(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) -> bool {
        let (text, room) = (normalize(text), self.room(&range));
        let fits = &text[..units_within(&text, room)];
        let change = self.state.commit(Some(range), fits);
        self.changed(change, cx);
        let over = utf16_len(&text).saturating_sub(room);
        self.tell(over, cx);
        over == 0
    }

    /// Tells that there is no room for `over` units: once for a key, which writes the same while it is held.
    fn tell(&mut self, over: usize, cx: &mut Context<Self>) {
        if over > 0 && !(self.held && self.told == over) {
            self.told = over;
            cx.emit(TextAreaEvent::TooLong { over });
        }
    }

    /// Puts `text` in place of what is selected, as a step of its own, or not at all.
    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        self.end_composition(cx);
        let range = self.state.selection().range();
        // Counted before it is copied: a text of any length can be pasted. Two bytes can be one line break.
        let units = utf16_len(text) - text.matches("\r\n").count();
        let over = units.saturating_sub(self.room(&range));
        if over > 0 {
            self.tell(over, cx);
        } else if units > 0 {
            let change = self.state.replace(range, &normalize(text));
            self.changed(change, cx);
        }
    }

    /// What is being composed stays, as if the person had ended it: as far as there is room, and as a step
    /// to undo. False when something was left out.
    fn end_composition(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(marked) = self.state.marked() else {
            return true;
        };
        let composed = self.state.buffer().slice(marked.clone()).to_owned();
        self.write(marked, &composed, cx)
    }

    /// It has the focus no more, and hears no key that goes up.
    fn left(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.focused) {
            (self.held, self.told) = (false, 0);
            self.end_composition(cx);
        }
    }

    /// Cuts the text in lines for a place of `width`, as far as that was not done. A row asks its elements for
    /// the least width that they can have too, which is none here: for that nothing is cut.
    fn fit(&mut self, width: Pixels, window: &Window, cx: &gpui::App) {
        if width <= px(0.0) {
            return;
        }
        let look = Fit {
            width,
            size: metrics(window, cx).px(self.size),
            font: crate::fonts(cx).ui.font(self.weight),
        };
        let is_same = |fit: &Fit| {
            (fit.width - width).abs() < SAME && fit.size == look.size && fit.font == look.font
        };
        if !self.fit.as_ref().is_some_and(is_same) {
            let has_these_letters = |fit: &Fit| fit.size == look.size && fit.font == look.font;
            if !self.fit.as_ref().is_some_and(has_these_letters) {
                self.letters = Letters::default();
            }
            self.rows = Rows::default();
            self.fit = Some(look);
        }
        let Some(fit) = self.fit.as_ref().filter(|_| !self.rows.is_cut()) else {
            return;
        };
        let system = window.text_system();
        let wrapper = system.line_wrapper(fit.font.clone(), fit.size);
        let mut cutter = Cutter::new(system, wrapper, fit, &mut self.letters);
        let mut cut = |text: &str, part: Range<usize>, next: &mut dyn FnMut(usize) -> bool| {
            cutter.cut(text, part, next);
        };
        self.rows.cut(self.state.buffer(), &mut cut);
    }

    /// The paragraph of the caret as it is drawn, or the part of it around the caret, for assistive
    /// technology.
    fn read(&self) -> SharedString {
        let text = self.state.buffer();
        let caret = text.point(self.state.selection().head);
        let (begins, line) = (text.line_start(caret.line), text.line(caret.line));
        let before = (caret.column / READ_STEP).saturating_sub(1) * READ_STEP;
        let start = line.floor_char_boundary(before);
        let end = line[start..].char_indices().nth(READ_MAX);
        let end = end.map_or(line.len(), |(at, _)| start + at);
        let part = begins + start..begins + end;
        shown::Shown::of(text.text(), part).text.into()
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window) && !self.disabled;
        if !focused {
            self.left(cx);
        }
        self.blink.render(focused, window, cx);
        self.focused = focused;
        if self.blur.is_none() {
            let blur = crate::focus::on_left(&self.focus, Self::left, window, cx);
            self.blur = Some(blur);
        }
        if self.stand.changed(window, cx) {
            self.selecting = None;
        }
        let most = metrics(window, cx).px(self.line_height) * self.most_rows as f32;
        let scroll = scroll_area(format!("{}-scroll", self.id), &self.scroll);
        div()
            .automation_id(self.id.clone())
            .accessible_role(gpui::Role::MultilineTextInput)
            .when_some(self.label.clone(), |el, label| el.accessible_name(label))
            .accessible_value(self.read())
            .when(!self.placeholder.is_empty(), |el| {
                el.aria_placeholder(self.placeholder.clone())
            })
            .flex()
            .flex_col()
            .w_full()
            .min_h_0()
            .max_h(most)
            .when(self.disabled, |el| {
                crate::focus::takes_press(el.accessible_disabled().opacity(0.5))
            })
            .when(!self.disabled, |el| {
                crate::focus::track(el, &self.focus, window)
                    .key_context(crate::keymap::text_area::CONTEXT)
                    .map(|el| Self::on_actions(el, cx))
                    .on_key_down(cx.listener(|area, key: &KeyDownEvent, _, cx| {
                        area.key_down(key, cx);
                    }))
                    .on_key_up(cx.listener(|area, _: &KeyUpEvent, _, _| {
                        (area.held, area.told) = (false, 0);
                    }))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            })
            .child(
                scroll
                    .thin()
                    .shrinks()
                    .keeps_gutter()
                    .child(lines::Lines { area: cx.entity() }),
            )
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cost;
#[cfg(test)]
mod tests_cut;
#[cfg(test)]
mod tests_lines;
#[cfg(test)]
mod tests_pointer;
#[cfg(test)]
mod tests_room;
