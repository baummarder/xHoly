# `gameinput.dll!GameInputCreate` — M51 Dossier

## 1–2. Identity and registry status
**Unsupported**. Registry evidence: "ScarlettX README (verified ordinal #1); xHoly has no shim". No registered implementation.

## 3. Research question
Is it a COM factory with evidenced IID/vtable, or only a factory shape? **It is a documented Nano-COM factory with published IIDs and vtable order** — a material update to the M38–M41 picture.

## 4. Official documentation
- [`GameInputCreate`](https://docs.xbox.com/reference/input/gameinput/functions/gameinputcreate.md): `HRESULT GameInputCreate(IGameInput** gameInput)`; per-process singleton; later calls AddRef; v3+ is inline over `GameInputInitialize`; v0 exported by `GameInput.lib`.
- [`GameInputInitialize`](https://docs.xbox.com/reference/system/xgameinput/functions/gameinputinitialize.md) / GDK page: `HRESULT GameInputInitialize(REFIID, LPVOID*)`; `S_OK`, `E_NOINTERFACE`, runtime-load error; Xbox One + Series platforms.
- [GameInput fundamentals](https://docs.xbox.com/build/core-features/common/input/overviews/input-fundamentals.md): Nano-COM ("COM lite"), agile objects, no marshalling.
- [`IGameInput`](https://docs.xbox.com/reference/input/gameinput/interfaces/igameinput/igameinput.md): `class IGameInput : public IUnknown`, named methods.
- Official public headers [v0 `GameInput.h`](https://raw.githubusercontent.com/microsoftconnect/GameInput/main/include/v0/GameInput.h) and [current](https://raw.githubusercontent.com/microsoftconnect/GameInput/main/include/GameInput.h): numeric IIDs — v0 `11BE2A7E-4254-445A-9C09-FFC40F006918`, v1 `40FFB7E4-…`, v2 `BBAA66D2-…`, v3 `20EFC1C7-…`, v4 `F2DAAE4C-4D21-4250-8953-4F791E6279AB` — and explicit declaration order for vtable slots.
- [`GameInputGamepadState`](https://docs.xbox.com/reference/input/gameinput/structs/gameinputgamepadstate.md): public field layout.
- [Console runtime notes](https://docs.xbox.com/build/core-features/common/input/overviews/input-agility-redistributable.md): `GameInput.dll` / `GameInputRedist.dll`, mismatch HRESULT `0x800700D8`.

## 5–10. ABI, semantics, memory, errors, generation
- **ABI facts (A):** factory signature, HRESULT semantics, numeric IIDs, vtable declaration order, method signatures, struct layouts.
- **Unknowns (C/D):** exact console PE import name/ordinal (#1 is third-party-only), which version a target title imports, whether the public header's v0 layout is the GDK console runtime layout, guest struct/float transport, real host input.
- **Nano-COM semantics:** singleton with AddRef; out-pointer null on failure; version selection via IID.
- **Errors:** `S_OK`, `E_NOINTERFACE`, `0x800700D8`, `GAMEINPUT_E_FEATURE_REQUIRES_INSTALL` — public.
- **Generation:** factory/interfaces Windows + Xbox One + Series (A); import binding unevidenced.

## 11–12. Evidence and unknowns
**A** factory/interface/IID/vtable; **C/D** exact import identity and version. Confidence high for factory ABI; medium for version mapping; low for end-to-end input.

## 13–15. Design, tests, dependencies
**M52 spec (bounded v0 factory-only):** register arity 1; create a guest-COM singleton with the published v0 IID; publish the documented v0 vtable in guest memory via the existing M39/M40 COM machinery; implement `QueryInterface`/`AddRef`/`Release` truthfully; return `S_OK` only for v0 and `E_NOINTERFACE` otherwise; every reading/device method remains an explicit `Unsupported` typed fault; no fabricated controller state and no float transport. Tests: IID/arity checks, guest IAT call, vtable slot reads, refcount lifecycle, trace, negative paths. Dependencies: xHoly guest COM (not an Xbox API), `GuestMemory`, host input (absent).

## 16. M52 eligibility
**READY_WITH_LIMITATIONS** — for the factory-only shim described above. Explicit limits: not full GameInput support; import ordinal/version class C; no real host controller; no float axes; registry must **not** become `Implemented` by research alone. If the project requires class-A evidence for the exact Gen9 import before any shim, this degrades to `BLOCKED_INSUFFICIENT_EVIDENCE`. Full readings/devices remain blocked.

## 17. Required new evidence / sources
Microsoft-citable console import name/ordinal and version; statement that the public v0 header layout matches the console runtime; guest struct validation; real host input source. Respect the Microsoft Software License Terms in the GameInput repo before copying header text. Sources: the nine URLs above.

## 18. M52 implementation gate — FAILED

M52 evaluated the bounded v0 factory shim against its prerequisites and did **not** implement it.

Decisive reason: the registry identity `gameinput.dll!GameInputCreate` (ordinal #1) rests on the third-party ScarlettX README. Per `evidence-model.md` §4, third-party reverse engineering is class C and "never a release". A guest-visible factory would therefore present an interface pointer under an unverified Xbox import identity — the same class of cross-module name guessing the project already rejected for `XInputGetState`. Public Microsoft material documents the *API* and its IIDs, but no public source verifies that a Gen9 title imports this DLL/ordinal.

Secondary reasons: the target API version cannot be determined from class-A/B evidence; xHoly has no real host input source; only the `xh_vm.com.dll` infrastructure exists, which is explicitly not an Xbox COM ABI.

**Decision:** `GameInputCreate` remains **Unsupported**. No factory stub, no IID registration and no guest-visible interface were added in M52. This is a gate failure, not an oversight. Re-evaluate only with a Microsoft-citable Gen9 import binding and version.
