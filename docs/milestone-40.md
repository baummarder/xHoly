# Milestone 40 — Guest Virtual Dispatch & COM Method Calls

**Status:** generic virtual dispatch implemented; GameInput unchanged
**Verification date:** 2026-11-28
**Evidence:** `tests/guest_vtable_tests.rs`, `src/core/hle/com.rs`,
`src/core/pipeline/mod.rs`, `docs/milestone-40-architecture-audit.md`

## Goal

Give xHoly a reusable, safe path for guest-COM virtual method calls that
uses the existing CPU, ABI, memory façade and single HLE dispatcher —
without claiming any Xbox COM ABI.

## Phase status

| Phase | Status | Result |
|---|---|---|
| M40.1 Architecture audit | Complete | `docs/milestone-40-architecture-audit.md`; underflow/taxonomy fixes applied |
| M40.2 Guest VTable architecture | Complete | Guest-heap vtable with sentinel tokens, host-side slot map |
| M40.3 Virtual method resolution | Complete | `resolve_vtable_slot`, `invoke_vtable` with object binding check |
| M40.4 Controlled dispatch | Complete | `SlotBinding::ComVtable` → single `HleRuntime::dispatch` |
| M40.5 Guest ABI | Complete | Existing Microsoft x64 path; `this` in RCX documented as xHoly policy |
| M40.6 Memory safety | Complete | null/stale/released/tampered/overflow cases covered |
| M40.7 CPU integration | Complete as seam | No CPU change needed: address-based `FF /2` HLE interception reused |
| M40.8 Synthetic programs | Complete | 6 integration tests (A–F scenarios) |
| M40.9 Trace integration | Complete | Reused `HleDispatch` event; no schema bump |
| M40.10 GameInput readiness | Complete | `docs/research/gameinput-m40-readiness.md` |
| M40.11 Regression/docs | Complete | M33–M39 suites green; 4 new/updated docs |

## Implemented infrastructure

- `ComContext`: vtable allocation in the **same** `GuestHeap`; slots hold
  `VTABLE_SLOT_SENTINEL` tokens, never host function addresses.
- `SlotBinding::{Import, ComVtable}` replaces the bare import index;
  existing import behaviour is byte-for-byte unchanged.
- `GuestSession::register_com_vtable_slots` atomically registers slot VAs
  and refreshes the CPU slot set; collisions are rejected.
- Method index and `this` binding are injected from host metadata, not
  read from guest-controlled slot contents.
- `release()` now uses `checked_sub` with `RefCountUnderflow`; unallocated
  ids produce `UnknownObject`.

## Honest boundaries

Generic COM and vtable scaffolding is **not an Xbox API**. No Microsoft
IID, GUID, vtable slot order, HRESULT or GameInput device was added.
`gameinput.dll!GameInputCreate` remains `Unsupported`. Xbox registry stays
7 modules / 21 entries with 0 Implemented, 2 Partial, 2 Unsupported,
17 Unknown. Overall progress unchanged.

## Limitations

Register-form `call rax` is not interceptable (memory-indirect only);
`ComInvoke` forwards one user argument today; failed transitions leave the
pushed frame (benign while `run` stops immediately). Real Nano-COM vtables
need class A/B evidence for a concrete Gen9 API.

## M41 recommendation

If evidence is obtained: implement one concrete GameInput interface version
with documented IID/vtable through the M40 seam. Otherwise extend the
seam to multiple user arguments and add a controlled register-indirect CALL
transition — still without any Xbox API claim.
