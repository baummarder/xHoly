# M47 — Implementation Decisions

**Verification date:** 2026-11-29

## Decision 1: do not implement `XMemMakeTag`

Class A covers the signature, allowed characters, invalid→`*` rule and
"upper 24 bits of a ULONGLONG". The actual character→bit packing is published
only by third-party reverse-engineering projects, two of which agree and two
of which conflict. `evidence-model.md` §4 states:

> Third-party reverse engineering | Not usable (class C at best, never a release)

A 6-bit alphabet and shift table were **not** copied into xHoly, even though
one public source claims native validation. The API stays unregistered/Unknown.

## Decision 2: do not model `XMEM_BASIC_INFORMATION`

The struct page is NDA-gated (verified directly). Only five field names are
publicly visible. Windows `MEMORY_BASIC_INFORMATION` has a different signature
context, different fields (`PartitionId`), documented alignment/padding and
no tag/page-size/ownership members; substituting it would be a fabricated
ABI. No Rust struct, offsets or size constants were added.

## Decision 3: do not implement `XMemVirtualQuery`

Class A establishes the function ABI and error behavior, but the output
structure and `State` encodings are class D. `GuestMemory` has no region-query
seam, and mapping xHoly's guest heap/flat window onto Xbox region semantics
would be invented. No dispatch shim, no registry entry.

## Decision 4: keep all four partial APIs partial

`XALLOC_ALLOCATOR_IDS` is now public but only identifies one union member;
`XALLOC_ATTRIBUTES` remains NDA. Win32 heap objects, commit estimates, names
and `GetLastError` state do not exist in xHoly. The documented FALSE failure
paths remain the only truthful results. No attribute bits were decoded, no
heap handle or name was fabricated, no success path was simulated.

## Decision 5: metric unchanged

No API became fully implemented, so `progress.json`, `src/progress.rs` and
the README progress block were not touched. HLE 85.0 %, overall 62.2 %. No
weight was shifted; research, blockers and tests earn no credit.

## Decision 6: add blocker-regression tests

`tests/m47_memory_semantics_tests.rs` pins eight guarantees: unreleased APIs
stay Unknown with no value, `XMemMakeTag` stays unregistered, failure-path
shims never modify guest buffers, wrong arity is a typed fault, raw attributes
are preserved verbatim, guest heap bounds/protections hold, resolver priorities
and VM/Xbox separation persist, and M33–M46 guest regressions pass.

## Verification

All four required checks green: `cargo fmt --all -- --check`,
`cargo check --workspace`, `cargo test --workspace`,
`cargo clippy --workspace --all-targets --all-features -- -D warnings`.
