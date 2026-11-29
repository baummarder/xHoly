//! M61-D synthetic guest integration for the 0x66 operand-size override.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn operand16_guest_reaches_the_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_operand16_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_OPERAND16_RESULT);
    assert_eq!(
        report.cpu.register(reg::RCX),
        2,
        "16-bit divisor is preserved"
    );
    assert_eq!(report.cpu.register(reg::RDX), 0, "DIV cleared DX");
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the operand-size guest never calls its IAT slot"
    );
}

#[test]
fn operand16_guest_failure_path_is_not_reported_as_success() {
    let mut bytes = pe64::synthetic_operand16_guest();
    // `cmp ax, 0x0010` immediate at code offset 0x14; force a mismatch.
    let imm = 0x400 + 0x14;
    assert_eq!(bytes[imm], 0x10);
    bytes[imm] = 0x11;
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    assert_ne!(
        report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_OPERAND16_RESULT
    );
}

#[test]
fn unsupported_far_transfer_faults_in_a_guest() {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    // 16-bit PUSH/CALL are supported since M63; far RET still needs an
    // execution environment this interpreter does not provide.
    let code = [0xCB]; // far RET
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let (report, _session) = run_guest(bytes, 1_000);
    assert!(matches!(
        &report.stop,
        xholy::core::pipeline::StopReason::Fault(_)
    ));
    assert_ne!(
        report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_OPERAND16_RESULT
    );
}
