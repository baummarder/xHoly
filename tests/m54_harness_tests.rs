//! M54-A minimal harness generalization demonstration tests.

mod common;

use common::*;
use xholy::core::loader::pe64;

#[test]
fn harness_runs_lifecycle_guest_to_success() {
    let bytes = pe64::synthetic_lifecycle_guest();
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_LIFECYCLE_SUCCESS);
    assert!(!dispatch_pairs(&report).is_empty());
}

#[test]
fn harness_step_exhaustion_is_not_success() {
    let bytes = pe64::synthetic_lifecycle_guest();
    let (report, _session) = run_guest(bytes, 1);
    assert_ne!(report.stop, xholy::core::pipeline::StopReason::Returned);
}
