# M68 — Native Guest Memory & Execution Safety

**Status:** implemented and tested on Windows x86-64. Linux code paths are
reviewed but **NOT TESTED at runtime** in this environment.

## 1. Guest-memory permission model

`src/core/memory.rs` adds `GuestAccess { Read, Write, Execute, NoAccess }`,
`GuestRegion`, `GuestMemoryFault`, and `GuestMemoryMap`. The map is a policy
layer over the existing `GuestAddr` abstraction; it does not replace
`Memory`/`GuestSpace` and never exposes host pointers.

- `add_region()` checks bounds and rejects overlaps deterministically,
  naming the conflicting region.
- `check(addr, len, access)` uses checked addition, verifies that the whole
  range lies in one region, and compares permissions exactly.
- `set_access()` is the only mutation path and increments a transition
  counter, making changes auditable.

## 2. W^X lifecycle

Two audited native code paths exist:

| Path | Before | After M68 |
|---|---|---|
| `src/core/native.rs::ExecutableMemory` | RWX allocation | allocate RW, `write()`, `seal()` to RX, assert executable before `call`, free on drop |
| `src/core/execution_backend.rs::NativeCodePage` | already RW→RX | state is now the shared `CodePageState`, validated bytes before allocation |

No path allocates RWX. A failed protection transition returns a structured
error and the page is still released by `Drop`. Sealed pages reject writes.
`src/core/boot.rs` now seals its stub explicitly and reports protection
failures as a `BootStatus::Error`.

## 3. Eligibility and faults

`resolve_mode()` remains the central selection policy. `NativeBackend::execute`
now rejects malformed metadata (`invalid_metadata`) and empty/oversized byte
buffers **before** allocating executable memory. Unsupported programs still
select the interpreter; no speculative signal recovery is implemented.

`ExecutionError::GuestMemory(GuestMemoryFault)` keeps guest policy violations
distinct from host errors (`AllocationFailure`, `ProtectionFailure`,
`NativeFailure`). `native_hle_call_with_map()` checks guest pointer arguments
against `GuestMemoryMap` before delegating to the single existing dispatcher
through the shared `dispatch_checked()` core.

## 4. Platform notes

- Windows: `VirtualAlloc(PAGE_READWRITE)` → `VirtualProtect(PAGE_EXECUTE_READ)` → `VirtualFree(MEM_RELEASE)`.
- Linux: `mmap(PROT_READ|PROT_WRITE)` → `mprotect(PROT_READ|PROT_EXEC)` → `munmap`.
- The Linux implementation is present but untested here; cross-compilation is not runtime evidence.

## 5. Tests

- `tests/m68_guest_memory_tests.rs`: 5 tests (permissions, prohibited access,
  bounds/overflow/out-of-range, transitions, overlaps).
- `tests/m68_execution_safety_tests.rs`: 6 tests (W^X lifecycle, invalid
  metadata, interpreter fallback, map-aware boundary accept/reject, fault
  separation).
- Native module unit test for code-page sealing; existing M66/M67 suites kept.

## 6. Security assumptions and limitations

This is not a secure sandbox. Native execution covers only three synthetic
program kinds; arbitrary PE code is never mapped executable. No access
violation or segfault is caught or resumed. The permission map models policy
but does not change host page tables for interpreter memory. Guest faults
never expose host pointers. Retail compatibility is not claimed.
