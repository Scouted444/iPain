/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Splitting Metal source code into tokens, including the preprocessor.

use super::Res;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Id(Rc<str>),
    /// Value, and whether it is unsigned
    Int(u64, bool),
    /// Value, and whether it is a `half`
    Float(f64, bool),
    Str(Rc<str>),
    Op(&'static str),
    End,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    /// Whether there was a space before it, which matters for macros.
    space: bool,
}

const OPERATORS: [&str; 48] = [
    "<<=", ">>=", "...", "->*", "::", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&",
    "||", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "##", "{", "}", "(", ")", "[", "]", ";",
    ",", ".", "?", ":", "+", "-", "*", "/", "%", "&", "|", "^", "~", "!", "<", ">",
];

fn tokenize(text: &str, line: u32) -> Res<Vec<Token>> {
    let bytes = text.as_bytes();
    let mut position = 0;
    let mut res = Vec::new();
    let mut space = false;
    while position < bytes.len() {
        let c = bytes[position];
        if c.is_ascii_whitespace() {
            position += 1;
            space = true;
            continue;
        }
        let start = position;
        let tok = if c.is_ascii_alphabetic() || c == b'_' || c == b'$' {
            while position < bytes.len()
                && (bytes[position].is_ascii_alphanumeric() || matches!(bytes[position], b'_' | b'$'))
            {
                position += 1;
            }
            Tok::Id(text[start..position].into())
        } else if c.is_ascii_digit()
            || (c == b'.' && bytes.get(position + 1).is_some_and(u8::is_ascii_digit))
        {
            number(text, &mut position)?
        } else if c == b'"' || c == b'\'' {
            position += 1;
            while position < bytes.len() && bytes[position] != c {
                position += 1 + (bytes[position] == b'\\') as usize;
            }
            position = (position + 1).min(bytes.len());
            Tok::Str(text[start..position].into())
        } else if c == b'=' && bytes.get(position + 1) != Some(&b'=') {
            position += 1;
            Tok::Op("=")
        } else if c == b'#' && bytes.get(position + 1) != Some(&b'#') {
            position += 1;
            Tok::Op("#")
        } else {
            let op = OPERATORS
                .iter()
                .find(|op| text[position..].starts_with(**op))
                .ok_or_else(|| format!("line {line}: strange character {:?}", c as char))?;
            position += op.len();
            Tok::Op(op)
        };
        res.push(Token { tok, line, space });
        space = false;
    }
    Ok(res)
}

fn number(text: &str, position: &mut usize) -> Res<Tok> {
    let bytes = text.as_bytes();
    let start = *position;
    let hex = text[start..].starts_with("0x") || text[start..].starts_with("0X");
    if hex {
        *position += 2;
        while bytes.get(*position).is_some_and(u8::is_ascii_hexdigit) {
            *position += 1;
        }
    } else {
        while let Some(&c) = bytes.get(*position) {
            let exponent = matches!(bytes[*position - (*position > start) as usize], b'e' | b'E');
            if c.is_ascii_digit()
                || c == b'.'
                || matches!(c, b'e' | b'E')
                || (matches!(c, b'+' | b'-') && *position > start && exponent)
            {
                *position += 1;
            } else {
                break;
            }
        }
    }
    let digits = &text[start..*position];
    let suffix_start = *position;
    while bytes.get(*position).is_some_and(u8::is_ascii_alphabetic) {
        *position += 1;
    }
    let suffix = text[suffix_start..*position].to_ascii_lowercase();
    if !hex && (digits.contains(['.', 'e', 'E']) || matches!(&suffix[..], "f" | "h")) {
        let value = digits.parse().map_err(|_| format!("strange number {digits}"))?;
        return Ok(Tok::Float(value, suffix == "h"));
    }
    let value = if hex {
        u64::from_str_radix(&digits[2..], 16)
    } else if digits.len() > 1 && digits.starts_with('0') {
        u64::from_str_radix(&digits[1..], 8)
    } else {
        digits.parse()
    };
    let value = value.map_err(|_| format!("strange number {digits}"))?;
    Ok(Tok::Int(value, suffix.contains('u')))
}

