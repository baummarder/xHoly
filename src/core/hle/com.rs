//! Generic guest-COM foundation — Milestone 39.
//!
//! **This is not an Xbox API and not an Xbox vtable.** It is a deterministic,
//! xHoly-owned object model for future HLE modules that need Nano-COM-like
//! interfaces (GameInput, D3D12-XS, …) without fabricating a Gen9 ABI. No
//! concrete Microsoft IID, GUID or method slot order is defined here: the
//! `Iid` values are opaque xHoly test tags with recorded evidence strings.
//!
//! Hard separation (see `docs/research/evidence-model.md`):
//!
//! | Concept | Representation |
//! |---|---|
//! | Guest interface address | 8-byte cell in the xmem guest heap (a **guest** address) |
//! | Internal identity | opaque `ComObjectId` (never a guest or host pointer) |
//! | Interface identity | `Iid` — xHoly-owned tag, **not** a GUID guess |
//! | Host implementation | host-only callback keyed by `(Iid, method_index)` |
//!
//! Guest code only ever receives guest addresses. Host pointers are never
//! written into guest memory, diagnostics or trace files. All state is in
//! a single `ComContext` with bounded tables — no global state.

use std::collections::BTreeMap;
use std::fmt;

use super::xmem::{GuestHeap, XMEM_HEAP_BASE};
use crate::core::memory::GuestMemory;

/// Maximum number of live guest-COM objects.
pub const MAX_COM_OBJECTS: usize = 64;
/// Maximum number of interfaces per object.
pub const MAX_INTERFACES: usize = 8;
/// Maximum number of registered host method callbacks.
pub const MAX_METHODS: usize = 64;
/// Maximum number of virtual slots in one guest vtable.
pub const MAX_VTABLE_SLOTS: u64 = 64;
/// Non-executable sentinel written into guest vtable slots.
///
/// Slot contents are identity tokens only — never host function addresses.
/// Dispatch is keyed by the slot's guest address, not by its contents.
pub const VTABLE_SLOT_SENTINEL: u64 = 0x585F_5644_0000_0000; // "XV..."
/// Reserved invalid object id (never allocated).
pub const INVALID_OBJECT_ID: u64 = 0;

/// Opaque internal object identity. Not a guest address, not a host pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComObjectId(u64);

impl ComObjectId {
    /// Construct from an internal id (used by the context only).
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// Internal numeric value (for diagnostics, never guest-visible).
    pub fn value(self) -> u64 {
        self.0
    }

    /// Whether this is the reserved invalid id.
    pub fn is_valid(self) -> bool {
        self.0 != INVALID_OBJECT_ID
    }
}

/// Opaque interface tag defined by xHoly.
///
/// **Not a Microsoft GUID.** Only tags explicitly registered with an
/// evidence string resolve; no IID value is inferred from an API name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Iid(u64);

impl Iid {
    /// Define a tag with an explicit numeric value.
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    /// Internal numeric value (diagnostics only).
    pub fn value(self) -> u64 {
        self.0
    }
}

/// Guest-visible interface address (always inside the guest heap region).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GuestInterfaceAddr(u64);

impl GuestInterfaceAddr {
    /// Guest address of this interface cell.
    pub fn value(self) -> u64 {
        self.0
    }
}

/// Lifecycle of a guest-COM object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectState {
    /// The object can be resolved and referenced.
    Active,
    /// The reference count reached zero; the object is no longer usable.
    Released,
}

/// Typed guest-COM failure (never converted into a fabricated HRESULT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComError {
    /// Object or method table is at capacity.
    TableFull,
    /// The IID was never registered with evidence.
    UnknownIid,
    /// The object does not implement the requested interface.
    NoInterface,
    /// The guest interface address is unknown or stale.
    InvalidInterface(u64),
    /// The object was already released.
    Released(ComObjectId),
    /// Release was called after the final release.
    DoubleRelease(ComObjectId),
    /// No host implementation is registered for `(Iid, method_index)`.
    UnknownMethod(Iid, u64),
    /// Guest address lies outside the guest heap region.
    InvalidGuestAddress(u64),
    /// Reference count would overflow.
    RefCountOverflow(ComObjectId),
    /// Release at a zero reference count (explicit underflow guard).
    RefCountUnderflow(ComObjectId),
    /// The object id was never allocated (or is the reserved invalid id).
    UnknownObject(ComObjectId),
    /// No more opaque object ids can be allocated without reuse.
    IdExhausted,
    /// The backing guest heap could not allocate an interface cell.
    CellAllocationFailed,
}

