//! A content that is in a scroll area while it is small and in a flow after that keeps what is kept by
//! its ids.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, Render, RenderOnce, ScrollHandle, Styled,
    TestAppContext, Window, canvas, div, px,
};

use super::{Flow, FlowPart, FlowParts, FlowState, PartKey, flow, part_ids};
use crate::testing::ViewTest;
use crate::{AutomationId, ScrollArea, scroll_area};

/// What the framework calls something of one id in each part, as it lays the part out, gives it its
/// place and paints it, by the key of the part.
type Kept = Rc<RefCell<BTreeMap<PartKey, Vec<String>>>>;

/// The content of a part, 20px high.
#[derive(IntoElement)]
struct Content(PartKey, Kept);

impl RenderOnce for Content {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Self(key, kept) = self;
        let keep = move |window: &mut Window| {
            window.with_global_id("own".into(), |id, _| {
                let mut kept = kept.borrow_mut();
                kept.entry(key).or_default().push(id.to_string());
            });
        };
        keep(window);
        let placed = keep.clone();
        let phases = canvas(
            move |_, window, _| placed(window),
            move |_, _, window, _| keep(window),
        );
        // Beside the marked box and not in it: its name would be one more in the path of what is inside.
        let marked = div().automation_id(format!("part-{key}")).size_full();
        div().w_full().h(px(20.0)).child(marked).child(phases)
    }
}

/// Three parts, with the keys 5, 6 and 7.
struct Contents(Kept);

impl FlowParts for Contents {
    fn count(&self) -> usize {
        3
    }
    fn key(&self, index: usize) -> PartKey {
        5 + index as PartKey
    }
    fn height(&self, _: usize, _: f32) -> f32 {
        20.0
    }
    fn render(&self, part: &FlowPart, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(Content(part.key, self.0.clone()).into_any_element())
    }
}

/// The one component that draws either.
#[derive(IntoElement)]
enum Scroller {
    Whole(ScrollArea),
    Flat(Flow),
}

impl RenderOnce for Scroller {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match self {
            Self::Whole(own) => own.render(window, cx).into_any_element(),
            Self::Flat(own) => own.render(window, cx).into_any_element(),
        }
    }
}

struct Page {
    is_flat: bool,
    scroll: ScrollHandle,
    state: FlowState,
    kept: Kept,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.kept.borrow_mut().clear();
        let items = match self.is_flat {
            true => {
                let parts = Rc::new(Contents(self.kept.clone()));
                Scroller::Flat(flow("items", &self.state, parts))
            }
            false => {
                let part = |key| part_ids(key, Content(key, self.kept.clone()));
                let content = div().w_full().children((5..8).map(part));
                Scroller::Whole(scroll_area("items", &self.scroll).child(content))
            }
        };
        div().w(px(300.0)).h(px(200.0)).child(items)
    }
}

#[gpui::test]
fn what_is_kept_by_ids_stays_from_a_scroll_area_to_a_flow(cx: &mut TestAppContext) {
    let kept = Kept::default();
    let own = kept.clone();
    let mut view = ViewTest::open(cx, (400.0, 400.0), move |_, _| Page {
        is_flat: false,
        scroll: ScrollHandle::new(),
        state: FlowState::new(),
        kept: own,
    });
    let mut frame = |is_flat: bool| {
        view.update(|page, _, cx| {
            page.is_flat = is_flat;
            cx.notify();
        });
        let kept = kept.borrow().clone();
        (
            kept,
            [5, 6, 7].map(|key| view.bounds(&format!("part-{key}"))),
        )
    };
    let (kept, places) = frame(false);
    let mut names = BTreeSet::new();
    for each in kept.values() {
        assert!(
            each.len() == 3 && each.iter().all(|own| *own == each[0]),
            "{each:?}"
        );
        names.insert(each[0].clone());
    }
    assert_eq!(names.len(), 3, "one id in three parts is three elements");
    assert_eq!(places.map(|place| place.size.height), [px(20.0); 3]);
    assert_eq!(frame(true), (kept.clone(), places), "in the flow");
    assert_eq!(frame(false), (kept, places), "and back");
}
