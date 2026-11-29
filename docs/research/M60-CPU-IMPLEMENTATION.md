# M60 — CPU implementation: 8-bit operand family

**Status:** implemented, tested, validated
**Date:** 2026-11-29
**Scope:** byte-width (8-bit) data movement and ALU in the bounded x86-64
interpreter, plus one latent correctness bug found during the audit.

## 1. Kilo audit results

Full detail: [`M60-KILO-AUDIT.md`](M60-KILO-AUDIT.md). Summary:

- M57–M59 contain **one real code commit** (`2d247d2`, the ABI dispatch guard)
  and three documentation commits (`beb59fb`, `ad14e21`, `ea34918`).
- No CPU code was added in M58/M59; the M59 "blocked" report is accurate about
  intent.
- No uncommitted or abandoned Kilo implementation exists. One untracked
  research note (`docs/HLE-95-RESEARCH.md`) was preserved, not staged.
- The M59 claim of "31 test binaries" is imprecise: at `ea34918` there were 30
  executable test targets (library, binary, 28 integration files) plus
  doc-tests.

## 2. CPU baseline

`src/core/cpu/x64.rs` was a 107,443-byte interpreter with 45 passing unit tests.
It implemented 32/64-bit MOV, the full 32/64-bit integer ALU, IMUL, CMOVcc,
SETcc, shifts, control flow, MOVSXD, BSWAP, sign-extension helpers and the
stack instructions. Byte and word operands were explicitly unsupported.

Two concrete defects were found while establishing the baseline:

1. **No 8-bit operand support** — a real functional gap, not a bug in existing
   instructions.
2. **`read_sized()` panic** — for a memory operand narrower than 8 bytes the
   helper read `width` bytes and then called `u64::from_le_bytes(...)` on that
   short slice. `MOVZX`/`MOVSX` from a byte or word *memory* location therefore
   panicked with `TryFromSliceError` instead of returning a value or a
   structured fault. Register-source forms were unaffected, which is why the
   existing tests passed.

No instruction-coverage percentage is claimed; the project has no coverage
instrumentation.

## 3. Selected target

**The 8-bit MOV/ALU/TEST family**, plus the `read_sized` correctness fix that
the new memory forms depend on.

Implemented encodings:

| Group | Encodings |
|---|---|
| Byte MOV | `88` (r/m8 ← r8), `8A` (r8 ← r/m8), `B0+r` (r8 ← imm8), `C6 /0` (r/m8 ← imm8) |
| Byte ALU | `00/08/10/18/20/28/30/38` (r/m8 ← r8), `02/0A/12/1A/22/2A/32/3A` (r8 ← r/m8), `80 /n ib`, accumulator `04/0C/14/1C/24/2C/34/3C` |
| Byte compare | `84` (TEST r/m8, r8), `A8` (TEST AL, imm8) |

The ALU selectors are the architectural `/0 ADD`, `/1 OR`, `/2 ADC`,
`/3 SBB`, `/4 AND`, `/5 SUB`, `/6 XOR`, `/7 CMP`.

## 4. Why this target

- **Highest value among genuinely missing forms.** Compiled x86-64 code uses
  byte loads/stores and byte compares constantly (flags, `char`, `bool`, string
  and structure fields). The interpreter could already *zero/sign-extend* a
  byte, but could not produce one.
- **Architecturally unambiguous.** Intel SDM / AMD64 APM define the encodings,
  the 8-bit flag rules and the high-byte register rules precisely.
- **Fits the existing architecture.** It reuses `decode_target`, the ModRM/SIB
  decoder, `read_sized`/`write_sized` and the single `alu_carry` flag path; it
  adds no second dispatcher and no new CPU state.
- **Bounded.** Unlike SSE/AVX or a full 16-bit prefix implementation, the whole
  family is one opcode block and one register-access helper.

## 5. Architectural semantics

- **Width.** These forms operate on one byte; results are masked to `0xFF`.
  Flags are computed from the 8-bit result:
  - `CF` = carry/borrow out of bit 7,
  - `PF` = even parity of the low byte,
  - `AF` = carry/borrow out of bit 3,
  - `ZF` = result is zero,
  - `SF` = bit 7 of the result,
  - `OF` = signed 8-bit overflow.
- **No zero-extension.** An 8-bit register write changes only that byte. The
  upper 56 bits of the underlying 64-bit register are preserved (unlike a
  32-bit write, which zero-extends).
- **Byte-register naming.** Without a REX prefix, register numbers 4..=7 name
  `AH`/`CH`/`DH`/`BH` (bits 8..=15 of `RAX`..`RBX`). With any REX prefix they
  name `SPL`/`BPL`/`SIL`/`DIL` (bits 0..=7 of `RSP`..`RDI`). This is implemented
  in `read_byte_register` / `write_byte_register`.
- **ADC/SBB** consume CF as carry-in before flags are rewritten.
- **CMP/TEST** never write back.
- **Memory operands** read/write exactly one byte through the existing guest
  memory façade, so faults stay `CpuFault::Memory` with the correct address and
  direction.

References: Intel SDM Vol. 2 (`ADD`, `MOV`, `TEST`, `ADC`, `SBB`) and the AMD64
APM, as summarised at <https://www.felixcloutier.com/x86/>.

