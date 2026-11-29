# M53 — Reassessment of all 13 Unknown APIs

**Verification date:** 2026-11-29
**Method:** existing M51 dossiers read first; then fresh public-source sweep of docs.xbox.com, its API indexes, the NDA topic directory (public metadata only), Microsoft Learn, and official Microsoft GitHub samples. Class-C reverse-engineering was recorded as context only and never used for a release decision.

**Result:** no registry state, runtime code or progress value changed. All 13 entries remain `Unknown`.

## Summary table

| # | API | Module | Evidence (M53) | M53 verdict | M54 priority |
|---:|---|---|---|---|---|
| 1 | `XamUserGetSigninState` | `xam.xex` | D (A for XUser, C for 360) | BLOCKED_INSUFFICIENT_EVIDENCE | Watch only |
| 2 | `XamInputGetState` | `xam.xex` | D (A for XInput wrapper, C for 360) | BLOCKED_INSUFFICIENT_EVIDENCE | Watch only |
| 3 | `XMemAllocDefault` | `xmem.dll` | A callback shape / B role / D attributes | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 4 | `XMemFreeDefault` | `xmem.dll` | A signature / D semantics | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 5 | `XMemVirtualAlloc` | `xmem.dll` | B call shape/return / D ABI+flags | BLOCKED_RESTRICTED_INFORMATION | Conditional policy candidate |
| 6 | `XMemAllocatePhysicalPages` | `xmem.dll` | B call shape/BOOL return / D flags+PFN | BLOCKED_RESTRICTED_INFORMATION | Conditional policy candidate |
| 7 | `XMemTransferMemory` | `xmem.dll` | B existence/role / D ABI | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 8 | `XMemGetWorkingSetStatistics` | `xmem.dll` | A ABI / B one field / D layout+flags | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 9 | `XGCreateTextureComputer` | `xg_xs.dll` | B identity / D ABI | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 10 | `XGSuggestSwizzleMode` | `xg_xs.dll` | B identity / C snippet / D enums | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 11 | `D3D12XboxCreateDevice` | `d3d12_xs.dll` | B identity+Series usage+call shape / D ABI | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 12 | `D3D12ConfigureVirtualMemoryX` | `d3d12_xs.dll` | B identity / D ABI+MMU | BLOCKED_RESTRICTED_INFORMATION | Watch only |
| 13 | `D3D12SerializeVersionedRootSignature` | `d3d12_xs.dll` | B identity/family / D signature | BLOCKED_RESTRICTED_INFORMATION | Watch only |

## 1–2. XAM — `XamUserGetSigninState`, `XamInputGetState`

