# M41.1 — Guest COM Dispatch Architecture Audit

**Status:** audit complete; findings applied
**Verification date:** 2026-11-28

## Findings (M40 state)

| Area | Finding | M41 action |
|---|---|---|
| Argument limit | `ComInvoke` arity 3 = `this`, method index, **one** user value | variadic 1..=14 user args |
| Argument passing | pipeline discarded RCX/R8, forwarded only RDX | forwards all guest user args in order |
| `this` handling | host-injected from `SlotBinding`, guest RCX untrusted | unchanged; now also validated on registration |
| Register args | existing `read_hle_arguments` (RCX/RDX/R8/R9) | reused; arity from binding |
| Stack args | never reached for COM (arity 3) | now naturally covered by existing reader |
| Memory-indirect CALL | address-based `FF /2` interception | unchanged |
| Register-indirect CALL | jumped unconditionally | opt-in `hle_targets` seam |
| Error mapping | `ComError` → `HleFault::Com` → `StopReason` | unchanged, extended arity diagnostics |
| Trace | `HleDispatch` with raw guest args; no schema bump | optional `via_register` marker (serde default) |

## Lifetime audit

`release()` used `checked_sub` since M40 (explicit `RefCountUnderflow`);
`add_ref` uses `checked_add` (`RefCountOverflow`); double release and
use-after-release fail explicitly. `UnknownObject`/`IdExhausted` remain
declared for future hardening — no dishonest claims in docs.

## Honesty boundary

All interfaces are xHoly-owned `Iid` tags with evidence strings. No
Microsoft GUID, vtable slot order, HRESULT or GameInput device exists.
Register-indirect interception uses only addresses from the authoritative
COM slot table; ordinary register calls are untouched by default.
`gameinput.dll!GameInputCreate` stays `Unsupported`.
