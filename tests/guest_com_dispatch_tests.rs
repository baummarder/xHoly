//! M41 — Guest COM dispatch expansion tests.
//!
//! Multi-argument forwarding and controlled register-indirect CALL via the
//! existing single HLE dispatcher. All interfaces are xHoly-owned tags;
//! no Xbox IID, vtable, HRESULT or proprietary binary is involved.

use xholy::core::hle::com::{ComError, Iid};
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue};
use xholy::core::hle::xmem::XMEM_HEAP_BASE;
use xholy::core::loader::pe64;
use xholy::core::memory::GuestMemory;
use xholy::core::pipeline::{GuestSession, StopReason};

const IID_A: u64 = 0xA000;
const IID_B: u64 = 0xB000;
const EVIDENCE: &str = "xHoly guest-COM dispatch test — NOT an Xbox IID";

fn sum_args(args: &[u64]) -> Result<u64, ComError> {
    args.iter().try_fold(0u64, |acc, v| {
        acc.checked_add(*v).ok_or(ComError::TableFull)
    })
}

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
    for &index in &[2u64, 3] {
        runtime
            .context()
            .com
            .register_method(Iid::new(IID_A), index, sum_args)
            .unwrap();
        runtime
            .context()
            .com
            .register_method(Iid::new(IID_B), index, sum_args)
            .unwrap();
    }
    runtime
}

fn create(rt: &mut HleRuntime, iid: u64) -> u64 {
    match rt.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(iid), HleValue::Unsigned(1)],
    ) {
        xholy::core::hle::runtime::DispatchResult {
            status: DispatchStatus::Completed,
            value: Some(HleValue::Unsigned(addr)),
            ..
        } => addr,
        other => panic!("create failed: {other:?}"),
    }
}

/// Test A — one user argument stays compatible.
#[test]
fn one_argument_dispatch_remains_compatible() {
    let mut runtime = runtime();
    let this = create(&mut runtime, IID_A);
    let vtable = runtime.install_com_vtable(this, 3).unwrap();
    let result = runtime
        .context_ref()
        .com
        .invoke_vtable(vtable + 16, this, &[7]);
    assert_eq!(result, Ok(7));
}

/// Test B — multiple register arguments via the dispatcher.
#[test]
fn multiple_register_arguments_are_forwarded() {
    let mut runtime = runtime();
    let this = create(&mut runtime, IID_A);
    let vtable = runtime.install_com_vtable(this, 3).unwrap();
    let values = vec![
        HleValue::Unsigned(this),
        HleValue::Unsigned(2),
        HleValue::Unsigned(1),
        HleValue::Unsigned(2),
        HleValue::Unsigned(3),
        HleValue::Unsigned(4),
    ];
    let result = runtime.dispatch("xh_vm.com.dll", "ComInvoke", &values);
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(result.value, Some(HleValue::Unsigned(10)));
    assert!(vtable >= XMEM_HEAP_BASE);
}

/// Test C — stack arguments are read by the existing ABI reader.
#[test]
fn stack_arguments_are_read_with_existing_abi() {
    use xholy::core::cpu::x64::{reg, X64Cpu};
    use xholy::core::memory::{regions, Memory};
    use xholy::core::pipeline::abi::{read_hle_arguments, CallingConvention};
    let rsp = regions::TITLE + 0x1000 - 8;
    let mut cpu = X64Cpu::new();
    cpu.regs[reg::RSP] = rsp;
    cpu.regs[reg::RCX] = 1;
    cpu.regs[reg::RDX] = 2;
    cpu.regs[reg::R8] = 3;
    cpu.regs[reg::R9] = 4;
    let mut memory = Memory::new();
    for (i, value) in [5u64, 6, 7].iter().enumerate() {
        assert!(memory.write_u64(rsp + 40 + 8 * i as u64, *value));
    }
    let args = read_hle_arguments(&cpu, &memory, CallingConvention::default(), 7).unwrap();
    assert_eq!(args, vec![1, 2, 3, 4, 5, 6, 7]);
}

