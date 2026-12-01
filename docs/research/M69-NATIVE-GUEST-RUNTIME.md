# M69 — Native Guest Runtime & CPU Context

**Status:** implemented and tested on Windows x86-64 for controlled synthetic
PE32+ programs. Linux runtime execution is **NOT TESTED**.

## 1. Guest CPU context

`src/core/guest_runtime.rs` defines `GuestCpuContext` with general-purpose
registers, `rip`, `rflags`, `GuestStack`, `GuestExecutionMode`, optional
`GuestTlsContext`, lifecycle state, history and structured fault state. Host
process registers are never read or written. Initialization rejects a zero
entry or an invalid stack range and sets RFLAGS bit 1 (reserved).

Registers not preserved by the native backend are documented: RFLAGS is
caller-clobbered across the host C ABI, so native results report
`rflags: None` and the guest context keeps its initialized value. The
allow-list programs do not use the guest stack or XMM/FPU state. This is not
complete x86-64 CPU emulation.

## 2. Controlled PE entry execution

`ControlledExecution` requires the synthetic PE entry bytes to match the
test program's backend encoding exactly (`EntryNotAllowed` otherwise) and
requires a `ret`-terminated native encoding. Before execution, M68's
`GuestMemoryMap` validates entry `Execute`, stack `Write` and TLS
`Read`/`Write` permissions, incl. checked arithmetic. TLS is initialized
before `Ready`; skipping `initialize`/`ready` fails before native execution.
The image itself is validated by the existing `pe64::validate` path in
`GuestSession::load`.

## 3. Native-to-HLE return path

`run_native_then_hle()` executes the controlled native segment, re-enters
`Running` through the audited `continue_with_hle()` transition, calls the
M67 `native_hle_call_with_map` boundary, and writes the structured HLE
result into guest RAX. Tests prove the existing dispatcher is reached by
counting dispatch trace records and confirm that control returns to the
guest context. Arbitrary guest code cannot call HLE; this is a
host-mediated transition for allow-listed programs.

## 4. Lifecycle

`Created → Validated → Initialized → Ready → Running → Returned →
Terminated`, with explicit `Faulted → Terminated` and a controlled
`Returned → Running` edge for host-mediated HLE results. Invalid edges are
rejected. Faults retain their original category and are recorded in the
context; cleanup is deterministic because native code pages are dropped by
RAII. Backend identity is recorded in `ControlledExecution::backend` and no
backend switch occurs after execution begins.

## 5. Tests and platform results

`tests/m69_native_guest_runtime_tests.rs`: 7 tests — context init, invalid
transitions, controlled native entry, native/interpreter equivalence where
comparable, TLS-before-entry ordering, entry/stack permission rejection,
native-to-HLE return, fault cleanup and interpreter regression.

Windows x86-64: **TESTED**. Linux x86-64: **NOT TESTED** at runtime.

## 6. Limitations

No arbitrary PE execution, no signal/access-violation recovery, no host
page-table enforcement for interpreter memory, no XMM/FPU/guest-thread
state, no retail compatibility claim, and no security-sandbox claim.
