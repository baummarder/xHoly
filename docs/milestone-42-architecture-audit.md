# M42.1 — Architecture & Git Audit

**Status:** audit complete
**Verification date:** 2026-11-28

## Git state

- Branch `main`, HEAD `09ed49f` (`feat(com): expand guest COM dispatch`).
- `git fetch origin` succeeded; `origin/main` at `59842de`; local branch
  is **4 commits ahead** (M38–M41), no divergence.
- `Install.md` and `.vscode/settings.json` are uncommitted user files and
  were neither modified nor staged.
- No push, reset, rebase, force-push or merge was performed.

## Registry / progress state (verified)

- Xbox registry: 7 modules / 21 entries — **0 Implemented,
  2 PartiallyImplemented (`XMemAlloc`, `XMemFree`), 2 Unsupported,
  17 Unknown** (`src/core/hle/mod.rs`, enforced by
  `tests/xbox_hle_inventory_tests.rs`).
- `progress.json`: HLE 75.0 %, overall 60.2 %, verification date
  2026-11-30. xHoly VM services — including the M39–M41 COM infrastructure —
  are outside the Xbox compatibility rating.

## M37–M41 documentation reviewed

`docs/xbox-hle-inventory.md`, `docs/research/*` (xmem, xam, xg, gameinput,
d3d12-xs, evidence-model, m39/m40/m41 readiness), `docs/milestone-37.md`
through `docs/milestone-41.md`, `docs/guest-com*.md`. All consistently state:
no Xbox Gen9 API is implemented; generic COM scaffolding is not Xbox
compatibility; GameInput stays `Unsupported`.

## Code state reviewed

- `src/core/hle/`: registry (data-only), resolver, runtime (single
  dispatcher with bounded failure/dispatch logs), xmem heap, kernel/system
  VM services, generic COM/vtable context.
- `src/core/pipeline/`: guest session, existing Microsoft x64 ABI reader,
  single HLE dispatch path, M34 trace schema v2 (v1 import compatible).
- `src/core/cpu/x64.rs`: bounded x86-64 subset; M41 opt-in register-call
  targets; no second CPU layer.

## Outcome

No architecture change is required for M42. The evidence gate (M42.4)
fails for every Xbox candidate, so the milestone follows the documented
M42.6 fallback: two tightly related, publicly documented guest-execution
extensions (SHL/SHR by immediate and by CL) in the existing CPU interpreter.
