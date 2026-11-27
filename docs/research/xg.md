# M38.3 — XG Research

**Status:** research complete; no registry state changed
**Scope:** `xg_xs.dll!XGCreateTextureComputer`, `xg_xs.dll!XGSuggestSwizzleMode`

## 1. Public references found

| Source | Content | Class |
|---|---|---|
| Microsoft Learn sample `xtexconv` (`https://learn.microsoft.com/en-us/samples/microsoft/xbox-gdk-samples/xtexconv`) | Public PC-side tool; mentions `XGComputeOptimalTileMode` and Xbox One/Series texture tiling | B for library role only |
| `microsoft/DirectXTex` and `microsoft/Xbox-ATG-Samples` (MIT, cited in registry evidence) | Reference `XG_XS.DLL` as Xbox texture library | B for role only |
| Microsoft Learn `DSTORAGE_SWIZZLE_MODE` | Swizzle modes used with DirectStorage; "Authorization required" for full detail | D for ABI |
| `docs.xbox.com` access page | Confirms secure (NDA) samples for D3D12.x, GameInput XBOX extensions and XMemAlloc | Context only |

No public source documents the exact exported names registered in xHoly.

## 2. Name comparison (fact vs hypothesis)

| Registered import | Closest public name | Status |
|---|---|---|
| `XGCreateTextureComputer` | `XGCreateTexture2DComputer` (public samples) | **Hypothesis**: likely related, not verified identical |
| `XGSuggestSwizzleMode` | `XGComputeOptimalSwizzleMode` (public samples) | **Hypothesis**: different name, unverified equivalence |

The registry evidence already states that third-party reverse-engineering
sources disagree on these interfaces. Treating the public sample names as
the imported export names would be a guess.

## 3. Per-API findings

### `XGCreateTextureComputer`

- Signature: **unknown** (no public header).
- Parameters / return: **unknown**; texture-description structures are
  console-specific and not publicly documented.
- Ordinal: not available in this repository.
- Generation: `xg_xs.dll` is a Series X|S library per public sample context.
- Evidence class: **D** for ABI; **B** for library role.
- Registry state: `Unknown` — correct, unchanged.

### `XGSuggestSwizzleMode`

- Signature: **unknown**.
- Swizzle-mode constants are tied to NDA documentation (`DSTORAGE_SWIZZLE_MODE`
  page requires authorization).
- Evidence class: **D** for ABI; **B** for role.
- Registry state: `Unknown` — correct, unchanged.

## 4. Host boundary

xHoly's `src/core/hle/graphics.rs` holds vendor-neutral host backend
 abstractions and explicitly refuses resource creation. `src/gpu/`
contains host-side render-state models, not Xbox texture-layout semantics.
No XG function may be implemented by mapping it onto host wgpu textures:
that would fabricate guest-visible resource handles and layouts.

## 5. Open questions / research gates

- Exact exported symbol names and ordinals for `xg_xs.dll`.
- Structure layouts for texture descriptions and swizzle mode values.
- Whether the registered names are aliases of the public sample names.

## 6. Conclusion

Both XG entries remain `Unknown`. Public sample names are recorded as
hypotheses, never as implemented signatures. No code change is justified.
