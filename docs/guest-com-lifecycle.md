# Guest COM Object Lifecycle — M39

**Status:** implemented and tested (generic xHoly infrastructure)

## States

```text
  create_object(iid, refs>0)
          │
          ▼
     ┌─────────┐   AddRef    ┌─────────┐
     │ Active  │◄───────────►│ Active  │  (refs increases/decreases)
     └────┬────┘  Release    └─────────┘
          │ Release to 0
          ▼
     ┌─────────┐
     │Released │  cells freed, address map cleared
     └─────────┘
```

## Rules

1. `create_object` requires an evidenced IID, `initial_refs >= 1`, and
   capacity in the object table. It allocates one 8-byte guest-heap cell.
2. `add_ref` uses checked addition; overflow yields `RefCountOverflow`.
3. `release` uses saturating subtraction. At zero, **all** interface cells
   are freed, `by_addr` entries are removed and the object is marked
   `Released`.
4. Any use after the final release is an explicit error:
   - stale guest address → `InvalidInterface` (address no longer mapped);
   - object id → `Released` / `DoubleRelease`.
5. `query_interface` on a released object → `Released`; on an unknown
   IID → `UnknownIid`; on a missing interface → `NoInterface`.
6. `invoke` resolves the guest address first, then looks up the host
   callback by `(Iid, index)`. A released interface cannot invoke.

## Integer safety

- Object ids: start at 1; 0 is reserved; `wrapping_add(1).max(1)` avoids a
  zero id even after wraparound.
- Refcount: `u32` with `checked_add`; `saturating_sub` never underflows.
- Address arithmetic: guest cells are validated to be inside the guest
  heap range; `GuestHeap::free` validates exact allocation bases.

## Determinism

No host threads, no wall-clock, no global state. All tables are `BTreeMap`s
with explicit capacity limits (64 objects, 8 interfaces, 64 methods).
Identical call sequences produce identical ids, counts and errors.

## Guest ABI

`ComCreate/QueryInterface/AddRef/Release/Invoke` are exported as xHoly VM
service functions. The guest passes arguments via the existing Microsoft
x64 ABI; results arrive in `RAX`. No `HRESULT` is fabricated: failures
become `HleFault::Com` → structured dispatch failure and no return value.

## Tests

Unit tests (`com.rs`) and integration tests (`tests/guest_com_tests.rs`)
cover: initial refs, multiple refs, final release, double release, stale
addresses, unknown IIDs/methods, overflow, table bounds and synthetic
guest dispatch. All tests are device-independent and reproducible.

## Open questions

- Real Nano-COM `IUnknown` slot layout and exact HRESULT values remain
  unevidenced for Gen9; this module does not claim them.
- Vtable-style `call [this+slot]` thunks are a future architecture task.