## 6. Source files modified

| File | Change |
|---|---|
| `src/core/cpu/x64.rs` | byte opcode block; `read_byte_register`/`write_byte_register`; `read_byte_operand`/`write_byte_operand`; width-generic `arithmetic_flags`/`alu_carry` masks; `read_sized` memory fix; mnemonics; module documentation; 7 unit tests |
| `src/core/loader/pe64.rs` | `SYNTHETIC_BYTE_OPS_CODE`, `SYNTHETIC_BYTE_OPS_RESULT`, `synthetic_byte_ops_guest()` |
| `tests/m60_byte_ops_tests.rs` | 3 synthetic-guest integration tests (new) |
| `README.md` | CPU feature row, limitation bullet, unit-test count |
| `docs/cpu-arithmetic.md`, `docs/cpu-flags-audit.md` | removed the now-false "byte operands unsupported" statements |
| `docs/research/M60-KILO-AUDIT.md`, `docs/research/M60-CPU-IMPLEMENTATION.md` | this milestone's reports |

`progress.json` and `src/progress.rs` were **not** touched; the CPU task was
already `PartiallyImplemented` and a bounded instruction expansion does not
change its roadmap status. No HLE registry entry changed.

## 7. Tests added

Seven unit tests in `src/core/cpu/x64.rs`:

1. `byte_moves_use_low_and_high_byte_registers` — `mov al`/`mov ah` preserve the
   upper 56 bits (`RAX = 0x112233445566BBAA`).
2. `rex_prefix_selects_spl_bpl_sil_dil` — `REX 40 B4` writes `SPL`, not `AH`.
3. `byte_alu_sets_eight_bit_flags` — `0xFF + 1` sets CF/ZF/PF/AF;
   `0x7F + 1` sets OF/SF and clears CF.
4. `byte_group_one_compare_and_test_preserve_the_destination` — `CMP`/`TEST`
   flag-only behaviour.
5. `byte_adc_and_sbb_consume_carry` — byte ADC/SBB carry-in and borrow-out.
6. `byte_memory_operands_touch_exactly_one_byte` — one-byte store changes only
   the low byte of a qword; neighbours are read back correctly.
7. `unimplemented_byte_encodings_still_fault` — `86` (XCHG byte), `F6` (group 3
   byte) and `C0` (byte shift) still raise `IllegalInstruction`.

The CPU unit-test count rises from 45 to 52. The `read_sized` fix is covered
transitively by test 6 and by the existing memory-operand tests, which no
longer panic when execution runs into zero padding.

## 8. Synthetic guest integration

`pe64::synthetic_byte_ops_guest()` is a source-generated PE32+ image. Its entry
code runs 23 instructions on the success path through the real loader → CPU →
`ExecutionReport` path:

- 8-bit immediate/register/memory moves, including `mov ah, 0xBB`;
- `xor`, `add`, `sub`, `cmp`, `test` on bytes;
- `jne`/`jnz`/`jno`/`jns` guards around every result;
- a one-byte store/load round-trip at `[rsp-1]`;
- success marker `RAX = 0x4D60`, failure path `RAX = 0`.

`tests/m60_byte_ops_tests.rs` verifies the success marker, the preserved
`RBX = 0x112233445566BBAA`, the final byte registers, and that a deliberately
broken immediate takes the failure path (`RAX = 0`, not reported as success).
A third test confirms the unused import is never dispatched, so the run
exercises only the CPU path. The M49 lifecycle semantics were not modified.

## 9. Remaining limitations

- 16-bit (`0x66`) operand-size overrides are still unsupported and fault.
- Byte shifts (`C0/C1` byte forms, `D0/D2`), byte `XCHG` (`86`), byte
  `INC`/`DEC` (`FE`), byte group-3 (`F6`), and byte `MUL`/`DIV` are not
  implemented.
- No `MUL`/`DIV`/`IDIV`, SAR, rotates, `BSF`/`BSR`, `BT*`, `CPUID`, `RDTSC`,
  `CMPXCHG`, `XADD`, SSE/SSE2/AVX, or system instructions.
- No segment override (`FS`/`GS`) support, so TEB/PEB access patterns still
  fault.
- Flags `DF`, `IF`, `TF` are not modelled; `PF`/`AF` for shifts remain
  deterministic-but-undefined as documented.
- No instruction-coverage metric exists; coverage must not be quoted as a
  percentage.
- The interpreter still executes only synthetic PE32+ guests; it is not a
  retail-title path.

## 10. Suggested next CPU milestone (M61)

**16-bit operand-size (`0x66`) support for the existing MOV/ALU/TEST families**,
implemented through the same width-generic helpers, or — if a more visible
capability is preferred — **`MUL`/`IMUL`/`DIV`/`IDIV` one-operand forms
(`F6/F7 /4..7`)** with explicit divide-error faults.

Recommendation: take the `F6/F7` group first. It closes a group that is
currently a guaranteed fault for any guest that multiplies, it has exact
architectural semantics, and it reuses the existing flag and operand paths. A
16-bit prefix is more invasive because it touches prefix decoding and every
width-dependent helper at once.

Either way, keep the M60 rule: implement only documented encodings, fault
everything else, and add a synthetic guest that exercises the new path.
