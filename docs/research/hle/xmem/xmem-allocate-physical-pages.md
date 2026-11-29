# `xmem.dll!XMemAllocatePhysicalPages` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Allocates physical pages for later mapping. No registered implementation.

## 3. Research question
Can the ABI and PFN semantics be verified? **No.**

## 4. Official documentation
- [Reference page](https://docs.xbox.com/reference/system/xmem/functions/xmemallocatephysicalpages.md): **NDA-gated**, absent from public index.
- [NDA directory](https://docs.xbox.com/nda/nda-topic-directory.md): "allocates contiguous physical pages for a subject process on XBOX GDK, with flags for page-size and cacheability."
- [`XMemMapPhysicalPages`](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpages.md): public example `XMemAllocatePhysicalPages(XMEM_2MB_CLUSTERS, &PageCount, PageArray);` → three-argument call shape.
- [Memory manager overview](https://docs.xbox.com/build/console-features/memory/system-memory-working.md): each PFN represents 64 KB; 2 MB reservations need 32-page clusters.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** three-argument call site (flag, in/out count, PFN array); exact signature/return unpublished.
- **Unknowns:** return type, numeric `XMEM_2MB_CLUSTERS`, page/cache flags, PFN encoding.
- **Semantics (B):** PFNs of 64 KiB; 2 MB clusters identified by first PFN.
- **Structures:** only `PULONG_PTR` array; no NDA output struct in the public call.
- **Errors:** not public.
- **Generation:** Gen9 via public conceptual pages; gated page text unverified.

## 11–12. Evidence and unknowns
**B** role/call shape, **D** signature/constants. Medium confidence in arity; low in ABI. xHoly has no MMU or physical-page state.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: `XMemVirtualAlloc` reservations, PFN allocator, MMU/cache attributes, numeric flags.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** A call site is not a signature; flag constants and PFN semantics are NDA, and xHoly lacks the underlying state.

## 17. Required new evidence / sources
Released reference page with declaration, numeric `XMEM_*` constants and a public PFN/MMU contract. Sources: the four URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
