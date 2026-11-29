# `xmem.dll!XMemMapPhysicalPages` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Maps allocated physical pages into a reserved virtual range. No registered implementation.

## 3. Research question
Is a truthful subset implementable? **Yes — failure path only.**

## 4. Official documentation
[`XMemMapPhysicalPages`](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpages.md): `PVOID XMemMapPhysicalPages(PVOID VirtualAddress, ULONG_PTR NumberOfPages, PULONG_PTR PageArray)`; "Virtual address at which the physical pages have been mapped, or NULL if there was a mapping failure." Preconditions: prior `XMemVirtualAlloc` with `MEM_RESERVE`, `MEM_64K_PAGES`/`MEM_2MB_PAGES`, `XMEM_MAPPABLE`; `NULL` PageArray decommits; identical cache attributes required. Platform: Xbox One family + Series.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI (A):** three args, `PVOID` return.
- **Semantics (A/B):** mapping/decommit rules public; docs also leak the 5-arg `XMemVirtualAlloc` and 3-arg `XMemAllocatePhysicalPages` call shapes.
- **Structures:** `PULONG_PTR` array only.
- **Errors:** `NULL` on failure + `GetLastError` codes unpublished.
- **Generation:** Gen9 applicable.

## 11–12. Evidence and unknowns
**A** ABI/semantics; **D** numeric flags, reservation/PFN state, error codes. High confidence in ABI; low in success fidelity.

## 13–15. Design, tests, dependencies
M52 spec: arity 3; accept three unsigned words; return `HleValue::Null`; never write guest memory; wrong arity → typed fault. Tests: evidence/state, arity faults, IAT call, trace. Dependencies for success: reservation state, PFNs, MMU — all absent.

## 16. M52 eligibility
**READY_WITH_LIMITATIONS.** Failure-only shim is truthful: with no Xbox reservations or PFN state, every mapping attempt fails. Do not decode flags or simulate mappings. Registry → `PartiallyImplemented`.

## 17. Required new evidence / sources
None for failure shim. Full support needs released flag values and a reservation/MMU model. Source: the URL above (class A).

## 18. M52 implementation result

Implemented as a **PartiallyImplemented** failure-path shim with arity 3: three unsigned guest words are accepted and `HleValue::Null` is returned, exactly the documented mapping-failure result. No flags are decoded, no PFN array is read, and no guest memory is written. Wrong arity produces a typed `HleFault::InvalidArgument`.

Tests: registry state/evidence, wrong arity, NULL return, guard-buffer immutability, repeated-call determinism, and a guest-IAT call in a four-import synthetic PE. Full mapping semantics, reservations, PFNs and cache attributes remain unimplemented.
