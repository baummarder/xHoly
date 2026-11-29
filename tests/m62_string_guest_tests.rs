//! M62 synthetic PE32+ guests for string instructions and REP.
//!
//! Fixtures are source-generated: code is patched into the .text section
//! at RVA 0x1000 and test data into RVAs 0x1800..0x1B00. Every success
//! path ends with a documented marker; a wrong result reaches the
//! shared failure block and returns RAX = 0 instead.

mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::loader::pe64;
use xholy::core::memory::regions;

const SRC: u64 = regions::TITLE + 0x1800;
const DST: u64 = regions::TITLE + 0x1900;
const DST2: u64 = regions::TITLE + 0x1A00;
const DST3: u64 = regions::TITLE + 0x1B00;

const RESULT_MOVS: u64 = 0x4D70;
const RESULT_STOS_LODS: u64 = 0x4D71;
const RESULT_CMPS_SCAS: u64 = 0x4D72;
const RESULT_REP: u64 = 0x4D73;
const RESULT_FAULT: u64 = 0x4D74;

/// Append a `jnz rel8` placeholder and return the opcode offset.
fn jnz(code: &mut Vec<u8>) -> usize {
    let at = code.len();
    code.extend_from_slice(&[0x75, 0]);
    at
}

fn jz(code: &mut Vec<u8>) -> usize {
    let at = code.len();
    code.extend_from_slice(&[0x74, 0]);
    at
}

fn mov_rsi(code: &mut Vec<u8>, value: u64) {
    code.push(0x48);
    code.push(0xBE);
    code.extend_from_slice(&value.to_le_bytes());
}

fn mov_rdi(code: &mut Vec<u8>, value: u64) {
    code.push(0x48);
    code.push(0xBF);
    code.extend_from_slice(&value.to_le_bytes());
}

fn mov_rbx(code: &mut Vec<u8>, value: u64) {
    code.push(0x48);
    code.push(0xBB);
    code.extend_from_slice(&value.to_le_bytes());
}

fn mov_rcx(code: &mut Vec<u8>, value: u32) {
    code.push(0xB9);
    code.extend_from_slice(&value.to_le_bytes());
}

/// Append the success exit and the shared failure block, patch jump
/// displacements, then write data into the mapped .text section.
fn finish(mut code: Vec<u8>, jumps: &[usize], data: &[(u64, &[u8])], marker: u32) -> Vec<u8> {
    code.extend_from_slice(&[0xB8]);
    code.extend_from_slice(&marker.to_le_bytes());
    code.push(0xC3);
    let fail_at = code.len();
    for &at in jumps {
        let rel = fail_at as isize - (at as isize + 2);
        assert!((-128..=127).contains(&rel), "jump out of range");
        code[at + 1] = rel as i8 as u8;
    }
    code.extend_from_slice(&[0xB8, 0, 0, 0, 0, 0xC3]);

    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    for (rva, payload) in data {
        let off = 0x400 + (*rva - 0x1000) as usize;
        bytes[off..off + payload.len()].copy_from_slice(payload);
    }
    bytes
}

#[test]
fn fixture_a_movs_forward_and_readback() {
    let mut code = Vec::new();
    mov_rsi(&mut code, SRC);
    mov_rdi(&mut code, DST);
    code.extend_from_slice(&[0xA4, 0xA4, 0xA4]); // three MOVSB
    mov_rsi(&mut code, DST);
    let mut jumps = Vec::new();
    for expected in [1u8, 2, 3] {
        code.extend_from_slice(&[0xAC, 0x3C, expected]); // LODSB; CMP AL, imm8
        jumps.push(jnz(&mut code));
    }
    let bytes = finish(code, &jumps, &[(0x1800, &[1, 2, 3])], RESULT_MOVS as u32);
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_MOVS);
    assert_eq!(report.cpu.register(reg::RSI), DST + 3);
    assert_eq!(report.cpu.register(reg::RDI), DST + 3);
    assert!(
        dispatch_pairs(&report).is_empty(),
        "string fixtures never call the unused import"
    );
}

#[test]
fn fixture_b_stos_and_lods_widths() {
    let mut code = Vec::new();
    mov_rdi(&mut code, DST);
    code.extend_from_slice(&[0xB0, 0x5A, 0xAA]); // mov al,5A ; stosb
    code.extend_from_slice(&[0xB0, 0xA5, 0xAA]); // mov al,A5 ; stosb
    mov_rsi(&mut code, DST);
    let mut jumps = Vec::new();
    for expected in [0x5Au8, 0xA5] {
        code.extend_from_slice(&[0xAC, 0x3C, expected]);
        jumps.push(jnz(&mut code));
    }
    let bytes = finish(code, &jumps, &[], RESULT_STOS_LODS as u32);
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_STOS_LODS);
    assert_eq!(report.cpu.register(reg::RDI), DST + 2);
    assert_eq!(report.cpu.register(reg::RSI), DST + 2);
}

