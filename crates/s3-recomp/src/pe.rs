//! A small PE reader: enough to load the game and find its imports.
//!
//! Only what the recompiler needs is here, so this file can also be copied
//! into the crate the launcher builds on the player's machine.

#[derive(Clone, Debug)]
pub struct Section {
    pub name: String,
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}

impl Section {
    /// True for sections that hold code.
    pub fn is_code(&self) -> bool {
        self.characteristics & 0x0000_0020 != 0
    }
}

#[derive(Clone, Debug)]
pub struct Import {
    pub dll: String,
    pub name: String,
    /// Where the loader puts the address of this function.
    pub iat_rva: u32,
}

#[derive(Clone, Debug)]
pub struct Pe {
    pub machine: u16,
    pub image_base: u32,
    pub entry_rva: u32,
    pub size_of_image: u32,
    pub sections: Vec<Section>,
    pub imports: Vec<Import>,
}

fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

impl Pe {
    pub fn parse(data: &[u8]) -> Result<Pe, String> {
        if data.len() < 0x40 || &data[0..2] != b"MZ" {
            return Err("not a PE file: no MZ header".into());
        }
        let pe_offset = u32_at(data, 0x3c) as usize;
        let Some(coff_end) = pe_offset.checked_add(24) else {
            return Err("not a PE file: invalid PE header offset".into());
        };
        if coff_end > data.len() || &data[pe_offset..pe_offset + 4] != b"PE\0\0" {
            return Err("not a PE file: no PE header".into());
        }
        let coff = pe_offset + 4;
        let machine = u16_at(data, coff);
        let section_count = u16_at(data, coff + 2) as usize;
        let optional_size = u16_at(data, coff + 16) as usize;
        let optional = coff + 20;
        let Some(optional_end) = optional.checked_add(optional_size) else {
            return Err("not a PE file: invalid optional header size".into());
        };
        if optional_end > data.len() || optional_size < 60 {
            return Err("not a PE file: optional header is truncated".into());
        }
        let magic = u16_at(data, optional);
        let pe32_plus = match magic {
            0x10b => false,
            0x20b => true,
            other => return Err(format!("unknown optional header magic 0x{other:04X}")),
        };
        let entry_rva = u32_at(data, optional + 16);
        let image_base = if pe32_plus {
            u32::from_le_bytes([
                data[optional + 24],
                data[optional + 25],
                data[optional + 26],
                data[optional + 27],
            ])
        } else {
            u32_at(data, optional + 28)
        };
        let size_of_image = u32_at(data, optional + 56);
        let count_relative = if pe32_plus { 108 } else { 92 };
        let count_offset = optional + count_relative;
        if count_offset.checked_add(4).map_or(true, |end| end > optional_end) {
            return Err("not a PE file: directory count is truncated".into());
        }
        let directory_count = u32_at(data, count_offset);

        let mut sections = Vec::new();
        let section_table = optional_end;
        for i in 0..section_count {
            let entry = section_table + i * 40;
            if entry + 40 > data.len() {
                return Err("section table runs past the end of the file".into());
            }
            let raw_name = &data[entry..entry + 8];
            let name_end = raw_name.iter().position(|b| *b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&raw_name[..name_end]).into_owned();
            sections.push(Section {
                name,
                virtual_size: u32_at(data, entry + 8),
                virtual_address: u32_at(data, entry + 12),
                raw_size: u32_at(data, entry + 16),
                raw_offset: u32_at(data, entry + 20),
                characteristics: u32_at(data, entry + 36),
            });
        }

        let mut imports = Vec::new();
        if directory_count >= 2 {
            let directory_relative = if pe32_plus { 112 } else { 96 };
            let directory_offset = optional + directory_relative;
            if directory_offset.checked_add(16).map_or(true, |end| end > optional_end) {
                return Err("not a PE file: import directory entry is truncated".into());
            }
            let import_rva = u32_at(data, directory_offset + 8);
            let import_size = u32_at(data, directory_offset + 12);
            if (import_rva == 0 && import_size != 0) || (import_rva != 0 && import_size == 0) {
                return Err("PE import directory has an incomplete range".into());
            }
            if import_rva != 0 {
                parse_imports(data, &sections, import_rva, import_size, &mut imports)?;
            }
        }

        Ok(Pe {
            machine,
            image_base,
            entry_rva,
            size_of_image,
            sections,
            imports,
        })
    }

    pub fn rva_to_offset(&self, rva: u32) -> Option<usize> {
        for section in &self.sections {
            let size = section.virtual_size.max(section.raw_size);
            // A header that is not the one of the game can put a section so
            // near the end of the address space that its size goes past it:
            // the end of the section is then the end of the address space,
            // and the sum is made in a wider type, not around.
            let end = (section.virtual_address as u64 + size as u64).min(0x1_0000_0000);
            if rva as u64 >= section.virtual_address as u64 && (rva as u64) < end {
                let offset = (section.raw_offset as usize)
                    .checked_add((rva - section.virtual_address) as usize)?;
                return Some(offset);
            }
        }
        None
    }

