//! What a person does in a text that is shown: opens and copies code, and scrolls it to the side.
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, ScrollDelta, ScrollEvent, StyleRefinement, Styled,
    TestAppContext, Window, div, point, px, size,
};

use super::limits::LOOKED_AT;
use super::parts::keeps_lines;
use super::sideways::Sideways;
use super::tests_parts::{code, read};
use super::{Reader, RichText};
use crate::automation::Shown;
use crate::scrollbar::ScrollTarget;
use crate::testing::{ViewTest, counted};
use crate::{FlowPart, FlowParts, FlowState, PartKey, TabWay, button, flow, layers, rich_text};

/// One text as the parts of a flow, with those of which it was asked for a key and for a height, and
/// whether it says where Tab stops.
struct One(RichText, Asked, bool);

type Asked = Rc<[RefCell<Vec<usize>>; 2]>;

impl FlowParts for One {
    fn count(&self) -> usize {
        self.0.count()
    }
    fn key(&self, index: usize) -> PartKey {
        self.1[0].borrow_mut().push(index);
        self.0.key(index).into()
    }
    fn height(&self, index: usize, width: f32) -> f32 {
        self.1[1].borrow_mut().push(index);
        self.0.height(index, width)
    }
    fn render(&self, part: &FlowPart, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        Some(self.0.render(part.index, window, cx))
    }
    fn revision(&self) -> u64 {
        self.0.revision()
    }
    fn stop(&self, among: Range<usize>, way: TabWay) -> Option<usize> {
        self.0.stop(among, way).filter(|_| self.2)
    }
    fn focus(
        &self,
        index: usize,
        way: TabWay,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        self.0.focus(index, way, window, cx)
    }
}

/// A view with a text that grows.
pub(super) struct Page {
    pub text: RichText,
    reader: Reader,
    pub state: FlowState,
    is_flow: bool,
    /// Whether the flow knows the controls of what is not built.
    pub tells: bool,
    asked: Asked,
    /// How many times it was drawn.
    drawn: usize,
}

impl Page {
    pub fn new(is_flow: bool, text: &str) -> Self {
        let mut page = Self {
            text: RichText::new("page"),
            reader: Reader::new(),
            state: FlowState::new(),
            is_flow,
            tells: false,
            asked: Rc::default(),
            drawn: 0,
        };
        page.read(text);
        page
    }

    pub fn push(&mut self, piece: &str, cx: &mut Context<Self>) {
        self.read(piece);
        cx.notify();
    }

    fn read(&mut self, piece: &str) {
        self.reader.push(piece);
        let first = self.reader.read();
        let blocks = self.reader.blocks()[first..].iter().cloned();
        self.text.set_from(first, blocks);
        self.text.set_cut(self.reader.is_cut());
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn += 1;
        let text = if self.is_flow {
            let parts = Rc::new(One(self.text.clone(), self.asked.clone(), self.tells));
            let held = self.text.focused(window, cx);
            let text = flow("flow", &self.state, parts).holds(held);
            div().flex_1().min_h_0().child(text)
        } else {
            div().child(rich_text(&self.text))
        };
        div()
            .on_key_down(|e: &KeyDownEvent, window, cx| {
                match (e.keystroke.key.as_str(), e.keystroke.modifiers.shift) {
                    ("tab", false) => layers::focus_next(window, cx),
                    ("tab", true) => layers::focus_previous(window, cx),
                    _ => {}
                }
            })
            .size_full()
            .flex()
            .flex_col()
            .child(button("before").label("Before"))
            .child(text)
            .child(button("after").label("After"))
    }
}

/// `text` in a column of 400px.
pub(super) fn open(cx: &mut TestAppContext, text: &str) -> ViewTest<Page> {
    let text = text.to_owned();
    ViewTest::open(&mut counted(cx), (400.0, 600.0), move |_, _| {
        Page::new(false, &text)
    })
}

/// The same in a flow.
pub(super) fn open_flow(cx: &mut TestAppContext, text: &str) -> ViewTest<Page> {
    let text = text.to_owned();
    ViewTest::open(&mut counted(cx), (400.0, 600.0), move |_, _| {
        Page::new(true, &text)
    })
}

pub(super) fn shown(view: &mut ViewTest<Page>, id: &str) -> Shown {
    let found = view.elements().into_iter().find(|shown| shown.id == *id);
    found.unwrap_or_else(|| panic!("nothing has the id {id}"))
}

