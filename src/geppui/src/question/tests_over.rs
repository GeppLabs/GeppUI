//! That nothing comes over a question, that what is behind it is out of reach, and that two of them
//! never cover one another.
use std::rc::Rc;

use gpui::{
    AnyElement, AnyTooltip, App, AppContext, Context, Element, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, Modifiers, MouseButton, MouseMoveEvent,
    ParentElement, PromptLevel, PromptResponse, Render, SharedString, StatefulInteractiveElement,
    Styled, TestAppContext, Window, canvas, div, point, px,
};

use super::tests::{Log, More, Page, WAIT, asked, by_key, centre, noted, notes, page, set, wheel};
use super::{answer, question};
use crate::testing::{RenderProbe, ViewTest};
use crate::{
    AnchorHandle, AutomationId, Band, anchor_probe, button, dialog, layer, popover, scroll_area,
};

const NONE: [&str; 0] = [];

fn draws(what: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Option<More> {
    Some(Rc::new(what))
}

fn log_of(view: &ViewTest<Page>) -> Log {
    view.read(|page, _| page.log.clone())
}

fn ids(view: &mut ViewTest<Page>) -> Vec<SharedString> {
    view.layers().into_iter().map(|(id, _)| id).collect()
}

/// Answers the question once it can be, and says that it was heard.
#[track_caller]
fn can_be_answered(view: &mut ViewTest<Page>) {
    view.advance(WAIT);
    view.click("ask-accept");
    assert_eq!(noted(view), ["ask yes"]);
}

/// A layer over the whole window, in the highest band that a program can name.
fn cover(log: &Log) -> Option<More> {
    let log = log.clone();
    draws(move |window, _| {
        let cover = div().automation_id("cover").occlude().absolute();
        let cover = cover.top_0().left_0().w(window.viewport_size().width);
        let cover = cover.h(window.viewport_size().height);
        let cover = cover.on_mouse_down(MouseButton::Left, notes("cover", &log));
        layer("cover", Band::new(u8::MAX), cover).into_any_element()
    })
}

#[gpui::test]
fn no_layer_is_above_it(cx: &mut TestAppContext) {
    for place in [0, 1] {
        // One that is open before it, and one that opens later.
        for is_first in [true, false] {
            let mut view = page(cx);
            let cover = cover(&log_of(&view));
            if is_first {
                set(&mut view, |page| page.around[place] = cover.clone());
                view.click("behind");
                assert_eq!(noted(&view), ["cover"]);
            }
            set(&mut view, |page| page.asks.push("ask"));
            set(&mut view, |page| page.around[place] = cover);
            assert_eq!(ids(&mut view), ["cover", "ask"]);
            can_be_answered(&mut view);
            view.click("behind");
            assert_eq!(noted(&view), ["cover"]);
        }
    }
}

/// A dialog that a program shows later takes the focus, but does not keep it.
#[gpui::test]
fn a_dialog_that_opens_later_stands_behind_it(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    let log = log_of(&view);
    view.advance(WAIT);
    let later = draws(move |_, _| {
        let later = dialog("later", "Later").on_dismiss(notes_dismissed(&log));
        let yes = button("later-yes").label("Yes");
        later.child(yes).into_any_element()
    });
    set(&mut view, |page| page.around[1] = later);
    assert_eq!(ids(&mut view), ["later", "ask"]);
    assert_eq!(view.focused_control().as_deref(), Some("ask-refuse"));
    view.press("tab");
    assert_eq!(view.focused_control().as_deref(), Some("ask-accept"));
    view.press("enter");
    view.click("behind");
    assert_eq!(noted(&view), NONE, "the dialog is not dismissed either");
    can_be_answered(&mut view);
    // It has the keys again.
    view.press("escape");
    assert!(noted(&view).contains(&"dismissed".to_owned()));
}

fn notes_dismissed(log: &Log) -> impl Fn(&mut Window, &mut App) + use<> {
    let log = log.clone();
    move |_, _| log.borrow_mut().push("dismissed".into())
}

/// The program draws it where it wants, and it stands in the window itself.
#[gpui::test]
fn one_that_a_dialog_or_a_popover_asks_covers_the_window(cx: &mut TestAppContext) {
    let own = |log: &Log| {
        let does = |what: &'static str| {
            let log = log.clone();
            move |_: &mut Window, _: &mut App| log.borrow_mut().push(what.into())
        };
        let (no, yes) = (answer("No", does("ask no")), answer("Yes", does("ask yes")));
        question("ask", "Share it?", no, yes)
    };
    let mut view = asked(cx);
    let place = view.bounds("ask");
    let anchor = AnchorHandle::default();
    let log = log_of(&view);
    let (popover_log, probe) = (log.clone(), anchor.clone());
    let kinds: [(&str, Option<More>); 2] = [
        (
            "around",
            draws(move |_, _| {
                let around = dialog("around", "Around").on_dismiss(notes_dismissed(&log));
                around.child(own(&log)).into_any_element()
            }),
        ),
        (
            "menu",
            draws(move |_, _| {
                let menu = popover("menu", &anchor).on_dismiss(notes_dismissed(&popover_log));
                menu.child(own(&popover_log)).into_any_element()
            }),
        ),
    ];
    set(&mut view, |page| {
        page.asks.clear();
        page.around[0] = draws(move |_, _| {
            let half = div().relative().w(px(90.0)).h(px(20.0));
            half.child(anchor_probe(&probe)).into_any_element()
        });
    });
    for (name, kind) in kinds {
        set(&mut view, |page| page.around[1] = kind);
        view.settle();
        assert_eq!(ids(&mut view), [name, "ask"]);
        let own = view.bounds("ask");
        assert_eq!(
            (own.left(), own.size.width),
            (place.left(), place.size.width)
        );
        view.click("behind");
        assert_eq!(noted(&view), NONE);
        can_be_answered(&mut view);
        view.press("escape");
        assert_eq!(noted(&view), ["ask no"]);
        set(&mut view, |page| page.around[1] = None);
    }
}

