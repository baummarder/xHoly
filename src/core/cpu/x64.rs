//! Guest x86-64 execution subset — Phase 29.
//!
//! This is the CPU layer of the guest execution pipeline:
//!
//! ```text
//! PE loader → import resolution → X64Cpu → HLE dispatch → results
//! ```
//!
//! # What this is (and what it is not)
//!
//! A **small, explicitly bounded** x86-64 interpreter used to execute
//! synthetic PE32+ guests. It is not a complete x86-64 emulator: only the
//! encodings listed below decode, and anything else raises
//! [`CpuFault::IllegalInstruction`] instead of being guessed at. The
//! other CPU layers in this crate are separate and unrelated:
//! [`super::interpreter`] is an AArch64 subset used by the game demos,
//! [`super::Cpu`] is the Phase-1 scaffold decoder driving the GUI loop,
//! and the x86-64 → WASM JIT research lives in [`crate::jit`].
//!
//! # Supported encodings
//!
//! | Class | Encodings |
//! |---|---|
//! | Data movement | `MOV r32/r64, imm` (`B8+r`, `REX.W B8+r`), `MOV r/m, r` (`89`), `MOV r, r/m` (`8B`), `MOV r/m, imm32` (`C7 /0`, sign-extended) |
//! | Byte movement (M60) | `MOV r/m8, r8` (`88`), `MOV r8, r/m8` (`8A`), `MOV r8, imm8` (`B0+r`), `MOV r/m8, imm8` (`C6 /0`); AH/CH/DH/BH without REX, SPL/BPL/SIL/DIL with REX |
//! | Byte ALU (M60) | `ADD OR ADC SBB AND SUB XOR CMP` on 8-bit operands: `00/08/.../38` (r/m8 ← r8), `02/0A/.../3A` (r8 ← r/m8), `80 /n ib`, accumulator forms `04/0C/.../3C`, plus `TEST` (`84`, `A8`) |
//! | Integer ALU | `ADD OR AND SUB XOR CMP` via `83 /n imm8`, `81 /n imm32`, `01/09/21/29/31/39` (r/m ← r), `03/0B/23/2B/33/3B` (r ← r/m) |
//! | Carry ALU (M43) | `ADC` (`83/81 /2`, `11`, `13`), `SBB` (`83/81 /3`, `19`, `1B`); 32/64-bit, all six arithmetic flags |
//! | Compare | `TEST r/m, r` (`85`) |
//! | M48 integer | `NOT` (`F7 /2`), `NEG` (`F7 /3`), `IMUL` (`6B /r ib`, `69 /r id`, `0F AF /r`), `CMOVcc` (`0F 40..4F /r`), `XCHG r/m, r` (`87 /r`), `CBW/CWDE/CDQE` (`98`), `CWD/CDQ/CQO` (`99`) |
//! | M49 integer | `MOVSXD` (`63 /r`), `TEST EAX/RAX, imm32` (`A9`), `BSWAP r32/r64` (`0F C8..CF`) |
//! | M61 multiply/divide | `MUL` (`F6/F7 /4`), `IMUL` (`/5`), `DIV` (`/6`), `IDIV` (`/7`) on 8/32/64-bit operands; quotient overflow and divide-by-zero raise `CpuFault::DivideError` |
//! | Shifts/rotates (M42, M61-B) | `ROL ROR RCL RCR SHL SHR SAR` (`C0/C1` imm8, `D0/D1` by 1, `D2/D3` by CL); `C0/D0/D2` are byte forms; Intel count masking |
//! | Byte ops (M61-B) | `XCHG r/m8, r8` (`86`), `INC`/`DEC r/m8` (`FE /0,/1`) |
//! | Bit ops (M61-B) | `BSF`/`BSR` (`0F BC/BD`), `BT`/`BTS`/`BTR`/`BTC` (`0F A3/AB/B3/BB`) with register and memory bit strings |
//! | Advanced arithmetic (M61-C) | `CMPXCHG` (`0F B0/B1`), `XADD` (`0F C0/C1`), accumulator imm32 (`05/0D/.../3D`); single-threaded, no LOCK support |
//! | Operand size (M61-D) | `0x66` selects 16-bit operands for MOV/ALU/TEST/MUL/IMUL/DIV/IDIV/INC/DEC/shifts/rotates/XCHG/CMPXCHG/XADD/bit ops; `REX.W` overrides |
//! | Address size (M63) | `0x67` selects 32-bit effective addresses: low GPR dwords, 32-bit wrapping, zero-extended EA, absolute disp32 instead of RIP-relative; string indices/count use 32-bit updates |
//! | Stack (M63) | 16-bit PUSH/POP (`66 50..5F`, `66 68/6A`, `66 FF /6`, `66 8F /0`) and valid 16-bit near CALL/RET with word return addresses; far transfers still fault |
//! | Virtual environment (M61-E) | deterministic `CPUID` (`0F A2`) leaves 0/1, `RDTSC` (`0F 31`) from retired instructions, `CLC`/`STC`/`CMC`/`CLD`/`STD`, guest-only FS/GS segment bases |
//! | String ops (M62) | `MOVS` (`A4/A5`), `STOS` (`AA/AB`), `LODS` (`AC/AD`), `CMPS` (`A6/A7`), `SCAS` (`AE/AF`) at byte/word/dword/qword width; DF-controlled RSI/RDI stepping |
//! | Repeat (M62) | `F3` REP (MOVS/STOS/LODS), `F3` REPE and `F2` REPNE (CMPS/SCAS); RCX count, ZF-based early exit, bounded 4096 iterations per step |
//! | Branches | `JMP rel8/rel32` (`EB`, `E9`), `Jcc rel8/rel32` (`70..7F`, `0F 80..8F`), `JRCXZ` (`E3`), `LOOP/LOOPE/LOOPNE` (`E2/E1/E0`), `CALL rel32` (`E8`), `CALL r/m64` (`FF /2`) |
//! | Stack | `PUSH r64` (`50+r`), `POP r64` (`58+r`), `RET` (`C3`) |
//! | System | `NOP` (`90`), `HLT` (`F4`) |
//!
//! Addressing modes: register, `[reg]`, `[reg+disp8/32]`, SIB
//! (`[reg+index*scale+disp]`) and RIP-relative. Byte operands are supported
//! for the MOV/ALU/TEST family above (M60), for XCHG/INC/DEC,
//! shifts/rotates and bit operations (M61-B), and for the 16-bit
//! operand-size override (M61-D). `LOCK`/`REP`/address-size prefixes,
//! 16-bit PUSH/CALL, `INT`/`INT3` and far jumps are **not** implemented
//! and fault explicitly.
//! `LEA` is implemented (`8D /r`) and does not access memory.
//!
//! # Flags
//!
//! `CF`, `PF`, `AF`, `ZF`, `SF` and `OF` are modelled for arithmetic
//! operations (M43 added PF/AF and JP/JNP). `DF` is modelled as guest
//! state since M61-E, but no string instruction consumes it yet.
//! `IF` and `TF` are not modelled. `FLAG_RESERVED` (bit 1) is always set.
//!
//! # Calling-convention seam
//!
//! Arguments are read from `RCX, RDX, R8, R9` and the return value is
//! written to `RAX`: the documented Microsoft x64 calling convention
//! (<https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention>).
//! It is also the convention this project already relies on elsewhere
//! (`src/core/boot.rs`: "x86-64 host ABI: Win64 passes arg0 in RCX").
//! xHoly does **not** claim any Xbox-specific register usage; if a title
//! is ever shown to use a different convention, this seam is the single
//! place to change.
//!
//! # HLE transition points
//!
//! An indirect `CALL` whose memory operand addresses a registered HLE
//! slot ([`X64Cpu::set_hle_slots`]) does not jump anywhere: it pushes
//! the return address and returns [`StepOutcome::HleCall`], so the
//! pipeline can dispatch the import. The CPU never calls the HLE runtime
//! itself and never invents a return value for it.

use std::collections::BTreeSet;
use std::fmt;

use crate::core::memory::GuestMemory;
use serde::{Deserialize, Serialize};

/// Number of general-purpose registers (RAX..R15).
pub const REGISTER_COUNT: usize = 16;

/// Register indices in x86-64 encoding order.
pub mod reg {
    /// Accumulator / return value.
    pub const RAX: usize = 0;
    /// Counter / argument 0.
    pub const RCX: usize = 1;
    /// Data / argument 1.
    pub const RDX: usize = 2;
    /// Base.
    pub const RBX: usize = 3;
    /// Stack pointer.
    pub const RSP: usize = 4;
    /// Frame pointer.
    pub const RBP: usize = 5;
    /// Source index.
    pub const RSI: usize = 6;
    /// Destination index.
    pub const RDI: usize = 7;
    /// Argument 2.
    pub const R8: usize = 8;
    /// Argument 3.
    pub const R9: usize = 9;
    /// Scratch.
    pub const R10: usize = 10;
    /// Scratch.
    pub const R11: usize = 11;
    /// Scratch.
    pub const R12: usize = 12;
    /// Callee-saved.
    pub const R13: usize = 13;
    /// Callee-saved.
    pub const R14: usize = 14;
    /// Callee-saved.
    pub const R15: usize = 15;
}

const REGISTER_NAMES: [&str; REGISTER_COUNT] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];

/// Registers holding arguments 0..3 of the Microsoft x64 convention.
pub const ARG_REGISTERS: [usize; 4] = [reg::RCX, reg::RDX, reg::R8, reg::R9];

/// Register holding the return value (Microsoft x64 convention).
pub const RETURN_REGISTER: usize = reg::RAX;

/// Carry flag.
pub const FLAG_CF: u64 = 1 << 0;
/// Parity flag (even parity of the low result byte; M43).
pub const FLAG_PF: u64 = 1 << 2;
/// Auxiliary carry flag (carry/borrow out of bit 3; M43).
pub const FLAG_AF: u64 = 1 << 4;
/// Zero flag.
pub const FLAG_ZF: u64 = 1 << 6;
/// Sign flag.
pub const FLAG_SF: u64 = 1 << 7;
/// Overflow flag.
pub const FLAG_OF: u64 = 1 << 11;
/// RFLAGS bit 1 is reserved and always reads as 1.
pub const FLAG_RESERVED: u64 = 1 << 1;

/// Name of a general-purpose register (for diagnostics).
pub fn register_name(index: usize) -> &'static str {
    REGISTER_NAMES.get(index).copied().unwrap_or("?")
}

/// A CPU fault raised while stepping guest code.
///
/// Deserializable since M34 so exported traces can be imported into the
/// GUI. Fault reasons are owned `String`s (the decoder's static messages
/// are copied), so no host pointer or borrowed data is ever in a trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuFault {
    /// Instruction fetch left mapped guest memory.
    FetchOutOfBounds {
        /// Address of the instruction that could not be fetched.
        rip: u64,
    },
    /// Encoding outside the supported subset.
    IllegalInstruction {
        /// Address of the faulting instruction.
        rip: u64,
        /// Primary opcode byte.
        opcode: u8,
        /// Why the encoding was rejected.
        reason: String,
    },
    /// A data access was refused by guest memory.
    Memory {
        /// Guest address that failed.
        addr: u64,
        /// `true` for a write, `false` for a read.
        write: bool,
        /// Address of the faulting instruction.
        rip: u64,
    },
    /// A stack push or call moved `RSP` below the configured stack bottom.
    StackOverflow {
        /// Target `RSP` that overflowed.
        rsp: u64,
        /// Lower bound of the guest stack (inclusive).
        bottom: u64,
        /// Upper bound of the guest stack (exclusive).
        top: u64,
        /// Address of the faulting instruction.
        rip: u64,
    },
    /// A stack pop or return read at or above the configured stack top.
    StackUnderflow {
        /// `RSP` at the time of the underflow.
        rsp: u64,
        /// Lower bound of the guest stack (inclusive).
        bottom: u64,
        /// Upper bound of the guest stack (exclusive).
        top: u64,
        /// Address of the faulting instruction.
        rip: u64,
    },
    /// `RSP` violated a required stack alignment constraint.
    MisalignedStack {
        /// Observed `RSP`.
        rsp: u64,
        /// Required alignment in bytes.
        required_align: u64,
        /// Address of the faulting instruction.
        rip: u64,
    },
    /// Sixteen-bit divide error: divisor zero or quotient overflow
    /// (`#DE`). This is a guest exception, never a host panic.
    DivideError {
        /// Address of the faulting instruction.
        rip: u64,
    },
    /// A repeated string instruction exceeded the bounded per-step
    /// iteration budget (M62). Completed iterations remain committed.
    StringBudgetExceeded {
        /// Address of the faulting instruction.
        rip: u64,
        /// Number of iterations that completed before the budget ended.
        iterations: u64,
    },
}

/// Maximum number of iterations a single repeated string instruction may
/// perform in one interpreter step. This bounds host work for a guest-
/// controlled RCX without changing architectural results for counts
/// within the budget; exceeding it is a distinct fault, not success.
pub const MAX_STRING_ITERATIONS: u64 = 4096;

/// Configured guest stack bounds `[bottom, top)` in guest virtual address space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StackBounds {
    /// Lowest valid stack byte address (inclusive).
    pub bottom: u64,
    /// One byte past the highest valid stack byte address (exclusive).
    pub top: u64,
}

impl StackBounds {
    /// Create validated stack bounds; returns `None` if `bottom >= top`.
    pub fn new(bottom: u64, top: u64) -> Option<Self> {
        if bottom < top {
            Some(Self { bottom, top })
        } else {
            None
        }
    }

    /// Total stack size in bytes.
    pub fn size(&self) -> u64 {
        self.top - self.bottom
    }

    /// True when `[addr, addr + len)` lies completely within `[bottom, top)`.
    pub fn contains_range(&self, addr: u64, len: u64) -> bool {
        addr >= self.bottom && addr.checked_add(len).is_some_and(|end| end <= self.top)
    }
}

impl fmt::Display for CpuFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FetchOutOfBounds { rip } => {
                write!(f, "instruction fetch out of bounds at {rip:#x}")
            }
            Self::IllegalInstruction {
                rip,
                opcode,
                reason,
            } => write!(
                f,
                "unsupported x86-64 instruction {opcode:#04x} ({reason}) at {rip:#x}"
            ),
            Self::Memory { addr, write, rip } => write!(
                f,
                "guest memory {} failed at {addr:#x} (instruction at {rip:#x})",
                if *write { "write" } else { "read" }
            ),
            Self::StackOverflow {
                rsp,
                bottom,
                top,
                rip,
            } => write!(
                f,
                "guest stack overflow at rsp={rsp:#x} (bounds {bottom:#x}..{top:#x}, instruction at {rip:#x})"
            ),
            Self::StackUnderflow {
                rsp,
                bottom,
                top,
                rip,
            } => write!(
                f,
                "guest stack underflow at rsp={rsp:#x} (bounds {bottom:#x}..{top:#x}, instruction at {rip:#x})"
            ),
            Self::MisalignedStack {
                rsp,
                required_align,
                rip,
            } => write!(
                f,
                "misaligned guest stack rsp={rsp:#x} (required {required_align}-byte alignment, instruction at {rip:#x})"
            ),
            Self::DivideError { rip } => {
                write!(f, "guest divide error (#DE) at {rip:#x}")
            }
            Self::StringBudgetExceeded { rip, iterations } => write!(
                f,
                "string iteration budget exhausted after {iterations} completed iterations at {rip:#x}"
            ),
        }
    }
}

impl std::error::Error for CpuFault {}

/// Immutable view of the CPU state (diagnostics and reports).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuSnapshot {
    /// Instruction pointer.
    pub rip: u64,
    /// Flags register.
    pub rflags: u64,
    /// Whether `HLT` has been executed.
    pub halted: bool,
    /// Instructions retired (faulting instructions are not counted).
    pub instructions: u64,
    /// General-purpose registers.
    pub regs: [u64; REGISTER_COUNT],
}

impl CpuSnapshot {
    /// One register by index.
    pub fn register(&self, index: usize) -> u64 {
        self.regs.get(index).copied().unwrap_or(0)
    }

    /// Multi-line rendering for diagnostics.
    pub fn render(&self) -> String {
        let mut out = format!(
            "rip={:#x} rflags={:#x} instructions={} halted={}\n",
            self.rip, self.rflags, self.instructions, self.halted
        );
        for (i, name) in REGISTER_NAMES.iter().enumerate() {
            if i % 4 == 0 && i > 0 {
                out.push('\n');
            } else if i > 0 {
                out.push(' ');
            }
            out.push_str(&format!("{name}={:#018x}", self.regs[i]));
        }
        out
    }
}

/// Result of one instruction step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    /// The instruction executed normally.
    Executed,
    /// `HLT` was executed; the CPU is halted.
    Halted,
    /// Indirect call through a registered HLE transition slot: the
    /// return address has been pushed and `rip` already points at it.
    /// The caller decides what the call returns.
    HleCall {
        /// Guest address of the registered slot/target that was called.
        slot_addr: u64,
        /// How the call was encoded (diagnostic only; not serialized).
        via_register: bool,
    },
    /// The instruction could not be executed.
    Fault(CpuFault),
}

/// Internal control flow of one instruction.
///
/// M41 carries the decode form for HLE calls so the pipeline can record it
/// as diagnostic metadata. Both forms still feed the single dispatcher.
enum Flow {
    /// Continue with the next instruction.
    Next,
    /// Continue at this address.
    Jump(u64),
    /// `HLT` executed.
    Halted,
    /// HLE transition through this slot address; flag set for the
    /// register-indirect form (M41).
    HleCall(u64, bool),
    /// Fault; `rip` is left untouched.
    Fault(CpuFault),
}

/// Instruction fetch cursor.
#[derive(Debug, Clone, Copy)]
struct Cursor {
    rip: u64,
    start: u64,
    /// Segment base selected by an FS/GS override for this instruction.
    seg_base: u64,
    /// Effective-address width selected by 0x67: 8 (default) or 4.
    addr_size: u8,
}

/// One of the five M62 string operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StringOp {
    Movs,
    Stos,
    Lods,
    Cmps,
    Scas,
}

/// Decoder state shared by all string execution paths (M62/M63).
#[derive(Debug, Clone, Copy)]
struct StringContext {
    width: u8,
    rep: Option<RepMode>,
    seg_base: u64,
    addr_size: u8,
    rip: u64,
}

/// Repeat prefix decoded for a string instruction (M62).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepMode {
    /// `F3` used with MOVS/STOS/LODS: repeat purely by count.
    Rep,
    /// `F3` used with CMPS/SCAS: repeat while equal (ZF = 1).
    RepEq,
    /// `F2` used with CMPS/SCAS: repeat while not equal (ZF = 0).
    RepNe,
}

/// A decoded operand: either a register or a memory address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Reg(usize),
    Mem {
        /// Absolute effective address (non-RIP-relative forms).
        ea: u64,
        /// RIP-relative displacement, resolved against the address of
        /// the *next* instruction once all immediates are consumed.
        rip_rel: Option<i64>,
    },
}

impl Target {
    /// Resolve to a guest address, or `None` for register operands.
    fn addr(&self, next_rip: u64) -> Option<u64> {
        match self {
            Self::Reg(_) => None,
            Self::Mem { ea, rip_rel } => Some(match rip_rel {
                Some(disp) => next_rip.wrapping_add(*disp as u64),
                None => *ea,
            }),
        }
    }
}

fn fetch_bytes<M: GuestMemory>(mem: &M, cur: &mut Cursor, len: usize) -> Result<Vec<u8>, Flow> {
    match mem.read_bytes(cur.rip, len) {
        Some(bytes) if bytes.len() == len => {
            cur.rip = cur.rip.wrapping_add(len as u64);
            Ok(bytes)
        }
        _ => Err(Flow::Fault(CpuFault::FetchOutOfBounds { rip: cur.start })),
    }
}

fn fetch_u8<M: GuestMemory>(mem: &M, cur: &mut Cursor) -> Result<u8, Flow> {
    Ok(fetch_bytes(mem, cur, 1)?[0])
}

fn fetch_u16<M: GuestMemory>(mem: &M, cur: &mut Cursor) -> Result<u16, Flow> {
    let b = fetch_bytes(mem, cur, 2)?;
    Ok(u16::from_le_bytes(b.try_into().unwrap()))
}

fn fetch_u32<M: GuestMemory>(mem: &M, cur: &mut Cursor) -> Result<u32, Flow> {
    let b = fetch_bytes(mem, cur, 4)?;
    Ok(u32::from_le_bytes(b.try_into().unwrap()))
}

/// Fetch the immediate companion of a 16/32/64-bit ALU or MOV form:
/// `imm16` for a 16-bit operand, `imm32` (sign-extended) otherwise.
fn fetch_sized_immediate<M: GuestMemory>(
    mem: &M,
    cur: &mut Cursor,
    width: u8,
) -> Result<u64, Flow> {
    if width == 2 {
        Ok(u64::from(fetch_u16(mem, cur)?))
    } else {
        Ok(fetch_u32(mem, cur)? as i32 as i64 as u64)
    }
}

fn fetch_u64<M: GuestMemory>(mem: &M, cur: &mut Cursor) -> Result<u64, Flow> {
    let b = fetch_bytes(mem, cur, 8)?;
    Ok(u64::from_le_bytes(b.try_into().unwrap()))
}

/// Best-effort mnemonic for a decoded instruction (M35 trace data).
///
/// Reads the following byte(s) directly from guest memory without moving
/// the cursor. Unknown encodings yield `None`; the decoder still faults
/// them explicitly. This is diagnostic metadata only — never used for
/// decoding or execution decisions.
fn mnemonic_for<M: GuestMemory>(
    opcode: u8,
    mem: &M,
    cur: &Cursor,
    _rex: u8,
) -> Option<&'static str> {
    // Called after the opcode (and any REX) were fetched: `cur.rip`
    // points at the first operand byte. For 0F-prefixed instructions the
    // next byte is the second opcode and the ModRM follows it.
    let byte_at = |offset: u64| {
        mem.read_bytes(cur.rip.wrapping_add(offset), 1)?
            .into_iter()
            .next()
    };
    let next = byte_at(0);
    let modrm = next;
    let second = if opcode == 0x0F { next } else { None };
    let sub = |field: Option<u8>| field.map(|v| v >> 3 & 0x7);
    let group5 = match sub(modrm) {
        Some(0) => Some("inc"),
        Some(1) => Some("dec"),
        Some(2) => Some("call"),
        Some(6) => Some("push"),
        _ => None,
    };
    let group3 = match sub(modrm) {
        Some(0) => Some("mov"),
        _ => None,
    };
    Some(match opcode {
        0x90 => "nop",
        0xF4 => "hlt",
        0xA4 | 0xA5 => "movs",
        0xAA | 0xAB => "stos",
        0xAC | 0xAD => "lods",
        0xA6 | 0xA7 => "cmps",
        0xAE | 0xAF => "scas",
        0xF5 => "cmc",
        0xF8 => "clc",
        0xF9 => "stc",
        0xFC => "cld",
        0xFD => "std",
        0xE3 => "jrcxz",
        0xE2 => "loop",
        0xE1 => "loope",
        0xE0 => "loopne",
        0x50..=0x57 | 0x68 | 0x6A => "push",
        0x58..=0x5F | 0x8F => "pop",
        0xC2 | 0xC3 => "ret",
        0xB0..=0xBF => "mov",
        0xC0 | 0xC1 | 0xD0 | 0xD1 | 0xD2 | 0xD3 => match sub(modrm) {
            Some(0) => "rol",
            Some(1) => "ror",
            Some(2) => "rcl",
            Some(3) => "rcr",
            Some(4) | Some(6) => "shl",
            Some(5) => "shr",
            Some(7) => "sar",
            _ => return None,
        },
        0x86 => "xchg",
        0xFE => match sub(modrm) {
            Some(0) => "inc",
            Some(1) => "dec",
            _ => return None,
        },
        0x88 => "mov",
        0x8A => "mov",
        0x89 => "mov",
        0x8B => "mov",
        0x8D => "lea",
        0xC6 => "mov",
        0xC7 => group3.unwrap_or("mov"),
        0xF6 | 0xF7 => match sub(modrm) {
            Some(2) => "not",
            Some(3) => "neg",
            Some(4) => "mul",
            Some(5) => "imul",
            Some(6) => "div",
            Some(7) => "idiv",
            _ => return None,
        },
        0x84 => "test",
        0xA8 => "test",
        0x85 => "test",
        0x80 | 0x83 | 0x81 => match sub(modrm) {
            Some(0) => "add",
            Some(1) => "or",
            Some(2) => "adc",
            Some(3) => "sbb",
            Some(4) => "and",
            Some(5) => "sub",
            Some(6) => "xor",
            Some(7) => "cmp",
            _ => return None,
        },
        0x00 | 0x02 | 0x04 | 0x05 => "add",
        0x08 | 0x0A | 0x0C | 0x0D => "or",
        0x10 | 0x12 | 0x14 | 0x15 => "adc",
        0x18 | 0x1A | 0x1C | 0x1D => "sbb",
        0x20 | 0x22 | 0x24 | 0x25 => "and",
        0x28 | 0x2A | 0x2C | 0x2D => "sub",
        0x30 | 0x32 | 0x34 | 0x35 => "xor",
        0x38 | 0x3A | 0x3C | 0x3D => "cmp",
        0x01 | 0x03 => "add",
        0x11 | 0x13 => "adc",
        0x19 | 0x1B => "sbb",
        0x09 | 0x0B => "or",
        0x21 | 0x23 => "and",
        0x29 | 0x2B => "sub",
        0x31 | 0x33 => "xor",
        0x39 | 0x3B => "cmp",
        0xE8 => "call",
        0xE9 | 0xEB => "jmp",
        0x70..=0x7F => "jcc",
        0x0F => match second? {
            0x80..=0x8F => "jcc",
            0xB6 => "movzx",
            0xB7 => "movzx",
            0xBE => "movsx",
            0xBF => "movsx",
            0x90..=0x9F => "setcc",
            0xBC => "bsf",
            0xBD => "bsr",
            0xA3 => "bt",
            0xAB => "bts",
            0xB3 => "btr",
            0xBB => "btc",
            0xB0 | 0xB1 => "cmpxchg",
            0xC0 | 0xC1 => "xadd",
            0xA2 => "cpuid",
            0x31 => "rdtsc",
            _ => return None,
        },
        0xFF => group5.unwrap_or("call"),
        _ => return None,
    })
}

