//! M61-B synthetic guest integration for byte/shift/bit instructions.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;

#[test]
fn bitops_guest_reaches_the_documented_success_marker() {
    let (report, _session) = run_guest(pe64::synthetic_bitops_guest(), 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, pe64::SYNTHETIC_BITOPS_RESULT);
    assert_eq!(report.cpu.register(reg::RCX), 5, "bit index is preserved");
    assert_eq!(
        report.cpu.register(reg::RDX) & 0xFF,
        0xC0,
        "0x80 SAR 1 preserves the sign bit in DL"
    );
    assert!(
        dispatch_pairs(&report).is_empty(),
        "the bit guest never calls its IAT slot"
    );
}

#[test]
fn bitops_guest_failure_path_is_not_reported_as_success() {
    let mut bytes = pe64::synthetic_bitops_guest();
    // `bts eax, ecx` at code offset 0x0A; turn it into a non-modifying
    // instruction so `bt` reports CF=0 and the guest takes `jnc` failure.
    let opcode = 0x400 + 0x0B;
    assert_eq!(bytes[opcode], 0xAB);
    bytes[opcode] = 0xA3; // BT instead of BTS
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    assert_ne!(report.cpu.register(reg::RAX), pe64::SYNTHETIC_BITOPS_RESULT);
}
