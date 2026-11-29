# `xmem.dll!XMemTransferMemory` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. Transfers memory between title, tools and system. No registered implementation.

## 3. Research question
Is any API surface public? **No.**

## 4. Official documentation
- [Reference page](https://docs.xbox.com/reference/system/xmem/functions/xmemtransfermemory.md): **NDA-gated**, absent from public index.
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md): lists the bare name; `XMEM_TRANSFER_TYPE` described as indicating "the source and destination of a memory transfer between title, tools, and system".
- [`XLaunchNewGame`](https://docs.xbox.com/reference/system/xgame/functions/xlaunchnewgame.md): "Memory transferred to the system using XMemTransferMemory (NDA topic) is persisted."

This corrects the older "no public documentation found" registry claim: two public references exist, but both are gating notices.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI:** none public — no signature, arity, return or ordinal.
- **Semantics (B):** role and cross-restart persistence only.
- **Structures:** `XMEM_TRANSFER_TYPE` enum gated; others unknown.
- **Errors:** unknown.
- **Generation:** no platform line for the exact API; gated monikers 2510/2604/2610. Do not inherit platform from `XLaunchNewGame`.

## 11–12. Evidence and unknowns
**B** existence/role; **D** everything else. Very low confidence in ABI. Unknowns: signature, transfer types, ownership, persistence format.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: gated enum, title/tools/system ownership model absent in xHoly.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** The only public references explicitly say NDA; there is no API surface to implement.

## 17. Required new evidence / sources
Released reference page, `XMEM_TRANSFER_TYPE` values and persistence contract. Sources: the three URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
