# M47 — `XMemMakeTag` Investigation

**Verdict:** NOT implementable — packing is third-party reverse engineering
(class C), never a release under `evidence-model.md` §4.
**Verification date:** 2026-11-29

## 1. Class A evidence (official public docs)

Source: `https://docs.xbox.com/reference/system/xmem/functions/xmemmaketag.md`

```cpp
ULONGLONG XMemMakeTag(UINT32 Tag);
```

Exact documented contract:

- "Creates a 24-bit tag based on a four-character code."
- Supported characters: `a-z`, `A-Z`, `0-9`, `$`. "An invalid character input
  is read back as an asterisk (`*`)."
- Return: "24-bit tag code, placed in the upper 24 bits of a 64-bit
  `ULONGLONG`."
- Use: bitwise-OR into `XMemFlags` for `XMemAllocatePhysicalPages` /
  `XMemVirtualAlloc`; retrievable via `XMemVirtualQuery`.
- Header `xmem.h`, library `xmem.lib`, "XBOX One family consoles and XBOX
  Series consoles". Identical text for `gdk-2510`, `gdk-2604`, `gdk-2610`.

Official call site (`XMemSetOption` page): "The commit tag is added with
`XMemMakeTag('XmVA')`."

## 2. The 24-bit packing hypothesis

Four characters × 6 bits = 24 bits is a plausible inference, but the docs
never publish a character→6-bit table, byte order, masking rule or the
meaning of "read back". The phrase "24-bit representation" is **not** a bit
layout. A guessed mapping would be invented Xbox semantics (ADR 0001).

## 3. Public third-party implementations (class B observations, class C for release)

Two independent public projects publish the same concrete encoding:

- `brcly/TuxBox` — `runtime/xmem/src/lib.rs`, `runtime/xmem/guest.c`,
  `tools/check_xmem_tag_native.py`, `tools/reference/xmem-tag/native.c`.
  Alphabet: `a-z`→0–25, `A-Z`→26–51, `0-9`→52–61, `$`→62, invalid→63.
  Input `UINT32` read as four little-endian bytes; byte 0 → result bits
  40–45, byte 3 → bits 58–63; low 40 bits zero. Published native check:
  `XMemMakeTag(0) == 0`, `XMemMakeTag(0x41414141) == 0x69A69A0000000000`,
  hash `d4bf30c57509b176` over 5120 inputs.
- `omonkeyz/xbox-emulator` — `crates/compat/xmem/src/alloc.rs` — same layout
  and invalid→63 rule, with explicit per-field tests.

Conflicting public sources: `zortos293/XSEmu` reverses the character order
and self-declares "this packing is our own"; `sammwyy/xvalkyrie` is a raw
`tag << 32` stub contradicting "24-bit". No public Microsoft source resolves
the conflict.

## 4. Generation differences

No official public source states any Xbox One vs Series difference; all pages
carry the same combined platform line. Any generation-specific claim is C.

## 5. Decision

`evidence-model.md` §4 hard rule:

> Third-party reverse engineering | Not usable (class C at best, never a release)

Therefore the packing remains **class C**, the API stays **unregistered** and
**Unknown**. No bit table, shift, mask or test vector from a third party was
copied into the implementation. Revisit only if Microsoft publishes the
character→bit mapping in a class-A/B source.
