//! M52 — verified Xbox physical-page failure paths.
//!
//! Microsoft's public console documentation specifies class-A ABIs and
//! documented failure results for these three APIs. xHoly has no Xbox
//! physical pages, PFN array, reservations or graphics MMU, so only those
//! truthful failure paths are implemented. No success, PFN validation or
//! GetLastError value is fabricated.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::xmem::XMEM_HEAP_BASE;
use xholy::core::hle::ImplementationState;
use xholy::core::loader::pe64;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::trace::hle_call_stats;
use xholy::core::pipeline::{GuestSession, StopReason};

const SUCCESS: u64 = 0x4D52;

/// Build a PE32+ guest with four `xmem.dll` imports:
/// `XMemAlloc` (0x1600), `XMemFreePhysicalPages` (0x1610),
/// `XMemMapPhysicalPages` (0x1620) and
/// `XMemMapPhysicalPagesScatter` (0x1630).
fn physical_page_guest() -> Vec<u8> {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");

    // Import descriptors 2..4 at file 0x814/0x828/0x83C; terminator 0x850.
    // Module names are packed at 0x900 (9 bytes each); symbol hint/name
    // entries start at 0x940 with generous spacing so long names cannot
    // overwrite a module name.
    for (base, name_rva, iat_rva) in [
        (0x800u32, 0x1500u32, 0x1600u32),
        (0x814, 0x1509, 0x1610),
        (0x828, 0x1512, 0x1620),
        (0x83C, 0x151B, 0x1630),
    ] {
        let b = base as usize;
        bytes[b + 12..b + 16].copy_from_slice(&name_rva.to_le_bytes());
        bytes[b + 16..b + 20].copy_from_slice(&iat_rva.to_le_bytes());
    }
    bytes[0x850..0x864].fill(0);

    for off in [0x900usize, 0x909, 0x912, 0x91B] {
        bytes[off..off + 9].copy_from_slice(b"xmem.dll\0");
    }
    for (hint_off, name) in [
        (0x940usize, "XMemAlloc"),
        (0x960, "XMemFreePhysicalPages"),
        (0x980, "XMemMapPhysicalPages"),
        (0x9A0, "XMemMapPhysicalPagesScatter"),
    ] {
        bytes[hint_off..hint_off + 2].fill(0);
        let start = hint_off + 2;
        bytes[start..start + name.len()].copy_from_slice(name.as_bytes());
        bytes[start + name.len()] = 0;
    }

    // IAT slots and terminator.
    for (off, hint_rva) in [
        (0xA00usize, 0x1540u64),
        (0xA10, 0x1560),
        (0xA20, 0x1580),
        (0xA30, 0x15A0),
    ] {
        bytes[off..off + 8].copy_from_slice(&hint_rva.to_le_bytes());
    }
    bytes[0xA38..0xA40].fill(0);

    // Guest code, with call displacements computed after layout.
    let mut code: Vec<u8> = Vec::new();
    let mut calls: Vec<(usize, u64)> = Vec::new(); // (offset, slot RVA)
    let push = |slice: &[u8], code: &mut Vec<u8>| code.extend_from_slice(slice);
    push(&[0xB9, 0x10, 0, 0, 0], &mut code); // mov ecx,16
    push(&[0x31, 0xD2], &mut code); //          xor edx,edx
    calls.push((code.len(), 0x1600));
    push(&[0xFF, 0x15, 0, 0, 0, 0], &mut code); // call XMemAlloc
    push(&[0x48, 0x89, 0xC3], &mut code); //      mov rbx,rax
    push(&[0xB9, 0x04, 0, 0, 0], &mut code); //   mov ecx,4
    push(&[0x48, 0x89, 0xDA], &mut code); //      mov rdx,rbx
    calls.push((code.len(), 0x1610));
    push(&[0xFF, 0x15, 0, 0, 0, 0], &mut code); // call XMemFreePhysicalPages
    push(&[0x48, 0x85, 0xC0], &mut code); //      test rax,rax (must be FALSE)
    let fail0 = code.len();
    push(&[0x75, 0], &mut code); //              jnz fail
    push(&[0x31, 0xC9], &mut code); //           xor ecx,ecx (VA = 0)
    push(&[0xBA, 0x04, 0, 0, 0], &mut code); //   mov edx,4
    push(&[0x4C, 0x8D, 0x43, 0x08], &mut code); // lea r8,[rbx+8]
    calls.push((code.len(), 0x1620));
    push(&[0xFF, 0x15, 0, 0, 0, 0], &mut code); // call XMemMapPhysicalPages
    push(&[0x48, 0x85, 0xC0], &mut code); //      test rax,rax
    let fail2 = code.len();
    push(&[0x75, 0], &mut code); //              jnz fail
    push(&[0x48, 0x89, 0xD9], &mut code); //      mov rcx,rbx
    push(&[0xBA, 0x04, 0, 0, 0], &mut code); //   mov edx,4
    push(&[0x4C, 0x8D, 0x43, 0x08], &mut code); // lea r8,[rbx+8]
    calls.push((code.len(), 0x1630));
    push(&[0xFF, 0x15, 0, 0, 0, 0], &mut code); // call XMemMapPhysicalPagesScatter
    push(&[0x48, 0x85, 0xC0], &mut code); //      test rax,rax
    let fail3 = code.len();
    push(&[0x75, 0], &mut code); //              jnz fail
    push(&[0xB8, 0x52, 0x4D, 0, 0], &mut code); // mov eax,0x4D52
    push(&[0xC3], &mut code); //                 ret (success)
    let fail_target = code.len();
    for at in [fail0, fail2, fail3] {
        code[at + 1] = (fail_target - (at + 2)) as u8;
    }
    push(&[0xB8, 0, 0, 0, 0], &mut code); //      failure: mov eax,0
    push(&[0xC3], &mut code); //                 ret
    for (offset, slot) in calls {
        let disp = slot as i64 - (0x1000 + offset as i64 + 6);
        code[offset + 2..offset + 6].copy_from_slice(&(disp as i32).to_le_bytes());
    }
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    bytes
}

