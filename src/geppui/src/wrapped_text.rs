//! A text from outside that can go to a second line ([`wrapped_text`]).
//!
//! The framework puts all of a text on one line, each letter in its place, and cuts that line where
//! the width ends. A right-to-left sentence has its first word at the right end, so its end comes
//! on the first line and its beginning on the last: of "do not delete it" a person reads "delete
//! it", and "do not" below. Here such a text is cut first, in its own order, and each line is laid
//! out by itself.
//!
//! What was found out about a long text is kept from one frame to the next ([`Known`]).
use std::{
    cell::{OnceCell, RefCell},
    panic::Location,
    rc::Rc,
};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, SharedString, Size, Style, StyledText,
    TextOverflow, TextRun, TruncateFrom, WhiteSpace, Window, WindowTextSystem, WrappedLine, px,
    size,
};

use breaks::{Breaks, widths};

use crate::editor::words::turns;
use crate::kept_text;

mod breaks;

/// A text whose lines follow each other in its own order; build it with [`wrapped_text`].
pub struct WrappedText {
    text: SharedString,
    runs: Option<Vec<TextRun>>,
    /// The name of what is kept of it: where the program made it, or the one that it has.
    id: ElementId,
    /// Whether its lines are held while it is drawn.
    kept: bool,
}

/// `text`, which goes on to the next line where the element that it is in is not wider. It is the
/// framework's own text when it has no right-to-left letter, and also where that element keeps it
/// on one line. An element that gives it a number of lines (`line_clamp`) and an ellipsis for the
/// rest (`text_ellipsis`) has its first lines; with only one of the two it is the framework's.
///
/// Texts that are made in one place of the program, such as the items of a list, and that no
/// element with an id of its own keeps apart, each need a name ([`WrappedText::id`]).
#[track_caller]
pub fn wrapped_text(text: impl Into<SharedString>) -> WrappedText {
    WrappedText {
        text: text.into(),
        runs: None,
        id: ElementId::CodeLocation(*Location::caller()),
        kept: false,
    }
}

impl WrappedText {
    /// The name of the text among those of the element that it is in. Two with the same name are
    /// both laid out again in each frame, since each finds what was kept of the other.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Holds what it was laid out as while it is drawn, as [`kept_text`] does: for a view that is
    /// drawn again while most of its texts stay what they were. The items of a list, made in one
    /// place of the program, need names of their own ([`WrappedText::id`]): without them they have
    /// one name, and gain nothing.
    pub fn kept(mut self) -> Self {
        self.kept = true;
        self
    }

    /// The looks of its parts, one after the other, as [`StyledText::with_runs`] takes them: their
    /// lengths are those of the parts, in bytes, and add up to that of the text.
    pub fn runs(mut self, runs: Vec<TextRun>) -> Self {
        self.runs = Some(runs);
        self
    }

    /// The lines that the text has in a place of `width`, and how wide each of them is: for a test
    /// of what is drawn, with the fonts that it needs.
    #[cfg(any(test, feature = "test-support"))]
    pub fn lines(
        self,
        font_size: Pixels,
        width: Pixels,
        window: &Window,
    ) -> Vec<(SharedString, Pixels)> {
        let look = || vec![window.text_style().to_run(self.text.len())];
        let shape = Shape {
            runs: self.runs.unwrap_or_else(look),
            text: self.text,
            font_size,
            line_height: font_size,
            end: None,
            whole: OnceCell::new(),
            laid: RefCell::default(),
        };
        let lines = shape.cut_lines(Some(width), window.text_system());
        lines
            .iter()
            .map(|line| (line.text.clone(), line.width()))
            .collect()
    }

    /// The framework's element, or the one that holds its lines.
    fn whole(self) -> AnyElement {
        if self.kept {
            let text = kept_text(self.id, self.text);
            return match self.runs {
                Some(runs) => text.runs(runs).into_any_element(),
                None => text.into_any_element(),
            };
        }
        match self.runs {
            Some(runs) => StyledText::new(self.text)
                .with_runs(runs)
                .into_any_element(),
            None => self.text.into_any_element(),
        }
    }
}

