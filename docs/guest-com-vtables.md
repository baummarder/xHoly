# Guest COM Virtual Tables — M40

**Status:** implemented (generic guest-side scaffolding, NOT an Xbox ABI)
**Source:** `src/core/hle/com.rs`, `src/core/pipeline/mod.rs`

## Model

```text
GuestInterfaceAddr ("this", 8-byte GuestHeap cell)
        │  holds a guest VA (vtable base)
        ▼
GuestHeap vtable block (slot_count × 8 bytes)
        │  each slot holds VTABLE_SLOT_SENTINEL (identity token)
        ▼
ComContext.vtable_slots[guest slot VA] → (ComObjectId, Iid, method index)
        ▼
ComContext.methods[(Iid, index)] → host callback (host-only)
```

The CPU intercepts a memory-indirect `FF /2 CALL` by the **address** of
the memory operand. It never reads slot contents. Guest code cannot
redirect a call by overwriting a slot token.

## Installation (host-controlled)

1. `ComCreate` creates the object and its 8-byte interface cell.
2. `HleRuntime::install_com_vtable(this, slot_count)` allocates the vtable
   from the same `GuestHeap`, writes sentinel tokens and the guest vtable
   address into the interface cell.
3. `GuestSession::register_com_vtable_slots(vtable, this, iid, indices)`
   registers `vtable + 8*index` as HLE slots and refreshes the CPU slot set
   atomically. Collisions with PE import slots are rejected.

xHoly never infers a vtable from guest memory contents.

## Dispatch path

`call [vtable + 8*index]` → CPU `StepOutcome::HleCall { slot_addr }` →
`GuestSession::dispatch` recognizes `SlotBinding::ComVtable` → existing
`read_hle_arguments` reads RCX (`this`) and user args → the registered
method index is injected from the binding table (never from guest memory) →
**single** `HleRuntime::dispatch("xh_vm.com.dll", "ComInvoke", args)` →
`ComContext::invoke_vtable` validates object/interface binding and calls
the host method → existing `write_return` writes `RAX`.

## ABI and honesty

- `this` in RCX follows the documented Microsoft x64 integer convention;
  it is recorded as an **xHoly registration policy**, not an evidenced Gen9
  COM ABI.
- Slot tokens and indices are xHoly-owned; no Microsoft IID, GUID, vtable
  slot order or HRESULT is defined.
- Failures are typed (`ComError` → `HleFault::Com` → `StopReason::HleFailure`).
  No fake success value is returned.
- The trace reuses `DiagnosticEvent::HleDispatch` with the guest addresses;
  schema v1/v2 import compatibility is unchanged.

## Safety

- Null/invalid interface addresses, stale slots, released objects, wrong
  object binding, unknown slots/IIDs and slot tampering all fail explicitly.
- All addresses are guest VAs inside the heap; no host pointers in guest
  memory, reports or traces.
- Bounded tables: 64 objects, 8 interfaces/object, 64 methods, 64 vtable
  slots; explicit overflow/underflow handling.

## Limitations

- Register-form `call rax` is not interceptable (memory-indirect only).
- `ComInvoke` forwards one user argument today; multi-arg vtable methods
  need a future service extension.
- No real Nano-COM/GameInput vtable is implemented or claimed.
