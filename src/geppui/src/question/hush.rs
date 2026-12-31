//! What a question does to the rest of its window in each frame, where the framework gives no layer
//! for it, and how it hears a press before anything else does.
use std::rc::Rc;

use gpui::{
    AnyTooltip, App, DispatchPhase, Entity, IntoElement, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ScrollEvent, Styled, Window, canvas,
};

use super::asked::Asked;

/// An element that shows nothing. It stands before all else in the question, so that a tooltip of
/// the question's own controls comes after its own.
///
/// - The framework draws the picture of what is dragged and a tooltip above every layer, whatever
///   is under them. A drag that goes on ends here, and is not drawn any more. Of the tooltips the
///   framework shows only the last one that was asked for, and this is one with nothing in it.
/// - Each press in the window goes through the door of the question before a button hears it.
/// - What was pressed before the question came is not dragged over it: until that button is up,
///   nothing hears the pointer move.
/// - What a turn of the wheel scrolled is held back where it would leave out something that the
///   person has not seen. Being the first element, this one hears the wheel after what scrolls.
pub(super) fn hush(asked: &Entity<Asked>, cx: &App) -> impl IntoElement + use<> {
    let nothing = asked.read(cx).nothing.clone();
    let asked = asked.downgrade();
    let quiets = move |window: &mut Window, cx: &mut App| {
        cx.stop_active_drag(window);
        window.set_tooltip(AnyTooltip {
            view: nothing,
            mouse_position: window.mouse_position(),
            check_visible_and_update: Rc::new(|_, _, _| true),
        });
    };
    let hears = move |window: &mut Window| {
        let own = asked.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                let _ = own.update(cx, |asked, cx| asked.is_pressed(event.button, window, cx));
            }
        });
        let own = asked.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            if event.pressed_button.is_none() {
                let _ = own.update(cx, |asked, _| asked.lets_all_go());
                return;
            }
            let was_own = own.read_with(cx, |asked, _| asked.was_pressed());
            if !was_own.unwrap_or(true) {
                cx.stop_propagation();
            }
        });
        let own = asked.clone();
        window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                let _ = own.read_with(cx, |asked, _| asked.between.holds_back());
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                let _ = asked.update(cx, |asked, _| asked.lets_go(event.button));
                // After the click, which is heard later on.
                let own = asked.clone();
                cx.defer(move |cx| {
                    let _ = own.update(cx, |asked, cx| asked.ends(cx));
                });
            }
        });
    };
    let hush = canvas(
        move |_, window, cx| quiets(window, cx),
        move |_, (), window, _| hears(window),
    );
    hush.absolute().size_0()
}
