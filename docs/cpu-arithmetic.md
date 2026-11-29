# M43 — Guest Arithmetic (ADC/SBB)

**Status:** implemented and tested (8/16/32/64-bit after M60/M61)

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

- M60 added byte MOV/ALU/TEST; M61 added `MUL`/`IMUL`/`DIV`/`IDIV`
  (`F6/F7 /4../7`), the 16-bit operand-size override (`0x66`), all
  group-2 shifts/rotates including SAR, bit instructions, CMPXCHG and
  XADD. Divide errors are structured `CpuFault::DivideError` faults.
- Invalid group sub-opcodes and `LOCK`/`REP`/`0x67` prefixes still fault
  with `CpuFault::IllegalInstruction`; 16-bit PUSH/POP/CALL are also
  explicitly unsupported.

## M63 addressing and stacks

`0x67` changes only effective-address size, never operand size: 32-bit
base/index arithmetic wraps and zero-extends, and `mod=00, rm=101`
becomes an absolute disp32 instead of a RIP-relative operand. Stack
operands may be 16 bits wide while RSP addressing stays 64-bit;
16-bit POP into a register preserves the upper 48 bits. See
`docs/research/M63-ADDRESS-STACK-ULTRAMEGA.md`.

## M62 string instructions

`CMPS`/`SCAS` perform `source - destination` and
`accumulator - destination` through the same `alu` CMP path, so the
six arithmetic flags are identical to an ordinary `CMP`. `MOVS`, `STOS`
and `LODS` never change flags. Repeated forms terminate on RCX and, for
`REPE`/`REPNE`, on ZF; see `docs/research/M62-STRING-MEGA.md`.

## References

<https://www.felixcloutier.com/x86/adc> ·
<https://www.felixcloutier.com/x86/sbb>

## Tests

CPU unit tests cover carry/borrow propagation, zero/negative results,
signed overflow, auxiliary carry, parity, 64-bit wrap, memory operands
and explicit faults. Synthetic guests exercise ADC/SBB end-to-end via
the PE loader and trace system (`tests/guest_arithmetic_tests.rs`).
