# M46 — Memory HLE Audit

**Status:** complete audit
**Verification date:** 2026-11-29
**Authority:** `src/core/hle/mod.rs::with_known_entries()`, `src/core/hle/xmem.rs`,
`src/core/hle/runtime.rs`, `src/core/pipeline/mod.rs`, `src/core/memory.rs`

## 1. Registry inventory: `xmem.dll` (15 entries after M46)

| # | Symbol | Signature / Xbox assignment | Parameters / return / errors | Required structures | Class | State | Implementable |
|---:|---|---|---|---|---|---|---|
| 1 | `XMemAlloc` | `PVOID(SIZE_T, ULONGLONG)` callback shape | size + opaque attributes; PVOID/NULL; guest faults on invalid size/address | `XALLOC_ATTRIBUTES` NDA | B/D | Partial | No without NDA layout |
| 2 | `XMemFree` | `VOID(PVOID, ULONGLONG)` callback shape | exact allocation base + attributes; VOID; typed faults | `XALLOC_ATTRIBUTES` NDA | B/D | Partial | No |
| 3 | `XMemAllocDefault` | callback shape public | hook state/attributes unpublished | hooks + attributes NDA | B/D | Unknown | No |
| 4 | `XMemFreeDefault` | `VOID(PVOID, ULONGLONG)` public | address from default allocator; attributes opaque | hooks + attributes NDA | B/D | Unknown | No |
| 5 | `XMemVirtualAlloc` | **no published signature** | VirtualAlloc-like + `XMemFlags` (values unpublished) | flags NDA | B/D | Unknown | No — inventing flags violates ADR 0001 |
| 6 | `XMemAllocatePhysicalPages` | NDA page; usage snippet only | flags/page count/array unknown | page constants NDA | D | Unknown | No (no guest MMU) |
| 7 | `XMemFreePhysicalPages` | `BOOL(ULONG_PTR, PULONG_PTR)` public | page count + PFN array; BOOL + partial-count on failure | real physical pages | A/D | Unknown | No |
| 8 | `XMemMapPhysicalPages` | `PVOID(PVOID, ULONG_PTR, PULONG_PTR)` public | reservation + PFNs; PVOID/NULL | reservations + MMU | A/D | Unknown | No |
| 9 | `XMemMapPhysicalPagesScatter` | `BOOL(PVOID*, ULONG_PTR, PULONG_PTR)` public | parallel arrays; BOOL | reservations + MMU | A/D | Unknown | No |
| 10 | `XMemTransferMemory` | NDA page | no public ABI | transfer handles NDA | D | Unknown | No |
| 11 | `XMemGetWorkingSetStatistics` | `BOOL(DWORD, PXMEM_WORKING_SET_STATISTICS)` public | flags + out struct; BOOL/GetLastError | struct layout + flag values NDA | A/D | Unknown | No |
| 12 | `XMemIsToolsMemAvailable` | `BOOL()` public | none; TRUE only in profiling mode | none | **A** | **Implemented** | Done (M44) |
| 13 | `XMemGetTitleHeap` | `PVOID()` public | none; pointer or NULL if no title heap | none | **A** | **Implemented** | Done (M45) |
| 14 | `XMemGetWin32HeapStatistics` | `BOOL(HANDLE, PWIN32_HEAP_STATISTICS)` public | heap handle + out struct; `TRUE` if populated, else `FALSE` | `WIN32_HEAP_STATISTICS` **public** | A/A host D | **Partial (M46)** | Failure path only |
| 15 | `XMemGetWin32HeapName` | `BOOL(HANDLE, PSTR, SIZE_T, PSIZE_T)` public | handle, buffer, size, optional length; BOOL/GetLastError | none | A/D host | **Partial (M46)** | Failure path only |

Non-registered candidates (not counted): `XMemMakeTag`, `XMemVirtualQuery`,
`XMemGetAllocationHysteresis`, `XMemPreallocateFreeSpace`, `XMemSetOption`,
`XMemCreateWin32Heap`, `XMemSetWin32HeapName`, `XMemSetWin32HeapTrackingHooks`.

## 2. Why the two implemented queries are truthful

- `XMemIsToolsMemAvailable`: no arguments, `FALSE` because xHoly has no
  profiling mode. Arity 0 → no RCX/RDX reads, no guest memory access.
- `XMemGetTitleHeap`: no arguments, `NULL` because xHoly has no Xbox title
  partition. The `GuestHeap` is xHoly-owned bookkeeping and is deliberately
  not presented as a title heap; no host pointer ever reaches the guest.

Both are documented return values of the real Xbox APIs, not failure stubs.

## 3. Four separated memory layers

| Layer | Type / constants | Rules |
|---|---|---|
| xHoly `GuestHeap` | `src/core/hle/xmem.rs`; `XMEM_HEAP_BASE = 0x0200_4000_0000`, `XMEM_HEAP_SIZE = 8 GiB`, `DEFAULT_ALIGNMENT = 16`, `RESIDENT_LIMIT = 1 GiB` | Bump cursor, per-allocation host buffer, raw attributes never decoded; 16 B and 1 GiB are xHoly policy, not Xbox facts |
| Xbox title heap | **absent** | `XMemGetTitleHeap` returns NULL; no fabricated guest pointer |
| Xbox guest address space | `src/core/memory.rs`; `regions::TITLE = 0x0200_0000_0000`, 1 GiB resident window, 16 GiB index range; `GuestSpace` routes flat vs heap | All addresses are guest VA; bounds and protections enforced; no host address in this façade |
| Host memory | `Vec<u8>` backing buffers inside `GuestHeap` and `Memory` | Never returned to the guest; only `HleValue::Unsigned(guest_addr)` crosses the boundary |

Validation paths: `alloc` (zero size, power-of-two alignment, checked
overflow, region + resident caps), `entry_containing`, `query` (active only),
`validate_range` (zero length, overflow, crossing, freed), `read`/`write`
(protection + backing lookup), `free` (exact base; double-free detection),
`set_protection`, COM cell bounds (`com.rs`), `GuestMemory` trait returns
`None`/`false` for every invalid case.

## 4. Is a new "Xbox heap object" abstraction needed?

**No.** It would be speculative. The two implemented APIs deliberately touch
no heap at all; the partial shims use the existing, tested `GuestMemory` /
typed-`HleFault` seam. The single missing piece is the NDA `XALLOC_ATTRIBUTES`
layout, which no new internal type can supply. An `XboxHeapObject` would
claim a title heap xHoly does not have and would create a second, unevidenced
model beside `GuestHeap`/`GuestSpace`. Revisit only if class-A/B evidence for
a concrete heap API with real guest-visible state appears.

## 5. Test coverage

Nine `GuestHeap` unit tests (alignment, raw attributes, zero/bad alignment,
region/resident limits, lifecycle, bounds, protection, `validate_range`,
`GuestMemory` trait), `GuestSpace` routing tests, flat-memory tests, COM
address bounds, and 12 new M46 integration tests
(`tests/m46_memory_hle_tests.rs`) covering class-A evidence, arity faults,
guest-IAT calls with register arguments, title-heap absence, allocation
lifecycle, invalid guest pointers, resolver priorities, VM/Xbox separation
and M33–M45 regressions.
