//! A control that says it is not available. The framework has no setter for that at this revision,
//! so it is written to the element's node once the element is prepared.
use gpui::{A11ySubtreeBuilder, StatefulInteractiveElement};

#[cfg(test)]
thread_local! {
    /// How many elements said it since a test last asked ([`said`]).
    static SAID: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `element`, of which assistive technology says that it is not available, and which it does not
/// press. For an element with a role, and with no [`StatefulInteractiveElement::a11y_synthetic_children`]
/// of its own.
pub(crate) fn unavailable<E: StatefulInteractiveElement>(element: E) -> E {
    element.a11y_synthetic_children(|builder: &mut A11ySubtreeBuilder| {
        let node = builder.parent_node();
        node.set_disabled();
        #[cfg(test)]
        SAID.set(SAID.get() + usize::from(node.is_disabled()));
    })
}

/// How many elements said that they are not available since the last call.
#[cfg(test)]
pub(crate) fn said() -> usize {
    SAID.take()
}
