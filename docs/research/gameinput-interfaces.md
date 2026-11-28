# M39.1 — GameInput Interface Research

**Status:** research only; no registry state changed
**Normative base:** `docs/research/evidence-model.md`, ADR 0001 decision 6
**Rule:** no IID, GUID or vtable slot may be invented.

## 1. Scope and four layers

| Layer | Owner | Evidence class | Guest-visible? |
|---|---|---|---|
| Windows GameInput | Microsoft (learn.microsoft.com) | A for factory, C/D for vtable details | No |
| Xbox Gen9 `gameinput.dll` | Microsoft GDK / Game OS | C for factory mapping, D for ABI | Yes (registry `Unsupported`) |
| xHoly internal input | `src/input/` (`GamepadButton`, `GamepadAxis`, `GamepadState`) | A as internal code | No |
| Host devices | `src/io/` (neutral `poll_gamepad`, empty HID enumeration) | A as scaffold | No |

These layers must never be collapsed. Returning an xHoly input object
pointer to a guest would fabricate a COM vtable and a guest handle.

## 2. Source inventory

| Source | Page type | Target | Restriction |
|---|---|---|---|
| `GameInputCreate` reference (`learn.microsoft.com/.../gameinputcreate`) | reference | Windows + Xbox One/Series in header requirements | Full vtable not included |
| `GameInputInitialize(REFIID, LPVOID*)` | reference | GDK 2510+ | No concrete IID value |
| `IGameInput` interface contents | reference | Windows + Xbox One/Series | Method **names** only, no signatures/slots |
| GameInput fundamentals | conceptual | Cross-platform | Object model (nano-COM) |
| GameInput on Xbox consoles | conceptual | Xbox | Version table (GDK v0, NuGet v1+) |
| `XInputGetState` / `XINPUT_STATE` | reference | Xbox One/Series (`xgameruntime.lib`) | Different DLL and symbol |

The evidence-model §4 treats Windows GDK material as class C for an Xbox
DLL export unless export equivalence is documented. Therefore the factory
signature is **documented but not Gen9-release-approved**.

## 3. Interface register

No concrete IID value exists anywhere in this repository (verified by
literal GUID sweep). The following table records what is known:

| Interface | Purpose | IID (evidenced?) | Methods (names only) | Signature / slot | Gen9 class |
|---|---|---|---|---|---|
| `IGameInput` | factory target; input stream singleton | **Unknown** | `GetCurrentReading`, `RegisterDeviceCallback`, `FindDeviceFromId`, `GetCurrentTimestamp`, … | **Unknown** | C/D |
| `IGameInputReading` | one input reading | **Unknown** | none recorded in repo | **Unknown** | D |
| `IGameInputDevice` | connected device | **Unknown** | none recorded in repo | **Unknown** | D |
| Device-callback sink | callback interface for device events | **Unknown** — name not even evidenced | **Unknown** | **Unknown** | D |
| `IUnknown` base | refcount/identity | **Unknown** | `QueryInterface`, `AddRef`, `Release` (names only) | **Unknown** | C |

**No slot indices are listed** because none are publicly evidenced in this
repository. Assuming standard COM slot order 0/1/2 would be an invention.

## 4. IID facts

| Fact | Class | Source |
|---|---|---|
| `GameInputInitialize(REFIID riid, LPVOID* ppv)` selects API version | A (Windows/GDK) | public reference |
| Unsupported version → `E_NOINTERFACE` | A (Windows/GDK) | public reference |
| Concrete `IGameInput` IID bytes for any version | **D** | none in repo |
| Concrete IID bytes for a Gen9 guest import | **D** | none in repo |

M39's `ComContext::Iid` values are explicitly xHoly-owned tags with evidence
strings — not Microsoft GUIDs.

## 5. Vtable facts

| Fact | Class |
|---|---|
| Interfaces derive from `IUnknown` | A/B (conceptual) |
| Interface pointers are agile; no COM runtime | B |
| Vtable slot order for any GameInput interface | **D** |
| Full method signature for any vtable method | **D** |
| Guest calling convention for a vtable call (`this` register) | C for Gen9 (public Win64 only) |

## 6. Calling convention cross-reference

Implemented and evidenced: `src/core/pipeline/abi.rs` (Microsoft x64:
RCX/RDX/R8/R9, 32-byte shadow space, stack args at RSP+40, RAX return).
Not evidenced for Gen9 guests: COM `this` in RCX, vtable function-pointer
layout in guest memory, XMM/float returns (`HleValue` has no float variant).

## 7. Event/device model

Only the name `RegisterDeviceCallback` is known. Callback vtable, device
add/remove semantics, unregister behaviour, timestamp units, button/axis
encoding and out-pointer ownership are all class D.

## 8. Open questions

1. Exact IIDs for the guest's GameInput version.
2. Vtable slot order and full method signatures.
3. `IUnknown` signatures and accepted IIDs.
4. Reading/device structure layouts and timestamp units.
5. Whether `gameinput.dll` imports match the public console library.
6. Float-axis transport into guest structures (no XMM path in HLE).

## 9. Conclusion

The factory is documented; the interfaces are not. GameInput stays
`Unsupported` with a value-less dispatch result. See
`gameinput-integration-readiness.md` for the gate checklist.
