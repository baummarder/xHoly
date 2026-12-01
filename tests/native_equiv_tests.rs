//! M66 — controlled native x64 execution vs interpreter equivalence.
//!
//! These are deliberately constructed, known-safe test programs. They do
//! not represent Xbox PE code, retail compatibility, or a secure sandbox.
//! RFLAGS is caller-clobbered across the host C ABI boundary, so native
//! results report `rflags: None` and only the supported observables
//! (return value, guest-buffer byte, structured outcome) are compared.

use xholy::core::execution_backend::{
    resolve_mode, run, ExecutionBackend, ExecutionError, ExecutionMode, InterpreterBackend,
    NativeBackend, TestProgram,
};

#[test]
fn add_immediate_native_result_matches_interpreter() {
    let program = TestProgram::add_immediate(5, 7);
    let native = run(ExecutionMode::Native, &program).expect("native add runs");
    let interpreted = run(ExecutionMode::Interpreter, &program).expect("interpreter add runs");
    assert_eq!(native.mode, ExecutionMode::Native);
    assert_eq!(interpreted.mode, ExecutionMode::Interpreter);
    assert_eq!(native.result.rax, interpreted.result.rax);
    assert_eq!(native.result.rax, 12);
    assert_eq!(native.result.memory, None);
    assert!(interpreted.result.rflags.is_some());
    assert_eq!(native.result.rflags, None, "host ABI clobbers RFLAGS");
    // Instruction accounting is backend-specific, not an equivalence field.
    assert_eq!(native.result.steps, 1);
    assert!(interpreted.result.steps >= 3);
}

#[test]
fn zero_then_add_native_result_matches_interpreter() {
    let program = TestProgram::zero_then_add(42);
    let native = run(ExecutionMode::Native, &program).expect("native zero+add runs");
    let interpreted = run(ExecutionMode::Interpreter, &program).expect("interpreter zero+add runs");
    assert_eq!(native.mode, ExecutionMode::Native);
    assert_eq!(native.result.rax, interpreted.result.rax);
    assert_eq!(native.result.rax, 42);
}

#[test]
fn write_byte_through_pointer_matches_interpreter_memory() {
    let program = TestProgram::write_byte(0x5A, 9);
    let native = run(ExecutionMode::Native, &program).expect("native store runs");
    let interpreted = run(ExecutionMode::Interpreter, &program).expect("interpreter store runs");
    assert_eq!(native.mode, ExecutionMode::Native);
    assert_eq!(native.result.rax, interpreted.result.rax);
    assert_eq!(native.result.rax, 9);
    assert_eq!(native.result.memory, interpreted.result.memory);
    assert_eq!(native.result.memory, Some(vec![0x5A]));
}

#[test]
fn unsupported_native_program_falls_back_before_execution() {
    let program = TestProgram::deliberately_unsupported();
    // Fallback happens before any native execution; the interpreter then
    // reports the illegal instruction as a structured failure.
    let error = run(ExecutionMode::Native, &program).unwrap_err();
    assert!(matches!(error, ExecutionError::InterpreterFailure(_)));
    assert_eq!(
        resolve_mode(ExecutionMode::Native, &program),
        ExecutionMode::Interpreter
    );
}

#[test]
fn explicit_interpreter_selection_is_preserved() {
    let program = TestProgram::add_immediate(1, 2);
    let outcome = run(ExecutionMode::Interpreter, &program).unwrap();
    assert_eq!(outcome.mode, ExecutionMode::Interpreter);
    assert_eq!(outcome.result.rax, 3);
}

#[test]
fn native_backend_refuses_programs_outside_its_subset() {
    let mut buffer = [0u8; 8];
    let program = TestProgram::deliberately_unsupported();
    let result = NativeBackend.execute(&program, &mut buffer);
    assert_eq!(result.unwrap_err(), ExecutionError::InvalidProgram);
    assert!(!NativeBackend.supports(&program));
    assert!(
        InterpreterBackend.supports(&program),
        "the interpreter remains the authoritative fallback"
    );
}

#[test]
fn repeated_native_pages_are_released_without_crashing() {
    let program = TestProgram::add_immediate(100, 23);
    for _ in 0..64 {
        let outcome = run(ExecutionMode::Native, &program).expect("repeated native call");
        assert_eq!(outcome.result.rax, 123);
    }
}