impl fmt::Display for ComError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TableFull => f.write_str("guest-COM table is full"),
            Self::UnknownIid => f.write_str("interface ID is not registered"),
            Self::NoInterface => f.write_str("object does not implement this interface"),
            Self::InvalidInterface(addr) => write!(f, "invalid guest interface address {addr:#x}"),
            Self::Released(id) => write!(f, "object {} was released", id.value()),
            Self::DoubleRelease(id) => write!(f, "object {} was already released", id.value()),
            Self::UnknownMethod(iid, index) => {
                write!(f, "no host method for iid {} index {}", iid.value(), index)
            }
            Self::InvalidGuestAddress(addr) => write!(f, "invalid guest address {addr:#x}"),
            Self::RefCountOverflow(id) => {
                write!(f, "reference count overflow for object {}", id.value())
            }
            Self::RefCountUnderflow(id) => {
                write!(f, "reference count underflow for object {}", id.value())
            }
            Self::UnknownObject(id) => write!(f, "unknown object id {}", id.value()),
            Self::IdExhausted => f.write_str("guest COM object ids exhausted"),
            Self::CellAllocationFailed => f.write_str("guest interface cell allocation failed"),
        }
    }
}

impl std::error::Error for ComError {}

/// Host-side method implementation. Never exposed to guest code.
pub type ComMethod = fn(&[u64]) -> Result<u64, ComError>;

/// One object's state (host-side bookkeeping only).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ComObject {
    /// Primary interface tag.
    primary: Iid,
    /// Interface tag → guest cell address.
    interfaces: BTreeMap<Iid, GuestInterfaceAddr>,
    /// Reference count, guarded against overflow/underflow.
    refs: u32,
    /// Lifecycle state.
    state: ObjectState,
}

/// Bounded, deterministic guest-COM context.
#[derive(Debug)]
pub struct ComContext {
    objects: BTreeMap<ComObjectId, ComObject>,
    /// Guest cell address → (object, interface).
    by_addr: BTreeMap<u64, (ComObjectId, Iid)>,
    /// Guest vtable slot address → (object, interface, method index).
    vtable_slots: BTreeMap<u64, (ComObjectId, Iid, u64)>,
    /// (Iid, method index) → host callback.
    methods: BTreeMap<(Iid, u64), ComMethod>,
    /// IID → evidence string (documented, xHoly-owned).
    iids: BTreeMap<Iid, &'static str>,
    next_id: u64,
}

impl Default for ComContext {
    fn default() -> Self {
        Self::new()
    }
}

impl ComContext {
    /// Empty context. Object ids start at 1; 0 is reserved as invalid.
    pub fn new() -> Self {
        Self {
            objects: BTreeMap::new(),
            by_addr: BTreeMap::new(),
            vtable_slots: BTreeMap::new(),
            methods: BTreeMap::new(),
            iids: BTreeMap::new(),
            next_id: 1,
        }
    }

    fn fresh_id(&mut self) -> ComObjectId {
        let id = ComObjectId(ComObjectId::value(ComObjectId::new(self.next_id)));
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    /// Register a documented xHoly interface tag.
    ///
    /// Returns `false` when the tag already exists or the table is full.
    /// `evidence` must state that this is not an Xbox IID.
    pub fn register_iid(&mut self, iid: Iid, evidence: &'static str) -> bool {
        if self.iids.contains_key(&iid) || self.iids.len() >= MAX_INTERFACES {
            return false;
        }
        self.iids.insert(iid, evidence);
        true
    }

    /// Evidence for a registered interface tag.
    pub fn iid_evidence(&self, iid: Iid) -> Option<&'static str> {
        self.iids.get(&iid).copied()
    }