#[test]
fn registry_states_and_evidence_are_updated() {
    let registry = xholy::core::hle::HleRegistry::with_known_entries();
    for name in [
        "XMemFreePhysicalPages",
        "XMemMapPhysicalPages",
        "XMemMapPhysicalPagesScatter",
    ] {
        assert_eq!(
            registry.function_state("xmem.dll", name),
            ImplementationState::PartiallyImplemented,
            "{name}"
        );
        let evidence = &registry.function_meta("xmem.dll", name).unwrap().evidence;
        assert!(evidence.contains("docs.xbox.com"), "{evidence}");
        assert!(evidence.contains("Xbox One"), "{evidence}");
        assert!(evidence.contains("not implemented"), "{evidence}");
    }
    // Blocked entries must remain untouched.
    assert_eq!(
        registry.function_state("xmem.dll", "XMemGetWorkingSetStatistics"),
        ImplementationState::Unknown
    );
    assert_eq!(
        registry.function_state("xmem.dll", "XMemVirtualAlloc"),
        ImplementationState::Unknown
    );
    assert_eq!(
        registry.function_state("gameinput.dll", "GameInputCreate"),
        ImplementationState::Unsupported
    );
}

#[test]
fn free_physical_pages_returns_false_without_touching_guest_memory() {
    let mut runtime = HleRuntime::with_foundation();
    let addr = {
        let result = runtime.dispatch(
            "xmem.dll",
            "XMemAlloc",
            &[HleValue::Unsigned(32), HleValue::Unsigned(0)],
        );
        assert_eq!(result.status, DispatchStatus::Completed);
        let Some(HleValue::Unsigned(a)) = result.value else {
            panic!("guest address expected");
        };
        a
    };
    assert!(addr >= XMEM_HEAP_BASE);
    assert!(runtime
        .context()
        .xmem
        .write(addr, b"guard-guard-guard")
        .is_ok());

    let result = runtime.dispatch(
        "xmem.dll",
        "XMemFreePhysicalPages",
        &[HleValue::Unsigned(4), HleValue::Unsigned(addr + 8)],
    );
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(result.value, Some(HleValue::Boolean(false)));
    // The declared by-value count makes a write-back ambiguous; nothing
    // is written, so the guest buffer is unchanged.
    assert_eq!(
        runtime.context_ref().xmem.read(addr, 17).unwrap(),
        b"guard-guard-guard"
    );
}

#[test]
fn free_physical_pages_rejects_wrong_arity() {
    let mut runtime = HleRuntime::with_foundation();
    for args in [
        vec![],
        vec![HleValue::Unsigned(1)],
        vec![
            HleValue::Unsigned(1),
            HleValue::Unsigned(2),
            HleValue::Unsigned(3),
        ],
    ] {
        let result = runtime.dispatch("xmem.dll", "XMemFreePhysicalPages", &args);
        assert_eq!(result.status, DispatchStatus::Failed);
        assert_eq!(result.value, None);
    }
    // Zero-valued arguments are valid shapes for a documented failure.
    let zero = runtime.dispatch(
        "xmem.dll",
        "XMemFreePhysicalPages",
        &[HleValue::Unsigned(0), HleValue::Unsigned(0)],
    );
    assert_eq!(zero.status, DispatchStatus::Completed);
    assert_eq!(zero.value, Some(HleValue::Boolean(false)));
}

