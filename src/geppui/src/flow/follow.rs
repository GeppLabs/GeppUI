//! A flow that stays at its end while parts come there ([`super::Flow::follows_end`]): what ends that,
//! what begins it again, and the control that goes back.
use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, DispatchPhase, FocusHandle, Hitbox,
    InteractiveElement, IntoElement, MouseDownEvent, MouseUpEvent, ParentElement, Pixels,
    SharedString, Styled, Subscription, Window, div, point, prelude::FluentBuilder, px, size,
};

use super::{FlowState, PartKey};
use crate::{focus, fonts, icon, labels, metrics, pressable, theme};

/// The height of the control that goes to the end, and how far it is from that of the view.
const HEIGHT: f32 = 32.0;
const AWAY: f32 = 12.0;

/// The name of the control where the program has more after the last part, and what a press does.
pub(super) type GoesOn = (SharedString, Rc<dyn Fn(&mut Window, &mut App)>);

/// What a program says of the end of a flow that stays there, for a frame.
pub(super) struct End {
    /// The id of the control that goes there.
    pub id: SharedString,
    /// A number that is another one when something came there.
    pub news: u64,
    /// The last part is not the end ([`super::Flow::goes_on`]).
    pub goes_on: Option<GoesOn>,
    /// The flow's own focus, which has the keyboard after the control is gone with it.
    pub own: Option<FocusHandle>,
}

/// Whether a flow stays at its end.
#[derive(Default)]
pub(super) struct Follow {
    /// It does. What comes there is in view then, and else everything in view stays where it is.
    pub stays: bool,
    /// The person went towards the end since the last frame: when this one shows it, the flow stays.
    pub comes: bool,
    /// The part that a button of the pointer went down in and is down yet. It keeps its place, so that
    /// the button is let go over what it went down on.
    pub held: Option<PartKey>,
    /// What was said of the end when it was in view the last time.
    pub seen: Option<u64>,
    /// While the program asks for it: the focus around what the parts have, and what hears a key there.
    hears: Option<(FocusHandle, Subscription)>,
}

impl Follow {
    /// The person did something in the flow, or the program went elsewhere.
    pub fn leave(&mut self) {
        (self.stays, self.comes) = (false, false);
    }

    /// The focus around what the parts have.
    pub fn around(&self) -> Option<FocusHandle> {
        self.hears.as_ref().map(|(around, _)| around.clone())
    }
}

impl FlowState {
    /// Whether the flow stays at its end when parts come there ([`super::Flow::follows_end`]). It does
    /// from when the person or the program comes to the end until the person does something in it.
    pub fn is_following(&self) -> bool {
        let own = self.0.borrow();
        let goes_there = own.goes_to_the_end();
        own.follow.hears.is_some() && goes_there.unwrap_or(own.follow.stays)
    }

    /// In this frame the program says something of the end, or nothing (`has_end`), and that there is
    /// more after it (`goes_on`).
    pub(super) fn follow(&self, has_end: bool, goes_on: bool, cx: &mut App) {
        let mut own = self.0.borrow_mut();
        if !has_end || goes_on {
            // Nobody hears where a press ends in a flow without an end.
            let held = own.follow.held.filter(|_| has_end);
            own.follow = Follow {
                held,
                ..Follow::default()
            };
        } else if own.follow.hears.is_none() {
            // Where the first frame shows the end, the person is there.
            own.follow.comes = true;
            let around = cx.focus_handle();
            let (state, here) = (Rc::downgrade(&self.0), around.clone());
            // A key that is a command is heard by nothing else that is around what it is for.
            let keys = cx.intercept_keystrokes(move |_, window, cx| {
                if let Some(state) = state.upgrade()
                    && here.contains_focused(window, cx)
                {
                    state.borrow_mut().follow.leave();
                }
            });
            own.follow.hears = Some((around, keys));
        }
    }

    /// Hears the presses in `place`, before what is in the parts does.
    pub(super) fn hear_presses(&self, place: &Hitbox, window: &mut Window) {
        let (state, place) = (self.clone(), place.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && place.is_hovered_at(e.position, window) {
                state
                    .0
                    .borrow_mut()
                    .press(e.position.y - place.bounds.top());
            }
        });
        let state = self.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, _| {
            if phase == DispatchPhase::Capture {
                state.0.borrow_mut().follow.held = None;
            }
        });
    }
}

/// The control that goes to the end of the flow at `bounds`, over its last lines. It is laid out in the
/// frame that knows whether the end is in view.
pub(super) fn to_the_end(
    end: &End,
    state: &FlowState,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (m, t, view) = (metrics(window, cx), theme(cx), window.current_view());
    let says = labels(cx);
    let below = says.new_below.clone();
    let (name, press) = match end.goes_on.clone() {
        Some((name, press)) => (name, Some(press)),
        None => (says.to_the_end.clone(), None),
    };
    // Where the program has more, it knows that the person does not see it.
    let is_new = press.is_none() && state.0.borrow().follow.seen != Some(end.news);
    let id: SharedString = format!("{}-to-end", end.id).into();
    let (own, state) = (end.own.clone(), state.clone());
    let control = focus::handle(id.clone(), window, cx);
    let mut control = pressable(id)
        .name(name.clone())
        .description(is_new.then(|| below.clone()))
        .tooltip(Some(name))
        .hover_style(move |style| style.bg(t.control_hover))
        .on_click(move |_, window, cx| {
            match &press {
                Some(press) => press(window, cx),
                None => state.scroll_to_end(),
            }
            if let Some(own) = own.as_ref().filter(|_| control.is_focused(window)) {
                window.focus(own, cx);
            }
            cx.notify(view);
        })
        // Who writes elsewhere goes on there after a press on it, as after one on the bar.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .block_mouse_except_scroll()
        .flex()
        .items_center()
        .justify_center()
        .gap(m.px(6.0))
        .h(m.px(HEIGHT))
        .min_w(m.px(HEIGHT))
        .rounded(m.px(HEIGHT / 2.0))
        .border(m.border(1.0))
        .border_color(t.border)
        .bg(t.elevated)
        .shadow(vec![m.shadow(t.shadow_popover)])
        .when(is_new, |el| {
            let text = div()
                .font_family(fonts(cx).ui.name.clone())
                .text_size(m.px(12.0))
                .line_height(m.px(16.0))
                .text_color(t.text)
                .child(below);
            el.pl(m.px(12.0)).pr(m.px(8.0)).child(text)
        })
        .child(icon("chevron-down", m).size(16.0).color(t.text))
        .into_any_element();
    let room = size(AvailableSpace::MinContent, AvailableSpace::MinContent);
    let own = control.layout_as_root(room, window, cx);
    let away = point(
        (bounds.size.width - own.width) / 2.0,
        bounds.size.height - own.height - m.px(AWAY),
    );
    control.prepaint_at(bounds.origin + away.map(|at| at.max(px(0.0))), window, cx);
    control
}
