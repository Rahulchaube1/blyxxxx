//! DWARF 4 source line and function records for the freestanding ELF64 emitter.
//! Debug sections live after PT_LOAD, so the kernel never maps them at runtime.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Function {
    name: String,
    start: usize,
    end: usize,
    line: usize,
    rows: BTreeMap<usize, usize>,
}

pub(super) struct SourceMap {
    path: PathBuf,
    functions: Vec<Function>,
}

fn uleb(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        out.push(if value == 0 { byte } else { byte | 0x80 });
        if value == 0 {
            return;
        }
    }
}

fn sleb(out: &mut Vec<u8>, mut value: i64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        let done = (value == 0 && byte & 0x40 == 0) || (value == -1 && byte & 0x40 != 0);
        out.push(if done { byte } else { byte | 0x80 });
        if done {
            return;
        }
    }
}

fn cstring(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    out.push(0);
}

fn unit(content: Vec<u8>) -> Result<Vec<u8>, String> {
    let size = u32::try_from(content.len()).map_err(|_| "DWARF unit exceeds 4 GiB")?;
    Ok([size.to_le_bytes().as_slice(), content.as_slice()].concat())
}

impl SourceMap {
    pub(super) fn new(path: &Path) -> Self {
        Self { path: path.to_owned(), functions: Vec::new() }
    }

    pub(super) fn begin(&mut self, name: &str, start: usize, line: usize) {
        self.functions.push(Function {
            name: name.to_owned(),
            start,
            end: start,
            line,
            rows: BTreeMap::new(),
        });
    }

    pub(super) fn row(&mut self, pc: usize, line: usize) {
        let function = self.functions.last_mut().expect("statement outside emitted function");
        function.rows.entry(pc).or_insert(line);
    }

    pub(super) fn end(&mut self, end: usize) {
        let f = self.functions.last_mut().expect("no function to finish");
        f.end = end;
        f.rows.entry(f.start).or_insert(f.line);
    }

    fn line_section(&self, base: u64, filename: &str) -> Result<Vec<u8>, String> {
        // DWARF 4 section 6.2.4. The filename is relative to DW_AT_comp_dir.
        let mut header = vec![1, 1, 1, (-5_i8) as u8, 14, 13];
        header.extend_from_slice(&[0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1]);
        header.push(0); // end of include directories
        cstring(&mut header, filename);
        header.extend_from_slice(&[0, 0, 0, 0]); // directory, time, size, end of file table
        let mut program = 4u16.to_le_bytes().to_vec();
        program.extend(unit(header)?);
        for f in &self.functions {
            // Each function gets its own line sequence. Runtime code and alignment gaps stay unmapped.
            program.extend_from_slice(&[0, 9, 2]); // DW_LNE_set_address
            program.extend_from_slice(&(base + f.start as u64).to_le_bytes());
            let mut previous_pc = f.start;
            let mut previous_line = 1_i64;
            for (&pc, &line) in &f.rows {
                let line = i64::try_from(line).map_err(|_| "source line is out of range")?;
                if pc != previous_pc {
                    program.push(2); // DW_LNS_advance_pc
                    uleb(&mut program, (pc - previous_pc) as u64);
                }
                if line != previous_line {
                    program.push(3); // DW_LNS_advance_line
                    sleb(&mut program, line - previous_line);
                }
                program.push(1); // DW_LNS_copy
                previous_pc = pc;
                previous_line = line;
            }
            program.push(2);
            uleb(&mut program, (f.end - previous_pc) as u64);
            program.extend_from_slice(&[0, 1, 1]); // DW_LNE_end_sequence
        }
        unit(program)
    }

