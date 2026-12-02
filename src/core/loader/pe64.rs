//! PE32+ (PE64) loader for Xbox One / Xbox Series X|S executables — Phase 25.
//!
//! This is a real parser for the format documented by ScarlettX's README
//! (PE32+ mapping, DIR64/HIGHLOW relocations, named/ordinal IAT, API-set
//! redirection). No ScarlettX source code was copied — the local reference
//! has no LICENSE file, so only format behaviour is reimplemented here.
//!
//! A normal Windows `.exe` and an Xbox GDK game both use PE32+; the
//! distinguishing evidence is the package manifest (`MicrosoftGame.Config`)
//! and the imported Xbox runtime DLLs (`d3d12_xs.dll`, `xgameruntime.dll`,
//! `xmem.dll`, ...), not the file extension alone.

use std::fmt;

/// Architecture constants.
pub const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
pub const PE32PLUS_MAGIC: u16 = 0x20B;

/// Base relocation types used by x86-64 PE images.
pub const RELOC_ABSOLUTE: u16 = 0;
pub const RELOC_HIGH: u16 = 1;
pub const RELOC_LOW: u16 = 2;
pub const RELOC_HIGHLOW: u16 = 3;
pub const RELOC_DIR64: u16 = 10;

/// Parsed IMAGE_TLS_DIRECTORY64 fields, stored as RVAs.
///
/// xHoly supports a synchronous, callback-free subset only. Absent or
/// unsupported forms are rejected by `tls_init_plan`, never guessed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsDirectory {
    pub start_rva: u32,
    pub end_rva: u32,
    pub index_rva: u32,
    pub callbacks_rva: u32,
    pub zero_fill: u32,
    pub characteristics: u32,
}

/// Deterministic TLS initialization plan derived from a validated image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsPlan {
    /// Copy of the TLS template bytes from the image file.
    pub template: Vec<u8>,
    /// RVA of the 4-byte TLS index slot.
    pub index_rva: u32,
    /// Additional zero-filled bytes after the template.
    pub zero_fill: u32,
}

/// A parsed PE32+ section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Name (up to 8 bytes).
    pub name: String,
    /// Virtual size.
    pub virtual_size: u32,
    /// RVA of the section.
    pub virtual_address: u32,
    /// Size of raw data in the file.
    pub raw_size: u32,
    /// File offset of raw data.
    pub raw_pointer: u32,
    /// Section characteristics.
    pub characteristics: u32,
}

/// One imported symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// Import by ordinal (high bit set in the thunk).
    ByOrdinal(u16),
    /// Import by name (RVA into the hint/name table).
    ByName(u32),
}

/// One imported DLL descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDescriptor {
    /// DLL name (e.g. `d3d12_xs.dll`).
    pub dll: String,
    /// Symbols imported from the DLL.
    pub symbols: Vec<Import>,
    /// RVA of the first thunk (IAT), used when applying bindings.
    pub first_thunk: u32,
}

/// One base relocation entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relocation {
    /// Relocation type (`DIR64`, `HIGHLOW`, ...).
    pub kind: u16,
    /// RVA of the patch site.
    pub rva: u32,
}

/// A parsed PE32+ image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pe64Image {
    /// Machine field (expected `IMAGE_FILE_MACHINE_AMD64`).
    pub machine: u16,
    /// Preferred image base VA.
    pub image_base: u64,
    /// Entry-point RVA.
    pub entry_rva: u32,
    /// SizeOfImage.
    pub size_of_image: u32,
    /// SizeOfHeaders.
    pub size_of_headers: u32,
    /// Subsystem (2 = GUI).
    pub subsystem: u16,
    /// Sections.
    pub sections: Vec<Section>,
    /// Imports (empty when the file has no import directory).
    pub imports: Vec<ImportDescriptor>,
    /// Base relocations.
    pub relocations: Vec<Relocation>,
    /// TLS directory (data directory index 9), when present.
    pub tls: Option<TlsDirectory>,
    /// Raw file bytes (kept for mapping).
    pub bytes: Vec<u8>,
}

impl Pe64Image {
    /// Absolute VA of the entry point.
    pub fn entry_va(&self) -> u64 {
        self.image_base.wrapping_add(self.entry_rva as u64)
    }

    /// Section containing `rva`, if any.
    pub fn section_at(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|s| {
            let span = s.virtual_size.max(s.raw_size);
            rva >= s.virtual_address && (rva as u64) < s.virtual_address as u64 + span as u64
        })
    }

    /// Read bytes at `rva` from the raw file image.
    pub fn read_rva(&self, rva: u32, len: usize) -> Option<&[u8]> {
        let section = self.section_at(rva)?;
        let offset = section.raw_pointer as usize + (rva - section.virtual_address) as usize;
        self.bytes.get(offset..offset + len)
    }

    /// Read a NUL-terminated string at `rva`.
    pub fn string_at(&self, rva: u32) -> Option<String> {
        let section = self.section_at(rva)?;
        let start = section.raw_pointer as usize + (rva - section.virtual_address) as usize;
        let tail = self.bytes.get(start..)?;
        let end = tail.iter().position(|b| *b == 0)? + start;
        Some(String::from_utf8_lossy(self.bytes.get(start..end)?).into_owned())
    }

    /// Resolve an import hint/name table entry to its symbol name.
    /// The first two bytes are the hint and are skipped.
    pub fn import_name(&self, rva: u32) -> Option<String> {
        let section = self.section_at(rva)?;
        let start = section.raw_pointer as usize + (rva - section.virtual_address) as usize + 2;
        let end = self.bytes.get(start..)?.iter().position(|b| *b == 0)? + start;
        Some(String::from_utf8_lossy(&self.bytes[start..end]).into_owned())
    }

    /// Whether the imports suggest an Xbox GDK title rather than a normal
    /// Windows application (evidence-based, never inferred from `.exe`).
    pub fn looks_like_xbox_gdk(&self) -> bool {
        const XBOX_DLLS: &[&str] = &[
            "d3d12_xs.dll",
            "xgameruntime.dll",
            "xmem.dll",
            "xg_xs.dll",
            "dstorage_xs.dll",
            "xaudio2_xs.dll",
            "GameInput.dll",
        ];
        self.imports.iter().any(|d| {
            let lower = d.dll.to_ascii_lowercase();
            XBOX_DLLS.iter().any(|x| lower == *x)
        })
    }
}

/// Loader failure — no panics on malformed input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pe64Error {
    /// Too short or bad DOS signature.
    NotPe,
    /// Bad PE signature / unsupported machine / not PE32+.
    Unsupported(&'static str),
    /// A structure was truncated or inconsistent.
    Malformed(&'static str),
}

impl fmt::Display for Pe64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPe => write!(f, "not a PE image"),
            Self::Unsupported(s) => write!(f, "unsupported PE64 image: {s}"),
            Self::Malformed(s) => write!(f, "malformed PE64 image: {s}"),
        }
    }
}
impl std::error::Error for Pe64Error {}

fn u16at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}
fn u32at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}
fn u64at(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?))
}

