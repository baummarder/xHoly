# M38.2 — XAM Research

**Status:** research complete; no registry state changed
**Scope:** `xam.xex!XamUserGetSigninState`, `xam.xex!XamInputGetState`

## 1. Generation separation (normative)

ADR 0001 decision 6 forbids using function numbers from another console as
Gen9 ABI evidence. The only XAM material in this repository is:

- `src/core/kernel/xam_abi.rs` — feature-gated legacy module, header states:
  *"LEGACY: Xbox 360 XAM ordinals taken from Xenia. Not valid for Series X|S."*
  Ordinals `0x191` (`XamInputGetState`) and `0x210`
  (`XamUserGetSigninState`) come from Xenia's `xam_table.inc`.
- `src/core/kernel/xam.rs` — xHoly stub table whose values are explicitly
  described as "chosen to look like success to typical caller checks".

Both are **historical hints only**. They are not Xbox One or Series X|S
definitions and must never be used to implement a Gen9 `xam.xex` import.

## 2. Public-source search result

A search of Microsoft Learn / docs.xbox.com found no public Gen9 `xam.xex`
export table with signatures for the two registered names. Relevant adjacent
public APIs exist but target **different libraries and names**:

| Public API | Library | Platform | Why it is not evidence for `xam.xex` |
|---|---|---|---|
| `XInputGetState(DWORD, XINPUT_STATE*)` | `xgameruntime.lib` / `XInputOnGameInput.h` | Xbox One + Series | Different DLL (`xgameruntime.dll`), different symbol name and different ABI |
| `XUserGetSigninState` family | Xbox Live / GDK user APIs | Xbox One + Series | Different module and interface shape than `xam.xex` |

Using these to "implement" `XamInputGetState` or `XamUserGetSigninState`
would be a name-based guess across module boundaries — prohibited.

## 3. Per-symbol findings

### `xam.xex!XamUserGetSigninState`

| Field | Finding |
|---|---|
| Module | `xam.xex` (legacy Xbox 360 name; not a verified Gen9 DLL export) |
| Signature | **Unknown** |
| Parameters / return | **Unknown** |
| Ordinal | `0x210` — Xbox 360 Xenia table, legacy only |
| Semantics | **Unknown** for Gen9 |
| Evidence class | **D** |
| Registry state | `Unknown` — correct, unchanged |

### `xam.xex!XamInputGetState`

| Field | Finding |
|---|---|
| Signature | **Unknown** for this exact symbol |
| Ordinal | `0x191` — Xbox 360 Xenia table, legacy only |
| Plausible 360 shape in legacy file | `XamInputGetState(user_index, flags, out_state, reserved)` with DWORD result — marked as a model, not verified Gen9 ABI |
| Evidence class | **D** for Gen9; legacy material is class C historically |
| Registry state | `Unknown` — correct, unchanged |

## 4. Why no implementation is allowed

1. No verified Gen9 module/DLL mapping for `xam.xex`.
2. No public signature or structure layout (`XINPUT_STATE` is from a
   different library).
3. Ordinals are from a different console generation.
4. Even the legacy file's return values are explicitly "plausible", i.e.
   fabricated for tests, not console semantics.

Any implementation would have to invent an ABI, violating ADR 0001 and the
M37/M38 no-fake rule. The runtime therefore keeps returning structured
`Unknown` with no value.

## 5. Open questions / research gates

- Is there any publicly documented Gen9 import named `xam.xex` with these
  exports? None found in this repository's allowed source set.
- If a title imports by ordinal only, xHoly has no verified ordinal table;
  `import_symbol_name` renders `ordinal 0x....` and keeps it `Unknown`.

## 6. Conclusion

Both XAM entries remain `Unknown`. Legacy ordinals stay feature-gated and
are never used as Gen9 evidence. No code change is justified.