    /// Register a host method for a documented interface tag.
    pub fn register_method(
        &mut self,
        iid: Iid,
        index: u64,
        method: ComMethod,
    ) -> Result<(), ComError> {
        if self.methods.len() >= MAX_METHODS {
            return Err(ComError::TableFull);
        }
        if !self.iids.contains_key(&iid) {
            return Err(ComError::UnknownIid);
        }
        self.methods.insert((iid, index), method);
        Ok(())
    }

    /// Create an object with `initial_refs` references and one interface cell
    /// allocated from the guest heap. The returned address is a **guest VA**.
    pub fn create_object(
        &mut self,
        heap: &mut GuestHeap,
        iid: Iid,
        initial_refs: u32,
    ) -> Result<(ComObjectId, GuestInterfaceAddr), ComError> {
        if self.objects.len() >= MAX_COM_OBJECTS {
            return Err(ComError::TableFull);
        }
        if !self.iids.contains_key(&iid) {
            return Err(ComError::UnknownIid);
        }
        if initial_refs == 0 {
            return Err(ComError::Released(ComObjectId::new(INVALID_OBJECT_ID)));
        }
        let cell = heap
            .alloc(8, 8, 0)
            .map_err(|_| ComError::CellAllocationFailed)?;
        if cell < XMEM_HEAP_BASE || cell > XMEM_HEAP_BASE.saturating_add(heap.size()) {
            return Err(ComError::InvalidGuestAddress(cell));
        }
        let interface = GuestInterfaceAddr(cell);
        let id = self.fresh_id();
        let mut interfaces = BTreeMap::new();
        interfaces.insert(iid, interface);
        self.objects.insert(
            id,
            ComObject {
                primary: iid,
                interfaces,
                refs: initial_refs,
                state: ObjectState::Active,
            },
        );
        self.by_addr.insert(cell, (id, iid));
        Ok((id, interface))
    }

    /// Add a second documented interface to an existing object.
    pub fn add_interface(
        &mut self,
        heap: &mut GuestHeap,
        id: ComObjectId,
        iid: Iid,
    ) -> Result<GuestInterfaceAddr, ComError> {
        if !self.iids.contains_key(&iid) {
            return Err(ComError::UnknownIid);
        }
        let object = self.objects.get_mut(&id).ok_or(ComError::Released(id))?;
        if object.state != ObjectState::Active {
            return Err(ComError::Released(id));
        }
        if object.interfaces.contains_key(&iid) {
            return Ok(object.interfaces[&iid]);
        }
        if object.interfaces.len() >= MAX_INTERFACES {
            return Err(ComError::TableFull);
        }
        let cell = heap
            .alloc(8, 8, 0)
            .map_err(|_| ComError::CellAllocationFailed)?;
        let interface = GuestInterfaceAddr(cell);
        object.interfaces.insert(iid, interface);
        self.by_addr.insert(cell, (id, iid));
        Ok(interface)
    }

    /// Resolve a guest interface address to `(object, interface tag)`.
    pub fn resolve_address(&self, addr: u64) -> Result<(ComObjectId, Iid), ComError> {
        if addr < XMEM_HEAP_BASE {
            return Err(ComError::InvalidGuestAddress(addr));
        }
        let resolved = self
            .by_addr
            .get(&addr)
            .copied()
            .ok_or(ComError::InvalidInterface(addr))?;
        if self
            .objects
            .get(&resolved.0)
            .is_some_and(|object| object.state == ObjectState::Active)
        {
            Ok(resolved)
        } else {
            Err(ComError::Released(resolved.0))
        }
    }

    /// Resolve one interface of a live object. Unknown IIDs are refused.
    pub fn query_interface(
        &self,
        id: ComObjectId,
        iid: Iid,
    ) -> Result<GuestInterfaceAddr, ComError> {
        if !self.iids.contains_key(&iid) {
            return Err(ComError::UnknownIid);
        }
        let object = self.objects.get(&id).ok_or(ComError::Released(id))?;
        if object.state != ObjectState::Active {
            return Err(ComError::Released(id));
        }
        object
            .interfaces
            .get(&iid)
            .copied()
            .ok_or(ComError::NoInterface)
    }