/// What the framework draws above every layer: it counts how often it is drawn.
struct Above(RenderProbe);

impl Render for Above {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.bump();
        div().size(px(20.0))
    }
}

fn above(drawn: &RenderProbe, cx: &mut App) -> Entity<Above> {
    cx.new(|_| Above(drawn.clone()))
}

/// A tooltip that a program asks for by itself, whatever is under the pointer.
fn tip(drawn: &RenderProbe) -> impl Fn() -> AnyElement + Clone + use<> {
    let drawn = drawn.clone();
    move || {
        let drawn = drawn.clone();
        let asks = move |_, window: &mut Window, cx: &mut App| {
            let tip = AnyTooltip {
                view: above(&drawn, cx).into(),
                mouse_position: point(px(300.0), px(60.0)),
                check_visible_and_update: Rc::new(|_, _, _| true),
            };
            window.set_tooltip(tip);
        };
        canvas(asks, |_, (), _, _| {}).into_any_element()
    }
}

#[gpui::test]
fn no_tooltip_of_the_program_is_drawn_over_it(cx: &mut TestAppContext) {
    let drawn = RenderProbe::new();
    let tip = tip(&drawn);
    let (own, deep) = (tip.clone(), tip);
    // One in the window, and one in a layer in a layer, which is prepared later.
    let own = draws(move |_, _| own());
    let deep = draws(move |_, _| {
        let inner = layer("inner", Band::LIST, div().child(deep()));
        layer("outer", Band::MENU, div().child(inner)).into_any_element()
    });
    let mut view = page(cx);
    for (place, tip) in [(0, &own), (1, &own), (0, &deep), (1, &deep)] {
        set(&mut view, |page| page.around[place] = tip.clone());
        assert!(drawn.take() > 0);
        set(&mut view, |page| page.asks.push("ask"));
        view.hover("ask-fact-0");
        view.advance(WAIT);
        assert_eq!(drawn.take(), 0);
        view.press("escape");
        assert!(drawn.take() > 0, "it is there again");
        set(&mut view, |page| page.around[place] = None);
    }
}

/// The empty one that the question asks for stands before those of its own controls.
#[gpui::test]
fn a_control_in_the_question_has_its_tooltip(cx: &mut TestAppContext) {
    let drawn = RenderProbe::new();
    let own = drawn.clone();
    let mut view = page(cx);
    set(&mut view, |page| {
        page.choice = draws(move |_, _| {
            let own = own.clone();
            let hint = div().automation_id("hint").size(px(20.0));
            hint.tooltip(move |_, cx| above(&own, cx).into())
                .into_any_element()
        });
        page.asks.push("ask");
    });
    view.hover("hint");
    view.advance(WAIT);
    assert!(drawn.take() > 0);
    view.hover("ask-fact-0");
    drawn.take();
    view.advance(WAIT);
    assert_eq!(drawn.take(), 0);
}

const LEFT: MouseButton = MouseButton::Left;

fn down(view: &mut ViewTest<Page>, id: &str) {
    let at = centre(view, id);
    view.cx().simulate_mouse_down(at, LEFT, Modifiers::none());
    view.settle();
}

