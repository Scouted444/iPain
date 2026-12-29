/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Host side of the support library.
//!
//! A lot of what 64-bit apps need from UIKit is written in Objective-C, and
//! runs inside of the emulator, just like Apple's version. See the
//! `ios_support` directory for the source code. This module loads it, calls
//! into it at the right times, and provides the functions it needs.

use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::mem::{ConstPtr, GuestUSize, MutPtr, SafeRead};
use crate::objc::{id, msg, nil, Class};
use crate::Environment;
use cassowary::strength::REQUIRED;
use cassowary::{AddConstraintError, Constraint, Expression, RelationalOperator, Solver, Term};
use cassowary::Variable;

/// Compiled from the source code in the `ios_support` directory.
pub const LIBRARY: &[u8] = include_bytes!("../../ios_support/libipain.dylib");

/// Get a class from the support library, if that's loaded.
fn support_class(env: &mut Environment, name: &str) -> Option<Class> {
    if !crate::abi64::is_64bit() {
        return None;
    }
    Some(env.objc.get_known_class(name, &mut env.mem))
}

/// Make sure a selector that only the support library uses is known.
fn register(env: &mut Environment, selector: &str) {
    env.objc
        .register_host_selector(selector.to_string(), &mut env.mem);
}

/// Called when an app has finished launching.
pub fn connect_scenes(env: &mut Environment) {
    if let Some(class) = support_class(env, "UIApplication") {
        register(env, "_ip_connectScenes");
        () = msg![env; class _ip_connectScenes];
    }
}

/// Apply Auto Layout to a view and everything inside of it.
pub fn solve_layout(env: &mut Environment, root: id) {
    if let Some(class) = support_class(env, "_IPLayout") {
        register(env, "solveRoot:");
        () = msg![env; class solveRoot:root];
    }
}

/// Called after `layoutSubviews`.
pub fn did_layout(env: &mut Environment, view: id) {
    if crate::abi64::is_64bit()
        && env
            .objc
            .object_has_method_named(&env.mem, view, "_ip_layoutPlaceholder")
    {
        () = msg![env; view _ip_layoutPlaceholder];
    }
}

/// Let gesture recognizers handle touches. Returns whether the view should not
/// get them.
pub fn handle_gestures(
    env: &mut Environment,
    touches: id,
    phase: i32,
    event: id,
    view: id,
) -> bool {
    if view == nil {
        return false;
    }
    let Some(class) = support_class(env, "UIGestureRecognizer") else {
        return false;
    };
    register(env, "_ip_touches:phase:event:view:");
    let cancelled: bool =
        msg![env; class _ip_touches:touches phase:phase event:event view:view];
    let state = &mut env.framework_state.modern.support.cancelled_views;
    let already_cancelled = state.contains(&view);
    if phase == 3 {
        state.retain(|&other| other != view);
        if cancelled && !already_cancelled {
            () = msg![env; view touchesCancelled:touches withEvent:event];
        }
    } else if cancelled && !already_cancelled {
        state.push(view);
        () = msg![env; view touchesCancelled:touches withEvent:event];
    }
    cancelled || already_cancelled
}

#[derive(Default)]
pub struct State {
    /// Views whose current touches were taken over by a gesture recognizer.
    cancelled_views: Vec<id>,
}

/// See `ios_support/internal.h`.
#[derive(Copy, Clone)]
#[repr(C, packed)]
struct IPTerm {
    var: i32,
    _pad: i32,
    coef: f64,
}
/// See `ios_support/internal.h`.
#[derive(Copy, Clone)]
#[repr(C, packed)]
struct IPConstraint {
    terms: [IPTerm; 6],
    count: i32,
    relation: i32,
    constant: f64,
    priority: f64,
}
unsafe impl SafeRead for IPConstraint {}

fn _ipain_solve(
    env: &mut Environment,
    constraints: ConstPtr<IPConstraint>,
    count: i32,
    values: MutPtr<f64>,
    value_count: i32,
) -> i32 {
    let variables: Vec<Variable> = (0..value_count).map(|_| Variable::new()).collect();
    let mut solver = Solver::new();
    let mut ignored = 0;
    let mut list: Vec<IPConstraint> = (0..count as GuestUSize)
        .map(|i| env.mem.read(constraints + i))
        .collect();
    // If there's a contradiction, it should be the least important constraint
    // that gets ignored.
    list.sort_by(|a, b| { b.priority }.total_cmp(&{ a.priority }));
    for constraint in list {
        let IPConstraint {
            terms,
            count,
            relation,
            constant,
            priority,
        } = constraint;
        let terms = terms[..count as usize]
            .iter()
            .filter(|term| { term.coef } != 0.0)
            .map(|term| Term {
                variable: variables[{ term.var } as usize],
                coefficient: term.coef,
            })
            .collect();
        let operator = match relation {
            0 => RelationalOperator::Equal,
            1.. => RelationalOperator::GreaterOrEqual,
            _ => RelationalOperator::LessOrEqual,
        };
        // UIKit satisfies more important constraints first, whatever that means
        // for less important ones. This comes close to it.
        let strength = if priority >= 1000.0 {
            REQUIRED
        } else {
            10f64.powf(priority.max(0.0) / 1000.0 * 8.5)
        };
        let constraint =
            Constraint::new(Expression::new(terms, constant), operator, strength);
        match solver.add_constraint(constraint) {
            Ok(()) => (),
            Err(AddConstraintError::UnsatisfiableConstraint) => ignored += 1,
            Err(e) => {
                log!("Warning: Auto Layout solver: {:?}", e);
            }
        }
    }
    for (i, &variable) in variables.iter().enumerate() {
        env.mem
            .write(values + i as GuestUSize, solver.get_value(variable));
    }
    ignored
}