pub(super) fn name(view: &mut ViewTest<Page>, id: &str) -> String {
    shown(view, id).name.unwrap_or_default().to_string()
}

fn clipboard(view: &mut ViewTest<Page>) -> String {
    let item = view.cx().read_from_clipboard();
    item.and_then(|item| item.text()).unwrap_or_default()
}

/// How many rows of code show, by their height.
fn rows(view: &mut ViewTest<Page>, id: &str) -> usize {
    let value = shown(view, id).value.unwrap_or_default();
    value.split('\n').count()
}

#[gpui::test]
fn long_code_is_folded_and_says_how_long_it_is(cx: &mut TestAppContext) {
    let mut view = open(cx, &code(24));
    assert!(!view.exists("page-fold-0"));
    assert_eq!(name(&mut view, "page-copy-0"), "Copy");
    let mut view = open(cx, &code(25));
    assert_eq!(rows(&mut view, "page-lines-0"), 24);
    assert_eq!(name(&mut view, "page-fold-0"), "Show all 25 lines");
    assert_eq!(name(&mut view, "page-copy-0"), "Copy all 25 lines");
    let folded = view.bounds("page-lines-0").size.height;
    assert_eq!(shown(&mut view, "page-fold-0").states, ["collapsed"]);
    view.click("page-fold-0");
    assert_eq!(rows(&mut view, "page-lines-0"), 25);
    assert_eq!(name(&mut view, "page-fold-0"), "Show 24 lines");
    assert_eq!(name(&mut view, "page-copy-0"), "Copy all 25 lines");
    assert_eq!(shown(&mut view, "page-fold-0").states, ["expanded"]);
    let open = view.bounds("page-lines-0").size.height;
    assert_eq!(open - folded, px(18.0));
    view.click("page-fold-0");
    assert_eq!(rows(&mut view, "page-lines-0"), 24);
}

#[gpui::test]
fn code_that_grows_says_its_lines_and_stays_open(cx: &mut TestAppContext) {
    let mut view = open(cx, "a\n\n```\n");
    let numbers = |view: &mut ViewTest<Page>| {
        let ids = ["page-copy-1", "page-fold-1"];
        ids.map(|id| {
            if view.exists(id) {
                name(view, id)
            } else {
                String::new()
            }
        })
    };
    let lines = "word\n".repeat(24);
    view.update(|page, _, cx| page.push(&lines, cx));
    assert_eq!(numbers(&mut view), ["Copy", ""]);
    // Up to more blocks than one.
    let mut now = 24;
    for count in [25, 26, 90, 200] {
        let lines = "word\n".repeat(count - now);
        now = count;
        view.update(|page, _, cx| page.push(&lines, cx));
        assert_eq!(
            numbers(&mut view),
            [
                format!("Copy all {count} lines"),
                format!("Show all {count} lines")
            ]
        );
        assert_eq!(rows(&mut view, "page-lines-1"), 24);
    }
    view.click("page-fold-1");
    assert_eq!(numbers(&mut view)[1], "Show 24 lines");
    assert!(view.exists("page-lines-4"));
    view.update(|page, _, cx| page.push("word\nword\n```\nb", cx));
    assert_eq!(numbers(&mut view), ["Copy all 202 lines", "Show 24 lines"]);
    assert!(view.exists("page-lines-4") && view.exists("page-5"));
}

#[gpui::test]
fn a_press_copies_the_whole_code_and_says_so_for_a_while(cx: &mut TestAppContext) {
    let mut view = open(cx, &format!("a\n\n{}", code(100)));
    assert_eq!(clipboard(&mut view), "");
    view.click("page-copy-1");
    let lines: Vec<String> = (1..=100).map(|line| format!("line {line}")).collect();
    assert_eq!(clipboard(&mut view).trim_end(), lines.join("\n"));
    let said = shown(&mut view, "page-copy-1-said");
    assert_eq!(said.name.as_deref(), Some("Copied"));
    assert_eq!(said.live, Some(gpui::accesskit::Live::Polite));
    view.advance(Duration::from_millis(1900));
    assert!(view.exists("page-copy-1-said"));
    // A second press starts the time again.
    view.click("page-copy-1");
    view.advance(Duration::from_millis(1900));
    assert!(view.exists("page-copy-1-said"));
    view.advance(Duration::from_millis(200));
    assert!(!view.exists("page-copy-1-said"));
    view.assert_quiet();
}