fn moves(view: &mut ViewTest<Page>, id: &str) {
    let at = centre(view, id);
    view.cx().simulate_mouse_move(at, LEFT, Modifiers::none());
    view.settle();
}

fn up(view: &mut ViewTest<Page>, id: &str) {
    let at = centre(view, id);
    view.cx().simulate_mouse_up(at, LEFT, Modifiers::none());
    view.settle();
}

/// The page with something to drag, and a place for it. Every press is noted as `press`.
fn draggable(cx: &mut TestAppContext, drawn: &RenderProbe) -> ViewTest<Page> {
    let mut view = page(cx);
    let (own, log) = (drawn.clone(), log_of(&view));
    let row = draws(move |_, _| {
        let own = own.clone();
        let dragged = div().automation_id("dragged").size(px(30.0));
        let dragged = dragged.on_drag(7_u8, move |_, _, _, cx| above(&own, cx));
        let place = div().automation_id("place").size(px(30.0));
        let place = place.on_drop::<u8>(notes("dropped", &log));
        div().flex().child(dragged).child(place).into_any_element()
    });
    set(&mut view, |page| page.around[0] = row);
    view
}

#[gpui::test]
fn a_drag_that_began_before_it_ends(cx: &mut TestAppContext) {
    let drawn = RenderProbe::new();
    let mut view = draggable(cx, &drawn);
    down(&mut view, "dragged");
    moves(&mut view, "place");
    assert!(drawn.take() > 0);
    up(&mut view, "place");
    assert_eq!(noted(&view), ["press", "dropped"]);
    // The same, with a question that comes on the way.
    down(&mut view, "dragged");
    moves(&mut view, "place");
    drawn.take();
    set(&mut view, |page| page.asks.push("ask"));
    assert!(!view.cx().update(|_, cx| cx.has_active_drag()));
    for id in ["ask-accept", "place"] {
        moves(&mut view, id);
    }
    up(&mut view, "place");
    assert_eq!(drawn.take(), 0);
    assert_eq!(noted(&view), ["press"]);
}

/// The button went down before the question came, and the pointer moves only then.
#[gpui::test]
fn a_press_from_before_begins_no_drag_and_is_no_click(cx: &mut TestAppContext) {
    let drawn = RenderProbe::new();
    let mut view = draggable(cx, &drawn);
    down(&mut view, "dragged");
    set(&mut view, |page| page.asks.push("ask"));
    moves(&mut view, "place");
    assert!(!view.cx().update(|_, cx| cx.has_active_drag()));
    up(&mut view, "place");
    assert_eq!((drawn.take(), noted(&view)), (0, vec!["press".to_owned()]));
    view.press("escape");
    down(&mut view, "behind");
    set(&mut view, |page| page.asks.push("ask"));
    up(&mut view, "behind");
    assert!(!noted(&view).contains(&"behind".to_owned()));
}

/// What a program drags without the framework's own way, such as an edge between two areas, hears
/// every move of the pointer.
#[gpui::test]
fn an_edge_that_was_held_is_not_moved_behind_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let log = log_of(&view);
    let edge = draws(move |_, _| {
        let log = log.clone();
        let hears = move |_, (), window: &mut Window, _: &mut App| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                if phase.bubble() && event.pressed_button.is_some() {
                    log.borrow_mut().push("edge".into());
                }
            });
        };
        canvas(|_, _, _| {}, hears).into_any_element()
    });
    set(&mut view, |page| page.around[0] = edge);
    down(&mut view, "behind");
    moves(&mut view, "page");
    assert_eq!(noted(&view), ["press", "edge"]);
    set(&mut view, |page| page.asks.push("ask"));
    moves(&mut view, "ask-fact-0");
    moves(&mut view, "behind");
    assert_eq!(noted(&view), NONE);
    up(&mut view, "ask-fact-0");
    // One that begins in the question is the question's.
    down(&mut view, "ask-fact-0");
    moves(&mut view, "ask-place");
    assert_eq!(noted(&view), ["edge"]);
    up(&mut view, "ask-place");
}

