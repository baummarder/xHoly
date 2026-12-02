//! M71 — read-only PE32+ exception directory (`.pdata`/`.xdata`) parsing.
//!
//! Synthetic fixtures only. No SEH dispatch, no stack unwinding, no
//! `RtlVirtualUnwind`, no retail-Xbox claim. Public PE format facts.

use xholy::core::loader::pe64::{self, Pe64Error};

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}
fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(buf: &mut [u8], off: usize, v: u64) {
    buf[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Build a minimal PE32+ x86-64 image with `.text`, `.pdata`, `.xdata`.
/// `with_exception_dir`: emit a `.pdata` `RUNTIME_FUNCTION` + `UNWIND_INFO`.
fn synthetic_pe_with_exception(with_exception_dir: bool) -> Vec<u8> {
    const SECT_ALIGN: u32 = 0x1000;
    const FILE_ALIGN: u32 = 0x200;
    const SIZE_OF_HEADERS: u32 = 0x400;
    let num_sections = if with_exception_dir { 3 } else { 1 };
    let size_of_image = 0x4000u32;
    let total = SIZE_OF_HEADERS as usize + 0x800;
    let mut buf = vec![0u8; total];

    buf[0] = b'M';
    buf[1] = b'Z';
    put_u32(&mut buf, 0x3C, 0x40);
    buf[0x40] = b'P';
    buf[0x41] = b'E';

    let coff = 0x44;
    put_u16(&mut buf, coff, pe64::IMAGE_FILE_MACHINE_AMD64);
    put_u16(&mut buf, coff + 2, num_sections);
    put_u16(&mut buf, coff + 16, 240); // SizeOfOptionalHeader

    let opt = coff + 20;
    put_u16(&mut buf, opt, pe64::PE32PLUS_MAGIC);
    put_u32(&mut buf, opt + 16, 0x1000); // entry RVA
    put_u64(&mut buf, opt + 24, 0x0000_0001_4000_0000); // image base
    put_u32(&mut buf, opt + 32, SECT_ALIGN);
    put_u32(&mut buf, opt + 36, FILE_ALIGN);
    put_u32(&mut buf, opt + 56, size_of_image);
    put_u32(&mut buf, opt + 60, SIZE_OF_HEADERS);
    put_u16(&mut buf, opt + 68, 3); // subsystem
    put_u32(&mut buf, opt + 108, 16); // NumberOfRvaAndSizes
    if with_exception_dir {
        // data directory index 3 (EXCEPTION) at opt+112+3*8
        put_u32(
            &mut buf,
            opt + 112 + pe64::IMAGE_DIRECTORY_ENTRY_EXCEPTION * 8,
            0x2000,
        );
        put_u32(
            &mut buf,
            opt + 112 + pe64::IMAGE_DIRECTORY_ENTRY_EXCEPTION * 8 + 4,
            12,
        );
    }

    let sec = opt + 240;
    // .text raw size 0x200 (only header presence needed); executable.
    write_section(
        &mut buf,
        sec,
        0,
        b".text",
        0x1000,
        SIZE_OF_HEADERS,
        0x200,
        0x6000_0020,
    );
    // entry must live inside an executable section
    buf[SIZE_OF_HEADERS as usize] = 0xC3; // ret
    if with_exception_dir {
        write_section(
            &mut buf,
            sec,
            1,
            b".pdata",
            0x2000,
            SIZE_OF_HEADERS + 0x200,
            0x200,
            0x4000_0040,
        );
        write_section(
            &mut buf,
            sec,
            2,
            b".xdata",
            0x3000,
            SIZE_OF_HEADERS + 0x400,
            0x200,
            0x4000_0040,
        );
        let pdata = (SIZE_OF_HEADERS + 0x200) as usize;
        put_u32(&mut buf, pdata, 0x1000); // BeginAddress
        put_u32(&mut buf, pdata + 4, 0x1001); // EndAddress
        put_u32(&mut buf, pdata + 8, 0x3000); // UnwindInfoAddress
        let xdata = (SIZE_OF_HEADERS + 0x400) as usize;
        buf[xdata] = 0x01; // version=1, flags=0
        buf[xdata + 1] = 0x00; // size of prolog
        buf[xdata + 2] = 0x00; // count of codes
        buf[xdata + 3] = 0x00; // frame reg/offset
    }
    buf
}

#[allow(clippy::too_many_arguments)]
fn write_section(
    buf: &mut [u8],
    sec: usize,
    i: usize,
    name: &[u8],
    va: u32,
    raw: u32,
    rawsize: u32,
    chr: u32,
) {
    let s = sec + i * 40;
    buf[s..s + name.len()].copy_from_slice(name);
    put_u32(buf, s + 8, rawsize); // VirtualSize
    put_u32(buf, s + 12, va);
    put_u32(buf, s + 16, rawsize); // SizeOfRawData
    put_u32(buf, s + 20, raw);
    put_u32(buf, s + 36, chr);
}

#[test]
fn parses_runtime_function_and_unwind_info() {
    let image = pe64::parse(&synthetic_pe_with_exception(true)).unwrap();
    let funcs = pe64::exception_directory(&image).unwrap();
    assert_eq!(funcs.len(), 1);
    let f = funcs[0];
    assert_eq!(f.begin_address, 0x1000);
    assert_eq!(f.end_address, 0x1001);
    assert_eq!(f.unwind_info_address, 0x3000);

    let info = pe64::unwind_info(&image, &f).unwrap();
    assert_eq!(info.version, 1);
    assert_eq!(info.flags, 0);
    assert_eq!(info.size_of_prolog, 0);
    assert_eq!(info.count_of_codes, 0);
    assert!(info.codes.is_empty());
    assert_eq!(info.exception_handler, None);
    assert_eq!(info.chained, None);
    assert!(!info.has_exception_handler());
    assert!(!info.has_termination_handler());
    assert!(!info.has_chained_entry());
}

#[test]
fn no_exception_directory_is_empty() {
    let image = pe64::parse(&synthetic_pe_with_exception(false)).unwrap();
    assert!(pe64::exception_directory(&image).unwrap().is_empty());
}

#[test]
fn malformed_exception_entries_are_structured() {
    let mut bytes = synthetic_pe_with_exception(true);
    // Break ordering: begin >= end inside `.pdata`.
    let pdata = (0x400 + 0x200) as usize;
    put_u32(&mut bytes, pdata, 0x1001);
    put_u32(&mut bytes, pdata + 4, 0x1000);
    let image = pe64::parse(&bytes).unwrap();
    if !matches!(
        pe64::exception_directory(&image),
        Err(Pe64Error::Malformed(_))
    ) {
        panic!("expected Malformed exception directory");
    }
}

#[test]
fn out_of_bounds_unwind_is_structured() {
    let mut bytes = synthetic_pe_with_exception(true);
    let pdata = (0x400 + 0x200) as usize;
    // Point unwind info at a section with no backing bytes.
    put_u32(&mut bytes, pdata + 8, 0x3FFF);
    let image = pe64::parse(&bytes).unwrap();
    // section_at(0x3FFF) is inside .xdata span, but read_rva(4) at end fails.
    // Directory-level rejection is acceptable; otherwise unwind must fail cleanly.
    if let Ok(funcs) = pe64::exception_directory(&image) {
        assert!(
            matches!(
                pe64::unwind_info(&image, &funcs[0]),
                Err(Pe64Error::Malformed(_))
            ),
            "expected Malformed unwind"
        );
    }
}
