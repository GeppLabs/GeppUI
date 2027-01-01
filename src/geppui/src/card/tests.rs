use gpui::{
    Context, IntoElement, ParentElement, Pixels, Render, Role, SharedString, Styled,
    TestAppContext, Window, div, px,
};

use super::{bubble, card};
use crate::testing::ViewTest;
use crate::{AutomationId, badge, button, wrapped_text};

const WIDTH: Pixels = px(300.0);

/// A card with two buttons and a bubble below it, in a column of this width.
struct Page {
    title: SharedString,
    says: SharedString,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let say = |id: &'static str| button(id).label(id).height(28.0, 10.0);
        let content = div().automation_id("content").h(px(40.0));
        div()
            .w(WIDTH)
            .child(
                card("card", self.title.clone())
                    .state(badge("Waiting").id("state"))
                    .button(say("Deny"))
                    .button(say("Allow"))
                    .child(content),
            )
            .child(bubble("bubble", "You").child(wrapped_text(self.says.clone())))
    }
}

fn open(cx: &mut TestAppContext, title: &'static str, says: &'static str) -> ViewTest<Page> {
    ViewTest::open(cx, (400.0, 600.0), move |_, _| Page {
        title: title.into(),
        says: says.into(),
    })
}

#[gpui::test]
fn a_card_has_its_title_its_content_and_its_buttons_one_below_the_other(cx: &mut TestAppContext) {
    let long = "A title that is much longer than what a card of this width has room for in a line";
    // What turns the text after it is a mark, in the name too.
    let turned = "Run \u{202e}txt.exe";
    for (title, name) in [
        ("Run a command", "Run a command"),
        (long, long),
        (turned, "Run \u{fffd}txt.exe"),
    ] {
        let mut view = open(cx, title, "Yes");
        let [card, state, content, deny, allow] =
            ["card", "state", "content", "card::Deny", "card::Allow"].map(|id| view.bounds(id));
        assert_eq!(card.size.width, WIDTH);
        // The state is whole at the end of the line, whatever the title is.
        assert_eq!(state.right(), card.right() - px(13.0));
        assert!(state.bottom() <= content.top());
        assert_eq!(content.size.width, WIDTH - px(26.0));
        assert!(content.bottom() < deny.top());
        assert!(deny.right() < allow.left());
        assert_eq!(allow.right(), card.right() - px(13.0));
        let shown = view.elements();
        let own = shown.iter().find(|own| own.id == "card").expect("shown");
        assert_eq!(
            (own.role, own.name.as_deref()),
            (Some(Role::Group), Some(name))
        );
    }
}

/// What sticks out of the line of the buttons would take a press that the line does not hear.
struct Wide;

impl Render for Wide {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let long =
            "A label that is much longer than what a card of this width has room for in a line";
        let own = |id: &'static str| button(id).label(long);
        let own = card("card", "Go on?")
            .button(button("short").label("No"))
            .button(own("long"))
            .button(own("widest").max_width(500.0))
            .button(own("fixed").width(500.0));
        div().w(WIDTH).child(own)
    }
}

#[gpui::test]
fn no_button_is_wider_than_its_card(cx: &mut TestAppContext) {
    let mut view = ViewTest::open(cx, (700.0, 400.0), |_, _| Wide);
    let card = view.bounds("card");
    let mut above = px(0.0);
    for id in ["card::short", "card::long", "card::widest", "card::fixed"] {
        let own = view.bounds(id);
        assert_eq!(own.right(), card.right() - px(13.0), "{id}");
        assert!(own.top() >= above, "{id} has a line of its own");
        above = own.bottom();
        if id != "card::short" {
            assert_eq!(own.left(), card.left() + px(13.0), "{id}");
        }
    }
    let label = view.cx().debug_bounds("card::long-label");
    let label = label.expect("the button has a label");
    assert!(label.right() < view.bounds("card::long").right());
}

#[gpui::test]
fn a_bubble_is_as_wide_as_what_it_says_up_to_a_share(cx: &mut TestAppContext) {
    let mut view = open(cx, "Run", "Yes");
    let short = view.bounds("bubble");
    assert!(short.size.width < px(80.0));
    assert_eq!(short.right(), WIDTH);
    let long = "Something that takes several lines, since nobody says all of it in a few words, and \
                goes on for a while.";
    let mut view = open(cx, "Run", long);
    let wide = view.bounds("bubble");
    assert_eq!(wide.right(), WIDTH);
    assert!(wide.size.width <= WIDTH * 0.85 + px(0.5));
    assert!(wide.size.height > short.size.height);
    let shown = view.elements();
    let own = shown.iter().find(|own| own.id == "bubble").expect("shown");
    assert_eq!(own.name.as_deref(), Some("You"));
}
