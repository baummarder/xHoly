//! M68 — explicit guest-memory permission model tests.

use xholy::core::memory::{GuestAccess, GuestMemoryFault, GuestMemoryMap, GuestRegion};

fn map() -> GuestMemoryMap {
    let mut map = GuestMemoryMap::new();
    map.add_region(GuestRegion {
        start: 0x1000,
        end: 0x2000,
        access: GuestAccess::Read,
        name: "read-only",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: 0x2000,
        end: 0x3000,
        access: GuestAccess::Write,
        name: "write-only",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: 0x4000,
        end: 0x5000,
        access: GuestAccess::Execute,
        name: "code",
    })
    .unwrap();
    map.add_region(GuestRegion {
        start: 0x6000,
        end: 0x7000,
        access: GuestAccess::NoAccess,
        name: "guard",
    })
    .unwrap();
    map
}

#[test]
fn explicit_permissions_are_checked_per_operation() {
    let map = map();
    assert!(map.check(0x1000, 16, GuestAccess::Read).is_ok());
    assert!(map.check(0x2000, 16, GuestAccess::Write).is_ok());
    assert!(map.check(0x4000, 16, GuestAccess::Execute).is_ok());
    assert!(map.check(0x6000, 16, GuestAccess::NoAccess).is_ok());
}

#[test]
fn prohibited_read_write_and_execute_are_structured_failures() {
    let map = map();
    assert_eq!(
        map.check(0x2000, 8, GuestAccess::Read),
        Err(GuestMemoryFault::Permission {
            addr: 0x2000,
            access: GuestAccess::Read,
            region: "write-only",
        })
    );
    assert_eq!(
        map.check(0x1000, 8, GuestAccess::Write),
        Err(GuestMemoryFault::Permission {
            addr: 0x1000,
            access: GuestAccess::Write,
            region: "read-only",
        })
    );
    assert_eq!(
        map.check(0x6000, 8, GuestAccess::Execute),
        Err(GuestMemoryFault::Permission {
            addr: 0x6000,
            access: GuestAccess::Execute,
            region: "guard",
        })
    );
}

#[test]
fn bounds_overflow_and_out_of_range_are_rejected() {
    let mut map = map();
    assert_eq!(
        map.add_region(GuestRegion {
            start: 0x3000,
            end: 0x3000,
            access: GuestAccess::Read,
            name: "empty",
        }),
        Err(GuestMemoryFault::InvalidBounds {
            start: 0x3000,
            end: 0x3000
        })
    );
    assert_eq!(
        map.check(0x2FF8, 16, GuestAccess::Write),
        Err(GuestMemoryFault::OutOfRange {
            addr: 0x2FF8,
            len: 16
        })
    );
    assert_eq!(
        map.check(u64::MAX, 8, GuestAccess::Read),
        Err(GuestMemoryFault::Overflow {
            addr: u64::MAX,
            len: 8
        })
    );
    assert_eq!(
        map.check(0x9000, 8, GuestAccess::Read),
        Err(GuestMemoryFault::OutOfRange {
            addr: 0x9000,
            len: 8
        })
    );
}

#[test]
fn permission_transitions_are_explicit_and_auditable() {
    let mut map = map();
    assert_eq!(map.transitions(), 0);
    assert_eq!(
        map.set_access(0x4000, 0x5000, GuestAccess::Execute),
        Err(GuestMemoryFault::InvalidTransition { region: "code" })
    );
    map.set_access(0x4000, 0x5000, GuestAccess::Read).unwrap();
    assert_eq!(map.transitions(), 1);
    assert_eq!(map.region(0x4000).unwrap().access, GuestAccess::Read);
    assert!(map.check(0x4000, 8, GuestAccess::Execute).is_err());
    map.set_access(0x4000, 0x5000, GuestAccess::Execute)
        .unwrap();
    assert_eq!(map.transitions(), 2);
}

#[test]
fn overlapping_regions_are_rejected_deterministically() {
    let mut map = map();
    let conflict = GuestRegion {
        start: 0x1F00,
        end: 0x2100,
        access: GuestAccess::Read,
        name: "overlap",
    };
    assert_eq!(
        map.add_region(conflict),
        Err(GuestMemoryFault::Overlap {
            start: 0x1F00,
            end: 0x2100,
            existing: "read-only",
        })
    );
}
