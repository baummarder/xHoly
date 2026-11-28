# Milestone 43 — Guest Arithmetic & Control Flow Expansion

**Status:** implemented and tested
**Verification date:** 2026-11-28
**Evidence:** `tests/guest_arithmetic_tests.rs` (10 tests), `cargo test --workspace`

## Phases

| Phase | Status | Result |
|---|---|---|
| M43.1 Architecture audit | Complete | `docs/milestone-43-architecture-audit.md` |
| M43.2 Flags audit | Complete | `docs/cpu-flags-audit.md`; PF/AF added |
| M43.3 ADC | Complete | `DEST+SRC+CF`, all six flags |
| M43.4 SBB | Complete | `DEST-SRC-CF`, all six flags |
| M43.5 JRCXZ | Complete | `E3`, full RCX, no flags changed |
| M43.6 LOOP/LOOPcc | Complete | `E2/E1/E0`, full RCX, ZF conditions |
| M43.7 Decoder/CPU integration | Complete | existing layer, mnemonics added |
| M43.8 CPU unit tests | Complete | 5 new focused tests |
| M43.9 Synthetic guest tests | Complete | 10 integration tests |
| M43.10 Documentation | Complete | 5 new documents |
| M43.11 Regression/quality | Complete | M33–M42 suites green |
| M43.12 Progress | Verified | no HLE/overall inflation |
| M43.13 Git | Complete | local commit only |

## Implemented

- ADC (`83/81 /2`, `11`, `13`) and SBB (`83/81 /3`, `19`, `1B`) for
  32/64-bit register and memory operands, with u128 carry/borrow and one
  shared `arithmetic_flags()` helper computing CF/PF/AF/ZF/SF/OF.
- PF/AF are now modelled; JP/JNP no longer fault.
- JRCXZ (`E3`), LOOP (`E2`), LOOPE (`E1`) and LOOPNE (`E0`) use the full
  RCX counter in 64-bit mode and change no flags.
- Mnemonics `adc`, `sbb`, `jrcxz`, `loop`, `loope`, `loopne` in traces.

## Boundaries

Byte/word ALU, SAR, `0x66`/`0x67` prefixes stay explicit faults — no
half-baked widths. INC/DEC still preserve CF; M42 shift count-0 still
preserves all flags.

## Honest status

Xbox HLE: 7 modules / 21 entries — 0 Implemented, 2 PartiallyImplemented,
2 Unsupported, 17 Unknown. Overall 60.2 %, HLE 75.0 % — unchanged.
CPU capability is not Xbox compatibility.

## Limitations / M44 recommendation

No retail boot, no verified Gen9 API evidence. M44 could add carry-aware
multi-word helpers at the guest level or obtain citable API evidence for
one concrete Xbox version — never invent semantics to raise percentages.
