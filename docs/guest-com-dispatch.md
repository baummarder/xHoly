# Guest COM Dispatch Expansion — M41

**Status:** implemented (generic infrastructure, not an Xbox API)

## Unified invocation

Both call forms converge on the same semantic slot address and the same
dispatcher:

```text
memory-indirect  call [vtable + 8*i]   ──┐
register-indirect lea rax,[slot]; call rax ─┼─→ StepOutcome::HleCall{slot_addr, via_register}
                                            │
                                            ▼
                    GuestSession::dispatch (single)
                    → SlotBinding::ComVtable validation
                    → read_hle_arguments (existing x64 ABI)
                    → host-inject this + method index, forward ALL user args
                    → HleRuntime::dispatch("xh_vm.com.dll","ComInvoke", args)
                    → finish_hle_call + write_return (RAX)
```

No second CPU layer, no second ABI, no second dispatcher, no second
registry. The register-indirect hook (`X64Cpu::set_register_call_targets`)
is opt-in and populated exclusively from `SlotBinding::ComVtable`; an empty
set means ordinary `call rax` behaviour is unchanged.

## Safety

- Only registered guest vtable slot addresses can trigger an HLE transition.
- Slot contents are non-executable tokens; tampering cannot redirect dispatch.
- Object/interface binding is re-validated through `ComContext` at call time.
- Stale slots after release fail with typed `ComError` — no fake success.
- Argument count is bounded (1..=14 user args); stack args use existing
  bounds-checked reader.
- No host function pointer is ever placed in guest memory or trace output.

## Trace

`DiagnosticEvent::HleDispatch` is reused; `StepKind::HleCall` gained an
optional `via_register` marker with `#[serde(default)]`, so trace schema v1
and v2 files import unchanged. No schema bump was necessary.

## Limitations

- A guest that puts a slot **token** in a register and calls it cannot be
  intercepted — only a register holding the slot **address** is recognized.
- Register-call intent is undecidable from the value alone; interception is
  authoritative host registration, never inference.
- Failed transitions leave the pushed frame (benign while `run` stops).
- No Microsoft IID, vtable order, HRESULT or GameInput device is implemented.
