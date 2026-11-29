# `xmem.dll!XMemGetWorkingSetStatistics` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Diagnostics query for the in-use memory footprint. No registered implementation.

## 3. Research question
Can the output structure be written honestly? **No.**

## 4. Official documentation
- [`XMemGetWorkingSetStatistics`](https://docs.xbox.com/reference/system/xmem/functions/xmemgetworkingsetstatistics.md): public syntax block starts with `WINAPI XMemGetWorkingSetStatistics(_In_ DWORD WorkingSetFlags, _Out_ PXMEM_WORKING_SET_STATISTICS Statistics);` — the literal block omits the `BOOL` token, which appears only in the Return value section. Six symbolic flags are public (`XMEM_WORKING_SET_TITLE`, `_TOOLS`, `_STACK`, `_KERNEL_POOL`, `_CPU_PTE`, `_ALL`), **numeric values unpublished**. "Returns TRUE if successful; otherwise, returns FALSE. To get extended error information, call GetLastError."
- [`XMEM_WORKING_SET_STATISTICS`](https://docs.xbox.com/reference/system/xmem/structs/xmem_working_set_statistics.md): **NDA-gated**.
- [Memory manager overview](https://docs.xbox.com/build/console-features/memory/system-memory-working.md): "returns information about the current in-use memory footprint".

## 5–10. ABI, semantics, memory, errors, generation
- **ABI (A):** two args; return type documented as `BOOL`.
- **Semantics (A/B):** diagnostics only; no performance guarantees except for the TITLE partition.
- **Structures:** output layout NDA; Windows working-set structures must not be substituted.
- **Errors:** `TRUE`/`FALSE`, `GetLastError` codes unpublished; the docs do **not** state a truthful FALSE condition that xHoly could satisfy.
- **Generation:** Gen9 applicable.

## 11–12. Evidence and unknowns
**A** ABI/symbolic flags/platform; **D** output layout, numeric flags, error codes and statistic sources. Very low confidence in any observable result.

## 13–15. Design, tests, dependencies
No design. A hypothetical failure-only shim would never write the struct but could not interpret partitions and would leave success semantics class D — it fails release gate 1. No M51 tests. Dependencies: NDA struct, constants, Xbox working-set state, error model.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** Public signature plus symbolic flag names is insufficient when the output structure and constants are NDA. Consistent with M45–M49.

## 17. Required new evidence / sources
Released struct declaration, numeric `XMEM_WORKING_SET_*` values and accounting/error semantics. Sources: the three URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
