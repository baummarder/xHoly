# M67 — Native runtime expansion (TLS + native-to-HLE)

**Status:** implemented and tested on Windows x86-64. Linux x86-64 native
execution remains NOT TESTED in this environment.

## 1. PE TLS subset

`src/core/loader/pe64.rs` now parses data directory 9 into `TlsDirectory`,
stores it in `Pe64Image::tls`, and builds `TlsPlan` through
`tls_init_plan()`. Supported subset:

- no TLS callbacks (`callbacks_rva == 0`);
- `Characteristics == 0`;
- template fully backed by raw section data;
- bounded template and zero-fill size (`MAX_TLS_ZERO_FILL`).

`GuestSession::load` copies the template to `TLS_BLOCK_BASE` and writes the
fixed value 1 into the TLS index slot. `GuestSession::tls_plan()` and
`tls_block_addr()` expose the deterministic result. This is a synthetic
initialization model, **not** Windows TLS compatibility.

## 2. Native-to-HLE boundary

`src/core/execution_backend.rs::native_hle_call` validates module, symbol,
argument count, argument shape and guest address ranges, then calls the
existing `HleRuntime::dispatch`. It requires exactly one new dispatch trace
record per call, which proves the single dispatcher was reached. Native
execution produced argument bytes can drive the boundary, but no arbitrary
guest code can call HLE directly. Interpreter fallback is unchanged.

## 3. Tests

- `tests/m67_tls_tests.rs`: 6 tests (valid/abstract, absent, bounds, template
  range, callbacks, characteristics, repeated deterministic runs).
- `tests/m67_native_hle_tests.rs`: 7 tests (supported call, argument/return
  forwarding, native-produced arguments, invalid targets/arguments/addresses,
  structured dispatcher errors, interpreter fallback).

## 4. Limitations

No TLS callbacks, no real host TLS, no Xbox kernel TLS semantics, no
arbitrary PE native execution, no signal/SEH recovery, no native guest
threads. Windows retail compatibility is not claimed.
