# M51 — Xbox HLE Research Dossiers

This directory contains the complete M51 investigation of every Xbox HLE registry entry currently classified `Unsupported` or `Unknown`.

**Research only.** No API was implemented, no registry state changed, and no progress value changed in M51.

## Entry points

- [Registry audit and exact research checklist](registry-audit.md)
- [Research summary, final matrix and implementation order](research-summary.md)
- [Evidence model](../evidence-model.md) — class A/B/C/D definitions and release gate

## Dossier index

### `xam.xex`
- [XamUserGetSigninState](xam/xam-user-get-signin-state.md)
- [XamInputGetState](xam/xam-input-get-state.md)

### `xmem.dll`
- [XMemAllocDefault](xmem/xmem-alloc-default.md)
- [XMemFreeDefault](xmem/xmem-free-default.md)
- [XMemVirtualAlloc](xmem/xmem-virtual-alloc.md)
- [XMemAllocatePhysicalPages](xmem/xmem-allocate-physical-pages.md)
- [XMemFreePhysicalPages](xmem/xmem-free-physical-pages.md)
- [XMemMapPhysicalPages](xmem/xmem-map-physical-pages.md)
- [XMemMapPhysicalPagesScatter](xmem/xmem-map-physical-pages-scatter.md)
- [XMemTransferMemory](xmem/xmem-transfer-memory.md)
- [XMemGetWorkingSetStatistics](xmem/xmem-get-working-set-statistics.md)

### M64 addition — class-A failure path
- [XMemCreateWin32Heap](xmem/xmem-create-win32-heap.md) (implemented: documented NULL failure)

### `xg_xs.dll`
- [XGCreateTextureComputer](xg_xs/xg-create-texture-computer.md)
- [XGSuggestSwizzleMode](xg_xs/xg-suggest-swizzle-mode.md)

### `d3d12_xs.dll`
- [D3D12XboxCreateDevice](d3d12_xs/d3d12-xbox-create-device.md)
- [D3D12ConfigureVirtualMemoryX](d3d12_xs/d3d12-configure-virtual-memory-x.md)
- [D3D12SerializeVersionedRootSignature](d3d12_xs/d3d12-serialize-versioned-root-signature.md)
- [D3D12CreateDevice](d3d12_xs/d3d12-create-device.md)

### `gameinput.dll`
- [GameInputCreate](gameinput/game-input-create.md)

## Evidence rules

| Class | Meaning | Release? |
|---|---|---|
| A | direct official documentation of the exact Xbox API and platform | yes if all required fields A/B |
| B | multiple reliable sources covering signature and main semantics | yes for covered subset |
| C | third-party reverse engineering, Windows analogy, adjacent API | **no** |
| D | NDA-restricted, incomplete or unverifiable | **no** |

Every dossier separates verified facts, inference and unknowns, and ends with exactly one eligibility decision: `READY_FOR_M52`, `READY_WITH_LIMITATIONS`, `BLOCKED_INSUFFICIENT_EVIDENCE`, `BLOCKED_RESTRICTED_INFORMATION`, or `NOT_APPLICABLE`.
