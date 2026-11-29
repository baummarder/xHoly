//! M61-A synthetic guest integration for MUL/DIV.
//!
//! Source-generated PE32+ fixture only; no retail binaries. The guest
//! divides 23 by 5 (quotient 4, remainder 3), multiplies 4 by 5 and checks
//! every result before returning a documented marker.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn muldiv_guest_reaches_the_documented_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_muldiv_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_MULDIV_RESULT);
    assert_eq!(report.cpu.register(reg::RCX), 5, "divisor is preserved");
    assert_eq!(report.cpu.register(reg::RDX), 0, "high half of 4*5 is zero");
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the mul/div fixture never calls its IAT slot"
    );
}

#[test]
fn muldiv_guest_failure_path_is_not_reported_as_success() {
    let mut bytes = pe64::synthetic_muldiv_guest();
    // `cmp eax, 4` immediate at file 0x400 + 0x0E; force a mismatch so the
    // first `jne` takes the explicit failure path.
    let imm = 0x400 + 0x0E;
    assert_eq!(bytes[imm], 4);
    bytes[imm] = 9;
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    assert_ne!(report.cpu.register(reg::RAX), pe64::SYNTHETIC_MULDIV_RESULT);
}

#[test]
fn divide_by_zero_is_a_structured_cpu_fault_not_success() {
    let mut bytes = pe64::synthetic_muldiv_guest();
    // `mov ecx, 5` immediate at file 0x400 + 0x06; replace the divisor.
    let imm = 0x400 + 0x06;
    assert_eq!(bytes[imm], 5);
    bytes[imm] = 0;
    let (report, _session) = run_guest(bytes, 1_000);
    assert!(
        matches!(
            &report.stop,
            xholy::core::pipeline::StopReason::Fault(
                xholy::core::cpu::x64::CpuFault::DivideError { .. }
            )
        ),
        "unexpected stop: {:?}",
        report.stop
    );
    assert_ne!(report.cpu.register(reg::RAX), pe64::SYNTHETIC_MULDIV_RESULT);
}
