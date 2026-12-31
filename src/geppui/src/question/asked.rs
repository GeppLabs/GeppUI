//! What a question knows from frame to frame, and the one door to the answer that gives something.
//!
//! A press, a key and a click of assistive technology all come through [`Asked::begins`], which
//! says whether the answer may follow and starts the wait again. [`Asked::takes`] asks it, once.
//! Whatever answers, by [`Asked::gives`], is one answer until the question is shown again.
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Bounds, Context, Empty, Entity, FocusHandle, KeyUpEvent, Keystroke,
    MouseButton, Pixels, SharedString, Subscription, Task, WeakEntity, Window,
};

use super::Handler;
use super::between::Between;
use super::frames::Frames;
use super::keys;
use crate::appearance;
use crate::scroll::ScrollKey;
use crate::wait::Wait;

/// How long the answer that gives something waits, in milliseconds.
const LASTS: f64 = 1000.0;

/// The key that is down, as far as the question knows.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    Nothing,
    Key(SharedString),
    /// The question came by a key, which may still be down.
    Unknown,
}

/// The state of a question while it is drawn.
pub(super) struct Asked {
    pub(super) panel: FocusHandle,
    pub(super) between: Between,
    pub(super) frames: Frames,
    /// The tooltip that shows nothing ([`super::hush`]).
    pub(super) nothing: AnyView,
    /// What the answer that gives nothing does.
    pub(super) refuse: Handler,
    /// It has been drawn. One that waits for another question has not.
    is_placed: bool,
    /// The person gave an answer since it was last shown.
    answered: bool,
    /// What there is to wait for, once a drawing that is shown has begun it.
    wait: Option<Wait>,
    /// The window was the active one when it was last looked at.
    is_active: bool,
    /// The press or the key that is being heard began with the wait over.
    allowed: bool,
    /// The answer could be given at some time.
    was_open: bool,
    /// The number of what the person chose, in the last frame, and what the question said there:
    /// its title and its description.
    revision: Option<u64>,
    words: [SharedString; 2],
    /// It looks as if it could, in the last frame.
    looks_open: bool,
    /// Where the button of the answer stands.
    place: Option<Bounds<Pixels>>,
    held: Held,
    /// The key that is down was so before the question came.
    is_older: bool,
    /// The buttons of the pointer that went down since the question came: whether any did, and which
    /// are down.
    was_pressed: bool,
    pressed: Vec<MouseButton>,
    /// What waits for the end of the wait. It ends with the question.
    timer: Option<Task<()>>,
    /// It asked for the drawing that comes, and for the one that goes on.
    timer_asks: bool,
    is_timers: bool,
    /// No timer waits before the person does something.
    rests: bool,
    _hears: [Subscription; 2],
}

/// What a frame shows of the state.
pub(super) struct Look {
    /// The answer that gives something can be given.
    pub(super) is_open: bool,
    /// It could at some time.
    pub(super) was_open: bool,
    /// It cannot before the person has scrolled.
    pub(super) lacks: bool,
}

