# M62-STRING-MEGA — x86-64 string instructions and REP

**Status:** implemented, tested, validated
**Date:** 2026-11-29
**Baseline:** `fcf1784` (M61), 81 CPU unit tests, 857 workspace tests passing.

## 1. M61 baseline and audit

M61 left the interpreter with:

- A single `execute()` dispatcher with legacy-prefix decoding: `0x66`
  (operand size), `0x64`/`0x65` (FS/GS), REX (`0x40..0x4F`). `0xF0`,
  `0xF2`, `0xF3` and `0x67` were rejected as unsupported prefixes.
- Guest DF state (`X64Cpu::df`) with `CLD`/`STD`, but no consumer.
- `GuestMemory` byte/word/dword/qword reads and writes returning
  `Option<Vec<u8>>` / `bool`, surfaced as `CpuFault::Memory` with an
  address, direction and instruction pointer.
- FS/GS segment bases kept in the CPU and added to effective addresses.
- 16-bit operand-size support through a width-generic helper chain.
- `StepOutcome`/`CpuFault` with a structured divide-error variant.

Audit result: **all five string families and all repeat prefixes were
missing**. No existing functionality was duplicated; the implementation
extends the one prefix decoder and one dispatcher.

## 2. Implemented instructions

| Opcode | Instruction | Widths | Index effects |
|---|---|---|---|
| `A4` | `MOVSB` | 8 | RSI ±1, RDI ±1 |
| `A5` | `MOVSW`/`MOVSD`/`MOVSQ` | 16/32/64 | RSI ±w, RDI ±w |
| `AA` | `STOSB` | 8 | RDI ±1 |
| `AB` | `STOSW`/`STOSD`/`STOSQ` | 16/32/64 | RDI ±w |
| `AC` | `LODSB` | 8 | RSI ±1 |
| `AD` | `LODSW`/`LODSD`/`LODSQ` | 16/32/64 | RSI ±w |
| `A6` | `CMPSB` | 8 | RSI ±1, RDI ±1 |
| `A7` | `CMPSW`/`CMPSD`/`CMPSQ` | 16/32/64 | RSI ±w, RDI ±w |
| `AE` | `SCASB` | 8 | RDI ±1 |
| `AF` | `SCASW`/`SCASD`/`SCASQ` | 16/32/64 | RDI ±w |

Byte forms always operate on one byte; the word forms honour `0x66`
(16-bit) and `REX.W` (64-bit), with 32-bit as the default. All memory
accesses go through the guest-memory façade; no host pointer derived from
a guest address is ever dereferenced.

- **MOVS** copies `RSI` (+ segment base) to `RDI` (ES base = 0 in long
  mode; no invented nonzero ES base). Flags are untouched.
- **STOS** writes `AL`/`AX`/`EAX`/`RAX` to `RDI`. Flags are untouched.
- **LODS** reads from `RSI` (+ segment base) into the matching accumulator
  subregister. 8/16-bit writes preserve upper bits; 32-bit zero-extends;
  64-bit replaces. Flags are untouched.
- **CMPS** compares `source - destination` using the shared CMP path
  (`alu` index 7); neither memory operand is written.
- **SCAS** compares `accumulator - destination` using the same path.

## 3. REP / REPE / REPNE

| Prefix | MOVS/STOS/LODS | CMPS/SCAS |
|---|---|---|
| `F3` | REP: repeat while RCX ≠ 0 | REPE: repeat while RCX ≠ 0 and ZF = 1 |
| `F2` | rejected explicitly | REPNE: repeat while RCX ≠ 0 and ZF = 0 |

Each completed iteration performs the operation, advances the applicable
index registers, decrements RCX and then evaluates termination. A zero
initial RCX executes **no** iteration. Conditional termination is checked
*after* the comparison, so the first comparison always runs when the
count is nonzero. Final comparison flags survive the loop; repeat
prefixes on non-string instructions and `F2` with MOVS/STOS/LODS fault
with `CpuFault::IllegalInstruction`.

## 4. DF and addressing

DF = 0 advances RSI/RDI by the element width; DF = 1 subtracts it.
Stepping uses `wrapping_add_signed`, so 64-bit wrap is architectural and
there is no host signed-overflow panic. String instructions never modify
DF. FS/GS overrides apply to the **source** of MOVS/LODS/CMPS; the
destination uses RDI with a zero ES base, as required in long mode.

