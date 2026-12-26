//! Single-line text field (`input[type=text|search]`). It covers:
//! - a blinking caret (500ms phases, restarted by the focus arriving, by the window becoming
//!   the active one again and by every edit or caret move; steady with reduced motion and in
//!   a window that is not the active one; one clock of the library repaints every field and
//!   editor);
//! - selection by pointer (drag, shift-click, double-click word) and by keyboard (arrows,
//!   Ctrl for words, Home/End, Ctrl+A);
//! - clipboard (Ctrl+C/X/V) and IME composition through GPUI's platform input handler;
//! - a length cap in characters (Unicode scalar values), or in UTF-16 units
//!   ([`TextField::max_units`]);
//! - a text that the program did not write ([`TextField::drawn_as`]): it is held as it was given
//!   and drawn otherwise;
//! - a state in which nobody can write in it ([`TextField::set_disabled`]);
//! - an edit by the person while the caret is out of view: what scrolls around the field shows it.
//!
//! UTF-16 offsets appear only at the platform input boundary (IME composition and the text
//! ranges the platform asks for).
//!
//! The host draws the box (border, radius, icon, focus ring) around [`TextField`]'s line and
//! subscribes to [`TextFieldEvent`]. Text never leaves the process except through the
//! clipboard on an explicit copy or cut.
use std::ops::Range;

use gpui::{
    App, Bounds, Context, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, FontWeight, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString, StatefulInteractiveElement,
    Style, Styled, Subscription, TextRun, UTF16Selection, Window, div, fill, point,
    prelude::FluentBuilder, px, relative, size,
};

mod keys;
mod units;

use crate::field_words::next_boundary;
use crate::focus::{ask_to_be_seen, takes_press, track};

pub use crate::field_words::{word_end, word_start};
use crate::placed_line::PlacedLine;
use crate::{Accessible, AutomationId, appearance, metrics};
use units::{Cap, DEFAULT_MAX, across, offset_from_utf16, offset_to_utf16, one_line};
pub use units::{boundary, clamp_insert, span};

/// What a field reports to its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextFieldEvent {
    /// The text changed through user input. A word that an input method was still composing as the
    /// focus left is told now, when something else has the focus: it stays as it is written, cut
    /// at the field's limit.
    Changed,
    /// Enter was pressed.
    Submitted,
}

/// The field state. Create it with `cx.new(|cx| TextField::new("profile-name", cx))`.
pub struct TextField {
    /// The automation id, unique in the window; the search clear button is `{id}-clear`.
    id: SharedString,
    focus: FocusHandle,
    text: String,
    /// Byte range; `reversed` puts the head at `start`.
    selection: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    placeholder: SharedString,
    /// Accessible name (`aria-label`).
    label: Option<SharedString>,
    cap: Cap,
    /// How the text is drawn, when not as it is held: one character for each.
    draw: Option<fn(&str) -> String>,
    disabled: bool,
    size: f32,
    line_height: f32,
    weight: FontWeight,
    line: Option<PlacedLine>,
    bounds: Option<Bounds<Pixels>>,
    scroll: Pixels,
    selecting: bool,
    stand: crate::stand::Stand,
    /// The caret's blink.
    blink: crate::blink::CaretBlink,
    focused: bool,
    /// An edit changed the text, and the next frame asks for the caret to be seen.
    asks: bool,
    /// Hears that the focus is gone also when the field is not drawn again.
    blur: Option<Subscription>,
    /// Whether the last frame drew the caret.
    #[cfg(test)]
    caret_shown: bool,
    /// The field's own undo and redo (`<input>` history): Ctrl+Z inside a field never
    /// reaches the host's shortcuts.
    undo: Vec<(String, Range<usize>)>,
    /// The text and the selection from before what is being composed.
    uncomposed: Option<(String, Range<usize>)>,
    redo: Vec<(String, Range<usize>)>,
    /// The last edit typed at the caret: the next one joins its undo step.
    typing: bool,
    /// `type="search"`: the clear button ends the line (see [`TextField::search`]).
    search: bool,
    /// The pointer is over the field (the clear button shows on hover or focus).
    hovered: bool,
}

