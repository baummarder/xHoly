# M49 — CPU Expansion and Correction

**Verification date:** 2026-11-29

## 1. Newly decoded instructions

| Instruction | Encoding | Semantics | Flags |
|---|---|---|---|
| `MOVSXD r64, r/m32` | `63 /r` | sign-extend a 32-bit source; 32-bit destination truncates | none |
| `TEST EAX/RAX, imm32` | `A9 id` | accumulator-implied AND, no write-back | CF/PF/AF/ZF/SF/OF |
| `BSWAP r32/r64` | `0F C8..CF` | byte reversal; 32-bit form zero-extends | none |

`TEST AL, imm8` (`A8`) is **not** implemented: the subset has no byte-width ALU,
and implementing it with 32-bit flag rules would be wrong. It faults explicitly.

## 2. Corrected M48 semantics

`98` without REX.W is now **CWDE**: it sign-extends AX (bits 15..0), not AL.
`48 98` remains CDQE (EAX → RAX). `99` remains CDQ/CQO. Tests now cover the
positive and negative AX cases and CDQE.

## 3. Test results

`src/core/cpu/x64.rs` unit tests: 42 at M48 → **45** at M49. New tests:
`movsxd_sign_extends_a_32_bit_source`,
`test_immediate_sets_flags_without_writing_the_destination`,
`bswap_reverses_bytes_in_both_widths`, plus the corrected/extended
`sign_extension_instructions_use_the_documented_widths`.

## 4. Still unsupported

SSE/AVX (no XMM/YMM state), byte/word ALU, `A8`, `MUL`/`DIV`/`IDIV`, SAR,
rotates, VEX/EVEX and most system instructions. `mnemonic_for()` still has
no labels for these newer opcodes, so trace step mnemonics show `?` — a
display limitation, not a decode failure.
