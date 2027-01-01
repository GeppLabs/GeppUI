//! What stands together as one sign of a text: a letter with the marks over it, a picture made of
//! several, a flag. And which characters that nobody sees do in it what they are for: they join its
//! parts, or say how it looks. Anywhere else one would only carry something that nobody sees.
use looks::LOOKS;
use over::OVER;

mod looks;
mod over;

#[cfg(test)]
mod tests;

/// Whether `c` is in one of the ranges that `edges` has the first and the last of, in order.
fn within(edges: &[u32], c: char) -> bool {
    let c = u32::from(c);
    // Edges before it: an odd number of them is within a range.
    let before = edges.partition_point(|edge| *edge < c);
    before % 2 == 1 || edges.get(before) == Some(&c)
}

/// Whether `c` stands over, under or around the letter before it.
pub(crate) fn over(c: char) -> bool {
    within(OVER, c)
}

/// Whether `letter` is a picture, which can be made of more than one.
fn is_picture(letter: char) -> bool {
    matches!(letter, '\u{1f000}'..='\u{1faff}') || within(LOOKS, letter)
}

/// Whether `letter` is a letter, or a mark of one, of a script whose letters join each other, or do not, by
/// a character between them.
pub(crate) fn joins(letter: char) -> bool {
    let is_script = matches!(
        letter,
        '\u{600}'..='\u{77f}' | '\u{7c0}'..='\u{dff}' | '\u{1000}'..='\u{109f}'
            | '\u{1780}'..='\u{18af}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}'
    );
    is_script && (letter.is_alphabetic() || (over(letter) && !no_width(letter)))
}

/// Whether `c` is drawn as nothing and moves nothing, so that a line with many of them looks like one
/// without: the characters that Unicode says to leave out where they are not known, but those that move a
/// text or take room in it.
pub(crate) fn no_width(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{34f}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200d}' | '\u{2060}'..='\u{2065}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}'
    )
}

/// Whether `c` says between two letters where a word may go on in the next line: U+00AD or U+200B, one
/// alone. Of what has [`no_width`] only these and a [`joiner`] have a use in a text.
pub(crate) fn parts(before: Option<char>, c: char, after: Option<char>) -> bool {
    let ends = |c: char| (c.is_alphabetic() || over(c)) && !no_width(c);
    let begins = |c: char| c.is_alphabetic() && !over(c);
    matches!(c, '\u{ad}' | '\u{200b}') && before.is_some_and(ends) && after.is_some_and(begins)
}

/// The flag that a flag of a region is made of, and what comes after it, which nobody sees: the letters
/// of England, Scotland and Wales, and their end. There are no others that programs are to draw.
const FLAG: char = '\u{1f3f4}';
const REGIONS: [&str; 3] = [
    "\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
];
/// How many characters each of [`REGIONS`] has.
const REGION: u8 = 6;

/// Whether `c` joins the parts of a sign, or says how it looks.
pub(crate) fn joiner(c: char) -> bool {
    matches!(
        c,
        '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0020}'..='\u{e007f}'
            | '\u{e0100}'..='\u{e01ef}'
    )
}

/// What a [`joiner`] has to stand after, and which came since then.
#[derive(Clone, Copy, Default)]
pub(crate) struct Joining {
    /// The last character that stands by itself, unless it is a mark now.
    letter: Option<char>,
    /// Something chose how it looks.
    chosen: bool,
    /// Something joined it to the next one.
    joined: bool,
    /// How many characters of its region are still to come.
    region: u8,
}

impl Joining {
    /// After `letter`, which stands by itself.
    pub(crate) fn after(letter: char) -> Self {
        Self {
            letter: Some(letter),
            ..Self::default()
        }
    }

    /// A mark came over the letter: how it looks is said right after it, or not at all.
    pub(crate) fn mark(&mut self) {
        self.chosen = true;
    }

