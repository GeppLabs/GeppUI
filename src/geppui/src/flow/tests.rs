//! What a frame of a flow builds, where it stands, and what stays when the parts change.
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    Modifiers, ParentElement, Pixels, Point, Render, Role, ScrollDelta, ScrollEvent, Stateful,
    Styled, TestAppContext, Window, div, point, prelude::FluentBuilder, px, relative,
};

use super::{FlowPart, FlowParts, FlowState, GroupKey, PartKey, TabWay, flow};
use crate::list::ScrollTo;
use crate::scrollbar::ScrollTarget;
use crate::testing::{ViewTest, counted};
use crate::{Accessible, AutomationId, button, layers};

/// Parts that say 100px, or what `says` gives, and are as high as `real` gives once they are built.
pub(super) struct Parts {
    pub keys: RefCell<Vec<PartKey>>,
    pub says: RefCell<Box<dyn Fn(PartKey) -> f32>>,
    pub real: RefCell<Box<dyn Fn(PartKey) -> f32>>,
    /// So many times as wide as high, whatever `real` gives.
    pub ratio: Cell<Option<f32>>,
    /// Those with two buttons in them.
    pub acts: RefCell<HashSet<PartKey>>,
    /// Those left for a later frame.
    pub later: RefCell<HashSet<PartKey>>,
    /// So many more come as the next one is built.
    pub comes: Cell<usize>,
    /// With the flow's state and its last width: the first part that is asked for at another width is
    /// left for the frame after.
    pub late: RefCell<Option<(FlowState, Pixels)>>,
    /// The groups that each is in.
    pub within: RefCell<Box<dyn Fn(PartKey) -> Vec<GroupKey>>>,
    revision: Cell<u64>,
    /// What each frame asked for, since the last look.
    frames: RefCell<Vec<Vec<FlowPart>>>,
    /// How many heights and keys were asked for, since the last look.
    pub heights: Cell<usize>,
    pub asked_keys: Cell<usize>,
    /// The parts among which a stop of Tab was looked for, since the last look.
    pub looked: RefCell<Vec<Range<usize>>>,
    /// The buttons that were pressed.
    pub clicked: Rc<RefCell<Vec<String>>>,
}

impl Parts {
    pub fn new(count: usize, real: f32) -> Rc<Self> {
        Rc::new(Self {
            keys: RefCell::new((0..count as u64).collect()),
            says: RefCell::new(Box::new(|_| 100.0)),
            real: RefCell::new(Box::new(move |_| real)),
            ratio: Cell::default(),
            acts: RefCell::default(),
            later: RefCell::default(),
            comes: Cell::default(),
            late: RefCell::default(),
            within: RefCell::new(Box::new(|_| Vec::new())),
            revision: Cell::default(),
            frames: RefCell::default(),
            heights: Cell::default(),
            asked_keys: Cell::default(),
            looked: RefCell::default(),
            clicked: Rc::default(),
        })
    }
    /// The parts change, and the next frame hears it.
    pub fn edit(&self, change: impl FnOnce(&mut Vec<PartKey>)) {
        self.edit_silently(change);
        self.revision.update(|revision| revision + 1);
    }
    /// The parts change, and only their number may tell.
    pub fn edit_silently(&self, change: impl FnOnce(&mut Vec<PartKey>)) {
        change(&mut self.keys.borrow_mut());
    }
    pub fn are(&self, real: impl Fn(PartKey) -> f32 + 'static) {
        *self.real.borrow_mut() = Box::new(real);
    }
    pub fn say(&self, says: impl Fn(PartKey) -> f32 + 'static) {
        *self.says.borrow_mut() = Box::new(says);
    }
    /// The indices that each frame asked for since the last look; a frame that asked for none is
    /// left out.
    pub fn take_frames(&self) -> Vec<Vec<usize>> {
        let frames = self.frames.take().into_iter();
        let indices = |frame: Vec<FlowPart>| frame.iter().map(|part| part.index).collect();
        frames
            .map(indices)
            .filter(|f: &Vec<_>| !f.is_empty())
            .collect()
    }
    fn stands(&self, index: usize) -> bool {
        self.acts.borrow().contains(&self.keys.borrow()[index])
    }
}

