//! A dropdown: one of a list of options. GeppUI draws both the closed control and its list, an
//! anchored popover below it ([`Band::LIST`]).
//!
//! The list is as high as its options up to a dozen of them, or fewer in a low window; past it, it
//! scrolls and draws only the options in view, so a list of thousands costs what one of a dozen
//! does. An option is one line, cut at its end when it does not fit.
//!
//! The options are a list that the program gives at each frame ([`select`]), or a source of its own
//! that is asked for them ([`select_from`]): a closed control asks for the chosen one alone, an open
//! list for those in view, and a key for those it passes. A press chooses the option that is drawn
//! under it, whatever the source would say by then.
//!
//! It opens below the control, or above it when the options do not fit below and there is more room
//! above, so that the control stays in sight. Without room for one option on either side it shows
//! one all the same, over a part of the control.
//!
//! **Keys**, those of a native select: with the list closed the arrows, Home and End choose an
//! option; with it open they point at one, Enter chooses it and Escape closes only the list. They
//! pass over the options that nobody can choose now ([`SelectOption::disabled`]). With nothing
//! chosen, those of the closed list start at the first one, or upwards at the last, and an open list
//! points at the first. While the list is open its options can change: the keys go on from the
//! option they pointed at, wherever it is now, and when it went they point at none until the next
//! key. A list without options closes.
use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, Hsla, InteractiveElement, IntoElement, KeyContext, ParentElement,
    RenderOnce, Role, ScrollStrategy, SharedString, StatefulInteractiveElement, Styled,
    UniformListScrollHandle, Window, div, prelude::FluentBuilder,
};

use crate::focus::{self, ControlFocus};
use crate::keymap::controls::{pressable, select as select_keys};
use crate::pressable::in_question;
use crate::{
    Accessible, AnchorHandle, AutomationId, Ring, anchor_probe, css_weight, icon, metrics,
};

mod list;

type Pick = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The opacity of what nobody can use now.
const DIMMED: f32 = 0.5;

/// Open state of a [`Select`], kept per element id.
#[derive(Default)]
struct SelectState {
    open: bool,
    /// The value of the option the keyboard points at while the list is open.
    pointed: Option<SharedString>,
    scroll: UniformListScrollHandle,
}

impl SelectState {
    fn point(&mut self, choices: &Choices, at: Option<usize>, strategy: ScrollStrategy) {
        self.pointed = at.map(|at| choices.options.option(at).value);
        if let Some(at) = at {
            self.scroll.scroll_to_item(at, strategy);
        }
    }
}

/// An option of a [`select`], made from its value and its label: a `(value, label)` pair is one, and
/// `SelectOption::from((value, label)).disabled(true)` is one that nobody can choose now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectOption {
    value: SharedString,
    label: SharedString,
    disabled: bool,
}

impl SelectOption {
    /// Whether nobody can choose it now: it is dimmed, a press on it does nothing and the keys pass
    /// over it. Assistive technology is not told ([`Accessible::accessible_disabled`]).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<(SharedString, SharedString)> for SelectOption {
    fn from((value, label): (SharedString, SharedString)) -> Self {
        Self {
            value,
            label,
            disabled: false,
        }
    }
}

/// The options of a [`select_from`], made from the program's own data as they are asked for. They are
/// the same from the beginning of a frame to its end; when they changed, the next one shows it.
pub trait SelectOptions {
    /// The number of options.
    fn count(&self) -> usize;
    /// Option `index`, one of [`SelectOptions::count`], no value twice.
    fn option(&self, index: usize) -> SelectOption;
    /// The index of the option of this value, if one has it. Asked for in every frame, also of a closed
    /// control, and when a key is pressed: with many options it is to come from what the value says, or
    /// from an index of the values, and not from going through them.
    fn index_of(&self, value: &SharedString) -> Option<usize>;
    /// Whether nobody can choose option `index` now ([`SelectOption::disabled`]). The default makes
    /// the option. Asked for each one that a key passes.
    fn is_disabled(&self, index: usize) -> bool {
        self.option(index).disabled
    }
}

