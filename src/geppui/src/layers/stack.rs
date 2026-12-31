//! The order of one window's layers, from back to front, and the layers that opened in others.
use gpui::{Bounds, Pixels, Point, SharedString};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_nested;

/// How high a layer is, by what it is for. A higher band is above a lower one, whichever opened
/// first. The library's own are spaced, so that a program can put its bands between or above them.
/// The band of a layer that stands in another one has no say: it goes where that one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Band(u8);

impl Band {
    /// What the window tells by itself: a toast.
    pub const NOTICE: Self = Self::new(10);
    /// Popovers and menus.
    pub const MENU: Self = Self::new(20);
    /// Dialogs, and the message under a field.
    pub const DIALOG: Self = Self::new(30);
    /// The open list of a control, such as a select's.
    pub const LIST: Self = Self::new(40);

    /// A question that nothing else may cover ([`crate::question`](mod@crate::question)). It is no
    /// program's to take.
    pub(crate) const GUARD: Self = Self(200);

    /// The band at `height`, at most 199: only a [`crate::question`](mod@crate::question) is above
    /// that.
    pub const fn new(height: u8) -> Self {
        if height < Self::GUARD.0 {
            Self(height)
        } else {
            Self(Self::GUARD.0 - 1)
        }
    }
}

/// How often the framework prepares what waits for the rest of the window: first the layers that
/// stand in the window itself, then those that stand in them, and so on. It fails on one more.
const ROUNDS: u8 = 10;

/// The bits of a priority that order the layers opened in one of the window's own.
const NESTED: usize = 0xff;

/// The framework's priority of a layer of the window's own: the band, then the order inside it. The
/// last 8 bits are 0; the layers opened in it have them. It fits in 32 bits.
fn priority(band: Band, order: u16) -> usize {
    (usize::from(band.0) << 24) | (usize::from(order) << 8)
}

/// What a layer says of itself each time it is drawn.
pub(super) struct Says<H, F> {
    /// What it does on Escape.
    pub(super) escape: Option<H>,
    /// What has the focus of an exclusive layer when nothing in it can: its panel.
    pub(super) exclusive: Option<F>,
}

impl<H, F> Default for Says<H, F> {
    fn default() -> Self {
        Self {
            escape: None,
            exclusive: None,
        }
    }
}

/// One open layer.
struct Entry<H, F> {
    key: u64,
    id: SharedString,
    band: Band,
    /// The entries are in this order, and those of one priority in the order of opening.
    priority: usize,
    /// The layer it opened in, which has the smaller key.
    owner: Option<u64>,
    /// How many rounds after its owner's the framework prepares it.
    after: u8,
    /// Its panel, if it has one: the panel's key, and where it is.
    panel: Option<(u64, Bounds<Pixels>)>,
    says: Says<H, F>,
}

/// The open layers of a window, from back to front.
pub(super) struct Stack<H, F> {
    entries: Vec<Entry<H, F>>,
    /// The key of the next layer or panel; none is given twice.
    next: u64,
    /// The layer whose content is being prepared: what opens now opens in it.
    inside: Option<u64>,
}

impl<H, F> Default for Stack<H, F> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            next: 0,
            inside: None,
        }
    }
}

impl<H, F> Stack<H, F> {
    fn entry(&self, key: u64) -> Option<&Entry<H, F>> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    fn entry_mut(&mut self, key: u64) -> Option<&mut Entry<H, F>> {
        self.entries.iter_mut().find(|entry| entry.key == key)
    }

    fn owner(&self, entry: &Entry<H, F>) -> Option<&Entry<H, F>> {
        self.entry(entry.owner?)
    }

    /// A key for a layer or a panel.
    pub(super) fn key(&mut self) -> u64 {
        let key = self.next;
        self.next += 1;
        key
    }

    /// The highest priority that is open from `first` to `last`.
    fn highest(&self, first: usize, last: usize) -> Option<usize> {
        let end = self.entries.partition_point(|it| it.priority <= last);
        let below = end.checked_sub(1).map(|at| self.entries[at].priority);
        below.filter(|below| *below >= first)
    }

    /// Opens a layer and gives its key. Its priority holds until it closes, for a cached view keeps
    /// the one it was painted with.
    ///
    /// - A layer of the window's own is above the others of its band. The order counts from the
    ///   highest open one, so it starts again at 0 when the band has none. 65,536 layers fit, each
    ///   opened while the one before was open.
    /// - A layer opened in `owner` is above all that is open in the window's own layer around the
    ///   two, `owner` with it, and below the next layer of the window's own. 255 fit, counted in
    ///   the same way.
    /// - One of [`Band::GUARD`] is above all others, whichever it opened in.
    ///
    /// The ones after the last place share it, where the framework draws them in the order of the
    /// tree.
    pub(super) fn open(&mut self, id: SharedString, band: Band, owner: Option<u64>) -> u64 {
        let around = owner.filter(|_| band != Band::GUARD);
        let around = around.and_then(|owner| self.entry(owner));
        let priority = match around.map(|owner| owner.priority) {
            Some(owner) => {
                let last = owner | NESTED;
                let below = self.highest(owner, last).unwrap_or(owner);
                (below + 1).min(last)
            }
            None => {
                let (first, last) = (priority(band, 0), priority(band, u16::MAX));
                let below = self.highest(first, last | NESTED);
                below.map_or(first, |below| ((below | NESTED) + 1).min(last))
            }
        };
        let key = self.key();
        let at = self.entries.partition_point(|it| it.priority <= priority);
        self.entries.insert(
            at,
            Entry {
                key,
                id,
                band,
                priority,
                owner,
                after: 1,
                panel: None,
                says: Says::default(),
            },
        );
        key
    }

