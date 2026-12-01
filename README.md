<div align="center">

<img src="assets/icons/xHoly-icon.png" alt="xHoly" width="180">

# xHoly

### Evidence-driven research into Xbox console software interfaces

[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-2ea043.svg)](LICENSE)
[![Milestone: M67](https://img.shields.io/badge/milestone-M67-2ea043.svg)](docs/research/M67-NATIVE-RUNTIME.md)
[![Rust](https://img.shields.io/badge/Rust-stable-dea584.svg)](Cargo.toml)
[![Roadmap: HLE 85.0%](https://img.shields.io/badge/HLE%20roadmap-85.0%25-2ea043.svg)](#4-current-project-status)
[![Roadmap: overall 62.2%](https://img.shields.io/badge/overall-roadmap-62.2%25-57606a.svg)](#4-current-project-status)

**Synthetic PE32+ · bounded x86-64 · one HLE registry · structured traces · Windows + Linux**

</div>

> **Status:** research prototype. xHoly runs **synthetic** PE32+ guests through a bounded x86-64 interpreter and a single Xbox HLE dispatcher. A controlled native x64 test backend exists but does **not** execute Xbox PE files. **No retail Xbox game has been verified to boot or run.**

---

## 2. About xHoly

xHoly studies how Xbox One and Xbox Series X|S software interfaces can be reimplemented independently from publicly verifiable evidence. Every Xbox API claim is gated by documentation, and unsupported behavior stays `Unknown` instead of being guessed.

The project keeps two execution systems visibly separate:

| System | Guest CPU | Role |
|---|---|---|
| PE pipeline (`core::pipeline`) | bounded x86-64 (`X64Cpu`) | synthetic guests, HLE dispatch, trace export |
| Game scaffold (`core::execution`) | AArch64 interpreter | early kernel/input/framebuffer experiments, not retail games |

The GUI **does not launch PE guests**; it imports exported traces.

---

## 3. Project Goals

- Load and inspect PE32+ images with one parser and one import resolver.
- Execute a small, explicitly bounded x86-64 subset with structured faults.
- Implement only Xbox APIs whose documented behavior can be cited.
- Make every execution step inspectable through versioned traces.
- Keep xHoly-owned VM services separate from Xbox compatibility claims.
- Prepare, incrementally, a native execution backend without abandoning the interpreter.

---

## 4. Current Project Status

| Area | Status | Reality |
|---|---|---|
| PE32+ loader | **Implemented** | headers, sections, DIR64/HIGHLOW relocations, named/ordinal IAT, deterministic TLS template initialization (M67) |
| x86-64 interpreter | **Implemented (bounded)** | 8/16/32/64-bit integer subset, prefixes, string instructions, structured faults; not a complete x86-64 CPU |
| Native x64 test backend | **Experimental** | three known-safe programs, RX after write, explicit Win64/SysV ABI split; controlled synthetic PE entry execution since M69, no arbitrary PE code |
| Native → HLE boundary | **Experimental** | harness-mediated call into the existing dispatcher with trace proof (M67) |
| HLE registry / dispatcher | **Implemented** | 7 modules, 25 evidence-bearing entries, one runtime, typed faults |
| Xbox APIs | **Partially implemented** | two argument-free queries implemented; several documented failure-path shims; 11 entries still `Unknown` |
| Guest COM | **Experimental** | xHoly-owned IIDs/vtables, no Xbox COM ABI claimed |
| GPU | **Research only** | host-side `wgpu` presentation and shader research, **not** Xbox GPU emulation |
| Windows GUI runtime | **Implemented (GUI only)** | windowed launcher + trace viewer; no games |
| Linux GUI | **Not tested at runtime** | code paths exist; no confirmed working run |
| macOS GUI | **Partial / unstable** | see [OS Specialists](#13-os-specialists) |
| Retail compatibility | **Unsupported** | no retail package loading, no GPU command translation |

Roadmap percentages above are derived from `progress.json` and are **not** game-compatibility numbers.

### Progress report (derived)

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

## 5. Architecture Overview

![xHoly architecture](assets/readme/diagrams/architecture.svg)

```mermaid
flowchart LR
  CLI --> LOAD[PE32+ loader + TLS]
  CLI --> SESSION[GuestSession]
  SESSION --> CPU[x86-64 interpreter]
  SESSION --> NATIVE[Native test backend]
  SESSION --> MEM[GuestMemory / GuestHeap]
  SESSION --> ABI[Microsoft x64 ABI]
  SESSION --> DISP[single HLE dispatcher]
  CPU --> TRACE[Execution trace]
  NATIVE --> BOUND[native→HLE boundary]
  BOUND --> DISP
  DISP --> TRACE
  TRACE --> GUI[GUI trace viewer]
```

Design rules: one registry, one resolver, one dispatcher; guest addresses never become host pointers; xHoly VM services (`xh_vm.*`) are never counted as Xbox APIs.

---

## 6. CPU Execution Architecture

The default backend is the interpreter in `src/core/cpu/x64.rs` (`X64Cpu`, `CpuFault`, `StepOutcome`). It supports a documented integer subset with ModRM/SIB, REX, `0x66` operand size, `0x67` address size, string instructions, bit operations and a virtual CPU environment. Unsupported encodings raise structured faults instead of being guessed.

`src/core/cpu/translator.rs` and `src/jit/` are decode→IR and WASM research branches; they are not the PE guest path. `src/core/cpu/arm64.rs` belongs to the separate game scaffold.

---

## 7. Native Execution and Interpreter Fallback

`src/core/execution_backend.rs` provides `ExecutionMode`, `ExecutionResult`, `ExecutionError`, `ExecutionBackend`, `InterpreterBackend`, `NativeBackend`, and `resolve_mode()`. The interpreter remains the default; native execution must be requested explicitly and applies only to a closed set of synthetic programs. Unsupported native programs fall back **before** execution.

Native code pages are allocated RW, made RX, executed, and released. RFLAGS is caller-clobbered across the host C ABI and is reported as `None` for native results. This is a controlled test mechanism, **not** a secure sandbox and not Xbox PE execution.

---

## 8. PE Loader and TLS

`src/core/loader/pe64.rs` parses and maps PE32+ images. Since M67 it also parses the TLS directory (data directory 9), validates its bounds, rejects callbacks and unsupported characteristics, and produces a deterministic initialization plan (`TlsPlan`). `GuestSession` copies the template to a fixed synthetic guest block and writes a fixed index value. Windows TLS compatibility is **not** claimed.

---

## 9. HLE Architecture

`src/core/hle/mod.rs` holds the registry (`ImplementationState`, `AbiKnowledge`); `resolve.rs` computes verdicts; `runtime.rs` owns `HleRuntime::dispatch`, argument extraction and typed failures. Evidence classes and release gates are defined in `docs/research/evidence-model.md`. Class C/D material never authorizes an implementation.

---

## 10. Native-to-HLE Boundary

M67 adds `native_hle_call()` in `src/core/execution_backend.rs`. It validates module, symbol, arguments and guest address ranges, then forwards the call to the **existing** `HleRuntime::dispatch`. Each call must produce exactly one dispatch trace record; tests assert this, proving no second dispatcher exists. Native-produced argument bytes can drive the boundary, but arbitrary guest code still cannot call HLE directly.

---

## 11. GPU Research

`src/core/gpu/wgpu_backend.rs` presents synthetic output through wgpu; `src/core/shader/` contains DXIL/HLSL/SPIR-V/WGSL research. There is no guest device, no D3D12-XS command translation, no Xbox texture decoding, and no GPU coherence model. Xbox One (GCN-era) and Series X|S (RDNA2) requirements are different; both remain research topics.

---

## 12. Development Environments

| Platform | Development | Runtime status |
|---|---|---|
| Windows 11 x86-64 | primary | GUI works; no retail games |
| Arch Linux | active | no runtime confirmed |
| openSUSE | active | no runtime confirmed |
| Debian | active | no runtime confirmed |
| Ubuntu | active | no runtime confirmed |
| macOS High Sierra 10.13 | specialist | GUI partially works, unstable/incomplete |

---

## 13. OS Specialists

### Baummarder — *knows all supported development environments*

Development environments:

<p>
  <img src="https://img.shields.io/badge/Windows_11-0078D4?style=for-the-badge" alt="Windows 11" height="28">
  <img src="https://cdn.simpleicons.org/archlinux/1793D1" alt="Arch Linux" width="26">
  <img src="https://cdn.simpleicons.org/opensuse/73BA25" alt="openSUSE" width="26">
  <img src="https://cdn.simpleicons.org/debian/A81D33" alt="Debian" width="26">
  <img src="https://cdn.simpleicons.org/ubuntu/E95420" alt="Ubuntu" width="26">
</p>

**Runtime status:** Windows GUI only, no retail Xbox games. Linux distributions: nothing confirmed working yet.

### codingiltis — *macOS specialist*

Development environment:

<p><img src="https://cdn.simpleicons.org/apple/000000" alt="macOS" width="28"> macOS High Sierra 10.13</p>

**Runtime status:** macOS GUI partially works but is unstable and incomplete. No retail Xbox games.

*Logo provenance:* the Linux/macOS marks are rendered from Simple Icons (CC0 1.0 icon graphics; Apple, Arch, openSUSE, Debian and Ubuntu trademarks remain their owners'). The Windows mark is a shields.io typographic badge because no CC0 Windows icon is available from that set. No logo files were copied into this repository.

---

## 14. Installation and Building

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Run the CLI with `cargo run -- --help`. See [INSTALL.md](INSTALL.md) for platform setup. GUI tests are Windows-oriented; Linux runtime behavior is not yet verified.

---

## 15. Roadmap

| Milestone | Focus | State |
|---|---|---|
| M60–M63 | CPU expansion, strings, address/stack | done |
| M64 | class-A XMem failure path | done |
| M65 | physical-page research/WIP | uncommitted locally |
| M66 | native execution foundation + equivalence harness | done |
| M67 | TLS + native-to-HLE boundary + README rework | this milestone |
| M68+ | loader initialization depth, threads, exceptions, GPU research | planned |

An architecture conflict remains recorded: `docs/adr/0001-target-architecture.md` names Xbox One a non-goal, while current project direction keeps Xbox One in scope. No ADR was changed without an approved decision.

---

## 16. Contributing

Read `AGENTS.md`, `CONTRIBUTING.md`, and `docs/research/evidence-model.md`. Attribution and co-author rules are in `AGENTS.md`. Do not add APIs without class-A/B evidence and tests; do not change progress metrics for research or infrastructure.

---

## 17. License and Legal Disclaimer

xHoly is licensed under [Apache-2.0](LICENSE). It is independent of XCL: no XCL source code, copied implementation, or runtime dependency is used. See [LEGAL.md](LEGAL.md), [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) and [TRADEMARKS.md](TRADEMARKS.md).

xHoly is not affiliated with Microsoft or any console manufacturer. No proprietary SDK material, keys, game files, or DRM circumvention are included. No retail game compatibility is claimed.
