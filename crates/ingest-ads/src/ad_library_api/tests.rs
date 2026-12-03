//! Tests of [`super`]: when a request's answers stop the run.

use super::*;

#[test]
fn a_repeated_cursor_or_too_many_answers_stop_the_run() {
    assert!(check_not_looping(934, Some("QVFI"), "QVFJ").is_ok());
    assert!(check_not_looping(1_000, Some("QVFI"), "QVFJ").is_ok());
    assert!(check_not_looping(5, Some("QVFI"), "QVFI").is_err());
    assert!(check_not_looping(MOST_RESPONSES_PER_REQUEST - 1, None, "QVFI").is_err());
}
