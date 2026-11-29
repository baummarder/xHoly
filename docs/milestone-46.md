# Milestone 46 — Xbox Memory HLE & 95 % Roadmap

**Status:** memory HLE fully audited; two documented failure-path APIs added;
95 % assessed as not honestly reachable with current evidence
**Verification date:** 2026-11-29

## 1. Git starting position (PHASE 0)

`git status`: only protected `Install.md` (modified) and `.vscode/` (untracked).
Branch `main`, HEAD `a451d1b` (M45); after `git fetch origin`,
`origin/main` = `a451d1b`, no divergence. M45 was already pushed — no push
was needed. No force-push, reset or rebase; protected files untouched.

## 2. Memory-HLE audit (M46.1/M46.2)

Complete matrix of all 15 `xmem.dll` entries and all non-registered
candidates: `docs/research/m46-memory-hle-audit.md`. Four layers were
separated: xHoly `GuestHeap`, absent Xbox title heap, Xbox guest address
space (`Memory` + `GuestSpace`), and host backing buffers. No host pointer
reaches the guest; all guest addresses are range- and protection-checked.
A new Xbox-heap abstraction was evaluated and rejected as speculative.

## 3. New APIs (M46.4)

- `xmem.dll!XMemGetWin32HeapStatistics` — public
  `BOOL(HANDLE, PWIN32_HEAP_STATISTICS)` and fully public
  `WIN32_HEAP_STATISTICS` layout. xHoly has no Win32 heaps → documented FALSE,
  no buffer writes.
- `xmem.dll!XMemGetWin32HeapName` — public
  `BOOL(HANDLE, PSTR, SIZE_T, PSIZE_T)` → documented FALSE, no buffer writes.

Both are `PartiallyImplemented` because their success paths require real
Xbox Win32 heap state. Registered with arity 2 and 4 in `with_foundation()`
and `with_xh_vm()`; one registry, one resolver, one dispatcher, existing
Microsoft-x64 ABI and `GuestHeap` seam.

The M44/M45 APIs (`XMemIsToolsMemAvailable`, `XMemGetTitleHeap`) were
regression-tested and still return FALSE / NULL through real guest IAT calls.

## 4. Evidence (M46.3)

`docs.xbox.com` public console pages, index
`/_llms/en/apis/gdk-apis/system-api-reference.txt`, plus the public struct
page for `WIN32_HEAP_STATISTICS`. Gated pages return the NDA authorization
response; three older repository claims about unpublished physical-page
signatures were corrected in `docs/research/m46-memory-api-evidence.md`.

## 5. Tests (M46.6)

12 new tests in `tests/m46_memory_hle_tests.rs`, including two real guest-IAT
calls (arity 2 and arity 4 with RCX/RDX/R8/R9 set), wrong-arity faults,
title-heap absence vs the xHoly heap base, allocation lifecycle, invalid
guest ranges, resolver priorities, VM/Xbox separation and M33–M45 regressions.
Registry now 7 modules / 24 entries / (2, 4, 2, 16). All hard-coded counts
were updated; no test was removed or weakened.

## 6. Roadmap (M46.7)

`docs/research/m46-95-percent-roadmap.md` derives the metric arithmetically
and lists every candidate with evidence, status, effort, dependencies, target
milestone and expected progress. Conclusion: **95 % is not honestly reachable
with today's public evidence**; no new class-A/B fully implementable API is
currently identified. Conditional paths to 90 % / 95 % are documented and
explicitly require two real new implementations first.

## 7. Progress (M46.8)

Unchanged: HLE **85.0 %**, overall **62.2 %**. `progress.json` was not
modified; README progress block remains byte-identical. Research, partial
shims and VM services earned no credit.

## 8. Known limitations

Only 2 of 24 entries are fully implemented. No retail boot, no Xbox kernel
ABI, no guest MMU/GPU, no GDK dependency. The percentage is roadmap coverage,
not game compatibility.

## 9. Next milestone

M47: pursue public evidence for `XMemMakeTag` packing and
`XMEM_BASIC_INFORMATION`; do not change states or weights without a fully
implemented, guest-integrated API.