/// Parse a PE32+ image from raw bytes.
pub fn parse(data: &[u8]) -> Result<Pe64Image, Pe64Error> {
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        return Err(Pe64Error::NotPe);
    }
    let pe = u32at(data, 0x3C).ok_or(Pe64Error::Malformed("e_lfanew"))? as usize;
    if data.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(Pe64Error::NotPe);
    }
    let coff = pe + 4;
    let machine = u16at(data, coff).ok_or(Pe64Error::Malformed("machine"))?;
    if machine != IMAGE_FILE_MACHINE_AMD64 {
        return Err(Pe64Error::Unsupported("machine is not x86-64"));
    }
    let section_count = u16at(data, coff + 2).ok_or(Pe64Error::Malformed("sections"))? as usize;
    let optional_size =
        u16at(data, coff + 16).ok_or(Pe64Error::Malformed("optional size"))? as usize;
    let optional = coff + 20;
    if u16at(data, optional) != Some(PE32PLUS_MAGIC) {
        return Err(Pe64Error::Unsupported("not PE32+"));
    }
    let entry_rva = u32at(data, optional + 16).ok_or(Pe64Error::Malformed("entry"))?;
    let image_base = u64at(data, optional + 24).ok_or(Pe64Error::Malformed("image base"))?;
    let size_of_image = u32at(data, optional + 56).ok_or(Pe64Error::Malformed("SizeOfImage"))?;
    let size_of_headers =
        u32at(data, optional + 60).ok_or(Pe64Error::Malformed("SizeOfHeaders"))?;
    let subsystem = u16at(data, optional + 68).unwrap_or(0);
    let dir_count = u32at(data, optional + 108).unwrap_or(0) as usize;
    if optional_size < 112 || optional + optional_size > data.len() {
        return Err(Pe64Error::Malformed("optional header"));
    }

    let mut sections = Vec::with_capacity(section_count);
    let section_table = optional + optional_size;
    for i in 0..section_count {
        let o = section_table + i * 40;
        if o + 40 > data.len() {
            return Err(Pe64Error::Malformed("section table"));
        }
        let name = String::from_utf8_lossy(&data[o..o + 8])
            .trim_matches('\0')
            .to_string();
        sections.push(Section {
            name,
            virtual_size: u32at(data, o + 8).unwrap_or(0),
            virtual_address: u32at(data, o + 12).unwrap_or(0),
            raw_size: u32at(data, o + 16).unwrap_or(0),
            raw_pointer: u32at(data, o + 20).unwrap_or(0),
            characteristics: u32at(data, o + 36).unwrap_or(0),
        });
    }

    let dir = |index: usize| -> Option<(u32, u32)> {
        if index >= dir_count || 112 + index * 8 + 8 > optional_size {
            return None;
        }
        let o = optional + 112 + index * 8;
        Some((u32at(data, o)?, u32at(data, o + 4)?))
    };

    // Import directory (index 1).
    let mut imports = Vec::new();
    if let Some((import_rva, _)) = dir(1) {
        if import_rva != 0 {
            let mut cursor = import_rva;
            for _ in 0..256 {
                let fields = [
                    u32at(
                        data,
                        file_offset(&sections, cursor).ok_or(Pe64Error::Malformed("rva"))?,
                    ),
                    u32at(
                        data,
                        file_offset(&sections, cursor + 4).ok_or(Pe64Error::Malformed("rva"))?,
                    ),
                    u32at(
                        data,
                        file_offset(&sections, cursor + 8).ok_or(Pe64Error::Malformed("rva"))?,
                    ),
                    u32at(
                        data,
                        file_offset(&sections, cursor + 12).ok_or(Pe64Error::Malformed("rva"))?,
                    ),
                    u32at(
                        data,
                        file_offset(&sections, cursor + 16).ok_or(Pe64Error::Malformed("rva"))?,
                    ),
                ];
                let f: Vec<u32> = fields.into_iter().flatten().collect();
                if f.len() != 5 || f.iter().all(|v| *v == 0) {
                    break;
                }
                let dll = data
                    .get(file_offset(&sections, f[3]).ok_or(Pe64Error::Malformed("rva"))?)
                    .and_then(|_| {
                        let start = file_offset(&sections, f[3])?;
                        let end = data[start..].iter().position(|b| *b == 0)? + start;
                        Some(String::from_utf8_lossy(&data[start..end]).into_owned())
                    })
                    .unwrap_or_default();
                let thunk_rva = if f[4] != 0 { f[4] } else { f[0] };
                let mut symbols = Vec::new();
                let mut t = thunk_rva;
                for _ in 0..4096 {
                    let off = file_offset(&sections, t).ok_or(Pe64Error::Malformed("rva"))?;
                    let value = u64at(data, off).ok_or(Pe64Error::Malformed("IAT"))?;
                    if value == 0 {
                        break;
                    }
                    if value & (1u64 << 63) != 0 {
                        symbols.push(Import::ByOrdinal((value & 0xFFFF) as u16));
                    } else {
                        symbols.push(Import::ByName(value as u32));
                    }
                    t = t
                        .checked_add(8)
                        .ok_or(Pe64Error::Malformed("IAT overflow"))?;
                }
                imports.push(ImportDescriptor {
                    dll,
                    symbols,
                    first_thunk: f[4],
                });
                cursor = cursor
                    .checked_add(20)
                    .ok_or(Pe64Error::Malformed("import overflow"))?;
            }
        }
    }

    // Base relocation directory (index 5).
    let mut relocations = Vec::new();
    if let Some((reloc_rva, reloc_size)) = dir(5) {
        if reloc_rva != 0 && reloc_size != 0 {
            let mut block = reloc_rva;
            let end = reloc_rva.saturating_add(reloc_size);
            while block < end {
                let page = u32at(
                    data,
                    file_offset(&sections, block).ok_or(Pe64Error::Malformed("rva"))?,
                )
                .ok_or(Pe64Error::Malformed("reloc block"))?;
                let block_size = u32at(
                    data,
                    file_offset(&sections, block + 4).ok_or(Pe64Error::Malformed("rva"))?,
                )
                .ok_or(Pe64Error::Malformed("reloc size"))?;
                if block_size < 8 {
                    break;
                }
                let count = (block_size - 8) / 2;
                for i in 0..count {
                    let entry = u16at(
                        data,
                        file_offset(&sections, block + 8 + i * 2)
                            .ok_or(Pe64Error::Malformed("rva"))?,
                    )
                    .ok_or(Pe64Error::Malformed("reloc entry"))?;
                    let kind = entry >> 12;
                    let offset = entry & 0x0FFF;
                    if kind != RELOC_ABSOLUTE {
                        relocations.push(Relocation {
                            kind,
                            rva: page + offset as u32,
                        });
                    }
                }
                block = block.saturating_add(block_size);
            }
        }
    }

    // TLS directory (index 9). Fields are stored as RVAs so validation
    // does not depend on the preferred image base being available.
    let tls = if let Some((tls_rva, tls_size)) = dir(9) {
        if tls_rva != 0 && tls_size != 0 {
            let off =
                file_offset(&sections, tls_rva).ok_or(Pe64Error::Malformed("TLS directory RVA"))?;
            if off + 40 > data.len() {
                return Err(Pe64Error::Malformed("TLS directory outside file"));
            }
            let va_to_rva = |va: u64| -> Result<u32, Pe64Error> {
                // A zero VA means "absent" for callback/index fields.
                if va == 0 {
                    return Ok(0);
                }
                let rel = va
                    .checked_sub(image_base)
                    .ok_or(Pe64Error::Malformed("TLS VA below image base"))?;
                u32::try_from(rel).map_err(|_| Pe64Error::Malformed("TLS VA overflow"))
            };
            Some(TlsDirectory {
                start_rva: va_to_rva(u64at(data, off).ok_or(Pe64Error::Malformed("TLS start"))?)?,
                end_rva: va_to_rva(u64at(data, off + 8).ok_or(Pe64Error::Malformed("TLS end"))?)?,
                index_rva: va_to_rva(
                    u64at(data, off + 16).ok_or(Pe64Error::Malformed("TLS index"))?,
                )?,
                callbacks_rva: va_to_rva(
                    u64at(data, off + 24).ok_or(Pe64Error::Malformed("TLS callbacks"))?,
                )?,
                zero_fill: u32at(data, off + 32).unwrap_or(0),
                characteristics: u32at(data, off + 36).unwrap_or(0),
            })
        } else {
            None
        }
    } else {
        None
    };

    Ok(Pe64Image {
        machine,
        image_base,
        entry_rva,
        size_of_image,
        size_of_headers,
        subsystem,
        sections,
        imports,
        relocations,
        tls,
        bytes: data.to_vec(),
    })
}

/// Upper bound on xHoly's synthetic zero-fill block (emulator policy).
pub const MAX_TLS_ZERO_FILL: u32 = 1024 * 1024;

/// Build a deterministic TLS initialization plan for a parsed image.
///
/// Supported subset: no TLS callbacks, zero `Characteristics`, a template
/// fully backed by raw section data, and a bounded zero-fill length. Any
/// other configuration is rejected explicitly instead of being guessed at.
pub fn tls_init_plan(image: &Pe64Image) -> Result<Option<TlsPlan>, Pe64Error> {
    let Some(tls) = image.tls.as_ref() else {
        return Ok(None);
    };
    if tls.callbacks_rva != 0 {
        return Err(Pe64Error::Malformed(
            "TLS callbacks are not supported by xHoly",
        ));
    }
    if tls.characteristics != 0 {
        return Err(Pe64Error::Malformed(
            "unsupported TLS Characteristics value",
        ));
    }
    if tls.start_rva > tls.end_rva || tls.end_rva > image.size_of_image {
        return Err(Pe64Error::Malformed("TLS template range outside image"));
    }
    if tls.index_rva == 0
        || tls
            .index_rva
            .checked_add(4)
            .is_none_or(|end| end > image.size_of_image)
    {
        return Err(Pe64Error::Malformed("TLS index slot outside image"));
    }
    if tls.zero_fill > MAX_TLS_ZERO_FILL {
        return Err(Pe64Error::Malformed("TLS zero-fill exceeds emulator limit"));
    }
    let len = (tls.end_rva - tls.start_rva) as usize;
    if len > MAX_TLS_ZERO_FILL as usize {
        return Err(Pe64Error::Malformed("TLS template exceeds emulator limit"));
    }
    let mut template = Vec::with_capacity(len);
    for rva in tls.start_rva..tls.end_rva {
        let off = file_offset(&image.sections, rva)
            .ok_or(Pe64Error::Malformed("TLS template outside raw data"))?;
        let byte = *image
            .bytes
            .get(off)
            .ok_or(Pe64Error::Malformed("TLS template byte missing"))?;
        template.push(byte);
    }
    Ok(Some(TlsPlan {
        template,
        index_rva: tls.index_rva,
        zero_fill: tls.zero_fill,
    }))
}

/// Convert an RVA to a file offset using the section table.
pub fn file_offset(sections: &[Section], rva: u32) -> Option<usize> {
    if rva < 0x1000 {
        // Headers are mapped at RVA 0.
        return Some(rva as usize);
    }
    sections.iter().find_map(|s| {
        if rva >= s.virtual_address && (rva as u64) < s.virtual_address as u64 + s.raw_size as u64 {
            Some(s.raw_pointer as usize + (rva - s.virtual_address) as usize)
        } else {
            None
        }
    })
}

