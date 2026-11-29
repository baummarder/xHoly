//! M61-C synthetic guest integration for CMPXCHG/XADD.
//!
//! The fixture is single-threaded interpreter code. It exercises the
//! instruction family only; no LOCK prefix or atomicity is claimed.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn advanced_arithmetic_guest_reaches_the_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_atomic_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_ATOMIC_RESULT);
    assert_eq!(report.cpu.register(reg::RCX), 16, "XADD result");
    assert_eq!(report.cpu.register(reg::RDX), 7, "XADD source = old dest");
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the arithmetic guest never calls its IAT slot"
    );
}

#[test]
fn advanced_arithmetic_guest_failure_path_is_not_reported_as_success() {
    let mut bytes = pe64::synthetic_atomic_guest();
    // `cmp ecx, 9` immediate at code offset 0x16; force a mismatch after
    // a successful CMPXCHG so the second `jne` takes the failure path.
    let imm = 0x400 + 0x16;
    assert_eq!(bytes[imm], 9);
    bytes[imm] = 8;
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    assert_ne!(report.cpu.register(reg::RAX), pe64::SYNTHETIC_ATOMIC_RESULT);
}
