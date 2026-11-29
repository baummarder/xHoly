# M45 — Implementation Decisions

**Status:** decision record
**Verification date:** 2026-11-29

## Decision 1: implement `xmem.dll!XMemGetTitleHeap`

Public class-A evidence (`docs.xbox.com/reference/system/xmem/functions/xmemgettitleheap`)
defines an argument-free `PVOID` query. Microsoft states it returns the
pointer to the title heap previously allocated from the title partition, or
`NULL` when the title has no title heap, on Xbox One family and Xbox Series
consoles.

xHoly has no Xbox title partition and no `HeapAlloc`-backed title heap. Its
`GuestHeap` is explicitly xHoly-owned bookkeeping at a synthetic guest
address and is deliberately **not** presented as an Xbox title heap — doing
so would conflate the VM service layer with an Xbox API. Therefore `NULL`
(`HleValue::Null`, guest `RAX = 0`) is the truthful deterministic result.

The shim `xmem_get_title_heap` rejects any argument with a typed
`HleFault::InvalidArgument`, touches no guest memory, exposes no host
pointer and invents no heap identity. Registered with arity 0 in both
`with_foundation()` and `with_xh_vm()` — same registry, resolver, dispatcher
and Microsoft-x64 ABI as every other API.

## Decision 2: add a new registry entry rather than upgrade an existing one

All 16 pre-existing Unknown entries failed the release gate (see
`m45-evidence-matrix.md` §4). M45.1 explicitly permits adding newly
documented APIs with justification. `XMemGetTitleHeap` was added to the
already registered `xmem.dll` module (22 entries total); no new module or
PE-import identity was invented. Module state stays `PartiallyImplemented`,
which is correct for the module as a whole.

## Decision 3: do not implement `XMemMakeTag`

The signature is public, but the 24-bit character packing order, the
canonicalisation of invalid characters and the documented "read back"
behaviour are not published. Encoding them would be guessing a bit layout —
prohibited by ADR 0001.

## Decision 4: do not implement `XMemGetWorkingSetStatistics`

The signature became publicly visible, but `XMEM_WORKING_SET_STATISTICS` and
the numeric flag encodings are not. Moreover xHoly has no Xbox working-set
statistics to report; always returning FALSE would be a failure stub, not an
honest semantic result. Stays Unknown.

## Decision 5: keep all other blockers unchanged

`XMemAlloc`/`XMemFree` stay Partial (`XALLOC_ATTRIBUTES` is NDA). XAM stays
Unknown (Xbox 360 ordinals only). `GameInputCreate` and `D3D12CreateDevice`
stay Unsupported (no IIDs/vtable slots or verified exports). `XInputGetState`
stays research-only (class-A ABI but header-inline wrapper, no evidenced PE
DLL export, no host input device). XG and d3d12_xs exports stay Unknown.

## Decision 6: transparent metric update

A new Verified task `hle-title-heap-query` (weight 10) represents the
genuinely implemented API. 5 weight was taken from each of two partial HLE
tasks, matching the M44 pattern, so category weights still total 100 and no
verified infrastructure task was revalued. HLE: 80.0 → **85.0 %**; overall:
61.2 → **62.2 %**. Dates were unchanged (2026-11-29). The README block was
regenerated from `src/progress.rs` and verified byte-for-byte.

## Verification

`tests/guest_xbox_api_tests.rs` now has 9 tests, including class-A
evidence/state checks, arity-0 dispatch with bad-argument rejection, a guest
IAT call that clobbers RCX/RDX (proving no argument reads), structured
dispatch records, `RAX = 0`, resolver priorities, the 2/2/2/16 tally and
VM/Xbox separation. M33–M44 regressions remain intact.
