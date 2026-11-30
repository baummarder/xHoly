//! M42.6 fallback — synthetic guests exercise Intel-documented SHL/SHR
//! through the real PE loader, CPU, ABI-free execution and trace path.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::HleRuntime;
use xholy::core::loader::pe64;
use xholy::core::pipeline::boot::BootStatus;
use xholy::core::pipeline::trace::{export_trace_file, hle_call_stats, import_trace_file};
use xholy::core::pipeline::{GuestSession, StepKind, StopReason};

fn run(code: &[u8]) -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    // The calling fixture has its DIR64 relocation directory cleared, so
    // entry bytes at RVA 0x1008 are not patched during load.
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + code.len()].copy_from_slice(code);
    let mut session =
        GuestSession::load("shift.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    (report, session)
}

/// A guest computes (1 << 5) | 3 using SHL/OR and returns the result.
#[test]
fn guest_uses_shl_and_or_to_compute_a_bitmask() {
    let code = [
        0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
        0xC1, 0xE0, 0x05, // shl eax, 5  → 32
        0x83, 0xC8, 0x03, // or eax, 3   → 35
        0xC3, // ret
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 35);
    assert_eq!(report.steps, 4);
    let mnemonics: Vec<_> = session
        .step_records()
        .iter()
        .filter_map(|r| r.mnemonic.as_deref())
        .collect();
    assert!(mnemonics.contains(&"shl"), "{mnemonics:?}");
    assert!(mnemonics.contains(&"or"));
}

/// A guest shifts right by CL with the Intel count-mask rule.
#[test]
fn guest_uses_shr_by_cl_with_masked_count() {
    let code = [
        0xB9, 0x21, 0x00, 0x00, 0x00, // mov ecx, 33 (masked to 1)
        0xB8, 0x00, 0x00, 0x00, 0x80, // mov eax, 0x80000000
        0xD3, 0xE8, // shr eax, cl → 0x40000000
        0xC3,
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0x4000_0000);
    assert!(session
        .step_records()
        .iter()
        .any(|r| r.kind == StepKind::Executed && r.mnemonic.as_deref() == Some("shr")));
}

/// SAR is implemented in M61-B and preserves the sign bit in a guest.
#[test]
fn sar_preserves_sign_in_guest_execution() {
    let code = [
        0xB8, 0x00, 0x00, 0x00, 0x80, // mov eax, 0x80000000
        0xC1, 0xF8, 0x01, // sar eax, 1 → 0xC0000000
        0xC3,
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0xC000_0000);
    assert!(session
        .step_records()
        .iter()
        .any(|r| r.kind == StepKind::Executed && r.mnemonic.as_deref() == Some("sar")));
}

/// Trace schema v1/v2 compatibility is preserved after the CPU extension.
#[test]
fn trace_round_trip_still_works() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(boot.status, BootStatus::Success);
    assert_eq!(hle_call_stats(&boot.report).completed, 1);
    let file = xholy::core::pipeline::trace::TraceFile::from_boot(&boot, Vec::new());
    let json = export_trace_file(&file.report, Vec::new()).unwrap();
    let imported = import_trace_file(&json).unwrap();
    assert_eq!(imported.report, file.report);
    // Legacy v1 import still accepted.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["schema_version"] = serde_json::json!(1);
    assert!(import_trace_file(&value.to_string()).is_ok());
}

/// M33–M41 regression: guest COM dispatch and honest registry counts.
#[test]
fn earlier_milestones_remain_intact() {
    let xbox = xholy::core::hle::HleRegistry::with_known_entries();
    assert_eq!(xbox.modules.len(), 7);
    assert_eq!(xbox.functions.len(), 25);
    let mut count = (0, 0, 0, 0);
    for f in &xbox.functions {
        match f.state {
            xholy::core::hle::ImplementationState::Implemented => count.0 += 1,
            xholy::core::hle::ImplementationState::PartiallyImplemented => count.1 += 1,
            xholy::core::hle::ImplementationState::Unsupported => count.2 += 1,
            xholy::core::hle::ImplementationState::Unknown => count.3 += 1,
        }
    }
    assert_eq!(
        count,
        (2, 8, 2, 13),
        "M52 adds three physical-page failure paths"
    );
}
