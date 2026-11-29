# `xmem.dll!XMemMapPhysicalPagesScatter` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Scatter mapping of physical pages using parallel VA/PFN arrays. No registered implementation.

## 3. Research question
Is a truthful subset implementable? **Yes — failure path only.**

## 4. Official documentation
[`XMemMapPhysicalPagesScatter`](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpagesscatter.md): `BOOL XMemMapPhysicalPagesScatter(PVOID *VirtualAddressArray, ULONG_PTR NumberOfPages, PULONG_PTR PageArray)`; "Returns TRUE if mapping was successful, otherwise, FALSE if there was a mapping failure." `VirtualAddressArray` cannot be NULL; only 64 KiB pages via `MEM_64K_PAGES`; `PageArray == NULL` unmaps every address; individual NULL VA entries unmap one. Platform: Xbox One family + Series. **This page does not mention `GetLastError`** — do not invent one.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI (A):** three args, `BOOL` return.
- **Semantics (A/B):** parallel arrays, unmap rules public.
- **Structures:** `PVOID*` and `PULONG_PTR` arrays only.
- **Errors:** `TRUE`/`FALSE`; no documented extended-error contract for this API.
- **Generation:** Gen9 applicable.

## 11–12. Evidence and unknowns
**A** ABI/semantics; **D** numeric flags and PFN/reservation state. High confidence in ABI; low in success fidelity.

## 13–15. Design, tests, dependencies
M52 spec: arity 3; return `HleValue::Boolean(false)`; no guest writes; wrong arity → typed fault. Tests: evidence/state, arity faults, IAT call, trace. Dependencies for success: reservations, PFNs, MMU.

## 16. M52 eligibility
**READY_WITH_LIMITATIONS.** Failure-only shim; no success simulation and no invented `GetLastError`. Registry → `PartiallyImplemented`.

## 17. Required new evidence / sources
None for failure shim. Full support needs flag values and reservation/MMU model. Source: the URL above (class A).

## 18. M52 implementation result

Implemented as a **PartiallyImplemented** failure-path shim with arity 3: three unsigned guest words are accepted and `HleValue::Boolean(false)` is returned, the documented mapping-failure result. Neither guest array is touched, no partial-success semantics are assumed, and no `GetLastError` value is invented (this API's page does not document one). Wrong arity produces a typed fault.

Tests: registry state/evidence, wrong arity, FALSE return, guard-buffer immutability, repeated-call determinism, and a guest-IAT call in a four-import synthetic PE. Full scatter mapping remains unimplemented.
