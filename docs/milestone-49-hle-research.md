# M49 — Xbox HLE Discovery

**Verification date:** 2026-11-29

## 1. Registry verified

7 modules / 24 entries: 2 Implemented, 4 PartiallyImplemented, 2 Unsupported,
16 Unknown. `HleRuntime::with_foundation()` registers six implementations.
`progress.json` derives HLE 85.0 % and overall 62.2 %. No value changed.

## 2. All 16 Unknown entries re-audited

Every one remains blocked:

- XAM: only Xbox 360 ordinals; ADR 0001 forbids cross-generation reuse.
- `XMemAllocDefault`, `XMemVirtualAlloc`, `XMemAllocatePhysicalPages`,
  `XMemTransferMemory`: reference pages still NDA-gated.
- `XMemFreeDefault`: public shape, but attributes and hook origin are NDA.
- Physical-page APIs: class-A signatures, but no PFN array, reservation or
  MMU state in xHoly; `XMEM_2MB_CLUSTERS` value unpublished.
- `XMemGetWorkingSetStatistics`: class-A signature and flag names, but the
  result struct and numeric flag values are NDA; the docs do not define a
  truthful FALSE condition.
- XG: exact exports unverified; sample names are a different hypothesis.
- D3D12-XS: restricted header or same-named PC API with unverified Xbox
  equivalence.

## 3. New public pages

A fresh scan of `docs.xbox.com/_llms/en/apis/gdk-apis/system-api-reference.txt`
found no new XMem function. Previously gated pages are still gated. The
public `XMEM_OPTIONS` numeric values and `XMemFreeDefault` page were already
catalogued in M46 and add no guest-visible semantics. `XMemMakeTag` still
has no official character→bit mapping (class C per M47).

Other scalar APIs (`XGameRuntimeIsFeatureAvailable`, `XGameGetXboxTitleId`,
XUser/XSystem getters) belong to unregistered modules and name `.lib` files
rather than verified `.dll` exports, so they fail the export-identity gate.

## 4. Decision

No new API released. Any promotion would require inventing semantics or an
unverified DLL identity, which ADR 0001 and `evidence-model.md` forbid.
HLE stays 85.0 %, overall 62.2 %; no weight was shifted.
