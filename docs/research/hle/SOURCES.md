# M53 — Public Source Inventory

**Access date for all URLs:** 2026-11-29
**Policy:** only public, lawful sources. No NDA content, leaked SDK material or proprietary source code is quoted or relied upon. Class C material (third-party reverse engineering, Windows analogies) is recorded as context only and never authorises an implementation.

## 1. Official documentation indexes (class A, negative and positive)

| URL | Publisher | What it proves | What it does not prove |
|---|---|---|---|
| [docs.xbox.com/llms.txt](https://docs.xbox.com/llms.txt) | Microsoft | Public documentation index; APIs section lists 7,571 pages | Nothing about specific exports |
| [apis.txt](https://docs.xbox.com/_llms/en/apis.txt) | Microsoft | GDK API index: 3,614 pages | No XAM family anywhere |
| [gdk-apis.txt](https://docs.xbox.com/_llms/en/apis/gdk-apis.txt) | Microsoft | Families: system, input, graphics, services, tools | No XAM family |
| [system-api-reference.txt](https://docs.xbox.com/_llms/en/apis/gdk-apis/system-api-reference.txt) | Microsoft | XMem, XUser, XGameRuntime pages; no XAM | No exact Gen9 XAM export |
| [input-api-reference.txt](https://docs.xbox.com/_llms/en/apis/gdk-apis/input-api-reference.txt) | Microsoft | GameInput + XInputOnGameInput members | No XAM/XAMINPUT |
| [graphics-api-reference.txt](https://docs.xbox.com/_llms/en/apis/gdk-apis/graphics-api-reference.txt) | Microsoft | Public d3d12_xs section (enums, D3D10CreateBlob, DXGI_ADAPTER_DESC2) | No device/VM/serialize functions publicly listed |
| [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) | Microsoft | Names/generation/role of XG and D3D12-XS symbols; gating statement | Signatures, layouts and enum values remain restricted |
| [Microsoft Learn search API](https://learn.microsoft.com/api/search?search=XamUserGetSigninState&locale=en-us&$top=10) | Microsoft | `{"count":0}` for both `Xam*` names | Absence is not proof of retirement |

## 2. XAM / user / input (class A for the named API, D for XAM symbols)

| URL | API | Exact claim | Relevance |
|---|---|---|---|
| [player-identity-xuser](https://docs.xbox.com/build/core-features/common/user/player-identity-xuser.md) | XUser | Series X\|S uses `XUser`; `XUserGetState`; `XUserAddAsync` for user acquisition | Different model from index-based XAM |
| [xusergetstate](https://docs.xbox.com/reference/system/xuser/functions/xusergetstate.md) | `XUserGetState` | `HRESULT XUserGetState(XUserHandle, XUserState*)`; `xgameruntime.lib`; Windows, Steam Deck, Xbox One, Series | Adjacent only; no XAM export |
| [xuserstate](https://docs.xbox.com/reference/system/xuser/enums/xuserstate.md) | `XUserState` | `{ SignedIn=0, SigningOut=1, SignedOut=2 }` | Adjacent only |
| [xuser-crossplatform](https://docs.xbox.com/build/core-features/common/user/xuser-crossplatform.md) | XUser | "Gaming Runtime API for managing XBOX user accounts"; `XGameRuntime.lib`/`.dll` | New in M53; no XAM mapping |
| [xgameruntimeinitialize](https://docs.xbox.com/reference/system/xgameruntimeinit/functions/xgameruntimeinitialize.md) | `XGameRuntimeInitialize` | `HRESULT`, `xgameruntime.lib`, `E_GAMERUNTIME_DLL_NOT_FOUND` | Confirms adjacent runtime identity |
| [xinputgetstate](https://docs.xbox.com/reference/input/xinputongameinput/functions/xinputgetstate.md) | `XInputGetState` | `DWORD(DWORD, XINPUT_STATE*)`; `ERROR_SUCCESS`/`ERROR_DEVICE_NOT_CONNECTED`; header-only wrapper, `xgameruntime.lib` | No `xam.xex` export identity |
| [porting-xinput](https://docs.xbox.com/build/core-features/common/input/porting/input-porting-xinput.md) | XInput→GameInput | "implementation … entirely in the header file"; `XUSER_MAX_COUNT` 4→8 | Official XInput mapping only, no XAM mapping |
| [input-xbox](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-xbox.md) | GameInput | Runtime in `GameOs.xvd`; `GameInput.lib`/`GameInputRedist.dll` | No legacy XAM |

## 3. XMem (class A/B for public signatures, D for gated structures/constants)

| URL | API | Exact claim | Blocking gap |
|---|---|---|---|
| [xmemalloc_routine](https://docs.xbox.com/reference/system/xmem/functions/xmemalloc_routine.md) | `XMemAllocDefault` callback shape | `PVOID(SIZE_T, ULONGLONG)`; `NULL` on failure; refers to NDA `heap.c` | Attributes and heap internals |
| [xmemfree_routine](https://docs.xbox.com/reference/system/xmem/functions/xmemfree_routine.md) | `XMemFreeDefault` shape | `VOID(PVOID, ULONGLONG)` | Attributes, invalid-free behaviour |
| [xmemfreedefault](https://docs.xbox.com/reference/system/xmem/functions/xmemfreedefault.md) | `XMemFreeDefault` | public signature; "initial values of the allocation hooks" | No platform line on this page; attributes NDA |
| [xmemallocdefault](https://docs.xbox.com/reference/system/xmem/functions/xmemallocdefault.md) | `XMemAllocDefault` | **NDA-gated** | Entire declaration |
| [xmemvirtualalloc](https://docs.xbox.com/reference/system/xmem/functions/xmemvirtualalloc.md) | `XMemVirtualAlloc` | **NDA-gated**; absent from public index | Signature, numeric flags |
| [xmemallocatephysicalpages](https://docs.xbox.com/reference/system/xmem/functions/xmemallocatephysicalpages.md) | `XMemAllocatePhysicalPages` | **NDA-gated** | Signature, `XMEM_2MB_CLUSTERS` |
| [xmemfreephysicalpages](https://docs.xbox.com/reference/system/xmem/functions/xmemfreephysicalpages.md) | `XMemFreePhysicalPages` | public `BOOL(ULONG_PTR, PULONG_PTR)`; FALSE + partial count | Implemented as failure path in M52 |
| [xmemmapphysicalpages](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpages.md) | `XMemMapPhysicalPages` | public `PVOID(...)`; NULL on failure; leaks 5-arg `XMemVirtualAlloc` call | Implemented as failure path in M52 |
| [xmemmapphysicalpagesscatter](https://docs.xbox.com/reference/system/xmem/functions/xmemmapphysicalpagesscatter.md) | `XMemMapPhysicalPagesScatter` | public `BOOL(PVOID*, ULONG_PTR, PULONG_PTR)`; FALSE on failure | Implemented as failure path in M52 |
| [xmemtransfermemory](https://docs.xbox.com/reference/system/xmem/functions/xmemtransfermemory.md) | `XMemTransferMemory` | **NDA-gated** | All ABI |
| [xmemgetworkingsetstatistics](https://docs.xbox.com/reference/system/xmem/functions/xmemgetworkingsetstatistics.md) | `XMemGetWorkingSetStatistics` | public signature and six symbolic flag names; TRUE/FALSE + `GetLastError` | NDA result struct, numeric flags, no documented FALSE condition |
| [xmem_working_set_statistics](https://docs.xbox.com/reference/system/xmem/structs/xmem_working_set_statistics.md) | struct | **NDA-gated** | Layout |
| [xalloc_attributes](https://docs.xbox.com/reference/system/xmem/structs/xalloc_attributes.md) | struct | **NDA-gated** | Bit layout |
| [xalloc_allocator_ids](https://docs.xbox.com/reference/system/xmem/enums/xalloc_allocator_ids.md) | enum | public IDs 0–255; one union member | Union layout |
| [system-memory-working](https://docs.xbox.com/build/console-features/memory/system-memory-working.md) | conceptual | 64 KiB PFNs; `XMemFlags` added to VirtualAlloc | Numeric constants |
| [xmemsetoption](https://docs.xbox.com/reference/system/xmem/functions/xmemsetoption.md) / [xmem_options](https://docs.xbox.com/reference/system/xmem/enums/xmem_options.md) | options | 7 public numeric values; default-heap option behaviour | Two documented options absent from public enum |
| [xmemcreatewin32heap](https://docs.xbox.com/reference/system/xmem/functions/xmemcreatewin32heap.md) | `XMemCreateWin32Heap` | **M64, class A:** `HANDLE(ULONGLONG, PVOID)`, symbolic flag roles, explicit NULL failure, Xbox One family + Series | Success path needs Xbox partitions/Win32 heap manager; only failure path implemented |
| [xmemsetwin32heaptrackinghooks](https://docs.xbox.com/reference/system/xmem/functions/xmemsetwin32heaptrackinghooks.md) | `XMemSetWin32HeapTrackingHooks` | **M64, class A:** `VOID` with three callback pointers; set/clear semantics | Deliberately not registered: no Win32 heap manager exists to invoke callbacks, so a shim would be inert |

## 4. XG / D3D12-XS (class B identity, D ABI)

| URL | API | Exact claim | Blocking gap |
|---|---|---|---|
| [NDA topic directory](https://docs.xbox.com/nda/nda-topic-directory.md) | six graphics symbols | Exact names, one-line roles, generation tags | Linked reference pages gated |
| [DirectXTexXboxTile.cpp](https://raw.githubusercontent.com/microsoft/DirectXTex/main/Auxiliary/DirectXTexXboxTile.cpp) | `XGComputeOptimalSwizzleMode`, `XGCreateTexture2DComputer` | MIT sample call shapes (different names) | Class C analogy only |
| [xtexconv sample](https://learn.microsoft.com/en-us/samples/microsoft/xbox-gdk-samples/xtexconv) | XG/XG_XS | Two distinct libraries for One/Series | No export table |
| [D3D12CreateDevice (PC)](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12createdevice) | PC analogue | `HRESULT(IUnknown*, D3D_FEATURE_LEVEL, REFIID, void**)`; Windows | Class C for Xbox |
| [D3D12SerializeVersionedRootSignature (PC)](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-d3d12serializeversionedrootsignature) | PC analogue | public PC signature | Export equivalence unproven |

## 4b. Sources newly examined in M53 (no verdict changes)

| URL | Publisher | Exact claim | Effect |
|---|---|---|---|
| [GameInputCreate reference](https://docs.xbox.com/reference/input/gameinput/functions/gameinputcreate.md) | Microsoft | "In v0, GameInputCreate is exported by GameInput.lib"; v3+ is an inline wrapper over `GameInputInitialize`. **No DLL name, no ordinal.** | Strengthens the M52 gate failure: a modern guest need not import the symbol at all |
| [input-agility-redistributable](https://docs.xbox.com/build/core-features/common/input/overviews/input-agility-redistributable.md) | Microsoft | Loader looks for `GameInput.dll` / `GameInputRedist.dll`; `native\bin\xbox\` row | Class A for runtime filenames, not for a PE import binding |
| [input-xbox](https://docs.xbox.com/build/core-features/common/input/overviews/input-xbox.md) | Microsoft | GDK headers/library provide v0 only; version table incl. October 2026 GDK | No exact guest version evidence |
| [GDK release notes](https://docs.xbox.com/announcements/gdk/release-notes.md) / [whats-new](https://docs.xbox.com/announcements/gdk/whats-new.md) | Microsoft | GameInput updated on console; GameInputCreate OOM fix | Existence statements only |
| [Xbox-GDK-Samples SimpleDeviceAndSwapChain.cpp](https://raw.githubusercontent.com/microsoft/Xbox-GDK-Samples/main/Samples/IntroGraphics/SimpleDeviceAndSwapChain/SimpleDeviceAndSwapChain.cpp) | Microsoft | Exact `D3D12XboxCreateDevice` in an `d3d12_xs.lib` Series build; four-argument call shape; driver-mismatch HRESULT name | Class B identity/generation/call shape; struct layout and numeric codes still D |
| [DirectML Device.cpp](https://raw.githubusercontent.com/microsoft/DirectML/master/DxDispatch/src/dxdispatch/Device.cpp) | Microsoft | Same symbol under `_GAMING_XBOX` | Corroborates identity, not ABI |
| [D3D12_VERSIONED_ROOT_SIGNATURE_DESC (Xbox public)](https://docs.xbox.com/reference/graphics/d3d12/structs/d3d12_versioned_root_signature_desc_public.md) | Microsoft | "Header: d3d12_xs.h or d3d12_x.h"; "Library: d3d12_xs.lib or d3d12_x.lib"; Xbox One + Series | Class B family membership; exact versioned-serialize signature still gated |
| [D3D12SerializeRootSignature (Xbox public)](https://docs.xbox.com/reference/graphics/d3d12/functions/d3d12serializerootsignature_public.md) | Microsoft | Sibling signature; "superseded by D3D12SerializeVersionedRootSignature" | Class B for family, not the exact function |
| [DirectXTex issue #498](https://github.com/microsoft/DirectXTex/issues/498) | Microsoft-hosted, user-authored | Three-argument `XGSuggestSwizzleMode` snippet | Class C hint only; not a Microsoft API declaration |
| [scarlett-tex-layouts](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/graphics/scarlett-tex-layouts) | Microsoft | Returns the NDA access-restricted page | Confirms gating, not content |

## 5. Third-party / historical (class C — context only, never release evidence)

| Source | Claim | Limitation |
|---|---|---|
| [Xenia xam_table.inc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_table.inc) | 360 ordinals `0x191`, `0x210` | Xbox 360; excluded by ADR 0001 |
| [Xenia xam_input.cc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_input.cc) | 360 three-argument XAM input entry | Contradicts xHoly legacy model; not Gen9 |
| [Xenia xam_user.cc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_user.cc) | 360 one-argument DWORD return | Not Gen9 |

No proprietary SDK documentation, leaked material or restricted page body is included in this inventory.
