//! M49 — synthetic guest runtime: a single PE32+ program performing a full
//! allocation → write → read → compare → query → free → exit lifecycle.
//!
//! Everything runs through the existing loader, GuestSpace, x64 CPU,
//! Microsoft x64 ABI, single HLE dispatcher and trace system. No second
//! emulator, loader or dispatcher is introduced.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::HleRuntime;
use xholy::core::hle::xmem::XMEM_HEAP_BASE;
use xholy::core::hle::ImplementationState;
use xholy::core::loader::pe64;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::trace::{export_trace_file, import_trace_file, TraceKind};
use xholy::core::pipeline::{ExecutionReport, GuestSession, StopReason};

/// Reusable assertion harness for synthetic guest programs.
struct GuestRun {
    report: ExecutionReport,
    session: GuestSession,
}

impl GuestRun {
    fn lifecycle() -> Self {
        Self::from_bytes(pe64::synthetic_lifecycle_guest(), 1_000)
    }

    fn from_bytes(bytes: Vec<u8>, max_steps: u64) -> Self {
        let mut session =
            GuestSession::load("lifecycle.exe", &bytes, HleRuntime::with_foundation())
                .expect("synthetic guest must load");
        let report = session.run(max_steps);
        Self { report, session }
    }

    fn returned(self) -> Self {
        assert_eq!(
            self.report.stop,
            StopReason::Returned,
            "unexpected stop: {:?}",
            self.report.stop
        );
        self
    }

    fn rax(self, expected: u64) -> Self {
        assert_eq!(self.report.cpu.register(reg::RAX), expected);
        self
    }

    fn dispatch_pairs(&self) -> Vec<(String, String)> {
        self.report
            .dispatches()
            .map(|event| match event {
                DiagnosticEvent::HleDispatch {
                    ref module,
                    ref symbol,
                    ..
                } => (module.clone(), symbol.clone()),
                _ => unreachable!("HleDispatch only"),
            })
            .collect()
    }
}

#[test]
fn lifecycle_guest_resolves_three_xmem_imports() {
    let run = GuestRun::lifecycle();
    assert_eq!(run.report.imports.len(), 3, "{:?}", run.report.imports);
    for import in &run.report.imports {
        assert_eq!(import.module, "xmem.dll");
        let expected = if import.symbol == "XMemIsToolsMemAvailable" {
            ImplementationState::Implemented
        } else {
            ImplementationState::PartiallyImplemented
        };
        assert_eq!(import.state, expected, "{}", import.symbol);
    }
    let names: Vec<&str> = run
        .report
        .imports
        .iter()
        .map(|i| i.symbol.as_str())
        .collect();
    assert!(names.contains(&"XMemAlloc"));
    assert!(names.contains(&"XMemFree"));
    assert!(names.contains(&"XMemIsToolsMemAvailable"));
}

#[test]
fn lifecycle_guest_executes_all_calls_in_order_and_exits_successfully() {
    let run = GuestRun::lifecycle()
        .returned()
        .rax(pe64::SYNTHETIC_LIFECYCLE_SUCCESS);
    let pairs = run.dispatch_pairs();
    assert_eq!(
        pairs,
        vec![
            ("xmem.dll".into(), "XMemAlloc".into()),
            ("xmem.dll".into(), "XMemIsToolsMemAvailable".into()),
            ("xmem.dll".into(), "XMemFree".into()),
        ],
        "the guest must make three ordered HLE calls"
    );
    assert!(
        run.report.steps >= 12,
        "all lifecycle instructions must retire"
    );
    let _ = &run.session;
}

#[test]
fn lifecycle_guest_uses_a_valid_guest_pointer_and_truthful_query_result() {
    let run = GuestRun::lifecycle();
    let mut values = Vec::new();
    for event in run.report.dispatches() {
        match event {
            DiagnosticEvent::HleDispatch { value, .. } => values.push(*value),
            _ => unreachable!(),
        }
    }
    assert_eq!(values.len(), 3);
    let allocation = values[0].expect("XMemAlloc must return a guest address");
    assert!(
        allocation >= XMEM_HEAP_BASE,
        "no host pointer may be returned"
    );
    assert_eq!(allocation % 16, 0, "xHoly's documented fallback alignment");
    assert_eq!(values[1], Some(0), "tools memory is FALSE");
    assert_eq!(values[2], Some(0), "XMemFree returns VOID/NULL");

    // The guest wrote and read back the marker through GuestSpace; a wrong
    // value would have taken the explicit failure branch (RAX = 0).
    assert_eq!(
        run.report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_LIFECYCLE_SUCCESS
    );
}

#[test]
fn lifecycle_guest_trace_is_versioned_and_reimportable() {
    let run = GuestRun::lifecycle();
    let text = export_trace_file(&run.report, Vec::new()).expect("export trace file");
    let imported = import_trace_file(&text).expect("reimport trace file");
    assert_eq!(imported.kind, TraceKind::Execution);
    assert_eq!(imported.report.stop, StopReason::Returned);
    assert_eq!(imported.report.dispatches().count(), 3);
    assert_eq!(
        imported.report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_LIFECYCLE_SUCCESS
    );
}

#[test]
fn a_failed_comparison_takes_the_defined_failure_exit() {
    let mut bytes = pe64::synthetic_lifecycle_guest();
    // cmp ecx, 0x22 -> cmp ecx, 0x23 at code offset 0x1C.
    bytes[0x400 + 0x1C] = 0x23;
    let run = GuestRun::from_bytes(bytes, 1_000).returned().rax(0);
    assert_eq!(
        run.dispatch_pairs().len(),
        1,
        "the guest must stop after the failed comparison"
    );
}

#[test]
fn failed_allocation_is_a_typed_hle_failure_not_a_success() {
    let mut bytes = pe64::synthetic_lifecycle_guest();
    // mov ecx, 64 -> mov ecx, 0: XMemAlloc rejects zero size.
    bytes[0x400 + 0x01..0x400 + 0x05].fill(0);
    let run = GuestRun::from_bytes(bytes, 1_000);
    match &run.report.stop {
        StopReason::HleFailure { symbol, .. } => assert_eq!(symbol, "XMemAlloc"),
        other => panic!("expected HLE failure, got {other:?}"),
    }
    assert_ne!(
        run.report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_LIFECYCLE_SUCCESS
    );
}

#[test]
fn step_budget_exhaustion_is_not_reported_as_success() {
    let run = GuestRun::from_bytes(pe64::synthetic_lifecycle_guest(), 1);
    assert_eq!(run.report.stop, StopReason::StepsExhausted);
    assert_ne!(
        run.report.cpu.register(reg::RAX),
        pe64::SYNTHETIC_LIFECYCLE_SUCCESS
    );
}
