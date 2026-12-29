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
fn numbers_in_templates() {
    let source = "
        using namespace metal;
        template <int N> vec<uint, N> bits(const vec<uint, N> width, const vec<uint, N> src) {
            vec<bool, N> none = (width == 0);
            return select(src >> width, vec<uint, N>(N), none);
        }
        uint bits(uint width, uint src);
        uint bits(uint width, uint src) { return src >> width; }
        fragment float4 shade(float4 p [[position]]) {
            uint2 two = bits(uint2(1u, 2u), uint2(p.xy));
            uint4 four = bits(uint4(1u, 2u, 3u, 4u), uint4(p));
            return float4(four) + float4(two.xyxy) + float(bits(1u, uint(p.x)));
        }";
    let glsl = translate(source, "shade").unwrap();
    assert!(glsl.contains("uvec2 ") && glsl.contains("bvec4 "), "{glsl}");
}

/// Unity puts the sampler for its shadows outside of the functions.
#[test]
fn global_with_arguments() {
    let source = "
        using namespace metal;
        constexpr sampler shadows(address::clamp_to_edge, filter::linear, compare_func::greater_equal);
        constant float4 tint(float2(1.0), 0.5, 1.0);
        float half_of(float x) { return x * 0.5; }
        float nothing() { return 0.0; }
        fragment float4 shade(float4 p [[position]], depth2d<float, access::sample> map [[texture(0)]]) {
            return tint * map.sample_compare(shadows, p.xy, saturate(p.z), level(0.0)) + half_of(p.x) + nothing();
        }";
    let glsl = translate(source, "shade").unwrap();
    assert!(glsl.contains("sampler2DShadow"), "{glsl}");
}

#[test]
fn errors_have_reasons() {
    let source = "fragment float4 f() { return float4(unknown_thing); }";
    let error = translate(source, "f").unwrap_err();
    assert!(error.contains("unknown_thing"), "{error}");
}