#[gpui::test]
fn the_keyboard_goes_through_the_controls_of_a_code(cx: &mut TestAppContext) {
    let wide = format!("```\n{}\n{}```\n", "x".repeat(200), "y\n".repeat(30));
    let mut view = open(cx, &format!("{}{wide}", code(2)));
    view.click("before");
    let mut stops = Vec::new();
    for _ in 0..4 {
        view.press("tab");
        stops.extend(view.focused_control());
    }
    // The first code has nothing to scroll.
    let own = ["page-copy-0", "page-copy-1", "page-lines-1", "page-fold-1"];
    assert_eq!(stops, own);
    view.press("shift-tab");
    let at = |view: &mut ViewTest<Page>| {
        view.read(|page, _| page.text.shown.borrow().codes[&1].side.at())
    };
    assert_eq!(at(&mut view), px(0.0));
    view.press("right");
    assert_eq!(at(&mut view), px(40.0));
    view.press("right left left");
    assert_eq!(at(&mut view), px(0.0));
    view.press("tab enter");
    assert_eq!(rows(&mut view, "page-lines-1"), 31);
    // It goes on from where the rest begins, and the next stop is the control again.
    assert_eq!(view.focused_control().as_deref(), Some("page-lines-1"));
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("page-fold-1"));
    view.press("space");
    assert_eq!(rows(&mut view, "page-lines-1"), 24);
    assert_eq!(view.focused_control().as_deref(), Some("page-fold-1"));
}

/// The program does not say which parts have a control and are not built: Tab goes to the next one that
/// is, or out of the text, and always has a control on screen.
#[gpui::test]
fn the_keyboard_is_never_lost_in_a_long_text(cx: &mut TestAppContext) {
    let far = paragraphs(60);
    let near = code(30);
    let mut view = open_flow(cx, &format!("{near}{near}{far}{near}{far}{near}"));
    view.click("before");
    for (key, end) in [("tab", "after"), ("shift-tab", "before")] {
        let mut on = Vec::new();
        while on.last().is_none_or(|on| on != end) {
            view.press(key);
            let own = view.focused_control().map(String::from);
            let own = own.unwrap_or_else(|| panic!("the keyboard is lost after {on:?}"));
            assert!(view.exists(&own), "{own} is not there after {on:?}");
            on.push(own);
            assert!(on.len() < 20, "{on:?}");
        }
        assert!(on.len() > 2, "{on:?}");
    }
    // One that was scrolled out of view goes on having it, and the next is that after it.
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("page-copy-0"));
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    assert!(view.bounds("page-copy-0").bottom() < view.bounds("before").top());
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("page-fold-0"));
    assert!(view.bounds("page-fold-0").top() >= view.bounds("before").bottom());
}

#[gpui::test]
fn a_text_says_which_part_has_the_keyboard(cx: &mut TestAppContext) {
    // Open, the code is in two parts: the copy is in the first, the control that folds it in the last.
    let mut view = open(cx, &format!("a\n\n{}", code(100)));
    view.click("page-fold-1");
    view.click("before");
    let mut parts = Vec::new();
    for _ in 0..4 {
        parts.push(view.update(|page, window, cx| page.text.focused(window, cx)));
        view.press("tab");
    }
    assert_eq!(parts, [None, Some(1), Some(2), None]);
}

#[gpui::test]
fn all_blocks_of_a_code_go_to_the_side_together(cx: &mut TestAppContext) {
    let long = "x".repeat(300);
    let lines = format!("{}{long}\n{}", "a\n".repeat(70), "b\n".repeat(10));
    let mut view = open_flow(cx, &format!("```\n{lines}```\n\n| {long} |\n|--|\n"));
    view.click("page-fold-0");
    let side = |view: &mut ViewTest<Page>, first| {
        view.read(|page, _| {
            let shown = page.text.shown.borrow();
            let side = &shown.codes[&first].side;
            (side.at(), side.overflows())
        })
    };
    // Its first block has no long line, and says already that it scrolls.
    assert_eq!(side(&mut view, 0), (px(0.0), true));
    let wheel = |view: &mut ViewTest<Page>, x: f32, y: f32| {
        let position = view.bounds("page-lines-0").origin + point(px(50.0), px(20.0));
        view.cx().simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(x), px(y))),
            ..Default::default()
        });
        view.settle();
    };
    let before = view.shaped_lines();
    let top = view.bounds("page-lines-0").top();
    wheel(&mut view, -30.0, -10.0);
    assert_eq!(side(&mut view, 0).0, px(30.0));
    assert_eq!(view.bounds("page-lines-0").top(), top);
    // A step to the side lays out nothing.
    assert_eq!(view.shaped_lines(), before);
    // Up and down it is the flow that moves.
    wheel(&mut view, -10.0, -30.0);
    assert_eq!(side(&mut view, 0).0, px(30.0));
    assert_eq!(view.bounds("page-lines-0").top(), top - px(30.0));
    // The table has a place of its own.
    let table = view.read(|page, _| page.text.count() - 1);
    assert_eq!(side(&mut view, table).0, px(0.0));
    view.assert_quiet();
}

