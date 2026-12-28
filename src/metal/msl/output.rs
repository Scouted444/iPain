/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Turning the syntax tree into GLSL.
//!
//! The same decisions as in [super::super::translate] apply. Everything that has
//! a name gets a prefix, so that there are no conflicts with GLSL.

use super::super::translate::{
    float_literal, varying_name, Dimension, SamplerRef, TextureUse, Translated, Varying, HELPERS,
};
use super::super::metallib::Stage;
use super::lexer::integer_operation;
use super::parser::*;
use super::types::*;
use super::{FunctionConstants, Res};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::rc::Rc;

/// Something that a name stands for
#[derive(Clone)]
pub(super) struct Binding {
    ex: Ex,
}

pub(super) struct Output<'a> {
    tree: &'a Tree,
    constants: &'a FunctionConstants,
    pub(super) stage: Stage,
    pub(super) prefix: &'static str,
    pub(super) result: Translated,
    scopes: Vec<HashMap<Rc<str>, Binding>>,
    /// What template parameters stand for
    templates: Vec<HashMap<Rc<str>, Ty>>,
    structs: HashMap<String, Rc<Struct>>,
    globals: HashMap<Rc<str>, Option<Ex>>,
    /// Structs, constants and functions, in the order in which they're needed
    declarations: String,
    declared: HashSet<String>,
    /// Name in GLSL by a description of the function and its arguments
    functions: HashMap<String, (String, Ty)>,
    lines: Vec<String>,
    /// Result of the current function, or `None` for the entry point
    result_ty: Option<Ty>,
    entry_result: Ty,
    entry_attributes: Vec<Attribute>,
    required_varyings: &'a BTreeMap<String, Varying>,
    temporaries: u32,
    depth: u32,
}

pub(super) fn identifier(name: &str) -> String {
    format!("i_{}", name.replace("__", "_0_").replace('$', "_1_"))
}

pub fn translate(
    tree: &Tree,
    name: &str,
    constants: &FunctionConstants,
    required_varyings: &BTreeMap<String, Varying>,
) -> Res<Translated> {
    let function = tree
        .functions
        .iter()
        .find(|function| &function.name[..] == name && function.kind != FunctionKind::Normal)
        .ok_or_else(|| format!("shader function {name} not found"))?;
    let (stage, prefix) = match function.kind {
        FunctionKind::Vertex => (Stage::Vertex, "vs_"),
        FunctionKind::Fragment => (Stage::Fragment, "fs_"),
        _ => (Stage::Compute, "cs_"),
    };
    let mut output = Output {
        tree,
        constants,
        stage,
        prefix,
        result: Translated::default(),
        scopes: vec![HashMap::new()],
        templates: vec![],
        structs: HashMap::new(),
        globals: HashMap::new(),
        declarations: String::new(),
        declared: HashSet::new(),
        functions: HashMap::new(),
        lines: vec![],
        result_ty: None,
        entry_result: Ty::Void,
        entry_attributes: vec![],
        required_varyings,
        temporaries: 0,
        depth: 0,
    };
    output.entry_point(function)?;
    Ok(output.result)
}

fn attribute<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a Attribute> {
    attributes.iter().find(|attribute| &attribute.name[..] == name)
}

/// Add a constant to an offset.
pub(super) fn add_offset(offset: &str, add: u32) -> String {
    match offset.parse::<i64>() {
        Ok(offset) => (offset + i64::from(add)).to_string(),
        _ if add == 0 => offset.to_string(),
        _ => format!("{offset} + {add}"),
    }
}

const SWIZZLES: [&str; 2] = ["xyzw", "rgba"];

impl<'a> Output<'a> {
    pub(super) fn line(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }
    pub(super) fn temporary(&mut self) -> String {
        self.temporaries += 1;
        format!("t_{}", self.temporaries)
    }

    /// Whether this is about something outside of functions
    pub(super) fn scopes_are_global(&self) -> bool {
        self.scopes.len() == 1 && self.scopes[0].is_empty()
    }
    pub(super) fn resolve_type(&mut self, name: &TypeName) -> Res<Ty> {
        self.resolve(name)
    }

    // === Types ===

    fn template(&self, name: &str) -> Option<&Ty> {
        self.templates.last().and_then(|types| types.get(name))
    }

    fn resolve(&mut self, name: &TypeName) -> Res<Ty> {
        let mut ty = self.resolve_base(name)?;
        for _ in 0..name.pointers {
            ty = Ty::Ptr(Rc::new(ty));
        }
        Ok(ty)
    }
    fn resolve_base(&mut self, ty: &TypeName) -> Res<Ty> {
        let name = &ty.name[..];
        if let Some(found) = self.template(name) {
            return Ok(found.clone());
        }
        if let Some(res) = simple(name) {
            return Ok(res);
        }
        let first = match ty.arguments.first() {
            Some(Argument::Type(ty)) => Some(self.resolve(&ty.clone())?),
            _ => None,
        };
        let element = |default: Scalar| {
            first.as_ref().and_then(|ty| ty.num()).map_or(default, |(scalar, _)| scalar)
        };
        let count = |this: &mut Self, index: usize| -> Res<u32> {
            match ty.arguments.get(index) {
                Some(Argument::Value(value)) => Ok(this.constant(value)? as u32),
                _ => Err(format!("{name} without a size")),
            }
        };
        match name {
            "vec" => {
                let count = count(self, 1)?;
                return Ok(Ty::Num(element(Scalar::Float), count.clamp(1, 4)));
            }
            "matrix" => {
                let (columns, rows) = (count(self, 1)?, count(self, 2)?);
                return Ok(Ty::Mat(element(Scalar::Float), columns, rows));
            }
            "atomic" => return Ok(Ty::Atomic(element(Scalar::U32))),
            "array" => {
                let count = count(self, 1)?;
                return Ok(Ty::Array(Rc::new(first.ok_or("array of nothing")?), count));
            }
            "sampler" => return Ok(Ty::Sampler),
            "void" => return Ok(Ty::Void),
            _ => (),
        }
        let texture = |dimension, is_depth, is_multisample, is_buffer| {
            Ok(Ty::Texture(TextureTy {
                dimension,
                scalar: element(Scalar::Float),
                is_depth,
                is_multisample,
                is_buffer,
            }))
        };
        match name {
            "texture1d" => return texture(Dimension::D1, false, false, false),
            "texture2d" => return texture(Dimension::D2, false, false, false),
            "texture2d_array" => return texture(Dimension::D2Array, false, false, false),
            "texture2d_ms" => return texture(Dimension::D2Multisample, false, true, false),
            "texture3d" => return texture(Dimension::D3, false, false, false),
            "texturecube" => return texture(Dimension::Cube, false, false, false),
            "texturecube_array" => return texture(Dimension::CubeArray, false, false, false),
            "depth2d" => return texture(Dimension::D2, true, false, false),
            "depth2d_array" => return texture(Dimension::D2Array, true, false, false),
            "depth2d_ms" => return texture(Dimension::D2Multisample, true, true, false),
            "depthcube" => return texture(Dimension::Cube, true, false, false),
            "depthcube_array" => return texture(Dimension::CubeArray, true, false, false),
            "texture_buffer" => return texture(Dimension::Buffer, false, false, true),
            _ => (),
        }
        let tree = self.tree;
        if let Some((_, alias)) = tree.aliases.iter().find(|(alias, _)| &alias[..] == name) {
            let base = self.resolve(&alias.ty)?;
            return self.with_dimensions(base, &alias.dimensions, None);
        }
        let Some(info) = tree.structs.iter().find(|info| &info.name[..] == name) else {
            return Err(format!("unknown type {name}"));
        };
        let mut types = HashMap::new();
        let mut full_name = identifier(name);
        for (parameter, argument) in info.template.iter().zip(&ty.arguments) {
            if let Argument::Type(argument) = argument {
                let argument = self.resolve(&argument.clone())?;
                write!(full_name, "_{}", type_key(&argument)).unwrap();
                types.insert(parameter.clone(), argument);
            }
        }
        if let Some(found) = self.structs.get(&full_name) {
            return Ok(Ty::Struct(found.clone()));
        }
        self.templates.push(types);
        let mut fields = Vec::new();
        for field in &info.fields {
            if !self.is_enabled(&field.attributes)? {
                continue;
            }
            let base = self.resolve(&field.ty)?;
            fields.push(Field {
                name: field.name.clone(),
                ty: self.with_dimensions(base, &field.dimensions, None)?,
                attributes: field.attributes.clone(),
            });
        }
        self.templates.pop();
        let res = Rc::new(Struct {
            name: full_name.clone(),
            fields,
        });
        self.structs.insert(full_name, res.clone());
        Ok(Ty::Struct(res))
    }

    fn with_dimensions(
        &mut self,
        mut ty: Ty,
        dimensions: &[Option<Expr>],
        value: Option<&Expr>,
    ) -> Res<Ty> {
        for (i, dimension) in dimensions.iter().enumerate().rev() {
            let count = match (dimension, value) {
                (Some(count), _) => self.constant(count)? as u32,
                (None, Some(Expr::List(items))) if i == 0 => items.len() as u32,
                _ => return Err("array without a size".to_string()),
            };
            ty = Ty::Array(Rc::new(ty), count);
        }
        Ok(ty)
    }

    /// Things can depend on a constant.
    fn is_enabled(&mut self, attributes: &[Attribute]) -> Res<bool> {
        match attribute(attributes, "function_constant") {
            Some(attribute) => match attribute.arguments.first() {
                Some(condition @ Expr::Name(_)) | Some(condition @ Expr::Unary(..)) => {
                    Ok(self.constant(condition)? != 0)
                }
                _ => Ok(true),
            },
            None => Ok(true),
        }
    }

    /// Name of a type in GLSL. Structs get declared when this is used.
    pub(super) fn glsl(&mut self, ty: &Ty) -> Res<String> {
        Ok(match ty {
            Ty::Void => "void".to_string(),
            Ty::Num(scalar, count) | Ty::Packed(scalar, count) => scalar.glsl(*count).to_string(),
            Ty::Atomic(scalar) => scalar.glsl(1).to_string(),
            Ty::Mat(_, columns, rows) if columns == rows => format!("mat{columns}"),
            Ty::Mat(_, columns, rows) => format!("mat{columns}x{rows}"),
            Ty::Array(element, count) => {
                // The order of dimensions is the same as in C.
                let inner = self.glsl(element)?;
                match inner.find('[') {
                    Some(position) => {
                        format!("{}[{count}]{}", &inner[..position], &inner[position..])
                    }
                    None => format!("{inner}[{count}]"),
                }
            }
            Ty::Struct(info) => {
                if self.declared.insert(info.name.clone()) {
                    let mut text = format!("struct {} {{\n", info.name);
                    for field in &info.fields {
                        if !is_plain(&field.ty) {
                            continue;
                        }
                        let ty = self.glsl(&field.ty)?;
                        writeln!(text, "    {ty} {};", identifier(&field.name)).unwrap();
                    }
                    if !info.fields.iter().any(|field| is_plain(&field.ty)) {
                        text.push_str("    int nothing;\n");
                    }
                    text.push_str("};\n");
                    self.declarations.push_str(&text);
                }
                info.name.clone()
            }
            _ => return Err("variables can't contain textures or pointers".to_string()),
        })
    }

