//! Which parts fill a view: from a place that stays, by real heights, and no more of them than that
//! takes.
use super::fill::{Column, Filled, Start, fill, go_past};
use crate::list::heights::Heights;

/// Parts of these heights, taken for others until they are built.
struct Parts {
    real: Vec<f64>,
    taken: Heights,
    /// The parts that were built, in order.
    asked: Vec<usize>,
}

impl Parts {
    fn new(real: &[f64], taken: &[f64]) -> Self {
        Self {
            real: real.to_vec(),
            taken: Heights::exact(taken.iter().map(|height| *height as f32).collect()),
            asked: Vec::new(),
        }
    }
}

impl Column for Parts {
    fn build(&mut self, index: usize) -> f64 {
        self.asked.push(index);
        self.taken.set_exact(index, self.real[index] as f32);
        self.real[index]
    }
    fn build_past(&mut self, index: usize) -> Option<f64> {
        Some(self.build(index))
    }
    fn below(&self, from: usize) -> Option<usize> {
        self.taken.next_high(from)
    }
    fn above(&self, end: usize) -> Option<usize> {
        self.taken.last_high(end)
    }
}

/// What fills a view of 100 from `start`, for parts of these heights, and the parts that were asked
/// for, in order.
fn filled(heights: &[f64], start: Start) -> (Filled, Vec<usize>) {
    let mut parts = Parts::new(heights, &vec![50.0; heights.len()]);
    let filled = fill(&mut parts, 100.0, start);
    (filled, parts.asked)
}

fn placed(parts: std::ops::Range<usize>, top: f64, bottom: f64) -> Filled {
    Filled {
        parts,
        top,
        bottom,
        whole: true,
    }
}

#[test]
fn a_view_is_filled_down_and_then_up_from_what_stays() {
    let parts = [30.0; 20];
    let (all, asked) = filled(&parts, Start::Top(0, 0.0));
    assert_eq!(all, placed(0..4, 0.0, 120.0));
    assert_eq!(asked, [0, 1, 2, 3], "and none past the edge");
    let (all, asked) = filled(&parts, Start::Top(9, 40.0));
    assert_eq!(all, placed(7..11, -20.0, 100.0));
    assert_eq!(asked, [9, 10, 8, 7]);
    // One that is cut at the top is the first.
    let (all, asked) = filled(&parts, Start::Top(9, -10.0));
    assert_eq!(all, placed(9..13, -10.0, 110.0));
    assert_eq!(asked, [9, 10, 11, 12]);
}

#[test]
fn an_end_of_the_parts_leaves_no_room() {
    let parts = [30.0; 5];
    // Too far down: the last one is at the bottom.
    let (all, asked) = filled(&parts, Start::Top(4, 20.0));
    assert_eq!(all, placed(1..5, -20.0, 100.0));
    assert_eq!(asked, [4, 3, 2, 1]);
    // Too far up: the first one is at the top.
    let (all, _) = filled(&parts, Start::Top(1, 60.0));
    assert_eq!(all, placed(0..4, 0.0, 120.0));
    // What is lower than the view is at its top, wherever it starts.
    for start in [Start::Top(0, -50.0), Start::Top(1, 80.0), Start::Bottom(1)] {
        let (all, asked) = filled(&[30.0, 20.0], start);
        assert_eq!(all, placed(0..2, 0.0, 50.0), "{start:?}");
        assert_eq!(asked.len(), 2, "each one is asked for once: {start:?}");
    }
}

#[test]
fn a_part_is_shown_where_it_is_asked_for() {
    let mut parts = [30.0; 20];
    parts[9] = 40.0;
    // The place of its top, for a part of 40 in a view of 100.
    let cases = [
        (Start::Whole(9, 20.0), 20.0),
        (Start::Whole(9, -5.0), 0.0),
        (Start::Whole(9, 5000.0), 60.0),
        (Start::Middle(9), 30.0),
        (Start::Bottom(9), 60.0),
        (Start::Cut(9, 0.25), -10.0),
    ];
    for (start, top) in cases {
        let (all, _) = filled(&parts, start);
        let above: f64 = parts[all.parts.start..9].iter().sum();
        assert_eq!(all.top + above, top, "{start:?}");
    }
    // One that is higher than the view shows its beginning, or its middle.
    parts[9] = 300.0;
    for start in [
        Start::Whole(9, 20.0),
        Start::Whole(9, -50.0),
        Start::Middle(9),
    ] {
        assert_eq!(filled(&parts, start).0, placed(9..10, 0.0, 300.0));
    }
}

/// A part that was taken as much too high, and is all above the view by that, costs itself and those
/// that fill the view.
#[test]
fn a_part_that_turns_out_low_costs_no_others() {
    let mut real = vec![20.0; 1_000];
    let mut taken = real.clone();
    taken[500] = 1_000_000.0;
    let mut parts = Parts::new(&real, &taken);
    let all = fill(&mut parts, 100.0, Start::Top(500, -500_000.0));
    assert_eq!(all, placed(500..506, -20.0, 100.0));
    assert_eq!(parts.asked, (500..506).collect::<Vec<_>>());
    // At the end there is nothing below it, and the view is full all the same.
    (real[999], taken[999]) = (20.0, 9_000.0);
    let mut parts = Parts::new(&real, &taken);
    let all = fill(&mut parts, 100.0, Start::Top(999, -8_000.0));
    assert_eq!(all, placed(995..1_000, 0.0, 100.0));
}

