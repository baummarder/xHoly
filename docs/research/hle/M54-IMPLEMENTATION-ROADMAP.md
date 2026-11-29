# M54 — Implementation Roadmap (M53 handoff)

**Status:** actionable research handoff
**Verification date:** 2026-11-29
**M53 result:** all 13 remaining `Unknown` entries remain blocked; no API is `READY_FOR_IMPLEMENTATION`.

## 1. Headline decision

**No new Xbox API should be implemented in M54 under the current evidence policy.** The three M52 failure-path shims rested on class-A reference pages with explicit failure wording. None of the 13 remaining entries has such a page. M54 should therefore be an **infrastructure and evidence milestone**, not an API-implementation milestone.

If the project deliberately changes policy to admit class-B failure contracts from official samples, `XMemVirtualAlloc` and `XMemAllocatePhysicalPages` are the first reconsideration candidates — but that is a policy decision, not an automatic consequence of M53 research.

## 2. Candidate ranking

| Rank | API | Module | Verdict | Evidence | Missing behaviour | Infrastructure | Complexity | Expected status | Prerequisite |
|---:|---|---|---|---|---|---|---|---|---|
| 1 | `XMemVirtualAlloc` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | B: 5-arg call, NULL failure (official samples) | exact declaration, numeric flags, error codes | opaque arg path only | Medium | PartiallyImplemented **if policy changes** | explicit class-B policy decision |
| 2 | `XMemAllocatePhysicalPages` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | B: BOOL return, typed args, failure check | flag values, PFN encoding, failure condition | opaque arg path only | Medium | PartiallyImplemented **if policy changes** | same policy decision |
| 3 | `D3D12XboxCreateDevice` | `d3d12_xs.dll` | BLOCKED_RESTRICTED_INFORMATION | B: identity, Series usage, 4-arg call | struct layout, flags, HRESULTs, device vtable | guest device shim absent | Very High | Unsupported | released header + guest device layer |
| 4 | `D3D12SerializeVersionedRootSignature` | `d3d12_xs.dll` | BLOCKED_RESTRICTED_INFORMATION | B: family membership, header/library | exact signature, blob format, `ID3DBlob` vtable | device + shader path | Very High | Unknown | exact Xbox page |
| 5 | `D3D12ConfigureVirtualMemoryX` | `d3d12_xs.dll` | BLOCKED_RESTRICTED_INFORMATION | B: identity/role | signature, flags, MMU semantics | guest GPU MMU absent | Very High | Unknown | released page + MMU |
| 6 | `XGSuggestSwizzleMode` | `xg_xs.dll` | BLOCKED_RESTRICTED_INFORMATION | B identity / C snippet | enums, signature | XG runtime + textures | Very High | Unknown | public header/values |
| 7 | `XGCreateTextureComputer` | `xg_xs.dll` | BLOCKED_RESTRICTED_INFORMATION | B identity / D ABI | descriptor layouts, vtable | XG runtime + D3D12 placement | Very High | Unknown | resolve One/Series mismatch |
| 8 | `XMemGetWorkingSetStatistics` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | A ABI / B one field | struct, numeric flags, FALSE condition | statistics model | Medium | Unknown | released struct + documented failure |
| 9 | `XMemAllocDefault` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | A shape / D attributes | attribute bits, heap internals | default heap model | High | Unknown | released `heap.c`/attributes |
| 10 | `XMemFreeDefault` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | A signature / D semantics | invalid-free contract | default heap model | Medium | Unknown | released page |
| 11 | `XMemTransferMemory` | `xmem.dll` | BLOCKED_RESTRICTED_INFORMATION | B role / D ABI | everything | partition/persistence model | Very High | Unknown | released page + enum |
| 12–13 | both XAM entries | `xam.xex` | BLOCKED_INSUFFICIENT_EVIDENCE | D exact symbol; A for adjacent APIs | export identity, ABI, generation mapping | user/account/input stack | Very High | Unknown | authoritative Gen9 export identity |

## 3. Recommended M54 sequence

### Phase A — infrastructure (no registry changes)

