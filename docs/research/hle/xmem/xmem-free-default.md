# `xmem.dll!XMemFreeDefault` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. System default deallocation routine, paired with `XMemAllocDefault` as initial hook value. No registered implementation.

## 3. Research question
Can a valid free be implemented from public evidence? **No.**

## 4. Official documentation
- [`XMemFreeDefault`](https://docs.xbox.com/reference/system/xmem/functions/xmemfreedefault.md): "VOID XMemFreeDefault(PVOID Address, ULONGLONG Attributes)"; address "must have been previously allocated using XMemAllocDefault"; "These represent the initial values of the allocation hooks". Note: this page itself lacks a `Supported platforms` section — cite platform via the callback and hook pages.
- [`XMEMFREE_ROUTINE`](https://docs.xbox.com/reference/system/xmem/functions/xmemfree_routine.md): `VOID(PVOID Address, ULONGLONG Attributes)`; Xbox One + Series.
- [`XMemSetAllocationHooks`](https://docs.xbox.com/reference/system/xmem/functions/xmemsetallocationhooks.md): both hooks must be supplied together.
- [`XALLOC_ATTRIBUTES`](https://docs.xbox.com/reference/system/xmem/structs/xalloc_attributes.md): **NDA-gated**.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts (A):** `VOID(PVOID, ULONGLONG)`; `VOID` return.
- **Unknowns:** attribute matching, invalid-address/double-free behaviour, ordinal.
- **Semantics:** initial hook; no public invalid-input contract.
- **Structures:** no output structure; attributes NDA.
- **Errors:** none documented — a `VOID` no-op would silently fabricate success.
- **Generation:** platform via callback/hook pages → Gen9 applicable.

## 11–12. Evidence and unknowns
**A** signature, **B** platform, **D** attribute semantics. High confidence in signature; low confidence in observable failure behaviour.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: `XMemAllocDefault`, `XALLOC_ATTRIBUTES`, hook state.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** Correct free requires knowing what the attribute word means and what constitutes a valid default-allocation address; both are gated.

## 17. Required new evidence / sources
Public `XALLOC_ATTRIBUTES` layout and a released `XMemFreeDefault` page including platform and invalid-input behaviour. Sources: the four URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
