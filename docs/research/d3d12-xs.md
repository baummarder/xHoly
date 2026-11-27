# M38.5 — D3D12-XS Research

**Status:** research complete; no registry state changed
**Scope:** `d3d12_xs.dll` imports in the xHoly registry

## 1. Four clearly separated layers

| Layer | Evidence | Implemented in xHoly? |
|---|---|---|
| Public Win32 Direct3D 12 | `https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12createdevice` — `HRESULT D3D12CreateDevice(IUnknown* pAdapter, D3D_FEATURE_LEVEL MinimumFeatureLevel, REFIID riid, void** ppDevice)`, target platform **Windows**, DLL `D3D12.dll` | No |
| Windows GDK | GDK conceptual pages; host-side wgpu backend selection in `src/gui/gpu_api_detector.rs` | Host presentation only |
| Xbox-specific D3D12-XS | `d3d12_xs.dll`, `D3D12XboxCreateDevice` — signature only in access-restricted `d3d12_xs.h` | No |
| Host GPU function | wgpu/Vulkan/OpenGL/software backends, guest framebuffer blit | Yes (host only) |

A successful host wgpu/D3D12 initialization proves **only** the host layer.
It is not evidence of Xbox D3D12-XS compatibility.

## 2. Registry entries

| Symbol | State | Evidence class | Finding |
|---|---|---|---|
| `D3D12XboxCreateDevice` | Unknown | D | Signature exists only in NDA `d3d12_xs.h`; no parameter list in repo |
| `D3D12ConfigureVirtualMemoryX` | Unknown | D | No public documentation found |
| `D3D12SerializeVersionedRootSignature` | Unknown | A for the identically named PC API, C/D for the Xbox export | Equivalence unverified |
| `D3D12CreateDevice` | Unsupported | A (PC) / D (Xbox export) | Public PC API name; no guest device shim |

No state changed in M38.

## 3. `D3D12CreateDevice` — public Windows signature (facts)

- `pAdapter`: `IUnknown*`, optional; `NULL` selects the default adapter.
- `MinimumFeatureLevel`: `D3D_FEATURE_LEVEL`.
- `riid`: `REFIID` of the requested device interface.
- `ppDevice`: `void**`, optional; if `NULL` and creation would succeed,
  returns `S_FALSE` rather than `S_OK`.
- Devices are singletons per adapter; identity compared by LUID.
- Target platform: **Windows**, header `d3d12.h`, library `D3D12.lib`,
  DLL `D3D12.dll`.

Why this does not unlock the guest API:
1. Different DLL name (`d3d12_xs.dll` vs `D3D12.dll`).
2. Xbox-specific device creation semantics and extension interfaces are
   documented only in restricted material.
3. Even with an adapter pointer, a guest-visible device handle needs a
   defined vtable, resource/command interfaces and guest memory ownership.

## 4. Guest device abstraction status

`src/core/hle/graphics.rs`:

- `HostRenderBackend` trait (`kind`, `name`, `is_ready`) — vendor-neutral.
- `GuestDeviceModel { label, backend }` — **bookkeeping only**; explicitly
  "records that the guest asked for a device, not that any host device
  exists".
- `create_device` fails with `NoBackend`/`BackendNotReady` unless a ready
  backend is bound, and even then stores only a label.
- `submit_draw` and `create_resource` always return
  `GraphicsError::Unsupported`.

This is a correct foundation and must not be upgraded to a fake device.

## 5. Host GPU architecture (facts)

- `src/gui/gpu_api_detector.rs` probes wgpu adapters and persists a host
  preference; it does **not** link a native D3D12/Metal device layer.
- `src/gui/native_gpu_backend.rs` creates a `wgpu::Instance` only.
- `src/gui/windowed/renderer.rs` blits a synthetic guest framebuffer.
- `src/gpu/swapchain.rs` is a host render-state model; `IndirectArgs`
  packing is described as D3D/Vulkan-like, not verified Xbox behaviour.

## 6. Open questions / research gates

- Verified `d3d12_xs.dll` export signatures and ordinals.
- Xbox-specific device creation sequence and extension interfaces.
- Guest-visible resource formats, heaps and command submission semantics.
- Shader bytecode compatibility (XS2 microcode is explicitly unsupported).

## 7. Conclusion

Public D3D12 knowledge is recorded as class A for the **PC API only**.
No Xbox D3D12-XS implementation is possible without restricted sources and
a real command/resource translation layer. Registry states remain unchanged;
no fake device was added.
