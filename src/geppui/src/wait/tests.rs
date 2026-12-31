//! The wait, with a clock of the test.
use std::time::Duration;

use super::Wait;

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn it_is_over_so_long_after_it_began() {
    let wait = Wait::new(400.0, 1000.0);
    assert!(!wait.is_over(400.0));
    assert!(!wait.is_over(1399.9));
    assert!(wait.is_over(1400.0));
}

#[test]
fn what_is_left_of_it_is_what_a_timer_waits_for() {
    let wait = Wait::new(100.0, 1000.0);
    assert_eq!(wait.rest(100.0), MS(1000));
    assert_eq!(wait.rest(850.0), MS(250));
    // A timer that comes a little early waits once more, and not for nothing.
    assert_eq!(wait.rest(1099.9), MS(1));
    assert_eq!(wait.rest(5000.0), MS(1));
    // A clock that went back.
    assert_eq!(wait.rest(0.0), MS(1000));
}