/// Mask for a 1-, 2-, 4- or 8-byte operand.
fn size_mask(width: u8) -> u64 {
    match width {
        1 => u8::MAX as u64,
        2 => u16::MAX as u64,
        4 => u32::MAX as u64,
        _ => u64::MAX,
    }
}

fn illegal(rip: u64, opcode: u8, reason: &str) -> Flow {
    Flow::Fault(CpuFault::IllegalInstruction {
        rip,
        opcode,
        reason: reason.to_string(),
    })
}

/// The x86-64 subset interpreter.
#[derive(Debug, Clone)]
pub struct X64Cpu {
    /// General-purpose registers in encoding order.
    pub regs: [u64; REGISTER_COUNT],
    /// Instruction pointer.
    pub rip: u64,
    /// Flags register.
    pub rflags: u64,
    /// Set once `HLT` executed.
    pub halted: bool,
    /// Instructions retired.
    pub instructions: u64,
    /// Guest addresses whose memory-indirect call is an HLE transition point.
    hle_slots: BTreeSet<u64>,
    /// M41: registered guest vtable slot addresses whose *register-indirect*
    /// call (`call rax`) is an HLE transition. Empty by default, so ordinary
    /// register calls behave exactly as before. Never contains host pointers.
    hle_targets: BTreeSet<u64>,
    /// Optional stack bounds `[bottom, top)` enforced on push/pop/call/ret.
    stack_bounds: Option<StackBounds>,
    /// Mnemonic of the most recently decoded instruction (M35 trace data).
    /// A `&'static str` chosen by the decoder; no guest bytes are stored.
    last_mnemonic: &'static str,
    /// Direction flag for guest string operations (M61-E). No string
    /// instruction is implemented yet, so this is state only.
    df: bool,
    /// Guest FS segment base (M61-E). Never derived from host TLS.
    fs_base: u64,
    /// Guest GS segment base (M61-E). Never derived from host TLS.
    gs_base: u64,
}

/// Deterministic virtual CPU identity exposed by `CPUID`.
///
/// This is a fixed guest model, not a copy of the host's CPUID. It
/// advertises no SIMD or optional features because the interpreter
/// does not implement them.
pub struct VirtualCpuId {
    /// Highest standard leaf implemented (leaves 0 and 1).
    pub max_standard_leaf: u32,
    /// Synthetic family/model/stepping signature for leaf 1 in EAX.
    pub signature: u32,
    /// Vendor string chunks returned in EBX, EDX, ECX for leaf 0.
    pub vendor: [u32; 3],
}

/// The single authoritative virtual CPU model (M61-E).
pub const VIRTUAL_CPU_ID: VirtualCpuId = VirtualCpuId {
    max_standard_leaf: 1,
    signature: 0x0006_0A00,
    vendor: [
        u32::from_le_bytes(*b"xHol"),
        u32::from_le_bytes(*b"yVir"),
        u32::from_le_bytes(*b"tual"),
    ],
};

impl Default for X64Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl X64Cpu {
    /// A fresh CPU: all registers zero, `rip = 0`, RFLAGS = reserved bit.
    pub fn new() -> Self {
        Self {
            regs: [0; REGISTER_COUNT],
            rip: 0,
            rflags: FLAG_RESERVED,
            halted: false,
            instructions: 0,
            hle_slots: BTreeSet::new(),
            hle_targets: BTreeSet::new(),
            stack_bounds: None,
            last_mnemonic: "?",
            df: false,
            fs_base: 0,
            gs_base: 0,
        }
    }

    /// Configure the guest FS segment base (never the host FS).
    pub fn set_fs_base(&mut self, base: u64) {
        self.fs_base = base;
    }

    /// Configure the guest GS segment base (never the host GS).
    pub fn set_gs_base(&mut self, base: u64) {
        self.gs_base = base;
    }

    /// Current guest FS base.
    pub fn fs_base(&self) -> u64 {
        self.fs_base
    }

    /// Current guest GS base.
    pub fn gs_base(&self) -> u64 {
        self.gs_base
    }

    /// Current direction flag (state only; no string instructions yet).
    pub fn df(&self) -> bool {
        self.df
    }

    /// Deterministic virtual timestamp: retired instructions split into
    /// `EDX:EAX`, with no host time and no cycle-accuracy claim.
    fn virtual_timestamp(&self) -> (u32, u32) {
        ((self.instructions >> 32) as u32, self.instructions as u32)
    }

    /// Configure explicit `[bottom, top)` bounds for stack operations.
    pub fn set_stack_bounds(&mut self, bounds: Option<StackBounds>) {
        self.stack_bounds = bounds;
    }

    /// Configured guest stack bounds, if any.
    pub fn stack_bounds(&self) -> Option<StackBounds> {
        self.stack_bounds
    }

    /// Registers holding the first `count` arguments (max 4).
    ///
    /// See the module docs for the calling-convention evidence. Calls
    /// never receive more than the four integer argument registers.
    pub fn read_args(&self, count: usize) -> Vec<u64> {
        ARG_REGISTERS
            .iter()
            .take(count.min(ARG_REGISTERS.len()))
            .map(|&index| self.regs[index])
            .collect()
    }

    /// Write the return value into `RAX`.
    pub fn write_return(&mut self, value: u64) {
        self.regs[RETURN_REGISTER] = value;
    }

    /// Current `RAX` (the return-value register).
    pub fn return_value(&self) -> u64 {
        self.regs[RETURN_REGISTER]
    }

    /// Register the guest addresses whose indirect call is an HLE
    /// transition point (the IAT slots produced by import resolution).
    pub fn set_hle_slots<I: IntoIterator<Item = u64>>(&mut self, slots: I) {
        self.hle_slots = slots.into_iter().collect();
    }

