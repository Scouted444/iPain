/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Translation of Metal shaders from LLVM bitcode to GLSL.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! Apple calls the bitcode "AIR". It's normal LLVM bitcode, except that built-in
//! functions are called `air.something`, and the metadata describes how
//! arguments and results relate to buffers, textures and so on.
//!
//! Some important decisions:
//! - Buffers are seen as arrays of 32-bit words (`usamplerBuffer`), because
//!   shaders access them through pointers, and the layout can be anything.
//!   The same goes for local variables whose address is taken.
//! - Pointers become a byte offset. What they are an offset into has to be known
//!   at this point.
//! - Images are upside down compared to what OpenGL would do, i.e. the first row
//!   is the top one, like in Metal. Vertex shaders flip everything vertically
//!   for that reason.
//! - All integers become 32-bit.
//!
//! Resources:
//! - [libfloor](https://github.com/a2flo/floor) has declarations for built-in
//!   functions.

use super::bitcode::{
    constant_int, Constant, Function, Instruction, Module, Op, Res, Type, TypeId, Value, ValueId,
};
use super::metallib::Stage;
use super::msl::FunctionConstants;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

/// Which buffer, texture etc. the shader uses, and what they're called.
#[derive(Default, Debug, Clone)]
pub struct Translated {
    pub source: String,
    /// Indexes in the buffer argument table. For each of those, there is a
    /// uniform called `buf_N` and one called `off_N`, after the prefix.
    pub buffers: BTreeSet<u32>,
    /// Texture index, sampler and dimensionality. For each of those, there's a
    /// uniform called `tex_N` after the prefix, where N is the index in here.
    pub textures: Vec<TextureUse>,
    /// For vertex shaders, the attributes that are used and whether they are
    /// integers.
    pub attributes: BTreeMap<u32, bool>,
    /// Names and GLSL types of what gets passed to the fragment shader.
    pub varyings: BTreeMap<String, Varying>,
    /// Compute shaders only: buffers that can change
    pub written_buffers: BTreeSet<u32>,
    /// Compute shaders only: threadgroup memory whose size the app chooses. In
    /// the source, that's `SHARED_SIZE_N` for index N.
    pub shared: BTreeSet<u32>,
    /// Compute shaders only: textures that get written to. For each of those,
    /// there's an image unit with the same number. Buffers are numbered in the
    /// same way.
    pub images: Vec<TextureUse>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Varying {
    pub glsl_type: String,
    pub qualifier: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextureUse {
    pub texture: u32,
    pub sampler: SamplerRef,
    pub dimension: Dimension,
    pub compare: bool,
    pub kind: TextureKind,
}
impl TextureUse {
    /// Type of the uniform
    pub(super) fn glsl(&self) -> String {
        let shadow = if self.compare { "Shadow" } else { "" };
        format!("{}sampler{}{shadow}", self.kind.prefix(), self.dimension.glsl())
    }
}

/// What the numbers in a texture are
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextureKind {
    Float,
    Int,
    Uint,
}
impl TextureKind {
    pub(super) fn prefix(self) -> &'static str {
        match self {
            TextureKind::Float => "",
            TextureKind::Int => "i",
            TextureKind::Uint => "u",
        }
    }
}

/// What shaders that aren't translated begin with
pub const GLSL_HEADER: &str = "#version 330 core\n";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SamplerRef {
    /// Texture is only read or measured
    None,
    Index(u32),
    /// Defined in the shader itself. See [super::render] for the meaning.
    Constant(u64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dimension {
    D1,
    D2,
    D2Array,
    D3,
    Cube,
    CubeArray,
    D2Multisample,
    /// `texture_buffer`
    Buffer,
}
impl Dimension {
    pub(super) fn glsl(self) -> &'static str {
        match self {
            // OpenGL has 1D textures too, but it's simpler not to use them.
            Dimension::D1 | Dimension::D2 => "2D",
            Dimension::D2Array => "2DArray",
            Dimension::D3 => "3D",
            Dimension::Cube => "Cube",
            Dimension::CubeArray => "CubeArray",
            Dimension::D2Multisample => "2DMS",
            Dimension::Buffer => "Buffer",
        }
    }
    pub(super) fn coordinates(self) -> usize {
        match self {
            Dimension::D1 | Dimension::Buffer => 1,
            Dimension::D2 | Dimension::D2Array | Dimension::D2Multisample => 2,
            Dimension::D3 | Dimension::Cube | Dimension::CubeArray => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Float,
    Int,
    Bool,
}

/// What a pointer can point into
#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    Buffer(u32),
    /// Threadgroup memory that the app provides
    Shared(u32),
    /// Local variable
    Memory(usize),
    /// Constant table
    Global(ValueId),
    Texture(u32),
    Sampler(SamplerRef),
    Unknown,
}

#[derive(Clone, Debug)]
enum Val {
    Expr(String),
    Aggregate(Vec<Val>),
    Pointer(Base, String),
}

/// A function that's being translated. There's more than one if it calls other
/// functions, because those become part of the caller.
struct Frame<'a> {
    function: &'a Function,
    prefix: String,
    values: HashMap<ValueId, Val>,
    bases: HashMap<ValueId, Base>,
}

struct Translator<'a> {
    module: &'a Module,
    stage: Stage,
    /// Different for vertex and fragment shaders, so that uniforms don't clash
    stage_prefix: &'static str,
    result: Translated,
    declarations: String,
    body: String,
    memory_count: usize,
    frame_count: usize,
    globals: BTreeSet<ValueId>,
    outputs: Vec<(String, String)>,
    constants: &'a FunctionConstants,
}

fn metadata_strings<'a>(module: &'a Module, node: &[Option<usize>]) -> Vec<&'a str> {
    node.iter()
        .filter_map(|&item| module.metadata_string(item))
        .collect()
}
/// Get the value after a certain string.
fn metadata_after(module: &Module, node: &[Option<usize>], key: &str) -> Option<i64> {
    let position = node
        .iter()
        .position(|&item| module.metadata_string(item) == Some(key))?;
    module.metadata_int(*node.get(position + 1)?)
}

/// Turn the name of a value that's passed between shaders into an identifier.
pub(super) fn varying_name(name: &str) -> String {
    let mut res = "v_".to_string();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            res.push(c);
        } else {
            write!(res, "x{:x}", c as u32).unwrap();
        }
    }
    res
}

/// Stands for returning from the function.
const NO_BLOCK: usize = usize::MAX;

/// Which blocks can come after a block?
fn successors(function: &Function, block: usize) -> Vec<usize> {
    match function.blocks[block].last().map(|last| &last.op) {
        Some(&Op::Branch(target)) => vec![target],
        Some(&Op::BranchIf(_, yes, no)) => vec![yes, no],
        Some(Op::Switch(_, default, cases)) => cases
            .iter()
            .map(|&(_, target)| target)
            .chain([*default])
            .collect(),
        _ => vec![NO_BLOCK],
    }
}

/// Find the strongly connected components, i.e. loops and blocks that aren't in
/// one, in the order in which they run. The way back to `header` is ignored.
fn components(
    function: &Function,
    blocks: &BTreeSet<usize>,
    header: Option<usize>,
) -> Vec<Vec<usize>> {
    struct State<'a> {
        function: &'a Function,
        blocks: &'a BTreeSet<usize>,
        header: Option<usize>,
        /// Order of visiting
        numbers: HashMap<usize, usize>,
        stack: Vec<usize>,
        result: Vec<Vec<usize>>,
    }
    fn visit(state: &mut State, block: usize) -> usize {
        let number = state.numbers.len();
        state.numbers.insert(block, number);
        state.stack.push(block);
        let mut lowest = number;
        for next in successors(state.function, block) {
            if !state.blocks.contains(&next) || Some(next) == state.header {
                continue;
            }
            match state.numbers.get(&next) {
                None => lowest = lowest.min(visit(state, next)),
                Some(&number) if state.stack.contains(&next) => lowest = lowest.min(number),
                _ => (),
            }
        }
        if lowest == number {
            let start = state.stack.iter().position(|&other| other == block).unwrap();
            let component = state.stack.split_off(start);
            state.result.push(component);
        }
        lowest
    }
    let mut state = State {
        function,
        blocks,
        header,
        numbers: HashMap::new(),
        stack: Vec::new(),
        result: Vec::new(),
    };
    for block in header.into_iter().chain(blocks.iter().copied()) {
        if !state.numbers.contains_key(&block) {
            visit(&mut state, block);
        }
    }
    state.result.reverse();
    state.result
}

pub(super) fn float_literal(value: f64) -> String {
    if value.is_nan() {
        "(0.0 / 0.0)".to_string()
    } else if value.is_infinite() {
        if value > 0.0 { "(1.0 / 0.0)" } else { "(-1.0 / 0.0)" }.to_string()
    } else {
        let string = format!("{value:?}");
        if value < 0.0 {
            format!("({string})")
        } else {
            string
        }
    }
}

pub fn half_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits >> 15) << 31;
    let exponent = u32::from(bits >> 10 & 0x1f);
    let mantissa = u32::from(bits & 0x3ff);
    match exponent {
        0 => {
            let value = mantissa as f32 / (1 << 24) as f32;
            f32::from_bits(value.to_bits() | sign)
        }
        31 => f32::from_bits(sign | 0x7f800000 | mantissa << 13),
        _ => f32::from_bits(sign | (exponent + 112) << 23 | mantissa << 13),
    }
}

const COMPONENTS: [&str; 4] = ["x", "y", "z", "w"];

/// Translate the only function with a body that's an entry point.
///
/// `required_varyings` is for vertex shaders: what the fragment shader needs.
pub fn translate(
    module: &Module,
    name: &str,
    stage: Stage,
    required_varyings: &BTreeMap<String, Varying>,
    constants: &FunctionConstants,
) -> Res<Translated> {
    let (list, stage_prefix) = match stage {
        Stage::Vertex => ("air.vertex", "vs_"),
        Stage::Fragment => ("air.fragment", "fs_"),
        Stage::Compute => ("air.kernel", "cs_"),
    };
    let entry_points = module.named_metadata.get(list).cloned().unwrap_or_default();
    for entry_point in entry_points {
        let node = module.metadata_node(Some(entry_point));
        let Some(value) = node.first().and_then(|&id| module.metadata_value(id)) else {
            continue;
        };
        let Value::Function(index) = module.values[value].value else {
            continue;
        };
        let function = &module.functions[index];
        if function.name != name {
            continue;
        }
        let outputs = node.get(1).copied().flatten();
        let inputs = node.get(2).copied().flatten();
        let mut translator = Translator {
            module,
            stage,
            stage_prefix,
            result: Translated::default(),
            declarations: String::new(),
            body: String::new(),
            memory_count: 0,
            frame_count: 0,
            globals: BTreeSet::new(),
            outputs: Vec::new(),
            constants,
        };
        return translator.run(function, inputs, outputs, required_varyings);
    }
    Err(format!("shader function {name} not found"))
}

