# M61-CPU-ULTRAMEGA — x86-64 interpreter expansion

**Status:** all five phases implemented and tested
**Date:** 2026-11-29
**Baseline:** `3770a45` (M60 byte-width expansion)
**Method:** source-first audit, then five separately committed implementation phases;
each phase was tested before the next phase began.

## 1. Initial CPU baseline

`src/core/cpu/x64.rs` contained a bounded x86-64 interpreter with 52 unit tests
(M60 had raised it from 45). Supported before M61:

- Data movement: `MOV` r32/r64 immediate and register/memory forms, `C7 /0`,
  `LEA`, `MOVZX`/`MOVSX`, `XCHG` (word/dword/qword), `BSWAP`; the complete
  M60 byte MOV/ALU/TEST family including AH/CH/DH/BH vs SPL/BPL/SIL/DIL.
- ALU: 32/64-bit `ADD/OR/ADC/SBB/AND/SUB/XOR/CMP`, `IMUL` (69/6B/0F AF),
  `NOT`/`NEG`, `CMOVcc`, `SETcc`, `CBW/CWDE/CDQE`, `CWD/CDQ/CQO`.
- Shifts: `SHL`/`SHR` by imm8, 1 and CL, 32/64-bit only.
- Control flow: `JMP`, `Jcc`, `LOOP*`, `JRCXZ`, `CALL rel32`, `CALL r/m64`, `RET`,
  `NOP`, `HLT`, plus single-site HLE transitions.
- Decoder: ModRM/SIB/displacements, RIP-relative operands, GPRs 0–15,
  width derived from `REX.W` only (4 or 8), reserved RFLAGS bit 1.

The PE32+ fixture builder (`src/core/loader/pe64.rs`) supplied source-generated
synthetic guests; no retail or proprietary binaries are used anywhere.

## 2. Audit matrix (before M61)

| Requested family | State at audit | Evidence |
|---|---|---|
| A. MUL/IMUL/DIV/IDIV (`F6/F7 /4../7`) | **Missing** | `F7 /4` explicitly faulted; `F6` rejected all sub-opcodes |
| B. Byte XCHG/INC/DEC/shifts/rotates | **Missing** | `86`, `FE`, `C0/D0/D2` faulted; group 2 only `/4,/5` and 32/64-bit |
| B. BSF/BSR/BT/BTS/BTR/BTC | **Missing** | no `0F BC/BD/A3/AB/B3/BB` arms |
| C. CMPXCHG/XADD | **Missing** | no `0F B0/B1/C0/C1` arms |
| C. Accumulator immediate ALU | **Partially implemented** | only `A8/A9` byte/accumulator TEST existed |
| C. SAR | **Missing** | `/7` explicitly faulted in unit and guest tests |
| D. `0x66` operand-size override | **Missing / Blocked** | `0x66` was not decoded; a unit test asserted it faults |
| E. CPUID/RDTSC | **Missing** | no guest environment model at all |
| E. DF state | **Missing** | `DF` not modelled; no CLC/STC/CMC/CLD/STD |
| E. FS/GS access | **Missing** | no segment prefix or segment base in address generation |

Architecture changes required: a width-generic operand/flag path, a prefix
decoder, a structured divide-error fault, and a small centralized guest
environment model. No second dispatcher or duplicated ModRM decoder was added.

## 3. Phase A — multiplication and division

**Commit:** `ac1e3c1` · **Status:** complete.

Implemented `F6/F7 /4 MUL`, `/5 IMUL`, `/6 DIV`, `/7 IDIV` for 8/32/64-bit
operands (16-bit paths shared with Phase D).

Semantics: implicit `AL/AX/EAX/RAX` dividend/product and `AH/DX/EDX/RDX`
remainder/high half; unsigned products use `u128`, signed products use
`i128`; division uses `u128`/`i128` throughout. Both divide-error conditions
are reported as the new structured `CpuFault::DivideError { rip }`, never as
a host panic or wrapped result. The signed quotient range is checked
*before* dividing, including the `i128::MIN / -1` edge. MUL/IMUL define only
CF/OF (set when the result does not fit); DIV/IDIV leave flags unchanged.

New helpers: `write_product`, `write_quotient`, `set_product_flags`,
`group3_mul_div`. `fault_rip()` in `src/core/pipeline/mod.rs` was extended for
the new fault variant so traces remain complete.

**Tests:** 7 CPU unit tests (8/32/64-bit products, signed IMUL, byte DIV,
signed IDIV, divide-by-zero, quotient overflow, memory operand) and
`tests/m61_muldiv_tests.rs` (success marker `0x4D61`, failure path, and a
guest divide-by-zero that stops with `StopReason::Fault(DivideError)`).

