# `d3d12_xs.dll!D3D12SerializeVersionedRootSignature` — M51 Dossier

## 1–2. Identity and registry status
`Unknown`. No registered implementation.

## 3. Research question
Does the public PC API establish the Xbox export ABI? **No.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) lists the exact name with the same role as the PC API; Xbox reference page is NDA-gated and has no generation tag.
- PC class A: [`D3D12SerializeVersionedRootSignature`](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12serializeversionedrootsignature): `HRESULT(const D3D12_VERSIONED_ROOT_SIGNATURE_DESC*, ID3DBlob**, ID3DBlob**)`; `D3D12.dll`; Windows only. Per `evidence-model.md` §4 this is **class C** for an Xbox export.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** PC signature (A for PC, C for Xbox); no public Xbox declaration.
- **Unknowns:** export equivalence, blob encoding, struct layout on console, `ID3DBlob` vtable, ordinal.
- **Structures:** PC descriptors public; console mapping unverified.
- **Errors:** PC `S_OK`/D3D12 codes; Xbox unknown.
- **Generation:** not stated publicly; unknown.

## 11–12. Evidence and unknowns
**B** identity, **A(PC)/C(analogy)/D(Xbox)** ABI. High confidence in the PC function; low in the Xbox export.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: root-signature descriptors, `ID3DBlob`, device `CreateRootSignature`, shader path.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION.** NDA Xbox page plus unproven export equivalence; PC analogy can never close the gap under current policy.

## 17. Required new evidence / sources
Public statement of export equivalence/signature for `d3d12_xs.dll`, console blob-format evidence, or licensed NDA page. Sources: the two URLs above.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
