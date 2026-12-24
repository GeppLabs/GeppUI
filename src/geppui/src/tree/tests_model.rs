//! A tree changed in any order beside a model of what it should show, which reads the host's
//! lists without the tree: children added, taken away and replaced, nodes folded and unfolded,
//! and the cursor on any row meanwhile.
use std::collections::{BTreeMap, HashSet};

use super::tests_one::{Lists, Row, below, rows};
use super::{TreeHierarchy, TreeState};
use crate::list::RowKey;

/// Numbers that look thrown, the same in every run.
struct Dice(u64);

impl Dice {
    /// A number below `sides`; 0 when there are none.
    fn throw(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides.max(1)
    }
}

/// What a step did: its kind, what the tree answered, and the place of the change at the top
/// level.
type Step = (&'static str, bool, usize);

struct Play {
    state: TreeState,
    lists: Lists,
    /// The nodes the tree should hold unfolded.
    unfolded: HashSet<RowKey>,
    dice: Dice,
    /// How many steps met each case.
    met: BTreeMap<&'static str, usize>,
}

impl Play {
    fn new() -> Self {
        let play = Self {
            state: TreeState::new(20.0),
            lists: Lists::new(4, 3),
            unfolded: HashSet::from([1, 3]),
            dice: Dice(7),
            met: BTreeMap::new(),
        };
        play.state.mark_expanded([1, 3]);
        play.state.build(&play.lists);
        play
    }

    /// The rows the tree should show.
    fn expected(&self) -> Vec<Row> {
        let unfolded = |node| self.unfolded.contains(&node);
        below(&|parent| self.lists.of(parent), &unfolded, None, 0)
    }

    /// A new child of the host: one in two has two children, and half of those are recorded
    /// unfolded before their rows come.
    fn new_child(&mut self, key: RowKey) {
        if self.dice.throw(2) == 0 {
            let two = [key + 1, key + 2];
            self.lists.edit(Some(key), |listed| listed.extend(two));
            if self.dice.throw(2) == 0 {
                self.state.mark_expanded([key]);
                self.unfolded.insert(key);
            }
        }
    }

    fn add(&mut self, parent: Option<RowKey>, key: RowKey) -> Step {
        self.new_child(key);
        let place = self.dice.throw(self.lists.of(parent).len() + 1);
        self.lists.edit(parent, |listed| listed.insert(place, key));
        let changed = self.state.insert_child(parent, place, &self.lists);
        ("add", changed, 0)
    }

    fn take_away(&mut self, parent: Option<RowKey>) -> Step {
        let listed = self.lists.of(parent);
        let key = listed[self.dice.throw(listed.len())];
        let place = self.state.index_of(key).unwrap_or(0);
        self.lists
            .edit(parent, |listed| listed.retain(|k| *k != key));
        let changed = self.state.remove_child(parent, key, &self.lists);
        ("take away", changed, place)
    }

    /// A node below `parent`: one above the cursor when there is any, else any shown one.
    fn one_below(&mut self, parent: Option<RowKey>, cursor: usize) -> Option<RowKey> {
        let shown = rows(&self.state);
        let above = above_of(&shown, cursor);
        let between = parent.map_or(Some(above.len()), |node| {
            above.iter().position(|key| *key == node)
        });
        if let Some(count) = between.filter(|count| *count > 0) {
            return Some(above[self.dice.throw(count)]);
        }
        let from = parent.map_or(Some(0), |node| {
            shown.iter().position(|row| row.0 == node).map(|at| at + 1)
        })?;
        let count = below_of(&shown, parent);
        let below = shown.get(from + self.dice.throw(count));
        below.filter(|_| count > 0).map(|row| row.0)
    }

    /// The host lists `parent` again: the same children, or none, or some went, one came and the
    /// last is now the first. One time in two some children of a node below it went too, which
    /// the tree is not told apart.
    fn list_again(&mut self, parent: Option<RowKey>, key: RowKey, cursor: usize) -> Step {
        if self.dice.throw(2) == 0
            && let Some(node) = self.one_below(parent, cursor)
        {
            let (lists, dice) = (&self.lists, &mut self.dice);
            lists.edit(Some(node), |listed| listed.retain(|_| dice.throw(3) > 0));
        }
        let mut listed = self.lists.of(parent);
        match self.dice.throw(6) {
            0 => {}
            1 => listed.clear(),
            _ => {
                self.new_child(key);
                listed.retain(|_| self.dice.throw(3) > 0);
                listed.insert(self.dice.throw(listed.len() + 1), key);
                listed.rotate_right(1);
            }
        }
        self.lists.edit(parent, |all| *all = listed);
        let changed = self.state.replace_children(parent, &self.lists);
        ("list again", changed, cursor)
    }

    /// The row the cursor is on before a step: any one, or one time in two one of the deepest,
    /// which most changes above it take away.
    fn row_held(&mut self, shown: &[Row]) -> usize {
        let any = self.dice.throw(shown.len());
        let most = shown.iter().map(|row| row.1).max();
        let deepest: Vec<usize> = (0..shown.len())
            .filter(|index| Some(shown[*index].1) == most)
            .collect();
        if self.dice.throw(2) == 0 && !deepest.is_empty() {
            return deepest[self.dice.throw(deepest.len())];
        }
        any
    }

    fn fold(&mut self, node: RowKey) -> Step {
        let open = !self.unfolded.contains(&node);
        let recorded = if open {
            self.lists.has_children(node) && self.unfolded.insert(node)
        } else {
            self.unfolded.remove(&node)
        };
        let changed = self.state.set_expanded(node, open, &self.lists);
        assert_eq!(changed, recorded, "{node} unfolded: {open}");
        ("fold", changed, 0)
    }

    /// One change, and the whole tree compared with the model after it.
    fn step(&mut self, number: u64) {
        let before = rows(&self.state);
        let cursor = self.row_held(&before);
        let held = before.get(cursor).map(|row| row.0);
        if let Some(key) = held {
            self.state.list().select(cursor, key);
        }
        let was = self.state.list().cursor();
        // The top level, the root above the cursor, or any shown node: a root, a child or a leaf,
        // unfolded or not.
        let parent = match self.dice.throw(6) {
            0 => None,
            1 => above_of(&before, cursor).pop(),
            _ => before.get(self.dice.throw(before.len())).map(|row| row.0),
        };
        let listed = self.lists.of(parent).len();
        let folded = parent.is_some_and(|node| !self.unfolded.contains(&node));
        let key = 10_000_000 + number * 10;
        let (what, changed, place) = match (self.dice.throw(8), parent) {
            (0..=2, _) => self.add(parent, key),
            (3 | 4, _) if listed > 0 => self.take_away(parent),
            (5 | 6, _) => self.list_again(parent, key, cursor),
            (_, Some(node)) => self.fold(node),
            _ => return,
        };
        let after = self.expected();
        assert_eq!(rows(&self.state), after, "{what}, step {number}");
        if what != "fold" {
            // Rows listed again are replaced, the same ones too.
            let below = below_of(&before, parent) + below_of(&after, parent);
            let replaced = what == "list again" && !folded && below > 0;
            let expected = after != before || replaced;
            assert_eq!(changed, expected, "{what}, step {number}");
            // A row that went is unfolded no more.
            let shown: HashSet<RowKey> = after.iter().map(|row| row.0).collect();
            for (node, ..) in before.iter().filter(|row| !shown.contains(&row.0)) {
                self.unfolded.remove(node);
                assert!(!self.state.is_expanded(*node), "{what}, step {number}");
            }
        }
        for (node, ..) in &after {
            let unfolded = self.unfolded.contains(node);
            assert_eq!(self.state.is_expanded(*node), unfolded, "step {number}");
        }
        // The cursor stays on its row, or goes to the nearest node above it that is still shown,
        // or with none to the row now at the place of the one that went; a tree without rows
        // leaves it as it is.
        let at = |node: RowKey| after.iter().position(|row| row.0 == node);
        let lost = held.is_some_and(|key| at(key).is_none()) && !after.is_empty();
        let above = lost.then(|| above_of(&before, cursor).into_iter().find_map(at));
        let moved = above.map(|above| {
            let index = above.unwrap_or(place.min(after.len() - 1));
            (after[index].0, index)
        });
        assert_eq!(self.state.take_moved(), moved, "{what}, step {number}");
        assert_eq!(self.state.list().cursor(), moved.or(was), "step {number}");
        // What the steps met.
        let (add, take, list) = (what == "add", what == "take away", what == "list again");
        let open = parent.is_some() && !folded;
        let new_unfolded = after.iter().any(|row| row.0 == key + 1);
        let came = after.len().saturating_sub(before.len());
        let went = before.len().saturating_sub(after.len());
        let none_left = below_of(&after, parent) == 0;
        let cases = [
            ("a child that comes unfolded", add && new_unfolded),
            ("a child under a folded node", add && folded),
            (
                "a first child of an unfolded node",
                add && open && listed == 0,
            ),
            (
                "a row for a tree without rows",
                came > 0 && before.is_empty(),
            ),
            ("rows go with a child", take && went > 1),
            ("the last child goes", take && open && listed == 1),
            ("a folded node listed again", list && folded),
            ("the same rows again", list && changed && after == before),
            (
                "no child listed again",
                list && open && went > 0 && none_left,
            ),
            (
                "unfolded ones under one that unfolds",
                what == "fold" && came > listed,
            ),
            (
                "the cursor goes to the node that changed",
                moved.is_some_and(|(node, _)| Some(node) == parent),
            ),
            (
                "the cursor goes to a node nearer than that",
                moved.is_some_and(|(node, _)| Some(node) != parent) && above != Some(None),
            ),
            ("the cursor stays at the top level", above == Some(None)),
        ];
        for (case, met) in cases {
            *self.met.entry(case).or_default() += usize::from(met);
        }
    }
}

/// The nodes above row `index` of `rows`, the nearest first; none in a tree without rows.
fn above_of(rows: &[Row], index: usize) -> Vec<RowKey> {
    let mut depth = rows.get(index).map_or(0, |row| row.1);
    let mut above = Vec::new();
    for (node, level, ..) in rows[..index].iter().rev() {
        if *level < depth {
            depth = *level;
            above.push(*node);
        }
    }
    above
}

/// The rows below `parent` among `rows`: every one at the top level.
fn below_of(rows: &[Row], parent: Option<RowKey>) -> usize {
    let Some(node) = parent else {
        return rows.len();
    };
    let mut rows = rows.iter().skip_while(|row| row.0 != node);
    let depth = rows.next().map_or(0, |row| row.1);
    rows.take_while(|row| row.1 > depth).count()
}

#[test]
fn a_tree_changed_in_any_order_shows_the_rows_of_its_host_s_lists() {
    let mut play = Play::new();
    for number in 0..8000 {
        play.step(number);
    }
    // The steps met every case, each more than a few times.
    let met = &play.met;
    assert_eq!(met.len(), 13);
    assert!(met.values().all(|times| *times >= 10), "{met:#?}");
}