    pub(super) fn zero(&mut self, ty: &Ty) -> Res<String> {
        let glsl = self.glsl(ty)?;
        Ok(match ty {
            Ty::Struct(info) => {
                let mut parts = Vec::new();
                for field in info.fields.iter().filter(|field| is_plain(&field.ty)) {
                    parts.push(self.zero(&field.ty)?);
                }
                if parts.is_empty() {
                    parts.push("0".to_string());
                }
                format!("{glsl}({})", parts.join(", "))
            }
            Ty::Array(element, count) => {
                let element = self.zero(element)?;
                format!("{glsl}({})", vec![element; *count as usize].join(", "))
            }
            _ => format!("{glsl}(0)"),
        })
    }

    // === Values ===

    /// Convert a value. This is also used for values that aren't converted
    /// implicitly.
    pub(super) fn convert(&mut self, expr: &str, from: &Ty, to: &Ty) -> Res<String> {
        let (from, to) = (from.value(), to.value());
        if from == to {
            return Ok(expr.to_string());
        }
        match (&from, &to) {
            (&Ty::Num(from_scalar, from_count), &Ty::Num(to_scalar, to_count)) => {
                if from_count != 1 && from_count < to_count {
                    return Err("not enough components".to_string());
                }
                let glsl = to_scalar.glsl(to_count);
                let same = from_count == to_count && from_scalar.glsl(1) == to_scalar.glsl(1);
                let res = if same { expr.to_string() } else { format!("{glsl}({expr})") };
                // Integers are always 32-bit here, so the rest has to go.
                let fits = to_scalar.size() == 4
                    || to_scalar.is_float()
                    || to_scalar == Scalar::Bool
                    || from_scalar == Scalar::Bool
                    || from_scalar == to_scalar
                    || (from_scalar.size() < to_scalar.size() && from_scalar.is_unsigned());
                Ok(if fits {
                    res
                } else if to_scalar.is_unsigned() {
                    let mask = (1u32 << (to_scalar.size() * 8)) - 1;
                    format!("({res} & {mask}u)")
                } else {
                    let shift = 32 - to_scalar.size() * 8;
                    format!("(({res} << {shift}) >> {shift})")
                })
            }
            (&Ty::Num(_, 1), &Ty::Mat(..)) | (&Ty::Mat(..), &Ty::Mat(..)) => {
                let glsl = self.glsl(&to)?;
                if from.size() / from.align() == to.size() / to.align() && self.glsl(&from)? == glsl
                {
                    return Ok(expr.to_string());
                }
                Ok(format!("{glsl}({expr})"))
            }
            (Ty::Struct(a), Ty::Struct(b)) if a == b => Ok(expr.to_string()),
            (Ty::Array(..), Ty::Array(..)) if self.glsl(&from)? == self.glsl(&to)? => {
                Ok(expr.to_string())
            }
            _ => Err(format!("can't convert {from:?} to {to:?}")),
        }
    }

    /// Get the value of something as a GLSL expression.
    pub(super) fn rvalue(&mut self, ex: &Ex) -> Res<String> {
        match &ex.val {
            Val::Expr(expr) | Val::Var(expr) => Ok(expr.clone()),
            Val::Memory(base, offset) => self.load(*base, offset, &ex.ty),
            _ => Err("this isn't a value".to_string()),
        }
    }
    pub(super) fn value_as(&mut self, ex: &Ex, ty: &Ty) -> Res<String> {
        if let (Some(known), Some((scalar, 1))) = (ex.known, ty.num()) {
            if ex.ty.num().is_some_and(|(scalar, _)| !scalar.is_float()) {
                return Ok(match scalar {
                    Scalar::Bool => (known != 0).to_string(),
                    _ if scalar.is_float() => float_literal(known as f64),
                    _ if scalar.is_unsigned() => format!("{}u", known as u32),
                    _ => int_literal(known as i32),
                });
            }
        }
        let expr = self.rvalue(ex)?;
        self.convert(&expr, &ex.ty, ty)
    }