/// The options that a program gave as a list.
struct Given(Vec<SelectOption>);

impl SelectOptions for Given {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn option(&self, index: usize) -> SelectOption {
        self.0[index].clone()
    }
    fn index_of(&self, value: &SharedString) -> Option<usize> {
        self.0.iter().position(|option| option.value == *value)
    }
    fn is_disabled(&self, index: usize) -> bool {
        self.0[index].disabled
    }
}

/// A dropdown with its anchored option list; build it with [`select`] or [`select_from`].
#[derive(IntoElement)]
pub struct Select {
    id: SharedString,
    options: Rc<dyn SelectOptions>,
    selected: SharedString,
    label: Option<SharedString>,
    caption: Option<SharedString>,
    disabled: bool,
    height: f32,
    text: (f32, f32),
    bordered: bool,
    /// Author box (radius, background, border, horizontal padding) instead of `.ui-input`.
    boxed: Option<(f32, Hsla, Hsla, f32)>,
    on_change: Option<Pick>,
    focus: Option<ControlFocus>,
}

/// A select over `options`, each a `(value, label)` pair or a [`SelectOption`], no value twice. With
/// a `selected` that no option has, nothing is chosen and the control shows nothing.
pub fn select(
    id: impl Into<SharedString>,
    options: Vec<impl Into<SelectOption>>,
    selected: impl Into<SharedString>,
) -> Select {
    let options = options.into_iter().map(Into::into).collect();
    select_from(id, Rc::new(Given(options)), selected)
}

/// [`select`], with options that are made as they are asked for: for many of them, or for a control
/// that is drawn often.
pub fn select_from(
    id: impl Into<SharedString>,
    options: Rc<dyn SelectOptions>,
    selected: impl Into<SharedString>,
) -> Select {
    Select {
        id: id.into(),
        options,
        selected: selected.into(),
        label: None,
        caption: None,
        disabled: false,
        height: 36.0,
        text: (11.0, 15.0),
        bordered: true,
        boxed: None,
        on_change: None,
        focus: None,
    }
}

impl Select {
    /// Accessible name (`aria-label`).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Whether nobody can change it now: dimmed, closed, and neither the focus nor a press goes
    /// to it. Assistive technology is not told ([`Accessible::accessible_disabled`]).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// A line above the options that says whose they are.
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }
    /// Control height and text size / line height in CSS pixels.
    pub fn metrics(mut self, height: f32, size: f32, line: f32) -> Self {
        self.height = height;
        self.text = (size, line);
        self
    }
    /// Without a border and a background of its own, and with less room at its sides: for a select
    /// that stands in something that has them.
    pub fn plain(mut self) -> Self {
        self.bordered = false;
        self
    }
    /// Uses a host-owned focus handle (to move focus to this control programmatically).
    pub fn focus(mut self, handle: impl Into<ControlFocus>) -> Self {
        self.focus = Some(handle.into());
        self
    }
    /// An author-styled box: radius, background, border colour and horizontal padding.
    pub fn boxed(mut self, radius: f32, background: Hsla, border: Hsla, padding: f32) -> Self {
        self.boxed = Some((radius, background, border, padding));
        self
    }
    /// The handler called with the value of the option the user picks.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// What the keys, the rows and the closed control read of a select while a frame lasts.
struct Choices {
    id: SharedString,
    options: Rc<dyn SelectOptions>,
    /// The value of the chosen option.
    selected: SharedString,
    /// Its place in the frame, if it is one of them.
    chosen: Option<usize>,
    /// The size of the options' text.
    size: f32,
    pick: Option<Pick>,
}

impl Choices {
    fn can(&self, at: usize) -> bool {
        at < self.options.count() && !self.options.is_disabled(at)
    }

