# `xmem.dll!XMemVirtualAlloc` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. GDK replacement for Xbox One ERA `VirtualAlloc` calls using `MEM_TITLE`/`MEM_GRAPHICS`/`MEM_TOOL`. No registered implementation.

## 3. Research question
Can the exact ABI be declared from public evidence? **No.**

## 4. Official documentation
- [`XMemVirtualAlloc` page](https://docs.xbox.com/reference/system/xmem/functions/xmemvirtualalloc.md): **NDA-gated**, absent from public index.
- [`XMemMapPhysicalPages`](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpages.md): public worked example reveals a **five-argument call site**: `XMemVirtualAlloc(NULL, 4*1024*1024, MEM_64K_PAGES | MEM_RESERVE, XMEM_CPU | XMEM_MAPPABLE, PAGE_READWRITE)`; symbolic constants public, numeric values not.
- [Working with the memory manager](https://docs.xbox.com/build/console-features/memory/system-memory-working.md): "closely matched to VirtualAlloc with the addition of a new XMemFlags field".
- [`XMemMakeTag`](https://docs.xbox.com/reference/system/xmem/functions/xmemmaketag.md): tag feeds `XMemFlags`; packing class C per M47.
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md): gating confirmed.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** five-argument *call site* (B), symbolic flags; exact declaration/return type unpublished.
- **Unknowns:** parameter types, return token, numeric flag values, `XMemFlags` layout, error codes.
- **Semantics (B):** reservation with 64 KB or 2 MB pages; `XMEM_MAPPABLE` required for later physical mapping; `MEM_PHYSICAL` reservations unusable.
- **Structures:** no output struct; `XMEM_BASIC_INFORMATION` gated but only relevant to `XMemVirtualQuery`.
- **Errors:** not public; Windows analogy is class C.
- **Generation:** Gen9 applicable via public conceptual pages.

## 11–12. Evidence and unknowns
**B** call shape/contract, **D** exact ABI and constants. Medium confidence in arity; low in ABI. Unknowns: flag encodings, reservation bookkeeping, protection/cache model.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: reservation/protection model, physical-page family, `XMemMakeTag` packing, numeric constants.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** The example proves arity and symbolic flags but not a declarable ABI; decoding guest flags needs unpublished numeric values.

## 17. Required new evidence / sources
Released reference page with signature/returns and numeric flag values, or an official Microsoft sample publishing them. Sources: the five URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
