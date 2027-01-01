//! The area's keyboard commands: the actions of [`crate::keymap::text_area`], and those that it has in
//! common with a text field, each handled on the area's element.
use gpui::{ClipboardItem, Context, Div, InteractiveElement, KeyDownEvent, Stateful, Window};

use super::TextArea;
use crate::editor::commands::Place;
use crate::editor::history::EditKind;
use crate::field_words::{word_end, word_start};
use crate::keymap::text_area::{
    BreakLine, MoveDown, MovePageDown, MovePageUp, MoveToLineEnd, MoveToLineStart, MoveUp,
    SelectDown, SelectPageDown, SelectPageUp, SelectToLineEnd, SelectToLineStart, SelectUp, Submit,
};
use crate::keymap::text_field::{
    Copy, Cut, DeleteBackward, DeleteForward, DeleteWordBackward, DeleteWordForward, MoveLeft,
    MoveRight, MoveToEnd, MoveToStart, MoveWordLeft, MoveWordRight, Paste, Redo, SelectAll,
    SelectLeft, SelectRight, SelectToEnd, SelectToStart, SelectWordLeft, SelectWordRight, Undo,
};
use crate::signs;

/// Which way a key goes in the text.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Back,
    On,
}
use Way::{Back, On};

impl TextArea {
    /// The area's element with a handler for each of its actions.
    pub(super) fn on_actions(el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let el = Self::on_moves(el, cx);
        el.on_action(cx.listener(|a, _: &DeleteBackward, _, cx| a.delete(Back, false, cx)))
            .on_action(cx.listener(|a, _: &DeleteWordBackward, _, cx| a.delete(Back, true, cx)))
            .on_action(cx.listener(|a, _: &DeleteForward, _, cx| a.delete(On, false, cx)))
            .on_action(cx.listener(|a, _: &DeleteWordForward, _, cx| a.delete(On, true, cx)))
            .on_action(cx.listener(|a, _: &SelectAll, _, cx| {
                a.end_composition(cx);
                a.state.select_all();
                a.moved(cx);
            }))
            .on_action(cx.listener(|a, _: &Copy, _, cx| a.copy(cx)))
            .on_action(cx.listener(|a, _: &Cut, _, cx| {
                a.end_composition(cx);
                a.copy(cx);
                let change = a.state.replace(a.state.selection().range(), "");
                a.changed(change, cx);
            }))
            .on_action(cx.listener(|a, _: &Paste, window, cx| {
                // A binding does not say whether its key was down already.
                a.held = window.last_input_was_keyboard();
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());
                if let Some(text) = pasted {
                    a.insert(&text, cx);
                }
            }))
            .on_action(cx.listener(|a, _: &Undo, _, cx| {
                a.end_composition(cx);
                let change = a.state.undo();
                a.changed(change, cx);
            }))
            .on_action(cx.listener(|a, _: &Redo, _, cx| {
                a.end_composition(cx);
                let change = a.state.redo();
                a.changed(change, cx);
            }))
            .on_action(cx.listener(|a, _: &BreakLine, window, cx| {
                a.held = window.last_input_was_keyboard();
                a.end_composition(cx);
                // What was typed before it is undone apart from what comes after.
                a.state.doc.history_mut().close();
                a.write(a.state.selection().range(), "\n", cx);
            }))
            .on_action(cx.listener(|a, _: &Submit, _, cx| {
                // It goes on to `key_down`, which knows whether the key was down already.
                cx.propagate();
                a.asked = true;
                let area = cx.weak_entity();
                // An action that no key brought sends nothing, and neither does the next key for it.
                cx.defer(move |cx| {
                    let _ = area.update(cx, |a, _| a.asked = false);
                });
            }))
    }

    /// A key goes down. The one of [`Submit`] ends the word that is being composed, or sends the text: once
    /// for a press, and not at all when it was down before the area had the focus.
    pub(super) fn key_down(&mut self, key: &KeyDownEvent, cx: &mut Context<Self>) {
        self.held = key.is_held;
        if !std::mem::take(&mut self.asked) {
            return;
        }
        cx.stop_propagation();
        if key.is_held {
            return;
        }
        if self.state.composing() {
            self.end_composition(cx);
        } else {
            self.submit(cx);
        }
    }

    fn on_moves(el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        el.on_action(cx.listener(|a, _: &MoveLeft, _, cx| a.step(Back, false, false, cx)))
            .on_action(cx.listener(|a, _: &SelectLeft, _, cx| a.step(Back, false, true, cx)))
            .on_action(cx.listener(|a, _: &MoveWordLeft, _, cx| a.step(Back, true, false, cx)))
            .on_action(cx.listener(|a, _: &SelectWordLeft, _, cx| a.step(Back, true, true, cx)))
            .on_action(cx.listener(|a, _: &MoveRight, _, cx| a.step(On, false, false, cx)))
            .on_action(cx.listener(|a, _: &SelectRight, _, cx| a.step(On, false, true, cx)))
            .on_action(cx.listener(|a, _: &MoveWordRight, _, cx| a.step(On, true, false, cx)))
            .on_action(cx.listener(|a, _: &SelectWordRight, _, cx| a.step(On, true, true, cx)))
            .on_action(cx.listener(|a, _: &MoveToStart, _, cx| a.caret_to_edge(Back, false, cx)))
            .on_action(cx.listener(|a, _: &SelectToStart, _, cx| a.caret_to_edge(Back, true, cx)))
            .on_action(cx.listener(|a, _: &MoveToEnd, _, cx| a.caret_to_edge(On, false, cx)))
            .on_action(cx.listener(|a, _: &SelectToEnd, _, cx| a.caret_to_edge(On, true, cx)))
            .on_action(cx.listener(|a, _: &MoveUp, w, cx| a.by_rows(Back, 1, false, w, cx)))
            .on_action(cx.listener(|a, _: &SelectUp, w, cx| a.by_rows(Back, 1, true, w, cx)))
            .on_action(cx.listener(|a, _: &MoveDown, w, cx| a.by_rows(On, 1, false, w, cx)))
            .on_action(cx.listener(|a, _: &SelectDown, w, cx| a.by_rows(On, 1, true, w, cx)))
            .on_action(cx.listener(|a, _: &MovePageUp, w, cx| a.by_page(Back, false, w, cx)))
            .on_action(cx.listener(|a, _: &SelectPageUp, w, cx| a.by_page(Back, true, w, cx)))
            .on_action(cx.listener(|a, _: &MovePageDown, w, cx| a.by_page(On, false, w, cx)))
            .on_action(cx.listener(|a, _: &SelectPageDown, w, cx| a.by_page(On, true, w, cx)))
            .on_action(
                cx.listener(|a, _: &MoveToLineStart, w, cx| {
                    a.caret_to_row_edge(Back, false, w, cx)
                }),
            )
            .on_action(
                cx.listener(|a, _: &SelectToLineStart, w, cx| {
                    a.caret_to_row_edge(Back, true, w, cx)
                }),
            )
            .on_action(
                cx.listener(|a, _: &MoveToLineEnd, w, cx| a.caret_to_row_edge(On, false, w, cx)),
            )
            .on_action(
                cx.listener(|a, _: &SelectToLineEnd, w, cx| a.caret_to_row_edge(On, true, w, cx)),
            )
    }

    /// The caret goes to `at`, and what scrolls shows it; `select` extends the selection to there.
    fn go(&mut self, at: usize, select: bool, cx: &mut Context<Self>) {
        let anchor = if select {
            self.state.selection().anchor
        } else {
            at
        };
        self.state.set_selection(anchor, at);
        self.asks = true;
        self.moved(cx);
    }

    /// The place one sign or `word` from `at`. A line break is one of its own.
    fn beside(&self, at: usize, way: Way, word: bool) -> usize {
        let text = self.state.buffer();
        let place = text.point(at);
        let (line, start) = (text.line(place.line), text.line_start(place.line));
        match way {
            Back if place.column == 0 => text.prev_char(at),
            On if place.column == line.len() => text.next_char(at),
            Back if word => start + word_start(line, place.column),
            On if word => start + word_end(line, place.column),
            Back => start + signs::before(line, place.column),
            On => start + signs::after(line, place.column),
        }
    }

    /// One sign or `word` that way. Without either, what is selected is left at its edge on that side.
    fn step(&mut self, way: Way, word: bool, select: bool, cx: &mut Context<Self>) {
        self.end_composition(cx);
        let selection = self.state.selection();
        let is_left = !select && !word && !selection.is_empty();
        let to = match way {
            Back if is_left => selection.start(),
            On if is_left => selection.end(),
            _ => self.beside(selection.head, way, word),
        };
        self.go(to, select, cx);
    }

    /// To the beginning or the end of the text.
    fn caret_to_edge(&mut self, way: Way, select: bool, cx: &mut Context<Self>) {
        self.end_composition(cx);
        let to = match way {
            Back => 0,
            On => self.text().len(),
        };
        self.go(to, select, cx);
    }

    /// To the beginning or the end of the line as it is drawn.
    fn caret_to_row_edge(
        &mut self,
        way: Way,
        select: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.end_composition(cx);
        if !self.is_fit(window, cx) {
            return;
        }
        let row = self.row_of(self.state.selection().head);
        let (to, upstream) = match way {
            Back => (self.rows.range(row, self.state.buffer()).start, false),
            On => self.row_end(row),
        };
        self.go(to, select, cx);
        self.upstream = upstream;
    }

    /// `count` lines that way, or to the edge of the text from the first and the last one.
    fn by_rows(
        &mut self,
        way: Way,
        count: usize,
        select: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.end_composition(cx);
        if !self.is_fit(window, cx) {
            return;
        }
        let selection = self.state.selection();
        let from = match way {
            Back if !select => selection.start(),
            On if !select => selection.end(),
            _ => selection.head,
        };
        let (row, last) = (self.row_of(from), self.rows.count() - 1);
        let to = match way {
            Back if row == 0 => return self.caret_to_edge(way, select, cx),
            On if row == last => return self.caret_to_edge(way, select, cx),
            Back => row.saturating_sub(count),
            On => (row + count).min(last),
        };
        let x = self.goal.unwrap_or_else(|| self.x_in(row, from, window));
        let (at, upstream) = self.nearest_in(to, x, window);
        self.go(at, select, cx);
        (self.goal, self.upstream) = (Some(x), upstream);
    }

    /// As many lines as are in view, but for one that stays.
    fn by_page(&mut self, way: Way, select: bool, window: &Window, cx: &mut Context<Self>) {
        let seen = self.scroll.bounds().size.height / self.row_height(window, cx);
        self.by_rows(way, (seen as usize).max(2) - 1, select, window, cx);
    }

    /// Deletes what is selected, or one sign or `word` that way.
    fn delete(&mut self, way: Way, word: bool, cx: &mut Context<Self>) {
        self.end_composition(cx);
        let selection = self.state.selection();
        let (range, kind) = if !selection.is_empty() {
            (selection.range(), EditKind::Other)
        } else {
            let to = self.beside(selection.head, way, word);
            let kind = match way {
                _ if word => EditKind::Other,
                Back => EditKind::DeletingLeft,
                On => EditKind::DeletingRight,
            };
            (to.min(selection.head)..to.max(selection.head), kind)
        };
        if range.is_empty() {
            return;
        }
        let change = self.state.commands().per_selection(kind, |_, _, _| {
            Some((range.clone(), String::new(), Place::At(0)))
        });
        self.changed(change, cx);
    }

    /// What is selected goes to the clipboard, as it is held.
    fn copy(&mut self, cx: &mut Context<Self>) {
        let selected = self.state.selection().range();
        if !selected.is_empty() {
            let text = self.state.buffer().slice(selected).to_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
}