/// Structural validation of a parsed PE32+ image.
///
/// [`parse`] already checks the DOS/COFF/optional headers, the machine
/// type and the PE32+ magic. This function additionally checks the
/// *layout* the loader is about to trust:
///
/// * `SizeOfImage`/`SizeOfHeaders` are consistent with the file,
/// * every section fits inside `SizeOfImage` and inside the file,
/// * no section overlaps the headers or a previous section,
/// * the entry point lies inside the image.
///
/// It is deliberately not called from [`parse`]: read-only import
/// analysis must keep working on any parseable file. The guest loading
/// path calls it before mapping anything into guest memory.
pub fn validate(image: &Pe64Image) -> Result<(), Pe64Error> {
    if image.size_of_image == 0 {
        return Err(Pe64Error::Malformed("SizeOfImage is zero"));
    }
    if image.size_of_headers == 0 || image.size_of_headers > image.size_of_image {
        return Err(Pe64Error::Malformed("SizeOfHeaders exceeds SizeOfImage"));
    }
    if image.size_of_headers as usize > image.bytes.len() {
        return Err(Pe64Error::Malformed("SizeOfHeaders exceeds file size"));
    }
    if image.entry_rva != 0 && image.entry_rva >= image.size_of_image {
        return Err(Pe64Error::Malformed("entry point outside the image"));
    }
    // End of the mapped header region in RVA space.
    let mut prev_end = u64::from(image.size_of_headers);
    for section in &image.sections {
        let span = u64::from(section.virtual_size.max(section.raw_size));
        let start = u64::from(section.virtual_address);
        let end = start
            .checked_add(span)
            .ok_or(Pe64Error::Malformed("section range overflows"))?;
        if end > u64::from(image.size_of_image) {
            return Err(Pe64Error::Malformed("section exceeds SizeOfImage"));
        }
        if section.raw_size != 0 {
            let raw_end = u64::from(section.raw_pointer).checked_add(u64::from(section.raw_size));
            match raw_end {
                Some(raw_end) if raw_end > image.bytes.len() as u64 => {
                    return Err(Pe64Error::Malformed("section raw data exceeds file size"));
                }
                Some(_) => {}
                None => return Err(Pe64Error::Malformed("section raw range overflows")),
            }
            if u64::from(section.raw_pointer) < u64::from(image.size_of_headers) {
                return Err(Pe64Error::Malformed("section raw data overlaps headers"));
            }
        }
        if start < prev_end {
            return Err(Pe64Error::Malformed("section overlaps a previous section"));
        }
        prev_end = prev_end.max(end);
    }
    // M35: the entry point must lie in a section marked executable, not
    // merely anywhere inside SizeOfImage (a zero-filled gap would pass).
    if image.entry_rva != 0 {
        let executable = image.sections.iter().any(|section| {
            let start = u64::from(section.virtual_address);
            let span = u64::from(section.virtual_size.max(section.raw_size));
            let in_section = u64::from(image.entry_rva) >= start
                && u64::from(image.entry_rva) < start.saturating_add(span);
            // IMAGE_SCN_MEM_EXECUTE (0x2000_0000) is required; CNT_CODE
            // alone does not make a section executable.
            in_section && section.characteristics & 0x2000_0000 != 0
        });
        if !executable {
            return Err(Pe64Error::Malformed(
                "entry point is not in an executable section",
            ));
        }
    }
    // Relocation sites must lie inside a mapped section.
    for reloc in &image.relocations {
        if image.section_at(reloc.rva).is_none() {
            return Err(Pe64Error::Malformed("relocation site outside a section"));
        }
    }
    // TLS is validated with the same rules the guest loader will use.
    // Unsupported callback/characteristic forms are rejected here.
    let _ = tls_init_plan(image)?;
    Ok(())
}

/// Map headers and sections into a flat guest image of `SizeOfImage` bytes.
pub fn map_image(image: &Pe64Image) -> Result<Vec<u8>, Pe64Error> {
    let mut out = vec![0u8; image.size_of_image as usize];
    let headers = image.size_of_headers as usize;
    if headers > out.len() {
        return Err(Pe64Error::Malformed("SizeOfHeaders"));
    }
    out[..headers].copy_from_slice(&image.bytes[..headers.min(image.bytes.len())]);
    for section in &image.sections {
        let dst = section.virtual_address as usize;
        let src = section.raw_pointer as usize;
        let len = section.raw_size as usize;
        if dst + len > out.len() || src + len > image.bytes.len() {
            return Err(Pe64Error::Malformed("section bounds"));
        }
        out[dst..dst + len].copy_from_slice(&image.bytes[src..src + len]);
    }
    Ok(out)
}

/// Apply base relocations to a mapped image.
///
/// `delta = actual_base - preferred_base`; unsupported relocation types are
/// reported instead of being silently ignored.
pub fn apply_relocations(
    mapped: &mut [u8],
    image: &Pe64Image,
    actual_base: u64,
) -> Result<usize, Pe64Error> {
    // M35: reject unsupported relocation kinds even when the base is
    // unchanged; otherwise a malformed image silently passes at its
    // preferred base and fails only after being relocated.
    if image
        .relocations
        .iter()
        .any(|r| r.kind != RELOC_DIR64 && r.kind != RELOC_HIGHLOW)
    {
        return Err(Pe64Error::Unsupported("relocation type"));
    }
    let delta = actual_base.wrapping_sub(image.image_base);
    if delta == 0 {
        return Ok(0);
    }
    let mut applied = 0usize;
    for reloc in &image.relocations {
        let off = reloc.rva as usize;
        match reloc.kind {
            RELOC_DIR64 => {
                let slice = mapped
                    .get_mut(off..off + 8)
                    .ok_or(Pe64Error::Malformed("DIR64 site"))?;
                let value = u64::from_le_bytes(slice.try_into().unwrap());
                slice.copy_from_slice(&value.wrapping_add(delta).to_le_bytes());
                applied += 1;
            }
            RELOC_HIGHLOW => {
                let slice = mapped
                    .get_mut(off..off + 4)
                    .ok_or(Pe64Error::Malformed("HIGHLOW site"))?;
                let value = u32::from_le_bytes(slice.try_into().unwrap());
                slice.copy_from_slice(&value.wrapping_add(delta as u32).to_le_bytes());
                applied += 1;
            }
            _ => return Err(Pe64Error::Unsupported("relocation type")),
        }
    }
    Ok(applied)
}

/// Bind one IAT slot to an HLE handler address.
pub fn bind_iat(mapped: &mut [u8], rva: u32, handler: u64) -> Result<(), Pe64Error> {
    let off = rva as usize;
    let slice = mapped
        .get_mut(off..off + 8)
        .ok_or(Pe64Error::Malformed("IAT slot"))?;
    slice.copy_from_slice(&handler.to_le_bytes());
    Ok(())
}

/// Generate a tiny synthetic PE32+ image for first-boot tests.
/// Build a tiny synthetic PE32+ image (one .text section, one DIR64
/// relocation, one import descriptor). All fixtures are generated from
/// source — no third-party binaries are used.
pub fn synthetic_pe() -> Vec<u8> {
    build_synthetic_pe(None)
}

/// Build a synthetic PE32+ image whose entry point calls `module!symbol`
/// through its IAT slot.
///
/// The generated x86-64 entry code is:
///
/// ```text
/// mov  ecx, 64            ; argument 0 (Microsoft x64 convention)
/// xor  edx, edx           ; argument 1 = 0
/// call qword ptr [rip+X]  ; indirect call through the IAT slot
/// mov  qword ptr [rax], 0x11
/// ret
/// ```
///
/// Limits (asserted): `module` ≤ 15 bytes, `symbol` ≤ 61 bytes. The
/// base-relocation directory is cleared because the fixture's DIR64 test
/// patch site overlaps the entry code. Like [`synthetic_pe`] this is a
/// fixture generated from source — no third-party binary is involved.
/// Build a self-contained synthetic guest for the M33 first-boot test.
///
/// Starts from [`synthetic_pe_calling`] (`xmem.dll!XMemAlloc`) and replaces
/// only the entry code. The guest passes `(64, 0)` in `RCX`/`RDX`, calls the
/// single IAT slot, writes a marker through the returned guest pointer and
/// finishes with a documented status in `RAX`:
///
/// | Bytes | Instruction | Purpose |
/// |---|---|---|
/// | `B9 40 00 00 00` | `mov ecx, 64` | `XMemAlloc(size=64, …)` |
/// | `31 D2` | `xor edx, edx` | `XMemAlloc(…, attributes=0)` |
/// | `FF 15 F3 05 00 00` | `call [rip+0x5f3]` | IAT slot at RVA `0x1600` |
/// | `48 C7 00 11 00 00 00` | `mov qword [rax], 0x11` | guest heap marker |
/// | `B8 33 4D 00 00` | `mov eax, 0x4D33` | **documented exit status** |
/// | `C3` | `ret` | entry return sentinel |
///
/// `0x4D33` ("M33") is a synthetic marker chosen by xHoly. It is **not** an
/// Xbox status code. Every opcode is in the supported x86-64 subset; no
/// CPU extension is required.
pub const SYNTHETIC_BOOT_STATUS: u64 = 0x4D33;
/// Marker the synthetic guest writes through the HLE-returned pointer.
pub const SYNTHETIC_BOOT_MARKER: u64 = 0x11;

/// Byte encoding of the M33 guest entry code (RVA `0x1000`, file `0x400`).
pub const SYNTHETIC_BOOT_CODE: &[u8] = &[
    0xB9, 0x40, 0x00, 0x00, 0x00, // mov ecx, 64
    0x31, 0xD2, // xor edx, edx
    0xFF, 0x15, 0xF3, 0x05, 0x00, 0x00, // call [rip+0x5f3] -> RVA 0x1600
    0x48, 0xC7, 0x00, 0x11, 0x00, 0x00, 0x00, // mov qword [rax], 0x11
    0xB8, 0x33, 0x4D, 0x00, 0x00, // mov eax, 0x4D33 (status)
    0xC3, // ret
];

pub fn synthetic_boot_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_BOOT_CODE.len()].copy_from_slice(SYNTHETIC_BOOT_CODE);
    bytes
}

/// Expected guest result of [`synthetic_compute_guest`] (M35).
///
/// Loop sum (5 × 3 = 15) plus the `SETcc` success bit (1) = **16**.
pub const SYNTHETIC_COMPUTE_RESULT: u64 = 16;

