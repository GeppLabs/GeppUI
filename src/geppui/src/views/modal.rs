//! A view over its window: the library's dialog, with the view in it.
use std::rc::Rc;

use gpui::{
    App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, canvas,
    prelude::FluentBuilder,
};

use super::place::InPlace;
use super::{Place, View};
use crate::{dialog, layers};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The modal of a view; build it with [`modal()`].
#[derive(IntoElement)]
pub struct ModalView {
    view: View,
    width: Option<f32>,
    height: Option<f32>,
    close_label: Option<SharedString>,
    on_close: Option<Handler>,
}

/// `view` over the window while it is a modal, and nothing while it is in an area. The program
/// draws it once, where its window draws its layers: in every frame, or only while the view is a
/// modal. The first frame without the modal gives the focus back, from here or from a place of an
/// area ([`View::close_modal`]).
///
/// It is a [`dialog`](crate::dialog()) that the view fills, from edge to edge under its title.
/// Escape ([`layers::escape`](crate::layers::escape)), a press outside and the close button take
/// the view back to its area ([`View::close_modal`]). Of several modals of views a press outside
/// closes the innermost only, and none that is under a `dialog` which the program draws itself.
/// Such a dialog judges the press for itself: under the modal of a view it closes together with it.
///
/// Tab and Shift+Tab go round the dialog's controls, and a listener of keys in the content does not
/// hear them. A content that uses Tab itself, as a grid does, binds it to an action of its own in a
/// key context of its own: that one is nearer to the focus than the dialog's, and goes first. The
/// code editor does so.
pub fn modal(view: &View) -> ModalView {
    ModalView {
        view: view.clone(),
        width: None,
        height: None,
        close_label: None,
        on_close: None,
    }
}

/// The id of the dialog of the view `id`.
pub(super) fn id_of(id: &SharedString) -> SharedString {
    format!("{id}-modal").into()
}

impl ModalView {
    /// The width of the dialog in CSS pixels, by default that of any dialog, capped as there.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The height of the dialog in CSS pixels. By default, and at most, it is as high as the
    /// viewport less 18px.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The close button's accessible name and tooltip; by default the installed
    /// [`crate::Labels::close`].
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Called when the person closed the modal, with the view back in its area already. A program
    /// that moves the view itself does not hear it.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ModalView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let view = self.view;
        if view.place(cx) != Place::Modal {
            let settles = canvas(
                |_, _, _| {},
                move |_, _, window, cx| view.settle(window, cx),
            );
            return settles.absolute().into_any_element();
        }
        let id = id_of(&view.id(cx));
        let content = InPlace::new(&view, Place::Modal);
        let (own, on_close) = (id.clone(), self.on_close);
        dialog(id, view.title(cx))
            .filled(self.height.unwrap_or(f32::INFINITY))
            .when_some(self.width, |dialog, width| dialog.width(width))
            .when_some(self.close_label, |dialog, label| dialog.close_label(label))
            .on_dismiss(move |window, cx| {
                // Each dialog judges a press by itself: one outside another above it is not for
                // this one. Nor is a second one before the frame without this dialog.
                let innermost = layers::panel_with_keyboard(&own, window, cx).is_some();
                if !innermost || view.place(cx) != Place::Modal {
                    return;
                }
                view.close_modal(window, cx);
                if let Some(on_close) = &on_close {
                    on_close(window, cx);
                }
            })
            .child(content)
            .into_any_element()
    }
}
