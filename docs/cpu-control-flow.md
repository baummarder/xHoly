# M43 — Guest Control Flow (JRCXZ / LOOP / LOOPcc)

**Status:** implemented and tested (64-bit counter)

## Instructions

| Opcode | Mnemonic | Semantics |
|---|---|---|
| `E3 cb` | JRCXZ | Jump if `RCX == 0`; no decrement, no flag changes |
| `E2 cb` | LOOP | `RCX = RCX - 1`; jump if result != 0 |
| `E1 cb` | LOOPE / LOOPZ | decrement; jump if `RCX != 0 && ZF == 1` |
| `E0 cb` | LOOPNE / LOOPNZ | decrement; jump if `RCX != 0 && ZF == 0` |

Rel8 is sign-extended and added to RIP **after** the displacement byte
was fetched. `wrapping_sub(1)` on the full 64-bit RCX avoids Rust overflow
panics. None of these instructions modify any RFLAGS bit.

## Addressing-width note

In 64-bit mode the architectural counter is RCX. The `0x67` address-size
override (which would select ECX) is not decoded and keeps faulting —
documented rather than silently ignored.

## JP/JNP (enabled by modelled PF)

`7A`/`0F 8A` (JP) and `7B`/`0F 8B` (JNP) now use `FLAG_PF` instead of
faulting. PF is computed from the low result byte by every arithmetic
flag-writing instruction.

## Faults and trace

All new opcodes produce mnemonic labels (`jrcxz`, `loop`, `loope`,
`loopne`) in `StepRecord` and the boot trace. A target outside the image
is caught by the existing `StopReason::ExitedImage` guard; unmapped
targets inside the image yield structured `FetchOutOfBounds` faults.

## References

<https://www.felixcloutier.com/x86/jrcxz> ·
<https://www.felixcloutier.com/x86/loop:loopcc>

## Tests

CPU unit tests cover taken/not-taken branches, RCX preservation,
decrement on non-taken loops, ZF conditions and flag preservation.
Synthetic guests (`tests/guest_arithmetic_tests.rs`) execute all forms
through the real pipeline.
