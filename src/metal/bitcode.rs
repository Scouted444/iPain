/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Reader for LLVM bitcode, which is what compiled Metal shaders consist of.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! This only keeps what [super::translate] needs. It supports everything from
//! the first iOS versions with Metal up to current ones.
//!
//! Resources:
//! - [LLVM Bitcode File Format](https://llvm.org/docs/BitCodeFormat.html)
//! - LLVM's `BitcodeReader.cpp` and `MetadataLoader.cpp`

use std::collections::HashMap;

pub type Res<T> = Result<T, String>;
pub type TypeId = usize;
/// Index into [Module::values], or into the function-local continuation of it.
pub type ValueId = usize;

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Void,
    Metadata,
    Float,
    Double,
    Half,
    Int(u32),
    /// The type it points to is only known for older bitcode.
    Pointer(Option<TypeId>, u32),
    Vector(TypeId, usize),
    Array(TypeId, usize),
    /// Second item: whether it's packed
    Struct(Vec<TypeId>, bool),
    Function(TypeId, Vec<TypeId>),
    Opaque(String),
    Other,
}

#[derive(Clone, Debug)]
pub enum Constant {
    Null,
    Undef,
    Int(i64),
    /// Raw bits of a number with the size given by the type
    Float(u64),
    Aggregate(Vec<ValueId>),
    /// Elements of an array or vector of simple numbers, as raw bits
    Data(Vec<u64>),
    Cast(ValueId),
    Gep {
        source_type: Option<TypeId>,
        base: ValueId,
        indexes: Vec<ValueId>,
    },
    Unsupported,
}

#[derive(Clone, Debug)]
pub enum Value {
    Global {
        initializer: Option<ValueId>,
        value_type: TypeId,
        addr_space: u32,
    },
    Function(usize),
    Constant(Constant),
    Argument,
    Instruction,
}

#[derive(Clone, Debug)]
pub struct TypedValue {
    pub ty: TypeId,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub enum Op {
    Binary(u32, ValueId, ValueId),
    /// Negation is the only unary operation there is.
    Negate(ValueId),
    Cast(u32, ValueId),
    Gep {
        source_type: Option<TypeId>,
        base: ValueId,
        indexes: Vec<ValueId>,
    },
    Select(ValueId, ValueId, ValueId),
    ExtractElement(ValueId, ValueId),
    InsertElement(ValueId, ValueId, ValueId),
    Shuffle(ValueId, ValueId, ValueId),
    Compare(u32, ValueId, ValueId),
    Return(Option<ValueId>),
    Branch(usize),
    BranchIf(ValueId, usize, usize),
    Switch(ValueId, usize, Vec<(ValueId, usize)>),
    Unreachable,
    Phi(Vec<(ValueId, usize)>),
    Alloca(TypeId),
    Load(ValueId),
    Store(ValueId, ValueId),
    ExtractValue(ValueId, Vec<usize>),
    InsertValue(ValueId, ValueId, Vec<usize>),
    Call(ValueId, Vec<ValueId>),
    Copy(ValueId),
}

#[derive(Clone, Debug)]
pub struct Instruction {
    pub op: Op,
    /// What the result is called, if there is one.
    pub result: Option<ValueId>,
    pub ty: TypeId,
}

#[derive(Clone, Debug, Default)]
pub struct Function {
    pub name: String,
    pub ty: TypeId,
    pub is_declaration: bool,
    /// All values, including the global ones. Empty for declarations.
    pub values: Vec<TypedValue>,
    pub first_argument: ValueId,
    pub blocks: Vec<Vec<Instruction>>,
}

#[derive(Clone, Debug)]
pub enum Metadata {
    String(String),
    Value(ValueId),
    Node(Vec<Option<usize>>),
    Other,
}

/// Added to the IDs of values that are directly in a [Metadata::Node].
const VALUES_IN_METADATA: usize = 1 << 31;

#[derive(Default, Debug)]
pub struct Module {
    pub types: Vec<Type>,
    pub values: Vec<TypedValue>,
    pub functions: Vec<Function>,
    pub metadata: Vec<Metadata>,
    pub named_metadata: HashMap<String, Vec<usize>>,
    pub global_names: HashMap<ValueId, String>,
}

impl Module {
    fn set_name(&mut self, id: ValueId, name: String) {
        match self.values.get(id).map(|value| &value.value) {
            Some(&Value::Function(function)) => self.functions[function].name = name,
            Some(Value::Global { .. }) => {
                self.global_names.insert(id, name);
            }
            _ => (),
        }
    }
    pub fn metadata_string(&self, id: Option<usize>) -> Option<&str> {
        match self.metadata.get(id?)? {
            Metadata::String(string) => Some(string),
            _ => None,
        }
    }
    pub fn metadata_node(&self, id: Option<usize>) -> &[Option<usize>] {
        match id.and_then(|id| self.metadata.get(id)) {
            Some(Metadata::Node(items)) => items,
            _ => &[],
        }
    }
    pub fn metadata_value(&self, id: Option<usize>) -> Option<ValueId> {
        let id = id?;
        if let Some(value) = id.checked_sub(VALUES_IN_METADATA) {
            return Some(value).filter(|&value| value < self.values.len());
        }
        match self.metadata.get(id)? {
            &Metadata::Value(value) => Some(value).filter(|&value| value < self.values.len()),
            _ => None,
        }
    }
    pub fn metadata_int(&self, id: Option<usize>) -> Option<i64> {
        constant_int(&self.values, self.metadata_value(id)?)
    }
}

pub fn constant_int(values: &[TypedValue], id: ValueId) -> Option<i64> {
    match values.get(id)?.value {
        Value::Constant(Constant::Int(int)) => Some(int),
        Value::Constant(Constant::Null) => Some(0),
        _ => None,
    }
}

// === Bitstream ===

#[derive(Clone, Debug)]
enum AbbrevOp {
    Literal(u64),
    Fixed(u32),
    Vbr(u32),
    Array,
    Char6,
    Blob,
}
type Abbrev = Vec<AbbrevOp>;

struct Bits<'a> {
    data: &'a [u8],
    /// Position in bits
    pos: usize,
    block_info: HashMap<u32, Vec<Abbrev>>,
}

