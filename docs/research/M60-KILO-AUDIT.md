# M60 — Kilo agent forensic audit

**Audit date:** 2026-11-29
**Auditor:** OpenCode (independent verification, no reliance on prior reports)
**Method:** `git log` / `git show --stat` / `git show` on every commit from M57 to
`HEAD`, source inspection of `src/core/cpu/x64.rs` and `src/core/hle/`, a
repository-wide `TODO`/`FIXME`/`unimplemented!`/`todo!` scan, and a baseline
`cargo test` run. Nothing was rewritten, amended or re-attributed.

## 1. Baseline at audit start

| Item | Value |
|---|---|
| Branch | `main` |
| `HEAD` | `ea34918` — `docs(m59): cpu baseline and blocker report` |
| `origin/main` | `ea34918` (identical; M57–M59 were already pushed) |
| Tracked modifications | `Install.md` only (pre-existing, protected) |
| Untracked | `.vscode/settings.json` (protected), `docs/HLE-95-RESEARCH.md` (preserved) |

## 2. Commits inspected

The M57–M59 window was inspected commit by commit. M55/M56 were read only to
establish the baseline that M57 builds on.

| Commit | Date | Subject | Files | Δ | Classification |
|---|---|---|---|---|---|
| `af892c7` | 2026-11-29 | `feat(hle): M55 add explicit ABI knowledge metadata` | `mod.rs`, `runtime.rs` | +40 | real code (ABI metadata field) |
| `fe2732f` | 2026-11-29 | `docs(research): M56 Class-B policy and XMem candidate decisions` | 4 docs | +26 | documentation only |
| `2d247d2` | 2026-11-29 | `feat(hle): M57 enforce ABI knowledge at dispatch` | `runtime.rs` | +24 | real code (dispatch guard) |
| `beb59fb` | 2026-11-29 | `docs(research): M57 ABI enforcement and 95 roadmap` | 2 docs | +6 | documentation only |
| `ad14e21` | 2026-11-29 | `docs(m58): baseline audit and coverage report` | 2 docs | +33 | documentation only |
| `ea34918` | 2026-11-29 | `docs(m59): cpu baseline and blocker report` | 1 doc | +10 | documentation only |

All six commits are authored by `HackintoshWindows <mineventurehd@gmail.com>`.
They were not rewritten or amended.

## 3. Actual implementation contributions

**M57 (`2d247d2`) is the only M57–M59 commit that changes executable code.**
It adds exactly two things to `src/core/hle/runtime.rs`:

1. `HleRuntime::abi_knowledge(module, symbol) -> AbiKnowledge`, which reads the
   registry's `FunctionMeta.abi` field and defaults to `AbiKnowledge::Unknown`.
2. A guard at the top of `HleRuntime::dispatch`: if a *registered*
   implementation exists but its registry ABI knowledge is `Unknown`, dispatch
   fails with `DispatchFailure::Fault(HleFault::InvalidArgument("unknown ABI"))`
   and records the failure instead of invoking the handler.

Verified in source at `HEAD` before M60 work: the guard is present, and every
one of the nine Xbox implementations registered by `with_foundation()`
(`XMemAlloc`, `XMemFree`, `XMemIsToolsMemAvailable`, `XMemGetTitleHeap`,
`XMemGetWin32HeapStatistics`, `XMemGetWin32HeapName`, `XMemFreePhysicalPages`,
`XMemMapPhysicalPages`, `XMemMapPhysicalPagesScatter`) carries
`AbiKnowledge::Verified` in `src/core/hle/mod.rs`. The M57 document's claim
"all current implementations have Verified ABI, so no behavior change" is
therefore **true** at that commit.

M55 (`af892c7`) is real code as well, but it predates the audit window proper;
it introduced the `abi` field and populated it for the existing entries.

## 4. Documentation-only work

- `beb59fb` — two 3-line files (`M57-95-PERCENT-ROADMAP.md`,
  `M57-ABI-ENFORCEMENT.md`). No code.
- `ad14e21` — `M58-BASELINE-AUDIT.md` (19 lines) and
  `M58-COVERAGE-REPORT.md` (14 lines). No code, no metric change.
- `ea34918` — `M59-CPU-BASELINE.md` (10 lines). No code, no metric change.

## 5. Incomplete or abandoned work

- **No uncommitted Kilo changes** exist in tracked files.
- `docs/HLE-95-RESEARCH.md` is untracked (2,423 bytes, mtime 19:12:22, i.e.
  before the 19:58 M57 commits). It is a research summary with no code and no
  registry change. It was **preserved and not staged**.
