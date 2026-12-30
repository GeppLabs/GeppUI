//! How much of a text is read: the text comes from outside, so nothing of it is without a limit.
use crate::editor::words::turns;

/// The bytes of a text that are read.
pub const TEXT_MAX: usize = 1024 * 1024;
/// The blocks of a text that are read.
pub const BLOCKS_MAX: usize = 16_384;
/// How many quotations and list items a block may be in. The signs of more are text.
pub const DEPTH_MAX: usize = 8;
/// The digits of the number of a list item: a line that begins with a longer number is text.
pub const NUMBER_MAX: usize = 4;
/// How much a block has room for, and a line of it, before it goes on in another block: 8 KiB of the
/// letters of Latin, Greek or Cyrillic, 1,024 letters of a script that is written from the right, 512 of
/// any other, and of marks. In a block that has a letter from the right all others take three times as much. So a
/// program can draw any block whole at once, whatever it is written in.
pub const BLOCK_MAX: usize = 8 * 1024;
/// The lines after which a block goes on in another one, so that a column of blocks draws only those in
/// view.
pub const BLOCK_LINES: usize = 64;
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

/// How much of the room of a block a letter takes: its bytes, or more where it takes more to lay out.
fn room_of(letter: char) -> usize {
    match letter {
        '\0'..='\u{58f}' | '\u{1e00}'..='\u{206f}' => letter.len_utf8(),
        '\u{590}'..='\u{8ff}' => BLOCK_MAX / 1024,
        _ => BLOCK_MAX / 512,
    }
}

/// How many times over a letter from the left takes its room beside one from the right: the system lays
/// each stretch of one direction out by itself.
const BESIDE_ANOTHER_WAY: usize = 3;

/// How much of the room of a block some letters take.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Room {
    from_the_left: usize,
    from_the_right: usize,
}

impl Room {
    pub(super) fn add(&mut self, letter: char) {
        let way = if turns(letter) {
            &mut self.from_the_right
        } else {
            &mut self.from_the_left
        };
        *way += room_of(letter);
    }

    /// That of these letters and of `more`.
    pub(super) fn with(mut self, more: impl Iterator<Item = char>) -> Self {
        more.for_each(|letter| self.add(letter));
        self
    }

    pub(super) fn taken(self) -> usize {
        match self.from_the_right {
            0 => self.from_the_left,
            other => other + BESIDE_ANOTHER_WAY * self.from_the_left,
        }
    }
}

/// Counts `letters` that were looked at, to read or to lay them out, so that the tests can hold the
/// work against the length of the text instead of a clock.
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
