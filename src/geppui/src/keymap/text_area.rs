//! The actions of a text area, its key context and its default keys. What it has in common with a text
//! field are the actions of that one ([`super::text_field`]), in this context.
use gpui::actions;

use super::{Keymap, bind_each, text_field};

/// The key context of a text area.
pub const CONTEXT: &str = "TextArea";

actions!(
    geppui_text_area,
    [
        /// One line up as it is drawn, or to the start of the text.
        MoveUp,
        /// Extends the selection one line up.
        SelectUp,
        /// One line down as it is drawn, or to the end of the text.
        MoveDown,
        /// Extends the selection one line down.
        SelectDown,
        /// As many lines up as are in view, less one.
        MovePageUp,
        /// Extends the selection as many lines up as are in view, less one.
        SelectPageUp,
        /// As many lines down as are in view, less one.
        MovePageDown,
        /// Extends the selection as many lines down as are in view, less one.
        SelectPageDown,
        /// To the start of the line as it is drawn.
        MoveToLineStart,
        /// Extends the selection to the start of the line.
        SelectToLineStart,
        /// To the end of the line as it is drawn.
        MoveToLineEnd,
        /// Extends the selection to the end of the line.
        SelectToLineEnd,
        /// Starts another line.
        BreakLine,
        /// Sends the text (its `Submitted` event), once for a press of the key. The key goes on to the area
        /// for that, so another binding of it around the area comes first. For a menu or a button there is
        /// [`crate::TextArea::submit`]: without a key this does nothing.
        Submit,
    ]
);

/// The text area's default keys: those of a text field but for Home, End and Enter. Enter sends, also with
/// Ctrl, and starts a line with Shift; with Alt it does nothing.
pub fn bindings() -> Keymap {
    let mut k = text_field::bindings();
    let own = ["home", "end", "enter"];
    k.bindings
        .retain(|b| !own.iter().any(|key| b.keystrokes.ends_with(key)));
    for binding in &mut k.bindings {
        binding.context = Some(CONTEXT.into());
    }
    let plain = ["", "alt-", "ctrl-alt-"];
    let shifted = ["shift-", "alt-shift-", "ctrl-alt-shift-"];
    bind_each(&mut k, &plain, "up", MoveUp, CONTEXT);
    bind_each(&mut k, &shifted, "up", SelectUp, CONTEXT);
    bind_each(&mut k, &plain, "down", MoveDown, CONTEXT);
    bind_each(&mut k, &shifted, "down", SelectDown, CONTEXT);
    bind_each(&mut k, &plain, "pageup", MovePageUp, CONTEXT);
    bind_each(&mut k, &shifted, "pageup", SelectPageUp, CONTEXT);
    bind_each(&mut k, &plain, "pagedown", MovePageDown, CONTEXT);
    bind_each(&mut k, &shifted, "pagedown", SelectPageDown, CONTEXT);
    bind_each(&mut k, &plain, "home", MoveToLineStart, CONTEXT);
    bind_each(&mut k, &shifted, "home", SelectToLineStart, CONTEXT);
    bind_each(&mut k, &plain, "end", MoveToLineEnd, CONTEXT);
    bind_each(&mut k, &shifted, "end", SelectToLineEnd, CONTEXT);
    let (ctrl, ctrl_shift) = (["ctrl-"], ["ctrl-shift-"]);
    bind_each(&mut k, &ctrl, "home", text_field::MoveToStart, CONTEXT);
    bind_each(
        &mut k,
        &ctrl_shift,
        "home",
        text_field::SelectToStart,
        CONTEXT,
    );
    bind_each(&mut k, &ctrl, "end", text_field::MoveToEnd, CONTEXT);
    bind_each(&mut k, &ctrl_shift, "end", text_field::SelectToEnd, CONTEXT);
    bind_each(&mut k, &["", "ctrl-"], "enter", Submit, CONTEXT);
    bind_each(
        &mut k,
        &["shift-", "ctrl-shift-"],
        "enter",
        BreakLine,
        CONTEXT,
    );
    k
}
