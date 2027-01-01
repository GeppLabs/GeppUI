//! The flow: a long column of parts of any height, of which only those in view are built, laid out
//! and painted in a frame, whatever their number. What scrolls and holds thousands of texts, fields
//! and pictures one below the other costs what is in view of it.
//!
//! A host implements [`FlowParts`] over its own data (the count, a stable key per part, an estimate
//! of its height, and the element of one), keeps a [`FlowState`] in its view and draws [`flow`] with
//! both. It fills the place it is given and scrolls in it, with the bar, the keys and the name of a
//! scroll area ([`crate::ScrollArea`]). Its parts are no rows: the flow gives them no role, and none
//! is chosen.
//!
//! **When to use which.** [`crate::list`](mod@crate::list): rows that a person chooses among. A flow:
//! many parts of any height that are read, or used in their place. [`crate::scroll_area`]: content
//! that is small enough to build whole.
//!
//! **A flow needs a place with a height,** or one with a most (`max_h`), up to which it is as high as
//! its parts. Where nothing limits it, as in the column of a scroll area, all of its parts are in its
//! view, and it builds them all in every frame.
//!
//! **What it costs.** A frame costs what is in view. A change of the parts, or of the width, reads
//! each of them once ([`FlowParts`]).
//!
//! **Heights.** A part that was built has its measured height, kept by its key for as long as the
//! host has the part; any other counts its estimate ([`FlowParts::height`]). A frame builds parts
//! until its view is full by their real heights, so it is whole however poor the estimates are. Only
//! the bar goes by them: its thumb changes a little while a person goes through parts that were not
//! shown yet. At another width a height that was measured is an estimate until the part shows again.
//! A part that says or turns out to have no height is not built again until the revision or the width
//! changes, and then goes by what it says. A frame builds about as many parts as its view has pixels
//! at the most, besides the one that is held and those past an edge; one that would build more, since
//! they turn out to have next to no height, goes on in the next.
//!
//! **What is in view stays where it is.** When parts come, go or change height above it, the first
//! part in view that is still there keeps its place, in the same frame. At another width a part
//! that is cut at the top of the view keeps the share of it that is above. Whoever goes to the end,
//! by the key, by dragging the thumb there or with [`FlowState::scroll_to_end`], comes to the end of
//! the last part. A flow does not stay there by itself when parts come, nor at the start when they come
//! in above; a program that wants the end says so ([`Flow::follows_end`]), and one that wants the start
//! asks [`FlowState::is_at_start`].
//!
//! **What is built besides** what is in view: the part that the host holds ([`Flow::holds`]), where
//! the keyboard is, wherever it was scrolled to; and so much past each edge as the host asks for
//! ([`Flow::overscan`]), none by itself.
//!
//! **Tab.** It stops at the controls of the parts that are not built too, in the order of the parts,
//! when the host says which have some ([`FlowParts::stop`], [`FlowParts::focus`]): the control has
//! the focus, and its part is in view, in the frame after the key, and a second key goes on from
//! there. Like a scroll area, a flow brings into view the control that the keyboard comes to, and the
//! text field that a person writes in.
//!
//! **A part may be left for later.** When the host gives no element for one, its place stays empty,
//! as high as it is taken to be, and Tab still finds it. So a host can spread over several frames
//! what is too much for one; it asks for the next frame itself.
//!
//! **Groups.** Some parts may belong to one element for assistive technology, such as a tab panel or
//! one answer of several paragraphs. The host says which ([`FlowParts::groups`]) and gives that
//! element ([`FlowParts::group`]); the flow puts the parts that it builds in it.
//!
//! An idle flow schedules no frame: nothing animates and no timer runs.
mod body;
mod fill;
mod follow;
mod groups;
mod gutter;
mod marks;
mod part_ids;
mod state;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bar;
#[cfg(test)]
mod tests_end;
#[cfg(test)]
mod tests_fill;
#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_groups;
#[cfg(test)]
mod tests_limits;
#[cfg(test)]
mod tests_part_ids;
#[cfg(test)]
mod tests_place;
#[cfg(test)]
mod tests_tab;

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, Styled, Window, div,
};

