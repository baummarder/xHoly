# M49 — M48 Baseline Audit

**Verification date:** 2026-11-29
**Scope:** commits `ba503a3`, `e55e32d`, `f5cc41e`

## 1. Verified M48 changes

- `NOT`, `NEG`, `IMUL` (2/3-operand), `CMOVcc`, `XCHG`, `98`, `99`, `6B/69`,
  `0F AF`, `0F 40..4F`, `F7 /2,/3` are genuinely decoded and executed in
  `src/core/cpu/x64.rs`; 42 x64 unit tests existed at M48.
- `--trace-file-out` writes a versioned `xholy-trace` v2 file from the same
  `ExecutionReport` as the CLI output; `--json` remains a bare report.
- GUI PERFORMANCE gauges show `n/a` for unmeasured CPU/GPU/memory values.
- Registry: 7 modules / 24 entries, states 2/4/2/16; derived HLE 85.0 %,
  overall 62.2 %; `progress.json` unchanged in M48.

## 2. Findings corrected in M49

1. **CWDE (`98` without REX.W) sign-extended AL instead of AX.** M48's test
   enshrined `mov eax,0x80; 98 → 0xFFFFFF80`; the architectural result is
   `0x00000080`. M49 fixes the implementation to sign-extend AX and adds
   cases for AX bit 15 set and CDQE.
2. **`A9` was initially implemented with a ModRM byte**, but `TEST EAX/RAX,imm32`
   is accumulator-implied. M49 uses the accumulator directly and leaves the
   byte form `A8` unsupported (no byte-width ALU exists).
3. One stale `"parity flag is not modelled"` message remained in the short
   Jcc path; replaced with an accurate condition-code message.
4. `mnemonic_for()` had no labels for M48/M49 opcodes; schema-v2 step
   mnemonics render `?` for them. Documented as a trace-display limitation.
5. `docs/milestone-48-architecture-audit.md` said nine `DiagnosticEvent`
   variants; the enum has eight.
6. M48 docs called schema v2 and GUI import "M48 work"; both predate M48.
   M48 added only the CLI producer.
7. "Full flag tests" for M48 instructions was overstated (no `69`, CQO,
   memory-operand or 64-bit IMUL/CMOV/XCHG coverage). M49 adds selected
   cases but does not claim completeness.

## 3. Still true

Registry and progress values, GUI gauge honesty, `--json` shape and
CLI→GUI trace import are correct as documented. Protected files were not
touched by M48 commits.
