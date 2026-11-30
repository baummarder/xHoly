# M51 — Research Summary and Final Registry Matrix

**Verification date:** 2026-11-29
**Scope:** all 18 entries currently `Unknown` (16) or `Unsupported` (2)
**Registry state after M51:** unchanged — 7 modules / 24 entries / 2 Implemented, 4 Partial, 2 Unsupported, 16 Unknown
**HLE 85.0 % / overall 62.2 %:** unchanged

## 1. Final registry matrix

| Module | API | Previous status | Evidence | Confidence | M52 eligibility | Main blocker |
|---|---|---|---|---|---|---|
| `xam.xex` | `XamUserGetSigninState` | Unknown | D (360 Xenia C history; XUser A for itself) | high negative / low ABI | BLOCKED_INSUFFICIENT_EVIDENCE | no Gen9 export identity |
| `xam.xex` | `XamInputGetState` | Unknown | D (360 Xenia C history; XInput A for itself) | high negative / low ABI | BLOCKED_INSUFFICIENT_EVIDENCE | no `xam.xex` export identity; arity conflict |
| `xmem.dll` | `XMemAllocDefault` | Unknown | B shape / A options / D attributes | high role / low fidelity | BLOCKED_RESTRICTED_INFORMATION | NDA `XALLOC_ATTRIBUTES` + `heap.c` |
| `xmem.dll` | `XMemFreeDefault` | Unknown | A signature / D semantics | high signature / low behaviour | BLOCKED_RESTRICTED_INFORMATION | attribute + invalid-free semantics |
| `xmem.dll` | `XMemVirtualAlloc` | Unknown | B call shape / D ABI+flags | medium arity / low ABI | BLOCKED_RESTRICTED_INFORMATION | gated page, numeric flags unpublished |
| `xmem.dll` | `XMemAllocatePhysicalPages` | Unknown | B call shape+role / D ABI | medium role / low ABI | BLOCKED_RESTRICTED_INFORMATION | gated signature, no PFN/MMU state |
| `xmem.dll` | `XMemFreePhysicalPages` | Unknown | **A ABI+semantics** / D codes | high ABI | **READY_WITH_LIMITATIONS** | success path needs PFN state |
| `xmem.dll` | `XMemMapPhysicalPages` | Unknown | **A ABI+semantics** / D state | high ABI | **READY_WITH_LIMITATIONS** | success path needs reservations/MMU |
| `xmem.dll` | `XMemMapPhysicalPagesScatter` | Unknown | **A ABI+semantics** / D state | high ABI | **READY_WITH_LIMITATIONS** | success path needs reservations/MMU |
| `xmem.dll` | `XMemTransferMemory` | Unknown | B role / D ABI | medium role / very low ABI | BLOCKED_RESTRICTED_INFORMATION | explicit NDA references only |
| `xmem.dll` | `XMemGetWorkingSetStatistics` | Unknown | A ABI/flags / D struct+values | high surface / very low result | BLOCKED_RESTRICTED_INFORMATION | NDA output struct + numeric flags |
| `xg_xs.dll` | `XGCreateTextureComputer` | Unknown | B identity / D ABI | high name / low ABI | BLOCKED_RESTRICTED_INFORMATION | NDA signature; One/Series mismatch |
| `xg_xs.dll` | `XGSuggestSwizzleMode` | Unknown | B identity / D ABI | high name / low ABI | BLOCKED_RESTRICTED_INFORMATION | NDA signature + enum values |
| `d3d12_xs.dll` | `D3D12XboxCreateDevice` | Unknown | B identity / D ABI / C PC | high name / low ABI | BLOCKED_RESTRICTED_INFORMATION | NDA header; no device shim |
| `d3d12_xs.dll` | `D3D12ConfigureVirtualMemoryX` | Unknown | B identity / D ABI | high name / low ABI | BLOCKED_RESTRICTED_INFORMATION | NDA signature; no guest GPU MMU |
| `d3d12_xs.dll` | `D3D12SerializeVersionedRootSignature` | Unknown | A PC / C analogy / D Xbox | high PC / low Xbox | BLOCKED_RESTRICTED_INFORMATION | export equivalence unproven |
| `d3d12_xs.dll` | `D3D12CreateDevice` | Unsupported | A PC / B identity / D Xbox | high PC / low Xbox | BLOCKED_RESTRICTED_INFORMATION | NDA ABI + no guest device shim |
| `gameinput.dll` | `GameInputCreate` | Unsupported | A factory+IID+vtable / C import | high factory / low binding | **READY_WITH_LIMITATIONS** | import version/ordinal + host input |

## 2. Totals (reconciled with the 18-entry scope)

| Category | Count |
|---|---:|
| READY_FOR_M52 | 0 |
| READY_WITH_LIMITATIONS | 4 |
| BLOCKED_INSUFFICIENT_EVIDENCE | 2 |
| BLOCKED_RESTRICTED_INFORMATION | 12 |
| NOT_APPLICABLE | 0 |
| **Total investigated** | **18** |

