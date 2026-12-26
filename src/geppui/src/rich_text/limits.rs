//! How much of a text is read: the text comes from outside, so nothing of it is without a limit.

/// The bytes of a text that are read.
pub const TEXT_MAX: usize = 1024 * 1024;
/// The blocks of a text that are read.
pub const BLOCKS_MAX: usize = 16_384;
/// How many quotations and list items a block may be in. The signs of more are text.
pub const DEPTH_MAX: usize = 8;
/// The bytes of a block, and of a line, after which it goes on in another block.
pub const BLOCK_MAX: usize = 8 * 1024;
/// The lines of code after which it goes on in another block, so that a column of blocks draws only
/// those in view.
pub const CODE_LINES: usize = 64;
/// The parts of a block with a look of their own. After them the block is as it was written.
pub const LOOKS_MAX: usize = 256;
/// The letters of an address, as it is shown.
pub const ADDRESS_MAX: usize = 2048;

/// The signs of emphasis, and the brackets, that wait for their end at one time.
pub(super) const OPEN_MAX: usize = 32;
/// The backticks in a row that open code in a line.
pub(super) const BACKTICKS_MAX: usize = 32;
/// How deep the parentheses in an address go.
pub(super) const PARENTHESES_MAX: usize = 4;
/// The signs of emphasis in a row that mean something.
pub(super) const SIGNS_MAX: usize = 3;

/// Counts `letters` that were looked at, so that the tests can hold the work against the length of
/// the text instead of a clock.
#[inline]
pub(super) fn looked_at(letters: usize) {
    #[cfg(test)]
    LOOKED_AT.with(|sum| sum.set(sum.get() + letters));
    #[cfg(not(test))]
    let _ = letters;
}

#[cfg(test)]
thread_local! {
    pub(super) static LOOKED_AT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