    /// The place that the chosen option has by now: the options may have changed since the frame that
    /// a key or a press is heard in.
    fn chosen_now(&self) -> Option<usize> {
        self.options.index_of(&self.selected)
    }

    /// The place of the option that the keyboard points at, if it is still one of them.
    fn pointed(&self, state: &SelectState) -> Option<usize> {
        self.options.index_of(state.pointed.as_ref()?)
    }

    /// The next option that can be chosen after `from`, or `from` when there is none.
    fn after(&self, from: Option<usize>) -> Option<usize> {
        let mut next = from.map_or(0, |at| at + 1)..self.options.count();
        next.find(|at| self.can(*at)).or(from)
    }

    /// The one before `from`, or `from` when there is none.
    fn before(&self, from: Option<usize>) -> Option<usize> {
        let mut before = (0..from.unwrap_or(self.options.count())).rev();
        before.find(|at| self.can(*at)).or(from)
    }

    fn first(&self, _: Option<usize>) -> Option<usize> {
        self.after(None)
    }

    fn last(&self, _: Option<usize>) -> Option<usize> {
        self.before(None)
    }

    /// Tells that the person chose the option of this value.
    fn pick(&self, value: &SharedString, window: &mut Window, cx: &mut App) {
        if let Some(pick) = &self.pick {
            pick(value, window, cx);
        }
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = crate::theme(cx);
        let m = metrics(window, cx);
        let key = ElementId::Name(SharedString::from(format!("{}::select", self.id)));
        let state = window.use_keyed_state(key, cx, |_, _| SelectState::default());
        let anchor_key = ElementId::Name(SharedString::from(format!("{}::anchor", self.id)));
        let anchor = window
            .use_keyed_state(anchor_key, cx, |_, _| AnchorHandle::default())
            .read(cx)
            .clone();
        if self.disabled || self.options.count() == 0 {
            state.update(cx, |state, _| state.open = false);
        }
        let open = state.read(cx).open;
        let options = self.options.clone();
        let chosen = options.index_of(&self.selected);
        let current = chosen.map(|at| options.option(at).label);
        let current = current.unwrap_or_default();
        let choices = Rc::new(Choices {
            id: self.id.clone(),
            options,
            selected: self.selected.clone(),
            chosen,
            size: self.text.0.max(12.0),
            pick: self.on_change.clone(),
        });
        let focus = focus::control(&self.id, self.focus.clone(), window, cx);
        let list = open.then(|| list::list(&choices, &state, &anchor, self.caption, window, cx));
        let press = (state.clone(), choices.clone());
        let by_key = press.clone();
        let ring = Ring::of(&focus, m.px(2.0), window, cx).enabled(!self.disabled);
        let control = div()
            .automation_id(self.id.clone())
            .accessible_role(Role::ComboBox)
            .when_some(self.label.clone(), |el, label| el.accessible_name(label))
            .accessible_value(current.clone())
            .accessible_expanded(open)
            .when(self.disabled, |el| {
                focus::takes_press(el.accessible_disabled().opacity(DIMMED))
            })
            .when(!self.disabled, |el| {
                focus::track(el, &focus, window)
                    .key_context(contexts())
                    .on_action(in_question(focus.clone(), move |window, cx| {
                        pressed(true, &by_key.0, &by_key.1, window, cx);
                    }))
                    .on_action(moves::<select_keys::Next>(&state, &choices, Choices::after))
                    .on_action(moves::<select_keys::Previous>(
                        &state,
                        &choices,
                        Choices::before,
                    ))
                    .on_action(moves::<select_keys::First>(
                        &state,
                        &choices,
                        Choices::first,
                    ))
                    .on_action(moves::<select_keys::Last>(&state, &choices, Choices::last))
                    .on_action(closes::<select_keys::Dismiss>(&state, false))
                    .on_action(closes::<select_keys::Leave>(&state, true))
                    .cursor_pointer()
                    .on_click(move |event, window, cx| {
                        let (state, choices) = &press;
                        pressed(event.is_keyboard(), state, choices, window, cx);
                    })
            })
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap(m.px(7.0))
            .h(m.px(self.height))
            .w_full()
            .px(m.px(match self.boxed {
                Some((_, _, _, padding)) => padding,
                None if self.bordered => 11.0,
                None => 4.0,
            }))
            .text_size(m.px(self.text.0))
            .line_height(m.px(self.text.1))
            .font_weight(css_weight(400.0))
            .when(self.bordered && self.boxed.is_none(), |el| {
                el.rounded(m.px(7.0))
                    .border(m.border(1.0))
                    .border_color(t.input_border)
                    .bg(t.input)
            })
            .when_some(self.boxed, |el, (radius, bg, border, _)| {
                el.rounded(m.px(radius))
                    .border(m.border(1.0))
                    .border_color(border)
                    .bg(bg)
            })
            .child(anchor_probe(&anchor))
            .child(div().flex_1().min_w_0().truncate().child(current))
            .child(icon("chevron-down", m).size(12.0).color(t.text_muted))
            .children(list);
        ring.around(control)
    }
}