1. **Synthetic guest harness extension.** Generalise the M52 four-import PE fixture into a reusable builder with symbolic import slots, expected return values and expected memory effects. No new CPU or dispatcher.
2. **Failure-path test matrix.** Consolidate the M46/M47/M52 failure-shim tests into one documented matrix so that future class-A candidates can be added mechanically.
3. **Trace diagnostics audit.** Confirm that `HleDispatch` records enough information (module, symbol, args, status, value, detail) for every partial shim without a schema change.

Acceptance: all existing tests still pass; no new Xbox API; no metric change.

### Phase B — evidence work (no registry changes)

4. **Monitor public sources** for a released `XMemVirtualAlloc` / `XMemAllocatePhysicalPages` reference page, numeric flag values, `XALLOC_ATTRIBUTES`, `XMEM_WORKING_SET_STATISTICS`, `XMEM_BASIC_INFORMATION`, and XAM Gen9 export identity.
5. **Document the class-B policy question.** If the project chooses to admit class-B failure contracts, write an explicit ADR amendment defining: which evidence qualifies, what subset may be implemented, what must remain opaque, and how registry status is reported. Only then reconsider ranks 1–2.

### Phase C — conditional implementation (only if Phase B authorises it and evidence improves)

6. If authorised: implement `XMemVirtualAlloc` as an opaque 5-word call returning NULL, with no guest writes, no flag decoding and no success claim; then `XMemAllocatePhysicalPages` as an opaque 3-word call returning FALSE. Both would be `PartiallyImplemented` with explicit evidence strings and guest-IAT tests.

**Do not** implement GPU, kernel, COM or XAM APIs in M54. **Do not** change `progress.json` for infrastructure or research work.

## 4. Test strategy per potential candidate

| Candidate | Unit tests | Dispatcher tests | Guest-IAT feasibility |
|---|---|---|---|
| `XMemVirtualAlloc` | arity 5, wrong arity, deterministic NULL, no guest writes | registry state/evidence | high — extend M52 fixture to 5 imports |
| `XMemAllocatePhysicalPages` | arity 3, wrong arity, deterministic FALSE | registry state/evidence | high — same fixture |
| Others | not applicable in M54 | not applicable | blocked by evidence/infrastructure |

## 5. Dependency graph (M53 state)

```mermaid
flowchart LR
    subgraph Existing
      GM[GuestMemory/GuestHeap]
      ABI[Microsoft x64 ABI]
      REG[Registry/Resolver/Dispatcher]
      COM[xHoly guest COM - not Xbox]
      TR[Trace schema v2]
    end
    subgraph Conditional
      VA[XMemVirtualAlloc - class B]
      AP[XMemAllocatePhysicalPages - class B]
    end
    subgraph Blocked
      NDA[XALLOC_ATTRIBUTES / structs / flags]
      GPU[Guest GPU device + MMU]
      USER[XUser/XGameRuntime identity]
      XAM[XAM Gen9 export identity]
    end
    VA --> GM
    VA --> ABI
    VA --> REG
    AP --> GM
    AP --> ABI
    AP --> REG
    VA -. blocked by .-> NDA
    AP -. blocked by .-> NDA
    GPU -. blocks .-> D3D12[XG/D3D12-XS APIs]
    USER -. blocks .-> XAM
    XAM -. blocks .-> XamEntries[XAM entries]
    REG --> TR
    COM -. infrastructure only .-> GI[GameInput - gate failed]
```

Independent candidates under current infrastructure: **none**. Under a class-B policy change: `XMemVirtualAlloc` and `XMemAllocatePhysicalPages` become independently implementable opaque shims.

## 6. Explicitly not recommended

- No FALSE/NULL/zero stub for an API whose documentation does not state that failure result.
- No PC D3D12 signature mapped to a `d3d12_xs.dll` export.
- No third-party reverse-engineered constant, ordinal or vtable.
- No `gameinput.dll!GameInputCreate` ordinal shim while import identity is class C.
- No registry rename of XAM entries without authoritative Gen9 export equivalence.

## 7. Handoff checklist for M54

- [ ] Read `M53-REASSESSMENT.md` and `SOURCES.md` first.
- [ ] Verify registry is still 24 entries / 2-7-2-13.
- [ ] Do not change `progress.json` or `src/progress.rs`.
- [ ] Only implement if a class-A reference page (or an explicit approved policy change) exists.
- [ ] Any new shim must use the existing dispatcher and have a guest-IAT test.
