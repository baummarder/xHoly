# M43.2 — CPU Flags Audit (guest x64 interpreter)

**Status:** audit complete; PF/AF added in M43
**Verification date:** 2026-11-28

## RFLAGS model before M43

| Flag | Bit | State | Notes |
|---|---:|---|---|
| CF | 0 | fully modelled | ADD/SUB/CMP via `alu()`, SHL/SHR via `shift()` |
| PF | 2 | **not modelled** | JP/JNP faulted explicitly |
| AF | 4 | **not modelled** | no ADC/SBB |
| ZF | 6 | fully modelled | result == 0 (width-masked) |
| SF | 7 | fully modelled | sign bit of result (width-dependent) |
| DF | 10 | guest state since M61-E | no string instruction consumes it yet |
| OF | 11 | fully modelled | add/sub overflow, shift count 1 |
| reserved | 1 | always 1 | preserved by every flag write |

## M43 changes

- Added `FLAG_PF` and `FLAG_AF` constants.
- Introduced one shared helper `arithmetic_flags(result, a, b, carry_in,
  width, is_sub)` returning `(CF, PF, AF, ZF, SF, OF)`:
  - PF = even parity of the low result byte (x86 definition),
  - AF = carry/borrow out of bit 3 (`(a ^ b ^ result) >> 4 & 1`),
  - CF from `u128` arithmetic (exact even for 64-bit operands),
  - OF from the standard signed-overflow formulas, valid with carry-in.
- `apply_arithmetic_flags()` writes all six bits while preserving the
  reserved bit and all unmodelled bits.
- `alu()` delegates to `alu_carry(index, ..., carry_in)`; existing
  ADD/SUB/CMP/INC/DEC calls pass 0, ADC/SBB pass CF.
- Logic ops (OR/AND/XOR/TEST) define PF and clear AF deterministically
  (architecturally undefined, but no stale borrow leaks).

## Invariants preserved

- `X64Cpu::new()` still starts with `FLAG_RESERVED` only.
- INC/DEC still preserve CF (save/restore around `alu`).
- M42 `shift()` count-0 still changes **no** flag; OF for count > 1 is
  preserved deterministically. M61-B implements SAR (`/7`) with OF
  cleared for a one-bit shift; M61-D made `shift()` width-generic.
- CMP/TEST remain flag-only (no write-back).
- REX.R is masked for group opcodes (ModRM.reg is an opcode selector).

## Newly enabled

- JP (`0F 8A`, `7A`) and JNP (`0F 8B`, `7B`) now work with modelled PF.
- ADC/SBB now compute PF/AF together with CF/ZF/SF/OF.

## Known limits

PF/AF for shifts and logic ops follow the "AF undefined → clear"
policy. Operand sizes 8/16/32/64 are modelled since M60/M61; DF is
guest state since M61-E but has no string-instruction consumer; IF/TF
are not modelled. The x64 interpreter stays independent of
`src/jit/flags.rs`.

## References

Intel SDM-derived: <https://www.felixcloutier.com/x86/adc>,
<https://www.felixcloutier.com/x86/sbb>,
<https://www.felixcloutier.com/x86/sal:sar:shl:shr>.