#[test]
fn mapping_apis_return_documented_failures_without_guest_writes() {
    let mut runtime = HleRuntime::with_foundation();
    let addr = {
        let r = runtime.dispatch(
            "xmem.dll",
            "XMemAlloc",
            &[HleValue::Unsigned(32), HleValue::Unsigned(0)],
        );
        let Some(HleValue::Unsigned(a)) = r.value else {
            panic!();
        };
        a
    };
    runtime
        .context()
        .xmem
        .write(addr, b"guard-bytes-guard")
        .unwrap();

    let map = runtime.dispatch(
        "xmem.dll",
        "XMemMapPhysicalPages",
        &[
            HleValue::Unsigned(0),
            HleValue::Unsigned(4),
            HleValue::Unsigned(addr),
        ],
    );
    assert_eq!(map.status, DispatchStatus::Completed);
    assert_eq!(map.value, Some(HleValue::Null));

    let scatter = runtime.dispatch(
        "xmem.dll",
        "XMemMapPhysicalPagesScatter",
        &[
            HleValue::Unsigned(addr),
            HleValue::Unsigned(4),
            HleValue::Unsigned(addr + 16),
        ],
    );
    assert_eq!(scatter.status, DispatchStatus::Completed);
    assert_eq!(scatter.value, Some(HleValue::Boolean(false)));

    assert_eq!(
        runtime.context_ref().xmem.read(addr, 17).unwrap(),
        b"guard-bytes-guard"
    );

    // Repeated calls stay deterministic.
    let again = runtime.dispatch(
        "xmem.dll",
        "XMemMapPhysicalPagesScatter",
        &[
            HleValue::Unsigned(addr),
            HleValue::Unsigned(4),
            HleValue::Unsigned(addr + 16),
        ],
    );
    assert_eq!(again.value, Some(HleValue::Boolean(false)));
}

#[test]
fn mapping_apis_reject_wrong_arity() {
    let mut runtime = HleRuntime::with_foundation();
    for name in ["XMemMapPhysicalPages", "XMemMapPhysicalPagesScatter"] {
        for n in [0usize, 2, 4] {
            let args: Vec<HleValue> = (0..n).map(|_| HleValue::Unsigned(0)).collect();
            let result = runtime.dispatch("xmem.dll", name, &args);
            assert_eq!(result.status, DispatchStatus::Failed, "{name}/{n}");
        }
    }
}

#[test]
fn guest_exercises_all_three_apis_through_the_iat() {
    let bytes = physical_page_guest();
    let mut session =
        GuestSession::load("phys.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), SUCCESS);

    assert_eq!(report.imports.len(), 4);
    let names: Vec<&str> = report.imports.iter().map(|i| i.symbol.as_str()).collect();
    assert!(names.contains(&"XMemFreePhysicalPages"));
    assert!(names.contains(&"XMemMapPhysicalPages"));
    assert!(names.contains(&"XMemMapPhysicalPagesScatter"));

    let dispatched: Vec<(String, String)> = report
        .dispatches()
        .map(|e| match e {
            DiagnosticEvent::HleDispatch { module, symbol, .. } => (module.clone(), symbol.clone()),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        dispatched,
        vec![
            ("xmem.dll".into(), "XMemAlloc".into()),
            ("xmem.dll".into(), "XMemFreePhysicalPages".into()),
            ("xmem.dll".into(), "XMemMapPhysicalPages".into()),
            ("xmem.dll".into(), "XMemMapPhysicalPagesScatter".into()),
        ]
    );
    assert_eq!(hle_call_stats(&report).completed, 4);
}

#[test]
fn guest_reports_a_failed_allocation_instead_of_success() {
    let mut bytes = physical_page_guest();
    // mov ecx,16 -> mov ecx,0 at code offset 1: XMemAlloc rejects zero size.
    bytes[0x401..0x405].fill(0);
    let mut session =
        GuestSession::load("phys.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    match &report.stop {
        StopReason::HleFailure { symbol, .. } => assert_eq!(symbol, "XMemAlloc"),
        other => panic!("expected HLE failure, got {other:?}"),
    }
    assert_ne!(report.cpu.register(reg::RAX), SUCCESS);
}