#[test]
fn a_code_goes_as_far_as_its_longest_line() {
    let room = |width: f32| gpui::Bounds::new(point(px(5.0), px(0.0)), size(px(width), px(18.0)));
    let side = Sideways::default();
    assert!(!side.overflows() && !side.go(px(10.0)));
    side.shows(room(100.0), px(12.0), px(100.4));
    assert!(!side.overflows());
    side.shows(room(100.0), px(12.0), px(250.0));
    side.shows(room(100.0), px(12.0), px(20.0));
    assert!(side.overflows());
    assert_eq!(side.max_offset(), point(px(150.0), px(0.0)));
    assert!(side.go(px(400.0)) && !side.go(px(1.0)));
    assert_eq!(side.offset(), point(px(-150.0), px(0.0)));
    // A wider place takes it back to where the line ends.
    side.shows(room(200.0), px(12.0), px(20.0));
    assert_eq!(side.at(), px(50.0));
    // Other lines, or letters of another size, say their width again. Until then it is as it was.
    side.changes();
    assert!(side.overflows());
    side.shows(room(200.0), px(12.0), px(210.0));
    assert_eq!(side.at(), px(10.0));
    side.shows(room(200.0), px(6.0), px(105.0));
    assert!(!side.overflows());
    side.set_offset(point(px(-90.0), px(0.0)));
    assert_eq!(side.at(), px(0.0));
}

/// So many paragraphs, each with its number.
pub(super) fn paragraphs(count: usize) -> String {
    (0..count).map(|at| format!("paragraph {at}\n\n")).collect()
}

#[gpui::test]
fn a_long_text_costs_what_is_in_view_of_it(cx: &mut TestAppContext) {
    let mut view = open_flow(cx, &paragraphs(2000));
    let few = view.shaped_lines();
    // The twenty paragraphs in view and the names of the two buttons.
    assert_eq!((few, view.elements().len()), (22, 23));
    // What comes at the end, out of view, lays out nothing.
    view.update(|page, _, cx| page.push("more", cx));
    assert_eq!(view.shaped_lines(), few);
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    let before = view.shaped_lines();
    view.update(|page, _, cx| page.push(" and more", cx));
    assert_eq!(view.shaped_lines() - before, 1);
    view.assert_quiet();
}

/// A program passes on what the reader says before each frame, also when nothing came.
#[test]
fn a_piece_costs_the_end_of_the_text_alone() {
    let (text, mut reader) = (RichText::new("text"), Reader::new());
    // The bytes that are gone through besides those of the codes that changed, and the revision.
    let mut push = |piece: &str| {
        reader.push(piece);
        let first = reader.read();
        let blocks = reader.blocks()[first..].to_vec();
        let codes = blocks.iter().filter(|block| keeps_lines(block));
        let given = codes.map(|block| block.text.len()).sum::<usize>();
        LOOKED_AT.set(0);
        text.set_from(first, blocks);
        (LOOKED_AT.get() - given, text.revision())
    };
    push(&format!("{}```\n{}w", paragraphs(9), "word\n".repeat(1000)));
    // Of code that is folded, the first 24 lines.
    let (more, revision) = push("o");
    assert_eq!(more, 24 * "word\n".len() - 1);
    assert_eq!(push(""), (0, revision));
    text.shown.borrow_mut().codes.entry(9).or_default().is_open = true;
    let (more, open) = push("r");
    assert_eq!((more, open > revision), (0, true));
    assert_eq!([push("d"), push("")], [(0, open); 2]);
    // Another line is another height, which a flow sees when it draws the end.
    assert_eq!(push("\nw").1, open);
    // What comes after the code ends that.
    assert!(push("\n```\n\na").1 > open);
}

