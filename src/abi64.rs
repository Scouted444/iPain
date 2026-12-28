/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Support for 64-bit (arm64) apps.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! All the host code (frameworks etc.) was written with 32-bit apps in mind.
//! Rather than having two copies of everything, the differences are hidden at
//! the border between host and guest:
//!
//! - 64-bit apps only have access to 4GiB of memory, so [crate::mem::Ptr] can
//!   represent every pointer. This is possible because iOS apps are always
//!   position-independent. For the app, all of the memory is between 4GiB and
//!   8GiB, where it would be on a real iPhone: Swift code relies on there being
//!   nothing below that. [guest_address] converts to what the app sees. The
//!   opposite just means ignoring the upper half.
//! - Some types are larger for a 64-bit app: pointers, `NSInteger` and
//!   `CGFloat`. [Layout] describes how the affected types are laid out in guest
//!   memory, and [crate::mem::Mem::read] and [crate::mem::Mem::write] use that
//!   to convert between the two.
//! - The calling convention is totally different. [ArgReader] and [ArgWriter]
//!   take care of it, for use by [crate::abi].
//!
//! Resources:
//! - Apple's [Writing ARM64 code for Apple platforms](https://developer.apple.com/documentation/xcode/writing-arm64-code-for-apple-platforms)
//! - Arm's [Procedure Call Standard for the Arm 64-bit Architecture](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst)

use crate::cpu::Cpu;
use crate::mem::{GuestUSize, Mem, MutPtr, Ptr};
use crate::Environment;
use std::sync::atomic::{AtomicBool, Ordering};

static IS_64BIT: AtomicBool = AtomicBool::new(false);

/// Whether the current app is 64-bit.
#[inline(always)]
pub fn is_64bit() -> bool {
    IS_64BIT.load(Ordering::Relaxed)
}
/// Must be called before anything else happens with the app. There can only be
/// one app per process, so it is fine for this to be a global.
pub fn set_64bit(value: bool) {
    IS_64BIT.store(value, Ordering::Relaxed);
}
/// Size of a pointer in the current app.
#[inline(always)]
pub fn ptr_size() -> GuestUSize {
    if is_64bit() {
        8
    } else {
        4
    }
}

/// Page size of iOS for the current app. The emulator's own one is smaller.
pub fn page_size() -> GuestUSize {
    if is_64bit() {
        16384
    } else {
        crate::mem::PAGE_SIZE
    }
}

/// Describes how the layout of a type changes in 64-bit apps.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Layout {
    /// It doesn't.
    Same,
    /// Consists of this many 32-bit unsigned integers, which become 64-bit.
    Unsigned(u32),
    /// Same, but for pointers.
    Pointers(u32),
    /// Same, but for signed integers.
    Signed(u32),
    /// Consists of this many [f32]s, which become [f64]s.
    Floats(u32),
    /// A mixture. There is a letter for every field:
    /// - `w`: 32 bits that don't change
    /// - `_`: 32 bits of padding that only 64-bit apps have
    /// - `p`: pointer
    /// - `u`: unsigned integer that becomes 64-bit
    /// - `s`: signed integer that becomes 64-bit
    /// - `d`: [f32] that becomes [f64]
    Mixed(&'static [u8]),
}
impl Layout {
    /// Size in guest memory for a 64-bit app.
    pub const fn size(self, size_32: GuestUSize) -> GuestUSize {
        match self {
            Layout::Same => size_32,
            Layout::Unsigned(n)
            | Layout::Pointers(n)
            | Layout::Signed(n)
            | Layout::Floats(n) => n * 8,
            Layout::Mixed(fields) => {
                let mut size = 0;
                let mut i = 0;
                while i < fields.len() {
                    size += if matches!(fields[i], b'w' | b'_') { 4 } else { 8 };
                    i += 1;
                }
                size
            }
        }
    }
}

