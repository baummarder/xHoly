# M45 — Xbox HLE Evidence Matrix II

**Status:** research + implementation decision
**Verification date:** 2026-11-29

## 1. Method

Every candidate was checked against the six release gates in
[`evidence-model.md`](evidence-model.md) §5 and against the M37–M44 decisions.

- **Class A** — direct official documentation with unambiguous Xbox
  One/Series assignment.
- **Class B** — solid public technical evidence.
- **Class C** — indirect / related-platform evidence.
- **Class D** — unconfirmed assumption, NDA knowledge or speculation.

A Windows API is not evidence for an Xbox API. Xbox 360 semantics are not
transferred to Xbox One/Series without separate evidence.

## 2. Source handling

`docs.xbox.com` serves the public console documentation with full syntax,
parameters, return values and a "Supported platforms: XBOX One family
consoles and XBOX Series consoles" statement. Pages that remain gated return
only the "Access restricted" authorization page (for example
`XMemGetAllocationHysteresis`). The same `learn.microsoft.com` GDK URL
returns the authorization page even for the already-accepted M44 API
`XMemIsToolsMemAvailable`, so it is not a discriminator; `docs.xbox.com` is
the authoritative public source used here, exactly as in M44.

## 3. Candidate matrix

| API | Module | Signature | Parameters | Return | Evidence | Class | Open questions / blocker | Implementable |
|---|---|---|---|---|---|---|---|---|
| `XMemGetTitleHeap` | `xmem.dll` | `PVOID XMemGetTitleHeap()` | none | title-heap pointer, or `NULL` if none allocated | `docs.xbox.com/reference/system/xmem/functions/xmemgettitleheap` — public, Xbox One + Series, header `xmem.h`, library `xmem.lib` | **A** | none: zero arguments, no structure, `NULL` is the truthful xHoly result | **Yes → Implemented** |
| `XMemIsToolsMemAvailable` | `xmem.dll` | `BOOL XMemIsToolsMemAvailable()` | none | TRUE only in profiling mode | M44 source, same host/section | **A** | none (already implemented in M44) | Already Implemented |
| `XMemMakeTag` | `xmem.dll` | `ULONGLONG XMemMakeTag(UINT32 Tag)` | 4-character code | 24-bit tag in upper 24 bits | public `xmemmaketag.md`, Xbox One + Series, `xmem.lib` | A ABI / **D packing** | character→bit ordering, invalid-character canonicalisation and "read back" semantics are not published; only the width/position is | No |
| `XMemGetWorkingSetStatistics` | `xmem.dll` | `BOOL(DWORD, PXMEM_WORKING_SET_STATISTICS)` | flag mask + out struct | BOOL / GetLastError | public `xmemgetworkingsetstatistics.md` (signature now known) | A signature / **D layout** | `XMEM_WORKING_SET_STATISTICS` field layout and the flag values' numeric encodings are not public; xHoly has no Xbox working-set statistics to report | No |
| `XMemGetAllocationHysteresis` | `xmem.dll` | unknown | unknown | unknown | docs.xbox.com returns authorization page | **D** | signature is NDA; referenced only from a public remark | No |
| `XMemGetWin32HeapName` | `xmem.dll` | `BOOL(HANDLE, PSTR, SIZE_T, PSIZE_T)` | handle + guest buffer + sizes | BOOL + written buffer | public `xmemgetwin32heapname.md` | A signature / **D guest objects** | requires a real Xbox Win32 heap handle and `GetLastError`; xHoly has neither | No |
| `XMemPreallocateFreeSpace` | `xmem.dll` | `BOOL(DWORD MemType, BOOL LargeHeap)` | `XALLOC_MEMTYPE_*` + BOOL | BOOL | public `xmempreallocatefreespace.md` | A signature / **D constants** | depends on `XALLOC_ATTRIBUTES`-related memory-type constants and real heap hysteresis state | No |
| `XMemAllocDefault` / `XMemFreeDefault` | `xmem.dll` | public callback shapes | attributes opaque | PVOID / VOID | public callback pages | B shape / **D semantics** | hook state, default-heap interaction, attribute bit positions | No |
| `XMemVirtualAlloc` | `xmem.dll` | not published | flags NDA | PVOID | role only | B / **D** | parameter list and `XMemFlags` values unpublished | No |
| Physical-page APIs, `XMemTransferMemory` | `xmem.dll` | not published | — | — | role/name only | C/D | no public signature; xHoly has no MMU | No |
| `XInputGetState` | header wrapper (`xgameruntime.lib`) | `DWORD(DWORD, XINPUT_STATE*)` | user index + out struct | Win32 error codes | public GDK pages | A ABI / **D export** | header-inline wrapper, not an evidenced PE DLL export; full guest struct + host input device needed | No |
| `GameInputCreate` | `gameinput.dll` | `HRESULT(IGameInput**)` | out COM pointer | HRESULT | public factory page | A factory / **C–D vtable** | no evidenced IIDs, vtable slots or method signatures | No |
| `xg_xs.dll` exports | `xg_xs.dll` | unverified | — | — | third-party sources disagree | C/D | exact export names unverified; texture structs NDA | No |
| `d3d12_xs.dll` exports | `d3d12_xs.dll` | restricted header / PC names | — | — | PC docs only | A PC / **D Xbox** | no verified Xbox exports, no guest GPU device shim | No |

## 4. All 16 pre-existing Unknown entries

None passed the gate. The audit confirmed that every one fails gate 1 and/or
gates 5–6:

- `xam.xex!XamUserGetSigninState`, `xam.xex!XamInputGetState` — only Xbox 360
  Xenia ordinals (class D for Gen9); ADR 0001 forbids cross-generation reuse.
- `XMemAllocDefault`, `XMemFreeDefault` — public callback shapes but NDA
  hook/attribute semantics.
- `XMemVirtualAlloc`, `XMemAllocatePhysicalPages`, `XMemFreePhysicalPages`,
  `XMemMapPhysicalPages`, `XMemMapPhysicalPagesScatter`,
  `XMemTransferMemory`, `XMemGetWorkingSetStatistics` — no published
  parameter list/layout or no public documentation at all.
- `XGCreateTextureComputer`, `XGSuggestSwizzleMode` — exact exports
  unverified; sample names are a different hypothesis.
- `D3D12XboxCreateDevice`, `D3D12ConfigureVirtualMemoryX`,
  `D3D12SerializeVersionedRootSignature` — restricted header or same-named
  PC API with unverified Xbox equivalence.

Because no existing entry qualified, M45.1's explicit allowance for newly
documented APIs was used: `XMemGetTitleHeap` was added under the already
registered `xmem.dll`, so no new DLL/PE-import identity was invented.

## 5. Progress effect

A new Verified task `hle-title-heap-query` (weight 10) represents the
implemented API; 5 weight was transferred from each of `hle-xmem` and
`hle-syscalls` (partial). Task weights still total 100 per category. Net HLE
credit +5.0 → **85.0 %**. Overall 61.2 % → **62.2 %**. Both numbers are
derived by `src/progress.rs`, not hand-asserted; the README block was
regenerated byte-for-byte. No research, documentation, CPU work or xHoly VM
service contributed to the percentage.