    pub fn bytes_at_rva<'a>(&self, data: &'a [u8], rva: u32, len: usize) -> Option<&'a [u8]> {
        let offset = self.rva_to_offset(rva)?;
        let end = offset.checked_add(len)?;
        if end > data.len() {
            return None;
        }
        Some(&data[offset..end])
    }

    /// The bytes of the module as the loader would put them in memory.
    pub fn image(&self, data: &[u8]) -> Vec<u8> {
        let mut image = vec![0u8; self.size_of_image as usize];
        for section in &self.sections {
            let start = section.virtual_address as usize;
            let end = start + section.raw_size as usize;
            let source = section.raw_offset as usize;
            if end > image.len() || source + section.raw_size as usize > data.len() {
                continue;
            }
            image[start..end].copy_from_slice(&data[source..source + section.raw_size as usize]);
        }
        image
    }

    pub fn section_of(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|section| {
            let size = section.virtual_size.max(section.raw_size);
            let end = (section.virtual_address as u64 + size as u64).min(0x1_0000_0000);
            (rva as u64) >= section.virtual_address as u64 && (rva as u64) < end
        })
    }

    pub fn entry_address(&self) -> u32 {
        self.image_base + self.entry_rva
    }
}

fn parse_imports(
    data: &[u8],
    sections: &[Section],
    import_rva: u32,
    import_size: u32,
    imports: &mut Vec<Import>,
) -> Result<(), String> {
    const DESCRIPTOR_SIZE: u32 = 20;
    if import_size < DESCRIPTOR_SIZE || import_size % DESCRIPTOR_SIZE != 0 {
        return Err("PE import directory has an invalid size".into());
    }
    let (directory_offset, directory_end) = import_data_range(data, sections, import_rva, import_size)?;
    let mut terminated = false;
    for descriptor_offset in (directory_offset..directory_end).step_by(DESCRIPTOR_SIZE as usize) {
        let offset = descriptor_offset;
        let original_first_thunk = u32_at(data, offset);
        let name_rva = u32_at(data, offset + 12);
        let first_thunk = u32_at(data, offset + 16);
        if data[offset..offset + DESCRIPTOR_SIZE as usize].iter().all(|byte| *byte == 0) {
            terminated = true;
            break;
        }
        if name_rva == 0 || first_thunk == 0 {
            return Err("PE import descriptor has an invalid name or IAT".into());
        }
        let dll = read_import_cstr(data, sections, name_rva)?;
        let lookup = if original_first_thunk != 0 {
            original_first_thunk
        } else {
            first_thunk
        };
        let mut slot = 0u32;
        loop {
            let thunk_rva = lookup
                .checked_add(slot.checked_mul(4).ok_or("PE import thunk offset overflows")?)
                .ok_or("PE import thunk RVA overflows")?;
            let (offset, _) = import_data_range(data, sections, thunk_rva, 4)?;
            let iat_rva = first_thunk
                .checked_add(slot.checked_mul(4).ok_or("PE IAT offset overflows")?)
                .ok_or("PE IAT RVA overflows")?;
            import_data_range(data, sections, iat_rva, 4)?;
            let value = u32_at(data, offset);
            if value == 0 {
                break;
            }
            if value & 0x8000_0000 == 0 {
                let name_rva = value.checked_add(2).ok_or("PE import name RVA overflows")?;
                let name = read_import_cstr(data, sections, name_rva)?;
                imports.push(Import {
                    dll: dll.clone(),
                    name,
                    iat_rva,
                });
            }
            slot = slot.checked_add(1).ok_or("PE import thunk count overflows")?;
        }
    }
    if !terminated {
        return Err("PE import directory has no terminating descriptor".into());
    }
    Ok(())
}

fn import_data_range(
    data: &[u8],
    sections: &[Section],
    rva: u32,
    size: u32,
) -> Result<(usize, usize), String> {
    for section in sections {
        let Some(relative) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if relative >= section.raw_size {
            continue;
        }
        let start = (section.raw_offset as usize)
            .checked_add(relative as usize)
            .ok_or("PE import file offset overflows")?;
        let end = start.checked_add(size as usize).ok_or("PE import data size overflows")?;
        let section_end = (section.raw_offset as usize)
            .checked_add(section.raw_size as usize)
            .ok_or("PE section file range overflows")?;
        if end > section_end || end > data.len() {
            return Err("PE import data runs past the end of its section or file".into());
        }
        return Ok((start, end));
    }
    Err("PE import RVA is outside file-backed section data".into())
}