    /// Add a reference. Returns the new count.
    pub fn add_ref(&mut self, id: ComObjectId) -> Result<u32, ComError> {
        let object = self.objects.get_mut(&id).ok_or(ComError::Released(id))?;
        if object.state != ObjectState::Active {
            return Err(ComError::Released(id));
        }
        object.refs = object
            .refs
            .checked_add(1)
            .ok_or(ComError::RefCountOverflow(id))?;
        Ok(object.refs)
    }

    /// Release a reference. At zero, all guest cells are freed and the
    /// object is marked released. Repeated releases are explicit errors.
    pub fn release(&mut self, heap: &mut GuestHeap, id: ComObjectId) -> Result<u32, ComError> {
        let object = self.objects.get_mut(&id).ok_or(ComError::Released(id))?;
        if object.state != ObjectState::Active {
            return Err(ComError::DoubleRelease(id));
        }
        // M40.1: an explicit checked subtraction replaces the former
        // saturating_sub. A zero-count active object can only result from
        // corrupted state; releasing it must be a deterministic error
        // rather than a silently swallowed extra free.
        let remaining = match object.refs.checked_sub(1) {
            Some(value) => value,
            None => return Err(ComError::RefCountUnderflow(id)),
        };
        object.refs = remaining;
        if remaining == 0 {
            let addresses: Vec<u64> = object.interfaces.values().map(|a| a.value()).collect();
            object.state = ObjectState::Released;
            object.interfaces.clear();
            for addr in addresses {
                self.by_addr.remove(&addr);
                let _ = heap.free(addr);
            }
            self.clear_vtable_slots(id);
        }
        Ok(remaining)
    }

    /// Reference count of an object (diagnostics).
    pub fn ref_count(&self, id: ComObjectId) -> Result<u32, ComError> {
        self.objects
            .get(&id)
            .map(|o| o.refs)
            .ok_or(ComError::Released(id))
    }

    /// Lifecycle state of an object (diagnostics).
    pub fn state(&self, id: ComObjectId) -> Result<ObjectState, ComError> {
        self.objects
            .get(&id)
            .map(|o| o.state)
            .ok_or(ComError::Released(id))
    }

    /// Primary interface of an object (diagnostics).
    pub fn primary_interface(&self, id: ComObjectId) -> Result<Iid, ComError> {
        self.objects
            .get(&id)
            .map(|o| o.primary)
            .ok_or(ComError::Released(id))
    }

    /// Number of live objects.
    pub fn object_count(&self) -> usize {
        self.objects
            .values()
            .filter(|o| o.state == ObjectState::Active)
            .count()
    }

    /// Invoke a host implementation through a guest interface address.
    ///
    /// This is a host-side callback keyed by the resolved interface tag;
    /// guest code never receives a host function pointer.
    pub fn invoke(&self, addr: u64, index: u64, args: &[u64]) -> Result<u64, ComError> {
        let (_, iid) = self.resolve_address(addr)?;
        let method = self
            .methods
            .get(&(iid, index))
            .ok_or(ComError::UnknownMethod(iid, index))?;
        method(args)
    }