/// A text of fewer bytes is looked at in each frame: that takes less than to find what was kept.
const LONG: usize = 256;

impl IntoElement for WrappedText {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        if self.text.is_ascii() || (self.text.len() < LONG && !turned(&self.text)) {
            return self.whole();
        }
        Lines(self).into_any_element()
    }
}

/// Whether `text` has a right-to-left letter.
fn turned(text: &str) -> bool {
    #[cfg(test)]
    tests::LOOKS.with(|looks| looks.set(looks.get() + 1));
    text.contains(turns)
}

/// A text that is cut before it is laid out, if it has such a letter.
struct Lines(WrappedText);

/// What an element of [`Lines`] draws in a frame.
enum Drawn {
    /// The framework's element.
    Whole(AnyElement),
    Lines(Rc<Shape>),
}

/// What is kept of a text until the next frame, for the element of that name and place.
struct Known {
    text: SharedString,
    turned: bool,
    /// How it was laid out, when it was here.
    shape: Option<Rc<Shape>>,
}

/// A text with its looks, and its lines for the widths that were asked for.
struct Shape {
    text: SharedString,
    runs: Vec<TextRun>,
    font_size: Pixels,
    line_height: Pixels,
    end: Option<End>,
    /// Each line of the text in one piece. Every width begins with it.
    whole: OnceCell<Rc<Vec<WrappedLine>>>,
    /// The last one that was asked for is at the end.
    laid: RefCell<Vec<Laid>>,
}

/// The most lines that a text takes, and the sign that stands for the rest of it.
#[derive(Clone, PartialEq)]
struct End {
    lines: usize,
    sign: SharedString,
}

/// The lines for a width, and the room that they take.
struct Laid {
    width: Option<Pixels>,
    size: Size<Pixels>,
    lines: Rc<Vec<WrappedLine>>,
}

/// How many widths a text is kept laid out for: the layout asks for the size at two or three.
const WIDTHS: usize = 4;

impl Shape {
    /// Lays the lines out for `width`, unless that was done, and gives the room they take.
    fn measure(&self, width: Option<Pixels>, window: &Window) -> Size<Pixels> {
        let mut all = self.laid.borrow_mut();
        let laid = match all.iter().position(|laid| laid.width == width) {
            Some(at) => all.remove(at),
            None => self.lay(width, window.text_system()),
        };
        if all.len() == WIDTHS {
            all.remove(0);
        }
        let size = laid.size;
        all.push(laid);
        size
    }

    /// The lines to draw in a place of `width`: those that were asked for last, unless that was at
    /// a width that was only tried.
    fn lines(&self, width: Pixels, window: &Window) -> Rc<Vec<WrappedLine>> {
        let fits = |laid: &Laid| (laid.size.width - width).abs() <= SAME;
        let last = |shape: &Self| {
            let all = shape.laid.borrow();
            all.last().map(|laid| (fits(laid), laid.lines.clone()))
        };
        if let Some((true, lines)) = last(self) {
            return lines;
        }
        self.measure(Some(width), window);
        last(self).map(|(_, lines)| lines).unwrap_or_default()
    }

    fn lay(&self, width: Option<Pixels>, system: &WindowTextSystem) -> Laid {
        let lines = self.cut_lines(width, system);
        let widest = lines.iter().map(|line| line.width().ceil()).max();
        // A text that was cut takes all the width there is: where it was cut depends on it.
        let cut = width.filter(|_| lines.len() > self.text.split('\n').count());
        let size = size(
            cut.or(widest).unwrap_or_default(),
            self.line_height * lines.len() as f32,
        );
        Laid { width, size, lines }
    }

    /// `text`, each line of it in one piece.
    fn shaped(
        &self,
        text: SharedString,
        runs: &[TextRun],
        system: &WindowTextSystem,
    ) -> Vec<WrappedLine> {
        let lines = system.shape_text(text, self.font_size, runs, None, None);
        lines
            .map(|lines| lines.into_iter().collect())
            .unwrap_or_default()
    }