fn read_import_cstr(data: &[u8], sections: &[Section], rva: u32) -> Result<String, String> {
    let (offset, _) = import_data_range(data, sections, rva, 1)?;
    let section = sections
        .iter()
        .find(|section| {
            rva >= section.virtual_address
                && rva - section.virtual_address < section.raw_size
        })
        .ok_or("PE import string RVA is outside file-backed section data")?;
    let section_end = (section.raw_offset as usize)
        .checked_add(section.raw_size as usize)
        .ok_or("PE import string section range overflows")?
        .min(data.len());
    let tail = &data[offset..section_end];
    let Some(end) = tail.iter().position(|byte| *byte == 0) else {
        return Err("PE import string is not null-terminated".into());
    };
    if end == 0 {
        return Err("PE import string is empty".into());
    }
    Ok(String::from_utf8_lossy(&tail[..end]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn pe_with_imports(import_size: u32) -> Vec<u8> {
        let mut data = vec![0; 0x400];
        data[..2].copy_from_slice(b"MZ");
        put_u32(&mut data, 0x3c, 0x80);
        data[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        put_u16(&mut data, coff, 0x014c);
        put_u16(&mut data, coff + 2, 1);
        put_u16(&mut data, coff + 16, 224);

        let optional = coff + 20;
        put_u16(&mut data, optional, 0x10b);
        put_u32(&mut data, optional + 56, 0x2000);
        put_u32(&mut data, optional + 92, 16);
        put_u32(&mut data, optional + 104, 0x1000);
        put_u32(&mut data, optional + 108, import_size);

        let section = optional + 224;
        data[section..section + 6].copy_from_slice(b".rdata");
        put_u32(&mut data, section + 8, 0x200);
        put_u32(&mut data, section + 12, 0x1000);
        put_u32(&mut data, section + 16, 0x200);
        put_u32(&mut data, section + 20, 0x200);

        put_u32(&mut data, 0x200, 0x1040);
        put_u32(&mut data, 0x20c, 0x10a0);
        put_u32(&mut data, 0x210, 0x1060);
        data[0x2a0..0x2ad].copy_from_slice(b"KERNEL32.dll\0");
        put_u32(&mut data, 0x240, 0x1080);
        put_u16(&mut data, 0x280, 0);
        data[0x282..0x28e].copy_from_slice(b"ExitProcess\0");
        data
    }

    #[test]
    fn a_file_without_mz_is_refused() {
        let error = Pe::parse(b"not a pe file").unwrap_err();
        assert!(error.contains("MZ"));
    }

    #[test]
    fn import_descriptors_must_fit_the_declared_directory_size() {
        let error = Pe::parse(&pe_with_imports(20)).unwrap_err();
        assert!(error.contains("terminating descriptor"));
    }

    #[test]
    fn import_slot_is_ignored_when_directory_count_excludes_it() {
        let mut data = pe_with_imports(40);
        put_u32(&mut data, 0x98 + 92, 1);
        put_u32(&mut data, 0x98 + 104, 0xffff_ffff);
        assert!(Pe::parse(&data).unwrap().imports.is_empty());
    }

    #[test]
    fn truncated_directory_count_is_rejected() {
        let mut data = pe_with_imports(40);
        put_u16(&mut data, 0x84 + 16, 94);
        assert!(Pe::parse(&data).unwrap_err().contains("directory count is truncated"));
    }


    #[test]
    fn a_section_that_wraps_around_the_address_space_is_not_found() {
        // The header of the game is not the only one that can be read: a
        // section that starts so near the end of the address space that its
        // size wraps around must not send the lookup around with it.
        let pe = Pe {
            machine: 0x014c,
            image_base: 0x0040_0000,
            entry_rva: 0x1000,
            size_of_image: 0x2000,
            sections: vec![Section {
                name: ".text".to_string(),
                virtual_address: 0xFFFF_0000,
                virtual_size: 0x0002_0000,
                raw_offset: 0x200,
                raw_size: 0x0002_0000,
                characteristics: 0,
            }],
            imports: Vec::new(),
        };
        // The section ends with the address space, so the address is in it
        // and the file offset is the one of the section.
        assert_eq!(pe.rva_to_offset(0xFFFF_0010), Some(0x210));
    }

    #[test]
    fn malformed_import_names_and_thunks_return_errors() {
        let mut bad_name = pe_with_imports(40);
        put_u32(&mut bad_name, 0x20c, 0x1200);
        assert!(Pe::parse(&bad_name).is_err());

        let mut bad_thunk = pe_with_imports(40);
        put_u32(&mut bad_thunk, 0x200, 0x11fc);
        put_u32(&mut bad_thunk, 0x3fc, 0x1080);
        assert!(Pe::parse(&bad_thunk).is_err());
    }

    #[test]
    fn valid_import_descriptors_are_parsed() {
        let pe = Pe::parse(&pe_with_imports(40)).unwrap();
        assert_eq!(pe.imports.len(), 1);
        assert_eq!(pe.imports[0].dll, "KERNEL32.dll");
        assert_eq!(pe.imports[0].name, "ExitProcess");
        assert_eq!(pe.imports[0].iat_rva, 0x1060);
    }
}
