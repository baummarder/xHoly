# M49 — Memory Safety and Guest Runtime

**Verification date:** 2026-11-29

## 1. Verified separation

| Layer | Implementation | Rule |
|---|---|---|
| xHoly `GuestHeap` | bump region at `XMEM_HEAP_BASE`, 8 GiB, per-allocation host `Vec` | xHoly-owned bookkeeping, not an Xbox title heap |
| Xbox title heap | absent | `XMemGetTitleHeap` returns NULL |
| Xbox guest address space | conceptual `regions::TITLE`, flat window + 16 GiB index | guest virtual addresses only |
| Host backing memory | `Vec<u8>` inside `GuestHeap`/`Memory` | never exposed to guests |

## 2. Lifecycle behavior confirmed

`alloc` rejects zero size, non-power-of-two alignment, region overflow and
the 1 GiB resident cap. `free` requires the exact base address; interior
addresses are `NotAllocated` and a second free is `DoubleFree`. Freed
allocations keep their record with state `Freed`, so `query`, `read`, `write`
and `validate_range` all reject use-after-free with `InvalidAddress`. There
is no reuse of freed space (monotonic bump cursor) — documented, not hidden.

Protection metadata (`ReadWrite`, `ReadOnly`, `NoAccess`) is enforced on
every access. `GuestMemory` trait adapters convert all failures to `None`
or `false` instead of panicking.

## 3. Guest-level proof

The M49 lifecycle guest allocates 64 bytes, writes and reads a marker
through `GuestSpace`, frees the exact pointer and returns a defined success
marker. A patched variant with a failed allocation produces a typed
`HleFailure` and never reaches the success marker.

## 4. No architectural change needed

Use-after-free and double-free detection already exist in `GuestHeap`; a new
"Xbox heap object" abstraction would claim a title heap that does not exist
and would duplicate the validated `GuestMemory` seam. Therefore M49 adds
tests and documentation only, not a new memory model.