/// The key contexts of the control: its own, and that of what Enter and Space press.
fn contexts() -> KeyContext {
    let mut contexts = KeyContext::default();
    contexts.add(select_keys::CONTEXT);
    contexts.add(pressable::CONTEXT);
    contexts
}

/// A press on the control, or Enter or Space in it: opens the list or closes it. Enter in an open
/// list chooses the option that is pointed at; when nobody can choose that one, or it went, Enter
/// does nothing.
fn pressed(
    by_key: bool,
    state: &Entity<SelectState>,
    choices: &Choices,
    window: &mut Window,
    cx: &mut App,
) {
    let open = state.read(cx).open;
    if open && by_key {
        let pointed = state.read(cx).pointed.clone();
        match pointed.and_then(|value| Some((choices.options.index_of(&value)?, value))) {
            Some((_, value)) if value == choices.selected => {}
            Some((at, value)) if choices.can(at) => choices.pick(&value, window, cx),
            _ => return,
        }
    }
    state.update(cx, |state, cx| {
        state.open = !open;
        let first = choices.chosen_now().or_else(|| choices.after(None));
        state.point(choices, first, ScrollStrategy::Center);
        cx.notify();
    });
}

fn close(state: &Entity<SelectState>, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.open = false;
        cx.notify();
    });
}

/// A select key that goes to the option that `to` gives: the pointed one while the list is open,
/// else the chosen one, which it reports.
fn moves<A: gpui::Action>(
    state: &Entity<SelectState>,
    choices: &Rc<Choices>,
    to: fn(&Choices, Option<usize>) -> Option<usize>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static + use<A> {
    let (state, choices) = (state.clone(), choices.clone());
    move |_, window, cx| {
        if state.read(cx).open {
            let next = to(&choices, choices.pointed(state.read(cx)));
            state.update(cx, |state, cx| {
                state.point(&choices, next, ScrollStrategy::Nearest);
                cx.notify();
            });
            return;
        }
        let chosen = choices.chosen_now();
        let next = to(&choices, chosen);
        if let Some(at) = next.filter(|_| next != chosen) {
            choices.pick(&choices.options.option(at).value, window, cx);
        }
    }
}

/// A select key that closes the open list. Escape (`leave` false) stops there; Tab
/// (`leave`) always goes on to move the focus, and a closed list lets both go on.
fn closes<A: gpui::Action>(
    state: &Entity<SelectState>,
    leave: bool,
) -> impl Fn(&A, &mut Window, &mut App) + 'static + use<A> {
    let state = state.clone();
    move |_, _, cx| {
        let open = state.read(cx).open;
        if open {
            close(&state, cx);
        }
        if leave || !open {
            cx.propagate();
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_from;