/// Layout of `RuneLocale`, which contains big tables.
const RUNE_LOCALE: [u8; 10 + 2 + 1 + 256 * 3 + 1 + 4] = {
    let mut res = [b'w'; 10 + 2 + 1 + 256 * 3 + 1 + 4];
    res[10] = b'p';
    res[11] = b'p';
    let end = 10 + 2 + 1 + 256 * 3;
    res[end] = b'_';
    res[end + 1] = b'p';
    res[end + 4] = b'p';
    res
};

/// How a `CGFloat` is stored in guest memory. Only needed for pointers: for
/// everything else, `CGFloat` can be used directly.
#[repr(transparent)]
#[derive(Copy, Clone, Debug)]
pub struct LongFloat(pub f32);
unsafe impl crate::mem::SafeRead for LongFloat {}
/// Same as [LongFloat], but for unsigned types like `NSUInteger` and `size_t`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug)]
pub struct LongUInt(pub u32);
unsafe impl crate::mem::SafeRead for LongUInt {}
/// Same as [LongFloat], but for signed types like `NSInteger` and `time_t`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug)]
pub struct LongInt(pub i32);
unsafe impl crate::mem::SafeRead for LongInt {}

/// Function argument or return value of a type that's 64-bit in 64-bit apps, for
/// the few cases where the upper half matters.
#[derive(Copy, Clone, Debug)]
pub struct LongValue(pub i64);
impl crate::abi::GuestArg for LongValue {
    const REG_COUNT: usize = 1;
    fn from_regs(regs: &[u32]) -> Self {
        LongValue((regs[0] as i32).into())
    }
    fn to_regs(self, regs: &mut [u32]) {
        regs[0] = self.0 as u32;
    }
    fn from_64(reader: &mut ArgReader) -> Self {
        LongValue(reader.int() as i64)
    }
    fn write_64(self, writer: &mut ArgWriter) {
        writer.int(self.0 as u64)
    }
}
impl crate::abi::GuestRet for LongValue {
    fn from_regs(regs: &[u32]) -> Self {
        LongValue((regs[0] as i32).into())
    }
    fn to_regs(self, regs: &mut [u32]) {
        regs[0] = self.0 as u32;
    }
    fn to_64(self, env: &mut Environment, _ptr: GuestUSize) {
        env.cpu.x_mut()[0] = self.0 as u64;
    }
    fn from_64(env: &mut Environment, _ptr: GuestUSize) -> Self {
        LongValue(env.cpu.x()[0] as i64)
    }
}