    /// Find out the value of an integer while compiling.
    pub(super) fn constant(&mut self, expr: &Expr) -> Res<i64> {
        self.known(expr)?
            .ok_or_else(|| format!("expected something constant: {expr:?}"))
    }
    fn known(&mut self, expr: &Expr) -> Res<Option<i64>> {
        Ok(match expr {
            Expr::Int(value, _) => Some(*value as i64),
            Expr::Bool(value) => Some(*value as i64),
            Expr::Name(name) => {
                for scope in self.scopes.iter().rev() {
                    if let Some(binding) = scope.get(name) {
                        return Ok(binding.ex.known);
                    }
                }
                if let Some(Ty::Known(value)) = self.templates.last().and_then(|t| t.get(name)) {
                    return Ok(Some(*value));
                }
                self.global(name)?.and_then(|ex| ex.known)
            }
            Expr::Unary(op, value) => match (*op, self.known(value)?) {
                ("-", Some(value)) => Some(-value),
                ("+", Some(value)) => Some(value),
                ("!", Some(value)) => Some((value == 0) as i64),
                ("~", Some(value)) => Some(!value),
                _ => None,
            },
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.known(a)?, self.known(b)?);
                match (*op, a, b) {
                    ("&&", Some(0), _) | ("&&", _, Some(0)) => Some(0),
                    ("||", Some(x), _) | ("||", _, Some(x)) if x != 0 => Some(1),
                    (op, Some(a), Some(b)) => Some(integer_operation(op, a, b)),
                    _ => None,
                }
            }
            Expr::Conditional(condition, yes, no) => match self.known(condition)? {
                Some(0) => self.known(no)?,
                Some(_) => self.known(yes)?,
                None => None,
            },
            Expr::Construct(ty, items) if items.len() == 1 => {
                match self.resolve(ty)?.num() {
                    Some((Scalar::Bool, 1)) => self.known(&items[0])?.map(|x| (x != 0) as i64),
                    Some((scalar, 1)) if !scalar.is_float() => self.known(&items[0])?,
                    _ => None,
                }
            }
            Expr::Index(array, index) => {
                let (Expr::Name(name), Some(index)) = (&**array, self.known(index)?) else {
                    return Ok(None);
                };
                let tree = self.tree;
                let global = tree.globals.iter().find(|global| global.name == *name);
                match global.and_then(|global| global.value.as_ref()) {
                    Some(Expr::List(items)) => match items.get(index as usize) {
                        Some(item) => self.known(item)?,
                        None => None,
                    },
                    _ => None,
                }
            }
            Expr::SizeOf(ty) => Some(self.resolve(ty)?.size().into()),
            Expr::Call(name, _, arguments) if &name[..] == "is_function_constant_defined" => {
                let Some(Expr::Name(name)) = arguments.first() else {
                    return Ok(None);
                };
                let tree = self.tree;
                let global = tree.globals.iter().find(|global| global.name == *name);
                global.map(|global| self.function_constant(global).is_some() as i64)
            }
            _ => None,
        })
    }
    fn function_constant(&mut self, global: &Declaration) -> Option<u32> {
        let index = attribute(&global.attributes, "function_constant")?;
        let index = index.arguments.first()?;
        let index = self.known(index).ok()?? as u32;
        self.constants
            .by_index
            .get(&index)
            .or_else(|| self.constants.by_name.get(&global.name[..]))
            .copied()
    }

    /// Get something that's defined outside of functions.
    fn global(&mut self, name: &Rc<str>) -> Res<Option<Ex>> {
        if let Some(found) = self.globals.get(name) {
            return Ok(found.clone());
        }
        let tree = self.tree;
        let Some(global) = tree.globals.iter().find(|global| global.name == *name) else {
            return Ok(None);
        };
        // The value must not see anything local.
        let scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        let templates = std::mem::take(&mut self.templates);
        let res = self.make_global(global);
        self.scopes = scopes;
        self.templates = templates;
        let res = res?;
        self.globals.insert(name.clone(), Some(res.clone()));
        Ok(Some(res))
    }
    fn make_global(&mut self, global: &Declaration) -> Res<Ex> {
        let base = self.resolve(&global.ty)?;
        let ty = self.with_dimensions(base, &global.dimensions, global.value.as_ref())?;
        if ty == Ty::Sampler {
            let sampler = self.constant_sampler(global.value.as_ref())?;
            return Ok(Ex::place(ty, Val::Sampler(sampler)));
        }
        let name = identifier(&global.name);
        if attribute(&global.attributes, "function_constant").is_some() {
            let bits = self.function_constant(global).unwrap_or(0);
            let (scalar, count) = ty.num().ok_or("strange function constant")?;
            if count != 1 {
                return Err("function constants with more than one number".to_string());
            }
            if scalar.is_float() {
                return Ok(Ex::new(ty, float_literal(f32::from_bits(bits).into())));
            }
            let known = if scalar.is_unsigned() { bits as i64 } else { bits as i32 as i64 };
            let mut res = Ex::new(ty.clone(), "");
            res.known = Some(known);
            res.val = Val::Expr(self.value_as(&res.clone(), &ty)?);
            return Ok(res);
        }
        if global.ty.space == Some(Space::Threadgroup) {
            let glsl = self.glsl(&ty)?;
            writeln!(self.declarations, "shared {glsl} {name};").unwrap();
            return Ok(Ex::var(ty, name));
        }
        let value = global.value.as_ref().ok_or("constant without a value")?;
        let known = match ty.num() {
            Some((scalar, 1)) if !scalar.is_float() => self.known(value)?,
            _ => None,
        };
        let lines = std::mem::take(&mut self.lines);
        let expr = self.initialize(&ty, value)?;
        self.lines = lines;
        let glsl = self.glsl(&ty)?;
        writeln!(self.declarations, "const {glsl} {name} = {expr};").unwrap();
        let mut res = Ex::var(ty, name);
        res.known = known;
        Ok(res)
    }

    /// Value for a variable, which can be a list.
    fn initialize(&mut self, ty: &Ty, value: &Expr) -> Res<String> {
        let Expr::List(items) = value else {
            let value = self.expr(value)?;
            return self.value_as(&value, ty);
        };
        if items.is_empty() {
            return self.zero(ty);
        }
        let glsl = self.glsl(ty)?;
        let mut parts = Vec::new();
        match ty {
            Ty::Array(element, count) => {
                for i in 0..*count as usize {
                    parts.push(match items.get(i) {
                        Some(item) => self.initialize(element, item)?,
                        None => self.zero(element)?,
                    });
                }
            }
            Ty::Struct(info) => {
                let fields = info.fields.iter().filter(|field| is_plain(&field.ty));
                for (i, field) in fields.enumerate() {
                    parts.push(match items.get(i) {
                        Some(item) => self.initialize(&field.ty, item)?,
                        None => self.zero(&field.ty)?,
                    });
                }
            }
            _ => return Ok(self.construct(ty, items)?.1),
        }
        Ok(format!("{glsl}({})", parts.join(", ")))
    }

    /// `float4(a, b.xyz)` and so on
    fn construct(&mut self, ty: &Ty, items: &[Expr]) -> Res<(Option<i64>, String)> {
        if items.is_empty() {
            return Ok((Some(0), self.zero(ty)?));
        }
        if let [Expr::List(inner)] = items {
            return self.construct(ty, inner);
        }
        let mut values = Vec::new();
        for item in items {
            values.push(self.expr(item)?);
        }
        if let ([value], true) = (&values[..], !matches!(ty, Ty::Struct(_) | Ty::Array(..))) {
            let known = match ty.num() {
                Some((Scalar::Bool, 1)) => value.known.map(|x| (x != 0) as i64),
                Some((scalar, 1)) if !scalar.is_float() => value.known,
                _ => None,
            };
            return Ok((known, self.value_as(value, ty)?));
        }
        let glsl = self.glsl(ty)?;
        let mut parts = Vec::new();
        match ty {
            Ty::Num(scalar, count) | Ty::Packed(scalar, count) => {
                let mut total = 0;
                for value in &values {
                    let (_, components) = value.ty.num().ok_or("strange part of a vector")?;
                    total += components;
                    parts.push(self.value_as(value, &Ty::Num(*scalar, components))?);
                }
                if total != *count {
                    return Err(format!("vector of {count} made from {total} numbers"));
                }
            }
            Ty::Mat(scalar, columns, rows) => {
                let part = if values.len() as u32 == *columns {
                    Ty::Num(*scalar, *rows)
                } else {
                    Ty::Num(*scalar, 1)
                };
                for value in &values {
                    parts.push(self.value_as(value, &part)?);
                }
            }
            _ => return Ok((None, self.initialize(ty, &Expr::List(items.to_vec()))?)),
        }
        Ok((None, format!("{glsl}({})", parts.join(", "))))
    }

    // === Memory ===

    pub(super) fn word(&mut self, base: Base, offset: &str) -> String {
        let prefix = self.prefix;
        match base {
            Base::Buffer(index) => {
                self.result.buffers.insert(index);
                let position = format!("({prefix}off_{index} + {offset}) >> 2");
                if self.stage == Stage::Compute {
                    format!("{prefix}buf_{index}[{position}]")
                } else {
                    format!("texelFetch({prefix}buf_{index}, {position}).r")
                }
            }
            Base::Shared(index) => {
                self.result.shared.insert(index);
                format!("{prefix}shared_{index}[({offset}) >> 2]")
            }
        }
    }
    pub(super) fn load(&mut self, base: Base, offset: &str, ty: &Ty) -> Res<String> {
        // Offsets don't include the one of the buffer. That's always a multiple
        // of four in practice, except for index buffers.
        Ok(match ty {
            Ty::Num(scalar, 1) | Ty::Packed(scalar, 1) | Ty::Atomic(scalar) => {
                let word = self.word(base, offset);
                let part = |bytes: u32, mask: &str| match offset.parse::<u32>() {
                    Ok(offset) => format!("({word} >> {} & {mask})", (offset % 4 / bytes) * bytes * 8),
                    Err(_) => format!("({word} >> ((({offset}) & {}) * 8) & {mask})", 4 - bytes),
                };
                match scalar {
                    Scalar::Float => format!("uintBitsToFloat({word})"),
                    Scalar::U32 => word,
                    Scalar::I32 => format!("int({word})"),
                    Scalar::Half => format!("ip_half({})", part(2, "0xffffu")),
                    Scalar::U16 => part(2, "0xffffu"),
                    Scalar::I16 => format!("((int({}) << 16) >> 16)", part(2, "0xffffu")),
                    Scalar::U8 => part(1, "0xffu"),
                    Scalar::I8 => format!("((int({}) << 24) >> 24)", part(1, "0xffu")),
                    Scalar::Bool => format!("({} != 0u)", part(1, "0xffu")),
                }
            }
            Ty::Num(scalar, count) | Ty::Packed(scalar, count) => {
                let mut parts = Vec::new();
                for i in 0..*count {
                    let offset = add_offset(offset, i * scalar.size());
                    parts.push(self.load(base, &offset, &Ty::Num(*scalar, 1))?);
                }
                format!("{}({})", scalar.glsl(*count), parts.join(", "))
            }
            Ty::Mat(scalar, columns, rows) => {
                let column = Ty::Num(*scalar, *rows);
                let mut parts = Vec::new();
                for i in 0..*columns {
                    let offset = add_offset(offset, i * column.size());
                    parts.push(self.load(base, &offset, &column)?);
                }
                format!("{}({})", self.glsl(ty)?, parts.join(", "))
            }
            Ty::Struct(info) => {
                let mut parts = Vec::new();
                for (field, field_offset) in info.fields.iter().zip(info.offsets().0) {
                    if is_plain(&field.ty) {
                        let offset = add_offset(offset, field_offset);
                        parts.push(self.load(base, &offset, &field.ty)?);
                    }
                }
                format!("{}({})", self.glsl(ty)?, parts.join(", "))
            }
            Ty::Array(element, count) => {
                if *count > 256 {
                    return Err("array is too big to be copied".to_string());
                }
                let mut parts = Vec::new();
                for i in 0..*count {
                    let offset = add_offset(offset, i * element.size());
                    parts.push(self.load(base, &offset, element)?);
                }
                format!("{}({})", self.glsl(ty)?, parts.join(", "))
            }
            _ => return Err("loading this isn't supported".to_string()),
        })
    }
    /// `value` must be simple, because it can be used several times.
    fn store(&mut self, base: Base, offset: &str, ty: &Ty, value: &str) -> Res<()> {
        if self.stage != Stage::Compute {
            return Err("vertex and fragment shaders can't write to buffers yet".to_string());
        }
        if let Base::Buffer(index) = base {
            self.result.written_buffers.insert(index);
        }
        match ty {
            Ty::Num(scalar, 1) | Ty::Packed(scalar, 1) | Ty::Atomic(scalar) => {
                let word = self.word(base, offset);
                let bits = match scalar {
                    Scalar::Float => format!("floatBitsToUint({value})"),
                    Scalar::Half => format!("ip_to_half({value})"),
                    Scalar::U8 | Scalar::I8 => format!("(uint({value}) & 0xffu)"),
                    Scalar::U16 | Scalar::I16 => format!("(uint({value}) & 0xffffu)"),
                    _ => format!("uint({value})"),
                };
                let size = scalar.size();
                if size == 4 {
                    self.line(format!("{word} = {bits};"));
                    return Ok(());
                }
                // Another thread can write to the rest of the word.
                let mask = if size == 2 { "0xffffu" } else { "0xffu" };
                let shift = format!("((({offset}) & {}) * 8)", 4 - size);
                self.line(format!("atomicAnd({word}, ~({mask} << {shift}));"));
                self.line(format!("atomicOr({word}, {bits} << {shift});"));
            }
            Ty::Num(scalar, count) | Ty::Packed(scalar, count) => {
                for i in 0..*count {
                    let offset = add_offset(offset, i * scalar.size());
                    let part = &SWIZZLES[0][i as usize..i as usize + 1];
                    self.store(base, &offset, &Ty::Num(*scalar, 1), &format!("{value}.{part}"))?;
                }
            }
            Ty::Mat(scalar, columns, rows) => {
                let column = Ty::Num(*scalar, *rows);
                for i in 0..*columns {
                    let offset = add_offset(offset, i * column.size());
                    self.store(base, &offset, &column, &format!("{value}[{i}]"))?;
                }
            }
            Ty::Struct(info) => {
                for (field, field_offset) in info.fields.iter().zip(info.offsets().0) {
                    if is_plain(&field.ty) {
                        let offset = add_offset(offset, field_offset);
                        let part = format!("{value}.{}", identifier(&field.name));
                        self.store(base, &offset, &field.ty, &part)?;
                    }
                }
            }
            Ty::Array(element, count) => {
                for i in 0..*count {
                    let offset = add_offset(offset, i * element.size());
                    self.store(base, &offset, element, &format!("{value}[{i}]"))?;
                }
            }
            _ => return Err("storing this isn't supported".to_string()),
        }
        Ok(())
    }

    // === Expressions ===

    pub(super) fn lookup(&mut self, name: &Rc<str>) -> Res<Ex> {
        for scope in self.scopes.iter().rev() {
            if let Some(binding) = scope.get(name) {
                return Ok(binding.ex.clone());
            }
        }
        self.global(name)?
            .ok_or_else(|| format!("{name} isn't known"))
    }

    pub(super) fn expr(&mut self, expr: &Expr) -> Res<Ex> {
        match expr {
            Expr::Int(value, unsigned) => {
                let unsigned = *unsigned || *value > i32::MAX as u64;
                let ty = if unsigned { Ty::UINT } else { Ty::INT };
                let text = if unsigned { format!("{}u", *value as u32) } else { value.to_string() };
                let mut res = Ex::new(ty, text);
                res.known = Some(*value as i64);
                Ok(res)
            }
            Expr::Float(value, half) => {
                let scalar = if *half { Scalar::Half } else { Scalar::Float };
                // As much precision as there really is
                Ok(Ex::new(Ty::Num(scalar, 1), float_literal(*value)))
            }
            Expr::Bool(value) => {
                let mut res = Ex::new(Ty::BOOL, value.to_string());
                res.known = Some(*value as i64);
                Ok(res)
            }
            Expr::Name(name) => match self.templates.last().and_then(|types| types.get(name)) {
                Some(Ty::Known(value)) => {
                    let value = *value;
                    self.expr(&Expr::Int(value as _, false))
                }
                _ => self.lookup(name),
            },
            Expr::Unary(op, value) => self.unary(op, value),
            Expr::Postfix(op, value) => {
                let target = self.expr(value)?;
                if let Val::Var(name) = &target.val {
                    return Ok(Ex::new(target.ty.clone(), format!("({name}{op})")));
                }
                let old = self.rvalue(&target)?;
                let name = self.temporary();
                let glsl = self.glsl(&target.ty.value())?;
                self.line(format!("{glsl} {name} = {old};"));
                self.assign(&op[..1], value, &Expr::Int(1, false))?;
                Ok(Ex::new(target.ty.value(), name))
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.expr(a)?, self.expr(b)?);
                self.binary(op, &a, &b)
            }
            Expr::Assign(op, target, value) => self.assign(op, target, value),
            Expr::Conditional(condition, yes, no) => {
                let condition = self.expr(condition)?;
                if let Some(known) = condition.known {
                    return self.expr(if known != 0 { yes } else { no });
                }
                let (yes, no) = (self.expr(yes)?, self.expr(no)?);
                let ty = common_type(&yes.ty, &no.ty)?;
                let (yes, no) = (self.value_as(&yes, &ty)?, self.value_as(&no, &ty)?);
                if let Some((_, count @ 2..)) = condition.ty.num() {
                    let condition = self.value_as(&condition, &Ty::Num(Scalar::Bool, count))?;
                    return self.select(&ty, &no, &yes, &condition, count);
                }
                let condition = self.value_as(&condition, &Ty::BOOL)?;
                Ok(Ex::new(ty, format!("({condition} ? {yes} : {no})")))
            }
            Expr::Call(name, types, arguments) => self.call(name, types, arguments),
            Expr::Method(object, name, arguments) => {
                let object = self.expr(object)?;
                match object.ty {
                    Ty::Texture(ty) => self.texture_call(&object, ty, name, arguments),
                    Ty::Array(_, count) if &name[..] == "size" => {
                        Ok(Ex::new(Ty::UINT, format!("{count}u")))
                    }
                    _ => Err(format!("unknown function {name}")),
                }
            }
            Expr::Member(object, name) => {
                let mut object = self.expr(object)?;
                if let (Ty::Ptr(inner), Val::Pointer(place)) = (&object.ty, &object.val) {
                    object = Ex::place((**inner).clone(), (**place).clone());
                }
                self.member(&object, name)
            }
            Expr::Index(object, index) => {
                let object = self.expr(object)?;
                let index = self.expr(index)?;
                self.index(&object, &index)
            }
            Expr::Construct(ty, items) => {
                let ty = self.resolve(ty)?;
                if let Ty::Ptr(target) = &ty {
                    // Seeing memory as something else
                    let [item] = &items[..] else {
                        return Err("strange pointer".to_string());
                    };
                    let mut value = self.expr(item)?;
                    if !matches!(value.val, Val::Pointer(_)) {
                        return Err("only pointers can become pointers".to_string());
                    }
                    value.ty = Ty::Ptr(target.clone());
                    return Ok(value);
                }
                if ty == Ty::Sampler {
                    let sampler = self.constant_sampler(Some(expr))?;
                    return Ok(Ex::place(ty, Val::Sampler(sampler)));
                }
                if ty == Ty::Void {
                    for item in items {
                        self.expr(item)?;
                    }
                    return Ok(Ex::new(Ty::Void, ""));
                }
                let (known, res) = self.construct(&ty, items)?;
                let mut res = Ex::new(ty.value(), res);
                if ty.num().is_some_and(|(scalar, count)| !scalar.is_float() && count == 1) {
                    res.known = known;
                }
                Ok(res)
            }
            Expr::List(_) => Err("unexpected list".to_string()),
            Expr::SizeOf(ty) => {
                let size = self.resolve(ty)?.size();
                let mut res = Ex::new(Ty::UINT, format!("{size}u"));
                res.known = Some(size.into());
                Ok(res)
            }
            Expr::Comma(a, b) => {
                self.effect(a)?;
                self.expr(b)
            }
        }
    }

    /// Evaluate something only because of what it does.
    fn effect(&mut self, expr: &Expr) -> Res<()> {
        if let Expr::Comma(a, b) = expr {
            self.effect(a)?;
            return self.effect(b);
        }
        let res = self.expr(expr)?;
        let has_effect = matches!(
            expr,
            Expr::Assign(..) | Expr::Call(..) | Expr::Postfix(..) | Expr::Conditional(..)
        ) || matches!(expr, Expr::Unary("++" | "--", _));
        if let (Val::Expr(text), true) = (&res.val, has_effect) {
            if !text.is_empty() && !text.starts_with("t_") {
                let text = text.clone();
                self.line(format!("{text};"));
            }
        }
        Ok(())
    }

    fn unary(&mut self, op: &'static str, value: &Expr) -> Res<Ex> {
        match op {
            "&" => {
                let value = self.expr(value)?;
                return match value.val {
                    Val::Var(_) | Val::Memory(..) => Ok(Ex::place(
                        Ty::Ptr(Rc::new(value.ty.clone())),
                        Val::Pointer(Box::new(value.val)),
                    )),
                    _ => Err("address of something that isn't in memory".to_string()),
                };
            }
            "*" => {
                let value = self.expr(value)?;
                return match (&value.ty, value.val.clone()) {
                    (Ty::Ptr(inner), Val::Pointer(place)) => {
                        Ok(Ex::place((**inner).clone(), *place))
                    }
                    (Ty::Array(..), _) => self.index(&value, &known_int(0)),
                    _ => Err("this isn't a pointer".to_string()),
                };
            }
            "++" | "--" => return self.assign(&op[..1], value, &Expr::Int(1, false)),
            _ => (),
        }
        let known = self.known(&Expr::Unary(op, Rc::new(value.clone())))?;
        let value = self.expr(value)?;
        let text = self.rvalue(&value)?;
        let ty = value.ty.value();
        if op == "+" {
            return Ok(value);
        }
        let mut res = match (&ty, op) {
            (Ty::Num(_, count), "!") => {
                let text = self.value_as(&value, &Ty::Num(Scalar::Bool, *count))?;
                let text = if *count == 1 { format!("(!{text})") } else { format!("not({text})") };
                Ex::new(Ty::Num(Scalar::Bool, *count), text)
            }
            (Ty::Num(scalar, count), _) => {
                let scalar = promote(*scalar, *count);
                let ty = Ty::Num(scalar, *count);
                let text = self.value_as(&value, &ty)?;
                let raw = Ty::Num(wide(scalar), *count);
                let text = self.convert(&format!("({op}{text})"), &raw, &ty)?;
                Ex::new(ty, text)
            }
            (Ty::Mat(..), "-") => Ex::new(ty, format!("(-{text})")),
            _ => return Err(format!("{op} isn't possible here")),
        };
        res.known = known;
        Ok(res)
    }

    pub(super) fn binary(&mut self, op: &'static str, a: &Ex, b: &Ex) -> Res<Ex> {
        // Pointers
        if let (Ty::Ptr(inner), Val::Pointer(place), "+" | "-") = (&a.ty, &a.val, op) {
            let Val::Memory(base, offset) = &**place else {
                return Err("calculating with a pointer to a variable".to_string());
            };
            let index = self.value_as(b, &Ty::INT)?;
            let offset = format!("({offset} {op} {index} * {})", inner.size());
            let place = Box::new(Val::Memory(*base, offset));
            return Ok(Ex::place(a.ty.clone(), Val::Pointer(place)));
        }
        let (ty_a, ty_b) = (a.ty.value(), b.ty.value());
        // Matrices
        if matches!(ty_a, Ty::Mat(..)) || matches!(ty_b, Ty::Mat(..)) {
            let (text_a, text_b) = (self.rvalue(a)?, self.rvalue(b)?);
            let text = format!("({text_a} {op} {text_b})");
            let ty = match (&ty_a, &ty_b, op) {
                (&Ty::Mat(scalar, _, rows), &Ty::Num(_, 2..), "*") => Ty::Num(scalar, rows),
                (&Ty::Num(_, 2..), &Ty::Mat(scalar, columns, _), "*") => Ty::Num(scalar, columns),
                (&Ty::Mat(scalar, _, rows), &Ty::Mat(_, columns, _), "*") => {
                    Ty::Mat(scalar, columns, rows)
                }
                (Ty::Mat(..), _, "*" | "/" | "+" | "-") => ty_a.clone(),
                (_, Ty::Mat(..), "*") => ty_b.clone(),
                _ => return Err(format!("{op} with matrices")),
            };
            let text = match (&ty_a, &ty_b) {
                (Ty::Num(scalar, 1), _) if !scalar.is_float() => {
                    format!("(float({text_a}) {op} {text_b})")
                }
                (_, Ty::Num(scalar, 1)) if !scalar.is_float() => {
                    format!("({text_a} {op} float({text_b}))")
                }
                _ => text,
            };
            return Ok(Ex::new(ty, text));
        }
        let (Some((scalar_a, count_a)), Some((scalar_b, count_b))) = (ty_a.num(), ty_b.num()) else {
            return Err(format!("{op} between {ty_a:?} and {ty_b:?}"));
        };
        if count_a != count_b && count_a != 1 && count_b != 1 {
            return Err(format!("{op} between vectors of different sizes"));
        }
        let count = count_a.max(count_b);
        let known = match (a.known, b.known) {
            (Some(x), Some(y)) if !scalar_a.is_float() && !scalar_b.is_float() => {
                let unsigned = arithmetic(scalar_a, count_a, scalar_b, count_b).is_unsigned();
                let value = integer_operation(op, x, y);
                Some(if unsigned && !matches!(op, "&&" | "||") {
                    value as u32 as i64
                } else {
                    value
                })
            }
            _ => None,
        };
        match op {
            "&&" | "||" => {
                let bools = Ty::Num(Scalar::Bool, count);
                let (text_a, text_b) = (self.value_as(a, &bools)?, self.value_as(b, &bools)?);
                let text = if count == 1 {
                    format!("({text_a} {op} {text_b})")
                } else {
                    componentwise(op, &text_a, &text_b, count)
                };
                let mut res = Ex::new(bools, text);
                res.known = known;
                return Ok(res);
            }
            "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                let scalar = if scalar_a == Scalar::Bool && scalar_b == Scalar::Bool {
                    // There's no order in GLSL.
                    if matches!(op, "==" | "!=") { Scalar::Bool } else { Scalar::I32 }
                } else {
                    arithmetic(scalar_a, count_a, scalar_b, count_b)
                };
                let ty = Ty::Num(scalar, count);
                let (text_a, text_b) = (self.value_as(a, &ty)?, self.value_as(b, &ty)?);
                let text = if count == 1 {
                    format!("({text_a} {op} {text_b})")
                } else {
                    let function = match op {
                        "==" => "equal",
                        "!=" => "notEqual",
                        "<" => "lessThan",
                        ">" => "greaterThan",
                        "<=" => "lessThanEqual",
                        _ => "greaterThanEqual",
                    };
                    format!("{function}({text_a}, {text_b})")
                };
                let mut res = Ex::new(Ty::Num(Scalar::Bool, count), text);
                res.known = known;
                return Ok(res);
            }
            _ => (),
        }
        if scalar_a == Scalar::Bool && scalar_b == Scalar::Bool && count > 1 {
            let bools = Ty::Num(Scalar::Bool, count);
            let (text_a, text_b) = (self.value_as(a, &bools)?, self.value_as(b, &bools)?);
            let op = match op {
                "&" => "&&",
                "|" => "||",
                "^" => "^^",
                _ => return Err(format!("{op} with bools")),
            };
            return Ok(Ex::new(bools, componentwise(op, &text_a, &text_b, count)));
        }
        // The amount doesn't influence the type.
        let scalar = if matches!(op, "<<" | ">>") {
            promote(scalar_a, count)
        } else {
            arithmetic(scalar_a, count_a, scalar_b, count_b)
        };
        let ty = Ty::Num(scalar, count);
        let needs_vectors = matches!(op, "<<" | ">>" | "&" | "|" | "^" | "%");
        let part = |own_count: u32| {
            Ty::Num(scalar, if needs_vectors { count } else { own_count })
        };
        let text_a = self.value_as(a, &part(count_a))?;
        let text_b = self.value_as(b, &part(count_b))?;
        if scalar.is_float() && matches!(op, "%" | "<<" | ">>" | "&" | "|" | "^") {
            return Err(format!("{op} with floating point numbers"));
        }
        let text = format!("({text_a} {op} {text_b})");
        let raw = Ty::Num(wide(scalar), count);
        let text = self.convert(&text, &raw, &ty)?;
        let mut res = Ex::new(ty, text);
        res.known = known;
        Ok(res)
    }

    /// Choose between two vectors for each component.
    pub(super) fn select(
        &mut self,
        ty: &Ty,
        no: &str,
        yes: &str,
        condition: &str,
        count: u32,
    ) -> Res<Ex> {
        let (scalar, _) = ty.num().ok_or("select with something strange")?;
        let ty = Ty::Num(scalar, count);
        if count == 1 {
            return Ok(Ex::new(ty, format!("({condition} ? {yes} : {no})")));
        }
        if scalar.is_float() {
            return Ok(Ex::new(ty, format!("mix({no}, {yes}, {condition})")));
        }
        let parts: Vec<String> = SWIZZLES[0][..count as usize]
            .chars()
            .map(|c| format!("{condition}.{c} ? {yes}.{c} : {no}.{c}"))
            .collect();
        Ok(Ex::new(ty, format!("{}({})", scalar.glsl(count), parts.join(", "))))
    }

    fn swizzle(name: &str, count: u32) -> Option<Vec<u32>> {
        if name.is_empty() || name.len() > 4 {
            return None;
        }
        SWIZZLES.iter().find_map(|letters| {
            name.chars()
                .map(|c| letters.find(c).map(|i| i as u32).filter(|&i| i < count))
                .collect()
        })
    }

    fn member(&mut self, object: &Ex, name: &str) -> Res<Ex> {
        if let Some((scalar, count)) = object.ty.num() {
            let parts = Self::swizzle(name, count)
                .ok_or_else(|| format!("a vector of {count} doesn't have .{name}"))?;
            let ty = Ty::Num(scalar, parts.len() as u32);
            let name: String = parts.iter().map(|&i| SWIZZLES[0].as_bytes()[i as usize] as char).collect();
            return Ok(match &object.val {
                Val::Var(text) => Ex::var(ty, format!("{text}.{name}")),
                Val::Memory(base, offset) if parts.len() == 1 => {
                    let offset = add_offset(offset, parts[0] * scalar.size());
                    Ex::place(ty, Val::Memory(*base, offset))
                }
                Val::Memory(base, offset) => {
                    let mut items = Vec::new();
                    for part in parts {
                        let offset = add_offset(offset, part * scalar.size());
                        items.push(self.load(*base, &offset, &Ty::Num(scalar, 1))?);
                    }
                    let glsl = scalar.glsl(items.len() as u32);
                    Ex::new(ty, format!("{glsl}({})", items.join(", ")))
                }
                _ => {
                    let text = self.rvalue(object)?;
                    // Scalars don't have components in GLSL.
                    if count == 1 {
                        Ex::new(ty.clone(), self.convert(&text, &Ty::Num(scalar, 1), &ty)?)
                    } else {
                        Ex::new(ty, format!("{text}.{name}"))
                    }
                }
            });
        }
        if let (Ty::Mat(..), "columns") = (&object.ty, name) {
            return Ok(object.clone());
        }
        let Ty::Struct(info) = &object.ty else {
            return Err(format!("{:?} doesn't have .{name}", object.ty));
        };
        let position = info
            .fields
            .iter()
            .position(|field| &field.name[..] == name)
            .ok_or_else(|| format!("{} doesn't have .{name}", info.name))?;
        let field = &info.fields[position];
        let val = match &object.val {
            Val::Var(text) => Val::Var(format!("{text}.{}", identifier(name))),
            Val::Expr(text) => Val::Expr(format!("{text}.{}", identifier(name))),
            Val::Memory(base, offset) => {
                Val::Memory(*base, add_offset(offset, info.offsets().0[position]))
            }
            _ => return Err("argument buffers aren't supported yet".to_string()),
        };
        Ok(Ex::place(field.ty.clone(), val))
    }

    fn index(&mut self, object: &Ex, index: &Ex) -> Res<Ex> {
        let (element, place) = match (&object.ty, &object.val) {
            (Ty::Ptr(inner), Val::Pointer(place)) => match &**place {
                Val::Memory(..) => ((**inner).clone(), (**place).clone()),
                _ if index.known == Some(0) => {
                    return Ok(Ex::place((**inner).clone(), (**place).clone()));
                }
                _ => return Err("pointer to a single variable used as an array".to_string()),
            },
            (Ty::Array(element, _), Val::Texture(first)) => {
                let index = index.known.ok_or("array of textures with a changing index")?;
                return Ok(Ex::place((**element).clone(), Val::Texture(first + index as u32)));
            }
            (Ty::Array(element, _), Val::Sampler(SamplerRef::Index(first))) => {
                let index = index.known.ok_or("array of samplers with a changing index")?;
                let sampler = SamplerRef::Index(first + index as u32);
                return Ok(Ex::place((**element).clone(), Val::Sampler(sampler)));
            }
            (Ty::Array(element, _), val) => ((**element).clone(), val.clone()),
            (&Ty::Num(scalar, _) | &Ty::Packed(scalar, _), val) => (Ty::Num(scalar, 1), val.clone()),
            (&Ty::Mat(scalar, _, rows), val) => (Ty::Num(scalar, rows), val.clone()),
            _ => return Err("this isn't an array".to_string()),
        };
        let position = self.value_as(index, &Ty::INT)?;
        let val = match place {
            Val::Var(text) => Val::Var(format!("{text}[{position}]")),
            Val::Expr(text) => Val::Expr(format!("{text}[{position}]")),
            Val::Memory(base, offset) => {
                let size = element.size();
                let offset = match index.known {
                    Some(index) if index >= 0 => add_offset(&offset, index as u32 * size),
                    _ if offset == "0" => format!("{position} * {size}"),
                    _ => format!("{offset} + {position} * {size}"),
                };
                Val::Memory(base, offset)
            }
            _ => return Err("this isn't an array".to_string()),
        };
        Ok(Ex::place(element, val))
    }

    fn assign(&mut self, op: &str, target: &Expr, value: &Expr) -> Res<Ex> {
        // Several components of a vector in memory
        if let Expr::Member(object, name) = target {
            let mut object = self.expr(object)?;
            if let (Ty::Ptr(inner), Val::Pointer(place)) = (&object.ty, &object.val) {
                object = Ex::place((**inner).clone(), (**place).clone());
            }
            if let (Some((scalar, count)), Val::Memory(base, offset)) = (object.ty.num(), &object.val)
            {
                let parts = Self::swizzle(name, count).ok_or("strange components")?;
                if parts.len() > 1 {
                    let ty = Ty::Num(scalar, parts.len() as u32);
                    let mut value = self.expr(value)?;
                    if !op.is_empty() {
                        let old = self.member(&object, name)?;
                        value = self.binary(operator(op), &old, &value)?;
                    }
                    let text = self.value_as(&value, &ty)?;
                    let name = self.temporary();
                    self.line(format!("{} {name} = {text};", scalar.glsl(parts.len() as u32)));
                    for (i, part) in parts.iter().enumerate() {
                        let offset = add_offset(offset, part * scalar.size());
                        let component = &SWIZZLES[0][i..i + 1];
                        self.store(*base, &offset, &Ty::Num(scalar, 1), &format!("{name}.{component}"))?;
                    }
                    return Ok(Ex::new(ty, name));
                }
            }
        }
        let target = self.expr(target)?;
        if let (Ty::Ptr(_), Val::Pointer(old)) = (&target.ty, &target.val) {
            let value = self.expr(value)?;
            let value = if op.is_empty() { value } else { self.binary(operator(op), &target, &value)? };
            // Pointer variables are integers for the offset.
            if let (Val::Memory(base, name), Val::Pointer(new)) = (&**old, &value.val) {
                if let Val::Memory(new_base, offset) = &**new {
                    if new_base == base && name.starts_with("i_") {
                        self.line(format!("{name} = {offset};"));
                        return Ok(target.clone());
                    }
                }
            }
            return Err("pointer that changes what it points into".to_string());
        }
        let ty = target.ty.value();
        let text = match value {
            Expr::List(_) if op.is_empty() => self.initialize(&ty, value)?,
            _ => {
                let mut value = self.expr(value)?;
                if !op.is_empty() {
                    value = self.binary(operator(op), &target, &value)?;
                }
                self.value_as(&value, &ty)?
            }
        };
        match &target.val {
            Val::Var(name) => Ok(Ex::new(ty, format!("({name} = {text})"))),
            Val::Memory(base, offset) => {
                let name = self.temporary();
                let glsl = self.glsl(&ty)?;
                self.line(format!("{glsl} {name} = {text};"));
                self.store(*base, offset, &target.ty, &name)?;
                Ok(Ex::new(ty, name))
            }
            _ => Err("this can't be assigned to".to_string()),
        }
    }

    // === Functions ===

    fn call(&mut self, name: &Rc<str>, types: &[Argument], arguments: &[Expr]) -> Res<Ex> {
        let tree = self.tree;
        let candidates: Vec<&Rc<FunctionTree>> = tree
            .functions
            .iter()
            .filter(|function| {
                function.name == *name && function.parameters.len() == arguments.len()
            })
            .collect();
        if candidates.is_empty() {
            return self.builtin(name, types, arguments);
        }
        let mut values = Vec::new();
        for argument in arguments {
            values.push(match argument {
                Expr::List(_) => None,
                _ => Some(self.expr(argument)?),
            });
        }
        // Find the version that fits best.
        let mut best: Option<(u32, &Rc<FunctionTree>, HashMap<Rc<str>, Ty>)> = None;
        let mut problem = String::new();
        for function in candidates {
            match self.match_function(function, types, &values) {
                Ok((cost, bound)) => {
                    if best.as_ref().is_none_or(|(other, _, _)| cost < *other) {
                        best = Some((cost, function, bound));
                    }
                }
                Err(e) => problem = e,
            }
        }
        let Some((_, function, bound)) = best else {
            return Err(format!("no version of {name} fits: {problem}"));
        };
        let function = function.clone();
        self.call_function(&function, bound, arguments, values)
    }

    /// How many conversions are needed, and what the template parameters are
    fn match_function(
        &mut self,
        function: &FunctionTree,
        types: &[Argument],
        values: &[Option<Ex>],
    ) -> Res<(u32, HashMap<Rc<str>, Ty>)> {
        let mut bound = HashMap::new();
        for (name, argument) in function.template.iter().zip(types) {
            let argument = match argument {
                Argument::Type(ty) => self.resolve(ty)?,
                Argument::Value(value) => Ty::Known(self.constant(value)?),
            };
            bound.insert(name.clone(), argument);
        }
        let mut cost = function.template.len() as u32;
        for (parameter, value) in function.parameters.iter().zip(values) {
            let Some(value) = value else { continue };
            let mut ty = value.ty.clone();
            for _ in 0..parameter.ty.pointers {
                if let Ty::Ptr(inner) | Ty::Array(inner, _) = ty {
                    ty = (*inner).clone();
                }
            }
            if function.template.contains(&parameter.ty.name) {
                bound.entry(parameter.ty.name.clone()).or_insert(ty.value());
                continue;
            }
            // The sizes of vectors and matrices
            let sizes = match &ty {
                Ty::Num(_, size) | Ty::Packed(_, size) => vec![*size],
                Ty::Mat(_, columns, rows) => vec![*columns, *rows],
                Ty::Array(_, length) => vec![*length],
                _ => vec![],
            };
            for (argument, size) in parameter.ty.arguments.iter().skip(1).zip(sizes) {
                // It can't be told apart from a type while parsing.
                let name = match argument {
                    Argument::Type(ty) => &ty.name,
                    Argument::Value(Expr::Name(name)) => name,
                    _ => continue,
                };
                if function.template.contains(name) {
                    bound.entry(name.clone()).or_insert(Ty::Known(size as i64));
                }
            }
            if let Some(Argument::Type(inner)) = parameter.ty.arguments.first() {
                if function.template.contains(&inner.name) {
                    let inner_ty = match &ty {
                        Ty::Num(scalar, _) | Ty::Packed(scalar, _) => Ty::Num(*scalar, 1),
                        Ty::Texture(texture) => Ty::Num(texture.scalar, 1),
                        Ty::Array(element, _) => (**element).clone(),
                        _ => continue,
                    };
                    bound.entry(inner.name.clone()).or_insert(inner_ty);
                }
            }
        }
        self.templates.push(bound);
        let mut result = Ok(());
        for (parameter, value) in function.parameters.iter().zip(values) {
            let Some(value) = value else { continue };
            let wanted = match self.resolve(&parameter.ty) {
                Ok(wanted) => wanted,
                Err(e) => {
                    result = Err(e);
                    break;
                }
            };
            let wanted = match self.with_dimensions(wanted, &parameter.dimensions, None) {
                Ok(wanted) => wanted,
                // Arrays without a size are pointers.
                Err(_) => continue,
            };
            match (&wanted, &value.ty) {
                (a, b) if a.value() == b.value() => (),
                (Ty::Num(a, x), Ty::Num(b, y) | Ty::Packed(b, y)) if x == y || *y == 1 => {
                    cost += if x != y { 20 } else { 0 };
                    cost += if a.is_float() == b.is_float() { 2 } else { 10 };
                }
                (Ty::Ptr(_), Ty::Ptr(_) | Ty::Array(..)) => cost += 1,
                (Ty::Texture(a), Ty::Texture(b)) if a.dimension == b.dimension => cost += 1,
                (Ty::Mat(_, a, b), Ty::Mat(_, c, d)) if a == c && b == d => cost += 1,
                (a, b) => {
                    result = Err(format!("{b:?} isn't {a:?}"));
                    break;
                }
            }
        }
        let bound = self.templates.pop().unwrap();
        result?;
        Ok((cost, bound))
    }

    fn call_function(
        &mut self,
        function: &Rc<FunctionTree>,
        bound: HashMap<Rc<str>, Ty>,
        arguments: &[Expr],
        values: Vec<Option<Ex>>,
    ) -> Res<Ex> {
        if self.depth > 40 {
            return Err("function that calls itself".to_string());
        }
        self.templates.push(bound);
        let result_ty = self.resolve(&function.result);
        // What it depends on
        let mut key = format!("{:p}", Rc::as_ptr(function));
        let mut passed = Vec::new();
        let mut parameters = Vec::new();
        let mut scope = HashMap::new();
        let mut after = Vec::new();
        for ((parameter, value), argument) in function.parameters.iter().zip(values).zip(arguments) {
            let wanted = self.resolve(&parameter.ty)?;
            let name = identifier(&parameter.name);
            let has_unknown_size = parameter.dimensions.iter().any(Option::is_none);
            let wanted = if has_unknown_size {
                Ty::Ptr(Rc::new(wanted))
            } else {
                self.with_dimensions(wanted, &parameter.dimensions, None)?
            };
            let by_name = parameter.ty.reference || matches!(wanted, Ty::Ptr(_));
            let Some(value) = value else {
                // A list. The types of the function apply here, which is what
                // is needed.
                let text = self.initialize(&wanted, argument)?;
                parameters.push(format!("{} {name}", self.glsl(&wanted)?));
                passed.push(text);
                scope.insert(parameter.name.clone(), Binding { ex: Ex::var(wanted, name) });
                continue;
            };
            let ex = match (&value.val, by_name) {
                (Val::Texture(_) | Val::Sampler(_), _) => {
                    write!(key, "|{:?}", value.val).unwrap();
                    value
                }
                // Something in memory stays there, and gets an offset.
                (Val::Memory(base, offset), true) => {
                    write!(key, "|{base:?} {}", type_key(&value.ty)).unwrap();
                    parameters.push(format!("int {name}"));
                    passed.push(offset.clone());
                    Ex::place(value.ty.clone(), Val::Memory(*base, name))
                }
                (Val::Pointer(place), _) => match &**place {
                    Val::Memory(base, offset) => {
                        write!(key, "|{base:?} {}", type_key(&value.ty)).unwrap();
                        parameters.push(format!("int {name}"));
                        passed.push(offset.clone());
                        let place = Box::new(Val::Memory(*base, name));
                        Ex::place(wanted, Val::Pointer(place))
                    }
                    Val::Var(variable) => {
                        let Ty::Ptr(inner) = &value.ty else { unreachable!() };
                        write!(key, "|{}", type_key(inner)).unwrap();
                        parameters.push(format!("inout {} {name}", self.glsl(inner)?));
                        passed.push(variable.clone());
                        let place = Box::new(Val::Var(name));
                        Ex::place(value.ty.clone(), Val::Pointer(place))
                    }
                    _ => return Err("strange pointer".to_string()),
                },
                // Arrays aren't copied.
                (Val::Var(variable), _) if by_name => {
                    let ty = if parameter.ty.reference && value.ty != wanted {
                        // This is only possible if it doesn't get changed.
                        let text = self.value_as(&value, &wanted)?;
                        write!(key, "|{}", type_key(&wanted)).unwrap();
                        parameters.push(format!("{} {name}", self.glsl(&wanted)?));
                        passed.push(text);
                        scope.insert(
                            parameter.name.clone(),
                            Binding { ex: Ex::var(wanted, name) },
                        );
                        continue;
                    } else {
                        value.ty.clone()
                    };
                    write!(key, "|{}", type_key(&ty)).unwrap();
                    let direction = if parameter.ty.is_const { "" } else { "inout " };
                    parameters.push(format!("{direction}{} {name}", self.glsl(&ty)?));
                    passed.push(variable.clone());
                    Ex::var(ty, name)
                }
                _ => {
                    let wanted = if let (Ty::Ptr(_), Ty::Array(..)) = (&wanted, &value.ty) {
                        value.ty.clone()
                    } else {
                        wanted
                    };
                    let text = self.value_as(&value, &wanted)?;
                    write!(key, "|{}", type_key(&wanted)).unwrap();
                    parameters.push(format!("{} {name}", self.glsl(&wanted.value())?));
                    passed.push(text);
                    Ex::var(wanted.value(), name)
                }
            };
            scope.insert(parameter.name.clone(), Binding { ex });
        }
        let result_ty = result_ty?;
        if !self.functions.contains_key(&key) {
            let glsl_name = format!("f_{}_{}", self.functions.len(), identifier(&function.name));
            let old_scopes = std::mem::replace(&mut self.scopes, vec![scope]);
            let old_lines = std::mem::take(&mut self.lines);
            let old_result = self.result_ty.replace(result_ty.clone());
            self.depth += 1;
            let body = self.statements(&function.body);
            self.depth -= 1;
            self.scopes = old_scopes;
            self.result_ty = old_result;
            let lines = std::mem::replace(&mut self.lines, old_lines);
            body.map_err(|e| format!("{}: {e}", function.name))?;
            let result = self.glsl(&result_ty)?;
            writeln!(
                self.declarations,
                "{result} {glsl_name}({}) {{\n{}\n}}",
                parameters.join(", "),
                lines.join("\n")
            )
            .unwrap();
            self.functions.insert(key.clone(), (glsl_name, result_ty.clone()));
        }
        self.templates.pop();
        let glsl_name = self.functions[&key].0.clone();
        let text = format!("{glsl_name}({})", passed.join(", "));
        self.lines.append(&mut after);
        Ok(Ex::new(result_ty.value(), text))
    }

    // === Statements ===

    fn statements(&mut self, statements: &[Statement]) -> Res<()> {
        for statement in statements {
            self.statement(statement)?;
        }
        Ok(())
    }
    fn scoped(&mut self, statement: &Statement) -> Res<()> {
        self.scopes.push(HashMap::new());
        let res = match statement {
            Statement::Block(inner) => self.statements(inner),
            _ => self.statement(statement),
        };
        self.scopes.pop();
        res
    }

    fn condition(&mut self, expr: &Expr) -> Res<(Option<i64>, String)> {
        let value = self.expr(expr)?;
        Ok((value.known, self.value_as(&value, &Ty::BOOL)?))
    }

    fn statement(&mut self, statement: &Statement) -> Res<()> {
        match statement {
            Statement::Declare(declaration) => self.declare(declaration)?,
            Statement::Group(list) => self.statements(list)?,
            Statement::Expr(expr) => self.effect(expr)?,
            Statement::Block(_) => {
                self.line("{");
                self.scoped(statement)?;
                self.line("}");
            }
            Statement::If(condition, yes, no) => {
                let (known, text) = self.condition(condition)?;
                match (known, no) {
                    (Some(0), Some(no)) => return self.statement(&Statement::Block(vec![(**no).clone()])),
                    (Some(0), None) => return Ok(()),
                    (Some(_), _) => return self.statement(&Statement::Block(vec![(**yes).clone()])),
                    _ => (),
                }
                self.line(format!("if ({text}) {{"));
                self.scoped(yes)?;
                if let Some(no) = no {
                    self.line("} else {");
                    self.scoped(no)?;
                }
                self.line("}");
            }
            Statement::For(start, condition, step, body) => {
                self.line("{");
                self.scopes.push(HashMap::new());
                self.statement(start)?;
                let before = self.lines.len();
                let test = match condition {
                    Some(condition) => self.condition(condition)?.1,
                    None => "true".to_string(),
                };
                let test_lines = self.lines.split_off(before);
                self.step(step.as_ref())?;
                let step_lines = self.lines.split_off(before);
                let simple_step = match &step_lines[..] {
                    [] => Some(String::new()),
                    [line] if line.ends_with(';') && !line.contains('{') => {
                        Some(line.trim_end_matches(';').to_string())
                    }
                    _ => None,
                };
                match simple_step {
                    Some(step) if test_lines.is_empty() => {
                        self.line(format!("for (; {test}; {step}) {{"));
                    }
                    _ => {
                        // The step comes first, except for the first time.
                        let first = self.temporary();
                        self.line(format!("bool {first} = true;"));
                        self.line("while (true) {");
                        self.line(format!("if (!{first}) {{"));
                        self.lines.extend(step_lines);
                        self.line("}");
                        self.line(format!("{first} = false;"));
                        self.lines.extend(test_lines);
                        self.line(format!("if (!{test}) break;"));
                    }
                }
                self.scoped(body)?;
                self.line("}");
                self.scopes.pop();
                self.line("}");
            }
            Statement::While(condition, body) => {
                let before = self.lines.len();
                let (_, test) = self.condition(condition)?;
                let test_lines = self.lines.split_off(before);
                if test_lines.is_empty() {
                    self.line(format!("while ({test}) {{"));
                } else {
                    self.line("while (true) {");
                    self.lines.extend(test_lines);
                    self.line(format!("if (!{test}) break;"));
                }
                self.scoped(body)?;
                self.line("}");
            }
            Statement::DoWhile(body, condition) => {
                self.line("do {");
                self.scoped(body)?;
                self.line("} while (");
                let before = self.lines.len();
                let (_, test) = self.condition(condition)?;
                if self.lines.len() != before {
                    return Err("complicated condition after do".to_string());
                }
                self.line(format!("{test});"));
            }
            Statement::Switch(value, body) => {
                let value = self.expr(value)?;
                let unsigned = value.ty.num().is_some_and(|(scalar, _)| scalar.is_unsigned());
                let ty = if unsigned { Ty::UINT } else { Ty::INT };
                let text = self.value_as(&value, &ty)?;
                self.line(format!("switch ({text}) {{"));
                self.scopes.push(HashMap::new());
                for statement in body {
                    if let Statement::Case(Some(value)) = statement {
                        let value = self.constant(value)?;
                        self.line(if unsigned {
                            format!("case {}u:", value as u32)
                        } else {
                            format!("case {value}:")
                        });
                    } else {
                        self.statement(statement)?;
                    }
                }
                self.scopes.pop();
                // There must not be a label without anything after it.
                self.line("break;");
                self.line("}");
            }
            Statement::Case(None) => self.line("default:"),
            Statement::Case(Some(_)) => return Err("case outside of switch".to_string()),
            Statement::Break => self.line("break;"),
            Statement::Continue => self.line("continue;"),
            Statement::Return(value) => self.return_value(value.as_ref())?,
        }
        Ok(())
    }
    fn step(&mut self, step: Option<&Expr>) -> Res<()> {
        match step {
            Some(step) => self.effect(step),
            None => Ok(()),
        }
    }

    fn bind(&mut self, name: &Rc<str>, ex: Ex) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.clone(), Binding { ex });
    }

    fn declare(&mut self, declaration: &Declaration) -> Res<()> {
        let name = identifier(&declaration.name);
        let value = declaration.value.as_ref();
        if &declaration.ty.name[..] == "auto" {
            let mut value = self.expr(value.ok_or("auto without a value")?)?;
            if !matches!(value.val, Val::Expr(_) | Val::Var(_) | Val::Memory(..)) {
                self.bind(&declaration.name, value);
                return Ok(());
            }
            if declaration.ty.reference {
                self.bind(&declaration.name, value);
                return Ok(());
            }
            value.val = Val::Expr(self.rvalue(&value)?);
            let ty = value.ty.value();
            let glsl = self.glsl(&ty)?;
            let text = self.rvalue(&value)?;
            self.line(format!("{glsl} {name} = {text};"));
            self.bind(&declaration.name, Ex::var(ty, name));
            return Ok(());
        }
        let base = self.resolve(&declaration.ty)?;
        let ty = self.with_dimensions(base, &declaration.dimensions, value)?;
        match &ty {
            Ty::Sampler => {
                let sampler = match value {
                    Some(value @ Expr::Construct(..)) | Some(value @ Expr::List(_)) => {
                        self.constant_sampler(Some(value))?
                    }
                    Some(value) => match self.expr(value)?.val {
                        Val::Sampler(sampler) => sampler,
                        _ => return Err("strange sampler".to_string()),
                    },
                    None => self.constant_sampler(None)?,
                };
                self.bind(&declaration.name, Ex::place(ty, Val::Sampler(sampler)));
                return Ok(());
            }
            Ty::Texture(_) => {
                let value = self.expr(value.ok_or("texture without a value")?)?;
                self.bind(&declaration.name, value);
                return Ok(());
            }
            Ty::Ptr(_) => {
                let mut value = self.expr(value.ok_or("pointer without a value")?)?;
                if let (Ty::Array(element, _), Val::Memory(..)) = (&value.ty, &value.val) {
                    value = Ex::place(
                        Ty::Ptr(element.clone()),
                        Val::Pointer(Box::new(value.val.clone())),
                    );
                }
                if let Val::Pointer(place) = &value.val {
                    if let Val::Memory(base, offset) = &**place {
                        // It can be changed later.
                        self.line(format!("int {name} = {offset};"));
                        let place = Box::new(Val::Memory(*base, name));
                        self.bind(&declaration.name, Ex::place(ty, Val::Pointer(place)));
                        return Ok(());
                    }
                }
                self.bind(&declaration.name, value);
                return Ok(());
            }
            _ => (),
        }
        if declaration.ty.reference {
            let value = self.expr(value.ok_or("reference without a value")?)?;
            match &value.val {
                Val::Memory(base, offset) => {
                    self.line(format!("int {name} = {offset};"));
                    let ex = Ex::place(value.ty.clone(), Val::Memory(*base, name));
                    self.bind(&declaration.name, ex);
                    return Ok(());
                }
                Val::Var(_) if value.ty == ty => {
                    self.bind(&declaration.name, value);
                    return Ok(());
                }
                _ => (),
            }
        }
        if declaration.ty.space == Some(Space::Threadgroup) {
            // These have to be outside of functions in GLSL.
            let name = format!("{name}_{}", self.temporary());
            let glsl = self.glsl(&ty)?;
            writeln!(self.declarations, "shared {glsl} {name};").unwrap();
            self.bind(&declaration.name, Ex::var(ty, name));
            return Ok(());
        }
        let glsl = self.glsl(&ty)?;
        let mut ex = Ex::var(ty.clone(), name.clone());
        match value {
            Some(value) => {
                if declaration.ty.is_const {
                    ex.known = match ty.num() {
                        Some((scalar, 1)) if !scalar.is_float() => self.known(value)?,
                        _ => None,
                    };
                }
                let text = self.initialize(&ty, value)?;
                self.line(format!("{glsl} {name} = {text};"));
            }
            None => self.line(format!("{glsl} {name};")),
        }
        self.bind(&declaration.name, ex);
        Ok(())
    }

    // === Entry points ===

    /// Texture, buffer, sampler etc. that's an argument
    fn resource(&mut self, ty: &Ty, attributes: &[Attribute]) -> Res<Option<Val>> {
        for name in ["buffer", "texture", "sampler", "threadgroup"] {
            let Some(attribute) = attribute(attributes, name) else {
                continue;
            };
            let index = attribute.arguments.first().ok_or("argument without a number")?;
            let index = self.constant(index)? as u32;
            return Ok(Some(match name {
                "buffer" => {
                    let place = Val::Memory(Base::Buffer(index), "0".to_string());
                    if matches!(ty, Ty::Ptr(_)) {
                        Val::Pointer(Box::new(place))
                    } else {
                        place
                    }
                }
                "threadgroup" => {
                    let place = Val::Memory(Base::Shared(index), "0".to_string());
                    Val::Pointer(Box::new(place))
                }
                "texture" => Val::Texture(index),
                _ => Val::Sampler(SamplerRef::Index(index)),
            }));
        }
        Ok(None)
    }

    /// Something that comes from the vertices, or from the system
    fn input(&mut self, name: &str, ty: &Ty, attributes: &[Attribute]) -> Res<String> {
        let prefix = self.prefix;
        let has = |name: &str| attribute(attributes, name).is_some();
        let single = |this: &mut Self, expr: &str, from: Ty| this.convert(expr, &from, ty);
        let uint3 = Ty::Num(Scalar::U32, 3);
        // Vectors can be used with fewer components.
        let grid = |this: &mut Self, expr: &str| {
            let (_, count) = ty.num().ok_or("strange argument")?;
            let from = Ty::Num(Scalar::U32, count);
            this.convert(&format!("{expr}.{}", &SWIZZLES[0][..count as usize]), &from, ty)
        };
        if let Some(attribute) = attribute(attributes, "attribute") {
            let index = attribute.arguments.first().ok_or("attribute without a number")?;
            let index = self.constant(index)? as u32;
            let (scalar, count) = ty.num().ok_or("strange attribute")?;
            let is_int = !scalar.is_float();
            self.result.attributes.insert(index, is_int);
            let glsl = if is_int { "ivec4" } else { "vec4" };
            let declaration = format!("layout(location = {index}) in {glsl} attr_{index};\n");
            if self.declared.insert(declaration.clone()) {
                self.declarations.push_str(&declaration);
            }
            let from = Ty::Num(if is_int { Scalar::I32 } else { Scalar::Float }, count);
            let expr = format!("attr_{index}.{}", &SWIZZLES[0][..count as usize]);
            return self.convert(&expr, &from, ty);
        }
        if has("vertex_id") {
            return single(self, "gl_VertexID", Ty::INT);
        }
        if has("instance_id") {
            return single(self, "(gl_InstanceID + vs_base_instance)", Ty::INT);
        }
        if has("base_instance") {
            return single(self, "vs_base_instance", Ty::INT);
        }
        if has("base_vertex") || has("amplification_id") || has("amplification_count") {
            return self.zero(ty);
        }
        if has("front_facing") {
            return Ok("gl_FrontFacing".to_string());
        }
        if has("point_coord") {
            return Ok("gl_PointCoord".to_string());
        }
        if has("sample_id") || has("render_target_array_index") || has("viewport_array_index") {
            return self.zero(ty);
        }
        if has("sample_mask") {
            return single(self, "0xffffffffu", Ty::UINT);
        }
        if has("position") {
            let (_, count) = ty.num().ok_or("strange position")?;
            return Ok(format!("gl_FragCoord.{}", &SWIZZLES[0][..count as usize]));
        }
        if has("color") {
            return Err("shaders that read what is already drawn aren't supported yet".to_string());
        }
        for (attribute, expr) in [
            ("thread_position_in_grid", format!("({prefix}origin + gl_GlobalInvocationID)")),
            ("thread_position_in_threadgroup", "gl_LocalInvocationID".to_string()),
            ("threadgroup_position_in_grid", "gl_WorkGroupID".to_string()),
            ("threads_per_threadgroup", "gl_WorkGroupSize".to_string()),
            ("dispatch_threads_per_threadgroup", "gl_WorkGroupSize".to_string()),
            ("threadgroups_per_grid", "gl_NumWorkGroups".to_string()),
            ("threads_per_grid", format!("{prefix}grid")),
        ] {
            if has(attribute) {
                return grid(self, &expr);
            }
        }
        if has("thread_index_in_threadgroup") {
            return single(self, "gl_LocalInvocationIndex", Ty::UINT);
        }
        for attribute in ["thread_execution_width", "threads_per_simdgroup", "simdgroups_per_threadgroup"] {
            if has(attribute) {
                return single(self, "1u", Ty::UINT);
            }
        }
        if has("thread_index_in_simdgroup") || has("simdgroup_index_in_threadgroup") {
            return self.zero(ty);
        }
        let _ = uint3;
        if self.stage != Stage::Fragment {
            return Err(format!("unsupported kind of argument: {name}"));
        }
        // From the vertex shader
        let (scalar, count) = ty.num().ok_or("arrays between shaders aren't supported yet")?;
        let qualifier = if !scalar.is_float() || has("flat") {
            "flat "
        } else if has("center_no_perspective") || has("centroid_no_perspective") {
            "noperspective "
        } else {
            ""
        };
        let varying = varying_name(&user_name(name, attributes));
        self.result.varyings.insert(
            varying.clone(),
            Varying {
                glsl_type: scalar.glsl(count).to_string(),
                qualifier,
            },
        );
        Ok(varying)
    }

    fn entry_point(&mut self, function: &FunctionTree) -> Res<()> {
        self.entry_result = self.resolve(&function.result)?;
        self.entry_attributes = function.attributes.clone();
        for parameter in &function.parameters {
            let name = identifier(&parameter.name);
            let base = self.resolve(&parameter.ty)?;
            let ty = self.with_dimensions(base, &parameter.dimensions, None)?;
            if !self.is_enabled(&parameter.attributes)? {
                // It must not be used, but that can only be seen once it is.
                if is_plain(&ty) {
                    let text = self.zero(&ty)?;
                    self.bind(&parameter.name, Ex::new(ty, text));
                }
                continue;
            }
            if let Some(val) = self.resource(&ty, &parameter.attributes)? {
                self.bind(&parameter.name, Ex::place(ty, val));
                continue;
            }
            let text = match &ty {
                Ty::Struct(info) => {
                    // Each of the fields comes from somewhere else.
                    let glsl = self.glsl(&ty)?;
                    let mut parts = Vec::new();
                    for field in &info.fields {
                        let field_ty = field.ty.value();
                        parts.push(self.input(&field.name, &field_ty, &field.attributes)?);
                    }
                    format!("{glsl}({})", parts.join(", "))
                }
                _ => self.input(&parameter.name, &ty.value(), &parameter.attributes)?,
            };
            let glsl = self.glsl(&ty)?;
            self.line(format!("{glsl} {name} = {text};"));
            self.bind(&parameter.name, Ex::var(ty.value(), name));
        }
        self.scopes.push(HashMap::new());
        self.statements(&function.body)?;
        self.assemble()
    }

    fn return_value(&mut self, value: Option<&Expr>) -> Res<()> {
        if let Some(ty) = self.result_ty.clone() {
            let text = match value {
                Some(value) if ty != Ty::Void => self.initialize(&ty, value)?,
                _ => String::new(),
            };
            self.line(format!("return {text};"));
            return Ok(());
        }
        // The entry point
        let ty = self.entry_result.clone();
        if let (Some(value), true) = (value, ty != Ty::Void) {
            let text = self.initialize(&ty, value)?;
            let glsl = self.glsl(&ty)?;
            let name = self.temporary();
            self.line(format!("{glsl} {name} = {text};"));
            let mut written = HashSet::new();
            match &ty {
                Ty::Struct(info) => {
                    for (i, field) in info.fields.iter().enumerate() {
                        let part = format!("{name}.{}", identifier(&field.name));
                        self.output(i, &field.name, &field.ty, &field.attributes, &part, &mut written)?;
                    }
                }
                _ => {
                    let attributes = self.entry_attributes.clone();
                    self.output(0, "", &ty, &attributes, &name, &mut written)?;
                }
            }
            let required = self.required_varyings;
            if self.stage == Stage::Vertex {
                for (name, varying) in required {
                    if !written.contains(name) {
                        self.line(format!("{name} = {}(0);", varying.glsl_type));
                    }
                }
            }
        }
        self.line("return;");
        Ok(())
    }

    fn output(
        &mut self,
        index: usize,
        name: &str,
        ty: &Ty,
        attributes: &[Attribute],
        expr: &str,
        written: &mut HashSet<String>,
    ) -> Res<()> {
        let has = |name: &str| attribute(attributes, name).is_some();
        if has("position") || (self.stage == Stage::Vertex && name.is_empty()) {
            self.line(format!(
                "gl_Position = vec4({expr}.x, -{expr}.y, {expr}.z * 2.0 - {expr}.w, {expr}.w);"
            ));
            return Ok(());
        }
        if has("point_size") {
            self.line(format!("gl_PointSize = {expr};"));
            return Ok(());
        }
        if has("clip_distance") {
            if let Ty::Array(_, count) = ty {
                for i in 0..*count {
                    self.line(format!("gl_ClipDistance[{i}] = {expr}[{i}];"));
                }
            } else {
                self.line(format!("gl_ClipDistance[0] = {expr};"));
            }
            return Ok(());
        }
        if has("render_target_array_index") || has("viewport_array_index") || has("stencil") || has("sample_mask") {
            log!("Warning: ignoring shader output {}", name);
            return Ok(());
        }
        if has("depth") {
            self.line(format!("gl_FragDepth = {expr};"));
            return Ok(());
        }
        let (scalar, count) = ty.num().ok_or("strange shader output")?;
        if self.stage == Stage::Fragment {
            let index = match attribute(attributes, "color").and_then(|color| color.arguments.first()) {
                Some(index) => self.constant(index)? as u32,
                None => index as u32,
            };
            let wide = Scalar::glsl(scalar, 4);
            let declaration = format!("layout(location = {index}) out {wide} color_{index};\n");
            if self.declared.insert(declaration.clone()) {
                self.declarations.push_str(&declaration);
            }
            let zeroes = ", 0".repeat(4 - count as usize);
            self.line(format!("color_{index} = {wide}({expr}{zeroes});"));
            return Ok(());
        }
        let varying = varying_name(&user_name(name, attributes));
        self.result.varyings.insert(
            varying.clone(),
            Varying {
                glsl_type: scalar.glsl(count).to_string(),
                qualifier: "",
            },
        );
        let Some(required) = self.required_varyings.get(&varying) else {
            return Ok(());
        };
        // The number of components can be different.
        let same = required.glsl_type == scalar.glsl(count);
        let fits = (1..=count).find(|&count| required.glsl_type == scalar.glsl(count));
        if same {
            self.line(format!("{varying} = {expr};"));
        } else if let Some(count) = fits {
            self.line(format!("{varying} = {expr}.{};", &SWIZZLES[0][..count as usize]));
        } else {
            return Ok(());
        }
        written.insert(varying);
        Ok(())
    }

    /// Put everything together.
    fn assemble(&mut self) -> Res<()> {
        let prefix = self.prefix;
        let mut head = String::new();
        let is_compute = self.stage == Stage::Compute;
        let version = if is_compute { "430" } else { "330" };
        writeln!(head, "#version {version} core").unwrap();
        let cube_arrays = self
            .result
            .textures
            .iter()
            .any(|texture| texture.dimension == Dimension::CubeArray);
        if cube_arrays && !is_compute {
            head.push_str("#extension GL_ARB_texture_cube_map_array : require\n");
        }
        if !is_compute {
            head.push_str("#extension GL_ARB_arrays_of_arrays : enable\n");
        } else {
            head.push_str("layout(LOCAL_SIZE) in;\n");
            writeln!(head, "uniform uvec3 {prefix}grid;\nuniform uvec3 {prefix}origin;").unwrap();
        }
        head.push_str(HELPERS);
        head.push_str(super::builtins::MORE_HELPERS);
        for (name, varying) in match self.stage {
            Stage::Vertex => self.required_varyings,
            _ => &self.result.varyings,
        } {
            let direction = if self.stage == Stage::Vertex { "out" } else { "in" };
            writeln!(head, "{}{direction} {} {name};", varying.qualifier, varying.glsl_type).unwrap();
        }
        for (binding, index) in self.result.buffers.iter().enumerate() {
            if is_compute {
                writeln!(
                    head,
                    "layout(std430, binding = {binding}) buffer {prefix}block_{index} {{ uint {prefix}buf_{index}[]; }};"
                )
                .unwrap();
            } else {
                writeln!(head, "uniform usamplerBuffer {prefix}buf_{index};").unwrap();
            }
            writeln!(head, "uniform int {prefix}off_{index};").unwrap();
        }
        for index in &self.result.shared {
            writeln!(head, "shared uint {prefix}shared_{index}[SHARED_SIZE_{index}];").unwrap();
        }
        for (i, texture) in self.result.textures.iter().enumerate() {
            writeln!(head, "uniform {} {prefix}tex_{i};", texture.glsl()).unwrap();
        }
        for (i, image) in self.result.images.iter().enumerate() {
            let TextureUse { dimension, kind, .. } = image;
            writeln!(
                head,
                "layout(binding = {i}) writeonly uniform {}image{} {prefix}img_{i};",
                kind.prefix(),
                dimension.glsl()
            )
            .unwrap();
        }
        if self.stage == Stage::Vertex {
            head.push_str("uniform int vs_base_instance;\n");
        }
        self.result.source = format!(
            "{head}{}void main() {{\n{}\n}}\n",
            self.declarations,
            self.lines.join("\n")
        );
        Ok(())
    }
}

