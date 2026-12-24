//! A node's children asked about at once ([`TreeHierarchy::each_child`]): a host that gives
//! them from its own list shows the rows that one asked child by child shows, wherever the
//! unfolded ones are among them, and hears two questions for an unfolded node, whatever the
//! number of its children. A host may read the tree and hold its own borrow meanwhile, and one
//! that gives another number of children than it said has the rows it gave.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use super::tests_one::{below, rows};
use super::{TreeHierarchy, TreeState};
use crate::list::RowKey;

/// A hierarchy of explicit child lists, asked child by child. It counts the questions.
struct Lists {
    children: HashMap<Option<RowKey>, Vec<RowKey>>,
    asked: Cell<usize>,
}

impl Lists {
    fn of(&self, parent: Option<RowKey>) -> &[RowKey] {
        self.children.get(&parent).map_or(&[][..], Vec::as_slice)
    }
    fn ask(&self) {
        self.asked.set(self.asked.get() + 1);
    }
}

impl TreeHierarchy for Lists {
    fn children(&self, parent: Option<RowKey>) -> usize {
        self.ask();
        self.of(parent).len()
    }
    fn child(&self, parent: Option<RowKey>, index: usize) -> RowKey {
        self.ask();
        self.of(parent)[index]
    }
    fn has_children(&self, node: RowKey) -> bool {
        self.ask();
        !self.of(Some(node)).is_empty()
    }
}

/// [`Lists`] that gives a node's children from its list, and is never asked about one alone.
struct AtOnce(Lists);

impl TreeHierarchy for AtOnce {
    fn children(&self, parent: Option<RowKey>) -> usize {
        self.0.children(parent)
    }
    fn child(&self, parent: Option<RowKey>, index: usize) -> RowKey {
        panic!("asked about child {index} of {parent:?} alone")
    }
    fn has_children(&self, node: RowKey) -> bool {
        self.0.has_children(node)
    }
    fn each_child(&self, parent: Option<RowKey>, count: usize, take: &mut dyn FnMut(RowKey, bool)) {
        self.0.ask();
        let children = self.0.of(parent);
        assert_eq!(count, children.len(), "every child of {parent:?}");
        for key in children {
            take(*key, !self.0.of(Some(*key)).is_empty());
        }
    }
}

/// The nodes recorded unfolded in [`shape`]: 4 has no children, and 51 is under the folded 5.
const UNFOLDED: [RowKey; 9] = [1, 12, 2, 21, 211, 3, 32, 4, 51];

/// Roots whose unfolded child comes between two others (1), first, with a first one of its own
/// (2), and last (3).
fn shape() -> Lists {
    let lists: [(Option<RowKey>, &[RowKey]); 11] = [
        (None, &[1, 2, 3, 4, 5]),
        (Some(1), &[11, 12, 13]),
        (Some(12), &[121, 122]),
        (Some(2), &[21, 22]),
        (Some(21), &[211, 212]),
        (Some(211), &[2111]),
        (Some(3), &[31, 32]),
        (Some(32), &[321]),
        (Some(5), &[51]),
        (Some(51), &[511]),
        (Some(22), &[221]),
    ];
    Lists {
        children: lists.map(|(key, below)| (key, below.to_vec())).into(),
        asked: Cell::new(0),
    }
}

#[test]
fn a_host_that_gives_the_children_at_once_shows_the_same_rows() {
    let (one_by_one, at_once) = (shape(), AtOnce(shape()));
    let children = |parent| one_by_one.of(parent).to_vec();
    let expected = below(&children, &|key| UNFOLDED.contains(&key), None, 0);
    let keys: Vec<RowKey> = expected.iter().map(|row| row.0).collect();
    assert_eq!(
        keys,
        [
            1, 11, 12, 121, 122, 13, 2, 21, 211, 2111, 212, 22, 3, 31, 32, 321, 4, 5
        ]
    );
    let hosts: [(&dyn TreeHierarchy, &str); 2] =
        [(&one_by_one, "child by child"), (&at_once, "at once")];
    for (nodes, how) in hosts {
        let state = TreeState::new(20.0);
        state.mark_expanded(UNFOLDED);
        state.build(nodes);
        assert_eq!(rows(&state), expected, "{how}");
    }
    // The top level and seven unfolded nodes: the number of the children of each, then the
    // children, one by one with whether each has children, or in one question.
    assert_eq!(one_by_one.asked.get(), 8 + 2 * expected.len());
    assert_eq!(at_once.0.asked.get(), 8 + 8);
}

/// What unfolding a node of `count` children asked, then what replacing them asked.
fn asked(count: RowKey) -> [usize; 2] {
    let children = HashMap::from([(None, vec![1, 2]), (Some(1), (10..10 + count).collect())]);
    let asked = Cell::new(0);
    let nodes = AtOnce(Lists { children, asked });
    let state = TreeState::new(20.0);
    state.build(&nodes);
    nodes.0.asked.set(0);
    assert!(state.set_expanded(1, true, &nodes));
    let unfolded = nodes.0.asked.replace(0);
    assert!(state.replace_children(Some(1), &nodes));
    assert_eq!(state.shown(), count as usize + 2);
    [unfolded, nodes.0.asked.get()]
}

/// A host that says one number of roots and gives another, the second one unfolded over a child
/// of its own. It reads the tree and holds its own borrow while it gives them.
struct Said {
    said: usize,
    given: RefCell<Vec<RowKey>>,
    tree: TreeState,
}

impl TreeHierarchy for Said {
    fn children(&self, parent: Option<RowKey>) -> usize {
        match parent {
            None => self.said,
            Some(node) => self
                .given
                .borrow()
                .iter()
                .filter(|key| **key == node * 10)
                .count(),
        }
    }
    fn child(&self, parent: Option<RowKey>, index: usize) -> RowKey {
        panic!("asked about child {index} of {parent:?} alone")
    }
    fn each_child(&self, parent: Option<RowKey>, _: usize, take: &mut dyn FnMut(RowKey, bool)) {
        let given = self.given.borrow_mut();
        assert_eq!((self.tree.shown(), self.tree.is_expanded(2)), (0, true));
        for key in given.iter() {
            match parent {
                None if *key < 10 => take(*key, *key == 2),
                Some(node) if *key == node * 10 => take(*key, false),
                _ => {}
            }
        }
    }
}

#[test]
fn a_host_that_gives_another_number_of_children_than_it_said_has_the_ones_it_gave() {
    // Fewer than it said, by little and by more than any memory holds; more than it said.
    for (said, given, shown) in [(5, 4, 4), (usize::MAX, 4, 4), (3, 6, 3), (3, 3, 3)] {
        let state = TreeState::new(20.0);
        state.mark_expanded([2]);
        let nodes = Said {
            said,
            given: RefCell::new((1..=given).chain([20]).collect()),
            tree: state.clone(),
        };
        state.build(&nodes);
        let mut expected: Vec<_> = (1..=shown)
            .map(|root| {
                (
                    root as RowKey,
                    0,
                    Some((root, shown)),
                    (root == 2).then_some(true),
                )
            })
            .collect();
        expected.insert(2, (20, 1, Some((1, 1)), None));
        assert_eq!(rows(&state), expected, "{said} said, {given} given");
    }
}

#[test]
fn a_node_of_100000_children_asks_as_little_as_one_of_ten() {
    // Their number and the children; before a replacement, whether the node has any.
    assert_eq!(asked(100_000), [2, 3]);
    assert_eq!(asked(10), [2, 3]);
}