/// Replace comments by spaces, and join lines that end with a backslash.
fn clean(source: &str) -> Vec<(u32, String)> {
    let mut lines = vec![];
    let mut current = String::new();
    let mut start_line = 1;
    let mut line = 1;
    let mut chars = source.chars().peekable();
    let mut in_comment = false;
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                line += 1;
                if in_comment {
                    continue;
                }
                lines.push((start_line, std::mem::take(&mut current)));
                start_line = line;
            }
            '*' if in_comment => {
                if chars.peek() == Some(&'/') {
                    chars.next();
                    in_comment = false;
                    current.push(' ');
                }
            }
            _ if in_comment => (),
            '\r' => (),
            '\\' if chars.peek() == Some(&'\n') => {
                chars.next();
                line += 1;
            }
            '\\' if chars.peek() == Some(&'\r') => {
                chars.next();
                chars.next();
                line += 1;
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                in_comment = true;
            }
            '/' if chars.peek() == Some(&'/') => {
                while chars.peek().is_some_and(|&c| c != '\n') {
                    chars.next();
                }
            }
            c => current.push(c),
        }
    }
    lines.push((start_line, current));
    lines
}

#[derive(Clone)]
struct Macro {
    parameters: Option<Vec<Rc<str>>>,
    variadic: bool,
    body: Vec<Token>,
}

struct Preprocessor {
    macros: HashMap<Rc<str>, Rc<Macro>>,
}

pub fn preprocess(source: &str) -> Res<Vec<Token>> {
    let mut this = Preprocessor {
        macros: HashMap::new(),
    };
    for (name, value) in [
        ("__METAL_VERSION__", 230),
        ("__METAL_IOS__", 1),
        ("__METAL__", 1),
        ("__HAVE_FMA__", 1),
        ("__HAVE_NATIVE_HALF__", 1),
        ("__IPHONE_OS_VERSION_MIN_REQUIRED", 150000),
        ("TARGET_OS_IPHONE", 1),
        ("__ARM_ARCH_ISA_A64", 0),
    ] {
        let body = tokenize(&value.to_string(), 0)?;
        this.macros.insert(
            name.into(),
            Rc::new(Macro {
                parameters: None,
                variadic: false,
                body,
            }),
        );
    }
    let mut res = Vec::new();
    // Whether this part is active, and whether one of the parts already was
    let mut conditions: Vec<(bool, bool)> = Vec::new();
    // Uses of macros can continue on the next line
    let mut pending: Vec<Token> = Vec::new();
    for (line, text) in clean(source) {
        let trimmed = text.trim_start();
        let active = conditions.iter().all(|&(active, _)| active);
        let Some(directive) = trimmed.strip_prefix('#') else {
            if active {
                pending.extend(tokenize(&text, line)?);
            }
            continue;
        };
        res.append(&mut this.expand(std::mem::take(&mut pending), &HashSet::new())?);
        let directive = directive.trim_start();
        let end = directive
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(directive.len());
        let (name, rest) = directive.split_at(end);
        match name {
            "if" | "ifdef" | "ifndef" => {
                let value = active
                    && match name {
                        "if" => this.condition(rest, line)?,
                        "ifdef" => this.macros.contains_key(rest.trim()),
                        _ => !this.macros.contains_key(rest.trim()),
                    };
                conditions.push((value, value));
            }
            "elif" => {
                let (_, done) = conditions.pop().ok_or("#elif without #if")?;
                let outer = conditions.iter().all(|&(active, _)| active);
                let value = !done && outer && this.condition(rest, line)?;
                conditions.push((value, done || value));
            }
            "else" => {
                let (_, done) = conditions.pop().ok_or("#else without #if")?;
                conditions.push((!done, true));
            }
            "endif" => {
                conditions.pop().ok_or("#endif without #if")?;
            }
            "define" if active => this.define(rest, line)?,
            "undef" if active => {
                this.macros.remove(rest.trim());
            }
            "error" if active => return Err(format!("line {line}: {}", rest.trim())),
            // #include, #pragma, #line
            _ => (),
        }
    }
    res.append(&mut this.expand(pending, &HashSet::new())?);
    res.push(Token {
        tok: Tok::End,
        line: 0,
        space: false,
    });
    Ok(res)
}

