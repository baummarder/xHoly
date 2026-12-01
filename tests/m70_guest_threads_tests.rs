//! M70 — controlled guest threads, context switching, TLS, sync and faults.

use xholy::core::guest_runtime::{
    GuestCpuContext, GuestExecutionFault, GuestExecutionMode, GuestStack, GuestTlsContext,
};
use xholy::core::guest_threads::{
    GuestScheduler, GuestThreadFault, GuestThreadState, MAX_TLS_BYTES,
};
use xholy::core::memory::regions;

fn context(entry: u64, rsp: u64, rax: u64, rflags: u64) -> GuestCpuContext {
    let mut ctx = GuestCpuContext::new(
        GuestExecutionMode::Native,
        entry,
        GuestStack {
            base: rsp,
            top: rsp + 0x100,
            rsp,
        },
    )
    .unwrap();
    ctx.regs[0] = rax;
    ctx.rflags = rflags;
    ctx
}

fn tls(addr: u64) -> GuestTlsContext {
    GuestTlsContext {
        block_addr: addr,
        index_addr: addr + 0x100,
        index_value: 1,
    }
}

#[test]
fn thread_creation_uses_unique_ids_and_deterministic_states() {
    let mut scheduler = GuestScheduler::new();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 1, 2),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 2, 2),
            None,
        )
        .unwrap();
    assert_ne!(a, b);
    assert_eq!(scheduler.thread(a).unwrap().state, GuestThreadState::Ready);
    assert_eq!(scheduler.thread(b).unwrap().state, GuestThreadState::Ready);
    assert_eq!(scheduler.next_ready(), Some(a));
}

#[test]
fn context_switching_preserves_independent_state() {
    let mut scheduler = GuestScheduler::new();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 11, 0x202),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 22, 0x404),
            None,
        )
        .unwrap();

    scheduler.switch_to(a).unwrap();
    assert_eq!(scheduler.current_id(), Some(a));
    assert_eq!(scheduler.thread(a).unwrap().context.regs[0], 11);
    assert_eq!(
        scheduler.thread(a).unwrap().context.stack.rsp,
        regions::TITLE + 0x8000
    );

    scheduler.switch_to(b).unwrap();
    assert_eq!(scheduler.current_id(), Some(b));
    assert_eq!(scheduler.thread(a).unwrap().state, GuestThreadState::Ready);
    assert_eq!(scheduler.thread(b).unwrap().context.regs[0], 22);
    assert_eq!(
        scheduler.thread(b).unwrap().context.stack.rsp,
        regions::TITLE + 0x9000
    );
    assert_ne!(
        scheduler.thread(a).unwrap().context.rflags,
        scheduler.thread(b).unwrap().context.rflags
    );

    scheduler.switch_to(a).unwrap();
    assert_eq!(
        scheduler.thread(a).unwrap().context.regs[0],
        11,
        "context restored"
    );
    assert_eq!(
        scheduler.thread(b).unwrap().context.regs[0],
        22,
        "no register leak"
    );

    assert_eq!(
        scheduler.switch_to(9999),
        Err(GuestThreadFault::InvalidThread(9999))
    );
}

#[test]
fn blocked_and_terminated_threads_cannot_be_switched_to() {
    let mut scheduler = GuestScheduler::new();
    let handle = scheduler.create_event();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 1, 2),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 2, 2),
            None,
        )
        .unwrap();
    scheduler.switch_to(a).unwrap();
    assert!(!scheduler.wait_event(handle).unwrap());
    assert_eq!(
        scheduler.thread(a).unwrap().state,
        GuestThreadState::Blocked
    );
    assert!(matches!(
        scheduler.switch_to(a),
        Err(GuestThreadFault::InvalidTransition(_, _))
    ));

    scheduler.terminate(b).unwrap();
    assert!(matches!(
        scheduler.switch_to(b),
        Err(GuestThreadFault::InvalidTransition(_, _))
    ));
    assert!(
        scheduler.terminate(b).is_err(),
        "double termination rejected"
    );
}

#[test]
fn per_thread_tls_is_isolated_and_validated() {
    let mut scheduler = GuestScheduler::new();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 1, 2),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 2, 2),
            None,
        )
        .unwrap();
    scheduler
        .set_tls(a, tls(regions::TITLE + 0x1_0000), &[1, 2, 3, 4])
        .unwrap();
    scheduler
        .set_tls(b, tls(regions::TITLE + 0x2_0000), &[9, 8, 7, 6])
        .unwrap();
    assert_eq!(scheduler.thread(a).unwrap().tls_block(), &[1, 2, 3, 4]);
    assert_eq!(scheduler.thread(b).unwrap().tls_block(), &[9, 8, 7, 6]);

    let bad = GuestTlsContext {
        block_addr: 0,
        ..tls(regions::TITLE + 0x3_0000)
    };
    assert_eq!(
        scheduler.set_tls(a, bad, &[1]),
        Err(GuestThreadFault::InvalidTls("invalid TLS range"))
    );
    let oversized = vec![0u8; MAX_TLS_BYTES + 1];
    assert!(matches!(
        scheduler.set_tls(a, tls(regions::TITLE + 0x1_0000), &oversized),
        Err(GuestThreadFault::InvalidTls("TLS block too large"))
    ));

    scheduler.terminate(a).unwrap();
    assert!(
        scheduler.thread(a).unwrap().tls_block().is_empty(),
        "TLS released"
    );
    assert_eq!(scheduler.thread(b).unwrap().tls_block(), &[9, 8, 7, 6]);
}

