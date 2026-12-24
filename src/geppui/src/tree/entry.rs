//! A row of a tree as its state holds it.
use crate::list::RowKey;

/// One shown node. A change of a very large tree reads and moves every row after it, so a row
/// is kept small.
#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub key: RowKey,
    pub depth: u32,
    /// The position among its siblings and their number.
    pub sibling: (u32, u32),
    pub has_children: bool,
}

const _: () = assert!(size_of::<Entry>() == 24);

/// A place among siblings or their number as a row holds it. It would stop at the largest
/// number, which 2^32 rows in memory never reach.
pub(super) fn narrow(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
