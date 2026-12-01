//! Controlled native x64 execution foundation (M66).
//!
//! This module is a **test harness backend**, not a Xbox PE execution
//! engine. It executes only deliberately constructed machine-code programs
//! whose behavior is also reproducible by the bounded x86-64 interpreter.
//! The interpreter stays the default backend; native execution must be
//! requested explicitly and is used only for programs in the supported
//! native subset.
//!
//! No XCL code or design detail is used here. The allocation/protection
//! code is written independently from public Win32/POSIX APIs.

use crate::core::cpu::x64::{reg, X64Cpu};
use crate::core::hle::runtime::{DispatchStatus, HleRuntime, HleValue, MAX_HLE_ARGS};
use crate::core::hle::xmem::{XMEM_HEAP_BASE, XMEM_HEAP_SIZE};
use crate::core::memory::{regions, GuestAccess, GuestMemory, GuestMemoryFault, GuestMemoryMap};
use crate::core::native::CodePageState;
use std::ffi::c_void;

/// Explicit backend selection. The interpreter remains the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    Interpreter,
    Native,
}

/// The small, closed set of programs this harness understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestProgramKind {
    /// `mov eax, imm32; add eax, imm32; halt/return`.
    AddImmediate,
    /// `xor eax, eax; add eax, imm32; halt/return`.
    ZeroThenAdd,
    /// `mov byte [pointer], imm8; mov eax, imm32; halt/return`.
    WriteByteViaPointer,
    /// A deliberately unsupported program used to verify fallback.
    DeliberatelyUnsupported,
}

/// A known-safe synthetic program with one representation per backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestProgram {
    pub kind: TestProgramKind,
    pub initial: u32,
    pub addend: u32,
    pub value: u8,
    pub result: u32,
    /// When true, the program metadata is malformed and must be rejected
    /// before any executable memory is allocated.
    pub invalid_metadata: bool,
}

impl TestProgram {
    pub fn add_immediate(initial: u32, addend: u32) -> Self {
        Self {
            kind: TestProgramKind::AddImmediate,
            initial,
            addend,
            value: 0,
            result: 0,
            invalid_metadata: false,
        }
    }

    pub fn zero_then_add(addend: u32) -> Self {
        Self {
            kind: TestProgramKind::ZeroThenAdd,
            initial: 0,
            addend,
            value: 0,
            result: 0,
            invalid_metadata: false,
        }
    }

    pub fn write_byte(value: u8, result: u32) -> Self {
        Self {
            kind: TestProgramKind::WriteByteViaPointer,
            initial: 0,
            addend: 0,
            value,
            result,
            invalid_metadata: false,
        }
    }

    /// `0F 0B` (UD2) is intentionally outside the native subset.
    pub fn deliberately_unsupported() -> Self {
        Self {
            kind: TestProgramKind::DeliberatelyUnsupported,
            initial: 0,
            addend: 0,
            value: 0,
            result: 0,
            invalid_metadata: false,
        }
    }

    pub fn uses_memory(&self) -> bool {
        self.kind == TestProgramKind::WriteByteViaPointer
    }

    /// Interpreter bytes use `RAX` as the implicit pointer for the memory
    /// form and `HLT` as the deterministic terminator.
    pub fn interpreter_bytes(&self) -> Vec<u8> {
        match self.kind {
            TestProgramKind::AddImmediate => {
                let mut b = vec![0xB8];
                b.extend_from_slice(&self.initial.to_le_bytes());
                b.push(0x05);
                b.extend_from_slice(&self.addend.to_le_bytes());
                b.push(0xF4);
                b
            }
            TestProgramKind::ZeroThenAdd => {
                let mut b = vec![0x31, 0xC0, 0x05];
                b.extend_from_slice(&self.addend.to_le_bytes());
                b.push(0xF4);
                b
            }
            TestProgramKind::WriteByteViaPointer => {
                let mut b = vec![0xC6, 0x00, self.value, 0xB8];
                b.extend_from_slice(&self.result.to_le_bytes());
                b.push(0xF4);
                b
            }
            TestProgramKind::DeliberatelyUnsupported => vec![0x0F, 0x0B],
        }
    }

