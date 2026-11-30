# M38.6 — Unified Evidence Model

**Status:** defined and applied to all 21 Xbox API entries
**Verification date:** 2026-11-30
**Normative base:** `docs/adr/0001-target-architecture.md`, decision 6

## 1. Purpose

One consistent model decides whether an Xbox API may be implemented. It
prevents a public PC signature, a plausible value or another console's
ordinal from being silently promoted to "supported".

## 2. Evidence record schema

Every researched API record carries these fields:

| Field | Meaning |
|---|---|
| `api` | Exported symbol name as imported by the guest |
| `module` | DLL/module from the PE import descriptor |
| `signature` | Exact C signature, or `unknown` |
| `parameters` | Names, types, direction (`in`/`out`), meaning |
| `returns` | Type and documented values, or `unknown` |
| `semantics` | Documented behaviour / lifecycle, or `unknown` |
| `target_platform` | Xbox One / Xbox Series X\|S / Windows GDK / general Windows / legacy Xbox 360 |
| `sources` | Citable URLs or repository files |
| `source_quality` | A / B / C / D (below) |
| `open_questions` | What is still missing |
| `confidence` | derived from source quality |
| `implementation_release` | `yes` / `no` with reason |

## 3. Evidence classes

| Class | Definition | May release an implementation? |
|---|---|---|
| **A** | Directly documented and unambiguous for the **exact** Xbox API and platform: signature, parameters, return values and semantics | Yes, if all required fields are A and host abstractions exist |
| **B** | Multiple independent, reliable sources covering signature and main semantics; minor details may be open | Yes, for the covered subset; remaining behaviour must stay explicit/unknown |
| **C** | Plausible hints (sample names, adjacent APIs, analogous PC APIs, legacy material) but incomplete semantics | **No** |
| **D** | Unknown or insufficiently documented | **No** |

A plausible guess is never an implementation release. An adjacent PC API is
class C for an Xbox DLL export unless export equivalence is documented.

## 4. Platform weighting (hard rule)

| Source target | Allowed as evidence for Gen9? |
|---|---|
| Xbox Series X\|S documentation of the exact API | Yes |
| Xbox One family + Series (explicitly listed on page) | Yes, for documented behaviour |
| Public GDK conceptual (`/build/...`) | Yes for roles/contracts, not for restricted reference details |
| Windows GDK / Windows Win32 API | Only as class C for an Xbox DLL export |
| General Windows SDK | Class C |
| Xbox 360 (Xenia ordinals, `xam_abi.rs`) | **No** — legacy hint only, class C as history |
| NDA / access-restricted reference pages | Not usable by this independent project (class D in practice) |
| Third-party reverse engineering | Not usable (class C at best, never a release) |

## 5. Implementation release gate

All conditions must hold:

1. `signature`, `parameters`, `returns`, `semantics` and `target_platform`
   are class A or B for the exact Xbox API;
2. guest argument access goes through the **existing** Microsoft x64 ABI;
3. guest memory access goes through `GuestMemory`/`GuestSpace` only;
4. failures are typed and never return fabricated success;
5. focused tests exist for valid/invalid arguments, lifecycle and dispatch;
6. the registry state is changed only when the implementation is complete
   and tested — not before.

## 6. Applied classification summary

| API group | Class | Release |
|---|---|---|
| `XMemAlloc` / `XMemFree` (shape) | B | Already partial; attributes class D stay undecoded |
| `XMemAllocDefault` / `XMemFreeDefault` (shape) | B | No — hook semantics + attributes missing |
| `XMemVirtualAlloc` / physical pages | B contract, D ABI | No |
| `Xam*` (Gen9) | D | No |
| `XG*` exact exports | D (sample names C) | No |
| `GameInputCreate` factory | A (factory), C/D (vtable/layout) | No |
| `d3d12_xs.dll` exports | C (PC analog) / D (Xbox) | No |

No API in the current registry satisfies the full release gate for a
*complete* implementation. Therefore M38 changed **no** registry state.
M64 added one class-A **failure-path-only** entry (`XMemCreateWin32Heap`)
under the same rule used in M52: only the explicitly documented NULL
result is guest-visible, with no success claim and no progress credit.

## 7. Maintenance rule

When new evidence arrives, update the per-API research doc and this table
first; change the registry state only in a separate implementation commit
with tests. `tests/xbox_hle_inventory_tests.rs::registry_inventory_matches_the_documented_audit`
must keep passing with the **current** tally. After M46 that is 7 modules /
24 entries with 2 Implemented, 4 PartiallyImplemented, 2 Unsupported and
16 Unknown. Historical tallies in older milestone documents are snapshots,
not current contracts.

## 8. Traceability

| Document | Covers |
|---|---|
| `docs/xbox-hle-inventory.md` | Full 21-entry inventory (M37) |
| `docs/research/xmem.md` | Memory family, evidence and open questions |
| `docs/research/xam.md` | XAM generation separation |
| `docs/research/xg.md` | XG exact-name ambiguity |
| `docs/research/gameinput.md` | Factory signature vs vtable gap |
| `docs/research/d3d12-xs.md` | PC D3D12 vs Xbox D3D12-XS |
| `docs/research/m39-readiness.md` | Prioritised implementation plan |
