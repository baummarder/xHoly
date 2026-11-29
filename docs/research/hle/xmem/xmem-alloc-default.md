# `xmem.dll!XMemAllocDefault` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Claimed system default allocator exported by `xmem.dll`; initial value of the allocation hook. No registered implementation; no ordinal evidence.

## 3. Research question
Can a faithful Gen9 allocator be implemented from public evidence? **No.**

## 4. Official documentation
- [`XMEMALLOC_ROUTINE`](https://docs.xbox.com/reference/system/xmem/functions/xmemalloc_routine.md): "Defines the syntax of the memory allocation routines, XMemAlloc and XMemAllocDefault." `PVOID XMEMALLOC_ROUTINE(SIZE_T Size, ULONGLONG Attributes)`, `NULL` on failure; platform line Xbox One + Series. Refers to `heap.c` in the GDK — not public.
- [`XMemSetAllocationHooks`](https://docs.xbox.com/reference/system/xmem/functions/xmemsetallocationhooks.md): default hooks used when titles do not provide their own.
- [`XMemSetOption`](https://docs.xbox.com/reference/system/xmem/functions/xmemsetoption.md) / [`XMEM_OPTIONS`](https://docs.xbox.com/reference/system/xmem/enums/xmem_options.md): option-driven behaviour is public (2 MB heaps demoting to 64 KB, 512 KB granularity mode, use-after-free promotion, `XmVA` tagging).
- [`XMemAllocDefault` page](https://docs.xbox.com/reference/system/xmem/functions/xmemallocdefault.md): **NDA-gated**.
- [`XALLOC_ATTRIBUTES`](https://docs.xbox.com/reference/system/xmem/structs/xalloc_attributes.md): **NDA-gated**.
- [`XALLOC_ALLOCATOR_IDS`](https://docs.xbox.com/reference/system/xmem/enums/xalloc_allocator_ids.md): public IDs 0–255 but only one union member.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** callback shape `PVOID(SIZE_T, ULONGLONG)`; return pointer or `NULL`. Exact standalone declaration gated.
- **Unknowns:** attribute bit layout, alignment/page guarantees, heap growth, failure codes, ordinal.
- **Semantics:** public option fragments (A), core allocator implementation class D.
- **Structures:** `XMEM_ALLOCATION_HOOKS` and `XMEM_OPTION` public; `XALLOC_ATTRIBUTES` NDA.
- **Errors:** only `NULL`; no extended-error contract public.
- **Generation:** callback/option pages list Xbox One + Series → Gen9 applicable.

## 11–12. Evidence and unknowns
**B** shape/existence, **A** option behaviours, **D** attributes and heap internals. High confidence the shape is real; low confidence faithful behaviour can be reproduced. Unknowns: union layout, page demotion logic, whether xHoly `GuestHeap` could be presented as the system heap (it cannot).

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: `XALLOC_ATTRIBUTES`, NDA `heap.c`, `XMemVirtualAlloc`, `XMemMakeTag` packing, hook state.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** A public shape plus option fragments cannot produce a faithful allocator; any implementation would decode invented bits or misrepresent xHoly's heap as the system allocator.

## 17. Required new evidence / sources
Released `XMemAllocDefault` page, public `XALLOC_ATTRIBUTES` bit fields, license-cleared default-heap behaviour. Sources: the six URLs above; class A/B for shape/options, class D for gated pages.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