impl FlowParts for Parts {
    fn count(&self) -> usize {
        self.keys.borrow().len()
    }
    fn key(&self, index: usize) -> PartKey {
        self.asked_keys.update(|asked| asked + 1);
        self.keys.borrow()[index]
    }
    fn height(&self, index: usize, _: f32) -> f32 {
        self.heights.update(|asked| asked + 1);
        self.says.borrow()(self.keys.borrow()[index])
    }
    fn render(&self, part: &FlowPart, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if let Some(frame) = self.frames.borrow_mut().last_mut() {
            frame.push(*part);
        }
        let key = part.key;
        assert_eq!(self.keys.borrow()[part.index], key);
        let comes = self.comes.take() as PartKey;
        if comes > 0 {
            self.edit(|keys| keys.extend(1_000_000..1_000_000 + comes));
        }
        // The same id in every part.
        let own = window.use_keyed_state("own", cx, |_, _| key);
        assert_eq!(*own.read(cx), key, "the state of another part");
        if self.later.borrow().contains(&key) {
            return None;
        }
        if let Some((state, width)) = &mut *self.late.borrow_mut() {
            let now = state.viewport().size.width;
            if std::mem::replace(width, now) != now {
                window.request_animation_frame();
                return None;
            }
        }
        let acts = self.acts.borrow().contains(&key);
        let act = |which: &str| {
            let (id, clicked) = (format!("{which}-{key}"), self.clicked.clone());
            button(id.clone())
                .label(format!("Go {which} {key}"))
                .height(10.0, 5.0)
                .on_click(move |_, _, _| clicked.borrow_mut().push(id.clone()))
        };
        let content = div()
            .automation_id(format!("part-{key}"))
            .map(|own| match self.ratio.get() {
                Some(ratio) => own.w_full().aspect_ratio(ratio),
                None => own.h(px(self.real.borrow()(key))),
            })
            .flex()
            .children(acts.then(|| act("first")))
            .children(acts.then(|| act("last")));
        Some(content.child(format!("Part {key}")).into_any_element())
    }
    fn revision(&self) -> u64 {
        self.revision.get()
    }
    fn stop(&self, mut among: Range<usize>, way: TabWay) -> Option<usize> {
        assert!(among.start <= among.end && among.end <= self.keys.borrow().len());
        self.looked.borrow_mut().push(among.clone());
        let stands = |index: &usize| self.stands(*index);
        match way {
            TabWay::Forward => among.find(stands),
            TabWay::Backward => among.rev().find(stands),
        }
    }
    fn focus(
        &self,
        index: usize,
        way: TabWay,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        let which = match way {
            TabWay::Forward => "first",
            TabWay::Backward => "last",
        };
        let id = format!("{which}-{}", self.keys.borrow()[index]);
        Some(crate::focus::handle(id, window, cx))
    }
    fn groups(&self, index: usize) -> Vec<GroupKey> {
        self.within.borrow()(self.keys.borrow()[index])
    }
    fn group(&self, group: GroupKey, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div()
            .automation_id(format!("group-{group}"))
            .accessible(Role::Group, format!("Group {group}"))
    }
}

/// A flow 300px wide, where nothing takes from its width, and 200px high, between two buttons.
pub(super) struct Page {
    pub state: FlowState,
    pub parts: Rc<Parts>,
    /// Up to 1 it is that share of the window, which may not be whole pixels of it.
    pub width: f32,
    /// None for a place as high as what is in it, up to `most`.
    pub height: Option<f32>,
    pub most: f32,
    pub held: Option<PartKey>,
    pub overscan: f32,
    /// The program keeps the end in view while it is there.
    pub stays_at_end: bool,
    /// The same of the start.
    pub stays_at_start: bool,
    /// The flow stays at its end by itself, of which the program says this.
    pub news: Option<u64>,
    /// The program has more after the last part, and what it calls the control; how often that was pressed.
    pub goes_on: Option<&'static str>,
    pub pressed: Rc<Cell<usize>>,
    /// The bar has its room whatever the parts need.
    pub keeps_bar: bool,
    /// The program tells of other parts in every draw.
    pub edits: bool,
    pub focus: FocusHandle,
}

