//! M39 — Guest COM integration tests.
//!
//! A self-authored PE32+ guest calls generic xHoly guest-COM services via
//! the existing IAT → Microsoft x64 ABI → single HLE dispatcher path.
//! No Xbox IID, vtable, HRESULT or proprietary binary is involved.

use xholy::core::hle::com::{ComContext, ComError, Iid, MAX_COM_OBJECTS};
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::xmem::GuestHeap;
use xholy::core::loader::pe64;
use xholy::core::pipeline::diagnostics::DiagnosticEvent;
use xholy::core::pipeline::{GuestSession, StopReason};

const TEST_IID: u64 = 0x1000; // xHoly-owned tag, NOT an Xbox IID
const EVIDENCE: &str = "xHoly guest-COM test interface — NOT an Xbox IID";

fn runtime() -> HleRuntime {
    let mut runtime = HleRuntime::with_xh_vm();
    runtime
        .context()
        .com
        .register_iid(Iid::new(TEST_IID), EVIDENCE);
    runtime
}

/// Patch entry code into the single-import calling fixture.
fn with_code(code: &[u8]) -> Vec<u8> {
    let mut bytes = pe64::synthetic_pe_calling("xh_vm.com.dll", "ComCreate");
    bytes[0x400..0x400 + code.len()].copy_from_slice(code);
    bytes
}

/// Core dispatch: create an object and receive a guest interface address.
#[test]
fn com_create_returns_a_guest_address_through_the_dispatcher() {
    let mut runtime = runtime();
    let result = runtime.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(TEST_IID), HleValue::Unsigned(1)],
    );
    assert_eq!(result.status, DispatchStatus::Completed);
    let addr = match result.value {
        Some(HleValue::Unsigned(addr)) => addr,
        other => panic!("expected guest address, got {other:?}"),
    };
    let (id, _) = runtime
        .context_ref()
        .com
        .resolve_address(addr)
        .expect("resolvable guest interface");
    assert_eq!(runtime.context_ref().com.ref_count(id).unwrap(), 1);
    assert_eq!(runtime.call_count("xh_vm.com.dll", "ComCreate"), 1);
}

/// AddRef / Release / Query / Invoke all go through the one dispatcher.
#[test]
fn com_lifecycle_and_invoke_via_dispatcher() {
    let mut runtime = runtime();
    let addr = match runtime.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(TEST_IID), HleValue::Unsigned(1)],
    ) {
        xholy::core::hle::runtime::DispatchResult {
            status: DispatchStatus::Completed,
            value: Some(HleValue::Unsigned(addr)),
            ..
        } => addr,
        other => panic!("create failed: {other:?}"),
    };
    let add = runtime.dispatch("xh_vm.com.dll", "ComAddRef", &[HleValue::Unsigned(addr)]);
    assert_eq!(add.status, DispatchStatus::Completed);
    assert_eq!(add.value, Some(HleValue::Unsigned(2)));

    let query = runtime.dispatch(
        "xh_vm.com.dll",
        "ComQueryInterface",
        &[HleValue::Unsigned(addr), HleValue::Unsigned(TEST_IID)],
    );
    assert_eq!(query.status, DispatchStatus::Completed);
    assert_eq!(query.value, Some(HleValue::Unsigned(addr)));

    // Register a host method (stateless test double, never an Xbox method).
    fn plus_one(args: &[u64]) -> Result<u64, ComError> {
        match args {
            [value] => value.checked_add(1).ok_or(ComError::TableFull),
            _ => Err(ComError::TableFull),
        }
    }
    runtime
        .context()
        .com
        .register_method(Iid::new(TEST_IID), 7, plus_one)
        .unwrap();
    let invoked = runtime.dispatch(
        "xh_vm.com.dll",
        "ComInvoke",
        &[
            HleValue::Unsigned(addr),
            HleValue::Unsigned(7),
            HleValue::Unsigned(41),
        ],
    );
    assert_eq!(invoked.status, DispatchStatus::Completed);
    assert_eq!(invoked.value, Some(HleValue::Unsigned(42)));

    let one = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(addr)]);
    assert_eq!(one.value, Some(HleValue::Unsigned(1)));
    let zero = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(addr)]);
    assert_eq!(zero.value, Some(HleValue::Unsigned(0)));
    let double = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(addr)]);
    assert_eq!(double.status, DispatchStatus::Failed);
    assert!(double.detail.contains("guest COM"), "{}", double.detail);
}