/// State of the block that's currently being read
struct Block {
    abbrev_width: u32,
    abbrevs: Vec<Abbrev>,
    end: usize,
}

struct Record {
    code: u32,
    ops: Vec<u64>,
    blob: Option<Vec<u8>>,
}

enum Entry {
    SubBlock(u32, Block),
    Record(Record),
    End,
}

impl Bits<'_> {
    fn read(&mut self, count: u32) -> Res<u64> {
        let mut res = 0;
        for i in 0..count {
            let byte = self
                .data
                .get(self.pos / 8)
                .ok_or("shader is damaged or incomplete")?;
            res |= u64::from(byte >> (self.pos % 8) & 1) << i;
            self.pos += 1;
        }
        Ok(res)
    }
    fn vbr(&mut self, width: u32) -> Res<u64> {
        let mut res = 0u64;
        let mut shift = 0;
        loop {
            let chunk = self.read(width)?;
            let more = chunk >> (width - 1) & 1 != 0;
            if shift < 64 {
                res |= (chunk & ((1 << (width - 1)) - 1)) << shift;
            }
            shift += width - 1;
            if !more {
                return Ok(res);
            }
        }
    }
    fn align(&mut self) {
        self.pos = self.pos.next_multiple_of(32);
    }
    fn char6(&mut self) -> Res<u64> {
        const CHARS: &[u8; 64] =
            b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._";
        Ok(CHARS[self.read(6)? as usize].into())
    }
    fn scalar(&mut self, op: &AbbrevOp) -> Res<u64> {
        match *op {
            AbbrevOp::Literal(value) => Ok(value),
            AbbrevOp::Fixed(0) | AbbrevOp::Vbr(0) => Ok(0),
            AbbrevOp::Fixed(width) => self.read(width),
            AbbrevOp::Vbr(width) => self.vbr(width),
            AbbrevOp::Char6 => self.char6(),
            _ => Err("unexpected abbreviation".to_string()),
        }
    }
    fn define_abbrev(&mut self) -> Res<Abbrev> {
        let count = self.vbr(5)?;
        let mut res = Vec::new();
        for _ in 0..count {
            res.push(if self.read(1)? != 0 {
                AbbrevOp::Literal(self.vbr(8)?)
            } else {
                match self.read(3)? {
                    1 => AbbrevOp::Fixed(self.vbr(5)? as u32),
                    2 => AbbrevOp::Vbr(self.vbr(5)? as u32),
                    3 => AbbrevOp::Array,
                    4 => AbbrevOp::Char6,
                    5 => AbbrevOp::Blob,
                    _ => return Err("unknown abbreviation".to_string()),
                }
            });
        }
        Ok(res)
    }
    fn next(&mut self, block: &mut Block) -> Res<Entry> {
        loop {
            if self.pos >= self.data.len() * 8 {
                return Ok(Entry::End);
            }
            match self.read(block.abbrev_width)? {
                0 => {
                    self.align();
                    return Ok(Entry::End);
                }
                1 => {
                    let id = self.vbr(8)? as u32;
                    let abbrev_width = self.vbr(4)? as u32;
                    self.align();
                    let length = self.read(32)? as usize * 32;
                    let inner = Block {
                        abbrev_width,
                        abbrevs: self.block_info.get(&id).cloned().unwrap_or_default(),
                        end: self.pos + length,
                    };
                    return Ok(Entry::SubBlock(id, inner));
                }
                2 => {
                    let abbrev = self.define_abbrev()?;
                    block.abbrevs.push(abbrev);
                }
                3 => {
                    let code = self.vbr(6)? as u32;
                    let count = self.vbr(6)?;
                    let ops = (0..count).map(|_| self.vbr(6)).collect::<Res<_>>()?;
                    return Ok(Entry::Record(Record {
                        code,
                        ops,
                        blob: None,
                    }));
                }
                id => {
                    let abbrev = block
                        .abbrevs
                        .get(id as usize - 4)
                        .ok_or("missing abbreviation")?
                        .clone();
                    return Ok(Entry::Record(self.abbreviated(&abbrev)?));
                }
            }
        }
    }
    fn abbreviated(&mut self, abbrev: &Abbrev) -> Res<Record> {
        let mut ops = Vec::new();
        let mut blob = None;
        let mut i = 0;
        while i < abbrev.len() {
            match abbrev[i] {
                AbbrevOp::Array => {
                    let count = self.vbr(6)?;
                    let element = abbrev.get(i + 1).ok_or("bad abbreviation")?;
                    for _ in 0..count {
                        ops.push(self.scalar(element)?);
                    }
                    i += 1;
                }
                AbbrevOp::Blob => {
                    let size = self.vbr(6)? as usize;
                    self.align();
                    let start = self.pos / 8;
                    let content = self
                        .data
                        .get(start..start + size)
                        .ok_or("shader is damaged or incomplete")?;
                    blob = Some(content.to_vec());
                    self.pos += size * 8;
                    self.align();
                }
                ref op => ops.push(self.scalar(op)?),
            }
            i += 1;
        }
        if ops.is_empty() {
            return Err("empty record".to_string());
        }
        Ok(Record {
            code: ops.remove(0) as u32,
            ops,
            blob,
        })
    }
    fn read_block_info(&mut self, mut block: Block) -> Res<()> {
        let mut current = 0;
        loop {
            // Abbreviations are for other blocks here.
            let count = block.abbrevs.len();
            let entry = self.next(&mut block)?;
            for abbrev in block.abbrevs.drain(count..) {
                self.block_info.entry(current).or_default().push(abbrev);
            }
            match entry {
                Entry::End => return Ok(()),
                Entry::Record(Record { code: 1, ops, .. }) => {
                    current = *ops.first().ok_or("bad block info")? as u32;
                }
                Entry::Record(_) => (),
                Entry::SubBlock(_, inner) => self.pos = inner.end,
            }
        }
    }
}

