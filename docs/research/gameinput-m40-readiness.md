# M40.10 — GameInput Readiness after Guest Virtual Dispatch

**Status:** readiness re-check; GameInput unchanged (`Unsupported`)
**Normative base:** `evidence-model.md` §5, `gameinput-interfaces.md`

## 1. What M40 adds technically

- `ComContext.install_vtable` provides a guest-heap vtable with opaque slot
  tokens and a host-side slot → `(object, iid, index)` map.
- `GuestSession.register_com_vtable_slots` turns those slot addresses into
  HLE transition points without CPU changes.
- `ComVtable` bindings inject the method index from host metadata; guest
  slot contents cannot redirect dispatch.
- `invoke_vtable` validates the `this` address against the slot's object
  and interface identity.

## 2. Interface representation possibility

| Interface | Technically representable? | IID evidenced? | Slots evidenced? | Methods evidenced? |
|---|---|---|---|---|
| `IGameInput` | Yes, as xHolly-owned tag | **No** | **No** | Names only |
| `IGameInputReading` | Yes, as tag | **No** | **No** | No |
| `IGameInputDevice` | Yes, as tag | **No** | **No** | No |
| Callback sink | No — name/IID/vtable unknown | **No** | **No** | No |
| `IUnknown` base | Partially (conceptual) | **No** | **No** | Names only |

"Technically representable" means the generic COM machinery can hold an
opaque tag; it does **not** mean the Xbox interface is known.

## 3. Missing evidence (unchanged from M39)

- Concrete IID bytes for any GameInput version (class D).
- Vtable slot order and full method signatures (class D).
- `IUnknown` method signatures / HRESULT values (class D).
- `GameInputReading` / `GameInputDevice` structure layouts, timestamp units,
  button/axis encoding and out-pointer ownership (class D).
- Confirmation that `gameinput.dll` imports equal the public console library
  (class D).
- Float/XMM axis transport (HLE has no float value; no evidenced struct).
- Host device source (`src/io` remains a neutral scaffold).

## 4. Xbox-specific differences still unclear

Windows GameInput and Xbox GameInput share documented names, but Gen9
module naming, version selection (GDK v0 vs NuGet v1+), and any console-only
extension are not evidenced in this repository. Windows-COM `this` in RCX
remains a general x64 convention, **not** a confirmed Xbox guest ABI.

## 5. Verdict

The M40 vtable seam makes a future GameInput implementation *architecturally*
possible but does not change its evidence status:
`gameinput.dll!GameInputCreate` stays **Unsupported** and all unlisted
symbols stay value-less. No fake controller, event or HRESULT was added.

## 6. Gate for implementation

Before any GameInput shim: (1) citable public IID/vtable evidence for one
exact version, (2) guest structure layouts for readings/devices, (3) a
guest-facing handle model with no host pointers, (4) a float/struct path if
axes are returned, (5) focused tests through the M40 vtable seam, and
(6) a separate registry-state change only after full implementation.

## 7. Regression contract

Xbox registry: 7 modules / 21 entries, (0, 2, 2, 17). `xHolly VM services
(including `xh_vm.com.dll`) remain outside the Xbox compatibility rating.
Trace schema v1/v2 import compatibility and M33–M39 suites stay green.