/// Unknown IIDs and invalid addresses are typed failures, never success.
#[test]
fn com_rejects_unknown_iid_and_stale_address() {
    let mut runtime = runtime();
    let unknown = runtime.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(0xDEAD), HleValue::Unsigned(1)],
    );
    assert_eq!(unknown.status, DispatchStatus::Failed);
    assert_eq!(unknown.value, None);
    assert!(unknown.detail.contains("interface ID is not registered"));

    let stale = runtime.dispatch("xh_vm.com.dll", "ComAddRef", &[HleValue::Unsigned(0)]);
    assert_eq!(stale.status, DispatchStatus::Failed);
    assert_eq!(stale.value, None);
}

/// A synthetic guest calls ComCreate through its IAT slot with the
/// existing Microsoft x64 calling convention.
#[test]
fn synthetic_guest_calls_com_create_through_iat() {
    // mov ecx, TEST_IID ; mov edx, 1 ; call [rip+disp] ; mov eax,ecx ; ret
    // IAT slot RVA 0x1600; call at RVA 0x100A, next RIP 0x1010 → disp 0x5F0.
    let code = [
        0xB9, 0x00, 0x10, 0x00, 0x00, // mov ecx, 0x1000
        0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx, 1
        0xFF, 0x15, 0xF0, 0x05, 0x00, 0x00, // call [rip+0x5f0] → 0x1600
        0x89, 0xC8, // mov eax, ecx
        0xC3, // ret
    ];
    let mut session =
        GuestSession::load("com.exe", &with_code(&code), runtime()).expect("load COM guest");
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.steps, 5);
    let dispatch = report.dispatches().next().expect("COM dispatch");
    match dispatch {
        DiagnosticEvent::HleDispatch {
            module,
            symbol,
            args,
            value,
            ..
        } => {
            assert_eq!(module, "xh_vm.com.dll");
            assert_eq!(symbol, "ComCreate");
            assert_eq!(args, &vec![TEST_IID, 1]);
            assert!(
                matches!(value, Some(addr) if *addr >= xholy::core::hle::xmem::XMEM_HEAP_BASE),
                "unexpected HLE value: {value:?}"
            );
        }
        _ => unreachable!(),
    }
}

/// Bounded tables and overflow protection are deterministic.
#[test]
fn com_tables_are_bounded_and_refcount_overflow_is_refused() {
    let mut ctx = ComContext::new();
    let mut heap = GuestHeap::with_defaults();
    ctx.register_iid(Iid::new(TEST_IID), EVIDENCE);
    for _ in 0..MAX_COM_OBJECTS {
        assert!(ctx.create_object(&mut heap, Iid::new(TEST_IID), 1).is_ok());
    }
    assert_eq!(
        ctx.create_object(&mut heap, Iid::new(TEST_IID), 1),
        Err(ComError::TableFull)
    );

    let mut other = ComContext::new();
    other.register_iid(Iid::new(TEST_IID), EVIDENCE);
    let mut heap = GuestHeap::with_defaults();
    let (id, _) = other
        .create_object(&mut heap, Iid::new(TEST_IID), u32::MAX)
        .unwrap();
    assert_eq!(other.add_ref(id), Err(ComError::RefCountOverflow(id)));
}

/// M33–M38 regressions remain intact after adding COM services.
#[test]
fn earlier_milestones_remain_intact() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(
        boot.status,
        xholy::core::pipeline::boot::BootStatus::Success
    );
    assert_eq!(boot.rax, 0x4D33);

    let xbox = xholy::core::hle::HleRegistry::with_known_entries();
    assert_eq!(xbox.modules.len(), 7);
    assert_eq!(xbox.functions.len(), 24);
    assert_eq!(
        xbox.function_state("gameinput.dll", "GameInputCreate"),
        xholy::core::hle::ImplementationState::Unsupported
    );
    assert_eq!(
        xbox.function_state("xh_vm.com.dll", "ComCreate"),
        xholy::core::hle::ImplementationState::Unknown,
        "guest COM must not appear in the Xbox registry"
    );
}
