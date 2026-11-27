# Milestone 38 — Xbox HLE Research & API Validation

**Status:** research complete; implementation states unchanged
**Verification date:** 2026-11-30
**Evidence:** `docs/research/*` (7 documents), `cargo test --workspace`

## Goal

Create a verifiable technical foundation for future Xbox HLE work without
inflating compatibility: exact research documents, a unified evidence model
and a readiness plan for M39.

## Phase status

| Phase | Status | Output |
|---|---|---|
| M38.1 XMem Research | Complete | `docs/research/xmem.md` |
| M38.2 XAM Research | Complete | `docs/research/xam.md` |
| M38.3 XG Research | Complete | `docs/research/xg.md` |
| M38.4 GameInput Research | Complete | `docs/research/gameinput.md` |
| M38.5 D3D12-XS Research | Complete | `docs/research/d3d12-xs.md` |
| M38.6 Evidence Validation | Complete | `docs/research/evidence-model.md` |
| M38.7 Implementation Readiness | Complete | `docs/research/m39-readiness.md` |

All deviations: none. M38 is documentation-only by design; no API was
implemented because no entry satisfies the release gate.

## Key verified facts

- **XMem**: `XMEMALLOC_ROUTINE` is `PVOID(SIZE_T Size, ULONGLONG Attributes)`
  with console platforms listed; `XALLOC_ATTRIBUTES` is NDA. The existing
  two-argument shims match the public shape; attributes stay undecoded.
- **XAM**: only Xbox 360 Xenia ordinals exist in-repo; ADR 0001 excludes
  them as Gen9 evidence. Both entries stay `Unknown`.
- **XG**: public samples use different names
  (`XGComputeOptimalTileMode`, `XGCreateTexture2DComputer`); exact imports
  are undocumented. Both entries stay `Unknown`.
- **GameInput**: `HRESULT GameInputCreate(IGameInput**)` is publicly
  documented (class A for the factory), but vtable/IID/structure layouts
  are not. `Unsupported` stays.
- **D3D12-XS**: public `D3D12CreateDevice` is a **Windows** API
  (`D3D12.dll`); Xbox-specific `d3d12_xs.dll` exports are restricted.
  No fake device was added.

## Evidence model

Classes A (direct and unambiguous), B (multiple reliable sources),
C (plausible hints), D (unknown). Only A/B for the **exact** Xbox API may
release an implementation. Platform weighting forbids treating Windows GDK
or Xbox 360 material as Gen9 ABI evidence.

## Repository changes

Seven research documents plus this milestone report and one validation
test. No registry state, no dispatcher, no ABI, no CPU, no GUI and no trace
schema changes. `progress.json` is unchanged: research is not counted as
Xbox compatibility. The README progress block remains byte-identical.

## README

M38 does not change the project status; no README rewrite was performed.
The research documents are linked from `docs/research/evidence-model.md`
and this report.

## Tests

All existing suites remain green; the new validation test asserts that
public documentation did **not** change the honest registry counts and
that a documented factory signature is not an implementation release.

## Limitations and M39 recommendation

No retail boot, no Xbox kernel ABI, no MMU, no GPU translation, no GDK.
M39 should prioritise GameInput vtable/layout research and XMem diagnostics
hardening rather than increasing the API count. See
[`docs/research/m39-readiness.md`](research/m39-readiness.md).
