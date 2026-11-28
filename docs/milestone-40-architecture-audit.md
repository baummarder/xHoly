# M40.1 — Guest-COM Architecture Audit (M39 State)

**Status:** audit complete; findings implemented where justified
**Verification date:** 2026-11-28

## Audit findings

| Area | M39 state | M40 action |
|---|---|---|
| `GuestInterfaceAddr` | opaque guest VA, 8-byte `GuestHeap` cell, contents never written | unchanged; vtable pointer now written as a **guest VA** |
| `ComObjectId` resolution | `by_addr` map to `(id, iid)`; ids never reused in practice | added explicit `IdExhausted` guard design; `UnknownObject` error |
| IID registration | `Iid(u64)` xHoly-owned tag with evidence string | unchanged — no Microsoft GUID introduced |
| Interfaces per object | `BTreeMap<Iid, GuestInterfaceAddr>`, shared object identity | unchanged |
| Method representation | host `fn(&[u64]) -> Result<u64, ComError>` keyed `(Iid, index)` | unchanged; vtable now maps slots to these host methods |
| Guest args | existing `read_hle_arguments` (RCX/RDX/R8/R9, shadow space, stack) | reused unchanged; `this` in RCX documented as xHoly registration policy |
| Return values | `HleValue` → `hle_value_as_u64` → `RAX` | reused unchanged |
| Error mapping | `ComError` → `HleFault::Com` → `DispatchFailure` → `StopReason` | unchanged; added `RefCountUnderflow` |

## Critical finding: `release()` underflow

The M39 `release()` used `saturating_sub(1)`. A logically dead but still
`Active` object with `refs == 0` (constructible only via future ownership
transfer or direct record manipulation) would silently perform a final
release and return `Ok(0)`. This is now replaced by `checked_sub(1)` with
an explicit `ComError::RefCountUnderflow(id)`. An added unit test drives
the public API to zero and asserts that a further release is an explicit
`DoubleRelease`. Double release of an already-released object was already
caught by the `state != Active` guard.

Additional taxonomy fix: a previously unallocated/forged object id now
yields `ComError::UnknownObject` rather than being mislabeled `Released`.

## CPU and HLE slot audit

- `FF /2 CALL r/m64` already decodes register and memory forms.
- The HLE check is an address membership test on the computed memory
  operand address (`x64.rs`); slot contents are never read. Therefore a
  guest vtable call can be intercepted **without CPU changes** once the
  slot addresses are registered.
- `StepOutcome::HleCall` carries only the slot address; the pipeline has
  the metadata needed to bind it to an import or a COM vtable slot.
- Register-form `call rax` is **not** interceptable — documented boundary.
- Failed transitions leave the pushed return frame; benign while `run`
  stops immediately; documented if resume support is ever added.

## VTable representation decision

The guest vtable is an ordinary `GuestHeap` allocation: `slot_count * 8`
bytes with `VTABLE_SLOT_SENTINEL` tokens. The interface cell holds the
**guest vtable address**. The authoritative slot → `(object, iid, index)`
map is host-side (`ComContext.vtable_slots`). Interception is keyed by
guest slot address; tampering with slot contents cannot redirect dispatch.
No host function pointer is ever placed in guest memory.

## Honesty boundary

Slot tokens, registration policy and `this`-in-RCX are xHoly scaffolding
under the documented Microsoft x64 free-function convention. No Gen9 COM
ABI, IID, vtable order or HRESULT is claimed. `gameinput.dll!GameInputCreate`
stays `Unsupported`; Xbox registry stays 7 modules / 21 entries with
0 Implemented / 2 Partial / 2 Unsupported / 17 Unknown.
