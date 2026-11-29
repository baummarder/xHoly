# `xg_xs.dll!XGCreateTextureComputer` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. No registered implementation.

## 3. Research question
Is the exact symbol and ABI publicly verified for Gen9? **Identity yes; ABI no.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) names the exact symbol (**Xbox One family**): "Creates a texture address computer object for the specified D3D12-style resource description." Linked reference page is NDA-gated; unauthenticated fetch returns 404/authorization.
- Microsoft MIT samples use **`XGCreateTexture2DComputer`**, a different exported name: [DirectXTexXboxTile.cpp](https://raw.githubusercontent.com/microsoft/DirectXTex/main/Auxiliary/DirectXTexXboxTile.cpp).
- [Xtexconv sample](https://learn.microsoft.com/en-us/samples/microsoft/xbox-gdk-samples/xtexconv): XG vs XG_XS are separate One/Series libraries.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** name and role only; sample call shape is class C analogy.
- **Unknowns:** exact parameter list, resource-description layout, computer vtable, HRESULT set, ordinal.
- **Structures/enums:** `XG_*` descriptors and `XG_RESOURCE_LAYOUT` NDA; no public offsets.
- **Errors:** samples check `FAILED(hr)`; exact codes unknown.
- **Generation:** exact symbol documented for Xbox One family but registered under the Series DLL — mismatch, unverified for Gen9.

## 11–12. Evidence and unknowns
**B** identity/role, **C** sample analogy, **D** ABI. High confidence in existence; low in any signature. Unknowns: signature, layouts, enum values, ordinal, Gen9 export identity.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: guest allocations, D3D12 placed resources, hardware swizzle tables, `GetResourceLayout` vtable.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** The NDA reference page is the specific missing artefact; the generation mismatch is an additional hard unknown. The repo's older "no public documentation for this exact symbol" is now partially superseded for identity only.

## 17. Required new evidence / sources
Public citable Gen9 signature and descriptor/layout definitions, confirmation of the `XG_XS.DLL` export, HRESULT set — or licensed NDA access. Sources: the three URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