Registry totals remain 24 entries = 2 Implemented + 4 Partial + 2 Unsupported + 16 Unknown.

## 3. Most important discoveries

1. **The public NDA topic directory now names all six graphics/XG symbols exactly**, with generation tags and one-line roles. Identity confidence rises from D to B; ABI remains D because the linked reference pages are gated. Generation mismatches were found for `XGCreateTextureComputer` and `D3D12XboxCreateDevice` (documented Xbox One family but registered under Series DLLs).
2. **`GameInputCreate` is no longer "IID/vtable unknown".** Official public GDK pages and Microsoft's own GameInput headers publish the factory, singleton semantics, numeric IIDs for v0–v4 and explicit vtable declaration order. The remaining gap is the exact console import binding and a real host input source — not the COM ABI.
3. **Three physical-page APIs now have class-A public signatures and documented failure semantics** (`XMemFreePhysicalPages`, `XMemMapPhysicalPages`, `XMemMapPhysicalPagesScatter`). Older registry strings saying "publishes no signature" are stale.
4. **XAM symbols have no Gen9 export identity.** `XInputGetState` is a header-only wrapper over GameInput (`xgameruntime.lib`) and cannot be mapped to `xam.xex!XamInputGetState` without inventing a cross-module equivalence. Xenia's 360 entry has three arguments, contradicting xHoly's four-argument legacy model.
5. **`XMemGetWorkingSetStatistics` is not a good failure-shim candidate**: unlike M46's Win32 queries, its documentation does not state a FALSE condition xHoly can truthfully satisfy, and both the output struct and numeric flags are NDA.
6. `XMemTransferMemory` has two public references, but both are NDA notices — the older "no public documentation" wording was too strong, yet no API surface exists.

## 4. Shared infrastructure requirements

| Requirement | Used by |
|---|---|
| Registry arity metadata + resolver verdicts | all four M52 candidates |
| Typed `HleFault::InvalidArgument` for wrong arity | all four |
| Guest out-parameter writes through `GuestMemory` | `XMemFreePhysicalPages` (released count) |
| Guest COM singleton + vtable publication | `GameInputCreate` only |
| Existing Microsoft x64 ABI argument reads | all four |
| Structured `HleDispatch` trace events | all four |
| Synthetic guest IAT fixture pattern | all four |

No new dispatcher, registry or CPU path is needed. xHoly VM services and the absent Xbox title heap must not be exposed as Xbox APIs.

## 5. Dependency graph

```mermaid
flowchart LR
    subgraph Ready
      A[XMemFreePhysicalPages]
      B[XMemMapPhysicalPages]
      C[XMemMapPhysicalPagesScatter]
      D[GameInputCreate v0 factory]
    end
    subgraph Shared
      GM[GuestMemory out-params]
      COM[xHoly guest COM]
      ABI[Microsoft x64 ABI]
      TR[Trace + IAT tests]
    end
    A --> GM
    B --> ABI
    C --> ABI
    D --> COM
    A --> TR
    B --> TR
    C --> TR
    D --> TR
    X[XMemAllocDefault] -.blocked.-> Y[XALLOC_ATTRIBUTES NDA]
    Z[XMemVirtualAlloc] -.blocked.-> W[numeric flags NDA]
    G[D3D12 APIs] -.blocked.-> H[guest device/MMU absent]
```

`GameInputCreate` depends on xHoly's guest COM infrastructure, which is explicitly **not** an Xbox API; it is a host implementation mechanism, not a compatibility claim.

## 6. Recommended M52 implementation order

1. **`XMemFreePhysicalPages`** — arity 2; write released count 0; return FALSE. Smallest, fully documented failure path.
2. **`XMemMapPhysicalPages`** — arity 3; return NULL; no guest writes.
3. **`XMemMapPhysicalPagesScatter`** — arity 3; return FALSE; no guest writes; no invented `GetLastError`.
4. **`GameInputCreate` (bounded v0 factory)** — only after the three shims; requires the guest-COM seam, careful IID/vtable publication and explicit `Unsupported` faults for all non-factory methods.

Do not prioritise by percentage impact. Do not promote any entry to `Implemented` in M52 on the basis of a failure path alone.

## 7. Research source inventory

- Public Microsoft/Xbox documentation on `docs.xbox.com` and `learn.microsoft.com` (function pages, structure pages, conceptual memory/input/graphics pages, public API indexes, NDA topic directory).
- Microsoft MIT samples (`microsoft/DirectXTex`, Xbox GDK samples) — class B analogies only.
- Official `microsoftconnect/GameInput` public headers — class A for the published API, B/C for console import mapping.
- Third-party Xenia sources — class C Xbox 360 history only, excluded by ADR 0001.
- Repository evidence model, ADR 0001 and prior M37–M50 research notes.

No NDA-restricted page content, leaked SDK material or proprietary source code was used. No company was contacted.

## 8. M52 eligibility note for `GameInputCreate`

