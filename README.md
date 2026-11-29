# xHoly

**An evidence-driven, research-stage emulator prototype for Xbox One and Xbox Series X|S.**

xHoly executes small synthetic PE32+ guests through a bounded x86-64 interpreter, resolves their imports against a single Xbox HLE registry, and exports structured execution traces. It is a transparent engineering prototype — **no retail Xbox title has been verified to boot or run**.

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Milestone: M48](https://img.shields.io/badge/milestone-M48-orange.svg)](docs/milestone-48.md)
[![Progress](https://img.shields.io/badge/HLE-85.0%25-green.svg)](#13-project-roadmap)

**Repository:** https://github.com/baummarder/xHoly · **Installation:** [Install.md](Install.md) · **Architecture decisions:** [ADR 0001](docs/adr/0001-target-architecture.md) · **Milestone index:** [docs/](docs/)

---

## 1. Project Overview

xHoly is an independent, source-available research project. Its goal is to understand and reimplement console software interfaces on a general-purpose host, with every claimed API backed by publicly verifiable evidence.

What the project does today:

- Loads and validates synthetic PE32+ images (headers, sections, imports, base relocations).
- Executes a deliberately small x86-64 instruction subset with structured faults.
- Resolves imports through **one** registry, **one** resolver and **one** dispatcher.
- Emulates a guest address space, a guest heap, a guest stack and guest COM objects without exposing host pointers.
- Records ordered diagnostic events and exports versioned traces that the GUI can reopen.

What it explicitly does **not** do: run retail games, emulate the Xbox kernel ABI, emulate Gen9 graphics, or reproduce any proprietary Microsoft implementation. See [Compatibility & Limitations](#14-compatibility--limitations).

Two execution systems coexist and must not be confused:

| System | Guest CPU | Purpose |
|---|---|---|
| PE pipeline (`core::pipeline`) | bounded x86-64 (`X64Cpu`) | synthetic guests, HLE dispatch, trace export |
| Game scaffold (`core::execution`) | AArch64 interpreter | early kernel/input/framebuffer experiments |

Only the first is the Xbox-HLE path described in this README. xHoly VM services (`xh_vm.*`) are real, implemented and tested, but are **not Xbox APIs** and never enter the compatibility rating.

---

## 2. Feature Overview

| Feature | Status | Reality |
|---|---|---|
| PE32+ loading | Implemented | Parse, structural validation, section mapping, DIR64/HIGHLOW relocations |
| Import resolution | Implemented | Per-symbol verdicts shared by analyzer, binder and dispatcher |
| x86-64 CPU | Partial | Bounded GPR-only integer subset; no SSE/AVX, no byte/word ALU |
| Microsoft x64 ABI | Implemented | RCX/RDX/R8/R9 + stack args, shadow-space checks in strict mode, RAX return |
| Guest memory | Implemented | Routed flat window + heap, bounds and protection validation |
| Guest heap | Partial | Bump allocator with raw attributes preserved; Xbox attribute layout is NDA |
| Guest stack | Implemented | Configurable bounds, push/pop overflow and underflow faults |
| Xbox HLE registry | Implemented | 7 modules / 24 entries with explicit evidence strings |
| HLE dispatcher | Implemented | Single runtime, typed faults, bounded failure log and dispatch trace |
| Guest COM | Experimental | xHoly-owned IIDs, objects and vtable slots; no Xbox COM ABI claimed |
| Synthetic guest execution | Implemented | Multi-import guests, sequential HLE calls, defined exit state |
| Execution tracing | Implemented | Schema v1/v2 JSON, versioned import/export, GUI viewer |
| GUI (winit + wgpu) | Partial | Library, emulation preview, logs, trace panels; no PE-launch from GUI |
| Terminal UI (ratatui) | Partial | Library/settings views; no trace viewer |
| CLI analysis & trace | Implemented | `--analyze`, `--trace`, `--guest-test`, versioned trace export |
| Graphics translation | Not implemented | Architecture stub only; no D3D12-XS emulation |
| Retail compatibility | Not implemented | No verified commercial title executes |

Statuses describe implemented, tested code — not roadmap promises.

---

## 3. Architecture

```mermaid
flowchart TB
    subgraph Frontend
        GUI["GUI (winit + wgpu)"]
        TUI["Terminal UI (ratatui)"]
        CLI["CLI (clap)"]
    end

    subgraph Core
        LOADER["PE32+ Loader<br/>parse / validate / relocate"]
        SESSION["GuestSession"]
        CPU["x86-64 CPU<br/>bounded interpreter"]
        MEM["GuestMemory<br/>flat window + GuestHeap"]
        ABI["Microsoft x64 ABI"]
        RESOLVE["HLE Resolver"]
        DISPATCH["HLE Dispatcher"]
        TRACE["Execution Tracing<br/>schema v1/v2"]
    end

    subgraph XboxHLE["Xbox HLE (compatibility rated)"]
        XMEM["xmem.dll"]
        XAM["xam.xex"]
        XG["xg_xs.dll"]
        D3D["d3d12_xs.dll"]
        GI["gameinput.dll"]
    end

    subgraph VM["xHoly VM Services (NOT Xbox APIs)"]
        VMEM["xh_vm.mem.dll"]
        VSYS["xh_vm.sys.dll"]
        VKRN["xh_vm.krn.dll"]
        VSYNC["xh_vm.sync.dll"]
        VCOM["xh_vm.com.dll"]
    end

    CLI --> LOADER
    CLI --> SESSION
    GUI -. "imports exported trace only" .-> TRACE
    TUI --> CLI
    SESSION --> LOADER
    SESSION --> CPU
    SESSION --> MEM
    SESSION --> ABI
    SESSION --> DISPATCH
    DISPATCH --> RESOLVE
    RESOLVE --> XboxHLE
    DISPATCH --> VM
    DISPATCH --> TRACE
    CPU --> MEM
    CPU --> TRACE
```

The GUI currently reaches PE/HLE data only by **importing an exported trace file**; its Launch action runs the separate AArch64 game scaffold. `CLI --trace --trace-file-out <PATH>` writes a versioned trace that the GUI can open directly.

---

## 4. CPU Architecture

`X64Cpu` is a small, explicitly faulting interpreter. Unknown encodings raise `CpuFault::IllegalInstruction` instead of being guessed at.

| Group | Supported | Not supported |
|---|---|---|
| Data movement | `MOV r32/r64,imm`, `MOV r/m,r`, `MOV r,r/m`, `MOV r/m,imm32`, `LEA`, `MOVZX`, `MOVSX`, `MOVSXD` | byte/word `MOV` immediates |
| Arithmetic | `ADD`, `OR`, `ADC`, `SBB`, `AND`, `SUB`, `XOR`, `CMP`, `INC`, `DEC`, `NEG`, `IMUL` (2/3 operand) | `MUL`, `DIV`, `IDIV`, 1-operand `IMUL` |
| Logical | `AND`, `OR`, `XOR`, `TEST r/m,r`, `TEST EAX/RAX,imm32` (`A9`) | `TEST AL,imm8` (`A8`), byte/word ALU |
| Shifts | `SHL`/`SHR` by imm8, by 1, by CL | `SAR`, rotates, `SHLD`/`SHRD`, byte shifts |
| Control flow | `JMP rel8/rel32`, all 16 `Jcc`, `JRCXZ`, `LOOP*`, `CALL rel32`, `CALL r/m64`, `RET`, `SETcc`, `CMOVcc` | far jumps, `INT`/`INT3`, `JECXZ` |
| Stack | `PUSH r64`, `POP r64` with bounds | `PUSH imm`, `PUSH r/m`, `POP r/m` |
| Extensions | `XCHG r/m,r`, `BSWAP r32/r64`, `CWDE/CDQE` (`98`), `CWD/CDQ/CQO` (`99`), `NOP`, `HLT` | 16-bit `CBW`/`CWD`, **SSE/SSE2/AVX: none** (no XMM/YMM registers exist) |

- **Registers:** 16 general-purpose 64-bit registers in x86 encoding order; narrow access by masking. No XMM/YMM, FPU, segment or control registers.
- **Flags:** CF, PF, AF, ZF, SF, OF are modelled with Intel-defined semantics for supported operations. DF, IF and TF are not modelled. Bit 1 is always set.
- **Addressing:** REX (W/R/X/B), ModRM, SIB, disp8/disp32 and RIP-relative. `0x66`, `0x67`, LOCK, segment prefixes and VEX/EVEX are rejected.
- **Faults:** structured `CpuFault` values for illegal instructions, unmapped memory, fetch overflow and stack overflow/underflow; a fault does not retire or advance RIP.

This is **not** a complete x86-64 implementation. Details: [docs/cpu-arithmetic.md](docs/cpu-arithmetic.md), [docs/cpu-control-flow.md](docs/cpu-control-flow.md), [docs/cpu-flags-audit.md](docs/cpu-flags-audit.md).

---

## 5. Guest Execution

The real PE path is:

```text
PE parse → structural validation → image mapping → base relocations
        → import resolution (shared verdicts) → IAT slot registration
        → guest stack + entry sentinel → bounded CPU stepping
        → Microsoft x64 argument reads → one HLE dispatcher → RAX return
        → ordered diagnostics → versioned trace export
```

- The flat resident window is 1 GiB at `0x0200_0000_0000`; the guest heap begins directly above it at `0x0200_4000_0000`.
- `GuestSpace` routes addresses between the flat window and the heap; both reject unmapped, out-of-range and protection-violating access.
- Host backing buffers are never returned to guests; only guest virtual addresses cross the HLE boundary.
- Execution stops on the entry sentinel, a return, an explicit fault, or a step budget (`--max-steps`, default 10 000).

Integration fixtures exercise sequential HLE calls, multiple imports, stack arguments, RIP-relative data and controlled exits. See [docs/guest-com.md](docs/guest-com.md) and [docs/milestone-43.md](docs/milestone-43.md).

---

## 6. Xbox HLE

The Xbox compatibility registry contains **7 modules and 24 function entries**:

| State | Count | Functions |
|---|---:|---|
| Implemented | 2 | `XMemIsToolsMemAvailable`, `XMemGetTitleHeap` |
| PartiallyImplemented | 4 | `XMemAlloc`, `XMemFree`, `XMemGetWin32HeapStatistics`, `XMemGetWin32HeapName` |
| Unsupported | 2 | `D3D12CreateDevice`, `GameInputCreate` |
| Unknown | 16 | XAM, physical-page, virtual-memory, query and graphics exports |

Registered modules: `xam.xex`, `xgameruntime.dll`, `d3d12_xs.dll`, `xmem.dll`, `xg_xs.dll`, `gameinput.dll`, `msvcp140.dll`.

Both implemented APIs are class-A public Microsoft documentation for Xbox One family and Xbox Series consoles:

- `BOOL XMemIsToolsMemAvailable()` — `FALSE` is truthful because xHoly has no profiling mode.
- `PVOID XMemGetTitleHeap()` — `NULL` is truthful because xHoly has no Xbox title partition.

The four partial entries implement only documented, truthful failure paths; their success paths require Xbox Win32 heap objects or NDA attribute semantics and are not simulated. NDA-gated structures (`XALLOC_ATTRIBUTES`, `XMEM_BASIC_INFORMATION`, `XMEM_WORKING_SET_STATISTICS`) are **not** recreated from Windows analogues.

Every entry carries an evidence string. The release gate is documented in [docs/research/evidence-model.md](docs/research/evidence-model.md); the full API inventory is [docs/xbox-hle-inventory.md](docs/xbox-hle-inventory.md); the 95 % feasibility analysis is [docs/research/m46-95-percent-roadmap.md](docs/research/m46-95-percent-roadmap.md).

---

## 7. GUI

The windowed GUI provides:

- Game library with search, metadata and cached cover art.
- Emulation view with the **actual guest framebuffer** from the AArch64 scaffold, console log and an FPS reading.
- Diagnostics tabs: console, HLE trace timeline, registers, imports, HLE calls, faults and boot trace.
- Settings for resolution, frame pacing, theme, GPU preference and post-processing.
- Versioned trace open/save (Ctrl+O / Ctrl+S) and trace refresh (Ctrl+R).

Honest limits: the GUI Launch action does **not** run the PE/HLE pipeline; CPU/GPU/memory gauges show `n/a` until measured; save-state, load-state, cheats and eject are UI placeholders. The terminal UI offers library, detail and settings views but no trace viewer.

---

## 8. CLI

Verified from `xholy --help`:

```bash
# Derived roadmap report (no compatibility claim)
cargo run -- --progress

# Read-only import analysis; the image is never executed
cargo run -- --analyze path/to/guest.exe
cargo run -- --analyze path/to/guest.exe --json

# Execute a PE32+ guest in the bounded HLE pipeline
cargo run -- --trace path/to/guest.exe --max-steps 10000
cargo run -- --trace path/to/guest.exe --trace-out trace.txt

# Export a versioned trace the GUI can open
cargo run -- --trace path/to/guest.exe --trace-file-out trace.xholy-trace.json
cargo run -- --gui --gui-trace trace.xholy-trace.json

# Self-contained synthetic boot trace
cargo run -- --guest-test
cargo run -- --guest-test --json

# Synthetic lifecycle guest: allocate, write, read, query, free, defined exit
cargo run -- --guest-lifecycle
cargo run -- --guest-lifecycle --lifecycle-trace-out lifecycle.xholy-trace.json
cargo run -- --gui --gui-trace lifecycle.xholy-trace.json

# Media discovery and legacy game scaffold
cargo run -- --drives
cargo run -- --mount D:\ --list
cargo run -- --game path/to/image

# Frontends
cargo run -- --gui
cargo run -- --gui-tui
cargo run -- --gui-headless --max-frames 300
```

`--json` keeps its original bare-report shape. Use `--trace-file-out` for the versioned, GUI-importable document.

---

## 9. Installation

See [Install.md](Install.md) for platform setup and runtime dependencies. Do not duplicate those instructions here.

---

## 10. Build from Source

Requirements actually used by the workspace: a stable Rust toolchain with Cargo, and a C/C++ toolchain for `build.rs`-driven native components. GPU backends are selected at runtime (Vulkan → OpenGL → Software).

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

The crate uses a single Cargo workspace with a library and one binary. No Microsoft SDK, GDK or proprietary Xbox package is required.

---

## 11. Testing

| Layer | Command / location | What it verifies |
|---|---|---|
| Unit tests | `cargo test --lib` | CPU semantics, flags, ABI, registry, resolver, heap bounds, progress derivation |
| Integration tests | `cargo test --workspace` | Guest IAT dispatch, synthetic guests, COM, trace round-trips, CLI |
| CPU tests | `src/core/cpu/x64.rs` | Decoding, flags, faults, 45 x64 unit tests |
| Synthetic guest tests | `tests/synthetic_guest_runtime_tests.rs` | Three-call lifecycle, failure exits, HLE failure, step limit, trace re-import |
| HLE tests | `tests/guest_xbox_api_tests.rs`, `tests/m46_*`, `tests/m47_*` | Evidence states, arity faults, guest pointers, blocker boundaries |
| GUI/CLI tests | `tests/gui*`, `tests/cli_progress_tests.rs`, `tests/m48_cli_trace_tests.rs` | Panels, progress block, versioned trace export |

All four quality gates (`fmt --check`, `check`, `test`, `clippy -D warnings`) pass at M48. Progress numbers are asserted by unit tests that compare the README block with generated output byte-for-byte.

---

## 12. Test Results

At M48 the workspace test suite is green: 566 library tests plus all integration suites, with zero failures and zero Clippy warnings. Exact counts are produced by `cargo test --workspace` and may change as tests are added.

---

## 13. Project Roadmap

Milestones M33–M47 established the loader, CPU subset, HLE registry, guest COM, trace schema and evidence gates. M48 added verified CPU instructions, GUI-importable CLI traces and this README. M49 adds a reusable synthetic multi-call guest runtime, three more x64 instructions and a correction to CWDE semantics. Next technical goals are documented in [docs/milestone-49.md](docs/milestone-49.md) and [ROADMAP.md](ROADMAP.md); open research areas include `XMemMakeTag` packing, `XMEM_BASIC_INFORMATION` and additional class-A/B Xbox APIs. No completion dates are promised.

### Progress report (derived)

The following block is generated from [`progress.json`](progress.json) by [`src/progress.rs`](src/progress.rs) (a unit test fails if this README section goes stale). Run `xholy --progress` for the same report on the command line.

**Overall roadmap completion: 62.2%**

`[▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░] 62.2%`

| Category | Weight | Completion |
|---|---:|---:|
| CPU & Execution | 20% | 40.0% |
| HLE & System Runtime | 20% | 85.0% |
| GPU & Shader Translation | 20% | 50.0% |
| Memory & Storage | 10% | 82.5% |
| Audio & Input | 10% | 50.0% |
| Game Compatibility & Boot | 15% | 60.0% |
| GUI & Infrastructure | 5% | 100.0% |

Last verification: 2026-11-29.

Calculation: each task adds `weight x credit` to its category, where credit is 0 for Planned and Blocked, 0.5 for Partially Implemented, and 1 for Implemented and Verified. Task weights total 100 within each category, so the category sum is its completion percentage. Overall completion is the category completion weighted by the category weights. Everything is derived from `progress.json` by `src/progress.rs`. This measures roadmap progress only, not game compatibility, production readiness or retail boot success.

---

## 14. Compatibility & Limitations

- **No retail Xbox game has been verified to boot or run.**
- No Xbox kernel ABI, no kernel interrupt model and no title-process emulation.
- No complete x86-64 decoder: SSE/AVX, byte/word ALU, system instructions and many addressing forms are absent.
- No Gen9 GPU emulation, no D3D12-XS implementation and no shader translation.
- No GDK dependency and no proprietary Microsoft SDK content.
- Xbox HLE coverage of 85 % is a **roadmap metric**, not a statement about game compatibility.
- Two of 24 Xbox registry entries are fully implemented; 16 remain Unknown by design.
- GUI launch uses a different, experimental execution path; it is not evidence of Xbox compatibility.

---

## 15. Legal & Research Policy

xHoly is an independent reimplementation effort released under Apache-2.0. It contains no Microsoft SDK or GDK components, no proprietary emulator code, no commercial games and no copyrighted game dumps. Every Xbox API implementation is grounded in publicly accessible documentation or explicitly labelled partial/experimental; class-C third-party reverse engineering and NDA-derived knowledge are never used to justify a released implementation. Unknown semantics are documented as unknown rather than guessed. See [docs/adr/0001-target-architecture.md](docs/adr/0001-target-architecture.md) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

---

## 16. Contributing

Bug reports should include the exact command, the guest fixture or PE file, and the exported trace. Feature requests must identify publicly verifiable evidence for any claimed Xbox API. Pull requests should keep one registry, one resolver and one dispatcher, add unit and synthetic-guest tests, and run all four quality gates. Coding standards and review expectations are in [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

---

## 17. License

Apache License 2.0. See [LICENSE](LICENSE) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

---

## 18. Acknowledgements

This project builds on publicly documented material: Microsoft's Xbox GDK documentation at `docs.xbox.com`, the Microsoft x64 calling-convention documentation, the public PE/COFF specification, and the open-source Rust, wgpu, winit and ratatui ecosystems. Thanks to every contributor who improves evidence quality and test coverage. No proprietary SDK or commercial title is included or required.
