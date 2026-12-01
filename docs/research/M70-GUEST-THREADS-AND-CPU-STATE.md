# M70 — Guest Threads, CPU State & Exception Foundation

**Status:** implemented and tested on Windows x86-64 for controlled synthetic
guests. Linux runtime execution is **NOT TESTED**. This is not an Xbox kernel
implementation and not retail compatibility.

## 1. Guest thread model

`src/core/guest_threads.rs` defines `GuestThread` with a unique guest id, an
independent `GuestCpuContext`, `GuestThreadState`, optional per-thread TLS,
a blocked-on handle and a preserved fault. Guest threads are data, never
host threads; no unrestricted parallel native execution exists.

Lifecycle: `Created → Initialized → Ready → Running → (Ready | Blocked |
Faulted | Terminated)`, with `Blocked → Ready` on wake and
`Faulted → Terminated`. Invalid edges return `GuestThreadFault::InvalidTransition`.

## 2. CPU context switching

`GuestScheduler::switch_to` saves the current Running thread back to Ready
and loads the target's saved GPRs, RIP, RSP and RFLAGS by operating on the
thread-owned contexts. No host register is saved or restored. Tests verify
two threads keep different RAX/RFLAGS/RSP values and that switching back
restores them without leakage. XMM/FPU state is unsupported, and this is not
complete x86-64 or Xbox scheduler behavior.

## 3. Per-thread TLS

`set_tls()` copies the PE TLS template into thread-owned storage
(`MAX_TLS_BYTES`), so two threads cannot share a mutable TLS block. The PE
TLS directory validation from M67 remains in force: callbacks and
unsupported characteristics are rejected by `pe64::validate` before a guest
session loads. Termination clears and releases the thread's TLS bytes. This
is not Windows TLS compatibility.

## 4. Synchronization and scheduler

Events (`create_event`, `set_event`, `wait_event`) and mutexes
(`create_mutex`, `acquire_mutex`, `release_mutex`) use stable guest-owned
handles. Timeouts are not simulated; an unsignaled wait blocks until an
explicit set/release. Self-deadlock on a mutex is refused. The scheduler is
cooperative: `switch_to` and `yield_current` are explicit, ready order is a
`VecDeque`, and wake-ups are deterministic. No host thread or host
synchronization primitive implements guest semantics.

## 5. Exceptions and fault handling

`GuestThreadFault` distinguishes guest execution faults (wrapping
`GuestExecutionFault`), invalid handles/threads, invalid TLS, deadlock and
invalid transitions. `fault_thread()` attributes a fault to one thread,
preserves its context/RIP, removes it from the ready queue and leaves other
threads untouched. The fault is retained until termination. Host
allocation/protection failures remain separate `ExecutionError` variants in
the native layer and are never converted into guest success. No SEH/signal
recovery is attempted.

## 6. Cleanup

`terminate()` clears TLS storage, clears blocked state, removes the thread
from the ready queue, clears the current pointer and releases any mutex it
owned. Cleanup is deterministic and idempotence is rejected: terminating a
terminated thread is a structured error.

## 7. Tests and platform results

`tests/m70_guest_threads_tests.rs`: 7 tests — thread creation/unique ids,
independent context switching, blocked/terminated switching rejection,
per-thread TLS isolation/validation/cleanup, event and mutex behavior,
fault attribution/isolation, and the full two-thread workflow including
block → signal → wake → verify isolation → terminate.

Windows x86-64: **TESTED**. Linux x86-64: **NOT TESTED** at runtime.

## 8. Limitations

No preemptive scheduling, priority, timeouts, host-thread mapping, guest
scheduler syscalls, XMM/FPU state, signal/SEH recovery, retail kernel
compatibility, or retail game support.
