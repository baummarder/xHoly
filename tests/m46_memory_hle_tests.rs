//! M46 — Xbox memory HLE audit and documented failure-path queries.
//!
//! Public class-A console documentation (docs.xbox.com, Xbox One family +
//! Series) defines `XMemGetWin32HeapStatistics(HANDLE, PWIN32_HEAP_STATISTICS)`
//! and `XMemGetWin32HeapName(HANDLE, PSTR, SIZE_T, PSIZE_T)`. xHoly has no
//! Xbox Win32 heap objects, so FALSE without touching guest buffers is the
//! documented truthful result. The success paths are not implemented, so
//! both entries stay PartiallyImplemented — no fake success, no invented
//! statistics, names, handles or error codes.

use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::xmem::{GuestHeap, DEFAULT_ALIGNMENT, XMEM_HEAP_BASE, XMEM_HEAP_SIZE};
use xholy::core::hle::{HleRegistry, ImplementationState};
use xholy::core::loader::pe64;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::trace::hle_call_stats;
use xholy::core::pipeline::{GuestSession, StopReason};

/// Call an `xmem.dll` export through a real PE32+ IAT slot.
///
/// `prologue` sets the argument registers (RCX/RDX/R8/R9) before the call.
/// The ABI reads exactly the registered arity, so extra registers are safe.
fn run_guest(
    symbol: &str,
    prologue: &[u8],
) -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    let call_rva = 0x1000u64 + prologue.len() as u64;
    let next_rip = call_rva + 6; // ff 15 disp32
    let disp = 0x1600u64 - next_rip;
    let mut code = Vec::new();
    code.extend_from_slice(prologue);
    code.extend_from_slice(&[0xFF, 0x15]);
    code.extend_from_slice(&(disp as i32).to_le_bytes());
    code.push(0xC3); // ret

    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", symbol);
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session = GuestSession::load("m46.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let report = session.run(1_000);
    (report, session)
}

/// `mov ecx, imm32` — RCX (arg 1).
fn ecx(value: u32) -> [u8; 5] {
    let mut b = [0xB9, 0, 0, 0, 0];
    b[1..].copy_from_slice(&value.to_le_bytes());
    b
}

/// `mov edx, imm32` — RDX (arg 2).
fn edx(value: u32) -> [u8; 5] {
    let mut b = [0xBA, 0, 0, 0, 0];
    b[1..].copy_from_slice(&value.to_le_bytes());
    b
}

/// `mov r8d, imm32` — R8 (arg 3).
fn r8d(value: u32) -> [u8; 6] {
    let mut b = [0x41, 0xB8, 0, 0, 0, 0];
    b[2..].copy_from_slice(&value.to_le_bytes());
    b
}

/// `mov r9d, imm32` — R9 (arg 4).
fn r9d(value: u32) -> [u8; 6] {
    let mut b = [0x41, 0xB9, 0, 0, 0, 0];
    b[2..].copy_from_slice(&value.to_le_bytes());
    b
}

#[test]
fn win32_heap_queries_have_public_evidence_and_honest_states() {
    let registry = HleRegistry::with_known_entries();
    for symbol in ["XMemGetWin32HeapStatistics", "XMemGetWin32HeapName"] {
        assert_eq!(
            registry.function_state("xmem.dll", symbol),
            ImplementationState::PartiallyImplemented,
            "{symbol}"
        );
        let evidence = registry
            .function_meta("xmem.dll", symbol)
            .unwrap()
            .evidence
            .clone();
        assert!(evidence.contains("docs.xbox.com"), "{evidence}");
        assert!(evidence.contains("Xbox One"), "{evidence}");
        assert!(evidence.contains("FALSE"), "{evidence}");
    }
}

