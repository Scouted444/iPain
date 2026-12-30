/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Native versions of slow functions inside of apps.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Many games contain the same libraries, and spend a lot of time in a few of
//! their functions. For example, a game made with Unity unpacks all its short
//! sounds when it starts. [install] finds such functions by a hash of their
//! code and puts a system call at their start, which ends up here.
//!
//! The results have to be exactly the same. If something is unusual, like an
//! address that doesn't exist, the original function runs instead. So nothing
//! here is allowed to change anything important before it's sure to succeed.
//!
//! The functions for Ogg Vorbis follow libvorbis and Tremor's decoder, see
//! `licenses.rs`.

use crate::mem::{ConstPtr, Mem, MutPtr};

/// System calls from here on belong to this module. Apps only use 0x80.
pub const FIRST_SVC: u32 = 0xf000;

type Function = fn(&Memory, &mut Call) -> Option<()>;

/// What to do with a function that has been recognized
enum Action {
    /// Use a native version. The numbers are the indices of `adrp` instructions
    /// that belong to addresses it needs to know.
    Replace(Function, &'static [usize]),
    /// Change one instruction: its index and the new one
    Patch(usize, u32),
}

struct Known {
    name: &'static str,
    /// In instructions
    size: usize,
    hash: u64,
    action: Action,
}

const KNOWN: &[Known] = &[
    // FMOD's Vorbis decoder, as used by Unity
    Known {
        name: "mdct_backward",
        size: 0xb04 / 4,
        hash: 0x0c3e_c44a_fcc3_353e,
        action: Action::Replace(mdct_backward, &[20, 22, 24, 27]),
    },
    Known {
        name: "vorbis_synthesis_pcmout",
        size: 0x5a8 / 4,
        hash: 0x1066_dd63_2f3d_4c91,
        action: Action::Replace(pcm_out, &[30, 33]),
    },
    Known {
        name: "decode_packed_entry_number",
        size: 0x188 / 4,
        hash: 0x895e_e0d7_aaa3_cba0,
        action: Action::Replace(decode_entry, &[]),
    },
    Known {
        name: "decode_map",
        size: 0x1b8 / 4,
        hash: 0xbe1c_e423_63dd_62d7,
        action: Action::Replace(decode_map, &[]),
    },
    Known {
        name: "vorbis_book_decodev_add",
        size: 0x174 / 4,
        hash: 0x8e24_5784_b7f8_eb9c,
        action: Action::Replace(decode_add, &[]),
    },
    Known {
        name: "floor1_inverse2",
        size: 0x1e8 / 4,
        hash: 0xc309_fe57_9e01_c235,
        action: Action::Replace(floor1_inverse, &[15]),
    },
    // Unity
    Known {
        name: "LZ4_decompress_safe",
        size: 0x9dc / 4,
        hash: 0x33e1_d48c_bf46_4305,
        action: Action::Replace(lz4_decompress, &[]),
    },
    // It checks again and again whether another thread is done. All threads of
    // the app take turns on one thread here, so that's only a waste of time. Now
    // it waits properly right away: `mov w22, #0`
    Known {
        name: "wait for the render thread",
        size: 0x1d8 / 4,
        hash: 0x2e4c_cba4_2a43_7ce9,
        action: Action::Patch(19, 0x5280_0016),
    },
];

/// The part of a [Known] function that is different in each app
struct Installed {
    function: Function,
    addresses: Vec<u32>,
    /// Something to jump to for running the original
    original: u32,
}
#[derive(Default)]
pub struct NativeCode {
    installed: Vec<Installed>,
}

/// The guest's memory while the CPU emulation runs
pub struct Memory {
    base: *mut u8,
    null_size: u32,
}
impl Memory {
    /// Get the host's address for `count` elements.
    #[inline(always)]
    fn pointer<T>(&self, address: u64, count: usize) -> Option<*mut T> {
        let low = address as u32;
        let size = (count as u64).checked_mul(size_of::<T>() as u64)?;
        // See [crate::fast_calls::Context].
        if address >> 32 != 1
            || low < self.null_size
            || size > 1 << 32
            || u64::from(low) + size > 1 << 32
            || !low.is_multiple_of(align_of::<T>() as u32)
        {
            return None;
        }
        Some(unsafe { self.base.add(low as usize).cast() })
    }
    #[inline(always)]
    fn read<T: Copy>(&self, address: u64) -> Option<T> {
        Some(unsafe { self.pointer::<T>(address, 1)?.read() })
    }
}

/// The registers of a call
#[repr(C)]
pub struct Call {
    x: [u64; 8],
    addresses: [u64; 4],
}

/// A hash of a function's code that ignores the parts that depend on where the
/// function and everything it uses are.
fn hash(code: &[u32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    // Registers that contain the address of a page
    let mut pages = 0u32;
    for &instruction in code {
        let (to, from) = (instruction & 31, instruction >> 5 & 31);
        let is_adrp = instruction & 0x9f00_0000 == 0x9000_0000;
        let instruction = if is_adrp {
            pages |= 1 << to;
            instruction & 0x9f00_001f
        } else if instruction & 0x7c00_0000 == 0x1400_0000 {
            // b, bl
            instruction & 0xfc00_0000
        } else {
            let uses_page = pages & 1 << from != 0;
            let is_add = instruction & 0xff80_0000 == 0x9100_0000;
            let is_load = instruction & 0x3f00_0000 == 0x3900_0000;
            if uses_page && (is_add || is_load) {
                instruction & 0xffc0_03ff
            } else {
                instruction
            }
        };
        hash = (hash ^ u64::from(instruction)).wrapping_mul(0x100_0000_01b3);
        hash ^= hash >> 32;
    }
    hash
}

/// The address an `adrp` and the `add` that follows it produce
fn address_of(code: &[u32], function: u32, index: usize) -> Option<u32> {
    let adrp = *code.get(index)?;
    if adrp & 0x9f00_0000 != 0x9000_0000 {
        return None;
    }
    let register = adrp & 31;
    let pages = ((adrp >> 5 & 0x7_ffff) << 2 | adrp >> 29 & 3) << 11;
    // The sign doesn't matter, addresses only have 32 bits here.
    let pages = ((pages as i32) >> 11) as u32;
    let page = ((function + index as u32 * 4) & !0xfff).wrapping_add(pages << 12);
    let add = *code[index + 1..]
        .iter()
        .take(8)
        .find(|&&add| add & 0xffc0_0000 == 0x9100_0000 && add >> 5 & 31 == register)?;
    Some(page.wrapping_add(add >> 10 & 0xfff))
}

/// Look for functions in a library that has just been loaded. `starts` has the
/// addresses of all its functions.
pub fn install(native_code: &mut NativeCode, mem: &mut Mem, starts: &[u32]) {
    let mut found = Vec::new();
    for pair in starts.windows(2) {
        let (start, size) = (pair[0], (pair[1].wrapping_sub(pair[0]) / 4) as usize);
        if !KNOWN.iter().any(|known| known.size == size) {
            continue;
        }
        let code: Vec<u32> = (0..size as u32)
            .map(|i| mem.read(ConstPtr::<u32>::from_bits(start + i * 4)))
            .collect();
        let hash = hash(&code);
        let Some(known) = KNOWN
            .iter()
            .find(|known| known.size == size && known.hash == hash)
        else {
            continue;
        };
        match known.action {
            Action::Patch(index, instruction) => {
                mem.write(MutPtr::from_bits(start + index as u32 * 4), instruction);
            }
            Action::Replace(function, addresses) => {
                let Some(addresses) = addresses
                    .iter()
                    .map(|&index| address_of(&code, start, index))
                    .collect()
                else {
                    continue;
                };
                // The first instruction, `ldr x16, <address>; br x16`
                let original = mem.alloc(24).cast::<u32>();
                let rest = 1 << 32 | u64::from(start + 4);
                let words = [
                    code[0],
                    0x5800_0050,
                    0xd61f_0200,
                    rest as u32,
                    (rest >> 32) as u32,
                ];
                for (i, word) in words.into_iter().enumerate() {
                    mem.write(original + i as u32, word);
                }
                let svc = FIRST_SVC + native_code.installed.len() as u32;
                mem.write(MutPtr::from_bits(start), 0xd400_0001 | svc << 5);
                native_code.installed.push(Installed {
                    function,
                    addresses,
                    original: original.to_bits(),
                });
            }
        }
        found.push(known.name);
    }
    if !found.is_empty() {
        log_dbg!("Using native versions of {:?}", found);
    }
}

impl NativeCode {
    /// Call the native version of a function. Returns 0 if that's not possible,
    /// or the address where the original can be called instead.
    pub fn call(&self, memory: &Memory, svc: u32, x: &mut [u64; 8]) -> u64 {
        let Some(installed) = svc
            .checked_sub(FIRST_SVC)
            .and_then(|index| self.installed.get(index as usize))
        else {
            return NOT_FOUND;
        };
        let mut call = Call {
            x: *x,
            addresses: [0; 4],
        };
        for (to, from) in call.addresses.iter_mut().zip(&installed.addresses) {
            *to = 1 << 32 | u64::from(*from);
        }
        match (installed.function)(memory, &mut call) {
            Some(()) => {
                *x = call.x;
                0
            }
            None => 1 << 32 | u64::from(installed.original),
        }
    }
}
/// There's no function for a system call.
pub const NOT_FOUND: u64 = 1;

impl Memory {
    pub fn new(base: *mut u8, null_size: u32) -> Memory {
        Memory { base, null_size }
    }
}

/// `void mdct_backward(int is_long, float *buffer)`
///
/// The inverse of the modified discrete cosine transform, for blocks of 256 or
/// 2048 samples
fn mdct_backward(memory: &Memory, call: &mut Call) -> Option<()> {
    let is_long = call.x[0] as u32 != 0;
    let [short_trig, long_trig, short_order, long_order] = call.addresses;
    let buffer = call.x[1];
    if is_long {
        mdct::<2048, 1024>(memory, buffer, long_trig, long_order)
    } else {
        mdct::<256, 128>(memory, buffer, short_trig, short_order)
    }
}
fn mdct<const N: usize, const HALF: usize>(
    memory: &Memory,
    buffer: u64,
    trig: u64,
    order: u64,
) -> Option<()> {
    let quarter = N / 4;
    let trig = unsafe {
        std::slice::from_raw_parts(memory.pointer::<f32>(trig, N + HALF / 2)?, N + HALF / 2)
    };
    let order =
        unsafe { std::slice::from_raw_parts(memory.pointer::<i32>(order, quarter)?, quarter) };
    let buffer = unsafe { &mut *memory.pointer::<f32>(buffer, HALF)?.cast::<[f32; HALF]>() };
    if order
        .iter()
        .any(|&index| index < 0 || index as usize + 1 >= HALF)
    {
        return None;
    }
    let mut a = [0f32; HALF];
    let mut b = [0f32; HALF];

    // Rotate and step
    for i in 0..HALF / 8 {
        let input: &[f32; 8] = buffer[HALF - 8 - i * 8..][..8].try_into().unwrap();
        let t: &[f32; 4] = trig[quarter + i * 4..][..4].try_into().unwrap();
        let output: &mut [f32; 4] = (&mut a[quarter - 4 - i * 4..][..4]).try_into().unwrap();
        output[0] = -input[3] * t[3] - input[1] * t[2];
        output[1] = input[1] * t[3] - input[3] * t[2];
        output[2] = -input[7] * t[1] - input[5] * t[0];
        output[3] = input[5] * t[1] - input[7] * t[0];

        let t: &[f32; 4] = trig[quarter - 4 - i * 4..][..4].try_into().unwrap();
        let output: &mut [f32; 4] = (&mut a[quarter + i * 4..][..4]).try_into().unwrap();
        output[0] = input[4] * t[3] + input[6] * t[2];
        output[1] = input[4] * t[2] - input[6] * t[3];
        output[2] = input[0] * t[1] + input[2] * t[0];
        output[3] = input[0] * t[0] - input[2] * t[1];
    }

    // Butterflies
    let mut points = HALF;
    let mut step = 4;
    while points > 32 {
        for part in a.chunks_exact_mut(points) {
            let (low, high) = part.split_at_mut(points / 2);
            let pairs = low.chunks_exact_mut(2).rev();
            for (i, (low, high)) in pairs.zip(high.chunks_exact_mut(2).rev()).enumerate() {
                let t = &trig[i * step..][..2];
                let (r0, r1) = (high[0] - low[0], high[1] - low[1]);
                high[0] += low[0];
                high[1] += low[1];
                low[0] = r1 * t[1] + r0 * t[0];
                low[1] = r1 * t[0] - r0 * t[1];
            }
        }
        points /= 2;
        step *= 2;
    }
    for part in a.chunks_exact_mut(32) {
        butterfly_32(part.try_into().unwrap());
    }

    // Change the order
    let (start, end) = b.split_at_mut(HALF / 2);
    let outputs = start.chunks_exact_mut(4).zip(end.chunks_exact_mut(4).rev());
    for (i, (start, end)) in outputs.enumerate() {
        let t = &trig[N + i * 4..][..4];
        let order = &order[i * 4..][..4];
        for k in 0..2 {
            let x = order[k * 2] as usize;
            let y = order[k * 2 + 1] as usize;
            let (x, y) = ([a[x], a[x + 1]], [a[y], a[y + 1]]);
            let (t0, t1) = (t[k * 2], t[k * 2 + 1]);
            let (r0, r1) = (x[1] - y[1], x[0] + y[0]);
            let (r2, r3) = (r1 * t0 + r0 * t1, r1 * t1 - r0 * t0);
            let (r0, r1) = ((x[1] + y[1]) * 0.5, (x[0] - y[0]) * 0.5);
            start[k * 2] = r0 + r2;
            end[2 - k * 2] = r0 - r2;
            start[k * 2 + 1] = r1 + r3;
            end[3 - k * 2] = r3 - r1;
        }
    }

    // Rotate again
    let (start, end) = buffer.split_at_mut(quarter);
    let outputs = start.iter_mut().rev().zip(end);
    let inputs = b.chunks_exact(2).zip(trig[HALF..].chunks_exact(2));
    for ((start, end), (b, t)) in outputs.zip(inputs) {
        *start = b[0] * t[1] - b[1] * t[0];
        *end = -(b[0] * t[0] + b[1] * t[1]);
    }
    Some(())
}
const COS_1_8: f32 = f32::from_bits(0x3f6c_835e);
const COS_2_8: f32 = f32::from_bits(0x3f35_04f3);
const COS_3_8: f32 = f32::from_bits(0x3ec3_ef15);
#[inline(always)]
fn butterfly_32(x: &mut [f32; 32]) {
    // The differences have to be the right way around because of the sign of 0.
    let mut step = |low: usize, f: fn([f32; 2], [f32; 2]) -> [f32; 2]| {
        let high = low + 16;
        let (l, h) = ([x[low], x[low + 1]], [x[high], x[high + 1]]);
        x[high] = h[0] + l[0];
        x[high + 1] = h[1] + l[1];
        [x[low], x[low + 1]] = f(l, h);
    };
    step(14, |l, h| [h[0] - l[0], h[1] - l[1]]);
    step(12, |l, h| {
        let (r0, r1) = (h[0] - l[0], h[1] - l[1]);
        [r0 * COS_1_8 - r1 * COS_3_8, r0 * COS_3_8 + r1 * COS_1_8]
    });
    step(10, |l, h| {
        let (r0, r1) = (h[0] - l[0], h[1] - l[1]);
        [(r0 - r1) * COS_2_8, (r0 + r1) * COS_2_8]
    });
    step(8, |l, h| {
        let (r0, r1) = (h[0] - l[0], h[1] - l[1]);
        [r0 * COS_3_8 - r1 * COS_1_8, r1 * COS_3_8 + r0 * COS_1_8]
    });
    step(6, |l, h| [l[1] - h[1], h[0] - l[0]]);
    step(4, |l, h| {
        let (r0, r1) = (l[0] - h[0], l[1] - h[1]);
        [r1 * COS_1_8 + r0 * COS_3_8, r1 * COS_3_8 - r0 * COS_1_8]
    });
    step(2, |l, h| {
        let (r0, r1) = (l[0] - h[0], l[1] - h[1]);
        [(r1 + r0) * COS_2_8, (r1 - r0) * COS_2_8]
    });
    step(0, |l, h| {
        let (r0, r1) = (l[0] - h[0], l[1] - h[1]);
        [r1 * COS_3_8 + r0 * COS_1_8, r1 * COS_1_8 - r0 * COS_3_8]
    });
    let (low, high) = x.split_at_mut(16);
    butterfly_16(low.try_into().unwrap());
    butterfly_16(high.try_into().unwrap());
}
#[inline(always)]
fn butterfly_16(x: &mut [f32; 16]) {
    let (r0, r1) = (x[1] - x[9], x[0] - x[8]);
    x[8] += x[0];
    x[9] += x[1];
    x[0] = (r0 + r1) * COS_2_8;
    x[1] = (r0 - r1) * COS_2_8;
    let (r0, r1) = (x[3] - x[11], x[10] - x[2]);
    x[10] += x[2];
    x[11] += x[3];
    x[2] = r0;
    x[3] = r1;
    let (r0, r1) = (x[12] - x[4], x[13] - x[5]);
    x[12] += x[4];
    x[13] += x[5];
    x[4] = (r0 - r1) * COS_2_8;
    x[5] = (r0 + r1) * COS_2_8;
    let (r0, r1) = (x[14] - x[6], x[15] - x[7]);
    x[14] += x[6];
    x[15] += x[7];
    x[6] = r0;
    x[7] = r1;
    for x in x.chunks_exact_mut(8) {
        let (r0, r1) = (x[6] + x[2], x[6] - x[2]);
        let (r2, r3) = (x[4] + x[0], x[4] - x[0]);
        x[6] = r0 + r2;
        x[4] = r0 - r2;
        let (r0, r2) = (x[5] - x[1], x[7] - x[3]);
        x[0] = r1 + r0;
        x[2] = r1 - r0;
        let (r0, r1) = (x[5] + x[1], x[7] + x[3]);
        x[3] = r2 + r3;
        x[1] = r2 - r3;
        x[7] = r1 + r0;
        x[5] = r1 - r0;
    }
}

/// `int vorbis_synthesis_pcmout(vorbis_dsp_state *v, ogg_int16_t *pcm, int samples)`
///
/// Overlaps two blocks and converts the result to 16-bit samples. The first and
/// the last part of a block come from half of the previous one.
fn pcm_out(memory: &Memory, call: &mut Call) -> Option<()> {
    let [state, pcm, samples, ..] = call.x;
    let start = memory.read::<i32>(state + 0x18)?;
    let end = memory.read::<i32>(state + 0x1c)?;
    if start < 0 || end <= start {
        call.x[0] = 0;
        return Some(());
    }
    if pcm as u32 == 0 {
        call.x[0] = (end - start) as u64;
        return Some(());
    }
    let samples = (end - start).min(samples as i32);
    if samples < 0 {
        return None;
    }
    let info = memory.read::<u64>(state)?;
    let channels = memory.read::<i32>(info + 4)?;
    call.x[0] = samples as u64;
    if channels < 1 || samples == 0 {
        return Some(());
    }
    let channels = channels as usize;
    let setup = memory.read::<u64>(info + 0x30)?;
    let short_size = memory.read::<i64>(setup)?;
    let long_size = memory.read::<i64>(setup + 8)?;
    if short_size != 256 || long_size != 2048 {
        return None;
    }
    const SHORT: i32 = 256;
    const LONG: i32 = 2048;
    let was_long = memory.read::<u64>(state + 0x28)? != 0;
    let is_long = memory.read::<u64>(state + 0x30)? != 0;
    let long_window = memory.pointer::<f32>(call.addresses[0], LONG as usize / 2)?;
    let short_window = memory.pointer::<f32>(call.addresses[1], SHORT as usize / 2)?;
    let work = memory.read::<u64>(state + 8)?;
    let previous = memory.read::<u64>(state + 0x10)?;
    let output = memory.pointer::<i16>(pcm, samples as usize * channels)?;
    let end = start + samples;

    // The two blocks overlap by half the size of the smaller one. Before that,
    // there can be samples from only the previous one, and after it samples from
    // only the current one.
    let (window, size) = if was_long && is_long {
        (long_window, LONG / 2)
    } else {
        (short_window, SHORT / 2)
    };
    let quarter = |is_long| if is_long { LONG / 4 } else { SHORT / 4 };
    let middle = quarter(was_long);
    let total = middle + quarter(is_long);
    let overlap = middle - size / 2;
    if end > total {
        return None;
    }
    let work_at = |channel: usize| -> Option<*const f32> {
        let address = memory.read(work + channel as u64 * 8)?;
        Some(memory.pointer::<f32>(address, quarter(is_long) as usize)?)
    };
    let previous_at = |channel: usize| -> Option<*const f32> {
        let address = memory.read(previous + channel as u64 * 8)?;
        Some(memory.pointer::<f32>(address, middle as usize)?)
    };
    // Check everything before changing anything.
    for channel in 0..channels {
        work_at(channel)?;
        previous_at(channel)?;
    }
    for channel in 0..channels {
        let (work, previous) = (work_at(channel)?, previous_at(channel)?);
        // SAFETY: These indices are within the sizes that have been checked:
        // each half of a block is stored once and mirrored when it's read.
        let previous = |i: i32| unsafe { *previous.offset(i as isize) };
        let work = |i: i32| unsafe { *work.offset(i as isize) };
        let window = |i: i32| unsafe { *window.offset(i as isize) };
        let write = |i: i32, value: f32| {
            let value = if value < -1.0 {
                -1.0
            } else if value < 1.0 {
                value
            } else {
                1.0
            };
            let index = (i - start) as usize * channels + channel;
            unsafe { output.add(index).write((value * 32767.0) as i32 as i16) };
        };
        for i in start..end.min(overlap) {
            write(i, previous(middle - 1 - i));
        }
        let first = quarter(is_long) - size / 2;
        for i in start.max(overlap)..end.min(middle) {
            let k = i - overlap;
            let falling = window(size - 1 - k) * previous(middle - 1 - i);
            write(i, falling + work(first + k) * window(k));
        }
        for i in start.max(middle)..end.min(overlap + size) {
            let k = i - overlap;
            let falling = window(size - 1 - k) * previous(i - middle);
            write(i, falling - work(first + size - 1 - k) * window(k));
        }
        for i in start.max(overlap + size)..end {
            write(i, -work(total - 1 - i));
        }
    }
    Some(())
}

/// `oggpack_buffer`: a stream of bits
struct Bits {
    /// Bits of the first byte that have already been used
    used: i32,
    data: u64,
    bytes_left: i64,
}
impl Bits {
    fn read(memory: &Memory, address: u64) -> Option<Bits> {
        Some(Bits {
            used: memory.read(address)?,
            data: memory.read(address + 8)?,
            bytes_left: memory.read(address + 16)?,
        })
    }
    fn write(&self, memory: &Memory, address: u64) -> Option<()> {
        let used = memory.pointer::<i32>(address, 1)?;
        let rest = memory.pointer::<u64>(address + 8, 2)?;
        unsafe {
            used.write(self.used);
            rest.write(self.data);
            rest.add(1).write(self.bytes_left as u64);
        }
        Some(())
    }
    /// `oggpack_look`, for up to 32 bits. The inner result is [None] at the end
    /// of the data.
    #[inline(always)]
    fn look(&self, memory: &Memory, bits: i32) -> Option<Option<u32>> {
        let end = self.used + bits;
        if !(0..=7).contains(&self.used) || !(0..=32).contains(&bits) {
            return None;
        }
        let value = if self.bytes_left >= 8 {
            memory.pointer::<u8>(self.data, 8)?;
            let low = self.data as u32 as usize;
            unsafe { u64::from_le(memory.base.add(low).cast::<u64>().read_unaligned()) }
        } else {
            let needed = i64::from(end + 7) / 8;
            if self.bytes_left < needed || self.bytes_left < 0 {
                return Some(None);
            }
            let bytes = memory.pointer::<u8>(self.data, needed as usize)?;
            (0..needed as usize).fold(0, |value, i| {
                value | u64::from(unsafe { bytes.add(i).read() }) << (i * 8)
            })
        };
        let value = (value >> self.used & ((1 << bits) - 1)) as u32;
        // The original mistakes negative numbers for an error.
        Some((value >> 31 == 0).then_some(value))
    }
    /// `oggpack_adv`
    #[inline(always)]
    fn advance(&mut self, bits: i32) {
        let end = self.used + bits;
        self.used = end & 7;
        let bytes = i64::from(end >> 3);
        self.data = self.data.wrapping_add(bytes as u64);
        self.bytes_left -= bytes;
        if self.bytes_left <= 0 && i64::from(self.used) > self.bytes_left * 8 {
            self.bytes_left = -1;
        }
    }
}

/// `codebook`
struct Book {
    min: f32,
    delta: f32,
    code_list: u64,
    code_lengths: u64,
    first_table: u64,
    values: u64,
    used_entries: i32,
    dimensions: i32,
    max_length: i32,
    value_bits: u32,
    has_short_codes: bool,
    has_byte_values: bool,
    first_table_bits: i32,
}
impl Book {
    fn read(memory: &Memory, address: u64) -> Option<Book> {
        let byte = |offset: u64| memory.read::<i8>(address + offset);
        Some(Book {
            min: memory.read(address)?,
            delta: memory.read(address + 4)?,
            code_list: memory.read(address + 8)?,
            code_lengths: memory.read(address + 0x10)?,
            first_table: memory.read(address + 0x18)?,
            values: memory.read(address + 0x20)?,
            used_entries: memory.read::<i16>(address + 0x32)?.into(),
            dimensions: byte(0x34)?.into(),
            max_length: byte(0x35)?.into(),
            value_bits: byte(0x37)? as u8 as u32,
            has_short_codes: byte(0x38)? == 2,
            has_byte_values: byte(0x39)? == 1,
            first_table_bits: byte(0x3a)?.into(),
        })
    }
    /// Decode the number of an entry. The result is -1 if there's none.
    #[inline(always)]
    fn entry(&self, memory: &Memory, bits: &mut Bits) -> Option<i32> {
        let length_of = |entry: i32| {
            let address = self.code_lengths.wrapping_add(entry as i64 as u64);
            memory.read::<i8>(address).map(i32::from)
        };
        let mut low = -1;
        if let Some(index) = bits.look(memory, self.first_table_bits)? {
            let entry = memory.read::<u16>(self.first_table + u64::from(index) * 2)?;
            if entry & 0x8000 == 0 {
                let entry = i32::from(entry) - 1;
                bits.advance(length_of(entry)?);
                return Some(entry);
            }
            low = i32::from(entry & 0x7fff) - 1;
        }
        let mut length = self.max_length;
        let mut value = bits.look(memory, length)?;
        while value.is_none() && length > 1 {
            length -= 1;
            value = bits.look(memory, length)?;
        }
        let Some(value) = value else {
            return Some(-1);
        };
        let code = value.reverse_bits();
        let mut entry = low;
        loop {
            let next = entry + 1;
            if next >= self.used_entries {
                break;
            }
            let is_after = if self.has_short_codes {
                code >> 16 >= memory.read::<u16>(self.code_list + next as u64 * 2)?.into()
            } else {
                code >= memory.read::<u32>(self.code_list + next as u64 * 4)?
            };
            if !is_after {
                break;
            }
            entry = next;
        }
        let entry_length = length_of(entry)?;
        bits.advance(length.min(entry_length));
        Some(if length >= entry_length { entry } else { -1 })
    }
    /// Decode an entry and pass its values on. The result is [false] if there's
    /// none.
    #[inline(always)]
    fn map(
        &self,
        memory: &Memory,
        bits: &mut Bits,
        mut output: impl FnMut(usize, f32),
    ) -> Option<bool> {
        let entry = self.entry(memory, bits)?;
        if bits.bytes_left < 0 || entry == -1 {
            return Some(false);
        }
        let entry = entry as u32 as u64;
        let mut value = if self.has_byte_values {
            u32::from(memory.read::<u8>(self.values + entry)?)
        } else {
            u32::from(memory.read::<u16>(self.values + entry * 2)?)
        };
        let mask = (1u32 << (self.value_bits & 31)).wrapping_sub(1);
        for i in 0..self.dimensions {
            let part = value & mask;
            value >>= self.value_bits & 31;
            output(i as usize, self.min + self.delta * part as f32);
        }
        Some(true)
    }
}

/// `int decode_packed_entry_number(codebook *book, oggpack_buffer *b)`
fn decode_entry(memory: &Memory, call: &mut Call) -> Option<()> {
    let [book, stream, ..] = call.x;
    let mut bits = Bits::read(memory, stream)?;
    let entry = Book::read(memory, book)?.entry(memory, &mut bits)?;
    bits.write(memory, stream)?;
    call.x[0] = entry as i64 as u64;
    Some(())
}

/// `int decode_map(codebook *book, oggpack_buffer *b, float *v)`
fn decode_map(memory: &Memory, call: &mut Call) -> Option<()> {
    let [address, stream, output, ..] = call.x;
    let book = Book::read(memory, address)?;
    let mut bits = Bits::read(memory, stream)?;
    let output = memory.pointer::<f32>(output, book.dimensions.max(0) as usize)?;
    let has_values = book.map(memory, &mut bits, |i, value| unsafe {
        // SAFETY: There's enough space for all dimensions.
        output.add(i).write(value)
    })?;
    bits.write(memory, stream)?;
    call.x[0] = if has_values { 0 } else { u32::MAX.into() };
    Some(())
}

/// `long vorbis_book_decodev_add(codebook *book, float *a, oggpack_buffer *b, int n)`
fn decode_add(memory: &Memory, call: &mut Call) -> Option<()> {
    let [address, output, stream, count, ..] = call.x;
    let book = Book::read(memory, address)?;
    let count = count as i32;
    if book.used_entries < 1 || count < 1 {
        call.x[0] = 0;
        return Some(());
    }
    if book.dimensions < 1 {
        return None;
    }
    let dimensions = book.dimensions as usize;
    let size = (count as usize).next_multiple_of(dimensions);
    let output = memory.pointer::<f32>(output, size)?;
    let mut bits = Bits::read(memory, stream)?;
    // The original can't take over in the middle, so a problem with the
    // addresses is an error here.
    let mut is_ok = true;
    for start in (0..size).step_by(dimensions) {
        // SAFETY: `size` has been checked.
        let result = book.map(memory, &mut bits, |i, value| unsafe {
            *output.add(start + i) += value;
        });
        if result != Some(true) {
            is_ok = false;
            break;
        }
    }
    bits.write(memory, stream)?;
    call.x[0] = if is_ok { 0 } else { u64::MAX };
    Some(())
}

/// `int floor1_inverse2(vorbis_block *vb, vorbis_look_floor1 *look, int *memo, float *out)`
///
/// Multiplies a spectrum with a curve that consists of straight lines.
fn floor1_inverse(memory: &Memory, call: &mut Call) -> Option<()> {
    let [block, look, levels, output, ..] = call.x;
    let info = memory.read::<u64>(memory.read::<u64>(block)? + 0x30)?;
    let is_long = memory.read::<u64>(block + 0x30)?;
    if is_long > 1 {
        return None;
    }
    let size = (memory.read::<i64>(info + is_long * 8)? / 2) as i32;
    let output = memory.pointer::<f32>(output, size.max(0) as usize)?;
    if size < 0 {
        return None;
    }
    let output = unsafe { std::slice::from_raw_parts_mut(output, size as usize) };
    if levels as u32 == 0 {
        output.fill(0.0);
        call.x[0] = 0;
        return Some(());
    }
    let table = memory.pointer::<f32>(call.addresses[0], 256)?;
    let table = unsafe { &*table.cast::<[f32; 256]>() };
    let count = memory.read::<i32>(look + 0x34)?;
    let multiplier = memory.read::<i32>(look + 0x38)?;
    let positions = memory.read::<u64>(look + 0x10)?;
    let order = memory.read::<u64>(look + 0x18)?;
    if !(0..=65).contains(&count) {
        return None;
    }

    let mut points = [(0, 0); 65];
    let mut point_count = 1;
    points[0] = (0, memory.read::<i32>(levels)?.wrapping_mul(multiplier));
    for i in 1..count as u64 {
        let current = memory.read::<i8>(order + i)?;
        if current < 0 {
            return None;
        }
        let level = memory.read::<i32>(levels + current as u64 * 4)?;
        if level as u32 >> 15 != 0 {
            continue;
        }
        let position = memory.read::<u16>(positions + current as u64 * 2)?;
        points[point_count] = (i32::from(position), level.wrapping_mul(multiplier));
        point_count += 1;
    }
    let points = &points[..point_count];
    if points.iter().any(|(_, level)| !(0..256).contains(level))
        || points.windows(2).any(|pair| pair[0].0 >= pair[1].0)
    {
        return None;
    }

    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let (width, height) = (x1 - x0, y1 - y0);
        let base = height / width;
        let direction = if height < 0 { -1 } else { 1 };
        let rest = height.abs() - (width * base).abs();
        let (mut y, mut error) = (y0, 0);
        for value in &mut output[x0.min(size) as usize..x1.min(size) as usize] {
            *value *= table[(y & 255) as usize];
            error += rest;
            y += base;
            if error >= width {
                error -= width;
                y += direction;
            }
        }
    }
    let &(x, y) = points.last()?;
    for value in &mut output[x.min(size) as usize..] {
        *value *= table[y as usize];
    }
    call.x[0] = 1;
    Some(())
}

/// `int LZ4_decompress_safe(const char *src, char *dst, int srcSize, int dstCapacity)`
///
/// If the data is damaged, the original finds out what exactly to return.
fn lz4_decompress(memory: &Memory, call: &mut Call) -> Option<()> {
    let [input, output, input_size, output_size, ..] = call.x;
    let (input_size, output_size) = (input_size as i32, output_size as i32);
    if input_size <= 0 || output_size <= 0 {
        return None;
    }
    let (input_size, output_size) = (input_size as usize, output_size as usize);
    let input = memory.pointer::<u8>(input, input_size)?;
    let output = memory.pointer::<u8>(output, output_size)?;
    if (input as usize) < output as usize + output_size
        && (output as usize) < input as usize + input_size
    {
        return None;
    }
    // SAFETY: They don't overlap.
    let (input, output) = unsafe {
        (
            std::slice::from_raw_parts(input, input_size),
            std::slice::from_raw_parts_mut(output, output_size),
        )
    };
    call.x[0] = lz4_block(input, output)? as u64;
    Some(())
}
fn lz4_block(input: &[u8], output: &mut [u8]) -> Option<usize> {
    let (mut from, mut to) = (0, 0);
    let long_length = |from: &mut usize| {
        let mut length = 15;
        loop {
            let byte = *input.get(*from)?;
            *from += 1;
            length += usize::from(byte);
            if byte != 255 {
                return Some(length);
            }
        }
    };
    loop {
        let token = usize::from(*input.get(from)?);
        from += 1;
        let mut length = token >> 4;
        if length == 15 {
            length = long_length(&mut from)?;
        }
        if length <= 16 && from + 16 <= input.len() && to + 16 <= output.len() {
            // A constant size is a lot faster.
            output[to..to + 16].copy_from_slice(&input[from..from + 16]);
        } else {
            let source = input.get(from..from.checked_add(length)?)?;
            output
                .get_mut(to..to.checked_add(length)?)?
                .copy_from_slice(source);
        }
        from += length;
        to += length;
        if from == input.len() {
            return Some(to);
        }

        let offset = usize::from(u16::from_le_bytes(
            input.get(from..from + 2)?.try_into().unwrap(),
        ));
        from += 2;
        let mut length = token & 15;
        if length == 15 {
            length = long_length(&mut from)?;
        }
        length += 4;
        if offset == 0 || offset > to || length > output.len() - to {
            return None;
        }
        let source = to - offset;
        if offset >= 16 && to + length + 16 <= output.len() {
            let mut done = 0;
            while done < length {
                let part: [u8; 16] = output[source + done..][..16].try_into().unwrap();
                output[to + done..][..16].copy_from_slice(&part);
                done += 16;
            }
        } else if offset >= length {
            output.copy_within(source..source + length, to);
        } else {
            // The data repeats itself.
            for i in 0..length {
                output[to + i] = output[source + i];
            }
        }
        to += length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lz4() {
        let mut output = [0; 40];
        // "abcd", then 12 more bytes from 4 bytes ago, then "end"
        let input = b"\x48abcd\x04\x00\x30end";
        assert_eq!(lz4_block(input, &mut output), Some(19));
        assert_eq!(&output[..19], b"abcdabcdabcdabcdend");
        // Too much for the output, an offset before its start, and a cut off
        // input
        assert_eq!(lz4_block(input, &mut [0; 18]), None);
        assert_eq!(lz4_block(b"\x40abcd\x05\x00\x10e", &mut output), None);
        assert_eq!(lz4_block(&input[..8], &mut output), None);
    }

    #[test]
    fn hash_ignores_addresses() {
        // adrp x8, <page>; add x8, x8, #<offset>; bl <function>; ret
        let one = [0x9000_0008, 0x9100_4108, 0x9400_0001, 0xd65f_03c0];
        let other = [0xb012_3448, 0x9103_f108, 0x9700_1234, 0xd65f_03c0];
        assert_eq!(hash(&one), hash(&other));
        // A different register
        assert_ne!(hash(&one), hash(&[one[0] + 1, one[1], one[2], one[3]]));
    }

    #[test]
    fn addresses() {
        // adrp x8, #0x3000; nop; add x8, x8, #0x10
        let code = [0xd000_0008, 0xd503_201f, 0x9100_4108];
        assert_eq!(address_of(&code, 0x1004, 0), Some(0x3010));
        assert_eq!(address_of(&code, 0x1004, 1), None);
    }
}
