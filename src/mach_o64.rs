/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Loader for 64-bit (arm64) Mach-O executables and dynamic libraries.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! This is separate from [crate::mach_o] because almost nothing is the same:
//! there are no symbol stubs to patch, and both rebasing (which we always need,
//! because the preferred address is above 4GiB) and binding are described by
//! either opcodes (`LC_DYLD_INFO`) or chained fixups.
//!
//! Resources:
//! - Apple's `mach-o/loader.h` and `mach-o/fixup-chains.h`
//! - [How iOS 15 makes your app launch faster](https://www.emergetools.com/blog/posts/iOS15LaunchTime)

use crate::mach_o::{MachO, Section, SectionType};
use crate::mem::{GuestUSize, Mem, MutPtr, Ptr, PAGE_SIZE_ALIGN_MASK};
use std::collections::{HashMap, HashSet};

const MH_MAGIC_64: u32 = 0xfeedfacf;
const FAT_MAGIC: u32 = 0xcafebabe;
const CPU_TYPE_ARM64: u32 = 0x0100000c;
const CPU_SUBTYPE_ARM64E: u32 = 2;

const LC_SYMTAB: u32 = 0x2;
const LC_LOAD_DYLIB: u32 = 0xc;
const LC_SEGMENT_64: u32 = 0x19;
const LC_DYLD_INFO: u32 = 0x22;
const LC_DYLD_INFO_ONLY: u32 = 0x80000022;
const LC_LOAD_WEAK_DYLIB: u32 = 0x80000018;
const LC_REEXPORT_DYLIB: u32 = 0x8000001f;
const LC_MAIN: u32 = 0x80000028;
const LC_FUNCTION_STARTS: u32 = 0x26;
const LC_ENCRYPTION_INFO_64: u32 = 0x2c;
const LC_DYLD_CHAINED_FIXUPS: u32 = 0x80000034;

/// Addresses of all libraries with thread-local variables. See `System.c`.
pub static TLS_IMAGES: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Everything about a 64-bit binary that has no equivalent in [MachO].
#[derive(Debug, Default)]
pub struct Info64 {
    /// Pointers to external symbols.
    pub binds: Vec<Bind>,
    /// Addresses of the pointers that are used by calls to external functions.
    /// This is how we know whether a missing symbol is a function.
    pub stub_pointers: HashSet<u32>,
    /// Addresses of static initializers, if specified in the modern way.
    pub initializers: Vec<u32>,
    /// Where it has been loaded, and from where
    pub load_addr: u32,
    pub path: String,
    /// The app has a copy of this library, but hasn't loaded it yet.
    pub deferred: bool,
    /// Addresses of all functions
    pub function_starts: Vec<u32>,
}

#[derive(Debug)]
pub struct Bind {
    pub addr: u32,
    pub symbol: String,
    pub addend: i64,
    /// It's okay for the symbol not to exist.
    pub optional: bool,
}

type Res<T> = Result<T, &'static str>;
const TRUNCATED: &str = "Executable is damaged or incomplete";