#[test]
fn win32_heap_queries_reject_wrong_argument_counts() {
    let mut runtime = HleRuntime::with_foundation();
    for (symbol, valid_arity) in [
        ("XMemGetWin32HeapStatistics", 2),
        ("XMemGetWin32HeapName", 4),
    ] {
        for arity in [0usize, 1, 3, 5] {
            if arity == valid_arity {
                continue;
            }
            let args: Vec<HleValue> = (0..arity)
                .map(|i| HleValue::Unsigned(0x40 + i as u64))
                .collect();
            let result = runtime.dispatch("xmem.dll", symbol, &args);
            assert_eq!(result.status, DispatchStatus::Failed, "{symbol}/{arity}");
            assert_eq!(result.value, None);
        }
    }
}

#[test]
fn win32_heap_queries_return_false_for_the_documented_shape() {
    let mut runtime = HleRuntime::with_foundation();
    let stats = runtime.dispatch(
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &[HleValue::Unsigned(0x40), HleValue::Unsigned(0x200)],
    );
    assert_eq!(stats.status, DispatchStatus::Completed);
    assert_eq!(stats.value, Some(HleValue::Boolean(false)));
    let name = runtime.dispatch(
        "xmem.dll",
        "XMemGetWin32HeapName",
        &[
            HleValue::Unsigned(0x40),
            HleValue::Unsigned(0x200),
            HleValue::Unsigned(9),
            HleValue::Unsigned(0x300),
        ],
    );
    assert_eq!(name.status, DispatchStatus::Completed);
    assert_eq!(name.value, Some(HleValue::Boolean(false)));
}

#[test]
fn guest_calls_heap_statistics_query_through_iat() {
    let mut prologue = Vec::new();
    prologue.extend_from_slice(&ecx(0x40));
    prologue.extend_from_slice(&edx(0x200));
    let (report, _session) = run_guest("XMemGetWin32HeapStatistics", &prologue);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0, "BOOL FALSE");
    assert_eq!(report.imports.len(), 1);
    assert_eq!(report.imports[0].module, "xmem.dll");
    assert_eq!(report.imports[0].symbol, "XMemGetWin32HeapStatistics");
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
            assert_eq!(symbol, "XMemGetWin32HeapStatistics");
            assert_eq!(args, &vec![0x40, 0x200]);
            assert_eq!(*status, DispatchStatus::Completed);
            assert_eq!(*value, Some(0));
        }
        _ => unreachable!(),
    }
    assert_eq!(hle_call_stats(&report).completed, 1);
}

#[test]
fn guest_calls_heap_name_query_through_iat_with_four_register_args() {
    let mut prologue = Vec::new();
    prologue.extend_from_slice(&ecx(0x40));
    prologue.extend_from_slice(&edx(0x200));
    prologue.extend_from_slice(&r8d(9));
    prologue.extend_from_slice(&r9d(0x300));
    let (report, _session) = run_guest("XMemGetWin32HeapName", &prologue);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(reg::RAX), 0, "BOOL FALSE");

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
            assert_eq!(symbol, "XMemGetWin32HeapName");
            assert_eq!(args, &vec![0x40, 0x200, 9, 0x300]);
            assert_eq!(*status, DispatchStatus::Completed);
            assert_eq!(*value, Some(0));
        }
        _ => unreachable!(),
    }
    assert_eq!(hle_call_stats(&report).completed, 1);
}

#[test]
fn title_heap_absence_is_never_replaced_by_the_xholy_guest_heap() {
    let (report, _session) = run_guest("XMemGetTitleHeap", &[]);
    assert_eq!(report.stop, StopReason::Returned);
    assert_eq!(report.cpu.register(reg::RAX), 0, "NULL");
    assert_ne!(
        XMEM_HEAP_BASE, 0,
        "the xHoly heap exists but is not an Xbox title heap"
    );
    let dispatch = report.dispatches().next().expect("one HLE dispatch");
    match dispatch {
        DiagnosticEvent::HleDispatch { args, value, .. } => {
            assert!(args.is_empty());
            assert_eq!(*value, Some(0));
        }
        _ => unreachable!(),
    }
}

