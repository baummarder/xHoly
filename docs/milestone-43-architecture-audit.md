# M43.1 — Architecture Audit

**Status:** audit complete
**Verification date:** 2026-11-28

## Git

- Branch `main`, HEAD `456dcf1` (M42 shift instructions).
- `git fetch origin` succeeded; local branch 5 commits ahead of
  `origin/main`, no divergence. `Install.md` and `.vscode/settings.json`
  uncommitted and untouched. No push/reset/rebase.

## Code audited

- `src/core/cpu/x64.rs`: bounded x86-64 interpreter, REX-only prefix
  decode, width 4/8, `alu()` (CF/ZF/SF/OF), M42 `shift()`, `condition()`,
  `decode_target()`, `StepOutcome`/`Flow`, HLE CALL seams.
- `tests/guest_shift_tests.rs`: established pattern for synthetic guest
  entry-code patching (use `synthetic_pe_calling` so the DIR64 relocation
  directory is cleared).
- `src/core/pipeline/`: GuestSession, ABI, diagnostics, StopReason; no
  changes needed for pure ISA extensions.
- M33–M42 milestone docs: consistent honesty boundary (generic ISA
  expansion is not Xbox HLE compatibility).

## Findings applied

1. ADC/SBB were blocked only inside `alu()` (indices 2/3 returned None)
   plus missing carry-in/PF/AF constants.
2. No byte/word prefix path exists — 8/16-bit ADC/SBB would need a full
   width-model extension; left as explicit faults.
3. Group opcodes must mask REX.R from ModRM.reg (selector); fixed in the
   `83/81` arm.
4. PF/AF can be modelled once, enabling JP/JNP and correct ADC/SBB
   semantics via one shared helper.
5. `E0..E3` were unmapped; added with full-RCX semantics and no flags.

## Outcome

All new instructions live in the existing CPU layer; no second decoder,
ABI, memory system, dispatcher or trace-schema change. Xbox registry and
progress percentages remain untouched.