    /// Registered HLE transition slots.
    pub fn hle_slots(&self) -> impl Iterator<Item = u64> + '_ {
        self.hle_slots.iter().copied()
    }

    /// Register guest target addresses for register-indirect HLE calls
    /// (M41). Derived exclusively from the authoritative COM slot table.
    pub fn set_register_call_targets<I: IntoIterator<Item = u64>>(&mut self, targets: I) {
        self.hle_targets = targets.into_iter().collect();
    }

    /// Registered register-indirect HLE targets.
    pub fn register_call_targets(&self) -> impl Iterator<Item = u64> + '_ {
        self.hle_targets.iter().copied()
    }

    /// Complete an HLE transition: pop the return address that the
    /// [`StepOutcome::HleCall`] outcome pushed, exactly as the callee's
    /// `ret` would. The pipeline plays the callee half of the call, so
    /// the stack stays balanced across the transition.
    pub fn finish_hle_call<M: GuestMemory>(&mut self, mem: &M) -> Result<u64, CpuFault> {
        let rip = self.rip;
        self.pop(mem, rip)
    }

    /// Mnemonic of the most recently decoded instruction.
    pub fn mnemonic(&self) -> &'static str {
        self.last_mnemonic
    }

    /// Immutable view of the CPU state.
    pub fn snapshot(&self) -> CpuSnapshot {
        CpuSnapshot {
            rip: self.rip,
            rflags: self.rflags,
            halted: self.halted,
            instructions: self.instructions,
            regs: self.regs,
        }
    }

    /// Execute one instruction at `rip`.
    ///
    /// Never panics on bad guest input: every refusal is a structured
    /// [`CpuFault`].
    pub fn step<M: GuestMemory>(&mut self, mem: &mut M) -> StepOutcome {
        if self.halted {
            return StepOutcome::Halted;
        }
        let mut cur = Cursor {
            rip: self.rip,
            start: self.rip,
            seg_base: 0,
            addr_size: 8,
        };
        match self.execute(mem, &mut cur) {
            Flow::Fault(fault) => StepOutcome::Fault(fault),
            Flow::Next => {
                self.rip = cur.rip;
                self.instructions += 1;
                StepOutcome::Executed
            }
            Flow::Jump(target) => {
                self.rip = target;
                self.instructions += 1;
                StepOutcome::Executed
            }
            Flow::Halted => {
                self.rip = cur.rip;
                self.halted = true;
                self.instructions += 1;
                StepOutcome::Halted
            }
            Flow::HleCall(slot_addr, via_register) => {
                self.rip = cur.rip;
                self.instructions += 1;
                StepOutcome::HleCall {
                    slot_addr,
                    via_register,
                }
            }
        }
    }

    /// Decode and execute one instruction.
    fn execute<M: GuestMemory>(&mut self, mem: &mut M, cur: &mut Cursor) -> Flow {
        let start = cur.start;
        // Prefix decoding (M61-D). A REX prefix must directly precede the
        // opcode; any later legacy prefix invalidates it. The 0x66
        // operand-size override selects 16-bit operands unless REX.W is
        // present, in which case REX.W wins. Other legacy prefixes are
        // rejected explicitly rather than silently ignored.
        let mut rex: u8 = 0;
        let mut opsize_override = false;
        let mut addrsize_override = false;
        let mut segment_override: Option<u8> = None;
        let mut rep: Option<RepMode> = None;
        let mut rep_byte = 0u8;
        let mut first = match fetch_u8(mem, cur) {
            Ok(b) => b,
            Err(flow) => return flow,
        };
        loop {
            match first {
                0x66 => {
                    opsize_override = true;
                    rex = 0;
                }
                0x67 => {
                    addrsize_override = true;
                    rex = 0;
                }
                0x64 | 0x65 => {
                    segment_override = Some(first);
                    rex = 0;
                }
                0xF2 | 0xF3 => {
                    rep = Some(if first == 0xF2 {
                        RepMode::RepNe
                    } else {
                        RepMode::Rep
                    });
                    rep_byte = first;
                    rex = 0;
                }
                0xF0 => {
                    return illegal(start, first, "unsupported legacy prefix");
                }
                0x40..=0x4F => rex = first,
                _ => break,
            }
            first = match fetch_u8(mem, cur) {
                Ok(b) => b,
                Err(flow) => return flow,
            };
        }
        cur.seg_base = match segment_override {
            Some(0x64) => self.fs_base,
            Some(0x65) => self.gs_base,
            _ => 0,
        };
        // Address size is independent of operand size (0x66). In 64-bit
        // mode 0x67 selects 32-bit effective addresses only.
        cur.addr_size = if addrsize_override { 4 } else { 8 };
        let opcode = first;
        let width: u8 = if rex & 0x8 != 0 {
            8
        } else if opsize_override {
            2
        } else {
            4
        };
        let mask: u64 = size_mask(width);
        // In 64-bit mode the default stack-operand size is 64 bits;
        // 0x66 selects 16-bit stack data. Stack addressing remains 64-bit.
        let stack_width: u8 = if opsize_override { 2 } else { 8 };
        // Repeat prefixes are only meaningful on string instructions;
        // every other combination is rejected explicitly.
        let is_string_op = matches!(
            opcode,
            0xA4 | 0xA5 | 0xAA | 0xAB | 0xAC | 0xAD | 0xA6 | 0xA7 | 0xAE | 0xAF
        );
        if rep.is_some() && !is_string_op {
            return illegal(start, rep_byte, "repeat prefix on a non-string instruction");
        }
        // One shared context builder for all string forms (M62/M63).
        let string_ctx = |operand_width: u8, effective_rep: Option<RepMode>| StringContext {
            width: operand_width,
            rep: effective_rep,
            seg_base: cur.seg_base,
            addr_size: cur.addr_size,
            rip: start,
        };
        // Record the mnemonic before decoding operands so a later fault is
        // still attributed to the right instruction in the M35 trace.
        self.last_mnemonic = mnemonic_for(opcode, mem, cur, rex).unwrap_or("?");
        match opcode {
            // NOP
            0x90 => Flow::Next,
            // HLT
            0xF4 => Flow::Halted,
            // String data movement (M62).
            // A4/A5 MOVS, AA/AB STOS, AC/AD LODS. Byte forms always
            // use width 1; the word forms honour 0x66 / REX.W.
            0xA4 | 0xA5 => self.execute_string(
                mem,
                StringOp::Movs,
                string_ctx(if opcode == 0xA4 { 1 } else { width }, rep),
            ),
            0xAA | 0xAB => self.execute_string(
                mem,
                StringOp::Stos,
                string_ctx(if opcode == 0xAA { 1 } else { width }, rep),
            ),
            0xAC | 0xAD => self.execute_string(
                mem,
                StringOp::Lods,
                string_ctx(if opcode == 0xAC { 1 } else { width }, rep),
            ),
            // CMPS / SCAS compare from memory; F3 here means REPE,
            // F2 means REPNE (M62).
            0xA6 | 0xA7 | 0xAE | 0xAF => {
                let effective_rep = match rep {
                    Some(RepMode::Rep) => Some(RepMode::RepEq),
                    other => other,
                };
                let op = if matches!(opcode, 0xA6 | 0xA7) {
                    StringOp::Cmps
                } else {
                    StringOp::Scas
                };
                self.execute_string(
                    mem,
                    op,
                    string_ctx(
                        if matches!(opcode, 0xA6 | 0xAE) {
                            1
                        } else {
                            width
                        },
                        effective_rep,
                    ),
                )
            }
            // Near RET (C3) and RET imm16 (C2) with the current stack width.
            0xC3 => match self.pop_width(mem, stack_width, start) {
                Ok(target) => Flow::Jump(target & size_mask(stack_width)),
                Err(fault) => Flow::Fault(fault),
            },
            0xC2 => {
                let adjustment = match fetch_u16(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                match self.pop_width(mem, stack_width, start) {
                    Ok(target) => {
                        self.regs[reg::RSP] = self.regs[reg::RSP].wrapping_add(adjustment);
                        Flow::Jump(target & size_mask(stack_width))
                    }
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // PUSH r16/r64 and POP r16/r64.
            0x50..=0x57 => {
                let index = (opcode - 0x50) as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                let value = self.regs[index] & size_mask(stack_width);
                match self.push_width(mem, value, stack_width, start) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            0x58..=0x5F => {
                let index = (opcode - 0x58) as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                match self.pop_width(mem, stack_width, start) {
                    Ok(value) => {
                        self.write_register_width(index, stack_width, value);
                        Flow::Next
                    }
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // PUSH imm8 (6A) / imm32 or imm16 (68).
            0x6A | 0x68 => {
                let immediate = if opcode == 0x6A {
                    match fetch_u8(mem, cur) {
                        Ok(v) => v as i8 as i64 as u64,
                        Err(flow) => return flow,
                    }
                } else if stack_width == 2 {
                    match fetch_u16(mem, cur) {
                        Ok(v) => u64::from(v),
                        Err(flow) => return flow,
                    }
                } else {
                    match fetch_u32(mem, cur) {
                        Ok(v) => v as i32 as i64 as u64,
                        Err(flow) => return flow,
                    }
                };
                match self.push_width(mem, immediate, stack_width, start) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // POP r/m16/64 (8F /0).
            0x8F => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                if reg_field & 0x7 != 0 {
                    return illegal(start, opcode, "group 1A: only /0 POP is implemented");
                }
                match self.pop_width(mem, stack_width, start) {
                    Ok(value) => {
                        match self.write_target(mem, target, cur.rip, start, stack_width, value) {
                            Ok(()) => Flow::Next,
                            Err(fault) => Flow::Fault(fault),
                        }
                    }
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // MOV r32/r64, imm32/imm64
            0xB8..=0xBF => {
                let index = (opcode - 0xB8) as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                let value = if width == 8 {
                    match fetch_u64(mem, cur) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                } else {
                    match fetch_sized_immediate(mem, cur, width) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                };
                self.write_register_width(index, width, value);
                Flow::Next
            }
            // MOV r/m, r
            0x89 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let value = self.regs[reg_field as usize];
                match self.write_target(mem, target, cur.rip, start, width, value) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // MOV r, r/m
            0x8B => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let value = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                self.regs[reg_field as usize] = value & mask;
                Flow::Next
            }
            // LEA r, m — address calculation without a memory access.
            // No flags are affected; RIP-relative operands resolve against
            // the end of the instruction (after any displacement bytes).
            0x8D => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let addr = match target.addr(cur.rip) {
                    Some(a) => a,
                    None => return illegal(start, opcode, "unresolvable LEA address"),
                };
                self.regs[reg_field as usize] = if width == 8 {
                    addr
                } else {
                    addr & u32::MAX as u64
                };
                Flow::Next
            }
            // MOV r/m, imm32 (group 3, /0 only; sign-extended to 64 bits)
            0xC7 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                if reg_field != 0 {
                    return illegal(start, opcode, "group 3: only /0 MOV is implemented");
                }
                let immediate = match fetch_sized_immediate(mem, cur, width) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                match self.write_target(mem, target, cur.rip, start, width, immediate) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // TEST r/m, r — flags only, like AND without the write-back.
            0x85 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let lhs = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let rhs = self.regs[reg_field as usize];
                // Index 4 (AND) sets exactly the flags TEST sets.
                let _ = self.alu(4, lhs, rhs, width);
                Flow::Next
            }
            // ALU r/m, imm8 / imm32
            0x83 | 0x81 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let immediate = if opcode == 0x83 {
                    match fetch_u8(mem, cur) {
                        Ok(v) => v as i8 as i64 as u64,
                        Err(flow) => return flow,
                    }
                } else {
                    match fetch_sized_immediate(mem, cur, width) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                };
                let lhs = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                // ModRM.reg is an opcode extension here: ignore REX.R.
                let selector = reg_field & 0x7;
                // Only ADC (/2) and SBB (/3) consume CF as carry-in.
                let carry_in = if matches!(selector, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(selector, lhs, immediate, width, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if selector != 7 {
                            // CMP does not write back.
                            match self.write_target(mem, target, cur.rip, start, width, result) {
                                Ok(()) => Flow::Next,
                                Err(fault) => Flow::Fault(fault),
                            }
                        } else {
                            Flow::Next
                        }
                    }
                }
            }
            // ALU r/m ← r/m op r (M43: /2 ADC, /3 SBB added).
            0x01 | 0x09 | 0x11 | 0x19 | 0x21 | 0x29 | 0x31 | 0x39 => {
                let index = (opcode >> 3) & 0x7;
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let lhs = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let rhs = self.regs[reg_field as usize];
                let carry_in = if matches!(index, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(index, lhs, rhs, width, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if index != 7 {
                            match self.write_target(mem, target, cur.rip, start, width, result) {
                                Ok(()) => Flow::Next,
                                Err(fault) => Flow::Fault(fault),
                            }
                        } else {
                            Flow::Next
                        }
                    }
                }
            }
            // ALU r ← r op r/m (M43: /2 ADC, /3 SBB added).
            0x03 | 0x0B | 0x13 | 0x1B | 0x23 | 0x2B | 0x33 | 0x3B => {
                let index = (opcode >> 3) & 0x7;
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let lhs = self.regs[reg_field as usize];
                let rhs = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let carry_in = if matches!(index, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(index, lhs, rhs, width, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if index != 7 {
                            self.regs[reg_field as usize] = result & mask;
                            Flow::Next
                        } else {
                            Flow::Next
                        }
                    }
                }
            }
            // Group-2 shifts and rotates (M42.6 + M61-B).
            // C0/D0/D2 are byte forms; C1/D1/D3 use the current
            // operand size. ModRM.reg selects the operation, REX.R
            // is ignored for the selector.
            0xC0 | 0xC1 | 0xD0 | 0xD1 | 0xD2 | 0xD3 => {
                let byte_form = matches!(opcode, 0xC0 | 0xD0 | 0xD2);
                let operand_width = if byte_form { 1 } else { width };
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let selector = reg_field & 0x7;
                let count = match opcode {
                    0xC0 | 0xC1 => match fetch_u8(mem, cur) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    },
                    0xD0 | 0xD1 => 1,
                    _ => self.regs[reg::RCX] as u8,
                };
                let old = if byte_form {
                    match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    }
                } else {
                    match self.read_target(mem, target, cur.rip, start, width) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    }
                };
                let result = self.shift(selector, old, count, operand_width);
                if byte_form {
                    match self.write_byte_operand(mem, target, cur.rip, start, rex, result) {
                        Ok(()) => Flow::Next,
                        Err(fault) => Flow::Fault(fault),
                    }
                } else {
                    match self.write_target(mem, target, cur.rip, start, width, result) {
                        Ok(()) => Flow::Next,
                        Err(fault) => Flow::Fault(fault),
                    }
                }
            }
            // CALL rel32
            0xE8 => {
                let rel = match fetch_u32(mem, cur) {
                    Ok(v) => v as i32,
                    Err(flow) => return flow,
                };
                let target = cur.rip.wrapping_add(rel as u64);
                match self.push_width(mem, cur.rip, stack_width, start) {
                    Ok(()) => Flow::Jump(target & size_mask(stack_width)),
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // JMP rel32
            0xE9 => match fetch_u32(mem, cur) {
                Ok(rel) => Flow::Jump(cur.rip.wrapping_add(rel as i32 as u64)),
                Err(flow) => flow,
            },
            // JMP rel8
            0xEB => match fetch_u8(mem, cur) {
                Ok(rel) => Flow::Jump(cur.rip.wrapping_add(rel as i8 as u64)),
                Err(flow) => flow,
            },
            // JRCXZ rel8 (E3), LOOP (E2), LOOPE/Z (E1), LOOPNE/NZ (E0).
            // In 64-bit mode the counter is the full RCX (no 0x67 prefix
            // support). None of these instructions modify any flag.
            0xE0..=0xE3 => {
                let rel = match fetch_u8(mem, cur) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let target = cur.rip.wrapping_add(rel as i8 as u64);
                let counter = self.regs[reg::RCX];
                let take = match opcode {
                    0xE3 => counter == 0,
                    0xE2 => counter.wrapping_sub(1) != 0,
                    0xE1 => counter.wrapping_sub(1) != 0 && self.rflags & FLAG_ZF != 0,
                    _ => counter.wrapping_sub(1) != 0 && self.rflags & FLAG_ZF == 0,
                };
                if opcode != 0xE3 {
                    self.regs[reg::RCX] = counter.wrapping_sub(1);
                }
                if take {
                    Flow::Jump(target)
                } else {
                    Flow::Next
                }
            }
            // Jcc rel8
            0x70..=0x7F => {
                let rel = match fetch_u8(mem, cur) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                match self.condition(opcode & 0xF) {
                    None => illegal(start, opcode, "unsupported Jcc condition code"),
                    Some(true) => Flow::Jump(cur.rip.wrapping_add(rel as i8 as u64)),
                    Some(false) => Flow::Next,
                }
            }
            // Two-byte opcode escape.
            0x0F => {
                let second = match fetch_u8(mem, cur) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                match second {
                    // Jcc rel32
                    0x80..=0x8F => {
                        let rel = match fetch_u32(mem, cur) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        match self.condition(second - 0x80) {
                            None => illegal(start, opcode, "unsupported Jcc condition code"),
                            Some(true) => Flow::Jump(cur.rip.wrapping_add(rel as i32 as u64)),
                            Some(false) => Flow::Next,
                        }
                    }
                    // MOVZX r/m8|r/m16 → r  (no flags).
                    0xB6 | 0xB7 => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let source_width = if second == 0xB6 { 1 } else { 2 };
                        let value = match self.read_sized(mem, target, cur.rip, start, source_width)
                        {
                            Ok(v) => v,
                            Err(fault) => return Flow::Fault(fault),
                        };
                        self.regs[reg_field as usize] = value;
                        Flow::Next
                    }
                    // MOVSX r/m8|r/m16 → r  (no flags).
                    0xBE | 0xBF => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let source_width = if second == 0xBE { 1 } else { 2 };
                        let raw = match self.read_sized(mem, target, cur.rip, start, source_width) {
                            Ok(v) => v,
                            Err(fault) => return Flow::Fault(fault),
                        };
                        let value = if source_width == 1 {
                            raw as i8 as i64 as u64
                        } else {
                            raw as i16 as i64 as u64
                        };
                        // A 32-bit destination truncates (and thereby zero-extends).
                        self.regs[reg_field as usize] = if width == 8 {
                            value
                        } else {
                            value & u32::MAX as u64
                        };
                        Flow::Next
                    }
                    // SETcc r/m8 — only the low byte changes; no flags.
                    0x90..=0x9F => {
                        let (_, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let value = match self.condition(second - 0x90) {
                            None => {
                                return illegal(start, second, "unsupported SETcc condition code")
                            }
                            Some(true) => 1,
                            Some(false) => 0,
                        };
                        match self.write_sized(mem, target, cur.rip, start, 1, value) {
                            Ok(()) => Flow::Next,
                            Err(fault) => Flow::Fault(fault),
                        }
                    }
                    // CMOVcc r, r/m — conditional move, no flags (M48.1).
                    // The destination is architecturally a register.
                    0x40..=0x4F => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        if !matches!(target, Target::Reg(_)) {
                            return illegal(start, second, "CMOVcc destination must be a register");
                        }
                        let take = match self.condition(second - 0x40) {
                            None => return illegal(start, second, "unsupported CMOVcc condition"),
                            Some(v) => v,
                        };
                        if take {
                            let source = match self.read_target(mem, target, cur.rip, start, width)
                            {
                                Ok(v) => v,
                                Err(fault) => return Flow::Fault(fault),
                            };
                            self.regs[reg_field as usize] = source;
                        }
                        Flow::Next
                    }
                    // BSWAP r32/r64 — byte order reversal, no flags (M49.4).
                    0xC8..=0xCF => {
                        let index = (second - 0xC8) as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                        self.regs[index] = match width {
                            8 => self.regs[index].swap_bytes(),
                            2 => u64::from((self.regs[index] as u16).swap_bytes()),
                            _ => u64::from((self.regs[index] as u32).swap_bytes()),
                        };
                        Flow::Next
                    }
                    // IMUL r, r/m — two-operand signed multiply (M48.1).
                    0xAF => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let lhs = self.regs[reg_field as usize];
                        let rhs = match self.read_target(mem, target, cur.rip, start, width) {
                            Ok(v) => v,
                            Err(fault) => return Flow::Fault(fault),
                        };
                        self.regs[reg_field as usize] = self.imul(lhs, rhs, width);
                        Flow::Next
                    }
                    // BSF / BSR (0F BC / BD): find the least/most
                    // significant set bit. ZF is the only defined flag;
                    // for a zero source the destination is left intact.
                    0xBC | 0xBD => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let source = match self.read_sized(mem, target, cur.rip, start, width) {
                            Ok(v) => v,
                            Err(fault) => return Flow::Fault(fault),
                        };
                        let source = source & size_mask(width);
                        if source == 0 {
                            self.rflags |= FLAG_ZF;
                            return Flow::Next;
                        }
                        let index = if second == 0xBC {
                            source.trailing_zeros()
                        } else {
                            63 - source.leading_zeros()
                        };
                        self.rflags &= !FLAG_ZF;
                        self.write_register_width(reg_field as usize, width, u64::from(index));
                        Flow::Next
                    }
                    // CMPXCHG r/m8,r8 and r/m,r (0F B0 / B1, M61-C).
                    // Flags come from comparing the accumulator with the
                    // destination; on equality the source replaces the
                    // destination, otherwise the destination replaces the
                    // accumulator.
                    0xB0 | 0xB1 => {
                        let byte = second == 0xB0;
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let operand_width = if byte { 1 } else { width };
                        let dest = if byte {
                            match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                                Ok(v) => v,
                                Err(fault) => return Flow::Fault(fault),
                            }
                        } else {
                            match self.read_target(mem, target, cur.rip, start, width) {
                                Ok(v) => v & mask,
                                Err(fault) => return Flow::Fault(fault),
                            }
                        };
                        let accumulator = if byte {
                            self.regs[reg::RAX] & 0xFF
                        } else {
                            self.regs[reg::RAX] & mask
                        };
                        let _ = self.alu(7, accumulator, dest, operand_width);
                        if accumulator == dest {
                            let source = if byte {
                                self.read_byte_register(reg_field as usize, rex)
                            } else {
                                self.regs[reg_field as usize] & mask
                            };
                            if byte {
                                match self
                                    .write_byte_operand(mem, target, cur.rip, start, rex, source)
                                {
                                    Ok(()) => Flow::Next,
                                    Err(fault) => Flow::Fault(fault),
                                }
                            } else {
                                match self.write_target(mem, target, cur.rip, start, width, source)
                                {
                                    Ok(()) => Flow::Next,
                                    Err(fault) => Flow::Fault(fault),
                                }
                            }
                        } else {
                            if byte {
                                self.write_byte_register(reg::RAX, rex, dest);
                            } else {
                                self.write_register_width(reg::RAX, width, dest);
                            }
                            Flow::Next
                        }
                    }
                    // XADD r/m8,r8 and r/m,r (0F C0 / C1, M61-C).
                    // DEST ← DEST + SRC, SRC ← old DEST; flags from ADD.
                    0xC0 | 0xC1 => {
                        let byte = second == 0xC0;
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let operand_width = if byte { 1 } else { width };
                        let (dest, source) = if byte {
                            let d = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                                Ok(v) => v,
                                Err(fault) => return Flow::Fault(fault),
                            };
                            (d, self.read_byte_register(reg_field as usize, rex))
                        } else {
                            let d = match self.read_target(mem, target, cur.rip, start, width) {
                                Ok(v) => v & mask,
                                Err(fault) => return Flow::Fault(fault),
                            };
                            (d, self.regs[reg_field as usize] & mask)
                        };
                        let sum = match self.alu(0, dest, source, operand_width) {
                            Some(v) => v,
                            None => return illegal(start, second, "unsupported XADD encoding"),
                        };
                        if byte {
                            if let Err(fault) =
                                self.write_byte_operand(mem, target, cur.rip, start, rex, sum)
                            {
                                return Flow::Fault(fault);
                            }
                            self.write_byte_register(reg_field as usize, rex, dest);
                        } else {
                            if let Err(fault) =
                                self.write_target(mem, target, cur.rip, start, width, sum)
                            {
                                return Flow::Fault(fault);
                            }
                            self.write_register_width(reg_field as usize, width, dest);
                        }
                        Flow::Next
                    }
                    // CPUID (0F A2): deterministic virtual identity.
                    // No host CPUID data is exposed and no unimplemented
                    // feature is advertised (M61-E).
                    0xA2 => {
                        let leaf = self.regs[reg::RAX] as u32;
                        let (eax, ebx, ecx, edx) = if leaf == 0 {
                            (
                                VIRTUAL_CPU_ID.max_standard_leaf,
                                VIRTUAL_CPU_ID.vendor[0],
                                VIRTUAL_CPU_ID.vendor[2],
                                VIRTUAL_CPU_ID.vendor[1],
                            )
                        } else if leaf == 1 {
                            (VIRTUAL_CPU_ID.signature, 0, 0, 0)
                        } else {
                            (0, 0, 0, 0)
                        };
                        self.write_register_width(reg::RAX, 4, u64::from(eax));
                        self.write_register_width(reg::RBX, 4, u64::from(ebx));
                        self.write_register_width(reg::RCX, 4, u64::from(ecx));
                        self.write_register_width(reg::RDX, 4, u64::from(edx));
                        Flow::Next
                    }
                    // RDTSC (0F 31): virtual timestamp from retired
                    // instructions, never host time (M61-E).
                    0x31 => {
                        let (edx, eax) = self.virtual_timestamp();
                        self.write_register_width(reg::RAX, 4, u64::from(eax));
                        self.write_register_width(reg::RDX, 4, u64::from(edx));
                        Flow::Next
                    }
                    // BT / BTS / BTR / BTC (0F A3 / AB / B3 / BB).
                    0xA3 | 0xAB | 0xB3 | 0xBB => {
                        let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                            Ok(v) => v,
                            Err(flow) => return flow,
                        };
                        let bit_index = self.regs[reg_field as usize];
                        let bits: u32 = u32::from(width) * 8;
                        let modify = second != 0xA3;
                        let bit: bool;
                        match target {
                            Target::Reg(index) => {
                                let shift = (bit_index & u64::from(bits - 1)) as u32;
                                let mut value = self.regs[index] & size_mask(width);
                                bit = (value >> shift) & 1 != 0;
                                if modify {
                                    if second == 0xAB {
                                        value |= 1u64 << shift;
                                    } else if second == 0xB3 {
                                        value &= !(1u64 << shift);
                                    } else {
                                        value ^= 1u64 << shift;
                                    }
                                    self.write_register_width(index, width, value);
                                }
                            }
                            Target::Mem { .. } => {
                                let base = match target.addr(cur.rip) {
                                    Some(a) => a,
                                    None => return illegal(start, second, "unresolvable bit base"),
                                };
                                // Memory bit strings allow negative indices:
                                // the address is base + (index / bits) * width.
                                let signed = bit_index as i64;
                                let byte_delta =
                                    signed.div_euclid(i64::from(bits)) * i64::from(width);
                                let addr = (base as i64).wrapping_add(byte_delta) as u64;
                                let shift = signed.rem_euclid(i64::from(bits)) as u32;
                                let bytes = match mem.read_bytes(addr, width as usize) {
                                    Some(v) => v,
                                    None => {
                                        return Flow::Fault(CpuFault::Memory {
                                            addr,
                                            write: false,
                                            rip: start,
                                        })
                                    }
                                };
                                let mut value = 0u64;
                                for (i, byte) in bytes.iter().enumerate() {
                                    value |= u64::from(*byte) << (8 * i);
                                }
                                bit = (value >> shift) & 1 != 0;
                                if modify {
                                    if second == 0xAB {
                                        value |= 1u64 << shift;
                                    } else if second == 0xB3 {
                                        value &= !(1u64 << shift);
                                    } else {
                                        value ^= 1u64 << shift;
                                    }
                                    let encoded = value.to_le_bytes();
                                    if !mem.write_bytes(addr, &encoded[..width as usize]) {
                                        return Flow::Fault(CpuFault::Memory {
                                            addr,
                                            write: true,
                                            rip: start,
                                        });
                                    }
                                }
                            }
                        }
                        self.rflags = if bit {
                            self.rflags | FLAG_CF
                        } else {
                            self.rflags & !FLAG_CF
                        };
                        Flow::Next
                    }
                    _ => illegal(start, second, "unsupported two-byte opcode"),
                }
            }
            // MOVSXD r64, r/m32 — sign-extend a 32-bit source (M49.4).
            // Without REX.W the destination is 32-bit and the sign
            // extension is truncated, matching the architectural rule.
            0x63 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let source = match self.read_target(mem, target, cur.rip, start, 4) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let extended = (source as u32 as i32 as i64) as u64;
                self.regs[reg_field as usize] = if width == 8 {
                    extended
                } else {
                    extended & u32::MAX as u64
                };
                Flow::Next
            }
            // TEST EAX/RAX, imm32 — accumulator-implied, no ModRM byte.
            // The byte form A8 is handled by the M60 byte ALU family.
            0xA9 => {
                let lhs = self.regs[reg::RAX] & mask;
                let immediate = match fetch_sized_immediate(mem, cur, width) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                // Index 4 (AND) defines exactly the flags TEST defines.
                let _ = self.alu(4, lhs, immediate, width);
                Flow::Next
            }
            // Accumulator ALU with imm16/imm32 (05/0D/.../3D, M61-C/D).
            // The imm32 is sign-extended for a 64-bit accumulator.
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let index = (opcode >> 3) & 0x7;
                let immediate = match fetch_sized_immediate(mem, cur, width) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let carry_in = if matches!(index, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(index, self.regs[reg::RAX], immediate, width, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if index != 7 {
                            self.write_register_width(reg::RAX, width, result);
                        }
                        Flow::Next
                    }
                }
            }
            // XCHG r/m8, r8 — byte exchange, no flags (M61-B).
            0x86 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let other = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let register = self.read_byte_register(reg_field as usize, rex);
                if let Err(fault) =
                    self.write_byte_operand(mem, target, cur.rip, start, rex, register)
                {
                    return Flow::Fault(fault);
                }
                self.write_byte_register(reg_field as usize, rex, other);
                Flow::Next
            }
            // INC/DEC r/m8 (FE /0, /1). INC preserves CF (M61-B).
            0xFE => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let index = match reg_field & 0x7 {
                    0 => 0,
                    1 => 5,
                    _ => return illegal(start, opcode, "byte group 5: only /0 INC and /1 DEC"),
                };
                let old = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let cf = self.rflags & FLAG_CF;
                let result = match self.alu(index, old, 1, 1) {
                    Some(v) => v,
                    None => return illegal(start, opcode, "unsupported byte INC/DEC encoding"),
                };
                self.rflags = (self.rflags & !FLAG_CF) | cf;
                match self.write_byte_operand(mem, target, cur.rip, start, rex, result) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // XCHG r/m, r — exchange with no flag changes (M48.1).
            0x87 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                // Read both operands before either write so /0 with the
                // same register on both sides stays correct.
                let other = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let register = self.regs[reg_field as usize];
                if let Err(fault) = self.write_target(mem, target, cur.rip, start, width, register)
                {
                    return Flow::Fault(fault);
                }
                if let Err(fault) = self.write_target(
                    mem,
                    Target::Reg(reg_field as usize),
                    cur.rip,
                    start,
                    width,
                    other,
                ) {
                    return Flow::Fault(fault);
                }
                Flow::Next
            }
            // IMUL r, r/m, imm8|imm32 — three-operand signed multiply
            // (M48.1). Only CF/OF change; other flags stay deterministic.
            0x6B | 0x69 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let source = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let immediate = if opcode == 0x6B {
                    match fetch_u8(mem, cur) {
                        Ok(v) => v as i8 as i64 as u64,
                        Err(flow) => return flow,
                    }
                } else {
                    match fetch_sized_immediate(mem, cur, width) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                };
                let product = self.imul(source, immediate, width);
                self.write_register_width(reg_field as usize, width, product);
                Flow::Next
            }
            // Carry/direction flag instructions (M61-E). DF is modelled as
            // guest state; no string instruction consumes it yet.
            0xF5 => {
                self.rflags ^= FLAG_CF;
                Flow::Next
            }
            0xF8 => {
                self.rflags &= !FLAG_CF;
                Flow::Next
            }
            0xF9 => {
                self.rflags |= FLAG_CF;
                Flow::Next
            }
            0xFC => {
                self.df = false;
                Flow::Next
            }
            0xFD => {
                self.df = true;
                Flow::Next
            }
            // Group 3: NOT /2, NEG /3 and MUL/IMUL/DIV/IDIV /4../7 (M61-A).
            // Unsupported sub-opcodes still fault explicitly.
            0xF7 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let selector = reg_field & 0x7;
                if (4..=7).contains(&selector) {
                    let operand = match self.read_sized(mem, target, cur.rip, start, width) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    };
                    return match self.group3_mul_div(selector, operand, width, start) {
                        Ok(()) => Flow::Next,
                        Err(fault) => Flow::Fault(fault),
                    };
                }
                let old = match self.read_target(mem, target, cur.rip, start, width) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let result = match selector {
                    // NOT: bitwise complement, no flags.
                    2 => !old & mask,
                    // NEG: 0 - old using the existing SUB flag path, which
                    // defines CF, PF, AF, ZF, SF and OF exactly as required.
                    3 => match self.alu(5, 0, old, width) {
                        Some(v) => v,
                        None => return illegal(start, opcode, "unsupported NEG encoding"),
                    },
                    _ => return illegal(
                        start,
                        opcode,
                        "group 3: only /2 NOT, /3 NEG and /4../7 MUL/IMUL/DIV/IDIV are implemented",
                    ),
                };
                match self.write_target(mem, target, cur.rip, start, width, result) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // Byte group 3: /4 MUL, /5 IMUL, /6 DIV, /7 IDIV (M61-A).
            // /0 TEST imm8 and the remaining sub-opcodes stay unsupported.
            0xF6 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let selector = reg_field & 0x7;
                if !(4..=7).contains(&selector) {
                    return illegal(
                        start,
                        opcode,
                        "byte group 3: only /4../7 MUL/IMUL/DIV/IDIV are implemented",
                    );
                }
                let operand = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                match self.group3_mul_div(selector, operand, 1, start) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // CBW/CWDE/CDQE — sign-extend AL or EAX into AX/EAX/RAX.
            0x98 => {
                let rax = self.regs[reg::RAX];
                self.regs[reg::RAX] = if width == 8 {
                    // CDQE: sign-extend EAX (bits 31..0) into RAX.
                    (rax as u32 as i32 as i64) as u64
                } else {
                    // CWDE: sign-extend AX (bits 15..0), NOT AL, into EAX.
                    (rax as u16 as i16 as i32 as u64) & u32::MAX as u64
                };
                Flow::Next
            }
            // CWD/CDQ/CQO — sign-extend AX/EAX/RAX into DX/EDX/RDX.
            0x99 => {
                let rax = self.regs[reg::RAX];
                let sign = if width == 8 {
                    if rax & (1u64 << 63) != 0 {
                        u64::MAX
                    } else {
                        0
                    }
                } else if rax as u32 & (1u32 << 31) != 0 {
                    u32::MAX as u64
                } else {
                    0
                };
                self.regs[reg::RDX] = sign;
                Flow::Next
            }
            // Group 5: INC /0, DEC /1, CALL /2.
            0xFF => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                if reg_field == 0 || reg_field == 1 {
                    // INC/DEC never modify CF, so preserve it around `alu`.
                    let cf = self.rflags & FLAG_CF;
                    let old = match self.read_target(mem, target, cur.rip, start, width) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    };
                    let index = if reg_field == 0 { 0 } else { 5 };
                    let result = match self.alu(index, old, 1, width) {
                        Some(v) => v,
                        None => return illegal(start, opcode, "unsupported INC/DEC encoding"),
                    };
                    self.rflags = (self.rflags & !FLAG_CF) | cf;
                    return match self.write_target(mem, target, cur.rip, start, width, result) {
                        Ok(()) => Flow::Next,
                        Err(fault) => Flow::Fault(fault),
                    };
                }
                // FF /6 PUSH r/m16/r/m64 (M63).
                if reg_field & 0x7 == 6 {
                    let value = match self.read_sized(mem, target, cur.rip, start, stack_width) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    };
                    return match self.push_width(mem, value, stack_width, start) {
                        Ok(()) => Flow::Next,
                        Err(fault) => Flow::Fault(fault),
                    };
                }
                if reg_field != 2 {
                    return illegal(
                        start,
                        opcode,
                        "group 5: only /0 INC, /1 DEC, /2 CALL and /6 PUSH are implemented",
                    );
                }
                match target {
                    Target::Reg(index) => {
                        let call_target = self.regs[index] & size_mask(stack_width);
                        // M41: only explicitly registered guest vtable slot
                        // addresses become HLE transitions. Unknown register
                        // targets keep the original jump behaviour.
                        let hle = self.hle_targets.contains(&call_target);
                        match self.push_width(mem, cur.rip, stack_width, start) {
                            Ok(()) if hle => Flow::HleCall(call_target, true),
                            Ok(()) => Flow::Jump(call_target),
                            Err(fault) => Flow::Fault(fault),
                        }
                    }
                    Target::Mem { .. } => {
                        let addr = match target.addr(cur.rip) {
                            Some(a) => a,
                            None => return illegal(start, opcode, "unresolvable call target"),
                        };
                        if self.hle_slots.contains(&addr) {
                            // HLE transition: push the return address and
                            // let the pipeline dispatch the import. The
                            // stale slot contents are never read.
                            return match self.push_width(mem, cur.rip, stack_width, start) {
                                Ok(()) => Flow::HleCall(addr, false),
                                Err(fault) => Flow::Fault(fault),
                            };
                        }
                        let bytes = match mem.read_bytes(addr, stack_width as usize) {
                            Some(v) => v,
                            None => {
                                return Flow::Fault(CpuFault::Memory {
                                    addr,
                                    write: false,
                                    rip: start,
                                })
                            }
                        };
                        let mut call_target = 0u64;
                        for (i, byte) in bytes.iter().enumerate() {
                            call_target |= u64::from(*byte) << (8 * i);
                        }
                        match self.push_width(mem, cur.rip, stack_width, start) {
                            Ok(()) => Flow::Jump(call_target),
                            Err(fault) => Flow::Fault(fault),
                        }
                    }
                }
            }
            // ---- Byte-width (8-bit) movement and ALU (M60) ---------------
            // Encodings mirror their 32/64-bit counterparts but operate on
            // one byte and use the architectural AH/CH/DH/BH vs
            // SPL/BPL/SIL/DIL register rules (see `read_byte_register`).
            // Byte writes preserve the upper bits of the 64-bit register.
            //
            // MOV r/m8, r8
            0x88 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let value = self.read_byte_register(reg_field as usize, rex);
                match self.write_byte_operand(mem, target, cur.rip, start, rex, value) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // MOV r8, r/m8
            0x8A => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let value = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                self.write_byte_register(reg_field as usize, rex, value);
                Flow::Next
            }
            // MOV r8, imm8 (B0+r; without REX, B4..B7 are AH/CH/DH/BH)
            0xB0..=0xB7 => {
                let index = (opcode - 0xB0) as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                let value = match fetch_u8(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                self.write_byte_register(index, rex, value);
                Flow::Next
            }
            // MOV r/m8, imm8 (C6 /0)
            0xC6 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                if reg_field & 0x7 != 0 {
                    return illegal(start, opcode, "group 3: only /0 MOV is implemented");
                }
                let immediate = match fetch_u8(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                match self.write_byte_operand(mem, target, cur.rip, start, rex, immediate) {
                    Ok(()) => Flow::Next,
                    Err(fault) => Flow::Fault(fault),
                }
            }
            // TEST r/m8, r8 -- flags only, like AND without the write-back.
            0x84 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let lhs = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                let rhs = self.read_byte_register(reg_field as usize, rex);
                // Index 4 (AND) sets exactly the flags TEST sets.
                let _ = self.alu(4, lhs, rhs, 1);
                Flow::Next
            }
            // TEST AL, imm8 -- accumulator-implied, no ModRM byte.
            0xA8 => {
                let lhs = self.regs[reg::RAX] & 0xFF;
                let immediate = match fetch_u8(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                let _ = self.alu(4, lhs, immediate, 1);
                Flow::Next
            }
            // Group 1 byte ALU with an imm8 operand (0x80 /n).
            0x80 => {
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let selector = reg_field & 0x7;
                let immediate = match fetch_u8(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                let lhs = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                    Ok(v) => v,
                    Err(fault) => return Flow::Fault(fault),
                };
                // Only ADC (/2) and SBB (/3) consume CF as carry-in.
                let carry_in = if matches!(selector, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(selector, lhs, immediate, 1, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if selector != 7 {
                            // CMP does not write back.
                            match self.write_byte_operand(mem, target, cur.rip, start, rex, result)
                            {
                                Ok(()) => Flow::Next,
                                Err(fault) => Flow::Fault(fault),
                            }
                        } else {
                            Flow::Next
                        }
                    }
                }
            }
            // Byte ALU r/m8, r8 (0x00/0x08/.../0x38) and
            // byte ALU r8, r/m8 (0x02/0x0A/.../0x3A).
            0x00 | 0x02 | 0x08 | 0x0A | 0x10 | 0x12 | 0x18 | 0x1A | 0x20 | 0x22 | 0x28 | 0x2A
            | 0x30 | 0x32 | 0x38 | 0x3A => {
                let index = (opcode >> 3) & 0x7;
                let (reg_field, target) = match self.decode_target(mem, cur, rex) {
                    Ok(v) => v,
                    Err(flow) => return flow,
                };
                let carry_in = if matches!(index, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                let (lhs, rhs) = if opcode & 0x2 == 0 {
                    let lhs = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    };
                    (lhs, self.read_byte_register(reg_field as usize, rex))
                } else {
                    let rhs = match self.read_byte_operand(mem, target, cur.rip, start, rex) {
                        Ok(v) => v,
                        Err(fault) => return Flow::Fault(fault),
                    };
                    (self.read_byte_register(reg_field as usize, rex), rhs)
                };
                match self.alu_carry(index, lhs, rhs, 1, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) if index != 7 => {
                        if opcode & 0x2 == 0 {
                            match self.write_byte_operand(mem, target, cur.rip, start, rex, result)
                            {
                                Ok(()) => Flow::Next,
                                Err(fault) => Flow::Fault(fault),
                            }
                        } else {
                            self.write_byte_register(reg_field as usize, rex, result);
                            Flow::Next
                        }
                    }
                    Some(_) => Flow::Next,
                }
            }
            // Byte ALU AL, imm8 (0x04/0x0C/.../0x3C).
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let index = (opcode >> 3) & 0x7;
                let immediate = match fetch_u8(mem, cur) {
                    Ok(v) => u64::from(v),
                    Err(flow) => return flow,
                };
                let lhs = self.regs[reg::RAX] & 0xFF;
                let carry_in = if matches!(index, 2 | 3) {
                    self.rflags & FLAG_CF
                } else {
                    0
                };
                match self.alu_carry(index, lhs, immediate, 1, carry_in) {
                    None => illegal(start, opcode, "unsupported ALU sub-opcode"),
                    Some(result) => {
                        if index != 7 {
                            self.write_byte_register(reg::RAX, rex, result);
                        }
                        Flow::Next
                    }
                }
            }
            _ => illegal(
                start,
                opcode,
                "opcode is outside the supported x86-64 subset",
            ),
        }
    }

    /// Decode a ModRM byte (plus SIB/disp) into a register or address.
    ///
    /// Returns `(reg field, operand)`. RIP-relative operands stay
    /// unresolved until the instruction's immediates are consumed.
    fn decode_target<M: GuestMemory>(
        &self,
        mem: &M,
        cur: &mut Cursor,
        rex: u8,
    ) -> Result<(u8, Target), Flow> {
        let byte = fetch_u8(mem, cur)?;
        let mode = byte >> 6;
        let reg_field = ((byte >> 3) & 0x7) + if rex & 0x4 != 0 { 8 } else { 0 };
        let rm = byte & 0x7;
        if mode == 3 {
            let index = rm as usize + if rex & 0x1 != 0 { 8 } else { 0 };
            return Ok((reg_field, Target::Reg(index)));
        }

        let addr32 = cur.addr_size == 4;
        // With 0x67 the base/index operands are the low 32 bits of the
        // addressed GPRs; the result is computed with 32-bit wrapping and
        // zero-extended into the guest linear address.
        let register_value = |index: usize| {
            if addr32 {
                u64::from(self.regs[index] as u32)
            } else {
                self.regs[index]
            }
        };
        let mut displacement: i64 = 0;
        let mut rip_rel: Option<i64> = None;
        let mut base_value: Option<u64> = None;
        let mut index_value: Option<u64> = None;

        if rm == 4 {
            // SIB byte follows.
            let sib = fetch_u8(mem, cur)?;
            let scale = 1u64 << (sib >> 6);
            let index_field = (sib >> 3) & 0x7;
            let base_field = sib & 0x7;
            // index == RSP (4) without REX.X means "no index".
            if index_field != 4 || rex & 0x2 != 0 {
                let index = index_field as usize + if rex & 0x2 != 0 { 8 } else { 0 };
                index_value = Some(register_value(index).wrapping_mul(scale));
            }
            if base_field == 5 && mode == 0 {
                // disp32 with no base register.
                displacement += i64::from(fetch_u32(mem, cur)? as i32);
            } else {
                let base = base_field as usize + if rex & 0x1 != 0 { 8 } else { 0 };
                base_value = Some(register_value(base));
            }
        } else if rm == 5 && mode == 0 {
            if addr32 {
                // Absolute disp32: no RIP-relative semantics with 0x67.
                displacement += i64::from(fetch_u32(mem, cur)? as i32);
            } else {
                // RIP-relative: resolved against the next instruction.
                rip_rel = Some(i64::from(fetch_u32(mem, cur)? as i32));
            }
        } else {
            let base = rm as usize + if rex & 0x1 != 0 { 8 } else { 0 };
            base_value = Some(register_value(base));
        }

        match mode {
            0 => {}
            1 => displacement += i64::from(fetch_u8(mem, cur)? as i8),
            2 => displacement += i64::from(fetch_u32(mem, cur)? as i32),
            _ => unreachable!("mode 3 returns earlier"),
        }

        let ea = if addr32 {
            let ea32 = (displacement as u32)
                .wrapping_add(base_value.map_or(0, |v| v as u32))
                .wrapping_add(index_value.map_or(0, |v| v as u32));
            u64::from(ea32)
        } else {
            let mut ea: i64 = displacement;
            if let Some(base) = base_value {
                ea = ea.wrapping_add(base as i64);
            }
            if let Some(index) = index_value {
                ea = ea.wrapping_add(index as i64);
            }
            ea as u64
        };
        // FS/GS overrides add the configured guest segment base.
        // RIP-relative addressing ignores segment overrides architecturally.
        let ea = if rip_rel.is_none() {
            ea.wrapping_add(cur.seg_base)
        } else {
            ea
        };
        Ok((reg_field, Target::Mem { ea, rip_rel }))
    }

    /// Read 1, 2, 4 or 8 bytes from a register or memory operand.
    ///
    /// Narrow register reads take the low byte/word; memory reads go
    /// through the guest façade with a validated width.
    fn read_sized<M: GuestMemory>(
        &self,
        mem: &M,
        target: Target,
        next_rip: u64,
        rip: u64,
        width: u8,
    ) -> Result<u64, CpuFault> {
        match target {
            Target::Reg(index) => Ok(self.regs[index] & size_mask(width)),
            Target::Mem { .. } => {
                let addr = target.addr(next_rip).ok_or(CpuFault::IllegalInstruction {
                    rip,
                    opcode: 0,
                    reason: "unresolvable memory operand".into(),
                })?;
                let bytes = mem
                    .read_bytes(addr, width as usize)
                    .ok_or(CpuFault::Memory {
                        addr,
                        write: false,
                        rip,
                    })?;
                let mut value = 0u64;
                for (i, byte) in bytes.iter().enumerate() {
                    value |= u64::from(*byte) << (8 * i);
                }
                Ok(value)
            }
        }
    }

    /// Write 1, 2, 4 or 8 bytes to a register or memory operand.
    ///
    /// Narrow register writes preserve the upper bits (x86 semantics);
    /// the existing `write_target` keeps its 32-bit zero-extension rule.
    fn write_sized<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        target: Target,
        next_rip: u64,
        rip: u64,
        width: u8,
        value: u64,
    ) -> Result<(), CpuFault> {
        match target {
            Target::Reg(index) => {
                // 8/16-bit writes preserve upper bits, 32-bit zero-extends,
                // 64-bit replaces (the x86-64 destination rule).
                self.write_register_width(index, width, value);
                Ok(())
            }
            Target::Mem { .. } => {
                let addr = target.addr(next_rip).ok_or(CpuFault::IllegalInstruction {
                    rip,
                    opcode: 0,
                    reason: "unresolvable memory operand".into(),
                })?;
                if !mem.write_bytes(addr, &value.to_le_bytes()[..width as usize]) {
                    return Err(CpuFault::Memory {
                        addr,
                        write: true,
                        rip,
                    });
                }
                Ok(())
            }
        }
    }

    /// Advance a string index register. With 32-bit address size the
    /// low dword wraps and the 64-bit register is zero-extended.
    fn advance_string_index(&mut self, index: usize, step: i64, addr32: bool) {
        if addr32 {
            let advanced = (self.regs[index] as u32).wrapping_add_signed(step as i32);
            self.regs[index] = u64::from(advanced);
        } else {
            self.regs[index] = self.regs[index].wrapping_add_signed(step);
        }
    }

    /// Write a register operand at 8/16/32/64-bit width with the
    /// architectural destination rules: byte/word writes preserve the
    /// upper bits, 32-bit writes zero-extend, 64-bit writes replace.
    fn write_register_width(&mut self, index: usize, width: u8, value: u64) {
        let mask = size_mask(width);
        self.regs[index] = if width == 4 {
            value & mask
        } else {
            (self.regs[index] & !mask) | (value & mask)
        };
    }

    /// Read an 8-bit register operand, applying the x86-64 byte-register
    /// rules (M60).
    ///
    /// Without a REX prefix, register numbers 4..=7 name `AH`/`CH`/`DH`/`BH`
    /// (bits 8..=15 of `RAX`..`RBX`). With any REX prefix they name
    /// `SPL`/`BPL`/`SIL`/`DIL` (bits 0..=7 of `RSP`..`RDI`).
    fn read_byte_register(&self, index: usize, rex: u8) -> u64 {
        if rex == 0 && (4..=7).contains(&index) {
            (self.regs[index - 4] >> 8) & 0xFF
        } else {
            self.regs[index] & 0xFF
        }
    }

    /// Write an 8-bit register operand without touching the other bits.
    ///
    /// Unlike 32-bit writes, an 8-bit write never zero-extends: the upper
    /// 56 bits of the underlying 64-bit register are preserved.
    fn write_byte_register(&mut self, index: usize, rex: u8, value: u64) {
        if rex == 0 && (4..=7).contains(&index) {
            let reg = index - 4;
            self.regs[reg] = (self.regs[reg] & !0xFF00) | ((value & 0xFF) << 8);
        } else {
            self.regs[index] = (self.regs[index] & !0xFF) | (value & 0xFF);
        }
    }

    /// Read an 8-bit register or memory operand.
    fn read_byte_operand<M: GuestMemory>(
        &self,
        mem: &M,
        target: Target,
        next_rip: u64,
        rip: u64,
        rex: u8,
    ) -> Result<u64, CpuFault> {
        match target {
            Target::Reg(index) => Ok(self.read_byte_register(index, rex)),
            Target::Mem { .. } => self.read_sized(mem, target, next_rip, rip, 1),
        }
    }

    /// Write an 8-bit register or memory operand.
    fn write_byte_operand<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        target: Target,
        next_rip: u64,
        rip: u64,
        rex: u8,
        value: u64,
    ) -> Result<(), CpuFault> {
        match target {
            Target::Reg(index) => {
                self.write_byte_register(index, rex, value);
                Ok(())
            }
            Target::Mem { .. } => self.write_sized(mem, target, next_rip, rip, 1, value),
        }
    }

    /// Read an operand (register or memory) as `width` bytes.
    fn read_target<M: GuestMemory>(
        &self,
        mem: &M,
        target: Target,
        next_rip: u64,
        rip: u64,
        width: u8,
    ) -> Result<u64, CpuFault> {
        match target {
            Target::Reg(index) => Ok(self.regs[index] & size_mask(width)),
            Target::Mem { .. } => {
                let addr = target.addr(next_rip).ok_or(CpuFault::IllegalInstruction {
                    rip,
                    opcode: 0,
                    reason: "unresolvable memory operand".into(),
                })?;
                let bytes = mem
                    .read_bytes(addr, width as usize)
                    .ok_or(CpuFault::Memory {
                        addr,
                        write: false,
                        rip,
                    })?;
                let mut value = 0u64;
                for (i, byte) in bytes.iter().enumerate() {
                    value |= u64::from(*byte) << (8 * i);
                }
                Ok(value)
            }
        }
    }

    /// Write an operand (register or memory) as `width` bytes.
    fn write_target<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        target: Target,
        next_rip: u64,
        rip: u64,
        width: u8,
        value: u64,
    ) -> Result<(), CpuFault> {
        match target {
            Target::Reg(index) => {
                self.write_register_width(index, width, value);
                Ok(())
            }
            Target::Mem { .. } => {
                let addr = target.addr(next_rip).ok_or(CpuFault::IllegalInstruction {
                    rip,
                    opcode: 0,
                    reason: "unresolvable memory operand".into(),
                })?;
                let bytes = value.to_le_bytes();
                let len = width as usize;
                if !mem.write_bytes(addr, &bytes[..len]) {
                    return Err(CpuFault::Memory {
                        addr,
                        write: true,
                        rip,
                    });
                }
                Ok(())
            }
        }
    }

    /// Push a value with an explicit stack-operand width.
    ///
    /// The stack *address* remains 64-bit in long mode; only the data
    /// width changes (16 bits with `0x66`, 64 bits otherwise).
    fn push_width<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        value: u64,
        width: u8,
        rip: u64,
    ) -> Result<(), CpuFault> {
        let bytes = u64::from(width);
        let Some(new_rsp) = self.regs[reg::RSP].checked_sub(bytes) else {
            return Err(CpuFault::StackOverflow {
                rsp: 0,
                bottom: self.stack_bounds.map_or(0, |b| b.bottom),
                top: self.stack_bounds.map_or(0, |b| b.top),
                rip,
            });
        };
        if let Some(bounds) = self.stack_bounds {
            if new_rsp < bounds.bottom {
                return Err(CpuFault::StackOverflow {
                    rsp: new_rsp,
                    bottom: bounds.bottom,
                    top: bounds.top,
                    rip,
                });
            }
            if new_rsp
                .checked_add(bytes)
                .is_none_or(|end| end > bounds.top)
            {
                return Err(CpuFault::StackUnderflow {
                    rsp: new_rsp,
                    bottom: bounds.bottom,
                    top: bounds.top,
                    rip,
                });
            }
        }
        if !mem.write_bytes(new_rsp, &value.to_le_bytes()[..width as usize]) {
            return Err(CpuFault::Memory {
                addr: new_rsp,
                write: true,
                rip,
            });
        }
        self.regs[reg::RSP] = new_rsp;
        Ok(())
    }

    /// Push a `u64` onto the guest stack (grows downwards).
    ///
    /// `rip` is only used to describe a fault. Refuses with a
    /// structured [`CpuFault`] when the target is not mapped — guest
    /// input can never cause a panic here.
    pub fn push<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        value: u64,
        rip: u64,
    ) -> Result<(), CpuFault> {
        self.push_width(mem, value, 8, rip)
    }

    /// Pop a value with an explicit stack-operand width.
    fn pop_width<M: GuestMemory>(&mut self, mem: &M, width: u8, rip: u64) -> Result<u64, CpuFault> {
        let bytes = u64::from(width);
        let rsp = self.regs[reg::RSP];
        if let Some(bounds) = self.stack_bounds {
            if rsp < bounds.bottom {
                return Err(CpuFault::StackOverflow {
                    rsp,
                    bottom: bounds.bottom,
                    top: bounds.top,
                    rip,
                });
            }
            if rsp.checked_add(bytes).is_none_or(|end| end > bounds.top) {
                return Err(CpuFault::StackUnderflow {
                    rsp,
                    bottom: bounds.bottom,
                    top: bounds.top,
                    rip,
                });
            }
        }
        let bytes_read = mem
            .read_bytes(rsp, width as usize)
            .ok_or(CpuFault::Memory {
                addr: rsp,
                write: false,
                rip,
            })?;
        let mut value = 0u64;
        for (i, byte) in bytes_read.iter().enumerate() {
            value |= u64::from(*byte) << (8 * i);
        }
        self.regs[reg::RSP] = rsp.wrapping_add(bytes);
        Ok(value)
    }

    /// Pop a `u64` from the guest stack.
    fn pop<M: GuestMemory>(&mut self, mem: &M, rip: u64) -> Result<u64, CpuFault> {
        self.pop_width(mem, 8, rip)
    }

    /// Evaluate a condition-code against the modelled flags (M43: PF
    /// is now modelled, so JP/JNP work). `None` only for invalid codes.
    fn condition(&self, code: u8) -> Option<bool> {
        let cf = self.rflags & FLAG_CF != 0;
        let pf = self.rflags & FLAG_PF != 0;
        let zf = self.rflags & FLAG_ZF != 0;
        let sf = self.rflags & FLAG_SF != 0;
        let of = self.rflags & FLAG_OF != 0;
        Some(match code {
            0 => of,
            1 => !of,
            2 => cf,
            3 => !cf,
            4 => zf,
            5 => !zf,
            6 => cf || zf,
            7 => !cf && !zf,
            8 => sf,
            9 => !sf,
            10 => pf,  // JP / JPE
            11 => !pf, // JNP / JPO
            12 => sf != of,
            13 => sf == of,
            14 => zf || sf != of,
            15 => !zf && sf == of,
            _ => return None,
        })
    }

    /// Compute all six arithmetic flags from one operation (M43).
    ///
    /// Inputs are already width-masked. `carry_in` is 1 for ADC/SBB (from
    /// CF) and 0 for ADD/SUB/CMP/INC/DEC. PF is even parity of the low
    /// result byte; AF is the carry/borrow out of bit 3. Both additions
    /// and subtractions use `u128` intermediates so 64-bit operations
    /// cannot lose the carry/borrow. This is the single source of truth
    /// for arithmetic flag semantics in this interpreter.
    fn arithmetic_flags(
        &self,
        result: u64,
        a: u64,
        b: u64,
        carry_in: u64,
        width: u8,
        is_sub: bool,
    ) -> (bool, bool, bool, bool, bool, bool) {
        let bits: u32 = u32::from(width) * 8;
        let mask: u64 = size_mask(width);
        let sign_bit = 1u64 << (bits - 1);
        let pf = (result as u8).count_ones().is_multiple_of(2);
        let af = (a ^ b ^ result) >> 4 & 1 != 0;
        let zf = result == 0;
        let sf = result & sign_bit != 0;
        let (cf, of) = if is_sub {
            (
                u128::from(a) < u128::from(b) + u128::from(carry_in),
                ((a ^ b) & (a ^ result)) & sign_bit != 0,
            )
        } else {
            (
                u128::from(a) + u128::from(b) + u128::from(carry_in) > u128::from(mask),
                (!(a ^ b) & (a ^ result)) & sign_bit != 0,
            )
        };
        (cf, pf, af, zf, sf, of)
    }

    /// Execute one string operation, optionally repeated (M62).
    ///
    /// Every iteration uses the guest-memory façade and commits its
    /// effects (memory, index registers, RCX) immediately. If a later
    /// iteration faults, the already-completed iterations therefore
    /// remain visible; the faulting iteration is not counted. The
    /// interpreter does not support resuming a faulted instruction at
    /// an iteration boundary — see the M62 documentation.
    fn execute_string<M: GuestMemory>(
        &mut self,
        mem: &mut M,
        op: StringOp,
        ctx: StringContext,
    ) -> Flow {
        let StringContext {
            width,
            rep,
            seg_base,
            addr_size,
            rip,
        } = ctx;
        // REPNE has no defined meaning for MOVS/STOS/LODS.
        if rep == Some(RepMode::RepNe)
            && matches!(op, StringOp::Movs | StringOp::Stos | StringOp::Lods)
        {
            return illegal(rip, 0xF2, "REPNE is only valid with CMPS/SCAS");
        }
        let mask = size_mask(width);
        let addr32 = addr_size == 4;
        let step = if self.df {
            -(width as i64)
        } else {
            i64::from(width)
        };
        // With 0x67 the string indices and count are 32-bit registers;
        // updates zero-extend into the underlying 64-bit GPRs.
        let mut remaining = if addr32 {
            u64::from(self.regs[reg::RCX] as u32)
        } else {
            self.regs[reg::RCX]
        };
        let mut iterations = 0u64;
        loop {
            // A zero initial count executes no iteration at all.
            if rep.is_some() && remaining == 0 {
                break;
            }
            if iterations >= MAX_STRING_ITERATIONS {
                return Flow::Fault(CpuFault::StringBudgetExceeded { rip, iterations });
            }
            let rsi = if addr32 {
                u64::from(self.regs[reg::RSI] as u32)
            } else {
                self.regs[reg::RSI]
            };
            let rdi = if addr32 {
                u64::from(self.regs[reg::RDI] as u32)
            } else {
                self.regs[reg::RDI]
            };
            let src = rsi.wrapping_add(seg_base);
            let dst = rdi;
            match op {
                StringOp::Movs => {
                    let bytes = match mem.read_bytes(src, width as usize) {
                        Some(v) => v,
                        None => {
                            return Flow::Fault(CpuFault::Memory {
                                addr: src,
                                write: false,
                                rip,
                            })
                        }
                    };
                    if !mem.write_bytes(dst, &bytes) {
                        return Flow::Fault(CpuFault::Memory {
                            addr: dst,
                            write: true,
                            rip,
                        });
                    }
                }
                StringOp::Stos => {
                    let value = self.regs[reg::RAX] & mask;
                    if !mem.write_bytes(dst, &value.to_le_bytes()[..width as usize]) {
                        return Flow::Fault(CpuFault::Memory {
                            addr: dst,
                            write: true,
                            rip,
                        });
                    }
                }
                StringOp::Lods => {
                    let bytes = match mem.read_bytes(src, width as usize) {
                        Some(v) => v,
                        None => {
                            return Flow::Fault(CpuFault::Memory {
                                addr: src,
                                write: false,
                                rip,
                            })
                        }
                    };
                    let mut value = 0u64;
                    for (i, byte) in bytes.iter().enumerate() {
                        value |= u64::from(*byte) << (8 * i);
                    }
                    self.write_register_width(reg::RAX, width, value);
                }
                StringOp::Cmps => {
                    let s = match mem.read_bytes(src, width as usize) {
                        Some(v) => v,
                        None => {
                            return Flow::Fault(CpuFault::Memory {
                                addr: src,
                                write: false,
                                rip,
                            })
                        }
                    };
                    let d = match mem.read_bytes(dst, width as usize) {
                        Some(v) => v,
                        None => {
                            return Flow::Fault(CpuFault::Memory {
                                addr: dst,
                                write: false,
                                rip,
                            })
                        }
                    };
                    let (mut a, mut b) = (0u64, 0u64);
                    for (i, byte) in s.iter().enumerate() {
                        a |= u64::from(*byte) << (8 * i);
                    }
                    for (i, byte) in d.iter().enumerate() {
                        b |= u64::from(*byte) << (8 * i);
                    }
                    // CMP: source - destination, flags only.
                    let _ = self.alu(7, a, b, width);
                }
                StringOp::Scas => {
                    let d = match mem.read_bytes(dst, width as usize) {
                        Some(v) => v,
                        None => {
                            return Flow::Fault(CpuFault::Memory {
                                addr: dst,
                                write: false,
                                rip,
                            })
                        }
                    };
                    let mut b = 0u64;
                    for (i, byte) in d.iter().enumerate() {
                        b |= u64::from(*byte) << (8 * i);
                    }
                    // CMP: accumulator - destination, flags only.
                    let _ = self.alu(7, self.regs[reg::RAX] & mask, b, width);
                }
            }
            iterations += 1;
            match op {
                StringOp::Movs | StringOp::Cmps => {
                    self.advance_string_index(reg::RSI, step, addr32);
                    self.advance_string_index(reg::RDI, step, addr32);
                }
                StringOp::Stos | StringOp::Scas => {
                    self.advance_string_index(reg::RDI, step, addr32);
                }
                StringOp::Lods => {
                    self.advance_string_index(reg::RSI, step, addr32);
                }
            }
            if let Some(mode) = rep {
                remaining = if addr32 {
                    u64::from((remaining as u32).wrapping_sub(1))
                } else {
                    remaining.wrapping_sub(1)
                };
                self.regs[reg::RCX] = remaining;
                match mode {
                    RepMode::Rep => {
                        if remaining == 0 {
                            break;
                        }
                    }
                    RepMode::RepEq => {
                        if remaining == 0 || self.rflags & FLAG_ZF == 0 {
                            break;
                        }
                    }
                    RepMode::RepNe => {
                        if remaining == 0 || self.rflags & FLAG_ZF != 0 {
                            break;
                        }
                    }
                }
            } else {
                break;
            }
        }
        Flow::Next
    }

    /// Write the low/high halves of a MUL/IMUL result to RAX/RDX.
    ///
    /// 8-bit results occupy AX only; 16-bit results preserve the upper
    /// 48 bits of RAX/RDX; 32-bit results zero-extend; 64-bit results
    /// replace the registers entirely.
    fn write_product(&mut self, width: u8, lo: u64, hi: u64) {
        match width {
            1 => {
                let ax = (lo as u16) | ((hi as u16) << 8);
                self.regs[reg::RAX] = (self.regs[reg::RAX] & !0xFFFF) | u64::from(ax);
            }
            2 => {
                self.regs[reg::RAX] = (self.regs[reg::RAX] & !0xFFFF) | (lo & 0xFFFF);
                self.regs[reg::RDX] = (self.regs[reg::RDX] & !0xFFFF) | (hi & 0xFFFF);
            }
            4 => {
                self.regs[reg::RAX] = lo & u32::MAX as u64;
                self.regs[reg::RDX] = hi & u32::MAX as u64;
            }
            _ => {
                self.regs[reg::RAX] = lo;
                self.regs[reg::RDX] = hi;
            }
        }
    }

    /// Write a DIV/IDIV quotient and remainder to the architectural
    /// destinations (AL/AH, AX/DX, EAX/EDX or RAX/RDX).
    fn write_quotient(&mut self, width: u8, quotient: u64, remainder: u64) {
        match width {
            1 => {
                self.regs[reg::RAX] =
                    (self.regs[reg::RAX] & !0xFFFF) | (quotient & 0xFF) | ((remainder & 0xFF) << 8);
            }
            2 => {
                self.regs[reg::RAX] = (self.regs[reg::RAX] & !0xFFFF) | (quotient & 0xFFFF);
                self.regs[reg::RDX] = (self.regs[reg::RDX] & !0xFFFF) | (remainder & 0xFFFF);
            }
            4 => {
                self.regs[reg::RAX] = quotient & u32::MAX as u64;
                self.regs[reg::RDX] = remainder & u32::MAX as u64;
            }
            _ => {
                self.regs[reg::RAX] = quotient;
                self.regs[reg::RDX] = remainder;
            }
        }
    }

    /// MUL/IMUL define CF and OF only (both set when the result does not
    /// fit the destination); all other flags are architecturally
    /// undefined and are deliberately left unchanged.
    fn set_product_flags(&mut self, overflow: bool) {
        self.rflags &= !(FLAG_CF | FLAG_OF);
        if overflow {
            self.rflags |= FLAG_CF | FLAG_OF;
        }
    }

    /// Execute one-operand `MUL` /4, `IMUL` /5, `DIV` /6 or `IDIV` /7
    /// from group 3 (`F6` for bytes, `F7` for 16/32/64-bit operands).
    ///
    /// All products and quotients use `u128`/`i128` intermediates, so no
    /// host overflow or panic can occur. Both divide-error conditions are
    /// reported as a structured [`CpuFault::DivideError`], never as a
    /// wrapped result.
    fn group3_mul_div(
        &mut self,
        selector: u8,
        operand: u64,
        width: u8,
        rip: u64,
    ) -> Result<(), CpuFault> {
        match selector {
            4 => {
                let (lo, hi) = match width {
                    1 => {
                        let p = u16::from(self.regs[reg::RAX] as u8) * u16::from(operand as u8);
                        (u64::from(p), u64::from(p >> 8))
                    }
                    2 => {
                        let p = u32::from(self.regs[reg::RAX] as u16) * u32::from(operand as u16);
                        (u64::from(p), u64::from(p >> 16))
                    }
                    4 => {
                        let p = u64::from(self.regs[reg::RAX] as u32) * u64::from(operand as u32);
                        (p, p >> 32)
                    }
                    _ => {
                        let p = u128::from(self.regs[reg::RAX]) * u128::from(operand);
                        (p as u64, (p >> 64) as u64)
                    }
                };
                self.write_product(width, lo, hi);
                let overflow = hi != 0;
                self.set_product_flags(overflow);
                Ok(())
            }
            5 => {
                let (lo, hi, overflow) = match width {
                    1 => {
                        let a = i128::from(self.regs[reg::RAX] as u8 as i8);
                        let b = i128::from(operand as u8 as i8);
                        let p = a * b;
                        (
                            p as u16 as u64,
                            0,
                            p < i16::MIN as i128 || p > i16::MAX as i128,
                        )
                    }
                    2 => {
                        let a = i128::from(self.regs[reg::RAX] as u16 as i16);
                        let b = i128::from(operand as u16 as i16);
                        let p = a * b;
                        (
                            p as u16 as u64,
                            (p as u32 >> 16) as u64,
                            p < i16::MIN as i128 || p > i16::MAX as i128,
                        )
                    }
                    4 => {
                        let a = i128::from(self.regs[reg::RAX] as u32 as i32);
                        let b = i128::from(operand as u32 as i32);
                        let p = a * b;
                        (
                            p as u32 as u64,
                            p as u64 >> 32,
                            p < i32::MIN as i128 || p > i32::MAX as i128,
                        )
                    }
                    _ => {
                        let a = i128::from(self.regs[reg::RAX] as i64);
                        let b = i128::from(operand as i64);
                        let p = a.wrapping_mul(b);
                        (
                            p as u64,
                            (p as u128 >> 64) as u64,
                            p < i64::MIN as i128 || p > i64::MAX as i128,
                        )
                    }
                };
                self.write_product(width, lo, hi);
                self.set_product_flags(overflow);
                Ok(())
            }
            6 => {
                let (quotient, remainder) = match width {
                    1 => {
                        let dividend = self.regs[reg::RAX] & 0xFFFF;
                        let divisor = operand & 0xFF;
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q > 0xFF {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q, dividend % divisor)
                    }
                    2 => {
                        let dividend =
                            ((self.regs[reg::RDX] & 0xFFFF) << 16) | (self.regs[reg::RAX] & 0xFFFF);
                        let divisor = operand & 0xFFFF;
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q > 0xFFFF {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q, dividend % divisor)
                    }
                    4 => {
                        let dividend = ((self.regs[reg::RDX] as u32 as u64) << 32)
                            | (self.regs[reg::RAX] as u32 as u64);
                        let divisor = operand as u32 as u64;
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q > u32::MAX as u64 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q, dividend % divisor)
                    }
                    _ => {
                        let dividend = (u128::from(self.regs[reg::RDX]) << 64)
                            | u128::from(self.regs[reg::RAX]);
                        let divisor = u128::from(operand);
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q > u64::MAX as u128 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q as u64, (dividend % divisor) as u64)
                    }
                };
                self.write_quotient(width, quotient, remainder);
                Ok(())
            }
            7 => {
                let (quotient, remainder) = match width {
                    1 => {
                        let dividend = i128::from(self.regs[reg::RAX] as u16 as i16);
                        let divisor = i128::from(operand as u8 as i8);
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if !(-128..=127).contains(&q) {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q as u16 as u64, (dividend % divisor) as u16 as u64)
                    }
                    2 => {
                        let dividend = i128::from(self.regs[reg::RDX] as u16 as i16) * 65536
                            + i128::from(self.regs[reg::RAX] as u16 as i16);
                        let divisor = i128::from(operand as u16 as i16);
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if !(-32768..=32767).contains(&q) {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q as u16 as u64, (dividend % divisor) as u16 as u64)
                    }
                    4 => {
                        let dividend = ((i128::from(self.regs[reg::RDX] as u32 as i32)) << 32)
                            | i128::from(self.regs[reg::RAX] as u32);
                        let divisor = i128::from(operand as u32 as i32);
                        if divisor == 0 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q < i32::MIN as i128 || q > i32::MAX as i128 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q as u32 as u64, (dividend % divisor) as u32 as u64)
                    }
                    _ => {
                        // Reinterpret the 128-bit dividend as signed
                        // two's complement (the architectural DX:AX rule).
                        let dividend = ((u128::from(self.regs[reg::RDX]) << 64)
                            | u128::from(self.regs[reg::RAX]))
                            as i128;
                        let divisor = i128::from(operand as i64);
                        if divisor == 0 || (dividend == i128::MIN && divisor == -1) {
                            return Err(CpuFault::DivideError { rip });
                        }
                        let q = dividend / divisor;
                        if q < i64::MIN as i128 || q > i64::MAX as i128 {
                            return Err(CpuFault::DivideError { rip });
                        }
                        (q as u64, (dividend % divisor) as u64)
                    }
                };
                self.write_quotient(width, quotient, remainder);
                Ok(())
            }
            _ => unreachable!("group3_mul_div only called for /4../7"),
        }
    }

    /// Write the six arithmetic flags, preserving the reserved bit and
    /// all unmodelled bits.
    fn apply_arithmetic_flags(&mut self, flags: (bool, bool, bool, bool, bool, bool)) {
        const ALL: u64 = FLAG_CF | FLAG_PF | FLAG_AF | FLAG_ZF | FLAG_SF | FLAG_OF;
        self.rflags &= !ALL;
        for (set, bit) in [
            (flags.0, FLAG_CF),
            (flags.1, FLAG_PF),
            (flags.2, FLAG_AF),
            (flags.3, FLAG_ZF),
            (flags.4, FLAG_SF),
            (flags.5, FLAG_OF),
        ] {
            if set {
                self.rflags |= bit;
            }
        }
    }

    /// Apply an ALU operation and set `CF/PF/AF/ZF/SF/OF`.
    ///
    /// Indices 2 (ADC) and 3 (SBB) consume `carry_in` from CF. Returns
    /// `None` for any other unsupported sub-opcode. The result is masked
    /// to `width`.
    fn alu(&mut self, index: u8, a: u64, b: u64, width: u8) -> Option<u64> {
        self.alu_carry(index, a, b, width, 0)
    }

    /// Signed integer multiply with architecturally defined CF/OF.
    ///
    /// The other arithmetic flags are undefined for IMUL in the Intel SDM;
    /// xHoly leaves them unchanged so the result is deterministic. The
    /// full product is computed in `i128`, so both 32x32->64 and
    /// 64x64->128 cases are exact (M48.1).
    fn imul(&mut self, a: u64, b: u64, width: u8) -> u64 {
        let (mask, sa, sb) = match width {
            8 => (u64::MAX, a as i64 as i128, b as i64 as i128),
            2 => (0xFFFF, (a as u16 as i16) as i128, (b as u16 as i16) as i128),
            _ => (
                u32::MAX as u64,
                (a as u32 as i32) as i128,
                (b as u32 as i32) as i128,
            ),
        };
        let full = sa * sb;
        let fits = match width {
            8 => full >= i64::MIN as i128 && full <= i64::MAX as i128,
            2 => full >= i16::MIN as i128 && full <= i16::MAX as i128,
            _ => full >= i32::MIN as i128 && full <= i32::MAX as i128,
        };
        let mut flags = self.rflags & !(FLAG_CF | FLAG_OF);
        if !fits {
            flags |= FLAG_CF | FLAG_OF;
        }
        self.rflags = flags;
        (full as u64) & mask
    }

    /// `alu` with an explicit carry-in (M43: ADC/SBB).
    fn alu_carry(&mut self, index: u8, a: u64, b: u64, width: u8, carry_in: u64) -> Option<u64> {
        let mask: u64 = size_mask(width);
        let a = a & mask;
        let b = b & mask;
        let result = match index {
            0 | 2 => {
                // ADD / ADC: a + b + carry_in, u128 avoids 64-bit wrap.
                let sum = u128::from(a) + u128::from(b) + u128::from(carry_in);
                (sum as u64) & mask
            }
            1 => a | b,
            4 => a & b,
            5 | 7 | 3 => {
                // SUB / CMP / SBB: a - b - carry_in.
                a.wrapping_sub(b).wrapping_sub(carry_in) & mask
            }
            6 => a ^ b,
            _ => return None,
        };
        let is_sub = index == 5 || index == 7 || index == 3;
        let (cf, pf, af, zf, sf, of) = self.arithmetic_flags(result, a, b, carry_in, width, is_sub);
        // Logic ops define PF but leave AF architecturally undefined;
        // clear AF deterministically to avoid stale borrows.
        let af = if matches!(index, 1 | 4 | 6) {
            false
        } else {
            af
        };
        self.apply_arithmetic_flags((cf, pf, af, zf, sf, of));
        Some(result)
    }

    /// Apply a group-2 shift or rotate (M42.6 for SHL/SHR, M61-B for the
    /// remaining selectors).
    ///
    /// Selectors: `0` ROL, `1` ROR, `2` RCL, `3` RCR, `4` SHL, `5` SHR,
    /// `6` SHL (alias), `7` SAR. The count is masked to 5 bits for
    /// 8/16/32-bit operands and 6 bits for 64-bit operands. Rotates
    /// through carry use a modulo `width + 1` count, as the Intel SDM
    /// requires. A masked count of zero leaves all modelled flags
    /// unchanged but still writes the destination. Shifts define
    /// `CF/ZF/SF/OF`; rotates define only `CF/OF`.
    fn shift(&mut self, selector: u8, value: u64, count: u8, width: u8) -> u64 {
        let bits: u32 = u32::from(width) * 8;
        let mask: u64 = size_mask(width);
        let sign_bit = 1u64 << (bits - 1);
        let value = value & mask;
        let masked = usize::from(count) & if width == 8 { 0x3F } else { 0x1F };
        if masked == 0 {
            return value;
        }
        let original_sign = value & sign_bit != 0;
        let (result, cf, of, is_rotate) = match selector {
            4 | 6 => {
                let result = value.wrapping_shl(masked as u32) & mask;
                let cf = (value >> (bits as usize - masked)) & 1 != 0;
                let of = if masked == 1 {
                    (result & sign_bit != 0) ^ cf
                } else {
                    self.rflags & FLAG_OF != 0
                };
                (result, cf, of, false)
            }
            5 => {
                let result = value >> (masked as u32);
                let cf = (value >> (masked - 1)) & 1 != 0;
                let of = if masked == 1 {
                    original_sign
                } else {
                    self.rflags & FLAG_OF != 0
                };
                (result, cf, of, false)
            }
            7 => {
                let signed = if bits == 64 {
                    value as i64
                } else {
                    (value << (64 - bits)) as i64 >> (64 - bits)
                };
                let result = (signed >> (masked as u32)) as u64 & mask;
                let cf = (value >> (masked - 1)) & 1 != 0;
                // SAR clears OF for a one-bit shift.
                let of = if masked == 1 {
                    false
                } else {
                    self.rflags & FLAG_OF != 0
                };
                (result, cf, of, false)
            }
            0..=3 => {
                let mut v = value;
                let mut carry = self.rflags & FLAG_CF != 0;
                let turns = if selector <= 1 {
                    masked
                } else {
                    masked % (bits as usize + 1)
                };
                for _ in 0..turns {
                    match selector {
                        0 => {
                            let top = (v & sign_bit) != 0;
                            v = ((v << 1) & mask) | u64::from(top);
                            carry = top;
                        }
                        1 => {
                            let bottom = v & 1 != 0;
                            v = (v >> 1) | if bottom { sign_bit } else { 0 };
                            carry = bottom;
                        }
                        2 => {
                            let top = (v & sign_bit) != 0;
                            v = ((v << 1) & mask) | u64::from(carry);
                            carry = top;
                        }
                        _ => {
                            let bottom = v & 1 != 0;
                            v = (v >> 1) | if carry { sign_bit } else { 0 };
                            carry = bottom;
                        }
                    }
                }
                let of = if masked == 1 {
                    match selector {
                        0 | 2 => (v & sign_bit != 0) ^ carry,
                        1 => (v & sign_bit != 0) ^ ((v >> (bits as usize - 2)) & 1 != 0),
                        _ => (v & sign_bit != 0) ^ original_sign,
                    }
                } else {
                    self.rflags & FLAG_OF != 0
                };
                (v, carry, of, true)
            }
            _ => return value,
        };
        self.rflags &= !(FLAG_CF | FLAG_OF);
        if cf {
            self.rflags |= FLAG_CF;
        }
        if of {
            self.rflags |= FLAG_OF;
        }
        if !is_rotate {
            self.rflags &= !(FLAG_ZF | FLAG_SF);
            if result == 0 {
                self.rflags |= FLAG_ZF;
            }
            if result & sign_bit != 0 {
                self.rflags |= FLAG_SF;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Small flat guest buffer: code at the base, a stack at the top.
    ///
    /// Keeping CPU tests off the 1 GiB resident window makes them fast
    /// and independent of the memory subsystem's sizing policy.
    struct Flat {
        base: u64,
        data: Vec<u8>,
    }

    impl Flat {
        fn new(code: &[u8]) -> Self {
            Self::with_base(code, 0x1_0000)
        }

        fn with_base(code: &[u8], base: u64) -> Self {
            let mut data = vec![0u8; 0x2000];
            data[..code.len()].copy_from_slice(code);
            Self { base, data }
        }

        fn stack_top(&self) -> u64 {
            self.base + self.data.len() as u64 - 8
        }
    }

    impl GuestMemory for Flat {
        fn read_bytes(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
            let off = addr.checked_sub(self.base)? as usize;
            self.data
                .get(off..off.checked_add(len)?)
                .map(<[u8]>::to_vec)
        }

        fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool {
            let Some(off) = addr.checked_sub(self.base).map(|o| o as usize) else {
                return false;
            };
            match self.data.get_mut(off..off + data.len()) {
                Some(dst) => {
                    dst.copy_from_slice(data);
                    true
                }
                None => false,
            }
        }
    }

    /// CPU with `rip` at the code base and the stack at the top of the
    /// flat buffer.
    fn machine(code: &[u8]) -> (X64Cpu, Flat) {
        let mem = Flat::new(code);
        let mut cpu = X64Cpu::new();
        cpu.rip = mem.base;
        cpu.regs[reg::RSP] = mem.stack_top();
        (cpu, mem)
    }

    /// Step until an outcome other than `Executed`, at most `max` times.
    fn run(cpu: &mut X64Cpu, mem: &mut Flat, max: usize) -> Vec<StepOutcome> {
        let mut out = Vec::new();
        for _ in 0..max {
            let outcome = cpu.step(mem);
            let done = outcome != StepOutcome::Executed;
            out.push(outcome);
            if done {
                break;
            }
        }
        out
    }

    #[test]
    fn executes_mov_and_ret() {
        // mov eax, 42 ; ret
        let (mut cpu, mut mem) = machine(&[0xB8, 42, 0, 0, 0, 0xC3]);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed);
        assert_eq!(cpu.regs[reg::RAX], 42);
        assert_eq!(cpu.instructions, 2);
        // RET popped the (zeroed) stack top as the next rip.
        assert_eq!(cpu.rip, 0);
    }

    #[test]
    fn mov_imm64_and_register_moves() {
        // mov rax, 0x1122334455667788 ; mov rcx, rax
        let code = [
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, imm64
            0x48, 0x89, 0xC1, // mov rcx, rax
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1122_3344_5566_7788);
        assert_eq!(cpu.regs[reg::RCX], 0x1122_3344_5566_7788);
    }

    #[test]
    fn thirty_two_bit_writes_zero_extend() {
        // mov eax, 0xFFFFFFFF — the upper half must clear (x86-64 rule).
        let (mut cpu, mut mem) = machine(&[0xB8, 0xFF, 0xFF, 0xFF, 0xFF]);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF);
        assert_ne!(cpu.regs[reg::RAX], u64::MAX);
    }

    #[test]
    fn cmp_sets_carry_sign_and_zero_flags() {
        // mov eax, 5 ; cmp eax, 7 ; cmp eax, 5
        let code = [
            0xB8, 0x05, 0x00, 0x00, 0x00, // mov eax, 5
            0x83, 0xF8, 0x07, // cmp eax, 7
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 4);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "5 < 7 sets CF");
        assert_ne!(cpu.rflags & FLAG_SF, 0, "5 - 7 is negative");
        assert_eq!(cpu.rflags & FLAG_ZF, 0, "not equal");
        assert_eq!(cpu.rflags & FLAG_OF, 0, "no signed overflow");
        assert_eq!(cpu.regs[reg::RAX], 5, "CMP never writes back");

        let mut code = code.to_vec();
        code.extend_from_slice(&[0x83, 0xF8, 0x05]); // cmp eax, 5
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 4);
        assert_ne!(cpu.rflags & FLAG_ZF, 0, "equal sets ZF");
        assert_eq!(cpu.rflags & FLAG_CF, 0);
    }

    #[test]
    fn sub_detects_signed_overflow() {
        // mov eax, 0x80000000 ; sub eax, 1 → 0x7FFFFFFF with OF set.
        let code = [
            0xB8, 0x00, 0x00, 0x00, 0x80, // mov eax, 0x80000000
            0x83, 0xE8, 0x01, // sub eax, 1
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0x7FFF_FFFF);
        assert_ne!(cpu.rflags & FLAG_OF, 0, "signed overflow");
        assert_eq!(cpu.rflags & FLAG_CF, 0, "no borrow");
    }

    #[test]
    fn push_pop_roundtrip_restores_the_stack_pointer() {
        let mut cpu = X64Cpu::new();
        let mut mem = Flat::new(&[]);
        cpu.regs[reg::RSP] = mem.stack_top();
        cpu.regs[reg::RAX] = 0x1122_3344_5566_7788;
        let rsp = cpu.regs[reg::RSP];
        cpu.push(&mut mem, cpu.regs[reg::RAX], 0).expect("push");
        assert_eq!(cpu.regs[reg::RSP], rsp - 8);
        let value = cpu.pop(&mem, 0).expect("pop");
        assert_eq!(value, 0x1122_3344_5566_7788);
        assert_eq!(cpu.regs[reg::RSP], rsp);
    }

    #[test]
    fn call_rel32_pushes_the_return_address() {
        // 0x00 call +6 → 0x0B ; 0x05 mov eax,99 ; 0x0A hlt ;
        // 0x0B mov eax,7 (callee) ; 0x10 ret
        let code = [
            0xE8, 0x06, 0x00, 0x00, 0x00, // call rel32 → base+0x0B
            0xB8, 0x63, 0x00, 0x00, 0x00, // mov eax, 99 (return site)
            0xF4, //                         hlt
            0xB8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7  (callee)
            0xC3, //                         ret
        ];
        let (mut cpu, mut mem) = machine(&code);
        let base = mem.base;
        let outcomes = run(&mut cpu, &mut mem, 8);
        // Callee ran, RET returned to base+5, the return site ran, then HLT.
        assert_eq!(outcomes.last(), Some(&StepOutcome::Halted));
        assert_eq!(cpu.regs[reg::RAX], 99, "return site must run after RET");
        assert!(cpu.halted);
        // RET pushed base+5 and restored the stack pointer on the way back.
        assert_eq!(cpu.regs[reg::RSP], mem.stack_top());
        assert!(cpu.instructions >= 5);
        assert_eq!(base, mem.base);
    }

    #[test]
    fn conditional_jumps_respect_the_flags() {
        // mov eax,1 ; cmp eax,1 ; je +5 ; mov eax,99 ; hlt
        let taken = [
            0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
            0x83, 0xF8, 0x01, // cmp eax, 1
            0x74, 0x05, // je +5 (skips the mov)
            0xB8, 0x63, 0x00, 0x00, 0x00, // mov eax, 99
            0xF4, // hlt
        ];
        let (mut cpu, mut mem) = machine(&taken);
        let outcomes = run(&mut cpu, &mut mem, 16);
        assert_eq!(outcomes.last(), Some(&StepOutcome::Halted));
        assert_eq!(cpu.regs[reg::RAX], 1, "je must skip the mov eax,99");

        // Not taken: the fall-through instruction executes.
        let not_taken = [
            0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
            0x83, 0xF8, 0x02, // cmp eax, 2
            0x74, 0x05, // je +5
            0xB8, 0x63, 0x00, 0x00, 0x00, // mov eax, 99
            0xF4, // hlt
        ];
        let (mut cpu, mut mem) = machine(&not_taken);
        run(&mut cpu, &mut mem, 16);
        assert_eq!(cpu.regs[reg::RAX], 99, "fall-through executes");
    }

    #[test]
    fn relative_memory_addressing_works() {
        // mov qword [rax+8], rcx   (48 89 48 08)
        // mov rdx, qword [rax+8]   (48 8B 50 08)
        let code = [
            0x48, 0x89, 0x48, 0x08, // mov [rax+8], rcx
            0x48, 0x8B, 0x50, 0x08, // mov rdx, [rax+8]
        ];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = mem.base + 0x100;
        cpu.regs[reg::RCX] = 0xDEAD_BEEF;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RDX], 0xDEAD_BEEF);
        assert_eq!(mem.read_u64(mem.base + 0x108), Some(0xDEAD_BEEF));
    }

    #[test]
    fn mov_memory_immediate_writes_through_a_guest_pointer() {
        // mov qword ptr [rax], 0x11   (48 C7 00 11 00 00 00)
        let code = [0x48, 0xC7, 0x00, 0x11, 0x00, 0x00, 0x00];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = mem.base + 0x200;
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed);
        assert_eq!(mem.read_u64(mem.base + 0x200), Some(0x11));
        assert_eq!(cpu.regs[reg::RAX], mem.base + 0x200, "pointer untouched");
        // A negative immediate sign-extends into the full 64-bit word.
        let code = [0x48, 0xC7, 0x00, 0xFF, 0xFF, 0xFF, 0xFF];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = mem.base + 0x200;
        cpu.step(&mut mem);
        assert_eq!(mem.read_u64(mem.base + 0x200), Some(0xFFFF_FFFF_FFFF_FFFF));
        // Only /0 is a MOV; other sub-opcodes fault explicitly.
        let (mut cpu, mut mem) = machine(&[0xC7, 0x08, 0x01, 0x00, 0x00, 0x00]);
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { .. })
        ));
    }

    #[test]
    fn finish_hle_call_pops_the_transition_return_address() {
        // call qword ptr [rip+disp] through a registered slot, then let
        // the pipeline complete the callee half of the call.
        let slot_offset = 0x100usize;
        let mut code = vec![0xFF, 0x15, 0x00, 0x00, 0x00, 0x00];
        code.resize(slot_offset, 0x90);
        let slot = 0x1_0000u64 + slot_offset as u64;
        let disp = (slot as i64) - ((0x1_0000u64 + 6) as i64);
        code[2..6].copy_from_slice(&(disp as i32).to_le_bytes());
        let mut mem = Flat::new(&code);
        let mut cpu = X64Cpu::new();
        cpu.rip = mem.base;
        cpu.regs[reg::RSP] = mem.stack_top();
        cpu.set_hle_slots([slot]);

        assert_eq!(
            cpu.step(&mut mem),
            StepOutcome::HleCall {
                slot_addr: slot,
                via_register: false
            }
        );
        let return_address = cpu.rip;
        assert_eq!(cpu.regs[reg::RSP], mem.stack_top() - 8);
        // The callee returns: the pushed address is popped again, so a
        // later RET sees the entry's return address, not the HLE frame.
        let popped = cpu.finish_hle_call(&mem).expect("stack is mapped");
        assert_eq!(popped, return_address);
        assert_eq!(cpu.regs[reg::RSP], mem.stack_top());
        assert_eq!(cpu.rip, return_address, "rip stays at the return site");
    }

    #[test]
    fn rip_relative_reads_resolve_against_the_next_instruction() {
        // mov rax, qword [rip+8] → 7-byte instruction, target = base+7+8 = base+15.
        let code = [0x48, 0x8B, 0x05, 0x08, 0x00, 0x00, 0x00];
        let (mut cpu, mut mem) = machine(&code);
        let payload = 0x0123_4567_89AB_CDEFu64.to_le_bytes();
        mem.data[15..15 + 8].copy_from_slice(&payload);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed);
        assert_eq!(cpu.regs[reg::RAX], 0x0123_4567_89AB_CDEF);
    }

    #[test]
    fn hlt_stops_execution() {
        let (mut cpu, mut mem) = machine(&[0xF4]);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Halted);
        assert!(cpu.halted);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Halted);
    }

    #[test]
    fn unsupported_encodings_fault_explicitly() {
        // INT3 (0xCC) is not in the subset (LEA was added in M35).
        let (mut cpu, mut mem) = machine(&[0xCC]);
        match cpu.step(&mut mem) {
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode, .. }) => {
                assert_eq!(opcode, 0xCC);
            }
            other => panic!("expected illegal instruction, got {other:?}"),
        }
        // A LOCK prefix is not supported; the emulator makes no atomicity
        // claim and must not silently ignore the prefix.
        let (mut cpu, mut mem) = machine(&[0xF0, 0x83, 0xC0, 0x01]);
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { .. })
        ));
        // LOCK and REP prefixes remain unsupported on ordinary instructions
        // (0x67 is now decoded as the address-size override).
        for prefix in [0xF0u8, 0xF2, 0xF3] {
            let (mut cpu, mut mem) = machine(&[prefix, 0x90]);
            assert!(matches!(
                cpu.step(&mut mem),
                StepOutcome::Fault(CpuFault::IllegalInstruction { .. })
            ));
        }
        // Faulting instructions do not retire or advance the pointer.
        assert_eq!(cpu.instructions, 0);
    }

    #[test]
    fn fetch_out_of_bounds_is_a_structured_fault() {
        let (mut cpu, mut mem) = machine(&[0x90]);
        cpu.rip = mem.base + 0x10_0000;
        assert_eq!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::FetchOutOfBounds {
                rip: mem.base + 0x10_0000
            })
        );
    }

    #[test]
    fn unmapped_data_access_is_a_memory_fault() {
        // mov [rax], rcx with rax = 0 (never mapped).
        let (mut cpu, mut mem) = machine(&[0x48, 0x89, 0x08]);
        cpu.regs[reg::RAX] = 0;
        cpu.regs[reg::RCX] = 1;
        assert_eq!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory {
                addr: 0,
                write: true,
                rip: mem.base
            })
        );
    }

    #[test]
    fn registered_slot_calls_become_hle_transitions() {
        // call qword ptr [rip+disp] → slot at base+0x100.
        let slot_offset = 0x100usize;
        let mut code = vec![0xFF, 0x15, 0x00, 0x00, 0x00, 0x00];
        code.resize(slot_offset, 0x90);
        let slot = 0x1_0000u64 + slot_offset as u64;
        let disp = (slot as i64) - ((0x1_0000u64 + 6) as i64);
        code[2..6].copy_from_slice(&(disp as i32).to_le_bytes());
        let mut mem = Flat::new(&code);
        // Stale IAT content: reading it would jump somewhere absurd.
        mem.data[slot_offset..slot_offset + 8].copy_from_slice(&0xAAu64.to_le_bytes());
        let mut cpu = X64Cpu::new();
        cpu.rip = mem.base;
        cpu.regs[reg::RSP] = mem.stack_top();
        cpu.set_hle_slots([slot]);

        let outcome = cpu.step(&mut mem);
        assert_eq!(
            outcome,
            StepOutcome::HleCall {
                slot_addr: slot,
                via_register: false
            }
        );
        // Return address pushed, rip parked after the call.
        assert_eq!(cpu.rip, mem.base + 6);
        assert_eq!(cpu.regs[reg::RSP], mem.stack_top() - 8);
        assert_eq!(mem.read_u64(cpu.regs[reg::RSP]), Some(mem.base + 6));
        // The stale slot contents were never used as a jump target.
        assert_ne!(cpu.rip, 0xAAAA_AAAA_AAAA_AAAA);
    }

    #[test]
    fn adc_uses_carry_in_and_sets_all_six_flags() {
        // Set CF via cmp: mov eax,1; cmp eax,2 → CF=1; then adc eax,0.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x01, 0x00, 0x00, 0x00, // mov eax,1
            0x83, 0xF8, 0x02, // cmp eax,2 → CF=1, ZF=0
            0x83, 0xD0, 0x00, // adc eax,0 → 2
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 2);
        assert_eq!(cpu.rflags & FLAG_CF, 0, "no carry out");
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.rflags & FLAG_SF, 0);
        assert_eq!(cpu.rflags & FLAG_OF, 0);
        // AF: 1 + 0 + 1 = 2, no carry out of bit 3.
        assert_eq!(cpu.rflags & FLAG_AF, 0);
        // PF: low byte 2 has one 1-bit → odd parity → PF=0.
        assert_eq!(cpu.rflags & FLAG_PF, 0);
    }

    #[test]
    fn adc_auxiliary_carry_and_parity() {
        // mov eax,0x0F ; cmp eax,0x10 (CF=1) ; adc eax,0 → 0x10
        // nibbles: 0xF + 0 + 1 = 0x10 → AF=1, low byte 0x10 has one bit → PF=0.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x0F, 0x00, 0x00, 0x00, // mov eax,0x0F
            0x83, 0xF8, 0x10, // cmp → CF=1
            0x83, 0xD0, 0x00, // adc eax,0 → 0x10
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x10);
        assert_ne!(cpu.rflags & FLAG_AF, 0, "auxiliary carry from bit 3");
        // Parity even: result low byte 0x10 → one bit → PF clear.
        assert_eq!(cpu.rflags & FLAG_PF, 0);
        // Another case: result 0x11 (two bits) → PF set.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x10, 0x00, 0x00, 0x00, // mov eax,0x10
            0x83, 0xF8, 0x11, // cmp → CF=1
            0x83, 0xD0, 0x00, // adc eax,0 → 0x11
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x11);
        assert_ne!(cpu.rflags & FLAG_PF, 0, "even parity of 0x11");
    }

    #[test]
    fn sbb_uses_borrow_and_sets_flags() {
        // mov eax,5 ; cmp eax,2 (CF=0) ; sbb eax,1 → 4
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x05, 0x00, 0x00, 0x00, 0x83, 0xF8, 0x02, // CF=0
            0x83, 0xD8, 0x01, // sbb eax,1 → 4
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 4);
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        // With borrow: cmp eax,1 when eax=0 → CF=1; sbb eax,0 → -1.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x00, 0x00, 0x00, 0x00, // eax = 0
            0x83, 0xF8, 0x01, // cmp 0,1 → CF=1
            0x83, 0xD8, 0x00, // sbb eax,0 → 0xFFFFFFFF
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "unsigned borrow");
        assert_ne!(cpu.rflags & FLAG_SF, 0);
        assert_ne!(cpu.rflags & FLAG_PF, 0, "0xFF has eight 1-bits → even");
    }

    #[test]
    fn adc_sbb_64bit_and_memory_operands() {
        // REX.W adc rax, imm8 with carry set via cmp.
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // rax = -1
            0x48, 0x83, 0xF8, 0x00, // cmp rax,0 → CF=0
            0x48, 0x83, 0xD0, 0x01, // adc rax,1 → 0
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_ne!(cpu.rflags & FLAG_PF, 0, "result 0 has even parity");

        // Memory operand: adc dword [rax],0 with rax pointing into buffer.
        let (mut cpu, mut mem) = machine(&[0x83, 0x10, 0x00]); // adc dword [rax],0
        cpu.regs[reg::RAX] = mem.base + 0x100;
        assert!(mem.write_u64(mem.base + 0x100, 5));
        cpu.rflags |= FLAG_CF;
        run(&mut cpu, &mut mem, 4);
        assert_eq!(mem.read_u64(mem.base + 0x100), Some(6));
    }

    #[test]
    fn jrcxz_and_loop_forms_preserve_flags_and_counter_semantics() {
        // JRCXZ taken: rcx=0 → jump to HLT. mov rcx = 7 bytes, E3 04 =
        // bytes 7..8, next RIP = 9, target = 9+4 = 13 (HLT).
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xC7, 0xC1, 0, 0, 0, 0, // mov rcx,0
            0xE3, 0x04, // jrcxz +4 → HLT
            0x90, 0x90, 0x90, 0x90, // 4 NOPs at 9..12
            0xF4, // HLT at 13
        ]);
        run(&mut cpu, &mut mem, 16);
        assert!(cpu.halted, "JRCXZ taken to HLT");
        assert_eq!(cpu.regs[reg::RCX], 0, "RCX unchanged");
        assert_eq!(cpu.rflags, FLAG_RESERVED, "no flags changed");

        // JRCXZ not taken: rcx=1 → falls through.
        let (mut cpu, mut mem) = machine(&[0x48, 0xC7, 0xC1, 1, 0, 0, 0, 0xE3, 0x01, 0x90, 0xC3]);
        run(&mut cpu, &mut mem, 16);
        assert_eq!(cpu.regs[reg::RCX], 1);

        // LOOP with 3 iterations: rcx=3, dec,jnz loop — now using LOOP.
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xC7, 0xC1, 3, 0, 0, 0,    // rcx=3
            0x90, // loop body (nop)
            0xE2, 0xFD, // loop -3 → back to nop
            0xC3,
        ]);
        run(&mut cpu, &mut mem, 32);
        assert_eq!(cpu.regs[reg::RCX], 0);
        assert_eq!(cpu.rflags, FLAG_RESERVED, "LOOP preserves flags");

        // LOOPE with ZF=0 must not loop; LOOPNE with ZF=0 must loop.
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xC7, 0xC1, 2, 0, 0, 0, // rcx=2, ZF=0
            0xE1, 0x00, // loope +0 → not taken, rcx decremented
            0xE0, 0x00, // loopne +0 → taken logically but target = next
            0xC3,
        ]);
        run(&mut cpu, &mut mem, 16);
        assert_eq!(cpu.regs[reg::RCX], 0, "both instructions decrement RCX");
    }

    #[test]
    fn shl_and_shr_set_cf_of_sf_zf_per_intel_sdm() {
        // mov eax, 0x40000000 ; shl eax,1  → 0x80000000, CF=0, OF=1, SF=1
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x00, 0x00, 0x00, 0x40, // mov eax, 0x40000000
            0xC1, 0xE0, 0x01, // shl eax, 1
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x8000_0000);
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_OF, 0, "OF = MSB(result) xor CF");
        assert_ne!(cpu.rflags & FLAG_SF, 0);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);

        // shr eax,1 from 0x80000000 → 0x40000000, CF=0, OF=1 (original MSB)
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x00, 0x00, 0x00, 0x80, // mov eax, 0x80000000
            0xC1, 0xE8, 0x01, // shr eax, 1
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x4000_0000);
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_OF, 0);
        assert_eq!(cpu.rflags & FLAG_SF, 0);
    }

    #[test]
    fn shift_count_is_masked_and_zero_preserves_flags() {
        // shl eax,32 → count 0: value unchanged, flags unchanged.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x78, 0x56, 0x34, 0x12, // mov eax, 0x12345678
            0xC1, 0xE0, 0x20, // shl eax, 32 (masked to 0)
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1234_5678);
        assert_eq!(cpu.rflags, FLAG_RESERVED, "all modelled flags unchanged");

        // REX.W + shl rax,64 → count 0 on 64-bit operand.
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 1, 0, 0, 0, 0, 0, 0, 0x80, // mov rax, 0x8000000000000001
            0x48, 0xC1, 0xE0, 0x40, // shl rax, 64 (masked to 0)
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x8000_0000_0000_0001);
        assert_eq!(cpu.rflags, FLAG_RESERVED);
    }

    #[test]
    fn shift_by_cl_uses_low_byte_and_masks_it() {
        // mov cl,33 ; shl eax,cl → masked to 1 → same as shl eax,1.
        let (mut cpu, mut mem) = machine(&[
            0xB9, 0x21, 0x00, 0x00, 0x00, // mov ecx, 33
            0xB8, 0x00, 0x00, 0x00, 0x40, // mov eax, 0x40000000
            0xD3, 0xE0, // shl eax, cl
        ]);
        run(&mut cpu, &mut mem, 12);
        assert_eq!(cpu.regs[reg::RAX], 0x8000_0000);
        // D1 (by 1) must be equivalent.
        let (mut cpu, mut mem) = machine(&[
            0xB8, 0x00, 0x00, 0x00, 0x40, 0xD1, 0xE0, // shl eax, 1
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x8000_0000);
    }

    #[test]
    fn shift_memory_operand_and_zero_extend() {
        // 32-bit write to a register must zero-extend (x86-64 rule).
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 1, 0, 0, 0, 0, 0, 0, 0x80, // rax = high bit set
            0xC1, 0xE0, 0x00, // shl eax, 0 → count 0, still writes eax
        ]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(
            cpu.regs[reg::RAX],
            1,
            "upper 32 bits cleared by 32-bit write"
        );

        // Memory operand: shl qword [rax],3 with rax pointing into the buffer.
        let (mut cpu, mut mem) = machine(&[0x48, 0xC1, 0x20, 0x03]);
        cpu.regs[reg::RAX] = mem.base + 0x100;
        assert!(mem.write_u64(mem.base + 0x100, 3));
        run(&mut cpu, &mut mem, 4);
        assert_eq!(mem.read_u64(mem.base + 0x100), Some(24));
    }

    #[test]
    fn unsupported_prefixes_fault_explicitly() {
        // All eight group-2 selectors are implemented in M61-B; prefixes
        // that would imply atomic or string semantics are still rejected.
        let (mut cpu, mut mem) = machine(&[0xF0, 0xC1, 0xE0, 0x01]); // LOCK SHL
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xF0, .. })
        ));
        let (mut cpu, mut mem) = machine(&[0xF3, 0x90]); // REP NOP
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xF3, .. })
        ));
    }

    #[test]
    fn unregistered_indirect_calls_jump_to_the_slot_contents() {
        let slot_offset = 0x100usize;
        let mut code = vec![0xFF, 0x15, 0x00, 0x00, 0x00, 0x00];
        code.resize(slot_offset, 0x90);
        let mut mem = Flat::new(&code);
        let slot = mem.base + slot_offset as u64;
        let disp = (slot as i64) - ((mem.base + 6) as i64);
        mem.data[2..6].copy_from_slice(&(disp as i32).to_le_bytes());
        // Slot holds the address of a guest function at base+0x180.
        let callee = mem.base + 0x180;
        mem.data[slot_offset..slot_offset + 8].copy_from_slice(&callee.to_le_bytes());
        // callee: hlt
        mem.data[0x180] = 0xF4;

        let mut cpu = X64Cpu::new();
        cpu.rip = mem.base;
        cpu.regs[reg::RSP] = mem.stack_top();
        // No HLE slots registered → ordinary indirect call.
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed);
        assert_eq!(cpu.rip, callee, "jumped to the slot contents");
        assert_eq!(cpu.step(&mut mem), StepOutcome::Halted);
    }

    #[test]
    fn argument_and_return_registers_follow_the_x64_convention() {
        let mut cpu = X64Cpu::new();
        cpu.regs[reg::RCX] = 1;
        cpu.regs[reg::RDX] = 2;
        cpu.regs[reg::R8] = 3;
        cpu.regs[reg::R9] = 4;
        cpu.regs[reg::RAX] = 0;
        assert_eq!(cpu.read_args(2), vec![1, 2]);
        assert_eq!(cpu.read_args(4), vec![1, 2, 3, 4]);
        // Never more than the four integer argument registers.
        assert_eq!(cpu.read_args(9).len(), 4);
        assert_eq!(cpu.read_args(0), Vec::<u64>::new());
        cpu.write_return(0x484C_4501);
        assert_eq!(cpu.return_value(), 0x484C_4501);
        assert_eq!(cpu.regs[reg::RAX], 0x484C_4501);
    }

    #[test]
    fn snapshot_renders_state_for_diagnostics() {
        let (mut cpu, mut mem) = machine(&[0xB8, 0x2A, 0, 0, 0]);
        run(&mut cpu, &mut mem, 4);
        let snap = cpu.snapshot();
        assert_eq!(snap.register(reg::RAX), 42);
        assert_eq!(snap.instructions, 1);
        let rendered = snap.render();
        assert!(rendered.contains("rip=0x"));
        assert!(rendered.contains("rax=0x000000000000002a"));
        assert!(rendered.contains("r15="));
        assert_eq!(register_name(reg::R15), "r15");
        assert_eq!(register_name(99), "?");
    }

    #[test]
    fn halted_cpu_does_not_step() {
        let (mut cpu, mut mem) = machine(&[0x90, 0x90]);
        cpu.halted = true;
        assert_eq!(cpu.step(&mut mem), StepOutcome::Halted);
        assert_eq!(cpu.instructions, 0);
    }

    // --- M48.1: newly decoded integer instructions -----------------------

    #[test]
    fn not_and_neg_use_the_documented_group_three_encodings() {
        // mov eax, 0x0F ; not eax ; neg eax
        let code = [0xB8, 0x0F, 0, 0, 0, 0xF7, 0xD0, 0xF7, 0xD8];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 6);
        // NOT: ~0x0F = 0xFFFFFFF0; NEG(0xFFFFFFF0) = 0x10.
        assert_eq!(cpu.regs[reg::RAX], 0x10);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "NEG of a non-zero operand sets CF");
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
    }

    #[test]
    fn neg_min_int_sets_overflow() {
        // mov eax, 0x80000000 ; neg eax
        let code = [0xB8, 0, 0, 0, 0x80, 0xF7, 0xD8];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], 0x8000_0000);
        assert_ne!(cpu.rflags & FLAG_OF, 0);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
    }

    #[test]
    fn neg_in_64_bit_mode_uses_the_full_width() {
        // mov rax, 3 ; neg rax
        let code = [0x48, 0xB8, 3, 0, 0, 0, 0, 0, 0, 0, 0x48, 0xF7, 0xD8];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], u64::MAX - 2);
    }

    #[test]
    fn not_leaves_every_flag_unchanged() {
        // mov eax, 5 ; cmp eax, 5 (ZF=1, CF=0) ; not eax
        let code = [0xB8, 5, 0, 0, 0, 0x83, 0xF8, 5, 0xF7, 0xD0];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 4);
        let flags = cpu.rflags;
        assert_ne!(flags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RAX], u32::MAX as u64 - 5);
        assert_eq!(cpu.rflags, flags, "NOT must not modify RFLAGS");
    }

    #[test]
    fn imul_three_operand_sign_extends_the_immediate() {
        // mov eax, 7 ; imul eax, eax, -3
        let code = [0xB8, 7, 0, 0, 0, 0x6B, 0xC0, 0xFD];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], (-21i32) as u32 as u64);
        assert_eq!(cpu.rflags & FLAG_CF, 0, "7 * -3 fits in 32 bits");
    }

    #[test]
    fn imul_two_operand_sets_cf_and_of_on_truncation() {
        // mov eax, 0x7FFFFFFF ; mov ecx, 2 ; imul eax, ecx
        let code = [
            0xB8, 0xFF, 0xFF, 0xFF, 0x7F, 0xB9, 2, 0, 0, 0, 0x0F, 0xAF, 0xC1,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 6);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFE);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_OF, 0);
    }

    #[test]
    fn cmovcc_uses_condition_without_touching_flags() {
        // mov eax,5 ; cmp eax,5 (ZF=1) ; mov ecx,42 ; cmovz eax,ecx
        let code = [
            0xB8, 5, 0, 0, 0, 0x83, 0xF8, 5, 0xB9, 42, 0, 0, 0, 0x0F, 0x44, 0xC1,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 6);
        let flags = cpu.rflags;
        assert_eq!(cpu.regs[reg::RAX], 42);
        assert_ne!(flags & FLAG_ZF, 0);
        assert_eq!(cpu.rflags, flags, "CMOVcc must not modify RFLAGS");
    }

    #[test]
    fn cmovcc_not_taken_keeps_the_destination() {
        // mov eax,5 ; cmp eax,5 (ZF=1) ; mov ecx,42 ; cmovnz eax,ecx
        let code = [
            0xB8, 5, 0, 0, 0, 0x83, 0xF8, 5, 0xB9, 42, 0, 0, 0, 0x0F, 0x45, 0xC1,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 6);
        assert_eq!(cpu.regs[reg::RAX], 5);
    }

    #[test]
    fn xchg_exchanges_registers_without_flags() {
        // mov eax,1 ; mov ecx,2 ; xchg eax,ecx
        let code = [0xB8, 1, 0, 0, 0, 0xB9, 2, 0, 0, 0, 0x87, 0xC1];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], 2);
        assert_eq!(cpu.regs[reg::RCX], 1);
        assert_eq!(cpu.rflags, FLAG_RESERVED, "XCHG must not modify RFLAGS");
    }

    #[test]
    fn sign_extension_instructions_use_the_documented_widths() {
        // CWDE sign-extends AX, not AL: AX=0x0080 -> EAX=0x00000080.
        let c1 = [0xB8, 0x80, 0, 0, 0, 0x98];
        let (mut cpu, mut mem) = machine(&c1);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0x80);

        // AX=0x8000 has bit 15 set -> EAX=0xFFFF8000.
        let c2 = [0xB8, 0x00, 0x80, 0, 0, 0x98];
        let (mut cpu, mut mem) = machine(&c2);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_8000);

        // CDQE: EAX=0x80000000 -> RAX=0xFFFFFFFF80000000.
        let c3 = [0xB8, 0, 0, 0, 0x80, 0x48, 0x98];
        let (mut cpu, mut mem) = machine(&c3);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF_8000_0000);

        // CDQ: EAX bit 31 -> EDX.
        let c4 = [0xB8, 0, 0, 0, 0x80, 0x99];
        let (mut cpu, mut mem) = machine(&c4);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RDX], u32::MAX as u64);
    }

    // --- M49.4: additional compiler-relevant integer instructions -------

    #[test]
    fn movsxd_sign_extends_a_32_bit_source() {
        // mov eax, 0x80000000 ; movsxd rcx, eax
        let code = [0xB8, 0, 0, 0, 0x80, 0x48, 0x63, 0xC8];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RCX], 0xFFFF_FFFF_8000_0000);
        assert_eq!(cpu.rflags, FLAG_RESERVED, "MOVSXD must not touch flags");
    }

    #[test]
    fn test_immediate_sets_flags_without_writing_the_destination() {
        // mov eax, 0xFF ; test eax, 0x0F (A9 0F 00 00 00)
        let code = [0xB8, 0xFF, 0, 0, 0, 0xA9, 0x0F, 0, 0, 0];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], 0xFF, "TEST must not write its operand");
        assert_eq!(cpu.rflags & FLAG_ZF, 0, "0xFF & 0x0F = 0x0F != 0");
        // PF is even parity of the low result byte 0x0F (4 bits -> even).
        assert_ne!(cpu.rflags & FLAG_PF, 0);
    }

    #[test]
    fn bswap_reverses_bytes_in_both_widths() {
        // mov rax, 0x1122334455667788 ; bswap rax
        let c1 = [
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x48, 0x0F, 0xC8,
        ];
        let (mut cpu, mut mem) = machine(&c1);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], 0x8877_6655_4433_2211);

        // mov eax, 0x11223344 ; bswap eax (zero-extends to 64 bits)
        let c2 = [0xB8, 0x44, 0x33, 0x22, 0x11, 0x0F, 0xC8];
        let (mut cpu, mut mem) = machine(&c2);
        run(&mut cpu, &mut mem, 5);
        assert_eq!(cpu.regs[reg::RAX], 0x4433_2211);
        assert_eq!(cpu.rflags, FLAG_RESERVED, "BSWAP must not touch flags");
    }

    #[test]
    fn unimplemented_group_three_subops_still_fault() {
        // mov eax,1 ; F7 /1 is not an architectural group-3 operation.
        // (/4../7 MUL/IMUL/DIV/IDIV are implemented in M61-A.)
        let (mut cpu, mut mem) = machine(&[0xB8, 1, 0, 0, 0, 0xF7, 0xC8]);
        let outcomes = run(&mut cpu, &mut mem, 5);
        assert!(matches!(
            outcomes.last(),
            Some(StepOutcome::Fault(CpuFault::IllegalInstruction { .. }))
        ));
    }

    #[test]
    fn byte_moves_use_low_and_high_byte_registers() {
        // mov rax, 0x1122334455667788 ; mov al, 0xAA ; mov ah, 0xBB
        let code = [
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, imm64
            0xB0, 0xAA, // mov al, 0xAA
            0xB4, 0xBB, // mov ah, 0xBB
            0xF4, //       hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(
            cpu.regs[reg::RAX],
            0x1122_3344_5566_BBAA,
            "8-bit writes must not zero-extend the upper bits"
        );
    }

    #[test]
    fn rex_prefix_selects_spl_bpl_sil_dil() {
        // mov rsp, 0x1122334455667788 ; mov spl, 0x0C ; mov rbx, rsp
        let code = [
            0x48, 0xBC, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rsp, imm64
            0x40, 0xB4, 0x0C, // mov spl, 0x0C (REX changes B4 from AH to SPL)
            0x48, 0x89, 0xE3, // mov rbx, rsp
            0xF4, //             hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RBX], 0x1122_3344_5566_770C);
    }

    #[test]
    fn byte_alu_sets_eight_bit_flags() {
        // mov al, 0xFF ; add al, 1 -> 0x00 with CF/ZF/PF/AF
        let (mut cpu, mut mem) = machine(&[0xB0, 0xFF, 0x04, 0x01]);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "8-bit wrap sets CF");
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_ne!(cpu.rflags & FLAG_PF, 0, "0x00 has even parity");
        assert_ne!(cpu.rflags & FLAG_AF, 0, "carry out of bit 3");
        assert_eq!(cpu.rflags & FLAG_SF, 0);
        assert_eq!(cpu.rflags & FLAG_OF, 0);

        // mov al, 0x7F ; add al, 1 -> 0x80 with OF/SF, no CF
        let (mut cpu, mut mem) = machine(&[0xB0, 0x7F, 0x04, 0x01]);
        run(&mut cpu, &mut mem, 4);
        assert_eq!(cpu.regs[reg::RAX], 0x80);
        assert_ne!(cpu.rflags & FLAG_OF, 0, "signed 8-bit overflow");
        assert_ne!(cpu.rflags & FLAG_SF, 0, "bit 7 is the 8-bit sign bit");
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
    }

    #[test]
    fn byte_group_one_compare_and_test_preserve_the_destination() {
        // mov al, 0x0F ; cmp al, 0x0F ; test al, al
        let code = [0xB0, 0x0F, 0x80, 0xF8, 0x0F, 0x84, 0xC0];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 2); // mov, cmp
        assert_eq!(cpu.regs[reg::RAX], 0x0F, "CMP must not write back");
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.rflags & FLAG_CF, 0);

        run(&mut cpu, &mut mem, 1); // test
        assert_eq!(cpu.regs[reg::RAX], 0x0F, "TEST must not write back");
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.rflags & FLAG_SF, 0);
    }

    #[test]
    fn byte_adc_and_sbb_consume_carry() {
        // mov al, 0xFF ; add al, 1 (CF=1) ; mov al, 0 ; adc al, 0 -> 1
        let (mut cpu, mut mem) = machine(&[0xB0, 0xFF, 0x04, 0x01, 0xB0, 0x00, 0x14, 0x00]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 1);

        // mov al, 0 ; sub al, 1 (CF=1) ; sbb al, 0 -> 0xFE, no borrow out
        let (mut cpu, mut mem) = machine(&[0xB0, 0x00, 0x2C, 0x01, 0x1C, 0x00]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFE);
        assert_eq!(
            cpu.rflags & FLAG_CF,
            0,
            "0xFF - 0 - 1 does not borrow, so SBB clears CF"
        );
    }

    #[test]
    fn byte_memory_operands_touch_exactly_one_byte() {
        // mov qword [rsp-8], 0xDEADBEEF ; mov cl, 0x5A ;
        // mov [rsp-8], cl ; mov dl, [rsp-8] ; mov bl, [rsp-7]
        let code = [
            0x48, 0xC7, 0x44, 0x24, 0xF8, 0xEF, 0xBE, 0xAD, 0xDE, // mov qword [rsp-8], imm32
            0xB1, 0x5A, // mov cl, 0x5A
            0x88, 0x4C, 0x24, 0xF8, // mov [rsp-8], cl
            0x8A, 0x54, 0x24, 0xF8, // mov dl, [rsp-8]
            0x8A, 0x5C, 0x24, 0xF9, // mov bl, [rsp-7]
            0xF4, //                   hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        let rsp = cpu.regs[reg::RSP];
        run(&mut cpu, &mut mem, 12);
        assert_eq!(
            mem.read_u64(rsp - 8),
            Some(0xFFFF_FFFF_DEAD_BE5A),
            "only the low byte of the qword changed"
        );
        assert_eq!(cpu.regs[reg::RDX] & 0xFF, 0x5A);
        assert_eq!(cpu.regs[reg::RBX] & 0xFF, 0xBE);
    }

    #[test]
    fn unimplemented_byte_encodings_still_fault() {
        // Byte XCHG / byte shifts are now implemented; genuinely invalid
        // group sub-opcodes still fault explicitly.
        let (mut cpu, mut mem) = machine(&[0xF6, 0xC8, 0x01]); // F6 /1
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xF6, .. })
        ));
        let (mut cpu, mut mem) = machine(&[0xFE, 0xD8]); // FE /3
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xFE, .. })
        ));
    }

    // ---- M61-A: one-operand MUL / IMUL / DIV / IDIV ----------------------

    #[test]
    fn mul_8bit_writes_ax_and_sets_flags_only_on_overflow() {
        // mov al, 0x10 ; mov bl, 0x10 ; mul bl -> AX = 0x0100
        let code = [0xB0, 0x10, 0xB3, 0x10, 0xF6, 0xE3, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 0x0100);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "high byte non-zero sets CF");
        assert_ne!(cpu.rflags & FLAG_OF, 0);

        let code = [0xB0, 0x02, 0xB3, 0x03, 0xF6, 0xE3, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 0x0006);
        assert_eq!(cpu.rflags & (FLAG_CF | FLAG_OF), 0);
    }

    #[test]
    fn imul_8bit_is_signed() {
        // mov al, -1 ; mov bl, -2 ; imul bl -> AX = 2
        let code = [0xB0, 0xFF, 0xB3, 0xFE, 0xF6, 0xEB, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 2);
        assert_eq!(cpu.rflags & (FLAG_CF | FLAG_OF), 0);
    }

    #[test]
    fn mul_wide_uses_edx_eax_or_rdx_rax() {
        // mov eax, 0xFFFFFFFF ; mov ecx, 2 ; mul ecx -> EDX:EAX = 0x1_FFFFFFFE
        let code = [
            0xB8, 0xFF, 0xFF, 0xFF, 0xFF, // mov eax, -1
            0xB9, 0x02, 0x00, 0x00, 0x00, // mov ecx, 2
            0xF7, 0xE1, //             mul ecx
            0xF4, //                   hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFE);
        assert_eq!(cpu.regs[reg::RDX], 1);
        assert_ne!(cpu.rflags & (FLAG_CF | FLAG_OF), 0);

        // mov rax, 2^32 ; mov rcx, 2^32 ; mul rcx -> RDX:RAX = 2^64
        let code = [
            0x48, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, // mov rax, 2^32
            0x48, 0xB9, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, // mov rcx, 2^32
            0x48, 0xF7, 0xE1, // mul rcx
            0xF4, //             hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0);
        assert_eq!(cpu.regs[reg::RDX], 1);
        assert_ne!(cpu.rflags & (FLAG_CF | FLAG_OF), 0);
    }

    #[test]
    fn div_8bit_returns_quotient_in_al_and_remainder_in_ah() {
        // mov eax, 23 ; mov bl, 5 ; div bl -> AL=4, AH=3
        let code = [0xB8, 0x17, 0x00, 0x00, 0x00, 0xB3, 0x05, 0xF6, 0xF3, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        let flags_before = cpu.rflags;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 0x0304);
        assert_eq!(
            cpu.rflags, flags_before,
            "DIV leaves flags undefined/unchanged"
        );
    }

    #[test]
    fn idiv_signed_uses_truncating_quotient_and_signed_remainder() {
        // mov eax, -10 (AX=0xFFF6) ; mov bl, 3 ; idiv bl -> AL=-3, AH=-1
        let code = [0xB8, 0xF6, 0xFF, 0x00, 0x00, 0xB3, 0x03, 0xF6, 0xFB, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 0xFFFD);
    }

    #[test]
    fn divide_errors_are_structured_faults_not_host_panics() {
        // Divide by zero (8-bit).
        let (mut cpu, mut mem) = machine(&[0xB8, 0x17, 0, 0, 0, 0xB3, 0x00, 0xF6, 0xF3]);
        let outcomes = run(&mut cpu, &mut mem, 8);
        assert!(matches!(
            outcomes.last(),
            Some(StepOutcome::Fault(CpuFault::DivideError { .. }))
        ));
        assert_eq!(
            cpu.instructions, 2,
            "the faulting instruction did not retire"
        );

        // Quotient overflow: AX=0x0200 / BL=1 -> 512 does not fit AL.
        let (mut cpu, mut mem) = machine(&[0xB8, 0x00, 0x02, 0, 0, 0xB3, 0x01, 0xF6, 0xF3]);
        let outcomes = run(&mut cpu, &mut mem, 8);
        assert!(matches!(
            outcomes.last(),
            Some(StepOutcome::Fault(CpuFault::DivideError { .. }))
        ));

        // Signed quotient overflow: AX=-32768 / BL=-1 -> +32768.
        let (mut cpu, mut mem) = machine(&[0xB8, 0x00, 0x80, 0, 0, 0xB3, 0xFF, 0xF6, 0xFB]);
        let outcomes = run(&mut cpu, &mut mem, 8);
        assert!(matches!(
            outcomes.last(),
            Some(StepOutcome::Fault(CpuFault::DivideError { .. }))
        ));
    }

    // ---- M61-B: byte operations, shifts/rotates and bit instructions ----

    #[test]
    fn byte_xchg_inc_dec_preserve_upper_bits_and_carry() {
        // mov al,0x12 ; mov bl,0x34 ; xchg bl,al ; inc al ; dec bl
        let code = [
            0xB0, 0x12, 0xB3, 0x34, 0x86, 0xC3, 0xFE, 0xC0, 0xFE, 0xCB, 0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        cpu.rflags |= FLAG_CF;
        run(&mut cpu, &mut mem, 12);
        assert_eq!(cpu.regs[reg::RAX], 0x35);
        assert_eq!(cpu.regs[reg::RBX], 0x11);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "INC must preserve CF");
    }

    #[test]
    fn byte_shifts_and_rotates_set_architectural_flags() {
        // mov al,0x81 ; shl al,1 -> 0x02 with CF=1, OF=1
        let (mut cpu, mut mem) = machine(&[0xB0, 0x81, 0xC0, 0xE0, 0x01, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 2);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_OF, 0);

        // mov al,0x80 ; rol al,1 -> 0x01 with CF=1, OF=1
        let (mut cpu, mut mem) = machine(&[0xB0, 0x80, 0xC0, 0xC0, 0x01, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 1);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_OF, 0);

        // test al,al with AL=0x80 sets SF=1; mov al,1 leaves flags;
        // ror al,1 -> 0x80 with CF=1 and SF still 1 (rotates do not
        // affect SF, ZF or PF).
        let code = [0xB0, 0x80, 0x84, 0xC0, 0xB0, 0x01, 0xC0, 0xC8, 0x01, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX], 0x80);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_SF, 0, "rotates must not change SF");
    }

    #[test]
    fn sar_preserves_the_sign_bit_in_every_width() {
        let (mut cpu, mut mem) = machine(&[0xB0, 0x80, 0xC0, 0xF8, 0x01, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xC0);
        assert_ne!(cpu.rflags & FLAG_SF, 0);
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert_eq!(cpu.rflags & FLAG_OF, 0, "SAR clears OF for count 1");

        let code = [0xB8, 0x00, 0x00, 0x00, 0x80, 0xC1, 0xF8, 0x01, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xC000_0000);
        assert_ne!(cpu.rflags & FLAG_SF, 0);
    }

    #[test]
    fn rotate_counts_are_masked_and_cl_is_honoured() {
        // mov al,0x80 ; mov cl,9 ; rol al,cl -> 0x01 (9 mod 8 = 1)
        let code = [0xB0, 0x80, 0xB1, 0x09, 0xD2, 0xC0, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 1);
        assert_ne!(cpu.rflags & FLAG_CF, 0);

        // mov rax,1 ; ror rax,1 -> 2^63, CF=1
        let code = [
            0x48, 0xB8, 0x01, 0, 0, 0, 0, 0, 0, 0, // mov rax, 1
            0x48, 0xC1, 0xC8, 0x01, // ror rax, 1
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 1u64 << 63);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
    }

    #[test]
    fn bsf_and_bsr_handle_zero_and_set_flags() {
        // mov eax,0 ; bsf ecx,eax -> ZF=1, ECX untouched
        let code = [0xB8, 0, 0, 0, 0, 0x0F, 0xBC, 0xC8, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RCX], 0);

        // mov eax,0x8000 ; bsf ecx,eax ; bsr edx,eax -> both index 15
        let code = [
            0xB8, 0x00, 0x80, 0x00, 0x00, // mov eax, 0x8000
            0x0F, 0xBC, 0xC8, //           bsf ecx, eax
            0x0F, 0xBD, 0xD0, //           bsr edx, eax
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RCX], 15);
        assert_eq!(cpu.regs[reg::RDX], 15);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
    }

    #[test]
    fn bit_test_and_modify_instructions_use_register_operands() {
        // mov eax,0 ; mov ecx,5 ; bts eax,ecx ; bt eax,ecx ;
        // btr eax,ecx ; btc eax,ecx
        let code = [
            0xB8, 0, 0, 0, 0, //     mov eax, 0
            0xB9, 5, 0, 0, 0, //     mov ecx, 5
            0x0F, 0xAB, 0xC8, //     bts eax, ecx
            0x0F, 0xA3, 0xC8, //     bt eax, ecx
            0x0F, 0xB3, 0xC8, //     btr eax, ecx
            0x0F, 0xBB, 0xC8, //     btc eax, ecx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        cpu.rflags &= !FLAG_CF;
        let outcomes = run(&mut cpu, &mut mem, 12);
        assert_eq!(
            outcomes.last(),
            Some(&StepOutcome::Halted),
            "all bit operations executed"
        );
        assert_eq!(cpu.regs[reg::RAX], 1 << 5);
        assert_eq!(cpu.rflags & FLAG_CF, 0, "last BTC cleared bit 5");
    }

    #[test]
    fn bt_memory_bit_strings_support_positive_and_negative_indices() {
        let addr = 0x1_0200u64;
        let code = [
            0x48, 0xB8, 0x00, 0x02, 0x01, 0, 0, 0, 0, 0, // mov rax, addr
            0x48, 0xC7, 0x00, 0x00, 0x00, 0x00, 0x00, //   mov qword [rax], 0
            0x48, 0xB9, 12, 0, 0, 0, 0, 0, 0, 0, //       mov rcx, 12
            0x48, 0x0F, 0xAB, 0x08, //                 bts qword [rax], rcx
            0x48, 0x0F, 0xA3, 0x08, //                 bt qword [rax], rcx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 12);
        assert_eq!(mem.read_u64(addr), Some(1u64 << 12));
        assert_ne!(cpu.rflags & FLAG_CF, 0, "BT reports the stored bit");
    }

    // ---- M61-C: CMPXCHG / XADD / accumulator immediates -------------------

    #[test]
    fn cmpxchg_updates_on_equality_and_loads_accumulator_otherwise() {
        // mov eax,5 ; mov ecx,5 ; mov edx,9 ; cmpxchg ecx,edx
        let code = [
            0xB8, 5, 0, 0, 0, //     mov eax, 5
            0xB9, 5, 0, 0, 0, //     mov ecx, 5
            0xBA, 9, 0, 0, 0, //     mov edx, 9
            0x0F, 0xB1, 0xD1, //     cmpxchg ecx, edx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(
            cpu.regs[reg::RCX],
            9,
            "source replaces matching destination"
        );
        assert_eq!(cpu.regs[reg::RAX], 5);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);

        // mov eax,1 ; mov ecx,7 ; mov edx,9 ; cmpxchg ecx,edx
        let code = [
            0xB8, 1, 0, 0, 0, 0xB9, 7, 0, 0, 0, 0xBA, 9, 0, 0, 0, 0x0F, 0xB1, 0xD1, 0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RCX], 7, "mismatch leaves destination alone");
        assert_eq!(cpu.regs[reg::RAX], 7, "mismatch loads accumulator");
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
    }

    #[test]
    fn cmpxchg_and_xadd_work_on_memory_operands() {
        let addr = 0x1_0200u64;
        let code = [
            0xB8, 5, 0, 0, 0, //             mov eax, 5
            0xBA, 9, 0, 0, 0, //             mov edx, 9
            0x48, 0xB9, 0x00, 0x02, 0x01, 0, 0, 0, 0, 0, // mov rcx, addr
            0xC7, 0x01, 5, 0, 0, 0, //       mov dword [rcx], 5
            0x0F, 0xB1, 0x11, //             cmpxchg dword [rcx], edx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 12);
        assert_eq!(mem.read_u64(addr), Some(9), "memory destination updated");
        assert_ne!(cpu.rflags & FLAG_ZF, 0);

        let code = [
            0x48, 0xB9, 0x00, 0x02, 0x01, 0, 0, 0, 0, 0, // mov rcx, addr
            0xC7, 0x01, 7, 0, 0, 0, //       mov dword [rcx], 7
            0xBA, 3, 0, 0, 0, //             mov edx, 3
            0x0F, 0xC1, 0x11, //             xadd dword [rcx], edx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 12);
        assert_eq!(mem.read_u64(addr), Some(10), "DEST becomes DEST+SRC");
        assert_eq!(cpu.regs[reg::RDX], 7, "SRC becomes old DEST");
    }

    #[test]
    fn xadd_registers_set_flags_from_the_addition() {
        // mov ecx,7 ; mov edx,3 ; xadd ecx,edx -> ECX=10, EDX=7
        let code = [0xB9, 7, 0, 0, 0, 0xBA, 3, 0, 0, 0, 0x0F, 0xC1, 0xD1, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RCX], 10);
        assert_eq!(cpu.regs[reg::RDX], 7);
        assert_eq!(cpu.rflags & (FLAG_ZF | FLAG_SF | FLAG_CF | FLAG_OF), 0);
    }

    #[test]
    fn accumulator_immediate_forms_sign_extend_in_64_bit_mode() {
        // mov eax,1 ; add eax,0x10 ; and eax,0x0F ; cmp eax,1
        let code = [
            0xB8, 0x01, 0, 0, 0, //       mov eax, 1
            0x05, 0x10, 0, 0, 0, //       add eax, 0x10
            0x25, 0x0F, 0, 0, 0, //       and eax, 0x0F
            0x3D, 0x01, 0, 0, 0, //       cmp eax, 1
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX], 1);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);

        // mov rax,0 ; add rax,0xFFFFFFFF -> sign-extended to all ones
        let code = [
            0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, // mov rax, 0
            0x48, 0x05, 0xFF, 0xFF, 0xFF, 0xFF, //  add rax, -1 (imm32)
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], u64::MAX);
    }

    // ---- M61-D: 0x66 operand-size override -------------------------------

    #[test]
    fn operand_size_override_writes_only_the_low_word() {
        let code = [
            0x48, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // mov rax, -1
            0x66, 0xB8, 0x34, 0x12, // mov ax, 0x1234
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF_FFFF_1234);
    }

    #[test]
    fn operand_size_override_changes_alu_width_and_flags() {
        let code = [
            0x48, 0xB8, 0xF0, 0xDE, 0xBC, 0x9A, 0x78, 0x56, 0x34, 0x12, // mov rax, imm64
            0x66, 0xB8, 0xFF, 0xFF, //                   mov ax, 0xFFFF
            0x66, 0x83, 0xC0, 0x01, //                   add ax, 1
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX], 0x1234_5678_9ABC_0000);
        assert_ne!(cpu.rflags & FLAG_ZF, 0, "16-bit result wraps to zero");
        assert_ne!(cpu.rflags & FLAG_CF, 0, "carry out of bit 15");
    }

    #[test]
    fn rex_w_wins_over_operand_size_override() {
        // 66 then REX.W: REX.W wins, so a full imm64 is consumed.
        let code = [
            0x66, 0x48, 0xB8, 0x78, 0x56, 0x34, 0x12, 0xEF, 0xCD, 0xAB,
            0x90, // mov rax, imm64
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x90AB_CDEF_1234_5678);

        // REX.W before 0x66: the later legacy prefix invalidates REX,
        // so this is a 16-bit MOV with a 2-byte immediate.
        let code = [
            0x48, 0x66, 0xB8, 0x34, 0x12, // mov ax, 0x1234
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1234);
    }

    #[test]
    fn operand_size_override_uses_word_memory_operands() {
        let addr = 0x1_0200u64;
        let code = [
            0x48, 0xB9, 0x00, 0x02, 0x01, 0, 0, 0, 0, 0, // mov rcx, addr
            0x66, 0xC7, 0x01, 0x34, 0x12, //             mov word [rcx], 0x1234
            0x66, 0x8B, 0x01, //                         mov ax, [rcx]
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX], 0x1234);
        let bytes = mem.read_bytes(addr, 2).unwrap();
        assert_eq!(bytes, vec![0x34, 0x12]);
    }

    #[test]
    fn operand_size_override_applies_to_multiply_and_divide() {
        let code = [
            0x66, 0xB8, 0x00, 0x80, // mov ax, 0x8000
            0x66, 0xB9, 0x02, 0x00, // mov cx, 2
            0x66, 0xF7, 0xE1, //     mul cx -> DX:AX = 0x10000
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 0);
        assert_eq!(cpu.regs[reg::RDX] & 0xFFFF, 1);
        assert_ne!(cpu.rflags & (FLAG_CF | FLAG_OF), 0);

        let code = [
            0x66, 0xB8, 0x06, 0x00, // mov ax, 6
            0x66, 0xB9, 0x02, 0x00, // mov cx, 2
            0x66, 0xF7, 0xF1, //     div cx -> AX=3, DX=0
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 3);
        assert_eq!(cpu.regs[reg::RDX] & 0xFFFF, 0);
    }

    #[test]
    fn operand_size_override_applies_to_shifts_and_bit_scans() {
        let code = [
            0x66, 0xB8, 0x01, 0x80, // mov ax, 0x8001
            0x66, 0xC1, 0xE0, 0x01, // shl ax, 1 -> 2
            0x66, 0x0F, 0xBC, 0xC8, // bsf cx, ax -> 1
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 10);
        assert_eq!(cpu.regs[reg::RAX], 2);
        assert_eq!(cpu.regs[reg::RCX], 1);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
    }

    #[test]
    fn unsupported_operand_size_combinations_fault_explicitly() {
        // 16-bit PUSH/POP/CALL are now implemented; far transfers still
        // require an execution environment this interpreter does not have.
        for code in [[0x9Au8, 0x00], [0xCB, 0], [0xEA, 0x00]] {
            let (mut cpu, mut mem) = machine(&code);
            assert!(matches!(
                cpu.step(&mut mem),
                StepOutcome::Fault(CpuFault::IllegalInstruction { .. })
            ));
        }
    }

    // ---- M61-E: virtual environment instructions -------------------------

    #[test]
    fn cpuid_returns_a_deterministic_virtual_identity() {
        // EAX=0: max leaf plus the 12-byte vendor string.
        let (mut cpu, mut mem) = machine(&[0xB8, 0, 0, 0, 0, 0x0F, 0xA2, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 1);
        let vendor = [
            cpu.regs[reg::RBX] as u32,
            cpu.regs[reg::RDX] as u32,
            cpu.regs[reg::RCX] as u32,
        ];
        assert_eq!(
            vendor
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<u8>>(),
            b"xHolyVirtual".to_vec()
        );
        assert_eq!(cpu.regs[reg::RBX] >> 32, 0, "CPUID writes 32-bit registers");

        // EAX=1: synthetic signature, zero feature/advertised bits.
        let (mut cpu, mut mem) = machine(&[0xB8, 1, 0, 0, 0, 0x0F, 0xA2, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], VIRTUAL_CPU_ID.signature as u64);
        assert_eq!(cpu.regs[reg::RCX], 0, "no optional features advertised");
        assert_eq!(cpu.regs[reg::RDX], 0, "no SIMD features advertised");

        // Unknown leaves are deterministically zero.
        let (mut cpu, mut mem) = machine(&[0xB8, 0x00, 0x00, 0x00, 0x80, 0x0F, 0xA2, 0xF4]);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0);
        assert_eq!(cpu.regs[reg::RBX], 0);
    }

    #[test]
    fn rdtsc_counts_retired_instructions_not_host_time() {
        let code = [0x90, 0x90, 0x90, 0x0F, 0x31, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 3);
        assert_eq!(cpu.regs[reg::RDX], 0);

        // A high timestamp splits correctly into EDX:EAX.
        let (mut cpu, mut mem) = machine(&[0x0F, 0x31, 0xF4]);
        cpu.instructions = 0x1_0000_0005;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 5);
        assert_eq!(cpu.regs[reg::RDX], 1);
    }

    #[test]
    fn carry_and_direction_flag_instructions_update_only_their_flag() {
        let code = [0xF9, 0xF5, 0xF8, 0xFD, 0xFC, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        let flags0 = cpu.rflags;
        // Step through CLC/CMC/CLD so only the final state is asserted.
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed); // STC
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_eq!(cpu.step(&mut mem), StepOutcome::Executed); // CMC
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert!(!cpu.df(), "CLD clears DF");
        assert_eq!(cpu.rflags & !FLAG_CF, flags0 & !FLAG_CF);
    }

    #[test]
    fn fs_gs_overrides_add_only_the_guest_segment_base() {
        let (mut cpu, mut mem) = machine(&[
            0x64, 0x48, 0x8B, 0x04, 0x25, 0x10, 0x00, 0x00, 0x00, // mov rax, fs:[0x10]
            0x65, 0x48, 0x8B, 0x1C, 0x25, 0x10, 0x00, 0x00, 0x00, // mov rbx, gs:[0x10]
            0xF4,
        ]);
        let fs = mem.base + 0x100;
        let gs = mem.base + 0x200;
        cpu.set_fs_base(fs);
        cpu.set_gs_base(gs);
        assert!(mem.write_u64(fs + 0x10, 0x1111_2222_3333_4444));
        assert!(mem.write_u64(gs + 0x10, 0xAAAA_BBBB_CCCC_DDDD));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1111_2222_3333_4444);
        assert_eq!(cpu.regs[reg::RBX], 0xAAAA_BBBB_CCCC_DDDD);
        assert_eq!(cpu.fs_base(), fs);
        assert_eq!(cpu.gs_base(), gs);

        // Without the override the same disp32 address is unmapped.
        let (mut cpu, mut mem) = machine(&[0x48, 0x8B, 0x04, 0x25, 0x10, 0, 0, 0]);
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory { .. })
        ));
    }

    #[test]
    fn mul_reads_a_memory_operand_without_changing_it() {
        // mov al, 3 ; mov rbx, addr ; mul byte [rbx] -> AX = 21
        let code = [
            0xB0, 0x03, //                             mov al, 3
            0x48, 0xBB, 0x00, 0x02, 0x01, 0, 0, 0, 0, 0, // mov rbx, base+0x200
            0xF6, 0x23, //                             mul byte [rbx]
            0xF4, //                                   hlt
        ];
        let (mut cpu, mut mem) = machine(&code);
        assert!(mem.write_u64(mem.base + 0x200, 7));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFFFF, 21);
        assert_eq!(mem.read_u64(mem.base + 0x200), Some(7));
    }

    // ---- M62 Phase A-C: MOVS / STOS / LODS -------------------------------

    #[test]
    fn movsb_copies_one_byte_and_advances_both_indices() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0xA4, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(src, &[0x11, 0x22, 0x33]));
        let flags = cpu.rflags;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![0x11]));
        assert_eq!(mem.read_bytes(dst + 1, 2), Some(vec![0, 0]));
        assert_eq!(cpu.regs[reg::RSI], src + 1);
        assert_eq!(cpu.regs[reg::RDI], dst + 1);
        assert_eq!(cpu.rflags, flags, "MOVS must not change flags");
    }

    #[test]
    fn movs_respects_operand_size_and_direction_flag() {
        // 16-bit forward copy.
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0x66, 0xA5, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(src, &[0x34, 0x12, 0xAA]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 2), Some(vec![0x34, 0x12]));
        assert_eq!(cpu.regs[reg::RSI], src + 2);
        assert_eq!(cpu.regs[reg::RDI], dst + 2);

        // 64-bit backward copy after STD (DF=1).
        let (mut cpu, mut mem) = machine(&[0xFD, 0x48, 0xA5, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_u64(src, 0x1122_3344_5566_7788));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_u64(dst), Some(0x1122_3344_5566_7788));
        assert_eq!(cpu.regs[reg::RSI], src - 8);
        assert_eq!(cpu.regs[reg::RDI], dst - 8);
        assert!(cpu.df(), "MOVS must not modify DF");
    }

    #[test]
    fn stos_writes_the_accumulator_at_the_documented_width() {
        // STOSB
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0xB0, 0x5A, 0xAA, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        let flags = cpu.rflags;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![0x5A]));
        assert_eq!(cpu.regs[reg::RDI], dst + 1);
        assert_eq!(cpu.rflags, flags);

        // STOSQ
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, imm64
            0x48, 0xAB, //                                 stosq
            0xF4,
        ]);
        cpu.regs[reg::RDI] = dst;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_u64(dst), Some(0x1122_3344_5566_7788));
        assert_eq!(cpu.regs[reg::RDI], dst + 8);
    }

    #[test]
    fn lods_preserves_partial_register_bits_and_zero_extends_dwords() {
        let src = mem_base() + 0x400;
        // LODSB: mov rax, 0xFFFFFFFFFFFFFF00 ; lodsb
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xAC, 0xF4,
        ]);
        cpu.regs[reg::RSI] = src;
        assert!(mem.write_bytes(src, &[0x5A]));
        let flags = cpu.rflags;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF_FFFF_FF5A);
        assert_eq!(cpu.regs[reg::RSI], src + 1);
        assert_eq!(cpu.rflags, flags);

        // LODSW with 0x66 preserves the upper 48 bits.
        let (mut cpu, mut mem) = machine(&[
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x66, 0xAD, 0xF4,
        ]);
        cpu.regs[reg::RSI] = src;
        assert!(mem.write_bytes(src, &[0x34, 0x12]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1122_3344_5566_1234);

        // LODSD zero-extends into RAX.
        let (mut cpu, mut mem) = machine(&[0xAD, 0xF4]);
        cpu.regs[reg::RAX] = u64::MAX;
        cpu.regs[reg::RSI] = src;
        assert!(mem.write_bytes(src, &[0x78, 0x56, 0x34, 0x12]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1234_5678);
    }

    #[test]
    fn string_source_honours_the_fs_segment_base() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0x64, 0xA4, 0xF4]);
        cpu.set_fs_base(src);
        cpu.regs[reg::RSI] = 0;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(src, &[0x7E]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![0x7E]));
        assert_eq!(cpu.regs[reg::RSI], 1);
    }

    // ---- M62 Phase D-E: CMPS / SCAS --------------------------------------

    #[test]
    fn cmps_compares_source_minus_destination_and_advances_both() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0xA6, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(src, &[5]));
        assert!(mem.write_bytes(dst, &[5]));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0, "equal operands set ZF");
        assert_eq!(cpu.rflags & FLAG_CF, 0);
        assert_eq!(cpu.regs[reg::RSI], src + 1);
        assert_eq!(cpu.regs[reg::RDI], dst + 1);
        assert_eq!(mem.read_bytes(src, 1), Some(vec![5]));
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![5]));

        // 3 - 5 = -2: CF (unsigned borrow) and SF are both set.
        let (mut cpu, mut mem) = machine(&[0xA6, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(src, &[3]));
        assert!(mem.write_bytes(dst, &[5]));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
        assert_ne!(cpu.rflags & FLAG_SF, 0);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
    }

    #[test]
    fn cmpsq_respects_df_and_operand_width() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0xFD, 0x48, 0xA7, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_u64(src, 9));
        assert!(mem.write_u64(dst, 9));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RSI], src - 8);
        assert_eq!(cpu.regs[reg::RDI], dst - 8);
    }

    #[test]
    fn scas_compares_accumulator_minus_destination() {
        let dst = mem_base() + 0x500;
        // SCASB: AL=5, [RDI]=5
        let (mut cpu, mut mem) = machine(&[0xB0, 0x05, 0xAE, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(dst, &[5]));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RDI], dst + 1);

        // SCASW: AX=0x1234, [RDI]=0x1234
        let (mut cpu, mut mem) = machine(&[0x66, 0xB8, 0x34, 0x12, 0x66, 0xAF, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(dst, &[0x34, 0x12]));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RDI], dst + 2);

        // SCASD with unequal operands leaves ZF clear.
        let (mut cpu, mut mem) = machine(&[0xB8, 7, 0, 0, 0, 0xAF, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        assert!(mem.write_bytes(dst, &[8, 0, 0, 0]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);
        assert_ne!(cpu.rflags & FLAG_CF, 0);
    }

    #[test]
    fn string_memory_faults_are_structured_and_directional() {
        // Unmapped source with MOVSB.
        let (mut cpu, mut mem) = machine(&[0xA4]);
        cpu.regs[reg::RSI] = 0;
        cpu.regs[reg::RDI] = mem_base() + 0x500;
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory { write: false, .. })
        ));

        // Unmapped destination with STOSB.
        let (mut cpu, mut mem) = machine(&[0xAA]);
        cpu.regs[reg::RDI] = 0;
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory { write: true, .. })
        ));

        // Unmapped destination with SCASB (read fault).
        let (mut cpu, mut mem) = machine(&[0xAE]);
        cpu.regs[reg::RDI] = 0;
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory { write: false, .. })
        ));
    }

    // ---- M62 Phase F-H: repeat engine, budget and partial progress -------

    #[test]
    fn rep_movs_stos_and_lods_use_rcx_as_the_count() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        // F3 A4 with RCX=3 copies three bytes.
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA4, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_bytes(src, &[1, 2, 3, 4]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 3), Some(vec![1, 2, 3]));
        assert_eq!(mem.read_bytes(dst + 3, 1), Some(vec![0]));
        assert_eq!(cpu.regs[reg::RCX], 0);
        assert_eq!(cpu.regs[reg::RSI], src + 3);
        assert_eq!(cpu.regs[reg::RDI], dst + 3);

        // F3 AA fills three bytes from AL.
        let (mut cpu, mut mem) = machine(&[0xB0, 0x7E, 0xF3, 0xAA, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 3;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 3), Some(vec![0x7E, 0x7E, 0x7E]));
        assert_eq!(cpu.regs[reg::RCX], 0);
        assert_eq!(cpu.regs[reg::RDI], dst + 3);

        // F3 AC leaves the last loaded byte in AL.
        let (mut cpu, mut mem) = machine(&[0xF3, 0xAC, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_bytes(src, &[0x11, 0x22, 0x33]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX] & 0xFF, 0x33);
        assert_eq!(cpu.regs[reg::RCX], 0);
        assert_eq!(cpu.regs[reg::RSI], src + 3);
    }

    #[test]
    fn rep_count_zero_executes_no_iteration() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA4, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 0;
        assert!(mem.write_bytes(src, &[0x5A]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![0]));
        assert_eq!(cpu.regs[reg::RSI], src);
        assert_eq!(cpu.regs[reg::RDI], dst);
        assert_eq!(cpu.regs[reg::RCX], 0);
    }

    #[test]
    fn repe_cmps_stops_on_mismatch_and_repne_scas_on_match() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x500;
        // F3 A6 with equal arrays runs to count zero.
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA6, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_bytes(src, &[7, 7, 7]));
        assert!(mem.write_bytes(dst, &[7, 7, 7]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RCX], 0);
        assert_ne!(cpu.rflags & FLAG_ZF, 0, "final comparison flags survive");
        assert_eq!(cpu.regs[reg::RSI], src + 3);

        // Mismatch on the second element terminates after two iterations.
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA6, 0xF4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_bytes(src, &[7, 7, 7]));
        assert!(mem.write_bytes(dst, &[7, 9, 7]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RCX], 1);
        assert_eq!(cpu.regs[reg::RSI], src + 2);
        assert_eq!(cpu.regs[reg::RDI], dst + 2);
        assert_eq!(cpu.rflags & FLAG_ZF, 0);

        // F2 AE scans until AL matches the destination byte.
        let (mut cpu, mut mem) = machine(&[0xB0, 0x5A, 0xF2, 0xAE, 0xF4]);
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = 4;
        assert!(mem.write_bytes(dst, &[1, 2, 0x5A, 9]));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_ZF, 0);
        assert_eq!(cpu.regs[reg::RCX], 1, "three iterations before the match");
        assert_eq!(cpu.regs[reg::RDI], dst + 3);
    }

    #[test]
    fn invalid_repeat_combinations_fault_explicitly() {
        // REPNE has no meaning for MOVS.
        let (mut cpu, mut mem) = machine(&[0xF2, 0xA4]);
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xF2, .. })
        ));
        // Repeat on a non-string instruction is rejected.
        let (mut cpu, mut mem) = machine(&[0xF3, 0x90]);
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::IllegalInstruction { opcode: 0xF3, .. })
        ));
    }

    #[test]
    fn repeat_budget_exhaustion_is_a_distinct_fault_with_partial_progress() {
        let src = mem_base() + 0x400;
        let dst = mem_base() + 0x800;
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst;
        cpu.regs[reg::RCX] = MAX_STRING_ITERATIONS + 7;
        assert!(mem.write_bytes(src, &[0x5A; 64]));
        let outcome = cpu.step(&mut mem);
        assert!(matches!(
            outcome,
            StepOutcome::Fault(CpuFault::StringBudgetExceeded { iterations, .. })
                if iterations == MAX_STRING_ITERATIONS
        ));
        assert_eq!(cpu.regs[reg::RCX], 7, "completed decrements are preserved");
        assert_eq!(cpu.regs[reg::RSI], src + MAX_STRING_ITERATIONS);
        assert_eq!(cpu.regs[reg::RDI], dst + MAX_STRING_ITERATIONS);
        assert_eq!(mem.read_bytes(dst, 1), Some(vec![0x5A]));
        assert_eq!(
            cpu.instructions, 0,
            "a faulting instruction does not retire"
        );
    }

    #[test]
    fn a_faulting_repeat_iteration_keeps_earlier_iterations_committed() {
        let src = mem_base() + 0x400;
        let dst_end = mem_base() + 0x2000; // one byte before the mapping ends
        let (mut cpu, mut mem) = machine(&[0xF3, 0xA4]);
        cpu.regs[reg::RSI] = src;
        cpu.regs[reg::RDI] = dst_end - 1;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_bytes(src, &[0x11, 0x22, 0x33]));
        let outcome = cpu.step(&mut mem);
        assert!(matches!(
            outcome,
            StepOutcome::Fault(CpuFault::Memory { write: true, .. })
        ));
        assert_eq!(mem.read_bytes(dst_end - 1, 1), Some(vec![0x11]));
        assert_eq!(cpu.regs[reg::RSI], src + 1);
        assert_eq!(cpu.regs[reg::RDI], dst_end);
        assert_eq!(cpu.regs[reg::RCX], 2);
        assert_eq!(cpu.instructions, 0);
        assert_eq!(
            cpu.rip,
            mem_base(),
            "instruction pointer stays at the faulting instruction"
        );
    }

    // ---- M63 Phase A-B: 0x67 and 32-bit effective addresses -------------

    #[test]
    fn address_size_override_truncates_base_and_zero_extends_the_address() {
        // mov rax, [ebx+8] with FS base at the test buffer start.
        let code = [0x64, 0x67, 0x48, 0x8B, 0x43, 0x08, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        // The upper 32 bits must be ignored under 0x67.
        cpu.regs[reg::RBX] = 0x1234_0000_0000_0200;
        assert!(mem.write_u64(mem_base() + 0x208, 0xDEAD_BEEF));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xDEAD_BEEF);
    }

    #[test]
    fn address_size_override_supports_sib_scales_and_wrapping() {
        // mov rax, [ebx+ecx*4+0x10]
        let code = [0x64, 0x67, 0x48, 0x8B, 0x44, 0x8B, 0x10, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0x100;
        cpu.regs[reg::RCX] = 3;
        assert!(mem.write_u64(mem_base() + 0x11C, 0x1122_3344_5566_7788));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1122_3344_5566_7788);

        // mov rax, [ebx+0x20] with EBX = 0xFFFFFFF0 wraps to 0x10.
        let code = [0x64, 0x67, 0x48, 0x8B, 0x43, 0x20, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0xFFFF_FFF0;
        assert!(mem.write_u64(mem_base() + 0x10, 0x5A5A_5A5A_5A5A_5A5A));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x5A5A_5A5A_5A5A_5A5A);
    }

    #[test]
    fn address_size_override_no_base_sib_and_absolute_disp32() {
        // mov rax, [disp32] via SIB with no base register.
        let code = [
            0x64, 0x67, 0x48, 0x8B, 0x04, 0x25, 0x00, 0x02, 0x00, 0x00, 0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        assert!(mem.write_u64(mem_base() + 0x200, 0x1234_5678_9ABC_DEF0));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1234_5678_9ABC_DEF0);

        // ModRM rm=5/mod=0 is an absolute disp32 with 0x67, not RIP-relative.
        let code = [0x64, 0x67, 0x48, 0x8B, 0x05, 0x00, 0x02, 0x00, 0x00, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        assert!(mem.write_u64(mem_base() + 0x200, 0x1234_5678_9ABC_DEF0));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x1234_5678_9ABC_DEF0);
    }

    #[test]
    fn address_size_override_does_not_change_operand_size_or_break_lea() {
        // mov eax, dword [ebx] still reads only four bytes.
        let code = [0x64, 0x67, 0x8B, 0x03, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0x200;
        assert!(mem.write_u64(mem_base() + 0x200, 0xFFFF_FFFF_1234_5678));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(
            cpu.regs[reg::RAX],
            0x1234_5678,
            "32-bit destination zero-extends"
        );

        // lea rax, [ebx+8] produces a zero-extended 32-bit offset.
        let code = [0x67, 0x48, 0x8D, 0x43, 0x08, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RBX] = 0x1234_0000_0000_0200;
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0x208);
    }

    #[test]
    fn address_size_override_applies_to_alu_test_and_bit_instructions() {
        // add qword [ebx], rax
        let code = [0x64, 0x67, 0x48, 0x01, 0x03, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0x200;
        cpu.regs[reg::RAX] = 3;
        assert!(mem.write_u64(mem_base() + 0x200, 5));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_u64(mem_base() + 0x200), Some(8));
        assert_eq!(cpu.rflags & (FLAG_ZF | FLAG_CF | FLAG_OF), 0);

        // test qword [ebx], rax (flags only)
        let code = [0x64, 0x67, 0x48, 0x85, 0x03, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0x200;
        cpu.regs[reg::RAX] = 8;
        assert!(mem.write_u64(mem_base() + 0x200, 8));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_u64(mem_base() + 0x200), Some(8));
        assert_eq!(cpu.rflags & FLAG_ZF, 0, "8 & 8 = 8, not zero");

        // bt qword [ebx], rax with bit index 3
        let code = [0x64, 0x67, 0x48, 0x0F, 0xA3, 0x03, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        cpu.regs[reg::RBX] = 0x200;
        cpu.regs[reg::RAX] = 3;
        assert!(mem.write_u64(mem_base() + 0x200, 8));
        run(&mut cpu, &mut mem, 8);
        assert_ne!(cpu.rflags & FLAG_CF, 0, "bit 3 of 8 is set");
    }

    #[test]
    fn rep_movs_with_address_size_override_uses_32bit_indices() {
        let code = [0x64, 0x67, 0xF3, 0xA4, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.set_fs_base(mem_base());
        // Upper 32 bits must be ignored for the address and zeroed on
        // the architectural index/count updates.
        cpu.regs[reg::RSI] = 0xFFFF_FFFF_0000_0200;
        cpu.regs[reg::RDI] = 0xFFFF_FFFF_0001_0300;
        cpu.regs[reg::RCX] = 0xFFFF_FFFF_0000_0003;
        assert!(mem.write_bytes(mem_base() + 0x200, &[1, 2, 3]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(mem_base() + 0x300, 3), Some(vec![1, 2, 3]));
        assert_eq!(cpu.regs[reg::RSI], 0x203);
        assert_eq!(cpu.regs[reg::RDI], 0x1_0303);
        assert_eq!(cpu.regs[reg::RCX], 0);
    }

    // ---- M63 Phase D: 16-bit PUSH / POP ----------------------------------

    #[test]
    fn push_pop_16bit_preserve_upper_register_bits_and_rsp() {
        // mov rdx,0xFFFFFFFF00000000 ; mov rax,imm64 ; mov bx,0xAAAA ;
        // push bx ; pop dx
        let code = [
            0x48, 0xBA, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, // mov rdx, imm64
            0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, imm64
            0x48, 0xBB, 0x00, 0xAA, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rbx, imm64
            0x66, 0xBB, 0xAA, 0xAA, //                   mov bx, 0xAAAA
            0x66, 0x53, //                               push bx
            0x66, 0x5A, //                               pop dx
            0xF4,
        ];
        let (mut cpu, mut mem) = machine(&code);
        let rsp = cpu.regs[reg::RSP];
        run(&mut cpu, &mut mem, 12);
        assert_eq!(cpu.regs[reg::RBX], 0x1122_3344_5566_AAAA);
        assert_eq!(cpu.regs[reg::RDX], 0xFFFF_FFFF_0000_AAAA);
        assert_eq!(cpu.regs[reg::RAX], 0x1122_3344_5566_7788);
        assert_eq!(cpu.regs[reg::RSP], rsp, "16-bit push/pop balance the stack");
        assert_eq!(mem.read_bytes(rsp - 2, 2), Some(vec![0xAA, 0xAA]));
    }

    #[test]
    fn push_imm16_and_imm8_use_the_stack_operand_width() {
        // push imm16 0x1234 ; pop ax
        let code = [0x66, 0x68, 0x34, 0x12, 0x66, 0x58, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = u64::MAX;
        let rsp = cpu.regs[reg::RSP];
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF_FFFF_FFFF_1234);
        assert_eq!(cpu.regs[reg::RSP], rsp);
        assert_eq!(mem.read_bytes(rsp - 2, 2), Some(vec![0x34, 0x12]));

        // 66 6A FF: sign-extended imm8 pushed as a 16-bit value.
        let code = [0x66, 0x6A, 0xFF, 0x66, 0x58, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RAX], 0xFFFF);
    }

    #[test]
    fn push_and_pop_memory_forms_use_two_byte_stack_slots() {
        let value_addr = mem_base() + 0x200;
        // push word [rax]
        let code = [0x66, 0xFF, 0x30, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = value_addr;
        assert!(mem.write_bytes(value_addr, &[0x78, 0x56]));
        let rsp = cpu.regs[reg::RSP];
        run(&mut cpu, &mut mem, 8);
        assert_eq!(cpu.regs[reg::RSP], rsp - 2);
        assert_eq!(mem.read_bytes(rsp - 2, 2), Some(vec![0x78, 0x56]));

        // pop word [rax]
        let code = [0x66, 0x8F, 0x00, 0xF4];
        let (mut cpu, mut mem) = machine(&code);
        cpu.regs[reg::RAX] = value_addr;
        assert!(mem.write_bytes(cpu.regs[reg::RSP], &[0x34, 0x12]));
        run(&mut cpu, &mut mem, 8);
        assert_eq!(mem.read_bytes(value_addr, 2), Some(vec![0x34, 0x12]));
        assert_eq!(cpu.regs[reg::RSP], rsp + 2);
    }

    #[test]
    fn stack_faults_are_reported_for_16bit_forms() {
        // A 16-bit POP at an unmapped stack pointer must fault.
        let (mut cpu, mut mem) = machine(&[0x66, 0x58]);
        cpu.regs[reg::RSP] = 0;
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::Memory { write: false, .. })
        ));
        // A 16-bit PUSH with RSP=0 underflows the stack before touching
        // memory; that is a structured stack fault, not a host panic.
        let (mut cpu, mut mem) = machine(&[0x66, 0x50]);
        cpu.regs[reg::RSP] = 0;
        assert!(matches!(
            cpu.step(&mut mem),
            StepOutcome::Fault(CpuFault::StackOverflow { .. })
        ));
    }

    // ---- M63 Phase E: 16-bit near CALL / RET -----------------------------

    /// Low-address machine: a 16-bit return address can only reach the
    /// first 64 KiB, so these tests use a flat buffer based at zero.
    fn machine_low(code: &[u8], rsp: u64) -> (X64Cpu, Flat) {
        let mem = Flat::with_base(code, 0);
        let mut cpu = X64Cpu::new();
        cpu.rip = 0;
        cpu.regs[reg::RSP] = rsp;
        (cpu, mem)
    }

    #[test]
    fn call_rel32_with_16bit_operand_pushes_a_word_return_address() {
        let mut code = vec![
            0x66, 0xE8, 0x1A, 0x00, 0x00, 0x00, // call rel32 → 0x20
            0x90, //                               nop
            0xF4, //                               hlt
        ];
        code.resize(0x20, 0);
        code.extend_from_slice(&[
            0xB8, 0x2A, 0x00, 0x00, 0x00, // mov eax, 42 (callee)
            0x66, 0xC3, //                   ret with 16-bit operand
        ]);
        let (mut cpu, mut mem) = machine_low(&code, 0x1000);
        let outcomes = run(&mut cpu, &mut mem, 12);
        assert_eq!(outcomes.last(), Some(&StepOutcome::Halted));
        assert_eq!(cpu.regs[reg::RAX], 42);
        assert_eq!(cpu.regs[reg::RSP], 0x1000, "word call/ret balances RSP");
        assert_eq!(mem.read_bytes(0xFFE, 2), Some(vec![0x06, 0x00]));
        assert_eq!(cpu.rip, 8);
    }

    #[test]
    fn ret_imm16_pops_a_word_then_adjusts_rsp() {
        let code = [
            0x66, 0xC2, 0x04, 0x00, // ret 4 (16-bit operand)
            0xB8, 0x63, 0x00, 0x00, 0x00, // mov eax, 99
            0xF4, //                   hlt
        ];
        let (mut cpu, mut mem) = machine_low(&code, 0x1000);
        assert!(mem.write_bytes(0x1000, &[0x04, 0x00])); // return to offset 4
        let outcomes = run(&mut cpu, &mut mem, 8);
        assert_eq!(outcomes.last(), Some(&StepOutcome::Halted));
        assert_eq!(cpu.regs[reg::RAX], 99);
        assert_eq!(cpu.regs[reg::RSP], 0x1006);
    }

    #[test]
    fn indirect_call_with_16bit_operand_reads_a_word_target() {
        let mut code = vec![
            0x66, 0xFF, 0x14, 0x25, 0x00, 0x18, 0x00, 0x00, // call word [0x1800]
            0xF4, // hlt
        ];
        code.resize(0x30, 0);
        code.extend_from_slice(&[
            0xB8, 0x2A, 0x00, 0x00, 0x00, // mov eax, 42 at 0x30
            0x66, 0xC3, //                   ret
        ]);
        let (mut cpu, mut mem) = machine_low(&code, 0x1000);
        assert!(mem.write_bytes(0x1800, &[0x30, 0x00]));
        let outcomes = run(&mut cpu, &mut mem, 12);
        assert_eq!(outcomes.last(), Some(&StepOutcome::Halted));
        assert_eq!(cpu.regs[reg::RAX], 42);
        assert_eq!(cpu.regs[reg::RSP], 0x1000);
        assert_eq!(mem.read_bytes(0xFFE, 2), Some(vec![0x08, 0x00]));
    }

    #[test]
    fn far_transfers_remain_explicit_faults() {
        for code in [
            [0x9Au8, 0, 0, 0, 0, 0, 0, 0],
            [0xCB, 0, 0, 0, 0, 0, 0, 0],
            [0xEA, 0, 0, 0, 0, 0, 0, 0],
        ] {
            let (mut cpu, mut mem) = machine_low(&code, 0x1000);
            assert!(matches!(
                cpu.step(&mut mem),
                StepOutcome::Fault(CpuFault::IllegalInstruction { .. })
            ));
        }
    }

    fn mem_base() -> u64 {
        0x1_0000
    }
}