This is a conditional recommendation. If M52 policy requires class-A evidence for the exact console import name/ordinal before any guest-visible shim, `GameInputCreate` must be treated as `BLOCKED_INSUFFICIENT_EVIDENCE` and only the three XMem failure shims should be implemented. The dossier records both readings explicitly.

## 9. M52 implementation outcomes

| API | Research verdict | M52 outcome | Registry state after M52 |
|---|---|---|---|
| `XMemFreePhysicalPages` | READY_WITH_LIMITATIONS | Implemented: FALSE failure path, arity 2, no guest writes | PartiallyImplemented |
| `XMemMapPhysicalPages` | READY_WITH_LIMITATIONS | Implemented: NULL failure path, arity 3, no guest writes | PartiallyImplemented |
| `XMemMapPhysicalPagesScatter` | READY_WITH_LIMITATIONS | Implemented: FALSE failure path, arity 3, no guest writes | PartiallyImplemented |
| `GameInputCreate` | READY_WITH_LIMITATIONS (conditional) | **Gate failed** — import identity is class C only; left blocked | Unsupported (unchanged) |

`XMemFreePhysicalPages` was implemented more conservatively than the M51 sketch: because the public declaration passes `NumberOfPages` by value while the remarks describe setting it, no count write is attempted. This avoids inventing a pointer semantic.

All 14 blocked entries were left untouched. Registry after M52: 7 modules / 24 entries — 2 Implemented, **7 PartiallyImplemented**, 2 Unsupported, **13 Unknown**. Progress is unchanged (partial failure paths earn no credit): HLE 85.0 %, overall 62.2 %.

Guest integration: a new four-import synthetic PE32+ fixture exercises `XMemAlloc` followed by all three new APIs through real IAT slots, checks the ordered dispatch trace, the guest-visible results and the defined exit marker `0x4D52`. A failure variant (zero-size allocation) verifies typed `HleFailure` propagation.

## 10. M53 reassessment

All 13 remaining `Unknown` entries were re-investigated with fresh public-source sweeps. Full per-API findings: [`M53-REASSESSMENT.md`](M53-REASSESSMENT.md). Source inventory: [`SOURCES.md`](SOURCES.md).

**Verdict distribution after M53 (all 13):**

| Verdict | Count |
|---|---:|
| READY_FOR_IMPLEMENTATION | 0 |
| READY_WITH_LIMITATIONS | 0 |
| BLOCKED_INSUFFICIENT_EVIDENCE | 2 (both XAM) |
| BLOCKED_RESTRICTED_INFORMATION | 11 |
| BLOCKED_MISSING_INFRASTRUCTURE | 0 |
| NOT_APPLICABLE | 0 |

**New evidence that matters (but does not unblock):**

- `D3D12XboxCreateDevice` is used in official Microsoft Series builds linked with `d3d12_xs.lib` — the M51 "unverified for Gen9" identity statement is superseded; full ABI remains NDA.
- `D3D12SerializeVersionedRootSignature` is named on public Xbox struct/sibling pages with `d3d12_xs.h`/`d3d12_xs.lib` and Xbox One + Series support; its exact page remains gated.
- `XMemVirtualAlloc` and `XMemAllocatePhysicalPages` have class-B failure checks in official samples, but no public reference page, numeric flags or documented failure *condition*.
- `XMemGetWorkingSetStatistics` sample reveals one field name, `GameUsed`; layout and flags remain gated.
- GameInput documentation now names runtime files and versions but **no PE import name/ordinal**; from v3 `GameInputCreate` is inline, which strengthens the M52 gate failure.

**Conclusion:** no registry state, runtime code or progress value changed. The M52 failure-path precedent does **not** extend to any of the 13. M54 is recommended as an infrastructure/evidence milestone; see [`M54-IMPLEMENTATION-ROADMAP.md`](M54-IMPLEMENTATION-ROADMAP.md).
## 11. M64 - verified Win32 heap creation failure path

A fresh public-source sweep of the Xbox GDK XMem function pages found an
additional exact console API with complete class-A documentation:
[`XMemCreateWin32Heap`](xmem/xmem-create-win32-heap.md). The official page
publishes the signature `HANDLE(ULONGLONG, PVOID)`, the flag roles, the
platform line (Xbox One family + Series) and an explicit `NULL` failure
result. xHoly has no Xbox title/tools partition and no Win32 heap manager,
so `NULL` is the truthful guest-visible outcome; no flags are decoded, no
base address is read, no handle is fabricated and no error callback is
invented.

Registry after M64: 7 modules / **25 entries** — 2 Implemented,
**8 PartiallyImplemented**, 2 Unsupported, 13 Unknown. The 13 Unknown
entries remain blocked: M56 still forbids class-B-only contracts, and
`XMemVirtualAlloc` / `XMemAllocatePhysicalPages` remain the first
candidates only if an explicit ADR changes that policy. `XMemSetWin32HeapTrackingHooks`
is class A but would be inert without a Win32 heap manager and was
deliberately not registered. HLE 85.0 % and overall 62.2 % are unchanged;
failure-path shims earn no progress credit.
