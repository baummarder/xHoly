//! Controlled guest threads, context switching and cooperative scheduling.
//!
//! Guest threads are **data**, never host threads. The scheduler is
//! cooperative and deterministic: only explicit calls change state or wake
//! a blocked thread. This is not an Xbox kernel scheduler, not preemptive,
//! and not a secure sandbox. XMM/FPU and host-thread state are unsupported.

use crate::core::guest_runtime::{GuestCpuContext, GuestExecutionFault, GuestTlsContext};
use std::collections::{BTreeMap, VecDeque};

/// Maximum number of guest threads in one scheduler.
pub const MAX_THREADS: usize = 32;
/// Maximum bytes in one synthetic per-thread TLS block.
pub const MAX_TLS_BYTES: usize = 4096;

/// Guest thread lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestThreadState {
    Created,
    Initialized,
    Ready,
    Running,
    Blocked,
    Terminated,
    Faulted,
}

/// Structured guest-thread faults. Guest faults and host errors are kept
/// in separate variants; neither is converted into a success result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestThreadFault {
    InvalidTransition(GuestThreadState, GuestThreadState),
    InvalidHandle(u64),
    InvalidThread(u64),
    ThreadLimit,
    InvalidTls(&'static str),
    NoRunningThread,
    NotReady(u64),
    Execution(GuestExecutionFault),
    Deadlock(u64),
}

/// One controlled guest thread with an independent CPU context and TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestThread {
    pub id: u64,
    pub context: GuestCpuContext,
    pub state: GuestThreadState,
    pub tls: Option<GuestTlsContext>,
    tls_block: Vec<u8>,
    /// Handle this thread is blocked on, if any.
    pub blocked_on: Option<u64>,
    pub fault: Option<GuestThreadFault>,
}

impl GuestThread {
    fn transition(&mut self, target: GuestThreadState) -> Result<(), GuestThreadFault> {
        let allowed = matches!(
            (self.state, target),
            (GuestThreadState::Created, GuestThreadState::Initialized)
                | (GuestThreadState::Initialized, GuestThreadState::Ready)
                | (GuestThreadState::Ready, GuestThreadState::Running)
                | (GuestThreadState::Running, GuestThreadState::Ready)
                | (GuestThreadState::Running, GuestThreadState::Blocked)
                | (GuestThreadState::Blocked, GuestThreadState::Ready)
                | (GuestThreadState::Running, GuestThreadState::Terminated)
                | (GuestThreadState::Ready, GuestThreadState::Terminated)
                | (GuestThreadState::Blocked, GuestThreadState::Terminated)
                | (GuestThreadState::Faulted, GuestThreadState::Terminated)
                | (GuestThreadState::Initialized, GuestThreadState::Faulted)
                | (GuestThreadState::Ready, GuestThreadState::Faulted)
                | (GuestThreadState::Running, GuestThreadState::Faulted)
                | (GuestThreadState::Blocked, GuestThreadState::Faulted)
        );
        if !allowed {
            return Err(GuestThreadFault::InvalidTransition(self.state, target));
        }
        self.state = target;
        Ok(())
    }

    /// Private TLS bytes for this thread; never shared between threads.
    pub fn tls_block(&self) -> &[u8] {
        &self.tls_block
    }

    fn cleanup(&mut self) {
        self.tls_block.clear();
        self.tls_block.shrink_to_fit();
        self.blocked_on = None;
    }
}

/// Deterministic cooperative scheduler with guest-owned event/mutex handles.
#[derive(Debug, Clone, Default)]
pub struct GuestScheduler {
    threads: BTreeMap<u64, GuestThread>,
    next_id: u64,
    ready: VecDeque<u64>,
    current: Option<u64>,
    events: BTreeMap<u64, bool>,
    mutexes: BTreeMap<u64, Option<u64>>,
    next_handle: u64,
    faults: Vec<(u64, GuestThreadFault)>,
}

