# Milestone 45 — Verified Xbox HLE Expansion II

**Status:** second fully verified Xbox API implemented; HLE 85.0 %
**Verification date:** 2026-11-29
**Evidence:** `tests/guest_xbox_api_tests.rs` (9 tests), `cargo test --workspace`

## 1. Git starting position (PHASE 0)

- `git status`: only `Install.md` modified and `.vscode/` untracked, both
  protected and untouched.
- Branch `main`, HEAD `0e368b9` (M44), `origin/main` = `0e368b9` after
  `git fetch origin`.
- M44 was already pushed by the user; no divergence and no push was needed.
- No force-push, reset, rebase or history rewrite was performed.

## 2. Inventory audit (M45.1)

7 Xbox modules / 21 entries: 1 Implemented, 2 PartiallyImplemented,
2 Unsupported, 16 Unknown; HLE 80.0 %. All 16 Unknown entries were reviewed
individually. None satisfied the class-A/B + complete-semantics + no-NDA
gate, so no existing entry could be honestly upgraded (see
`docs/research/m45-evidence-matrix.md` §4).

## 3. Implemented API (M45.4)

`xmem.dll!XMemGetTitleHeap` — public Microsoft documentation
(`docs.xbox.com/reference/system/xmem/functions/xmemgettitleheap`, class A,
Xbox One family + Series) defines:

```cpp
PVOID XMemGetTitleHeap();
```

It returns the title heap pointer, or `NULL` if no title heap was allocated
from the title partition. xHoly has no Xbox title partition and no
`HeapAlloc`-backed title heap; its `GuestHeap` is xHoly-owned infrastructure
and is deliberately not presented as an Xbox title heap. `NULL` is therefore
the truthful result. Extra arguments raise a typed `HleFault::InvalidArgument`.

Registry: new 22nd entry, **Implemented**. Registered with arity 0 in
`with_foundation()` and `with_xh_vm()` — one registry, one resolver, one
dispatcher, the existing Microsoft-x64 ABI and the existing guest-memory
architecture.

## 4. Rejected candidates (M45.3)

- `XMemMakeTag` — 24-bit character packing is not published.
- `XMemGetWorkingSetStatistics` — result struct and flag encodings are not
  public; xHoly has no statistics to report.
- `XMemGetAllocationHysteresis`, `XMemGetWin32HeapName`,
  `XMemPreallocateFreeSpace` — NDA signature/constants or missing Xbox
  heap handle state.
- `XMemAlloc`/`XMemFree` — `XALLOC_ATTRIBUTES` remains NDA (stay Partial).
- XAM, XG, d3d12_xs, GameInput, `XInputGetState` — see evidence matrix.

## 5. Tests (M45.5)

9 tests in `tests/guest_xbox_api_tests.rs`: class-A state/evidence for both
APIs, zero-argument dispatch with bad-arity faults, guest IAT calls with
structured `HleDispatch` records and `RAX = 0`, a clobbered RCX/RDX case
proving arity-0 ABI behaviour, resolver priorities, the 2/2/2/16 tally,
VM/Xbox separation and M33–M44 regressions. All count assertions were
updated consistently (21 → 22 entries); no test was removed or weakened.

## 6. Progress (derived)

New Verified task `hle-title-heap-query` (weight 10), funded by 5 weight
each from `hle-xmem` and `hle-syscalls`. HLE: **80.0 % → 85.0 %**; overall:
**61.2 % → 62.2 %**. Derived by `src/progress.rs`; README block regenerated
byte-for-byte. No research, documentation, CPU work or VM service affected
the percentage. This is roadmap coverage, **not** game compatibility.

## 7. Known limitations

2 of 22 Xbox entries are fully implemented. No retail boot, no Xbox kernel
ABI, no guest GPU device, no GDK dependency and no copied vendor code.

## 8. M46 recommendation

Continue with class-A/B, argument-free or scalar-only queries under already
registered modules. Do not reweight progress without a genuinely
implemented and tested API, and do not invent struct layouts or DLL export
identities to raise a percentage.
