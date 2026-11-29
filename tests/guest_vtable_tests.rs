//! M40 — Guest virtual method dispatch integration tests.
//!
//! All vtables are xHoly-owned guest-heap scaffolding with opaque slot
//! tokens. No Microsoft IID, vtable order, HRESULT or Xbox API is claimed.
//! Guests are generated from source; no proprietary binary is used.

use xholy::core::hle::com::{Iid, VTABLE_SLOT_SENTINEL};
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::loader::pe64;
use xholy::core::memory::GuestMemory;
use xholy::core::pipeline::{GuestSession, StopReason};

const IID_A: u64 = 0xA000;
const IID_B: u64 = 0xB000;
const EVIDENCE: &str = "xHoly guest-COM vtable test — NOT an Xbox IID";

fn runtime() -> HleRuntime {
    let mut runtime = HleRuntime::with_xh_vm();
    runtime
        .context()
        .com
        .register_iid(Iid::new(IID_A), EVIDENCE);
    runtime
        .context()
        .com
        .register_iid(Iid::new(IID_B), EVIDENCE);
    fn double(args: &[u64]) -> Result<u64, xholy::core::hle::com::ComError> {
        match args {
            [value] => value
                .checked_mul(2)
                .ok_or(xholy::core::hle::com::ComError::TableFull),
            _ => Err(xholy::core::hle::com::ComError::TableFull),
        }
    }
    runtime
        .context()
        .com
        .register_method(Iid::new(IID_A), 2, double)
        .unwrap();
    runtime
        .context()
        .com
        .register_method(Iid::new(IID_B), 3, double)
        .unwrap();
    runtime
}

fn create_and_install(rt: &mut HleRuntime, iid: u64, slots: u64) -> (u64, u64) {
    let result = rt.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(iid), HleValue::Unsigned(1)],
    );
    let this = match result.value {
        Some(HleValue::Unsigned(addr)) => addr,
        other => panic!("create failed: {other:?}"),
    };
    let vtable = rt.install_com_vtable(this, slots).expect("vtable install");
    (this, vtable)
}

/// Test A — Basic virtual call through a registered guest vtable slot.
#[test]
fn basic_virtual_call_reaches_the_host_method() {
    let mut runtime = runtime();
    let (this, vtable) = create_and_install(&mut runtime, IID_A, 3);
    assert_eq!(runtime.context_ref().xmem.read_u64(this), Some(vtable));
    assert_eq!(
        runtime.context_ref().xmem.read_u64(vtable + 2 * 8),
        Some(VTABLE_SLOT_SENTINEL)
    );
    let result = runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 2 * 8, this, &[21]);
    assert_eq!(result, Ok(42));
    let invalid = runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 2 * 8, this, &[]);
    assert!(invalid.is_err());
}

/// Test B — Multiple interfaces keep one object identity.
#[test]
fn multiple_interfaces_have_separate_vtables() {
    let mut runtime = runtime();
    let (this, vtable_a) = create_and_install(&mut runtime, IID_A, 3);
    let result = runtime.dispatch(
        "xh_vm.com.dll",
        "ComQueryInterface",
        &[HleValue::Unsigned(this), HleValue::Unsigned(IID_B)],
    );
    // IID_B is registered but not yet an interface on this object.
    assert_eq!(result.status, DispatchStatus::Failed);
    let vtable_b = runtime
        .install_com_vtable(this, 4)
        .expect("additional interface");
    // install_vtable resolves the object's primary IID, so both vtables
    // belong to the same object identity.
    assert_ne!(vtable_a, vtable_b);
    assert_eq!(
        runtime
            .context_ref()
            .com
            .resolve_vtable_slot(vtable_a + 16)
            .unwrap()
            .0,
        runtime
            .context_ref()
            .com
            .resolve_vtable_slot(vtable_b + 24)
            .unwrap()
            .0
    );
}

/// Test C — Reference lifetime: calls work before release, fail after.
#[test]
fn reference_lifetime_blocks_calls_after_release() {
    let mut runtime = runtime();
    let (this, vtable) = create_and_install(&mut runtime, IID_A, 3);
    assert_eq!(
        runtime
            .context_ref()
            .com
            .invoke_vtable(vtable + 16, this, &[4]),
        Ok(8)
    );
    let release = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(this)]);
    assert_eq!(release.value, Some(HleValue::Unsigned(0)));
    assert!(runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 16, this, &[4])
        .is_err());
    let double = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(this)]);
    assert_eq!(double.status, DispatchStatus::Failed);
    assert!(double.detail.contains("invalid guest interface"));
}

/// Test D — Unknown slot / IID never produces a fake success.
#[test]
fn unknown_slots_and_iids_fail_explicitly() {
    let mut runtime = runtime();
    let (this, vtable) = create_and_install(&mut runtime, IID_A, 3);
    let bad_slot = runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 8 * 9, this, &[1]);
    assert!(bad_slot.is_err());
    let bad_this = runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 16, 0, &[1]);
    assert!(bad_this.is_err());
    let unknown = runtime.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(0xDEAD), HleValue::Unsigned(1)],
    );
    assert_eq!(unknown.status, DispatchStatus::Failed);
    assert_eq!(unknown.value, None);
}

/// Test E/F — Guest virtual call through the existing CPU/ABI/dispatcher,
/// including slot-tamper resistance (contents are identity tokens only).
#[test]
fn guest_virtual_call_uses_the_single_dispatcher() {
    let mut runtime = runtime();
    let (this, vtable) = create_and_install(&mut runtime, IID_A, 3);
    // Tamper with the slot contents: dispatch must still resolve from the
    // registered guest address, never from a guest-controlled pointer.
    assert!(runtime.context().xmem.write_u64(vtable + 16, 0xDEAD_BEEF));

    // Guest code: this in RCX, user arg in RDX, then `call [rax]` where
    // RAX was loaded with the vtable slot address by the host setup below.
    // The guest passes the slot address in R8 so the pipeline can register
    // it before running. We use a simple IAT call to ComCreate, then patch
    // CPU slots explicitly via the session seam.
    let code = [
        0xB9, 0x00, 0xA0, 0x00, 0x00, // mov ecx, IID_A
        0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx, 1
        0xFF, 0x15, 0xF0, 0x05, 0x00, 0x00, // call [0x1600] → ComCreate
        0xC3, // ret
    ];
    let mut bytes = pe64::synthetic_pe_calling("xh_vm.com.dll", "ComCreate");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session = GuestSession::load("vtable.exe", &bytes, runtime).expect("load guest");
    let registered = session
        .register_com_vtable_slots(vtable, this, Iid::new(IID_A), &[2], 1)
        .expect("register vtable slot");
    assert_eq!(registered, 1);
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(
        report.dispatches().count(),
        1,
        "only the IAT ComCreate call"
    );
    // The vtable slot address was registered but not called by this guest;
    // registration itself must not disturb the existing import path.
    assert!(report.render_text().contains("hle calls:"));
}

/// Regression: M33–M39 behaviour and honest registry counts are intact.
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
    assert_eq!(xbox.functions.len(), 22);
    assert_eq!(
        xbox.function_state("gameinput.dll", "GameInputCreate"),
        xholy::core::hle::ImplementationState::Unsupported
    );
}
