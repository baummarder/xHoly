//! M47 — memory semantics: evidence blockers and failure-path guarantees.
//!
//! No new Xbox API was released in M47. XMemMakeTag's 24-bit packing rests on
//! third-party reverse engineering (evidence-model.md §4: class C, "never a
//! release"), and XMEM_BASIC_INFORMATION is NDA-gated, so XMemVirtualQuery
//! cannot write a documented output structure. These tests pin that honest
//! boundary and verify that the four registered partial shims never fabricate
//! success or touch guest buffers on their documented failure paths.

use xholy::core::hle::resolve::ApiVerdict;
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::xmem::{GuestHeap, HeapError, XMEM_HEAP_BASE};
use xholy::core::hle::{HleRegistry, ImplementationState};
use xholy::core::loader::pe64;
use xholy::core::pipeline::{GuestSession, StopReason};

#[test]
fn unreleased_memory_apis_stay_unknown_without_values() {
    let registry = HleRegistry::with_known_entries();
    let mut runtime = HleRuntime::with_foundation();
    for symbol in [
        "XMemMakeTag",
        "XMemVirtualQuery",
        "XMemVirtualAlloc",
        "XMemGetWorkingSetStatistics",
        "XMemGetAllocationHysteresis",
    ] {
        assert_eq!(
            registry.function_state("xmem.dll", symbol),
            ImplementationState::Unknown,
            "{symbol}"
        );
        assert_eq!(
            ApiVerdict::resolve(&registry, "xmem.dll", symbol).state,
            ImplementationState::Unknown,
            "{symbol}"
        );
        assert_eq!(runtime.implementation_arity("xmem.dll", symbol), None);
        let result = runtime.dispatch(
            "xmem.dll",
            symbol,
            &[HleValue::Unsigned(1), HleValue::Unsigned(2)],
        );
        assert_eq!(result.status, DispatchStatus::Unknown, "{symbol}");
        assert_eq!(result.value, None, "{symbol}");
    }
}

#[test]
fn make_tag_is_not_registered_because_the_packing_is_only_third_party_evidence() {
    // Class A establishes the signature and "upper 24 bits of a ULONGLONG",
    // but the character→bit mapping has no official public documentation.
    // evidence-model.md §4 forbids releasing third-party reverse engineering.
    let registry = HleRegistry::with_known_entries();
    assert!(registry.functions.iter().all(|f| f.name != "XMemMakeTag"));
    let mut runtime = HleRuntime::with_foundation();
    let result = runtime.dispatch(
        "xmem.dll",
        "XMemMakeTag",
        &[HleValue::Unsigned(u32::from_le_bytes(*b"XmVA") as u64)],
    );
    assert_eq!(result.status, DispatchStatus::Unknown);
    assert_eq!(result.value, None);
}

#[test]
fn failure_path_shims_never_write_guest_buffers() {
    let mut runtime = HleRuntime::with_foundation();
    let addr = {
        let result = runtime.dispatch(
            "xmem.dll",
            "XMemAlloc",
            &[HleValue::Unsigned(64), HleValue::Unsigned(0xABCD)],
        );
        assert_eq!(result.status, DispatchStatus::Completed);
        let Some(HleValue::Unsigned(a)) = result.value else {
            panic!("XMemAlloc must return a guest address");
        };
        a
    };
    assert!(addr >= XMEM_HEAP_BASE);

    let sentinel = b"SENTINEL!SENTINEL!";
    runtime.context().xmem.write(addr, sentinel).unwrap();

    let stats = runtime.dispatch(
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &[HleValue::Unsigned(0x40), HleValue::Unsigned(addr)],
    );
    assert_eq!(stats.status, DispatchStatus::Completed);
    assert_eq!(stats.value, Some(HleValue::Boolean(false)));

    let name = runtime.dispatch(
        "xmem.dll",
        "XMemGetWin32HeapName",
        &[
            HleValue::Unsigned(0x40),
            HleValue::Unsigned(addr),
            HleValue::Unsigned(16),
            HleValue::Unsigned(addr + 32),
        ],
    );
    assert_eq!(name.status, DispatchStatus::Completed);
    assert_eq!(name.value, Some(HleValue::Boolean(false)));

    let after = runtime.context_ref().xmem.read(addr, 64).unwrap();
    assert_eq!(
        &after[..sentinel.len()],
        sentinel,
        "out buffer was modified"
    );
    assert!(after[sentinel.len()..].iter().all(|b| *b == 0));
}