/// Those that are known to have no height are passed over, and of those that turn out to have none a
/// frame builds no more than the view has pixels.
#[test]
fn parts_without_a_height_have_a_limit() {
    let mut real = vec![0.0; 90_002];
    (real[0], real[90_001]) = (60.0, 60.0);
    let mut parts = Parts::new(&real, &real);
    let all = fill(&mut parts, 100.0, Start::Top(0, 0.0));
    assert_eq!(all, placed(0..90_002, 0.0, 120.0));
    assert_eq!(parts.asked, [0, 90_001]);
    let mut parts = Parts::new(&real, &real);
    let all = fill(&mut parts, 100.0, Start::Bottom(90_001));
    assert_eq!(all, placed(0..90_002, -20.0, 100.0));
    assert_eq!(parts.asked, [90_001, 0]);
    // They say otherwise.
    let mut parts = Parts::new(&real, &vec![50.0; real.len()]);
    let all = fill(&mut parts, 100.0, Start::Top(0, 0.0));
    assert!(!all.whole);
    assert_eq!((all.top, all.bottom), (0.0, 60.0));
    assert!(parts.asked.len() <= 103, "{}", parts.asked.len());
    // The next one goes on after those that it knows.
    let before = std::mem::take(&mut parts.asked).len();
    fill(&mut parts, 100.0, Start::Top(0, 0.0));
    assert_eq!(parts.asked[..2], [0, before]);
    // Past the edges too.
    let mut parts = Parts::new(&real, &vec![50.0; real.len()]);
    let mut all = placed(0..1, 0.0, 100.0);
    go_past(&mut parts, &mut all, 100.0, 30.0);
    assert!(parts.asked.len() <= 32, "{}", parts.asked.len());
}

#[test]
fn past_the_edges_there_is_as_much_as_is_asked_for() {
    let mut parts = Parts::new(&[30.0; 20], &[30.0; 20]);
    let mut all = fill(&mut parts, 100.0, Start::Top(9, 0.0));
    parts.asked.clear();
    go_past(&mut parts, &mut all, 100.0, 50.0);
    assert_eq!(all, placed(7..14, -60.0, 150.0));
    assert_eq!(parts.asked, [13, 8, 7]);
}

/// Every start in columns of all kinds of heights, also none, that were taken for others: no room is
/// left while there are parts for it, each part is asked for once, and all but the one that it starts
/// from are in view.
#[test]
fn whatever_the_heights_the_view_is_full() {
    let mut seed = 7_u64;
    let mut next = move |of: u64| {
        // A plain sequence of numbers, the same in every run.
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % of
    };
    for _ in 0..4_000 {
        let count = 1 + next(12) as usize;
        let heights: Vec<f64> = (0..count).map(|_| (next(6) * 15) as f64).collect();
        let taken: Vec<f64> = heights
            .iter()
            .map(|height| match next(3) {
                0 => *height,
                1 => 1.0 + next(100) as f64,
                _ => 5_000.0,
            })
            .collect();
        let at = next(count as u64) as usize;
        let far = if next(4) == 0 { 4_000.0 } else { 0.0 };
        let place = next(160) as f64 - 60.0 - far;
        let start = match next(5) {
            0 => Start::Whole(at, place),
            1 => Start::Middle(at),
            2 => Start::Bottom(at),
            3 => Start::Cut(at, next(101) as f64 / 100.0),
            _ => Start::Top(at, place),
        };
        let told = format!("{start:?} of {heights:?}, taken for {taken:?}");
        let mut parts = Parts::new(&heights, &taken);
        let all = fill(&mut parts, 100.0, start);
        assert!(all.whole, "{told}");
        let mut once = parts.asked.clone();
        once.sort_unstable();
        let had_some = |index: &usize| taken[*index] > 0.0 || *index == at;
        let there: Vec<_> = all.parts.clone().filter(had_some).collect();
        assert_eq!(once, there, "{told}");
        let mut top = all.top;
        for index in all.parts.clone() {
            let bottom = top + heights[index];
            let is_seen = top < 100.0 && bottom > 0.0 || heights[index] == 0.0;
            assert!(is_seen || index == at, "{index} is out of view: {told}");
            top = bottom;
        }
        let inside: f64 = heights[all.parts.clone()].iter().sum();
        assert!((all.bottom - all.top - inside).abs() < 1e-9, "{told}");
        let total: f64 = heights.iter().sum();
        if total >= 100.0 {
            assert!(all.top <= 0.01 && all.bottom >= 99.99, "{told}: {all:?}");
        } else {
            assert!(
                all.top.abs() < 1e-9 && (all.bottom - total).abs() < 1e-9,
                "{told}: {all:?}"
            );
        }
    }
}