/// Called when the app looks for controllers.
fn _ipain_uses_controllers(env: &mut Environment) {
    env.window_mut().app_uses_controllers = true;
}
fn _ipain_set_needs_layout(env: &mut Environment) {
    super::view::set_layout_dirty(env);
}
fn _ipain_priority(env: &mut Environment, view: id, which: i32) -> f32 {
    super::view::layout_priorities(env, view)[which as usize]
}
fn _ipain_set_priority(env: &mut Environment, view: id, which: i32, priority: f32) {
    super::view::layout_priorities(env, view)[which as usize] = priority;
    super::view::set_layout_dirty(env);
}

// === Functions that newer compilers use ===

/// Version of iOS that apps get to see: major and minor.
pub fn ios_version(env: &Environment) -> (u32, u32) {
    let (major, minor) = super::minimum_ios_version_exact(&env.bundle);
    if crate::abi64::is_64bit() {
        (major, minor).max((15, 0))
    } else if major < 5 {
        (2, 0)
    } else {
        (major, minor)
    }
}

/// This is behind `if (@available(...))`. The arguments are a list of platforms
/// and version numbers.
fn _availability_version_check(
    env: &mut Environment,
    count: u32,
    versions: ConstPtr<(u32, u32)>,
) -> bool {
    const PLATFORM_IOS: u32 = 2;
    let versions: ConstPtr<u32> = versions.cast();
    let (major, minor) = ios_version(env);
    crate::fast_calls::IOS_VERSION.store(
        major << 16 | minor << 8,
        std::sync::atomic::Ordering::Relaxed,
    );
    (0..count).any(|i| {
        let platform = env.mem.read(versions + i * 2);
        let version = env.mem.read(versions + i * 2 + 1);
        platform == PLATFORM_IOS && version <= (major << 16 | minor << 8)
    })
}
fn __isPlatformVersionAtLeast(
    env: &mut Environment,
    platform: u32,
    major: u32,
    minor: u32,
    _patch: u32,
) -> i32 {
    (platform == 2 && (major, minor) <= ios_version(env)) as i32
}
fn __isOSVersionAtLeast(env: &mut Environment, major: u32, minor: u32, patch: u32) -> i32 {
    __isPlatformVersionAtLeast(env, 2, major, minor, patch)
}

fn zeroes(env: &mut Environment) -> crate::mem::ConstVoidPtr {
    env.mem.calloc(16).cast_const()
}

/// Newer compilers use shared objects for `@[]` and `@{}`.
fn empty_array(env: &mut Environment) -> crate::mem::ConstVoidPtr {
    let array: id = crate::objc::msg_class![env; NSArray new];
    env.mem.alloc_and_write(array).cast().cast_const()
}
fn empty_dictionary(env: &mut Environment) -> crate::mem::ConstVoidPtr {
    let dictionary: id = crate::objc::msg_class![env; NSDictionary new];
    env.mem.alloc_and_write(dictionary).cast().cast_const()
}

/// The same objects, for code that refers to them directly.
fn empty_array_object(env: &mut Environment) -> crate::mem::ConstVoidPtr {
    let array: id = crate::objc::msg_class![env; NSArray new];
    array.cast().cast_const()
}
fn empty_dictionary_object(env: &mut Environment) -> crate::mem::ConstVoidPtr {
    let dictionary: id = crate::objc::msg_class![env; NSDictionary new];
    dictionary.cast().cast_const()
}

pub const CONSTANTS: ConstantExports = &[
    ("___NSArray0__", HostConstant::Custom(empty_array)),
    ("___NSDictionary0__", HostConstant::Custom(empty_dictionary)),
    ("___NSArray0__struct", HostConstant::Custom(empty_array_object)),
    ("___NSDictionary0__struct", HostConstant::Custom(empty_dictionary_object)),
    ("___stack_chk_guard", HostConstant::Custom(zeroes)),
    // Only ever called while unwinding, which isn't supported.
    ("___objc_personality_v0", HostConstant::Custom(zeroes)),
    ("___gxx_personality_v0", HostConstant::Custom(zeroes)),
];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_ipain_uses_controllers()),
    export_c_func!(_ipain_solve(_, _, _, _)),
    export_c_func!(_ipain_set_needs_layout()),
    export_c_func!(_ipain_priority(_, _)),
    export_c_func!(_ipain_set_priority(_, _, _)),
    export_c_func!(_availability_version_check(_, _)),
    export_c_func!(__isPlatformVersionAtLeast(_, _, _, _)),
    export_c_func!(__isOSVersionAtLeast(_, _, _)),
];
