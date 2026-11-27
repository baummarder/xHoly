# M38.1 — XMem Research

**Status:** research complete; no registry state changed
**Verification date:** 2026-11-30
**Scope:** `xmem.dll` imports in `src/core/hle/mod.rs`, ADR 0001 Gen9 target

## 1. Method and platform separation

Public Microsoft documentation was consulted. It is classified by target:

| Source | Target | URL |
|---|---|---|
| XMEMALLOC_ROUTINE callback | Xbox One family + Xbox Series consoles | `https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xmem/functions/xmemalloc_routine` |
| XMEMFREE_ROUTINE callback | Xbox One family + Xbox Series consoles (page is NDA-marked for full text) | `https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xmem/functions/xmemfree_routine` |
| XMemFreeDefault (docs.xbox.com) | Xbox One family + Xbox Series consoles | `https://docs.xbox.com/reference/system/xmem/functions/xmemfreedefault` |
| XMEM_OPTIONS enum | Xbox One family + Xbox Series consoles | `https://docs.xbox.com/reference/system/xmem/enums/xmem_options` |
| Working with the GDK Game OS memory manager | Xbox GDK conceptual (`/build/...`) | `https://docs.xbox.com/build/console-features/memory/system-memory-working` |
| XALLOC_ATTRIBUTES struct | **NDA / access restricted** | `https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xmem/structs/xalloc_attributes` |
| XALLOC_ALLOCATOR_IDS enum | **NDA / access restricted** | `https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/xmem/enums/xalloc_allocator_ids` |

A Windows GDK page is **not** automatically proof of an Xbox DLL export's
behaviour. The XMEMALLOC_ROUTINE page explicitly lists console platforms, so
it is usable as console evidence for the *callback shape* only.

## 2. XMemAlloc

| Field | Finding |
|---|---|
| Module | `xmem.dll` (Gen9 import in registry) |
| Signature | `PVOID XMEMALLOC_ROUTINE(SIZE_T Size, ULONGLONG Attributes)` |
| Parameters | `Size` = requested bytes; `Attributes` = allocation attributes |
| Return | `PVOID` allocation, or `NULL` on failure |
| Lifecycle | The routine type defines both `XMemAlloc` and `XMemAllocDefault`; system default allocators are the initial hook values |
| Flags | `XALLOC_ATTRIBUTES` layout is **NDA**; no flag bits are documented publicly |
| Evidence class | **B** for the two-argument shape and return convention (callback doc + MIT DirectXTex usage); **D** for attribute semantics |
| Registry state | `PartiallyImplemented` — correct and unchanged |

xHoly interpretation: `HleValue::Unsigned(size)`, `HleValue::Unsigned(attributes)`
→ guest address. `DEFAULT_ALIGNMENT = 16` and the 1 GiB resident cap are
**xHoly fallbacks**, not Xbox behaviour. Attributes are recorded verbatim in
`GuestHeap::Allocation` and never decoded. No invented bitfield exists.

Open questions: exact attribute bit meanings, allocation tagging, page-size
demotion behaviour, alignment guarantee, failure HRESULT/last-error convention.

## 3. XMemFree

| Field | Finding |
|---|---|
| Signature | `VOID XMEMFREE_ROUTINE(PVOID Address, ULONGLONG Attributes)` (routine doc) / `VOID XMemFreeDefault(PVOID Address, ULONGLONG Attributes)` |
| Parameters | `Address` must come from the default allocator; `Attributes` describes the allocation |
| Return | `VOID` — no status value |
| Evidence class | **B** for shape; **D** for attribute semantics |
| Registry state | `PartiallyImplemented` — unchanged |

xHoly maps the return to `HleValue::Null`. Invalid addresses and double frees
raise typed `HleFault`s; no fake success is returned.

## 4. XMemAllocDefault / XMemFreeDefault

The public callback pages explicitly name these as the exported **system
default routines** and describe them as the initial values of the allocation
hooks (`XMEM_SET_ALLOCATION_HOOKS`). `XMemFreeDefault` is documented with a
concrete signature on docs.xbox.com.

- Evidence class: **B** for existence and `(pointer, attributes)` shape;
  **D** for attribute semantics and allocator-internal behaviour.
- Registry state today: **Unknown** (evidence string says no public interface
  documentation was found). This is now a **documentation gap**, not a claim
  that the functions do not exist.
- M38 does **not** change the state: implementing them honestly requires
  more than a signature (hook semantics, default heap interaction and
  attribute decoding), which are not fully public.

## 5. XMemVirtualAlloc

Public conceptual documentation states: replaces Xbox One ERA
`VirtualAlloc` flags `MEM_TITLE`/`MEM_GRAPHICS`/`MEM_TOOL`; closely matches
Windows `VirtualAlloc` **plus a new `XMemFlags` field**. The reference page is
access-restricted.

- Evidence class: **B** for the contract, **D** for the parameter list and
  flag values.
- Registry state: **Unknown** — unchanged. Inventing `XMemFlags` values would
  violate ADR 0001.

## 6. Physical-page family

`XMemAllocatePhysicalPages`, `XMemFreePhysicalPages`, `XMemMapPhysicalPages`,
`XMemMapPhysicalPagesScatter` are described conceptually: each physical page
represents 64 KiB; page numbers can be mapped into reservations with
different protections but identical cache attributes. Concrete signatures
are documented in reference pages that are NDA/authorization-gated.

- Evidence class: **B** (semantics), **D** (signatures and constants such as
  `XMEM_2MB_CLUSTERS` values).
- Registry state: all **Unknown** — unchanged.

## 7. Query / tools functions

`XMemGetWorkingSetStatistics` has a documented role ("in-use footprint
query") but no public signature or structure layout.
`XMemTransferMemory` and `XMemIsToolsMemAvailable` have no public interface
documentation at all. All three remain **Unknown** (class D for ABI).

## 8. Configuration surface (documented, not implemented)

`XMEM_OPTIONS` values are publicly visible: validation of XMemAlloc returns,
tag virtual-alloc allocations, raise HeapFree callback on realloc, disable
page-size demotion, trap use-after-free, use 64 KiB pages, allow writable
file mappings. These describe **host OS knobs**, not guest-callable exports
in the registry. They are recorded here as context, not as implementable
guest API surface.

## 9. Conclusion

The two implemented shims match the only public, console-applicable XMem
call shapes. All remaining XMem entries need NDA reference material for a
complete ABI. No attribute bits were invented. Registry states stay as-is.
