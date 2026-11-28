# Milestone 39 — GameInput & Guest COM Foundation

**Status:** generic guest-COM infrastructure implemented; GameInput unchanged
**Verification date:** 2026-11-28
**Evidence:** `src/core/hle/com.rs`, `tests/guest_com_tests.rs`,
`docs/research/gameinput-interfaces.md`, `cargo test --workspace`

## Phase status

| Phase | Status | Output |
|---|---|---|
| M39.1 GameInput Interface Research | Complete | `docs/research/gameinput-interfaces.md` |
| M39.2 Guest COM Architecture | Complete | `docs/guest-com.md`, `src/core/hle/com.rs` |
| M39.3 Interface Resolution | Complete | `register_iid`, `query_interface`, `resolve_address` |
| M39.4 Guest Object Lifetime | Complete | AddRef/Release, overflow/double-release guards |
| M39.5 Guest ABI Integration | Complete | 5 `xh_vm.com.dll` services via single dispatcher |
| M39.6 XMem Diagnostics | Complete | typed guest-address/attribute/lifecycle diagnostics |
| M39.7 GameInput Readiness | Complete | `docs/research/gameinput-integration-readiness.md` |
| M39.8 Synthetic Test Suite | Complete | 6 integration + 8 unit tests |
| M39.9 Documentation | Complete | 5 new documents |

## Implemented infrastructure

`ComContext` provides opaque object ids, xHoly-owned IID tags with evidence,
guest-heap interface cells (guest addresses, never host pointers), bounded
tables, `AddRef`/`Release`, `QueryInterface`, host methods keyed by
`(Iid, index)` and typed `ComError`. It is registered as `xh_vm.com.dll`
with evidence "NOT an Xbox API".

## Guest integration

Synthetic guests call the five COM services through their IAT slot. The
existing `read_hle_arguments` (Microsoft x64) extracts RCX/RDX/R8/R9,
`HleRuntime::dispatch` is the only dispatcher, and results are written to
`RAX`. No second ABI, memory system or dispatcher was added.

## XMem diagnostics

`XMemAlloc`/`XMemFree` report typed heap failures (real guest address on
invalid free, size/alignment/OOM distinctions) through `HleFault`. Raw
attribute words are recorded verbatim; **no unknown bits are decoded**.
Both functions remain `PartiallyImplemented`.

## GameInput (honest status)

Public factory signature is known; **no concrete IID, vtable slot, method
signature or guest structure layout** is evidenced in the repository.
`gameinput.dll!GameInputCreate` therefore remains `Unsupported` with a
value-less dispatch result. The COM foundation merely makes a future
implementation architecturally possible.

## Tests

- `cargo fmt --all -- --check`, `cargo check --workspace`,
  `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`.
- Unit tests in `com.rs`: creation, resolution, interfaces, lifetime,
  overflow, bounds, host separation.
- Integration tests in `tests/guest_com_tests.rs`: dispatcher lifecycle,
  typed failures, guest IAT call, M33–M38 regressions.

## Progress accounting

COM is general emulator infrastructure and is **not** counted as Xbox HLE
progress. Xbox registry remains 7 modules / 21 entries with 0 Implemented,
2 PartiallyImplemented, 2 Unsupported and 17 Unknown; overall roadmap
percentage is unchanged.

## Limitations / M40 recommendation

No real vtable thunks, no Xbox IIDs/HRESULTs, no host device wiring. M40
should obtain citable evidence for one concrete interface version before
attempting any GameInput implementation; alternatively design a controlled
`call [this+slot]` seam that still feeds the single HLE dispatcher.