    /// Native bytes use the host C ABI's first integer argument register
    /// for the pointer form and `RET` to return RAX to the harness.
    pub fn native_bytes(&self) -> Vec<u8> {
        if self.invalid_metadata {
            return Vec::new();
        }
        match self.kind {
            TestProgramKind::AddImmediate => {
                let mut b = vec![0xB8];
                b.extend_from_slice(&self.initial.to_le_bytes());
                b.push(0x05);
                b.extend_from_slice(&self.addend.to_le_bytes());
                b.push(0xC3);
                b
            }
            TestProgramKind::ZeroThenAdd => {
                let mut b = vec![0x31, 0xC0, 0x05];
                b.extend_from_slice(&self.addend.to_le_bytes());
                b.push(0xC3);
                b
            }
            TestProgramKind::WriteByteViaPointer => {
                // Win64: first argument in RCX -> ModRM 0x01 = [RCX].
                // SysV:  first argument in RDI -> ModRM 0x07 = [RDI].
                #[cfg(target_os = "windows")]
                let modrm = 0x01u8;
                #[cfg(not(target_os = "windows"))]
                let modrm = 0x07u8;
                let mut b = vec![0xC6, modrm, self.value, 0xB8];
                b.extend_from_slice(&self.result.to_le_bytes());
                b.push(0xC3);
                b
            }
            TestProgramKind::DeliberatelyUnsupported => vec![0x0F, 0x0B],
        }
    }
}

/// Observable results. `rflags` is `None` for native execution because
/// RFLAGS is caller-clobbered across the host C ABI boundary; this is a
/// documented semantic difference, not an equivalence claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub rax: u64,
    pub rflags: Option<u64>,
    pub memory: Option<Vec<u8>>,
    pub steps: u64,
}

/// Structured failures; no host panic represents a guest failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionError {
    UnsupportedPlatform,
    AllocationFailure(String),
    ProtectionFailure(String),
    NativeFailure(String),
    InterpreterFailure(String),
    InvalidProgram,
    /// Empty or malformed HLE module/symbol.
    InvalidHleTarget(&'static str),
    /// HLE argument count exceeds the ABI limit or has the wrong shape.
    InvalidHleArguments,
    /// An argument lies outside every guest address window.
    InvalidGuestAddress(u64),
    /// The HLE dispatch did not produce a trace record.
    HleDispatchNotRecorded,
    /// A guest memory policy violation, converted from `GuestMemoryFault`.
    GuestMemory(GuestMemoryFault),
}

impl From<GuestMemoryFault> for ExecutionError {
    fn from(fault: GuestMemoryFault) -> Self {
        ExecutionError::GuestMemory(fault)
    }
}

/// Structured result of a native-to-HLE boundary call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeHleResult {
    pub status: DispatchStatus,
    pub value: Option<u64>,
}

/// Minimal backend interface. Both implementations use the same result
/// type; neither duplicates HLE dispatch logic.
pub trait ExecutionBackend {
    fn supports(&self, program: &TestProgram) -> bool;
    fn execute(
        &self,
        program: &TestProgram,
        buffer: &mut [u8],
    ) -> Result<ExecutionResult, ExecutionError>;
}

/// The existing bounded interpreter, exposed as the reference backend.
pub struct InterpreterBackend;

impl ExecutionBackend for InterpreterBackend {
    fn supports(&self, _program: &TestProgram) -> bool {
        true
    }

    fn execute(
        &self,
        program: &TestProgram,
        buffer: &mut [u8],
    ) -> Result<ExecutionResult, ExecutionError> {
        const BASE: u64 = 0x1000;
        const DATA: u64 = BASE + 0x100;
        let code = program.interpreter_bytes();
        if code.is_empty() || code.len() > 0x100 {
            return Err(ExecutionError::InvalidProgram);
        }
        let mut mem = TestMemory {
            base: BASE,
            data: vec![0u8; 0x200],
        };
        mem.data[..code.len()].copy_from_slice(&code);
        let mut cpu = X64Cpu::new();
        cpu.rip = BASE;
        if program.uses_memory() {
            cpu.regs[reg::RAX] = DATA;
        }
        for _ in 0..16 {
            let outcome = cpu.step(&mut mem);
            if outcome != crate::core::cpu::x64::StepOutcome::Executed {
                break;
            }
        }
        if cpu.halted {
            let memory = if program.uses_memory() {
                Some(
                    mem.read_bytes(DATA, buffer.len().min(1))
                        .unwrap_or_default(),
                )
            } else {
                None
            };
            Ok(ExecutionResult {
                rax: cpu.regs[reg::RAX],
                rflags: Some(cpu.rflags),
                memory,
                steps: cpu.instructions,
            })
        } else {
            Err(ExecutionError::InterpreterFailure(
                "program did not reach HLT".into(),
            ))
        }
    }
}

