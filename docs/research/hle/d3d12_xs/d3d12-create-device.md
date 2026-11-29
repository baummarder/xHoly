# `d3d12_xs.dll!D3D12CreateDevice` — M51 Dossier

## 1–2. Identity and registry status
**Unsupported** (deliberate "recognised but not implemented"). No registered implementation.

## 3. Research question
Why Unsupported, and can a safe subset be supported? **Cannot — evidence and infrastructure both missing.**

## 4. Official documentation
- [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) lists `D3D12CreateDevice` (**Xbox One family**), linking the NDA `d3d12_x` path — not the registered `d3d12_xs.dll`.
- PC class A: [`D3D12CreateDevice`](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12createdevice): `HRESULT(IUnknown*, D3D_FEATURE_LEVEL, REFIID, void**)`, `D3D12.dll`, Windows; `ppDevice == NULL` probes with `S_FALSE`; devices are singletons per adapter. Class C for the Xbox export.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts:** PC signature only (C for Xbox).
- **Unknowns:** Xbox signature, flags, IIDs, ordinal, export presence in `d3d12_xs.dll`.
- **Structures:** `D3D_FEATURE_LEVEL` public; device vtable and resource/command translation absent.
- **Errors:** PC codes not transferable.
- **Generation:** NDA row One family, registered under Series DLL — unverified.

## 11–12. Evidence and unknowns
**A(PC)/B(identity)/C(analogy)/D(Xbox ABI)**. Why Unsupported: the registry marks a known name with no implementable interface; `src/core/hle/graphics.rs` has only `GuestDeviceModel` bookkeeping, `create_device` refuses without a backend, `submit_draw`/`create_resource` always return `GraphicsError::Unsupported`.

## 13–15. Design, tests, dependencies
No design. No M51 tests. Dependencies: adapter enumeration, device vtable, heaps/resources/command queues, shader path.

## 16. M52 eligibility
**BLOCKED_RESTRICTED_INFORMATION** with an independent architectural blocker (no guest device shim). Not `NOT_APPLICABLE`: it is a real Xbox API. Do not convert Unsupported to Unknown or Implemented on research alone.

## 17. Required new evidence / sources
Public Gen9 export/signature and device semantics, confirmed IIDs/vtable, plus a real guest device/resource layer. Sources: the two URLs above.