    /// The lines of the text, cut to be at most `width` wide.
    fn cut_lines(&self, width: Option<Pixels>, system: &WindowTextSystem) -> Rc<Vec<WrappedLine>> {
        let whole = || Rc::new(self.shaped(self.text.clone(), &self.runs, system));
        let whole = self.whole.get_or_init(whole);
        let high = matches!(&self.end, Some(end) if whole.len() > end.lines);
        let wide = |width: &Pixels| high || whole.iter().any(|line| line.width() > *width);
        let (Some(width), Some(first)) = (width.filter(wide), self.runs.first()) else {
            return whole.clone();
        };
        let mut breaks = Breaks::new(&first.font, self.font_size, system);
        let cut = |width, breaks: &mut Breaks| {
            let (text, runs) = self.cut(whole, width, breaks, system);
            self.shaped(text.into(), &runs, system)
        };
        // A letter can have another form where its line ends, and be wider than it was in the whole
        // text. A line that has no room for that would lose its end, so all are cut again for a
        // narrower place. If that does not help, they stay as they were.
        let (mut narrow, mut lines) = (width, cut(width, &mut breaks));
        let mut out = breaks.out(&lines, width);
        for _ in 0..TRIES {
            let Some(widest) = out else {
                break;
            };
            narrow = (narrow * 0.9).min(narrow * (width / widest));
            let again = cut(narrow, &mut breaks);
            let left = breaks.out(&again, width);
            if left < out {
                (lines, out) = (again, left);
            }
        }
        Rc::new(lines)
    }

    /// The text with a line break in each place where it goes on to the next line, and its looks.
    /// It ends with the sign when it needs more lines than it may take.
    fn cut(
        &self,
        whole: &[WrappedLine],
        width: Pixels,
        breaks: &mut Breaks,
        system: &WindowTextSystem,
    ) -> (String, Vec<TextRun>) {
        let Some(End { lines, sign }) = &self.end else {
            return self.broken(&self.text, &self.runs, whole, width, breaks);
        };
        // The framework counts with one font, so what it leaves of the text can need more lines
        // still. Then it is told of a narrower place.
        let (mut room, mut tries) = (width, TRIES);
        loop {
            let (text, runs, from) = (self.text.clone(), &self.runs, TruncateFrom::End);
            let wrapper = &mut breaks.wrapper;
            let (text, runs) = wrapper.truncate_wrapped_line(text, room, *lines, sign, runs, from);
            let drawn = self.shaped(text.clone(), runs.as_ref(), system);
            let cut = self.broken(&text, runs.as_ref(), &drawn, width, breaks);
            let taken = cut.0.split('\n').count();
            if taken <= *lines || tries == 0 {
                return cut;
            }
            tries -= 1;
            room *= (*lines as f32 / taken as f32).min(0.9);
        }
    }

    /// `whole`, whose looks are `looks`, with a line break where each line of `width` ends; `drawn`
    /// is each line of it in one piece.
    /// Each letter counts with the width that it has in the text in one piece: in its own font, and
    /// in the form that its neighbours give it.
    fn broken(
        &self,
        whole: &SharedString,
        looks: &[TextRun],
        drawn: &[WrappedLine],
        width: Pixels,
        breaks: &mut Breaks,
    ) -> (String, Vec<TextRun>) {
        let mut runs = looks.to_vec();
        let mut text = String::with_capacity(whole.len());
        // The look that the last place is in, and where it ends in the text as it was.
        let mut look = 0;
        let Some(mut end) = looks.first().map(|run| run.len) else {
            return (whole.to_string(), runs);
        };
        let mut start = 0;
        let mut drawn = drawn.iter();
        for line in whole.split_inclusive('\n') {
            let mut from = 0;
            let widths = widths(line, drawn.next());
            for place in breaks.places(line, &widths, width) {
                text.push_str(&line[from..place]);
                text.push('\n');
                from = place;
                while end < start + from && look + 1 < looks.len() {
                    look += 1;
                    end += looks[look].len;
                }
                runs[look].len += 1;
            }
            text.push_str(&line[from..]);
            start += line.len();
        }
        (text, runs)
    }
}

/// How often a text is cut again when a line came out wider than its place, or when it has more
/// lines than it may.
const TRIES: usize = 4;