impl Preprocessor {
    fn define(&mut self, text: &str, line: u32) -> Res<()> {
        let mut tokens = tokenize(text, line)?.into_iter().peekable();
        let Some(Tok::Id(name)) = tokens.next().map(|token| token.tok) else {
            return Err(format!("line {line}: strange #define"));
        };
        let mut parameters = None;
        let mut variadic = false;
        if tokens
            .peek()
            .is_some_and(|token| token.tok == Tok::Op("(") && !token.space)
        {
            let mut list = Vec::new();
            for token in tokens.by_ref() {
                match token.tok {
                    Tok::Id(name) => list.push(name),
                    Tok::Op("...") => {
                        variadic = true;
                        list.push("__VA_ARGS__".into());
                    }
                    Tok::Op(")") => break,
                    _ => (),
                }
            }
            parameters = Some(list);
        }
        let body = tokens.collect();
        self.macros.insert(
            name,
            Rc::new(Macro {
                parameters,
                variadic,
                body,
            }),
        );
        Ok(())
    }

    /// Replace macros. `hidden` are those that are already being expanded.
    fn expand(&self, tokens: Vec<Token>, hidden: &HashSet<Rc<str>>) -> Res<Vec<Token>> {
        let mut res = Vec::with_capacity(tokens.len());
        let mut position = 0;
        while position < tokens.len() {
            let token = &tokens[position];
            position += 1;
            let Tok::Id(name) = &token.tok else {
                res.push(token.clone());
                continue;
            };
            let found = self.macros.get(name).filter(|_| !hidden.contains(name));
            let Some(found) = found else {
                res.push(token.clone());
                continue;
            };
            let mut arguments: Vec<Vec<Token>> = Vec::new();
            if let Some(parameters) = &found.parameters {
                if tokens.get(position).map(|token| &token.tok) != Some(&Tok::Op("(")) {
                    res.push(token.clone());
                    continue;
                }
                position += 1;
                let mut depth = 0;
                let mut current = Vec::new();
                loop {
                    let Some(next) = tokens.get(position) else {
                        return Err(format!("line {}: macro use without end", token.line));
                    };
                    position += 1;
                    match next.tok {
                        Tok::Op("(" | "[" | "{") => depth += 1,
                        Tok::Op(")") if depth == 0 => break,
                        Tok::Op(")" | "]" | "}") => depth -= 1,
                        Tok::Op(",")
                            if depth == 0
                                && !(found.variadic && arguments.len() + 1 == parameters.len()) =>
                        {
                            arguments.push(std::mem::take(&mut current));
                            continue;
                        }
                        _ => (),
                    }
                    current.push(next.clone());
                }
                arguments.push(current);
                arguments.resize(parameters.len().max(arguments.len()), Vec::new());
            }
            let mut body = Vec::new();
            let parameters = found.parameters.as_deref().unwrap_or(&[]);
            let index_of = |tok: &Tok| match tok {
                Tok::Id(name) => parameters.iter().position(|parameter| parameter == name),
                _ => None,
            };
            let mut items = found.body.iter().peekable();
            while let Some(item) = items.next() {
                let joins = items.peek().is_some_and(|next| next.tok == Tok::Op("##"));
                match index_of(&item.tok) {
                    Some(index) if joins => body.extend(arguments[index].iter().cloned()),
                    Some(index) => {
                        body.extend(self.expand(arguments[index].clone(), hidden)?);
                    }
                    None if item.tok == Tok::Op("##") => {
                        let Some(next) = items.next() else { break };
                        let mut next = match index_of(&next.tok) {
                            Some(index) => arguments[index].clone(),
                            None => vec![next.clone()],
                        };
                        if next.is_empty() {
                            continue;
                        }
                        let rest = next.split_off(1);
                        if let Some(last) = body.pop() {
                            let joined = format!("{}{}", spelling(&last), spelling(&next[0]));
                            body.extend(tokenize(&joined, token.line)?);
                        } else {
                            body.append(&mut next);
                        }
                        body.extend(rest);
                    }
                    None => body.push(item.clone()),
                }
            }
            for item in &mut body {
                item.line = token.line;
            }
            let mut hidden = hidden.clone();
            hidden.insert(name.clone());
            // The result can be the name of a macro whose arguments follow.
            let mut expanded = self.expand(body, &hidden)?;
            let continues = match expanded.last().map(|token| &token.tok) {
                Some(Tok::Id(last)) => {
                    !hidden.contains(last)
                        && self.macros.get(last).is_some_and(|m| m.parameters.is_some())
                        && tokens.get(position).map(|token| &token.tok) == Some(&Tok::Op("("))
                }
                _ => false,
            };
            if continues {
                let last = expanded.pop().unwrap();
                res.append(&mut expanded);
                let mut rest = vec![last];
                rest.extend(tokens[position..].iter().cloned());
                res.append(&mut self.expand(rest, &HashSet::new())?);
                return Ok(res);
            }
            res.append(&mut expanded);
        }
        Ok(res)
    }

