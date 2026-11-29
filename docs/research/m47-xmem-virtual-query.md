# M47 — `XMemVirtualQuery` Investigation

**Verdict:** function ABI is class A; output layout is class D → NOT
implementable. **Verification date:** 2026-11-29

## 1. Class A function contract

Source: `https://docs.xbox.com/reference/system/xmem/functions/xmemvirtualquery.md`

```cpp
BOOL XMemVirtualQuery(HANDLE Process, PVOID Address, PXMEM_BASIC_INFORMATION Buffer);
```

- `Process`: "A process handle, typically obtained by calling
  GetCurrentProcess." Tools may pass a remote process handle.
- `Address`: base address of a region; "rounded down to the next page
  boundary"; above the highest accessible address → failure with
  `ERROR_INVALID_PARAMETER`.
- `Buffer`: receives `XMEM_BASIC_INFORMATION`.
- Return: `TRUE` on success, otherwise `FALSE`; extended error via
  `GetLastError`.
- Platforms: "XBOX One family consoles and XBOX Series consoles".

Microsoft sample (class A/B) reveals only `State`, `RegionSize` and
`TagFourCC` access:

```cpp
if ((info.State & MEM_COMMIT) && (*(PDWORD)(info.TagFourCC) == *(PDWORD)("XmVA"))) {
    commitSize += info.RegionSize;
}
address += info.RegionSize;
```

## 2. Blocking unknowns

- `XMEM_BASIC_INFORMATION` is NDA-gated (see
  `m47-xmem-basic-information.md`): no field types, order, offsets, size or
  alignment.
- `State` flag encodings are not published; the sample uses `MEM_COMMIT`.
- The page size used for rounding is not published, and no public source ties
  the documented 64 KiB / 2 MiB page sizes to this query.
- Process-handle identity and remote-process behavior have no xHoly model.
- `GetLastError` extended errors are not modelled for Xbox memory APIs.

## 3. Strict address-space separation

| Space | xHoly type | May be reported as Xbox region? |
|---|---|---|
| Xbox guest address space | conceptual (`regions::TITLE`, flat 1 GiB window + 16 GiB index) | It is the emulated guest space, but its region metadata is not Xbox-documented |
| xHoly `GuestMemory` | `Memory`, `GuestHeap`, `GuestSpace` (read/write bytes only) | No query/region API exists; adding one would be a new, unevidenced Xbox semantic |
| xHoly `GuestHeap` | bump region at `XMEM_HEAP_BASE`, 8 GiB, 16 B fallback alignment | xHoly-owned bookkeeping, **not** an Xbox title heap |
| Host backing | `Vec<u8>` per allocation | Never exposed to guests |

`GuestMemory` exposes only `read_bytes`/`write_bytes`. Even if the struct
layout were public, reporting xHoly heap/flat allocations as Xbox
`State`/`Protect`/ownership values would invent Xbox memory semantics. No
such mapping was created.

## 4. Version differences

`gdk-2510`, `gdk-2604` and `gdk-2610` public function pages are textually
identical; no public changelog mentions the API. Gated pages may contain
version notes that cannot be verified.

## 5. Decision

No `XMEM_BASIC_INFORMATION` Rust type, no registry entry, no dispatch shim.
`XMemVirtualQuery` remains **Unknown** and is pinned as such by
`tests/m47_memory_semantics_tests.rs`. Revisit only with a released struct
layout and flag encodings.
