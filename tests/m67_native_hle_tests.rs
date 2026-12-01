//! M67 — controlled native-to-HLE boundary tests.
//!
//! The boundary is harness-mediated: native test code may produce the
//! argument data, but the call is forwarded to the single existing
//! `HleRuntime::dispatch`. A new trace record per call proves that the
//! dispatcher — not a parallel implementation — was reached.

use xholy::core::execution_backend::{
    native_hle_call, resolve_mode, run, ExecutionError, ExecutionMode, NativeHleResult, TestProgram,
};
use xholy::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue, MAX_HLE_ARGS};
use xholy::core::memory::regions;

fn runtime() -> HleRuntime {
    HleRuntime::with_foundation()
}

#[test]
fn supported_call_reaches_the_existing_dispatcher() {
    let mut rt = runtime();
    let before = rt.dispatch_trace().len();
    let result = native_hle_call(&mut rt, "xmem.dll", "XMemIsToolsMemAvailable", &[]).unwrap();
    assert_eq!(
        result,
        NativeHleResult {
            status: DispatchStatus::Completed,
            value: Some(0)
        }
    );
    let trace = rt.dispatch_trace();
    assert_eq!(trace.len(), before + 1);
    let record = trace.last().unwrap();
    assert_eq!(record.module, "xmem.dll");
    assert_eq!(record.symbol, "XMemIsToolsMemAvailable");
    assert_eq!(record.status, DispatchStatus::Completed);
    assert_eq!(record.args_count, 0);
}

#[test]
fn arguments_and_return_values_are_forwarded() {
    let mut rt = runtime();
    let heap = regions::TITLE + 0x1800;
    let args = [HleValue::Unsigned(1), HleValue::Unsigned(heap)];
    let stats = native_hle_call(&mut rt, "xmem.dll", "XMemGetWin32HeapStatistics", &args).unwrap();
    assert_eq!(stats.status, DispatchStatus::Completed);
    assert_eq!(stats.value, Some(0)); // documented FALSE path
    assert_eq!(rt.dispatch_trace().last().unwrap().args_count, 2);

    let title = native_hle_call(&mut rt, "xmem.dll", "XMemGetTitleHeap", &[]).unwrap();
    assert_eq!(title.value, Some(0)); // NULL
    assert!(rt.dispatch_trace().last().unwrap().has_value);
}

#[test]
fn native_produced_arguments_can_drive_the_boundary() {
    let executed =
        run(ExecutionMode::Native, &TestProgram::write_byte(0x05, 9)).expect("native program runs");
    assert_eq!(executed.result.memory, Some(vec![0x05]));
    let produced = executed.result.memory.unwrap()[0] as u64;

    let mut rt = runtime();
    let result = native_hle_call(
        &mut rt,
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &[
            HleValue::Unsigned(produced),
            HleValue::Unsigned(regions::TITLE + 0x1800),
        ],
    )
    .unwrap();
    assert_eq!(result.status, DispatchStatus::Completed);
    assert_eq!(rt.dispatch_trace().last().unwrap().args_count, 2);
}

#[test]
fn invalid_targets_and_unsupported_arguments_are_rejected() {
    let mut rt = runtime();
    assert_eq!(
        native_hle_call(&mut rt, "", "XMemGetTitleHeap", &[]).unwrap_err(),
        ExecutionError::InvalidHleTarget("empty module")
    );
    assert_eq!(
        native_hle_call(&mut rt, "xmem.dll", "", &[]).unwrap_err(),
        ExecutionError::InvalidHleTarget("empty symbol")
    );
    let too_many = vec![HleValue::Unsigned(0); MAX_HLE_ARGS + 1];
    assert_eq!(
        native_hle_call(&mut rt, "xmem.dll", "XMemGetTitleHeap", &too_many).unwrap_err(),
        ExecutionError::InvalidHleArguments
    );
    assert_eq!(
        rt.dispatch_trace().len(),
        0,
        "invalid requests are not dispatched"
    );
}

#[test]
fn invalid_guest_addresses_are_rejected_before_dispatch() {
    let mut rt = runtime();
    let err = native_hle_call(
        &mut rt,
        "xmem.dll",
        "XMemGetWin32HeapStatistics",
        &[HleValue::Unsigned(1), HleValue::Unsigned(0xDEAD_BEEF)],
    )
    .unwrap_err();
    assert_eq!(err, ExecutionError::InvalidGuestAddress(0xDEAD_BEEF));
    assert_eq!(rt.dispatch_trace().len(), 0);
}

#[test]
fn dispatcher_errors_and_unknown_targets_remain_structured() {
    let mut rt = runtime();
    let wrong_arity = native_hle_call(
        &mut rt,
        "xmem.dll",
        "XMemIsToolsMemAvailable",
        &[HleValue::Unsigned(1)],
    )
    .unwrap();
    assert_eq!(wrong_arity.status, DispatchStatus::Failed);
    assert_eq!(wrong_arity.value, None);

    let unknown = native_hle_call(&mut rt, "xmem.dll", "NotAnApi", &[]).unwrap();
    assert_eq!(unknown.status, DispatchStatus::Unknown);
    assert_eq!(unknown.value, None);
    assert_eq!(rt.dispatch_trace().len(), 2);
}

#[test]
fn interpreter_fallback_remains_intact_after_boundary_calls() {
    let mut rt = runtime();
    let _ = native_hle_call(&mut rt, "xmem.dll", "XMemGetTitleHeap", &[]).unwrap();
    let program = TestProgram::add_immediate(4, 6);
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &program),
        ExecutionMode::Native
    );
    let interpreted = run(ExecutionMode::Interpreter, &program).unwrap();
    assert_eq!(interpreted.result.rax, 10);
    let unsupported = TestProgram::deliberately_unsupported();
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &unsupported),
        ExecutionMode::Interpreter
    );
}