impl Page {
    pub fn of(parts: Rc<Parts>, focus: FocusHandle) -> Self {
        Self {
            state: FlowState::new(),
            parts,
            width: 300.0,
            height: Some(200.0),
            most: 200.0,
            held: None,
            overscan: 0.0,
            stays_at_end: false,
            stays_at_start: false,
            news: None,
            goes_on: None,
            pressed: Rc::default(),
            keeps_bar: false,
            edits: false,
            focus,
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.parts.frames.borrow_mut().push(Vec::new());
        if self.stays_at_end && self.state.is_at_end() {
            self.state.scroll_to_end();
        }
        if self.stays_at_start && self.state.is_at_start() {
            self.state.scroll_to_start();
        }
        if self.edits {
            self.parts.edit(|_| {});
        }
        let keys = self.parts.keys.borrow();
        let held = keys.iter().position(|key| Some(*key) == self.held);
        let items = flow("items", &self.state, self.parts.clone())
            .when(!self.keeps_bar, |items| items.auto_gutter())
            .keyboard(&self.focus, Role::ScrollView, "Items")
            .holds(held)
            .overscan(self.overscan)
            .when_some(self.news, |items, news| items.follows_end(news))
            .when_some(self.goes_on, |items, name| {
                let pressed = self.pressed.clone();
                items.goes_on(name, move |_, _| pressed.update(|pressed| pressed + 1))
            });
        let place = match self.width {
            share @ ..=1.0 => div().w(relative(share)),
            width => div().w(px(width)),
        };
        let place = match self.height {
            Some(height) => place.h(px(height)),
            None => place.max_h(px(self.most)).flex().flex_col(),
        };
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                match (e.keystroke.key.as_str(), e.keystroke.modifiers.shift) {
                    ("tab", false) => layers::focus_next(window, cx),
                    ("tab", true) => layers::focus_previous(window, cx),
                    _ => {}
                }
            })
            .size_full()
            .flex()
            .flex_col()
            .child(button("before").label("Before").height(20.0, 5.0))
            .child(place.flex_none().child(items))
            .child(button("after").label("After").height(20.0, 5.0))
    }
}

/// The page of a flow of these parts, whose view is 200px high.
pub(super) fn page(cx: &mut TestAppContext, parts: &Rc<Parts>) -> ViewTest<Page> {
    let parts = parts.clone();
    ViewTest::open(cx, (400.0, 400.0), move |_, cx| {
        Page::of(parts, cx.focus_handle())
    })
}

pub(super) fn wheel(view: &mut ViewTest<Page>, dy: f32) {
    let at = view.bounds("items").center();
    wheel_at(view, at, dy);
}

pub(super) fn wheel_at(view: &mut ViewTest<Page>, at: Point<Pixels>, dy: f32) {
    view.cx().simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
        modifiers: Modifiers::none(),
        ..Default::default()
    });
    view.settle();
}

/// Shows the part of this index, which has its key, at the top of the view.
pub(super) fn go_to(view: &mut ViewTest<Page>, index: usize) {
    state(view).scroll_to(index, ScrollTo::Top);
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(view, index as PartKey), px(0.0));
}

pub(super) fn state(view: &ViewTest<Page>) -> FlowState {
    view.read(|page, _| page.state.clone())
}

/// How far the top of the part of this key is from that of the view.
pub(super) fn top_of(view: &mut ViewTest<Page>, key: PartKey) -> Pixels {
    view.bounds(&format!("part-{key}")).top() - view.bounds("items").top()
}

/// Every part in view is right below the one before it, and the view is full. Those that have no
/// height are not built.
pub(super) fn assert_full(view: &mut ViewTest<Page>) {
    let seen = state(view).visible_range();
    let keys: Vec<_> = view.read(|page, _| page.parts.keys.borrow()[seen].to_vec());
    let first = keys.first().expect("a part is in view");
    let mut end = top_of(view, *first);
    assert!(end <= px(0.01), "{first} begins at {end:?}");
    for key in keys {
        if !view.exists(&format!("part-{key}")) {
            continue;
        }
        assert_eq!(top_of(view, key), end, "part {key}");
        end += view.bounds(&format!("part-{key}")).size.height;
    }
    assert!(end >= px(199.99), "the last one ends at {end:?}");
}

#[gpui::test]
fn the_first_frame_is_full(cx: &mut TestAppContext) {
    // They say 100px and are 10: a view by what they say would have two of them.
    let parts = Parts::new(500, 10.0);
    let mut view = page(cx, &parts);
    let frames = parts.take_frames();
    assert_eq!(frames[0], (0..20).collect::<Vec<_>>());
    assert_full(&mut view);
    assert_eq!(state(&view).visible_range(), 0..20);
}

