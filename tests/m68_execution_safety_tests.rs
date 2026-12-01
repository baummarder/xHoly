//! M68 — W^X, eligibility and map-aware HLE boundary tests.

use xholy::core::execution_backend::{
    native_hle_call_with_map, resolve_mode, run, ExecutionBackend, ExecutionError, ExecutionMode,
    NativeBackend, NativeHleResult, TestProgram,
};
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime};
use xholy::core::memory::{GuestAccess, GuestMemoryFault, GuestMemoryMap, GuestRegion};
use xholy::core::native::{CodePageState, ExecutableMemory};

#[cfg(target_arch = "x86_64")]
#[test]
fn legacy_executable_memory_uses_wx_lifecycle() {
    let mut page = ExecutableMemory::new(64).unwrap();
    assert_eq!(page.state(), CodePageState::Writable);
    page.write(&[0xB8, 0x2A, 0, 0, 0, 0xC3]).unwrap();
    page.seal().unwrap();
    assert_eq!(page.state(), CodePageState::Executable);
    assert!(
        page.write(&[0x90]).is_err(),
        "sealed pages are not writable"
    );
    assert_eq!(unsafe { page.call() }, 42);
}

#[test]
fn supported_native_programs_are_selected_and_invalid_metadata_is_rejected() {
    let good = TestProgram::add_immediate(3, 4);
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &good),
        ExecutionMode::Native
    );
    assert_eq!(run(ExecutionMode::Native, &good).unwrap().result.rax, 7);

    let mut malformed = good.clone();
    malformed.invalid_metadata = true;
    // Selection stays deterministic; execution refuses before allocation.
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &malformed),
        ExecutionMode::Native
    );
    assert_eq!(
        run(ExecutionMode::Native, &malformed).unwrap_err(),
        ExecutionError::InvalidProgram
    );
    let mut buffer = [0u8; 8];
    assert_eq!(
        NativeBackend.execute(&malformed, &mut buffer).unwrap_err(),
        ExecutionError::InvalidProgram
    );
}

#[test]
fn unsupported_programs_still_fall_back_to_the_interpreter() {
    let unsupported = TestProgram::deliberately_unsupported();
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &unsupported),
        ExecutionMode::Interpreter
    );
    assert!(
        run(ExecutionMode::Interpreter, &TestProgram::zero_then_add(11))
            .unwrap()
            .result
            .rax
            == 11
    );
}

#[test]
fn map_aware_hle_boundary_validates_guest_pointers() {
    let mut map = GuestMemoryMap::new();
    map.add_region(GuestRegion {
        start: 0x1_1000,
        end: 0x1_2000,
        access: GuestAccess::Read,
        name: "hle-args",
    })
    .unwrap();
    let mut rt = HleRuntime::with_foundation();
    let result = native_hle_call_with_map(
        &mut rt,
        &map,
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &[
            xholy::core::hle::runtime::HleValue::Unsigned(1),
            xholy::core::hle::runtime::HleValue::Unsigned(0x1_1800),
        ],
    )
    .unwrap();
    assert_eq!(
        result,
        NativeHleResult {
            status: DispatchStatus::Completed,
            value: Some(0)
        }
    );
    assert_eq!(rt.dispatch_trace().len(), 1);
}

#[test]
fn map_aware_boundary_rejects_noaccess_and_out_of_range_pointers() {
    let mut map = GuestMemoryMap::new();
    map.add_region(GuestRegion {
        start: 0x1_1000,
        end: 0x1_2000,
        access: GuestAccess::NoAccess,
        name: "guard",
    })
    .unwrap();
    let mut rt = HleRuntime::with_foundation();
    let args = [
        xholy::core::hle::runtime::HleValue::Unsigned(1),
        xholy::core::hle::runtime::HleValue::Unsigned(0x1_1800),
    ];
    let err = native_hle_call_with_map(
        &mut rt,
        &map,
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &args,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecutionError::GuestMemory(GuestMemoryFault::Permission { .. })
    ));
    assert_eq!(rt.dispatch_trace().len(), 0);

    let out = [
        xholy::core::hle::runtime::HleValue::Unsigned(1),
        xholy::core::hle::runtime::HleValue::Unsigned(0x9_0000),
    ];
    let err = native_hle_call_with_map(
        &mut rt,
        &map,
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &out,
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ExecutionError::GuestMemory(GuestMemoryFault::OutOfRange { .. })
    ));
    assert_eq!(rt.dispatch_trace().len(), 0);
}

#[test]
fn guest_faults_are_distinct_from_host_errors() {
    let fault = GuestMemoryFault::Permission {
        addr: 0x1000,
        access: GuestAccess::Read,
        region: "guard",
    };
    let err: ExecutionError = fault.clone().into();
    assert_eq!(err, ExecutionError::GuestMemory(fault));
    assert_ne!(err, ExecutionError::NativeFailure("host".into()));
}