## 4. Phase B — byte operations and bit manipulation

**Commit:** `027a53c` · **Status:** complete.

- Byte `XCHG` (`86`), byte `INC`/`DEC` (`FE /0,/1`, INC preserves CF).
- All eight group-2 selectors for `C0/C1/D0/D1/D2/D3`: `ROL/ROR/RCL/RCR/SHL/SHR/SAR`,
  with `C0/D0/D2` as byte forms. Count masking is 5 bits for 8/16/32-bit
  operands and 6 bits for 64-bit operands; RCL/RCR additionally reduce the
  count modulo `width + 1`. Rotates define only CF/OF; shifts define
  CF/ZF/SF/OF; SAR clears OF for a one-bit shift.
- `BSF`/`BSR` (`0F BC/BD`) with ZF for zero input and an unchanged destination
  in that case.
- `BT/BTS/BTR/BTC` (`0F A3/AB/B3/BB`) for registers **and memory** bit strings.
  Memory bit strings use `base + (index / width_bits) * width_bytes` with
  Euclidean division, so negative indices are handled correctly. CF always
  reports the original bit.

New helpers: `write_register_width`, a rewritten width-generic `shift()`.
Legacy tests that asserted SAR/byte-shift faults were updated to assert the
new architectural behaviour instead.

**Tests:** 7 CPU unit tests and `tests/m61_bitops_tests.rs` (success marker
`0x4D62`, failure path). `tests/guest_shift_tests.rs` now verifies SAR
sign preservation through the PE pipeline.

## 5. Phase C — advanced arithmetic

**Commit:** `204a44e` · **Status:** complete.

- `CMPXCHG r/m8,r8` and `r/m,r` (`0F B0/B1`): flags from the accumulator
  comparison; on equality the source replaces the destination, otherwise
  the destination is loaded into the accumulator.
- `XADD r/m8,r8` and `r/m,r` (`0F C0/C1`): `DEST ← DEST + SRC`,
  `SRC ← old DEST`, flags from the addition.
- Accumulator immediate ALU (`05/0D/15/1D/25/2D/35/3D`), sign-extending
  imm32 for a 64-bit accumulator.

**Atomicity:** the interpreter is single-threaded and has no LOCK support.
`LOCK` is rejected as an unsupported prefix. These are ordinary instruction
semantics; **no thread-safe atomic execution is claimed**.

**Tests:** 4 CPU unit tests (including memory destinations) and
`tests/m61_advanced_tests.rs` (success marker `0x4D63`, failure path).

## 6. Phase D — 16-bit operand-size support

**Commit:** `73cea7b` · **Status:** complete (for the implemented families).

The decoder now consumes legacy prefixes before the opcode. `0x66` selects a
16-bit operand; `REX.W` overrides it; a legacy prefix placed after a REX
invalidates that REX, as required by the encoding rules. Other legacy
prefixes (`0x67`, `0xF0`, `0xF2`, `0xF3`) fault explicitly.

Width now flows through the existing helpers: `read_sized`/`write_sized`,
`read_target`/`write_target`, `write_register_width`, `arithmetic_flags`,
`alu_carry`, `imul`, `shift`, `group3_mul_div`, `write_product`,
`write_quotient`. Immediates are fetched with the new `fetch_sized_immediate`
(`imm16` for 16-bit operands, otherwise sign-extended `imm32`). Byte
operands remain width 1 and keep the M60 AH/SPL rules.

Register semantics: 8/16-bit writes preserve upper register bits; 32-bit
writes zero-extend; 64-bit writes replace. `write_target` was corrected to
follow this rule (it previously zero-extended 16-bit writes).

Unsupported by design: 16-bit PUSH/POP and 16-bit CALL (stack-frame width
would change), which fault instead of executing incorrectly.

**Tests:** 7 CPU unit tests and `tests/m61_operand16_tests.rs` (success marker
`0x4D64`, failure path, and a guest-level prefix fault).

## 7. Phase E — system and environment

**Commit:** `d6f11a9` · **Status:** complete for the chosen guest model.

All environment state is guest state; no host CPUID, host timer or host TLS
is consulted.

- **`CPUID` (`0F A2`)** uses one centralized constant, `VIRTUAL_CPU_ID`:
  leaf 0 returns one supported leaf and the deterministic 12-byte vendor
  `xHolyVirtual` (EBX/EDX/ECX order); leaf 1 returns a fixed synthetic
  signature with **zero feature bits** (no SSE/AVX advertised); all other
  leaves return zero.
- **`RDTSC` (`0F 31`)** returns retired instructions split into `EDX:EAX`.
  This is deterministic interpreter time, not physical or cycle-accurate
  timing.
