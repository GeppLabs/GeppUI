//! What the title of a dialog takes, and what is told of a longer one.
use gpui::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext, Window, div,
    px,
};

use crate::testing::ViewTest;
use crate::{AutomationId, dialog};

/// A window with a dialog of this title, whose content is so high.
struct Page(SharedString, f32);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let content = div().automation_id("content").w_full().h(px(self.1));
        let ask = dialog("ask", self.0.clone()).child(content);
        div().automation_id("page").size_full().child(ask)
    }
}

/// The title's lines, the close button and the content of a dialog that is not cut.
#[track_caller]
fn has_its_place(view: &mut ViewTest<Page>, lines: f32) {
    let (panel, close, content) = (
        view.bounds("ask"),
        view.bounds("ask-close"),
        view.bounds("content"),
    );
    assert_eq!(close.size.width, px(32.0));
    assert_eq!(close.right(), panel.right() - px(1.0 + 22.0));
    // Each line is 28px high, and the button beside them 32.
    let row = (28.0 * lines).max(32.0);
    assert_eq!(panel.size.height, px(2.0 + 18.0 + row + 100.0 + 18.0));
    assert_eq!(content.top(), panel.top() + px(1.0 + 18.0 + row));
    let page = view.bounds("page");
    assert!(panel.is_contained_within(&page), "{panel:?} in {page:?}");
}

#[gpui::test]
fn a_long_title_takes_three_lines_at_most(cx: &mut TestAppContext) {
    let title = "The name of a file that is longer than a line";
    let mut view = ViewTest::open(cx, (800.0, 260.0), |_, _| Page(title.into(), 100.0));
    has_its_place(&mut view, 2.0);
    assert!(!view.exists("ask-title"), "all of it is shown");
    // Three lines have room for 90 letters.
    let letters = [95, 400].map(|count| "a".repeat(count));
    let hebrew = "\u{5d0}".repeat(400);
    let words = [
        "folder of a path ".repeat(24),
        "\u{5dc}\u{5d0} ".repeat(130),
    ];
    for title in letters.into_iter().chain([hebrew]).chain(words) {
        let title = SharedString::from(title);
        view.update(|page, _, cx| {
            page.0 = title.clone();
            cx.notify();
        });
        has_its_place(&mut view, 3.0);
        // The rest is in its tooltip, and assistive technology is told all of it.
        assert!(view.exists("ask-title"), "{title}");
        let shown = view.elements();
        let ask = shown.iter().find(|shown| shown.id == "ask");
        let name = ask.and_then(|ask| ask.name.clone());
        assert_eq!(name.as_ref(), Some(&title));
    }
}
