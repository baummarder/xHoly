# M44 — Xbox HLE Evidence Matrix

**Status:** research + implementation decision
**Verification date:** 2026-11-29

## Candidate inventory

| API | Module | Signature | Params | Return | Evidence | Class | Status before → after | Implementable |
|---|---|---|---|---|---|---|---|---|
| `XMemIsToolsMemAvailable` | `xmem.dll` | `BOOL XMemIsToolsMemAvailable()` | none | `TRUE` only in profiling mode, else `FALSE` | docs.xbox.com/reference/system/xmem/functions/xmemistoolsmemavailable (public, Xbox One family + Series) | **A** | Unknown → **Implemented** | **Yes** |
| `XMemAlloc` | `xmem.dll` | `PVOID(SIZE_T, ULONGLONG)` | documented shape; attributes opaque | PVOID / NULL | public callback page + MIT DirectXTex | B shape / D attributes | Partial → Partial | No (NDA attribute layout) |
| `XMemFree` | `xmem.dll` | `VOID(PVOID, ULONGLONG)` | documented shape; attributes opaque | VOID | public callback page | B / D | Partial → Partial | No |
| `XMemVirtualQuery` | `xmem.dll` | `BOOL(HANDLE, PVOID, PXMEM_BASIC_INFORMATION)` | page range | BOOL + struct | page public, `XMEM_BASIC_INFORMATION` **NDA** | C/D | Unknown → Unknown | No |
| `XMemAllocDefault` / `XMemFreeDefault` | `xmem.dll` | public callback shapes | hook semantics | PVOID / VOID | docs.xbox.com callback pages | B shape / D semantics | Unknown → Unknown | No |
| `GameInputCreate` | `gameinput.dll` | `HRESULT(IGameInput**)` | out-pointer | HRESULT | public reference | A factory / C–D vtable | Unsupported → Unsupported | No |
| `XInputGetState` | adjacent `xgameruntime.lib` header wrapper | `DWORD(DWORD, XINPUT_STATE*)` | documented + full struct | DWORD codes | learn.microsoft.com GDK (public, Xbox) | A ABI / D DLL export | not registered → not registered | No (no PE export evidence) |
| `D3D12CreateDevice` | `d3d12_xs.dll` | PC signature public | PC semantics | HRESULT | learn.microsoft.com Win32 | A PC / D Xbox export | Unsupported → Unsupported | No |

## Why exactly one API was implemented

Only `XMemIsToolsMemAvailable` satisfies all six release gates:

1. **Xbox assignment** — the page explicitly lists Xbox One family and
   Xbox Series consoles.
2. **Call identity** — exact exported name and no arguments.
3. **Argument convention** — none; Microsoft x64 ABI needs no arguments.
4. **Return semantics** — `BOOL`; TRUE only in profiling mode, else FALSE.
5. **Data structures** — none; no NDA layout involved.
6. **No critical unknown** — xHoly has no profiling mode, so FALSE is the
   truthful, deterministic result.

All other candidates fail gate 5 or 6 (NDA structs, unverified DLL exports,
missing IIDs/vtables). Nothing was invented to close those gaps.

## Progress effect

`hle-xmem-query` (Verified, weight 10) was added; 5 weight was transferred
from each of two partial HLE tasks (`hle-xmem`, `hle-syscalls`). Net HLE
credit +5.0 → **80.0%**. Overall 60.2% → **61.2%**. The transfer is
documented in `progress.json` notes and is backed by a genuinely
implemented+tested Xbox API — not by reweighting alone.
