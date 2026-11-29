# M48 — Architecture Audit

**Verification date:** 2026-11-29
**Method:** source inspection of `src/core/{cpu,loader,pipeline,hle,memory,kernel}`, `src/gui/`, `src/main.rs`, all tests

## 1. CPU layers (do not conflate)

| Layer | File | ISA | Used by PE guest pipeline? |
|---|---|---|---|
| `X64Cpu` | `src/core/cpu/x64.rs` | bounded x86-64 | **Yes** |
| `Cpu` | `src/core/cpu/mod.rs` | RISC-V-like scaffold | No — GUI frame loop |
| `Translator` | `src/core/cpu/translator.rs` | stub IR | No — experimental |
| `Arm64Cpu` | `src/core/cpu/interpreter.rs` | AArch64 subset | No — legacy game scaffold |
| JIT | `src/jit/` | separate decoder with SSE2 | No — research branch |

Only `X64Cpu` matters for Xbox-HLE claims.

## 2. Instruction matrix (before M48)

| Group | Implemented | Not implemented |
|---|---|---|
| Data movement | `MOV r32/r64,imm`, `MOV r/m,r`, `MOV r,r/m`, `MOV r/m,imm32`, `LEA`, `MOVZX`, `MOVSX` | `MOVSXD`, byte/word MOV immediates |
| Arithmetic | ADD/OR/ADC/SBB/AND/SUB/XOR/CMP, INC/DEC | NEG, NOT, IMUL, MUL/DIV/IDIV |
| Logical | AND/OR/XOR, `TEST r/m,r` | `TEST r/m,imm` |
| Shifts | SHL/SHR by imm8/1/CL | SAR, rotates, SHLD/SHRD, byte shifts |
| Control flow | JMP rel8/rel32, all Jcc, JRCXZ, LOOP*, CALL rel32, CALL r/m64, RET, SETcc | CMOVcc, far jumps, INT/INT3 |
| Stack | PUSH r64, POP r64 | PUSH imm, PUSH r/m, POP r/m |
| SSE/AVX | **none** | all (no XMM/YMM registers exist) |

Opcode constants and `mnemonic_for()` labels were **not** counted as implementations.

## 3. Connected PE/HLE path

`GuestSession::load` → `pe64::parse` → `pe64::validate` → `map_image` → `apply_relocations` → `resolve_imports` (shared verdicts with analyzer and dispatcher) → IAT slot map → stack/sentinel setup → `run(max_steps)` → `cpu.step` → `StepOutcome::HleCall` → `dispatch` (ABI args) → `HleRuntime::dispatch` → RAX write → diagnostics → `ExecutionReport` → versioned trace.

`pe64::bind_iat`, `core::boot::boot_synthetic` and `with_xh_vm()` are not on the production CLI path. COM vtable setup is library/test-only.

## 4. Registry verified

`HleRegistry::with_known_entries()`: 7 modules / 24 functions — 2 Implemented, 4 PartiallyImplemented, 2 Unsupported, 16 Unknown. `with_xh_vm_entries()`: 5 modules / 22 functions, all Implemented and explicitly "NOT an Xbox API". `HleRuntime::with_foundation()` registers 6 implementations; `with_xh_vm()` registers 28.

## 5. GUI / CLI disconnections found

1. GUI Launch runs the AArch64 scaffold, not the PE/HLE pipeline; the HLE viewer only shows imported traces.
2. CLI `--trace --json` emitted a bare report that `import_trace_file` rejects (no format tag/version).
3. `--gui-trace` help claimed TUI support that does not exist.
4. GUI had no way to pick a trace path without `--gui-trace`.
5. CPU/GPU/memory gauges were never assigned and displayed `0`.
6. No GUI surface for `--analyze` compatibility reports.
7. SAVE/LOAD/CHEATS/EJECT are UI placeholders.
8. Two unrelated kernel subsystems with no bridge.
9. COM `invoke_vtable` slot↔`this` check is only used in tests, not production dispatch.

M48 fixes items 2 and 5; the rest are documented as known limits.

## 6. Diagnostics / schema

`DiagnosticEvent` (9 variants), `ExecutionReport`, `StepRecord` with `StepKind`. Trace schema v2 adds per-step mnemonics; v1 imports unchanged. `TRACE_FORMAT = "xholy-trace"`, versions 1–2 accepted, 64 MiB import cap and structural validation.

## 7. Documentation drift corrected

`src/core/cpu/x64.rs` claimed LEA and PF were unsupported — both are implemented. M48 updates those comments and the README's stale xHoly VM counts.
