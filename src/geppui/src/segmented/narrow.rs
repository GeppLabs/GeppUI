//! A segmented control in a place too narrow for its segments: it scrolls sideways, without a bar,
//! and brings into view the segment that is chosen and the one that the keyboard comes to. In a place
//! wide enough it is drawn as it is.
use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    ScrollHandle, SharedString, Size, StatefulInteractiveElement, Styled, Window, canvas, div,
    point, px,
};

use super::TRACK_PADDING;
use crate::Metrics;
use crate::scroll::into_view::{into_view, nearest};

/// What a control keeps of the place it is in.
#[derive(Default)]
struct Room {
    /// The width inside its border at the last frame.
    width: Option<Pixels>,
    scroll: ScrollHandle,
    /// The chosen segment brought into view last, and the width then.
    shown: Option<(Option<SharedString>, Pixels)>,
}

/// The children of the track of the control `id`: `drawn`, which take `width` CSS pixels, or, when
/// the track had less at the last frame, what scrolls them. `chosen` is the chosen segment's id,
/// left edge and width.
pub(super) fn in_room(
    id: &SharedString,
    (width, m): (f32, Metrics),
    chosen: Option<(SharedString, (f32, f32))>,
    drawn: Vec<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let key = ElementId::Name(format!("{id}::room").into());
    let state = window.use_keyed_state(key, cx, |_, _| Room::default());
    // The space after the last segment is no part of one.
    let least = m.px(width - TRACK_PADDING);
    let narrow = move |room: &Room| room.width.filter(|own| *own < least);
    let scroll = state.update(cx, |room, _| {
        let own = narrow(room)?;
        let (name, place) = chosen.unzip();
        let shown = Some((name, own));
        if room.shown != shown
            && let Some((left, wide)) = place
        {
            let at = room.scroll.offset().x;
            let place = (at + m.px(left), at + m.px(left + wide));
            let to = at + nearest(place, (px(0.0), own));
            room.scroll.set_offset(point(to, px(0.0)));
        }
        room.shown = shown;
        Some(room.scroll.clone())
    });
    let look = move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
        let was = narrow(state.read(cx));
        let now = state.update(cx, |room, _| {
            room.width = Some(bounds.size.width);
            narrow(room)
        });
        if now != was {
            window.request_animation_frame();
        }
    };
    let look = canvas(look, |_, (), _, _| ()).absolute().inset_0();
    let Some(scroll) = scroll else {
        return drawn.into_iter().chain([look.into_any_element()]).collect();
    };
    let row = div().relative().w(m.px(width)).h_full().children(drawn);
    let scroller = div()
        .id(ElementId::Name(format!("{id}::segments").into()))
        .absolute()
        .inset_0()
        .overflow_x_scroll()
        .track_scroll(&scroll)
        .child(row);
    vec![
        into_view(scroller, &scroll, Size::default(), true).into_any_element(),
        look.into_any_element(),
    ]
}