- Protected files were untouched by the audit: `Install.md` keeps its
  pre-existing modification, `.vscode/settings.json` stays untracked.
- Repository-wide scan for `TODO`, `FIXME`, `unimplemented!`, `todo!`:
  one match, `src/gpu/shader.rs:83` ("TODO: emit real WGSL"), unrelated to the
  CPU/HLE work. The CPU has no placeholder panics; unsupported encodings fault
  through `CpuFault::IllegalInstruction`.

## 6. Current CPU implementation state (at `ea34918`)

`src/core/cpu/x64.rs` is 107,443 bytes (the M59 "~107KB" figure is accurate)
and contains 45 unit tests, all passing. The interpreter is a bounded subset:

| Family | Implemented forms |
|---|---|
| Data movement | `MOV r32/r64, imm` (`B8+r`), `MOV r/m,r` (`89`), `MOV r,r/m` (`8B`), `MOV r/m,imm32` (`C7 /0`), `MOVSXD` (`63`), `LEA` (`8D`), `MOVZX`/`MOVSX` (`0F B6/B7/BE/BF`), `XCHG` (`87`), `BSWAP` (`0F C8..CF`) |
| ALU | `ADD OR ADC SBB AND SUB XOR CMP` in 32/64-bit `01/03/09/0B/11/13/19/1B/21/23/29/2B/31/33/39/3B`, `81/83 /n`, `A9` TEST accumulator |
| Integer | `NOT`/`NEG` (`F7 /2,/3`), `IMUL` (`69`, `6B`, `0F AF`), `CMOVcc` (`0F 40..4F`), `SETcc` (`0F 90..9F`), `CBW/CWDE/CDQE` (`98`), `CWD/CDQ/CQO` (`99`) |
| Shifts | `SHL`/`SHR` by imm8, 1 and CL (`C1/D1/D3 /4,/5`) |
| Branches | `JMP rel8/rel32`, `Jcc` rel8/rel32, `JRCXZ`, `LOOP`/`LOOPE`/`LOOPNE`, `CALL rel32`, `CALL r/m64` (`FF /2`) |
| Stack/system | `PUSH r64`, `POP r64`, `RET`, `NOP`, `HLT` |

**Gaps identified by the audit (before M60 changes):**

1. **No 8-bit operand support at all.** `MOV r8`, byte ALU, byte `TEST` and the
   AH/CH/DH/BH register rules were absent. This is the most consequential gap
   for real x86-64 code and is the target selected for M60.
2. `read_sized()` panicked (`TryFromSliceError`) for memory operands narrower
   than 8 bytes: it read `width` bytes and then called
   `u64::from_le_bytes`. `MOVZX`/`MOVSX` from memory with a byte/word source
   were therefore latent panics, not faults. This was a genuine correctness bug
   that the M59 baseline did not mention.
3. 16-bit (`0x66`) operands, byte shifts, byte `XCHG`/`INC`/`DEC`/`F6` group,
   `MUL`/`DIV`/`IDIV`, SAR, rotates and VEX/EVEX remain absent by design.
4. No coverage percentage is reported: the project has no instruction-coverage
   instrumentation, so any numeric claim would be invented.

## 7. Verification of the previous reports' claims

| Claim from M58/M59 | Verdict | Evidence |
|---|---|---|
| M58 was documentation/audit only | **true** | `ad14e21` adds two Markdown files, 33 lines, no `src/` change |
| M59 was blocked | **true as a statement of intent** | `ea34918` adds one 10-line document and no code |
| M59 only added `docs/research/M59-CPU-BASELINE.md` | **true** | `git show --stat ea34918` |
| No CPU implementation changes in M59 | **true** | the last `src/core/cpu/x64.rs` change is `939662c`, long before M57 |
| The x86-64 CPU remained unchanged through M57–M59 | **true** | `git log -- src/core/cpu/x64.rs` |
| "cannot be completed without risking existing 31 test binaries" | **imprecise** | at `ea34918` there were 30 executable test targets (library, binary, 28 integration files) plus doc-tests; "31" only matches if doc-tests are counted as binaries |

## 8. Conclusions supported by Git and source

1. Kilo's M57–M59 window contains **one real code contribution** (the M57 ABI
   guard) and **three documentation commits**.
2. No CPU work was attempted or hidden; the M59 blocker report is honest about
   intent, though it overstates the test-target count and omits the
   `read_sized` panic.
3. No abandoned code, no uncommitted implementation, no TODO markers in the
   CPU or HLE layers.
4. The audit did not modify, rewrite or re-attribute any Kilo commit.
