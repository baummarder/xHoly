//! M63 synthetic PE32+ guests for 0x67 addressing and 16-bit stack frames.
//!
//! The image is loaded at `regions::TITLE` (a high guest address). A guest
//! using 0x67 computes 32-bit effective addresses, so the fixtures set the
//! guest FS base to the image base through `set_guest_fs_base`; that is
//! guest environment state, not host TLS.

#[allow(dead_code)]
mod common;

use common::*;
use xholy::core::cpu::x64::reg;
use xholy::core::hle::runtime::HleRuntime;
use xholy::core::loader::pe64;
use xholy::core::memory::regions;
use xholy::core::pipeline::GuestSession;

const RESULT_ADDR32: u64 = 0x4D80;
const RESULT_ADDR_ALU: u64 = 0x4D81;
const RESULT_STACK16: u64 = 0x4D82;
const RESULT_CALLSTACK: u64 = 0x4D83;
const RESULT_FAULT: u64 = 0x4D84;

fn jnz(code: &mut Vec<u8>) -> usize {
    let at = code.len();
    code.extend_from_slice(&[0x75, 0]);
    at
}

fn finish(code: Vec<u8>, jumps: &[usize], data: &[(u64, &[u8])], marker: u32) -> Vec<u8> {
    let mut code = code;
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

fn run_with_fs(bytes: Vec<u8>) -> (xholy::core::pipeline::ExecutionReport, GuestSession) {
    let mut session = GuestSession::load("addr.exe", &bytes, HleRuntime::with_foundation())
        .expect("synthetic guest must load");
    session.set_guest_fs_base(regions::TITLE);
    let report = session.run(1_000);
    (report, session)
}

#[test]
fn fixture_a_address_size_override_reads_base_disp_sib_and_wraps() {
    let mut code = Vec::new();
    // mov ebx, 0x1800 ; mov eax, dword [ebx] = 7
    code.extend_from_slice(&[0xBB, 0x00, 0x18, 0x00, 0x00]);
    code.extend_from_slice(&[0x64, 0x67, 0x8B, 0x03, 0x3D, 7, 0, 0, 0]);
    let mut jumps = vec![jnz(&mut code)];
    // mov eax, dword [ebx+4] = 9
    code.extend_from_slice(&[0x64, 0x67, 0x8B, 0x43, 0x04, 0x3D, 9, 0, 0, 0]);
    jumps.push(jnz(&mut code));
    // mov ecx, 1 ; mov eax, [ebx+ecx*4] = 9
    code.extend_from_slice(&[0xB9, 1, 0, 0, 0, 0x64, 0x67, 0x8B, 0x44, 0x8B, 0x00]);
    code.extend_from_slice(&[0x3D, 9, 0, 0, 0]);
    jumps.push(jnz(&mut code));
    // mov ebx, 0xFFFFFFF0 ; mov eax,[ebx+0x1220] wraps to 0x1210 = 0xDEADBEEF
    code.extend_from_slice(&[0xBB, 0xF0, 0xFF, 0xFF, 0xFF]);
    code.extend_from_slice(&[0x64, 0x67, 0x8B, 0x83, 0x20, 0x12, 0x00, 0x00]);
    code.extend_from_slice(&[0x3D, 0xEF, 0xBE, 0xAD, 0xDE]);
    jumps.push(jnz(&mut code));
    let bytes = finish(
        code,
        &jumps,
        &[
            (0x1800, &[7, 0, 0, 0, 9, 0, 0, 0]),
            (0x1210, &[0xEF, 0xBE, 0xAD, 0xDE]),
        ],
        RESULT_ADDR32 as u32,
    );
    let (report, _session) = run_with_fs(bytes);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_ADDR32);
    assert_eq!(report.cpu.register(reg::RBX), 0xFFFF_FFF0);
}

