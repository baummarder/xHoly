# M48 — CPU Expansion

**Verification date:** 2026-11-29
**Scope:** `src/core/cpu/x64.rs`, 11 new unit tests

## 1. Added instructions

All reuse the existing opcode `match`, `decode_target`, `read_target`/`write_target`, `condition` and flag helpers. No second decoder, register file or fault path.

| Instruction | Encoding | Semantics | Flags |
|---|---|---|---|
| `NOT r/m32/64` | `F7 /2` | bitwise complement | none |
| `NEG r/m32/64` | `F7 /3` | `0 - operand` via existing SUB flag path | CF/PF/AF/ZF/SF/OF |
| `IMUL r, r/m, imm8/imm32` | `6B /r ib`, `69 /r id` | signed multiply, i128 product | CF/OF on truncation; others unchanged |
| `IMUL r, r/m` | `0F AF /r` | signed two-operand multiply | same |
| `CMOVcc r, r/m` | `0F 40..4F /r` | conditional register write; memory destination rejected | none |
| `XCHG r/m, r` | `87 /r` | exchange, both operands read before writes | none |
| `CBW/CWDE/CDQE` | `98` | sign-extend AL/EAX | none |
| `CWD/CDQ/CQO` | `99` | sign-extend AX/EAX/RAX into DX/EDX/RDX | none |

Unimplemented group-3 sub-ops (e.g. `F7 /4` unsigned MUL) still raise `CpuFault::IllegalInstruction`.

## 2. Correctness rules honored

- REX.W selects 64-bit width; 32-bit results zero-extend through `write_target`.
- ModRM, SIB, disp8/disp32 and RIP-relative operands work through the shared decoder.
- `NEG` uses `alu(5, 0, old, width)` so all six flags match the SUB definition (CF on non-zero, OF only at the minimum signed value).
- `IMUL` computes the full product in `i128`; 32-bit operands are first cast to `u32 as i32` to avoid sign contamination from upper bits. Other flags are deliberately left unchanged and documented as deterministic.
- `CMOVcc` uses the same `condition()` helper as Jcc/SETcc and refuses a memory destination rather than inventing one.
- `XCHG` reads both operands before writing, so identical registers behave correctly.

## 3. Tests (11 new)

`src/core/cpu/x64.rs` tests: `not_and_neg_use_the_documented_group_three_encodings`, `neg_min_int_sets_overflow`, `neg_in_64_bit_mode_uses_the_full_width`, `not_leaves_every_flag_unchanged`, `imul_three_operand_sign_extends_the_immediate`, `imul_two_operand_sets_cf_and_of_on_truncation`, `cmovcc_uses_condition_without_touching_flags`, `cmovcc_not_taken_keeps_the_destination`, `xchg_exchanges_registers_without_flags`, `sign_extension_instructions_use_the_documented_widths`, `unimplemented_group_three_subops_still_fault`.

The x64 unit suite grew from 31 to **42 tests**, all passing. Integration suites (guest arithmetic, shift, expansion, pipeline) remain green.

## 4. Truthfulness fixes

- Module header no longer claims LEA is unsupported.
- Stale "parity flag is not modelled" messages replaced with accurate "unsupported condition code" wording; PF/JP/JNP have been modelled since M43.
- The M48 encoding row is added to the module documentation table.

## 5. Not added

`MUL`/`DIV`/`IDIV`, 1-operand `IMUL`, byte/word ALU, SAR, rotates and SSE/AVX remain unsupported. They need either new flag semantics or new register state and are outside this milestone's evidence/correctness bar.