#[test]
fn fixture_c_cmps_and_scas() {
    let mut code = Vec::new();
    mov_rsi(&mut code, SRC);
    mov_rdi(&mut code, DST);
    let mut jumps = Vec::new();
    code.push(0xA6); // CMPSB: equal
    jumps.push(jnz(&mut code));
    code.push(0xA6); // CMPSB: 5 vs 9, unequal
    jumps.push(jz(&mut code));
    code.extend_from_slice(&[0xB0, 0x05]); // AL = 5
    mov_rdi(&mut code, SRC);
    code.push(0xAE); // SCASB: equal
    jumps.push(jnz(&mut code));
    let bytes = finish(
        code,
        &jumps,
        &[(0x1800, &[5, 5]), (0x1900, &[5, 9])],
        RESULT_CMPS_SCAS as u32,
    );
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_CMPS_SCAS);
}

#[test]
fn fixture_d_rep_repe_repne_and_zero_count() {
    let mut code = Vec::new();
    // REP MOVSB over three bytes.
    mov_rsi(&mut code, SRC);
    mov_rdi(&mut code, DST);
    mov_rcx(&mut code, 3);
    code.extend_from_slice(&[0xF3, 0xA4]);
    let mut jumps = Vec::new();
    code.extend_from_slice(&[0x48, 0x85, 0xC9]); // test rcx, rcx
    jumps.push(jnz(&mut code));
    mov_rbx(&mut code, SRC + 3);
    code.extend_from_slice(&[0x48, 0x89, 0xF0]); // mov rax, rsi
    code.extend_from_slice(&[0x48, 0x39, 0xD8]); // cmp rax, rbx
    jumps.push(jnz(&mut code));
    // REP STOSB four times, then read the last byte back with REP LODSB.
    mov_rdi(&mut code, DST2);
    code.extend_from_slice(&[0xB0, 0x7E]);
    mov_rcx(&mut code, 4);
    code.extend_from_slice(&[0xF3, 0xAA]);
    mov_rsi(&mut code, DST2);
    mov_rcx(&mut code, 4);
    code.extend_from_slice(&[0xF3, 0xAC]);
    code.extend_from_slice(&[0x3C, 0x7E]);
    jumps.push(jnz(&mut code));
    // REPNE SCASB stops on the matching third element.
    code.extend_from_slice(&[0xB0, 0x5A]);
    mov_rdi(&mut code, DST3);
    mov_rcx(&mut code, 4);
    code.extend_from_slice(&[0xF2, 0xAE]);
    jumps.push(jnz(&mut code));
    code.extend_from_slice(&[0x83, 0xF9, 0x01]); // cmp ecx, 1
    jumps.push(jnz(&mut code));
    // Zero count: REP MOVSB must not change the indices.
    mov_rcx(&mut code, 0);
    code.extend_from_slice(&[0xF3, 0xA4]);
    code.extend_from_slice(&[0x48, 0x85, 0xC9]);
    jumps.push(jnz(&mut code));
    let bytes = finish(
        code,
        &jumps,
        &[(0x1800, &[1, 2, 3]), (0x1B00, &[1, 2, 0x5A])],
        RESULT_REP as u32,
    );
    let (report, _session) = run_guest(bytes, 1_000);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_REP);
    assert_eq!(
        report.cpu.register(reg::RCX),
        0,
        "zero-count REP left RCX zero"
    );
    assert_eq!(report.cpu.register(reg::RDI), DST3 + 3);
}

#[test]
fn fixture_e_later_rep_iteration_faults_without_false_success() {
    let mut code = Vec::new();
    mov_rsi(&mut code, SRC);
    // Last byte of the 1 GiB flat guest window: the first MOVSB writes
    // successfully, the second writes just past the mapping.
    mov_rdi(&mut code, regions::TITLE + 0x3FFF_FFFF);
    mov_rcx(&mut code, 2);
    code.extend_from_slice(&[0xF3, 0xA4]);
    // The destination itself is the last mapped byte of the 0x3000-byte
    // image; no file patch is needed there (virtual tail is zero-filled).
    let bytes = finish(code, &[], &[(0x1800, &[0x11, 0x22])], RESULT_FAULT as u32);
    let (report, _session) = run_guest(bytes, 1_000);
    assert!(
        matches!(&report.stop, xholy::core::pipeline::StopReason::Fault(_)),
        "unexpected stop: {:?}",
        report.stop
    );
    assert_ne!(report.cpu.register(reg::RAX), RESULT_FAULT);
    assert_eq!(report.cpu.register(reg::RCX), 1, "one iteration completed");
    assert_eq!(report.cpu.register(reg::RSI), SRC + 1);
    assert_eq!(report.cpu.register(reg::RDI), regions::TITLE + 0x4000_0000);
}