/// Two widths that are nearer than this are one: an element's sides are put on whole pixels.
const SAME: Pixels = px(1.0);

impl Known {
    /// What there is to know of `text`: what was `kept`, if that was of the same one.
    fn of(text: &SharedString, kept: Option<Self>) -> Self {
        kept.filter(|kept| kept.text == *text)
            .unwrap_or_else(|| Self {
                text: text.clone(),
                turned: turned(text),
                shape: None,
            })
    }

    /// The text with these looks: as it was laid out before, if they are the same.
    fn shape(
        &mut self,
        runs: Vec<TextRun>,
        font_size: Pixels,
        line_height: Pixels,
        end: Option<End>,
    ) -> Rc<Shape> {
        let kept = self.shape.take().filter(|shape| {
            (shape.font_size, shape.line_height) == (font_size, line_height)
                && shape.end == end
                && shape.runs == runs
        });
        let shape = kept.unwrap_or_else(|| {
            Rc::new(Shape {
                text: self.text.clone(),
                runs,
                font_size,
                line_height,
                end,
                whole: OnceCell::new(),
                laid: RefCell::default(),
            })
        });
        self.shape = Some(shape.clone());
        shape
    }
}

impl Lines {
    /// The text to lay out here; none where it is the framework's.
    fn shape(&self, id: &GlobalElementId, window: &mut Window) -> Option<Rc<Shape>> {
        let WrappedText { text, runs, .. } = &self.0;
        window.with_element_state(id, |kept, window| {
            let mut known = Known::of(text, kept);
            let style = window.text_style();
            let end = match (style.line_clamp, &style.text_overflow) {
                (None, None) => None,
                (Some(lines), Some(TextOverflow::Truncate(sign))) => {
                    let sign = sign.clone();
                    Some(End { lines, sign })
                }
                _ => return (None, known),
            };
            if !known.turned || style.white_space != WhiteSpace::Normal {
                return (None, known);
            }
            let rem = window.rem_size();
            let font_size = style.font_size.to_pixels(rem);
            let line_height = style.line_height.to_pixels(font_size.into(), rem);
            let runs = runs.clone();
            let runs = runs.unwrap_or_else(|| vec![style.to_run(text.len())]);
            let line_height = window.pixel_snap(line_height);
            let shape = known.shape(runs, font_size, line_height, end);
            (Some(shape), known)
        })
    }
}

impl Element for Lines {
    type RequestLayoutState = Drawn;
    type PrepaintState = Rc<Vec<WrappedLine>>;

    fn id(&self) -> Option<ElementId> {
        Some(self.0.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Drawn) {
        let Some(shape) = id.and_then(|id| self.shape(id, window)) else {
            let whole = WrappedText {
                text: self.0.text.clone(),
                runs: self.0.runs.take(),
                id: self.0.id.clone(),
                kept: self.0.kept,
            };
            let mut whole = whole.whole();
            return (whole.request_layout(window, cx), Drawn::Whole(whole));
        };
        let measured = shape.clone();
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, window, _| {
                let given = match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                };
                measured.measure(known.width.or(given), window)
            });
        (layout, Drawn::Lines(shape))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Drawn,
        window: &mut Window,
        cx: &mut App,
    ) -> Rc<Vec<WrappedLine>> {
        match drawn {
            Drawn::Whole(whole) => {
                whole.prepaint(window, cx);
                Rc::default()
            }
            Drawn::Lines(shape) => shape.lines(bounds.size.width, window),
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        drawn: &mut Drawn,
        lines: &mut Rc<Vec<WrappedLine>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let shape = match drawn {
            Drawn::Whole(whole) => return whole.paint(window, cx),
            Drawn::Lines(shape) => shape,
        };
        let (align, height) = (window.text_style().text_align, shape.line_height);
        let mut origin = bounds.origin;
        for line in lines.iter() {
            // A glyph that cannot be drawn ends its line.
            let _ = line.paint_background(origin, height, align, Some(bounds), window, cx);
            let _ = line.paint(origin, height, align, Some(bounds), window, cx);
            origin.y += height;
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_uneven;