/// Get the layout of a type.
///
/// This looks at the name of the type, because Rust doesn't have a better way
/// to do this for any type. It gets optimized to a constant.
#[inline(always)]
pub fn layout_of<T>() -> Layout {
    let name = std::any::type_name::<T>();
    let bytes = name.as_bytes();
    const PTR: &[u8] = b"ipain::mem::Ptr<";
    if bytes.len() > PTR.len() && bytes[..PTR.len()] == *PTR {
        return Layout::Pointers(1);
    }
    match name {
        "ipain::abi::GuestFunction"
        | "ipain::objc::selectors::SEL"
        | "ipain::objc::methods::IMP"
        | "ipain::objc::objects::objc_object" => Layout::Pointers(1),
        "ipain::abi64::LongFloat" => Layout::Floats(1),
        "ipain::abi64::LongUInt" => Layout::Unsigned(1),
        "ipain::abi64::LongInt" => Layout::Signed(1),
        "ipain::objc::messages::objc_super" => Layout::Pointers(2),
        "ipain::frameworks::foundation::NSRange" => Layout::Unsigned(2),
        "ipain::objc::blocks::BlockDescriptor" => Layout::Mixed(b"uupp"),
        "ipain::objc::blocks::BlockLayout" => Layout::Mixed(b"pwwpp"),
        "ipain::objc::blocks::BlockByref" => Layout::Mixed(b"ppwwpp"),
        "ipain::objc::classes::class_t" => Layout::Pointers(5),
        "ipain::objc::classes::class_rw_t" => Layout::Mixed(b"www_ppppppp"),
        "ipain::objc::classes::category_t" => Layout::Pointers(6),
        "ipain::objc::methods::method_t" => Layout::Pointers(3),
        "ipain::objc::properties::ivar_t" => Layout::Mixed(b"pppww"),
        "ipain::frameworks::foundation::ns_string::cfstringStruct" => Layout::Mixed(b"pw_pu"),
        "ipain::libc::ctype::RuneLocale" => Layout::Mixed(&RUNE_LOCALE),
        "ipain::libc::glob::glob_t" => Layout::Mixed(b"uw_uw_ppppppp"),
        "ipain::libc::netdb::addrinfo" => Layout::Mixed(b"wwwww_ppp"),
        "ipain::libc::time::tm" => Layout::Mixed(b"wwwwwwwww_sp"),
        "ipain::libc::sys::uio::iovec" => Layout::Mixed(b"pu"),
        "ipain::frameworks::audio_toolbox::audio_components::AURenderCallbackStruct" => {
            Layout::Pointers(2)
        }
        "ipain::libc::posix_io::stat::stat" => {
            Layout::Mixed(b"wwwwwww_sssssssswwwwwwwwwwww")
        }
        "ipain::libc::posix_io::statvfs::statvfs" => Layout::Mixed(b"uuwwwwwwuuu"),
        "ipain::libc::malloc::malloc_zone_t" => Layout::Mixed(b"pppppppppppppw_p"),
        "ipain::frameworks::core_graphics::cg_data_provider::CGDataProviderSequentialCallbacks" => {
            Layout::Mixed(b"w_pppp")
        }
        "ipain::frameworks::core_foundation::cf_run_loop_timer::CFRunLoopTimerContext" => {
            Layout::Mixed(b"spppp")
        }
        "ipain::frameworks::foundation::ns_dictionary::CFDictionaryKeyCallBacks" => {
            Layout::Mixed(b"sppppp")
        }
        "ipain::frameworks::foundation::ns_dictionary::CFDictionaryValueCallBacks" => {
            Layout::Mixed(b"spppp")
        }
        "ipain::frameworks::audio_toolbox::audio_queue::AudioQueueBuffer" => {
            Layout::Mixed(b"w_pw_pw_pw_")
        }
        "ipain::frameworks::audio_toolbox::audio_unit::AudioBufferList<1>" => {
            Layout::Mixed(b"w_wwp")
        }
        "ipain::frameworks::audio_toolbox::audio_unit::AudioBufferList<2>" => {
            Layout::Mixed(b"w_wwpwwp")
        }
        "ipain::frameworks::foundation::ns_enumerator::NSFastEnumerationState" => {
            Layout::Mixed(b"uppuuuuu")
        }
        "ipain::frameworks::core_foundation::CFRange"
        | "ipain::libc::time::timeval"
        | "ipain::libc::time::timespec" => Layout::Signed(2),
        "ipain::frameworks::core_graphics::cg_geometry::CGPoint"
        | "ipain::frameworks::core_graphics::cg_geometry::CGSize" => Layout::Floats(2),
        "ipain::frameworks::core_graphics::cg_geometry::CGRect"
        | "ipain::frameworks::uikit::ui_geometry::UIEdgeInsets" => Layout::Floats(4),
        "ipain::frameworks::core_graphics::cg_affine_transform::CGAffineTransform" => {
            Layout::Floats(6)
        }
        _ => Layout::Same,
    }
}

