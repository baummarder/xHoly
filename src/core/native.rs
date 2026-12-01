//! Native x86-64 stub execution with a W^X lifecycle.
//!
//! A controlled buffer is allocated **writable and non-executable**,
//! populated, validated, sealed to **read-execute**, called through the
//! host C ABI, and released on drop. There is no RWX allocation and no
//! silent fallback if the protection transition fails.
//!
//! This is a Phase-25 foundation for synthetic stubs only. It is not an
//! Xbox PE executor and not a secure sandbox.

use std::ffi::c_void;

/// Current protection state of a native code page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodePageState {
    /// Writable, never executable.
    Writable,
    /// Executable and readable, never writable.
    Executable,
}

/// One host page managed under a strict Write-XOR-Execute lifecycle.
pub struct ExecutableMemory {
    ptr: *mut u8,
    len: usize,
    state: CodePageState,
}

impl ExecutableMemory {
    /// Allocate `len` bytes as RW (never executable).
    pub fn new(len: usize) -> Result<Self, String> {
        if len == 0 {
            return Err("zero-length executable buffer".into());
        }
        #[cfg(target_os = "windows")]
        let ptr = unsafe {
            const MEM_COMMIT: u32 = 0x1000;
            const MEM_RESERVE: u32 = 0x2000;
            const PAGE_READWRITE: u32 = 0x04;
            extern "system" {
                fn VirtualAlloc(
                    lp_address: *mut c_void,
                    dw_size: usize,
                    fl_allocation_type: u32,
                    fl_protect: u32,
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
            return Err("could not allocate native code page".into());
        }
        Ok(Self {
            ptr,
            len,
            state: CodePageState::Writable,
        })
    }

    pub fn state(&self) -> CodePageState {
        self.state
    }

    /// Copy bytes into the buffer. Only permitted before sealing.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.state != CodePageState::Writable {
            return Err("cannot write to a sealed code page".into());
        }
        if bytes.is_empty() || bytes.len() > self.len {
            return Err("guest stub exceeds executable buffer".into());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.ptr, bytes.len());
        }
        Ok(())
    }

    /// Transition RW -> RX. A failed transition leaves the page writable
    /// and is reported to the caller; the page is still freed on drop.
    pub fn seal(&mut self) -> Result<(), String> {
        if self.state == CodePageState::Executable {
            return Ok(());
        }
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
            return Err("could not make code page executable".into());
        }
        self.state = CodePageState::Executable;
        Ok(())
    }

    /// Call the first byte as `extern "C" fn() -> u64`.
    ///
    /// # Safety
    /// The sealed buffer must contain valid host x86-64 machine code.
    pub unsafe fn call(&self) -> u64 {
        assert_eq!(
            self.state,
            CodePageState::Executable,
            "calling a non-executable page is a programming error"
        );
        let function: extern "C" fn() -> u64 = std::mem::transmute(self.ptr);
        function()
    }

    /// Call the stub with one HLE callback pointer (host x86-64 ABI).
    ///
    /// # Safety
    /// The sealed buffer must contain code that calls the first-argument register.
    pub unsafe fn call_with(&self, callback: extern "C" fn() -> u64) -> u64 {
        assert_eq!(
            self.state,
            CodePageState::Executable,
            "calling a non-executable page is a programming error"
        );
        let function: extern "C" fn(extern "C" fn() -> u64) -> u64 = std::mem::transmute(self.ptr);
        function(callback)
    }
}

impl Drop for ExecutableMemory {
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

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn guest_code_runs_natively_after_wx_seal() {
        let mut memory = ExecutableMemory::new(64).expect("RW allocation");
        assert_eq!(memory.state(), CodePageState::Writable);
        // mov eax, 42 ; ret
        memory.write(&[0xB8, 42, 0, 0, 0, 0xC3]).unwrap();
        memory.seal().unwrap();
        assert_eq!(memory.state(), CodePageState::Executable);
        assert!(memory.write(&[0x90]).is_err(), "sealed pages are read-only");
        assert_eq!(unsafe { memory.call() }, 42);
    }

    #[test]
    fn oversized_stub_is_rejected_without_panic() {
        let mut memory = ExecutableMemory::new(4).unwrap();
        assert!(memory.write(&[0u8; 8]).is_err());
    }
}
