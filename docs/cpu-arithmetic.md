# M43 — Guest Arithmetic (ADC/SBB)

**Status:** implemented and tested (32/64-bit)

## Supported forms

| Instruction | Encodings | Widths | Operands |
|---|---|---|---|
| ADC | `83 /2 ib`, `81 /2 id`, `11 /r` (r/m ← r), `13 /r` (r ← r/m) | 32, 64 (REX.W), sign-extended immediates | register, memory (all existing address modes) |
| SBB | `83 /3 ib`, `81 /3 id`, `19 /r`, `1B /r` | same | same |

`DEST = DEST + SRC + CF` (ADC) and `DEST = DEST - SRC - CF` (SBB).
Carry-in is read from CF **before** flags are updated. `u128`
intermediates prevent loss of the 64-bit carry/borrow. A 32-bit result
zero-extends into the 64-bit register through the existing
`write_target()` path.

## Flags

All six arithmetic flags are computed by one shared helper:
CF (unsigned carry/borrow), PF (even parity of the low byte),
AF (carry/borrow out of bit 3), ZF, SF and OF (signed overflow with
carry-in). CMP remains flag-only; logic ops clear AF deterministically.

## Limits (explicit faults)

- 8-bit ALU forms (`00/02/.../3A`, `80`, accumulator `04/.../3C`) and
  byte MOV/TEST were added in M60; 16-bit (`0x66`) forms are **not**
  implemented — no half-baked width support.
- SAR `/7`, byte shifts (`C0`) and other group sub-opcodes fault with
  `CpuFault::IllegalInstruction`.
- No ADC/SBB form with a segment/LOCK prefix.

## References

<https://www.felixcloutier.com/x86/adc> ·
<https://www.felixcloutier.com/x86/sbb>

## Tests

CPU unit tests cover carry/borrow propagation, zero/negative results,
signed overflow, auxiliary carry, parity, 64-bit wrap, memory operands
and explicit faults. Synthetic guests exercise ADC/SBB end-to-end via
the PE loader and trace system (`tests/guest_arithmetic_tests.rs`).
