//! The mark of something that goes on, for as long as nobody can say: three points that fade in turn,
//! a light that goes to and fro. Of what has an amount that is known, a [`crate::progress_bar`] says it.
//!
//! It moves without a view being drawn again: the framework changes the points in the frame that it
//! has, for all the marks of a window at once and at most ten times in a second, and not at all for
//! those that are out of view. With reduced motion, or in a window that is not the active one, the
//! points are still and nothing is asked for.
use std::time::Duration;

use gpui::{
    App, Easing, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    TimedTransformation, Transformation, Window, div, svg,
};

use crate::{Announce, AutomationId, appearance, metrics, theme};

#[cfg(test)]
mod tests;

/// How long the light takes to the last point and back.
const ROUND: Duration = Duration::from_millis(1_600);
/// How much of its colour a point has away from the light.
const FAINT: f32 = 0.3;
/// The most frames in a second.
const FRAMES: f32 = 10.0;
/// The size of a point and the space between two, CSS pixels.
const POINT: f32 = 4.0;
const GAP: f32 = 4.0;

const ROUND_POINT: &[u8] =
    br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><circle cx="4" cy="4" r="4"/></svg>"##;

/// The mark of something that goes on; build it with [`working`].
#[derive(IntoElement)]
pub struct Working {
    id: SharedString,
    word: SharedString,
    color: Option<Hsla>,
}

/// The mark whose automation id is `id`. Assistive technology says `word`, such as "Working", when the
/// mark comes.
pub fn working(id: impl Into<SharedString>, word: impl Into<SharedString>) -> Working {
    Working {
        id: id.into(),
        word: word.into(),
        color: None,
    }
}

impl Working {
    /// The colour of the points; that of secondary text without it.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// How the point at `index` of the three goes from one end of its fade to the other, and back again. The
/// one in the middle has the light twice in a round.
fn fades(index: usize) -> TimedTransformation {
    let (round, from, to) = match index {
        0 => (ROUND, 1.0, FAINT),
        1 => (ROUND / 2, FAINT, 1.0),
        _ => (ROUND, FAINT, 1.0),
    };
    TimedTransformation::new(round)
        .from(Transformation::alpha(from))
        .to(Transformation::alpha(to))
        .with_alpha_easing(Easing::EaseInOut)
        .alternate()
        .with_max_fps(FRAMES)
}

/// Whether the points move in this window now.
fn moves(window: &Window, cx: &App) -> bool {
    let own = appearance(cx);
    window.is_window_active() && !own.reduced_motion && !own.clock.frozen()
}

impl RenderOnce for Working {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (m, moves) = (metrics(window, cx), moves(window, cx));
        let color = self.color.unwrap_or(theme(cx).text_muted);
        let points = (0..3).map(|index| {
            let point = svg().data(ROUND_POINT).size(m.px(POINT)).text_color(color);
            if moves {
                point.with_timed_transformation(fades(index))
            } else {
                point
            }
        });
        let mark = div()
            .automation_id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(m.px(GAP))
            .h(m.px(18.0))
            .children(points);
        Announce::Status.say(mark, self.word)
    }
}