#[gpui::test]
fn a_letter_more_asks_for_the_parts_in_view_alone(cx: &mut TestAppContext) {
    let code = "word\n".repeat(1000);
    let mut view = open_flow(cx, &format!("{}```\n{code}w", paragraphs(300)));
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    view.click("page-fold-300");
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    let mut asked = |piece: &str| {
        view.update(|page, _, cx| {
            page.asked
                .iter()
                .for_each(|asked| asked.borrow_mut().clear());
            page.push(piece, cx);
        });
        view.read(|page, _| [0, 1].map(|what| page.asked[what].take()))
    };
    // The key of the block in view and of the one that has the keyboard since the code was opened, and
    // no height.
    assert_eq!(
        [asked("o"), asked("")],
        [[vec![315, 300], vec![]], [vec![315, 300], vec![]]]
    );
    // So it is with another line. A paragraph after the code is another part: each is asked for its key.
    assert_eq!(asked("\nw"), [vec![315, 300], vec![]]);
    assert!(asked("\n```\n\na")[0].len() > 300);
}

#[test]
fn a_text_knows_its_own_controls_alone() {
    let texts = ["m-1", "m-12"].map(|id| {
        let text = RichText::new(id);
        text.set_from(0, read(&format!("a\n\n{}", code(100))));
        text
    });
    let part = |id: &str| [0, 1].map(|text: usize| texts[text].part_of(id));
    for control in ["copy", "lines", "fold"] {
        assert_eq!(part(&format!("m-1-{control}-1")), [Some(1), None]);
        assert_eq!(part(&format!("m-12-{control}-1")), [None, Some(1)]);
        assert_eq!(part(&format!("m-1-{control}-0")), [None; 2]);
        assert_eq!(part(&format!("m-1-{control}-2")), [None; 2]);
    }
    for other in [
        "m-1-1",
        "m-1-end",
        "m-1-lines-1-bar",
        "m-1-x-copy-1",
        "copy-1",
    ] {
        assert_eq!(part(other), [None; 2]);
    }
}

#[gpui::test]
fn code_that_grows_lays_out_its_end_alone(cx: &mut TestAppContext) {
    let mut view = open_flow(cx, "```rust\n");
    let lines: String = (0..400)
        .map(|line| format!("let a{line} = {line};\n"))
        .collect();
    view.update(|page, _, cx| page.push(&lines, cx));
    view.click("page-fold-0");
    view.update(|page, _, cx| {
        page.state.scroll_to_end();
        cx.notify();
    });
    let before = view.shaped_lines();
    view.update(|page, _, cx| page.push("let b = 1;", cx));
    assert_eq!(view.shaped_lines() - before, 1);
    // The block that the piece went to, and the control that is below it, are all that changed.
    let keys = view.read(|page, _| (page.text.count(), page.text.key(6)));
    assert_eq!(keys, (7, 6));
}

/// The text, and another view beside it. Each is drawn again only when something in it changed.
struct Two {
    page: Entity<Page>,
    beside: Entity<Beside>,
}

struct Beside;

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Render for Two {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let half = || StyleRefinement::default().w(px(400.0)).h_full();
        let page = self.page.clone().cached(half());
        let beside = self.beside.clone().cached(half());
        div().size_full().flex().child(page).child(beside)
    }
}

/// The framework forgets the lines of a view that a frame passed over. Those of a text are held.
#[gpui::test]
fn a_text_that_a_frame_passed_over_is_not_laid_out_again(cx: &mut TestAppContext) {
    let text = format!("{}{}", paragraphs(9), code(20));
    let mut view = ViewTest::open(&mut counted(cx), (800.0, 600.0), |_, cx| Two {
        page: cx.new(|_| Page::new(false, &text)),
        beside: cx.new(|_| Beside),
    });
    let before = view.shaped_lines();
    let drawn = |view: &mut ViewTest<Two>| view.update(|two, _, cx| two.page.read(cx).drawn);
    let was = drawn(&mut view);
    LOOKED_AT.set(0);
    view.update(|two, _, cx| two.beside.update(cx, |_, cx| cx.notify()));
    assert_eq!(drawn(&mut view), was);
    view.update(|two, _, cx| two.page.update(cx, |_, cx| cx.notify()));
    assert_eq!(drawn(&mut view), was + 1);
    // Nor are the names of the buttons and of the language.
    assert_eq!(view.shaped_lines(), before);
    // Those of code are not even read again.
    assert_eq!(LOOKED_AT.get(), 0);
}

