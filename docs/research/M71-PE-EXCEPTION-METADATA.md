# M71 — PE32+ Exception Directory + UNWIND_INFO read-only parsing

**Status:** implemented and tested on Windows x86-64 for synthetic PE32+ guests.
No Xbox kernel/HLE/GPU/retail claim. Linux **not** runtime-tested.

## 1. Milestone title

`M71-PE-EXCEPTION-METADATA`: parse and expose PE32+ exception metadata
(`IMAGE_DIRECTORY_ENTRY_EXCEPTION` → `.pdata` `RUNTIME_FUNCTION[]`, and
`UNWIND_INFO` `.xdata`) as structured, bounds-checked, read-only data.

## 2. Technical justification (chosen over the alternatives)

A read-only audit of this repository (see "M71 audit" summary) found, ranked:

1. **Xbox kernel + HLE coverage** is the largest compatibility gap, but it is
   **blocked on class-A Gen9 evidence** (no verified Xbox kernel ABI, no
   Game-Core/D3D12-XS/XAM Gen9 signatures; `docs/research/M56`, ADR 0001,
   `progress.json` `hle-xam`/`boot-retail` Blocked). Implementing it would
   invent Xbox APIs, which the evidence model forbids. Not tractable honestly.
2. **Xbox One + Series X|S container loading** (XVC/XVD/MSIXVC/…,
   `MicrosoftGame.Config`) is blocked on Xbox-specific format evidence and
   cryptographic/retail access controls; no class-A source available here. Not
   tractable honestly.
3. **CPU completeness** (SSE/AVX/FPU, full `RFLAGS`, guest SEH, native
   XMM/guest-thread state) is a large effort; the native backend is still a
   closed 3-program test subset, not arbitrary PE native execution.
4. **M70 guest threads are implemented but unwired** into `GuestSession`,
   `GuestCpuContext`, `GuestMemoryMap`, TLS, native, or `hle::kernel`, and
   there is no verified Xbox scheduler ABI to bind them to. Large and
   evidence-limited.
5. **PE32+ guest exception metadata is absent.** `pe64::validate` checks only
   `IMAGE_SCN_MEM_EXECUTE`, `parse` reads only data directories 1/5/9, the
   exception directory (index 3) and `.pdata`/`.xdata` are ignored, and guest
   execution always stops on `CpuFault` with no exception table exposed.

M71 addresses blocker 5 because it is a **real dependency**, **evidence-clean**
(public PE32+ format, not Xbox invention), **fits the existing architecture**
(additive to `core::loader::pe64`, no second dispatcher, no new abstraction
that duplicates anything), has **measurable acceptance criteria**, and is
**reproducibly testable**. It does **not** pretend to implement SEH.

## 3. Scope / work packages

- `src/core/loader/pe64.rs` (not protected): 
  - `IMAGE_DIRECTORY_ENTRY_EXCEPTION = 3`;
  - `UNW_FLAG_EHANDLER`/`UNW_FLAG_UHANDLER`/`UNW_FLAG_CHAININFO`;
  - `RUNTIME_FUNCTION_ENTRY_SIZE`/`UNWIND_INFO_HEADER_SIZE`/`UNWIND_CODE_SIZE`;
  - `RuntimeFunction`, `UnwindCode` (+`op()`/`info()`), `UnwindInfo`
    (+`has_exception_handler`/`has_termination_handler`/`has_chained_entry`);
  - `exception_directory(image) -> Result<Vec<RuntimeFunction>, Pe64Error>`;
  - `unwind_info(image, &RuntimeFunction) -> Result<UnwindInfo, Pe64Error>`.
- `tests/m71_exception_metadata_tests.rs` (new): synthetic PE32+ with
  `.text`/`.pdata`/`.xdata`; happy path; no-directory empty; malformed ordering
  structured; out-of-bounds unwind structured.

## 4. Dependencies

- `pe64::Pe64Image` (`bytes`, `size_of_image`, `section_at`, `read_rva`),
  `Pe64Error`, existing `u32at`, `IMAGE_FILE_MACHINE_AMD64`, `PE32PLUS_MAGIC`.
- No dependency on protected M65 WIP, `hle::*`, `pipeline`, `GuestSession`,
  `X64Cpu`, `GuestMemoryMap`, `native`, or `kernel`. Pipeline `GuestSession`
  intentionally **not** modified; call `pe64::exception_directory` on a
  `Pe64Image`. (A `GuestSession` helper would require retaining the original
  `Pe64Image`, which it does not; no change made.)

## 5. Files expected to change

- `src/core/loader/pe64.rs` (additive; nothing removed; protected files untouched).
- `tests/m71_exception_metadata_tests.rs` (new).
- `docs/research/M71-PE-EXCEPTION-METADATA.md` (new, this file).

No changes to `hle/*`, `progress.json`, `README`, `Cargo.toml`, protected
uncommitted M65 WIP, `INSTALL.md`/`Install.md`, `.vscode`, `docs/HLE-95-RESEARCH.md`.

## 6. Acceptance criteria

1. `IMAGE_DIRECTORY_ENTRY_EXCEPTION` read; `.pdata` `RUNTIME_FUNCTION[]`
   parsed into `RuntimeFunction`, 12-byte stride, count = size/12, rejects
   `size % 12 != 0`.
2. `begin_address < end_address`, `end_address <= size_of_image`, `begin`
   inside a section, `unwind_info_address` inside a section; `Malformed`
   otherwise; no panic on malformed input; empty vec when no directory.
3. `UNWIND_INFO` header (version/flags/prolog/count/frame) parsed; `count`
   `UNWIND_CODE`s (2-byte, padding-to-even skipped) parsed; `UNW_FLAG_*`
   exposed; `exception_handler` RVA when `UNW_FLAG_EHANDLER|UHANDLER`; chained
   `RuntimeFunction` when `UNW_FLAG_CHAININFO`; `handler_data_rva` when
   handler present; bounds-checked `Malformed`; never executed.
4. `cargo check --workspace` green; new tests `m71_exception_metadata_tests`
   4/4; existing `pe64` + `pipeline` + `m67_tls` + `m68` + `m69` + `m70`
   tests still green; no second dispatcher; nothing in protected files changed.

## 7. Explicit non-goals

No Windows SEH; no exception dispatch; no stack unwinding; no `RtlVirtualUnwind`;
no `__CxxFrameHandler*`; no `ScopeTable` execution; no `SAFESEH`; no `dir(10)`
load-config; no CFG/GS; no `INT*`/`IRET`; no `CpuFault`→guest-exception
conversion; no `panic=abort` change; no native `GuestSession`; no XMM/FPU; no
Xbox kernel/HLE/GPU; no Xbox container; no retail-Xbox claim; no progress
metric change. Public PE format facts only; no invented Xbox structure layouts.

## 8. Platform results

Windows x86-64 **tested** (`cargo check`, `cargo test`, `clippy -D warnings`,
`git diff --check`). Linux **not tested**. No new platform-specific code.
