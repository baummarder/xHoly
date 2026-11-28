# Milestone 41 — Guest COM Dispatch Expansion

**Status:** implemented (generic infrastructure); GameInput unchanged
**Verification date:** 2026-11-28
**Evidence:** `tests/guest_com_dispatch_tests.rs` (10 tests), `cargo test --workspace`

## Phase status

| Phase | Status | Output |
|---|---|---|
| M41.1 Architecture audit | Complete | `docs/milestone-41-architecture-audit.md` |
| M41.2 Multi-argument dispatch | Complete | 1..=14 user args, existing ABI reader |
| M41.3 Register-indirect CALL seam | Complete | opt-in `hle_targets`, no CPU layer change |
| M41.4 Unified invocation | Complete | both forms share one dispatcher/validation |
| M41.5 Error handling | Complete | typed errors, bounded arity, no crashes |
| M41.6 Synthetic tests | Complete | 10 tests (A–I + regression) |
| M41.7 Trace integration | Complete | optional `via_register` marker, no schema bump |
| M41.8 GameInput gate | Complete | `docs/research/gameinput-m41-readiness.md` |
| M41.9 Regression/docs | Complete | M33–M40 green; 4 new docs |

## Implemented

- `ComInvoke` now accepts `[this, method_index, user_args..]` with 1..=14
  user arguments; the pipeline reads them with the existing Microsoft x64
  ABI (RCX + RDX/R8/R9 + stack) and forwards them in order.
- `SlotBinding::ComVtable` carries a validated `user_arg_count`.
- `X64Cpu::set_register_call_targets` is an opt-in set derived exclusively
  from registered COM slots. `call rax` to such a slot yields a marked HLE
  outcome; ordinary register calls are unchanged.
- Both memory- and register-indirect forms feed the single
  `HleRuntime::dispatch` and the same object/interface/lifetime validation.
- Trace records the call form via an optional serde-default field; schema
  v1/v2 imports remain valid.

## Honest boundary

No Xbox IID, vtable, HRESULT, controller or game input event was added.
GameInput stays `Unsupported`. Xbox registry stays 7 modules / 21 entries
with 0 Implemented / 2 Partial / 2 Unsupported / 17 Unknown; progress
percentages are unchanged.

## Limitations

Only a register holding a registered slot **address** is interceptable —
not one holding a slot token. Failed transitions leave the pushed frame.
No real Nano-COM ABI is claimed.

## M42 recommendation

Add citable evidence for one concrete interface version before any GameInput
implementation; optionally extend register-call interception to more decode
forms while keeping the single-dispatcher invariant.
