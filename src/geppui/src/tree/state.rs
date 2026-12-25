//! The state a host keeps for one tree: the shown nodes flattened in order with their depth,
//! the unfolded nodes, the last change of the shown rows and the list's state under them.
//!
//! A change asks the host's [`TreeHierarchy`] only about the rows that change, with none of this
//! state borrowed; finding a node by key and moving the rows after it are done in memory, at
//! a cost in proportion to the shown rows.
use std::cell::RefCell;
use std::rc::Rc;

use super::entry::{Entry, narrow};
use super::lost::{Heir, heir};
use super::{TreeHierarchy, TreeRow};
use crate::list::row_keys::{KeySet, find_rows};
use crate::list::{ListState, RowAccessibility, RowHeights, RowKey, RowState, SelectionMode};

/// The most rows to make room for before a host gives them: its number may be wrong, and past
/// this one the rows make room as they come.
const ROOM: usize = 1 << 20;

/// A tree's state: the shown nodes, the unfolded ones and the list's state. Keep one per
/// tree in the owning view (clones share it).
#[derive(Clone)]
pub struct TreeState {
    inner: Rc<RefCell<Inner>>,
    list: ListState,
}

struct Inner {
    shown: Vec<Entry>,
    expanded: KeySet,
    built: bool,
    revision: u64,
    /// The last change of the shown rows: where, how many went and how many came.
    change: Option<(usize, usize, usize)>,
    /// A change that took the cursor to a node, not told to the host yet.
    moved: Option<(RowKey, usize)>,
}

impl TreeState {
    /// A tree with rows `row_height` CSS pixels tall and nothing unfolded.
    pub fn new(row_height: f32) -> Self {
        Self::with(RowHeights::Uniform(row_height))
    }

    /// A tree whose rows are as tall as their content, measured when a frame first builds
    /// them; a row not built yet counts `estimate` CSS pixels, and only the rows measured at
    /// another height are kept ([`RowHeights::Measured`]): for rows mostly of one height,
    /// with a few taller ones (a message under a node), at the cost of uniform rows. A row is
    /// as tall as its element: the content [`super::TreeNodes::render`] gives, or the element
    /// [`super::TreeNodes::wrap_row`] gives.
    pub fn measured(estimate: f32) -> Self {
        Self::with(RowHeights::Measured(estimate))
    }

    /// A second state over the same shown rows and unfolded nodes, with a list of its own
    /// (its scroll position, cursor and selection): for a second copy of a tree drawn beside
    /// the first, which follows every change of the rows at no cost. Change the rows through
    /// either; a cursor that a change moves is told to the tree that listens to its cursor
    /// ([`super::Tree::on_select`]). When the rows are read again and both cursors lose their
    /// nodes, only the one of the state that reads them goes to the nearest node above: the
    /// other's goes to the row that now has its index.
    pub fn sharing_rows(&self) -> Self {
        let s = self.list.0.borrow();
        let heights = s.mode;
        drop(s);
        Self {
            inner: self.inner.clone(),
            list: ListState::new(heights, SelectionMode::Single),
        }
    }

    fn with(heights: RowHeights) -> Self {
        Self {
            inner: Rc::new(RefCell::new(Inner {
                shown: Vec::new(),
                expanded: KeySet::default(),
                built: false,
                revision: 0,
                change: None,
                moved: None,
            })),
            list: ListState::new(heights, SelectionMode::Single),
        }
    }

    /// The list under the tree: its cursor, selection and shown rows.
    pub fn list(&self) -> &ListState {
        &self.list
    }

    /// The number of shown nodes.
    pub fn shown(&self) -> usize {
        self.inner.borrow().shown.len()
    }

    /// The key and depth of shown row `index`.
    pub fn row(&self, index: usize) -> Option<(RowKey, usize)> {
        self.inner
            .borrow()
            .shown
            .get(index)
            .map(|e| (e.key, e.depth as usize))
    }

