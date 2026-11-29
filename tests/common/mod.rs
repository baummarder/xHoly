//! Shared, minimal helpers for synthetic guest tests (M54-A).
//!
//! These helpers deliberately expose the underlying report and session so
//! that ABI, memory and dispatch details remain visible at call sites.
//! They do not hide guest-memory behaviour behind opaque abstractions.

use xholy::core::hle::runtime::HleRuntime;
use xholy::core::pipeline::{ExecutionReport, GuestSession, StopReason};

pub fn run_guest(bytes: Vec<u8>, max_steps: u64) -> (ExecutionReport, GuestSession) {
    let mut session = GuestSession::load("guest.exe", &bytes, HleRuntime::with_foundation())
        .expect("synthetic guest must load");
    let report = session.run(max_steps);
    (report, session)
}

pub fn dispatch_pairs(report: &ExecutionReport) -> Vec<(String, String)> {
    report
        .dispatches()
        .map(|e| match e {
            xholy::core::pipeline::diagnostics::DiagnosticEvent::HleDispatch {
                module,
                symbol,
                ..
            } => (module.clone(), symbol.clone()),
            _ => unreachable!("HleDispatch only"),
        })
        .collect()
}

pub fn assert_returned(report: &ExecutionReport) {
    assert_eq!(
        report.stop,
        StopReason::Returned,
        "unexpected stop: {:?}",
        report.stop
    );
}

pub fn assert_exit_marker(report: &ExecutionReport, marker: u64) {
    assert_eq!(report.cpu.register(xholy::core::cpu::x64::reg::RAX), marker);
}
