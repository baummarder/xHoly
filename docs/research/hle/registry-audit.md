# M51/M53 — HLE Registry Research Audit

**Status:** research scope authority, re-verified for M53
**Verification date:** 2026-11-29
**Source of truth:** `src/core/hle/mod.rs::HleRegistry::with_known_entries()` (read directly, not from milestone reports)

**M53 re-verification:** the M52 tally is confirmed exactly — 24 entries, 2 Implemented / 7 Partial / 2 Unsupported / 13 Unknown. The 13 Unknown entries are distributed XAM 2, XMem 6, XG 2, D3D12-XS 3, matching the expected distribution. M53 investigates exactly these 13; no runtime source was changed.

**M64 update (2026-11-30):** one new class-A entry was added from a public official console page: `xmem.dll!XMemCreateWin32Heap` (`HANDLE(ULONGLONG, PVOID)`, documented NULL failure). It is `PartiallyImplemented` with `AbiKnowledge::Verified`. Current registry: **25 entries — 2 Implemented / 8 Partial / 2 Unsupported / 13 Unknown**. Progress values are unchanged. See [`xmem/xmem-create-win32-heap.md`](xmem/xmem-create-win32-heap.md).

## 1. Registry tally

At M51 (research baseline): 2 Implemented / 4 Partial / 2 Unsupported / 16 Unknown.

After M52 implementation:

| State | Count |
|---|---:|
| Implemented | 2 |
| PartiallyImplemented | 7 |
| Unsupported | 2 |
| Unknown | 13 |
| **Total** | **24** across 7 modules |

Three entries moved from Unknown to PartiallyImplemented in M52 (the documented XMem physical-page failure paths). No entry became Implemented. **M51 research scope = 2 Unsupported + 16 Unknown = 18 entries.**

## 2. Complete research checklist

Evidence strings quoted verbatim from `mod.rs`. No entry is excluded for difficulty.

| # | Module | API | State | Current evidence string | Existing tests |
|---:|---|---|---|---|---|
| 1 | `xam.xex` | `XamUserGetSigninState` | Unknown | "Xbox 360 XAM ordinal 0x210 (Xenia table); no verified Series X\|S signature (ADR 0001)" | `tests/xbox_hle_inventory_tests.rs` (Unknown dispatch, no value) |
| 2 | `xam.xex` | `XamInputGetState` | Unknown | "Xbox 360 XAM ordinal 0x191 (Xenia table); no verified Series X\|S signature (ADR 0001)" | same |
| 3 | `xmem.dll` | `XMemAllocDefault` | Unknown | "no public interface documentation found; GDK reference pages are access-restricted" | same |
| 4 | `xmem.dll` | `XMemFreeDefault` | Unknown | "no public interface documentation found; GDK reference pages are access-restricted" | same |
| 5 | `xmem.dll` | `XMemVirtualAlloc` | Unknown | "public GDK memory page describes the contract (VirtualAlloc-like plus an XMemFlags field) but publishes no parameter list or flag values" | same |
| 6 | `xmem.dll` | `XMemAllocatePhysicalPages` | Unknown | "public GDK memory page describes 64 KiB physical-page semantics but publishes no signature" | same |
| 7 | `xmem.dll` | `XMemFreePhysicalPages` | **PartiallyImplemented (M52)** | public class-A `BOOL(ULONG_PTR, PULONG_PTR)`; FALSE failure path implemented, no count write (by-value/remark conflict); success path not implemented | `tests/m52_physical_page_tests.rs` + inventory |
| 8 | `xmem.dll` | `XMemMapPhysicalPages` | **PartiallyImplemented (M52)** | public class-A `PVOID(PVOID, ULONG_PTR, PULONG_PTR)`; NULL failure path implemented; success path not implemented | `tests/m52_physical_page_tests.rs` + inventory |
| 9 | `xmem.dll` | `XMemMapPhysicalPagesScatter` | **PartiallyImplemented (M52)** | public class-A `BOOL(PVOID*, ULONG_PTR, PULONG_PTR)`; FALSE failure path implemented; no GetLastError invented | `tests/m52_physical_page_tests.rs` + inventory |
| 10 | `xmem.dll` | `XMemTransferMemory` | Unknown | "no public documentation found for the Gen9 interface" | same |
| 11 | `xmem.dll` | `XMemGetWorkingSetStatistics` | Unknown | "public GDK memory page describes the role (in-use footprint query) but publishes no signature" | same |
| 12 | `xg_xs.dll` | `XGCreateTextureComputer` | Unknown | "no public documentation for this exact symbol (Microsoft samples use XGCreateTexture2DComputer); third-party reverse-engineering sources disagree on the interface" | same |
| 13 | `xg_xs.dll` | `XGSuggestSwizzleMode` | Unknown | "no public documentation for this exact symbol (Microsoft samples use XGComputeOptimalSwizzleMode); third-party reverse-engineering sources disagree on the interface" | same |
| 14 | `d3d12_xs.dll` | `D3D12XboxCreateDevice` | Unknown | "signature exists only in the access-restricted GDK header d3d12_xs.h; no public documentation found" | same |
| 15 | `d3d12_xs.dll` | `D3D12ConfigureVirtualMemoryX` | Unknown | "no public documentation found for the Gen9 interface" | same |
| 16 | `d3d12_xs.dll` | `D3D12SerializeVersionedRootSignature` | Unknown | "a same-named PC D3D12 API is publicly documented, but equivalence of the d3d12_xs.dll export is unverified" | same |
| 17 | `d3d12_xs.dll` | `D3D12CreateDevice` | Unsupported | "public PC D3D12 API name; xHoly has no guest device shim (see src/core/hle/graphics.rs)" | Unsupported dispatch, no value |
| 18 | `gameinput.dll` | `GameInputCreate` | Unsupported | "ScarlettX README (verified ordinal #1); xHoly has no shim" | Unsupported dispatch, no value |

## 3. Existing ABI metadata

None of the 18 entries has registered ABI metadata. `HleRuntime::implementation_arity()` returns `None`; `GuestSession::dispatch()` therefore uses arity 0 and reads no guest arguments for these symbols. Dispatch returns `DispatchStatus::Unknown` or `Unsupported` with `value: None`.

## 4. Architecture constraints for any future implementation

- One registry, one resolver, one dispatcher; no parallel path.
- Microsoft x64 ABI: RCX/RDX/R8/R9 then stack at `[RSP+40+8*(i-4)]`; max 16 HLE args.
- Guest memory only through `GuestMemory`/`GuestSpace`; host pointers never returned.
- Typed `HleFault` failures; no fabricated success.
- Class C (third-party RE / Windows analogy) and class D (NDA) never justify release.
- `xh_vm.*` services are not Xbox APIs; no Xbox title heap exists.

## 5. Research output index

| Module | Directory |
|---|---|
| `xam.xex` | [`xam/`](xam/) |
| `xmem.dll` | [`xmem/`](xmem/) |
| `xg_xs.dll` | [`xg_xs/`](xg_xs/) |
| `d3d12_xs.dll` | [`d3d12_xs/`](d3d12_xs/) |
| `gameinput.dll` | [`gameinput/`](gameinput/) |
| Summary | [`research-summary.md`](research-summary.md) |

M51 changes **no registry state and no progress value**.
