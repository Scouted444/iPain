/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Game controllers for 64-bit apps. The framework itself is in
//! `ios_support/Controllers.m`. This gives it the state of the keyboard and of
//! real controllers.

use crate::abi::CallFromHost;
use crate::mem::{MutPtr, Ptr};
use crate::Environment;

/// The state of a controller, with everything that's pressed on the keyboard
/// and on real controllers.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct ControllerState {
    /// Left stick (right and up are positive), right stick, triggers
    pub axes: [f32; 6],
    /// A bit for each [Button]
    pub buttons: u32,
    pub is_connected: bool,
}

/// This is in the same order as in `Controllers.m`.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u32)]
pub enum Button {
    A,
    B,
    X,
    Y,
    LeftShoulder,
    RightShoulder,
    LeftStick,
    RightStick,
    Menu,
    Options,
    Home,
    Up,
    Down,
    Left,
    Right,
}

impl Button {
    /// For options. The name is in lower case.
    pub fn from_name(name: &str) -> Option<Button> {
        Some(match name {
            "a" => Button::A,
            "b" => Button::B,
            "x" => Button::X,
            "y" => Button::Y,
            "lb" => Button::LeftShoulder,
            "rb" => Button::RightShoulder,
            "ls" => Button::LeftStick,
            "rs" => Button::RightStick,
            "menu" => Button::Menu,
            "options" => Button::Options,
            "home" => Button::Home,
            "up" => Button::Up,
            "down" => Button::Down,
            "left" => Button::Left,
            "right" => Button::Right,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct State {
    last: ControllerState,
    /// The last state, the way `Controllers.m` wants it
    buffer: Option<MutPtr<u32>>,
}

/// For use by `NSRunLoop`: tell the app about what has changed.
pub fn handle_controllers(env: &mut Environment) {
    let state = env.window().controller_state;
    if state == env.framework_state.modern.controllers.last {
        return;
    }
    env.framework_state.modern.controllers.last = state;
    let Some(changed) = env.guest_symbol("___ipain_controller_changed") else {
        return;
    };
    let buffer = match env.framework_state.modern.controllers.buffer {
        Some(buffer) => buffer,
        None => {
            let buffer = env.mem.alloc(32).cast();
            env.framework_state.modern.controllers.buffer = Some(buffer);
            buffer
        }
    };
    let words = state.axes.iter().map(|axis| axis.to_bits());
    let words = words.chain([state.buttons, state.is_connected.into()]);
    for (i, word) in words.enumerate() {
        env.mem.write(buffer + i as u32, word);
    }
    () = changed.call_from_host(env, (Ptr::<u32, false>::from_bits(buffer.to_bits()),));
}