    /// Whether `node` is unfolded.
    pub fn is_expanded(&self, node: RowKey) -> bool {
        self.inner.borrow().expanded.contains(&node)
    }

    /// The shown row of `node`, if it is shown. It looks first where the node most likely is
    /// (the cursor's row, the rows the last frame built, those around them, then outwards from
    /// the last change, near which the next one of several is): it reads shown keys, never the
    /// host, at a cost in proportion to the shown rows when the node is far from all of them or
    /// not shown.
    pub fn index_of(&self, node: RowKey) -> Option<usize> {
        /// The rows looked at on each side of the view: a node's parent is mostly there.
        const AROUND: usize = 1024;
        let (cursor, rendered) = (self.list.cursor(), self.list.rendered_range());
        let s = self.inner.borrow();
        let len = s.shown.len();
        let at = |i: &usize| s.shown.get(*i).is_some_and(|e| e.key == node);
        let start = rendered.start.min(len);
        let end = rendered.end.clamp(start, len);
        let changed = s.change.map_or(start, |(place, ..)| place);
        cursor
            .map(|(_, i)| i)
            .filter(at)
            .or_else(|| (start..end).find(at))
            .or_else(|| s.nearest(node, start, AROUND))
            .or_else(|| s.nearest(node, changed, len))
    }

    /// Rebuilds the shown nodes from the host's hierarchy at the next frame (after the
    /// hierarchy changed); the unfolded nodes stay unfolded. It asks the host about every
    /// shown row once. A cursor whose node went moves as in [`TreeState::replace_children`] of
    /// the top level, but with no scroll of its own and without [`super::Tree::on_select`]; a
    /// selection that was cleared stays so.
    pub fn reload(&self) {
        self.inner.borrow_mut().built = false;
    }

    /// Marks `nodes` unfolded without inserting their rows: they show from the next build
    /// (the first frame, or after [`TreeState::reload`]), in one pass. A node already shown
    /// is only recorded, and its rows do not show before that build: unfold a shown node with
    /// [`TreeState::set_expanded`], which inserts them at once.
    pub fn mark_expanded(&self, nodes: impl IntoIterator<Item = RowKey>) {
        self.inner.borrow_mut().expanded.extend(nodes);
    }

    /// Marks `nodes` folded without removing their rows: they show folded from the next
    /// build ([`TreeState::reload`], or [`TreeState::replace_children`] of the top level), in
    /// one pass. Fold a shown node with [`TreeState::set_expanded`], which removes its rows at
    /// once.
    pub fn mark_folded(&self, nodes: impl IntoIterator<Item = RowKey>) {
        let mut s = self.inner.borrow_mut();
        for node in nodes {
            s.expanded.remove(&node);
        }
    }

    /// Unfolds or folds `node` by its key, as the host's own state says. A shown node's rows
    /// are inserted or removed at once, as [`TreeState::expand`] and [`TreeState::collapse`]
    /// do (the host is asked about its rows alone); a node that is not shown is only
    /// recorded, so that it shows unfolded or folded when it shows again, and folding it is
    /// how the host makes the tree forget a key. A shown node without children is not
    /// unfolded. Finding the node is [`TreeState::index_of`]. Returns whether anything
    /// changed.
    pub fn set_expanded(&self, node: RowKey, expanded: bool, nodes: &dyn TreeHierarchy) -> bool {
        match self.index_of(node) {
            Some(index) if expanded => self.expand(index, nodes),
            Some(index) => self.collapse(index),
            None if expanded => self.inner.borrow_mut().expanded.insert(node),
            None => self.inner.borrow_mut().expanded.remove(&node),
        }
    }

    /// Unfolds or folds shown row `index`; returns whether it changed.
    pub fn toggle(&self, index: usize, nodes: &dyn TreeHierarchy) -> bool {
        let expanded = self
            .row(index)
            .is_some_and(|(key, _)| self.is_expanded(key));
        if expanded {
            self.collapse(index)
        } else {
            self.expand(index, nodes)
        }
    }

