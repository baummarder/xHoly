# M48 — Guest Execution

**Verification date:** 2026-11-29

## 1. Verified execution chain

`GuestSession::load` → `pe64::parse` → `pe64::validate` → `map_image` → `apply_relocations` (DIR64/HIGHLOW) → `resolve_imports` → IAT slot map → stack bounds + entry sentinel → `run(max_steps)` → CPU step → `StepOutcome::HleCall` → ABI argument reads → single dispatcher → RAX write → diagnostics → report.

Import verdicts come from one resolver used by the read-only analyzer, guest binding and dispatch, so the three cannot disagree.

## 2. Confirmed guest-state guarantees

- Flat window `[0x0200_0000_0000, +1 GiB)`; heap region at `0x0200_4000_0000`, 8 GiB, separated from the stack.
- `GuestSpace` routes by address range; both backends validate range, protection and lifecycle.
- Only guest virtual addresses are returned from HLE; host backing buffers are private.
- Sequential HLE calls are covered by `synthetic_multi_hle_guest` (XMemAlloc followed by VmTicks) and by the M44–M47 IAT tests.
- Arity 0–4 uses registers; arity > 4 reads stack arguments at `[RSP+40+8*(i-4)]` with strict shadow-space validation in strict mode.
- Step budget, sentinel and `ExitedImage` bound every run.

## 3. M48 improvement: CLI → GUI trace continuity

`--trace-file-out <PATH>` writes a versioned `TraceFile` (format `xholy-trace`, schema v2) from the same `ExecutionReport` used by the existing text/JSON output. The GUI's `import_trace_file` validates and opens it.

The legacy `--json` shape is unchanged: it remains a bare `ExecutionReport` for downstream consumers. Two new CLI integration tests verify both paths. Step records are not collected by the CLI path; an empty contiguous prefix is valid for schema v2 and the diagnostic events remain complete.

## 4. Known limits

- `pe64::bind_iat` is not used in production; IAT interception relies on registered guest virtual addresses.
- COM vtable registration and `with_xh_vm()` are library/test APIs, not reachable from CLI `--trace`.
- GUI Launch runs the separate AArch64 scaffold, not this pipeline.
- No retail image has been executed through this path.
