# `xmem.dll!XMemFreePhysicalPages` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Releases physical pages allocated by `XMemAllocatePhysicalPages`. No registered implementation.

## 3. Research question
Is there enough public class-A material for a truthful subset? **Yes — failure path only.**

## 4. Official documentation
[`XMemFreePhysicalPages`](https://docs.xbox.com/reference/system/xmem/functions/xmemfreephysicalpages.md): `BOOL XMemFreePhysicalPages(ULONG_PTR NumberOfPages, PULONG_PTR PageArray)`; "If the function frees the number of pages specified in NumberOfPages, the return value is TRUE; otherwise, the function returns FALSE, and NumberOfPages is set to the number of pages that were actually released." "Fewer pages than requested ... may be freed." Platform: Xbox One family + Series.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI (A):** two args; `BOOL` return; platform line public.
- **Semantics (A/B):** partial release is explicitly documented; on failure `*NumberOfPages` receives the released count.
- **Structures:** `PULONG_PTR` PFN array; no NDA struct.
- **Errors:** `FALSE` + count + `GetLastError` (numeric codes unpublished).
- **Generation:** Gen9 applicable.

## 11–12. Evidence and unknowns
**A** ABI/semantics; **D** error codes and PFN state. High confidence in ABI; low in success fidelity. Unknowns: PFN validity, "actually released" when zero pages exist.

## 13–15. Design, tests, dependencies
M52 spec: register with arity 2; accept `[Unsigned(count), Unsigned(addr)]`; write `0` to the guest count via `GuestMemory`; return `HleValue::Boolean(false)`; never touch the PFN array; wrong arity → typed fault. Tests: evidence/state, arity faults, guest-buffer count write, IAT call, trace record. Dependencies: none for failure path; full support needs a PFN allocator.

## 16. M52 eligibility
**READY_WITH_LIMITATIONS.** Same honest failure-path pattern accepted in M46 for the Win32 heap queries. Registry becomes `PartiallyImplemented`, not `Implemented`. No success path or PFN validation may be claimed.

## 17. Required new evidence / sources
None for the failure shim. Full success needs public numeric error codes and an xHoly PFN/MMU model. Source: the URL above (class A).

## 18. M52 implementation result

Implemented as a **PartiallyImplemented** failure-path shim with arity 2. The shim validates the argument shape and returns `HleValue::Boolean(false)`.

Important refinement during implementation: the public declaration passes `NumberOfPages` **by value**, while the remarks describe it as being "set to" the released count. Writing through the first argument would guess a pointer semantic the documentation does not state. The shim therefore performs **no guest memory writes at all** and does not dereference either argument. This is more conservative than the M51 sketch and is documented in the registry evidence string.

Tests: registry state/evidence, wrong arity, deterministic FALSE, no guest-buffer modification, guest-IAT execution with four imports and an ordered dispatch trace. A guest with a zero-size allocation produces a typed `HleFailure` rather than the success marker. Full release semantics remain unimplemented.