    /// Install a guest-visible vtable for one interface of a live object.
    ///
    /// The table is allocated from the **same** `GuestHeap`; every slot is
    /// initialized with a non-executable sentinel token. The authoritative
    /// slot → method mapping remains host-side in `vtable_slots`. No host
    /// function address is ever written into guest memory.
    pub fn install_vtable(
        &mut self,
        heap: &mut GuestHeap,
        addr: u64,
        slot_count: u64,
    ) -> Result<u64, ComError> {
        let (id, iid) = self.resolve_address(addr)?;
        if slot_count == 0 || slot_count > MAX_VTABLE_SLOTS {
            return Err(ComError::UnknownMethod(iid, slot_count));
        }
        let bytes = slot_count
            .checked_mul(8)
            .ok_or(ComError::CellAllocationFailed)?;
        let base = heap
            .alloc(bytes, 8, 0)
            .map_err(|_| ComError::CellAllocationFailed)?;
        for index in 0..slot_count {
            let slot_addr = base
                .checked_add(index.checked_mul(8).ok_or(ComError::CellAllocationFailed)?)
                .ok_or(ComError::CellAllocationFailed)?;
            if !heap.write_u64(slot_addr, VTABLE_SLOT_SENTINEL) {
                return Err(ComError::InvalidGuestAddress(slot_addr));
            }
            self.vtable_slots.insert(slot_addr, (id, iid, index));
        }
        // The interface cell holds the guest vtable address — a guest VA.
        if !heap.write_u64(addr, base) {
            return Err(ComError::InvalidGuestAddress(addr));
        }
        Ok(base)
    }

    /// Resolve a guest vtable slot address to its binding.
    pub fn resolve_vtable_slot(&self, addr: u64) -> Result<(ComObjectId, Iid, u64), ComError> {
        let binding = self
            .vtable_slots
            .get(&addr)
            .copied()
            .ok_or(ComError::InvalidGuestAddress(addr))?;
        if self
            .objects
            .get(&binding.0)
            .is_some_and(|object| object.state == ObjectState::Active)
        {
            Ok(binding)
        } else {
            Err(ComError::Released(binding.0))
        }
    }

