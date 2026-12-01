//! Controlled native guest runtime lifecycle (M69).
//!
//! This module connects M66–M68 into one explicit execution contract for
//! **synthetic** PE32+ test programs. It is not arbitrary Xbox PE
//! execution, not a secure sandbox, and not a complete x86-64 CPU model.
//! The interpreter remains the reference backend and fallback.

use crate::core::execution_backend::{
    native_hle_call_with_map, resolve_mode, run, ExecutionError, ExecutionMode, ExecutionResult,
    NativeHleResult, TestProgram,
};
use crate::core::hle::runtime::HleRuntime;
use crate::core::memory::{GuestAccess, GuestMemoryFault, GuestMemoryMap};

/// Guest CPU execution mode, independent of the host process mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestExecutionMode {
    Interpreter,
    Native,
}

/// Explicit lifecycle of one controlled guest run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    Created,
    Validated,
    Initialized,
    Ready,
    Running,
    Returned,
    Faulted,
    Terminated,
}

/// Guest stack description. The pointer is a guest address, never a host
/// pointer, and the native allow-list programs do not use the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuestStack {
    pub base: u64,
    pub top: u64,
    pub rsp: u64,
}

/// TLS state applied before entry execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuestTlsContext {
    pub block_addr: u64,
    pub index_addr: u64,
    pub index_value: u32,
}

/// Structured failures for the controlled guest runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestExecutionFault {
    InvalidContext(&'static str),
    InvalidTransition(LifecycleState, LifecycleState),
    InvalidEntry(u64),
    InvalidStack,
    InvalidTls,
    EntryPermission(GuestMemoryFault),
    StackPermission(GuestMemoryFault),
    TlsPermission(GuestMemoryFault),
    EntryNotAllowed,
    Backend(ExecutionError),
    GuestMemory(GuestMemoryFault),
}

impl From<ExecutionError> for GuestExecutionFault {
    fn from(error: ExecutionError) -> Self {
        match error {
            ExecutionError::GuestMemory(fault) => GuestExecutionFault::GuestMemory(fault),
            other => GuestExecutionFault::Backend(other),
        }
    }
}

/// Guest-visible CPU context. Host registers are never read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestCpuContext {
    pub regs: [u64; 16],
    pub rip: u64,
    pub rflags: u64,
    pub stack: GuestStack,
    pub mode: GuestExecutionMode,
    pub tls: Option<GuestTlsContext>,
    pub state: LifecycleState,
    pub history: Vec<LifecycleState>,
    pub fault: Option<GuestExecutionFault>,
}

impl GuestCpuContext {
    pub fn new(
        mode: GuestExecutionMode,
        entry: u64,
        stack: GuestStack,
    ) -> Result<Self, GuestExecutionFault> {
        if entry == 0 {
            return Err(GuestExecutionFault::InvalidEntry(entry));
        }
        if stack.base >= stack.top || stack.rsp < stack.base || stack.rsp > stack.top {
            return Err(GuestExecutionFault::InvalidStack);
        }
        Ok(Self {
            regs: [0; 16],
            rip: entry,
            rflags: 2, // RFLAGS bit 1 is reserved and always set.
            stack,
            mode,
            tls: None,
            state: LifecycleState::Created,
            history: vec![LifecycleState::Created],
            fault: None,
        })
    }

    fn transition(&mut self, target: LifecycleState) -> Result<(), GuestExecutionFault> {
        let allowed = matches!(
            (self.state, target),
            (LifecycleState::Created, LifecycleState::Validated)
                | (LifecycleState::Validated, LifecycleState::Initialized)
                | (LifecycleState::Initialized, LifecycleState::Ready)
                | (LifecycleState::Ready, LifecycleState::Running)
                | (LifecycleState::Running, LifecycleState::Returned)
                | (LifecycleState::Returned, LifecycleState::Running)
                | (LifecycleState::Running, LifecycleState::Faulted)
                | (LifecycleState::Created, LifecycleState::Faulted)
                | (LifecycleState::Validated, LifecycleState::Faulted)
                | (LifecycleState::Initialized, LifecycleState::Faulted)
                | (LifecycleState::Ready, LifecycleState::Faulted)
                | (LifecycleState::Faulted, LifecycleState::Terminated)
                | (LifecycleState::Returned, LifecycleState::Terminated)
        );
        if !allowed {
            return Err(GuestExecutionFault::InvalidTransition(self.state, target));
        }
        self.state = target;
        self.history.push(target);
        Ok(())
    }

