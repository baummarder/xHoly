//! M44/M45 — real Xbox HLE APIs under `xmem.dll`:
//! `XMemIsToolsMemAvailable` and `XMemGetTitleHeap`.
//!
//! Public Microsoft GDK documentation (class A, docs.xbox.com) specifies
//! both as argument-free queries supported on Xbox One family and Xbox
//! Series consoles. xHoly has no profiling mode and no Xbox title
//! partition, so FALSE / NULL are the truthful results. No fake success,
//! no invented heap identity, no NDA structures.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::{HleRegistry, ImplementationState};
use xholy::core::loader::pe64;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::trace::hle_call_stats;
use xholy::core::pipeline::{GuestSession, StopReason};

/// Call an argument-free API through a real PE32+ IAT slot and the single
/// dispatcher. `leading` may clobber integer argument registers: arity 0
/// means the ABI must not read them or touch stack shadow space.
fn run_guest(
    symbol: &str,
    leading: &[u8],
) -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    // mov ecx,0 ; [leading] ; call [rip+disp] ; ret
    // IAT slot RVA 0x1600; call begins at RVA 0x1005+leading.len().
    let call_offset = 5 + leading.len();
    let next_rip = 0x1000u64 + call_offset as u64 + 6;
    let disp = 0x1600u64 - next_rip;
    let mut code = vec![0xB9, 0x00, 0x00, 0x00, 0x00]; // mov ecx, 0 (unused)
    code.extend_from_slice(leading);
    code.extend_from_slice(&[0xFF, 0x15]);
    code.extend_from_slice(&(disp as i32).to_le_bytes());
    code.push(0xC3); // ret

    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", symbol);
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session =
        GuestSession::load("tools.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    (report, session)
}

#[test]
fn tools_memory_query_is_a_real_implemented_xbox_api() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(
        registry.function_state("xmem.dll", "XMemIsToolsMemAvailable"),
        ImplementationState::Implemented,
        "public console-documented query must be Implemented"
    );
    let evidence = registry
        .function_meta("xmem.dll", "XMemIsToolsMemAvailable")
        .unwrap()
        .evidence
        .clone();
    assert!(evidence.contains("docs.xbox.com"), "{evidence}");
    assert!(evidence.contains("Xbox Series"), "{evidence}");
}

#[test]
fn zero_argument_dispatch_returns_false_without_faking_success() {
    let mut runtime = HleRuntime::with_foundation();
    let result = runtime.dispatch("xmem.dll", "XMemIsToolsMemAvailable", &[]);
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(result.value, Some(HleValue::Boolean(false)));
    // Extra arguments are refused explicitly.
    let bad = runtime.dispatch(
        "xmem.dll",
        "XMemIsToolsMemAvailable",
        &[HleValue::Unsigned(1)],
    );
    assert_eq!(bad.status, DispatchStatus::Failed);
    assert_eq!(bad.value, None);
}

#[test]
fn guest_calls_xbox_api_through_iat_and_sees_false() {
    let (report, session) = run_guest("XMemIsToolsMemAvailable", &[]);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0, "BOOL FALSE");
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.imports[0].module, "xmem.dll");
    assert_eq!(report.imports[0].symbol, "XMemIsToolsMemAvailable");
    assert_eq!(report.imports[0].state, ImplementationState::Implemented);

    let dispatch = report.dispatches().next().expect("one HLE dispatch");
    match dispatch {
        DiagnosticEvent::HleDispatch {
            module,
            symbol,
            args,
            status,
            value,
            ..
        } => {
            assert_eq!(module, "xmem.dll");
            assert_eq!(symbol, "XMemIsToolsMemAvailable");
            assert!(args.is_empty());
            assert_eq!(*status, DispatchStatus::Completed);
            assert_eq!(*value, Some(0));
        }
        _ => unreachable!(),
    }
    assert_eq!(hle_call_stats(&report).completed, 1);
    assert!(!report.render_text().contains('%'), "no compatibility %");
    let _ = session;
}

#[test]
fn title_heap_query_is_a_real_implemented_xbox_api() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(
        registry.function_state("xmem.dll", "XMemGetTitleHeap"),
        ImplementationState::Implemented,
        "public console-documented query must be Implemented"
    );
    let evidence = registry
        .function_meta("xmem.dll", "XMemGetTitleHeap")
        .unwrap()
        .evidence
        .clone();
    assert!(evidence.contains("docs.xbox.com"), "{evidence}");
    assert!(evidence.contains("Xbox Series"), "{evidence}");
    assert!(evidence.contains("title partition"), "{evidence}");
}

