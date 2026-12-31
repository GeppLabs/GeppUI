//! The frame of what scrolls: its place, the gutter and the bars, and its keys, role and name. The
//! framework may scroll what is in it ([`super::ScrollArea`]), or that scrolls by itself and builds
//! only what is in view ([`crate::Flow`]).
use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, Div, InteractiveElement, ParentElement, Pixels, Role, SharedString,
    Size, Stateful, Styled, Window, div, prelude::FluentBuilder, px, size,
};

use super::on_scroll_keys;
use crate::focus::{self, ControlFocus};
use crate::scrollbar::{ScrollTarget, ScrollbarStyle, scrollbar};
use crate::{Accessible, automation, metrics};

/// What the frame of a scroller is asked for, by the builder of its component.
pub(crate) struct Frame {
    pub id: SharedString,
    pub gutter: f32,
    pub thumb: f32,
    pub arrows: bool,
    pub thin: bool,
    /// The classic bar takes its gutter only while the content overflows (`overflow: auto`).
    pub auto: bool,
    /// It scrolls sideways too.
    pub both: bool,
    /// Sized by its content up to this height (a dialog) instead of filling its parent.
    pub max_height: Option<Pixels>,
    /// Sized by its content, up to the room that is left in the column that it stands in.
    pub shrinks: bool,
    /// Bars decided from known sizes (vertical, horizontal); otherwise from the last frame.
    pub bars: Option<(bool, bool)>,
    /// A focusable scroller (`tabIndex=0`) that scrolls by keyboard, with its role and name.
    pub keyboard: Option<(ControlFocus, Role, SharedString)>,
}

impl Frame {
    /// The frame of the scroller `id`, with the classic bar in a stable gutter.
    pub fn new(id: SharedString) -> Self {
        Self {
            id,
            gutter: 15.0,
            thumb: 5.0,
            arrows: true,
            thin: false,
            auto: false,
            both: false,
            max_height: None,
            shrinks: false,
            bars: None,
            keyboard: None,
        }
    }

    /// The look of its bars.
    fn bar_style(&self, theme: &crate::Theme) -> ScrollbarStyle {
        let mut style = if self.thin {
            ScrollbarStyle::thin(theme)
        } else {
            ScrollbarStyle::classic(theme)
        };
        style.gutter = self.gutter;
        style.thumb = self.thumb;
        style.only_when_scrollable = self.thin || self.auto;
        if !self.arrows {
            style.arrows = None;
        }
        style
    }

    /// Whether the vertical bar takes its gutter in this frame, by what the last one saw.
    fn reserves(&self, target: &dyn ScrollTarget) -> bool {
        // The thin platform scrollbar takes space only while the content overflows (read from the
        // previous frame); the sidebar gutter is stable.
        !(self.thin || self.auto) || f32::from(target.max_offset().y) > 0.5
    }

    /// The frame around what `fill` makes of its scrolling element, which `target` tells how far it
    /// is scrolled. `fill` is given that element without what is in it, and how much of it the bars
    /// cover.
    pub fn around(
        self,
        target: Rc<dyn ScrollTarget>,
        window: &mut Window,
        cx: &mut App,
        fill: impl FnOnce(Stateful<Div>, Size<Pixels>) -> AnyElement,
    ) -> Div {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let (reserve, reserve_x) = self
            .bars
            .unwrap_or_else(|| (self.reserves(target.as_ref()), false));
        let style = self.bar_style(&t);
        // Decided bars draw only where a gutter was reserved; the corner is the other bar's.
        let gutter = f32::from(m.px(self.gutter));
        let (vertical, horizontal) = match self.bars {
            Some((v, h)) => (v, self.both && h),
            None => (true, false),
        };
        let corner = |shown: bool| if shown { gutter } else { 0.0 };
        let bars = [
            vertical.then(|| {
                scrollbar(
                    format!("{}-scrollbar-y", self.id),
                    target.clone(),
                    Axis::Vertical,
                    style,
                )
                .corner(corner(horizontal))
            }),
            horizontal.then(|| {
                scrollbar(
                    format!("{}-scrollbar-x", self.id),
                    target.clone(),
                    Axis::Horizontal,
                    style,
                )
                .corner(corner(vertical))
            }),
        ];
        let reserved = |bar: bool| if bar { m.px(self.gutter) } else { px(0.0) };
        let covered = size(reserved(reserve), reserved(reserve_x));
        let view = window.current_view();
        let keyboard = self.keyboard.map(|(own, role, label)| {
            let own = focus::control(&self.id, Some(own), window, cx);
            (own, role, label)
        });
        // The area itself is brought into view by what scrolls around it.
        let brings = keyboard
            .as_ref()
            .and_then(|(own, ..)| focus::brings_into_view(own, window));
        // The scrolling element is named; its wrapper, which does not scroll, records the
        // bounds.
        let base = automation::name_only(div().id(self.id.clone()), &self.id)
            .when_some(keyboard, |el, (own, role, label)| {
                let step = f32::from(m.px(40.0));
                let scroller = el
                    .track_focus(&own)
                    .accessible_role(role)
                    .accessible_name(label);
                on_scroll_keys(scroller, &own, target, step, view)
            })
            .when_some(self.max_height, |el, h| el.w_full().max_h(h))
            .when(self.shrinks, |el| el.w_full().min_h_0())
            .when(self.max_height.is_none() && !self.shrinks, |el| {
                el.size_full()
            })
            .pr(covered.width)
            .pb(covered.height);
        let scroller = fill(base, covered);
        let fit = self.max_height.is_some();
        div()
            .relative()
            .when(fit, |el| el.w_full())
            .when(self.shrinks, |el| el.w_full().min_h_0().flex().flex_col())
            .when(!fit && !self.shrinks, |el| el.size_full())
            .child(scroller)
            .children(automation::bounds_probe(self.id.clone()))
            .children(brings)
            .children(bars.into_iter().flatten())
    }
}