    /// Unfolds shown row `index`: inserts its children, and those of its unfolded
    /// descendants, after it. Asks `nodes` only about them. A node recorded unfolded whose
    /// rows are not shown ([`TreeState::mark_expanded`]) gets them.
    pub fn expand(&self, index: usize, nodes: &dyn TreeHierarchy) -> bool {
        let Some(entry) = self.entry(index) else {
            return false;
        };
        let shown = {
            let s = self.inner.borrow();
            s.expanded.contains(&entry.key) && s.has_rows_below(index)
        };
        if !entry.has_children || shown {
            return false;
        }
        let rows = self.descendants_of(nodes, Some(entry.key), entry.depth + 1);
        let mut s = self.inner.borrow_mut();
        // A host that changed the tree while it was asked (not supported) changes nothing.
        if !s.holds(index, entry.key) || (!s.expanded.insert(entry.key) && rows.is_empty()) {
            return false;
        }
        let count = rows.len();
        s.shown.splice(index + 1..index + 1, rows);
        s.changed(index + 1, 0, count);
        true
    }

    /// Folds shown row `index`: removes the rows below it that are deeper. A cursor among
    /// them moves to the folded node, which becomes the selected row; the tree's
    /// [`super::Tree::on_select`] hears about it (from a click on the triangle at once,
    /// otherwise when the tree is next drawn).
    pub fn collapse(&self, index: usize) -> bool {
        let mut s = self.inner.borrow_mut();
        let Some(entry) = s.shown.get(index).copied() else {
            return false;
        };
        if !s.expanded.remove(&entry.key) {
            return false;
        }
        let end = s.end_of(index);
        // By key: the cursor's index may predate an earlier change in this frame.
        let cursor = self.list.cursor().map(|(key, _)| key);
        let held = s.shown[index + 1..end]
            .iter()
            .any(|e| Some(e.key) == cursor);
        s.shown.drain(index + 1..end);
        s.changed(index + 1, end - index - 1, 0);
        if held {
            self.move_cursor(&mut s, Heir::Above(index));
        }
        true
    }

    /// The cursor, whose row went, moves to its heir, or to the last row when that is past the
    /// end; the host hears it when the tree is next drawn.
    fn move_cursor(&self, s: &mut Inner, to: Heir) {
        let (Heir::Above(row) | Heir::AtItsPlace(row)) = to;
        let Some(last) = s.shown.len().checked_sub(1) else {
            return;
        };
        let index = row.min(last);
        let key = s.shown[index].key;
        self.list.select(index, key);
        if let Heir::AtItsPlace(_) = to {
            self.list.leave_cursor();
        }
        s.moved = Some((key, index));
    }

    /// Shown row `at`, folded `node`, after its children changed: whether it has children
    /// is read again. Returns whether its triangle changed.
    fn reread_disclosure(&self, at: usize, node: RowKey, nodes: &dyn TreeHierarchy) -> bool {
        let has_children = nodes.has_children(node);
        let mut s = self.inner.borrow_mut();
        let changed = s.holds(at, node) && s.shown[at].has_children != has_children;
        if changed {
            s.shown[at].has_children = has_children;
        }
        changed
    }

