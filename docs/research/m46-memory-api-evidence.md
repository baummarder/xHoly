# M46 — XMem Public Evidence Register

**Verification date:** 2026-11-29
**Source:** `docs.xbox.com` public console documentation index
(`https://docs.xbox.com/_llms/en/apis/gdk-apis/system-api-reference.txt`)

## 1. Source handling

`docs.xbox.com` serves the public console documentation with full syntax,
parameters, return values and the platform line
`**Supported platforms:** XBOX One family consoles and XBOX Series consoles`.
Gated pages return the "Access restricted" authorization page
(`is_permissioned: true`, group `Xbox-GameDev\Dev-Game-Platform-GDK_SW`).
`learn.microsoft.com` GDK URLs are gated even for already-accepted M44/M45
APIs, so they are not a discriminator. Class A below requires the exact
public `docs.xbox.com` page.

## 2. Class A — public signature + public semantics + console platform

| API | Exact documented contract | Class | Blocker |
|---|---|---|---|
| `XMemIsToolsMemAvailable()` | `BOOL`; "Returns `TRUE` if tools memory is available in profiling mode; otherwise, `FALSE`" | A | none — implemented M44 |
| `XMemGetTitleHeap()` | `PVOID`; "A pointer to the title heap, if successful; otherwise, `NULL` if no heap memory is allocated" | A | none — implemented M45 |
| `XMemGetWin32HeapStatistics(HANDLE, PWIN32_HEAP_STATISTICS)` | `BOOL`; "Returns `TRUE` if the WIN32_HEAP_STATISTICS structure could be populated; otherwise, `FALSE`" | A (ABI) / A (struct) / D (host state) | no Xbox Win32 heaps in xHoly → failure path only, Partial |
| `XMemGetWin32HeapName(HANDLE, PSTR, SIZE_T, PSIZE_T)` | `BOOL`; "On success ... returns TRUE. If the function fails, the return value is FALSE"; 8-char name limit | A (ABI) / D (host handles + error codes) | no heaps/names → failure path only, Partial |
| `XMemFreePhysicalPages(ULONG_PTR, PULONG_PTR)` | `BOOL`; on failure `NumberOfPages` receives the count actually released | A ABI / D pages | no physical-page allocator/MMU |
| `XMemMapPhysicalPages(PVOID, ULONG_PTR, PULONG_PTR)` | `PVOID`; `NULL` + error on failure; requires prior `MEM_RESERVE` and identical cache attributes | A ABI / D reservation | no MMU |
| `XMemMapPhysicalPagesScatter(PVOID*, ULONG_PTR, PULONG_PTR)` | `BOOL`; parallel arrays; `PageArray == NULL` unmaps all | A ABI / D MMU | no MMU |
| `XMemSetOption(XMEM_OPTION)` | `void`; public `XMEM_OPTION` struct and 7 public `XMEM_OPTIONS` values | A surface / D effect | two documented option values absent from public enum; no host effect |
| `XMemCreateWin32Heap(ULONGLONG, PVOID)` | `HANDLE` or `NULL`; symbolic flags public, numeric values not | A ABI / D flags + heaps | cannot honour creation |
| `XMemSetWin32HeapName(HANDLE, PCSTR, SIZE_T)` | `BOOL`/`GetLastError`; 8-char limit | A ABI / D heaps | no heap objects |
| `XMemSetWin32HeapTrackingHooks(PHEAP_*, PHEAP_*, PHEAP_*)` | `VOID`; callback shapes public | A ABI / D event source | no Win32 heap events |
| `XMemGetWorkingSetStatistics(DWORD, PXMEM_WORKING_SET_STATISTICS)` | `BOOL`/`GetLastError`; flag names public | A ABI / D struct + flag values | `XMEM_WORKING_SET_STATISTICS` gated; no statistics |
| `XMemVirtualQuery(HANDLE, PVOID, PXMEM_BASIC_INFORMATION)` | `BOOL`/`GetLastError`; field names leak through the page | A ABI / D struct | `XMEM_BASIC_INFORMATION` gated |
| `XMemPreallocateFreeSpace(DWORD, BOOL)` | `BOOL`; `MemType` is an `XALLOC_MEMTYPE_*` constant | A ABI / D constants + heap state | `XALLOC_ATTRIBUTES` gated |

## 3. Class B/D — shape only or fully gated

| API | Known | Blocker | Class |
|---|---|---|---|
| `XMemAllocDefault` / `XMemFreeDefault` | public callback shapes; `XMemFreeDefault` page public | default-heap internals, hook state, `XALLOC_ATTRIBUTES` | B shape / D semantics |
| `XMemMakeTag(UINT32)` | `ULONGLONG`, 24-bit tag in upper 24 bits | character→bit packing, invalid-character canonicalisation and "read back" undefined | A ABI / D packing |
| `XMemGetAllocationHysteresis` | mentioned in public remarks; NDA directory summary | page gated; signature/returns unknown | D |
| `XMemAllocatePhysicalPages` | 64 KiB page semantics; usage snippet | page gated; `XMEM_2MB_CLUSTERS` value unknown | D |
| `XMemTransferMemory` | NDA directory + `XLaunchNewGame` cross-reference | page gated; `XMEM_TRANSFER_TYPE` gated | D |
| `XMemSetAllocationHooks` | deprecated, public signature and macro | hook binding + attributes NDA | A shape / D semantics |

## 4. Public structures verified

- `WIN32_HEAP_STATISTICS`: `SIZE_T SegmentCommitSize; SIZE_T LargeAllocCommitSize;
  SIZE_T reserved[6];` — fully public.
- `XMEM_OPTION`: `XMEM_OPTIONS Option; union { BOOL Bool; UINT64 Int; PVOID Pointer; } u;`
  — public.
- `XMEM_ALLOCATION_HOOKS`: two callback pointers — public.
- `XMEM_BASIC_INFORMATION`, `XMEM_WORKING_SET_STATISTICS`, `XALLOC_ATTRIBUTES`,
  `XMEM_HEAP_STATISTICS`, `XMEM_PHYSICAL_MEMORY_LAYOUT`: **NDA-gated**.

## 5. Corrections to older repository research

`docs/research/xmem.md` and older inventory text claimed that
`XMemFreePhysicalPages`, `XMemMapPhysicalPages` and
`XMemMapPhysicalPagesScatter` had no published signatures. That is outdated:
all three are class-A public signatures; only the MMU/page state is missing.
`XMemAllocDefault`'s standalone page is gated, but the callback shape naming
it is public.

## 6. Release decision

Only `XMemGetWin32HeapStatistics` and `XMemGetWin32HeapName` offered new,
honestly usable behavior (the documented FALSE path) without NDA structures.
Both were implemented as **PartiallyImplemented** failure-path shims; no
success, statistics, name, handle or error code was fabricated. No other
candidate passed the full release gate.