impl Asked {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (own, handle) = (cx.weak_entity(), window.window_handle());
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle {
                return;
            }
            if let Some(asked) = own.upgrade() {
                keys::hears(&asked, event, window, cx);
            }
        });
        let turned_to = cx.observe_window_activation(window, |asked, window, cx| {
            asked.held = Held::Nothing;
            asked.pressed.clear();
            asked.restart(window, cx);
        });
        Self {
            panel: cx.focus_handle(),
            between: Between::default(),
            frames: Frames::default(),
            nothing: cx.new(|_| Empty).into(),
            refuse: std::rc::Rc::new(|_, _| {}),
            is_placed: false,
            answered: false,
            wait: None,
            is_active: window.is_window_active(),
            allowed: false,
            was_open: false,
            revision: None,
            words: Default::default(),
            looks_open: false,
            place: None,
            held: Held::Nothing,
            is_older: false,
            was_pressed: false,
            pressed: Vec::new(),
            timer: None,
            timer_asks: false,
            is_timers: false,
            rests: false,
            _hears: [keys, turned_to],
        }
    }

    /// The question is drawn in this frame. The focus is in it from the first one on: on `safe`, and
    /// back there when something took it away. `revision` is the number of what the person chose,
    /// and `words` what the question says: with others nobody has seen it.
    pub(super) fn drawn(
        asked: &Entity<Self>,
        safe: &FocusHandle,
        revision: u64,
        words: [SharedString; 2],
        window: &mut Window,
        cx: &mut App,
    ) -> Look {
        let is_first = !asked.read(cx).is_placed;
        let panel = asked.read(cx).panel.clone();
        let is_away = !panel.contains_focused(window, cx) && !window.has_active_prompt();
        if is_away {
            window.focus(safe, cx);
        }
        let by_key = window.last_input_was_keyboard();
        asked.update(cx, |asked, cx| {
            let is_shown = asked.frames.is_drawn();
            asked.is_timers = is_shown && std::mem::take(&mut asked.timer_asks);
            asked.answered &= !is_shown;
            asked.is_active = window.is_window_active();
            if is_first {
                asked.is_placed = true;
                asked.held = if by_key { Held::Unknown } else { Held::Nothing };
            }
            let mut is_other = asked.revision.replace(revision) != Some(revision);
            if asked.words != words {
                asked.words = words;
                asked.between.forget();
                is_other = true;
            }
            if is_first || is_away || is_other {
                asked.again();
            }
            if is_shown {
                asked.counts(window, cx);
            }
            asked.look(window, cx)
        })
    }

    /// How the question looks in the drawing that goes on. Only one that is shown offers the answer.
    fn look(&mut self, window: &Window, cx: &mut Context<Self>) -> Look {
        let is_open = self.is_open(cx);
        if self.frames.is_shown() {
            if is_open {
                self.frames.offer(window, cx);
            }
        } else if self.wait.is_none() || (is_open && !self.frames.offers()) {
            self.frames.ask(window, cx);
        }
        // A press that may be the answer keeps the look that it began with.
        self.looks_open = (is_open && self.frames.offers()) || self.allowed;
        self.was_open |= self.looks_open;
        Look {
            is_open: self.looks_open,
            was_open: self.was_open,
            lacks: self.between.lacks(),
        }
    }

    /// Whether it was drawn in the last frame of `window`.
    pub(super) fn is_shown(&self, window: &Window) -> bool {
        self.is_placed && self.panel.is_rendered(window)
    }

    /// Whether the answer that gives something can be given: the person has seen what to whom, and
    /// the wait is over.
    fn is_open(&self, cx: &App) -> bool {
        self.between.is_seen() && self.has_waited(cx)
    }

    /// Whether the wait is over, in a window that the person has before them. A clock that a test
    /// build froze does not come to its end.
    fn has_waited(&self, cx: &App) -> bool {
        let is_over = self.wait.is_some_and(|wait| wait.is_over(now(cx)));
        appearance(cx).clock.frozen() || (self.is_active && is_over)
    }

    /// All of the wait is still to come, from the next drawing that is shown.
    fn again(&mut self) {
        self.wait = None;
        self.allowed = false;
        self.frames.take_back();
        // What starts again in each drawing would bring the timer, and that the next one, for ever.
        self.rests |= self.is_timers;
    }

    /// The drawing that goes on is shown: the wait begins with it, unless it has.
    fn counts(&mut self, window: &Window, cx: &mut Context<Self>) {
        let begins = || Wait::new(now(cx), LASTS);
        self.wait.get_or_insert_with(begins);
        self.arm(window, cx);
    }

    /// The person did something, or turned to the window: the wait starts again.
    fn restart(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.is_active = window.is_window_active();
        self.again();
        (self.timer_asks, self.rests) = (false, false);
        self.frames.ask(window, cx);
    }

    /// A press or a key begins. The answer may follow it when it `can_answer`, the person had the
    /// answer before them as one that can be given, and the question had the keyboard. The wait starts
    /// again.
    pub(super) fn begins(&mut self, can_answer: bool, window: &Window, cx: &mut Context<Self>) {
        self.is_active = window.is_window_active();
        let has_keyboard = self.panel.contains_focused(window, cx) && !window.has_active_prompt();
        let is_offered = self.frames.offered() && self.is_open(cx);
        self.restart(window, cx);
        self.allowed = can_answer && has_keyboard && is_offered;
    }

    /// The press or the key is over, whatever it did.
    pub(super) fn ends(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.allowed) {
            cx.notify();
        }
    }

    /// Whether the answer that gives something is taken from the press or the key that is being
    /// heard. It is asked once for each.
    pub(super) fn takes(&mut self, cx: &mut Context<Self>) -> bool {
        let allowed = self.allowed;
        self.ends(cx);
        allowed
    }

    /// Does what an answer `does`: one of them, once, until the question is shown again.
    pub(super) fn gives(
        asked: &WeakEntity<Self>,
        does: &Handler,
        window: &mut Window,
        cx: &mut App,
    ) {
        let is_first = asked.update(cx, |asked, cx| {
            asked.frames.ask(window, cx);
            !std::mem::replace(&mut asked.answered, true)
        });
        if is_first.unwrap_or(false) {
            does(window, cx);
        }
    }

    /// The button of that answer stands at `place`. One that comes under a pointer that is still,
    /// or under a finger, waits again.
    pub(super) fn stands(
        &mut self,
        place: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.place.replace(place);
        if before.is_none_or(|before| before == place) {
            return;
        }
        self.again();
        if self.frames.is_shown() {
            self.counts(window, cx);
        }
        if self.looks_open || !self.frames.is_shown() {
            self.frames.ask(window, cx);
        }
    }

    /// What the person is to see before the answer is drawn at `place`, and in view where `room`
    /// is, if that is shown. The wait counts from the drawing that showed the last of it.
    pub(super) fn sees(
        &mut self,
        place: Bounds<Pixels>,
        room: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.frames.is_shown() {
            if self.between.is_news(place, room) {
                self.frames.ask(window, cx);
            }
            return;
        }
        let lacked = self.between.lacks();
        if self.between.sees(place, room) {
            self.again();
            self.counts(window, cx);
        }
        // What the drawing says was not true any more once it was laid out.
        let opens = !self.looks_open && self.is_open(cx);
        if opens || self.between.lacks() != lacked {
            self.frames.ask(window, cx);
        }
    }

    /// The person scrolls what is between the title and the buttons with `key`. One that was down
    /// before the question came does nothing.
    pub(super) fn scrolls(
        &mut self,
        key: ScrollKey,
        step: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_older && self.between.scrolls(key, step) {
            self.frames.ask(window, cx);
        }
    }

    /// `button` of the pointer goes down. The answer follows the left one alone: a click ends with
    /// that, whichever went down after it.
    pub(super) fn is_pressed(
        &mut self,
        button: MouseButton,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.was_pressed = true;
        // One that is down already went up where nobody heard it.
        self.lets_go(button);
        let is_alone = button == MouseButton::Left && self.pressed.is_empty();
        self.pressed.push(button);
        self.begins(is_alone, window, cx);
    }

    /// `button` of the pointer goes up.
    pub(super) fn lets_go(&mut self, button: MouseButton) {
        self.pressed.retain(|pressed| *pressed != button);
    }

    /// The pointer moves with no button down.
    pub(super) fn lets_all_go(&mut self) {
        self.pressed.clear();
    }

    /// Whether a button of the pointer went down since the question came. One that is down although
    /// none did is of something behind.
    pub(super) fn was_pressed(&self) -> bool {
        self.was_pressed
    }

    /// `key` goes down. Says whether it was down already, held by the person.
    pub(super) fn goes_down(&mut self, key: &Keystroke, cx: &App) -> bool {
        // The system tells of a modifier by itself when it goes up.
        if key.is_modifier_key() {
            return false;
        }
        let repeats = match &self.held {
            Held::Nothing => false,
            Held::Key(held) => *held == key.key,
            Held::Unknown => !self.has_waited(cx),
        };
        self.is_older = repeats && (self.is_older || self.held == Held::Unknown);
        self.held = Held::Key(key.key.clone().into());
        repeats
    }

    /// A key goes up.
    pub(super) fn goes_up(&mut self, event: &KeyUpEvent, _: &mut Context<Self>) {
        let is_other = |held: &SharedString| *held != event.keystroke.key;
        if !matches!(&self.held, Held::Key(held) if is_other(held)) {
            self.held = Held::Nothing;
        }
    }

    /// How much of the wait is left, if there is something to wait for: not in a window behind, and
    /// not while the person has more to see.
    fn waits(&self, cx: &App) -> Option<Duration> {
        let waits = self.is_active && self.between.is_seen() && !self.has_waited(cx);
        let wait = self.wait.filter(|_| waits)?;
        Some(wait.rest(now(cx)))
    }

    /// One timer at a time waits for the end of the wait. It asks for a drawing when the answer can be
    /// given, and waits again for what a new start left.
    fn arm(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.timer.is_some() || self.rests {
            return;
        }
        let Some(mut wait) = self.waits(cx) else {
            return;
        };
        self.timer = Some(cx.spawn_in(window, async move |asked, cx| {
            loop {
                cx.background_executor().timer(wait).await;
                match asked.update_in(cx, |asked, window, cx| asked.wakes(window, cx)) {
                    Ok(Some(rest)) => wait = rest,
                    // It is over, or the question is gone.
                    _ => break,
                }
            }
        }));
    }

    /// The timer came due. Says for how long it is to wait again.
    fn wakes(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Duration> {
        let rest = self.waits(cx);
        if rest.is_none() {
            self.timer = None;
            // Else the drawing that begins the wait is still to come, and brings another timer.
            if self.is_open(cx) {
                self.timer_asks = true;
                self.frames.ask(window, cx);
            }
        }
        rest
    }
}

/// The time of the program's clock, in milliseconds.
fn now(cx: &App) -> f64 {
    appearance(cx).clock.now()
}
