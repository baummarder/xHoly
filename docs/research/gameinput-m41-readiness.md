# M41.8 — GameInput Readiness after Dispatch Expansion

**Status:** research gate re-check; GameInput stays `Unsupported`

## What M41 adds technically

- 1..=14 user arguments can reach a registered COM host method, including
  Microsoft x64 stack arguments via the existing bounds-checked reader.
- Register-indirect calls to registered guest vtable slot addresses use the
  same validation and the single HLE dispatcher.
- Trace records the call form without a schema change.

## Evidence re-check

| Question | Evidence class | Change from M40 |
|---|---|---|
| `GameInputCreate` factory signature | A (Windows/GDK), C for Gen9 export | none |
| Concrete `IGameInput` IID bytes | D | none |
| Vtable slot order | D | none |
| Method signatures (reading/device/callback) | D | none |
| Structure layouts (reading/device/timestamps) | D | none |
| Xbox-specific version/module mapping | D | none |
| `this` in RCX | A (Windows x64), C for Gen9 COM | unchanged — xHoly policy only |
| HRESULT values | D | none — no fake success |

The expanded infrastructure can *hold* more arguments and call forms, but
it cannot supply missing evidence. No new GameInput API may be implemented.

## Verdict

`gameinput.dll!GameInputCreate` remains **Unsupported** with a value-less
dispatch result. No fake controller, event, IID or vtable was added.
A future implementation requires citable public IID/vtable/signature/layout
evidence for one concrete Gen9 version, then a separate registry-state
change with synthetic end-to-end tests through the M41 seam.

## Regression contract

Xbox registry stays 7 modules / 21 entries with (0 Implemented,
2 PartiallyImplemented, 2 Unsupported, 17 Unknown). xHoly VM services —
including `xh_vm.com.dll` — remain outside the Xbox compatibility rating.
Trace schema v1/v2 import compatibility and M33–M40 suites stay green.