    /// Reads the children of `parent` again from `nodes` (`None`: the top level), after the
    /// host changed them (it listed a folder, or listed it again). When `parent` is shown and
    /// unfolded, the rows below it become its children now, with the rows of those already
    /// unfolded; when it is shown and folded, only whether it has children is read again; the
    /// top level is read whole, as the first frame reads it.
    ///
    /// The host is asked about `parent` and its new rows alone. Finding `parent`
    /// ([`TreeState::index_of`]) and moving the rows after it are done in memory, in
    /// proportion to the shown rows (moving the rows after a node near the top of a hundred
    /// thousand is the larger part). To change many nodes at once (a refresh of every
    /// unfolded node), [`TreeState::reload`] asks about every shown row once, which costs
    /// less than a replacement per node when the nodes are many (more than about ten at a
    /// hundred thousand rows, with a host that answers at once) or hold most of the rows.
    ///
    /// The cursor stays on its node while that node is still shown. A cursor whose node went
    /// moves to the nearest node above it that is still shown, which is `parent` when no nearer
    /// one is. At the top level, when none of them is still shown, it moves to the row that now
    /// has its index, whatever came or went above it, and no row is selected: the next Enter
    /// selects that one and does not activate it. The row scrolls into view, and
    /// [`super::Tree::on_select`] hears it when the tree is next drawn. For a change that nobody
    /// asked for, first move the cursor to a row that stays, with
    /// [`crate::ListState::set_cursor`] on [`TreeState::list`]: then nothing scrolls and nothing
    /// is told.
    ///
    /// The unfolded state of rows that went and did not come back is forgotten. Rows inserted
    /// or removed above the view leave the rows on screen in place. Returns whether rows were
    /// replaced, the same ones again included, or the triangle of `parent` changed.
    pub fn replace_children(&self, parent: Option<RowKey>, nodes: &dyn TreeHierarchy) -> bool {
        // Where the new rows go, at what depth, whether the triangle changed, and whether to
        // ask for the children at all.
        let (start, depth, disclosure, ask) = match parent {
            None => (0, 0, false, true),
            Some(node) => {
                let Some(index) = self.index_of(node) else {
                    return false;
                };
                let Some(entry) = self.entry(index) else {
                    return false;
                };
                let has_children = nodes.has_children(node);
                let mut s = self.inner.borrow_mut();
                if !s.holds(index, node) {
                    return false;
                }
                s.shown[index].has_children = has_children;
                let disclosure = has_children != entry.has_children;
                if !s.expanded.contains(&node) {
                    return disclosure;
                }
                (index + 1, entry.depth + 1, disclosure, has_children)
            }
        };
        let rows = if ask {
            self.descendants_of(nodes, parent, depth)
        } else {
            Vec::new()
        };
        let cursor = self.list.cursor();
        let mut s = self.inner.borrow_mut();
        let end = match parent {
            // A host that changed the tree while it was asked (not supported): no more.
            Some(node) if !s.holds(start - 1, node) => return disclosure,
            Some(_) => s.end_of(start - 1),
            None => {
                s.built = true;
                s.shown.len()
            }
        };
        let (removed, inserted) = (end - start, rows.len());
        if removed == 0 && inserted == 0 {
            return disclosure;
        }
        let heir = cursor.and_then(|cursor| heir(cursor, &s.shown, start..end, &rows));
        s.forget_unfolded(start..end, &rows);
        if parent.is_none() {
            s.shown = rows;
        } else {
            s.shown.splice(start..end, rows);
        }
        s.changed(start, removed, inserted);
        if let Some(heir) = heir {
            self.move_cursor(&mut s, heir);
        }
        true
    }

