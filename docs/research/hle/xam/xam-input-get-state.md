# `xam.xex!XamInputGetState` — M51 Dossier

## 1. API identity

| Field | Finding |
|---|---|
| Registered identity | `xam.xex!XamInputGetState`, state `Unknown` |
| Ordinal | `0x191` — Xbox 360 Xenia table only |
| Module inconsistency | `src/core/kernel/xam.rs` registers `XAMINPUT.xex!XamInputGetState`; registry and `xam_abi.rs` use `xam.xex`. Unresolved. |
| Adjacent public API | `XInputGetState(DWORD, XINPUT_STATE*)` — header-only wrapper in `XInputOnGameInput.h`, library `xgameruntime.lib`, Xbox One + Series. |

## 2. Current registry status and xHoly implementation

Evidence (verbatim): "Xbox 360 XAM ordinal 0x191 (Xenia table); no verified Series X|S signature (ADR 0001)". No runtime implementation. The legacy feature-gated stub uses a four-argument model and "plausible" success values, explicitly not console semantics.

## 3. Research question

Is `XInputGetState` an evidenced export of `xam.xex` on Gen9? **No — the evidence points the other way.**

## 4. Official documentation

- [`XInputGetState`](https://docs.xbox.com/reference/input/xinputongameinput/functions/xinputgetstate) — `DWORD XInputGetState(DWORD dwUserIndex, XINPUT_STATE* pState)`; `ERROR_SUCCESS` / `ERROR_DEVICE_NOT_CONNECTED`; header `XInputOnGameInput.h`, library `xgameruntime.lib`.
- [`XINPUT_STATE`](https://docs.xbox.com/reference/input/xinputongameinput/structs/xinput_state) and [`XINPUT_GAMEPAD`](https://docs.xbox.com/reference/input/xinputongameinput/structs/xinput_gamepad) — public layouts belonging to the wrapper.
- [Porting XInput](https://docs.xbox.com/build/core-features/common/input/porting/input-porting-xinput) — "The implementation of the XInput wrapper code is entirely in the header file"; `XUSER_MAX_COUNT` increased 4→8.
- [GameInput on Xbox](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-xbox) — Gen9 input runtime is GameInput in `GameOs.xvd`, linked via `GameInput.lib` / `GameInputRedist.dll`.

All class A for themselves; class C/D for the registered XAM symbol.

## 5–10. ABI, parameters, return, memory, errors, generation

- **ABI:** no verified Gen9 facts for `xam.xex`. Xenia's 360 entry has three arguments `(user_index, flags, X_INPUT_STATE*)`, **contradicting** xHoly's four-argument legacy model.
- **Semantics:** unknown for Gen9. Public wrapper semantics (packet number changes only on state change, neutral state out of focus, 8 users) belong to `XInputGetState`, not this export.
- **Structures:** unknown for this export. Gen9 `XINPUT_STATE` is 16 bytes with a 12-byte gamepad; Xenia's 360 layout is big-endian — not interchangeable.
- **Errors:** unknown; xHoly's `X_ERROR_DEVICE_NOT_CONNECTED` on null pointer is modeled, not evidenced. Gen9 uses Win32 `ERROR_*` codes.
- **Generation:** only Xbox 360 third-party evidence. No Xbox One/Series evidence.

## 11–12. Evidence classification, confidence, unknowns

**Class D** exact Gen9 symbol; legacy class C history. High confidence no public Gen9 export identity exists; low confidence in any cross-module mapping. Unknowns: symbol existence, module name, ordinal, arity, flags, struct identity, index range, focus behavior, error domain.

## 13–15. Design, tests, dependencies

No implementation design. No M51 tests. A future implementation would require a verified guest input structure, device/user mapping, focus semantics and a proven Xbox ABI; `src/input/` is a host abstraction, not a XAM/GameInput shim.

## 16. M52 eligibility

**BLOCKED_INSUFFICIENT_EVIDENCE.** Cross-module name guessing is prohibited by `docs/research/xam.md` §2 and M42. Not `BLOCKED_RESTRICTED_INFORMATION`: the public GDK index has no XAM family; the gap is export identity. Not `NOT_APPLICABLE`: no positive proof of retirement exists.

## 17. Sources

| URL | Evidence class | Claim | Limitation |
|---|---|---|---|
| [xinputgetstate](https://docs.xbox.com/reference/input/xinputongameinput/functions/xinputgetstate) | A | signature, return codes, xgameruntime.lib | No XAM export identity |
| [xinput_state](https://docs.xbox.com/reference/input/xinputongameinput/structs/xinput_state) | A | public struct layout | Wrapper-owned |
| [porting-xinput](https://docs.xbox.com/build/core-features/common/input/porting/input-porting-xinput) | A | header-only wrapper, 8 users | Source-level shim, not system DLL |
| [input-xbox](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-xbox) | A | GameInput runtime identity | No legacy XAM mention |
| [Xenia xam_table.inc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_table.inc) | C (360) | ordinal `0x191` | Other console |
| [Xenia xam_input.cc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_input.cc) | C (360) | three-arg entry | Contradicts xHoly legacy model |

**Required new evidence:** authoritative public Gen9 evidence of this exact export with signature, flags, structure layout/endianness, return codes, ordinal and focus semantics — or an authoritative registry rename decision to `XInputGetState`/GameInput.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
