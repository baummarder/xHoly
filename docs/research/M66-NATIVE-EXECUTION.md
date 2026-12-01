# M66 — Native Execution Foundation & Equivalence Harness

**Status:** implemented and tested on Windows x86-64. Linux x86-64 code is
present behind `cfg(target_os = "linux")` but **NOT TESTED** in this
environment.

## 1. What exists now

- `src/core/execution_backend.rs` (new): minimal `ExecutionMode`,
  `ExecutionResult`, `ExecutionError`, `ExecutionBackend` trait,
  `InterpreterBackend`, `NativeBackend`, `TestProgram`, `resolve_mode`,
  `run`.
- `src/core/mod.rs`: registers the new module.
- `tests/native_equiv_tests.rs` (new): equivalence and fallback tests.
- `src/core/native.rs` and `src/core/boot.rs` are unchanged. Their existing
  `ExecutableMemory` RWX stub remains legacy evidence only.

`GuestSession`'s public API is unchanged. The interpreter remains the
default backend; native execution is opt-in via `ExecutionMode::Native`.

## 2. Native prototype boundaries

Only three deliberately constructed programs are in the native subset:

1. `mov eax, imm32; add eax, imm32; ret`
2. `xor eax, eax; add eax, imm32; ret`
3. `mov byte [first_arg_pointer], imm8; mov eax, imm32; ret`

A fourth program (`0F 0B`, UD2) is deliberately outside the subset and
forces interpreter fallback before any native execution.

The pointer form uses RCX on Windows and RDI on SysV Linux, expressed in
`TestProgram::native_bytes()` with `cfg(target_os = ...)`, and the host
function signature `extern "C" fn(*mut u8) -> u64`. This is an explicit host
ABI boundary, not an Xbox guest ABI claim.

## 3. Memory permissions

Native code pages are allocated **RW**, populated, then changed to **RX**
before execution (`VirtualProtect(PAGE_EXECUTE_READ)` on Windows,
`mprotect(PROT_READ|PROT_EXEC)` on Linux), and released in `Drop`. This is
narrower than the legacy RWX `ExecutableMemory`. No guest PE bytes are
executed natively, and this is not a secure sandbox for arbitrary code.

## 4. Equivalence contract

Compared fields: return value (`rax`) and, for the pointer program, the
single written guest byte. RFLAGS is reported as `Some` by the interpreter
and `None` by the native backend because flags are caller-clobbered across
the host C ABI — a documented semantic difference, not silently ignored.
Instruction counts are reported but not compared (backend-specific).

## 5. Test results (Windows x86-64)

`cargo test --test native_equiv_tests`: 7 passed, 0 failed.
`cargo test --lib core::execution_backend`: 2 passed, 0 failed.

Linux: code compiles under `cfg(target_os = "linux")`, but no Linux test
run was possible here. Marked **NOT TESTED**.

## 6. Limitations / M67 work

- No PE image bytes execute natively.
- No guest TLS, exception/SEH/signal handling, or guest thread contexts.
- No native HLE transition boundary; existing IAT dispatch remains interpreter-only.
- No guest-memory protection model for native execution.
- `cargo fmt --check` currently fails on pre-existing uncommitted M65 WIP in
  `tests/m52_physical_page_tests.rs`; that file was intentionally not touched.
