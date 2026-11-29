//! M60 synthetic-guest integration for byte-width (8-bit) x86-64 operations.
//!
//! The fixture is a source-generated PE32+ image (no retail binaries). It
//! exercises 8-bit MOV, high-byte registers, byte ALU/TEST and a one-byte
//! memory round-trip through the real loader → CPU → report pipeline.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn byte_ops_guest_reaches_the_documented_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_byte_ops_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_BYTE_OPS_RESULT);
    assert_eq!(
        report.cpu.register(reg::RBX),
        0x1122_3344_5566_BBAA,
        "8-bit writes must preserve the upper 56 bits of RBX"
    );
    assert_eq!(report.cpu.register(reg::RDX) & 0xFF, 0x80);
    assert_eq!(report.cpu.register(reg::RCX) & 0xFF, 0x80);
    assert!(report.steps >= 20, "the whole byte-op program ran");
}

#[test]
fn byte_ops_guest_failure_path_is_not_reported_as_success() {
    let mut bytes = pe64::synthetic_byte_ops_guest();
    // `mov dl, 0x7F` sits at RVA 0x1021 / file 0x421; lower the immediate
    // so `add dl, 1` no longer overflows and `jno` takes the failure path.
    let imm_offset = 0x400 + 0x22;
    assert_eq!(bytes[imm_offset], 0x7F);
    bytes[imm_offset] = 0x7E;
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0, "failure path sets RAX=0");
    assert_ne!(
        report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_BYTE_OPS_RESULT
    );
}

#[test]
fn byte_ops_guest_does_not_dispatch_the_unused_import() {
    let (report, _session) = run_guest(pe64::synthetic_byte_ops_guest(), 1_000);
    assert_returned(&report);
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the byte-op fixture never calls its IAT slot"
    );
}