#[test]
fn title_heap_dispatch_returns_null_and_refuses_arguments() {
    let mut runtime = HleRuntime::with_foundation();
    let ok = runtime.dispatch("xmem.dll", "XMemGetTitleHeap", &[]);
    assert_eq!(ok.status, DispatchStatus::Completed);
    assert_eq!(ok.value, Some(HleValue::Null));
    // A PVOID query has no parameters; extra arguments are a typed fault.
    let bad = runtime.dispatch("xmem.dll", "XMemGetTitleHeap", &[HleValue::Unsigned(1)]);
    assert_eq!(bad.status, DispatchStatus::Failed);
    assert_eq!(bad.value, None);
}

#[test]
fn guest_calls_title_heap_query_through_iat_and_sees_null() {
    // Clobber RCX/RDX before the call: arity 0 must not read them or touch
    // stack shadow space (Microsoft x64 ABI).
    let leading = [
        0x48, 0xC7, 0xC1, 0xEF, 0xBE, 0xAD, 0xDE, // mov rcx, 0xDEADBEEF
        0x48, 0xC7, 0xC2, 0x78, 0x56, 0x34, 0x12, // mov rdx, 0x12345678
    ];
    let (report, session) = run_guest("XMemGetTitleHeap", &leading);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0, "PVOID NULL");
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.imports[0].module, "xmem.dll");
    assert_eq!(report.imports[0].symbol, "XMemGetTitleHeap");
    assert_eq!(report.imports[0].state, ImplementationState::Implemented);

    let dispatch = report.dispatches().next().expect("one HLE dispatch");
    match dispatch {
        DiagnosticEvent::HleDispatch {
            module,
            symbol,
            args,
            status,
            value,
            ..
        } => {
            assert_eq!(module, "xmem.dll");
            assert_eq!(symbol, "XMemGetTitleHeap");
            assert!(args.is_empty(), "arity 0 ignores guest register garbage");
            assert_eq!(*status, DispatchStatus::Completed);
            assert_eq!(*value, Some(0));
        }
        _ => unreachable!(),
    }
    assert_eq!(hle_call_stats(&report).completed, 1);
    let _ = session;
}

#[test]
fn registry_tally_reflects_two_implemented_xbox_apis() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 25);
    let mut count = (0, 0, 0, 0);
    for function in &registry.functions {
        match function.state {
            ImplementationState::Implemented => count.0 += 1,
            ImplementationState::PartiallyImplemented => count.1 += 1,
            ImplementationState::Unsupported => count.2 += 1,
            ImplementationState::Unknown => count.3 += 1,
        }
    }
    assert_eq!(
        count,
        (2, 8, 2, 13),
        "M52 adds three physical-page failure paths"
    );
    // Everything else stays honest: GameInput / D3D12-XS unchanged.
    assert_eq!(
        registry.function_state("xmem.dll", "XMemIsToolsMemAvailable"),
        ImplementationState::Implemented
    );
    assert_eq!(
        registry.function_state("gameinput.dll", "GameInputCreate"),
        ImplementationState::Unsupported
    );
    assert_eq!(
        registry.function_state("d3d12_xs.dll", "D3D12CreateDevice"),
        ImplementationState::Unsupported
    );
    assert_eq!(
        registry.function_state("xmem.dll", "XMemAlloc"),
        ImplementationState::PartiallyImplemented,
        "NDA attributes keep XMemAlloc partial"
    );
}

#[test]
fn xholy_vm_services_stay_outside_the_xbox_rating() {
    assert_eq!(
        HleRegistry::with_known_entries().function_state("xh_vm.sys.dll", "VmTicks"),
        ImplementationState::Unknown
    );
    let vm = HleRegistry::with_xh_vm_entries();
    assert_eq!(vm.modules.len(), 5);
    assert_eq!(vm.functions.len(), 22);
    for module in &vm.modules {
        assert!(module.evidence.contains("NOT an Xbox API"));
    }
}

#[test]
fn earlier_milestones_remain_intact() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(
        boot.status,
        xholy::core::pipeline::boot::BootStatus::Success
    );
    assert_eq!(boot.rax, 0x4D33);
    let compute = pe64::SYNTHETIC_COMPUTE_CODE;
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + compute.len()].copy_from_slice(compute);
    let mut session =
        GuestSession::load("compute.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned);
    assert_eq!(report.cpu.register(reg::RAX), 16);
}
