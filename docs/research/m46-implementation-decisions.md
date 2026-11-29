# M46 — Implementation Decisions

**Verification date:** 2026-11-29

## Decision 1: two documented failure-path queries, both Partial

`XMemGetWin32HeapStatistics` and `XMemGetWin32HeapName` have class-A public
`docs.xbox.com` signatures with explicit FALSE results when data cannot be
provided (`"Returns TRUE if the WIN32_HEAP_STATISTICS structure could be
populated; otherwise, FALSE"`; `"If the function fails, the return value is
FALSE"`). xHoly has no Xbox Win32 heap objects, so FALSE with no guest-buffer
writes is the truthful, deterministic answer.

Both shims validate only their declared arity (2 and 4) and reject anything
else with a typed `HleFault::InvalidArgument`. They never write statistics,
names, lengths or error codes. Because the documented success paths are not
implemented, both entries are **`PartiallyImplemented`**, not Implemented.

## Decision 2: no new Xbox heap abstraction

`GuestHeap`, `GuestSpace` and `Memory` already separate guest addresses from
host buffers and validate every range, protection and lifecycle transition.
`AllocationInfo` is explicitly xHoly-owned diagnostic metadata. A new
`XboxHeapObject` would imply an Xbox title heap that does not exist in xHoly
and would create a second, unevidenced model. Not implemented — see
`m46-memory-hle-audit.md` §4.

## Decision 3: no upgrade of XMemAlloc / XMemFree

`XALLOC_ATTRIBUTES` remains NDA; the raw attribute word is still recorded
verbatim and decoded to zero bits. No bit position, alignment guarantee or
failure convention was invented. Both stay Partial.

## Decision 4: reject the remaining candidates

- `XMemMakeTag` — packing algorithm unpublished; guessing bits is forbidden.
- `XMemVirtualQuery` / `XMemGetWorkingSetStatistics` — NDA result structures.
- Physical-page family — no guest MMU/PFN state; allocating function NDA.
- `XMemAllocDefault` / `XMemFreeDefault` — hook semantics and attributes D.
- `XInputGetState` — header wrapper, no evidenced PE DLL export.
- GameInput / D3D12-XS / XAM / XG — missing IIDs, exports or signatures.

## Decision 5: metric unchanged

Only fully implemented, class-A/B, guest-integrated APIs earn a Verified task.
The two M46 additions are partial, so `progress.json` was **not** modified:
HLE stays 85.0 %, overall 62.2 %, README block stays byte-identical. No
weight was shifted, no research or VM service was credited.

## Decision 6: architecture reuse

One registry (`xmem.dll` already registered — no new import identity), one
resolver, one dispatcher, existing Microsoft-x64 argument reads (arity 2 →
RCX/RDX, arity 4 → RCX/RDX/R8/R9), existing `HleValue`/`HleFault` types and
the existing `GuestHeap` seam. No parallel dispatch path and no VM service
entered the Xbox rating.

## Verification

12 new tests in `tests/m46_memory_hle_tests.rs`: evidence/state, arity faults,
valid-shape FALSE, two guest-IAT calls (including four-register ABI), title
heap absence, tools memory regression, guest allocation lifecycle without
host pointers, invalid guest ranges, resolver priorities, VM/Xbox separation
and M33–M45 regressions. Full workspace test suite green.
