# Milestone 42 — Xbox Gen9 HLE Evidence & First API Implementation

**Status:** evidence gate evaluated; no API implemented; fallback completed
**Verification date:** 2026-11-28
**Evidence:** `docs/research/m42-api-evidence-matrix.md`,
`docs/milestone-42-guest-execution-fallback.md`, `cargo test --workspace`

## Phases

| Phase | Status | Result |
|---|---|---|
| M42.1 Git/architecture audit | Complete | `docs/milestone-42-architecture-audit.md` |
| M42.2 API evidence research | Complete | `docs/research/m42-api-evidence-matrix.md` |
| M42.3 Candidate evaluation | Complete | 5 candidates assessed |
| M42.4 Hard implementation gate | Complete | **0 candidates passed** |
| M42.5 First real Xbox API | Not applicable | no candidate qualified |
| M42.6 Guest execution fallback | Complete | SHL/SHR by imm, 1 and CL |
| M42.7 Synthetic end-to-end tests | Complete | 5 guest tests + 5 CPU tests |
| M42.8 Registry/trace/progress | Verified | no dishonest changes; schema intact |
| M42.9 Documentation | Complete | 5 new documents |
| M42.10 Regression/quality | Complete | M33–M41 suites green |
| M42.11 Git | Complete | local commit only |

## Candidate verdicts

| API | Class | Gate | Verdict |
|---|---|---|---|
| `XMemAlloc` / `XMemFree` | B shape / D attributes | Fail (#5, #6) | keep PartiallyImplemented |
| `GameInputCreate` | A factory / C–D vtable | Fail (#5, #6) | keep Unsupported |
| `XInputGetState` | B adjacent / D registered | Fail (#1, #2) | no implementation |
| `D3D12CreateDevice` | A PC / D Xbox | Fail (#1, #2, #5) | keep Unsupported |

No API was marked `Implemented`. This is the intended, honest outcome: a
deliberately unimplemented candidate is better than a false one.

## Fallback implemented

Intel-documented SHL/SHR (`C1 /4,/5`, `D1 /4,/5`, `D3 /4,/5`) with correct
count masking, CF/OF/SF/ZF semantics, zero-extension and structured faults.
See `docs/milestone-42-guest-execution-fallback.md`.

## Honest status

Xbox HLE: 7 modules / 21 entries — **0 Implemented, 2 PartiallyImplemented,
2 Unsupported, 17 Unknown**. Overall 60.2 %, HLE 75.0 % — unchanged.
Guest-ISA expansion is not Xbox compatibility.

## Limitations / M43 recommendation

Still no retail boot, no Xbox kernel ABI, no verified Gen9 API evidence.
M43 should either obtain citable public evidence for one concrete API or
continue with verifiable guest-execution gaps (e.g. ADC/SBB with carry-aware
flags or JRCXZ/LOOP) — never invent API semantics to raise percentages.