#[gpui::test]
fn only_the_parts_in_view_are_built(cx: &mut TestAppContext) {
    let mut work = Vec::new();
    for count in [100, 100_000] {
        let parts = Parts::new(count, 30.0);
        let mut view = page(cx, &parts);
        // Until then it is over the button at the top, which is drawn again when it goes.
        view.hover("items");
        parts.take_frames();
        parts.heights.take();
        parts.asked_keys.take();
        parts.looked.take();
        let mut steps = Vec::new();
        for _ in 0..20 {
            wheel(&mut view, -37.0);
            assert_full(&mut view);
            steps.push((parts.take_frames(), parts.heights.take()));
            assert!(parts.asked_keys.take() < 60, "no frame goes through them");
            // What is above the view and what is below it, each by itself.
            let seen = state(&view).visible_range();
            let left_out = [0..seen.start, seen.end..count];
            let left_out = left_out.into_iter().filter(|run| !run.is_empty());
            assert_eq!(parts.looked.take(), left_out.collect::<Vec<_>>());
        }
        work.push(steps);
    }
    for (frames, heights) in &work[0] {
        assert_eq!(frames.len(), 1, "one frame for a turn of the wheel");
        assert!(frames[0].len() <= 8, "{frames:?}");
        assert_eq!(*heights, 0, "estimates are read when the parts change");
    }
    assert_eq!(work[0], work[1], "100,000 parts cost what 100 do");
}

#[gpui::test]
fn what_comes_in_from_above_moves_by_the_wheel_alone(cx: &mut TestAppContext) {
    // The heights of those above are not known: they were jumped over.
    let parts = Parts::new(500, 100.0);
    parts.are(|key| if key % 3 == 0 { 170.0 } else { 25.0 });
    let mut view = page(cx, &parts);
    go_to(&mut view, 300);
    let mut place = px(0.0);
    for _ in 0..4 {
        wheel(&mut view, 45.0);
        place += px(45.0);
        assert_eq!(top_of(&mut view, 300), place);
        assert_full(&mut view);
    }
}

/// What a change does to a view whose first part is 40, with its top 5px above the edge.
fn after(
    cx: &mut TestAppContext,
    change: impl FnOnce(&mut Page),
) -> (ViewTest<Page>, Vec<Vec<usize>>) {
    let parts = Parts::new(500, 30.0);
    let mut view = page(cx, &parts);
    go_to(&mut view, 40);
    wheel(&mut view, -5.0);
    assert_eq!(top_of(&mut view, 40), px(-5.0));
    parts.take_frames();
    view.update(|page, _, cx| {
        change(page);
        cx.notify();
    });
    assert_full(&mut view);
    let frames = parts.take_frames();
    (view, frames)
}

#[gpui::test]
fn what_is_in_view_stays_where_it_is(cx: &mut TestAppContext) {
    // Parts come above it.
    let (mut view, frames) = after(cx, |page| {
        let above = |keys: &mut Vec<_>| drop(keys.splice(0..0, 900..930));
        page.parts.edit(above);
    });
    assert_eq!(top_of(&mut view, 40), px(-5.0));
    assert_eq!(frames.len(), 1, "in the same frame");
    assert_eq!(frames[0], (70..77).collect::<Vec<_>>());
    // Those above it go.
    let (mut view, _) = after(cx, |page| page.parts.edit(|keys| drop(keys.drain(..35))));
    assert_eq!(top_of(&mut view, 40), px(-5.0));
    // It goes itself, and the next one that is there stays.
    let (mut view, _) = after(cx, |page| page.parts.edit(|keys| drop(keys.drain(30..42))));
    assert_eq!(top_of(&mut view, 42), px(55.0));
    // One in view gets higher, itself too: nothing above that moves.
    let (mut view, _) = after(cx, |page| {
        page.parts.are(|key| if key == 40 { 90.0 } else { 30.0 });
    });
    assert_eq!(top_of(&mut view, 40), px(-5.0));
    assert_eq!(top_of(&mut view, 41), px(85.0));
    // None of those in view is left: the view keeps its distance from the start.
    let (view, _) = after(cx, |page| page.parts.edit(|keys| drop(keys.drain(40..60))));
    // Parts 0 to 6 were built, for the first frame.
    assert_eq!(state(&view).scroll_top(), 7.0 * 30.0 + 33.0 * 100.0 + 5.0);
}

#[gpui::test]
fn a_flow_may_begin_further_on(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 100.0);
    let mut view = ViewTest::open(cx, (400.0, 400.0), {
        let parts = parts.clone();
        move |_, cx| Page {
            state: FlowState::scrolled(4_030.0),
            ..Page::of(parts, cx.focus_handle())
        }
    });
    assert_eq!(parts.take_frames()[0], [40, 41, 42]);
    assert_eq!(top_of(&mut view, 40), px(-30.0));
    assert_eq!(state(&view).scroll_top(), 4_030.0);
}