/// Helper for reading little-endian values.
#[derive(Copy, Clone)]
struct Data<'a>(&'a [u8]);
impl<'a> Data<'a> {
    fn bytes(self, offset: usize, size: usize) -> Res<&'a [u8]> {
        offset
            .checked_add(size)
            .and_then(|end| self.0.get(offset..end))
            .ok_or(TRUNCATED)
    }
    fn u16(self, offset: usize) -> Res<u16> {
        Ok(u16::from_le_bytes(self.bytes(offset, 2)?.try_into().unwrap()))
    }
    fn u32(self, offset: usize) -> Res<u32> {
        Ok(u32::from_le_bytes(self.bytes(offset, 4)?.try_into().unwrap()))
    }
    fn u64(self, offset: usize) -> Res<u64> {
        Ok(u64::from_le_bytes(self.bytes(offset, 8)?.try_into().unwrap()))
    }
    fn cstr(self, offset: usize) -> Res<String> {
        let rest = self.0.get(offset..).ok_or(TRUNCATED)?;
        let end = rest.iter().position(|&b| b == 0).ok_or(TRUNCATED)?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }
    /// Name in a fixed-size field
    fn name(self, offset: usize) -> Res<String> {
        let bytes = self.bytes(offset, 16)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(16);
        Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
    }
    fn uleb(self, offset: &mut usize) -> Res<u64> {
        let mut result = 0;
        let mut shift = 0;
        loop {
            let byte = self.bytes(*offset, 1)?[0];
            *offset += 1;
            if shift < 64 {
                result |= u64::from(byte & 0x7f) << shift;
            }
            shift += 7;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
        }
    }
    fn sleb(self, offset: &mut usize) -> Res<i64> {
        let mut result = 0i64;
        let mut shift = 0;
        loop {
            let byte = self.bytes(*offset, 1)?[0];
            *offset += 1;
            if shift < 64 {
                result |= i64::from(byte & 0x7f) << shift;
            }
            shift += 7;
            if byte & 0x80 == 0 {
                if shift < 64 && byte & 0x40 != 0 {
                    result |= -1 << shift;
                }
                return Ok(result);
            }
        }
    }
}

/// What kinds of code there are in an executable.
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct Architectures {
    pub arm32: bool,
    pub arm64: bool,
}

/// List the slices of a (potentially universal) executable: CPU type, CPU
/// subtype and content.
fn slices(bytes: &[u8]) -> Res<Vec<(u32, u32, &[u8])>> {
    let data = Data(bytes);
    let magic = data.bytes(0, 4)?;
    if u32::from_be_bytes(magic.try_into().unwrap()) != FAT_MAGIC {
        return Ok(vec![(data.u32(4)?, data.u32(8)? & 0xffffff, bytes)]);
    }
    let be = |offset| -> Res<u32> {
        Ok(u32::from_be_bytes(data.bytes(offset, 4)?.try_into().unwrap()))
    };
    let mut res = Vec::new();
    for i in 0..be(4)?.min(32) as usize {
        let arch = 8 + i * 20;
        let content = data.bytes(be(arch + 8)? as usize, be(arch + 12)? as usize)?;
        res.push((be(arch)?, be(arch + 4)? & 0xffffff, content));
    }
    Ok(res)
}

pub fn architectures(bytes: &[u8]) -> Architectures {
    let mut res = Architectures::default();
    for (cpu_type, _, _) in slices(bytes).unwrap_or_default() {
        res.arm64 |= cpu_type == CPU_TYPE_ARM64;
        res.arm32 |= cpu_type == mach_object::CPU_TYPE_ARM as u32;
    }
    res
}

/// List of load commands: ID and content (including the header)
fn load_commands(data: Data<'_>) -> Res<Vec<(u32, Data<'_>)>> {
    let count = data.u32(16)?;
    let header_size = if data.u32(0)? == MH_MAGIC_64 { 32 } else { 28 };
    let mut offset = header_size;
    let mut res = Vec::new();
    for _ in 0..count {
        let size = data.u32(offset + 4)? as usize;
        if size < 8 {
            return Err(TRUNCATED);
        }
        res.push((data.u32(offset)?, Data(data.bytes(offset, size)?)));
        offset += size;
    }
    Ok(res)
}

/// Names of the libraries that an executable can't run without. Works for all
/// architectures.
pub fn required_libraries(bytes: &[u8]) -> Vec<String> {
    let inner = || -> Res<Vec<String>> {
        let slices = slices(bytes)?;
        let (_, _, slice) = slices.last().ok_or(TRUNCATED)?;
        load_commands(Data(slice))?
            .into_iter()
            .filter(|&(id, _)| id == LC_LOAD_DYLIB)
            .map(|(_, command)| command.cstr(command.u32(8)? as usize))
            .collect()
    };
    inner().unwrap_or_default()
}

