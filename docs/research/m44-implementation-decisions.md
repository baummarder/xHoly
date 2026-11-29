# M44 — Implementation Decisions

**Status:** decision record
**Verification date:** 2026-11-29

## Decision 1: implement `XMemIsToolsMemAvailable`

Public class-A evidence (docs.xbox.com, Xbox One + Series) defines an
argument-free `BOOL` query. xHoly has no profiling mode → `FALSE`.
The shim (`xmem_is_tools_mem_available`) rejects any argument with a typed
`HleFault::InvalidArgument`; no fake success and no guest-memory access.

Registry state changed Unknown → **Implemented** with the source URL in
the evidence string. Registered with arity 0 in `with_foundation()` and
`with_xh_vm()` — same registry, same resolver, same dispatcher, same ABI.

## Decision 2: do NOT upgrade XMemAlloc / XMemFree

The M44.2 rule "decode attributes only if evidenced" is already satisfied
(zero bits decoded, raw word preserved). But `XALLOC_ATTRIBUTES` bit
positions and the alignment/failure contract remain class D/NDA. Their
state stays `PartiallyImplemented`. No bitfield was guessed.

## Decision 3: do NOT register XInputGetState

Its ABI is class A, but Microsoft documents a header-inline wrapper and
`xgameruntime.lib` — **not** an evidenced PE DLL export. The registry
stores DLL import names; adding it would repeat the cross-module name
guess the project already rejects. Kept as research context only.

## Decision 4: do NOT implement GameInput / D3D12-XS / XAM / XG

Missing IIDs, vtable slots, structure layouts, exports or NDA signatures.
`gameinput.dll!GameInputCreate` stays Unsupported, `D3D12CreateDevice`
stays Unsupported, XAM/XG entries stay Unknown.

## Decision 5: transparent metric update

A new Verified task (`hle-xmem-query`, weight 10) represents the genuinely
implemented API. 5 weight was moved from each of two partial HLE tasks.
Category weights stayed unchanged. HLE: 75.0 → **80.0%**; overall: 60.2
→ **61.2%**. This is derived by `src/progress.rs`, not hand-asserted;
README progress block and hardcoded test dates were regenerated.

No VM service, CPU work, research document or Windows API contributed to
the percentage.
