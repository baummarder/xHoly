# M39.7 — GameInput Integration Readiness

**Status:** readiness analysis; no GameInput API implemented
**Gate:** `docs/research/evidence-model.md` §5

## 1. Four-layer boundary (unchanged)

| Layer | Owner | Status |
|---|---|---|
| Guest GameInput API | Microsoft GDK | `gameinput.dll` module + `GameInputCreate` = `Unsupported` |
| xHoly internal input | `src/input/` | host-side model only, no guest handle |
| Host devices | `src/io/` | neutral scaffold, no real device wiring |
| Generic guest-COM foundation | `src/core/hle/com.rs` (M39) | implemented, xHoly-owned, **not** Xbox ABI |

M39 adds the reusable object/lifetime machinery. It does **not** make
GameInput compatible.

## 2. What the new COM foundation provides

- opaque `ComObjectId` and guest-heap interface cells (guest addresses only);
- `Iid` tags registered with evidence strings — **never a Microsoft GUID**;
- `AddRef`/`Release` with overflow/underflow and double-release protection;
- `query_interface` refusing unregistered IIDs;
- host methods keyed by `(Iid, index)`, never exposed to guest memory;
- bounded tables (64 objects, 8 interfaces, 64 methods);
- `xh_vm.com.dll` services dispatched through the single HLE runtime.

## 3. Gap matrix

| Required fact | Evidence class | Missing | Implementable now? |
|---|---|---|---|
| Factory signature (Windows) | A | Gen9 export equivalence | No |
| `IGameInput` IID bytes | D | all values | No |
| Vtable slot order | D | all indices | No |
| IUnknown method signatures | D | full signatures and HRESULTs | No |
| Reading/device layouts | D | structs, alignment, ownership | No |
| Callback interface | D | name, IID, vtable, threading | No |
| Timestamp unit/epoch | D | definition | No |
| Button/axis encoding | D (GameInput) / A (adjacent XInput only) | mapping for GameInput | No |
| Float-axis transport | D | HLE has no XMM path; GuestMemory struct layout needed | No |
| Host device source | A (scaffold) | real host sampling/hotplug | No |
| Guest COM handle model | A (xHoly) | only generic, no GameInput mapping | Foundation ready |

## 4. Interfaces / IIDs / vtables needed

Mirror `gameinput-interfaces.md` §3: `IGameInput`, `IGameInputReading`,
`IGameInputDevice`, callback sink, `IUnknown` base. **IID column contains
no values; none may be fabricated.** Method signatures are unknown.

## 5. Input event and device model gaps

`RegisterDeviceCallback` name only; no callback vtable, device lifecycle,
hotplug, timestamp semantics or reading ownership. `src/io/input.rs`
returns a neutral state; `src/io/hid.rs` enumerates nothing. A future host
input source must feed an xHolly-owned snapshot, never a guest pointer.

## 6. What stays Unknown / Unsupported

- `gameinput.dll` module and `GameInputCreate`: **Unsupported**.
- Any unlisted gameinput.dll symbol: module fallback → Unsupported, no value.
- `xam.xex`, `xg_xs.dll`, `d3d12_xs.dll`: unchanged (Unknown/Unsupported).
- `xh_vm.com.dll`: implemented, but explicitly **NOT an Xbox API** and
  excluded from the Xbox HLE compatibility rating.

## 7. Release gate checklist (from evidence-model §5)

1. All signature/parameter/return/semantics fields class A/B for exact Gen9 API — **fails** (IIDs/vtable D).
2. Existing Microsoft x64 ABI — **passes** generically; COM `this` mapping unevidenced.
3. Guest memory via `GuestMemory`/`GuestSpace` — **passes** via COM cells.
4. Typed failures, no fabricated success — **passes** (`ComError` → `HleFault::Com`).
5. Focused tests — **passes** for generic COM, **not** for GameInput.
6. Registry state change only after complete implementation — **enforced**; no change.

## 8. Verdict

GameInput remains architektonisch vorbereitet, aber **nicht implementiert**.
The next milestone should obtain citable IID/vtable evidence for a specific
version before any GameInput shim is written. Do not map xHoly test IIDs to
GameInput interfaces.

## 9. Regression contract

Xbox registry stays 7 modules / 21 entries with (0 Implemented,
2 PartiallyImplemented, 2 Unsupported, 17 Unknown). Single dispatcher,
single ABI, trace schema v1/v2 compatibility, M33–M38 suites green.
