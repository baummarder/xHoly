# M38.7 — M39 Implementation Readiness

**Status:** plan only; no API implemented in M38
**Verification date:** 2026-11-30
**Input:** `docs/research/*`, `docs/xbox-hle-inventory.md`

## 1. Prioritisation criteria

1. Evidence quality (A/B before C/D)
2. Technical feasibility with existing architecture
3. Relevance for synthetic Xbox guest programs
4. Dependencies on other APIs
5. Testability

## 2. Readiness matrix

| Priority | API | Possible now? | Missing information | Internal dependencies | Tests needed | Guest ABI | Host abstractions | Verdict |
|---:|---|---|---|---|---|---|---|---|
| P0 | `XMemAlloc` / `XMemFree` | **Partially** (already) | `XALLOC_ATTRIBUTES` bit meanings (NDA); alignment guarantee; failure convention | `GuestHeap`, ABI, dispatcher | invalid args, double free, OOM, guest pointer use | RCX=size/pointer, RDX=attributes | existing heap | Keep partial; harden diagnostics only |
| P1 | `GameInputCreate` factory only | **No** | IIDs/vtable order, `IGameInputReading` layouts, span of supported versions | COM-style guest object model, input source | vtable calls, lifecycle, invalid IID | `this` in RCX, out-pointer in RDX (public x64) | `src/input` + host device source | **Blocked on research**; do not fake |
| P2 | `XMemAllocDefault` / `XMemFreeDefault` | **No** | Hook installation semantics, default allocator interaction, attributes | XMem heap, dispatcher | lifecycle with hooks | 2-arg shape known | existing heap | **Blocked on research** |
| P3 | `D3D12CreateDevice` (PC analog only) | **No** | Xbox export equivalence, device vtable, resource/command model | guest object model, guest memory, GPU seam | device lifecycle, resource refusal | COM-style x64 | `hle/graphics.rs` + wgpu host | **Blocked**; no fake device |
| P4 | `XMemVirtualAlloc`, physical pages | **No** | Parameter lists, flag values, constants | memory model beyond flat heap | mapping/protection tests | unknown | no MMU | **Blocked** |
| P5 | `Xam*`, `XG*`, remaining d3d12_xs | **No** | Signatures, ordinals, layouts | various | unknown | unknown | none | **Blocked** |

## 3. Highest-value honest work for M39

### 3.1 XMem diagnostics hardening (no status change)

- Extend dispatch details with allocation size and raw attribute word
  (already partly present from M35/M36).
- Add tests for zero size, non-power-of-two alignment policy, allocation
  beyond resident limit, interior-pointer queries and double free.
- Keep `PartiallyImplemented`; never decode attribute bits.

### 3.2 GameInput research continuation (documentation only until evidence)

- Obtain citable public IIDs/vtable order for the guest's GameInput version.
- Define a guest-facing object handle model that maps to a host input
  snapshot **without** exposing host pointers.
- Only after (1)+(2): implement the factory and a minimal read path in a
  separate milestone, with a synthetic guest calling through the IAT.

### 3.3 Guest object model seam (architecture, no Xbox claim)

A future `hle/com_object.rs` could model Nano-COM-style guest vtables
(`IUnknown`-like AddRef/Release/QueryInterface) as guest-visible structures.
This is reusable for GameInput and D3D12-XS but must remain a documented
abstraction until an exact Xbox ABI is evidenced.

## 4. Explicitly not recommended for M39

- Marking any further Xbox API `Implemented` or `Verified`.
- Returning fabricated `HRESULT`/status values for unknown APIs.
- Mapping xHoly VM services to Xbox DLL names.
- Implementing a fake D3D12 device because a host wgpu context exists.
- Using Xbox 360 ordinals as Gen9 function numbers.

## 5. Regression contract for M39

All of the following must remain true:

- registry: 7 modules / 21 entries with 0 Implemented, 2 Partial,
  2 Unsupported, 17 Unknown (until an actual implementation lands);
- `HleRuntime::dispatch` is the only dispatch path;
- one Microsoft x64 ABI implementation;
- trace schema v1 and v2 import compatibility;
- M33–M37 integration suites green.

## 6. Recommendation

M39 should focus on **research completion for GameInput vtable/layout** and
**XMem diagnostics hardening**, not on increasing the API count. Any
implementation must be gated by `docs/research/evidence-model.md` section 5.
