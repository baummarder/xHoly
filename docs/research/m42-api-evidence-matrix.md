# M42.2 — Xbox Gen9 API Evidence Matrix

**Status:** research; no registry state changed
**Verification date:** 2026-11-28

## Evidence classes (from `evidence-model.md`)

- **A** — direct, verifiable Xbox One/Series documentation or primary source.
- **B** — strong Xbox-specific evidence with traceable technical confirmation.
- **C** — indirect evidence, Windows analogy, partially confirmed.
- **D** — unconfirmed, NDA-dependent, or unknown implementation detail.

## Matrix

| API | Module/export | Best class | Gate #5 (all layouts) | Gate #6 (no critical unknown) | Verdict |
|---|---|---|---|---|---|
| `XMemAlloc` | `xmem.dll!XMemAlloc` | B shape / D attributes | **Fail** — `XALLOC_ATTRIBUTES` NDA | **Fail** — attribute bits, alignment guarantee, failure convention | Keep `PartiallyImplemented` |
| `XMemFree` | `xmem.dll!XMemFree` | B shape / D attributes | **Fail** — same NDA struct | **Fail** — allocator-origin contract open | Keep `PartiallyImplemented` |
| `GameInputCreate` | `gameinput.dll!GameInputCreate` | A factory (public) / C–D Gen9 | **Fail** — no IIDs, vtable slots, reading/device structs in repo | **Fail** — version, IIDs, layout, HRESULT all open | Keep `Unsupported` |
| `XInputGetState` | adjacent: `xgameruntime.lib` (not registered); registered `xam.xex!XamInputGetState` is Unknown | B adjacent / D registered | **Fail** — no Gen9 `xam.xex` layout | **Fail** — cross-module mapping prohibited by ADR 0001 | No implementation |
| `D3D12CreateDevice` | PC `D3D12.dll` (A) vs `d3d12_xs.dll` export (D) | A PC / D Xbox | **Fail** — device vtable, resources, commands unknown | **Fail** — export equivalence unverified, XS2 unsupported | Keep `Unsupported` |

## Per-API detail

### XMem
Public callback signatures (`XMEMALLOC_ROUTINE` / `XMEMFREE_ROUTINE`) are
documented for Xbox One/Series, and MIT `DirectXTex` shows the two-argument
call shape. The **`XALLOC_ATTRIBUTES` layout is access-restricted**.
`XALLOC_ALLOCATOR_IDS` became publicly documented (M47 correction), but it
only names one union member's value range and does not reveal the attribute
bit positions. xHoly records attributes verbatim and never decodes them;
alignment 16 and the 1 GiB cap are xHoly fallbacks, not Xbox behaviour. No
upgrade possible without inventing semantics.

### GameInput
`HRESULT GameInputCreate(IGameInput**)` is documented (class A) for the
public API. A literal GUID sweep found **no IIDs** anywhere in the repo;
vtable slot order, method signatures, reading/device structures and callback
model are class D. The M39–M41 COM/vtable seams make an implementation
architecturally possible but cannot supply evidence. Ordinal #1 is only a
hint, not an ABI definition.

### XInputGetState
Documented in `XInputOnGameInput.h` / `xgameruntime.lib` with
`XINPUT_STATE { DWORD dwPacketNumber; XINPUT_GAMEPAD Gamepad; }` and public
button masks. This is a **different module and symbol** from the registered
`xam.xex!XamInputGetState` (Xbox 360 Xenia ordinal `0x191`, excluded by
ADR 0001). Mapping one to the other would be a name-based guess across
module boundaries.

### D3D12
The public Win32 `D3D12CreateDevice(IUnknown*, D3D_FEATURE_LEVEL, REFIID,
void**)` targets `D3D12.dll` on Windows. `d3d12_xs.dll` export equivalence
is unverified; the console-specific `D3D12XboxCreateDevice` signature lives
only in restricted `d3d12_xs.h`. `src/core/hle/graphics.rs` is bookkeeping
only (`submit_draw`/`create_resource` always `Unsupported`). A host wgpu
context is not a guest device.

## Conclusion

**No candidate satisfies M42.4's six-criterion hard gate.** Zero APIs are
`Implemented`; only the two xmem shims remain `PartiallyImplemented`, bounded
by an NDA attribute layout. Per M42.6, the milestone uses the guest-execution
fallback instead of fabricating compatibility.
