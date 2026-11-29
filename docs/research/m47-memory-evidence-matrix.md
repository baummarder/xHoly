# M47 — Memory Evidence Matrix

**Verification date:** 2026-11-29
**Rule:** `evidence-model.md` §3–§5. Third-party reverse engineering is
class C and "never a release" (§4).

## 1. Priority investigations

| API | Module | Signature | Evidence | Blocker | Status | Implementable |
|---|---|---|---|---|---|---|
| `XMemMakeTag` | `xmem.dll` | `ULONGLONG(UINT32)` | **A** ABI/chars/upper 24 bits; **C** packing (third-party only) | No official character→bit mapping; conflicting public implementations | Unregistered / Unknown | **No** |
| `XMEM_BASIC_INFORMATION` | struct | no public declaration | **D** — NDA gate verified directly | 5 field names only; no types/offsets/size/alignment | Not modelled | **No** |
| `XMemVirtualQuery` | `xmem.dll` | `BOOL(HANDLE, PVOID, PXMEM_BASIC_INFORMATION)` | **A** ABI / **D** struct + flags | NDA output structure, State encodings, page-size rounding, process handle | Unregistered / Unknown | **No** |

## 2. Re-audit of the four partial APIs

| API | Evidence | New evidence since M46? | Verdict |
|---|---|---|---|
| `XMemAlloc` | B callback shape / D `XALLOC_ATTRIBUTES` | `XALLOC_ALLOCATOR_IDS` now public (0–255), but it is only one union member; default allocator source is NDA `heap.c` | **stays Partial** |
| `XMemFree` | B callback shape / D attributes | `XMEMFREE_ROUTINE` and `XMemFreeDefault` pages public; hook origin and attribute layout still D | **stays Partial** |
| `XMemGetWin32HeapStatistics` | A ABI + A struct / D host state | `WIN32_HEAP_STATISTICS` public; no Xbox Win32 heap object, no commit estimates, numeric `XMEM_HEAP_*` unpublished | **stays Partial** |
| `XMemGetWin32HeapName` | A ABI / D host state | name + NULL-termination rules public; no heap handles, names or `GetLastError` model | **stays Partial** |

No success path was simulated. All four shims keep returning the documented
failure result without touching guest buffers.

## 3. Additional candidates (M47.5)

| API | Module | Signature | Evidence | Dependencies | Implementable |
|---|---|---|---|---|---|
| `XMemSetOption` | `xmem.dll` | `void(XMEM_OPTION)` | A struct/enum values, D host effect | real XMem allocator; 2 option values absent from public enum | No |
| `XMemCreateWin32Heap` | `xmem.dll` | `HANDLE(ULONGLONG, PVOID)` | A ABI / D flag values | numeric `XMEM_HEAP_*`, heap object, XErrorCallback | No |
| `XMemSetWin32HeapName` / `XMemSetWin32HeapTrackingHooks` | `xmem.dll` | A signatures / D heap state | heap handles and events | No |
| `XMemGetWorkingSetStatistics` | `xmem.dll` | `BOOL(DWORD, PXMEM_WORKING_SET_STATISTICS)` | A signature + flag names / D struct + values | gated struct, numeric flags, real statistics | No |
| `XMemPreallocateFreeSpace` | `xmem.dll` | `BOOL(DWORD, BOOL)` | A ABI / D `XALLOC_MEMTYPE_*` | NDA constants, heap hysteresis | No |
| Physical-page family | `xmem.dll` | A signatures | A ABI / D MMU + PFNs | PFN arrays, reservations, `XMEM_2MB_CLUSTERS` | No |
| `XMemGetAllocationStatistics` / `XMemGetPhysicalMemoryLayout` / write-watch / hysteresis / `XMemVirtualAlloc` / `XMemTransferMemory` | `xmem.dll` | unknown | **D** (NDA topic directory) | gated signatures and structs, real console state | No |
| `XGMemoryLayout*` getters | `xgmemory_NR` | unknown | D (descriptions only) | IIDs/vtable (NDA), ESRAM state, new module identity | No |

## 4. Newly implemented APIs

**None.** No class-A/B API with complete semantics, no NDA struct and no
invented DLL identity was found. The M44/M45 pattern cannot be repeated.

## 5. Progress effect

**None.** HLE remains 85.0 %, overall 62.2 %. `progress.json` unchanged;
README progress block byte-identical. Research and documentation earn no credit.
