# M42.6 — Guest Execution Fallback: SHL/SHR

**Status:** implemented and tested
**Verification date:** 2026-11-28
**Reason:** no Xbox Gen9 API satisfied the M42.4 hard evidence gate
(see `docs/research/m42-api-evidence-matrix.md`)

## Why this fallback

Every candidate failed criterion #5 (all data-structure layouts) and #6
(no critical unknown): `XALLOC_ATTRIBUTES` is NDA, GameInput IIDs/vtable
slots are absent, D3D12-XS export equivalence is unverified, and
`XInputGetState` belongs to a different module. Implementing any of them
would require inventing semantics — explicitly forbidden.

The next concrete, verifiable gap is therefore guest instruction coverage.
`docs/milestone-35.md` already identified shifts as the highest-value,
lowest-risk next extension.

## Extension A — SHL/SHR by immediate (`C1 /4,/5`)

- Encoding: `C1 /4 ib` (SHL), `C1 /5 ib` (SHR); `REX.W` selects 64-bit.
- Count masking: 5 bits (32-bit), 6 bits (64-bit) **before** execution.
- Count 0: all four modelled flags unchanged, destination still written
  (32-bit register writes zero-extend into the 64-bit register).
- CF: last bit shifted out of the width-masked original.
- OF: only defined for count 1 (`SHL: MSB(result) XOR CF`,
  `SHR: MSB(original)`); otherwise preserved deterministically.
- SF/ZF from the width-masked result; PF/AF remain unmodelled, so JP/JNP
  keep faulting.

## Extension B — SHL/SHR by 1 / CL (`D1 /4,/5`, `D3 /4,/5`)

- Same semantics; count source is `1` or the low byte of `RCX`.
- `CL = 33` on a 32-bit operand masks to 1; `CL = 32` masks to 0.

## Implementation

One private `shift()` helper in `src/core/cpu/x64.rs` plus one decode arm;
new mnemonics `shl`/`shr` in `mnemonic_for()`. No new CPU layer, no ABI,
loader, HLE, registry or trace-schema change. `/7` (SAR), `C0` byte forms
and `/6` still fault with structured `IllegalInstruction`.

## Public references

- Intel SDM-derived: <https://www.felixcloutier.com/x86/sal:sar:shl:shr>
- Official Intel SDM: <https://intel.github.io/SDM/sdm.html>

## Tests

- 5 new CPU unit tests: flags per Intel, count masking (32/64), CL masking,
  memory operands + zero-extension, explicit faults for SAR/C0.
- 5 new synthetic guest integration tests (`tests/guest_shift_tests.rs`):
  SHL+OR bitmask, SHR by CL, SAR fault, trace v1/v2 compatibility,
  M33–M41 regression.

## Honest outcome

This is **guest-execution capability**, not Xbox HLE compatibility.
Xbox registry and progress percentages remain unchanged.