- **DF** is guest state with `CLD`/`STD`; `CLC`/`STC`/`CMC` update CF.
  No string instruction exists yet, so DF currently has no consumer.
- **FS/GS**: `X64Cpu::set_fs_base`/`set_gs_base` configure guest bases.
  Prefixes `0x64`/`0x65` add the selected base to the effective address;
  RIP-relative operands ignore segment overrides. Without a prefix the
  address is unchanged.

**Tests:** 5 CPU unit tests and `tests/m61_environment_tests.rs` (success
marker `0x4D65`, wrong-leaf failure path).

## 8. Shared architecture and helpers

No second dispatcher, no duplicated ModRM decoder, no duplicated flag
implementation. The single `execute()` match dispatches every phase; every
new instruction uses the existing `decode_target`, `read_*`/`write_*` and
flag helpers. New shared helpers: `fetch_u16`, `fetch_sized_immediate`,
`write_register_width`, `write_product`, `write_quotient`,
`set_product_flags`, `group3_mul_div`, `virtual_timestamp`. `arithmetic_flags`
and `alu_carry` were generalized from 32/64-bit to 1/2/4/8-bit operands.

## 9. Synthetic guest integration

| Fixture | Result marker | Verifies |
|---|---|---|
| `synthetic_byte_ops_guest` (M60) | `0x4D60` | byte regression |
| `synthetic_muldiv_guest` | `0x4D61` | `DIV` quotient/remainder, `MUL`, two failure paths including a CPU divide fault |
| `synthetic_bitops_guest` | `0x4D62` | `BTS`/`BT`/`BTR`, byte `ROL`, byte `SAR`, CF/ZF |
| `synthetic_atomic_guest` | `0x4D63` | `CMPXCHG` success/ZF, `XADD` register exchange |
| `synthetic_operand16_guest` | `0x4D64` | `0x66` MOV/ADD/CMP/DIV, prefix fault guest |
| `synthetic_environment_guest` | `0x4D65` | CPUID leaf 0/vendor, deterministic RDTSC count, CLD/STD |

All fixtures are generated from source bytes, return explicit failure markers
on any wrong result, are loaded through `GuestSession::load`, and were
verified through `ExecutionReport` register state and `StopReason`.

## 10. Validation

Executed from the repository root after each phase and finally on the
complete tree:

- `cargo fmt --check` — passed
- `cargo fmt --all -- --check` — passed
- `cargo check --workspace` — passed
- `cargo test --workspace` — passed, **857 tests, 0 failures**
- `cargo clippy --workspace --all-targets -- -D warnings` — passed
- `git diff --check` — passed

Protected files (`Install.md`, `.vscode/settings.json`, `progress.json`,
`src/progress.rs`) were not modified or staged. HLE registry states and
progress metrics are untouched: HLE 85.0 %, overall 62.2 %.

## 11. Known limitations / remaining unsupported families

- No SSE/SSE2/AVX registers or instructions; CPUID deliberately advertises
  none.
- No string instructions (`MOVS`, `STOS`, `SCAS`, `CMPS`, `LODS`), no `REP`;
  DF is state only.
- No `MULX`, `IMUL` 64×64→128 three-operand form, `DIV`/`IDIV` with 8-bit
  memory high-half variants beyond the implemented forms, `BSF`/`BSR` on
  8-bit operands (no 8-bit destination form in the decoder), `LZCNT`/`TZCNT`/`POPCNT`,
  `BT*` with 8-bit operands.
- No `LOCK` prefix / atomic execution, no `XCHG` with LOCK implicit atomicity
  claim.
- 16-bit PUSH/POP/CALL, address-size override (`0x67`), segment overrides
  other than FS/GS, far jumps/calls, `INT`/`INT3`, `SYSCALL`, `CPUID` extended
  leaves beyond zero-filled defaults.
- No `ADCX`/`ADOX`, `BMI1/2`, `FMA`, `AES`, `CLFLUSH`, `PREFETCH`, `PAUSE`
  (the last two are still faulting encodings).
- No instruction-coverage percentage: there is no instrumentation, so any
  number would be fabricated.
- CPU improvements do not imply Xbox game compatibility; only synthetic
  PE32+ guests are executed.

## 12. Suggested M62

**Focused string-instruction milestone**: implement `MOVSB/W/D/Q`, `STOS*`,
`LODS*` and `CMPS*`/`SCAS*` with DF-controlled index advancement, `REP`
prefix handling and explicit guest-memory fault behaviour. This makes the
modelled DF useful, reuses the existing segment-base and width helpers, and
is substantially more valuable than adding isolated opcode fragments.