/// Byte encoding of the M35 compute guest (RVA `0x1000`, file `0x400`).
///
/// | Offset | Bytes | Instruction | Purpose |
/// |---|---|---|---|
/// | 0x00 | `B9 03 00 00 00` | `mov ecx, 3` | loop counter |
/// | 0x05 | `31 C0` | `xor eax, eax` | accumulator = 0 |
/// | 0x07 | `83 C0 05` | `add eax, 5` | accumulate |
/// | 0x0A | `FF C9` | `dec ecx` | counter-- (preserves CF) |
/// | 0x0C | `75 F9` | `jnz -7` | loop back to 0x07 |
/// | 0x0E | `48 8D 48 01` | `lea rcx, [rax+1]` | size = 15 + 1 = 16 (RCX = arg0) |
/// | 0x12 | `31 D2` | `xor edx, edx` | attributes = 0 (RDX = arg1) |
/// | 0x14 | `41 89 C0` | `mov r8d, eax` | preserve the loop sum across HLE |
/// | 0x17 | `FF 15 <disp32>` | `call [rip+disp]` | IAT slot RVA 0x1600 |
/// | 0x1D | `85 C0` | `test eax, eax` | pointer non-zero? |
/// | 0x1F | `0F 95 C1` | `setnz cl` | CL = 1 on success |
/// | 0x22 | `0F B6 C9` | `movzx ecx, cl` | zero-extend the bit |
/// | 0x25 | `44 01 C1` | `add ecx, r8d` | ECX = 1 + 15 = 16 |
/// | 0x28 | `89 C8` | `mov eax, ecx` | result in RAX |
/// | 0x2A | `C3` | `ret` | sentinel |
///
/// The displacement at 0x19 is `0x1600 - (0x1000 + 0x1D) = 0x5E3`.
pub const SYNTHETIC_COMPUTE_CODE: &[u8] = &[
    0xB9, 0x03, 0x00, 0x00, 0x00, // mov ecx, 3
    0x31, 0xC0, // xor eax, eax
    0x83, 0xC0, 0x05, // add eax, 5
    0xFF, 0xC9, // dec ecx
    0x75, 0xF9, // jnz -7 -> 0x07
    0x48, 0x8D, 0x48, 0x01, // lea rcx, [rax+1] (size=16 in arg0)
    0x31, 0xD2, // xor edx, edx (attributes=0 in arg1)
    0x41, 0x89, 0xC0, // mov r8d, eax (preserve loop sum)
    0xFF, 0x15, 0xE3, 0x05, 0x00, 0x00, // call [rip+0x5e3] -> 0x1600
    0x85, 0xC0, // test eax, eax
    0x0F, 0x95, 0xC1, // setnz cl
    0x0F, 0xB6, 0xC9, // movzx ecx, cl
    0x44, 0x01, 0xC1, // add ecx, r8d
    0x89, 0xC8, // mov eax, ecx
    0xC3, // ret
];

/// Build a more complex self-authored guest for M35.
///
/// Combines a counted loop, INC/DEC-style counter update, conditional
/// branch, LEA address arithmetic, an HLE allocation, `TEST`/`SETcc` and
/// `MOVZX`. The returned `RAX` must equal [`SYNTHETIC_COMPUTE_RESULT`].
pub fn synthetic_compute_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_COMPUTE_CODE.len()].copy_from_slice(SYNTHETIC_COMPUTE_CODE);
    bytes
}

/// Expected result of [`synthetic_multi_hle_guest`]: 64 (saved size) + 1
/// (first `VmTicks` value).
pub const SYNTHETIC_MULTI_RESULT: u64 = 65;
/// Marker the multi-HLE guest writes through its allocation.
pub const SYNTHETIC_MULTI_MARKER: u64 = 0x22;

/// Entry code of the M36 multi-module guest (RVA `0x1000`).
///
/// | Offset | Encoding | Meaning |
/// |---|---|---|
/// | 0x00 | `B9 40 00 00 00` | `mov ecx, 64` (XMemAlloc size) |
/// | 0x05 | `31 D2` | `xor edx, edx` (attributes 0) |
/// | 0x07 | `41 89 C8` | `mov r8d, ecx` (preserve 64) |
/// | 0x0A | `FF 15 F0 05 00 00` | `call [0x1600]` → XMemAlloc |
/// | 0x10 | `48 C7 00 22 00 00 00` | `mov qword [rax], 0x22` |
/// | 0x17 | `31 C9` | `xor ecx, ecx` (VmTicks has arity 0) |
/// | 0x19 | `FF 15 F1 05 00 00` | `call [0x1610]` → VmTicks |
/// | 0x1F | `44 01 C0` | `add eax, r8d` (1 + 64 = 65) |
/// | 0x22 | `C3` | `ret` |
pub const SYNTHETIC_MULTI_CODE: &[u8] = &[
    0xB9, 0x40, 0x00, 0x00, 0x00, // mov ecx, 64
    0x31, 0xD2, // xor edx, edx
    0x41, 0x89, 0xC8, // mov r8d, ecx
    0xFF, 0x15, 0xF0, 0x05, 0x00, 0x00, // call [rip+0x5f0] -> RVA 0x1600
    0x48, 0xC7, 0x00, 0x22, 0x00, 0x00, 0x00, // mov qword [rax], 0x22
    0x31, 0xC9, // xor ecx, ecx
    0xFF, 0x15, 0xF1, 0x05, 0x00, 0x00, // call [rip+0x5f1] -> RVA 0x1610
    0x44, 0x01, 0xC0, // add eax, r8d
    0xC3, // ret
];