/// Undo steps a field keeps (each typing run at the caret is one step).
const UNDO_LIMIT: usize = 100;

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    /// An empty field whose automation id is `id`.
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            id: id.into(),
            focus: cx.focus_handle().tab_stop(true),
            text: String::new(),
            selection: 0..0,
            reversed: false,
            marked: None,
            placeholder: SharedString::default(),
            label: None,
            cap: Cap::Characters(DEFAULT_MAX),
            draw: None,
            disabled: false,
            size: 13.0,
            line_height: 20.0,
            weight: FontWeight::NORMAL,
            line: None,
            bounds: None,
            scroll: px(0.0),
            selecting: false,
            stand: Default::default(),
            blink: Default::default(),
            focused: false,
            asks: false,
            blur: None,
            #[cfg(test)]
            caret_shown: false,
            undo: Vec::new(),
            uncomposed: None,
            redo: Vec::new(),
            typing: false,
            search: false,
            hovered: false,
        }
    }
    /// A search field's clear button (a
    /// 1em box at the line's end, its space always kept) shows an "×" while the field has
    /// text and is focused or hovered. A click clears the text as an edit (one undo step,
    /// [`TextFieldEvent::Changed`]) and keeps the focus in the field.
    pub fn search(mut self) -> Self {
        self.search = true;
        self
    }
    /// The muted text shown while the field is empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }
    /// Accessible name (`aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// The most characters (Unicode scalar values) the field holds: typing, pasting and
    /// setting the text stop there.
    pub fn max_length(mut self, max: usize) -> Self {
        self.cap = Cap::Characters(max);
        self
    }
    /// The most UTF-16 units the field holds, instead of a number of characters: for a text whose
    /// limit is counted so where it goes.
    pub fn max_units(mut self, max: usize) -> Self {
        self.cap = Cap::Units(max);
        self
    }
    /// For a text that the program did not write: what [`TextField::set_text`] gives is held as it
    /// is, line breaks and what cannot be seen included, up to the most the field holds
    /// ([`TextField::max_length`]; 1,024 characters when nothing else is said), and `draw` says what
    /// is drawn and announced of it. `draw` gives one character for each character, in its place,
    /// since the caret and the selection go by them. A line break that it leaves is a space where
    /// the text is drawn: a field is one line. What the person types or pastes is one line too, as
    /// in any field, and what they copy or cut is what is drawn.
    ///
    /// It is not for a secret: [`TextField::text`] and the undo steps hold the text as it is, and
    /// what is drawn is announced and copied like any other.
    pub fn drawn_as(mut self, draw: fn(&str) -> String) -> Self {
        self.draw = Some(draw);
        self
    }
    /// Font size and line height in CSS pixels.
    pub fn font(mut self, size: f32, line_height: f32) -> Self {
        self.size = size;
        self.line_height = line_height;
        self
    }
    /// The text's weight (a field inherits its container's).
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }
    /// The current text.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Replaces the muted text shown while the field is empty.
    pub fn set_placeholder(&mut self, text: impl Into<SharedString>) {
        self.placeholder = text.into();
    }
    /// Replaces the accessible name and the placeholder together, for an owner whose texts
    /// follow a language that can change.
    pub fn relabel(&mut self, label: SharedString, placeholder: impl Into<SharedString>) {
        self.label = Some(label);
        self.placeholder = placeholder.into();
    }
    /// Whether nobody can write in it.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
    /// Whether nobody can write in it now: dimmed, and neither the focus nor a press goes to it.
    /// What was written stays, and the program can still change it. A word that was being composed
    /// ends as if the person had ended it: it is an undo step, what is past the most the field holds
    /// is cut, and [`TextFieldEvent::Changed`] tells it. Assistive technology is not told that the
    /// field is off ([`Accessible::accessible_disabled`]).
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled == disabled {
            return;
        }
        self.disabled = disabled;
        self.end_composition(cx);
        self.selecting = false;
        self.typing = false;
        cx.notify();
    }
    /// Where a range of the text held is in `drawn`, the text as it is drawn.
    fn places(&self, range: &Range<usize>, drawn: &str) -> Range<usize> {
        across(&self.text, drawn, range.start)..across(&self.text, drawn, range.end)
    }

    /// The text as it is drawn, one line: what would turn the text after it is a mark in it.
    fn drawn(&self) -> SharedString {
        crate::own_order(match self.draw {
            Some(draw) => one_line(&draw(&self.text)),
            None => self.text.clone(),
        })
    }
    /// Replaces the text programmatically (no [`TextFieldEvent::Changed`]); caret at the end. Line
    /// breaks become spaces, but in a field that is [`TextField::drawn_as`] something else.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = match self.draw {
            Some(_) => self.cap.fit("", text),
            None => self.cap.fit("", &one_line(text)),
        };
        self.selection = self.text.len()..self.text.len();
        self.reversed = false;
        self.marked = None;
        self.line = None;
        self.undo.clear();
        self.redo.clear();
        self.typing = false;
        cx.notify();
    }
    /// Selects the whole text.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selection = 0..self.text.len();
        self.reversed = false;
        cx.notify();
    }
    /// Whether the field holds `window`'s focus.
    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// Its automation id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
    /// Gives it another automation id, for a host whose ids follow what it shows.
    pub fn set_id(&mut self, id: impl Into<SharedString>) {
        self.id = id.into();
    }

    /// Whether the last frame drew the caret.
    #[cfg(test)]
    pub(crate) fn caret_shown(&self) -> bool {
        self.caret_shown
    }

    /// Clears the text as an edit: one undo step and [`TextFieldEvent::Changed`], and a field that
    /// has the focus comes into view, as when a person writes in it. An empty field stays as it is.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        let all = 0..self.text.len();
        self.replace(all, "", cx);
    }

    fn head(&self) -> usize {
        if self.reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn touch(&mut self, cx: &mut Context<Self>) {
        self.blink.restart(cx);
        cx.notify();
    }

    /// The text changed by an edit, and not because the program set it.
    fn edited(&mut self, cx: &mut Context<Self>) {
        self.asks = true;
        self.touch(cx);
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.typing = false;
        let offset = boundary(&self.text, offset);
        self.selection = offset..offset;
        self.reversed = false;
        self.touch(cx);
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.typing = false;
        let offset = boundary(&self.text, offset);
        let anchor = boundary(
            &self.text,
            if self.reversed {
                self.selection.end
            } else {
                self.selection.start
            },
        );
        if offset < anchor {
            self.selection = offset..anchor;
            self.reversed = true;
        } else {
            self.selection = anchor..offset;
            self.reversed = false;
        }
        self.touch(cx);
    }

    /// What is being composed stays, as if the person had ended it: the cap and an undo step.
    fn end_composition(&mut self, cx: &mut Context<Self>) {
        if let Some(marked) = self.marked.clone() {
            let composed = self.text[marked.clone()].to_owned();
            self.replace(marked, &composed, cx);
        }
    }

    /// The field has the focus no more: the next letter typed in it comes after what was being
    /// composed, not in its place.
    fn left(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.focused) {
            self.end_composition(cx);
        }
    }

    fn replace(&mut self, range: Range<usize>, insert: &str, cx: &mut Context<Self>) {
        let range = span(&self.text, range.start, range.end);
        let insert = one_line(insert);
        let rest = format!("{}{}", &self.text[..range.start], &self.text[range.end..]);
        let insert = self.cap.fit(&rest, &insert);
        let typed = range.is_empty() && !insert.is_empty();
        if (!insert.is_empty() || !range.is_empty())
            && !(typed && self.typing && range.start == self.head())
        {
            // What was being composed goes with its word: the step is the text before both.
            let before = self.uncomposed.take().filter(|_| self.marked.is_some());
            let before = before.unwrap_or_else(|| (self.text.clone(), self.selection.clone()));
            self.undo.push(before);
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typing = typed;
        self.text = format!(
            "{}{insert}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        );
        let caret = range.start + insert.len();
        self.selection = caret..caret;
        self.reversed = false;
        self.marked = None;
        // The last layout no longer matches the text.
        self.line = None;
        self.edited(cx);
        cx.emit(TextFieldEvent::Changed);
    }

    /// Undo (`back`) or redo one step of the field's own history.
    fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some((text, selection)) = from.pop() else {
            return;
        };
        to.push((
            std::mem::replace(&mut self.text, text),
            self.selection.clone(),
        ));
        self.selection = span(&self.text, selection.start, selection.end);
        self.reversed = false;
        self.marked = None;
        self.line = None;
        self.typing = false;
        self.edited(cx);
        cx.emit(TextFieldEvent::Changed);
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(line)) = (self.bounds, self.line.as_ref()) else {
            return self.text.len();
        };
        if self.text.is_empty() {
            return 0;
        }
        let x = position.x - bounds.origin.x + self.scroll;
        across(&line.text, &self.text, line.closest_index_for_x(x))
    }

    fn on_mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let at = self.index_at(e.position);
        if e.click_count >= 3 {
            self.select_all(cx);
        } else if e.click_count == 2 {
            let start = word_start(
                &self.text,
                next_boundary(&self.text, at).min(self.text.len()),
            );
            let end = word_end(&self.text, at);
            self.selection = start.min(end)..end.max(start);
            self.reversed = false;
            self.touch(cx);
        } else if e.modifiers.shift {
            self.select_to(at, cx);
        } else {
            self.selecting = true;
            self.move_to(at, cx);
        }
    }

    fn on_mouse_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        // The button can go up where the field does not hear it.
        self.selecting &= e.dragging();
        if self.selecting {
            let at = self.index_at(e.position);
            self.select_to(at, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let r = span(
            &self.text,
            offset_from_utf16(&self.text, range.start),
            offset_from_utf16(&self.text, range.end),
        );
        adjusted.replace(offset_to_utf16(&self.text, r.start)..offset_to_utf16(&self.text, r.end));
        Some(self.text[r].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: offset_to_utf16(&self.text, self.selection.start)
                ..offset_to_utf16(&self.text, self.selection.end),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|r| offset_to_utf16(&self.text, r.start)..offset_to_utf16(&self.text, r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.end_composition(cx);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| offset_from_utf16(&self.text, r.start)..offset_from_utf16(&self.text, r.end))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        self.replace(range, text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| offset_from_utf16(&self.text, r.start)..offset_from_utf16(&self.text, r.end))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        let range = span(&self.text, range.start, range.end);
        let new_text = &one_line(new_text);
        if self.marked.is_none() {
            self.uncomposed = Some((self.text.clone(), self.selection.clone()));
        }
        // Composition text is not clamped until it is committed.
        self.text = format!(
            "{}{new_text}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        );
        self.marked = (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        self.line = None;
        self.selection = match new_selected {
            Some(r) => span(
                &self.text,
                range.start + offset_from_utf16(new_text, r.start),
                range.start + offset_from_utf16(new_text, r.end),
            ),
            None => {
                let caret = range.start + new_text.len();
                caret..caret
            }
        };
        self.reversed = false;
        self.edited(cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.line.as_ref()?;
        let x = |units| {
            let at = offset_from_utf16(&self.text, units);
            line.x_for_index(across(&self.text, &line.text, at))
        };
        let (start, end) = (x(range.start), x(range.end));
        Some(Bounds::from_corners(
            point(bounds.left() + start.min(end) - self.scroll, bounds.top()),
            point(
                bounds.left() + start.max(end) - self.scroll,
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let at = self.index_at(position);
        Some(offset_to_utf16(&self.text, at))
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window) && !self.disabled;
        if !focused {
            self.left(cx);
        }
        // The focus arriving restarts the blink with a visible caret.
        self.blink.render(focused, window, cx);
        self.focused = focused;
        if self.blur.is_none() {
            let blur = crate::focus::on_left(&self.focus, Self::left, window, cx);
            self.blur = Some(blur);
        }
        if self.stand.changed(window, cx) {
            (self.selecting, self.hovered) = (false, false);
        }
        div()
            .automation_id(self.id.clone())
            .accessible_role(gpui::Role::TextInput)
            .when_some(self.label.clone(), |el, label| el.accessible_name(label))
            .accessible_value(self.drawn())
            .when(!self.placeholder.is_empty(), |el| {
                el.aria_placeholder(self.placeholder.clone())
            })
            .w_full()
            .when(self.disabled, |el| {
                takes_press(el.accessible_disabled().opacity(0.5))
            })
            .when(!self.disabled, |el| {
                track(el, &self.focus, window)
                    .key_context(crate::keymap::text_field::CONTEXT)
                    .map(|el| Self::on_actions(el, cx))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            })
            .when(!self.search, |el| el.child(TextLine { field: cx.entity() }))
            .when(self.search, |el| {
                let m = metrics(window, cx);
                let shown = !self.text.is_empty() && !self.disabled && (focused || self.hovered);
                let dark = crate::theme(cx).brightness == crate::Brightness::Dark;
                el.on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if this.hovered != *hovered {
                        this.hovered = *hovered;
                        cx.notify();
                    }
                }))
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(TextLine { field: cx.entity() }),
                )
                .child(
                    div()
                        .automation_id(SharedString::from(format!("{}-clear", self.id)))
                        .flex_none()
                        .ml(m.px(1.0))
                        .size(m.px(self.size))
                        .when(shown, |el| {
                            el.cursor_default()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        window.focus(&this.focus, cx);
                                        let all = 0..this.text.len();
                                        this.replace(all, "", cx);
                                    }),
                                )
                                .child(crate::icon::clear_glyph(dark, m))
                        }),
                )
            })
    }
}