    fn info_section(&self, base: u64, directory: &str, filename: &str) -> Result<Vec<u8>, String> {
        let first = self.functions.first().ok_or("no functions for debug information")?;
        let last = self.functions.last().unwrap();
        let mut info = 4u16.to_le_bytes().to_vec();
        info.extend_from_slice(&[0, 0, 0, 0, 8]); // abbrev offset, address size
        info.push(1); // compilation unit
        cstring(&mut info, filename);
        cstring(&mut info, directory);
        info.extend_from_slice(&0u32.to_le_bytes()); // first line table
        info.extend_from_slice(&(base + first.start as u64).to_le_bytes());
        info.extend_from_slice(&((last.end - first.start) as u64).to_le_bytes());
        for f in &self.functions {
            info.push(2); // subprogram
            cstring(&mut info, &f.name);
            info.extend_from_slice(&(base + f.start as u64).to_le_bytes());
            info.extend_from_slice(&((f.end - f.start) as u64).to_le_bytes());
            info.push(1); // first file in line table
            uleb(&mut info, f.line as u64);
        }
        info.push(0); // end compilation-unit children
        unit(info)
    }

    pub(super) fn append(
        &self,
        elf: &mut Vec<u8>,
        base: u64,
        code_offset: u64,
        text_size: usize,
    ) -> Result<(), String> {
        let filename = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("debug source filename must be valid UTF-8")?;
        let directory = self
            .path
            .parent()
            .and_then(|d| d.to_str())
            .ok_or("debug source directory must be valid UTF-8")?;
        #[cfg(windows)]
        let directory = if let Some(network) = directory.strip_prefix(r"\\?\UNC\") {
            format!("//{}", network.replace('\\', "/"))
        } else {
            directory.strip_prefix(r"\\?\").unwrap_or(directory).replace('\\', "/")
        };

        // Pairs below are DW_AT and DW_FORM (DWARF 4 appendices A and B).
        let abbrev = vec![
            1, 0x11, 1, // DW_TAG_compile_unit with children
            0x03, 0x08, // name: string
            0x1b, 0x08, // comp_dir: string
            0x10, 0x17, // stmt_list: sec_offset
            0x11, 0x01, // low_pc: addr
            0x12, 0x07, // high_pc: data8 offset from low_pc
            0, 0, 2, 0x2e, 0, // DW_TAG_subprogram without children
            0x03, 0x08, 0x11, 0x01, 0x12, 0x07, // name, low_pc, high_pc
            0x3a, 0x0f, 0x3b, 0x0f, // decl_file, decl_line: udata
            0, 0, 0,
        ];
        let mut names = vec![0];
        let mut headers = vec![0; 64]; // section zero is always SHT_NULL
        let mut header =
            |name: &str, kind: u32, flags: u64, addr: u64, offset: u64, size: u64, align: u64| {
                let name_index = names.len() as u32;
                cstring(&mut names, name);
                headers.extend_from_slice(&name_index.to_le_bytes());
                headers.extend_from_slice(&kind.to_le_bytes());
                for value in [flags, addr, offset, size] {
                    headers.extend_from_slice(&value.to_le_bytes());
                }
                headers.extend_from_slice(&[0; 8]); // sh_link and sh_info
                headers.extend_from_slice(&align.to_le_bytes());
                headers.extend_from_slice(&0u64.to_le_bytes()); // sh_entsize
            };
        header(".text", 1, 6, base, code_offset, text_size as u64, 16);
        for (name, bytes) in [
            (".debug_abbrev", abbrev),
            (".debug_info", self.info_section(base, &directory, filename)?),
            (".debug_line", self.line_section(base, filename)?),
        ] {
            header(name, 1, 0, 0, elf.len() as u64, bytes.len() as u64, 1);
            elf.extend(bytes);
        }
        // shstrtab names itself, so its final size is known only after adding that entry.
        header(".shstrtab", 3, 0, 0, elf.len() as u64, 0, 1);
        let size_field = headers.len() - 64 + 32;
        headers[size_field..size_field + 8].copy_from_slice(&(names.len() as u64).to_le_bytes());
        elf.extend(names);
        elf.resize(elf.len().next_multiple_of(8), 0);
        let shoff = elf.len() as u64;
        let count = (headers.len() / 64) as u16;
        elf[40..48].copy_from_slice(&shoff.to_le_bytes());
        elf[58..60].copy_from_slice(&64u16.to_le_bytes());
        elf[60..62].copy_from_slice(&count.to_le_bytes());
        elf[62..64].copy_from_slice(&(count - 1).to_le_bytes());
        elf.extend(headers);
        Ok(())
    }
}