/// Build a source-generated PE32+ guest with **two import descriptors**.
///
/// Descriptor 1: `xmem.dll!XMemAlloc` at IAT RVA `0x1600`.
/// Descriptor 2: `xh_vm.sys.dll!VmTicks` at IAT RVA `0x1610`.
/// Both modules are dispatched through the single HLE runtime; the second
/// one is an explicitly named xHoly VM scaffold service, never an Xbox API.
pub fn synthetic_multi_hle_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    // Second descriptor at file 0x814 (RVA 0x1414); an all-zero descriptor
    // at 0x828 terminates the import table.
    bytes[0x820..0x824].copy_from_slice(&0x1520u32.to_le_bytes()); // Name RVA
    bytes[0x824..0x828].copy_from_slice(&0x1610u32.to_le_bytes()); // FirstThunk
                                                                   // Second DLL name and hint/name entry.
    bytes[0x920..0x92E].copy_from_slice(b"xh_vm.sys.dll\0");
    bytes[0x950..0x952].copy_from_slice(&0u16.to_le_bytes());
    bytes[0x952..0x95A].copy_from_slice(b"VmTicks\0");
    // Second IAT slot + terminator.
    bytes[0xA10..0xA18].copy_from_slice(&0x1550u64.to_le_bytes());
    bytes[0xA18..0xA20].fill(0);
    bytes[0x400..0x400 + SYNTHETIC_MULTI_CODE.len()].copy_from_slice(SYNTHETIC_MULTI_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M49 lifecycle guest.
pub const SYNTHETIC_LIFECYCLE_SUCCESS: u64 = 0x4D39;

/// Marker the M49 lifecycle guest stores in and reads back from its
/// allocation.
pub const SYNTHETIC_LIFECYCLE_MARKER: u32 = 0x22;

/// Entry code of the M49 lifecycle guest (RVA `0x1000`).
///
/// The program allocates 64 bytes, stores a marker, reads it back, compares
/// it, calls an argument-free Xbox query, frees the allocation and exits
/// with a defined marker. Every branch targets the explicit failure path.
///
/// | Offset | Encoding | Meaning |
/// |---|---|---|
/// | 0x00 | `B9 40 00 00 00` | `mov ecx, 64` (allocation size) |
/// | 0x05 | `31 D2` | `xor edx, edx` (raw attributes 0) |
/// | 0x07 | `FF 15 F3 05 00 00` | `call [0x1600]` → XMemAlloc |
/// | 0x0D | `48 89 C3` | `mov rbx, rax` (keep guest pointer) |
/// | 0x10 | `48 C7 03 22 00 00 00` | `mov qword [rbx], 0x22` |
/// | 0x17 | `48 8B 0B` | `mov rcx, [rbx]` |
/// | 0x1A | `83 F9 22` | `cmp ecx, 0x22` |
/// | 0x1D | `75 1C` | `jne` failure |
/// | 0x1F | `FF 15 FB 05 00 00` | `call [0x1620]` → XMemIsToolsMemAvailable |
/// | 0x25 | `48 85 C0` | `test rax, rax` (must be FALSE = 0) |
/// | 0x28 | `75 11` | `jne` failure |
/// | 0x2A | `48 89 D9` | `mov rcx, rbx` (pointer to free) |
/// | 0x2D | `31 D2` | `xor edx, edx` (attributes 0) |
/// | 0x2F | `FF 15 DB 05 00 00` | `call [0x1610]` → XMemFree |
/// | 0x35 | `B8 39 4D 00 00` | `mov eax, 0x4D39` (success) |
/// | 0x3A | `C3` | `ret` (entry sentinel) |
/// | 0x3B | `B8 00 00 00 00` | failure: `mov eax, 0` |
/// | 0x40 | `C3` | `ret` |
pub const SYNTHETIC_LIFECYCLE_CODE: &[u8] = &[
    0xB9, 0x40, 0x00, 0x00, 0x00, // mov ecx, 64
    0x31, 0xD2, // xor edx, edx
    0xFF, 0x15, 0xF3, 0x05, 0x00, 0x00, // call [0x1600] XMemAlloc
    0x48, 0x89, 0xC3, // mov rbx, rax
    0x48, 0xC7, 0x03, 0x22, 0x00, 0x00, 0x00, // mov qword [rbx], 0x22
    0x48, 0x8B, 0x0B, // mov rcx, [rbx]
    0x83, 0xF9, 0x22, // cmp ecx, 0x22
    0x75, 0x1C, // jne failure
    0xFF, 0x15, 0xFB, 0x05, 0x00, 0x00, // call [0x1620] XMemIsToolsMemAvailable
    0x48, 0x85, 0xC0, // test rax, rax
    0x75, 0x11, // jne failure
    0x48, 0x89, 0xD9, // mov rcx, rbx
    0x31, 0xD2, // xor edx, edx
    0xFF, 0x15, 0xDB, 0x05, 0x00, 0x00, // call [0x1610] XMemFree
    0xB8, 0x39, 0x4D, 0x00, 0x00, // mov eax, 0x4D39
    0xC3, // ret (success)
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, // ret (failure)
];

/// Build a PE32+ guest with three `xmem.dll` import descriptors:
/// `XMemAlloc` (IAT `0x1600`), `XMemFree` (`0x1610`) and
/// `XMemIsToolsMemAvailable` (`0x1620`). The entry code performs a full
/// allocate → write → read → compare → query → free → exit lifecycle.
pub fn synthetic_lifecycle_guest() -> Vec<u8> {
    let mut bytes = synthetic_multi_hle_guest();
    // Replace the second descriptor's VM import with XMemFree and append a
    // third descriptor plus terminator.
    bytes[0x920..0x929].copy_from_slice(b"xmem.dll\0");
    bytes[0x950..0x952].copy_from_slice(&0u16.to_le_bytes());
    bytes[0x952..0x95B].copy_from_slice(b"XMemFree\0");
    bytes[0xA10..0xA18].copy_from_slice(&0x1550u64.to_le_bytes());

    // Descriptor 3 spans 0x828..0x83C: Name at +12, FirstThunk at +16.
    bytes[0x834..0x838].copy_from_slice(&0x1540u32.to_le_bytes()); // Name RVA
    bytes[0x838..0x83C].copy_from_slice(&0x1620u32.to_le_bytes()); // FirstThunk
    bytes[0x83C..0x850].fill(0); // terminating descriptor
    bytes[0x940..0x949].copy_from_slice(b"xmem.dll\0");
    bytes[0x970..0x972].copy_from_slice(&0u16.to_le_bytes());
    bytes[0x972..0x98A].copy_from_slice(b"XMemIsToolsMemAvailable\0");
    bytes[0xA20..0xA28].copy_from_slice(&0x1570u64.to_le_bytes());
    bytes[0xA28..0xA30].fill(0); // IAT terminator

    bytes[0x400..0x400 + SYNTHETIC_LIFECYCLE_CODE.len()].copy_from_slice(SYNTHETIC_LIFECYCLE_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M60 byte-operand guest.
pub const SYNTHETIC_BYTE_OPS_RESULT: u64 = 0x4D60;

/// Entry code of the M60 byte-operand guest (RVA `0x1000`, file `0x400`).
///
/// The program exercises 8-bit MOV (immediate, register, memory), the
/// AH/CH/DH/BH high-byte rule, byte ALU (`ADD`/`SUB`/`CMP`/`XOR`),
/// byte `TEST` and a one-byte store/load round-trip. Every branch
/// targets an explicit failure path, so a wrong architectural result can
/// never be reported as success.
///
/// | Offset | Encoding | Meaning |
/// |---|---|---|
/// | 0x00 | `48 B8 imm64` | `mov rax, 0x1122334455667788` |
/// | 0x0A | `B0 AA` | `mov al, 0xAA` |
/// | 0x0C | `B4 BB` | `mov ah, 0xBB` (no REX: AH, not SPL) |
/// | 0x0E | `48 89 C3` | `mov rbx, rax` (keep the pre-ALU value) |
/// | 0x11 | `30 C0` | `xor al, al` |
/// | 0x13 | `B1 0F` | `mov cl, 0x0F` |
/// | 0x15 | `00 C8` | `add al, cl` → `0x0F` |
/// | 0x17 | `2C 10` | `sub al, 0x10` → `0xFF`, CF=1 |
/// | 0x19 | `3C FF` | `cmp al, 0xFF` → ZF=1 |
/// | 0x1B | `75 22` | `jne` failure |
/// | 0x1D | `04 01` | `add al, 1` → `0x00`, CF=1, ZF=1 |
/// | 0x1F | `75 1E` | `jnz` failure |
/// | 0x21 | `B2 7F` | `mov dl, 0x7F` |
/// | 0x23 | `80 C2 01` | `add dl, 1` → `0x80`, OF=1, SF=1 |
/// | 0x26 | `71 17` | `jno` failure |
/// | 0x28 | `88 54 24 FF` | `mov [rsp-1], dl` (one-byte store) |
/// | 0x2C | `8A 4C 24 FF` | `mov cl, [rsp-1]` (one-byte load) |
/// | 0x30 | `80 F9 80` | `cmp cl, 0x80` → ZF=1 |
/// | 0x33 | `75 0A` | `jne` failure |
/// | 0x35 | `84 D2` | `test dl, dl` → SF=1, ZF=0 |
/// | 0x37 | `79 06` | `jns` failure |
/// | 0x39 | `B8 60 4D 00 00` | `mov eax, 0x4D60` (success) |
/// | 0x3E | `C3` | `ret` |
/// | 0x3F | `B8 00 00 00 00` | failure: `mov eax, 0` |
/// | 0x44 | `C3` | `ret` |
pub const SYNTHETIC_BYTE_OPS_CODE: &[u8] = &[
    0x48, 0xB8, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11, // mov rax, imm64
    0xB0, 0xAA, //                   mov al, 0xAA
    0xB4, 0xBB, //                   mov ah, 0xBB
    0x48, 0x89, 0xC3, //             mov rbx, rax
    0x30, 0xC0, //                   xor al, al
    0xB1, 0x0F, //                   mov cl, 0x0F
    0x00, 0xC8, //                   add al, cl
    0x2C, 0x10, //                   sub al, 0x10
    0x3C, 0xFF, //                   cmp al, 0xFF
    0x75, 0x22, //                   jne failure (0x3F)
    0x04, 0x01, //                   add al, 1
    0x75, 0x1E, //                   jnz failure
    0xB2, 0x7F, //                   mov dl, 0x7F
    0x80, 0xC2, 0x01, //             add dl, 1
    0x71, 0x17, //                   jno failure
    0x88, 0x54, 0x24, 0xFF, //       mov [rsp-1], dl
    0x8A, 0x4C, 0x24, 0xFF, //       mov cl, [rsp-1]
    0x80, 0xF9, 0x80, //             cmp cl, 0x80
    0x75, 0x0A, //                   jne failure
    0x84, 0xD2, //                   test dl, dl
    0x79, 0x06, //                   jns failure
    0xB8, 0x60, 0x4D, 0x00, 0x00, // mov eax, 0x4D60 (success)
    0xC3, //                         ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                         ret
];

/// Build the M60 byte-operand guest.
///
/// Starts from [`synthetic_pe_calling`] (`xmem.dll!XMemAlloc`, imported but
/// not called) and replaces the entry code. Expected final state:
/// `RAX = 0x4D60`, `RBX = 0x112233445566BBAA` (upper bits preserved),
/// `RDX & 0xFF = 0x80`, `RCX & 0xFF = 0x80`.
pub fn synthetic_byte_ops_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_BYTE_OPS_CODE.len()].copy_from_slice(SYNTHETIC_BYTE_OPS_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M61-A mul/div guest.
pub const SYNTHETIC_MULDIV_RESULT: u64 = 0x4D61;

/// Entry code of the M61-A multiply/divide guest (RVA `0x1000`).
///
/// | Offset | Encoding | Meaning |
/// |---|---|---|
/// | 0x00 | `B8 17 00 00 00` | `mov eax, 23` |
/// | 0x05 | `B9 05 00 00 00` | `mov ecx, 5` |
/// | 0x0A | `F7 F1` | `div ecx` → `EAX=4`, `EDX=3` |
/// | 0x0C | `83 F8 04` | `cmp eax, 4` |
/// | 0x0F | `75 16` | `jne` failure (0x27) |
/// | 0x11 | `83 FA 03` | `cmp edx, 3` |
/// | 0x14 | `75 11` | `jne` failure |
/// | 0x16 | `F7 E1` | `mul ecx` → `EAX=20`, `EDX=0` |
/// | 0x18 | `83 F8 14` | `cmp eax, 20` |
/// | 0x1B | `75 0A` | `jne` failure |
/// | 0x1D | `85 D2` | `test edx, edx` |
/// | 0x1F | `75 06` | `jnz` failure |
/// | 0x21 | `B8 61 4D 00 00` | `mov eax, 0x4D61` (success) |
/// | 0x26 | `C3` | `ret` |
/// | 0x27 | `B8 00 00 00 00` | failure: `mov eax, 0` |
/// | 0x2C | `C3` | `ret` |
pub const SYNTHETIC_MULDIV_CODE: &[u8] = &[
    0xB8, 0x17, 0x00, 0x00, 0x00, // mov eax, 23
    0xB9, 0x05, 0x00, 0x00, 0x00, // mov ecx, 5
    0xF7, 0xF1, //                   div ecx
    0x83, 0xF8, 0x04, //             cmp eax, 4
    0x75, 0x16, //                   jne failure
    0x83, 0xFA, 0x03, //             cmp edx, 3
    0x75, 0x11, //                   jne failure
    0xF7, 0xE1, //                   mul ecx
    0x83, 0xF8, 0x14, //             cmp eax, 20
    0x75, 0x0A, //                   jne failure
    0x85, 0xD2, //                   test edx, edx
    0x75, 0x06, //                   jnz failure
    0xB8, 0x61, 0x4D, 0x00, 0x00, // mov eax, 0x4D61 (success)
    0xC3, //                         ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                         ret
];

/// Build the M61-A multiply/divide guest.
pub fn synthetic_muldiv_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_MULDIV_CODE.len()].copy_from_slice(SYNTHETIC_MULDIV_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M61-B bit guest.
pub const SYNTHETIC_BITOPS_RESULT: u64 = 0x4D62;

/// Entry code of the M61-B byte/bit guest (RVA `0x1000`).
///
/// Exercises `BTS`/`BT`/`BTR` on a register, byte `ROL`, byte `SAR`
/// and the resulting CF/ZF state before returning the success marker.
pub const SYNTHETIC_BITOPS_CODE: &[u8] = &[
    0xB8, 0x00, 0x00, 0x00, 0x00, // mov eax, 0
    0xB9, 0x05, 0x00, 0x00, 0x00, // mov ecx, 5
    0x0F, 0xAB, 0xC8, //           bts eax, ecx
    0x0F, 0xA3, 0xC8, //           bt eax, ecx → CF=1
    0x73, 0x20, //                 jnc failure (0x32)
    0x0F, 0xB3, 0xC8, //           btr eax, ecx
    0x85, 0xC0, //                 test eax, eax
    0x75, 0x19, //                 jnz failure
    0xB0, 0x80, //                 mov al, 0x80
    0xC0, 0xC0, 0x01, //           rol al, 1 → AL=1, CF=1
    0x3C, 0x01, //                 cmp al, 1
    0x75, 0x10, //                 jne failure
    0xB2, 0x80, //                 mov dl, 0x80
    0xC0, 0xFA, 0x01, //           sar dl, 1 → DL=0xC0
    0x80, 0xFA, 0xC0, //           cmp dl, 0xC0
    0x75, 0x06, //                 jne failure
    0xB8, 0x62, 0x4D, 0x00, 0x00, // mov eax, 0x4D62 (success)
    0xC3, //                         ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                         ret
];

/// Build the M61-B byte/bit guest.
pub fn synthetic_bitops_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_BITOPS_CODE.len()].copy_from_slice(SYNTHETIC_BITOPS_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M61-C guest.
pub const SYNTHETIC_ATOMIC_RESULT: u64 = 0x4D63;

/// Entry code of the M61-C CMPXCHG/XADD guest (RVA `0x1000`).
///
/// These are single-threaded interpreter instructions; the guest name
/// describes the instruction family and does **not** claim atomic
/// execution or LOCK semantics.
pub const SYNTHETIC_ATOMIC_CODE: &[u8] = &[
    0xB8, 0x05, 0x00, 0x00, 0x00, // mov eax, 5
    0xB9, 0x05, 0x00, 0x00, 0x00, // mov ecx, 5
    0xBA, 0x09, 0x00, 0x00, 0x00, // mov edx, 9
    0x0F, 0xB1, 0xD1, //           cmpxchg ecx, edx → ECX=9, ZF=1
    0x75, 0x27, //                 jnz failure (0x3B)
    0x83, 0xF9, 0x09, //           cmp ecx, 9
    0x75, 0x22, //                 jne failure
    0xB8, 0x07, 0x00, 0x00, 0x00, // mov eax, 7
    0xB9, 0x07, 0x00, 0x00, 0x00, // mov ecx, 7
    0xBA, 0x09, 0x00, 0x00, 0x00, // mov edx, 9
    0x0F, 0xC1, 0xD1, //           xadd ecx, edx → ECX=16, EDX=7
    0x83, 0xF9, 0x10, //           cmp ecx, 16
    0x75, 0x0B, //                 jne failure
    0x83, 0xFA, 0x07, //           cmp edx, 7
    0x75, 0x06, //                 jne failure
    0xB8, 0x63, 0x4D, 0x00, 0x00, // mov eax, 0x4D63 (success)
    0xC3, //                         ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                         ret
];

/// Build the M61-C CMPXCHG/XADD guest.
pub fn synthetic_atomic_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_ATOMIC_CODE.len()].copy_from_slice(SYNTHETIC_ATOMIC_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M61-D 16-bit guest.
pub const SYNTHETIC_OPERAND16_RESULT: u64 = 0x4D64;

/// Entry code of the M61-D operand-size guest (RVA `0x1000`).
///
/// Uses `0x66`-prefixed MOV/ADD/CMP/DIV forms and verifies each result
/// before returning. Failure always returns `RAX = 0`.
pub const SYNTHETIC_OPERAND16_CODE: &[u8] = &[
    0x48, 0xB8, 0xF0, 0xFF, 0xBC, 0x9A, 0x78, 0x56, 0x34, 0x12, // mov rax, imm64
    0x66, 0xB8, 0x0F, 0x00, //                   mov ax, 0x000F
    0x66, 0x05, 0x01, 0x00, //                   add ax, 1
    0x66, 0x3D, 0x10, 0x00, //                   cmp ax, 0x0010
    0x75, 0x15, //                               jne failure (0x2D)
    0x66, 0xB9, 0x02, 0x00, //                   mov cx, 2
    0x31, 0xD2, //                               xor edx, edx
    0x66, 0xF7, 0xF1, //                         div cx → AX=8
    0x66, 0x3D, 0x08, 0x00, //                   cmp ax, 8
    0x75, 0x06, //                               jne failure
    0xB8, 0x64, 0x4D, 0x00, 0x00, //             mov eax, 0x4D64 (success)
    0xC3, //                                     ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                                     ret
];

/// Build the M61-D 16-bit operand-size guest.
pub fn synthetic_operand16_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_OPERAND16_CODE.len()].copy_from_slice(SYNTHETIC_OPERAND16_CODE);
    bytes
}

/// Successful exit marker written to `RAX` by the M61-E environment guest.
pub const SYNTHETIC_ENV_RESULT: u64 = 0x4D65;

/// Entry code of the M61-E CPUID/RDTSC/DF guest (RVA `0x1000`).
///
/// CPUID leaf 0 must report one supported leaf and the deterministic
/// vendor string; RDTSC must report exactly seven retired instructions
/// at that point in this fixture. DF is set and cleared but no string
/// instruction consumes it yet.
pub const SYNTHETIC_ENV_CODE: &[u8] = &[
    0xB8, 0x00, 0x00, 0x00, 0x00, // mov eax, 0
    0x0F, 0xA2, //                     cpuid
    0x83, 0xF8, 0x01, //             cmp eax, 1
    0x75, 0x1C, //                   jne failure (0x28)
    0x81, 0xFB, 0x78, 0x48, 0x6F, 0x6C, // cmp ebx, "xHol"
    0x75, 0x14, //                   jne failure
    0xB8, 0x00, 0x00, 0x00, 0x00, // mov eax, 0
    0x0F, 0x31, //                   rdtsc -> EAX=7, EDX=0
    0x83, 0xF8, 0x07, //             cmp eax, 7
    0x75, 0x08, //                   jne failure
    0xFD, //                         std
    0xFC, //                         cld
    0xB8, 0x65, 0x4D, 0x00, 0x00, // mov eax, 0x4D65 (success)
    0xC3, //                         ret
    0xB8, 0x00, 0x00, 0x00, 0x00, // failure: mov eax, 0
    0xC3, //                         ret
];

/// Build the M61-E virtual-environment guest.
pub fn synthetic_environment_guest() -> Vec<u8> {
    let mut bytes = synthetic_pe_calling("xmem.dll", "XMemAlloc");
    bytes[0x400..0x400 + SYNTHETIC_ENV_CODE.len()].copy_from_slice(SYNTHETIC_ENV_CODE);
    bytes
}

pub fn synthetic_pe_calling(module: &str, symbol: &str) -> Vec<u8> {
    assert!(
        module.len() <= 15,
        "fixture module name too long: {module} (max 15 bytes)"
    );
    assert!(
        symbol.len() <= 61,
        "fixture symbol name too long: {symbol} (max 61 bytes)"
    );
    build_synthetic_pe(Some((module, symbol)))
}

/// Shared fixture builder; `call` selects the entry-code variant.
fn build_synthetic_pe(call: Option<(&str, &str)>) -> Vec<u8> {
    let mut d = vec![0u8; 0x1000];
    d[0..2].copy_from_slice(b"MZ");
    d[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    let pe = 0x80usize;
    d[pe..pe + 4].copy_from_slice(b"PE\0\0");
    let coff = pe + 4;
    d[coff..coff + 2].copy_from_slice(&IMAGE_FILE_MACHINE_AMD64.to_le_bytes());
    d[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
    d[coff + 16..coff + 18].copy_from_slice(&240u16.to_le_bytes());
    let opt = coff + 20;
    d[opt..opt + 2].copy_from_slice(&PE32PLUS_MAGIC.to_le_bytes());
    d[opt + 16..opt + 20].copy_from_slice(&0x1000u32.to_le_bytes()); // entry
    d[opt + 24..opt + 32].copy_from_slice(&0x1_4000_0000u64.to_le_bytes());
    d[opt + 32..opt + 36].copy_from_slice(&0x1000u32.to_le_bytes());
    d[opt + 36..opt + 40].copy_from_slice(&0x200u32.to_le_bytes());
    d[opt + 56..opt + 60].copy_from_slice(&0x3000u32.to_le_bytes());
    d[opt + 60..opt + 64].copy_from_slice(&0x400u32.to_le_bytes());
    d[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
    // import directory RVA 0x1400 -> file 0x800 (one descriptor)
    d[opt + 112 + 8..opt + 112 + 12].copy_from_slice(&0x1400u32.to_le_bytes());
    // relocation directory RVA 0x1700 -> file 0xB00
    d[opt + 112 + 40..opt + 112 + 44].copy_from_slice(&0x1700u32.to_le_bytes());
    d[opt + 112 + 44..opt + 112 + 48].copy_from_slice(&16u32.to_le_bytes());
    // section header at opt+240
    let sec = opt + 240;
    d[sec..sec + 5].copy_from_slice(b".text");
    d[sec + 8..sec + 12].copy_from_slice(&0x100u32.to_le_bytes());
    d[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    d[sec + 16..sec + 20].copy_from_slice(&0xC00u32.to_le_bytes());
    d[sec + 20..sec + 24].copy_from_slice(&0x400u32.to_le_bytes());
    d[sec + 36..sec + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    // synthetic guest code at RVA 0x1000 (file 0x400): mov eax,42; ret
    // (B8 + 4-byte little-endian imm32 + C3).
    d[0x400..0x408].copy_from_slice(&[0xB8, 42, 0, 0, 0, 0xC3, 0, 0]);
    // import descriptor at file 0x800: name RVA 0x1500, IAT 0x1600
    d[0x800 + 12..0x800 + 16].copy_from_slice(&0x1500u32.to_le_bytes());
    d[0x800 + 16..0x800 + 20].copy_from_slice(&0x1600u32.to_le_bytes());
    // IAT slot at RVA 0x1600 -> file 0xA00, by name RVA 0x1510
    d[0xA00..0xA08].copy_from_slice(&0x1510u64.to_le_bytes());
    d[0xA08..0xA10].copy_from_slice(&0u64.to_le_bytes());
    // DLL name and hint/name entry at RVA 0x1510 (file 0x910): the
    // 2-byte hint is skipped by `Pe64::import_name`, exactly like a real
    // hint/name table entry.
    d[0x900..0x910].copy_from_slice(b"d3d12_xs.dll\0\0\0\0");
    d[0x910..0x912].copy_from_slice(&0u16.to_le_bytes());
    d[0x912..0x924].copy_from_slice(b"D3D12CreateDevice\0");
    // relocation block at file 0xB00: page 0x1000, size 12, DIR64 at 0x1008
    // (kept clear of the 6-byte entry code at 0x1000..0x1006).
    d[0xB00..0xB04].copy_from_slice(&0x1000u32.to_le_bytes());
    d[0xB04..0xB08].copy_from_slice(&12u32.to_le_bytes());
    d[0xB08..0xB0A].copy_from_slice(&((RELOC_DIR64 << 12) | 8u16).to_le_bytes());

    if let Some((module, symbol)) = call {
        // Import the requested symbol instead of d3d12_xs.dll's default.
        // The hint/name entry moves to RVA 0x1530 (file 0x930) so symbols
        // of any realistic length fit; the IAT slot follows it.
        d[0x900..0x900 + module.len()].copy_from_slice(module.as_bytes());
        d[0x900 + module.len()] = 0;
        d[0x930..0x932].copy_from_slice(&0u16.to_le_bytes());
        d[0x932..0x932 + symbol.len()].copy_from_slice(symbol.as_bytes());
        d[0x932 + symbol.len()] = 0;
        d[0xA00..0xA08].copy_from_slice(&0x1530u64.to_le_bytes());
        // The entry code below occupies the bytes used by the DIR64
        // relocation patch site of `synthetic_pe`, so drop the
        // relocation directory for this variant.
        d[opt + 112 + 40..opt + 112 + 48].fill(0);
        // Entry code at RVA 0x1000 (file 0x400).
        let code: &[u8] = &[
            0xB9, 0x40, 0x00, 0x00, 0x00, // mov  ecx, 64
            0x31, 0xD2, //                   xor  edx, edx
            0xFF, 0x15, 0xF3, 0x05, 0x00, 0x00, // call [rip+0x5f3] -> RVA 0x1600
            0x48, 0xC7, 0x00, 0x11, 0x00, 0x00, 0x00, // mov qword [rax], 0x11
            0xC3, //                         ret
        ];
        d[0x400..0x400 + code.len()].copy_from_slice(code);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pe32plus_and_sections() {
        let image = parse(&synthetic_pe()).expect("parse synthetic PE");
        assert_eq!(image.machine, IMAGE_FILE_MACHINE_AMD64);
        assert_eq!(image.entry_rva, 0x1000);
        assert_eq!(image.entry_va(), 0x1_4000_1000);
        assert_eq!(image.size_of_image, 0x3000);
        assert_eq!(image.sections.len(), 1);
        assert_eq!(image.sections[0].name, ".text");
        assert_eq!(
            image.section_at(0x1004).map(|s| s.name.as_str()),
            Some(".text")
        );
    }

    #[test]
    fn rejects_non_pe_and_wrong_machine() {
        assert!(parse(b"NOPE").is_err());
        let mut bad = synthetic_pe();
        bad[0x84..0x86].copy_from_slice(&0xAA64u16.to_le_bytes()); // ARM64
        assert_eq!(
            parse(&bad),
            Err(Pe64Error::Unsupported("machine is not x86-64"))
        );
    }

    #[test]
    fn maps_sections_into_guest_memory() {
        let image = parse(&synthetic_pe()).unwrap();
        let mapped = map_image(&image).unwrap();
        assert_eq!(mapped.len(), 0x3000);
        assert_eq!(&mapped[0x1000..0x1008], &[0xB8, 42, 0, 0, 0, 0xC3, 0, 0]);
    }

    #[test]
    fn applies_dir64_relocation() {
        let mut image = parse(&synthetic_pe()).unwrap();
        let mut mapped = map_image(&image).unwrap();
        // relocate to a different base; patch site initially zero.
        mapped[0x1008..0x1010].fill(0);
        let n = apply_relocations(&mut mapped, &image, 0x1_5000_0000).unwrap();
        assert_eq!(n, 1);
        let value = u64::from_le_bytes(mapped[0x1008..0x1010].try_into().unwrap());
        assert_eq!(value, 0x1000_0000);
        // Entry code at 0x1000..0x1006 must remain intact after relocation.
        assert_eq!(&mapped[0x1000..0x1006], &[0xB8, 42, 0, 0, 0, 0xC3]);
        image.image_base = 0x1_5000_0000;
        assert_eq!(
            apply_relocations(&mut mapped, &image, 0x1_5000_0000).unwrap(),
            0
        );
    }

    #[test]
    fn parses_imports_and_binds_iat() {
        let image = parse(&synthetic_pe()).unwrap();
        assert!(image.looks_like_xbox_gdk());
        assert_eq!(image.imports.len(), 1);
        assert_eq!(image.imports[0].dll, "d3d12_xs.dll");
        let mut mapped = map_image(&image).unwrap();
        let iat = image.imports[0].first_thunk;
        assert_eq!(iat, 0x1600);
        bind_iat(&mut mapped, iat, 0xDEAD_BEEF).unwrap();
        assert_eq!(
            u64::from_le_bytes(mapped[0x1600..0x1608].try_into().unwrap()),
            0xDEAD_BEEF
        );
    }

    #[test]
    fn validate_accepts_the_synthetic_image() {
        let image = parse(&synthetic_pe()).unwrap();
        validate(&image).expect("fixture must be structurally valid");
        let calling = parse(&synthetic_pe_calling("xmem.dll", "XMemAlloc")).unwrap();
        validate(&calling).expect("call fixture must be structurally valid");
    }

    #[test]
    fn hle_call_fixture_carries_the_requested_import_and_real_code() {
        let image = parse(&synthetic_pe_calling("xmem.dll", "XMemAlloc")).unwrap();
        assert_eq!(image.imports[0].dll, "xmem.dll");
        assert_eq!(image.imports[0].symbols.len(), 1);
        let name_rva = match image.imports[0].symbols[0] {
            Import::ByName(rva) => rva,
            Import::ByOrdinal(o) => panic!("expected import by name, got ordinal {o}"),
        };
        assert_eq!(image.import_name(name_rva).as_deref(), Some("XMemAlloc"));
        // No base relocations: the entry code owns those bytes.
        assert!(image.relocations.is_empty());
        // mov ecx, 64 ; xor edx, edx ; call [rip+disp] ; mov [rax], 0x11 ; ret
        let code = image.read_rva(0x1000, 21).expect("entry code");
        assert_eq!(&code[0..5], &[0xB9, 0x40, 0x00, 0x00, 0x00]);
        assert_eq!(&code[5..7], &[0x31, 0xD2]);
        assert_eq!(&code[7..13], &[0xFF, 0x15, 0xF3, 0x05, 0x00, 0x00]);
        assert_eq!(code[20], 0xC3, "fixture ends with ret");
        // The indirect call targets the IAT slot: 0x100D + 0x5F3 = 0x1600.
        assert_eq!(image.imports[0].first_thunk, 0x1600);
    }

    #[test]
    fn validate_rejects_structurally_broken_images() {
        // Entry point outside the image.
        let mut image = parse(&synthetic_pe()).unwrap();
        image.entry_rva = image.size_of_image;
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("entry point outside the image"))
        ));

        // Section extending past SizeOfImage.
        let mut image = parse(&synthetic_pe()).unwrap();
        image.sections[0].virtual_address = 0x2F00;
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("section exceeds SizeOfImage"))
        ));

        // Section raw data extending past the file.
        let mut image = parse(&synthetic_pe()).unwrap();
        image.sections[0].raw_pointer = image.bytes.len() as u32 - 1;
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("section raw data exceeds file size"))
        ));

        // Raw data overlapping the headers.
        let mut image = parse(&synthetic_pe()).unwrap();
        image.sections[0].raw_pointer = 0x200;
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("section raw data overlaps headers"))
        ));

        // Two sections occupying the same virtual range.
        let mut image = parse(&synthetic_pe()).unwrap();
        let mut overlap = image.sections[0].clone();
        overlap.virtual_address = 0x1800;
        image.sections.push(overlap);
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("section overlaps a previous section"))
        ));

        // Headers larger than the image.
        let mut image = parse(&synthetic_pe()).unwrap();
        image.size_of_headers = image.size_of_image + 1;
        assert!(matches!(
            validate(&image),
            Err(Pe64Error::Malformed("SizeOfHeaders exceeds SizeOfImage"))
        ));
    }
}

