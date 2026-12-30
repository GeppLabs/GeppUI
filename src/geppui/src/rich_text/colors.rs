//! The colours of code: those of the code editor, on the ground that a code has here.
use gpui::{Hsla, Rgba};

use crate::editor::SyntaxColors;
use crate::editor::syntax::{Language, TokenKind};
use crate::theme::{Theme, contrast};

/// The least contrast that a text of a normal size has to have.
const LEAST: f32 = 4.5;
/// In how many steps a colour goes to that of the text.
const STEPS: u8 = 20;

/// The colours of one code.
pub(super) struct Colors {
    language: Language,
    syntax: SyntaxColors,
    ground: Hsla,
    text: Hsla,
    /// Those that were asked for.
    known: Vec<(TokenKind, Hsla)>,
}

impl Colors {
    pub(super) fn of(language: Language, theme: &Theme) -> Self {
        Self {
            language,
            syntax: SyntaxColors::standard(theme.brightness),
            ground: theme.input,
            text: theme.text,
            known: Vec::new(),
        }
    }

    /// The colour of a part of a line, or that of what is no such part.
    pub(super) fn color(&mut self, kind: Option<TokenKind>) -> Hsla {
        let Some(kind) = kind else {
            return self.text;
        };
        if let Some((_, color)) = self.known.iter().find(|(known, _)| *known == kind) {
            return *color;
        }
        let color = self.syntax.color(self.language, kind, self.text);
        let color = readable(color, self.ground, self.text);
        self.known.push((kind, color));
        color
    }
}

/// `color`, or the nearest to it on the way to that of the `text` that can be read on this ground. Where
/// one of them is not opaque, what is below shows through it, and this knows nothing of that.
fn readable(color: Hsla, ground: Hsla, text: Hsla) -> Hsla {
    if contrast(color, ground) >= LEAST {
        return color;
    }
    let ways = (1..=STEPS).map(|step| between(color, text, f32::from(step) / f32::from(STEPS)));
    let mut ways = ways.filter(|color| contrast(*color, ground) >= LEAST);
    ways.next().unwrap_or(text)
}

/// The colour at `share` of the way from one to the other.
fn between(from: Hsla, to: Hsla, share: f32) -> Hsla {
    let (from, to) = (from.to_rgb(), to.to_rgb());
    let part = |from: f32, to: f32| from + (to - from) * share;
    let color = Rgba {
        r: part(from.r, to.r),
        g: part(from.g, to.g),
        b: part(from.b, to.b),
        a: part(from.a, to.a),
    };
    color.into()
}
