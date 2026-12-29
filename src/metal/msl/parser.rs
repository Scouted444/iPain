/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Turning Metal source code into a tree.

use super::lexer::{precedence, Tok, Token};
use super::Res;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Space {
    /// `constant` or `device`
    Buffer,
    Threadgroup,
}

/// A type the way it's written. What it means depends on where it's used, if
/// it's in a template.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeName {
    pub name: Rc<str>,
    pub arguments: Vec<Argument>,
    pub space: Option<Space>,
    pub is_const: bool,
    pub pointers: u32,
    pub reference: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Argument {
    Type(TypeName),
    Value(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(u64, bool),
    Float(f64, bool),
    Bool(bool),
    Name(Rc<str>),
    Unary(&'static str, Rc<Expr>),
    /// `++` or `--` afterwards
    Postfix(&'static str, Rc<Expr>),
    Binary(&'static str, Rc<Expr>, Rc<Expr>),
    /// The operator is empty for `=`.
    Assign(&'static str, Rc<Expr>, Rc<Expr>),
    Conditional(Rc<Expr>, Rc<Expr>, Rc<Expr>),
    Call(Rc<str>, Vec<Argument>, Vec<Expr>),
    Method(Rc<Expr>, Rc<str>, Vec<Expr>),
    Member(Rc<Expr>, Rc<str>),
    Index(Rc<Expr>, Rc<Expr>),
    Construct(TypeName, Vec<Expr>),
    List(Vec<Expr>),
    SizeOf(TypeName),
    Comma(Rc<Expr>, Rc<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub name: Rc<str>,
    pub arguments: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct Declaration {
    pub ty: TypeName,
    pub name: Rc<str>,
    /// Sizes of arrays, from the outside to the inside. `None` means that it
    /// follows from the value.
    pub dimensions: Vec<Option<Expr>>,
    pub attributes: Vec<Attribute>,
    pub value: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum Statement {
    Declare(Rc<Declaration>),
    Expr(Expr),
    Block(Vec<Statement>),
    /// Several variables that are declared at once. Unlike [Self::Block], this
    /// doesn't limit where they exist.
    Group(Vec<Statement>),
    If(Expr, Box<Statement>, Option<Box<Statement>>),
    For(Box<Statement>, Option<Expr>, Option<Expr>, Box<Statement>),
    While(Expr, Box<Statement>),
    DoWhile(Box<Statement>, Expr),
    Switch(Expr, Vec<Statement>),
    Case(Option<Expr>),
    Break,
    Continue,
    Return(Option<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FunctionKind {
    Normal,
    Vertex,
    Fragment,
    Kernel,
}

#[derive(Debug)]
pub struct FunctionTree {
    pub kind: FunctionKind,
    pub name: Rc<str>,
    pub template: Vec<Rc<str>>,
    pub result: TypeName,
    pub parameters: Vec<Declaration>,
    pub attributes: Vec<Attribute>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub struct StructTree {
    pub name: Rc<str>,
    pub template: Vec<Rc<str>>,
    pub fields: Vec<Declaration>,
}

#[derive(Default, Debug)]
pub struct Tree {
    pub structs: Vec<Rc<StructTree>>,
    pub aliases: Vec<(Rc<str>, Declaration)>,
    pub globals: Vec<Rc<Declaration>>,
    pub functions: Vec<Rc<FunctionTree>>,
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
    types: HashSet<Rc<str>>,
    template_functions: HashSet<Rc<str>>,
    tree: Tree,
    anonymous: u32,
}

/// Names of scalar types
pub const SCALARS: [&str; 20] = [
    "bool", "char", "int8_t", "uchar", "uint8_t", "short", "int16_t", "ushort", "uint16_t", "int",
    "int32_t", "uint", "uint32_t", "half", "float", "size_t", "ptrdiff_t", "long", "ulong", "void",
];

pub fn is_builtin_type(name: &str) -> bool {
    if SCALARS.contains(&name) {
        return true;
    }
    let name = name.strip_prefix("packed_").unwrap_or(name);
    if let Some(last) = name.chars().last() {
        if ('2'..='4').contains(&last) {
            let start = &name[..name.len() - 1];
            let scalar = start
                .strip_suffix('x')
                .and_then(|start| start.strip_suffix(['2', '3', '4']))
                .unwrap_or(start);
            if SCALARS.contains(&scalar) && scalar != "void" {
                return true;
            }
        }
    }
    matches!(
        name,
        "texture1d" | "texture1d_array" | "texture2d" | "texture2d_array" | "texture2d_ms"
            | "texture2d_ms_array" | "texture3d" | "texturecube" | "texturecube_array"
            | "texture_buffer" | "depth2d" | "depth2d_array" | "depth2d_ms" | "depthcube"
            | "depthcube_array" | "sampler" | "array" | "vec" | "matrix" | "atomic_uint"
            | "atomic_int" | "atomic_bool" | "atomic_float" | "atomic" | "auto" | "unsigned"
            | "signed" | "array_ref"
    )
}
fn is_template_type(name: &str) -> bool {
    name.starts_with("texture")
        || name.starts_with("depth")
        || matches!(name, "array" | "vec" | "matrix" | "atomic" | "array_ref")
}

pub fn parse(tokens: Vec<Token>) -> Res<Tree> {
    let mut parser = Parser {
        tokens,
        position: 0,
        types: HashSet::new(),
        template_functions: HashSet::new(),
        tree: Tree::default(),
        anonymous: 0,
    };
    while *parser.peek() != Tok::End {
        let line = parser.line();
        parser
            .top_level()
            .map_err(|e| format!("line {}: {e}", parser.line().max(line)))?;
    }
    Ok(parser.tree)
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.tokens[self.position].tok
    }
    fn peek_at(&self, offset: usize) -> &Tok {
        &self.tokens[(self.position + offset).min(self.tokens.len() - 1)].tok
    }
    fn line(&self) -> u32 {
        self.tokens[self.position].line
    }
    fn next(&mut self) -> Tok {
        let tok = self.peek().clone();
        if tok != Tok::End {
            self.position += 1;
        }
        tok
    }
    fn is(&self, op: &str) -> bool {
        matches!(self.peek(), Tok::Op(found) if *found == op)
    }
    fn eat(&mut self, op: &str) -> bool {
        let res = self.is(op);
        self.position += res as usize;
        res
    }
    fn expect(&mut self, op: &str) -> Res<()> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(format!("expected {op} instead of {:?}", self.peek()))
        }
    }
    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Tok::Id(found) if &found[..] == word)
    }
    fn eat_word(&mut self, word: &str) -> bool {
        let res = self.is_word(word);
        self.position += res as usize;
        res
    }
    fn name(&mut self) -> Res<Rc<str>> {
        match self.next() {
            Tok::Id(name) => Ok(name),
            other => Err(format!("expected a name instead of {other:?}")),
        }
    }
    /// The end of template arguments. `>>` counts as two of them.
    fn close_angle(&mut self) -> Res<()> {
        for (op, rest) in [(">>", ">"), (">=", "="), (">>=", ">=")] {
            if self.is(op) {
                self.tokens[self.position].tok = Tok::Op(rest);
                return Ok(());
            }
        }
        self.expect(">")
    }

    fn skip_namespaces(&mut self) {
        while matches!(self.peek(), Tok::Id(name) if matches!(&name[..], "metal" | "simd" | "fast" | "precise" | "std" | "raytracing"))
            && *self.peek_at(1) == Tok::Op("::")
        {
            self.position += 2;
        }
        if self.is("::") {
            self.position += 1;
        }
    }

    // === Types ===

    fn is_type_name(&self, name: &str) -> bool {
        is_builtin_type(name) || self.types.contains(name)
    }
    /// Whether a type comes next
    fn at_type(&self) -> bool {
        let mut offset = 0;
        while matches!(self.peek_at(offset), Tok::Id(name) if matches!(&name[..], "metal" | "simd" | "std"))
            && *self.peek_at(offset + 1) == Tok::Op("::")
        {
            offset += 2;
        }
        match self.peek_at(offset) {
            Tok::Id(name) => {
                matches!(
                    &name[..],
                    "const" | "constexpr" | "constant" | "device" | "thread" | "threadgroup"
                        | "static" | "struct" | "volatile" | "typename" | "inline"
                        | "threadgroup_imageblock" | "enum"
                ) || self.is_type_name(name)
            }
            _ => false,
        }
    }

    fn type_name(&mut self) -> Res<TypeName> {
        let mut space = None;
        let mut is_const = false;
        let mut found: Option<Rc<str>> = None;
        let mut unsigned = None;
        loop {
            self.skip_namespaces();
            let Tok::Id(name) = self.peek().clone() else {
                break;
            };
            match &name[..] {
                "const" | "constexpr" => is_const = true,
                "static" | "volatile" | "typename" | "inline" | "struct" | "thread" | "coherent"
                | "restrict" | "extern" => (),
                "constant" => {
                    space = Some(Space::Buffer);
                    is_const = true;
                }
                "device" => space = Some(Space::Buffer),
                "threadgroup" => space = Some(Space::Threadgroup),
                "unsigned" | "signed" => unsigned = Some(&name[..] == "unsigned"),
                _ if found.is_none() && self.is_type_name(&name) => found = Some(name),
                _ => break,
            }
            self.position += 1;
            if found.is_some() && self.is("<") {
                break;
            }
        }
        let name = match (found, unsigned) {
            (Some(name), Some(true)) => format!("u{name}").into(),
            (Some(name), _) => name,
            (None, Some(unsigned)) => if unsigned { "uint" } else { "int" }.into(),
            (None, None) => return Err(format!("expected a type instead of {:?}", self.peek())),
        };
        let mut arguments = Vec::new();
        if self.is("<") {
            self.position += 1;
            while !matches!(self.peek(), Tok::Op(op) if op.starts_with('>')) {
                arguments.push(self.template_argument()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.close_angle()?;
        }
        let mut res = TypeName {
            name,
            arguments,
            space,
            is_const,
            pointers: 0,
            reference: false,
        };
        loop {
            if self.eat("*") {
                res.pointers += 1;
            } else if self.eat("&") {
                res.reference = true;
            } else if self.eat("&&") {
                res.reference = true;
            } else if self.eat_word("const") {
                is_const = true;
            } else if self.is_word("constant") || self.is_word("device") {
                res.space = Some(Space::Buffer);
                self.position += 1;
            } else if self.eat_word("thread") || self.eat_word("restrict") || self.eat_word("volatile") {
            } else {
                break;
            }
        }
        res.is_const |= is_const;
        Ok(res)
    }
    fn template_argument(&mut self) -> Res<Argument> {
        self.skip_namespaces();
        if self.at_type() {
            return Ok(Argument::Type(self.type_name()?));
        }
        // access::sample and the like
        if let (Tok::Id(name), Tok::Op("::"), Tok::Id(value)) =
            (self.peek(), self.peek_at(1), self.peek_at(2))
        {
            let name = format!("{name}::{value}");
            self.position += 3;
            return Ok(Argument::Value(Expr::Name(name.into())));
        }
        // No comparisons in here
        Ok(Argument::Value(self.binary(7)?))
    }

    fn attributes(&mut self) -> Res<Vec<Attribute>> {
        let mut res = Vec::new();
        while self.is("[") && *self.peek_at(1) == Tok::Op("[") {
            self.position += 2;
            while !self.is("]") {
                let mut name = self.name()?;
                while self.eat("::") {
                    name = self.name()?;
                }
                let mut arguments = Vec::new();
                if self.eat("(") {
                    while !self.is(")") {
                        arguments.push(self.assignment()?);
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect(")")?;
                }
                res.push(Attribute { name, arguments });
                if !self.eat(",") {
                    break;
                }
            }
            self.expect("]")?;
            self.expect("]")?;
        }
        Ok(res)
    }

    /// Everything after the type
    fn declarator(&mut self, ty: TypeName) -> Res<Declaration> {
        let mut attributes = self.attributes()?;
        let name = self.name()?;
        let mut dimensions = Vec::new();
        attributes.extend(self.attributes()?);
        while self.is("[") && *self.peek_at(1) != Tok::Op("[") {
            self.position += 1;
            dimensions.push(if self.is("]") { None } else { Some(self.conditional()?) });
            self.expect("]")?;
            attributes.extend(self.attributes()?);
        }
        let mut value = None;
        if self.eat("=") {
            value = Some(self.initializer()?);
        } else if self.is("{") {
            value = Some(self.initializer()?);
        } else if self.is("(") {
            self.position += 1;
            let mut arguments = Vec::new();
            while !self.is(")") {
                arguments.push(self.assignment()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
            value = Some(Expr::Construct(
                TypeName {
                    reference: false,
                    ..ty.clone()
                },
                arguments,
            ));
        }
        attributes.extend(self.attributes()?);
        Ok(Declaration {
            ty,
            name,
            dimensions,
            attributes,
            value,
        })
    }
    fn initializer(&mut self) -> Res<Expr> {
        if !self.eat("{") {
            return self.assignment();
        }
        let mut items = Vec::new();
        while !self.is("}") {
            if self.eat(".") {
                // Only in the order of the fields
                self.name()?;
                self.expect("=")?;
            }
            items.push(self.initializer()?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(Expr::List(items))
    }

    // === Outside of functions ===

    fn top_level(&mut self) -> Res<()> {
        if self.eat(";") {
            return Ok(());
        }
        if self.eat_word("using") {
            if self.eat_word("namespace") {
                while !self.eat(";") {
                    self.next();
                }
                return Ok(());
            }
            let name = self.name()?;
            if self.eat("=") {
                let ty = self.type_name()?;
                self.alias(name, ty, vec![]);
            } else {
                while !self.is(";") {
                    self.next();
                }
            }
            return self.expect(";");
        }
        if self.eat_word("namespace") {
            // Names inside are treated as if they weren't in one.
            if !self.is("{") {
                self.name()?;
            }
            self.expect("{")?;
            while !self.eat("}") {
                self.top_level()?;
            }
            return Ok(());
        }
        if self.eat_word("typedef") {
            if self.is_word("struct") && (*self.peek_at(1) == Tok::Op("{") || *self.peek_at(2) == Tok::Op("{")) {
                self.position += 1;
                let name = self.structure(vec![])?;
                let ty = simple_type(name);
                let alias = self.name()?;
                self.alias(alias, ty, vec![]);
            } else if self.is_word("enum") {
                self.position += 1;
                self.enumeration()?;
                let alias = self.name()?;
                self.alias(alias, simple_type("int".into()), vec![]);
            } else {
                let ty = self.type_name()?;
                let declaration = self.declarator(ty)?;
                self.alias(declaration.name, declaration.ty, declaration.dimensions);
            }
            return self.expect(";");
        }
        if self.eat_word("static_assert") {
            while !self.eat(";") {
                self.next();
            }
            return Ok(());
        }
        if self.eat_word("enum") {
            self.enumeration()?;
            return self.expect(";");
        }
        let mut template = Vec::new();
        if self.eat_word("template") {
            self.expect("<")?;
            while !self.is(">") {
                if self.eat_word("typename") || self.eat_word("class") {
                    let name = self.name()?;
                    self.types.insert(name.clone());
                    template.push(name);
                } else {
                    self.type_name()?;
                    template.push(self.name()?);
                }
                if self.eat("=") {
                    self.template_argument()?;
                }
                if !self.eat(",") {
                    break;
                }
            }
            self.close_angle()?;
        }
        if self.is_word("struct") && !matches!(self.peek_at(2), Tok::Id(_)) {
            self.position += 1;
            let name = self.structure(template)?;
            if !self.is(";") {
                let ty = simple_type(name);
                let declaration = self.declarator(ty)?;
                self.tree.globals.push(Rc::new(declaration));
            }
            return self.expect(";");
        }

        let mut attributes = self.attributes()?;
        let mut kind = FunctionKind::Normal;
        loop {
            match self.peek() {
                Tok::Id(name) => match &name[..] {
                    "vertex" => kind = FunctionKind::Vertex,
                    "fragment" => kind = FunctionKind::Fragment,
                    "kernel" => kind = FunctionKind::Kernel,
                    "static" | "inline" | "extern" => (),
                    _ => break,
                },
                _ => break,
            }
            self.position += 1;
        }
        attributes.extend(self.attributes()?);
        if attributes.iter().any(|attribute| &attribute.name[..] == "kernel") {
            kind = FunctionKind::Kernel;
        }
        let ty = self.type_name()?;
        attributes.extend(self.attributes()?);
        let is_function = matches!(self.peek(), Tok::Id(_))
            && *self.peek_at(1) == Tok::Op("(")
            && self.has_parameters();
        if !is_function {
            loop {
                let declaration = self.declarator(ty.clone())?;
                self.tree.globals.push(Rc::new(declaration));
                if !self.eat(",") {
                    return self.expect(";");
                }
            }
        }
        let name = self.name()?;
        if !template.is_empty() {
            self.template_functions.insert(name.clone());
        }
        self.expect("(")?;
        let mut parameters = Vec::new();
        while !self.is(")") {
            let ty = self.type_name()?;
            if &ty.name[..] == "void" && ty.pointers == 0 {
                break;
            }
            // Parameters don't need a name
            if matches!(self.peek(), Tok::Op("," | ")")) {
                parameters.push(Declaration {
                    ty,
                    name: format!("unnamed{}", parameters.len()).into(),
                    dimensions: vec![],
                    attributes: vec![],
                    value: None,
                });
            } else if self.eat("(") {
                // Reference to an array: thread float (&x)[4]
                self.expect("&")?;
                let name = self.name()?;
                self.expect(")")?;
                let mut dimensions = Vec::new();
                while self.eat("[") {
                    dimensions.push(Some(self.conditional()?));
                    self.expect("]")?;
                }
                let attributes = self.attributes()?;
                parameters.push(Declaration {
                    ty: TypeName {
                        reference: true,
                        ..ty
                    },
                    name,
                    dimensions,
                    attributes,
                    value: None,
                });
            } else {
                parameters.push(self.declarator(ty)?);
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        attributes.extend(self.attributes()?);
        self.eat_word("const");
        if self.eat(";") {
            // The real one comes later.
            return Ok(());
        }
        self.expect("{")?;
        let body = self.block()?;
        self.tree.functions.push(Rc::new(FunctionTree {
            kind,
            name,
            template,
            result: ty,
            parameters,
            attributes,
            body,
        }));
        Ok(())
    }

    /// Whether the parentheses after a name contain parameters. If not, it's a
    /// variable: `constexpr sampler s(address::clamp_to_edge);`
    fn has_parameters(&mut self) -> bool {
        let start = self.position;
        self.position += 2;
        let res = self.is(")")
            || self.is("[")
            || self.at_type()
                && self.type_name().is_ok()
                && match self.peek() {
                    Tok::Id(_) | Tok::Op("," | ")" | "[") => true,
                    // Reference to an array
                    Tok::Op("(") => *self.peek_at(1) == Tok::Op("&"),
                    _ => false,
                };
        self.position = start;
        res
    }

    fn alias(&mut self, name: Rc<str>, ty: TypeName, dimensions: Vec<Option<Expr>>) {
        self.types.insert(name.clone());
        if ty.name == name {
            return;
        }
        let declaration = Declaration {
            ty,
            name: name.clone(),
            dimensions,
            attributes: vec![],
            value: None,
        };
        self.tree.aliases.push((name, declaration));
    }

    fn enumeration(&mut self) -> Res<()> {
        if !self.eat_word("class") {
            self.eat_word("struct");
        }
        if !self.is("{") && !self.is(":") {
            let name = self.name()?;
            self.alias(name, simple_type("int".into()), vec![]);
        }
        if self.eat(":") {
            self.type_name()?;
        }
        self.expect("{")?;
        let mut last: Option<Rc<str>> = None;
        while !self.is("}") {
            let name = self.name()?;
            let value = if self.eat("=") {
                self.conditional()?
            } else {
                match last {
                    Some(last) => Expr::Binary(
                        "+",
                        Rc::new(Expr::Name(last)),
                        Rc::new(Expr::Int(1, false)),
                    ),
                    None => Expr::Int(0, false),
                }
            };
            last = Some(name.clone());
            let mut ty = simple_type("int".into());
            ty.is_const = true;
            self.tree.globals.push(Rc::new(Declaration {
                ty,
                name,
                dimensions: vec![],
                attributes: vec![],
                value: Some(value),
            }));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")
    }

    fn structure(&mut self, template: Vec<Rc<str>>) -> Res<Rc<str>> {
        self.attributes()?;
        let name = if self.is("{") {
            self.anonymous += 1;
            format!("Anonymous{}", self.anonymous).into()
        } else {
            self.name()?
        };
        self.types.insert(name.clone());
        if self.is(";") {
            return Ok(name);
        }
        self.expect("{")?;
        let mut fields = Vec::new();
        while !self.eat("}") {
            if self.eat(";") || self.eat_word("public") && self.eat(":") {
                continue;
            }
            if self.is_word("struct") && (*self.peek_at(1) == Tok::Op("{") || *self.peek_at(2) == Tok::Op("{")) {
                self.position += 1;
                let inner = self.structure(vec![])?;
                if !self.is(";") {
                    fields.push(self.declarator(simple_type(inner))?);
                }
                self.expect(";")?;
                continue;
            }
            let ty = self.type_name()?;
            loop {
                let ty = ty.clone();
                if *self.peek_at(1) == Tok::Op("(") {
                    return Err("structs with functions aren't supported".to_string());
                }
                fields.push(self.declarator(ty)?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(";")?;
        }
        self.tree.structs.push(Rc::new(StructTree {
            name: name.clone(),
            template,
            fields,
        }));
        Ok(name)
    }

    // === Statements ===

    fn block(&mut self) -> Res<Vec<Statement>> {
        let mut res = Vec::new();
        while !self.eat("}") {
            if *self.peek() == Tok::End {
                return Err("unexpected end".to_string());
            }
            res.push(self.statement()?);
        }
        Ok(res)
    }

    fn statement(&mut self) -> Res<Statement> {
        self.attributes()?;
        if self.eat(";") {
            return Ok(Statement::Block(vec![]));
        }
        if self.eat("{") {
            return Ok(Statement::Block(self.block()?));
        }
        if self.eat_word("if") {
            self.eat_word("constexpr");
            self.expect("(")?;
            let condition = self.expression()?;
            self.expect(")")?;
            let yes = Box::new(self.statement()?);
            let no = if self.eat_word("else") {
                Some(Box::new(self.statement()?))
            } else {
                None
            };
            return Ok(Statement::If(condition, yes, no));
        }
        if self.eat_word("for") {
            self.expect("(")?;
            let start = if self.eat(";") {
                Statement::Block(vec![])
            } else {
                self.simple_statement()?
            };
            let condition = if self.is(";") { None } else { Some(self.expression()?) };
            self.expect(";")?;
            let step = if self.is(")") { None } else { Some(self.expression()?) };
            self.expect(")")?;
            let body = Box::new(self.statement()?);
            return Ok(Statement::For(Box::new(start), condition, step, body));
        }
        if self.eat_word("while") {
            self.expect("(")?;
            let condition = self.expression()?;
            self.expect(")")?;
            return Ok(Statement::While(condition, Box::new(self.statement()?)));
        }
        if self.eat_word("do") {
            let body = Box::new(self.statement()?);
            if !self.eat_word("while") {
                return Err("do without while".to_string());
            }
            self.expect("(")?;
            let condition = self.expression()?;
            self.expect(")")?;
            self.expect(";")?;
            return Ok(Statement::DoWhile(body, condition));
        }
        if self.eat_word("switch") {
            self.expect("(")?;
            let value = self.expression()?;
            self.expect(")")?;
            self.expect("{")?;
            return Ok(Statement::Switch(value, self.block()?));
        }
        if self.eat_word("case") {
            let value = self.conditional()?;
            self.expect(":")?;
            return Ok(Statement::Case(Some(value)));
        }
        if self.is_word("default") && *self.peek_at(1) == Tok::Op(":") {
            self.position += 2;
            return Ok(Statement::Case(None));
        }
        if self.eat_word("break") {
            self.expect(";")?;
            return Ok(Statement::Break);
        }
        if self.eat_word("continue") {
            self.expect(";")?;
            return Ok(Statement::Continue);
        }
        if self.eat_word("return") {
            let value = if self.is(";") { None } else { Some(self.initializer()?) };
            self.expect(";")?;
            return Ok(Statement::Return(value));
        }
        self.simple_statement()
    }

    /// A declaration or expression, including the semicolon
    fn simple_statement(&mut self) -> Res<Statement> {
        // `float3(x)` is an expression, `float3 x` is a declaration.
        let is_declaration = self.at_type() && {
            let start = self.position;
            let parsed = self.type_name().is_ok() && matches!(self.peek(), Tok::Id(_));
            self.position = start;
            parsed
        };
        if !is_declaration {
            let expr = self.expression()?;
            self.expect(";")?;
            return Ok(Statement::Expr(expr));
        }
        let ty = self.type_name()?;
        let mut list = Vec::new();
        loop {
            let declaration = self.declarator(ty.clone())?;
            list.push(Statement::Declare(Rc::new(declaration)));
            if !self.eat(",") {
                break;
            }
            // This belongs to the variable, not to the type.
            while self.eat("*") {}
        }
        self.expect(";")?;
        Ok(if list.len() == 1 {
            list.pop().unwrap()
        } else {
            Statement::Group(list)
        })
    }

    // === Expressions ===

    fn expression(&mut self) -> Res<Expr> {
        let mut res = self.assignment()?;
        while self.eat(",") {
            res = Expr::Comma(Rc::new(res), Rc::new(self.assignment()?));
        }
        Ok(res)
    }
    fn assignment(&mut self) -> Res<Expr> {
        let target = self.conditional()?;
        let op = match self.peek() {
            Tok::Op(op) => match *op {
                "=" => "",
                "+=" => "+",
                "-=" => "-",
                "*=" => "*",
                "/=" => "/",
                "%=" => "%",
                "&=" => "&",
                "|=" => "|",
                "^=" => "^",
                "<<=" => "<<",
                ">>=" => ">>",
                _ => return Ok(target),
            },
            _ => return Ok(target),
        };
        self.position += 1;
        let value = self.initializer()?;
        Ok(Expr::Assign(op, Rc::new(target), Rc::new(value)))
    }
    fn conditional(&mut self) -> Res<Expr> {
        let condition = self.binary(0)?;
        if !self.eat("?") {
            return Ok(condition);
        }
        let yes = self.assignment()?;
        self.expect(":")?;
        let no = self.assignment()?;
        Ok(Expr::Conditional(Rc::new(condition), Rc::new(yes), Rc::new(no)))
    }
    fn binary(&mut self, minimum: u32) -> Res<Expr> {
        let mut left = self.unary()?;
        while let Tok::Op(op) = *self.peek() {
            let Some(level) = precedence(op).filter(|&level| level > minimum) else {
                break;
            };
            self.position += 1;
            let right = self.binary(level)?;
            left = Expr::Binary(op, Rc::new(left), Rc::new(right));
        }
        Ok(left)
    }
    fn unary(&mut self) -> Res<Expr> {
        for op in ["-", "+", "!", "~", "*", "&", "++", "--"] {
            if self.eat(op) {
                return Ok(Expr::Unary(op, Rc::new(self.unary()?)));
            }
        }
        // C-style cast
        if self.is("(") {
            let start = self.position;
            self.position += 1;
            if self.at_type() {
                if let Ok(ty) = self.type_name() {
                    if self.eat(")") {
                        if self.is("{") {
                            let Expr::List(items) = self.initializer()? else {
                                unreachable!()
                            };
                            return Ok(Expr::Construct(ty, items));
                        }
                        return Ok(Expr::Construct(ty, vec![self.unary()?]));
                    }
                }
            }
            self.position = start;
        }
        self.postfix()
    }
    fn arguments(&mut self) -> Res<Vec<Expr>> {
        let mut res = Vec::new();
        while !self.is(")") {
            res.push(self.initializer()?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(res)
    }
    fn postfix(&mut self) -> Res<Expr> {
        let mut res = self.primary()?;
        loop {
            if self.eat("(") {
                let Expr::Name(name) = res else {
                    return Err("strange function call".to_string());
                };
                res = Expr::Call(name, vec![], self.arguments()?);
            } else if self.eat("[") {
                let index = self.expression()?;
                self.expect("]")?;
                res = Expr::Index(Rc::new(res), Rc::new(index));
            } else if self.is(".") || self.is("->") {
                self.position += 1;
                self.eat_word("template");
                let name = self.name()?;
                if self.is("<") && is_builtin_type(&name) {
                    self.type_name()?;
                }
                if self.eat("(") {
                    res = Expr::Method(Rc::new(res), name, self.arguments()?);
                } else {
                    res = Expr::Member(Rc::new(res), name);
                }
            } else if self.eat("++") {
                res = Expr::Postfix("++", Rc::new(res));
            } else if self.eat("--") {
                res = Expr::Postfix("--", Rc::new(res));
            } else {
                return Ok(res);
            }
        }
    }
    fn primary(&mut self) -> Res<Expr> {
        self.skip_namespaces();
        if self.at_type() {
            let ty = self.type_name()?;
            if self.eat("(") {
                return Ok(Expr::Construct(ty, self.arguments()?));
            }
            if self.is("{") {
                let list = self.initializer()?;
                return Ok(match list {
                    Expr::List(items) => Expr::Construct(ty, items),
                    other => other,
                });
            }
            if self.eat("::") {
                // Value of an enum
                return Ok(Expr::Name(self.name()?));
            }
            return Err(format!("unexpected type {}", ty.name));
        }
        match self.next() {
            Tok::Int(value, unsigned) => Ok(Expr::Int(value, unsigned)),
            Tok::Float(value, half) => Ok(Expr::Float(value, half)),
            Tok::Op("(") => {
                let res = self.expression()?;
                self.expect(")")?;
                Ok(res)
            }
            Tok::Op("{") => {
                self.position -= 1;
                self.initializer()
            }
            Tok::Id(name) => match &name[..] {
                "true" => Ok(Expr::Bool(true)),
                "false" => Ok(Expr::Bool(false)),
                "INFINITY" | "HUGE_VALF" => Ok(Expr::Float(f64::INFINITY, false)),
                "NAN" => Ok(Expr::Float(f64::NAN, false)),
                "FLT_MAX" | "MAXFLOAT" => Ok(Expr::Float(f32::MAX.into(), false)),
                "FLT_MIN" => Ok(Expr::Float(f32::MIN_POSITIVE.into(), false)),
                "FLT_EPSILON" => Ok(Expr::Float(f32::EPSILON.into(), false)),
                "HALF_MAX" => Ok(Expr::Float(65504.0, true)),
                "HALF_MIN" => Ok(Expr::Float(6.103515625e-5, true)),
                "HALF_EPSILON" => Ok(Expr::Float(0.0009765625, true)),
                "UINT_MAX" => Ok(Expr::Int(u32::MAX.into(), true)),
                "INT_MAX" => Ok(Expr::Int(i32::MAX as u64, false)),
                "INT_MIN" => Ok(Expr::Unary("-", Rc::new(Expr::Int(1 << 31, false)))),
                "M_PI_F" => Ok(Expr::Float(std::f64::consts::PI, false)),
                "M_PI_H" => Ok(Expr::Float(std::f64::consts::PI, true)),
                "M_PI_2_F" => Ok(Expr::Float(std::f64::consts::FRAC_PI_2, false)),
                "M_PI_4_F" => Ok(Expr::Float(std::f64::consts::FRAC_PI_4, false)),
                "M_1_PI_F" => Ok(Expr::Float(std::f64::consts::FRAC_1_PI, false)),
                "M_2_PI_F" => Ok(Expr::Float(std::f64::consts::FRAC_2_PI, false)),
                "M_E_F" => Ok(Expr::Float(std::f64::consts::E, false)),
                "M_SQRT2_F" => Ok(Expr::Float(std::f64::consts::SQRT_2, false)),
                "sizeof" => {
                    self.expect("(")?;
                    let ty = self.type_name()?;
                    self.expect(")")?;
                    Ok(Expr::SizeOf(ty))
                }
                "as_type" | "static_cast" | "reinterpret_cast" | "const_cast" => {
                    self.expect("<")?;
                    let ty = self.type_name()?;
                    self.close_angle()?;
                    self.expect("(")?;
                    let arguments = self.arguments()?;
                    Ok(if &name[..] == "static_cast" {
                        Expr::Construct(ty, arguments)
                    } else {
                        Expr::Call(name, vec![Argument::Type(ty)], arguments)
                    })
                }
                _ => {
                    if self.is("<") && self.template_functions.contains(&name) {
                        self.position += 1;
                        let mut types = Vec::new();
                        while !self.is(">") {
                            types.push(self.template_argument()?);
                            if !self.eat(",") {
                                break;
                            }
                        }
                        self.close_angle()?;
                        self.expect("(")?;
                        return Ok(Expr::Call(name, types, self.arguments()?));
                    }
                    if self.eat("::") {
                        // Things like coord::pixel, or an enum
                        let value = self.name()?;
                        return Ok(Expr::Name(format!("{name}::{value}").into()));
                    }
                    Ok(Expr::Name(name))
                }
            },
            other => Err(format!("unexpected {other:?}")),
        }
    }
}

pub fn simple_type(name: Rc<str>) -> TypeName {
    TypeName {
        name,
        arguments: vec![],
        space: None,
        is_const: false,
        pointers: 0,
        reference: false,
    }
}

#[allow(dead_code)]
pub fn has_template_arguments(name: &str) -> bool {
    is_template_type(name)
}