// ---------------------------------------------------------------------------
// M71: PE32+ exception directory (.pdata) and UNWIND_INFO (.xdata) read-only
// parsing. These are public PE format facts, not Xbox-specific invention.
//
// This is *metadata* only. Nothing here implements Windows SEH, exception
// dispatch, stack unwinding, `RtlVirtualUnwind`, scope-table execution, or
// `__CxxFrameHandler`. Guest execution keeps using `CpuFault`; this module
// simply exposes what the image declares, structured and bounds-checked.
// ---------------------------------------------------------------------------

/// `IMAGE_DIRECTORY_ENTRY_EXCEPTION`: data directory index 3 (.pdata).
pub const IMAGE_DIRECTORY_ENTRY_EXCEPTION: usize = 3;
/// `UNW_FLAG_EHANDLER`: exception handler routine follows the unwind codes.
pub const UNW_FLAG_EHANDLER: u8 = 0x1;
/// `UNW_FLAG_UHANDLER`: termination handler routine follows the unwind codes.
pub const UNW_FLAG_UHANDLER: u8 = 0x2;
/// `UNW_FLAG_CHAININFO`: a chained `IMAGE_RUNTIME_FUNCTION_ENTRY` follows.
pub const UNW_FLAG_CHAININFO: u8 = 0x4;

