# Milestone 47 — Xbox Memory Semantics & Virtual Memory Expansion

**Status:** priority investigations complete; no new API released; metric unchanged
**Verification date:** 2026-11-29

## 1. Git starting position (PHASE 0)

Branch `main`, HEAD `a451`… `fac426e` (M46). After `git fetch origin`,
`origin/main` = `fac426e`, no divergence. M46 was already pushed — no push
needed. Protected `Install.md` and `.vscode/settings.json` untouched.

## 2. `XMemMakeTag` (M47.1)

Class A: `ULONGLONG XMemMakeTag(UINT32)`, allowed characters `a-z A-Z 0-9 $`,
invalid → `*`, result in upper 24 bits of a `ULONGLONG`, Xbox One + Series.
The 24-bit packing is published only by third-party reverse-engineering
projects (two agreeing implementations with concrete vectors, two conflicting
stubs). `evidence-model.md` §4 forbids releasing third-party reverse
engineering (class C, "never a release"). **Stays Unknown/unregistered** — see
`docs/research/m47-xmem-maketag.md`.

## 3. `XMEM_BASIC_INFORMATION` (M47.2)

The struct page is NDA-gated; verified directly. Only `State`, `RegionSize`,
`TagFourCC`, `TagCode` and `XMemFlags` are publicly named. No types, order,
offsets, size, alignment, padding or version differences are public. Windows
`MEMORY_BASIC_INFORMATION` is explicitly not a substitute. **Not modelled** —
see `docs/research/m47-xmem-basic-information.md`.

## 4. `XMemVirtualQuery` (M47.3)

Class A ABI (`BOOL(HANDLE, PVOID, PXMEM_BASIC_INFORMATION)`, `ERROR_INVALID_PARAMETER`,
`GetLastError`, remote-process support), but the output structure is class D.
`GuestMemory` has no region-query seam; xHoly heap/flat regions must not be
reported as Xbox memory regions. **Unregistered/Unknown** — see
`docs/research/m47-xmem-virtual-query.md`.

## 5. Partial-API re-audit (M47.4)

`XMemAlloc`/`XMemFree` still block on NDA `XALLOC_ATTRIBUTES`; the newly public
`XALLOC_ALLOCATOR_IDS` only identifies one union member. The Win32 heap queries
still lack heap objects, commit estimates, names and `GetLastError` state.
All four remain **PartiallyImplemented** with truthful failure paths only.

## 6. Additional candidates (M47.5)

Full matrix in `docs/research/m47-memory-evidence-matrix.md`: `XMemSetOption`,
Win32 heap creation/naming/hooks, working-set statistics, preallocation,
physical pages, NDA-only write-watch/hysteresis/virtual-alloc/transfer APIs
and `XGMemoryLayout*` getters. None passed the release gate.

## 7. Tests (M47.7)

8 new tests in `tests/m47_memory_semantics_tests.rs`: unreleased APIs remain
Unknown without values, `XMemMakeTag` unregistered, failure-path shims never
modify guest buffers, wrong arity produces typed faults, raw attributes are
preserved, guest bounds/protections hold, resolver priorities and VM/Xbox
separation persist, and M33–M46 guest regressions pass. No existing test was
removed or weakened.

## 8. Progress (M47.8)

Unchanged: **HLE 85.0 %**, **overall 62.2 %**. `progress.json`,
`src/progress.rs` and the README progress block were not modified.

## 9. Known limitations

Only 2 of 24 registry entries are fully implemented. No retail boot, no Xbox
kernel ABI, no guest MMU/GPU, no GDK dependency. 95 % remains a long-term
goal — never at the cost of correctness.

## 10. M48 recommendation

Keep the honest boundary. Re-check only if Microsoft publishes the
`XMemMakeTag` character→bit mapping or the `XMEM_BASIC_INFORMATION` layout
in class-A/B form. Otherwise pursue an unrelated class-A/B scalar Xbox API
under an already registered module; do not reweight progress without a real
implementation.