impl<'a> Translator<'a> {
    fn ty(&self, id: TypeId) -> &'a Type {
        &self.module.types[id]
    }
    /// Kind of number and number of components. [None] if it's something else.
    fn shape(&self, ty: TypeId) -> Option<(Kind, usize)> {
        Some(match *self.ty(ty) {
            Type::Float | Type::Half | Type::Double => (Kind::Float, 1),
            Type::Int(1) => (Kind::Bool, 1),
            Type::Int(_) => (Kind::Int, 1),
            Type::Vector(element, count) => {
                let (kind, _) = self.shape(element)?;
                (kind, count)
            }
            _ => return None,
        })
    }
    fn int_width(&self, ty: TypeId) -> u32 {
        match *self.ty(ty) {
            Type::Int(width) => width,
            Type::Vector(element, _) => self.int_width(element),
            _ => 32,
        }
    }
    fn glsl_type((kind, count): (Kind, usize)) -> Res<&'static str> {
        Ok(match (kind, count) {
            (Kind::Float, 1) => "float",
            (Kind::Float, 2) => "vec2",
            (Kind::Float, 3) => "vec3",
            (Kind::Float, 4) => "vec4",
            (Kind::Int, 1) => "int",
            (Kind::Int, 2) => "ivec2",
            (Kind::Int, 3) => "ivec3",
            (Kind::Int, 4) => "ivec4",
            (Kind::Bool, 1) => "bool",
            (Kind::Bool, 2) => "bvec2",
            (Kind::Bool, 3) => "bvec3",
            (Kind::Bool, 4) => "bvec4",
            _ => return Err(format!("vectors with {count} elements aren't supported")),
        })
    }
    fn align(&self, ty: TypeId) -> u32 {
        match *self.ty(ty) {
            Type::Vector(element, count) => {
                self.size(element) * (count as u32).next_power_of_two()
            }
            Type::Array(element, _) => self.align(element),
            Type::Struct(_, true) => 1,
            Type::Struct(ref fields, false) => {
                fields.iter().map(|&ty| self.align(ty)).max().unwrap_or(1)
            }
            _ => self.size(ty).max(1),
        }
    }
    /// Size in memory, including padding
    fn size(&self, ty: TypeId) -> u32 {
        match *self.ty(ty) {
            Type::Int(width) => width.div_ceil(8).next_power_of_two(),
            Type::Half => 2,
            Type::Float => 4,
            Type::Double | Type::Pointer(..) => 8,
            Type::Vector(..) => self.align(ty),
            Type::Array(element, count) => self.size(element) * count as u32,
            Type::Struct(ref fields, _) => {
                self.field_offset(fields, fields.len(), ty)
                    .next_multiple_of(self.align(ty))
            }
            _ => 0,
        }
    }
    fn field_offset(&self, fields: &[TypeId], index: usize, ty: TypeId) -> u32 {
        let packed = matches!(self.ty(ty), Type::Struct(_, true));
        let mut offset = 0u32;
        for (i, &field) in fields.iter().enumerate() {
            if !packed {
                offset = offset.next_multiple_of(self.align(field));
            }
            if i == index {
                return offset;
            }
            offset += self.size(field);
        }
        offset
    }

    fn line(&mut self, line: impl AsRef<str>) {
        self.body.push_str(line.as_ref());
        self.body.push('\n');
    }

    // === Values ===

    fn zero(&self, ty: TypeId) -> Val {
        match self.ty(ty) {
            Type::Struct(fields, _) => {
                Val::Aggregate(fields.iter().map(|&ty| self.zero(ty)).collect())
            }
            &Type::Array(element, count) => Val::Aggregate(vec![self.zero(element); count]),
            Type::Pointer(..) => Val::Pointer(Base::Unknown, "0".to_string()),
            _ => match self.shape(ty) {
                Some(shape) => {
                    let ty = Self::glsl_type(shape).unwrap_or("float");
                    Val::Expr(match shape.0 {
                        Kind::Bool => format!("{ty}(false)"),
                        _ => format!("{ty}(0)"),
                    })
                }
                None => Val::Expr("0".to_string()),
            },
        }
    }
    fn number(&self, ty: TypeId, bits: u64) -> String {
        match *self.ty(ty) {
            Type::Float => float_literal(f32::from_bits(bits as u32).into()),
            Type::Half => float_literal(half_to_f32(bits as u16).into()),
            Type::Double => float_literal(f64::from_bits(bits)),
            Type::Int(1) => (bits & 1 != 0).to_string(),
            Type::Int(width) => {
                // Narrow integers are always zero-extended.
                let bits = if width < 32 {
                    bits & ((1 << width) - 1)
                } else {
                    bits
                };
                match bits as i32 {
                    i32::MIN => "(-2147483647 - 1)".to_string(),
                    int if int < 0 => format!("({int})"),
                    int => int.to_string(),
                }
            }
            _ => "0".to_string(),
        }
    }
    fn constant(&mut self, frame: &Frame<'a>, ty: TypeId, constant: &Constant) -> Res<Val> {
        let elements = |ty: &Type| match ty {
            &Type::Vector(element, _) | &Type::Array(element, _) => Some(element),
            _ => None,
        };
        let is_vector = matches!(self.ty(ty), Type::Vector(..));
        let join = |this: &Self, parts: Vec<Val>| -> Res<Val> {
            if !is_vector {
                return Ok(Val::Aggregate(parts));
            }
            let parts = parts
                .into_iter()
                .map(|part| match part {
                    Val::Expr(expr) => Ok(expr),
                    _ => Err("strange vector".to_string()),
                })
                .collect::<Res<Vec<_>>>()?;
            let shape = this.shape(ty).ok_or("strange vector")?;
            Ok(Val::Expr(format!(
                "{}({})",
                Self::glsl_type(shape)?,
                parts.join(", ")
            )))
        };
        Ok(match constant {
            Constant::Null | Constant::Undef => self.zero(ty),
            &Constant::Int(int) => Val::Expr(self.number(ty, int as u64)),
            &Constant::Float(bits) => Val::Expr(self.number(ty, bits)),
            Constant::Aggregate(items) => {
                let mut parts = Vec::new();
                for &item in items {
                    parts.push(self.value(frame, item)?);
                }
                join(self, parts)?
            }
            Constant::Data(items) => {
                let element = elements(self.ty(ty)).ok_or("strange constant")?;
                let parts = items
                    .iter()
                    .map(|&bits| Val::Expr(self.number(element, bits)))
                    .collect();
                join(self, parts)?
            }
            &Constant::Cast(value) => {
                let inner = &frame.function.values[value];
                if let Value::Constant(Constant::Int(int)) = inner.value {
                    // Samplers can be defined like this.
                    return Ok(Val::Pointer(
                        Base::Sampler(SamplerRef::Constant(int as u64)),
                        "0".to_string(),
                    ));
                }
                self.value(frame, value)?
            }
            Constant::Gep {
                source_type,
                base,
                indexes,
            } => self.gep(frame, *source_type, *base, indexes)?,
            Constant::Unsupported => return Err("unsupported constant".to_string()),
        })
    }
    fn value(&mut self, frame: &Frame<'a>, id: ValueId) -> Res<Val> {
        if let Some(value) = frame.values.get(&id) {
            return Ok(value.clone());
        }
        let typed = frame.function.values.get(id).ok_or("unknown value")?;
        match typed.value {
            Value::Constant(ref constant) => self.constant(frame, typed.ty, constant),
            Value::Global { .. } => {
                self.globals.insert(id);
                Ok(Val::Pointer(self.global_base(id), "0".to_string()))
            }
            // Used before it's defined, which is only possible in a loop.
            Value::Instruction => self.instruction_name(frame, id, typed.ty),
            _ => Err("unexpected kind of value".to_string()),
        }
    }
    /// Is it a table, or a sampler?
    fn global_base(&self, id: ValueId) -> Base {
        let Value::Global {
            initializer: Some(initializer),
            value_type,
            ..
        } = self.module.values[id].value
        else {
            return Base::Unknown;
        };
        let is_sampler = self
            .module
            .named_metadata
            .get("air.sampler_states")
            .into_iter()
            .flatten()
            .any(|&node| {
                self.module
                    .metadata_node(Some(node))
                    .iter()
                    .any(|&item| self.module.metadata_value(item) == Some(id))
            });
        match self.module.values[initializer].value {
            Value::Constant(Constant::Int(bits))
                if is_sampler || *self.ty(value_type) == Type::Int(64) =>
            {
                Base::Sampler(SamplerRef::Constant(bits as u64))
            }
            _ => Base::Global(id),
        }
    }
    /// Get the variables that hold the result of an instruction.
    fn instruction_name(&self, frame: &Frame<'a>, id: ValueId, ty: TypeId) -> Res<Val> {
        fn inner(
            this: &Translator,
            ty: TypeId,
            name: String,
            base: &dyn Fn() -> Base,
        ) -> Res<Val> {
            Ok(match this.ty(ty) {
                Type::Struct(fields, _) => Val::Aggregate(
                    fields
                        .iter()
                        .enumerate()
                        .map(|(i, &ty)| inner(this, ty, format!("{name}_{i}"), base))
                        .collect::<Res<_>>()?,
                ),
                &Type::Array(element, count) => Val::Aggregate(
                    (0..count)
                        .map(|i| inner(this, element, format!("{name}_{i}"), base))
                        .collect::<Res<_>>()?,
                ),
                Type::Pointer(..) => Val::Pointer(base(), name),
                _ => Val::Expr(name),
            })
        }
        inner(self, ty, format!("{}{id}", frame.prefix), &|| {
            frame.bases.get(&id).copied().unwrap_or(Base::Unknown)
        })
    }
    fn declare(&mut self, ty: TypeId, value: &Val) -> Res<()> {
        match value {
            Val::Expr(name) => {
                let shape = self.shape(ty).ok_or("strange type")?;
                writeln!(self.declarations, "{} {name};", Self::glsl_type(shape)?).unwrap();
            }
            Val::Pointer(_, name) => writeln!(self.declarations, "int {name};").unwrap(),
            Val::Aggregate(items) => {
                for (i, item) in items.iter().enumerate() {
                    let ty = match self.ty(ty) {
                        Type::Struct(fields, _) => fields[i],
                        &Type::Array(element, _) => element,
                        _ => return Err("strange type".to_string()),
                    };
                    self.declare(ty, item)?;
                }
            }
        }
        Ok(())
    }
    fn assign(&mut self, target: &Val, value: &Val) {
        match (target, value) {
            (Val::Expr(target), Val::Expr(value)) => {
                if target != value {
                    self.line(format!("{target} = {value};"))
                }
            }
            (Val::Pointer(_, target), Val::Pointer(_, value)) => {
                if target != value {
                    self.line(format!("{target} = {value};"))
                }
            }
            (Val::Aggregate(targets), Val::Aggregate(values)) => {
                for (target, value) in targets.iter().zip(values) {
                    self.assign(target, value);
                }
            }
            _ => (),
        }
    }
    fn expr(&mut self, frame: &Frame<'a>, id: ValueId) -> Res<String> {
        match self.value(frame, id)? {
            Val::Expr(expr) => Ok(expr),
            Val::Pointer(_, offset) => Ok(offset),
            Val::Aggregate(_) => Err("expected a number".to_string()),
        }
    }

    /// Find out what pointers point into, by following them back to where they
    /// come from.
    fn find_base(
        &mut self,
        frame: &mut Frame<'a>,
        definitions: &HashMap<ValueId, &'a Instruction>,
        id: ValueId,
        depth: usize,
    ) -> Base {
        if let Some(&base) = frame.bases.get(&id) {
            return base;
        }
        if depth > 1000 {
            return Base::Unknown;
        }
        // Prevents endless recursion for loops.
        frame.bases.insert(id, Base::Unknown);
        let first = |this: &mut Self, frame: &mut Frame<'a>, ids: &[ValueId]| {
            ids.iter()
                .map(|&id| this.find_base(frame, definitions, id, depth + 1))
                .find(|&base| base != Base::Unknown)
                .unwrap_or(Base::Unknown)
        };
        let base = match definitions.get(&id).map(|instruction| &instruction.op) {
            Some(Op::Gep { base, .. }) => first(self, frame, &[*base]),
            Some(&Op::Cast(_, value) | &Op::Copy(value)) => first(self, frame, &[value]),
            Some(&Op::Select(_, a, b)) => first(self, frame, &[a, b]),
            Some(Op::Phi(incoming)) => {
                let ids: Vec<ValueId> = incoming.iter().map(|&(id, _)| id).collect();
                first(self, frame, &ids)
            }
            Some(Op::Alloca(_)) => {
                self.memory_count += 1;
                Base::Memory(self.memory_count - 1)
            }
            _ => match self.value(frame, id) {
                Ok(Val::Pointer(base, _)) => base,
                _ => Base::Unknown,
            },
        };
        frame.bases.insert(id, base);
        base
    }

    fn gep(
        &mut self,
        frame: &Frame<'a>,
        source_type: Option<TypeId>,
        base: ValueId,
        indexes: &[ValueId],
    ) -> Res<Val> {
        let Val::Pointer(space, mut offset) = self.value(frame, base)? else {
            return Err("expected a pointer".to_string());
        };
        let pointee = match *self.ty(frame.function.values[base].ty) {
            Type::Pointer(pointee, _) => pointee,
            _ => None,
        };
        let mut ty = source_type.or(pointee).ok_or("pointer to an unknown type")?;
        let mut fixed = 0i64;
        for (i, &index) in indexes.iter().enumerate() {
            let stride = if i == 0 {
                self.size(ty)
            } else {
                match self.ty(ty) {
                    Type::Struct(fields, _) => {
                        let field =
                            constant_int(&frame.function.values, index).ok_or("bad index")?;
                        fixed += i64::from(self.field_offset(fields, field as usize, ty));
                        ty = fields[field as usize];
                        continue;
                    }
                    &Type::Array(element, _) | &Type::Vector(element, _) => {
                        ty = element;
                        self.size(element)
                    }
                    _ => return Err("bad index".to_string()),
                }
            };
            match constant_int(&frame.function.values, index) {
                Some(index) => fixed += index * i64::from(stride),
                None => {
                    let index = self.expr(frame, index)?;
                    offset = format!("{offset} + {index} * {stride}");
                }
            }
        }
        if fixed != 0 {
            offset = if offset == "0" {
                fixed.to_string()
            } else {
                format!("{offset} + {fixed}")
            };
        }
        if offset.contains(' ') {
            offset = format!("({offset})");
        }
        Ok(Val::Pointer(space, offset))
    }

    // === Memory ===

    /// Get the 32-bit word at a certain byte offset
    fn word(&mut self, base: Base, offset: &str) -> Res<String> {
        let prefix = self.stage_prefix;
        Ok(match base {
            Base::Buffer(index) => {
                self.result.buffers.insert(index);
                if self.stage == Stage::Compute {
                    return Ok(format!(
                        "{prefix}buf_{index}[({prefix}off_{index} + {offset}) >> 2]"
                    ));
                }
                format!(
                    "texelFetch({prefix}buf_{index}, ({prefix}off_{index} + {offset}) >> 2).r"
                )
            }
            Base::Shared(index) => {
                self.result.shared.insert(index);
                format!("{prefix}shared_{index}[({offset}) >> 2]")
            }
            Base::Memory(index) => format!("{prefix}mem_{index}[({offset}) >> 2]"),
            Base::Global(id) => format!("{prefix}table_{id}[({offset}) >> 2]"),
            _ => return Err("pointer into something unknown".to_string()),
        })
    }
    fn add_offset(offset: &str, add: u32) -> String {
        match offset.parse::<i64>() {
            Ok(offset) => (offset + i64::from(add)).to_string(),
            _ if add == 0 => offset.to_string(),
            _ => format!("{offset} + {add}"),
        }
    }
    fn load(&mut self, base: Base, offset: &str, ty: TypeId) -> Res<Val> {
        let res = match *self.ty(ty) {
            Type::Float => format!("uintBitsToFloat({})", self.word(base, offset)?),
            Type::Int(32 | 64) => format!("int({})", self.word(base, offset)?),
            Type::Half | Type::Int(16) => {
                let word = self.word(base, offset)?;
                let bits = format!("({word} >> ((({offset}) & 2) * 8) & 0xffffu)");
                if *self.ty(ty) == Type::Half {
                    format!("ip_half({bits})")
                } else {
                    format!("int({bits})")
                }
            }
            Type::Int(width @ (1 | 8)) => {
                let word = self.word(base, offset)?;
                let bits = format!("({word} >> ((({offset}) & 3) * 8) & 0xffu)");
                if width == 1 {
                    format!("({bits} != 0u)")
                } else {
                    format!("int({bits})")
                }
            }
            Type::Vector(element, count) => {
                let size = self.size(element);
                let mut parts = Vec::new();
                for i in 0..count as u32 {
                    let offset = Self::add_offset(offset, i * size);
                    match self.load(base, &offset, element)? {
                        Val::Expr(part) => parts.push(part),
                        _ => return Err("strange vector".to_string()),
                    }
                }
                let shape = self.shape(ty).ok_or("strange vector")?;
                format!("{}({})", Self::glsl_type(shape)?, parts.join(", "))
            }
            Type::Struct(ref fields, _) => {
                let mut parts = Vec::new();
                for (i, &field) in fields.iter().enumerate() {
                    let offset = Self::add_offset(offset, self.field_offset(fields, i, ty));
                    parts.push(self.load(base, &offset, field)?);
                }
                return Ok(Val::Aggregate(parts));
            }
            Type::Array(element, count) => {
                let size = self.size(element);
                return Ok(Val::Aggregate(
                    (0..count as u32)
                        .map(|i| self.load(base, &Self::add_offset(offset, i * size), element))
                        .collect::<Res<_>>()?,
                ));
            }
            ref other => return Err(format!("loading {other:?} isn't supported")),
        };
        Ok(Val::Expr(res))
    }
    /// Has to be called before writing to memory.
    fn check_writable(&mut self, base: Base) -> Res<()> {
        match base {
            Base::Memory(_) | Base::Shared(_) => Ok(()),
            Base::Global(_) if self.stage == Stage::Compute => Ok(()),
            Base::Buffer(index) if self.stage == Stage::Compute => {
                self.result.written_buffers.insert(index);
                Ok(())
            }
            _ => Err("vertex and fragment shaders can't write to buffers yet".to_string()),
        }
    }
    fn store(&mut self, base: Base, offset: &str, ty: TypeId, value: &Val) -> Res<()> {
        self.check_writable(base)?;
        match (self.ty(ty), value) {
            (Type::Struct(fields, _), Val::Aggregate(items)) => {
                for (i, (&field, item)) in fields.iter().zip(items).enumerate() {
                    let offset = Self::add_offset(offset, self.field_offset(fields, i, ty));
                    self.store(base, &offset, field, item)?;
                }
            }
            (&Type::Array(element, _), Val::Aggregate(items)) => {
                let size = self.size(element);
                for (i, item) in items.iter().enumerate() {
                    let offset = Self::add_offset(offset, i as u32 * size);
                    self.store(base, &offset, element, item)?;
                }
            }
            (&Type::Vector(element, count), Val::Expr(expr)) => {
                let size = self.size(element);
                for (i, component) in COMPONENTS.iter().enumerate().take(count) {
                    let offset = Self::add_offset(offset, i as u32 * size);
                    let item = Val::Expr(format!("{expr}.{component}"));
                    self.store(base, &offset, element, &item)?;
                }
            }
            (ty, Val::Expr(expr)) => {
                let word = self.word(base, offset)?;
                let (bits, mask, shift) = match ty {
                    Type::Float => (format!("floatBitsToUint({expr})"), None, 0),
                    Type::Int(32 | 64) => (format!("uint({expr})"), None, 0),
                    Type::Half => (format!("ip_to_half({expr})"), Some("0xffffu"), 2),
                    Type::Int(16) => (format!("uint({expr})"), Some("0xffffu"), 2),
                    Type::Int(1 | 8) => (format!("uint({expr})"), Some("0xffu"), 3),
                    other => return Err(format!("storing {other:?} isn't supported")),
                };
                self.line(match mask {
                    None => format!("{word} = {bits};"),
                    Some(mask) => {
                        let shift = format!("((({offset}) & {shift}) * 8)");
                        format!(
                            "{word} = ({word} & ~({mask} << {shift})) | (({bits} & {mask}) << {shift});"
                        )
                    }
                });
            }
            _ => return Err("strange store".to_string()),
        }
        Ok(())
    }
    /// Get the value of a `[[function_constant(...)]]`. The compiler turns them
    /// into globals, which get their values from others whose names say which
    /// one it is, like "_Z5fancy.MTL_FC_INIT_0_b" for "_ZL5fancy".
    fn function_constant(&self, id: ValueId) -> Option<u32> {
        let name = self.module.global_names.get(&id)?;
        let name = name.strip_prefix("_ZL").or(name.strip_prefix("_Z"))?;
        let index = self.module.global_names.values().find_map(|other| {
            let rest = other.strip_prefix("_Z")?.strip_prefix(name)?;
            let rest = rest.strip_prefix(".MTL_FC_INIT_")?;
            rest.split('_').next()?.parse::<u32>().ok()
        })?;
        let plain_name = name.trim_start_matches(|c: char| c.is_ascii_digit());
        let by_name = self.constants.by_name.get(plain_name);
        let value = self.constants.by_index.get(&index).or(by_name);
        Some(value.copied().unwrap_or(0))
    }
    /// Convert the content of a global to words.
    fn global_words(&self, id: ValueId) -> Vec<u32> {
        fn fill(this: &Translator, ty: TypeId, value: ValueId, out: &mut [u8]) {
            let mut number = |ty: TypeId, offset: u32, bits: u64| {
                let size = this.size(ty) as usize;
                if let Some(out) = out.get_mut(offset as usize..offset as usize + size) {
                    out.copy_from_slice(&bits.to_le_bytes()[..size]);
                }
            };
            let Value::Constant(constant) = &this.module.values[value].value else {
                return;
            };
            match (constant, this.ty(ty)) {
                (&Constant::Int(int), _) => number(ty, 0, int as u64),
                (&Constant::Float(bits), _) => number(ty, 0, bits),
                (
                    Constant::Data(items),
                    &Type::Array(element, _) | &Type::Vector(element, _),
                ) => {
                    for (i, &bits) in items.iter().enumerate() {
                        number(element, i as u32 * this.size(element), bits);
                    }
                }
                (Constant::Aggregate(items), aggregate) => {
                    for (i, &item) in items.iter().enumerate() {
                        let (offset, ty) = match aggregate {
                            Type::Struct(fields, _) => {
                                (this.field_offset(fields, i, ty), fields[i])
                            }
                            &Type::Array(element, _) | &Type::Vector(element, _) => {
                                (i as u32 * this.size(element), element)
                            }
                            _ => return,
                        };
                        if let Some(out) = out.get_mut(offset as usize..) {
                            fill(this, ty, item, out);
                        }
                    }
                }
                _ => (),
            }
        }
        let Value::Global {
            initializer,
            value_type,
            ..
        } = self.module.values[id].value
        else {
            return Vec::new();
        };
        let mut bytes = vec![0u8; self.size(value_type).next_multiple_of(4) as usize];
        if let Some(bits) = self.function_constant(id) {
            let size = self.size(value_type).min(4) as usize;
            bytes[..size].copy_from_slice(&bits.to_le_bytes()[..size]);
            return vec![u32::from_le_bytes(bytes[..4].try_into().unwrap())];
        }
        if let Some(initializer) = initializer {
            fill(self, value_type, initializer, &mut bytes);
        }
        bytes
            .chunks_exact(4)
            .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
            .collect()
    }

    // === Instructions ===

    /// Interpret an integer that has been stored zero-extended as signed.
    fn sign_extend(&self, ty: TypeId, expr: String) -> String {
        match self.int_width(ty) {
            1 | 32.. => expr,
            width => format!("(({expr} << {0}) >> {0})", 32 - width),
        }
    }
    /// Make sure that an integer isn't larger than allowed.
    fn wrap(&self, ty: TypeId, expr: String) -> String {
        match (self.shape(ty), self.int_width(ty)) {
            (Some((Kind::Int, _)), width) if width < 32 => {
                format!("({expr} & {})", (1u32 << width) - 1)
            }
            _ => expr,
        }
    }
    fn unsigned_type(count: usize) -> &'static str {
        ["uint", "uvec2", "uvec3", "uvec4"][count - 1]
    }

    fn binary(&mut self, op: u32, ty: TypeId, a: String, b: String) -> Res<String> {
        let (kind, count) = self.shape(ty).ok_or("strange operand")?;
        let glsl = Self::glsl_type((kind, count))?;
        let unsigned = Self::unsigned_type(count);
        Ok(match (kind, op) {
            (Kind::Float, 0) => format!("({a} + {b})"),
            (Kind::Float, 1) => format!("({a} - {b})"),
            (Kind::Float, 2) => format!("({a} * {b})"),
            (Kind::Float, 4) => format!("({a} / {b})"),
            // Unlike mod(), this has the sign of the first operand.
            (Kind::Float, 6) => format!("({a} - {b} * trunc({a} / {b}))"),
            (Kind::Bool, 10 | 11 | 12) => {
                let op = ["&", "|", "^"][op as usize - 10];
                let int = Self::glsl_type((Kind::Int, count))?;
                format!("{glsl}({int}({a}) {op} {int}({b}))")
            }
            (Kind::Int, _) => {
                let signed = |this: &Self, expr: &str| this.sign_extend(ty, expr.to_string());
                let expr = match op {
                    0 => format!("({a} + {b})"),
                    1 => format!("({a} - {b})"),
                    2 => format!("({a} * {b})"),
                    3 => format!("{glsl}({unsigned}({a}) / {unsigned}({b}))"),
                    4 => format!("({} / {})", signed(self, &a), signed(self, &b)),
                    5 => format!("{glsl}({unsigned}({a}) % {unsigned}({b}))"),
                    6 => {
                        let (a, b) = (signed(self, &a), signed(self, &b));
                        format!("({a} - {b} * ({a} / {b}))")
                    }
                    7 => format!("({a} << {b})"),
                    8 => format!("{glsl}({unsigned}({a}) >> {b})"),
                    9 => format!("({} >> {b})", signed(self, &a)),
                    10 => format!("({a} & {b})"),
                    11 => format!("({a} | {b})"),
                    12 => format!("({a} ^ {b})"),
                    _ => return Err(format!("unknown operation {op}")),
                };
                self.wrap(ty, expr)
            }
            _ => return Err(format!("unknown operation {op}")),
        })
    }

    fn compare(&mut self, predicate: u32, ty: TypeId, a: String, b: String) -> Res<String> {
        let Some((kind, count)) = self.shape(ty) else {
            // Pointers
            return Ok(format!(
                "({a} {} {b})",
                if predicate == 32 { "==" } else { "!=" }
            ));
        };
        let result = Self::glsl_type((Kind::Bool, count))?;
        let (a, b) = match (predicate, kind) {
            (0, _) => return Ok(format!("{result}(false)")),
            (15, _) => return Ok(format!("{result}(true)")),
            // Whether either is not a number. Shaders are usually compiled with
            // the assumption that this doesn't happen.
            (7, _) => return Ok(format!("{result}(true)")),
            (8, _) => return Ok(format!("{result}(false)")),
            (34..=37, _) => {
                let unsigned = Self::unsigned_type(count);
                (format!("{unsigned}({a})"), format!("{unsigned}({b})"))
            }
            (38..=41, _) => (self.sign_extend(ty, a), self.sign_extend(ty, b)),
            _ => (a, b),
        };
        let (operator, function) = match predicate {
            1 | 9 | 32 => ("==", "equal"),
            2 | 10 | 34 | 38 => (">", "greaterThan"),
            3 | 11 | 35 | 39 => (">=", "greaterThanEqual"),
            4 | 12 | 36 | 40 => ("<", "lessThan"),
            5 | 13 | 37 | 41 => ("<=", "lessThanEqual"),
            6 | 14 | 33 => ("!=", "notEqual"),
            _ => return Err(format!("unknown comparison {predicate}")),
        };
        Ok(if count == 1 {
            format!("({a} {operator} {b})")
        } else {
            format!("{function}({a}, {b})")
        })
    }

    fn cast(&mut self, frame: &Frame<'a>, op: u32, value: ValueId, to: TypeId) -> Res<Val> {
        let from = frame.function.values[value].ty;
        let input = self.value(frame, value)?;
        let Val::Expr(expr) = input else {
            // Pointer casts don't change anything.
            return Ok(input);
        };
        let Some(to_shape) = self.shape(to) else {
            return Err("strange cast".to_string());
        };
        let from_shape = self.shape(from).ok_or("strange cast")?;
        let glsl = Self::glsl_type(to_shape)?;
        let unsigned = Self::unsigned_type(from_shape.1);
        Ok(Val::Expr(match op {
            0 if to_shape.0 == Kind::Bool => {
                let int = Self::glsl_type((Kind::Int, to_shape.1))?;
                format!("{glsl}({expr} & {int}(1))")
            }
            0 => self.wrap(to, expr),
            1 => format!("{glsl}({expr})"),
            2 if from_shape.0 == Kind::Bool => {
                let expr = format!("(-{glsl}({expr}))");
                self.wrap(to, expr)
            }
            2 => {
                let expr = self.sign_extend(from, expr);
                self.wrap(to, expr)
            }
            3 => format!("{glsl}({unsigned}({expr}))"),
            4 => {
                let expr = format!("{glsl}({expr})");
                self.wrap(to, expr)
            }
            5 if from_shape.0 == Kind::Bool => format!("{glsl}({expr})"),
            5 => format!("{glsl}({unsigned}({expr}))"),
            6 => {
                let expr = self.sign_extend(from, expr);
                format!("{glsl}({expr})")
            }
            7 | 8 => expr,
            11 if from_shape == to_shape => expr,
            11 if from_shape.1 == to_shape.1 && self.size(from) == 4 * from_shape.1 as u32 => {
                match to_shape.0 {
                    Kind::Float => format!("intBitsToFloat({expr})"),
                    _ => format!("floatBitsToInt({expr})"),
                }
            }
            _ => return Err(format!("unsupported cast {op}")),
        }))
    }

    fn instruction(&mut self, frame: &Frame<'a>, instruction: &'a Instruction) -> Res<Option<Val>> {
        let ty = instruction.ty;
        let type_of = |id: ValueId| frame.function.values[id].ty;
        let single = |shape: Option<(Kind, usize)>| shape.is_some_and(|(_, count)| count == 1);
        Ok(Some(match &instruction.op {
            &Op::Binary(op, a, b) => {
                let (a, b) = (self.expr(frame, a)?, self.expr(frame, b)?);
                Val::Expr(self.binary(op, ty, a, b)?)
            }
            &Op::Negate(a) => Val::Expr(format!("(-{})", self.expr(frame, a)?)),
            &Op::Cast(op, value) => self.cast(frame, op, value, ty)?,
            Op::Gep {
                source_type,
                base,
                indexes,
            } => self.gep(frame, *source_type, *base, indexes)?,
            &Op::Copy(value) => self.value(frame, value)?,
            &Op::Select(condition, a, b) => {
                let condition_ty = type_of(condition);
                let condition = self.expr(frame, condition)?;
                let (a, b) = (self.value(frame, a)?, self.value(frame, b)?);
                fn choose(condition: &str, a: Val, b: Val) -> Val {
                    match (a, b) {
                        (Val::Expr(a), Val::Expr(b)) => {
                            Val::Expr(format!("({condition} ? {a} : {b})"))
                        }
                        (Val::Pointer(base, a), Val::Pointer(other, b)) => Val::Pointer(
                            if base == Base::Unknown { other } else { base },
                            format!("({condition} ? {a} : {b})"),
                        ),
                        (Val::Aggregate(a), Val::Aggregate(b)) => Val::Aggregate(
                            a.into_iter()
                                .zip(b)
                                .map(|(a, b)| choose(condition, a, b))
                                .collect(),
                        ),
                        (a, _) => a,
                    }
                }
                if single(self.shape(condition_ty)) {
                    choose(&condition, a, b)
                } else {
                    let (Val::Expr(a), Val::Expr(b), Some(shape)) = (a, b, self.shape(ty)) else {
                        return Err("strange select".to_string());
                    };
                    let parts: Vec<String> = COMPONENTS[..shape.1]
                        .iter()
                        .map(|c| format!("{condition}.{c} ? {a}.{c} : {b}.{c}"))
                        .collect();
                    Val::Expr(format!("{}({})", Self::glsl_type(shape)?, parts.join(", ")))
                }
            }
            &Op::ExtractElement(vector, index) => {
                let vector = self.expr(frame, vector)?;
                Val::Expr(match constant_int(&frame.function.values, index) {
                    Some(index) => {
                        let component = COMPONENTS.get(index as usize).ok_or("bad index")?;
                        format!("{vector}.{component}")
                    }
                    None => format!("{vector}[{}]", self.expr(frame, index)?),
                })
            }
            &Op::InsertElement(vector, element, index) => {
                let Val::Expr(target) = self.instruction_name(frame, instruction.result.unwrap(), ty)?
                else {
                    return Err("strange vector".to_string());
                };
                let vector = self.expr(frame, vector)?;
                let element = self.expr(frame, element)?;
                self.line(format!("{target} = {vector};"));
                let index = match constant_int(&frame.function.values, index) {
                    Some(index) => index.to_string(),
                    None => self.expr(frame, index)?,
                };
                self.line(format!("{target}[{index}] = {element};"));
                Val::Expr(target)
            }
            &Op::Shuffle(a, b, mask) => {
                let Some((_, count)) = self.shape(type_of(a)) else {
                    return Err("strange vector".to_string());
                };
                let (a, b) = (self.expr(frame, a)?, self.expr(frame, b)?);
                let shape = self.shape(ty).ok_or("strange vector")?;
                let indexes: Vec<Option<usize>> = match &frame.function.values[mask].value {
                    Value::Constant(Constant::Data(items)) => {
                        items.iter().map(|&i| Some(i as u32 as usize)).collect()
                    }
                    Value::Constant(Constant::Aggregate(items)) => items
                        .iter()
                        .map(|&i| match frame.function.values[i].value {
                            Value::Constant(Constant::Undef) => None,
                            _ => constant_int(&frame.function.values, i).map(|i| i as usize),
                        })
                        .collect(),
                    _ => vec![Some(0); shape.1],
                };
                // Swizzle if possible, because that's easier to read.
                let swizzle = |from: usize| -> Option<String> {
                    indexes
                        .iter()
                        .map(|&i| COMPONENTS.get(i.unwrap_or(from).checked_sub(from)?).copied())
                        .collect()
                };
                if let Some(swizzle) = swizzle(0).filter(|_| {
                    indexes.iter().all(|&i| i.unwrap_or(0) < count) && count > 1
                }) {
                    Val::Expr(format!("{a}.{swizzle}"))
                } else {
                    let parts: Vec<String> = indexes
                        .iter()
                        .map(|&i| match i {
                            Some(i) if i >= count => format!("{b}.{}", COMPONENTS[i - count]),
                            i => format!("{a}.{}", COMPONENTS[i.unwrap_or(0)]),
                        })
                        .collect();
                    Val::Expr(format!("{}({})", Self::glsl_type(shape)?, parts.join(", ")))
                }
            }
            &Op::Compare(predicate, a, b) => {
                let ty = type_of(a);
                let (a, b) = (self.expr(frame, a)?, self.expr(frame, b)?);
                Val::Expr(self.compare(predicate, ty, a, b)?)
            }
            &Op::Alloca(inner) => {
                let id = instruction.result.unwrap();
                let base = frame.bases[&id];
                let Base::Memory(index) = base else {
                    return Err("strange variable".to_string());
                };
                let words = self.size(inner).div_ceil(4).max(1);
                writeln!(
                    self.declarations,
                    "uint {}mem_{index}[{words}];",
                    self.stage_prefix
                )
                .unwrap();
                Val::Pointer(base, "0".to_string())
            }
            &Op::Load(pointer) => {
                let Val::Pointer(base, offset) = self.value(frame, pointer)? else {
                    return Err("expected a pointer".to_string());
                };
                self.load(base, &offset, ty)?
            }
            &Op::Store(pointer, value) => {
                let Val::Pointer(base, offset) = self.value(frame, pointer)? else {
                    return Err("expected a pointer".to_string());
                };
                let ty = type_of(value);
                let value = self.value(frame, value)?;
                self.store(base, &offset, ty, &value)?;
                return Ok(None);
            }
            Op::ExtractValue(aggregate, path) => {
                let mut value = self.value(frame, *aggregate)?;
                for &i in path {
                    value = match value {
                        Val::Aggregate(mut items) if i < items.len() => items.swap_remove(i),
                        _ => return Err("bad index".to_string()),
                    };
                }
                value
            }
            Op::InsertValue(aggregate, value, path) => {
                let mut res = self.value(frame, *aggregate)?;
                let value = self.value(frame, *value)?;
                let mut place = &mut res;
                for &i in path {
                    place = match place {
                        Val::Aggregate(items) if i < items.len() => &mut items[i],
                        _ => return Err("bad index".to_string()),
                    };
                }
                *place = value;
                res
            }
            Op::Call(callee, args) => return self.call(frame, *callee, args, ty),
            // These are dealt with elsewhere.
            _ => return Ok(None),
        }))
    }

    fn call(
        &mut self,
        frame: &Frame<'a>,
        callee: ValueId,
        args: &[ValueId],
        ty: TypeId,
    ) -> Res<Option<Val>> {
        let Value::Function(index) = frame.function.values[callee].value else {
            return Err("function pointers aren't supported".to_string());
        };
        let function = &self.module.functions[index];
        if !function.is_declaration {
            let args = args
                .iter()
                .map(|&arg| self.value(frame, arg))
                .collect::<Res<_>>()?;
            return self.inline(function, args);
        }
        let name = function.name.as_str();
        if ["llvm.dbg", "llvm.lifetime", "llvm.assume", "llvm.experimental"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            return Ok(None);
        }
        if name.starts_with("llvm.memcpy") || name.starts_with("llvm.memmove") {
            let (to, from) = (self.value(frame, args[0])?, self.value(frame, args[1])?);
            let size = constant_int(&frame.function.values, args[2]).ok_or("strange memcpy")?;
            let (Val::Pointer(to, to_offset), Val::Pointer(from, from_offset)) = (to, from) else {
                return Err("strange memcpy".to_string());
            };
            self.check_writable(to)?;
            for i in 0..(size as u32).div_ceil(4) {
                let source = self.word(from, &Self::add_offset(&from_offset, i * 4))?;
                let target = self.word(to, &Self::add_offset(&to_offset, i * 4))?;
                self.line(format!("{target} = {source};"));
            }
            return Ok(None);
        }
        if name.starts_with("llvm.memset") {
            let to = self.value(frame, args[0])?;
            let size = constant_int(&frame.function.values, args[2]).ok_or("strange memset")?;
            let byte = constant_int(&frame.function.values, args[1]).ok_or("strange memset")?;
            let Val::Pointer(to, offset) = to else {
                return Err("strange memset".to_string());
            };
            self.check_writable(to)?;
            let word = u32::from_le_bytes([byte as u8; 4]);
            for i in 0..(size as u32).div_ceil(4) {
                let target = self.word(to, &Self::add_offset(&offset, i * 4))?;
                self.line(format!("{target} = {word}u;"));
            }
            return Ok(None);
        }
        let Some(short_name) = name.strip_prefix("air.").or(name.strip_prefix("llvm.")) else {
            return Err(format!("function {name} is missing"));
        };
        if short_name == "wg.barrier" || short_name.starts_with("atomic.fence") {
            self.line("memoryBarrier();");
            if short_name == "wg.barrier" {
                self.line("barrier();");
            }
            return Ok(None);
        }
        if let Some(name) = short_name.strip_prefix("atomic.") {
            return self.atomic_call(frame, name, args, ty);
        }
        if short_name.contains("_texture_") || short_name.contains("_depth_") {
            return self.texture_call(frame, short_name, args, ty).map(Some);
        }
        self.math_call(frame, short_name, args, ty)
    }

    /// Names look like "global.add.u.i32" or "local.cmpxchg.weak.i32".
    fn atomic_call(
        &mut self,
        frame: &Frame<'a>,
        name: &str,
        args: &[ValueId],
        ty: TypeId,
    ) -> Res<Option<Val>> {
        let Val::Pointer(base, offset) = self.value(frame, args[0])? else {
            return Err("strange atomic".to_string());
        };
        let word = self.word(base, &offset)?;
        let parts: Vec<&str> = name.split('.').collect();
        let operation = *parts.get(1).unwrap_or(&"");
        let is_float = parts.last() == Some(&"f32");
        let is_signed = parts.contains(&"s");
        let read = |word: &str| {
            if is_float {
                format!("uintBitsToFloat({word})")
            } else {
                format!("int({word})")
            }
        };
        if operation == "load" {
            return Ok(Some(Val::Expr(read(&word))));
        }
        self.check_writable(base)?;
        self.memory_count += 1;
        let result = format!("atomic_{}", self.memory_count);
        if operation == "cmpxchg" {
            let Val::Pointer(expected, expected_offset) = self.value(frame, args[1])? else {
                return Err("strange atomic".to_string());
            };
            let expected = self.word(expected, &expected_offset)?;
            let new = self.expr(frame, args[2])?;
            self.line(format!(
                "uint {result} = atomicCompSwap({word}, {expected}, uint({new}));"
            ));
            self.line(format!("bool {result}_ok = {result} == {expected};"));
            self.line(format!("{expected} = {result};"));
            return Ok(Some(Val::Expr(format!("{result}_ok"))));
        }
        let value = self.expr(frame, args[1])?;
        if operation == "store" || operation == "xchg" {
            let value = if is_float {
                format!("floatBitsToUint({value})")
            } else {
                format!("uint({value})")
            };
            self.line(format!("uint {result} = atomicExchange({word}, {value});"));
            let has_result = !matches!(self.ty(ty), Type::Void);
            return Ok(has_result.then(|| Val::Expr(read(&result))));
        }
        let combine = |old: &str| -> Res<String> {
            Ok(match operation {
                "add" => format!("{old} + {value}"),
                "sub" => format!("{old} - {value}"),
                "min" | "max" => format!("{operation}({old}, {value})"),
                _ => return Err(format!("atomic function {name} isn't supported yet")),
            })
        };
        if is_float || is_signed && matches!(operation, "min" | "max") {
            // OpenGL only has this for unsigned numbers.
            let new = combine(&read(&result))?;
            let new = if is_float {
                format!("floatBitsToUint({new})")
            } else {
                format!("uint({new})")
            };
            self.line(format!("uint {result} = {word};"));
            self.line(format!(
                "for (uint n = 0u; n < 1000u; n++) {{ uint seen = atomicCompSwap({word}, {result}, \
                 {new}); if (seen == {result}) break; {result} = seen; }}"
            ));
            return Ok(Some(Val::Expr(read(&result))));
        }
        let (function, value) = match operation {
            "add" => ("Add", format!("uint({value})")),
            "sub" => ("Add", format!("uint(-({value}))")),
            "and" => ("And", format!("uint({value})")),
            "or" => ("Or", format!("uint({value})")),
            "xor" => ("Xor", format!("uint({value})")),
            "min" | "umin" => ("Min", format!("uint({value})")),
            "max" | "umax" => ("Max", format!("uint({value})")),
            _ => return Err(format!("atomic function {name} isn't supported yet")),
        };
        self.line(format!("uint {result} = atomic{function}({word}, {value});"));
        Ok(Some(Val::Expr(read(&result))))
    }

    fn math_call(
        &mut self,
        frame: &Frame<'a>,
        name: &str,
        args: &[ValueId],
        ty: TypeId,
    ) -> Res<Option<Val>> {
        // Names look like "air.fast_pow.v3f32" or "air.max.s.i32".
        let mut parts = name.split('.');
        let first = parts.next().unwrap();
        let first = first.strip_prefix("fast_").unwrap_or(first);
        let is_unsigned = parts.clone().any(|part| part == "u");
        if first == "discard_fragment" {
            self.line("discard;");
            return Ok(None);
        }
        let mut exprs = Vec::new();
        for &arg in args {
            exprs.push(match self.value(frame, arg)? {
                Val::Expr(expr) => expr,
                _ => return Err(format!("unsupported function {name}")),
            });
        }
        if first == "convert" {
            // air.convert.<to kind>.<to type>.<from kind>.<from type>
            let to_kind = parts.next().unwrap_or("");
            parts.next();
            let from_kind = parts.next().unwrap_or("");
            let op = match (to_kind, from_kind) {
                ("f", "f") => 7,
                ("f", "u") => 5,
                ("f", _) => 6,
                ("u", "f") => 3,
                (_, "f") => 4,
                (_, "u") => 1,
                _ => 2,
            };
            // Integers can also become narrower.
            let from_ty = frame.function.values[args[0]].ty;
            let op = if matches!(op, 1 | 2) && self.int_width(ty) < self.int_width(from_ty) {
                0
            } else {
                op
            };
            return self.cast(frame, op, args[0], ty).map(Some);
        }
        let Some(shape) = self.shape(ty) else {
            // Barriers and the like
            log!("Warning: ignoring shader function {}", name);
            return Ok(None);
        };
        let glsl = Self::glsl_type(shape)?;
        let a = exprs.first().cloned().unwrap_or_default();
        let b = exprs.get(1).cloned().unwrap_or_default();
        let c = exprs.get(2).cloned().unwrap_or_default();
        let is_float = shape.0 == Kind::Float;
        let unsigned = Self::unsigned_type(shape.1);
        let all = exprs.join(", ");
        let ty0 = args.first().map(|&arg| frame.function.values[arg].ty);
        let res = match first {
            "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "sinh" | "cosh" | "tanh"
            | "asinh" | "acosh" | "atanh" | "exp" | "exp2" | "log" | "log2" | "floor" | "ceil"
            | "trunc" | "round" | "fract" | "dot" | "cross" | "length" | "distance"
            | "normalize" | "reflect" | "refract" | "faceforward" | "step" | "smoothstep"
            | "sign" | "radians" | "degrees" => format!("{first}({all})"),
            "fabs" => format!("abs({a})"),
            "abs" if is_float || !is_unsigned => format!("abs({a})"),
            "abs" => a,
            "atan" | "atan2" => format!("atan({all})"),
            "rsqrt" => format!("inversesqrt({a})"),
            "rint" | "roundeven" => format!("roundEven({a})"),
            "pow" => format!("pow({a}, {b})"),
            "powr" => format!("pow({a}, {b})"),
            "exp10" => format!("pow({glsl}(10.0), {a})"),
            "log10" => format!("(log({a}) * 0.4342944819)"),
            "fma" | "fmuladd" | "mad" => format!("({a} * {b} + {c})"),
            "fmod" => format!("({a} - {b} * trunc({a} / {b}))"),
            "mix" => format!("mix({all})"),
            "clamp" | "fclamp" if !is_unsigned => format!("clamp({all})"),
            "clamp" => format!("{glsl}(clamp({unsigned}({a}), {unsigned}({b}), {unsigned}({c})))"),
            "saturate" => format!("clamp({a}, 0.0, 1.0)"),
            "copysign" => format!("(abs({a}) * mix({glsl}(1.0), {glsl}(-1.0), lessThan({b}, {glsl}(0.0))))"),
            "fmin" | "minnum" => format!("min({a}, {b})"),
            "fmax" | "maxnum" => format!("max({a}, {b})"),
            "fmin3" | "min3" => format!("min(min({a}, {b}), {c})"),
            "fmax3" | "max3" => format!("max(max({a}, {b}), {c})"),
            "min" | "max" | "umin" | "umax" | "smin" | "smax" => {
                let function = &first[first.len() - 3..];
                if is_unsigned || first.starts_with('u') {
                    format!("{glsl}({function}({unsigned}({a}), {unsigned}({b})))")
                } else {
                    let (a, b) = (self.sign_extend(ty, a), self.sign_extend(ty, b));
                    let expr = format!("{function}({a}, {b})");
                    self.wrap(ty, expr)
                }
            }
            "dfdx" => format!("dFdx({a})"),
            "dfdy" => format!("dFdy({a})"),
            "fwidth" => format!("fwidth({a})"),
            // Whether all or any components are true. The argument might be a
            // vector of integers.
            "all" | "any" => {
                let count = ty0
                    .and_then(|ty| self.shape(ty))
                    .ok_or("strange operand")?
                    .1;
                if count == 1 {
                    format!("{glsl}({a})")
                } else {
                    let bools = Self::glsl_type((Kind::Bool, count))?;
                    format!("{glsl}({first}({bools}({a})))")
                }
            }
            "isnan" | "isinf" => format!("{glsl}({first}({a}))"),
            "isfinite" => format!("{glsl}(true)"),
            "select" => return Err("unsupported function select".to_string()),
            "simd_group_barrier" | "wg" => return Ok(None),
            _ => return Err(format!("shader function {name} isn't supported yet")),
        };
        Ok(Some(Val::Expr(res)))
    }

    fn texture_call(
        &mut self,
        frame: &Frame<'a>,
        name: &str,
        args: &[ValueId],
        ty: TypeId,
    ) -> Res<Val> {
        let base = name.split('.').next().unwrap();
        let (operation, rest) = match base.find("_texture_").or(base.find("_depth_")) {
            Some(position) => (&base[..position], &base[position + 1..]),
            None => return Err(format!("unsupported function {name}")),
        };
        let is_depth = rest.starts_with("depth");
        let shape = rest.split_once('_').map_or("", |(_, shape)| shape);
        let (shape, grad) = match shape.strip_suffix("_grad") {
            Some(shape) => (shape, true),
            None => (shape, false),
        };
        let dimension = match shape {
            "1d" => Dimension::D1,
            "2d" => Dimension::D2,
            "2d_array" => Dimension::D2Array,
            "3d" => Dimension::D3,
            "cube" => Dimension::Cube,
            "cube_array" => Dimension::CubeArray,
            _ => return Err(format!("textures of type {shape} aren't supported yet")),
        };
        // Textures and samplers come first, then everything else.
        let mut texture = None;
        let mut sampler = SamplerRef::None;
        let mut floats: Vec<(String, usize)> = Vec::new();
        let mut ints: Vec<(String, usize)> = Vec::new();
        let mut bools: Vec<bool> = Vec::new();
        for &arg in args {
            let arg_ty = frame.function.values[arg].ty;
            match self.value(frame, arg)? {
                Val::Pointer(Base::Texture(index), _) => texture = Some(index),
                Val::Pointer(Base::Sampler(found), _) => sampler = found,
                Val::Pointer(..) => return Err("texture from an unknown place".to_string()),
                Val::Expr(expr) => match self.shape(arg_ty) {
                    Some((Kind::Float, count)) => floats.push((expr, count)),
                    Some((Kind::Int, count)) => ints.push((expr, count)),
                    _ => bools
                        .push(constant_int(&frame.function.values, arg).is_some_and(|b| b & 1 != 0)),
                },
                _ => return Err("strange texture argument".to_string()),
            }
        }
        let texture = texture.ok_or("no texture")?;
        let compare = operation.ends_with("_compare");
        // Something like "read_texture_2d.u.v4i32"
        let is_int = name.contains("i32") || name.contains("i16");
        let kind = match (is_int, name.contains(".u.")) {
            (false, _) => TextureKind::Float,
            (true, true) => TextureKind::Uint,
            (true, false) => TextureKind::Int,
        };
        let use_ = TextureUse {
            texture,
            sampler,
            dimension,
            compare,
            kind,
        };
        if operation == "write" {
            if self.stage != Stage::Compute {
                return Err("vertex and fragment shaders can't write to textures yet".to_string());
            }
            let coordinates = ints.remove(0).0;
            let coordinates = match dimension {
                Dimension::D1 => format!("ivec2({coordinates}, 0)"),
                Dimension::D2Array => format!("ivec3({coordinates}, {})", ints.remove(0).0),
                _ => coordinates,
            };
            let color = match kind {
                TextureKind::Float => floats.first().map(|(color, _)| color.clone()),
                _ => ints
                    .iter()
                    .find(|&&(_, count)| count == 4)
                    .map(|(color, _)| format!("{}vec4({color})", kind.prefix())),
            };
            let color = color.ok_or("write without a color")?;
            let images = &mut self.result.images;
            let slot = images.iter().position(|other| *other == use_).unwrap_or_else(|| {
                images.push(use_);
                images.len() - 1
            });
            let prefix = self.stage_prefix;
            self.line(format!("imageStore({prefix}img_{slot}, {coordinates}, {color});"));
            return Ok(Val::Expr("0".to_string()));
        }
        let slot = match self.result.textures.iter().position(|other| *other == use_) {
            Some(slot) => slot,
            None => {
                self.result.textures.push(use_);
                self.result.textures.len() - 1
            }
        };
        let uniform = format!("{}tex_{slot}", self.stage_prefix);
        let is_array = matches!(dimension, Dimension::D2Array | Dimension::CubeArray);

        let color = match operation {
            "sample" | "sample_compare" => {
                if floats.is_empty() {
                    return Err("no coordinates".to_string());
                }
                let coordinates = floats.remove(0).0;
                // Offsets have more than one component, except for 1D textures,
                // so they can't be confused with the array index.
                let mut layer = None;
                if is_array {
                    let position = ints.iter().rposition(|&(_, count)| count == 1);
                    // The depth functions have another integer first.
                    let position = if ints.len() > 2 { Some(is_depth as usize) } else { position };
                    let position = position.filter(|&i| ints[i].1 == 1).unwrap_or(0);
                    layer = Some(ints.remove(position).0);
                }
                let mut coordinates = match (dimension, layer) {
                    (Dimension::D1, _) => format!("vec2({coordinates}, 0.5)"),
                    (Dimension::D2Array, Some(layer)) => format!("vec3({coordinates}, {layer})"),
                    (Dimension::CubeArray, Some(layer)) => format!("vec4({coordinates}, {layer})"),
                    _ => coordinates,
                };
                if compare {
                    let reference = floats.remove(0).0;
                    let count = dimension.coordinates().max(2) + is_array as usize + 1;
                    if count > 4 {
                        return Err("comparing cube map arrays isn't supported".to_string());
                    }
                    coordinates = format!("vec{count}({coordinates}, {reference})");
                }
                let offset = ints
                    .iter()
                    .find(|(expr, count)| {
                        *count == dimension.coordinates() && *count > 1 && *expr != format!("ivec{count}(0)")
                    })
                    .map(|(expr, _)| expr.clone())
                    .filter(|_| !matches!(dimension, Dimension::Cube | Dimension::CubeArray));
                let (function, extra) = if grad {
                    let (dx, dy) = (floats.remove(0).0, floats.remove(0).0);
                    ("textureGrad", format!(", {dx}, {dy}"))
                } else {
                    // Whether the number is a level, rather than a bias
                    let explicit = *bools.last().unwrap_or(&false);
                    let level = floats
                        .first()
                        .map_or("0.0".to_string(), |(level, _)| level.clone());
                    if explicit || self.stage == Stage::Vertex {
                        // OpenGL doesn't have this for all types.
                        if compare && dimension != Dimension::D2 {
                            ("texture", String::new())
                        } else {
                            ("textureLod", format!(", {level}"))
                        }
                    } else if matches!(level.as_str(), "0.0" | "float(0)") || compare {
                        ("texture", String::new())
                    } else {
                        // The bias comes after the offset.
                        let offset = offset
                            .as_ref()
                            .map_or(String::new(), |offset| format!(", {offset}"));
                        let function = if offset.is_empty() { "texture" } else { "textureOffset" };
                        return self.texture_result(
                            format!("{function}({uniform}, {coordinates}{offset}, {level})"),
                            ty,
                            compare,
                        );
                    }
                };
                match offset {
                    Some(offset) => {
                        format!("{function}Offset({uniform}, {coordinates}{extra}, {offset})")
                    }
                    None => format!("{function}({uniform}, {coordinates}{extra})"),
                }
            }
            "read" => {
                if ints.is_empty() {
                    return Err("no coordinates".to_string());
                }
                let coordinates = ints.remove(0).0;
                let coordinates = match dimension {
                    Dimension::D1 => format!("ivec2({coordinates}, 0)"),
                    Dimension::D2Array => format!("ivec3({coordinates}, {})", ints.remove(0).0),
                    Dimension::Cube | Dimension::CubeArray => {
                        return Err("reading cube maps isn't supported".to_string());
                    }
                    _ => coordinates,
                };
                let level = ints.first().map_or("0".to_string(), |(level, _)| level.clone());
                format!("texelFetch({uniform}, {coordinates}, {level})")
            }
            "gather" => {
                let coordinates = floats.first().ok_or("no coordinates")?.0.clone();
                format!("ip_gather({uniform}, {coordinates})")
            }
            "get_width" | "get_height" | "get_depth" | "get_array_size" => {
                let level = ints.first().map_or("0".to_string(), |(level, _)| level.clone());
                let component = match operation {
                    "get_width" => "x",
                    "get_height" => "y",
                    _ => "z",
                };
                return Ok(Val::Expr(format!(
                    "textureSize({uniform}, {level}).{component}"
                )));
            }
            _ => return Err(format!("shader function {name} isn't supported yet")),
        };
        self.texture_result(color, ty, compare)
    }
    /// Some versions of the functions return a struct, whose second item tells
    /// whether the texture was there.
    fn texture_result(&self, color: String, ty: TypeId, is_scalar: bool) -> Res<Val> {
        if let Type::Struct(fields, _) = self.ty(ty) {
            let mut res = vec![self.texture_result(color, fields[0], is_scalar)?];
            res.extend(fields[1..].iter().map(|_| Val::Expr("1".to_string())));
            return Ok(Val::Aggregate(res));
        }
        let shape = self.shape(ty).ok_or("strange texture result")?;
        let color = if shape.1 == 1 && !is_scalar {
            format!("{color}.x")
        } else {
            color
        };
        // Unsigned numbers are only told apart where it matters.
        Ok(Val::Expr(match shape.0 {
            Kind::Float => color,
            _ => format!("{}({color})", Self::glsl_type(shape)?),
        }))
    }

    /// Translate a function call by making the function part of the caller.
    fn inline(&mut self, function: &'a Function, args: Vec<Val>) -> Res<Option<Val>> {
        self.frame_count += 1;
        if self.frame_count > 500 {
            return Err("shader is too complicated".to_string());
        }
        let prefix = format!("f{}_", self.frame_count);
        let mut frame = Frame {
            function,
            prefix,
            values: HashMap::new(),
            bases: HashMap::new(),
        };
        for (i, arg) in args.into_iter().enumerate() {
            frame.values.insert(function.first_argument + i, arg);
        }

        let definitions: HashMap<ValueId, &'a Instruction> = function
            .blocks
            .iter()
            .flatten()
            .filter_map(|instruction| Some((instruction.result?, instruction)))
            .collect();
        let mut pointers: Vec<ValueId> = definitions
            .iter()
            .filter(|(_, instruction)| matches!(self.ty(instruction.ty), Type::Pointer(..)))
            .map(|(&id, _)| id)
            .collect();
        pointers.sort();
        for id in pointers {
            self.find_base(&mut frame, &definitions, id, 0);
        }

        // Result
        let Type::Function(result_ty, _) = *self.ty(function.ty) else {
            return Err("strange function".to_string());
        };
        let result = if *self.ty(result_ty) == Type::Void {
            None
        } else {
            let result = self.result_name(&frame, result_ty)?;
            self.declare(result_ty, &result)?;
            Some(result)
        };

        if let [block] = function.blocks.as_slice() {
            self.block(&mut frame, 0, block, &result, false)?;
            return Ok(result);
        }
        // The general case: a variable says which block is next.
        let state = format!("{}next", frame.prefix);
        writeln!(self.declarations, "int {state};").unwrap();
        self.line(format!("{state} = 0;"));
        let mut pending = BTreeSet::from([0]);
        let all = (0..function.blocks.len()).collect::<BTreeSet<usize>>();
        self.region(&mut frame, &result, &all, None, &mut pending)?;
        Ok(result)
    }

    /// Translate a group of basic blocks. GLSL doesn't have `goto`, so they are
    /// put in an order where control flow only ever goes forwards, and each one
    /// only runs when it's next. Loops are the exception, of course: those
    /// become a loop with a smaller group inside.
    ///
    /// `pending` are the blocks that could be next at this point. When it's
    /// clear that a block is next, there's no need for a condition. That's not
    /// just faster, it's also important for textures, because sampling them in
    /// an `if` can give strange results.
    ///
    /// `header` is where the loop starts, if this is the inside of one.
    fn region(
        &mut self,
        frame: &mut Frame<'a>,
        result: &Option<Val>,
        blocks: &BTreeSet<usize>,
        header: Option<usize>,
        pending: &mut BTreeSet<usize>,
    ) -> Res<()> {
        let function = frame.function;
        let state = format!("{}next", frame.prefix);
        for component in components(function, blocks, header) {
            let first = component[0];
            let is_loop = component.len() > 1
                || (Some(first) != header && successors(function, first).contains(&first));
            if !is_loop {
                let conditional = *pending != BTreeSet::from([first]);
                if !pending.contains(&first) {
                    // Can't be reached.
                    continue;
                }
                if conditional {
                    self.line(format!("if ({state} == {first}) {{"));
                }
                self.block(frame, first, &function.blocks[first], result, true)?;
                if conditional {
                    self.line("}");
                }
                pending.remove(&first);
                pending.extend(successors(function, first));
                continue;
            }

            let component: BTreeSet<usize> = component.into_iter().collect();
            let entries: Vec<usize> = component.intersection(pending).copied().collect();
            let &[header] = entries.as_slice() else {
                if entries.is_empty() {
                    continue;
                }
                return Err("a loop with several entrances isn't supported".to_string());
            };
            let conditional = pending.len() > 1;
            if conditional {
                self.line(format!("if ({state} == {header}) {{"));
            }
            // The limit prevents broken shaders from freezing the computer.
            self.frame_count += 1;
            let counter = format!("count_{}", self.frame_count);
            self.line(format!(
                "for (int {counter} = 0; {counter} < 65536; {counter}++) {{"
            ));
            let mut inner = BTreeSet::from([header]);
            self.region(frame, result, &component, Some(header), &mut inner)?;
            self.line(format!("if ({state} != {header}) break;"));
            self.line("}");
            if conditional {
                self.line("}");
            }
            pending.remove(&header);
            pending.extend(inner.difference(&component));
        }
        Ok(())
    }
    fn result_name(&self, frame: &Frame<'a>, ty: TypeId) -> Res<Val> {
        let frame = Frame {
            function: frame.function,
            prefix: format!("{}result", frame.prefix),
            values: HashMap::new(),
            bases: HashMap::new(),
        };
        self.instruction_name(&frame, 0, ty)
    }

    fn block(
        &mut self,
        frame: &mut Frame<'a>,
        index: usize,
        block: &'a [Instruction],
        result: &Option<Val>,
        in_loop: bool,
    ) -> Res<()> {
        for instruction in block {
            if let Some(id) = instruction.result {
                // Needs a variable, because it can be used in other blocks.
                let name = self.instruction_name(frame, id, instruction.ty)?;
                self.declare(instruction.ty, &name)?;
                if let Some(value) = self.instruction(frame, instruction)? {
                    // Doesn't need a variable. This makes the usual case, a
                    // structure in a buffer, much easier to read.
                    if let Val::Pointer(base, offset) = &value {
                        if *base != Base::Unknown && offset.parse::<u32>().is_ok() {
                            frame.values.insert(id, value);
                            continue;
                        }
                    }
                    // Pointers might only turn out to be into something known
                    // after translating.
                    self.assign(&name, &value);
                    if let (Val::Pointer(base, _), Val::Pointer(old, offset)) = (&value, &name) {
                        if *old == Base::Unknown {
                            let fixed = Val::Pointer(*base, offset.clone());
                            frame.values.insert(id, fixed);
                            continue;
                        }
                    }
                }
                frame.values.insert(id, name);
                continue;
            }
            match &instruction.op {
                Op::Return(value) => {
                    if let (Some(value), Some(result)) = (value, result) {
                        let value = self.value(frame, *value)?;
                        self.assign(result, &value);
                    }
                    if in_loop {
                        self.line(format!("{}next = -1;", frame.prefix));
                    }
                }
                Op::Unreachable => {
                    if in_loop {
                        self.line(format!("{}next = -1;", frame.prefix));
                    }
                }
                &Op::Branch(target) => self.jump(frame, index, target)?,
                &Op::BranchIf(condition, yes, no) => {
                    let condition = self.expr(frame, condition)?;
                    self.line(format!("if ({condition}) {{"));
                    self.jump(frame, index, yes)?;
                    self.line("} else {");
                    self.jump(frame, index, no)?;
                    self.line("}");
                }
                Op::Switch(value, default, cases) => {
                    let value = self.expr(frame, *value)?;
                    let mut keyword = "if";
                    for &(case, target) in cases {
                        let case = self.expr(frame, case)?;
                        self.line(format!("{keyword} ({value} == {case}) {{"));
                        self.jump(frame, index, target)?;
                        self.line("}");
                        keyword = "else if";
                    }
                    if !cases.is_empty() {
                        self.line("else {");
                    }
                    self.jump(frame, index, *default)?;
                    if !cases.is_empty() {
                        self.line("}");
                    }
                }
                _ => {
                    self.instruction(frame, instruction)?;
                }
            }
        }
        Ok(())
    }
    fn jump(&mut self, frame: &Frame<'a>, from: usize, to: usize) -> Res<()> {
        // All of these happen at the same time, so when there is more than one,
        // use temporary variables.
        let function = frame.function;
        let mut assignments = Vec::new();
        for instruction in function.blocks.get(to).ok_or("bad jump")? {
            let (Op::Phi(incoming), Some(id)) = (&instruction.op, instruction.result) else {
                break;
            };
            let Some(&(value, _)) = incoming.iter().find(|&&(_, block)| block == from) else {
                continue;
            };
            let target = self.instruction_name(frame, id, instruction.ty)?;
            let value = self.value(frame, value)?;
            assignments.push((target, value, instruction.ty));
        }
        if let [(target, value, _)] = assignments.as_slice() {
            self.assign(target, value);
        } else {
            let mut temporaries = Vec::new();
            for (i, (_, value, ty)) in assignments.iter().enumerate() {
                let temporary = self.instruction_name(
                    &Frame {
                        function,
                        prefix: format!("{}tmp{from}_{to}_", frame.prefix),
                        values: HashMap::new(),
                        bases: HashMap::new(),
                    },
                    i,
                    *ty,
                )?;
                // It's possible to jump to the same place in two ways.
                let declarations = self.declarations.clone();
                self.declare(*ty, &temporary)?;
                let added = self.declarations[declarations.len()..].to_string();
                if declarations.contains(&added) {
                    self.declarations = declarations;
                }
                self.assign(&temporary, value);
                temporaries.push(temporary);
            }
            for ((target, _, _), temporary) in assignments.iter().zip(&temporaries) {
                self.assign(target, temporary);
            }
        }
        self.line(format!("{}next = {to};", frame.prefix));
        Ok(())
    }

    // === Inputs and outputs ===

    fn argument(&mut self, ty: TypeId, node: &[Option<usize>]) -> Res<Val> {
        let module = self.module;
        let strings = metadata_strings(module, node);
        let has = |name: &str| strings.contains(&name);
        let location = metadata_after(module, node, "air.location_index").unwrap_or(0) as u32;
        let zero = "0".to_string();
        if has("air.buffer") || has("air.indirect_buffer") {
            // Threadgroup memory has the same name, but its own indexes.
            let is_shared = matches!(self.ty(ty), Type::Pointer(_, 3));
            let base = if is_shared {
                Base::Shared(location)
            } else {
                Base::Buffer(location)
            };
            return Ok(Val::Pointer(base, zero));
        }
        if has("air.texture") {
            return Ok(Val::Pointer(Base::Texture(location), zero));
        }
        if has("air.sampler") {
            return Ok(Val::Pointer(
                Base::Sampler(SamplerRef::Index(location)),
                zero,
            ));
        }
        let Some(shape) = self.shape(ty) else {
            return Err(format!("unsupported kind of argument: {strings:?}"));
        };
        let glsl = Self::glsl_type(shape)?;
        let single = |expr: &str| Val::Expr(format!("{glsl}({expr})"));
        for (name, value) in [
            ("air.thread_position_in_grid", "gl_GlobalInvocationID"),
            ("air.thread_position_in_threadgroup", "gl_LocalInvocationID"),
            ("air.threadgroup_position_in_grid", "gl_WorkGroupID"),
            ("air.threads_per_threadgroup", "gl_WorkGroupSize"),
            ("air.dispatch_threads_per_threadgroup", "gl_WorkGroupSize"),
            ("air.threadgroups_per_grid", "gl_NumWorkGroups"),
            ("air.threads_per_grid", "cs_grid"),
        ] {
            if has(name) {
                return Ok(single(&format!("{value}.{}", &"xyz"[..shape.1.min(3)])));
            }
        }
        if has("air.thread_index_in_threadgroup") {
            return Ok(single("gl_LocalInvocationIndex"));
        }
        if has("air.vertex_input") {
            let is_int = shape.0 != Kind::Float;
            self.result.attributes.insert(location, is_int);
            let glsl_type = if is_int { "ivec4" } else { "vec4" };
            let declaration = format!("layout(location = {location}) in {glsl_type} attr_{location};\n");
            if !self.declarations.contains(&declaration) {
                self.declarations.push_str(&declaration);
            }
            let swizzle = &"xyzw"[..shape.1];
            return Ok(single(&format!("attr_{location}.{swizzle}")));
        }
        if has("air.fragment_input") {
            let name = strings
                .iter()
                .skip_while(|&&string| string != "air.fragment_input")
                .nth(1)
                .ok_or("input without a name")?;
            let name = varying_name(name);
            let qualifier = if shape.0 != Kind::Float || has("air.flat") {
                "flat "
            } else if has("air.no_perspective") {
                "noperspective "
            } else {
                ""
            };
            let varying = Varying {
                glsl_type: glsl.to_string(),
                qualifier,
            };
            self.result.varyings.insert(name.clone(), varying);
            return Ok(Val::Expr(name));
        }
        if has("air.vertex_id") {
            return Ok(single("gl_VertexID"));
        }
        if has("air.instance_id") {
            return Ok(single("(gl_InstanceID + vs_base_instance)"));
        }
        if has("air.base_instance") {
            return Ok(single("vs_base_instance"));
        }
        if has("air.position") {
            // The vertical flip already happened. What's in w is the inverse of
            // what it is in Metal... which is also what it is in OpenGL.
            return Ok(Val::Expr(format!(
                "gl_FragCoord.{}",
                &"xyzw"[..shape.1]
            )));
        }
        if has("air.front_facing") {
            // Flipping the image also swaps front and back, but that is taken
            // care of when setting which one is which.
            return Ok(single("gl_FrontFacing"));
        }
        if has("air.point_coord") {
            return Ok(single("gl_PointCoord"));
        }
        if has("air.sample_id") || has("air.viewport_array_index") {
            return Ok(self.zero(ty));
        }
        Err(format!("unsupported kind of argument: {strings:?}"))
    }

    fn output(&mut self, ty: TypeId, node: &[Option<usize>], value: &Val) -> Res<()> {
        let strings = metadata_strings(self.module, node);
        let has = |name: &str| strings.contains(&name);
        let Val::Expr(expr) = value else {
            return Err(format!("unsupported kind of output: {strings:?}"));
        };
        let shape = self.shape(ty).ok_or("strange output")?;
        let glsl = Self::glsl_type(shape)?;
        if has("air.position") {
            // Depth goes from 0 to 1 in Metal, and from -1 to 1 in OpenGL.
            self.line(format!(
                "gl_Position = vec4({expr}.x, -{expr}.y, {expr}.z * 2.0 - {expr}.w, {expr}.w);"
            ));
        } else if has("air.vertex_output") {
            let name = strings
                .iter()
                .skip_while(|&&string| string != "air.vertex_output")
                .nth(1)
                .ok_or("output without a name")?;
            self.outputs.push((varying_name(name), expr.clone()));
            self.result.varyings.insert(
                varying_name(name),
                Varying {
                    glsl_type: glsl.to_string(),
                    qualifier: "",
                },
            );
        } else if has("air.point_size") {
            self.line(format!("gl_PointSize = {expr};"));
        } else if has("air.render_target") {
            let index = metadata_after(self.module, node, "air.render_target").unwrap_or(0);
            if shape.0 != Kind::Float {
                return Err("integer colors aren't supported yet".to_string());
            }
            writeln!(
                self.declarations,
                "layout(location = {index}) out vec4 color_{index};"
            )
            .unwrap();
            let zeroes = ", 0.0".repeat(4 - shape.1);
            self.line(format!("color_{index} = vec4({expr}{zeroes});"));
        } else if has("air.depth") {
            self.line(format!("gl_FragDepth = {expr};"));
        } else {
            log!("Warning: ignoring shader output {:?}", strings);
        }
        Ok(())
    }

    fn run(
        &mut self,
        function: &'a Function,
        inputs: Option<usize>,
        outputs: Option<usize>,
        required_varyings: &BTreeMap<String, Varying>,
    ) -> Res<Translated> {
        let module = self.module;
        let Type::Function(result_ty, params) = self.ty(function.ty) else {
            return Err("strange function".to_string());
        };
        let mut args: Vec<Option<Val>> = vec![None; params.len()];
        for &input in module.metadata_node(inputs) {
            let node = module.metadata_node(input);
            let Some(index) = node.first().and_then(|&id| module.metadata_int(id)) else {
                continue;
            };
            let index = index as usize;
            let &ty = params.get(index).ok_or("too many arguments")?;
            args[index] = Some(self.argument(ty, node)?);
        }
        let args = args
            .into_iter()
            .zip(params)
            .map(|(arg, &ty)| arg.unwrap_or_else(|| self.zero(ty)))
            .collect();
        // Declarations so far have to be outside of main().
        let mut outside = std::mem::take(&mut self.declarations);
        let result = self.inline(function, args)?;
        let locals = std::mem::take(&mut self.declarations);

        let output_nodes = module.metadata_node(outputs);
        if let Some(result) = &result {
            // It's either a struct or a single value.
            match (self.ty(*result_ty), result) {
                (Type::Struct(fields, _), Val::Aggregate(items)) => {
                    for ((&ty, item), &node) in fields.iter().zip(items).zip(output_nodes) {
                        self.output(ty, module.metadata_node(node), item)?;
                    }
                }
                _ => {
                    if let Some(&node) = output_nodes.first() {
                        self.output(*result_ty, module.metadata_node(node), result)?;
                    }
                }
            }
        }
        outside.push_str(&self.declarations);

        let direction = match self.stage {
            Stage::Vertex => "out",
            _ => "in",
        };
        if self.stage == Stage::Vertex {
            // Both sides have to agree. Metal allows for unused outputs.
            for (name, varying) in required_varyings {
                let Varying {
                    glsl_type,
                    qualifier,
                } = varying;
                writeln!(outside, "{qualifier}out {glsl_type} {name};").unwrap();
                match self.outputs.iter().find(|(output, _)| output == name) {
                    Some((_, value))
                        if self.result.varyings[name].glsl_type == varying.glsl_type =>
                    {
                        let line = format!("{name} = {value};");
                        self.line(line);
                    }
                    _ => self.line(format!("{name} = {glsl_type}(0);")),
                }
            }
        } else {
            for (name, varying) in &self.result.varyings {
                let Varying {
                    glsl_type,
                    qualifier,
                } = varying;
                writeln!(outside, "{qualifier}{direction} {glsl_type} {name};").unwrap();
            }
        }

        let prefix = self.stage_prefix;
        let is_compute = self.stage == Stage::Compute;
        for (binding, index) in self.result.buffers.iter().enumerate() {
            if is_compute {
                writeln!(
                    outside,
                    "layout(std430, binding = {binding}) buffer {prefix}block_{index} \
                     {{ uint {prefix}buf_{index}[]; }};"
                )
                .unwrap();
            } else {
                writeln!(outside, "uniform usamplerBuffer {prefix}buf_{index};").unwrap();
            }
            writeln!(outside, "uniform int {prefix}off_{index};").unwrap();
        }
        for (i, texture) in self.result.textures.iter().enumerate() {
            writeln!(outside, "uniform {} {prefix}tex_{i};", texture.glsl()).unwrap();
        }
        for index in &self.result.shared {
            writeln!(outside, "shared uint {prefix}shared_{index}[SHARED_SIZE_{index}];").unwrap();
        }
        for (i, image) in self.result.images.iter().enumerate() {
            let TextureUse { dimension, kind, .. } = image;
            writeln!(
                outside,
                "layout(binding = {i}) writeonly uniform {}image{} {prefix}img_{i};",
                kind.prefix(),
                dimension.glsl()
            )
            .unwrap();
        }
        if self.stage == Stage::Vertex {
            outside.push_str("uniform int vs_base_instance;\n");
        }
        for &id in &self.globals {
            if self.global_base(id) != Base::Global(id) {
                continue;
            }
            let words = self.global_words(id);
            let count = words.len().max(1);
            if matches!(self.module.values[id].value, Value::Global { addr_space: 3, .. }) {
                writeln!(outside, "shared uint {prefix}table_{id}[{count}];").unwrap();
                continue;
            }
            let words: Vec<String> = words.iter().map(|word| format!("{word}u")).collect();
            writeln!(
                outside,
                "const uint {prefix}table_{id}[{count}] = uint[{count}]({});",
                if words.is_empty() {
                    "0u".to_string()
                } else {
                    words.join(", ")
                }
            )
            .unwrap();
        }

        self.result.source = format!(
            "#version {} core\n{}{HELPERS}{outside}void main() {{\n{locals}{}}}\n",
            if is_compute { "430" } else { "330" },
            if is_compute {
                "layout(LOCAL_SIZE) in;\nuniform uvec3 cs_grid;\n"
            } else if self
                .result
                .textures
                .iter()
                .any(|texture| texture.dimension == Dimension::CubeArray)
            {
                "#extension GL_ARB_texture_cube_map_array : require\n"
            } else {
                ""
            },
            self.body
        );
        Ok(std::mem::take(&mut self.result))
    }
}

