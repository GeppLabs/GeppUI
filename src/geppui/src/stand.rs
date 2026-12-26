//! Where a control stands on screen, by the ids of the elements around it. What the pointer has
//! begun with a control (a selection, a hover) goes on only there: one that was not on screen did
//! not hear how it ended. Between elements without ids a control that moves goes on, and hears it.
use gpui::{App, EntityId, Window};

/// Where a control stood when it was last drawn, kept by the control.
#[derive(Default)]
pub(crate) struct Stand(Option<EntityId>);

impl Stand {
    /// Called by the control each time it renders. Whether it stands in elements with other ids
    /// than the last time, or was not in the frame before this one.
    pub(crate) fn changed(&mut self, window: &mut Window, cx: &mut App) -> bool {
        // The framework keeps this for a path in the window, from one frame to the next.
        let here = window.use_keyed_state("stand", cx, |_, _| ()).entity_id();
        self.0.replace(here) != Some(here)
    }
}
