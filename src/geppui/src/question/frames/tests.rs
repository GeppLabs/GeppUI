//! Which drawings count, where a window does not come to it by itself.
use super::*;

/// The frame that a question asked for came and showed another one in its place: a drawing of the
/// first that comes later, and that nobody asked for, is shown to nobody.
#[test]
fn a_frame_that_left_it_out_shows_no_later_drawing() {
    let mut frames = Frames {
        draws: true,
        ..Frames::default()
    };
    assert!(frames.begins());
    frames.is_left_out();
    assert!(!frames.is_drawn());
}