    /// All registered vtable slot guest addresses (for CPU slot registration).
    pub fn vtable_slot_addresses(&self) -> impl Iterator<Item = u64> + '_ {
        self.vtable_slots.keys().copied()
    }

    /// Invoke through a registered vtable slot, validating that the guest
    /// `this` address still resolves to the same object/interface.
    pub fn invoke_vtable(
        &self,
        slot_addr: u64,
        this_addr: u64,
        args: &[u64],
    ) -> Result<u64, ComError> {
        let (object, iid, index) = self.resolve_vtable_slot(slot_addr)?;
        let (this_object, this_iid) = self.resolve_address(this_addr)?;
        if this_object != object || this_iid != iid {
            return Err(ComError::InvalidInterface(this_addr));
        }
        let method = self
            .methods
            .get(&(iid, index))
            .ok_or(ComError::UnknownMethod(iid, index))?;
        method(args)
    }

    /// Remove all vtable slots belonging to a released object.
    fn clear_vtable_slots(&mut self, id: ComObjectId) {
        self.vtable_slots.retain(|_, binding| binding.0 != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_IID: Iid = Iid(0x1000);
    const OTHER_IID: Iid = Iid(0x2000);
    const EVIDENCE: &str = "xHoly guest-COM test interface — NOT an Xbox IID";

    fn context() -> ComContext {
        let mut ctx = ComContext::new();
        assert!(ctx.register_iid(TEST_IID, EVIDENCE));
        assert!(ctx.register_iid(OTHER_IID, EVIDENCE));
        ctx
    }

    #[test]
    fn create_resolve_and_identity() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, addr) = ctx.create_object(&mut heap, TEST_IID, 1).unwrap();
        assert!(id.is_valid());
        assert!(addr.value() >= XMEM_HEAP_BASE);
        assert_eq!(ctx.resolve_address(addr.value()).unwrap(), (id, TEST_IID));
        assert_eq!(ctx.query_interface(id, TEST_IID).unwrap(), addr);
        assert_eq!(ctx.ref_count(id).unwrap(), 1);
    }

    #[test]
    fn unknown_iid_and_address_are_refused() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, _) = ctx.create_object(&mut heap, TEST_IID, 1).unwrap();
        assert_eq!(
            ctx.query_interface(id, Iid(0xDEAD)),
            Err(ComError::UnknownIid)
        );
        assert!(matches!(
            ctx.resolve_address(0),
            Err(ComError::InvalidGuestAddress(0))
        ));
        assert!(matches!(
            ctx.resolve_address(XMEM_HEAP_BASE + 0x1000),
            Err(ComError::InvalidInterface(_))
        ));
    }

    #[test]
    fn multiple_interfaces_keep_object_identity() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, first) = ctx.create_object(&mut heap, TEST_IID, 1).unwrap();
        let second = ctx.add_interface(&mut heap, id, OTHER_IID).unwrap();
        assert_ne!(first, second);
        assert_eq!(ctx.resolve_address(first.value()).unwrap().0, id);
        assert_eq!(ctx.resolve_address(second.value()).unwrap().0, id);
        assert_eq!(ctx.add_interface(&mut heap, id, OTHER_IID).unwrap(), second);
    }

    #[test]
    fn addref_release_and_double_release() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, addr) = ctx.create_object(&mut heap, TEST_IID, 1).unwrap();
        assert_eq!(ctx.add_ref(id).unwrap(), 2);
        assert_eq!(ctx.release(&mut heap, id).unwrap(), 1);
        assert_eq!(ctx.ref_count(id).unwrap(), 1);
        assert_eq!(ctx.release(&mut heap, id).unwrap(), 0);
        assert_eq!(ctx.state(id).unwrap(), ObjectState::Released);
        // After release the guest cell is removed from the address map:
        // a stale pointer resolves to InvalidInterface, never to a live object.
        assert!(matches!(
            ctx.resolve_address(addr.value()),
            Err(ComError::InvalidInterface(_))
        ));
        assert_eq!(ctx.release(&mut heap, id), Err(ComError::DoubleRelease(id)));
        assert_eq!(ctx.add_ref(id), Err(ComError::Released(id)));
        assert_eq!(ctx.object_count(), 0);
    }

    #[test]
    fn release_at_zero_count_is_an_explicit_error() {
        // Construct a live object, then drive it to the zero state through
        // the public API. A further release must error rather than silently
        // keep a logically dead object alive.
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, _) = ctx.create_object(&mut heap, TEST_IID, 2).unwrap();
        assert_eq!(ctx.release(&mut heap, id).unwrap(), 1);
        assert_eq!(ctx.release(&mut heap, id).unwrap(), 0);
        assert_eq!(ctx.state(id).unwrap(), ObjectState::Released);
        assert_eq!(ctx.release(&mut heap, id), Err(ComError::DoubleRelease(id)));
    }

    #[test]
    fn refcount_overflow_is_refused() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (id, _) = ctx.create_object(&mut heap, TEST_IID, u32::MAX).unwrap();
        assert_eq!(ctx.add_ref(id), Err(ComError::RefCountOverflow(id)));
        assert_eq!(ctx.ref_count(id).unwrap(), u32::MAX);
    }

    #[test]
    fn host_methods_are_separate_from_guest_addresses() {
        fn plus_one(args: &[u64]) -> Result<u64, ComError> {
            match args {
                [value] => value.checked_add(1).ok_or(ComError::TableFull),
                _ => Err(ComError::TableFull),
            }
        }
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let (_, addr) = ctx.create_object(&mut heap, TEST_IID, 1).unwrap();
        ctx.register_method(TEST_IID, 3, plus_one).unwrap();
        assert_eq!(ctx.invoke(addr.value(), 3, &[41]).unwrap(), 42);
        assert_eq!(
            ctx.invoke(addr.value(), 4, &[41]),
            Err(ComError::UnknownMethod(TEST_IID, 4))
        );
    }

    #[test]
    fn object_table_is_bounded() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        for _ in 0..MAX_COM_OBJECTS {
            assert!(ctx.create_object(&mut heap, TEST_IID, 1).is_ok());
        }
        assert_eq!(
            ctx.create_object(&mut heap, TEST_IID, 1),
            Err(ComError::TableFull)
        );
    }

    #[test]
    fn invalid_object_id_is_refused() {
        let mut ctx = context();
        let mut heap = GuestHeap::with_defaults();
        let invalid = ComObjectId::new(INVALID_OBJECT_ID);
        assert_eq!(ctx.add_ref(invalid), Err(ComError::Released(invalid)));
        assert_eq!(
            ctx.release(&mut heap, invalid),
            Err(ComError::Released(invalid))
        );
    }
}