/// Values that go from the vertex to the fragment shader are recognized by
/// this. It has to be the same as what compiled shaders have.
fn user_name(name: &str, attributes: &[Attribute]) -> String {
    match attribute(attributes, "user").and_then(|user| user.arguments.first()) {
        Some(Expr::Name(user)) => format!("user({user})"),
        _ => name.to_string(),
    }
}

fn operator(op: &str) -> &'static str {
    ["+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>"]
        .into_iter()
        .find(|other| *other == op)
        .unwrap()
}

pub(super) fn known_int(value: i64) -> Ex {
    let mut res = Ex::new(Ty::INT, value.to_string());
    res.known = Some(value);
    res
}
fn int_literal(value: i32) -> String {
    match value {
        i32::MIN => "int(0x80000000u)".to_string(),
        0.. => value.to_string(),
        _ => format!("({value})"),
    }
}

/// Whether it can be stored in a GLSL variable
pub(super) fn is_plain(ty: &Ty) -> bool {
    match ty {
        Ty::Ptr(_) | Ty::Texture(_) | Ty::Sampler | Ty::Void => false,
        Ty::Array(element, _) => is_plain(element),
        _ => true,
    }
}

fn componentwise(op: &str, a: &str, b: &str, count: u32) -> String {
    let parts: Vec<String> = SWIZZLES[0][..count as usize]
        .chars()
        .map(|c| format!("{a}.{c} {op} {b}.{c}"))
        .collect();
    format!("bvec{count}({})", parts.join(", "))
}

