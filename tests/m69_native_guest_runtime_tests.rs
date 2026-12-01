//! M69 — controlled synthetic PE entry execution and guest CPU context.

use xholy::core::execution_backend::{resolve_mode, run, ExecutionMode, TestProgram};
use xholy::core::guest_runtime::{
    ControlledExecution, GuestCpuContext, GuestExecutionFault, GuestExecutionMode, GuestStack,
    GuestTlsContext, LifecycleState,
};
use xholy::core::hle::runtime::HleRuntime;
use xholy::core::loader::pe64;
use xholy::core::memory::{GuestAccess, GuestMemoryMap, GuestRegion};
use xholy::core::pipeline::{GuestSession, TLS_BLOCK_BASE};

fn base() -> u64 {
    xholy::core::memory::regions::TITLE
}

fn tls_fixture(code: &[u8]) -> Vec<u8> {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
    bytes[0x150..0x154].copy_from_slice(&0x1800u32.to_le_bytes());
    bytes[0x154..0x158].copy_from_slice(&40u32.to_le_bytes());
    let d = 0xC00usize;
    let image_base = 0x1_4000_0000u64;
    for (off, value) in [
        (0, image_base + 0x1828),
        (8, image_base + 0x182C),
        (16, image_base + 0x1830),
        (24, 0),
    ] {
        bytes[d + off..d + off + 8].copy_from_slice(&value.to_le_bytes());
    }
    bytes[0xC28..0xC2C].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
    bytes[0x400..0x400 + code.len()].copy_from_slice(code);
    bytes
}

fn permission_map(
    entry: u64,
    code_len: usize,
    stack_rsp: u64,
    code_access: GuestAccess,
) -> GuestMemoryMap {
    let mut map = GuestMemoryMap::new();
    map.add_region(GuestRegion {
        start: entry,
        end: entry + code_len as u64,
        access: code_access,
        name: "entry",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: base() + 0x1830,
        end: base() + 0x1834,
        access: GuestAccess::Write,
        name: "tls-index",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: stack_rsp,
        end: stack_rsp + 64,
        access: GuestAccess::Write,
        name: "stack",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: TLS_BLOCK_BASE,
        end: TLS_BLOCK_BASE + 16,
        access: GuestAccess::Read,
        name: "tls-block",
    })
    .unwrap();
    map
}