#[test]
fn tools_memory_query_stays_false_after_m46() {
    let mut runtime = HleRuntime::with_foundation();
    let result = runtime.dispatch("xmem.dll", "XMemIsToolsMemAvailable", &[]);
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(result.value, Some(HleValue::Boolean(false)));
    let (report, _session) = run_guest("XMemIsToolsMemAvailable", &[]);
    assert_eq!(report.stop, StopReason::Returned);
    assert_eq!(report.cpu.register(reg::RAX), 0);
}

#[test]
fn guest_allocations_stay_inside_the_guest_heap_without_host_pointers() {
    let mut runtime = HleRuntime::with_foundation();
    let alloc = runtime.dispatch(
        "xmem.dll",
        "XMemAlloc",
        &[HleValue::Unsigned(32), HleValue::Unsigned(0xABCD)],
    );
    assert_eq!(alloc.status, DispatchStatus::Completed);
    let HleValue::Unsigned(addr) = alloc.value.unwrap() else {
        panic!("XMemAlloc must return a guest address");
    };
    assert!(addr >= XMEM_HEAP_BASE);
    assert!(addr < XMEM_HEAP_BASE + XMEM_HEAP_SIZE);
    assert_eq!(addr % DEFAULT_ALIGNMENT, 0);

    // A live guest allocation does not turn into a title heap.
    let title = runtime.dispatch("xmem.dll", "XMemGetTitleHeap", &[]);
    assert_eq!(title.value, Some(HleValue::Null));

    let free = runtime.dispatch(
        "xmem.dll",
        "XMemFree",
        &[HleValue::Unsigned(addr), HleValue::Unsigned(0xABCD)],
    );
    assert_eq!(free.status, DispatchStatus::Completed);
    let double = runtime.dispatch(
        "xmem.dll",
        "XMemFree",
        &[HleValue::Unsigned(addr), HleValue::Unsigned(0)],
    );
    assert_eq!(double.status, DispatchStatus::Failed);
}

#[test]
fn guest_heap_rejects_invalid_addresses_and_ranges() {
    let mut heap = GuestHeap::with_defaults();
    let addr = heap.alloc(16, 16, 0).unwrap();
    assert!(heap.validate_range(addr, 16).is_ok());
    assert!(heap.validate_range(addr + 15, 2).is_err());
    assert!(heap.validate_range(addr - 1, 2).is_err());
    assert!(heap.validate_range(addr, 0).is_err());
    assert!(heap.write(addr + 16, b"x").is_err());
    assert_eq!(
        heap.free(addr + 1),
        Err(xholy::core::hle::xmem::HeapError::NotAllocated)
    );
    heap.free(addr).unwrap();
    assert_eq!(
        heap.free(addr),
        Err(xholy::core::hle::xmem::HeapError::DoubleFree)
    );
}

#[test]
fn resolver_priorities_and_unknown_unsupported_states_are_preserved() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(
        registry.function_state("xmem.dll", "NotListed"),
        ImplementationState::Unknown,
        "a partially implemented module must not credit unlisted symbols"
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
        registry.function_state("xmem.dll", "XMemVirtualQuery"),
        ImplementationState::Unknown
    );
}

#[test]
fn xholy_vm_services_are_still_not_xbox_apis() {
    let vm = HleRegistry::with_xh_vm_entries();
    assert_eq!(vm.modules.len(), 5);
    assert_eq!(vm.functions.len(), 22);
    for module in &vm.modules {
        assert!(module.evidence.contains("NOT an Xbox API"));
    }
    assert_eq!(
        HleRegistry::with_known_entries().function_state("xh_vm.sys.dll", "VmTicks"),
        ImplementationState::Unknown
    );
}

#[test]
fn registry_tally_and_m33_m45_regressions_hold() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 24);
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
        (2, 7, 2, 13),
        "M52 adds three physical-page failure paths"
    );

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
