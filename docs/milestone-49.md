# Milestone 49 — Synthetic Guest Runtime, CPU Expansion & HLE Discovery

**Verification date:** 2026-11-29
**Baseline commit:** `f5cc41e` (M48)

## 1. Git

`HEAD == origin/main == f5cc41e`, no new remote commits since M48, protected
`Install.md` and `.vscode/settings.json` untouched. M49 is local only; no push.

## 2. Baseline audit

`docs/milestone-49-baseline-audit.md` verifies the M48 commits and identifies
seven overstated or incorrect claims — most importantly a wrong CWDE
implementation in `98`, which M49 corrects.

## 3. Synthetic guest runtime

`docs/milestone-49-guest-runtime.md`: a reusable three-import PE32+ fixture
executes allocate → write → read → compare → query → free → defined exit.
`tests/synthetic_guest_runtime_tests.rs` provides a reusable harness and
seven tests, including failure exits, HLE failure and step-limit cases.

## 4. CPU

`docs/milestone-49-cpu-expansion.md`: added `MOVSXD`, accumulator `TEST`
(`A9`) and `BSWAP`; corrected CWDE to sign-extend AX; left `A8` explicitly
unsupported. x64 unit tests 42 → **45**.

## 5. HLE

`docs/milestone-49-hle-research.md`: all 16 Unknown entries re-audited, no new
public class-A/B API under a registered module. Registry unchanged.

## 6. Memory safety

`docs/milestone-49-memory-safety.md`: GuestHeap already detects use-after-free,
double-free, bounds and protection violations; no new speculative model added.

## 7. Trace / GUI bridge

`--guest-lifecycle` runs the synthetic program; `--lifecycle-trace-out`
exports a versioned trace the GUI can open. GUI Launch still uses the legacy
AArch64 scaffold — documented, not faked.

## 8. Metrics

| Metric | Before | After |
|---|---:|---:|
| Registry entries / states | 24 / (2,4,2,16) | 24 / (2,4,2,16) |
| HLE completion | 85.0 % | 85.0 % |
| Overall completion | 62.2 % | 62.2 % |
| x64 unit tests | 42 | 45 |
| Synthetic lifecycle tests | 0 | 7 + 1 CLI |

CPU and test coverage improved; Xbox HLE and progress values did not change.

## 9. Quality

All four required checks pass; no test removed or weakened.

## 10. M50 recommendation

Extend the harness with additional synthetic programs (stack arguments,
COM calls, negative lifecycle paths) and pursue class-A/B evidence for a new
scalar Xbox API; keep the evidence gate and progress formula intact.
