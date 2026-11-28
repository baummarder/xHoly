# Guest COM Foundation — M39

**Status:** implemented (generic infrastructure, NOT an Xbox API)
**Verification date:** 2026-11-28
**Source:** `src/core/hle/com.rs`, `src/core/hle/runtime.rs`

## Purpose

Provide one reusable object model for future HLE modules that need
Nano-COM-like interfaces. It is deliberately generic: no Microsoft IID,
GUID, vtable order or HRESULT convention is encoded.

## Architecture

```text
Guest code (PE32+ IAT call)
        │  RCX=guest interface addr, RDX/R8/R9 args
        ▼
existing Microsoft x64 ABI (pipeline/abi.rs)
        │
        ▼
HleRuntime::dispatch  →  xh_vm.com.dll!ComCreate|QueryInterface|AddRef|Release|Invoke
        │
        ▼
ComContext  ── resolves guest addr → (ComObjectId, Iid)
        │
        ├── object table (bounded, opaque IDs)
        ├── IID registry (xHoly-owned tags + evidence)
        └── host methods keyed by (Iid, index)
```

### Data structures

| Type | Meaning | Guest-visible? |
|---|---|---|
| `ComObjectId` | opaque internal identity (`0` reserved) | No |
| `Iid` | xHoly-owned interface tag | No (passed as integer argument only) |
| `GuestInterfaceAddr` | 8-byte cell address inside `GuestHeap` | Yes — a guest VA |
| `ComObject` | primary IID, interface map, refcount, state | No |
| `ComContext` | bounded object/address/method/IID tables | No |
| `ComError` | typed failure (never a fabricated HRESULT) | No |

### Guest/host boundary

- Interface cells are allocated with `GuestHeap::alloc(8, 8, 0)`; only the
  **guest address** is returned in `RAX` via `HleValue::Unsigned`.
- `by_addr` maps guest addresses back to opaque object identity.
- Host callbacks live in `ComContext.methods`; no function pointer is ever
  written into guest memory or a report.
- `GuestSpace` continues to route memory access; no second memory system.

## Interface resolution

`register_iid(iid, evidence)` admits only explicitly documented tags.
`query_interface(id, iid)` refuses unregistered IIDs (`UnknownIid`) and
interfaces the object does not implement (`NoInterface`). Multiple
interfaces per object keep the same `ComObjectId`.

## Errors

`ComError` covers table capacity, unknown IID/interface/method, invalid
guest addresses, released objects, double release, refcount overflow and
cell-allocation failure. It maps to `HleFault::Com` so the existing pipeline
produces a structured `StopReason::HleFailure` with no fake return value.

## ABI integration

All five services are registered in `HleRuntime::with_xh_vm()` under
`xh_vm.com.dll` with evidence "NOT an Xbox API". They use the existing
`read_hle_arguments` (RCX/RDX/R8/R9) and `write_return` path; no second
calling convention and no new dispatcher.

## Tests

`src/core/hle/com.rs` unit tests cover creation, resolution, multiple
interfaces, AddRef/Release/double-release, overflow, host-method separation
and table bounds. `tests/guest_com_tests.rs` covers dispatcher-level
lifecycle, typed failures, bounded tables and a source-generated guest
calling `ComCreate` through its IAT slot.

## Limitations / future work

- No real vtable thunks: guests call HLE service exports, not `[this+slot]`.
- No Xbox IIDs/vtables/HRESULTs; none may be added without class A/B evidence.
- No host device wiring; generic COM is not GameInput.
- Host methods are deterministic stateless test doubles.

See `docs/guest-com-lifecycle.md` and
`docs/research/gameinput-integration-readiness.md`.