#[gpui::test]
fn a_part_that_is_asked_for_is_shown(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 60.0);
    let mut view = page(cx, &parts);
    let mut shows = |index, to, place: f32| {
        parts.take_frames();
        view.update(|page, _, cx| {
            page.state.scroll_to(index, to);
            cx.notify();
        });
        let key = index.min(499) as u64;
        assert_eq!(top_of(&mut view, key), px(place), "{index} {to:?}");
        assert_full(&mut view);
        assert_eq!(parts.take_frames().len(), 1, "in one frame");
    };
    shows(300, ScrollTo::Nearest, 140.0);
    shows(301, ScrollTo::Nearest, 140.0);
    shows(301, ScrollTo::Nearest, 140.0);
    shows(200, ScrollTo::Nearest, 0.0);
    shows(100, ScrollTo::Center, 70.0);
    shows(300, ScrollTo::Top, 0.0);
    shows(9_000, ScrollTo::Top, 140.0);
}

#[gpui::test]
fn the_held_part_stays_built(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    let mut view = page(cx, &parts);
    view.update(|page, _, cx| {
        page.held = Some(3);
        cx.notify();
    });
    // A part that nobody saw said 100px, and all of its 30px are above the view.
    wheel(&mut view, -3000.0);
    assert_eq!(state(&view).scroll_top(), 2940.0);
    assert_eq!(top_of(&mut view, 3), px(90.0 - 2940.0));
    parts.take_frames();
    wheel(&mut view, -30.0);
    let frames = parts.frames.take();
    let last = frames[0].last().expect("the frame asked for parts");
    assert_eq!((last.index, last.in_view), (3, false));
    assert_eq!(frames[0].iter().filter(|part| part.index == 3).count(), 1);
    // It is asked for once when it is in view too.
    wheel(&mut view, 9000.0);
    let frames = parts.take_frames();
    assert_eq!(
        frames.last().map(Vec::as_slice),
        Some(&[0, 1, 2, 3, 4, 5, 6][..])
    );
}

#[gpui::test]
fn past_the_view_is_asked_for_last(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 50.0);
    let mut view = page(cx, &parts);
    go_to(&mut view, 20);
    parts.frames.take();
    view.update(|page, _, cx| {
        page.overscan = 100.0;
        cx.notify();
    });
    let frame = parts.frames.take().remove(0);
    let asked: Vec<_> = frame.iter().map(|p| (p.index, p.in_view)).collect();
    let seen = (20..24).map(|index| (index, true));
    let past = [24, 25, 19, 18].map(|index| (index, false));
    assert_eq!(asked, seen.chain(past).collect::<Vec<_>>());
    assert_eq!(state(&view).visible_range(), 20..24);
    // One that is left for later ends that side.
    parts.later.borrow_mut().insert(24);
    view.update(|_, _, cx| cx.notify());
    let asked = parts.take_frames().remove(0);
    assert_eq!(asked, [20, 21, 22, 23, 24, 19, 18]);
    assert_eq!(top_of(&mut view, 20), px(0.0));
    // Who wants all of them has them all.
    parts.later.borrow_mut().clear();
    view.update(|page, _, cx| {
        page.overscan = f32::INFINITY;
        cx.notify();
    });
    assert_eq!(parts.take_frames().remove(0).len(), 500);
    assert_eq!(top_of(&mut view, 20), px(0.0));
}

#[gpui::test]
fn a_part_left_for_later_keeps_its_place(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    parts.later.borrow_mut().insert(1);
    let mut view = page(cx, &parts);
    assert_eq!(parts.take_frames()[0], [0, 1, 2, 3, 4], "no more than fit");
    assert!(!view.exists("part-1"));
    assert_eq!(top_of(&mut view, 0), px(0.0));
    assert_eq!(top_of(&mut view, 2), px(130.0), "as high as it says");
    parts.later.borrow_mut().clear();
    view.update(|_, _, cx| cx.notify());
    assert_eq!(top_of(&mut view, 1), px(30.0));
    assert_eq!(top_of(&mut view, 2), px(60.0));
}

#[gpui::test]
fn a_part_that_leaves_costs_the_others_nothing(cx: &mut TestAppContext) {
    let parts = Parts::new(500, 30.0);
    let mut view = page(&mut counted(cx), &parts);
    wheel(&mut view, -15.0);
    let before = view.shaped_lines();
    // Each step has one part more at the end and one less at the start.
    for _ in 0..5 {
        wheel(&mut view, -30.0);
    }
    assert_eq!(view.shaped_lines() - before, 5);
}
