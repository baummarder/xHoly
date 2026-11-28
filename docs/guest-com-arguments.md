# Guest COM Arguments — M41

**Status:** implemented (generic xHoly convention, not an Xbox ABI)

## Convention (xHolly-owned policy)

A COM virtual call passes:

| Position | Meaning | Source |
|---|---|---|
| RCX | guest `this` address | host-injected from `SlotBinding` (guest value never trusted) |
| RDX..R9 | user arguments 0..2 | existing `read_hle_arguments` |
| stack at `[RSP+40+8*k]` | user arguments 3.. | existing Microsoft x64 stack path |
| RAX | method result | existing `write_return` |

The registered `user_arg_count` (1..=14) tells the pipeline how many guest
values to read (`RCX + N`). The two HLE header slots (`this`, method index)
are injected by the host; the method index is never read from guest memory.

## Bounds and validation

- `MAX_HLE_ARGS = 16` overall; `user_arg_count ≤ 14`.
- Stack arguments are checked against `cpu.stack_bounds()` and guest memory
  by `read_hle_arguments`; failures become typed `AbiFault`.
- Shadow space `[RSP+8..RSP+40)` and 16-byte alignment are enforced when
  `strict_prologue` is set or arity > 4 — same rule as every other HLE call.
- `com_invoke` rejects zero user args, more than 14, and non-unsigned values.
- Host methods receive the argument slice in guest order; arity errors are
  typed `ComError` → `HleFault::Com`.

## Honesty note

`this` in RCX follows the documented Microsoft x64 integer convention. It
is an xHoly registration policy, **not** a verified Xbox Gen9 COM ABI. No
HRESULT is fabricated; failures stop execution with `RAX` untouched.
