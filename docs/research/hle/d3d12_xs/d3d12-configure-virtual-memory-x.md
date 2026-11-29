# `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. No registered implementation.

## 3. Research question
Is the page-table API publicly specified? **No.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) names the exact symbol (**XBOX Series consoles**): "Reserves memory for and initializes the page tables for tracking graphics memory." It also names `D3D12XBOX_VIRTUAL_MEMORY_CONFIGURATION_FLAGS` as "Configuration flags for the D3D12ConfigureVirtualMemoryX API". Reference pages NDA-gated; unauthenticated fetch returns 404/authorization.
- [Public GDK graphics index](https://docs.xbox.com/_llms/en/apis/gdk-apis/graphics-api-reference.txt) contains no such function.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** identity/role and existence of a flags enum only.
- **Unknowns:** signature, parameter directions, flag values, page-table sizes/alignment, return type, ordinal.
- **Structures:** flags enum NDA; no guest GPU MMU model in xHoly.
- **Errors:** unknown.
- **Generation:** Series consoles — good Gen9 fit.

## 11–12. Evidence and unknowns
**B** identity/role, **D** ABI. High confidence in name/generation; low in ABI.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: `GuestMemory`, XMem physical pages, guest GPU MMU, D3D12 device state.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** NDA signature/flags and no guest graphics MMU. This is the only one of the six graphics symbols with a clean Series/DLL match, but identity alone is not release evidence.

## 17. Required new evidence / sources
Public signature, flag encodings and page-table semantics, confirmed export, or licensed NDA source. Sources: the two URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