    /// Shows the child `index` of `parent` (`None`: the top level) that the host just added
    /// (its hierarchy answers with it now), when `parent` is shown and unfolded: the host is
    /// asked that child's key and whether it has children (and about its rows when it is
    /// recorded unfolded); its siblings' places among them move in memory, in one pass over
    /// the rows below `parent`. A `parent` recorded unfolded whose rows were never built
    /// ([`TreeState::mark_expanded`]) has its children read whole, as
    /// [`TreeState::replace_children`] reads them. When `parent` is shown and folded, only
    /// whether it has children is read again; when it is not shown, nothing changes; the top
    /// level before the first frame is left to that frame. One child added costs its own
    /// questions where [`TreeState::replace_children`] asks about every child again.
    ///
    /// Keys are unique in the whole tree: a child whose key a sibling already has changes
    /// nothing (returns `false`), and a key shown under another parent is the host's error.
    /// Returns whether what the tree shows changed.
    pub fn insert_child(
        &self,
        parent: Option<RowKey>,
        index: usize,
        nodes: &dyn TreeHierarchy,
    ) -> bool {
        let (start, depth) = match parent {
            None if !self.inner.borrow().built => return false,
            None => (0, 0),
            Some(node) => {
                let Some(at) = self.index_of(node) else {
                    return false;
                };
                if !self.is_expanded(node) {
                    return self.reread_disclosure(at, node, nodes);
                }
                let Some(entry) = self.entry(at) else {
                    return false;
                };
                let s = self.inner.borrow();
                if s.holds(at, node) && !s.has_rows_below(at) {
                    drop(s);
                    return self.replace_children(parent, nodes);
                }
                (at + 1, entry.depth + 1)
            }
        };
        let key = nodes.child(parent, index);
        let has_children = nodes.has_children(key);
        let below = if has_children && self.is_expanded(key) {
            self.descendants_of(nodes, Some(key), depth + 1)
        } else {
            Vec::new()
        };
        let mut s = self.inner.borrow_mut();
        // A host that changed the tree while it was asked (not supported): no more.
        if parent.is_some_and(|node| !s.holds(start - 1, node)) {
            return false;
        }
        // One pass over the parent's rows, which end at the first row above its children: the
        // new child goes before the one now at `index`, or after them all, and each child's
        // place and their number move for it. A child that has its key already takes back what
        // the pass moved, and nothing changes.
        let (mut seen, mut place, mut end) = (0, None, s.shown.len());
        for i in start..s.shown.len() {
            let e = &mut s.shown[i];
            if e.depth < depth {
                end = i;
                break;
            }
            if e.depth > depth {
                continue;
            }
            if e.key == key {
                let moved = s.shown[start..i].iter_mut().filter(|e| e.depth == depth);
                for (back, e) in moved.enumerate() {
                    e.sibling = (e.sibling.0 - u32::from(back >= index), e.sibling.1 - 1);
                }
                return false;
            }
            if seen == index {
                place = Some(i);
            }
            e.sibling = (e.sibling.0 + u32::from(seen >= index), e.sibling.1 + 1);
            seen += 1;
        }
        let at = place.unwrap_or(end);
        if parent.is_some() {
            s.shown[start - 1].has_children = true;
        }
        let rows = std::iter::once(Entry {
            key,
            depth,
            sibling: (narrow(index.min(seen)), narrow(seen + 1)),
            has_children,
        })
        .chain(below)
        .collect::<Vec<_>>();
        let inserted = rows.len();
        s.shown.splice(at..at, rows);
        s.changed(at, 0, inserted);
        true
    }

