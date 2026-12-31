//! What becomes of a key while a question shows. The question hears each before anything else.
use std::slice;

use gpui::{Action, App, Entity, KeyBinding, KeyContext, Keystroke, KeystrokeEvent, Window};

use super::asked::Asked;
use crate::keymap::controls::question::{CONTEXT, Pass, Refuse};
use crate::layers;

/// Where a key goes.
enum Way {
    /// On to what is in the question, which is all that it is bound to: first this action.
    On(Box<dyn Action>),
    /// Something behind the question is bound to it too: only this action is done.
    Alone(Box<dyn Action>),
    /// On to the system.
    System,
    /// No further.
    Ends,
}

/// Whether the binding is of the question or of something in it, which have the contexts `own`. One
/// that names what is behind the question is not. One that names no context, or only some that it is
/// not to be in, is of `anything`: as many contexts that say nothing.
fn is_inner(binding: &KeyBinding, own: &[KeyContext], anything: &[KeyContext]) -> bool {
    binding.predicate().is_some_and(|predicate| {
        predicate.depth_of(own).is_some() && predicate.depth_of(anything).is_none()
    })
}

/// Where `key` goes with the focus in the elements of `contexts`, the innermost last.
fn way(key: &Keystroke, contexts: &[KeyContext], cx: &App) -> Way {
    let own = contexts.iter().rposition(|own| own.contains(CONTEXT));
    let Some(own) = own else {
        return Way::Ends;
    };
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let (bindings, begins_more) = keymap.bindings_for_input(slice::from_ref(key), contexts);
    let own = &contexts[own..];
    let anything = vec![KeyContext::default(); own.len()];
    let is_inner = |binding: &KeyBinding| is_inner(binding, own, &anything);
    let Some(first) = bindings.iter().find(|binding| is_inner(binding)) else {
        return Way::Ends;
    };
    if first.action().as_any().is::<Pass>() {
        Way::System
    } else if !begins_more && bindings.iter().all(is_inner) {
        Way::On(first.action().boxed_clone())
    } else {
        Way::Alone(first.action().boxed_clone())
    }
}

/// The question hears a key, wherever the focus is.
pub(super) fn hears(
    asked: &Entity<Asked>,
    event: &KeystrokeEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if !asked.read(cx).is_shown(window) {
        return;
    }
    let repeats = asked.update(cx, |asked, cx| {
        let repeats = asked.goes_down(&event.keystroke, cx);
        asked.begins(true, window, cx);
        repeats
    });
    layers::set_repeats(repeats, window, cx);
    // The framework shows its prompt above the question, and the keys are the prompt's.
    let is_prompts = window.has_active_prompt();
    layers::set_passes(is_prompts, window, cx);
    if !is_prompts {
        goes(asked, event, window, cx);
    }
    // After what the key does, which may be deferred too.
    let own = asked.downgrade();
    cx.defer(move |cx| {
        let _ = own.update(cx, |asked, cx| asked.ends(cx));
    });
}

/// The key goes its way, or no further. With the focus behind the question, or nowhere, it does
/// nothing but refuse, and the focus comes back in the next frame.
fn goes(asked: &Entity<Asked>, event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let is_inside = asked.read(cx).panel.contains_focused(window, cx);
    let way = if is_inside {
        way(&event.keystroke, &event.context_stack, cx)
    } else {
        window.refresh();
        let mut alone = KeyContext::default();
        alone.add(CONTEXT);
        way(&event.keystroke, &[alone], cx)
    };
    layers::set_passes(matches!(way, Way::System), window, cx);
    match way {
        Way::System => return,
        Way::On(_) if is_inside => return,
        Way::Alone(action) if is_inside => window.dispatch_action(action, cx),
        Way::On(action) | Way::Alone(action) if action.as_any().is::<Refuse>() => {
            let refuse = asked.read(cx).refuse.clone();
            Asked::gives(&asked.downgrade(), &refuse, window, cx);
        }
        _ => {}
    }
    cx.stop_propagation();
}
