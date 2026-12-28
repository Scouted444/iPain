/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `setjmp.h`.
//!
//! Note that `setjmp` and `longjmp` are defined as macros in the C standard,
//! but it seems like the implementation of these on iPhone OS uses real
//! functions.

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{MutPtr, SafeRead};
use crate::{abi, Environment};

// Below apps are Fuse powered ones, this engine is using setjmp/longjmp for
// a custom "fibers" implementation. It _does not_ jump across host stack
// frames, but we do not have a good way to detect that right now.
// Thus, those are exempted from the check.
// You need to have a good reason to extend this list!
const ALLOWED_FOR_LONGJMP_BYPASS: [&str; 5] = [
    "com.activision.CBNK2",
    "com.ea.fifa10.bv",
    "com.ea.fifa10inc",
    "com.ea.fifa10wc.bv",
    "com.ea.fifa10wc.inc",
];

#[repr(C, packed)]
#[derive(Debug)]
struct JmpBuf {
    r4: u32,
    r5: u32,
    r6: u32,
    fp: u32,
    r8: u32,
    r10: u32,
    r11: u32,
    sp: u32,
    lr: u32,
}

unsafe impl SafeRead for JmpBuf {}

fn setjmp(env: &mut Environment, jmp_buf: MutPtr<JmpBuf>) -> i32 {
    if crate::abi64::is_64bit() {
        // x19 to x30, sp, and the lower halves of v8 to v15
        let buf: MutPtr<u64> = jmp_buf.cast();
        let regs = *env.cpu.regs();
        let (x, v) = (*env.cpu.x(), *env.cpu.v());
        for i in 0..10 {
            env.mem.write(buf + i, x[19 + i as usize]);
        }
        env.mem.write(buf + 10, regs[abi::FRAME_POINTER].into());
        env.mem.write(buf + 11, regs[crate::cpu::Cpu::LR].into());
        env.mem.write(buf + 12, regs[crate::cpu::Cpu::SP].into());
        for i in 0..8 {
            env.mem.write(buf + 13 + i, v[(8 + i as usize) * 2]);
        }
        return 0;
    }
    let regs = env.cpu.regs();
    let lr = regs[crate::cpu::Cpu::LR];
    log_dbg!("setjmp() at {:#x}", lr);
    let buf = JmpBuf {
        r4: regs[4],
        r5: regs[5],
        r6: regs[6],
        fp: regs[abi::FRAME_POINTER],
        r8: regs[8],
        r10: regs[10],
        r11: regs[11],
        sp: regs[crate::cpu::Cpu::SP],
        lr: regs[crate::cpu::Cpu::LR],
    };
    env.mem.write(jmp_buf, buf);
    0 // no longjmp() was performed
}

fn longjmp(env: &mut Environment, jmp_buf: MutPtr<JmpBuf>, status: u32) {
    if crate::abi64::is_64bit() {
        let buf: MutPtr<u64> = jmp_buf.cast();
        let saved: Vec<u64> = (0..21).map(|i| env.mem.read(buf + i)).collect();
        let current = env.stack_for_longjmp(
            env.cpu.regs()[crate::cpu::Cpu::LR],
            env.cpu.regs()[abi::FRAME_POINTER],
        );
        let other = env.stack_for_longjmp(saved[11] as u32, saved[10] as u32);
        if current.last() != other.last() {
            panic!("longjmp across host stack frames, current {current:?}, other {other:?}");
        }
        env.cpu.x_mut()[0] = status.max(1).into();
        env.cpu.x_mut()[19..29].copy_from_slice(&saved[..10]);
        for i in 0..8 {
            env.cpu.v_mut()[(8 + i) * 2] = saved[13 + i];
        }
        let regs = env.cpu.regs_mut();
        regs[abi::FRAME_POINTER] = saved[10] as u32;
        regs[crate::cpu::Cpu::LR] = saved[11] as u32;
        regs[crate::cpu::Cpu::SP] = saved[12] as u32;
        env.cpu
            .branch(GuestFunction::from_addr_with_thumb_bit(saved[11] as u32));
        return;
    }
    let lr = env.cpu.regs()[crate::cpu::Cpu::LR];
    let fp = env.cpu.regs()[abi::FRAME_POINTER];

    let buf = env.mem.read(jmp_buf);
    let cur_stack = env.stack_for_longjmp(lr, fp);
    let other_stack = env.stack_for_longjmp(buf.lr, buf.fp);
    if cur_stack.last() != other_stack.last()
        && !ALLOWED_FOR_LONGJMP_BYPASS.contains(&env.bundle.bundle_identifier())
    {
        panic!("longjmp across host stack frames, current {cur_stack:?}, other {other_stack:?}");
    }
    let regs = env.cpu.regs_mut();
    regs[0] = status;
    regs[4] = buf.r4;
    regs[5] = buf.r5;
    regs[6] = buf.r6;
    regs[abi::FRAME_POINTER] = buf.fp;
    regs[8] = buf.r8;
    regs[10] = buf.r10;
    regs[11] = buf.r11;
    regs[crate::cpu::Cpu::SP] = buf.sp;
    regs[crate::cpu::Cpu::LR] = buf.lr;
    env.cpu
        .branch(GuestFunction::from_addr_with_thumb_bit(buf.lr));
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(setjmp(_)), export_c_func!(longjmp(_, _))];
