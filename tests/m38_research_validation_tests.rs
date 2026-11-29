//! M38 validation: research must not change honest registry states.
//!
//! Public Microsoft documentation for GameInputCreate, XMEMALLOC_ROUTINE
//! and Win32 D3D12CreateDevice exists (see docs/research/). These tests
//! prove that documenting a signature is not an implementation release.

use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::{HleRegistry, ImplementationState};

#[test]
fn documented_signatures_do_not_upgrade_registry_states() {
    let registry = HleRegistry::with_known_entries();
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 24);
    // GameInputCreate's factory is publicly documented (class A), but the
    // vtable/layout gap keeps the Xbox API unsupported.
    assert_eq!(
        registry.function_state("gameinput.dll", "GameInputCreate"),
        ImplementationState::Unsupported
    );
    // Win32 D3D12CreateDevice is documented, but the Xbox DLL export is not.
    assert_eq!(
        registry.function_state("d3d12_xs.dll", "D3D12CreateDevice"),
        ImplementationState::Unsupported
    );
    assert_eq!(
        registry.function_state("xmem.dll", "XMemAlloc"),
        ImplementationState::PartiallyImplemented
    );
    let counts = (0..registry.functions.len()).fold((0, 0, 0, 0), |mut acc, i| {
        match registry.functions[i].state {
            ImplementationState::Implemented => acc.0 += 1,
            ImplementationState::PartiallyImplemented => acc.1 += 1,
            ImplementationState::Unsupported => acc.2 += 1,
            ImplementationState::Unknown => acc.3 += 1,
        }
        acc
    });
    assert_eq!(
        counts,
        (2, 7, 2, 13),
        "M52 adds three physical-page failure paths"
    );
}

#[test]
fn documented_factory_still_returns_a_valueless_unsupported_result() {
    let mut runtime = HleRuntime::with_foundation();
    let result = runtime.dispatch("gameinput.dll", "GameInputCreate", &[HleValue::Unsigned(0)]);
    assert_eq!(result.status, DispatchStatus::Unsupported);
    assert_eq!(result.value, None);
    assert!(result.detail.contains("no shim") || result.detail.contains("Unsupported"));
}

#[test]
fn xholy_vm_services_remain_outside_the_xbox_inventory() {
    let xbox = HleRegistry::with_known_entries();
    assert_eq!(
        xbox.function_state("xh_vm.sys.dll", "VmTicks"),
        ImplementationState::Unknown
    );
    let vm = HleRegistry::with_xh_vm_entries();
    assert_eq!(vm.modules.len(), 5);
    assert_eq!(vm.functions.len(), 22);
    for module in &vm.modules {
        assert!(module.evidence.contains("NOT an Xbox API"));
    }
}