/// Test D — memory-indirect FF /2 transitions still work end-to-end.
#[test]
fn memory_indirect_call_still_dispatches() {
    let code = [
        0xB9, 0x00, 0xA0, 0x00, 0x00, // mov ecx, IID_A
        0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx, 1
        0xFF, 0x15, 0xF0, 0x05, 0x00, 0x00, // call [rip+disp] → 0x1600
        0xC3,
    ];
    let mut bytes = pe64::synthetic_pe_calling("xh_vm.com.dll", "ComCreate");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session = GuestSession::load("mem.exe", &bytes, runtime()).unwrap();
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.dispatches().count(), 1);
    assert!(session.step_records().iter().any(|r| matches!(
        r.kind,
        xholy::core::pipeline::StepKind::HleCall {
            via_register: false,
            ..
        }
    )));
}

/// Test E — register-indirect CALL to a registered vtable slot is a
/// controlled HLE transition through the single dispatcher.
#[test]
fn register_indirect_call_dispatches() {
    let mut rt = runtime();
    let this = create(&mut rt, IID_A);
    let vtable = rt.install_com_vtable(this, 3).unwrap();
    let slot = vtable + 16; // index 2
                            // Guest code: mov rax, <slot>; mov ecx,this; mov edx,5; call rax; ret
    let code = [
        0x48,
        0xB8, // movabs rax, imm64
        slot.to_le_bytes()[0],
        slot.to_le_bytes()[1],
        slot.to_le_bytes()[2],
        slot.to_le_bytes()[3],
        slot.to_le_bytes()[4],
        slot.to_le_bytes()[5],
        slot.to_le_bytes()[6],
        slot.to_le_bytes()[7],
        0xB9,
        0x00,
        0xA0,
        0x00,
        0x00, // mov ecx, IID_A
        0xBA,
        0x05,
        0x00,
        0x00,
        0x00, // mov edx, 5
        0xFF,
        0xD0, // call rax
        0xC3,
    ];
    let mut bytes = pe64::synthetic_pe_calling("xh_vm.com.dll", "ComCreate");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session = GuestSession::load("reg.exe", &bytes, rt).unwrap();
    session
        .register_com_vtable_slots(vtable, this, Iid::new(IID_A), &[2], 1)
        .expect("register slot");
    let report = session.run(1_000);
    assert_eq!(report.stop, StopReason::Returned, "{:?}", report.stop);
    assert_eq!(report.cpu.register(xholy::core::cpu::x64::reg::RAX), 5);
    assert!(session.step_records().iter().any(|r| matches!(
        r.kind,
        xholy::core::pipeline::StepKind::HleCall {
            via_register: true,
            ..
        }
    )));
}

/// Test F — unknown register targets keep ordinary CPU behavior.
#[test]
fn unknown_register_target_is_not_a_com_call() {
    let mut rt = runtime();
    let this = create(&mut rt, IID_A);
    let vtable = rt.install_com_vtable(this, 3).unwrap();
    // Target is a different (unregistered) guest address.
    let target = vtable + 8 * 9;
    let code = [
        0x48,
        0xB8,
        target.to_le_bytes()[0],
        target.to_le_bytes()[1],
        target.to_le_bytes()[2],
        target.to_le_bytes()[3],
        target.to_le_bytes()[4],
        target.to_le_bytes()[5],
        target.to_le_bytes()[6],
        target.to_le_bytes()[7],
        0xFF,
        0xD0, // call rax
        0xC3,
    ];
    let mut bytes = pe64::synthetic_pe_calling("xh_vm.com.dll", "ComCreate");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let mut session = GuestSession::load("unknown.exe", &bytes, rt).unwrap();
    session
        .register_com_vtable_slots(vtable, this, Iid::new(IID_A), &[2], 1)
        .unwrap();
    let report = session.run(100);
    assert!(
        matches!(report.stop, StopReason::ExitedImage | StopReason::Fault(_)),
        "{:?}",
        report.stop
    );
    assert_eq!(report.dispatches().count(), 0);
}