## 5. Faults, partial progress and restart

Every iteration commits its guest-memory writes and its index/count
updates immediately. If a later iteration faults:

- earlier iterations keep their memory effects;
- RSI/RDI and RCX reflect exactly the completed iterations;
- the failing iteration performs no write and is not counted;
- `StepOutcome::Fault(CpuFault::Memory{ addr, write, rip })` is returned;
- the instruction does not retire (`instructions` and RIP are unchanged),
  so it cannot be reported as successful.

**Restart limitation:** the interpreter has no per-iteration resume state.
Restarting from the unchanged RIP would re-execute the whole string
instruction, including already-completed iterations. Repeated string
instructions are therefore *not* resumable at an iteration boundary; the
architectural progress remains observable, but no guest-level restart
mechanism is provided. This is documented rather than hidden.

## 6. Execution budget

`MAX_STRING_ITERATIONS = 4096` bounds one repeated instruction per
interpreter step. It prevents a guest-controlled RCX from causing an
unbounded host loop and avoids allocating host buffers proportional to
RCX. Within the budget results are architectural. On exhaustion the CPU
returns the new distinct fault
`CpuFault::StringBudgetExceeded { rip, iterations }`; completed iterations,
their memory effects and RCX decrements remain committed. Budget
exhaustion is never reported as success and never silently truncates RCX.
The existing pipeline step budget still applies to string instructions
like every other instruction.

## 7. New shared helpers

- `StringOp`, `RepMode` — explicit decode types.
- `X64Cpu::execute_string(...)` — the single iteration/repeat engine used
  by all ten string opcodes; no second dispatcher.
- `CpuFault::StringBudgetExceeded` plus `fault_rip()` support in the
  pipeline so traces retain the faulting RIP.
- `MAX_STRING_ITERATIONS` — the single bounded budget constant.

## 8. Tests

15 new CPU unit tests cover: MOVS/STOS/LODS/CMPS/SCAS at every supported
width, forward and backward DF, partial accumulator registers, FS source
override, ZF/CF/SF distinctions, memory faults by direction, REP count
0/1/multiple, REPE early termination, REPNE match termination, invalid
repeat combinations, budget exhaustion and partial progress after a
faulting iteration. CPU unit tests: **81 → 96**.

Five source-generated PE32+ guests (`tests/m62_string_guest_tests.rs`):

| Fixture | Marker | Verifies |
|---|---|---|
| A — MOVS | `0x4D70` | forward copy, readback, final RSI/RDI |
| B — STOS/LODS | `0x4D71` | accumulator writes and reads |
| C — CMPS/SCAS | `0x4D72` | equal/unequal comparison and ZF |
| D — REP | `0x4D73` | REP MOVS/STOS/LODS, REPNE SCAS, zero count |
| E — fault | `0x4D74` | later-iteration fault, RCX/RSI/RDI progress, no false success |

Data is placed at RVAs `0x1800`–`0x1B00`; fixture E writes at the last
byte of the flat guest window so the second iteration faults. All guests
return `RAX = 0` on any wrong result.

## 9. Validation

`cargo fmt --check`, `cargo fmt --all -- --check`,
`cargo check --workspace`, `cargo test --workspace`,
`cargo clippy --workspace --all-targets -- -D warnings` and
`git diff --check` all pass on the final tree. Workspace totals are
reported in the completion report; no HLE registry or progress value was
changed (HLE 85.0 %, overall 62.2 %).

## 10. Remaining limitations

- No address-size override (`0x67`): addresses are 64-bit only.
- No `INS`/`OUTS`, no `LODS`/`STOS` with FS/GS destination override,
  no `REP` on non-string instructions.
- No `LOCK`, atomicity, or host thread safety claim.
- No instruction-level resume after a fault in a repeated string
  instruction.
- Budget of 4096 iterations per step is an interpreter policy, not an
  architectural limit; counts above it require several steps or fault.
- Only synthetic PE32+ guests are supported; no retail-title or Xbox
  compatibility claim follows from this milestone.
- No instruction-coverage percentage is published (no instrumentation).