/// Decode a signed number: the sign is in the lowest bit.
fn signed(value: u64) -> i64 {
    if value & 1 == 0 {
        (value >> 1) as i64
    } else if value == 1 {
        i64::MIN
    } else {
        -((value >> 1) as i64)
    }
}
fn text(ops: &[u64]) -> String {
    ops.iter().map(|&c| c as u8 as char).collect()
}

const BLOCK_INFO: u32 = 0;
const MODULE: u32 = 8;
const CONSTANTS: u32 = 11;
const FUNCTION: u32 = 12;
const SYMBOL_TABLE: u32 = 14;
const METADATA: u32 = 15;
const TYPES: u32 = 17;
const STRING_TABLE: u32 = 23;

struct Reader<'a> {
    bits: Bits<'a>,
    module: Module,
    /// Functions that have a body, in order
    bodies: Vec<usize>,
    next_body: usize,
    /// Value IDs of functions and their location in the string table
    names: Vec<(ValueId, usize, usize)>,
}

pub fn parse(data: &[u8]) -> Res<Module> {
    // There can be a wrapper around the actual bitcode.
    let word = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(i * 4..i * 4 + 4)?.try_into().ok()?))
    };
    let data = if word(0) == Some(0x0b17c0de) {
        let offset = word(2).ok_or("bad wrapper")? as usize;
        let size = word(3).ok_or("bad wrapper")? as usize;
        data.get(offset..offset + size).ok_or("bad wrapper")?
    } else {
        data
    };
    if data.get(..4) != Some(b"BC\xc0\xde") {
        return Err("not LLVM bitcode".to_string());
    }
    let mut reader = Reader {
        bits: Bits {
            data,
            pos: 32,
            block_info: HashMap::new(),
        },
        module: Module::default(),
        bodies: Vec::new(),
        next_body: 0,
        names: Vec::new(),
    };
    let mut top = Block {
        abbrev_width: 2,
        abbrevs: Vec::new(),
        end: data.len() * 8,
    };
    let mut string_table = Vec::new();
    while let Entry::SubBlock(id, mut inner) = reader.bits.next(&mut top)? {
        let end = inner.end;
        match id {
            MODULE => reader.read_module(inner)?,
            STRING_TABLE => {
                while let Entry::Record(record) = reader.bits.next(&mut inner)? {
                    string_table = record.blob.unwrap_or_default();
                }
            }
            _ => (),
        }
        reader.bits.pos = end;
    }
    for (value, offset, size) in std::mem::take(&mut reader.names) {
        let Some(name) = string_table.get(offset..offset + size) else {
            continue;
        };
        let name = String::from_utf8_lossy(name).into_owned();
        reader.module.set_name(value, name);
    }
    Ok(reader.module)
}

