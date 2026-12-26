//! The marks that stand for the controls of the parts that are not built, so that Tab comes to them
//! in their order.
//!
//! The framework goes with Tab through what the last frame painted. Where parts are left out there
//! are two marks, in the order of the parts: going forward the keyboard comes to the first of them,
//! going backward to the second. The next draw, which the framework makes before it hears another
//! key, takes the focus from the mark to the control that it stands for ([`arrive`]) and builds that
//! one, so no frame shows a mark with the focus, and a second key goes on from the control.
use gpui::{App, FocusHandle, Window};

use super::{FlowParts, FlowState, PartKey, TabWay};
use crate::layers;
use crate::list::ScrollTo;

/// Parts that were left out one after the other, with a control in some: the first and the last of
/// them, by their keys and the indices they had.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gap {
    pub first: (PartKey, usize),
    pub last: (PartKey, usize),
}

/// The marks of a flow.
#[derive(Default)]
pub(super) struct Marks {
    /// Two for each gap that a frame had so far, the most of them.
    handles: Vec<[FocusHandle; 2]>,
    /// The gaps of the last frame, each with its marks at the same place in `handles`.
    gaps: Vec<Gap>,
    /// The flow's own focus, for when no control in the window takes it from a mark.
    own: Option<FocusHandle>,
}

impl Marks {
    /// A frame begins: it has no gap yet.
    pub fn begin(&mut self) {
        self.gaps.clear();
    }

    /// The two marks of `gap`, the next one of the frame.
    pub fn stand_for(&mut self, gap: Gap, cx: &App) -> [FocusHandle; 2] {
        let at = self.gaps.len();
        self.gaps.push(gap);
        if at == self.handles.len() {
            let mark = || cx.focus_handle().tab_stop(true);
            self.handles.push([mark(), mark()]);
        }
        self.handles[at].clone()
    }

    /// The flow's own focus, while the keyboard is there.
    pub fn own(&self, window: &Window) -> Option<FocusHandle> {
        self.own.clone().filter(|own| own.is_focused(window))
    }

    /// The mark that has the focus: the part to look for a control from, and the way to go.
    fn focused(&self, window: &Window) -> Option<((PartKey, usize), TabWay)> {
        let mut marks = std::iter::zip(&self.gaps, &self.handles);
        marks.find_map(|(gap, [first, second])| {
            if first.is_focused(window) {
                return Some((gap.first, TabWay::Forward));
            }
            second
                .is_focused(window)
                .then_some((gap.last, TabWay::Backward))
        })
    }
}

/// When the keyboard came to a mark, takes the focus on to the control that the mark stands for, and
/// asks for its part to be shown. A gap that has no control any more is passed over, and with no
/// control left in the window the flow itself has the focus.
pub(super) fn arrive(state: &FlowState, parts: &dyn FlowParts, window: &mut Window, cx: &mut App) {
    let on_mark = |window: &Window| state.0.borrow().marks.focused(window);
    let Some((from, way)) = on_mark(window) else {
        return;
    };
    let now = parts.indices_of(&[from]).first().copied().flatten();
    let count = parts.count();
    let from = now.unwrap_or(from.1);
    let ahead = match way {
        TabWay::Forward => from.min(count)..count,
        TabWay::Backward => 0..count.min(from + 1),
    };
    let control = parts.stop(ahead, way).and_then(|index| {
        let focus = parts.focus(index, way, window, cx)?;
        Some((index, focus))
    });
    if let Some((index, focus)) = control {
        window.focus(&focus, cx);
        state.scroll_to(index, ScrollTo::Nearest);
        return;
    }
    let most = state.0.borrow().marks.gaps.len() * 2;
    for _ in 0..most {
        match way {
            TabWay::Forward => layers::focus_next(window, cx),
            TabWay::Backward => layers::focus_previous(window, cx),
        }
        if on_mark(window).is_none() {
            return;
        }
    }
    // Without a focus, what the flow is in would hear no key.
    let own = {
        let marks = &mut state.0.borrow_mut().marks;
        marks.own.get_or_insert_with(|| cx.focus_handle()).clone()
    };
    window.focus(&own, cx);
}