    fn condition(&self, text: &str, line: u32) -> Res<bool> {
        // `defined` has to come before replacing macros.
        let mut tokens = Vec::new();
        let mut items = tokenize(text, line)?.into_iter().peekable();
        while let Some(token) = items.next() {
            let is_check = match &token.tok {
                Tok::Id(name) => matches!(
                    &name[..],
                    "defined" | "__has_builtin" | "__has_include" | "__has_attribute"
                        | "__has_extension" | "__has_feature"
                ),
                _ => false,
            };
            if !is_check {
                tokens.push(token);
                continue;
            }
            let mut names = Vec::new();
            if items.next_if(|next| next.tok == Tok::Op("(")).is_some() {
                for next in items.by_ref() {
                    if next.tok == Tok::Op(")") {
                        break;
                    }
                    names.push(next.tok);
                }
            } else if let Some(next) = items.next() {
                names.push(next.tok);
            }
            let is_defined = matches!(&token.tok, Tok::Id(name) if &name[..] == "defined")
                && matches!(names.first(), Some(Tok::Id(name)) if self.macros.contains_key(name));
            tokens.push(Token {
                tok: Tok::Int(is_defined as u64, false),
                ..token
            });
        }
        let tokens = self.expand(tokens, &HashSet::new())?;
        let mut position = 0;
        Ok(evaluate(&tokens, &mut position, 0) != 0)
    }
}

fn spelling(token: &Token) -> String {
    match &token.tok {
        Tok::Id(name) | Tok::Str(name) => name.to_string(),
        Tok::Int(value, unsigned) => format!("{value}{}", if *unsigned { "u" } else { "" }),
        Tok::Float(value, _) => format!("{value:?}"),
        Tok::Op(op) => op.to_string(),
        Tok::End => String::new(),
    }
}

/// Importance of an operator between two values
pub fn precedence(op: &str) -> Option<u32> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => return None,
    })
}

pub fn integer_operation(op: &str, a: i64, b: i64) -> i64 {
    match op {
        "||" => (a != 0 || b != 0) as i64,
        "&&" => (a != 0 && b != 0) as i64,
        "|" => a | b,
        "^" => a ^ b,
        "&" => a & b,
        "==" => (a == b) as i64,
        "!=" => (a != b) as i64,
        "<" => (a < b) as i64,
        ">" => (a > b) as i64,
        "<=" => (a <= b) as i64,
        ">=" => (a >= b) as i64,
        "<<" => a.wrapping_shl(b as u32),
        ">>" => a.wrapping_shr(b as u32),
        "+" => a.wrapping_add(b),
        "-" => a.wrapping_sub(b),
        "*" => a.wrapping_mul(b),
        "/" => a.checked_div(b).unwrap_or(0),
        "%" => a.checked_rem(b).unwrap_or(0),
        _ => 0,
    }
}

fn evaluate(tokens: &[Token], position: &mut usize, minimum: u32) -> i64 {
    let token = tokens.get(*position).map(|token| token.tok.clone());
    *position += 1;
    let mut value = match token {
        Some(Tok::Int(value, _)) => value as i64,
        Some(Tok::Op("!")) => (evaluate(tokens, position, 11) == 0) as i64,
        Some(Tok::Op("-")) => -evaluate(tokens, position, 11),
        Some(Tok::Op("+")) => evaluate(tokens, position, 11),
        Some(Tok::Op("~")) => !evaluate(tokens, position, 11),
        Some(Tok::Op("(")) => {
            let value = evaluate(tokens, position, 0);
            *position += 1;
            value
        }
        _ => 0,
    };
    while let Some(Token { tok: Tok::Op(op), .. }) = tokens.get(*position) {
        if *op == "?" && minimum == 0 {
            *position += 1;
            let yes = evaluate(tokens, position, 0);
            *position += 1;
            let no = evaluate(tokens, position, 0);
            return if value != 0 { yes } else { no };
        }
        let Some(level) = precedence(op).filter(|&level| level > minimum) else {
            break;
        };
        *position += 1;
        let other = evaluate(tokens, position, level);
        value = integer_operation(op, value, other);
    }
    value
}