/// Small integers become `int` when calculating with them, but not vectors.
pub(super) fn promote(scalar: Scalar, count: u32) -> Scalar {
    match scalar {
        Scalar::Bool => Scalar::I32,
        Scalar::I8 | Scalar::U8 | Scalar::I16 | Scalar::U16 if count == 1 => Scalar::I32,
        _ => scalar,
    }
}
/// What GLSL calculates with
fn wide(scalar: Scalar) -> Scalar {
    if scalar.is_float() {
        scalar
    } else if scalar.is_unsigned() {
        Scalar::U32
    } else {
        Scalar::I32
    }
}
/// Type that the result of a calculation has
pub(super) fn arithmetic(a: Scalar, count_a: u32, b: Scalar, count_b: u32) -> Scalar {
    if a.is_float() || b.is_float() {
        return if a == Scalar::Float || b == Scalar::Float {
            Scalar::Float
        } else {
            Scalar::Half
        };
    }
    // The type of the vector wins.
    if count_a > 1 && count_b == 1 && a != Scalar::Bool {
        return a;
    }
    if count_b > 1 && count_a == 1 && b != Scalar::Bool {
        return b;
    }
    let (a, b) = (promote(a, count_a), promote(b, count_b));
    if a == Scalar::U32 || b == Scalar::U32 {
        Scalar::U32
    } else if a.size() >= b.size() {
        a
    } else {
        b
    }
}
pub(super) fn common_type(a: &Ty, b: &Ty) -> Res<Ty> {
    let (a, b) = (a.value(), b.value());
    if a == b {
        return Ok(a);
    }
    match (a.num(), b.num()) {
        (Some((scalar_a, count_a)), Some((scalar_b, count_b))) => Ok(Ty::Num(
            arithmetic(scalar_a, count_a, scalar_b, count_b),
            count_a.max(count_b),
        )),
        _ => match (&a, &b) {
            (Ty::Mat(..), Ty::Mat(..)) => Ok(a),
            _ => Err(format!("{a:?} and {b:?} don't fit together")),
        },
    }
}

