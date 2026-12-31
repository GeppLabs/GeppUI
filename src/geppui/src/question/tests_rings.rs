//! What a program can do with a ring of its own, and what a question shows of it.
use std::rc::Rc;

use gpui::{
    Bounds, Hsla, IntoElement, ParentElement, Pixels, ScaledPixels, Styled, TestAppContext, div, px,
};

use super::tests::{More, Page, WAIT, asked, is_open, noted, set};
use crate::testing::ViewTest;
use crate::{AutomationId, Ring, Theme, ThemeName};

/// The colour of the theme's ring, and that of the program's: nothing else has one of them.
const RING: Hsla = Hsla {
    h: 0.83,
    s: 1.0,
    l: 0.5,
    a: 1.0,
};
const OWN: Hsla = Hsla { h: 0.5, ..RING };

/// A box at `place`, or where it falls, with a ring around it that goes with what has the focus,
/// whatever that is and whatever the last input was.
fn boasts(id: &'static str, place: Option<Bounds<Pixels>>) -> More {
    Rc::new(move |window, cx| {
        let own = div().automation_id(id).size(px(20.0)).child("own");
        let own = match place {
            Some(at) => own
                .absolute()
                .left(at.left())
                .top(at.top())
                .w(at.size.width)
                .h(at.size.height),
            None => own,
        };
        let Some(focus) = window.focused(cx) else {
            return own.into_any_element();
        };
        let ring = Ring::whatever_came(&focus, px(2.0), window, cx).color(OWN);
        ring.around(own).into_any_element()
    })
}

/// Each box in `color`: where it is, and its place in the order of painting.
fn painted(view: &mut ViewTest<Page>, color: Hsla) -> Vec<(Bounds<ScaledPixels>, u32)> {
    view.update(|_, window, _| {
        let quads = window.painted_quads().into_iter();
        let quads = quads.filter(|own| own.border_color == color || own.background == color.into());
        quads.map(|own| (own.bounds, own.order)).collect()
    })
}

/// The place of `id` with a ring around it.
fn around(view: &mut ViewTest<Page>, id: &str) -> Bounds<ScaledPixels> {
    let scale = view.update(|_, window, _| window.scale_factor());
    view.bounds(id).dilate(px(3.0)).scale(scale)
}

#[gpui::test]
fn no_ring_of_the_program_is_that_of_an_answer(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.update_appearance(|appearance| {
        let ring = RING;
        appearance.register_theme(
            "ringed",
            Theme {
                ring,
                ..Theme::light()
            },
        );
        appearance.set_theme(ThemeName::custom("ringed"));
    });
    let accept = view.bounds("ask-accept");
    set(&mut view, |page| {
        page.choice = Some(boasts("within", None));
        page.around[1] = Some(boasts("behind-it", Some(accept)));
    });
    // The pointer came last: the answers show no ring, whatever the program shows.
    view.hover("ask-subject");
    assert!(painted(&mut view, RING).is_empty());
    let within = around(&mut view, "within");
    let own = painted(&mut view, OWN);
    assert!(own.iter().any(|(at, _)| at.is_contained_within(&within)));
    // What the program draws at the place of the answer is under the question.
    let scale = view.update(|_, window, _| window.scale_factor());
    let accept = accept.scale(scale);
    let ground = view.read(|_, cx| crate::theme(cx).elevated);
    let grounds = painted(&mut view, ground).into_iter();
    let mut grounds = grounds.filter(|(at, _)| accept.is_contained_within(at));
    let ground = grounds.next().map(|(_, order)| order);
    let behind: Vec<_> = own
        .iter()
        .filter(|(at, _)| !at.is_contained_within(&within))
        .map(|(_, order)| Some(*order))
        .collect();
    assert!(!behind.is_empty() && behind.iter().all(|order| *order < ground));
    // With a key the answer that has the focus has the ring of the theme, and the other one none, not
    // when it can be given either.
    let refuse = around(&mut view, "ask-refuse");
    view.press("f12");
    for open in [false, true] {
        if open {
            view.advance(WAIT);
        }
        assert_eq!(is_open(&mut view), open);
        assert_eq!(view.focused_control().as_deref(), Some("ask-refuse"));
        let rings = painted(&mut view, RING);
        assert!(!rings.is_empty());
        assert!(rings.iter().all(|(at, _)| at.is_contained_within(&refuse)));
    }
    assert_eq!(noted(&view), [""; 0], "nothing was answered");
}
