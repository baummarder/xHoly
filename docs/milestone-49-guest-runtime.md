# M49 — Synthetic Guest Runtime

**Verification date:** 2026-11-29

## 1. Reusable fixture

`pe64::synthetic_lifecycle_guest()` builds a PE32+ image with three
`xmem.dll` import descriptors:

| IAT RVA | Symbol | Arity |
|---|---|---:|
| `0x1600` | `XMemAlloc` | 2 |
| `0x1610` | `XMemFree` | 2 |
| `0x1620` | `XMemIsToolsMemAvailable` | 0 |

`SYNTHETIC_LIFECYCLE_CODE` is a documented byte sequence at RVA `0x1000`
with computed RIP-relative call displacements and two explicit branch
targets. `SYNTHETIC_LIFECYCLE_SUCCESS = 0x4D39`; failure writes `RAX = 0`.

## 2. Program flow

1. `mov ecx,64`, `xor edx,edx` → `XMemAlloc` → guest pointer in RAX.
2. Save pointer in RBX; write marker `0x22` through the guest pointer.
3. Read it back, compare with `0x22`; a mismatch takes the failure branch.
4. Call `XMemIsToolsMemAvailable`; `test rax,rax` requires FALSE (0).
5. Move the saved pointer into RCX, zero attributes, call `XMemFree`.
6. Write success marker to EAX and `ret` onto the entry sentinel.

Every step uses the existing loader, `GuestSpace`, x64 CPU, Microsoft x64
ABI, resolver and dispatcher. No second emulator path.

## 3. Harness

`tests/synthetic_guest_runtime_tests.rs` defines a reusable `GuestRun`
harness with `returned()`, `rax()` and `dispatch_pairs()` assertions. Seven
tests verify: three resolved imports with correct per-symbol states, ordered
three-call dispatch, valid guest pointer with fallback alignment and
truthful query result, versioned trace re-import, a failed comparison taking
the defined failure exit, a failed allocation becoming `HleFailure`, and
step-budget exhaustion not being reported as success.

## 4. CLI and GUI bridge

`trace::run_synthetic_lifecycle_trace(max_steps)` runs the same program
without file access. CLI `--guest-lifecycle` prints its report; with
`--lifecycle-trace-out <PATH>` it writes a versioned `xholy-trace` v2 file
that the GUI trace viewer can open. A CLI integration test verifies the
exported file is importable and contains three dispatches.

## 5. Exit semantics

No new `StopReason` variants were needed: `Returned` = successful entry
return; `Fault` = GuestFault/InvalidInstruction; `HleFailure` = failed
implementation; `StepsExhausted` = execution limit. A guest that merely
stops is not treated as successful — the test asserts the `0x4D39` marker.
