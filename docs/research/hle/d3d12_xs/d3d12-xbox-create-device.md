# `d3d12_xs.dll!D3D12XboxCreateDevice` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. No registered implementation.

## 3. Research question
Is the Xbox ABI public? **No.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) names the exact symbol (**Xbox One family**): "Creates a device that represents the display adapter." NDA link path is `d3d12_x`, not the registered `d3d12_xs`.
- [Public GDK graphics index](https://docs.xbox.com/_llms/en/apis/gdk-apis/graphics-api-reference.txt) has no device-creation function in its `d3d12_xs` section.
- PC analogue: [`D3D12CreateDevice`](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12createdevice) — class C for an Xbox export.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** identity/role only.
- **Unknowns:** signature, `D3D12XBOX_CREATE_DEVICE_FLAGS` values (NDA), device IIDs/vtable, ordinal.
- **Structures:** flags enum gated; guest device handle model absent.
- **Errors:** Xbox codes unknown; PC codes not transferable.
- **Generation:** exact symbol One family, registered under Series DLL — unverified for Gen9.

## 11–12. Evidence and unknowns
**B** identity, **C** PC analogy, **D** ABI. High confidence in name/role; low in ABI/generation mapping.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: adapter abstraction, device flags, queues/heaps/descriptors, shader bytecode (XS2 unsupported), guest device translation.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** NDA header plus absent guest device infrastructure; `src/core/hle/graphics.rs` only offers bookkeeping (`create_resource`/`submit_draw` always Unsupported).

## 17. Required new evidence / sources
Public Gen9 signature and flag values, confirmed `d3d12_xs.dll` export, device IIDs/vtable, or licensed NDA access. Sources: the three URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
