use gpui::{Bounds, Pixels, point, px, size};

use super::Seen;

/// Something 100 high of which a room as high as `room` shows what is from `from` on.
fn sees(seen: &mut Seen, from: f32, room: f32) -> bool {
    wide(seen, from, room, 100.0)
}

fn wide(seen: &mut Seen, from: f32, room: f32, width: f32) -> bool {
    let bounds = |top: f32, height: f32| -> Bounds<Pixels> {
        Bounds::new(point(px(7.0), px(top)), size(px(width), px(height)))
    };
    seen.sees(bounds(20.0 - from, 100.0), bounds(20.0, room))
}

#[test]
fn what_fits_is_seen_at_once() {
    let mut seen = Seen::default();
    assert!(!seen.is_all());
    assert!(sees(&mut seen, 0.0, 100.0));
    assert!(seen.is_all());
    // It is said once, and stays.
    assert!(!sees(&mut seen, 0.0, 100.0));
    assert!(!sees(&mut seen, 60.0, 10.0));
    assert!(seen.is_all());
    seen.forget();
    assert!(!seen.is_all());
}

#[test]
fn its_parts_are_seen_in_any_order() {
    for order in [[0.0, 60.0, 30.0], [60.0, 30.0, 0.0], [30.0, 60.0, 0.0]] {
        let mut seen = Seen::default();
        let shown = order.map(|from| sees(&mut seen, from, 40.0));
        assert_eq!(shown, [false, false, true], "{order:?}");
    }
}

#[test]
fn a_part_that_was_jumped_over_is_not_seen() {
    let mut seen = Seen::default();
    assert!(!sees(&mut seen, 0.0, 40.0));
    assert!(!sees(&mut seen, 60.0, 40.0));
    assert!(!sees(&mut seen, 10.0, 40.0));
    assert_eq!(seen.parts.len(), 2);
    assert!(sees(&mut seen, 30.0, 40.0));
}

/// Rounding leaves less than half a pixel, and a line is more.
#[test]
fn it_ends_where_its_last_line_does() {
    for (from, is_all) in [(59.0, false), (59.6, true)] {
        let mut seen = Seen::default();
        sees(&mut seen, 0.0, 40.0);
        sees(&mut seen, 30.0, 40.0);
        assert_eq!(sees(&mut seen, from, 40.0), is_all, "{from}");
    }
}

#[test]
fn in_less_room_it_is_seen_from_the_beginning() {
    let mut seen = Seen::default();
    assert!(!sees(&mut seen, 0.0, 60.0));
    // More room leaves what was seen.
    assert!(!sees(&mut seen, 10.0, 70.0));
    assert!(!sees(&mut seen, 50.0, 40.0));
    assert!(!sees(&mut seen, 60.0, 40.0), "the first half is gone");
    assert!(!sees(&mut seen, 0.0, 40.0));
    assert!(sees(&mut seen, 20.0, 40.0));
}

#[test]
fn laid_out_in_another_way_it_is_seen_from_the_beginning() {
    let mut seen = Seen::default();
    assert!(!sees(&mut seen, 0.0, 60.0));
    assert!(!wide(&mut seen, 40.0, 60.0, 90.0));
    assert!(wide(&mut seen, 0.0, 60.0, 90.0));
}

#[test]
fn what_has_no_height_is_seen() {
    let none = Bounds::new(point(px(0.0), px(50.0)), size(px(10.0), px(0.0)));
    assert!(Seen::default().sees(none, Bounds::default()));
}

/// Where nothing of it is in view, nothing was seen.
#[test]
fn out_of_view_is_not_seen() {
    let mut seen = Seen::default();
    assert!(!sees(&mut seen, 100.0, 40.0));
    assert!(!sees(&mut seen, -40.0, 40.0));
    assert!(seen.parts.is_empty());
}