    /// Takes away the row of `parent`'s child `key` (`parent` `None`: the top level), and the
    /// rows below it, after the host removed that child; the host is asked nothing. Its
    /// siblings' places among them move in memory, and a parent left without children shows
    /// none. Whether the removed child and its shown descendants were unfolded is forgotten,
    /// as [`TreeState::replace_children`] forgets it for rows that went. When `parent` is shown
    /// and folded, only whether it has children is read again from `nodes`, as
    /// [`TreeState::insert_child`] does; a `key` that is not shown below `parent` changes
    /// nothing else.
    ///
    /// A cursor on the rows that went moves to `parent` (for the top level, to the row now at
    /// their place), as in [`TreeState::replace_children`]: that row scrolls into view, and
    /// [`super::Tree::on_select`] hears it when the tree is next drawn. For a change that
    /// nobody asked for, first move the cursor to a row that stays, with
    /// [`crate::ListState::set_cursor`]: then nothing scrolls and nothing is told. Returns
    /// whether what the tree shows changed.
    pub fn remove_child(
        &self,
        parent: Option<RowKey>,
        key: RowKey,
        nodes: &dyn TreeHierarchy,
    ) -> bool {
        if let Some(node) = parent
            && !self.is_expanded(node)
        {
            let at = self.index_of(node);
            return at.is_some_and(|at| self.reread_disclosure(at, node, nodes));
        }
        let Some(index) = self.index_of(key) else {
            return false;
        };
        let parent_row = self.parent(index);
        if parent_row
            .and_then(|row| self.row(row))
            .map(|(node, _)| node)
            != parent
        {
            return false;
        }
        let cursor = self.list.cursor().map(|(node, _)| node);
        let mut s = self.inner.borrow_mut();
        let entry = s.shown[index];
        let end = s.end_of(index);
        // One pass over the parent's rows, which end at the first row above its children.
        let start = parent_row.map_or(0, |row| row + 1);
        for e in s.shown[start..]
            .iter_mut()
            .take_while(|e| e.depth >= entry.depth)
            .filter(|e| e.depth == entry.depth)
        {
            e.sibling.1 = e.sibling.1.saturating_sub(1);
            if e.sibling.0 > entry.sibling.0 {
                e.sibling.0 -= 1;
            }
        }
        if let Some(row) = parent_row
            && entry.sibling.1 <= 1
        {
            s.shown[row].has_children = false;
        }
        let lost = s.shown[index..end].iter().any(|e| Some(e.key) == cursor);
        s.forget_unfolded(index..end, &[]);
        s.shown.drain(index..end);
        s.changed(index, end - index, 0);
        if lost {
            let heir = parent_row.map_or(Heir::AtItsPlace(index), Heir::Above);
            self.move_cursor(&mut s, heir);
        }
        true
    }

    /// A move of the cursor by a change that the host has not heard about yet: the row's key,
    /// and its index now, whatever changed since.
    pub(super) fn take_moved(&self) -> Option<(RowKey, usize)> {
        let (key, was) = self.inner.borrow_mut().moved.take()?;
        self.locate(key, was).map(|index| (key, index))
    }

    /// The shown row of `index`'s parent: the nearest row above it one level up.
    pub(super) fn parent(&self, index: usize) -> Option<usize> {
        let s = self.inner.borrow();
        let depth = s.shown.get(index)?.depth.checked_sub(1)?;
        s.shown[..index].iter().rposition(|e| e.depth == depth)
    }

    /// Shown row `index`, if any.
    pub(super) fn entry(&self, index: usize) -> Option<Entry> {
        self.inner.borrow().shown.get(index).copied()
    }

    /// The revision of the shown rows: it changes whenever they do.
    pub(super) fn revision(&self) -> u64 {
        self.inner.borrow().revision
    }

    /// The shown rows the list builds, as the host's [`TreeNodes::render`] receives them.
    pub(super) fn tree_rows(&self, rows: &[RowState]) -> Vec<TreeRow> {
        let s = self.inner.borrow();
        rows.iter()
            .map(|row| {
                // The list builds rows it counted from this state in the same frame; a row
                // past the end would be a node without children.
                let e = s.shown.get(row.index).copied().unwrap_or(Entry {
                    key: row.key,
                    depth: 0,
                    sibling: (0, 0),
                    has_children: false,
                });
                TreeRow {
                    node: e.key,
                    depth: e.depth as usize,
                    has_children: e.has_children,
                    expanded: s.expanded.contains(&e.key),
                    row: *row,
                }
            })
            .collect()
    }

    /// The shown row of `key`, which was at `was` before the last change (an index the list
    /// stored at a frame): `was` itself when the row is still there, else `was` moved by that
    /// change, else the row found by reading the shown keys outwards from `was`, so that
    /// several changes that moved it by little cost little, and every key when it went. It
    /// never reads the list's state, which may be borrowed while this runs (the list's
    /// [`crate::list::ListRows::index_of`]).
    pub(super) fn locate(&self, key: RowKey, was: usize) -> Option<usize> {
        let s = self.inner.borrow();
        let len = s.shown.len();
        s.followed(key, was).or_else(|| s.nearest(key, was, len))
    }