/// Small in-module guest memory stand-in; never exposed outside this harness.
struct TestMemory {
    base: u64,
    data: Vec<u8>,
}

impl GuestMemory for TestMemory {
    fn read_bytes(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let off = addr.checked_sub(self.base)? as usize;
        self.data
            .get(off..off.checked_add(len)?)
            .map(|s| s.to_vec())
    }

    fn write_bytes(&mut self, addr: u64, data: &[u8]) -> bool {
        let Some(off) = addr.checked_sub(self.base).map(|o| o as usize) else {
            return false;
        };
        let Some(dst) = self.data.get_mut(off..off + data.len()) else {
            return false;
        };
        dst.copy_from_slice(data);
        true
    }
}

/// One executable page allocated RW, written, then made RX before execution.
struct NativeCodePage {
    ptr: *mut u8,
    len: usize,
    state: CodePageState,
}

impl NativeCodePage {
    fn new(bytes: &[u8]) -> Result<Self, ExecutionError> {
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(ExecutionError::InvalidProgram);
        }
        let len = bytes.len();
        #[cfg(target_os = "windows")]
        let ptr = unsafe {
            const MEM_COMMIT: u32 = 0x1000;
            const MEM_RESERVE: u32 = 0x2000;
            const PAGE_READWRITE: u32 = 0x04;
            extern "system" {
                fn VirtualAlloc(
                    addr: *mut c_void,
                    size: usize,
                    allocation: u32,
                    protect: u32,
                ) -> *mut c_void;
            }
            VirtualAlloc(
                std::ptr::null_mut(),
                len,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            ) as *mut u8
        };
        #[cfg(target_os = "linux")]
        let ptr = unsafe {
            const PROT_READ: i32 = 1;
            const PROT_WRITE: i32 = 2;
            const MAP_PRIVATE: i32 = 2;
            const MAP_ANONYMOUS: i32 = 0x20;
            extern "C" {
                fn mmap(
                    addr: *mut c_void,
                    len: usize,
                    prot: i32,
                    flags: i32,
                    fd: i32,
                    offset: i64,
                ) -> *mut c_void;
            }
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            ) as *mut u8
        };
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let ptr = std::ptr::null_mut();
        if ptr.is_null() {
            return Err(ExecutionError::AllocationFailure(
                "executable page allocation failed".into(),
            ));
        }
        let mut page = Self {
            ptr,
            len,
            state: CodePageState::Writable,
        };
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), page.ptr, len);
        }
        page.make_executable()?;
        Ok(page)
    }

    fn make_executable(&mut self) -> Result<(), ExecutionError> {
        #[cfg(target_os = "windows")]
        let ok = unsafe {
            const PAGE_EXECUTE_READ: u32 = 0x20;
            extern "system" {
                fn VirtualProtect(
                    addr: *mut c_void,
                    size: usize,
                    new_protect: u32,
                    old_protect: *mut u32,
                ) -> i32;
            }
            let mut old = 0u32;
            VirtualProtect(
                self.ptr as *mut c_void,
                self.len,
                PAGE_EXECUTE_READ,
                &mut old,
            ) != 0
        };
        #[cfg(target_os = "linux")]
        let ok = unsafe {
            const PROT_READ: i32 = 1;
            const PROT_EXEC: i32 = 4;
            extern "C" {
                fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
            }
            mprotect(self.ptr as *mut c_void, self.len, PROT_READ | PROT_EXEC) == 0
        };
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let ok = false;
        if !ok {
            return Err(ExecutionError::ProtectionFailure(
                "could not make page executable".into(),
            ));
        }
        self.state = CodePageState::Executable;
        Ok(())
    }

    #[cfg(test)]
    pub fn state(&self) -> CodePageState {
        self.state
    }

    unsafe fn call(&self, arg: *mut u8) -> u64 {
        let function: extern "C" fn(*mut u8) -> u64 =
            std::mem::transmute::<*mut u8, extern "C" fn(*mut u8) -> u64>(self.ptr);
        function(arg)
    }
}