struct TextLine {
    field: Entity<TextField>,
}

struct Prepared {
    line: PlacedLine,
    origin: Point<Pixels>,
    selection: Vec<Bounds<Pixels>>,
    caret: Option<Bounds<Pixels>>,
}

impl Element for TextLine {
    type RequestLayoutState = ();
    type PrepaintState = Prepared;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let m = metrics(window, cx);
        let field = self.field.read(cx);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = m.px(field.line_height).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepared {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let now = appearance(cx).clock.now();
        let field = self.field.read(cx);
        let font = crate::fonts(cx).ui.font(field.weight);
        let empty = field.text.is_empty();
        let (shown, color): (SharedString, _) = if empty {
            (field.placeholder.clone(), t.text_muted)
        } else {
            (field.drawn(), t.text)
        };
        // Runs split at the selection (the Windows highlight: white on the system
        // blue, only while focused) and at the IME composition (underlined).
        let selected = (field.focused && !empty).then(|| field.places(&field.selection, &shown));
        let marked = field.marked.as_ref().map(|own| field.places(own, &shown));
        let mut cuts = vec![0, shown.len()];
        for r in selected.iter().chain(marked.iter()) {
            cuts.extend([r.start, r.end]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        let runs: Vec<TextRun> = cuts
            .windows(2)
            .filter(|w| w[1] > w[0])
            .map(|w| {
                let inside = |r: &Option<Range<usize>>| {
                    r.as_ref().is_some_and(|r| r.start <= w[0] && w[1] <= r.end)
                };
                TextRun {
                    len: w[1] - w[0],
                    font: font.clone(),
                    color: if inside(&selected) {
                        gpui::white()
                    } else {
                        color
                    },
                    background_color: None,
                    underline: inside(&marked).then_some(gpui::UnderlineStyle {
                        thickness: px(1.0),
                        color: Some(t.text),
                        wavy: false,
                    }),
                    strikethrough: None,
                }
            })
            .collect();
        let line = window
            .text_system()
            .shape_line(shown.clone(), m.px(field.size), &runs, None);
        let line = PlacedLine::new(line, &runs);
        let caret_x = if empty {
            px(0.0)
        } else {
            line.x_for_index(across(&field.text, &shown, field.head()))
        };
        // Keep the caret inside the visible width.
        let width = bounds.size.width;
        let mut scroll = field.scroll;
        if caret_x - scroll > width - px(1.0) {
            scroll = caret_x - width + px(1.0);
        } else if caret_x < scroll {
            scroll = caret_x;
        }
        if empty || line.width <= width {
            scroll = px(0.0);
        }
        let origin = point(bounds.left() - scroll, bounds.top());
        let mut selection = Vec::new();
        if field.focused && !field.selection.is_empty() && !empty {
            line.each_place(field.places(&field.selection, &shown), |place| {
                selection.push(Bounds::from_corners(
                    point(origin.x + place.start, bounds.top()),
                    point(origin.x + place.end, bounds.bottom()),
                ));
            });
        }
        // The caret in place of an empty selection, as the library's blink rule draws it.
        let place = point(origin.x + caret_x, bounds.top());
        let caret = size(m.px(1.0).max(px(1.0)), bounds.size.height);
        let caret = Bounds::new(place, caret);
        let caret = (field.focused && field.selection.is_empty()).then_some(caret);
        let blink = field.blink.caret(caret.as_slice(), now, window, cx);
        let caret = caret.filter(|_| blink.shown());
        let asks = self.field.update(cx, |f, _| {
            f.scroll = scroll;
            #[cfg(test)]
            {
                f.caret_shown = caret.is_some();
            }
            std::mem::take(&mut f.asks) && f.focused
        });
        if asks {
            let place = Bounds::new(place, size(px(0.0), bounds.size.height));
            ask_to_be_seen(place, window, cx);
        }
        blink.keep(&self.field, cx);
        Prepared {
            line,
            origin,
            selection,
            caret,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepared: &mut Prepared,
        window: &mut Window,
        cx: &mut App,
    ) {
        let t = crate::theme(cx);
        let field = self.field.read(cx);
        let (focus, disabled) = (field.focus.clone(), field.disabled);
        if !disabled {
            let input = ElementInputHandler::new(bounds, self.field.clone());
            window.handle_input(&focus, input, cx);
        }
        let line_height = bounds.size.height;
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            for selection in &prepared.selection {
                window.paint_quad(fill(*selection, gpui::rgb(0x0078d7)));
            }
            let line = &prepared.line;
            line.paint(prepared.origin, line_height, window, cx);
            if let Some(caret) = prepared.caret {
                window.paint_quad(fill(caret, t.text));
            }
        });
        let line = prepared.line.clone();
        self.field.update(cx, |f, _| {
            f.line = Some(line);
            f.bounds = Some(bounds);
        });
    }
}

#[cfg(test)]
mod tests_blink;
#[cfg(test)]
mod tests_held;

#[cfg(test)]
mod tests_order;
#[cfg(test)]
mod tests_seen;