pub(super) const HELPERS: &str = "\
float ip_half(uint h) {
    uint e = h >> 10 & 31u, m = h & 1023u;
    float r = e == 0u ? float(m) / 16777216.0
        : uintBitsToFloat((e == 31u ? 255u : e + 112u) << 23 | m << 13);
    return (h & 32768u) != 0u ? -r : r;
}
uint ip_to_half(float f) {
    uint b = floatBitsToUint(f), s = b >> 16 & 32768u;
    int e = int(b >> 23 & 255u) - 112;
    uint m = b & 8388607u;
    if (e <= 0) return s | uint(abs(f) * 16777216.0 + 0.5);
    if (e >= 31) return s | 31744u | (e == 143 && m != 0u ? 512u : 0u);
    return (s | uint(e) << 10 | m >> 13) + (m >> 12 & 1u);
}
vec4 ip_gather(sampler2D s, vec2 p) {
    ivec2 z = textureSize(s, 0), a = ivec2(floor(p * vec2(z) - 0.5));
    ivec2 lo = clamp(a, ivec2(0), z - 1), hi = clamp(a + 1, ivec2(0), z - 1);
    return vec4(texelFetch(s, ivec2(lo.x, hi.y), 0).x, texelFetch(s, hi, 0).x,
        texelFetch(s, ivec2(hi.x, lo.y), 0).x, texelFetch(s, lo, 0).x);
}
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves() {
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0xc000), -2.0);
        assert_eq!(half_to_f32(0x3555), 0.333_251_95);
        assert_eq!(half_to_f32(0x0001), 1.0 / 16777216.0);
        assert!(half_to_f32(0x7c00).is_infinite());
    }

    /// For development: translate everything in the file given by an environment
    /// variable.
    #[test]
    fn translate_file() {
        let Ok(path) = std::env::var("METALLIB") else {
            return;
        };
        let data = std::fs::read(path).unwrap();
        for entry in crate::metal::metallib::parse(&data).unwrap() {
            println!("=== {} {:?}", entry.name, entry.stage);
            let module = crate::metal::bitcode::parse(&entry.code).unwrap();
            let constants = FunctionConstants::default();
            match translate(&module, &entry.name, entry.stage, &BTreeMap::new(), &constants) {
                Ok(translated) => println!("{}\n{:?}", translated.source, translated.textures),
                Err(e) => println!("ERROR {e}"),
            }
        }
    }

    /// These were made with Apple's compiler.
    #[test]
    fn compiled_shaders() {
        let data = include_bytes!("../../tests/metal/shaders.metallib");
        let mut constants = FunctionConstants::default();
        constants.by_index.insert(1, 77);
        let mut sources = HashMap::new();
        for entry in crate::metal::metallib::parse(data).unwrap() {
            let module = crate::metal::bitcode::parse(&entry.code).unwrap();
            let varyings = BTreeMap::new();
            let result = translate(&module, &entry.name, entry.stage, &varyings, &constants);
            sources.insert(entry.name, result.unwrap());
        }
        assert_eq!(sources.len(), 7);
        assert_eq!(sources["move"].written_buffers, BTreeSet::from([0]));
        assert_eq!(sources["paint"].images.len(), 1);
        assert_eq!(sources["sum"].shared, BTreeSet::from([0]));
        assert!(sources["full_fragment"].source.contains("uint[1](77u)"));
    }

    #[test]
    fn literals() {
        assert_eq!(float_literal(1.0), "1.0");
        assert_eq!(float_literal(-0.5), "(-0.5)");
        assert_eq!(float_literal(1e-20), "1e-20");
    }
}