impl Drop for NativeCodePage {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        unsafe {
            const MEM_RELEASE: u32 = 0x8000;
            extern "system" {
                fn VirtualFree(addr: *mut c_void, size: usize, free_type: u32) -> i32;
            }
            let _ = VirtualFree(self.ptr as *mut c_void, 0, MEM_RELEASE);
        }
        #[cfg(target_os = "linux")]
        unsafe {
            extern "C" {
                fn munmap(addr: *mut c_void, len: usize) -> i32;
            }
            let _ = munmap(self.ptr as *mut c_void, self.len);
        }
    }
}

/// Host-ABI native backend. Only the closed `NATIVE_SUPPORTED` subset runs.
pub struct NativeBackend;

const NATIVE_SUPPORTED: [TestProgramKind; 3] = [
    TestProgramKind::AddImmediate,
    TestProgramKind::ZeroThenAdd,
    TestProgramKind::WriteByteViaPointer,
];

impl ExecutionBackend for NativeBackend {
    fn supports(&self, program: &TestProgram) -> bool {
        NATIVE_SUPPORTED.contains(&program.kind)
    }

    fn execute(
        &self,
        program: &TestProgram,
        buffer: &mut [u8],
    ) -> Result<ExecutionResult, ExecutionError> {
        if !self.supports(program) || program.invalid_metadata {
            return Err(ExecutionError::InvalidProgram);
        }
        // Validate metadata and bytes before allocating executable memory.
        let bytes = program.native_bytes();
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(ExecutionError::InvalidProgram);
        }
        let page = NativeCodePage::new(&bytes)?;
        let rax = unsafe { page.call(buffer.as_mut_ptr()) };
        let memory = if program.uses_memory() {
            Some(buffer[..1].to_vec())
        } else {
            None
        };
        Ok(ExecutionResult {
            rax,
            rflags: None,
            memory,
            steps: 1,
        })
    }
}

/// Result of an explicit backend selection and execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOutcome {
    pub mode: ExecutionMode,
    pub result: ExecutionResult,
}

/// Select a backend before executing. An unsupported native program falls
/// back to the interpreter; no speculative native fault recovery is used.
pub fn resolve_mode(requested: ExecutionMode, program: &TestProgram) -> ExecutionMode {
    match requested {
        ExecutionMode::Native if NativeBackend.supports(program) => ExecutionMode::Native,
        _ => ExecutionMode::Interpreter,
    }
}

pub fn run(
    requested: ExecutionMode,
    program: &TestProgram,
) -> Result<ExecutionOutcome, ExecutionError> {
    let mode = resolve_mode(requested, program);
    let mut buffer = [0u8; 8];
    let result = match mode {
        ExecutionMode::Interpreter => InterpreterBackend.execute(program, &mut buffer)?,
        ExecutionMode::Native => NativeBackend.execute(program, &mut buffer)?,
    };
    Ok(ExecutionOutcome { mode, result })
}

fn hle_value_to_u64(value: HleValue) -> u64 {
    match value {
        HleValue::Null => 0,
        HleValue::Unsigned(v) => v,
        HleValue::Signed(v) => v as u64,
        HleValue::Boolean(v) => u64::from(v),
    }
}

fn is_guest_word(value: u64) -> bool {
    // Small immediates (flags, counts, indexes) are not addresses.
    value <= u16::MAX as u64
        || (regions::TITLE..XMEM_HEAP_BASE).contains(&value)
        || (XMEM_HEAP_BASE..XMEM_HEAP_BASE + XMEM_HEAP_SIZE).contains(&value)
}