    /// [`TreeState::locate`] for several rows, in their order: each where the last change left
    /// it or a few rows from there, and the others in one pass over the shown keys, which ends
    /// when all are found.
    pub(super) fn locate_all(&self, rows: &[(RowKey, usize)]) -> Vec<Option<usize>> {
        /// How far from its old place a row is looked for alone, on each side: where several
        /// small changes before one frame leave it.
        const NEAR: usize = 32;
        let s = self.inner.borrow();
        let near = |key, was| s.followed(key, was).or_else(|| s.nearest(key, was, NEAR));
        find_rows(rows, near, s.shown.iter().map(|e| e.key))
    }

    /// Shown row `index`'s level, folded or unfolded state and position among its siblings.
    pub(super) fn accessibility(&self, index: usize) -> RowAccessibility {
        let s = self.inner.borrow();
        let Some(e) = s.shown.get(index) else {
            return RowAccessibility::default();
        };
        RowAccessibility {
            level: Some(e.depth as usize + 1),
            expanded: e.has_children.then(|| s.expanded.contains(&e.key)),
            position: Some((e.sibling.0 as usize + 1, e.sibling.1 as usize)),
        }
    }

    /// Builds the shown nodes from the host's hierarchy, unless they are built already.
    pub(super) fn build(&self, nodes: &dyn TreeHierarchy) {
        if self.inner.borrow().built {
            return;
        }
        let rows = self.descendants_of(nodes, None, 0);
        let cursor = self.list.cursor();
        let mut s = self.inner.borrow_mut();
        let total = s.shown.len();
        let count = rows.len();
        let heir = cursor.and_then(|cursor| heir(cursor, &s.shown, 0..total, &rows));
        s.shown = rows;
        s.built = true;
        s.changed(0, total, count);
        if let (Some(heir), Some(last)) = (heir, count.checked_sub(1)) {
            let (Heir::Above(row) | Heir::AtItsPlace(row)) = heir;
            let index = row.min(last);
            self.list.hand_cursor_to(index, s.shown[index].key);
            if let Heir::AtItsPlace(_) = heir {
                self.list.leave_cursor();
            }
        }
    }

    /// How many rows the tree has room for.
    #[cfg(test)]
    pub(super) fn room(&self) -> usize {
        self.inner.borrow().shown.capacity()
    }

    /// The rows under `parent` (at `depth`) in order, depth first, without recursion, with
    /// the rows of its unfolded descendants. The host is asked with none of the state
    /// borrowed, so it may read it meanwhile. It is asked about all of a node's children at
    /// once: those up to the first unfolded one are rows at once, and the others wait for the
    /// rows below it. A host that gives fewer children than it said has that many.
    fn descendants_of(
        &self,
        nodes: &dyn TreeHierarchy,
        parent: Option<RowKey>,
        depth: u32,
    ) -> Vec<Entry> {
        // The whole tree has about as many rows as before: with a little spare room, a few more
        // do not make a list of twice as many.
        let whole = self.shown();
        let mut out = Vec::with_capacity(parent.map_or(whole + whole / 64 + 16, |_| 0));
        // The children that wait, those of the deepest node last.
        let mut waiting: Vec<std::vec::IntoIter<Entry>> = Vec::new();
        // The node to ask about next, and its children's depth.
        let mut next = Some((parent, depth));
        loop {
            if let Some((parent, depth)) = next.take() {
                let count = nodes.children(parent);
                let (first, siblings) = (out.len(), narrow(count));
                out.reserve(count.min(ROOM));
                let mut rest = Vec::new();
                let mut given = 0;
                nodes.each_child(parent, count, &mut |key, has_children| {
                    if given == siblings {
                        return;
                    }
                    let row = Entry {
                        key,
                        depth,
                        sibling: (given, siblings),
                        has_children,
                    };
                    given += 1;
                    if next.is_none() {
                        out.push(row);
                        next = self.unfolded_below(&row);
                        return;
                    }
                    if rest.is_empty() {
                        let left = (siblings - given) as usize + 1;
                        rest.reserve_exact(left.min(ROOM));
                    }
                    rest.push(row);
                });
                if given < siblings {
                    for row in out[first..].iter_mut().chain(&mut rest) {
                        row.sibling.1 = given;
                    }
                }
                waiting.push(rest.into_iter());
            } else if let Some(rows) = waiting.last_mut() {
                match rows.next() {
                    Some(row) => {
                        out.push(row);
                        next = self.unfolded_below(&row);
                    }
                    None => {
                        waiting.pop();
                    }
                }
            } else {
                return out;
            }
        }
    }