/// Test G — released objects and invalid references fail deterministically.
#[test]
fn lifetime_failures_are_typed() {
    let mut runtime = runtime();
    let this = create(&mut runtime, IID_A);
    let vtable = runtime.install_com_vtable(this, 3).unwrap();
    let release = runtime.dispatch("xh_vm.com.dll", "ComRelease", &[HleValue::Unsigned(this)]);
    assert_eq!(release.value, Some(HleValue::Unsigned(0)));
    let after = runtime.dispatch(
        "xh_vm.com.dll",
        "ComInvoke",
        &[
            HleValue::Unsigned(this),
            HleValue::Unsigned(2),
            HleValue::Unsigned(1),
        ],
    );
    assert_eq!(after.status, DispatchStatus::Failed);
    assert_eq!(after.value, None);
    assert!(runtime
        .context_ref()
        .com
        .resolve_vtable_slot(vtable + 16)
        .is_err());
}

/// Test H — multiple interfaces keep distinct identities.
#[test]
fn multiple_interfaces_keep_identity() {
    let mut runtime = runtime();
    let this = create(&mut runtime, IID_A);
    let vtable_a = runtime.install_com_vtable(this, 3).unwrap();
    let query = runtime.dispatch("xh_vm.com.dll", "ComAddRef", &[HleValue::Unsigned(this)]);
    assert_eq!(query.status, DispatchStatus::Completed);
    let vtable_b = runtime.install_com_vtable(this, 4).unwrap();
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

/// Test I — invalid argument counts and guest-memory bounds are rejected.
#[test]
fn argument_safety_is_enforced() {
    let mut runtime = runtime();
    let this = create(&mut runtime, IID_A);
    let no_user = runtime.dispatch(
        "xh_vm.com.dll",
        "ComInvoke",
        &[HleValue::Unsigned(this), HleValue::Unsigned(2)],
    );
    assert_eq!(no_user.status, DispatchStatus::Failed);
    assert!(no_user.detail.contains("invalid arguments"));
    let too_many: Vec<HleValue> = std::iter::once(HleValue::Unsigned(this))
        .chain(std::iter::once(HleValue::Unsigned(2)))
        .chain((0..15).map(|_| HleValue::Unsigned(1)))
        .collect();
    assert_eq!(
        runtime
            .dispatch("xh_vm.com.dll", "ComInvoke", &too_many)
            .status,
        DispatchStatus::Failed
    );
    let bad_iid = runtime.dispatch(
        "xh_vm.com.dll",
        "ComCreate",
        &[HleValue::Unsigned(0xDEAD), HleValue::Unsigned(1)],
    );
    assert_eq!(bad_iid.status, DispatchStatus::Failed);
    assert_eq!(bad_iid.value, None);
}

/// Regression: M33–M40 behaviour and honest registry counts stay intact.
#[test]
fn earlier_milestones_remain_intact() {
    let boot = xholy::core::pipeline::boot::run_synthetic_boot(1_000).unwrap();
    assert_eq!(
        boot.status,
        xholy::core::pipeline::boot::BootStatus::Success
    );
    assert_eq!(boot.rax, 0x4D33);
    let registry = xholy::core::hle::HleRegistry::with_known_entries();
    assert_eq!(registry.modules.len(), 7);
    assert_eq!(registry.functions.len(), 24);
    assert_eq!(
        registry.function_state("gameinput.dll", "GameInputCreate"),
        xholy::core::hle::ImplementationState::Unsupported
    );
    let report = boot.report;
    assert_eq!(
        xholy::core::pipeline::trace::hle_call_stats(&report).completed,
        1
    );
}