#[test]
fn fixture_b_mov_and_alu_use_32bit_addresses() {
    let mut code = Vec::new();
    code.extend_from_slice(&[0xBB, 0x00, 0x18, 0x00, 0x00]); // mov ebx, 0x1800
    code.extend_from_slice(&[0x64, 0x67, 0x8B, 0x03]); // mov eax,[ebx] = 5
    code.extend_from_slice(&[0x64, 0x67, 0x01, 0x43, 0x04]); // add [ebx+4], eax
    code.extend_from_slice(&[0x64, 0x67, 0x8B, 0x43, 0x04]); // mov eax,[ebx+4] = 8
    code.extend_from_slice(&[0x3D, 8, 0, 0, 0]);
    let jumps = vec![jnz(&mut code)];
    let bytes = finish(
        code,
        &jumps,
        &[(0x1800, &[5, 0, 0, 0, 3, 0, 0, 0])],
        RESULT_ADDR_ALU as u32,
    );
    let (report, _session) = run_with_fs(bytes);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_ADDR_ALU);
}

#[test]
fn fixture_c_sixteen_bit_push_pop_inside_a_guest() {
    let mut code = Vec::new();
    code.extend_from_slice(&[0x48, 0xBB, 0x00, 0xAA, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]);
    code.extend_from_slice(&[0x66, 0xBB, 0x34, 0x12]); // mov bx, 0x1234
    code.extend_from_slice(&[0x66, 0x53]); // push bx
    code.extend_from_slice(&[0x66, 0x5A]); // pop dx
    code.extend_from_slice(&[0x66, 0x81, 0xFA, 0x34, 0x12]); // cmp dx, 0x1234
    let jumps = vec![jnz(&mut code)];
    let bytes = finish(code, &jumps, &[], RESULT_STACK16 as u32);
    let (report, _session) = run_with_fs(bytes);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_STACK16);
    assert_eq!(report.cpu.register(reg::RBX), 0x1122_3344_5566_1234);
    assert_eq!(report.cpu.register(reg::RDX) & 0xFFFF, 0x1234);
}

#[test]
fn fixture_d_sixteen_bit_stack_inside_a_near_call() {
    // A 16-bit near CALL would push a truncated return address that cannot
    // reach a high-based PE image, so this fixture exercises the 16-bit
    // stack frame inside an ordinary near call; CPU-level low-address
    // tests cover 16-bit CALL/RET encodings directly.
    let mut code = Vec::new();
    code.extend_from_slice(&[0xE8, 0x09, 0x00, 0x00, 0x00]); // call rel32 → 14
    code.extend_from_slice(&[0x3C, 0x2A]); // cmp al, 0x2A
    let jumps = vec![jnz(&mut code)];
    code.extend_from_slice(&[0xEB, 0x09]); // jmp over the callee → success at 20
    code.resize(14, 0x90);
    assert_eq!(code.len(), 14);
    code.extend_from_slice(&[0x66, 0x6A, 0x2A]); // push imm8 as 16-bit word
    code.extend_from_slice(&[0x66, 0x58]); // pop ax
    code.push(0xC3); // ret (64-bit near return)
    assert_eq!(code.len(), 20);
    let bytes = finish(code, &jumps, &[], RESULT_CALLSTACK as u32);
    let (report, _session) = run_with_fs(bytes);
    assert_returned(&report);
    assert_exit_marker(&report, RESULT_CALLSTACK);
}

#[test]
fn fixture_e_invalid_32bit_address_faults_without_success() {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    // mov ebx, 0xFFFFFFF0 ; mov eax, dword fs:[ebx] -> outside the window
    let code = [0xBB, 0xF0, 0xFF, 0xFF, 0xFF, 0x64, 0x67, 0x8B, 0x03, 0xC3];
    bytes[0x400..0x400 + code.len()].copy_from_slice(&code);
    let (report, _session) = run_with_fs(bytes);
    assert!(
        matches!(&report.stop, xholy::core::pipeline::StopReason::Fault(_)),
        "unexpected stop: {:?}",
        report.stop
    );
    assert_ne!(report.cpu.register(reg::RAX), RESULT_FAULT);
}
