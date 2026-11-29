# `xam.xex!XamUserGetSigninState` — M51 Dossier

## 1. API identity

| Field | Finding |
|---|---|
| Registered identity | `xam.xex!XamUserGetSigninState`, state `Unknown` |
| Ordinal | `0x210` — Xbox 360 Xenia table only; explicitly not valid for Series X\|S |
| Gen9 export identity | **None found.** No public source names this symbol as an Xbox One/Series export. |
| Adjacent public API | `XUserGetState(XUserHandle, XUserState*)` — `XUser.h`, `xgameruntime.lib`, Windows + Xbox One + Series. Different symbol, module and interface shape. |

## 2. Current registry status and xHoly implementation

Registry evidence (verbatim): "Xbox 360 XAM ordinal 0x210 (Xenia table); no verified Series X|S signature (ADR 0001)". No runtime implementation is registered. Dispatch returns `DispatchStatus::Unknown` with no value. The feature-gated `src/core/kernel/xam_abi.rs` models a legacy value (`1`/`0`) that is explicitly an xHoly invention, not console semantics.

## 3. Research question

Can an Xbox One/Series ABI and semantics for this exact export be established from public evidence? **No.**

## 4. Official documentation

- [Player identity and XUser](https://docs.xbox.com/build/core-features/common/user/player-identity-xuser) — Series X|S uses `XUser`; state queried via `XUserGetState`.
- [`XUserGetState`](https://docs.xbox.com/reference/system/xuser/functions/xusergetstate) — `HRESULT XUserGetState(XUserHandle user, XUserState* state)`; library `xgameruntime.lib`.
- [`XUserState`](https://docs.xbox.com/reference/system/xuser/enums/xuserstate) — `enum class : uint32_t { SignedIn=0, SigningOut=1, SignedOut=2 }`.

These are class A **for themselves** and class C/D for the registered XAM symbol.

## 5–10. ABI, parameters, return, memory, errors, generation

- **ABI:** no verified Gen9 facts. Legacy third-party hint: one DWORD `user_index`, DWORD state returned directly. Argument direction, calling convention, import mechanism and return coding are unknown.
- **Semantics:** unknown for Gen9. Gen9 uses handle-based users acquired through `XUserAddAsync`, not index-based sign-in queries.
- **Structures:** none for this export. `XUserState` applies only to `XUserGetState`.
- **Errors:** unknown. xHoly's "success for all indices with 1/0 value" is explicitly fabricated.
- **Generation:** evidenced only as Xbox 360 (third-party). No Xbox One/Series evidence.

## 11. Evidence classification and confidence

**Class D** for the exact Gen9 symbol; legacy material class C as history. High confidence that no public Gen9 signature was found; no confidence in any Gen9 ABI claim.

## 12. Known unknowns

Module existence on Gen9, symbol existence, ordinal, signature, return values, state encoding, handle-vs-index model, error codes, lifecycle, and whether any Gen9 title imports this name.

## 13. Proposed implementation design

None. An implementation would require inventing an ABI. If future evidence shows the correct Gen9 identity is `XUserGetState`, that is a **registry rename plus a new implementation**, not an implementation of this symbol.

## 14. Required tests

None in M51. If a future registry rename occurs: class-A evidence test, arity/argument tests, guest-IAT dispatch and typed-fault tests.

## 15. Dependencies

Would require a verified Gen9 user model (`XUserHandle`, `XUserAddAsync`, `XGameRuntimeInitialize`, XAsync), guest out-parameter support and typed faults. None exists.

## 16. M52 eligibility

**BLOCKED_INSUFFICIENT_EVIDENCE.** Release gate fails on identity, signature, parameters, returns and semantics. Not `BLOCKED_RESTRICTED_INFORMATION`: the public GDK index contains no XAM family at all, so the gap is identity, not only NDA detail. Not `NOT_APPLICABLE`: absence of evidence is not positive proof of retirement.

## 17. Sources

| URL | Evidence class | Claim | Limitation |
|---|---|---|---|
| [player-identity-xuser](https://docs.xbox.com/build/core-features/common/user/player-identity-xuser) | A | Gen9 uses XUser/XUserGetState | Different module |
| [xusergetstate](https://docs.xbox.com/reference/system/xuser/functions/xusergetstate) | A | `HRESULT(HANDLE, XUserState*)` in xgameruntime.lib | No XAM export |
| [xuserstate](https://docs.xbox.com/reference/system/xuser/enums/xuserstate) | A | three-state enum | Only for XUserGetState |
| [Xenia xam_table.inc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_table.inc) | C (360) | ordinal `0x210` | Third-party, other console, excluded by ADR 0001 |
| [Xenia xam_user.cc](https://raw.githubusercontent.com/xenia-project/xenia/master/src/xenia/kernel/xam/xam_user.cc) | C (360) | one-arg DWORD return | Contradicts xHoly's legacy model |
| [GDK public API index](https://docs.xbox.com/_llms/en/apis/gdk-apis.txt) | A (negative) | no XAM family | Negative evidence only |

**Required new evidence for M52:** an authoritative public Gen9 artifact naming `xam.xex` (or its verified replacement) with this exact export, full signature, parameter directions, return/error values, structure layout and ordinal.

## M53 reassessment

See [M53-REASSESSMENT.md](../M53-REASSESSMENT.md) for the updated evidence classification, verdict and M54 recommendation. Registry state is unchanged.
