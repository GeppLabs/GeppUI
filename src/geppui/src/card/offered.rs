//! When the buttons of a card take a press: once a person had the time to see what they press.
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Canvas, Div, ElementId, Hitbox, HitboxBehavior, InteractiveElement, ParentElement,
    Pixels, Point, Stateful, Styled, Window, canvas, div, point, px,
};

use crate::appearance;
use crate::keymap::controls::pressable::Activate;
use crate::seen::Seen;
use crate::wait::Wait;

/// How long the title of a question and the buttons of a card are in view before a press is taken, in
/// milliseconds.
const TAKES_AFTER: f64 = 500.0;

/// Less than this of a line is not out of view: what rounding leaves.
const SLACK: Pixels = px(0.5);

/// Whether something is over `own` at a place of it, in the last frame.
fn is_under(own: &Hitbox, at: Point<Pixels>, window: &Window) -> bool {
    let is_in = own.bounds.contains(&at) && own.content_mask.bounds.contains(&at);
    is_in && !own.is_hovered_at(at, window)
}

/// What the frames showed of the line of the title of a question.
#[derive(Default)]
struct Title {
    /// A person had the time to read it. It stays so.
    is_seen: bool,
    /// The time since the whole of it came into view, for as long as it is there.
    whole: Option<Wait>,
    /// The same in the active window. In another one a person may be looking at another program.
    attended: Option<Wait>,
    /// What was in view of it in a place that is lower than the line, while the window was the active one.
    parts: Seen,
    /// The line in the last frame, for what is over it.
    hitbox: Option<Hitbox>,
}

impl Title {
    /// Whether a person had the time to read it, as far as the last frame knows: since `began`, which is one
    /// of its two times.
    fn is_read(&self, began: Option<Wait>, window: &Window, cx: &App) -> bool {
        let clock = appearance(cx).clock;
        let is_over = |wait: Wait| clock.frozen() || wait.is_over(clock.now());
        let is_there = self.parts.is_all() || began.is_some_and(is_over);
        self.is_seen || (is_there && !self.is_covered(window))
    }

    /// Whether it was not seen, and was out of view or under something in the last frame.
    fn lacks(&self, window: &Window) -> bool {
        let is_there = self.parts.is_all() || self.whole.is_some();
        let is_drawn = self.hitbox.is_some();
        is_drawn && !(self.is_seen || (is_there && !self.is_covered(window)))
    }

    /// Whether something was over the beginning of it in the last frame.
    fn is_covered(&self, window: &Window) -> bool {
        self.hitbox.as_ref().is_some_and(|own| {
            let view = own.bounds.intersect(&own.content_mask.bounds);
            let at = point(view.left() + px(1.0), view.center().y);
            is_under(own, at, window)
        })
    }

    /// A frame has the line where `hitbox` is. What was in view for less than its time, or under something,
    /// was not seen. Says whether the person had the time to read it.
    fn sees(&mut self, hitbox: Hitbox, window: &Window, cx: &App) -> bool {
        self.is_seen = self.is_read(self.attended, window, cx);
        if self.is_seen {
            return true;
        }
        if self.is_covered(window) {
            self.parts.forget();
            (self.whole, self.attended) = (None, None);
        }
        let (place, room) = (hitbox.bounds, hitbox.content_mask.bounds);
        // The title begins at the left, and is cut at its other end anyway.
        let has_start = room.left() <= place.left() && place.left() < room.right();
        let is_active = window.is_window_active();
        if has_start && is_active && room.size.height + SLACK < place.size.height {
            self.parts.sees(place, room);
        }
        let is_within =
            room.top() <= place.top() + SLACK && place.bottom() <= room.bottom() + SLACK;
        let is_whole = has_start && is_within;
        let begins = || Wait::new(appearance(cx).clock.now(), TAKES_AFTER);
        self.whole = is_whole.then(|| self.whole.unwrap_or_else(begins));
        let is_attended = is_whole && is_active;
        self.attended = is_attended.then(|| self.attended.unwrap_or_else(begins));
        self.hitbox = Some(hitbox);
        false
    }
}

/// What the frames showed of a card.
#[derive(Default)]
struct Shown {
    /// None for a card that asks nothing.
    title: Option<Title>,
    /// Where the line of the buttons is, in view, and the time since it came there.
    line: Option<(Bounds<Pixels>, Wait)>,
    /// That line in the last frame, for the pointer.
    hitbox: Option<Hitbox>,
}

impl Shown {
    /// Whether the buttons are to look turned off, by the last frame.
    fn lacks(&self, window: &Window) -> bool {
        let title = self.title.as_ref();
        title.is_some_and(|title| title.lacks(window))
    }