/// `NSNotFound` and `NSIntegerMax` depend on the size of integers. Convert from
/// what a 64-bit app uses to what our host code uses.
fn narrow_unsigned(value: u64) -> u32 {
    if value == i64::MAX as u64 {
        i32::MAX as u32
    } else {
        value as u32
    }
}
/// Opposite of [narrow_unsigned].
fn widen_unsigned(value: u32) -> u64 {
    if value == i32::MAX as u32 {
        i64::MAX as u64
    } else {
        value.into()
    }
}
/// Get the address of something as the app sees it.
pub fn guest_address(address: u32) -> u64 {
    match address {
        // Null and other special values
        0..=0xffff => address.into(),
        0xffff_fff0.. => i64::from(address as i32) as u64,
        _ => u64::from(address) | 1 << 32,
    }
}
fn widen_signed(value: u32) -> u64 {
    match value as i32 {
        i32::MAX => i64::MAX as u64,
        value => i64::from(value) as u64,
    }
}

/// Convert a value from guest memory to its 32-bit layout.
pub fn narrow(layout: Layout, src: &[u8], dst: &mut [u8]) {
    if let Layout::Mixed(fields) = layout {
        let (mut from, mut to) = (0, 0);
        for field in fields {
            match field {
                b'w' => {
                    dst[to..to + 4].copy_from_slice(&src[from..from + 4]);
                    from += 4;
                    to += 4;
                }
                b'_' => from += 4,
                _ => {
                    let layout = if *field == b'd' {
                        Layout::Floats(1)
                    } else {
                        Layout::Unsigned(1)
                    };
                    narrow(layout, &src[from..from + 8], &mut dst[to..to + 4]);
                    from += 8;
                    to += 4;
                }
            }
        }
        assert!(to == dst.len());
        return;
    }
    for (src, dst) in src.chunks_exact(8).zip(dst.chunks_exact_mut(4)) {
        let value = u64::from_le_bytes(src.try_into().unwrap());
        let value = match layout {
            Layout::Floats(_) => (f64::from_bits(value) as f32).to_bits(),
            _ => narrow_unsigned(value),
        };
        dst.copy_from_slice(&value.to_le_bytes());
    }
}
/// Convert a value with 32-bit layout to what it has to be in guest memory.
pub fn widen(layout: Layout, src: &[u8], dst: &mut [u8]) {
    if let Layout::Mixed(fields) = layout {
        let (mut from, mut to) = (0, 0);
        for field in fields {
            match field {
                b'w' => {
                    dst[to..to + 4].copy_from_slice(&src[from..from + 4]);
                    from += 4;
                    to += 4;
                }
                b'_' => {
                    dst[to..to + 4].fill(0);
                    to += 4;
                }
                _ => {
                    let layout = match field {
                        b'd' => Layout::Floats(1),
                        b's' => Layout::Signed(1),
                        b'p' => Layout::Pointers(1),
                        _ => Layout::Unsigned(1),
                    };
                    widen(layout, &src[from..from + 4], &mut dst[to..to + 8]);
                    from += 4;
                    to += 8;
                }
            }
        }
        assert!(from == src.len());
        return;
    }
    for (src, dst) in src.chunks_exact(4).zip(dst.chunks_exact_mut(8)) {
        let value = u32::from_le_bytes(src.try_into().unwrap());
        let value = match layout {
            Layout::Floats(_) => f64::from(f32::from_bits(value)).to_bits(),
            Layout::Signed(_) => widen_signed(value),
            Layout::Pointers(_) => guest_address(value),
            _ => widen_unsigned(value),
        };
        dst.copy_from_slice(&value.to_le_bytes());
    }
}

// Floating-point arguments
//
// The host code uses f32 for both `float` and `CGFloat`, but the latter is a
// `double` in 64-bit apps. Luckily, we can mostly get away with not knowing
// which one it is, because both use the same registers:
//
// - When a `float` is put in a register, the unused bits are usually set to
//   zero. No sensible `double` looks like that. There can be something left
//   over from calculations with vectors though.
// - The lower half of a `double` only holds the least significant digits, so we
//   can replace it with a `float`. If the receiver expects a `float`, it's
//   exact, and if it expects a `double` it's as precise as a `float` would be.
//
// The latter makes 1.0 into 1.0000002 though, so we avoid it whenever it's
// possible to know the actual type.