**New evidence:** public index sweep of 3,614 GDK / 7,571 API pages found **zero** `XAM` family entries; Microsoft Learn search API returns `{"count":0}` for both exact names; NDA directory (1,310 lines) has zero XAM entries. New adjacent class-A pages: [xuser-crossplatform](https://docs.xbox.com/build/core-features/common/user/xuser-crossplatform.md), [xusergetstate](https://docs.xbox.com/reference/system/xuser/functions/xusergetstate.md) (now also lists Steam Deck), [xgameruntimeinitialize](https://docs.xbox.com/reference/system/xgameruntimeinit/functions/xgameruntimeinitialize.md). Official porting guide maps **XInput→GameInput**, never XAM→Gen9.

**Verdict:** `BLOCKED_INSUFFICIENT_EVIDENCE` (unchanged). The gap is identity and absence of any Gen9 export surface — not merely NDA detail. **M54:** keep Unknown; correct `docs/research/xam.md` wording from "XUserGetSigninState family" to `XUserGetState` (documentation-only); re-audit only after a new GDK release adds an XAM/public Gen9 export entry.

## 3. `XMemAllocDefault`

**New:** only NDA-directory role wording, substantively identical to M51. No Microsoft sample uses the symbol. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** keep blocked; an always-NULL shim would fabricate failure on a host that can allocate. Require a released page or licence-cleared `heap.c`.

## 4. `XMemFreeDefault`

**New:** none; public page re-verified verbatim, still no platform line and no invalid-input contract. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. A `VOID` no-op would silently fabricate success. **M54:** keep blocked.

## 5. `XMemVirtualAlloc`

**New (class B):** three independent official Microsoft samples confirm the five-argument call and an explicit `if (!m_memory)` NULL failure check — [PerformanceTimersXbox.cpp](https://github.com/microsoft/Xbox-GDK-Samples/blob/b1e77b6ac10f95b07296025fda171ca2ddc42dbe/Kits/ATGTK/PerformanceTimersXbox.cpp), [TransientAllocator.cpp](https://github.com/microsoft/Xbox-GDK-Samples/blob/b1e77b6ac10f95b07296025fda171ca2ddc42dbe/Samples/Graphics/AdvancedESRAM/TransientAllocator.cpp), [FSR3FrameInterpolation.cpp](https://github.com/microsoft/Xbox-GDK-Samples/blob/b1e77b6ac10f95b07296025fda171ca2ddc42dbe/Samples/Graphics/AMDFidelityFX_FSR3FrameInterpolation/FSR3FrameInterpolation.cpp). No declaration, numeric flags or error codes. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** do not implement under current policy; if policy explicitly admits class-B failure contracts, reconsider as an opaque 5-word NULL-only shim with no guest writes and no flag decoding.

## 6. `XMemAllocatePhysicalPages`

**New (class B):** official samples establish a `BOOL` return, typed arguments (`ULONG_PTR` flags, in/out `PULONG_PTR` count, `PULONG_PTR` array) and observable failure — [PageAllocator.cpp](https://github.com/microsoft/Xbox-GDK-Samples/blob/b1e77b6ac10f95b07296025fda171ca2ddc42dbe/Samples/Graphics/AdvancedESRAM/PageAllocator.cpp), FSR3 sample. No flag values, PFN encoding or failure contract. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION` (+ missing MMU). **M54:** same conditional policy candidate as `XMemVirtualAlloc`; no success claim.

## 7. `XMemTransferMemory`

**New:** none. Sourcegraph over `microsoft/` repositories returns zero matches for the symbol; a third-party claim that Microsoft samples call it is false. Only NDA-directory role text and the `XLaunchNewGame` persistence remark exist. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** keep blocked; no ABI, enum values or documented failure condition.

## 8. `XMemGetWorkingSetStatistics`

**New (minor class B):** official sample [ffx_gdk.cpp](https://github.com/microsoft/Xbox-GDK-Samples/blob/b1e77b6ac10f95b07296025fda171ca2ddc42dbe/Kits/AMDTK/fidelityfx/src/backends/gdk/ffx_gdk.cpp) exposes one field name, `GameUsed`; struct layout remains gated; public function page still omits `BOOL` from its syntax block. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION` — a FALSE-only shim never populates the struct and the docs state no FALSE condition xHoly can truthfully satisfy. **M54:** record `GameUsed` as an evidence note only.

## 9. `XGCreateTextureComputer`

**New:** none for ABI; NDA directory still tags it Xbox One family while the registry uses the Series DLL — mismatch unresolved. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** no work; no public Series page exists for this factory.

## 10. `XGSuggestSwizzleMode`

**New (class C):** [DirectXTex issue #498](https://github.com/microsoft/DirectXTex/issues/498) contains a user-authored three-argument snippet with `XG_SUGGEST_SWIZZLE_MODE_FLAG_OPTIMIZE_FOR_PERFORMANCE`; not a Microsoft API declaration and not endorsed in the reply. Enum pages remain gated. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** record as a hint only; do not promote the call shape to a signature.

## 11. `D3D12XboxCreateDevice`

**New (class B, largest change):** official Microsoft samples use the exact symbol in **Xbox Series builds linked against `d3d12_xs.lib`** — [SimpleDeviceAndSwapChain.cpp](https://raw.githubusercontent.com/microsoft/Xbox-GDK-Samples/main/Samples/IntroGraphics/SimpleDeviceAndSwapChain/SimpleDeviceAndSwapChain.cpp) and [DirectML Device.cpp](https://raw.githubusercontent.com/microsoft/DirectML/master/DxDispatch/src/dxdispatch/Device.cpp) — with a four-argument call shape and explicit driver-mismatch error text. The M51 "unverified for Gen9" statement is superseded for **identity/generation**. **Verdict:** still `BLOCKED_RESTRICTED_INFORMATION` — parameter struct layout, numeric flags/HRESULTs, device IIDs/vtable and export ordinal remain restricted, and no guest device shim exists. **M54:** docs-only update; no failure shim (no documented satisfiable FALSE condition).

## 12. `D3D12ConfigureVirtualMemoryX`

**New:** none substantive; directory re-confirms Series role and the flags enum name; gated page returns 404. Third-party "32-byte config" analyses excluded. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** no work.

## 13. `D3D12SerializeVersionedRootSignature`

**New (class B):** public Xbox pages [D3D12_VERSIONED_ROOT_SIGNATURE_DESC](https://docs.xbox.com/reference/graphics/d3d12/structs/d3d12_versioned_root_signature_desc_public.md) and [D3D12SerializeRootSignature](https://docs.xbox.com/reference/graphics/d3d12/functions/d3d12serializerootsignature_public.md) name the exact function and the `d3d12_xs.h`/`d3d12_xs.lib` + Xbox One/Series family; the exact versioned-serialize page remains gated. **Verdict:** `BLOCKED_RESTRICTED_INFORMATION`. **M54:** docs-only update; do not infer the signature from PC docs.

## M52 failure-path precedent — does it extend?

**No.** The three M52 shims rested on **class A reference pages with explicit failure wording**. None of the 13 has such a page. `XMemVirtualAlloc` and `XMemAllocatePhysicalPages` now have class-B sample failure checks but no declarable ABI, numeric flags or documented failure *condition* — admitting them would be a policy change, not a precedent extension. `XMemAllocDefault`/`XMemFreeDefault` would fabricate outcomes; `XMemTransferMemory` has no observable failure result; `XMemGetWorkingSetStatistics` lacks a documented FALSE condition.

## Reassessment of the 11 non-Unknown entries

All classifications remain correct. New GameInput documentation ([GameInputCreate](https://docs.xbox.com/reference/input/gameinput/functions/gameinputcreate.md), [runtime files](https://docs.xbox.com/build/core-features/common/input/overviews/input-agility-redistributable.md), [version table](https://docs.xbox.com/build/core-features/common/input/overviews/input-xbox.md), [release notes](https://docs.xbox.com/announcements/gdk/release-notes.md)) names runtime files and version availability but **no PE import name or ordinal**; from v3 `GameInputCreate` is an inline wrapper, so a modern guest may not import it at all. This **strengthens** the M52 gate failure. `XInputGetState` remains a header-only wrapper over GameInput (`xgameruntime.lib`), not a `xam.xex` export. `XMemMakeTag` packing and `XMEM_BASIC_INFORMATION` remain class C/D. No status changed.
