/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Types, and how they are laid out in memory.

use super::super::translate::{Dimension, SamplerRef, TextureKind};
use super::parser::Attribute;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scalar {
    Bool,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    Half,
    Float,
}
impl Scalar {
    pub fn from_name(name: &str) -> Option<Scalar> {
        Some(match name {
            "bool" => Scalar::Bool,
            "char" | "int8_t" => Scalar::I8,
            "uchar" | "uint8_t" => Scalar::U8,
            "short" | "int16_t" => Scalar::I16,
            "ushort" | "uint16_t" => Scalar::U16,
            "int" | "int32_t" | "ptrdiff_t" | "long" => Scalar::I32,
            "uint" | "uint32_t" | "size_t" | "ulong" => Scalar::U32,
            "half" => Scalar::Half,
            "float" => Scalar::Float,
            _ => return None,
        })
    }
    pub fn size(self) -> u32 {
        match self {
            Scalar::Bool | Scalar::I8 | Scalar::U8 => 1,
            Scalar::I16 | Scalar::U16 | Scalar::Half => 2,
            _ => 4,
        }
    }
    pub fn is_float(self) -> bool {
        matches!(self, Scalar::Half | Scalar::Float)
    }
    pub fn is_unsigned(self) -> bool {
        matches!(self, Scalar::U8 | Scalar::U16 | Scalar::U32)
    }
    /// What GLSL calls it
    pub fn glsl(self, count: u32) -> &'static str {
        let index = count as usize - 1;
        match self {
            Scalar::Bool => ["bool", "bvec2", "bvec3", "bvec4"][index],
            Scalar::Half | Scalar::Float => ["float", "vec2", "vec3", "vec4"][index],
            _ if self.is_unsigned() => ["uint", "uvec2", "uvec3", "uvec4"][index],
            _ => ["int", "ivec2", "ivec3", "ivec4"][index],
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Void,
    /// Number or vector
    Num(Scalar, u32),
    /// Vector without alignment. Except for that, it's the same.
    Packed(Scalar, u32),
    /// Columns, rows
    Mat(Scalar, u32, u32),
    Struct(Rc<Struct>),
    Array(Rc<Ty>, u32),
    Ptr(Rc<Ty>),
    Texture(TextureTy),
    Sampler,
    Atomic(Scalar),
    /// Not a type, but a number that's a template's argument
    Known(i64),
}

#[derive(Clone, PartialEq, Debug, Copy)]
pub struct TextureTy {
    pub dimension: Dimension,
    pub scalar: Scalar,
    pub is_depth: bool,
    pub is_multisample: bool,
    pub is_buffer: bool,
}
impl TextureTy {
    pub fn kind(&self) -> TextureKind {
        match self.scalar {
            Scalar::Half | Scalar::Float => TextureKind::Float,
            scalar if scalar.is_unsigned() => TextureKind::Uint,
            _ => TextureKind::Int,
        }
    }
}

#[derive(Debug)]
pub struct Struct {
    /// Unique
    pub name: String,
    pub fields: Vec<Field>,
}
impl PartialEq for Struct {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
#[derive(Debug)]
pub struct Field {
    pub name: Rc<str>,
    pub ty: Ty,
    pub attributes: Vec<Attribute>,
}

impl Ty {
    pub const BOOL: Ty = Ty::Num(Scalar::Bool, 1);
    pub const INT: Ty = Ty::Num(Scalar::I32, 1);
    pub const UINT: Ty = Ty::Num(Scalar::U32, 1);
    pub const FLOAT: Ty = Ty::Num(Scalar::Float, 1);

    /// Element type and count, if it's a number or vector
    pub fn num(&self) -> Option<(Scalar, u32)> {
        match *self {
            Ty::Num(scalar, count) | Ty::Packed(scalar, count) => Some((scalar, count)),
            _ => None,
        }
    }
    /// Type once it's not in memory
    pub fn value(&self) -> Ty {
        match *self {
            Ty::Packed(scalar, count) => Ty::Num(scalar, count),
            Ty::Atomic(scalar) => Ty::Num(scalar, 1),
            _ => self.clone(),
        }
    }
    pub fn align(&self) -> u32 {
        match self {
            Ty::Num(scalar, count) => scalar.size() * if *count == 3 { 4 } else { *count },
            Ty::Packed(scalar, _) | Ty::Atomic(scalar) => scalar.size(),
            Ty::Mat(scalar, _, rows) => Ty::Num(*scalar, *rows).align(),
            Ty::Struct(info) => info
                .fields
                .iter()
                .map(|field| field.ty.align())
                .max()
                .unwrap_or(1),
            Ty::Array(element, _) => element.align(),
            Ty::Ptr(_) | Ty::Texture(_) | Ty::Sampler => 8,
            Ty::Void | Ty::Known(_) => 1,
        }
    }
    pub fn size(&self) -> u32 {
        match self {
            Ty::Num(..) => self.align(),
            Ty::Packed(scalar, count) => scalar.size() * count,
            Ty::Atomic(scalar) => scalar.size(),
            Ty::Mat(scalar, columns, rows) => Ty::Num(*scalar, *rows).size() * columns,
            Ty::Struct(info) => {
                let size = info.offsets().1;
                size.next_multiple_of(self.align())
            }
            Ty::Array(element, count) => element.size() * count,
            Ty::Ptr(_) | Ty::Texture(_) | Ty::Sampler => 8,
            Ty::Void | Ty::Known(_) => 0,
        }
    }
}
impl Struct {
    /// Where the fields are, and where the last one ends
    pub fn offsets(&self) -> (Vec<u32>, u32) {
        let mut end = 0;
        let offsets = self
            .fields
            .iter()
            .map(|field| {
                let offset = u32::next_multiple_of(end, field.ty.align());
                end = offset + field.ty.size();
                offset
            })
            .collect();
        (offsets, end)
    }
}

/// Memory that a pointer can point into
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Base {
    Buffer(u32),
    /// Threadgroup memory whose size is set by the app
    Shared(u32),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    /// The value of an expression
    Expr(String),
    /// A variable or a part of it, which can be changed
    Var(String),
    /// Somewhere in memory, at a byte offset
    Memory(Base, String),
    /// A pointer to one of the above
    Pointer(Box<Val>),
    /// Index of a texture, and whether it can be written to
    Texture(u32),
    Sampler(SamplerRef),
    /// Several fields that aren't in a GLSL variable
    None,
}

/// Result of an expression
#[derive(Clone, PartialEq, Debug)]
pub struct Ex {
    pub ty: Ty,
    pub val: Val,
    /// If it's an integer that is already known
    pub known: Option<i64>,
}
impl Ex {
    pub fn new(ty: Ty, expr: impl Into<String>) -> Ex {
        Ex {
            ty,
            val: Val::Expr(expr.into()),
            known: None,
        }
    }
    pub fn var(ty: Ty, name: impl Into<String>) -> Ex {
        Ex {
            ty,
            val: Val::Var(name.into()),
            known: None,
        }
    }
    pub fn place(ty: Ty, val: Val) -> Ex {
        Ex {
            ty,
            val,
            known: None,
        }
    }
}