/// Short unique description of a type
fn type_key(ty: &Ty) -> String {
    match ty {
        Ty::Struct(info) => info.name.clone(),
        Ty::Array(element, count) => format!("{}_{count}", type_key(element)),
        Ty::Ptr(inner) => format!("p{}", type_key(inner)),
        Ty::Num(scalar, count) => format!("{scalar:?}{count}"),
        Ty::Packed(scalar, count) => format!("Packed{scalar:?}{count}"),
        Ty::Mat(scalar, columns, rows) => format!("{scalar:?}{columns}x{rows}"),
        Ty::Texture(texture) => format!("{:?}{:?}", texture.dimension, texture.scalar),
        other => format!("{other:?}").replace(['(', ')', ' ', ','], "_"),
    }
}

/// Types that don't need any context
fn simple(name: &str) -> Option<Ty> {
    match name {
        "atomic_uint" => return Some(Ty::Atomic(Scalar::U32)),
        "atomic_int" => return Some(Ty::Atomic(Scalar::I32)),
        "atomic_bool" => return Some(Ty::Atomic(Scalar::U32)),
        "atomic_float" => return Some(Ty::Atomic(Scalar::Float)),
        _ => (),
    }
    let (packed, name) = match name.strip_prefix("packed_") {
        Some(rest) => (true, rest),
        None => (false, name),
    };
    if let Some(scalar) = Scalar::from_name(name) {
        return Some(Ty::Num(scalar, 1));
    }
    let digit = |c: char| c.to_digit(10).filter(|digit| (2..=4).contains(digit));
    let mut chars = name.chars();
    let last = digit(chars.next_back()?)?;
    let rest = chars.as_str();
    if let Some(scalar) = Scalar::from_name(rest) {
        return Some(if packed { Ty::Packed(scalar, last) } else { Ty::Num(scalar, last) });
    }
    let mut chars = rest.strip_suffix('x')?.chars();
    let columns = digit(chars.next_back()?)?;
    let scalar = Scalar::from_name(chars.as_str())?;
    Some(Ty::Mat(scalar, columns, last))
}
