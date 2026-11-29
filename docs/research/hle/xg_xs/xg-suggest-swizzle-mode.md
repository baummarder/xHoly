# `xg_xs.dll!XGSuggestSwizzleMode` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. No registered implementation.

## 3. Research question
Is the swizzle-mode API publicly specified? **Identity yes; ABI/enums no.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) names the exact symbol (**XBOX Series consoles**): "Computes the correct swizzle mode for the specified resource description." It also names the NDA enums `XG_SUGGEST_SWIZZLE_MODE_FLAGS` and `XG_SWIZZLE_MODE`. Reference pages are NDA-gated.
- Samples use `XGComputeOptimalSwizzleMode` ([DirectXTexXboxTile.cpp](https://raw.githubusercontent.com/microsoft/DirectXTex/main/Auxiliary/DirectXTexXboxTile.cpp)) — different name, no documented equivalence.
- [DirectStorage texture shuffling sample](https://learn.microsoft.com/en-us/samples/microsoft/xbox-gdk-samples/directstoragetextureshuffling) confirms Series-only usage.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** identity/role only; sample call shape is class C.
- **Unknowns:** parameter list, return type, enum values and widths, ordinal.
- **Structures:** resource description NDA.
- **Errors:** unknown.
- **Generation:** Series consoles — good Gen9 fit.

## 11–12. Evidence and unknowns
**B** identity/role, **C** analogy, **D** ABI/enums. High confidence in name/generation; low in ABI.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: texture descriptors, `XGCreateTexture*` family, D3D12 placement, swizzle tables.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** The NDA reference and enum pages are the missing artefacts; sample-name promotion is prohibited.

## 17. Required new evidence / sources
Public signature, numeric `XG_SWIZZLE_MODE` / flag values, return type and Gen9 export evidence. Sources: the three URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
