//! M61-E synthetic guest integration for CPUID/RDTSC and DF state.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn environment_guest_reaches_the_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_environment_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_ENV_RESULT);
    assert_eq!(
        report.cpu.register(reg::RBX) as u32,
        0x6C6F_4878,
        "xHol vendor chunk"
    );
    assert_eq!(report.cpu.register(reg::RDX), 0, "timestamp high half");
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the environment guest never calls its IAT slot"
    );
}

#[test]
fn environment_guest_rejects_a_wrong_virtual_leaf() {
    let mut bytes = pe64::synthetic_environment_guest();
    // `cmp eax, 1` immediate at code offset 0x09; a wrong CPUID leaf
    // must take the explicit failure path.
    let imm = 0x400 + 0x09;
    assert_eq!(bytes[imm], 1);
    bytes[imm] = 2;
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    assert_ne!(report.cpu.register(reg::RAX), pe64::SYNTHETIC_ENV_RESULT);
}