    /// Validate entry, stack and TLS ranges against the M68 permission map.
    pub fn validate(
        &mut self,
        map: &GuestMemoryMap,
        code_len: usize,
        stack_len: usize,
    ) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Validated)?;
        if self.rip.checked_add(code_len as u64).is_none() {
            return Err(self.fail(GuestExecutionFault::InvalidEntry(self.rip)));
        }
        map.check(self.rip, code_len, GuestAccess::Execute)
            .map_err(GuestExecutionFault::EntryPermission)
            .map_err(|fault| self.fail(fault))?;
        if self.stack.rsp.checked_add(stack_len as u64).is_none() {
            return Err(self.fail(GuestExecutionFault::InvalidStack));
        }
        map.check(self.stack.rsp, stack_len, GuestAccess::Write)
            .map_err(GuestExecutionFault::StackPermission)
            .map_err(|fault| self.fail(fault))?;
        Ok(())
    }

    /// Apply TLS state. Must happen before `Ready`, never after entry.
    pub fn initialize(
        &mut self,
        tls: Option<GuestTlsContext>,
        map: &GuestMemoryMap,
    ) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Initialized)?;
        if let Some(tls) = tls {
            if tls.block_addr == 0 || tls.index_addr == 0 {
                return Err(self.fail(GuestExecutionFault::InvalidTls));
            }
            map.check(tls.block_addr, 8, GuestAccess::Read)
                .map_err(GuestExecutionFault::TlsPermission)
                .map_err(|fault| self.fail(fault))?;
            map.check(tls.index_addr, 4, GuestAccess::Write)
                .map_err(GuestExecutionFault::TlsPermission)
                .map_err(|fault| self.fail(fault))?;
            self.tls = Some(tls);
        }
        Ok(())
    }

    pub fn ready(&mut self) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Ready)
    }

    fn fail(&mut self, fault: GuestExecutionFault) -> GuestExecutionFault {
        self.fault = Some(fault.clone());
        fault
    }

    /// Apply a native backend result. RFLAGS is not preserved across the
    /// host C ABI boundary and stays at the initialized value.
    pub fn apply_native_result(
        &mut self,
        result: &ExecutionResult,
    ) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Running)?;
        self.regs[0] = result.rax; // RAX
        self.rflags =
            self.rflags & !0xFFFF_FFFF | (result.rflags.unwrap_or(self.rflags) & 0xFFFF_FFFF);
        self.transition(LifecycleState::Returned)
    }

    /// Apply a host-mediated HLE result to the guest context.
    /// Re-enter Running after a controlled native segment to host-mediate
    /// an HLE result. Only valid directly after a returned native segment.
    pub fn continue_with_hle(&mut self) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Running)
    }

    pub fn apply_hle_result(&mut self, result: NativeHleResult) -> Result<(), GuestExecutionFault> {
        if self.state != LifecycleState::Running {
            return Err(GuestExecutionFault::InvalidTransition(
                self.state,
                LifecycleState::Running,
            ));
        }
        self.regs[0] = result.value.unwrap_or(0);
        self.transition(LifecycleState::Returned)
    }

    pub fn fault(&mut self, fault: GuestExecutionFault) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Faulted)?;
        Err(self.fail(fault))
    }

    pub fn terminate(&mut self) -> Result<(), GuestExecutionFault> {
        self.transition(LifecycleState::Terminated)
    }
}

/// One controlled execution instance with an explicit lifecycle.
#[derive(Debug, Clone)]
pub struct ControlledExecution {
    pub context: GuestCpuContext,
    pub entry_bytes: Vec<u8>,
    pub backend: ExecutionMode,
}

impl ControlledExecution {
    pub fn new(
        context: GuestCpuContext,
        entry_bytes: Vec<u8>,
    ) -> Result<Self, GuestExecutionFault> {
        if matches!(
            context.state,
            LifecycleState::Running
                | LifecycleState::Returned
                | LifecycleState::Faulted
                | LifecycleState::Terminated
        ) {
            return Err(GuestExecutionFault::InvalidContext("context is not fresh"));
        }
        let backend = match context.mode {
            GuestExecutionMode::Interpreter => ExecutionMode::Interpreter,
            GuestExecutionMode::Native => ExecutionMode::Native,
        };
        Ok(Self {
            context,
            entry_bytes,
            backend,
        })
    }

    fn check_allowlisted_entry(&self, program: &TestProgram) -> Result<(), GuestExecutionFault> {
        let expected = if self.backend == ExecutionMode::Native {
            program.native_bytes()
        } else {
            program.interpreter_bytes()
        };
        if self.entry_bytes != expected
            || expected.last() != Some(&0xC3) && self.backend == ExecutionMode::Native
        {
            return Err(GuestExecutionFault::EntryNotAllowed);
        }
        Ok(())
    }

    /// Run a controlled native program after full setup. The program must
    /// match the validated PE entry bytes exactly.
    pub fn run_native(&mut self, program: &TestProgram) -> Result<u64, GuestExecutionFault> {
        self.check_allowlisted_entry(program)?;
        let selected = resolve_mode(self.backend, program);
        if selected != ExecutionMode::Native {
            return Err(GuestExecutionFault::Backend(ExecutionError::InvalidProgram));
        }
        let outcome = run(ExecutionMode::Native, program)?;
        self.context.apply_native_result(&outcome.result)?;
        Ok(outcome.result.rax)
    }

    /// Host-mediated native-to-HLE call followed by a controlled return.
    /// The same dispatcher is used; arbitrary guest code cannot call HLE.
    pub fn run_native_then_hle(
        &mut self,
        program: &TestProgram,
        map: &GuestMemoryMap,
        runtime: &mut HleRuntime,
        module: &str,
        symbol: &str,
        args: &[crate::core::hle::runtime::HleValue],
    ) -> Result<NativeHleResult, GuestExecutionFault> {
        let _rax = self.run_native(program)?;
        // run_native() moved the context to Returned; reopen a controlled
        // Running phase for the host-mediated return value only.
        self.context.continue_with_hle()?;
        let result = native_hle_call_with_map(runtime, map, module, symbol, args)?;
        self.context.apply_hle_result(result)?;
        Ok(result)
    }

    pub fn run_interpreter(&mut self, program: &TestProgram) -> Result<u64, GuestExecutionFault> {
        self.check_allowlisted_entry(program)?;
        let outcome = run(ExecutionMode::Interpreter, program)?;
        self.context.apply_native_result(&outcome.result)?;
        Ok(outcome.result.rax)
    }
}