/// Goes through the operands of a record.
struct Ops<'a> {
    ops: &'a [u64],
    pos: usize,
}
impl Ops<'_> {
    fn next(&mut self) -> Res<u64> {
        self.pos += 1;
        Ok(*self.ops.get(self.pos - 1).ok_or("record is too short")?)
    }
    fn left(&self) -> usize {
        self.ops.len().saturating_sub(self.pos)
    }
}

impl Reader<'_> {
    fn ty(&self, id: u64) -> Res<&Type> {
        Ok(self.module.types.get(id as usize).ok_or("unknown type")?)
    }

    fn read_module(&mut self, mut block: Block) -> Res<()> {
        let mut version = 0;
        loop {
            match self.bits.next(&mut block)? {
                Entry::End => return Ok(()),
                Entry::SubBlock(id, mut inner) => {
                    let end = inner.end;
                    match id {
                        BLOCK_INFO => self.bits.read_block_info(inner)?,
                        TYPES => self.read_types(inner)?,
                        CONSTANTS => {
                            let mut values = std::mem::take(&mut self.module.values);
                            self.read_constants(inner, &mut values)?;
                            self.module.values = values;
                        }
                        METADATA => self.read_metadata(inner)?,
                        FUNCTION => self.read_function(inner)?,
                        SYMBOL_TABLE => {
                            while let Entry::Record(Record { code, ops, .. }) =
                                self.bits.next(&mut inner)?
                            {
                                let skip = match code {
                                    1 => 1,
                                    3 => 2,
                                    _ => continue,
                                };
                                if ops.len() < skip {
                                    continue;
                                }
                                self.module.set_name(ops[0] as usize, text(&ops[skip..]));
                            }
                        }
                        _ => (),
                    }
                    self.bits.pos = end;
                }
                Entry::Record(Record { code, mut ops, .. }) => {
                    if code == 1 {
                        version = *ops.first().unwrap_or(&0);
                        continue;
                    }
                    if !matches!(code, 7 | 8 | 9 | 14) {
                        continue;
                    }
                    let id = self.module.values.len();
                    if version >= 2 && ops.len() > 2 {
                        self.names.push((id, ops[0] as usize, ops[1] as usize));
                        ops.drain(..2);
                    }
                    if ops.len() < 3 {
                        return Err("record is too short".to_string());
                    }
                    let mut ty = ops[0] as usize;
                    let pointee = match self.ty(ops[0])? {
                        &Type::Pointer(Some(pointee), _) => pointee,
                        _ => ty,
                    };
                    let value = match code {
                        7 => Value::Global {
                            initializer: (ops[2] as usize).checked_sub(1),
                            value_type: pointee,
                            addr_space: match self.ty(ops[0])? {
                                &Type::Pointer(_, space) if ops[1] & 2 == 0 => space,
                                _ => (ops[1] >> 2) as u32,
                            },
                        },
                        8 => {
                            let is_declaration = ops[2] != 0;
                            let index = self.module.functions.len();
                            if !is_declaration {
                                self.bodies.push(index);
                            }
                            self.module.functions.push(Function {
                                ty: pointee,
                                is_declaration,
                                ..Default::default()
                            });
                            Value::Function(index)
                        }
                        _ => Value::Constant(Constant::Unsupported),
                    };
                    // The type of the value is always a pointer, but the record
                    // often only has what it points to.
                    if !matches!(self.ty(ty as u64)?, Type::Pointer(..)) {
                        let space = match value {
                            Value::Global { addr_space, .. } => addr_space,
                            _ => 0,
                        };
                        let types = &mut self.module.types;
                        let is_opaque = types.iter().any(|ty| matches!(ty, Type::Pointer(None, _)));
                        let pointer = Type::Pointer((!is_opaque).then_some(ty), space);
                        ty = types.iter().position(|ty| *ty == pointer).unwrap_or(types.len());
                        if ty == types.len() {
                            types.push(pointer);
                        }
                    }
                    self.module.values.push(TypedValue { ty, value });
                }
            }
        }
    }

    fn read_types(&mut self, mut block: Block) -> Res<()> {
        let mut name = String::new();
        while let Entry::Record(Record { code, ops, .. }) = self.bits.next(&mut block)? {
            let mut args = Ops { ops: &ops, pos: 0 };
            let ty = match code {
                1 => continue,
                19 => {
                    name = text(&ops);
                    continue;
                }
                2 => Type::Void,
                3 => Type::Float,
                4 => Type::Double,
                6 => Type::Opaque(std::mem::take(&mut name)),
                7 => Type::Int(args.next()? as u32),
                8 => Type::Pointer(
                    Some(args.next()? as usize),
                    args.next().unwrap_or(0) as u32,
                ),
                10 => Type::Half,
                11 | 12 => {
                    let count = args.next()? as usize;
                    let element = args.next()? as usize;
                    if code == 11 {
                        Type::Array(element, count)
                    } else {
                        Type::Vector(element, count)
                    }
                }
                18 | 20 => {
                    name.clear();
                    let packed = args.next()? != 0;
                    Type::Struct(ops[1..].iter().map(|&id| id as usize).collect(), packed)
                }
                21 => {
                    args.next()?;
                    let ret = args.next()? as usize;
                    Type::Function(ret, ops[2..].iter().map(|&id| id as usize).collect())
                }
                16 => Type::Metadata,
                25 => Type::Pointer(None, args.next().unwrap_or(0) as u32),
                _ => Type::Other,
            };
            self.module.types.push(ty);
        }
        Ok(())
    }

    fn read_constants(&mut self, mut block: Block, values: &mut Vec<TypedValue>) -> Res<()> {
        let mut ty = 0;
        while let Entry::Record(Record { code, ops, .. }) = self.bits.next(&mut block)? {
            let mut args = Ops { ops: &ops, pos: 0 };
            let constant = match code {
                1 => {
                    ty = args.next()? as usize;
                    continue;
                }
                2 => Constant::Null,
                3 | 26 => Constant::Undef,
                4 => Constant::Int(signed(args.next()?)),
                6 => Constant::Float(args.next()?),
                7 => Constant::Aggregate(ops.iter().map(|&id| id as usize).collect()),
                8 => Constant::Data(ops.clone()),
                9 => Constant::Data(ops.iter().copied().chain([0]).collect()),
                22 => Constant::Data(ops.clone()),
                11 => Constant::Cast(*ops.get(2).ok_or("record is too short")? as usize),
                12 | 20 | 24 => {
                    // An odd number of operands means that there's a type at
                    // the start. Then there are pairs of types and values.
                    let mut source_type = None;
                    if code == 24 || ops.len() % 2 == 1 {
                        source_type = Some(args.next()? as usize);
                    }
                    if code == 24 {
                        args.next()?;
                    }
                    let mut items = Vec::new();
                    while args.left() >= 2 {
                        args.next()?;
                        items.push(args.next()? as usize);
                    }
                    if items.is_empty() {
                        return Err("record is too short".to_string());
                    }
                    Constant::Gep {
                        source_type,
                        base: items.remove(0),
                        indexes: items,
                    }
                }
                _ => Constant::Unsupported,
            };
            values.push(TypedValue {
                ty,
                value: Value::Constant(constant),
            });
        }
        Ok(())
    }

    fn read_metadata(&mut self, mut block: Block) -> Res<()> {
        let mut name = String::new();
        loop {
            let record = match self.bits.next(&mut block)? {
                Entry::End => return Ok(()),
                Entry::SubBlock(_, inner) => {
                    self.bits.pos = inner.end;
                    continue;
                }
                Entry::Record(record) => record,
            };
            let Record { code, ops, blob } = record;
            let metadata = match code {
                // Strings: count, offset of the characters, then a blob with the
                // lengths followed by the characters
                35 => {
                    let blob = blob.unwrap_or_default();
                    let (count, offset) = (ops[0], ops[1] as usize);
                    let mut lengths = Bits {
                        data: &blob,
                        pos: 0,
                        block_info: HashMap::new(),
                    };
                    let mut start = offset;
                    for _ in 0..count {
                        let length = lengths.vbr(6)? as usize;
                        let string = blob.get(start..start + length).ok_or("bad string")?;
                        start += length;
                        self.module.metadata.push(Metadata::String(
                            String::from_utf8_lossy(string).into_owned(),
                        ));
                    }
                    continue;
                }
                1 => Metadata::String(text(&ops)),
                2 => Metadata::Value(*ops.get(1).ok_or("record is too short")? as usize),
                3 => Metadata::Node(
                    ops.iter()
                        .map(|&id| (id as usize).checked_sub(1))
                        .collect(),
                ),
                // Used by the oldest libraries: pairs of types and values, where
                // the type can also be metadata.
                8 => Metadata::Node(
                    ops.chunks_exact(2)
                        .map(|pair| match self.module.types.get(pair[0] as usize) {
                            Some(Type::Metadata) => Some(pair[1] as usize),
                            None | Some(Type::Void) => None,
                            _ => Some(VALUES_IN_METADATA + pair[1] as usize),
                        })
                        .collect(),
                ),
                4 => {
                    name = text(&ops);
                    continue;
                }
                10 => {
                    self.module.named_metadata.insert(
                        std::mem::take(&mut name),
                        ops.iter().map(|&id| id as usize).collect(),
                    );
                    continue;
                }
                // Kinds, indexes and attachments don't define anything.
                6 | 11 | 36 | 38 | 39 | 46 => continue,
                _ => Metadata::Other,
            };
            self.module.metadata.push(metadata);
        }
    }

    fn read_function(&mut self, mut block: Block) -> Res<()> {
        let index = *self.bodies.get(self.next_body).ok_or("too many functions")?;
        self.next_body += 1;
        let Type::Function(_, params) = self.ty(self.module.functions[index].ty as u64)?.clone()
        else {
            return Err("function has a strange type".to_string());
        };
        let mut values = self.module.values.clone();
        let first_argument = values.len();
        for ty in params {
            values.push(TypedValue {
                ty,
                value: Value::Argument,
            });
        }
        let mut blocks: Vec<Vec<Instruction>> = vec![Vec::new()];
        loop {
            match self.bits.next(&mut block)? {
                Entry::End => break,
                Entry::SubBlock(id, inner) => {
                    let end = inner.end;
                    if id == CONSTANTS {
                        self.read_constants(inner, &mut values)?;
                    }
                    self.bits.pos = end;
                }
                Entry::Record(record) => {
                    let Some((op, ty)) = self.read_instruction(record, &values)? else {
                        continue;
                    };
                    let ends_block = matches!(
                        op,
                        Op::Return(_)
                            | Op::Branch(_)
                            | Op::BranchIf(..)
                            | Op::Switch(..)
                            | Op::Unreachable
                    );
                    let has_result = !ends_block
                        && !matches!(op, Op::Store(..))
                        && ty.is_some_and(|ty| self.module.types[ty] != Type::Void);
                    let result = has_result.then_some(values.len());
                    let ty = ty.unwrap_or(0);
                    if has_result {
                        values.push(TypedValue {
                            ty,
                            value: Value::Instruction,
                        });
                    }
                    blocks
                        .last_mut()
                        .unwrap()
                        .push(Instruction { op, result, ty });
                    if ends_block {
                        blocks.push(Vec::new());
                    }
                }
            }
        }
        blocks.pop_if(|block| block.is_empty());
        let function = &mut self.module.functions[index];
        function.values = values;
        function.first_argument = first_argument;
        function.blocks = blocks;
        Ok(())
    }

    fn find_type(&mut self, wanted: Type) -> TypeId {
        if let Some(id) = self.module.types.iter().position(|ty| *ty == wanted) {
            return id;
        }
        self.module.types.push(wanted);
        self.module.types.len() - 1
    }

    /// Returns [None] for debug information and the like. Otherwise, returns the
    /// operation and the type of its result.
    fn read_instruction(
        &mut self,
        Record { code, ops, .. }: Record,
        values: &[TypedValue],
    ) -> Res<Option<(Op, Option<TypeId>)>> {
        let mut args = Ops { ops: &ops, pos: 0 };
        let next_id = values.len();
        let absolute = |op: u64| next_id.wrapping_sub(op as u32 as i32 as isize as usize);
        // Operand whose type is known, unless it's defined further down, in which
        // case there is another operand with the type.
        let typed = |args: &mut Ops| -> Res<(ValueId, TypeId)> {
            let id = absolute(args.next()?);
            match values.get(id) {
                Some(value) => Ok((id, value.ty)),
                None => Ok((id, args.next()? as usize)),
            }
        };
        let vector_of = |reader: &mut Self, like: TypeId, element: Type| -> TypeId {
            let element = reader.find_type(element);
            match reader.module.types[like] {
                Type::Vector(_, count) => reader.find_type(Type::Vector(element, count)),
                _ => element,
            }
        };
        let res = match code {
            1 | 33 | 35 | 55 | 60 | 61..=65 => return Ok(None),
            2 => {
                let (a, ty) = typed(&mut args)?;
                let b = absolute(args.next()?);
                (Op::Binary(args.next()? as u32, a, b), Some(ty))
            }
            56 => {
                let (a, ty) = typed(&mut args)?;
                (Op::Negate(a), Some(ty))
            }
            3 => {
                let (a, _) = typed(&mut args)?;
                let ty = args.next()? as usize;
                (Op::Cast(args.next()? as u32, a), Some(ty))
            }
            4 | 30 | 43 => {
                let source_type = if code == 43 {
                    args.next()?;
                    Some(args.next()? as usize)
                } else {
                    None
                };
                let (base, base_ty) = typed(&mut args)?;
                let mut indexes = Vec::new();
                while args.left() > 0 {
                    indexes.push(typed(&mut args)?.0);
                }
                // The type of the result matters for older bitcode, where loads
                // don't specify the type.
                let ty = self.gep_type(source_type, base_ty, &indexes, values)?;
                (
                    Op::Gep {
                        source_type,
                        base,
                        indexes,
                    },
                    Some(ty),
                )
            }
            5 | 29 => {
                let (a, ty) = typed(&mut args)?;
                let b = absolute(args.next()?);
                let condition = typed(&mut args)?.0;
                (Op::Select(condition, a, b), Some(ty))
            }
            6 => {
                let (vector, ty) = typed(&mut args)?;
                let index = typed(&mut args)?.0;
                let ty = match self.module.types[ty] {
                    Type::Vector(element, _) => element,
                    _ => return Err("expected a vector".to_string()),
                };
                (Op::ExtractElement(vector, index), Some(ty))
            }
            7 => {
                let (vector, ty) = typed(&mut args)?;
                let element = absolute(args.next()?);
                let index = typed(&mut args)?.0;
                (Op::InsertElement(vector, element, index), Some(ty))
            }
            8 => {
                let (a, ty) = typed(&mut args)?;
                let b = absolute(args.next()?);
                let (mask, mask_ty) = typed(&mut args)?;
                let ty = match (&self.module.types[ty], &self.module.types[mask_ty]) {
                    (&Type::Vector(element, _), &Type::Vector(_, count)) => {
                        self.find_type(Type::Vector(element, count))
                    }
                    _ => return Err("expected a vector".to_string()),
                };
                (Op::Shuffle(a, b, mask), Some(ty))
            }
            9 | 28 => {
                let (a, ty) = typed(&mut args)?;
                let b = absolute(args.next()?);
                let predicate = args.next()? as u32;
                let ty = vector_of(self, ty, Type::Int(1));
                (Op::Compare(predicate, a, b), Some(ty))
            }
            10 => {
                let value = if ops.is_empty() {
                    None
                } else {
                    Some(typed(&mut args)?.0)
                };
                (Op::Return(value), None)
            }
            11 => {
                let yes = args.next()? as usize;
                if args.left() == 0 {
                    (Op::Branch(yes), None)
                } else {
                    let no = args.next()? as usize;
                    let condition = absolute(args.next()?);
                    (Op::BranchIf(condition, yes, no), None)
                }
            }
            12 => {
                args.next()?;
                let value = absolute(args.next()?);
                let default = args.next()? as usize;
                let mut cases = Vec::new();
                while args.left() >= 2 {
                    cases.push((args.next()? as usize, args.next()? as usize));
                }
                (Op::Switch(value, default, cases), None)
            }
            15 => (Op::Unreachable, None),
            16 => {
                let ty = args.next()? as usize;
                let mut incoming = Vec::new();
                while args.left() >= 2 {
                    let value = signed(args.next()?);
                    let value = (next_id as i64 - value) as usize;
                    incoming.push((value, args.next()? as usize));
                }
                (Op::Phi(incoming), Some(ty))
            }
            19 => {
                let ty = args.next()? as usize;
                let flags = *ops.get(3).ok_or("record is too short")?;
                // If the bit isn't set, it's the type of the pointer.
                let (inner, pointer) = match self.module.types[ty] {
                    Type::Pointer(Some(inner), _) if flags & (1 << 6) == 0 => (inner, ty),
                    _ => (ty, self.find_type(Type::Pointer(Some(ty), 0))),
                };
                (Op::Alloca(inner), Some(pointer))
            }
            20 => {
                let (pointer, ty) = typed(&mut args)?;
                // The type is only missing in old bitcode.
                let ty = if args.left() == 3 {
                    args.next()? as usize
                } else {
                    match self.module.types[ty] {
                        Type::Pointer(Some(inner), _) => inner,
                        _ => return Err("load without a type".to_string()),
                    }
                };
                (Op::Load(pointer), Some(ty))
            }
            44 | 21 => {
                let pointer = typed(&mut args)?.0;
                let value = if code == 44 {
                    typed(&mut args)?.0
                } else {
                    absolute(args.next()?)
                };
                (Op::Store(pointer, value), None)
            }
            26 => {
                let (aggregate, mut ty) = typed(&mut args)?;
                let path: Vec<usize> = ops[args.pos..].iter().map(|&i| i as usize).collect();
                for &i in &path {
                    ty = match &self.module.types[ty] {
                        Type::Struct(fields, _) => *fields.get(i).ok_or("bad index")?,
                        Type::Array(element, _) => *element,
                        _ => return Err("expected an aggregate".to_string()),
                    };
                }
                (Op::ExtractValue(aggregate, path), Some(ty))
            }
            27 => {
                let (aggregate, ty) = typed(&mut args)?;
                let value = typed(&mut args)?.0;
                let path = ops[args.pos..].iter().map(|&i| i as usize).collect();
                (Op::InsertValue(aggregate, value, path), Some(ty))
            }
            34 => {
                args.next()?;
                let flags = args.next()?;
                if flags >> 17 & 1 != 0 {
                    args.next()?; // fast math flags
                }
                let mut function_type = None;
                if flags >> 15 & 1 != 0 {
                    function_type = Some(args.next()? as usize);
                }
                let (callee, callee_ty) = typed(&mut args)?;
                let function_type = match (function_type, &self.module.types[callee_ty]) {
                    (Some(ty), _) => ty,
                    (None, &Type::Pointer(Some(ty), _)) => ty,
                    _ => return Err("call without a type".to_string()),
                };
                let Type::Function(ret, params) = self.module.types[function_type].clone() else {
                    return Err("called something that's not a function".to_string());
                };
                let mut arguments = Vec::new();
                for ty in params {
                    if self.module.types[ty] == Type::Other {
                        args.next()?; // metadata
                        continue;
                    }
                    arguments.push(absolute(args.next()?));
                }
                (Op::Call(callee, arguments), Some(ret))
            }
            58 => {
                let (value, ty) = typed(&mut args)?;
                (Op::Copy(value), Some(ty))
            }
            _ => return Err(format!("unsupported instruction {code}")),
        };
        Ok(Some(res))
    }

    fn gep_type(
        &mut self,
        source_type: Option<TypeId>,
        base_ty: TypeId,
        indexes: &[ValueId],
        values: &[TypedValue],
    ) -> Res<TypeId> {
        let Type::Pointer(pointee, space) = self.module.types[base_ty] else {
            return Err("expected a pointer".to_string());
        };
        let Some(mut ty) = source_type.or(pointee) else {
            return Err("pointer to an unknown type".to_string());
        };
        if pointee.is_none() {
            return Ok(base_ty);
        }
        for &index in indexes.iter().skip(1) {
            ty = match &self.module.types[ty] {
                Type::Struct(fields, _) => {
                    let index = constant_int(values, index).ok_or("bad index")?;
                    *fields.get(index as usize).ok_or("bad index")?
                }
                Type::Array(element, _) | Type::Vector(element, _) => *element,
                _ => return Err("cannot look inside of a type".to_string()),
            };
        }
        Ok(self.find_type(Type::Pointer(Some(ty), space)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(signed(0), 0);
        assert_eq!(signed(4), 2);
        assert_eq!(signed(5), -2);
        let mut bits = Bits {
            data: &[0b1110_0100, 0b0000_0001],
            pos: 0,
            block_info: HashMap::new(),
        };
        assert_eq!(bits.read(2).unwrap(), 0);
        assert_eq!(bits.vbr(4).unwrap(), 1 | 7 << 3);
    }
}
