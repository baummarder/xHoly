# M54-A - Harness Design and Helper Rationale

Minimal reusable helpers live in `tests/common/mod.rs`:

- `run_guest(bytes, max_steps)` loads and runs a synthetic PE32+ guest.
- `dispatch_pairs(report)` extracts (module, symbol) pairs from HleDispatch events.
- `assert_returned(report)` and `assert_exit_marker(report, marker)` standardize exit assertions.

Rationale: these helpers remove boilerplate while keeping report/session visible so ABI and guest-memory behavior stays explicit. No trait hierarchy, plugin system, or opaque framework is introduced.

Existing M49 and M52 tests remain unchanged and continue to pass.