/// Size of `IMAGE_RUNTIME_FUNCTION_ENTRY`.
pub const RUNTIME_FUNCTION_ENTRY_SIZE: usize = 12;
/// Size of `UNWIND_INFO` header before unwind codes.
pub const UNWIND_INFO_HEADER_SIZE: usize = 4;
/// Size of `UNWIND_CODE`.
pub const UNWIND_CODE_SIZE: usize = 2;

/// `IMAGE_RUNTIME_FUNCTION_ENTRY` (public PE32+ format, 12 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeFunction {
    /// `BeginAddress`: RVA of the start of the function (inclusive).
    pub begin_address: u32,
    /// `EndAddress`: RVA of the end of the function (exclusive).
    pub end_address: u32,
    /// `UnwindInfoAddress`: RVA of `UNWIND_INFO`.
    pub unwind_info_address: u32,
}

/// `UNWIND_CODE` (public PE32+ format, 2 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwindCode {
    /// `CodeOffset`: byte offset from start of prolog.
    pub code_offset: u8,
    /// `UnwindOpAndInfo`: low nibble = opcode, high nibble = op info.
    pub unwind_op_and_info: u8,
}

impl UnwindCode {
    /// Unwind opcode (low nibble of `UnwindOpAndInfo`).
    pub fn op(&self) -> u8 {
        self.unwind_op_and_info & 0x0F
    }
    /// Op info (high nibble of `UnwindOpAndInfo`).
    pub fn info(&self) -> u8 {
        self.unwind_op_and_info >> 4
    }
}

