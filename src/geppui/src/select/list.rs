//! The open list of a [`Select`](super::Select): where it goes, its options, and the press outside
//! that closes it.
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Axis, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, Pixels, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    anchored, div, point, prelude::FluentBuilder, uniform_list,
};

use super::{Choices, DIMMED, SelectState, close};
use crate::layers::panel;
use crate::scrollbar::{ScrollTarget, ScrollbarStyle, scrollbar};
use crate::{Accessible, AnchorHandle, AutomationId, Band, layer, metrics};

/// The most options that an open list shows at a time.
pub(super) const SHOWN: usize = 12;
/// The height of an option, in CSS pixels, as all the lengths here.
pub(super) const ROW: f32 = 28.0;
/// The space around all the options, and the height of the caption with the space under it.
const AROUND: f32 = 4.0;
const CAPTION: f32 = 18.0;
/// What is between the list and its control, and between it and the window's edge at the least.
const GAP: f32 = 2.0;
const EDGE: f32 = 4.0;

/// Where an open list goes, and how many options it shows at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub above: bool,
    pub shown: usize,
}

/// The place of a list of `count` options with so much room for them above and below its control:
/// below it, unless they do not fit there and there is more room above. Without room for one option
/// on either side it shows one all the same, over a part of the control.
pub(super) fn place(count: usize, above: f32, below: f32) -> Place {
    let wanted = count.min(SHOWN);
    let fit = |room: f32| ((room / ROW).max(0.0) as usize).min(wanted);
    let above_too = fit(above) > fit(below);
    Place {
        above: above_too,
        shown: fit(if above_too { above } else { below }).max(1),
    }
}

/// The open list, in the layer of lists.
pub(super) fn list(
    choices: &Rc<Choices>,
    state: &Entity<SelectState>,
    anchor: &AnchorHandle,
    caption: Option<SharedString>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let t = crate::theme(cx);
    let m = metrics(window, cx);
    let count = choices.options.count();
    let bounds = anchor.bounds();
    let width = bounds.map_or(m.px(160.0), |own| own.size.width.max(m.px(120.0)));
    let control = bounds.unwrap_or_default();
    let around = GAP + EDGE + 2.0 * (AROUND + 1.0) + if caption.is_some() { CAPTION } else { 0.0 };
    let Place { above, shown } = place(
        count,
        m.css(control.top()) - around,
        m.css(window.viewport_size().height - control.bottom()) - around,
    );
    let (corner, top) = if above {
        (Anchor::BottomLeft, control.top() - m.px(GAP))
    } else {
        (Anchor::TopLeft, control.bottom() + m.px(GAP))
    };
    let scroll = state.read(cx).scroll.clone();
    let own = (choices.clone(), state.clone());
    let rows = move |range: Range<usize>, window: &mut Window, cx: &mut App| -> Vec<_> {
        let (choices, state) = &own;
        range
            .map(|at| option(choices, state, at, window, cx))
            .collect()
    };
    let id = SharedString::from(format!("{}::list", choices.id));
    let bar = (count > shown).then(|| {
        let target: Rc<dyn ScrollTarget> = Rc::new(scroll.0.borrow().base_handle.clone());
        let id = format!("{}::list-scrollbar", choices.id);
        scrollbar(id, target, Axis::Vertical, ScrollbarStyle::thin(&t))
    });
    let gutter: Pixels = m.px(if bar.is_some() { 10.0 } else { 0.0 });
    let rows_id = ElementId::Name(format!("{}::rows", choices.id).into());
    let (dismiss, escape, anchor) = (state.clone(), state.clone(), anchor.clone());
    let place = anchored()
        .anchor(corner)
        .position(point(control.left(), top))
        .snap_to_window();
    layer(
        id.clone(),
        Band::LIST,
        place.child(
            panel(
                div()
                    .id(ElementId::Name(id))
                    .occlude()
                    .w(width)
                    .p(m.px(AROUND))
                    .rounded(m.px(8.0))
                    .border(m.border(1.0))
                    .border_color(t.border)
                    .bg(t.elevated)
                    .shadow(vec![m.shadow(t.shadow_popover)])
                    .text_color(t.text)
                    .font_family(crate::fonts(cx).ui.name.clone())
                    .children(caption.map(|caption| {
                        div()
                            .automation_id(format!("{}-caption", choices.id))
                            .accessible(Role::Label, caption.clone())
                            .px(m.px(9.0))
                            .pb(m.px(CAPTION - 16.0))
                            .text_size(m.px(10.0))
                            .line_height(m.px(16.0))
                            .text_color(t.text_muted)
                            .truncate()
                            .child(caption)
                    }))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(m.px(ROW * shown as f32))
                            .pr(gutter)
                            .child(
                                uniform_list(rows_id, count, rows)
                                    .track_scroll(&scroll)
                                    .size_full(),
                            )
                            .children(bar),
                    ),
            )
            // A press on the control itself is the control's: its click closes the list.
            .on_press_outside(move |window, cx| {
                if !anchor.seen_at(window.mouse_position()) {
                    close(&dismiss, cx);
                }
            }),
        ),
    )
    .on_escape(move |_, cx| close(&escape, cx))
    .into_any_element()
}

/// An option of the open list.
fn option(
    choices: &Rc<Choices>,
    state: &Entity<SelectState>,
    at: usize,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let t = crate::theme(cx);
    let m = metrics(window, cx);
    let own = choices.options.option(at);
    let (chosen, can) = (choices.chosen == Some(at), !own.disabled);
    let pointed = state.read(cx).pointed.as_ref() == Some(&own.value);
    let (picks, closes, value) = (choices.clone(), state.clone(), own.value.clone());
    div()
        .automation_id(format!("{}-option-{}", choices.id, own.value))
        .accessible_role(Role::ListBoxOption)
        .accessible_name(own.label.clone())
        .accessible_selected(chosen)
        .accessible_position(at + 1, choices.options.count())
        .when(pointed && !chosen, |el| el.bg(t.control_hover))
        .w_full()
        .h(m.px(ROW))
        .flex()
        .items_center()
        .px(m.px(9.0))
        .rounded(m.px(5.0))
        .text_size(m.px(choices.size))
        .line_height(m.px(18.0))
        .when(chosen, |el| el.bg(t.accent_soft).text_color(t.accent))
        .when(!can, |el| el.accessible_disabled().opacity(DIMMED))
        .when(can, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(t.control_hover))
                .on_click(move |_, window, cx| {
                    close(&closes, cx);
                    picks.pick(&value, window, cx);
                })
        })
        .child(div().min_w_0().truncate().child(own.label))
}