    /// A frame has the line of the buttons where `hitbox` is. The time begins again when it is somewhere
    /// else, and when something was over it under the pointer until now: a person may be about to press
    /// that.
    fn line(&mut self, hitbox: Hitbox, now: f64, window: &Window) {
        let (at, last) = (window.mouse_position(), self.hitbox.take());
        let was_covered = last.is_some_and(|own| is_under(&own, at, window));
        let (place, room) = (hitbox.bounds, hitbox.content_mask.bounds);
        let before = self.line.filter(|(was, _)| *was == place && !was_covered);
        let is_seen = place.intersects(&room);
        self.line = is_seen.then(|| before.unwrap_or((place, Wait::new(now, TAKES_AFTER))));
        self.hitbox = Some(hitbox);
    }

    /// Whether the time of the title and that of the buttons are over. They run side by side.
    fn takes_a_press(&self, window: &Window, cx: &App) -> bool {
        let clock = appearance(cx).clock;
        let is_over = |(_, wait): (_, Wait)| wait.is_over(clock.now());
        let title = self.title.as_ref();
        let is_read = title.is_none_or(|title| title.is_read(title.whole, window, cx));
        is_read && (clock.frozen() || self.line.is_some_and(is_over))
    }
}

/// The line of the buttons of a card, from frame to frame. For another question it is another one: what
/// was pressed down is not in it.
pub(super) struct Offered {
    id: ElementId,
    shown: Rc<RefCell<Shown>>,
    /// The buttons look turned off in this frame.
    lacks: bool,
}

impl Offered {
    /// That of the card `id`, which `asks` the question of this number or none.
    pub(super) fn of(id: &str, asks: Option<u64>, window: &mut Window, cx: &mut App) -> Self {
        let of_question = |part: &str| ElementId::Name(format!("{id}::{part}::{asks:?}").into());
        let shown = window.use_keyed_state(of_question("shown"), cx, |_, _| {
            let title = asks.map(|_| Title::default());
            Rc::new(RefCell::new(Shown {
                title,
                ..Shown::default()
            }))
        });
        let shown = Rc::clone(shown.read(cx));
        let lacks = shown.borrow().lacks(window);
        Self {
            id: of_question("buttons"),
            shown,
            lacks,
        }
    }

    /// Whether the title of the question was not seen, and is out of view or under something, as far as the
    /// last frame knows. The first one has no last one, and another follows it where that is so.
    pub(super) fn lacks(&self) -> bool {
        self.lacks
    }

    /// Fills the line of the title of a question and looks how much of it is in view.
    pub(super) fn sees_title(&self) -> Canvas<()> {
        let (shown, lacks) = (self.shown.clone(), self.lacks);
        let looks = move |place, window: &mut Window, cx: &mut App| {
            let hitbox = window.insert_hitbox(place, HitboxBehavior::Normal);
            let is_seen = |title: &mut Title| title.sees(hitbox, window, cx);
            if shown.borrow_mut().title.as_mut().is_none_or(is_seen) {
                return;
            }
            // What is over the line is known once the frame is whole. Nothing else tells of a cover that
            // comes or goes.
            let view = window.current_view();
            window.on_next_frame(move |window, cx| {
                if shown.borrow().lacks(window) != lacks {
                    cx.notify(view);
                }
            });
        };
        canvas(looks, |_, (), _, _| {}).absolute().inset_0()
    }

    /// The line that the buttons are to go in.
    pub(super) fn line(self) -> Stateful<Div> {
        let (of_press, of_key) = (self.shown.clone(), self.shown.clone());
        let looks = move |place, window: &mut Window, cx: &mut App| {
            let hitbox = window.insert_hitbox(place, HitboxBehavior::Normal);
            let now = appearance(cx).clock.now();
            self.shown.borrow_mut().line(hitbox, now, window);
        };
        div()
            .id(self.id)
            .relative()
            .child(canvas(looks, |_, (), _, _| {}).absolute().inset_0())
            // Before the button hears of it. A press of assistive technology is one of the pointer, and the
            // second one of a double click was meant for what was there before.
            .capture_any_mouse_down(move |event, window, cx| {
                if event.click_count > 1 || !of_press.borrow().takes_a_press(window, cx) {
                    cx.stop_propagation();
                }
            })
            .capture_action::<Activate>(move |_, window, cx| {
                if !of_key.borrow().takes_a_press(window, cx) {
                    cx.stop_propagation();
                }
            })
    }
}
