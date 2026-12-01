//! M67 — deterministic synthetic TLS initialization tests.

use xholy::core::hle::runtime::HleRuntime;
use xholy::core::loader::pe64::{self, Pe64Error};
use xholy::core::memory::GuestMemory;
use xholy::core::pipeline::{GuestSession, LoadError, TLS_BLOCK_BASE};

const TLS_RVA: u32 = 0x1800;
const TLS_SIZE: u32 = 40;
const TEMPLATE_RVA: u32 = 0x1828;
const INDEX_RVA: u32 = 0x1830;
const IMAGE_BASE: u64 = 0x1_4000_0000;

fn tls_image() -> Vec<u8> {
    let mut bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    // NumberOfRvaAndSizes = 16 (optional header offset 108).
    bytes[0x104..0x108].copy_from_slice(&16u32.to_le_bytes());
    // Data directory 9 (TLS) at optional+112+9*8 = 0x150.
    bytes[0x150..0x154].copy_from_slice(&TLS_RVA.to_le_bytes());
    bytes[0x154..0x158].copy_from_slice(&TLS_SIZE.to_le_bytes());
    // IMAGE_TLS_DIRECTORY64 at RVA 0x1800 (file 0xC00).
    let d = 0xC00usize;
    for (off, value) in [
        (0usize, IMAGE_BASE + u64::from(TEMPLATE_RVA)),
        (8, IMAGE_BASE + u64::from(TEMPLATE_RVA + 4)),
        (16, IMAGE_BASE + u64::from(INDEX_RVA)),
        (24, 0), // no callbacks
    ] {
        bytes[d + off..d + off + 8].copy_from_slice(&value.to_le_bytes());
    }
    bytes[d + 32..d + 36].fill(0); // SizeOfZeroFill
    bytes[d + 36..d + 40].fill(0); // Characteristics
    bytes[0xC28..0xC2C].copy_from_slice(&[0x11, 0x22, 0x33, 0x44]);
    bytes
}

fn put_u64(bytes: &mut [u8], off: usize, value: u64) {
    bytes[off..off + 8].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn valid_tls_directory_is_parsed_and_initialized_deterministically() {
    let bytes = tls_image();
    let image = pe64::parse(&bytes).expect("TLS image parses");
    let tls = image.tls.as_ref().expect("TLS directory present");
    assert_eq!(tls.start_rva, TEMPLATE_RVA);
    assert_eq!(tls.end_rva, TEMPLATE_RVA + 4);
    assert_eq!(tls.callbacks_rva, 0);
    assert_eq!(tls.characteristics, 0);

    let plan = pe64::tls_init_plan(&image).unwrap().expect("TLS plan");
    assert_eq!(plan.template, vec![0x11, 0x22, 0x33, 0x44]);
    assert_eq!(plan.index_rva, INDEX_RVA);
    assert_eq!(plan.zero_fill, 0);

    for _ in 0..2 {
        let mut session = GuestSession::load("tls.exe", &bytes, HleRuntime::with_foundation())
            .expect("TLS guest loads");
        assert_eq!(session.tls_block_addr(), Some(TLS_BLOCK_BASE));
        let index_va = session.image().base + u64::from(INDEX_RVA);
        let space = session.space();
        assert_eq!(
            space.read_bytes(TLS_BLOCK_BASE, 4),
            Some(vec![0x11, 0x22, 0x33, 0x44])
        );
        assert_eq!(space.read_bytes(index_va, 4), Some(vec![1, 0, 0, 0]));
    }
}

#[test]
fn absent_tls_directory_is_honored() {
    let bytes = pe64::synthetic_pe_calling("xmem.dll", "XMemAlloc");
    let image = pe64::parse(&bytes).unwrap();
    assert!(image.tls.is_none());
    assert!(pe64::tls_init_plan(&image).unwrap().is_none());
    let session = GuestSession::load("notls.exe", &bytes, HleRuntime::with_foundation()).unwrap();
    assert_eq!(session.tls_plan(), None);
    assert_eq!(session.tls_block_addr(), None);
}

#[test]
fn invalid_tls_directory_bounds_are_rejected() {
    let mut bytes = tls_image();
    put_u64(&mut bytes, 0xC00, 0xFFFF_FFFF_FFFF_FFF0);
    assert!(matches!(
        pe64::parse(&bytes),
        Err(Pe64Error::Malformed(_)) | Err(Pe64Error::NotPe)
    ));
}

#[test]
fn invalid_template_range_is_rejected() {
    let mut bytes = tls_image();
    put_u64(&mut bytes, 0xC00 + 8, IMAGE_BASE); // end before start
    let image = pe64::parse(&bytes).expect("parse tolerates raw fields");
    assert!(matches!(
        pe64::tls_init_plan(&image),
        Err(Pe64Error::Malformed(_))
    ));
    assert!(matches!(
        GuestSession::load("bad.exe", &bytes, HleRuntime::with_foundation()),
        Err(LoadError::InvalidImage(_))
    ));
}

#[test]
fn unsupported_tls_callbacks_are_rejected() {
    let mut bytes = tls_image();
    put_u64(&mut bytes, 0xC00 + 24, IMAGE_BASE + 0x1900);
    let image = pe64::parse(&bytes).unwrap();
    assert!(matches!(
        pe64::tls_init_plan(&image),
        Err(Pe64Error::Malformed(_))
    ));
    assert!(matches!(
        GuestSession::load("bad.exe", &bytes, HleRuntime::with_foundation()),
        Err(LoadError::InvalidImage(_))
    ));
}

#[test]
fn unsupported_characteristics_are_rejected() {
    let mut bytes = tls_image();
    bytes[0xC00 + 36..0xC00 + 40].copy_from_slice(&0x100u32.to_le_bytes());
    let image = pe64::parse(&bytes).unwrap();
    assert!(pe64::tls_init_plan(&image).is_err());
}
