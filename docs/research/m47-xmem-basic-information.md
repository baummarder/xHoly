# M47 — `XMEM_BASIC_INFORMATION` Investigation

**Verdict:** layout unknown (NDA-gated) — cannot be written by guest HLE.
**Verification date:** 2026-11-29

## 1. Source status

`https://docs.xbox.com/reference/system/xmem/structs/xmem_basic_information.md`
returns the authorization page, verified directly:

> "Access to this topic requires membership in a non-disclosure agreement
> (NDA) Xbox developer program."

Front matter: `is_permissioned: true`,
`permissioned-groups: Xbox-GameDev\Dev-Game-Platform-GDK_SW`,
monikers `gdk-2510`, `gdk-2604`, `gdk-2610`. The same gate applies to all
three versions and to the `learn.microsoft.com` variants. A deliberately
fake URL returns 404, so the gate means the topic exists but is restricted.

The public API index lists only three public XMem structs —
`WIN32_HEAP_STATISTICS`, `XMEM_ALLOCATION_HOOKS`, `XMEM_OPTION` — not this one.

## 2. What is publicly known

Only five member **names**, no complete declaration:

| Field | Source |
|---|---|
| `State` | Microsoft sample: `info.State & MEM_COMMIT` |
| `RegionSize` | Microsoft sample: `commitSize += info.RegionSize;` |
| `TagFourCC` | "included in the `TagFourCC` field"; sample casts `*(PDWORD)(info.TagFourCC)` |
| `TagCode` | "encoded as a 24-bit representation in the `TagCode` field" |
| `XMemFlags` | "retrieve that tag as part of the `XMemFlags` member" |

The public `system-memory-working.md` adds that XMemVirtualQuery reports
"page size and ownership (system or game) of the memory" — the names and
types of those fields are not published.

A publicly indexed localized devdocs mirror shows a declaration, but it is
not an official class-A source and the English page remains gated; it is
recorded here as context only, **not** as a usable layout:

```cpp
// publicly indexed mirror, not an official released declaration
PVOID BaseAddress; PVOID AllocationBase; DWORD AllocationProtect;
SIZE_T RegionSize; DWORD State; DWORD Protect; DWORD Type;
ULONGLONG XMemFlags; DWORD TagCode; CHAR TagFourCC[4];
```

## 3. What remains unknown

Complete member list; every type and width; declaration order; byte offsets;
`sizeof`; alignment; padding; pointer-width variants; whether `TagFourCC` is
an inline array or pointer; `TagCode`/`XMemFlags` encodings; names/types of
the page-size and ownership fields; any version differences; the page size
used for address rounding.

## 4. Why Windows `MEMORY_BASIC_INFORMATION` must not be copied

Windows declares `BaseAddress`, `AllocationBase`, `AllocationProtect`,
`PartitionId`, `RegionSize`, `State`, `Protect`, `Type`, with documented
32-bit and `DECLSPEC_ALIGN(16)` 64-bit variants. Xbox publicly documents only
the five names above, plus `TagFourCC`/`TagCode`/`XMemFlags` which have no
Windows counterpart, plus page size and ownership data Windows lacks. Xbox
`State` is used as a bitmask in the sample; Windows documents single values.
Copying the Windows layout would place fields at guessed offsets and omit
Xbox-only data — a binary-incompatible fabrication.

Third-party claims of a 64-byte buffer with bytes at `+0x30`/`+48` are class C
and mutually approximate; they are not a released ABI.

## 5. Decision

No guest-visible structure can be written. `XMemVirtualQuery` stays
unregistered and Unknown; `XMEM_BASIC_INFORMATION` gains no Rust struct,
offset constant or test vector in xHoly.