fn setup(mode: GuestExecutionMode, program: &TestProgram) -> (ControlledExecution, GuestMemoryMap) {
    let code = if mode == GuestExecutionMode::Native {
        program.native_bytes()
    } else {
        program.interpreter_bytes()
    };
    let bytes = tls_fixture(&code);
    let session = GuestSession::load("m69.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let entry = session.image().entry_va;
    let stack_rsp = base() + 0x8_0000;
    let map = permission_map(entry, code.len(), stack_rsp, GuestAccess::Execute);
    let plan = session.tls_plan().unwrap();
    let tls = GuestTlsContext {
        block_addr: session.tls_block_addr().unwrap(),
        index_addr: base() + u64::from(plan.index_rva),
        index_value: 1,
    };

    let mut ctx = GuestCpuContext::new(
        mode,
        entry,
        GuestStack {
            base: stack_rsp,
            top: stack_rsp + 64,
            rsp: stack_rsp,
        },
    )
    .unwrap();
    ctx.validate(&map, code.len(), 64).unwrap();
    ctx.initialize(Some(tls), &map).unwrap();
    ctx.ready().unwrap();
    (ControlledExecution::new(ctx, code).unwrap(), map)
}

#[test]
fn context_initialization_and_lifecycle_are_explicit() {
    let stack = GuestStack {
        base: base() + 0x8000,
        top: base() + 0x8040,
        rsp: base() + 0x8000,
    };
    assert!(GuestCpuContext::new(GuestExecutionMode::Native, 0, stack).is_err());
    let bad = GuestStack {
        base: base() + 0x8000,
        top: base() + 0x8000,
        rsp: base() + 0x8000,
    };
    assert!(GuestCpuContext::new(GuestExecutionMode::Native, base() + 0x1000, bad).is_err());

    let mut ctx = GuestCpuContext::new(GuestExecutionMode::Native, base() + 0x1000, stack).unwrap();
    assert_eq!(ctx.state, LifecycleState::Created);
    assert_eq!(ctx.rflags, 2);
    assert_eq!(
        ctx.ready(),
        Err(GuestExecutionFault::InvalidTransition(
            LifecycleState::Created,
            LifecycleState::Ready
        ))
    );
}

#[test]
fn controlled_native_entry_executes_and_returns_state() {
    let program = TestProgram::add_immediate(5, 7);
    let (mut exec, _map) = setup(GuestExecutionMode::Native, &program);
    let rax = exec.run_native(&program).unwrap();
    assert_eq!(rax, 12);
    assert_eq!(exec.context.regs[0], 12);
    assert_eq!(exec.context.state, LifecycleState::Returned);
    assert_eq!(exec.backend, ExecutionMode::Native);
}

#[test]
fn native_and_interpreter_entry_results_are_equivalent_where_comparable() {
    let program = TestProgram::add_immediate(8, 9);
    let (mut native, _map) = setup(GuestExecutionMode::Native, &program);
    let (mut interpreted, _map) = setup(GuestExecutionMode::Interpreter, &program);
    assert_eq!(
        native.run_native(&program).unwrap(),
        interpreted.run_interpreter(&program).unwrap()
    );
    assert_eq!(native.context.regs[0], interpreted.context.regs[0]);
    // RFLAGS is not preserved across the native host ABI boundary.
    assert_eq!(native.context.rflags, 2);
    assert_eq!(interpreted.context.state, LifecycleState::Returned);
}

#[test]
fn tls_is_initialized_before_entry_execution() {
    let program = TestProgram::zero_then_add(21);
    let bytes = tls_fixture(&program.native_bytes());
    let session = GuestSession::load("tls.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    let entry = session.image().entry_va;
    let stack_rsp = base() + 0x8_0000;
    let map = permission_map(
        entry,
        program.native_bytes().len(),
        stack_rsp,
        GuestAccess::Execute,
    );
    let mut ctx = GuestCpuContext::new(
        GuestExecutionMode::Native,
        entry,
        GuestStack {
            base: stack_rsp,
            top: stack_rsp + 64,
            rsp: stack_rsp,
        },
    )
    .unwrap();
    ctx.validate(&map, program.native_bytes().len(), 64)
        .unwrap();
    let mut exec = ControlledExecution::new(ctx, program.native_bytes()).unwrap();
    // Skipping initialize/ready must fail before any native execution.
    assert!(matches!(
        exec.run_native(&program),
        Err(GuestExecutionFault::InvalidTransition(_, _))
    ));
}

#[test]
fn invalid_entry_and_stack_permissions_are_rejected() {
    let program = TestProgram::add_immediate(1, 2);
    let code = program.native_bytes();
    let entry = base() + 0x1000;
    let map = permission_map(entry, code.len(), base() + 0x8_0000, GuestAccess::Write);
    let mut ctx = GuestCpuContext::new(
        GuestExecutionMode::Native,
        entry,
        GuestStack {
            base: base() + 0x8_0000,
            top: base() + 0x8_0040,
            rsp: base() + 0x8_0000,
        },
    )
    .unwrap();
    assert!(matches!(
        ctx.validate(&map, code.len(), 64),
        Err(GuestExecutionFault::EntryPermission(_))
    ));

    let stack_rsp = base() + 0x9_0000;
    let mut map2 = permission_map(entry, code.len(), stack_rsp, GuestAccess::Execute);
    map2.set_access(stack_rsp, stack_rsp + 64, GuestAccess::Execute)
        .unwrap();
    let mut ctx2 = GuestCpuContext::new(
        GuestExecutionMode::Native,
        entry,
        GuestStack {
            base: stack_rsp,
            top: stack_rsp + 64,
            rsp: stack_rsp,
        },
    )
    .unwrap();
    assert!(matches!(
        ctx2.validate(&map2, code.len(), 64),
        Err(GuestExecutionFault::StackPermission(_))
    ));
}

#[test]
fn native_to_hle_result_returns_to_guest_context() {
    let program = TestProgram::write_byte(0x5A, 9);
    let (mut exec, map) = setup(GuestExecutionMode::Native, &program);
    let mut rt = HleRuntime::with_foundation();
    let before = rt.dispatch_trace().len();
    let result = exec
        .run_native_then_hle(&program, &map, &mut rt, "xmem.dll", "XMemGetTitleHeap", &[])
        .unwrap();
    assert_eq!(result.value, Some(0));
    assert_eq!(rt.dispatch_trace().len(), before + 1);
    assert_eq!(
        exec.context.regs[0], 0,
        "HLE NULL result written to guest RAX"
    );
    assert_eq!(exec.context.state, LifecycleState::Returned);
}

#[test]
fn unsupported_program_and_fault_cleanup_are_explicit() {
    let unsupported = TestProgram::deliberately_unsupported();
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &unsupported),
        ExecutionMode::Interpreter
    );
    let stack = GuestStack {
        base: base() + 0x8000,
        top: base() + 0x8040,
        rsp: base() + 0x8000,
    };
    let mut ctx = GuestCpuContext::new(GuestExecutionMode::Native, base() + 0x1000, stack).unwrap();
    ctx.fault(GuestExecutionFault::InvalidTls).unwrap_err();
    assert_eq!(ctx.state, LifecycleState::Faulted);
    ctx.terminate().unwrap();
    assert_eq!(ctx.state, LifecycleState::Terminated);
    assert!(ctx.history.contains(&LifecycleState::Faulted));
    assert!(
        run(
            ExecutionMode::Interpreter,
            &TestProgram::add_immediate(2, 3)
        )
        .unwrap()
        .result
        .rax == 5
    );
}
