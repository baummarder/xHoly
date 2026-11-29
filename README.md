<div align="center">

# xHoly

### An evidence-driven research emulator for Xbox One and Xbox Series X|S

**Independent systems research · Rust · PE32+ · x86-64 · HLE · structured tracing**

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-2ea043.svg)](LICENSE)
[![Milestone: M50](https://img.shields.io/badge/milestone-M50-2ea043.svg)](docs/milestone-49.md)
[![HLE roadmap: 85.0%](https://img.shields.io/badge/HLE%20roadmap-85.0%25-2ea043.svg)](#15-current-development-status)
[![Overall roadmap: 62.2%](https://img.shields.io/badge/overall-62.2%25-57606a.svg)](#15-current-development-status)

**[Overview](#2-project-overview)** · **[Features](#3-feature-overview)** · **[Architecture](#4-architecture)** · **[Guest execution](#5-guest-execution-pipeline)** · **[Memory](#6-memory-architecture)** · **[HLE](#7-hle-system)** · **[Status](#15-current-development-status)** · **[Legal](#13-legal-and-compliance)**

</div>

---

> **Status:** research prototype. xHoly executes *synthetic* PE32+ guests through a bounded x86-64 interpreter and a single Xbox HLE dispatcher. **No retail Xbox title has been verified to boot or run**, and no game compatibility is claimed.

---

## Table of contents

1. [Project introduction](#1-project-introduction)
2. [Project overview](#2-project-overview)
3. [Feature overview](#3-feature-overview)
4. [Architecture](#4-architecture)
5. [Guest execution pipeline](#5-guest-execution-pipeline)
6. [Memory architecture](#6-memory-architecture)
7. [HLE system](#7-hle-system)
8. [Synthetic guest lifecycle](#8-synthetic-guest-lifecycle)
9. [Compatibility limitations](#9-compatibility-limitations)
10. [Installation and building](#10-installation-and-building)
11. [Documentation](#11-documentation)
12. [Legal and compliance](#12-legal-and-compliance)
13. [Licensing](#13-licensing)
14. [Contributing](#14-contributing)
15. [Current development status](#15-current-development-status)
16. [Roadmap and acknowledgements](#16-roadmap-and-acknowledgements)

---

## 1. Project introduction

xHoly is an independent, source-available research project that studies how a console's software interfaces can be reimplemented on a general-purpose host. It targets the **Xbox One family and Xbox Series X|S** software environment.

The project is built around a strict principle: **an API is only implemented when its signature, parameters, return semantics and error behaviour are backed by publicly verifiable evidence.** Where evidence is incomplete, the interface stays unknown rather than being guessed.

Practical goals:

- understand PE32+ loading, relocation and import resolution in a guest context;
- execute a small, well-tested subset of x86-64 with structured faults;
- implement a single, evidence-gated Xbox HLE layer;
- make every execution step inspectable through versioned traces;
- keep research scaffolding visibly separate from actual Xbox APIs.

xHoly is not affiliated with Microsoft, Xbox, Rockstar Games or Take-Two Interactive. See [Legal and compliance](#12-legal-and-compliance).

---

## 2. Project overview

| Question | Answer |
|---|---|
| What is it? | A Rust research prototype with a PE32+ loader, bounded x86-64 interpreter, guest memory model, HLE registry/dispatcher and trace subsystem. |
| Why does it exist? | To explore console software-interface reimplementation using evidence-based engineering rather than assumption or copied code. |
| What is modular? | Loader, pipeline, CPU, memory, ABI, HLE and diagnostics are separate crates/modules behind stable seams. |
| What stage is it in? | Active research. Synthetic guests run end to end; retail compatibility is not demonstrated. |
| What is explicitly out of scope? | Retail game execution, Xbox kernel ABI reproduction, Gen9 GPU emulation, D3D12-XS implementation, proprietary SDK integration. |

Two execution systems coexist and must not be confused:

| System | Guest CPU | Role |
|---|---|---|
| PE pipeline (`core::pipeline`) | bounded x86-64 (`X64Cpu`) | synthetic guests, HLE dispatch, trace export — the Xbox-HLE research path |
| Game scaffold (`core::execution`) | AArch64 interpreter | early kernel/input/framebuffer experiments |

The GUI Launch action uses the **second** system. It does not launch PE/HLE guests. The GUI reaches PE/HLE data only by importing an exported trace file.

---

## 3. Feature overview

Statuses describe code that exists and is tested — not roadmap promises.

| Feature | Status | What actually exists |
|---|---|---|
| PE32+ loading | Implemented | Parse, structural validation, section mapping, base relocations (DIR64/HIGHLOW) |
| Import resolution | Implemented | One shared resolver used by analyzer, binding and dispatch |
| x86-64 CPU interpreter | Partially implemented | Bounded 8/16/32/64-bit GPR subset, prefix/ModRM/SIB/REX/RIP-relative decoding, structured faults |
| Guest memory | Implemented | Routed flat window + guest heap, bounds and protection validation |
| Guest allocation | Partially implemented | Bump allocator; raw XMem attributes recorded, never decoded |
| Guest stack | Implemented | Configurable bounds, push/pop overflow and underflow faults |
| Microsoft x64 ABI | Implemented | RCX/RDX/R8/R9, stack arguments, shadow-space checks in strict mode, RAX return |
| Xbox HLE registry | Implemented | 7 modules, 24 evidence-bearing entries |
| HLE resolver / dispatcher | Implemented | One runtime, typed faults, bounded failure log and dispatch trace |
| Guest COM | Experimental | xHoly-owned IIDs, objects and vtable slots; no Xbox COM ABI claimed |
| Synthetic guest execution | Implemented | Three-call lifecycle program with defined success/failure exits |
| Trace export / import | Implemented | `xholy-trace` schema v2, v1 import compatibility, validation |
| GUI trace inspection | Implemented | Timeline, registers, imports, HLE calls, faults and boot panels |
| GUI PE launch | Not implemented | Launch runs the legacy AArch64 scaffold |
| GPU research | Experimental | Host presentation (wgpu/Vulkan/OpenGL/software); no guest draw translation |
| Xbox kernel research | Unsupported | No verified Gen9 kernel ABI; XAM ordinals are Xbox 360-only context |
| Gen9 GPU / D3D12-XS | Unsupported | Architecture stub only; no device, resources or draw calls |
| Retail compatibility | Not implemented | No demonstrated boot or game execution |

---

## 4. Architecture

![xHoly architecture](assets/readme/diagrams/architecture.svg)

```mermaid
flowchart LR
    CLI[CLI] --> LOAD[PE32+ loader]
    CLI --> SESSION[GuestSession]
    GUI[GUI trace viewer] -. imported trace .-> TRACE
    SESSION --> CPU[x86-64 interpreter]
    SESSION --> MEM[GuestMemory / GuestSpace]
    SESSION --> ABI[Microsoft x64 ABI]
    SESSION --> DISP[HLE dispatcher]
    DISP --> RES[HLE resolver]
    RES --> XBOX[Xbox HLE registry]
    DISP --> VM[xHoly VM services]
    CPU --> TRACE[Execution trace]
    DISP --> TRACE
    TRACE --> GUI
```

Solid components are implemented; dashed links show the trace-only GUI bridge. The full-size original diagram is in [`assets/readme/diagrams/architecture.svg`](assets/readme/diagrams/architecture.svg).

Design rules:

- one registry, one resolver, one dispatcher;
- guest addresses never become host pointers;
- xHoly VM services (`xh_vm.*`) live in a separate namespace and are never counted as Xbox APIs;
- no second CPU or loader is introduced for tests.

---

## 5. Guest execution pipeline

![Synthetic guest execution](assets/readme/diagrams/guest-execution.svg)

The implemented path is:

1. **PE32+ parse and validation** — headers, sections, imports, base relocations.
2. **Image mapping** into the 1 GiB flat resident window.
3. **Import resolution** — every symbol gets a verdict from the shared resolver.
4. **Guest setup** — stack bounds, entry sentinel, registered IAT slots.
5. **CPU stepping** — bounded instructions; unknown encodings raise structured faults.
6. **ABI argument reads** — registers first, then stack arguments; RAX receives the return value.
7. **HLE dispatch** — the single runtime completes, fails, or reports Unknown/Unsupported.
8. **Stop and report** — one `StopReason` is recorded with CPU state and events.
9. **Trace export** — versioned JSON that the GUI can reopen.

Possible stop reasons include `Returned`, `Halted`, `ExitedImage`, `StepsExhausted`, `Fault`, `AbiFault`, `UnsupportedImport`, `UnknownImport` and `HleFailure`. A guest that merely stops is **not** treated as successful; tests assert an explicit result marker.

The diagram does not imply a GUI launch path for PE files. See [`assets/readme/diagrams/guest-execution.svg`](assets/readme/diagrams/guest-execution.svg).

---

## 6. Memory architecture

![Memory model](assets/readme/diagrams/memory-model.svg)

Four concepts are kept strictly apart:

| Concept | Implementation | Rule |
|---|---|---|
| Xbox guest address space | conceptual layout around `regions::TITLE` | guest virtual addresses only |
| xHoly `GuestHeap` | bump region at `XMEM_HEAP_BASE`, 8 GiB, 16-byte fallback alignment | xHoly bookkeeping, **not** an Xbox title heap |
| Guest stack | top at `XMEM_HEAP_BASE`, 64 KiB window | bounds enforced on push/pop |
| Host backing memory | per-allocation `Vec<u8>` inside the heap and flat buffer | never exposed to the guest |

`GuestSpace` routes addresses between the flat window and the heap. Both backends reject unmapped ranges, crossing-allocation access, double frees and protection violations. `XMemGetTitleHeap()` returns `NULL` because there is no Xbox title partition; no guest pointer is fabricated.

NDA-gated layouts (`XALLOC_ATTRIBUTES`, `XMEM_BASIC_INFORMATION`, `XMEM_WORKING_SET_STATISTICS`) are not recreated from Windows analogues. See [`assets/readme/diagrams/memory-model.svg`](assets/readme/diagrams/memory-model.svg) and [memory notes](docs/milestone-49-memory-safety.md).

---

## 7. HLE system

![HLE pipeline](assets/readme/diagrams/hle-pipeline.svg)

The Xbox compatibility registry currently contains **7 modules and 24 function entries**:

| State | Count | Meaning |
|---|---:|---|
| Implemented | 2 | full documented behaviour under xHoly's platform model |
| PartiallyImplemented | 7 | documented, truthful failure paths only |
| Unsupported | 2 | known name, no implementable interface |
| Unknown | 13 | evidence gate not passed |

Modules: `xam.xex`, `xgameruntime.dll`, `d3d12_xs.dll`, `xmem.dll`, `xg_xs.dll`, `gameinput.dll`, `msvcp140.dll`.

Fully implemented APIs:

- `XMemIsToolsMemAvailable()` → `FALSE` is truthful because xHoly has no profiling mode.
- `XMemGetTitleHeap()` → `NULL` is truthful because xHoly has no Xbox title heap.

Partially implemented APIs: `XMemAlloc`, `XMemFree` (attributes recorded verbatim, NDA layout not decoded), `XMemGetWin32HeapStatistics` and `XMemGetWin32HeapName` (documented failure paths only, no fabricated success).

Evidence policy:

| Class | Meaning | Release? |
|---|---|---|
| A | direct, unambiguous official documentation for the exact Xbox API and platform | yes, if all required fields are A/B |
| B | multiple reliable sources covering signature and main semantics | yes for the covered subset |
| C | third-party reverse engineering, Windows analogies or adjacent APIs | **no** |
| D | NDA-restricted, unknown or incomplete | **no** |

No API is promoted to improve a percentage. `HleRuntime::with_foundation()` registers six implementations; `with_xh_vm()` adds 22 xHoly VM services that are explicitly not Xbox APIs. Full inventory: [`docs/xbox-hle-inventory.md`](docs/xbox-hle-inventory.md). See [`assets/readme/diagrams/hle-pipeline.svg`](assets/readme/diagrams/hle-pipeline.svg).

---

## 8. Synthetic guest lifecycle

![Synthetic lifecycle](assets/readme/diagrams/synthetic-lifecycle.svg)

The M49 fixture `pe64::synthetic_lifecycle_guest()` builds a PE32+ program with three `xmem.dll` imports:

| IAT RVA | Import | Arity |
|---|---|---:|
| `0x1600` | `XMemAlloc` | 2 |
| `0x1610` | `XMemFree` | 2 |
| `0x1620` | `XMemIsToolsMemAvailable` | 0 |

Program flow:

1. allocate 64 bytes through HLE;
2. write marker `0x22` through the returned guest pointer;
3. read it back through `GuestSpace`;
4. compare and branch on mismatch;
5. call the argument-free query and require `FALSE`;
6. free the exact pointer;
7. return with `RAX = 0x4D39`; failure writes `RAX = 0`.

Success requires three ordered dispatches, a guest pointer inside `XMEM_HEAP_BASE`, 16-byte fallback alignment, the marker round-trip and `StopReason::Returned`. Negative cases produce a defined failure exit, a typed `HleFailure`, or `StepsExhausted`. Seven integration tests cover these paths.

This validates a **synthetic connected execution path**. It does not demonstrate retail game compatibility. See [`tests/synthetic_guest_runtime_tests.rs`](tests/synthetic_guest_runtime_tests.rs) and [`docs/milestone-49-guest-runtime.md`](docs/milestone-49-guest-runtime.md).

---

## 9. Compatibility limitations

- **No retail Xbox game has been verified to boot or run.**
- The `X64Cpu` interpreter has no SSE/SSE2/AVX state (a separate WASM JIT research branch models some SIMD, but it is not the PE guest path).
- Integer operand sizes 8/16/32/64 and the documented MOV/ALU/MUL/DIV/bit/atomic-style/environment families are implemented, along with MOVS/STOS/LODS/CMPS/SCAS and bounded REP/REPE/REPNE. SSE/AVX, `LOCK`, address-size override, system calls and most other system instructions are absent.
- No complete Xbox kernel ABI; XAM ordinals come from Xbox 360 material and are not used as evidence.
- No Gen9 GPU, no D3D12-XS device/resources/draw calls, no shader translation.
- No GDK dependency and no proprietary SDK material.
- The GUI Launch path is a different, experimental system.

The percentages in this README are **internal roadmap coverage**. They do not represent Xbox game compatibility, hardware accuracy or functional completeness.

---

## 10. Installation and building

See **[Install.md](Install.md)** for platform setup and runtime dependencies. This README does not duplicate or contradict those instructions.

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

A stable Rust toolchain with Cargo and a C/C++ toolchain for `build.rs` are used by the workspace. No Microsoft SDK is required.

Verified CLI commands:

```bash
cargo run -- --progress
cargo run -- --analyze path/to/guest.exe
cargo run -- --trace path/to/guest.exe --trace-file-out trace.xholy-trace.json
cargo run -- --guest-test
cargo run -- --guest-lifecycle
cargo run -- --guest-lifecycle --lifecycle-trace-out lifecycle.xholy-trace.json
cargo run -- --gui --gui-trace lifecycle.xholy-trace.json
cargo run -- --gui-tui
cargo run -- --drives
cargo run -- --mount D:\ --list
cargo run -- --game path/to/image
```

`--json` keeps its original bare-report shape; `--trace-file-out` and `--lifecycle-trace-out` write versioned, GUI-importable documents.

---

## 11. Documentation

| Topic | Document |
|---|---|
| Architecture decision record | [ADR 0001](docs/adr/0001-target-architecture.md) |
| API inventory and evidence | [docs/xbox-hle-inventory.md](docs/xbox-hle-inventory.md) |
| Evidence model | [docs/research/evidence-model.md](docs/research/evidence-model.md) |
| 95 % feasibility roadmap | [docs/research/m46-95-percent-roadmap.md](docs/research/m46-95-percent-roadmap.md) |
| CPU semantics | [docs/cpu-arithmetic.md](docs/cpu-arithmetic.md), [docs/cpu-control-flow.md](docs/cpu-control-flow.md) |
| Guest COM | [docs/guest-com.md](docs/guest-com.md) |
| M49 milestone | [docs/milestone-49.md](docs/milestone-49.md) |
| Legal policy | [LEGAL.md](LEGAL.md) |
| Trademark policy | [TRADEMARKS.md](TRADEMARKS.md) |
| Research rules | [docs/legal/RESEARCH_POLICY.md](docs/legal/RESEARCH_POLICY.md) |
| Technical vs legal status | [docs/legal/COMPATIBILITY_MATRIX.md](docs/legal/COMPATIBILITY_MATRIX.md) |
| Licences | [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) |

All original diagrams live in [`assets/readme/diagrams/`](assets/readme/diagrams/). The screenshots directory intentionally contains no simulated product images; see [its note](assets/readme/screenshots/README.md).

---

## 12. Legal and compliance

xHoly is an independent research project. It is **not** affiliated with, endorsed by, sponsored by or approved by Microsoft, Xbox, Rockstar Games or Take-Two Interactive. All third-party trademarks belong to their respective owners.

Key points:

- Research is conducted under applicable copyright/interoperability law, notably [§ 69a/69d/69e UrhG](https://www.gesetze-im-internet.de/urhg/__69e.html) and [EU Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24/oj/eng). These exceptions are narrow and conditional — **not** a blanket permission.
- No Microsoft SDK, GDK, NDA material, firmware, keys, proprietary source code or game assets are distributed.
- Third-party names are used only for identification and compatibility context; no official branding is copied.
- No company has been contacted, and no permission or partnership is claimed.

Detailed sources, uncertainties and policies: [LEGAL.md](LEGAL.md) · [TRADEMARKS.md](TRADEMARKS.md) · [Research policy](docs/legal/RESEARCH_POLICY.md) · [Compatibility matrix](docs/legal/COMPATIBILITY_MATRIX.md) · [Rightsholder channels](docs/legal/RIGHTSHOLDER_CONTACTS.md).

**This documentation is informational and is not legal advice.** Users must comply with applicable law and licences.

---

## 13. Licensing

xHoly is licensed under **Apache License 2.0** ([LICENSE](LICENSE)). Direct Rust dependencies use MIT, Apache-2.0, dual MIT/Apache or CC0 licences; the bundled Inter font is under SIL OFL 1.1. Crate metadata has not been separately legal-reviewed, and the Scala build's dependencies are flagged as outside the Cargo audit. Full details and unresolved items: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

---

## 14. Contributing

Bug reports should include the exact command, fixture or PE file, and an exported trace. Feature requests must identify publicly verifiable evidence for any proposed Xbox API. Pull requests should keep one registry, one resolver and one dispatcher; add unit and synthetic-guest tests; and run all four quality gates. See [CONTRIBUTING.md](CONTRIBUTING.md), [Agents.md](Agents.md) and the [research policy](docs/legal/RESEARCH_POLICY.md).

---

## 15. Current development status

### Registry

| Metric | Verified value |
|---|---:|
| Xbox HLE modules | 7 |
| API entries | 24 |
| Implemented | 2 |
| PartiallyImplemented | 7 |
| Unsupported | 2 |
| Unknown | 13 |
| Registered foundation implementations | 9 |
| xHoly VM modules / services (not Xbox APIs) | 5 / 22 |
| x86-64 interpreter unit tests | 96 |

### Progress report (derived)

The following block is generated from [`progress.json`](progress.json) by [`src/progress.rs`](src/progress.rs); a unit test fails if it goes stale. Run `xholy --progress` for the same output.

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

## 16. Roadmap and acknowledgements

M33–M48 established the loader, CPU subset, HLE registry, guest COM, trace schema and evidence gates. M49 added a connected synthetic multi-call guest, further x64 instructions and a CWDE correction. Next technical goals: more synthetic programs with stack arguments, COM calls and negative paths; continued search for class-A/B scalar Xbox APIs; keep the evidence gate and progress formula unchanged. No dates are promised.

Thanks to the public documentation authors and open-source ecosystems (Rust, wgpu, winit, ratatui, Inter) that make independent research possible. No proprietary SDK or commercial game content is included or required.