/// Controlled native-to-HLE transition boundary.
///
/// This is **harness-mediated**: native test code writes a call request
/// into the shared buffer, and the harness forwards it to the *existing*
/// `HleRuntime::dispatch`. It is not arbitrary guest code calling HLE and
/// is not a secure sandbox. Exactly one trace record must be produced for
/// every call, which proves that the single dispatcher was reached.
pub fn native_hle_call(
    runtime: &mut HleRuntime,
    module: &str,
    symbol: &str,
    args: &[HleValue],
) -> Result<NativeHleResult, ExecutionError> {
    if module.is_empty() {
        return Err(ExecutionError::InvalidHleTarget("empty module"));
    }
    if symbol.is_empty() {
        return Err(ExecutionError::InvalidHleTarget("empty symbol"));
    }
    if args.len() > MAX_HLE_ARGS {
        return Err(ExecutionError::InvalidHleArguments);
    }
    for arg in args {
        match *arg {
            HleValue::Unsigned(v) if !is_guest_word(v) => {
                return Err(ExecutionError::InvalidGuestAddress(v));
            }
            HleValue::Signed(v) if !is_guest_word(v as u64) => {
                return Err(ExecutionError::InvalidGuestAddress(v as u64));
            }
            HleValue::Unsigned(_) | HleValue::Signed(_) | HleValue::Boolean(_) | HleValue::Null => {
            }
        }
    }
    dispatch_checked(runtime, module, symbol, args)
}

/// Shared single-dispatch core. Both boundary variants call this; neither
/// creates a second dispatcher.
fn dispatch_checked(
    runtime: &mut HleRuntime,
    module: &str,
    symbol: &str,
    args: &[HleValue],
) -> Result<NativeHleResult, ExecutionError> {
    let before = runtime.dispatch_trace().len();
    let result = runtime.dispatch(module, symbol, args);
    if runtime.dispatch_trace().len() != before + 1 {
        return Err(ExecutionError::HleDispatchNotRecorded);
    }
    Ok(NativeHleResult {
        status: result.status,
        value: result.value.map(hle_value_to_u64),
    })
}

/// Map-aware variant of the native-to-HLE boundary. Guest pointer
/// arguments are checked against explicit permissions before dispatch.
/// Small immediates are passed through unchanged.
pub fn native_hle_call_with_map(
    runtime: &mut HleRuntime,
    map: &GuestMemoryMap,
    module: &str,
    symbol: &str,
    args: &[HleValue],
) -> Result<NativeHleResult, ExecutionError> {
    if module.is_empty() {
        return Err(ExecutionError::InvalidHleTarget("empty module"));
    }
    if symbol.is_empty() {
        return Err(ExecutionError::InvalidHleTarget("empty symbol"));
    }
    if args.len() > MAX_HLE_ARGS {
        return Err(ExecutionError::InvalidHleArguments);
    }
    for arg in args {
        let address = match *arg {
            HleValue::Unsigned(v) => Some(v),
            HleValue::Signed(v) => Some(v as u64),
            HleValue::Boolean(_) | HleValue::Null => None,
        };
        if let Some(address) = address {
            if address > u16::MAX as u64 {
                map.check(address, 8, GuestAccess::Read)?;
            }
        }
    }
    dispatch_checked(runtime, module, symbol, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_code_page_is_sealed_before_it_can_be_called() {
        let bytes = [0xB8, 0x2A, 0, 0, 0, 0xC3]; // mov eax,42 ; ret
        let page = NativeCodePage::new(&bytes).expect("RW->RX page allocated");
        assert_eq!(page.state(), CodePageState::Executable);
        assert!(!bytes.is_empty());
    }

    #[test]
    fn native_programs_are_selected_and_interpreter_is_the_default_fallback() {
        assert_eq!(
            resolve_mode(ExecutionMode::Native, &TestProgram::add_immediate(5, 7)),
            ExecutionMode::Native
        );
        assert_eq!(
            resolve_mode(
                ExecutionMode::Native,
                &TestProgram::deliberately_unsupported()
            ),
            ExecutionMode::Interpreter
        );
        assert_eq!(
            resolve_mode(ExecutionMode::Interpreter, &TestProgram::zero_then_add(3)),
            ExecutionMode::Interpreter
        );
    }

    #[test]
    fn interpreter_backend_executes_all_supported_programs() {
        let add = run(
            ExecutionMode::Interpreter,
            &TestProgram::add_immediate(5, 7),
        )
        .unwrap();
        assert_eq!(add.result.rax, 12);
        assert!(add.result.rflags.is_some());

        let zero = run(ExecutionMode::Interpreter, &TestProgram::zero_then_add(42)).unwrap();
        assert_eq!(zero.result.rax, 42);

        let write = run(
            ExecutionMode::Interpreter,
            &TestProgram::write_byte(0x5A, 9),
        )
        .unwrap();
        assert_eq!(write.result.rax, 9);
        assert_eq!(write.result.memory, Some(vec![0x5A]));
    }
}