/// Create a value that is valid as both a `float` and a `double`.
fn ambiguous_float(value: f32) -> u64 {
    if value == 0.0 {
        return u64::from(value.to_bits());
    }
    (f64::from(value).to_bits() & !0xffff_ffff) | u64::from(value.to_bits())
}
/// Read a value that could be a `float` or a `double`.
fn float_from_bits(bits: u64) -> f32 {
    let float = f32::from_bits(bits as u32);
    if bits >> 32 == 0 || bits == ambiguous_float(float) {
        float
    } else {
        f64::from_bits(bits) as f32
    }
}

/// If a register contains the result of [ambiguous_float], make it into a real
/// `double` or `float`.
fn disambiguate_float(bits: u64, is_double: bool) -> u64 {
    let float = f32::from_bits(bits as u32);
    if bits >> 32 == 0 || bits != ambiguous_float(float) {
        bits
    } else if is_double {
        f64::from(float).to_bits()
    } else {
        u64::from(float.to_bits())
    }
}

/// Fix up the floating-point arguments for a call to a guest method, based on
/// its Objective-C type encoding.
pub fn fix_float_arguments(cpu: &mut Cpu, types: &[u8]) {
    let mut fp_reg = 0;
    let mut i = 0;
    let mut is_return_type = true;
    while i < types.len() && fp_reg < 8 {
        let start = i;
        // Skip qualifiers
        while i < types.len() && b"rnNoORV".contains(&types[i]) {
            i += 1;
        }
        let Some(&kind) = types.get(i) else { break };
        // Skip the type
        match kind {
            b'{' | b'(' | b'[' => {
                let mut depth = 0;
                while i < types.len() {
                    match types[i] {
                        b'{' | b'(' | b'[' => depth += 1,
                        b'}' | b')' | b']' => depth -= 1,
                        _ => (),
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
                // Structs of floats use registers too
                if !is_return_type && kind == b'{' {
                    let fields = &types[start..i];
                    let body = fields.split(|&b| b == b'=').next_back().unwrap_or(b"");
                    let doubles = fields.iter().filter(|&&b| b == b'd').count();
                    if body.iter().all(|&b| b == b'd' || b == b'}') && doubles <= 4 {
                        fp_reg += if fields.starts_with(b"{CGRect") {
                            4
                        } else {
                            doubles
                        };
                    }
                }
            }
            b'^' => {
                i += 1;
                // Skip what it points to by treating it as the next type
                while i < types.len() && types[i] == b'^' {
                    i += 1;
                }
                if i < types.len() && b"{([".contains(&types[i]) {
                    let mut depth = 0;
                    while i < types.len() {
                        match types[i] {
                            b'{' | b'(' | b'[' => depth += 1,
                            b'}' | b')' | b']' => depth -= 1,
                            _ => (),
                        }
                        i += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                } else {
                    i += 1;
                }
            }
            b'@' if types.get(i + 1) == Some(&b'?') => i += 2,
            _ => i += 1,
        }
        // Skip stack offset
        while i < types.len() && (types[i].is_ascii_digit() || types[i] == b'-') {
            i += 1;
        }
        if !is_return_type && (kind == b'd' || kind == b'f') {
            let reg = &mut cpu.v_mut()[fp_reg * 2];
            *reg = disambiguate_float(*reg, kind == b'd');
            fp_reg += 1;
        }
        is_return_type = false;
    }
}

/// Turn a returned `float` into a `double`, for functions that are supposed to
/// return a `CGFloat`.
pub fn return_float_as_double(cpu: &mut Cpu) {
    let reg = &mut cpu.v_mut()[0];
    *reg = f64::from(float_from_bits(*reg)).to_bits();
}

/// C functions that return `CGFloat`, for [return_float_as_double].
pub fn function_returns_cgfloat(symbol: &str) -> bool {
    matches!(
        symbol,
        "_CGRectGetWidth"
            | "_CGRectGetHeight"
            | "_CGRectGetMinX"
            | "_CGRectGetMidX"
            | "_CGRectGetMaxX"
            | "_CGRectGetMinY"
            | "_CGRectGetMidY"
            | "_CGRectGetMaxY"
            | "_CGColorGetAlpha"
            | "_CGFontGetItalicAngle"
    )
}

/// C functions where [f32] is always `float`, because `CGFloat` is only used by
/// a few frameworks.
pub fn function_takes_floats(symbol: &str) -> bool {
    !["_CG", "_CA", "_CF", "_CT", "_NS", "_UI", "_ip", "__"]
        .iter()
        .any(|prefix| symbol.starts_with(prefix))
}

/// Reads function arguments in order.
pub struct ArgReader<'a> {
    takes_floats: bool,
    cpu: Option<&'a Cpu>,
    mem: &'a Mem,
    next_int: usize,
    next_float: usize,
    stack: GuestUSize,
}
impl<'a> ArgReader<'a> {
    pub fn new(cpu: &'a Cpu, mem: &'a Mem) -> Self {
        ArgReader {
            takes_floats: cpu.takes_floats.take(),
            cpu: Some(cpu),
            mem,
            next_int: 0,
            next_float: 0,
            stack: cpu.regs()[Cpu::SP],
        }
    }
    /// Variable arguments always live on the stack, unlike for 32-bit apps.
    pub fn for_va_list(mem: &'a Mem, stack: GuestUSize) -> Self {
        ArgReader {
            takes_floats: false,
            cpu: None,
            mem,
            next_int: 8,
            next_float: 8,
            stack,
        }
    }
    /// Where the next argument on the stack is.
    pub fn stack(&self) -> GuestUSize {
        self.stack
    }
    fn next_from_stack(&mut self) -> u64 {
        // TODO: arguments smaller than 8 bytes are packed more tightly, unless
        //       they are variable arguments
        let ptr: MutPtr<u64> = Ptr::from_bits(self.stack);
        self.stack += 8;
        self.mem.read(ptr)
    }
    pub fn int(&mut self) -> u64 {
        if self.next_int < 8 {
            self.next_int += 1;
            self.cpu.unwrap().x()[self.next_int - 1]
        } else {
            self.next_from_stack()
        }
    }
    pub fn unsigned(&mut self) -> u32 {
        narrow_unsigned(self.int())
    }
    pub fn double(&mut self) -> f64 {
        f64::from_bits(self.float_bits())
    }
    pub fn float(&mut self) -> f32 {
        let bits = self.float_bits();
        if self.takes_floats {
            f32::from_bits(bits as u32)
        } else {
            float_from_bits(bits)
        }
    }
    fn float_bits(&mut self) -> u64 {
        if self.next_float < 8 {
            self.next_float += 1;
            self.cpu.unwrap().v()[(self.next_float - 1) * 2]
        } else {
            self.next_from_stack()
        }
    }
    /// Read a value whose type has a particular layout, returning its 32-bit
    /// representation.
    pub fn value(&mut self, layout: Layout, reg_count: usize) -> [u32; 16] {
        let mut res = [0u32; 16];
        match layout {
            Layout::Same => {
                for res in res.iter_mut().take(reg_count) {
                    *res = self.unsigned();
                }
            }
            Layout::Unsigned(n) | Layout::Pointers(n) | Layout::Signed(n) if n <= 2 => {
                for res in res.iter_mut().take(n as usize) {
                    *res = self.unsigned();
                }
            }
            Layout::Floats(n) if n <= 4 => {
                // Either all or nothing goes on the stack.
                if self.next_float + n as usize > 8 {
                    self.next_float = 8;
                }
                for res in res.iter_mut().take(n as usize) {
                    *res = (self.double() as f32).to_bits();
                }
            }
            // Everything else is passed by reference.
            _ => {
                let ptr: MutPtr<u8> = Ptr::from_bits(self.int() as u32);
                let mut bytes = [0u8; 64];
                let bytes = &mut bytes[..reg_count * 4];
                narrow(layout, self.mem.bytes_at(ptr, layout.size(0)), bytes);
                for (res, bytes) in res.iter_mut().zip(bytes.chunks_exact(4)) {
                    *res = u32::from_le_bytes(bytes.try_into().unwrap());
                }
            }
        }
        res
    }
}

/// Collects function arguments, which then get written all at once.
#[derive(Default)]
pub struct ArgWriter {
    ints: Vec<u64>,
    floats: Vec<u64>,
    stack: Vec<u64>,
    /// Structs that are passed by reference, and which integer register will
    /// point to them.
    indirect: Vec<(usize, Vec<u8>)>,
}
impl ArgWriter {
    pub fn int(&mut self, value: u64) {
        if self.ints.len() < 8 {
            self.ints.push(value)
        } else {
            self.stack.push(value)
        }
    }
    pub fn unsigned(&mut self, value: u32) {
        self.int(widen_unsigned(value))
    }
    pub fn signed(&mut self, value: i32) {
        self.int(widen_signed(value as u32))
    }
    fn float_bits(&mut self, bits: u64) {
        if self.floats.len() < 8 {
            self.floats.push(bits)
        } else {
            self.stack.push(bits)
        }
    }
    pub fn double(&mut self, value: f64) {
        self.float_bits(value.to_bits())
    }
    pub fn float(&mut self, value: f32) {
        self.float_bits(ambiguous_float(value))
    }
    /// Opposite of [ArgReader::value].
    pub fn value(&mut self, layout: Layout, regs: &[u32]) {
        match layout {
            Layout::Same => regs.iter().for_each(|&reg| self.unsigned(reg)),
            Layout::Unsigned(n) if n <= 2 => regs.iter().for_each(|&reg| self.unsigned(reg)),
            Layout::Pointers(n) if n <= 2 => {
                regs.iter().for_each(|&reg| self.int(guest_address(reg)))
            }
            Layout::Signed(n) if n <= 2 => regs.iter().for_each(|&reg| self.signed(reg as i32)),
            Layout::Floats(n) if n <= 4 => {
                if self.floats.len() + n as usize > 8 {
                    self.floats.resize(8, 0);
                }
                regs.iter()
                    .for_each(|&reg| self.double(f32::from_bits(reg).into()))
            }
            _ => {
                assert!(self.ints.len() < 8);
                let src: Vec<u8> = regs.iter().flat_map(|reg| reg.to_le_bytes()).collect();
                let mut bytes = vec![0u8; layout.size(0) as usize];
                widen(layout, &src, &mut bytes);
                self.indirect.push((self.ints.len(), bytes));
                self.ints.push(0);
            }
        }
    }
    /// Put the arguments in registers and on the stack. The caller has to
    /// restore the stack pointer afterwards.
    pub fn commit(mut self, env: &mut Environment) {
        let mut sp = env.cpu.regs()[Cpu::SP] & !15;
        for (int, bytes) in std::mem::take(&mut self.indirect) {
            let size = bytes.len() as GuestUSize;
            sp = (sp - size) & !15;
            env.mem
                .bytes_at_mut(Ptr::from_bits(sp), size)
                .copy_from_slice(&bytes);
            self.ints[int] = guest_address(sp);
        }
        if !self.stack.is_empty() {
            sp = (sp - self.stack.len() as GuestUSize * 8) & !15;
            let base: MutPtr<u64> = Ptr::from_bits(sp);
            for (i, &value) in self.stack.iter().enumerate() {
                env.mem.write(base + i as GuestUSize, value);
            }
        }
        env.cpu.regs_mut()[Cpu::SP] = sp;
        env.cpu.x_mut()[..self.ints.len()].copy_from_slice(&self.ints);
        for (i, &value) in self.floats.iter().enumerate() {
            env.cpu.v_mut()[i * 2] = value;
            env.cpu.v_mut()[i * 2 + 1] = 0;
        }
    }
}

/// How a value gets returned from a function.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ReturnStyle {
    /// In integer registers
    Ints,
    /// In floating-point registers
    Floats,
    /// In memory, at the address in `x8`
    Memory,
}
impl ReturnStyle {
    /// For structs. `size_32` is the size for 32-bit apps.
    pub fn of(layout: Layout, size_32: GuestUSize) -> Self {
        match layout {
            Layout::Floats(n) if n <= 4 => ReturnStyle::Floats,
            _ if layout.size(size_32) <= 16 => ReturnStyle::Ints,
            _ => ReturnStyle::Memory,
        }
    }
}

/// Size of the area below the stack pointer that leaf functions can use without
/// reserving it. We mustn't touch it.
const RED_ZONE: GuestUSize = 128;

/// Get some memory that can be used until the next guest call.
pub fn scratch_space(env: &Environment) -> GuestUSize {
    (env.cpu.regs()[Cpu::SP] - RED_ZONE - 64) & !15
}

pub fn write_int_return(cpu: &mut Cpu, value: u32, layout: Layout) {
    cpu.x_mut()[0] = match layout {
        Layout::Signed(_) => widen_signed(value),
        Layout::Pointers(_) => guest_address(value),
        _ => widen_unsigned(value),
    };
}
pub fn read_int_return(cpu: &Cpu) -> u32 {
    narrow_unsigned(cpu.x()[0])
}
pub fn read_float_return(cpu: &Cpu) -> f32 {
    float_from_bits(cpu.v()[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_survive_round_trip() {
        for value in [0.0f32, 1.0, -1.0, 0.1, 320.0, 1e-20, f32::MAX, -123.456] {
            assert_eq!(float_from_bits(ambiguous_float(value)), value);
            assert_eq!(float_from_bits(f64::from(value).to_bits()), value);
            assert_eq!(float_from_bits(u64::from(value.to_bits())), value);
            let ambiguous = ambiguous_float(value);
            assert_eq!(f64::from_bits(disambiguate_float(ambiguous, true)), f64::from(value));
            let as_double = f64::from_bits(ambiguous);
            assert!((as_double - f64::from(value)).abs() <= f64::from(value.abs()) * 1e-6);
        }
    }

    #[test]
    fn addresses() {
        // Null and small numbers aren't addresses.
        assert_eq!(guest_address(0), 0);
        assert_eq!(guest_address(0xffff), 0xffff);
        assert_eq!(guest_address(0x1000_0000), 0x1_1000_0000);
        assert_eq!(guest_address(0x9000_0000), 0x1_9000_0000);
    }

    #[test]
    fn float_functions() {
        assert!(function_takes_floats("_atan2f"));
        assert!(function_takes_floats("_glUniform1f"));
        assert!(!function_takes_floats("_CGContextSetLineWidth"));
    }

    #[test]
    fn layouts() {
        assert_eq!(layout_of::<MutPtr<u8>>(), Layout::Pointers(1));
        assert_eq!(layout_of::<crate::objc::SEL>(), Layout::Pointers(1));
        assert_eq!(layout_of::<crate::abi::GuestFunction>(), Layout::Pointers(1));
        assert_eq!(layout_of::<crate::objc::objc_super>(), Layout::Pointers(2));
        use crate::frameworks::core_graphics::{CGPoint, CGRect};
        assert_eq!(layout_of::<CGPoint>(), Layout::Floats(2));
        assert_eq!(layout_of::<CGRect>(), Layout::Floats(4));
        assert_eq!(
            layout_of::<crate::frameworks::foundation::NSRange>(),
            Layout::Unsigned(2)
        );
        assert_eq!(layout_of::<u32>(), Layout::Same);
    }
}