#[gpui::test]
fn the_wheel_stays_in_it(cx: &mut TestAppContext) {
    let mut view = page(cx);
    let scroll = gpui::ScrollHandle::new();
    let own = scroll.clone();
    let tall = draws(move |_, _| {
        let tall = div().automation_id("tall").w(px(300.0)).h(px(900.0));
        let area = scroll_area("area", &own).child(tall);
        div()
            .w(px(300.0))
            .h(px(200.0))
            .child(area)
            .into_any_element()
    });
    set(&mut view, |page| page.around[0] = tall);
    wheel(&mut view, "area", -40.0);
    let before = scroll.offset().y;
    assert!(before < px(0.0));
    noted(&view);
    set(&mut view, |page| page.asks.push("ask"));
    for id in ["area", "behind", "ask-fact-0"] {
        wheel(&mut view, id, -40.0);
    }
    assert_eq!(scroll.offset().y, before);
    assert_eq!(noted(&view), NONE);
}

/// The first one stays, wherever the other stands in the tree, and the other has its whole second
/// when it comes.
#[gpui::test]
fn a_question_waits_for_the_one_that_shows(cx: &mut TestAppContext) {
    for at in [0, 1] {
        let mut view = asked(cx);
        view.advance(WAIT / 2);
        set(&mut view, |page| page.asks.insert(at, "more"));
        assert_eq!(ids(&mut view), ["ask"]);
        assert!(!view.exists("more"));
        // One timer, which is the first one's, also when the person comes back to the window.
        view.deactivate();
        view.activate();
        for _ in 0..2 {
            assert_eq!(view.fire_timers().awaited, 1);
        }
        view.assert_quiet();
        view.click("ask-accept");
        assert_eq!(noted(&view), ["ask yes"]);
        assert_eq!(ids(&mut view), ["more"]);
        assert_eq!(view.focused_control().as_deref(), Some("more-refuse"));
        view.click("more-accept");
        assert_eq!(noted(&view), NONE, "the second press of a double click");
        view.advance(WAIT);
        view.click("more-accept");
        assert_eq!(noted(&view), ["more yes"]);
    }
}

/// Two that come in one frame.
#[gpui::test]
fn of_two_at_once_one_shows(cx: &mut TestAppContext) {
    let mut view = page(cx);
    set(&mut view, |page| page.asks.extend(["one", "two"]));
    assert_eq!(ids(&mut view), ["one"]);
    view.press("escape");
    assert_eq!(noted(&view), by_key("one no"));
    assert_eq!(ids(&mut view), ["two"]);
    view.press("escape");
    assert_eq!(noted(&view), by_key("two no"));
    assert_eq!(ids(&mut view), NONE);
    // The time at which its second would have been over goes by, and nothing waits for it.
    assert_eq!(view.fire_timers().awaited, 0);
    view.assert_quiet();
}

/// A prompt that Enter answers, once it went down and up there.
struct Prompt {
    own: FocusHandle,
    is_down: bool,
}

impl EventEmitter<PromptResponse> for Prompt {}

impl Focusable for Prompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.own.clone()
    }
}

impl Render for Prompt {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.own)
            .on_key_down(cx.listener(|prompt, _, _, _| prompt.is_down = true))
            .on_key_up(cx.listener(|prompt, _, _, cx| {
                if prompt.is_down {
                    cx.emit(PromptResponse(0));
                }
            }))
    }
}

/// The framework draws it over everything, and it has the keys. The question goes on after it, and
/// gives nothing until then.
#[gpui::test]
fn a_prompt_of_the_framework_is_answered_first(cx: &mut TestAppContext) {
    let mut view = asked(cx);
    view.advance(WAIT);
    let log = log_of(&view);
    view.update(|_, window, cx| {
        cx.set_prompt_builder(|_, _, _, _, handle, window, cx| {
            let prompt = cx.new(|cx| Prompt {
                own: cx.focus_handle(),
                is_down: false,
            });
            handle.with_view(prompt, window, cx)
        });
        let answer = window.prompt(PromptLevel::Info, "Another one", None, &["Yes"], cx);
        let answered = async move |_, _: &mut gpui::AsyncApp| {
            if answer.await.is_ok() {
                log.borrow_mut().push("prompt".into());
            }
        };
        cx.spawn(answered).detach();
    });
    view.advance(WAIT);
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    view.press("enter");
    // The framework puts it below the last layer in its tree, so the page hears the key too.
    let all = noted(&view);
    assert!(all.contains(&"prompt".to_owned()), "{all:?}");
    assert!(!all.iter().any(|one| one.starts_with("ask")), "{all:?}");
    view.click("ask-accept");
    assert_eq!(noted(&view), NONE);
    can_be_answered(&mut view);
}