#[test]
fn wrong_arity_is_a_typed_fault_for_every_partial_api() {
    let mut runtime = HleRuntime::with_foundation();
    for (symbol, arity) in [
        ("XMemAlloc", 2),
        ("XMemFree", 2),
        ("XMemGetWin32HeapStatistics", 2),
        ("XMemGetWin32HeapName", 4),
    ] {
        for n in [0usize, 1, 3, 5] {
            if n == arity {
                continue;
            }
            let args: Vec<HleValue> = (0..n).map(|_| HleValue::Unsigned(0x40)).collect();
            let result = runtime.dispatch("xmem.dll", symbol, &args);
            assert_eq!(result.status, DispatchStatus::Failed, "{symbol}/{n}");
            assert_eq!(result.value, None);
        }
    }
}

#[test]
fn allocation_lifecycle_keeps_raw_attributes_and_detects_double_free() {
    let mut runtime = HleRuntime::with_foundation();
    let alloc = runtime.dispatch(
        "xmem.dll",
        "XMemAlloc",
        &[
            HleValue::Unsigned(32),
            HleValue::Unsigned(0xDEAD_BEEF_CAFE_F00D),
        ],
    );
    assert_eq!(alloc.status, DispatchStatus::Completed);
    let Some(HleValue::Unsigned(addr)) = alloc.value else {
        panic!("guest address expected");
    };
    assert_eq!(
        runtime
            .context_ref()
            .xmem
            .allocation_at(addr)
            .unwrap()
            .attributes,
        0xDEAD_BEEF_CAFE_F00D,
        "attributes must stay undecoded"
    );
    let free = runtime.dispatch(
        "xmem.dll",
        "XMemFree",
        &[HleValue::Unsigned(addr), HleValue::Unsigned(0)],
    );
    assert_eq!(free.status, DispatchStatus::Completed);
    let again = runtime.dispatch(
        "xmem.dll",
        "XMemFree",
        &[HleValue::Unsigned(addr), HleValue::Unsigned(0)],
    );
    assert_eq!(again.status, DispatchStatus::Failed);
}

#[test]
fn guest_heap_bounds_protection_and_invalid_pointers_hold() {
    let mut heap = GuestHeap::with_defaults();
    let addr = heap.alloc(32, 16, 0).unwrap();
    assert!(heap.write(addr, b"abcdefgh").is_ok());
    assert_eq!(heap.read(addr, 8).unwrap(), b"abcdefgh");
    assert!(heap.write(addr + 31, b"xy").is_err());
    assert!(heap.read(addr + 32, 1).is_err());
    assert!(heap.read(XMEM_HEAP_BASE - 1, 1).is_err());
    assert_eq!(heap.free(addr + 1), Err(HeapError::NotAllocated));
    heap.set_protection(addr, xholy::core::hle::xmem::Protection::ReadOnly)
        .unwrap();
    assert!(heap.write(addr, b"z").is_err());
    assert!(heap.read(addr, 1).is_ok());
}

#[test]
fn resolver_priorities_and_vm_xbox_separation_are_preserved() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(
        ApiVerdict::resolve(&registry, "xmem.dll", "NotListed").state,
        ImplementationState::Unknown,
        "a partial module must not credit unlisted symbols"
    );
    assert_eq!(
        registry.function_state("gameinput.dll", "GameInputCreate"),
        ImplementationState::Unsupported
    );
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 24);

    let vm = HleRegistry::with_xh_vm_entries();
    assert_eq!(vm.modules.len(), 5);
    assert_eq!(vm.functions.len(), 22);
    for module in &vm.modules {
        assert!(module.evidence.contains("NOT an Xbox API"));
    }
}

#[test]
fn m33_m46_guest_regressions_hold() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(
        boot.status,
        xholy::core::pipeline::boot::BootStatus::Success
    );
    assert_eq!(boot.rax, 0x4D33);

    for symbol in ["XMemIsToolsMemAvailable", "XMemGetTitleHeap"] {
        let mut bytes = pe64::synthetic_pe_calling("xmem.dll", symbol);
        // mov ecx,0 ; call [rip+disp32] ; ret
        let disp = 0x1600u64 - (0x1000u64 + 5 + 6);
        let code = [
            0xB9,
            0,
            0,
            0,
            0,
            0xFF,
            0x15,
            (disp as i32).to_le_bytes()[0],
            (disp as i32).to_le_bytes()[1],
            (disp as i32).to_le_bytes()[2],
            (disp as i32).to_le_bytes()[3],
            0xC3,
        ];
        bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
        let mut session =
            GuestSession::load("m47.exe", &bytes, HleRuntime::with_foundation()).unwrap();
        let report = session.run(1_000);
        assert_eq!(report.stop, StopReason::Returned, "{symbol}");
        assert_eq!(report.cpu.register(xholy::core::cpu::x64::reg::RAX), 0);
        assert_eq!(report.imports[0].state, ImplementationState::Implemented);
    }
}
