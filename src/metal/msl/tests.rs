/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use super::*;
use std::collections::BTreeMap;

fn translate(source: &str, name: &str) -> Result<String, String> {
    let program = compile(source)?;
    let constants = FunctionConstants::default();
    let translated = program.translate(name, &constants, &BTreeMap::new())?;
    Ok(translated.source)
}

/// The C++ demo contains its shaders as strings.
fn demo() -> String {
    include_str!("../../../demos/swarm.m")
        .lines()
        .filter_map(|line| line.strip_prefix('"'))
        .filter_map(|line| line.rsplit_once('"'))
        .map(|(line, _)| line.replace("\\n", "\n"))
        .collect()
}

#[test]
fn demo_shaders() {
    let program = compile(&demo()).unwrap();
    let names: Vec<String> = program.functions().into_iter().map(|(name, _)| name).collect();
    assert_eq!(names.len(), 6, "{names:?}");
    let sums = translate(&demo(), "sums").unwrap();
    assert!(sums.contains("shared uint cs_shared_0[SHARED_SIZE_0];"));
    assert!(sums.contains("barrier();"));
    assert!(sums.contains("atomicAdd("));
}

#[test]
fn preprocessor_and_templates() {
    let source = "
        #define SCALE(x) ((x) * FACTOR)
        #if defined(FACTOR) || !defined(OTHER)
        #define FACTOR 2.0
        #else
        #error no
        #endif
        using namespace metal;
        template <typename T> T twice(T value) { return value + value; }
        struct Out { float4 color [[color(0)]]; };
        fragment Out shade(float4 p [[position]]) {
            Out o; o.color = twice(float4(SCALE(p.x))); return o;
        }";
    let glsl = translate(source, "shade").unwrap();
    assert!(glsl.starts_with("#version 330 core"), "{glsl}");
}

#[test]
fn errors_have_reasons() {
    let source = "fragment float4 f() { return float4(unknown_thing); }";
    let error = translate(source, "f").unwrap_err();
    assert!(error.contains("unknown_thing"), "{error}");
}
