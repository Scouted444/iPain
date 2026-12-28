/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Metal, Apple's graphics API.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! This is split into several layers:
//! - The classes and protocols that apps see are written in Objective-C, see
//!   `ios_support/Metal.m`. They keep track of settings, and call a small number
//!   of C functions for everything else.
//! - [api] implements those functions. It records what the app wants to be drawn
//!   until it commits a command buffer.
//! - [render] then does all of that with OpenGL 3.3.
//! - Shaders are translated from what's in the app to GLSL by [translate].

pub mod api;
pub mod bitcode;
pub mod formats;
pub mod metallib;
pub mod msl;
pub mod render;
pub mod translate;
