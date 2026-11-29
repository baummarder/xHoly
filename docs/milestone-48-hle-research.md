# M48 — HLE Research and Integrity

**Verification date:** 2026-11-29

## 1. Registry re-verified

`HleRegistry::with_known_entries()`: 7 modules / 24 functions — **2 Implemented, 4 PartiallyImplemented, 2 Unsupported, 16 Unknown**. `HleRuntime::with_foundation()` registers exactly 6 implementations. No state changed in M48.

## 2. Re-check of the 16 Unknown entries

| Group | Entries | Blocker |
|---|---|---|
| XAM (`xam.xex`) | `XamUserGetSigninState`, `XamInputGetState` | Xbox 360 ordinals only; no Gen9 signature (ADR 0001) |
| XMem allocation | `XMemAllocDefault`, `XMemFreeDefault`, `XMemVirtualAlloc` | NDA `XALLOC_ATTRIBUTES`, unpublished flags, hook state |
| Physical pages | allocate/free/map/scatter, `XMemTransferMemory` | NDA constants, no guest MMU/PFN state |
| Queries | `XMemGetWorkingSetStatistics` | result struct and numeric flags gated |
| XG | `XGCreateTextureComputer`, `XGSuggestSwizzleMode` | exact exports unverified; sample names are a different hypothesis |
| D3D12-XS | three entries | restricted header / same-named PC API with unverified Xbox equivalence |
| GameInput (Unsupported) | `GameInputCreate` | no evidenced IIDs, vtable slots or method signatures |

M47 additionally established that `XMemMakeTag`'s packing is only third-party reverse engineering (class C, "never a release") and that `XMEM_BASIC_INFORMATION` is NDA-gated. No candidate passes the release gate.

## 3. Scalar API search

Reviewed previously catalogued class-A signatures: `XMemSetOption` (no host effect), `XMemCreateWin32Heap` (numeric flags unpublished, no heap objects), `XMemPreallocateFreeSpace` (NDA constants), `XMemGetAllocationHysteresis` (NDA signature), physical-page scalars (no MMU). None can be implemented without inventing success semantics.

## 4. Metric decision

HLE stays **85.0 %**, overall **62.2 %**. CPU additions and GUI/CLI improvements are tracked separately in `progress.json` categories and do not alter Xbox HLE. No weight was shifted; research is not implementation.

## 5. Conclusion

The honest blocker set is unchanged since M47. Revisit only when Microsoft publishes a class-A/B spec for a currently gated structure or a new scalar Xbox API under an already registered module.
