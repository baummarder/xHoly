# M63-ADDRESS-STACK-ULTRAMEGA — address size and 16-bit stacks

**Status:** implemented, tested, validated
**Date:** 2026-11-30
**Baseline:** `2802c13` (M62). 96 CPU unit tests, 877 workspace tests passing.

## 1. Initial state and audit

The M62 decoder had one prefix loop (`0x66`, `0x64/0x65`, REX, `F2/F3`),
one `decode_target()` with 64-bit effective addresses, and stack helpers
fixed at 8 bytes. `0x67` and 16-bit PUSH/POP/CALL/RET faulted explicitly;
`0x68/0x6A`, `8F /0`, `FF /6` and `C2` were not decoded at all. Near
`CALL rel32` and `FF /2` always pushed a 64-bit return address.

Audit conclusion: no duplicated decoder was needed; address size had to be
threaded through the existing `Cursor`/`decode_target()` path, and stack
width had to become an explicit parameter of the shared push/pop helpers.

## 2. Address-size override (`0x67`)

`0x67` is recognised in the single prefix loop. It sets
`Cursor.addr_size = 4` and is independent of `0x66` (operand size) and
REX.W. A legacy prefix following a REX still invalidates that REX, and
`0x67` resets REX as required by the encoding rules.

`decode_target()` now branches on address size:

- **64-bit (default):** unchanged behaviour, including RIP-relative
  `mod=00, rm=101` and 64-bit base/index/scale/displacement arithmetic.
- **32-bit (`0x67`):** base and index registers are the low 32 bits of the
  addressed GPRs (REX.B/REX.X still select r8d–r15d). The effective offset
  is computed with **32-bit wrapping** (`u32` arithmetic), then
  **zero-extended** to a 64-bit guest address. `mod=00, rm=101` is an
  **absolute disp32**, not RIP-relative. SIB `mod=00, base=101` remains a
  no-base disp32 form. Displacements (disp8/disp32) take part in the 32-bit
  wrap. Segment bases are added after zero-extension.

`LEA` and every ModRM-based instruction (MOV, ALU, TEST, XCHG, IMUL/MUL/
DIV/IDIV, CMPXCHG/XADD, BT/BTS/BTR/BTC, group CALL/PUSH/POP) use this one
decoder, so no instruction-specific address logic was added.

String instructions use 32-bit `ESI`/`EDI`/`ECX` under `0x67`: indices and
the repeat count are masked to 32 bits, advance with 32-bit wrapping and
zero-extend on write-back. Operand size stays independent (byte/word forms
still use their own widths).

## 3. Stack operand width

`push_width()` and `pop_width()` generalize the previous fixed-8-byte
helpers. Stack **addressing** remains 64-bit in long mode (RSP is always
the stack pointer); the **data width** is 16 with `0x66` and 64 otherwise.
Bounds and memory faults are checked with the chosen width.

Newly decoded forms:

| Encoding | Meaning |
|---|---|
| `66 50+r` / `66 58+r` | PUSH/POP r16, upper 48 bits preserved on POP |
| `68 iw` / `66 68 iw` | PUSH imm16; `6A ib` sign-extends imm8 to the stack width |
| `66 FF /6` | PUSH r/m16 (also `FF /6` pushes r/m64) |
| `66 8F /0` | POP r/m16 (also `8F /0` pops r/m64) |
| `66 E8 rel32` | near CALL with a 16-bit word return address |
| `66 FF /2` | near indirect CALL reading a word target |
| `66 C3` / `66 C2 iw` | near RET / RET with imm16 stack adjustment |

RET with imm16 pops the word return address and then adds the zero-extended
imm16 to RSP. Far CALL/RET/JMP (`9A`, `CB`, `EA`) remain explicit faults:
the emulator has no far-transfer execution environment.

A practical limitation: a 16-bit near return address can only reach the
first 64 KiB, while PE32+ images are loaded at `regions::TITLE`. Therefore
16-bit CALL/RET are verified with CPU-level low-address fixtures; the PE
fixture exercises a 16-bit stack frame inside an ordinary near call.

## 4. Fault behaviour

Unmapped or protected stack/memory accesses produce
`CpuFault::Memory { addr, write, rip }` with the correct direction.
Stack pointer underflow at RSP=0 produces `CpuFault::StackOverflow`.
Faulting instructions do not retire and do not advance RIP. No guest
address is ever used as a host pointer.

## 5. Tests

14 new CPU unit tests cover: truncating base registers, base+disp, SIB
scale/index, no-base SIB, absolute disp32 vs RIP-relative, 32-bit wrapping,
negative displacement behaviour, operand-size independence, LEA, ALU/TEST/BT
with 0x67, REP MOVS with 32-bit indices, 16-bit PUSH/POP register and memory
forms, imm16/imm8 pushes, stack faults, 16-bit near CALL/RET, RET imm16 and
far-transfer faults. CPU unit tests: **96 → 110**.

Five PE32+ fixtures (`tests/m63_address_stack_guest_tests.rs`):

| Fixture | Marker | Verifies |
|---|---|---|
| A — 0x67 addressing | `0x4D80` | base, base+disp, SIB, 32-bit wrapping, zero-extension |
| B — MOV/ALU | `0x4D81` | 0x67 memory operands and write-back |
| C — 16-bit stack | `0x4D82` | PUSH/POP word, upper-bit preservation |
| D — stack in a call | `0x4D83` | 16-bit stack frame inside a near call |
| E — fault | `0x4D84` | unmapped 0x67 address, no false success |

`GuestSession::set_guest_fs_base` / `set_guest_gs_base` let the fixtures set
the guest FS base to the image base so 32-bit effective addresses can reach
their data. This is guest environment state, not host TLS.

## 6. Validation

`cargo fmt --check`, `cargo fmt --all -- --check`, `cargo check --workspace`,
`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
warnings` and `git diff --check` pass on the final tree. Exact totals are in
the completion report. Protected files and HLE metrics were not changed.

## 7. Limitations

- 16-bit address size (`0x67 0x67`) is not a thing in long mode and is not
  supported; only 32-bit is.
- 16-bit near CALL/RET cannot reach high-based PE image code; covered by
  low-address CPU fixtures only.
- No far transfers, no 16-bit string-address size beyond the implemented
  32-bit index rules, no `ENTER`/`LEAVE`, no `PUSHA`/`POPA`, no `PUSHAD`.
- Stack bounds are still checked by the existing `[bottom, top)` model;
  there is no per-access protection flag beyond GuestMemory's result.
- No coverage percentage (no instrumentation); no Xbox compatibility claim.