/// `UNWIND_INFO` (public PE32+ format). Bounds-checked; never executed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnwindInfo {
    /// Version (bits 0-2 of first byte).
    pub version: u8,
    /// Flags (bits 3-7 of first byte): `UNW_FLAG_*`.
    pub flags: u8,
    /// `SizeOfProlog`.
    pub size_of_prolog: u8,
    /// `CountOfCodes` (number of `UNWIND_CODE` entries, unpadded).
    pub count_of_codes: u8,
    /// `FrameRegister` (low nibble of 4th byte).
    pub frame_register: u8,
    /// `FrameOffset` (high nibble of 4th byte).
    pub frame_offset: u8,
    /// Unwind codes (length `CountOfCodes`; padding to even count ignored).
    pub codes: Vec<UnwindCode>,
    /// `ExceptionHandler` RVA when `UNW_FLAG_EHANDLER`/`UNW_FLAG_UHANDLER`.
    pub exception_handler: Option<u32>,
    /// File offset (RVA) where handler data would begin, when present.
    pub handler_data_rva: Option<u32>,
    /// Chained `IMAGE_RUNTIME_FUNCTION_ENTRY` when `UNW_FLAG_CHAININFO`.
    pub chained: Option<RuntimeFunction>,
}

impl UnwindInfo {
    /// Whether `UNW_FLAG_EHANDLER` is set.
    pub fn has_exception_handler(&self) -> bool {
        self.flags & UNW_FLAG_EHANDLER != 0
    }
    /// Whether `UNW_FLAG_UHANDLER` is set.
    pub fn has_termination_handler(&self) -> bool {
        self.flags & UNW_FLAG_UHANDLER != 0
    }
    /// Whether `UNW_FLAG_CHAININFO` is set.
    pub fn has_chained_entry(&self) -> bool {
        self.flags & UNW_FLAG_CHAININFO != 0
    }
}

/// Locate data directory `index` in the retained original file bytes.
fn data_directory(bytes: &[u8], index: usize) -> Option<(u32, u32)> {
    let pe = u32at(bytes, 0x3C)? as usize;
    let coff = pe.checked_add(4)?;
    let optional = coff.checked_add(20)?;
    let optional_size = u32at(bytes, coff + 16)? as usize;
    let dir_count = u32at(bytes, optional + 108).unwrap_or(0) as usize;
    if index >= dir_count || 112 + index * 8 + 8 > optional_size {
        return None;
    }
    let o = optional + 112 + index * 8;
    Some((u32at(bytes, o)?, u32at(bytes, o + 4)?))
}

/// Parse `IMAGE_DIRECTORY_ENTRY_EXCEPTION` (`.pdata`): `RUNTIME_FUNCTION[]`.
///
/// Returns an empty vec when no exception directory is present. Structured
/// `Pe64Error::Malformed` on size, bounds, or ordering violations. Read-only.
pub fn exception_directory(image: &Pe64Image) -> Result<Vec<RuntimeFunction>, Pe64Error> {
    let (rva, size) = match data_directory(&image.bytes, IMAGE_DIRECTORY_ENTRY_EXCEPTION) {
        Some((rva, size)) if rva != 0 && size != 0 => (rva, size),
        _ => return Ok(Vec::new()),
    };
    if !(size as usize).is_multiple_of(RUNTIME_FUNCTION_ENTRY_SIZE) {
        return Err(Pe64Error::Malformed("exception directory size"));
    }
    let count = size as usize / RUNTIME_FUNCTION_ENTRY_SIZE;
    if count > image.size_of_image as usize {
        return Err(Pe64Error::Malformed("exception directory size"));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let entry_rva = rva
            .checked_add((i * RUNTIME_FUNCTION_ENTRY_SIZE) as u32)
            .ok_or(Pe64Error::Malformed("exception entry overflow"))?;
        let bytes = image
            .read_rva(entry_rva, RUNTIME_FUNCTION_ENTRY_SIZE)
            .ok_or(Pe64Error::Malformed("exception entry"))?;
        let begin_address = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let end_address = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let unwind_info_address = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if begin_address >= end_address {
            return Err(Pe64Error::Malformed("exception begin/end"));
        }
        if end_address > image.size_of_image {
            return Err(Pe64Error::Malformed("exception end"));
        }
        if image.section_at(begin_address).is_none() {
            return Err(Pe64Error::Malformed("exception begin section"));
        }
        if image.section_at(unwind_info_address).is_none() {
            return Err(Pe64Error::Malformed("exception unwind section"));
        }
        out.push(RuntimeFunction {
            begin_address,
            end_address,
            unwind_info_address,
        });
    }
    Ok(out)
}

/// Parse `UNWIND_INFO` for a runtime function. Bounds-checked; read-only.
pub fn unwind_info(image: &Pe64Image, function: &RuntimeFunction) -> Result<UnwindInfo, Pe64Error> {
    let base = function.unwind_info_address;
    let header = image
        .read_rva(base, UNWIND_INFO_HEADER_SIZE)
        .ok_or(Pe64Error::Malformed("unwind header"))?;
    let version = header[0] & 0x07;
    let flags = header[0] >> 3;
    let size_of_prolog = header[1];
    let count_of_codes = header[2];
    let frame_register = header[3] & 0x0F;
    let frame_offset = header[3] >> 4;

    let padded = (count_of_codes as usize + 1) & !1;
    let codes_len = padded * UNWIND_CODE_SIZE;
    let after_codes = base
        .checked_add(UNWIND_INFO_HEADER_SIZE as u32)
        .and_then(|v| v.checked_add(codes_len as u32))
        .ok_or(Pe64Error::Malformed("unwind codes overflow"))?;
    let raw = image
        .read_rva(
            base.checked_add(UNWIND_INFO_HEADER_SIZE as u32)
                .ok_or(Pe64Error::Malformed("unwind codes"))?,
            codes_len,
        )
        .ok_or(Pe64Error::Malformed("unwind codes"))?;
    let mut codes = Vec::with_capacity(count_of_codes as usize);
    for i in 0..count_of_codes as usize {
        codes.push(UnwindCode {
            code_offset: raw[i * 2],
            unwind_op_and_info: raw[i * 2 + 1],
        });
    }

    let mut exception_handler = None;
    let mut handler_data_rva = None;
    if flags & (UNW_FLAG_EHANDLER | UNW_FLAG_UHANDLER) != 0 {
        let h = image
            .read_rva(after_codes, 4)
            .ok_or(Pe64Error::Malformed("unwind handler"))?;
        exception_handler = Some(u32::from_le_bytes([h[0], h[1], h[2], h[3]]));
        handler_data_rva = Some(after_codes + 4);
    }

    let mut chained = None;
    if flags & UNW_FLAG_CHAININFO != 0 {
        let c = image
            .read_rva(after_codes, RUNTIME_FUNCTION_ENTRY_SIZE)
            .ok_or(Pe64Error::Malformed("unwind chained entry"))?;
        chained = Some(RuntimeFunction {
            begin_address: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            end_address: u32::from_le_bytes([c[4], c[5], c[6], c[7]]),
            unwind_info_address: u32::from_le_bytes([c[8], c[9], c[10], c[11]]),
        });
    }

    Ok(UnwindInfo {
        version,
        flags,
        size_of_prolog,
        count_of_codes,
        frame_register,
        frame_offset,
        codes,
        exception_handler,
        handler_data_rva,
        chained,
    })
}