/// Whether the executable was downloaded from the App Store and still has its
/// copy protection. Works for all architectures.
pub fn is_encrypted(bytes: &[u8]) -> bool {
    let inner = || -> Res<bool> {
        for (_, _, slice) in slices(bytes)? {
            for (id, command) in load_commands(Data(slice))? {
                if (id == LC_ENCRYPTION_INFO_64 || id == 0x21) && command.u32(16)? != 0 {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    };
    inner().unwrap_or(false)
}

struct Segment {
    vmaddr: u64,
}

/// The parts needed while applying fixups.
struct Loader<'a> {
    file: Data<'a>,
    mem: &'a mut Mem,
    segments: Vec<Segment>,
    /// Preferred address of the Mach-O header
    base: u64,
    /// Actual address of the Mach-O header
    load_addr: u32,
    info: Info64,
}
impl Loader<'_> {
    fn slide(&self, vmaddr: u64) -> u32 {
        vmaddr
            .wrapping_sub(self.base)
            .wrapping_add(self.load_addr.into()) as u32
    }
    fn segment_addr(&self, index: usize, offset: u64) -> Res<u32> {
        let segment = self.segments.get(index).ok_or(TRUNCATED)?;
        Ok(self.slide(segment.vmaddr.wrapping_add(offset)))
    }
    fn write(&mut self, addr: u32, value: u64) {
        let ptr: MutPtr<u64> = Ptr::from_bits(addr);
        self.mem.write(ptr, value);
    }

    fn rebase(&mut self, addr: u32) {
        let ptr: MutPtr<u64> = Ptr::from_bits(addr);
        let value = self.mem.read(ptr);
        let slid = self.slide(value);
        self.mem.write(ptr, crate::abi64::guest_address(slid));
    }

    fn rebase_opcodes(&mut self, ops: Data) -> Res<()> {
        let mut pos = 0;
        let mut addr = 0u32;
        while pos < ops.0.len() {
            let byte = ops.0[pos];
            pos += 1;
            let imm = u64::from(byte & 0xf);
            let (count, skip) = match byte & 0xf0 {
                0x00 => break,
                0x10 => continue, // set type: there's only one for arm64
                0x20 => {
                    addr = self.segment_addr(imm as usize, ops.uleb(&mut pos)?)?;
                    continue;
                }
                0x30 => {
                    addr = addr.wrapping_add(ops.uleb(&mut pos)? as u32);
                    continue;
                }
                0x40 => {
                    addr = addr.wrapping_add(imm as u32 * 8);
                    continue;
                }
                0x50 => (imm, 0),
                0x60 => (ops.uleb(&mut pos)?, 0),
                0x70 => (1, ops.uleb(&mut pos)?),
                0x80 => {
                    let count = ops.uleb(&mut pos)?;
                    (count, ops.uleb(&mut pos)?)
                }
                _ => return Err("Unsupported rebase opcode"),
            };
            for _ in 0..count {
                self.rebase(addr);
                addr = addr.wrapping_add(8).wrapping_add(skip as u32);
            }
        }
        Ok(())
    }

    /// `is_lazy` is for the lazy binding opcodes, which are separated by
    /// "done", and `is_weak` for those of symbols that this binary might define
    /// itself.
    fn bind_opcodes(&mut self, ops: Data, is_lazy: bool, is_weak: bool) -> Res<()> {
        let mut pos = 0;
        let mut addr = 0u32;
        let mut symbol = String::new();
        let mut optional = is_weak;
        let mut addend = 0;
        while pos < ops.0.len() {
            let byte = ops.0[pos];
            pos += 1;
            let imm = byte & 0xf;
            let (count, skip) = match byte & 0xf0 {
                0x00 if is_lazy => continue,
                0x00 => break,
                0x10 | 0x30 | 0x50 => continue, // library, type
                0x20 => {
                    ops.uleb(&mut pos)?;
                    continue;
                }
                0x40 => {
                    symbol = ops.cstr(pos)?;
                    pos += symbol.len() + 1;
                    optional = is_weak || imm & 1 != 0;
                    continue;
                }
                0x60 => {
                    addend = ops.sleb(&mut pos)?;
                    continue;
                }
                0x70 => {
                    addr = self.segment_addr(imm.into(), ops.uleb(&mut pos)?)?;
                    continue;
                }
                0x80 => {
                    addr = addr.wrapping_add(ops.uleb(&mut pos)? as u32);
                    continue;
                }
                0x90 => (1, 0),
                0xa0 => (1, ops.uleb(&mut pos)?),
                0xb0 => (1, u64::from(imm) * 8),
                0xc0 => {
                    let count = ops.uleb(&mut pos)?;
                    (count, ops.uleb(&mut pos)?)
                }
                _ => return Err("Unsupported bind opcode"),
            };
            for _ in 0..count {
                if !is_weak {
                    self.write(addr, 0);
                }
                self.info.binds.push(Bind {
                    addr,
                    symbol: symbol.clone(),
                    addend,
                    optional,
                });
                addr = addr.wrapping_add(8).wrapping_add(skip as u32);
            }
        }
        Ok(())
    }

    fn chained_fixups(&mut self, data: Data) -> Res<()> {
        let starts = data.u32(4)? as usize;
        let imports = data.u32(8)? as usize;
        let symbols = data.u32(12)? as usize;
        let import_count = data.u32(16)? as usize;
        let import_format = data.u32(20)?;

        let mut import_list = Vec::with_capacity(import_count);
        for i in 0..import_count {
            let (name, optional, addend) = match import_format {
                1 => {
                    let import = data.u32(imports + i * 4)?;
                    (import >> 9, import & 0x100 != 0, 0)
                }
                2 => {
                    let import = data.u32(imports + i * 8)?;
                    let addend = data.u32(imports + i * 8 + 4)? as i32;
                    (import >> 9, import & 0x100 != 0, addend.into())
                }
                3 => {
                    let import = data.u64(imports + i * 16)?;
                    let addend = data.u64(imports + i * 16 + 8)? as i64;
                    ((import >> 32) as u32, import & 0x10000 != 0, addend)
                }
                _ => return Err("Unsupported chained import format"),
            };
            import_list.push((data.cstr(symbols + name as usize)?, optional, addend));
        }

        for i in 0..data.u32(starts)? as usize {
            let segment = data.u32(starts + 4 + i * 4)? as usize;
            if segment == 0 {
                continue;
            }
            let segment = starts + segment;
            let page_size = u32::from(data.u16(segment + 4)?);
            let format = data.u16(segment + 6)?;
            let segment_addr = self.load_addr.wrapping_add(data.u64(segment + 8)? as u32);
            if format != 2 && format != 6 {
                return Err("Unsupported pointer format (arm64e?)");
            }
            for page in 0..u32::from(data.u16(segment + 20)?) {
                let start = data.u16(segment + 22 + page as usize * 2)?;
                if start == 0xffff {
                    continue;
                }
                let mut addr = segment_addr + page * page_size + u32::from(start);
                loop {
                    let ptr: MutPtr<u64> = Ptr::from_bits(addr);
                    let value = self.mem.read(ptr);
                    let next = (value >> 51) as u32 & 0xfff;
                    if value >> 63 == 0 {
                        let target = value & 0xf_ffff_ffff;
                        let target = if format == 2 {
                            self.slide(target)
                        } else {
                            self.load_addr.wrapping_add(target as u32)
                        };
                        self.write(addr, crate::abi64::guest_address(target));
                    } else {
                        let (ref symbol, optional, addend) = *import_list
                            .get(value as usize & 0xff_ffff)
                            .ok_or(TRUNCATED)?;
                        let addend = addend + (value >> 24 & 0xff) as i64;
                        self.write(addr, 0);
                        self.info.binds.push(Bind {
                            addr,
                            symbol: symbol.clone(),
                            addend,
                            optional,
                        });
                    }
                    if next == 0 {
                        break;
                    }
                    addr += next * 4;
                }
            }
        }
        Ok(())
    }

    /// Find out which pointers a section of symbol stubs uses.
    fn find_stub_pointers(&mut self, addr: u32, size: u32) {
        let base: MutPtr<u32> = Ptr::from_bits(addr);
        let mut page = 0;
        for i in 0..size / 4 {
            let instruction = self.mem.read(base + i);
            if instruction & 0x9f00001f == 0x90000010 {
                // adrp x16, page
                let offset = ((instruction >> 5) & 0x7ffff) << 2 | (instruction >> 29) & 3;
                let pc = (addr + i * 4) & !PAGE_SIZE_ALIGN_MASK;
                page = pc.wrapping_add(offset << 12);
            } else if instruction & 0xffc003ff == 0xf9400210 {
                // ldr x16, [x16, #offset]
                let offset = ((instruction >> 10) & 0xfff) * 8;
                self.info.stub_pointers.insert(page.wrapping_add(offset));
            }
        }
    }
}

/// Load a 64-bit binary. `load_addr` is where its header should go.
pub fn load(bytes: &[u8], mem: &mut Mem, name: String, load_addr: u32) -> Res<MachO> {
    let slices = slices(bytes)?;
    let (_, _, slice) = slices
        .iter()
        .filter(|(cpu_type, subtype, _)| {
            *cpu_type == CPU_TYPE_ARM64 && *subtype != CPU_SUBTYPE_ARM64E
        })
        .next_back()
        .ok_or("There is no 64-bit ARM code in this executable")?;
    let file = Data(slice);
    if file.u32(0)? != MH_MAGIC_64 {
        return Err("Not a 64-bit executable");
    }
    log!("Loading arm64 slice for {:?} at {:#x}", name, load_addr);
    let commands = load_commands(file)?;

    // Find out where everything wants to be.
    let mut base = None;
    for (id, command) in &commands {
        if *id == LC_SEGMENT_64 && command.name(8)? == "__TEXT" {
            base = Some(command.u64(24)?);
        }
    }
    let mut loader = Loader {
        file,
        mem,
        segments: Vec::new(),
        base: base.ok_or("Executable has no code")?,
        load_addr,
        info: Info64 {
            load_addr,
            ..Default::default()
        },
    };

    let mut dynamic_libraries = Vec::new();
    let mut sections = Vec::new();
    let mut entry_point_pc = None;
    let mut last_segment_end = 0;
    let mut stubs = Vec::new();
    let mut init_offsets = Vec::new();

    for (id, command) in &commands {
        match *id {
            LC_SEGMENT_64 => {
                let segment_name = command.name(8)?;
                let vmaddr = command.u64(24)?;
                let vmsize = command.u64(32)?;
                let fileoff = command.u64(40)? as usize;
                let filesize = command.u64(48)? as usize;
                loader.segments.push(Segment { vmaddr });
                // Everything else has to be there, even __LINKEDIT: some libraries
                // look up names in the symbol tables of others (fishhook does).
                if segment_name == "__PAGEZERO" {
                    continue;
                }
                let addr = loader.slide(vmaddr);
                let vmsize: GuestUSize = vmsize
                    .try_into()
                    .ok()
                    .filter(|&size| addr.checked_add(size).is_some())
                    .ok_or("Executable is too large")?;
                if vmsize > 0 {
                    loader.mem.reserve(addr, vmsize);
                }
                last_segment_end = last_segment_end.max(addr + vmsize);
                let content = file.bytes(fileoff, filesize)?;
                if !content.is_empty() {
                    loader
                        .mem
                        .bytes_at_mut(Ptr::from_bits(addr), content.len() as GuestUSize)
                        .copy_from_slice(content);
                }
                for i in 0..command.u32(64)? as usize {
                    let section = 72 + i * 80;
                    let name = command.name(section)?;
                    let addr = loader.slide(command.u64(section + 32)?);
                    let size = command.u64(section + 40)? as u32;
                    let type_ = match command.u32(section + 64)? & 0xff {
                        9 => SectionType::ModInitFuncPointers,
                        // This gets handled right here, unlike in 32-bit
                        // binaries, so there's no need to mark it specially.
                        8 => {
                            stubs.push((addr, size));
                            SectionType::Normal
                        }
                        // Thread-local variables. Each library that has them
                        // gets a number, which goes where the system would put
                        // the key.
                        0x13 => {
                            let key = {
                                let mut images = TLS_IMAGES.lock().unwrap();
                                if !images.contains(&load_addr) {
                                    images.push(load_addr);
                                }
                                images.len() as u64 - 1
                            };
                            for i in 0..size / 24 {
                                let key_ptr: MutPtr<u64> = Ptr::from_bits(addr + i * 24 + 8);
                                loader.mem.write(key_ptr, key);
                            }
                            SectionType::Normal
                        }
                        0x16 => {
                            init_offsets.push((addr, size));
                            SectionType::Normal
                        }
                        _ => SectionType::Normal,
                    };
                    sections.push(Section {
                        name,
                        addr,
                        size,
                        type_,
                        dyld_indirect_symbol_info: None,
                    });
                }
            }
            LC_LOAD_DYLIB | LC_LOAD_WEAK_DYLIB | LC_REEXPORT_DYLIB => {
                dynamic_libraries.push(command.cstr(command.u32(8)? as usize)?);
            }
            LC_MAIN => {
                entry_point_pc = Some(load_addr.wrapping_add(command.u64(8)? as u32));
            }
            LC_ENCRYPTION_INFO_64 if command.u32(16)? != 0 => {
                return Err("This app is still encrypted with the App Store's copy protection");
            }
            _ => (),
        }
    }

    // Now that everything is in memory, apply the fixups.
    let mut exported_symbols = HashMap::new();
    for (id, command) in &commands {
        match *id {
            LC_DYLD_INFO | LC_DYLD_INFO_ONLY => {
                let part = |i: usize| -> Res<Data> {
                    let offset = command.u32(8 + i * 8)? as usize;
                    let size = command.u32(12 + i * 8)? as usize;
                    Ok(Data(loader.file.bytes(offset, size)?))
                };
                let (rebase, bind, weak, lazy) = (part(0)?, part(1)?, part(2)?, part(3)?);
                loader.rebase_opcodes(rebase)?;
                loader.bind_opcodes(bind, false, false)?;
                loader.bind_opcodes(lazy, true, false)?;
                loader.bind_opcodes(weak, false, true)?;
            }
            LC_DYLD_CHAINED_FIXUPS => {
                let offset = command.u32(8)? as usize;
                let size = command.u32(12)? as usize;
                loader.chained_fixups(Data(file.bytes(offset, size)?))?;
            }
            LC_SYMTAB => {
                let symoff = command.u32(8)? as usize;
                let nsyms = command.u32(12)? as usize;
                let strings = Data(file.bytes(
                    command.u32(16)? as usize,
                    command.u32(20)? as usize,
                )?);
                for i in 0..nsyms {
                    let symbol = symoff + i * 16;
                    let type_ = file.bytes(symbol + 4, 1)?[0];
                    // Has to be defined in a section, external, and not a
                    // debugging symbol.
                    if type_ & 0xe0 != 0 || type_ & 0x0e != 0x0e || type_ & 1 == 0 {
                        continue;
                    }
                    let value = loader.slide(file.u64(symbol + 8)?);
                    exported_symbols.insert(strings.cstr(file.u32(symbol)? as usize)?, value);
                }
            }
            LC_FUNCTION_STARTS => {
                let offset = command.u32(8)? as usize;
                let size = command.u32(12)? as usize;
                let data = Data(file.bytes(offset, size)?);
                let (mut offset, mut start) = (0, load_addr);
                while offset < size {
                    let difference = data.uleb(&mut offset)?;
                    if difference == 0 {
                        break;
                    }
                    start = start.wrapping_add(difference as u32);
                    if start < last_segment_end {
                        loader.info.function_starts.push(start);
                    }
                }
            }
            _ => (),
        }
    }
    for (addr, size) in stubs {
        loader.find_stub_pointers(addr, size);
    }
    for (addr, size) in init_offsets {
        let offsets: MutPtr<u32> = Ptr::from_bits(addr);
        for i in 0..size / 4 {
            let offset = loader.mem.read(offsets + i);
            loader.info.initializers.push(load_addr + offset);
        }
    }

    Ok(MachO {
        name,
        dynamic_libraries,
        sections,
        exported_symbols,
        external_relocations: Vec::new(),
        entry_point_pc,
        last_segment_end,
        info64: Some(loader.info),
    })
}