pub use part_ids::{PartIds, part_ids};
pub use state::FlowState;

use crate::focus::ControlFocus;
use crate::list::row_keys;
use crate::metrics;
use crate::scroll::frame::Frame;
use crate::scrollbar::ScrollTarget;

/// A part's stable key: a number that stays with the part's data while parts are added, removed or
/// moved, no part having that of another. It keeps the part's height and the state of its elements,
/// whose ids need to differ only inside the part. Keys are the host's own numbers, as those of a
/// list are ([`crate::RowKey`]).
pub type PartKey = u64;

/// A group of parts ([`FlowParts::groups`]): a number that stays with it, no group of the flow having
/// that of another. A part may have the same one.
pub type GroupKey = u64;

/// The part that a flow asks for ([`FlowParts::render`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct FlowPart {
    /// The part's index.
    pub index: usize,
    /// The part's key.
    pub key: PartKey,
    /// It fills the view. The others are the one that the host holds, when it is out of view, and
    /// those past an edge of the view.
    pub in_view: bool,
}

/// The way the keyboard goes through the controls of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabWay {
    /// To the next one, as Tab does.
    Forward,
    /// To the previous one, as Shift+Tab does.
    Backward,
}

/// A flow's parts, from the host's own data.
///
/// The methods but [`FlowParts::render`] and [`FlowParts::focus`] may run while the flow's state is
/// borrowed: they must not call the [`FlowState`]. What a frame asks is bounded by the parts it
/// builds. A change of [`FlowParts::revision`], or of the width, costs one pass over the parts, with
/// one `key` each and one `height` for each that was never built, besides what
/// [`FlowParts::indices_of`] reads.
///
/// The parts are the same from the beginning of a frame to its end: what `render` would add or take
/// away is for the next one.
pub trait FlowParts {
    /// The number of parts.
    fn count(&self) -> usize;
    /// The key of part `index` ([`PartKey`]).
    fn key(&self, index: usize) -> PartKey;
    /// About how high part `index` is in a flow this wide, both in CSS pixels, the space around it
    /// included. It is asked for every part that was not built yet, so it is to come from numbers
    /// that are at hand, such as the length of a text, and not from making its content. Only a part
    /// that has no height is to say zero: it is not built.
    fn height(&self, index: usize, width: f32) -> f32;
    /// The element of a part, which is as wide as the flow, with the space around it that parts
    /// have; or none to leave the part for a later frame. It is asked for once in a frame for each
    /// part that the frame builds. The first one asked for is the one that the view goes to or
    /// stays at, and is not to be left for later when it has the keyboard; then come those below
    /// it, those above it, the one that is held, and at last those past an edge. Past an edge the
    /// first one that is left for later ends the asking.
    fn render(&self, part: &FlowPart, window: &mut Window, cx: &mut App) -> Option<AnyElement>;
    /// A number that changes whenever parts are added, removed or moved, or an estimate changes. A
    /// part that is in view may change its height without that, but one that had no height and gets
    /// one, as a message that begins empty, needs a new number: it is not built until then. With the
    /// default, the flow notices only that there are more parts or fewer: a program whose parts change
    /// otherwise says so here.
    fn revision(&self) -> u64 {
        0
    }
    /// Where each of `parts` (a key, no key twice, and the index it had before the revision
    /// changed) is now, in their order; none for one that went. The default looks at each one's
    /// previous index, then reads the keys once, until it has found them all. Called at most once
    /// per change of the revision, with the parts of a view, and once when the keyboard comes to
    /// parts that are not built or the program goes to one by its key ([`FlowState::scroll_to_key`]). For
    /// that one the index is 0, and says nothing.
    fn indices_of(&self, parts: &[(PartKey, usize)]) -> Vec<Option<usize>> {
        let count = self.count();
        let at_once = |key, was| (was < count && self.key(was) == key).then_some(was);
        row_keys::find_rows(parts, at_once, (0..count).map(|index| self.key(index)))
    }
    /// The first of the parts `among` that has a control at which Tab stops, or the last of them when
    /// the way is [`TabWay::Backward`]. None by default, which leaves the controls of parts that are
    /// not built out of Tab's way. A part without a height is to have none.
    ///
    /// It is asked in every frame for each run of parts that are left out, and such a run may have
    /// nearly all of them. So it is to come from an index of the parts that have a control, such as a
    /// sorted list, and not from going through the parts.
    fn stop(&self, _among: Range<usize>, _way: TabWay) -> Option<usize> {
        None
    }
    /// The focus of the control in part `index` that the keyboard comes to, going this way: its
    /// first one, or its last one when it goes backward. The part is built in the frame under way.
    /// Every part that [`FlowParts::stop`] names is to have one: without it, Tab passes over the
    /// controls of all the parts that are left out there.
    fn focus(
        &self,
        _index: usize,
        _way: TabWay,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<FocusHandle> {
        None
    }
    /// The groups that part `index` is in, from the outermost in: each by a number that no other
    /// group of the flow has. The parts of one are all one after the other. In none by default.
    /// Asked for once in a frame for each part that the frame builds.
    fn groups(&self, _index: usize) -> Vec<GroupKey> {
        Vec::new()
    }
    /// The element of a group, with an id, its role and its name, and nothing in it. The flow puts
    /// in it the parts of the group that the frame built, and gives it their place; it is to take no
    /// room of its own. Asked for once in a frame that builds one of its parts.
    fn group(&self, group: GroupKey, _window: &mut Window, _cx: &mut App) -> Stateful<Div> {
        div().id(ElementId::Integer(group))
    }
}

/// A long column that builds what is in view; build it with [`flow`].
#[derive(IntoElement)]
pub struct Flow {
    frame: Frame,
    state: FlowState,
    parts: Rc<dyn FlowParts>,
    held: Option<usize>,
    overscan: f32,
    news: Option<u64>,
    goes_on: Option<follow::GoesOn>,
}

/// The flow `id` of `parts`, with its `state`, in the whole of the place it is in, with the bar of a
/// scroll area. In something that has no height of its own it is as high as its parts, up to the most
/// that is allowed there; without such a limit it builds them all in every frame.
///
/// **A content that grows** may be in a [`crate::scroll_area`] while it is small, and in a flow after
/// that. What the framework keeps by the ids of a frame, such as a menu that is open in it, stays
/// there from the one to the other when three things are so: both have the same `id`; what the scroll
/// area holds has the ids of a part around it ([`part_ids`]), inside those of its groups, and no other
/// between; and one component draws the one or the other by its [`RenderOnce::render`], since the type
/// of each component is in those ids too. How far the content itself is scrolled is not carried over.
pub fn flow(id: impl Into<SharedString>, state: &FlowState, parts: Rc<dyn FlowParts>) -> Flow {
    Flow {
        frame: Frame::new(id.into()),
        state: state.clone(),
        parts,
        held: None,
        overscan: 0.0,
        news: None,
        goes_on: None,
    }
}

impl Flow {
    /// Gutter width and visible thumb width in CSS pixels ([`crate::ScrollArea::gutter`]).
    pub fn gutter(mut self, gutter: f32, thumb: f32) -> Self {
        self.frame.gutter = gutter;
        self.frame.thumb = thumb;
        self
    }
    /// No gutter and no bar until a frame finds that the parts are higher than the view, and asks for
    /// another one with both. The gutter goes again when the parts fit and are lower than they were as
    /// it came, or their place is another: that they fit beside the bar does not say that they fit
    /// without it. Parts that get lower in the very frame that brings it leave it there until one of
    /// the two happens, or until a frame without this.
    pub fn auto_gutter(mut self) -> Self {
        self.frame.auto = true;
        self
    }
    /// Makes the flow a tab stop that scrolls by keyboard, exposed with `role` and `label`
    /// ([`crate::ScrollArea::keyboard`]).
    pub fn keyboard(
        mut self,
        focus: impl Into<ControlFocus>,
        role: Role,
        label: impl Into<SharedString>,
    ) -> Self {
        self.frame.keyboard = Some((focus.into(), role, label.into()));
        self
    }
    /// The part that is built in every frame, also out of view, or none. A program names the one in
    /// which something has the keyboard focus, which the flow does not find by itself: a control that
    /// is scrolled away otherwise loses it and hears no key. [`crate::focus::focused`] tells which
    /// control has it.
    pub fn holds(mut self, index: Option<usize>) -> Self {
        self.held = index;
        self
    }
    /// Builds parts past each edge of the view too, for so many CSS pixels: for something that goes
    /// by the elements of the frame and reads on past the edge, as assistive technology does.
    pub fn overscan(mut self, pixels: f32) -> Self {
        self.overscan = pixels;
        self
    }
    /// Stays at the end while parts come there or the last one grows, as a conversation does, from when
    /// the person or the program comes to the end. The first thing that the person does in the flow ends
    /// that: a scroll upwards, a key for something in it, a press in it. From then on nothing in view
    /// moves, whatever comes above or below, and a control over the last lines goes back to the end
    /// ([`crate::Labels::to_the_end`]). Its automation id is that of the flow with `-to-end` after it.
    ///
    /// `news` is a number that is another one whenever something came at the end, such as how many
    /// letters came so far. The control says when it changed since the end was in view
    /// ([`crate::Labels::new_below`]).
    pub fn follows_end(mut self, news: u64) -> Self {
        self.news = Some(news);
        self
    }
    /// The last part is not the end: the program has more after it that it does not give yet, such as
    /// the latest messages while a person reads old ones. It is for a flow that [`Flow::follows_end`], and
    /// without that it changes nothing. The flow stays nowhere then. Its control is there at the end of its
    /// parts too, is called `name`, and calls `press` where it scrolls otherwise: the program gives the
    /// rest, and goes to the end of it. The focus goes from the control to the flow, as after any press of
    /// it by a key. The keys go to the end of what is there. In the first frame without this the flow is as
    /// one that was not drawn yet: it stays at its end when that is in view.
    pub fn goes_on(
        mut self,
        name: impl Into<SharedString>,
        press: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.goes_on = Some((name.into(), Rc::new(press)));
        self
    }
}

impl RenderOnce for Flow {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        marks::arrive(&self.state, self.parts.as_ref(), window, cx);
        let (has_end, goes_on) = (self.news.is_some(), self.goes_on.is_some());
        self.state.follow(has_end, goes_on, cx);
        let end = self.news.map(|news| {
            let keyboard = self.frame.keyboard.as_ref();
            follow::End {
                id: self.frame.id.clone(),
                news,
                goes_on: self.goes_on.take(),
                own: keyboard.map(|(own, ..)| own.handle().clone()),
            }
        });
        let own = self.state.0.borrow().marks.own(window);
        let own = own.map(|own| div().absolute().track_focus(&own));
        let target: Rc<dyn ScrollTarget> = Rc::new(self.state.clone());
        let bar = self.frame.auto.then(|| {
            let has = self.state.has_bar();
            self.frame.bars = Some((has, false));
            metrics(window, cx).px(if has { self.frame.gutter } else { 0.0 })
        });
        if bar.is_none() {
            self.state.forget_bar();
        }
        let body = body::FlowBody {
            state: self.state,
            parts: self.parts,
            held: self.held,
            overscan: f64::from(self.overscan.max(0.0)),
            bar,
            end,
            view: window.current_view(),
        };
        self.frame.around(target, window, cx, |base, _| {
            let filled = base.overflow_hidden().child(body).children(own);
            filled.into_any_element()
        })
    }
}