/// The element ids of the elements around the one named `label`, from the outermost inwards, as
/// assistive technology has them and as the framework writes them.
fn around(view: &mut ViewTest<Page>, label: &str) -> Vec<String> {
    let tree = view.update(|_, window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("the window was drawn for assistive technology");
    // Each node is an object of the map `nodes`: its key, its element's id, its children, its label.
    let (mut nodes, mut in_children) = (Vec::<(String, String, Vec<String>, String)>::new(), false);
    for line in tree.lines() {
        let depth = line.len() - line.trim_start().len();
        let text = line.trim().trim_end_matches(',');
        let quoted = |text: &str| text.trim().trim_matches('"').to_owned();
        if depth == 4 && text.ends_with(": {") {
            let key = quoted(text.trim_end_matches(": {"));
            nodes.push((key, String::new(), Vec::new(), String::new()));
        } else if let Some(node) = nodes.last_mut() {
            if in_children && depth == 8 {
                node.2.push(quoted(text));
            } else if let Some((name, value)) = text.split_once(": ") {
                in_children = name == "\"children\"" && depth == 6;
                match (name, depth) {
                    ("\"element_id\"", 6) => node.1 = quoted(value),
                    ("\"label\"", 8) => node.3 = quoted(value),
                    _ => {}
                }
            }
        }
    }
    let own = nodes.iter().find(|node| node.3 == label);
    let mut key = own.expect("an element has that name").0.clone();
    let mut around = Vec::new();
    while let Some(parent) = nodes.iter().find(|node| node.2.contains(&key)) {
        around.insert(0, parent.1.clone());
        key = parent.0.clone();
    }
    around
}

/// Whether the element named `label` is in one that assistive technology does not find.
fn hidden(view: &mut ViewTest<Page>, label: &str) -> bool {
    let veils = ["layers-ground", "inner"];
    let around = around(view, label);
    let mut around = around.iter();
    around.any(|id| veils.iter().any(|veil| id.contains(veil)))
}

/// The ground and each layer that is open then are groups that are hidden (`layers::tests_guard`).
#[gpui::test]
fn assistive_technology_finds_it_alone(cx: &mut TestAppContext) {
    let mut view = page(cx);
    view.cx().simulate_accessibility_activation();
    set(&mut view, |page| {
        page.around[0] = draws(|_, _| {
            let inside = div().child(button("inside").label("Inside"));
            layer("inner", Band::DIALOG, inside).into_any_element()
        });
    });
    for label in ["Behind", "Inside"] {
        assert!(!hidden(&mut view, label), "{label}");
    }
    set(&mut view, |page| page.asks.push("ask"));
    for label in ["Behind", "Inside"] {
        assert!(hidden(&mut view, label), "{label}");
    }
    for label in ["Share this folder?", "Not now", "Share"] {
        assert!(!hidden(&mut view, label), "{label}");
    }
    let own = around(&mut view, "Share this folder?");
    assert_eq!(own.len(), 1, "it is in the window itself: {own:?}");
    view.press("escape");
    for label in ["Behind", "Inside"] {
        assert!(!hidden(&mut view, label), "{label}");
    }
}

/// What the question's silence rests on, and the framework does not write down. When one of these
/// fails after an upgrade, `question::hush` needs another way.
mod framework {
    use super::*;

    /// Draws what `first` and then `second` ask for, the second one in a layer.
    fn both(view: &mut ViewTest<Page>, first: Option<More>, second: Option<More>) {
        set(view, |page| page.around = [first, second]);
    }

    #[gpui::test]
    fn it_shows_the_last_tooltip_that_was_asked_for(cx: &mut TestAppContext) {
        let mut view = page(cx);
        let probes = [RenderProbe::new(), RenderProbe::new()];
        let [first, last] = probes.each_ref().map(|probe| {
            let tip = tip(probe);
            draws(move |_, _| layer("tip", Band::MENU, tip()).into_any_element())
        });
        both(&mut view, first, last);
        assert_eq!(probes[0].take(), 0);
        assert!(probes[1].take() > 0);
    }

    #[gpui::test]
    fn it_does_not_draw_a_drag_that_a_layer_ended_in_the_same_frame(cx: &mut TestAppContext) {
        let drawn = RenderProbe::new();
        let mut view = draggable(cx, &drawn);
        down(&mut view, "dragged");
        moves(&mut view, "place");
        drawn.take();
        let ends = draws(|_, _| {
            let ends = |_, window: &mut Window, cx: &mut App| {
                cx.stop_active_drag(window);
            };
            let ends = canvas(ends, |_, (), _, _| {});
            layer("ends", Band::MENU, ends).into_any()
        });
        set(&mut view, |page| page.around[1] = ends);
        assert_eq!(drawn.take(), 0);
        assert!(!view.cx().update(|_, cx| cx.has_active_drag()));
    }
}
