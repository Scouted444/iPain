/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Turns shaders for OpenGL ES 2 and 3 into ones for desktop OpenGL.
//!
//! Part of iPain, not of upstream touchHLE.
//!
//! The languages are nearly the same. Desktop drivers can often compile the
//! mobile version directly, but how well that works differs between them.

/// Names of macros can't start with `GL_`, so those that apps check for get
/// another prefix.
const PREFIX: &str = "IPAIN_GL_";

/// Extensions of the shading language that desktop OpenGL always has.
const EXTENSIONS: &[&str] = &[
    "OES_standard_derivatives",
    "EXT_shader_texture_lod",
    "EXT_shadow_samplers",
    "EXT_draw_instanced",
    "EXT_frag_depth",
];

/// Remove comments, but keep the lines.
fn without_comments(source: &str) -> String {
    let mut res = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("//") {
            let end = rest.find('\n').unwrap_or(rest.len());
            rest = &rest[end..];
        } else if rest.starts_with("/*") {
            let end = rest[2..].find("*/").map_or(rest.len(), |end| end + 4);
            res.push(' ');
            res.extend(rest[..end].chars().filter(|&c| c == '\n'));
            rest = &rest[end..];
        } else {
            res.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    res
}

/// Replace whole words.
fn replace_words(line: &str, replace: impl Fn(&str) -> Option<String>) -> String {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut res = String::with_capacity(line.len());
    let mut rest = line;
    while !rest.is_empty() {
        let length = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        if length > 0 {
            match replace(&rest[..length]) {
                Some(word) => res.push_str(&word),
                None => res.push_str(&rest[..length]),
            }
        }
        rest = &rest[length..];
        let length = rest.find(is_word).unwrap_or(rest.len());
        res.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    res
}

/// Remove `precision mediump float;`, which older versions of the language for
/// desktops don't know. It never has an effect there.
fn without_precision(source: &str) -> String {
    let mut res = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find("precision") {
        let before = rest[..start].chars().next_back();
        let is_start = before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        let statement = &rest[start + "precision".len()..];
        let end = statement.find(';');
        let is_statement = is_start
            && statement.starts_with(char::is_whitespace)
            && end.is_some_and(|end| {
                let words = statement[..end].split_whitespace();
                words.clone().count() == 2
                    && words
                        .flat_map(|word| word.chars())
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        if is_statement {
            res.push_str(&rest[..start]);
            rest = &statement[end.unwrap() + 1..];
        } else {
            let end = start + "precision".len();
            res.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    res.push_str(rest);
    res
}

pub fn to_desktop(source: &str) -> String {
    let source = without_comments(source);
    let mut is_es3 = false;
    let mut lines = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        let directive = trimmed
            .strip_prefix('#')
            .map(str::trim_start)
            .unwrap_or_default();
        if directive.starts_with("version") {
            is_es3 = directive.contains('3');
            lines.push(String::new());
        } else if directive.starts_with("extension") {
            lines.push(String::new());
        } else {
            lines.push(replace_words(line, |word| {
                let name = word.strip_prefix("GL_")?;
                Some(format!("{PREFIX}{name}"))
            }));
        }
    }
    let mut body = lines.join("\n");
    body.push('\n');

    let mut res = String::new();
    if is_es3 {
        res += "#version 330\n";
    } else {
        res += "#version 120\n#extension GL_ARB_shader_texture_lod : enable\n";
        body = without_precision(&body);
        for (from, to) in [
            ("lowp", ""),
            ("mediump", ""),
            ("highp", ""),
            ("texture2DLodEXT", "texture2DLod"),
            ("texture2DProjLodEXT", "texture2DProjLod"),
            ("textureCubeLodEXT", "textureCubeLod"),
            ("texture2DGradEXT", "texture2DGradARB"),
            ("texture2DProjGradEXT", "texture2DProjGradARB"),
            ("textureCubeGradEXT", "textureCubeGradARB"),
            ("gl_FragDepthEXT", "gl_FragDepth"),
            ("gl_InstanceIDEXT", "gl_InstanceIDARB"),
            ("shadow2DEXT(s, c)", "shadow2D(s, c).r"),
            ("shadow2DProjEXT(s, c)", "shadow2DProj(s, c).r"),
            ("gl_MaxVertexUniformVectors", "256"),
            ("gl_MaxFragmentUniformVectors", "224"),
            ("gl_MaxVaryingVectors", "15"),
        ] {
            res += &format!("#define {from} {to}\n");
        }
        if body.contains("gl_InstanceIDEXT") {
            res = res.replacen(
                "#extension",
                "#extension GL_ARB_draw_instanced : enable\n#extension",
                1,
            );
        }
    }
    res += &format!("#define {PREFIX}ES 1\n#define {PREFIX}FRAGMENT_PRECISION_HIGH 1\n");
    for name in EXTENSIONS {
        res += &format!("#define {PREFIX}{name} 1\n");
    }
    // So that the lines in error messages are right
    res += "#line 1\n";
    res + &body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_2() {
        let res = to_desktop(
            "// a comment with precision\n\
             #extension GL_OES_standard_derivatives : enable\n\
             #ifdef GL_ES\nprecision mediump float;\n#endif\n\
             varying lowp vec4 v_fragmentColor; /* two\nlines */\n\
             uniform vec2 my_precision;\n\
             void main() { gl_FragColor = v_fragmentColor; }",
        );
        assert!(res.starts_with("#version 120\n"));
        assert!(!res.contains("precision mediump"));
        assert!(!res.contains("OES_standard_derivatives :"));
        assert!(res.contains("#ifdef IPAIN_GL_ES"));
        assert!(res.contains("vec2 my_precision;"));
        assert!(res.contains("gl_FragColor = v_fragmentColor"));
    }

    #[test]
    fn version_3() {
        let res = to_desktop(
            "#version 300 es\nprecision highp float;\nout vec4 color;\nvoid main() { color = vec4(1); }",
        );
        assert!(res.starts_with("#version 330\n"));
        assert!(res.contains("precision highp float;"));
        assert!(!res.contains("300 es"));
    }
}
