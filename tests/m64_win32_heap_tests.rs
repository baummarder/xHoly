//! M64 — guest-IAT verification of the class-A XMemCreateWin32Heap
//! failure path. No Xbox heap handle is fabricated.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::{HleRegistry, ImplementationState};
use xholy::core::loader::pe64;
use xholy::core::memory::regions;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::{GuestSession, StopReason};

fn run_guest() -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    // mov ecx, 1            (HeapFlags: opaque, not decoded)
    // mov rdx, imm64        (baseAddress: opaque, not read)
    // call [rip+0x5eb]      -> IAT slot at RVA 0x1600
    // ret
    let base = regions::TITLE + 0x1800;
    let code = [
        0xB9,
        0x01,
        0x00,
        0x00,
        0x00, // mov ecx, 1
        0x48,
        0xBA, // mov rdx, imm64
        base as u8,
        (base >> 8) as u8,
        (base >> 16) as u8,
        (base >> 24) as u8,
        (base >> 32) as u8,
        (base >> 40) as u8,
        (base >> 48) as u8,
        (base >> 56) as u8,
        0xFF,
        0x15,
        0xEB,
        0x05,
        0x00,
        0x00, // call [rip+0x5eb]
        0xC3, // ret
    ];
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemCreateWin32Heap");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session =
        GuestSession::load("heap.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    (report, session)
}

#[test]
fn registry_declares_a_class_a_partial_create_heap_shim() {
    let registry = HleRegistry::with_known_entries();
    let meta = registry
        .function_meta("xmem.dll", "XMemCreateWin32Heap")
        .expect("class-A API must be registered");
    assert_eq!(meta.state, ImplementationState::PartiallyImplemented);
    assert!(meta.evidence.contains("docs.xbox.com"), "{}", meta.evidence);
    assert!(meta.evidence.contains("Xbox One family + Series"));
    assert_eq!(meta.abi, xholy::core::hle::AbiKnowledge::Verified);
}

#[test]
fn dispatch_completes_with_null_and_keeps_guest_arguments_untouched() {
    let mut runtime = HleRuntime::with_foundation();
    let args = [
        HleValue::Unsigned(1),
        HleValue::Unsigned(regions::TITLE + 0x1800),
    ];
    let result = runtime.dispatch("xmem.dll", "XMemCreateWin32Heap", &args);
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(result.value, Some(HleValue::Null));
}

#[test]
fn guest_sees_null_from_the_documented_failure_path() {
    let (report, _session) = run_guest();
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0, "HANDLE NULL");
    assert_eq!(report.cpu.register(reg::RCX), 1, "flags argument preserved");
    assert_eq!(
        report.cpu.register(reg::RDX),
        regions::TITLE + 0x1800,
        "baseAddress argument preserved"
    );
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.imports[0].symbol, "XMemCreateWin32Heap");
    assert_eq!(
        report.imports[0].state,
        ImplementationState::PartiallyImplemented
    );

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
            assert_eq!(symbol, "XMemCreateWin32Heap");
            assert_eq!(args, &[1, regions::TITLE + 0x1800]);
            assert_eq!(*status, DispatchStatus::Completed);
            assert_eq!(*value, Some(0));
        }
        other => panic!("unexpected event: {other:?}"),
    }
}