#[test]
fn events_and_mutexes_have_deterministic_wait_wake_behavior() {
    let mut scheduler = GuestScheduler::new();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 1, 2),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 2, 2),
            None,
        )
        .unwrap();
    let event = scheduler.create_event();
    assert_eq!(scheduler.event_signaled(event), Some(false));
    scheduler.switch_to(a).unwrap();
    assert!(!scheduler.wait_event(event).unwrap());
    assert_eq!(
        scheduler.thread(a).unwrap().state,
        GuestThreadState::Blocked
    );

    scheduler.switch_to(b).unwrap();
    assert!(scheduler.set_event(event, true).is_ok());
    assert_eq!(scheduler.thread(a).unwrap().state, GuestThreadState::Ready);
    scheduler.set_event(event, false).unwrap();
    assert_eq!(scheduler.event_signaled(event), Some(false));

    let mutex = scheduler.create_mutex();
    assert!(scheduler.acquire_mutex(mutex).unwrap());
    assert_eq!(scheduler.mutex_owner(mutex), Some(Some(b)));
    assert_eq!(
        scheduler.acquire_mutex(mutex),
        Err(GuestThreadFault::Deadlock(b))
    );
    scheduler.release_mutex(mutex).unwrap();
    assert_eq!(scheduler.mutex_owner(mutex), Some(None));

    assert_eq!(
        scheduler.set_event(9999, true),
        Err(GuestThreadFault::InvalidHandle(9999))
    );
    assert_eq!(
        scheduler.release_mutex(9999),
        Err(GuestThreadFault::InvalidHandle(9999))
    );
}

#[test]
fn faults_are_attributed_to_threads_and_isolated() {
    let mut scheduler = GuestScheduler::new();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 77, 0x202),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 88, 0x404),
            None,
        )
        .unwrap();
    let fault = GuestThreadFault::Execution(GuestExecutionFault::InvalidEntry(0));
    scheduler.fault_thread(a, fault.clone()).unwrap();
    assert_eq!(
        scheduler.thread(a).unwrap().state,
        GuestThreadState::Faulted
    );
    assert_eq!(scheduler.thread(a).unwrap().fault, Some(fault.clone()));
    assert_eq!(scheduler.thread(a).unwrap().context.regs[0], 77);
    assert_eq!(scheduler.thread(b).unwrap().state, GuestThreadState::Ready);
    assert_eq!(scheduler.faults(), &[(a, fault)]);
    scheduler.terminate(a).unwrap();
    assert!(scheduler.thread(a).unwrap().tls_block().is_empty());
    assert_eq!(scheduler.thread(b).unwrap().context.regs[0], 88);
}

#[test]
fn full_controlled_thread_workflow() {
    let mut scheduler = GuestScheduler::new();
    let event = scheduler.create_event();
    let a = scheduler
        .create_thread(
            context(regions::TITLE + 0x1000, regions::TITLE + 0x8000, 1, 2),
            None,
        )
        .unwrap();
    let b = scheduler
        .create_thread(
            context(regions::TITLE + 0x2000, regions::TITLE + 0x9000, 2, 2),
            None,
        )
        .unwrap();
    scheduler
        .set_tls(a, tls(regions::TITLE + 0x1_0000), &[0xAA, 1])
        .unwrap();
    scheduler
        .set_tls(b, tls(regions::TITLE + 0x2_0000), &[0xBB, 2])
        .unwrap();

    scheduler.switch_to(a).unwrap();
    assert!(!scheduler.wait_event(event).unwrap());
    scheduler.switch_to(b).unwrap();
    scheduler
        .set_tls(b, tls(regions::TITLE + 0x2_0000), &[0xBB, 3])
        .unwrap();
    scheduler.set_event(event, true).unwrap();
    assert_eq!(scheduler.thread(a).unwrap().state, GuestThreadState::Ready);

    scheduler.switch_to(a).unwrap();
    assert_eq!(scheduler.thread(a).unwrap().tls_block(), &[0xAA, 1]);
    assert_eq!(scheduler.thread(b).unwrap().tls_block(), &[0xBB, 3]);
    scheduler.terminate(a).unwrap();
    scheduler.terminate(b).unwrap();
    assert_eq!(
        scheduler.thread(a).unwrap().state,
        GuestThreadState::Terminated
    );
    assert_eq!(
        scheduler.thread(b).unwrap().state,
        GuestThreadState::Terminated
    );
    assert!(scheduler.next_ready().is_none());
}