impl GuestScheduler {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            next_handle: 1,
            ..Self::default()
        }
    }

    /// Create a thread from a prepared guest CPU context. The context is
    /// stored as data; it does not borrow host state.
    pub fn create_thread(
        &mut self,
        context: GuestCpuContext,
        tls: Option<GuestTlsContext>,
    ) -> Result<u64, GuestThreadFault> {
        if self.threads.len() >= MAX_THREADS {
            return Err(GuestThreadFault::ThreadLimit);
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut thread = GuestThread {
            id,
            context,
            state: GuestThreadState::Created,
            tls,
            tls_block: Vec::new(),
            blocked_on: None,
            fault: None,
        };
        thread.transition(GuestThreadState::Initialized)?;
        thread.transition(GuestThreadState::Ready)?;
        self.threads.insert(id, thread);
        self.ready.push_back(id);
        Ok(id)
    }

    /// Install a per-thread copy of the PE TLS template. The template is
    /// copied into thread-owned storage, not shared mutably.
    pub fn set_tls(
        &mut self,
        id: u64,
        tls: GuestTlsContext,
        template: &[u8],
    ) -> Result<(), GuestThreadFault> {
        if tls.block_addr == 0 || tls.index_addr == 0 || template.is_empty() {
            return Err(GuestThreadFault::InvalidTls("invalid TLS range"));
        }
        if template.len() > MAX_TLS_BYTES {
            return Err(GuestThreadFault::InvalidTls("TLS block too large"));
        }
        let thread = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        if thread.state == GuestThreadState::Terminated || thread.state == GuestThreadState::Faulted
        {
            return Err(GuestThreadFault::InvalidTransition(
                thread.state,
                GuestThreadState::Ready,
            ));
        }
        thread.tls = Some(tls);
        thread.tls_block = template.to_vec();
        Ok(())
    }

    pub fn thread(&self, id: u64) -> Option<&GuestThread> {
        self.threads.get(&id)
    }

    pub fn current_id(&self) -> Option<u64> {
        self.current
    }

    /// Switch execution to a Ready thread. Current Running thread is
    /// returned to Ready; no host registers are involved.
    pub fn switch_to(&mut self, id: u64) -> Result<(), GuestThreadFault> {
        if let Some(current) = self.current {
            let thread = self
                .threads
                .get_mut(&current)
                .ok_or(GuestThreadFault::InvalidThread(current))?;
            if thread.state == GuestThreadState::Blocked {
                return Err(GuestThreadFault::InvalidTransition(
                    GuestThreadState::Blocked,
                    GuestThreadState::Ready,
                ));
            }
            if thread.state == GuestThreadState::Running {
                thread.transition(GuestThreadState::Ready)?;
                self.ready.push_back(current);
            }
        }
        let target = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        target.transition(GuestThreadState::Running)?;
        if let Some(pos) = self.ready.iter().position(|t| *t == id) {
            self.ready.remove(pos);
        }
        self.current = Some(id);
        Ok(())
    }

    /// Cooperative yield: Running -> Ready, then next Ready thread runs.
    pub fn yield_current(&mut self) -> Result<(), GuestThreadFault> {
        if self.current.is_none() {
            return Err(GuestThreadFault::NoRunningThread);
        }
        let next = self
            .ready
            .pop_front()
            .ok_or(GuestThreadFault::NoRunningThread)?;
        self.switch_to(next)
    }

    pub fn block_current(&mut self, handle: u64) -> Result<(), GuestThreadFault> {
        let id = self.current.ok_or(GuestThreadFault::NoRunningThread)?;
        let thread = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        thread.transition(GuestThreadState::Blocked)?;
        thread.blocked_on = Some(handle);
        self.current = None;
        Ok(())
    }

    pub fn wake(&mut self, id: u64) -> Result<(), GuestThreadFault> {
        let thread = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        thread.transition(GuestThreadState::Ready)?;
        thread.blocked_on = None;
        self.ready.push_back(id);
        Ok(())
    }

    fn create_handle(&mut self) -> u64 {
        let handle = self.next_handle;
        self.next_handle += 1;
        handle
    }

    pub fn create_event(&mut self) -> u64 {
        let handle = self.create_handle();
        self.events.insert(handle, false);
        handle
    }

    pub fn event_signaled(&self, handle: u64) -> Option<bool> {
        self.events.get(&handle).copied()
    }

    pub fn set_event(&mut self, handle: u64, signaled: bool) -> Result<(), GuestThreadFault> {
        let state = self
            .events
            .get_mut(&handle)
            .ok_or(GuestThreadFault::InvalidHandle(handle))?;
        *state = signaled;
        if signaled {
            let waiters: Vec<u64> = self
                .threads
                .iter()
                .filter(|(_, t)| {
                    t.state == GuestThreadState::Blocked && t.blocked_on == Some(handle)
                })
                .map(|(id, _)| *id)
                .collect();
            for id in waiters {
                self.wake(id)?;
            }
        }
        Ok(())
    }

    /// Wait on an event. A signaled event does not block; an unsignaled one
    /// blocks the current thread until an explicit `set_event`.
    pub fn wait_event(&mut self, handle: u64) -> Result<bool, GuestThreadFault> {
        if !self.events.contains_key(&handle) {
            return Err(GuestThreadFault::InvalidHandle(handle));
        }
        if self.events.get(&handle).copied().unwrap_or(false) {
            return Ok(true);
        }
        self.block_current(handle)?;
        Ok(false)
    }

    pub fn create_mutex(&mut self) -> u64 {
        let handle = self.create_handle();
        self.mutexes.insert(handle, None);
        handle
    }

    pub fn mutex_owner(&self, handle: u64) -> Option<Option<u64>> {
        self.mutexes.get(&handle).copied()
    }

    pub fn acquire_mutex(&mut self, handle: u64) -> Result<bool, GuestThreadFault> {
        let owner = self
            .mutexes
            .get(&handle)
            .copied()
            .ok_or(GuestThreadFault::InvalidHandle(handle))?;
        let id = self.current.ok_or(GuestThreadFault::NoRunningThread)?;
        if owner == Some(id) {
            return Err(GuestThreadFault::Deadlock(id));
        }
        if owner.is_none() {
            self.mutexes.insert(handle, Some(id));
            return Ok(true);
        }
        self.block_current(handle)?;
        Ok(false)
    }

    pub fn release_mutex(&mut self, handle: u64) -> Result<(), GuestThreadFault> {
        let owner = self
            .mutexes
            .get(&handle)
            .copied()
            .ok_or(GuestThreadFault::InvalidHandle(handle))?;
        let id = self.current.ok_or(GuestThreadFault::NoRunningThread)?;
        if owner != Some(id) {
            return Err(GuestThreadFault::InvalidHandle(handle));
        }
        self.mutexes.insert(handle, None);
        let waiters: Vec<u64> = self
            .threads
            .iter()
            .filter(|(_, t)| t.state == GuestThreadState::Blocked && t.blocked_on == Some(handle))
            .map(|(id, _)| *id)
            .collect();
        for waiter in waiters {
            self.wake(waiter)?;
        }
        Ok(())
    }

    /// Attribute a guest fault to a specific thread without terminating
    /// other threads. The original fault category is preserved.
    pub fn fault_thread(
        &mut self,
        id: u64,
        fault: GuestThreadFault,
    ) -> Result<(), GuestThreadFault> {
        let thread = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        thread.transition(GuestThreadState::Faulted)?;
        thread.fault = Some(fault.clone());
        if self.current == Some(id) {
            self.current = None;
        }
        self.ready.retain(|t| *t != id);
        self.faults.push((id, fault));
        Ok(())
    }

    pub fn faults(&self) -> &[(u64, GuestThreadFault)] {
        &self.faults
    }

    /// Terminate a thread and release all of its owned resources.
    pub fn terminate(&mut self, id: u64) -> Result<(), GuestThreadFault> {
        let thread = self
            .threads
            .get_mut(&id)
            .ok_or(GuestThreadFault::InvalidThread(id))?;
        thread.transition(GuestThreadState::Terminated)?;
        thread.cleanup();
        self.ready.retain(|t| *t != id);
        if self.current == Some(id) {
            self.current = None;
        }
        for owner in self.mutexes.values_mut() {
            if *owner == Some(id) {
                *owner = None;
            }
        }
        Ok(())
    }

    pub fn next_ready(&self) -> Option<u64> {
        self.ready.front().copied()
    }
}