    /// Whether `c`, a [`joiner`] that `rest` comes after, does here what it is for: once for a letter that
    /// can have it, and before what it is for. How a letter of Han looks is none of that: each letter could
    /// have another selector, which nobody sees where the font does not know it.
    pub(crate) fn takes(&mut self, c: char, rest: &str) -> bool {
        let Some(letter) = self.letter else {
            return false;
        };
        let next = rest.chars().next();
        match c {
            '\u{200c}' | '\u{200d}' if !self.joined => {
                self.joined = true;
                let both = |are: fn(char) -> bool| are(letter) && next.is_some_and(are);
                both(joins) || (c == '\u{200d}' && both(is_picture))
            }
            '\u{200c}' | '\u{200d}' => false,
            '\u{e0020}'..='\u{e007f}' => {
                let begins = |region: &&str| {
                    let after = region.strip_prefix(c);
                    after.is_some_and(|after| rest.starts_with(after))
                };
                let is_first = letter == FLAG && !self.chosen && !self.joined;
                if is_first && REGIONS.iter().any(begins) {
                    self.region = REGION;
                }
                self.chosen = true;
                let is_part = self.region > 0;
                self.region = self.region.saturating_sub(1);
                is_part
            }
            _ if self.chosen || self.joined => false,
            _ => {
                self.chosen = true;
                let is_key = matches!(letter, '0'..='9' | '#' | '*') && next == Some('\u{20e3}');
                matches!(c, '\u{fe0e}' | '\u{fe0f}') && (is_key || within(LOOKS, letter))
            }
        }
    }
}

/// The most marks over or under one letter, which is what a word of Burmese has: more would cover the
/// lines around it, and are signs of their own.
pub(crate) const OVER_MAX: usize = 4;

/// Whether `c` is the colour of the picture before it, or a half of a flag.
fn is_tone(c: char) -> bool {
    matches!(c, '\u{1f3fb}'..='\u{1f3ff}')
}
fn is_half(c: char) -> bool {
    matches!(c, '\u{1f1e6}'..='\u{1f1ff}')
}

/// The end of the sign that begins at `at` in `line`.
pub(crate) fn after(line: &str, at: usize) -> usize {
    let Some(first) = line[at..].chars().next() else {
        return at;
    };
    let (mut joining, mut last, mut marks) = (Joining::after(first), first, 0);
    let (mut is_joined, mut is_half) = (false, is_half(first));
    let mut end = at + first.len_utf8();
    for c in line[end..].chars() {
        let next = end + c.len_utf8();
        let goes_on = if joiner(c) {
            let takes = joining.takes(c, &line[next..]);
            is_joined = takes && c == '\u{200d}' && is_picture(last);
            takes
        } else if over(c) {
            marks += 1;
            joining.mark();
            marks <= OVER_MAX
        } else {
            let is_part = (is_picture(c) && std::mem::take(&mut is_joined))
                || (is_tone(c) && is_picture(last) && !is_tone(last))
                || (self::is_half(c) && std::mem::take(&mut is_half));
            (joining, last, marks) = (Joining::after(c), c, 0);
            is_part
        };
        if !goes_on {
            break;
        }
        end = next;
    }
    end
}

/// How far back the beginning of a sign is looked for.
const FAR: usize = 32;

/// The beginning of the sign that ends at `at` in `line`, or that has it inside.
pub(crate) fn before(line: &str, at: usize) -> usize {
    let is_inside = |c| joiner(c) || over(c) || is_picture(c) || is_half(c);
    let mut start = at;
    for (place, c) in line[..at].char_indices().rev().take(FAR) {
        start = place;
        if !is_inside(c) {
            break;
        }
    }
    loop {
        let end = after(line, start);
        if end >= at {
            return start;
        }
        start = end;
    }
}

/// How far back the letter is looked for that a [`joiner`] belongs to: the region of a flag is the
/// longest that stands between.
const NEAR: usize = 8;

/// Whether the character at `at` in `line` is a [`joiner`] that does there what it is for.
pub(crate) fn has_its_use(line: &str, at: usize) -> bool {
    let mut near = line[..at].char_indices().rev().take(NEAR);
    let letter = near.find(|(_, c)| !joiner(*c) && !over(*c));
    let Some((from, letter)) = letter else {
        return false;
    };
    let mut joining = Joining::after(letter);
    let after = from + letter.len_utf8();
    for (place, c) in line[after..].char_indices() {
        let place = after + place;
        let rest = &line[place + c.len_utf8()..];
        let takes = joiner(c) && joining.takes(c, rest);
        if place == at {
            return takes;
        }
        if joiner(c) && !takes {
            // It is a mark, and what comes after a mark joins nothing.
            return false;
        }
        if !joiner(c) {
            joining.mark();
        }
    }
    false
}
