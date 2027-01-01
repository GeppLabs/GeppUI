//! What stands between the title and the buttons of a question: how the person scrolls it, and how
//! much was in view of what they are to see before the answer that gives something.
use gpui::{
    Action, App, Bounds, Entity, InteractiveElement, Pixels, ScrollHandle, Window, point, px,
};

use super::asked::Asked;
use crate::keymap::controls::scroll_area as scroll_keys;
use crate::scroll::{PAGE, ScrollKey, keyboard_offset};
use crate::seen::Seen;

#[derive(Default)]
pub(super) struct Between {
    pub(super) scroll: ScrollHandle,
    seen: Seen,
    /// The last frame that was shown left out something that was in none before it.
    lacks: bool,
    /// How far it was scrolled in that frame, where what the person is to see stood in it, and the
    /// room that it had.
    shown_at: Pixels,
    shown: Option<[Bounds<Pixels>; 2]>,
}

impl Between {
    /// Whether there is more than the last frame had in view, as the bar of it sees it.
    pub(super) fn overflows(&self) -> bool {
        f32::from(self.scroll.max_offset().y) > 0.5
    }

    /// Whether what the person is to see first was in view, all of it.
    pub(super) fn is_seen(&self) -> bool {
        self.seen.is_all()
    }

    /// Whether the person has to scroll before the answer.
    pub(super) fn lacks(&self) -> bool {
        self.lacks
    }

    /// It says something else now, which nobody saw.
    pub(super) fn forget(&mut self) {
        self.seen.forget();
        self.shown = None;
    }

    /// Whether a frame with what the person is to see first at `place`, in view where `room` is, can
    /// show some of it that was not shown.
    pub(super) fn is_news(&self, place: Bounds<Pixels>, room: Bounds<Pixels>) -> bool {
        !self.is_seen() && self.shown != Some([place, room])
    }

    /// What the person is to see first is shown at `place`, and in view where `room` is. Says
    /// whether this frame showed the last of it.
    pub(super) fn sees(&mut self, place: Bounds<Pixels>, room: Bounds<Pixels>) -> bool {
        self.shown_at = self.scroll.offset().y;
        self.shown = Some([place, room]);
        let is_last = self.seen.sees(place, room);
        self.lacks = !self.seen.is_all();
        is_last
    }

    /// `key` scrolls it, by `step` pixels when it is an arrow. Says whether it can.
    pub(super) fn scrolls(&self, key: ScrollKey, step: f32) -> bool {
        if !self.overflows() {
            return false;
        }
        let (at, most) = (self.scroll.offset(), self.scroll.max_offset());
        let room = self.scroll.bounds().size;
        let (x, y) = keyboard_offset(
            key,
            (at.x.into(), at.y.into()),
            (most.x.into(), most.y.into()),
            (room.width.into(), room.height.into()),
            step,
        );
        self.scroll.set_offset(point(px(x), px(y)));
        if !matches!(key, ScrollKey::Top | ScrollKey::Bottom) {
            self.holds_back();
        }
        true
    }

    /// While there is more to see, one frame goes on for a page at most, however far the wheel was
    /// turned since the last one that was shown: a line that no such frame has was not seen.
    pub(super) fn holds_back(&self) {
        if self.is_seen() {
            return;
        }
        let page = self.scroll.bounds().size.height * PAGE;
        let at = self.scroll.offset();
        let y = at.y.clamp(self.shown_at - page, self.shown_at + page);
        self.scroll.set_offset(point(at.x, y));
    }
}

/// `panel` scrolls what is between its title and its buttons with each key that scrolls and that
/// nothing in it took, wherever the focus is. An arrow moves it by `step` pixels.
pub(super) fn on_keys<E: InteractiveElement>(panel: E, asked: &Entity<Asked>, step: f32) -> E {
    let by = |key: ScrollKey| (asked.clone(), key, step);
    panel
        .on_action(scrolls::<scroll_keys::ScrollUp>(by(ScrollKey::Up)))
        .on_action(scrolls::<scroll_keys::ScrollDown>(by(ScrollKey::Down)))
        .on_action(scrolls::<scroll_keys::PageUp>(by(ScrollKey::PageUp)))
        .on_action(scrolls::<scroll_keys::PageDown>(by(ScrollKey::PageDown)))
        .on_action(scrolls::<scroll_keys::Top>(by(ScrollKey::Top)))
        .on_action(scrolls::<scroll_keys::Bottom>(by(ScrollKey::Bottom)))
}

fn scrolls<A: Action>(
    (asked, key, step): (Entity<Asked>, ScrollKey, f32),
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    let asked = asked.downgrade();
    move |_, window, cx| {
        let _ = asked.update(cx, |asked, cx| asked.scrolls(key, step, window, cx));
    }
}