#[gpui::test]
fn a_change_of_the_parts_has_a_number_of_its_own(cx: &mut TestAppContext) {
    let mut view = open(cx, &code(30));
    let mut seen = view.read(|page, _| page.text.revision());
    let mut note = |view: &mut ViewTest<Page>| {
        let now = view.read(|page, _| page.text.revision());
        now > std::mem::replace(&mut seen, now)
    };
    // The number of parts stays, and what they show does not.
    view.click("page-fold-0");
    assert!(note(&mut view));
    view.update(|page, _, cx| page.push("a", cx));
    assert!(note(&mut view));
    view.update(|page, _, _| page.text.set_cut(true));
    assert!(note(&mut view));
    view.update(|page, _, _| page.text.set_cut(true));
    assert!(!note(&mut view));
    // A paragraph that gets longer is the same part.
    view.update(|page, _, _| page.text.set_cut(false));
    assert!(note(&mut view));
    view.update(|page, _, cx| page.push(" longer", cx));
    assert!(!note(&mut view));
}

/// What a flow goes by to look for the heights again.
#[test]
fn a_code_that_is_higher_has_another_number() {
    let text = RichText::new("text");
    let number = |source: String| {
        text.set_from(0, read(&source));
        text.revision()
    };
    // At the end it gets longer as a paragraph does, until it has the control that shows the rest.
    let short = number(code(3));
    assert_eq!(number(code(24)), short);
    let folded = number(code(25));
    assert!(folded > short);
    assert_eq!(number(code(40)), folded);
    // What is below one moves with it.
    let before = number(code(3) + "\nbelow");
    assert!(number(code(4) + "\nbelow") > before);
}

/// Nothing above it says what it is, or copies it.
#[gpui::test]
fn a_table_begins_with_its_first_row(cx: &mut TestAppContext) {
    let mut view = open(cx, "| a |\n|---|\n");
    let above = view.bounds("before").bottom();
    assert_eq!(view.bounds("page-lines-0").top(), above);
}

#[gpui::test]
fn code_that_is_open_shows_the_lines_that_it_did_not(cx: &mut TestAppContext) {
    let mut view = open(cx, &code(40));
    let before = view.shaped_lines();
    view.click("page-fold-0");
    // The block is laid out with all its lines, of which the framework still has the first.
    let more = view.shaped_lines() - before;
    assert!(more >= 16, "{more} lines");
}

#[gpui::test]
fn a_code_scrolls_no_further_than_what_it_is_now(cx: &mut TestAppContext) {
    let wide = |width: usize| read(&format!("```\n{}\n```\n", "x".repeat(width)));
    let mut view = open(cx, "");
    let mut set = |width: usize| {
        view.update(|page, _, cx| {
            page.text.set_from(0, wide(width));
            cx.notify();
        });
        // Nothing else draws the text again before the keys go through it.
        view.update(|_, window, cx| {
            for _ in 0..3 {
                layers::focus_next(window, cx);
            }
        });
        let shown = view.read(|page, _| page.text.shown.borrow().codes[&0].side.overflows());
        let on = view.focused_control();
        view.update(|_, window, cx| window.blur(cx));
        (shown, on.map(String::from).unwrap_or_default())
    };
    assert_eq!(set(200), (true, "page-lines-0".into()));
    assert_eq!(set(5), (false, "after".into()));
}

#[gpui::test]
fn the_bar_moves_the_code(cx: &mut TestAppContext) {
    let mut view = open(cx, &format!("```\n{}\n```\n", "x".repeat(300)));
    let place = view.bounds("page-lines-0");
    let y = place.bottom() - px(5.0);
    let at = |x: f32| point(place.left() + px(x), y);
    let cx = view.cx();
    cx.simulate_mouse_down(at(40.0), gpui::MouseButton::Left, Default::default());
    cx.simulate_mouse_move(at(90.0), gpui::MouseButton::Left, Default::default());
    cx.simulate_mouse_up(at(90.0), gpui::MouseButton::Left, Default::default());
    view.settle();
    let side = view.read(|page, _| page.text.shown.borrow().codes[&0].side.at());
    assert!(side > px(0.0));
}
