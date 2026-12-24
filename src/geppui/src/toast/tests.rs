//! The toast: how its message is said.
use gpui::{
    Context, IntoElement, ParentElement, Render, Role, Styled, TestAppContext, Window,
    accesskit::Live, div,
};

use super::toast;
use crate::Announce;
use crate::testing::ViewTest;

/// A window with a toast of this message, or with none, and how it is asked to be said.
struct Page(Option<&'static str>, Option<Announce>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let note = self.0.map(|message| {
            let note = toast("note", message, 0.0);
            match self.1 {
                Some(how) => note.announce(how),
                None => note,
            }
        });
        div().size_full().children(note)
    }
}

#[gpui::test]
fn a_toast_is_a_status_that_is_said_when_it_comes_or_changes(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (800.0, 600.0), |_, _| Page(None, None));
    assert!(!view.exists("note"));
    for message in ["Saved", "Copied"] {
        view.update(|page, _, cx| {
            page.0 = Some(message);
            cx.notify();
        });
        let shown = view.elements();
        let note = shown.iter().find(|e| e.id == "note").expect("the toast");
        assert_eq!(note.name.as_deref(), Some(message));
        assert_eq!(
            (note.role, note.live),
            (Some(Role::Status), Some(Live::Polite))
        );
    }
    // Another element says it.
    view.update(|page, _, cx| {
        page.1 = Some(Announce::Quiet);
        cx.notify();
    });
    let shown = view.elements();
    let note = shown.iter().find(|e| e.id == "note").expect("the toast");
    assert_eq!(note.live, Some(Live::Off));
}
