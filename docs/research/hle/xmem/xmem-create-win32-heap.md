# `xmem.dll!XMemCreateWin32Heap` — M64 class-A failure path

**Status:** implemented (documented failure path only)
**Verification date:** 2026-11-30
**Evidence class:** A (public official console documentation)

## 1. Purpose

Creates a Win32 heap backed by a title partition, a tools partition or an
in-place committed block. xHoly implements none of those subsystems, so
only the documented failure result can be guest-visible.

## 2. Verified public evidence

Source: <https://docs.xbox.com/reference/system/xmem/functions/xmemcreatewin32heap>

| Field | Verified value |
|---|---|
| Signature | `HANDLE XMemCreateWin32Heap(ULONGLONG HeapFlags, PVOID baseAddress)` |
| `HeapFlags` | `XMEM_HEAP_DEFAULT`, `XMEM_HEAP_TOOL`, `XMEM_HEAP_INPLACE`, `XMEM_HEAP_64K_PAGES` (symbolic names only; numeric values not published on this page) |
| `baseAddress` | must be `NULL` unless `XMEM_HEAP_INPLACE` is used; then a 4 KiB-aligned committed address |
| Return | `HANDLE` on success, `NULL` on failure |
| Extended error | reported to `XErrorCallback` *if available* |
| Header / library | `xmem.h` / `xmem.lib` |
| Platforms | **Xbox One family consoles and Xbox Series consoles** |

The page also documents that `XMEM_HEAP_TOOL` fails when profiling mode is
disabled — consistent with the existing, already-implemented
`XMemIsToolsMemAvailable() == FALSE` model.

## 3. Guest-visible semantics implemented

- Arity exactly 2 (`RCX = HeapFlags`, `RDX = baseAddress` in the Microsoft
  x64 ABI). Wrong arity raises `HleFault::InvalidArgument`.
- Always returns `NULL` (`HleValue::Null`) because xHoly owns no Xbox title
  or tools partition, no Win32 heap manager and no committed Xbox heap
  backing.
- No flag bits are decoded, no base address is dereferenced, no guest
  memory is read or written, and no heap handle is fabricated.
- No `XErrorCallback` is invoked; the documentation only promises extended
  error information *if available*, and xHoly has no such callback model.

Registry state: `PartiallyImplemented` with `AbiKnowledge::Verified`.
This is the same release pattern as the M52 physical-page failure shims.

## 4. What is deliberately not implemented

Successful heap creation, `XMEM_HEAP_INPLACE` backing, real `HANDLE`
values, flag validation, partition selection, 64 KiB/2 MiB page backing,
and extended error reporting. None of these can be reproduced from public
class-A evidence without inventing Xbox kernel objects.

Related class-A API `XMemSetWin32HeapTrackingHooks` (3 function pointers,
`VOID`) is deliberately **not** registered: with no Win32 heap manager, no
allocation/reallocation/free event can ever invoke those callbacks, so a
shim would be inert and misleading.

## 5. Tests

- `tests/m64_win32_heap_tests.rs`: registry/ABI assertions, direct dispatch
  (`NULL`, wrong-arity refusal) and a synthetic PE32+ guest calling the
  symbol through its real IAT slot. The guest checks `RAX == 0`, preserved
  `RCX`/`RDX` arguments, import verdict and the ordered `HleDispatch`
  event with `status = Completed`, `value = Some(0)`.
- Inventory tests updated to the new tally (7 modules / 25 entries:
  2 Implemented, 8 PartiallyImplemented, 2 Unsupported, 13 Unknown).

## 6. Progress

No credit was taken: a documented failure path is a truthful shim, not a
functional Xbox heap. `progress.json` and `src/progress.rs` are unchanged;
HLE 85.0 %, overall 62.2 %.