    /// The node of `row` and its children's depth, when it is unfolded and has any.
    fn unfolded_below(&self, row: &Entry) -> Option<(Option<RowKey>, u32)> {
        (row.has_children && self.is_expanded(row.key)).then_some((Some(row.key), row.depth + 1))
    }
}

impl Inner {
    fn changed(&mut self, at: usize, removed: usize, inserted: usize) {
        self.revision += 1;
        self.change = Some((at, removed, inserted));
    }

    /// Whether shown row `index` is the node of `key`.
    fn holds(&self, index: usize, key: RowKey) -> bool {
        self.shown.get(index).is_some_and(|e| e.key == key)
    }

    /// Whether shown row `index` has rows below it that are deeper: the next one is.
    fn has_rows_below(&self, index: usize) -> bool {
        match (self.shown.get(index), self.shown.get(index + 1)) {
            (Some(row), Some(next)) => next.depth > row.depth,
            _ => false,
        }
    }

    /// Where the last change left the row of `key`, which was at `was` before it: at `was`, or
    /// moved with the rows after the change; none when it is at neither.
    fn followed(&self, key: RowKey, was: usize) -> Option<usize> {
        if self.holds(was, key) {
            return Some(was);
        }
        let (at, removed, inserted) = self.change?;
        let moved = (was >= at + removed).then(|| was - removed + inserted);
        moved.filter(|index| self.holds(*index, key))
    }

    /// The shown row of `key`, looked for outwards from `from`, a row at a time on each side,
    /// no more than `within` rows away.
    fn nearest(&self, key: RowKey, from: usize, within: usize) -> Option<usize> {
        let (before, after) = self.shown.split_at(from.min(self.shown.len()));
        (0..before.len().max(after.len()).min(within)).find_map(|step| {
            if after.get(step).is_some_and(|e| e.key == key) {
                return Some(before.len() + step);
            }
            let index = before.len().checked_sub(step + 1)?;
            (before[index].key == key).then_some(index)
        })
    }

    /// The index after the rows below shown row `index` that are deeper than it. `index`
    /// must be a shown row.
    fn end_of(&self, index: usize) -> usize {
        let depth = self.shown[index].depth;
        self.shown[index + 1..]
            .iter()
            .position(|e| e.depth <= depth)
            .map_or(self.shown.len(), |at| index + 1 + at)
    }

    /// Forgets the unfolded state of the shown rows `went` that are not among `rows`, the
    /// rows that take their place; a node's unfolded descendants that were not shown are
    /// not known here. The new rows are read until every unfolded one is found again.
    fn forget_unfolded(&mut self, went: std::ops::Range<usize>, rows: &[Entry]) {
        let mut gone: KeySet = self.shown[went]
            .iter()
            .filter(|e| self.expanded.contains(&e.key))
            .map(|e| e.key)
            .collect();
        for row in rows {
            if gone.is_empty() {
                return;
            }
            gone.remove(&row.key);
        }
        for key in gone {
            self.expanded.remove(&key);
        }
    }
}