    /// Whether an open layer is still where a layer of `band` that stands in `owner` is.
    pub(super) fn is_at(&self, key: u64, band: Band, owner: Option<u64>) -> bool {
        self.entry(key)
            .is_some_and(|entry| entry.band == band && entry.owner == owner)
    }

    /// Closes a layer. What it said goes back to the caller, who drops it with the stack free.
    pub(super) fn close(&mut self, key: u64) -> Option<Says<H, F>> {
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        Some(self.entries.remove(at).says)
    }

    /// An open layer is drawn again and says `says`. Gives back what it said before.
    pub(super) fn drawn(&mut self, key: u64, says: Says<H, F>) -> Option<Says<H, F>> {
        let entry = self.entry_mut(key)?;
        entry.after = 1;
        Some(std::mem::replace(&mut entry.says, says))
    }

    /// The framework's priority of an open layer.
    pub(super) fn priority(&self, key: u64) -> usize {
        self.entry(key).map_or(0, |entry| entry.priority)
    }

    /// The round in which the framework prepares a layer. What it prepares later is above for the
    /// pointer, whatever is painted above.
    fn round(&self, entry: &Entry<H, F>) -> u8 {
        let owner = self.owner(entry).map_or(0, |owner| self.round(owner));
        owner.saturating_add(entry.after)
    }

    /// Whether the framework has no round for a layer, which stands in too many others.
    pub(super) fn too_deep(&self, key: u64) -> bool {
        self.entry(key)
            .is_some_and(|entry| self.round(entry) > ROUNDS)
    }

    /// Whether a layer whose turn has come is to wait for the next round, which then is its own: a
    /// layer that is painted below it is prepared later than now.
    pub(super) fn waits(&mut self, key: u64) -> bool {
        let Some(at) = self.entries.iter().position(|entry| entry.key == key) else {
            return false;
        };
        let round = self.round(&self.entries[at]);
        let mut below = self.entries[..at].iter();
        let waits = round < ROUNDS && below.any(|below| self.round(below) > round);
        if waits {
            self.entries[at].after += 1;
        }
        waits
    }

    /// Whether some layer is prepared before one that is painted below it. It should have waited,
    /// but it is in a cached view that was not drawn again.
    pub(super) fn crossed(&self) -> bool {
        let mut latest = 0;
        self.entries.iter().any(|entry| {
            let round = self.round(entry);
            let early = round < latest;
            latest = latest.max(round.min(ROUNDS));
            early
        })
    }

    /// What opens from now on opens in the layer `inside`, or in none. Gives back the one before.
    pub(super) fn enter(&mut self, inside: Option<u64>) -> Option<u64> {
        std::mem::replace(&mut self.inside, inside)
    }

    /// The layer whose content is being prepared.
    pub(super) fn inside(&self) -> Option<u64> {
        self.inside
    }

    /// Says where the panel of a layer is: that of the key `panel` from now on.
    pub(super) fn set_panel(&mut self, key: u64, panel: u64, at: Bounds<Pixels>) {
        if let Some(entry) = self.entry_mut(key) {
            entry.panel = Some((panel, at));
        }
    }

    /// The panel of the key `panel` is gone. The layer has none, unless another took its place.
    pub(super) fn drop_panel(&mut self, key: u64, panel: u64) {
        if let Some(entry) = self.entry_mut(key) {
            entry.panel = entry.panel.filter(|(its, _)| *its != panel);
        }
    }

    /// Whether `position` is in the panel of the layer, or of one that opened in it, at any depth.
    pub(super) fn holds(&self, key: u64, position: Point<Pixels>) -> bool {
        self.entries.iter().any(|entry| {
            let hit = entry.panel.is_some_and(|(_, at)| at.contains(&position));
            hit && self.is_in(entry, key)
        })
    }

    fn is_in(&self, entry: &Entry<H, F>, key: u64) -> bool {
        entry.key == key
            || self
                .owner(entry)
                .is_some_and(|owner| self.is_in(owner, key))
    }

    /// Whether the layer `key` is the guard, or opened in it at any depth.
    pub(super) fn is_guarded(&self, key: u64) -> bool {
        self.entry(key).is_some_and(|entry| {
            let owner = || entry.owner.is_some_and(|owner| self.is_guarded(owner));
            entry.band == Band::GUARD || owner()
        })
    }

    /// Whether the guard is open and the layer `key`, or what stands in none, is behind it.
    pub(super) fn is_behind_guard(&self, key: Option<u64>) -> bool {
        let mut open = self.entries.iter();
        open.any(|entry| entry.band == Band::GUARD) && !key.is_some_and(|key| self.is_guarded(key))
    }

    /// What the innermost exclusive layer said.
    pub(super) fn exclusive(&self) -> Option<&F> {
        self.keyboard().map(|(_, panel)| panel)
    }

    /// The name of the innermost exclusive layer, which has the keyboard, and what it said.
    pub(super) fn keyboard(&self) -> Option<(&SharedString, &F)> {
        let mut inwards = self.entries.iter().rev();
        inwards.find_map(|entry| Some((&entry.id, entry.says.exclusive.as_ref()?)))
    }

    /// What the innermost layer that hears Escape does then, if it does anything. An exclusive
    /// layer hears it also when it does nothing, so that no layer behind it does.
    pub(super) fn escape(&self) -> Option<Option<&H>> {
        let mut inwards = self.entries.iter().rev();
        let hears = |it: &&Entry<H, F>| it.says.escape.is_some() || it.says.exclusive.is_some();
        inwards.find(hears).map(|entry| entry.says.escape.as_ref())
    }

    /// The open layers, from back to front.
    pub(super) fn layers(&self) -> impl DoubleEndedIterator<Item = (&SharedString, Band)> {
        self.entries.iter().map(|entry| (&entry.id, entry.band))
    }
}
