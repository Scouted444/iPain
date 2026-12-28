/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Compiler for the Metal Shading Language, which outputs GLSL.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Most apps contain shaders that are already compiled, see
//! [super::translate]. But some game engines come with the source code, and
//! rely on iOS being able to compile that.
//!
//! The language is based on C++, but shaders rarely use a lot of that. The most
//! important missing things are classes with functions, and lambdas.
//!
//! Resources:
//! - Apple's [Metal Shading Language Specification](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf)

mod builtins;
mod lexer;
mod output;
mod parser;
mod types;

use super::metallib::Stage;
use super::translate::{Translated, Varying};
use parser::{FunctionKind, Tree};
use std::collections::{BTreeMap, HashMap};

type Res<T> = Result<T, String>;

/// Values that the app gives to a shader before it's used.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct FunctionConstants {
    pub by_index: HashMap<u32, u32>,
    pub by_name: HashMap<String, u32>,
}

pub struct Program {
    tree: Tree,
}

pub fn compile(source: &str) -> Res<Program> {
    let tokens = lexer::preprocess(source)?;
    let tree = parser::parse(tokens)?;
    Ok(Program { tree })
}

impl Program {
    /// Names of all the functions that can be used from outside
    pub fn functions(&self) -> Vec<(String, Stage)> {
        self.tree
            .functions
            .iter()
            .filter_map(|function| {
                let stage = match function.kind {
                    FunctionKind::Vertex => Stage::Vertex,
                    FunctionKind::Fragment => Stage::Fragment,
                    FunctionKind::Kernel => Stage::Compute,
                    FunctionKind::Normal => return None,
                };
                Some((function.name.to_string(), stage))
            })
            .collect()
    }

    /// See [super::translate::translate].
    pub fn translate(
        &self,
        name: &str,
        constants: &FunctionConstants,
        required_varyings: &BTreeMap<String, Varying>,
    ) -> Res<Translated> {
        output::translate(&self.tree, name, constants, required_varyings)
    }
}

#[cfg(test)]
mod tests;
