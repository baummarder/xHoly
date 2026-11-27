# M38.4 — GameInput Research

**Status:** research complete; no registry state changed
**Scope:** `gameinput.dll!GameInputCreate`, GameInput device/input model

## 1. Public documentation found (verifiable URLs)

| Source | Content |
|---|---|
| `GameInputCreate` reference (`https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/input/gameinput/functions/gameinputcreate`) | `HRESULT GameInputCreate(IGameInput** gameInput)`; Nano-COM factory returning a per-process singleton; header `GameInput.h`, library `GameInput.lib` (v0) |
| `GameInputInitialize` reference | `HRESULT GameInputInitialize(REFIID riid, LPVOID* ppv)`; v3+ `GameInputCreate` is an inline wrapper; `E_NOINTERFACE` for unsupported versions |
| `IGameInput` interface (`.../interfaces/igameinput/igameinput`) | Derives from `IUnknown`; methods include `GetCurrentReading`, `RegisterDeviceCallback`, `FindDeviceFromId`, `GetCurrentTimestamp` |
| GameInput fundamentals (`.../features/common/input/overviews/input-fundamentals`) | Three primary interfaces: `IGameInput`, `IGameInputReading`, `IGameInputDevice`. "COM lite"/nano-COM: no `CoInitialize`, no aggregation, no cross-process marshalling |
| GameInput on Xbox consoles (`.../overviews/input-xbox`) | Runtime part of GDK GameOs.xvd; GDK headers provide v0 only; v1+ requires Microsoft.GameInput NuGet |
| `XInputOnGameInput` reference (`.../xinputongameinput/functions/xinputgetstate`) | `DWORD XInputGetState(DWORD, XINPUT_STATE*)` in `xgameruntime.lib`, Xbox One + Series |

## 2. Facts confirmed for the exact imported API

| Field | Finding |
|---|---|
| Module in xHoly registry | `gameinput.dll` — state `Unsupported` |
| Symbol | `GameInputCreate` |
| Signature | `HRESULT GameInputCreate(IGameInput** gameInput)` |
| Parameter | `gameInput` — receives the per-process `IGameInput` singleton (COM out-pointer) |
| Return | `HRESULT` (`S_OK` on success in v0; errors from runtime load failures / `E_NOINTERFACE` for version mismatch via `GameInputInitialize`) |
| Lifetime | Call once at startup; retain reference until shutdown; later calls AddRef the same singleton |
| Object model | Nano-COM: `IUnknown` vtable, no COM runtime, all objects agile, no cross-process marshalling |
| Platforms | Public docs list Windows, Xbox One family and Xbox Series consoles |
| Evidence class | **A** for the factory signature/semantics; **C** for the exact vtable layout and guest-visible interface IDs in a Gen9 guest |

## 3. Critical distinction: documented API vs implementable guest ABI

The signature is public and unambiguous, but a functioning HLE
implementation also needs:

1. the `IGameInput` vtable slot order and IIDs for the guest's API version;
2. `XINPUT_STATE`/`GameInputReading` guest structure layouts if those
   methods are called;
3. `HRESULT` values and guest-visible memory ownership for out-pointers;
4. the Microsoft x64 calling convention for COM methods (`this` in RCX,
   args after) — publicly documented for Windows, but mapping to the
   Gen9 guest's exact export must be evidenced.

None of (1)–(4) is present in this repository. The ordinal hint
("ScarlettX README ordinal #1") is **not** an ABI definition. Therefore
`GameInputCreate` stays `Unsupported`; dispatch returns a structured
value-less result.

## 4. Three-layer separation (required by M38)

| Layer | Owner | Status in xHoly |
|---|---|---|
| Guest GameInput API | Microsoft GDK / Xbox Game OS | `gameinput.dll` registry entry, `Unsupported` — no fake implementation |
| Internal xHoly input abstraction | This project | `src/input/` — `GamepadButton`, `GamepadAxis`, `GamepadState`, deadzone, mapping; host-only model |
| Host input devices | OS / winit / HID | `src/io/input.rs` and `src/io/hid.rs` are scaffolds (neutral state, empty enumeration); no real device wiring |

These layers must never be collapsed. Implementing `GameInputCreate` by
returning an xHoly-internal object pointer would fabricate a COM vtable and
a guest-visible handle.

## 5. Adjacent API note (does not change the registry)

`XInputGetState` is publicly documented for Xbox One/Series in
`xgameruntime.lib` with `XINPUT_STATE { DWORD dwPacketNumber;
XINPUT_GAMEPAD Gamepad; }` and gamepad bit masks (A = 0x1000, etc.). This is a
**different module and different symbol** from `xam.xex!XamInputGetState`
and from `gameinput.dll!GameInputCreate`. It is recorded here as future
research context, not as an implementation mandate.

## 6. Open questions / research gate

- Which GameInput API version does a target Gen9 title import (v0 vs v1+)?
- Exact IIDs/vtable order for the guest's version.
- Guest structure layouts for readings/devices.
- Whether the `gameinput.dll` import name matches the publicly documented
  GameInput library on console.

## 7. Conclusion

`GameInputCreate` is now **well documented but not implementation-ready**.
Evidence class A applies to the factory alone; readiness remains blocked on
vtable/layout evidence. Registry state stays `Unsupported`. No code change.
