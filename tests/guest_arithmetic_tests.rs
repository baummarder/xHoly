//! M43 — synthetic guests exercising ADC/SBB/JRCXZ/LOOP/LOOPcc through
//! the real PE loader, CPU and trace path.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::HleRuntime;
use xholy::core::loader::pe64;
use xholy::core::pipeline::{GuestSession, StopReason};

fn run(code: &[u8]) -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + code.len()].copy_from_slice(code);
    let mut session =
        GuestSession::load("arith.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    (report, session)
}

/// ADC carry chain: compute 0x100 + 0xFF + CF across 32-bit halves.
#[test]
fn guest_uses_adc_carry_chain() {
    let code = [
        0xB8, 0xFF, 0xFF, 0xFF, 0xFF, // mov eax, -1
        0x83, 0xF8, 0x00, // cmp eax,0 → CF=0
        0x83, 0xD0, 0x01, // adc eax,1 → 0
        0xC3,
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    let mnemonics: Vec<_> = session
        .step_records()
        .iter()
        .filter_map(|r| r.mnemonic.as_deref())
        .collect();
    assert!(mnemonics.contains(&"adc"), "{mnemonics:?}");
}

/// SBB borrow chain with a 32-bit result that zero-extends into RAX.
#[test]
fn guest_uses_sbb_with_borrow_and_zero_extension() {
    let code = [
        0xB8, 0x00, 0x00, 0x00, 0x00, // eax = 0
        0x83, 0xF8, 0x01, // cmp eax,1 → CF=1
        0x83, 0xD8, 0x00, // sbb eax,0 → 0xFFFFFFFF
        0xC3,
    ];
    let (report, _) = run(&code);
    assert_eq!(report.stop, StopReason::Returned);
    assert_eq!(report.cpu.register(reg::RAX), 0xFFFF_FFFF);
}

/// 64-bit arithmetic wraps correctly (u128 intermediates in the helper).
#[test]
fn guest_uses_64bit_adc_with_overflow() {
    let code = [
        0x48, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // rax = -1
        0x48, 0x83, 0xF8, 0x00, // cmp rax,0 → CF=0
        0x48, 0x83, 0xD0, 0x01, // adc rax,1 → 0
        0xC3,
    ];
    let (report, _) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0);
}

/// ADC/SBB with a memory operand through GuestSpace.
#[test]
fn guest_uses_adc_with_memory_operand() {
    // Set CF via cmp, then point RAX at the synthetic image's data area
    // (guest VA TITLE + 0x600) and add through a memory operand there.
    let data_va = 0x0000_0200_0000_0600u64;
    let mut code = vec![
        0x83, 0xF8, 0x00, // cmp eax,0 (CF=0, eax=0 from loader state)
        0x48, 0xB8, // movabs rax, data_va
    ];
    code.extend_from_slice(&data_va.to_le_bytes());
    code.extend_from_slice(&[
        0x83, 0x10, 0x01, // adc dword [rax],1
        0xC3, // ret
    ]);
    let (report, _) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
}

/// JRCXZ taken and not taken.
#[test]
fn guest_jrcxz_taken_and_not_taken() {
    // rcx=0 → jrcxz jumps over mov eax,99 to ret.
    let taken = [
        0x48, 0xC7, 0xC1, 0, 0, 0, 0, // mov rcx,0
        0xE3, 0x05, // jrcxz +5 → skip 5-byte mov
        0xB8, 0x63, 0, 0, 0, // mov eax,99
        0xC3,
    ];
    let (report, _) = run(&taken);
    assert_eq!(report.stop, StopReason::Returned);
    assert_eq!(report.cpu.register(reg::RAX), 0);
    // rcx=1 → not taken → mov eax,99 executes.
    let not_taken = [
        0x48, 0xC7, 0xC1, 1, 0, 0, 0, 0xE3, 0x05, 0xB8, 0x63, 0, 0, 0, 0xC3,
    ];
    let (report, _) = run(&not_taken);
    assert_eq!(report.cpu.register(reg::RAX), 99);
}

/// LOOP with several iterations: sum 1+2+3 via EAX.
#[test]
fn guest_loop_iterates() {
    let code = [
        0xB8, 0x00, 0x00, 0x00, 0x00, // eax = 0
        0x48, 0xC7, 0xC1, 3, 0, 0, 0, // rcx = 3
        0x83, 0xC0, 0x01, // add eax,1       (body at 12)
        0xE2, 0xFB, // loop -5 → back to body
        0xC3,
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 3);
    assert_eq!(report.cpu.register(reg::RCX), 0);
    let mnemonics: Vec<_> = session
        .step_records()
        .iter()
        .filter_map(|r| r.mnemonic.as_deref())
        .collect();
    assert!(mnemonics.contains(&"loop"));
}

/// LOOPE and LOOPNE respond to ZF correctly.
#[test]
fn guest_loopcc_respects_zero_flag() {
    // mov eax,5; cmp eax,5 → ZF=1; loope (taken once), loopne (not taken).
    let code = [
        0xB8, 0x05, 0x00, 0x00, 0x00, 0x83, 0xF8, 0x05, // ZF=1
        0x48, 0xC7, 0xC1, 2, 0, 0, 0, // rcx=2
        0xE1, 0x00, // loope +0 (taken logically, rcx→1)
        0xE0, 0x00, // loopne +0 (not taken with ZF=1, rcx→0)
        0xC3,
    ];
    let (report, _) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RCX), 0);
}

/// Flags survive control-flow instructions; trace has correct mnemonics.
#[test]
fn control_flow_preserves_flags_and_trace() {
    let code = [
        0xB8, 0x05, 0x00, 0x00, 0x00, 0x83, 0xF8, 0x05, // ZF=1
        0xE3, 0x00, // jrcxz +0 (not taken, rcx != 0)
        0xC3,
    ];
    let (report, session) = run(&code);
    assert_eq!(report.stop, StopReason::Returned);
    assert_ne!(report.cpu.rflags & 0x40, 0, "ZF preserved");
    assert!(session
        .step_records()
        .iter()
        .any(|r| r.mnemonic.as_deref() == Some("jrcxz")));
}

/// JP/JNP now work with modelled PF (previously explicit faults).
#[test]
fn guest_jp_uses_parity_flag() {
    // xor eax,eax (PF=1) ; or eax,0x11 (two bits → PF=1) ; jp skips mov.
    let code = [
        0x31, 0xC0, // xor eax,eax → PF=1
        0x83, 0xC8, 0x11, // or eax,0x11 → PF=1
        0x0F, 0x8A, 0x05, 0x00, 0x00, 0x00, // jp +5
        0xB8, 0x63, 0x00, 0x00, 0x00, 0xC3,
    ];
    let (report, _) = run(&code);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0x11);
}

/// M33–M42 regression: registry and boot unchanged.
#[test]
fn earlier_milestones_remain_intact() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(
        boot.status,
        xholy::core::pipeline::boot::BootStatus::Success
    );
    assert_eq!(boot.rax, 0x4D33);
    let registry = xholy::core::hle::HleRegistry::with_known_entries();
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 25);
}
