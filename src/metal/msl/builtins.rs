/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Metal's built-in functions, textures and samplers.

use super::super::metallib::Stage;
use super::super::translate::{Dimension, SamplerRef, TextureUse};
use super::output::*;
use super::parser::*;
use super::types::*;
use super::Res;

/// More functions that the output can use, see
/// [super::super::translate::HELPERS].
pub const MORE_HELPERS: &str = "\
vec4 ip_gather_part(sampler2D s, vec2 p, int c) {
    ivec2 z = textureSize(s, 0), a = ivec2(floor(p * vec2(z) - 0.5));
    ivec2 lo = clamp(a, ivec2(0), z - 1), hi = clamp(a + 1, ivec2(0), z - 1);
    return vec4(texelFetch(s, ivec2(lo.x, hi.y), 0)[c], texelFetch(s, hi, 0)[c],
        texelFetch(s, ivec2(hi.x, lo.y), 0)[c], texelFetch(s, lo, 0)[c]);
}
vec4 ip_gather_compare(sampler2DShadow s, vec2 p, float r) {
    vec2 z = vec2(textureSize(s, 0)), a = floor(p * z - 0.5) + 0.5;
    return vec4(textureLod(s, vec3((a + vec2(0.0, 1.0)) / z, r), 0.0),
        textureLod(s, vec3((a + 1.0) / z, r), 0.0),
        textureLod(s, vec3((a + vec2(1.0, 0.0)) / z, r), 0.0), textureLod(s, vec3(a / z, r), 0.0));
}
int ip_levels(ivec2 s) { return int(floor(log2(float(max(s.x, s.y))) + 0.001)) + 1; }
uint ip_popcount(uint x) {
    x = x - (x >> 1 & 0x55555555u);
    x = (x & 0x33333333u) + (x >> 2 & 0x33333333u);
    return ((x + (x >> 4) & 0x0f0f0f0fu) * 0x01010101u) >> 24;
}
uint ip_reverse(uint x) {
    x = (x >> 1 & 0x55555555u) | (x & 0x55555555u) << 1;
    x = (x >> 2 & 0x33333333u) | (x & 0x33333333u) << 2;
    x = (x >> 4 & 0x0f0f0f0fu) | (x & 0x0f0f0f0fu) << 4;
    x = (x >> 8 & 0x00ff00ffu) | (x & 0x00ff00ffu) << 8;
    return x >> 16 | x << 16;
}
uint ip_clz(uint x) {
    uint n = 0u;
    if (x == 0u) return 32u;
    if (x < 0x10000u) { n += 16u; x <<= 16; }
    if (x < 0x1000000u) { n += 8u; x <<= 8; }
    if (x < 0x10000000u) { n += 4u; x <<= 4; }
    if (x < 0x40000000u) { n += 2u; x <<= 2; }
    if (x < 0x80000000u) n += 1u;
    return n;
}
uint ip_mul_hi(uint a, uint b) {
    uint c = a & 65535u, d = b & 65535u, e = a >> 16, f = b >> 16;
    uint m = e * d + (c * d >> 16), n = c * f + (m & 65535u);
    return e * f + (m >> 16) + (n >> 16);
}
";

/// Functions that have the same name in GLSL, and whose arguments and results
/// all have the same type.
const SAME: [&str; 38] = [
    "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
    "exp", "exp2", "log", "log2", "sqrt", "floor", "ceil", "trunc", "fract", "normalize",
    "faceforward", "reflect", "step", "smoothstep", "pow", "mix", "clamp", "min", "max", "abs",
    "sign", "cross", "fwidth", "radians", "degrees", "ldexp",
];

fn letter(i: u32) -> &'static str {
    ["x", "y", "z", "w"][i as usize]
}

/// Do something for every component of a vector.
fn each(glsl: &str, count: u32, function: impl Fn(&str) -> String) -> String {
    if count == 1 {
        return function("");
    }
    let parts: Vec<String> = (0..count).map(|i| function(&format!(".{}", letter(i)))).collect();
    format!("{glsl}({})", parts.join(", "))
}

impl Output<'_> {
    /// Evaluate something once, if it gets used several times.
    fn once(&mut self, ty: &Ty, text: String) -> Res<String> {
        if text.len() < 40 || self.scopes_are_global() {
            return Ok(text);
        }
        let name = self.temporary();
        let glsl = self.glsl(ty)?;
        self.line(format!("{glsl} {name} = {text};"));
        Ok(name)
    }

    pub(super) fn builtin(
        &mut self,
        name: &str,
        types: &[Argument],
        arguments: &[Expr],
    ) -> Res<Ex> {
        if name == "is_function_constant_defined" {
            let call = Expr::Call(name.into(), vec![], arguments.to_vec());
            let known = self.constant(&call)?;
            let mut res = Ex::new(Ty::BOOL, (known != 0).to_string());
            res.known = Some(known);
            return Ok(res);
        }
        if name == "is_null_texture" {
            return Ok(Ex::new(Ty::BOOL, "false"));
        }
        if matches!(
            name,
            "threadgroup_barrier" | "simdgroup_barrier" | "atomic_thread_fence"
        ) {
            // The arguments only say which kind of memory it's about.
            self.line("memoryBarrier();");
            if name != "atomic_thread_fence" {
                self.line("barrier();");
            }
            return Ok(Ex::new(Ty::Void, ""));
        }
        let mut args = Vec::new();
        for argument in arguments {
            if matches!(argument, Expr::Name(name) if name.contains("memory_order_")) {
                continue;
            }
            args.push(self.expr(argument)?);
        }
        if name.starts_with("atomic_") {
            return self.atomic(name, &args);
        }
        match name {
            "discard_fragment" => {
                self.line("discard;");
                return Ok(Ex::new(Ty::Void, ""));
            }
            "as_type" | "reinterpret_cast" => {
                let [Argument::Type(to)] = types else {
                    return Err("cast without a type".to_string());
                };
                let to = self.resolve_type(to)?;
                let [value] = &args[..] else {
                    return Err("strange cast".to_string());
                };
                if let (Ty::Ptr(_), Val::Pointer(_)) = (&to, &value.val) {
                    return Ok(Ex::place(to, value.val.clone()));
                }
                return self.reinterpret(value, &to);
            }
            "sincos" => {
                let ty = args[0].ty.value();
                let a = self.value_as(&args[0], &ty)?;
                let Val::Var(target) = &args[1].val else {
                    return Err("strange sincos".to_string());
                };
                self.line(format!("{target} = cos({a});"));
                return Ok(Ex::new(ty, format!("sin({a})")));
            }
            "modf" | "frexp" => {
                let ty = args[0].ty.value();
                let a = self.value_as(&args[0], &ty)?;
                let a = self.once(&ty, a)?;
                let Val::Var(target) = &args[1].val else {
                    return Err(format!("strange {name}"));
                };
                if name == "modf" {
                    self.line(format!("{target} = trunc({a});"));
                    return Ok(Ex::new(ty, format!("({a} - trunc({a}))")));
                }
                let (_, count) = ty.num().ok_or("strange frexp")?;
                let ints = Scalar::I32.glsl(count);
                self.line(format!(
                    "{target} = {ints}(floor(log2(max(abs({a}), 1e-38)))) + 1;"
                ));
                let floats = Scalar::Float.glsl(count);
                return Ok(Ex::new(ty, format!("({a} * exp2(-{floats}({target})))")));
            }
            _ => (),
        }

        // Matrices
        if let Some(Ty::Mat(scalar, columns, rows)) = args.first().map(|arg| arg.ty.clone()) {
            let a = self.rvalue(&args[0])?;
            return Ok(match name {
                "transpose" => Ex::new(Ty::Mat(scalar, rows, columns), format!("transpose({a})")),
                "determinant" => Ex::new(Ty::Num(scalar, 1), format!("determinant({a})")),
                _ => return Err(format!("unknown function {name} with a matrix")),
            });
        }

        // Everything else has numbers with a common type.
        let mut common: Option<Ty> = None;
        // For these, the last argument is different.
        let relevant = match name {
            "select" => 2,
            "ldexp" => 1,
            "extract_bits" | "refract" | "rotate" => 1,
            "insert_bits" => 2,
            _ => args.len(),
        };
        for arg in args.iter().take(relevant) {
            common = Some(match common {
                Some(other) => common_type(&other, &arg.ty)?,
                None => arg.ty.value(),
            });
        }
        let mut common = common.ok_or_else(|| format!("unknown function {name}"))?;
        let (mut scalar, count) = common
            .num()
            .ok_or_else(|| format!("unknown function {name}"))?;
        let for_integers = matches!(
            name,
            "min" | "max" | "clamp" | "abs" | "select" | "any" | "all" | "popcount" | "clz" | "ctz"
                | "reverse_bits" | "extract_bits" | "insert_bits" | "mul_hi" | "mul24" | "mad24"
                | "mad_hi" | "absdiff" | "addsat" | "subsat" | "add_sat" | "sub_sat" | "rotate"
                | "min3" | "max3" | "median3" | "not" | "hadd" | "rhadd" | "unpack_unorm4x8_to_float"
                | "unpack_snorm4x8_to_float" | "unpack_unorm2x16_to_float" | "unpack_snorm2x16_to_float"
                | "unpack_unorm4x8_to_half" | "unpack_unorm4x8_srgb_to_float"
        );
        if !scalar.is_float() && !for_integers {
            scalar = Scalar::Float;
            common = Ty::Num(scalar, count);
        } else if scalar == Scalar::Bool && matches!(name, "min" | "max" | "clamp" | "abs") {
            scalar = Scalar::I32;
            common = Ty::Num(scalar, count);
        }
        let glsl = scalar.glsl(count);
        let mut texts = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            texts.push(if i < relevant {
                self.value_as(arg, &common)?
            } else {
                self.rvalue(arg)?
            });
        }
        let get = |i: usize| texts.get(i).cloned().ok_or(format!("{name} needs more arguments"));
        let a = get(0)?;
        let one = Ty::Num(scalar, 1);
        let bools = Ty::Num(Scalar::Bool, count);
        let all = texts.join(", ");
        let is_float = scalar.is_float();
        let (ty, text) = match name {
            "atan2" => (common, format!("atan({all})")),
            _ if SAME.contains(&name) && name != "ldexp" => {
                if name == "abs" && scalar.is_unsigned() {
                    (common, a)
                } else {
                    (common, format!("{name}({all})"))
                }
            }
            "ldexp" => {
                let exponent = self.value_as(&args[1], &Ty::Num(Scalar::Float, count))?;
                (common, format!("({a} * exp2({exponent}))"))
            }
            "dot" => (one, if count == 1 { format!("({a} * {})", get(1)?) } else { format!("dot({all})") }),
            "length" | "distance" => (one, format!("{name}({all})")),
            "length_squared" => {
                let a = self.once(&common, a)?;
                (one, format!("dot({a}, {a})"))
            }
            "distance_squared" => {
                let d = self.once(&common, format!("({a} - {})", get(1)?))?;
                (one, format!("dot({d}, {d})"))
            }
            "refract" => {
                let normal = self.value_as(&args[1], &common)?;
                let eta = self.value_as(&args[2], &one)?;
                (common, format!("refract({a}, {normal}, {eta})"))
            }
            "saturate" => (common, format!("clamp({a}, 0.0, 1.0)")),
            "rsqrt" => (common, format!("inversesqrt({a})")),
            "rint" => (common, format!("roundEven({a})")),
            "round" => {
                let a = self.once(&common, a)?;
                (common, format!("(sign({a}) * floor(abs({a}) + 0.5))"))
            }
            "powr" => (common, format!("pow({all})")),
            "exp10" => (common, format!("exp2({a} * 3.321928094887362)")),
            "log10" => (common, format!("(log2({a}) * 0.3010299956639812)")),
            "sinpi" => (common, format!("sin({a} * 3.141592653589793)")),
            "cospi" => (common, format!("cos({a} * 3.141592653589793)")),
            "tanpi" => (common, format!("tan({a} * 3.141592653589793)")),
            "fma" | "mad" => (common, format!("({a} * {} + {})", get(1)?, get(2)?)),
            "fmod" => {
                let (a, b) = (self.once(&common, a)?, self.once(&common, get(1)?)?);
                (common, format!("({a} - {b} * trunc({a} / {b}))"))
            }
            "fmin" => (common, format!("min({all})")),
            "fmax" => (common, format!("max({all})")),
            "fabs" => (common, format!("abs({a})")),
            "fdim" => (common, format!("max({a} - {}, 0.0)", get(1)?)),
            "copysign" => (
                common,
                format!("(abs({a}) * (1.0 - 2.0 * {glsl}(lessThan({glsl_v}({b}), {glsl_v}(0.0)))))",
                    b = get(1)?, glsl_v = if count == 1 { "vec2" } else { glsl })
                    .replace("float(lessThan(vec2(", "float(any(lessThan(vec2("),
            ),
            "min3" | "fmin3" => (common, format!("min(min({a}, {}), {})", get(1)?, get(2)?)),
            "max3" | "fmax3" => (common, format!("max(max({a}, {}), {})", get(1)?, get(2)?)),
            "median3" | "fmedian3" => {
                let (b, c) = (get(1)?, get(2)?);
                (common, format!("max(min({a}, {b}), min(max({a}, {b}), {c}))"))
            }
            "dfdx" => (common, format!("dFdx({a})")),
            "dfdy" => (common, format!("dFdy({a})")),
            "isnan" | "isinf" => (bools, format!("{name}({a})")),
            "isfinite" => {
                let (nan, inf) = (format!("isnan({a})"), format!("isinf({a})"));
                let text = if count == 1 {
                    format!("(!{nan} && !{inf})")
                } else {
                    each(bools_name(count), count, |c| format!("!{nan}{c} && !{inf}{c}"))
                };
                (bools, text)
            }
            "isnormal" => (bools, if count == 1 { format!("({a} != 0.0)") } else { format!("notEqual({a}, {glsl}(0.0))") }),
            "signbit" => (bools, if count == 1 { format!("({a} < 0.0)") } else { format!("lessThan({a}, {glsl}(0.0))") }),
            "any" | "all" => {
                let a = self.convert(&a, &common, &bools)?;
                (Ty::BOOL, if count == 1 { a } else { format!("{name}({a})") })
            }
            "not" => {
                let a = self.convert(&a, &common, &bools)?;
                (bools, if count == 1 { format!("(!{a})") } else { format!("not({a})") })
            }
            "select" => {
                let (_, condition_count) = args[2].ty.num().ok_or("strange select")?;
                let wanted = Ty::Num(Scalar::Bool, condition_count);
                let condition = if args[2].ty.num().unwrap().0 == Scalar::Bool {
                    self.value_as(&args[2], &wanted)?
                } else {
                    self.value_as(&args[2], &wanted)?
                };
                let b = get(1)?;
                if condition_count == 1 {
                    (common, format!("({condition} ? {b} : {a})"))
                } else {
                    return self.select(&common, &a, &b, &condition, count);
                }
            }
            "popcount" => (common.clone(), each(glsl, count, |c| format!("{}(ip_popcount(uint({a}{c})))", scalar.glsl(1)))),
            "clz" => {
                let extra = 32 - scalar.size() * 8;
                (common, each(glsl, count, |c| format!("{}(ip_clz(uint({a}{c})) - {extra}u)", scalar.glsl(1))))
            }
            "ctz" => (common, each(glsl, count, |c| format!("{}(ip_clz(ip_reverse(uint({a}{c}))))", scalar.glsl(1)))),
            "reverse_bits" => {
                let extra = 32 - scalar.size() * 8;
                (common, each(glsl, count, |c| format!("{}(ip_reverse(uint({a}{c})) >> {extra})", scalar.glsl(1))))
            }
            "extract_bits" => {
                let offset = self.value_as(&args[1], &Ty::UINT)?;
                let bits = self.value_as(&args[2], &Ty::UINT)?;
                let left = format!("({a} << int(32u - {bits} - {offset}))");
                (common, format!("({bits} == 0u ? {glsl}(0) : {left} >> int(32u - {bits}))"))
            }
            "insert_bits" => {
                let offset = self.value_as(&args[2], &Ty::UINT)?;
                let bits = self.value_as(&args[3], &Ty::UINT)?;
                let mask = format!("{glsl}((({bits} >= 32u ? 0u : 1u << {bits}) - 1u) << {offset})");
                (common, format!("(({a} & ~{mask}) | (({} << {offset}) & {mask}))", get(1)?))
            }
            "rotate" => {
                let bits = self.value_as(&args[1], &Ty::UINT)?;
                (common, format!("({a} << {bits} | {a} >> (32u - {bits}))"))
            }
            "mul_hi" => {
                let b = get(1)?;
                (common, each(glsl, count, |c| format!("{}(ip_mul_hi(uint({a}{c}), uint({b}{c})))", scalar.glsl(1))))
            }
            "mul24" => (common, format!("({a} * {})", get(1)?)),
            "mad24" => (common, format!("({a} * {} + {})", get(1)?, get(2)?)),
            "absdiff" => {
                let b = get(1)?;
                (common, format!("(max({a}, {b}) - min({a}, {b}))"))
            }
            "addsat" | "add_sat" if scalar.is_unsigned() => {
                let b = get(1)?;
                (common, format!("({a} + min({b}, ~{a}))"))
            }
            "subsat" | "sub_sat" if scalar.is_unsigned() => {
                let b = get(1)?;
                (common, format!("({a} - min({a}, {b}))"))
            }
            "pack_float_to_unorm4x8" | "pack_half_to_unorm4x8" => {
                let v = self.once(&Ty::Num(Scalar::U32, 4), format!("uvec4(roundEven(clamp({a}, 0.0, 1.0) * 255.0))"))?;
                (Ty::UINT, format!("({v}.x | {v}.y << 8 | {v}.z << 16 | {v}.w << 24)"))
            }
            "pack_float_to_unorm2x16" => {
                let v = self.once(&Ty::Num(Scalar::U32, 2), format!("uvec2(roundEven(clamp({a}, 0.0, 1.0) * 65535.0))"))?;
                (Ty::UINT, format!("({v}.x | {v}.y << 16)"))
            }
            "unpack_unorm4x8_to_float" | "unpack_unorm4x8_to_half" => (
                Ty::Num(Scalar::Float, 4),
                format!("(vec4(uvec4(uint({a}), uint({a}) >> 8, uint({a}) >> 16, uint({a}) >> 24) & 255u) / 255.0)"),
            ),
            "unpack_unorm2x16_to_float" => (
                Ty::Num(Scalar::Float, 2),
                format!("(vec2(uvec2(uint({a}), uint({a}) >> 16) & 65535u) / 65535.0)"),
            ),
            "unpack_snorm2x16_to_float" => (
                Ty::Num(Scalar::Float, 2),
                format!("max(vec2(ivec2(int({a}) << 16, int({a})) >> 16) / 32767.0, -1.0)"),
            ),
            "simd_sum" | "simd_min" | "simd_max" | "simd_broadcast_first" | "quad_broadcast"
                if is_float =>
            {
                (common, a)
            }
            _ => return Err(format!("unknown function {name}")),
        };
        Ok(Ex::new(ty, text))
    }

    /// See the bits of something as another type.
    fn reinterpret(&mut self, value: &Ex, to: &Ty) -> Res<Ex> {
        let from = value.ty.value();
        let to = to.value();
        if from == to {
            let text = self.rvalue(value)?;
            return Ok(Ex::new(to, text));
        }
        let (Some((from_scalar, from_count)), Some((to_scalar, to_count))) = (from.num(), to.num()) else {
            return Err("only numbers can be seen as another type".to_string());
        };
        let text = self.rvalue(value)?;
        if from_scalar.size() == 4 && to_scalar.size() == 4 && from_count == to_count {
            let text = match (from_scalar, to_scalar) {
                (Scalar::Float, Scalar::U32) => format!("floatBitsToUint({text})"),
                (Scalar::Float, _) => format!("floatBitsToInt({text})"),
                (Scalar::U32, Scalar::Float) => format!("uintBitsToFloat({text})"),
                (_, Scalar::Float) => format!("intBitsToFloat({text})"),
                _ => format!("{}({text})", to_scalar.glsl(to_count)),
            };
            return Ok(Ex::new(to, text));
        }
        let text = self.once(&from, text)?;
        let part = |i: u32, count: u32| {
            if count == 1 { text.clone() } else { format!("{text}.{}", letter(i)) }
        };
        // To 32-bit words
        let mut words = vec![String::new(); (from_scalar.size() * from_count).div_ceil(4) as usize];
        for i in 0..from_count {
            let part = part(i, from_count);
            let size = from_scalar.size();
            let bits = match from_scalar {
                Scalar::Float => format!("floatBitsToUint({part})"),
                Scalar::Half => format!("ip_to_half({part})"),
                _ if size == 4 => format!("uint({part})"),
                _ => format!("(uint({part}) & {}u)", (1u32 << (size * 8)) - 1),
            };
            let word = &mut words[(i * size / 4) as usize];
            let shift = i * size % 4 * 8;
            if !word.is_empty() {
                word.push_str(" | ");
            }
            word.push_str(&if shift == 0 { bits } else { format!("{bits} << {shift}") });
        }
        let mut parts = Vec::new();
        for i in 0..to_count {
            let size = to_scalar.size();
            let word = words.get((i * size / 4) as usize).ok_or("types of different sizes")?;
            let shift = i * size % 4 * 8;
            let word = format!("({word})");
            let word = if shift == 0 { word } else { format!("({word} >> {shift})") };
            let mask = if size == 4 { u32::MAX } else { (1u32 << (size * 8)) - 1 };
            let left = 32 - size * 8;
            parts.push(match to_scalar {
                Scalar::Float => format!("uintBitsToFloat({word})"),
                Scalar::Half => format!("ip_half({word} & 0xffffu)"),
                Scalar::U32 => word,
                Scalar::I32 => format!("int({word})"),
                _ if to_scalar.is_unsigned() => format!("({word} & {mask}u)"),
                _ => format!("(int({word} << {left}) >> {left})"),
            });
        }
        let text = if to_count == 1 {
            parts.pop().unwrap()
        } else {
            format!("{}({})", to_scalar.glsl(to_count), parts.join(", "))
        };
        Ok(Ex::new(to, text))
    }

    // === Atomics ===

    fn atomic(&mut self, name: &str, args: &[Ex]) -> Res<Ex> {
        if name == "atomic_thread_fence" {
            self.line("memoryBarrier();");
            return Ok(Ex::new(Ty::Void, ""));
        }
        let Some(Ex {
            ty: Ty::Ptr(inner),
            val: Val::Pointer(place),
            ..
        }) = args.first()
        else {
            return Err("strange atomic".to_string());
        };
        let Ty::Atomic(scalar) = **inner else {
            return Err("strange atomic".to_string());
        };
        if self.stage != Stage::Compute {
            return Err("vertex and fragment shaders can't write to buffers yet".to_string());
        }
        // Buffers consist of unsigned numbers, variables have their own type.
        let (target, in_buffer) = match &**place {
            Val::Memory(base, offset) => {
                if let Base::Buffer(index) = base {
                    self.result.written_buffers.insert(*index);
                }
                (self.word(*base, offset), true)
            }
            Val::Var(name) => (name.clone(), false),
            _ => return Err("strange atomic".to_string()),
        };
        let ty = Ty::Num(scalar, 1);
        let value = match args.get(1) {
            Some(value) if !name.contains("compare_exchange") => self.value_as(value, &ty)?,
            _ => String::new(),
        };
        let to_word = |text: String| match scalar {
            _ if !in_buffer => text,
            Scalar::Float => format!("floatBitsToUint({text})"),
            Scalar::I32 => format!("uint({text})"),
            _ => text,
        };
        let from_word = |text: String| match scalar {
            _ if !in_buffer => text,
            Scalar::Float => format!("uintBitsToFloat({text})"),
            Scalar::I32 => format!("int({text})"),
            _ => text,
        };
        let word_type = if in_buffer { "uint" } else { scalar.glsl(1) };
        let operation = match name.trim_end_matches("_explicit") {
            "atomic_store" => {
                self.line(format!("{target} = {};", to_word(value)));
                return Ok(Ex::new(Ty::Void, ""));
            }
            "atomic_load" => return Ok(Ex::new(ty, from_word(target))),
            "atomic_exchange" => "Exchange",
            "atomic_fetch_add" => "Add",
            "atomic_fetch_sub" => "Sub",
            "atomic_fetch_and" => "And",
            "atomic_fetch_or" => "Or",
            "atomic_fetch_xor" => "Xor",
            "atomic_fetch_min" => "Min",
            "atomic_fetch_max" => "Max",
            "atomic_compare_exchange_weak" | "atomic_compare_exchange_strong" => {
                let Some(Val::Pointer(expected)) = args.get(1).map(|arg| arg.val.clone()) else {
                    return Err("strange atomic".to_string());
                };
                let Val::Var(expected) = *expected else {
                    return Err("strange atomic".to_string());
                };
                let desired = self.value_as(&args[2], &ty)?;
                let old = self.temporary();
                let equal = self.temporary();
                self.line(format!(
                    "{word_type} {old} = atomicCompSwap({target}, {}, {});",
                    to_word(expected.clone()),
                    to_word(desired)
                ));
                self.line(format!("bool {equal} = {old} == {};", to_word(expected.clone())));
                self.line(format!("{expected} = {};", from_word(old)));
                return Ok(Ex::new(Ty::BOOL, equal));
            }
            _ => return Err(format!("unknown function {name}")),
        };
        let old = self.temporary();
        if scalar == Scalar::Float || (scalar == Scalar::I32 && in_buffer && matches!(operation, "Min" | "Max")) {
            // There's no version for this, so try until nobody interferes.
            let new = match operation {
                "Add" => format!("{} + {value}", from_word(old.clone())),
                "Sub" => format!("{} - {value}", from_word(old.clone())),
                "Min" => format!("min({}, {value})", from_word(old.clone())),
                "Max" => format!("max({}, {value})", from_word(old.clone())),
                _ => value,
            };
            let last = self.temporary();
            self.line(format!("{word_type} {old} = {target}, {last};"));
            self.line(format!(
                "do {{ {last} = {old}; {old} = atomicCompSwap({target}, {last}, {}); }} while ({old} != {last});",
                to_word(new)
            ));
        } else {
            let (function, value) = match operation {
                "Sub" => ("Add", format!("-({value})")),
                other => (other, value),
            };
            self.line(format!("{word_type} {old} = atomic{function}({target}, {});", to_word(value)));
        }
        Ok(Ex::new(ty, from_word(old)))
    }

    // === Textures and samplers ===

    /// Encode a sampler that's defined in the shader like compiled shaders do.
    pub(super) fn constant_sampler(&mut self, value: Option<&Expr>) -> Res<SamplerRef> {
        let items: &[Expr] = match value {
            Some(Expr::Construct(_, items) | Expr::List(items)) => items,
            _ => &[],
        };
        let mut address = [1u64; 3];
        let (mut mag, mut min, mut mip, mut compare, mut anisotropy) = (0u64, 0u64, 0u64, 0u64, 1u64);
        let (mut min_lod, mut max_lod) = (0.0f32, 65504.0f32);
        let mut border = 0u64;
        let mut pixels = 0u64;
        for item in items {
            match item {
                Expr::Name(name) => {
                    let Some((kind, value)) = name.split_once("::") else {
                        continue;
                    };
                    let mode = match value {
                        "clamp_to_zero" => 0,
                        "repeat" => 2,
                        "mirrored_repeat" => 3,
                        "clamp_to_border" => 4,
                        _ => 1,
                    };
                    match kind {
                        "address" => address = [mode; 3],
                        "s_address" => address[0] = mode,
                        "t_address" => address[1] = mode,
                        "r_address" => address[2] = mode,
                        "filter" => {
                            mag = (value == "linear") as u64;
                            min = mag;
                        }
                        "mag_filter" => mag = (value == "linear") as u64,
                        "min_filter" => min = (value == "linear") as u64,
                        "mip_filter" => {
                            mip = match value {
                                "nearest" => 1,
                                "linear" => 2,
                                _ => 0,
                            }
                        }
                        "compare_func" => {
                            compare = match value {
                                "less" => 1,
                                "less_equal" => 2,
                                "greater" => 3,
                                "greater_equal" => 4,
                                "equal" => 5,
                                "not_equal" => 6,
                                "always" => 7,
                                _ => 8,
                            }
                        }
                        "border_color" => {
                            border = match value {
                                "opaque_black" => 1,
                                "opaque_white" => 2,
                                _ => 0,
                            }
                        }
                        "coord" => pixels = (value == "pixel") as u64,
                        _ => (),
                    }
                }
                Expr::Call(name, _, arguments) => {
                    let mut numbers = Vec::new();
                    for argument in arguments {
                        numbers.push(match argument {
                            Expr::Float(value, _) => *value as f32,
                            other => self.constant(other)? as f32,
                        });
                    }
                    match (&name[..], &numbers[..]) {
                        ("max_anisotropy", [value]) => anisotropy = *value as u64,
                        ("lod_clamp", [min, max]) => (min_lod, max_lod) = (*min, *max),
                        _ => (),
                    }
                }
                _ => (),
            }
        }
        let bits = address[0]
            | address[1] << 3
            | address[2] << 6
            | mag << 9
            | min << 11
            | mip << 13
            | compare << 16
            | (anisotropy.clamp(1, 16) - 1) << 20
            | u64::from(half_bits(min_lod)) << 24
            | u64::from(half_bits(max_lod)) << 40
            | border << 56
            | pixels << 63;
        Ok(SamplerRef::Constant(bits))
    }

    pub(super) fn texture_call(
        &mut self,
        texture: &Ex,
        ty: TextureTy,
        name: &str,
        arguments: &[Expr],
    ) -> Res<Ex> {
        let Val::Texture(index) = texture.val else {
            return Err("texture from an unknown place".to_string());
        };
        let mut sampler = SamplerRef::None;
        let mut level = None;
        let mut bias = None;
        let mut gradient = None;
        let mut component = 0;
        let mut args: Vec<Ex> = Vec::new();
        for argument in arguments {
            match argument {
                Expr::Call(name, _, items)
                    if matches!(
                        &name[..],
                        "level" | "bias" | "gradient2d" | "gradient3d" | "gradientcube" | "min_lod_clamp"
                    ) =>
                {
                    let mut values = Vec::new();
                    for item in items {
                        let value = self.expr(item)?;
                        let count = value.ty.num().map_or(1, |(_, count)| count);
                        values.push(self.value_as(&value, &Ty::Num(Scalar::Float, count))?);
                    }
                    match &name[..] {
                        "level" => level = values.pop(),
                        "bias" => bias = values.pop(),
                        "min_lod_clamp" => (),
                        _ => gradient = Some(values.join(", ")),
                    }
                }
                Expr::Name(name) if name.starts_with("component::") => {
                    component = "xyzw".find(&name[11..]).unwrap_or(0);
                }
                _ => {
                    let value = self.expr(argument)?;
                    match value.val {
                        Val::Sampler(found) => sampler = found,
                        _ => args.push(value),
                    }
                }
            }
        }
        let mut args = args.into_iter();
        let dimension = ty.dimension;
        let is_array = matches!(dimension, Dimension::D2Array | Dimension::CubeArray);
        let count = dimension.coordinates() as u32;
        let compare = name.ends_with("_compare");
        let result = Ty::Num(ty.scalar, if ty.is_depth { 1 } else { 4 });
        let wide = ty.scalar.glsl(4);

        if name == "write" {
            let color = args.next().ok_or("write without a color")?;
            let value_count = color.ty.num().map_or(1, |(_, count)| count);
            let color = self.value_as(&color, &Ty::Num(ty.scalar, value_count))?;
            let color = if value_count == 4 {
                color
            } else {
                format!("{wide}({color}{})", ", 0".repeat(4 - value_count as usize))
            };
            let position = args.next().ok_or("write without coordinates")?;
            let position = self.value_as(&position, &Ty::Num(Scalar::I32, count))?;
            let position = match dimension {
                Dimension::D1 => format!("ivec2({position}, 0)"),
                Dimension::D2Array => {
                    let layer = args.next().ok_or("write without an array index")?;
                    format!("ivec3({position}, {})", self.value_as(&layer, &Ty::INT)?)
                }
                _ => position,
            };
            let image = TextureUse {
                texture: index,
                sampler: SamplerRef::None,
                dimension,
                compare: false,
                kind: ty.kind(),
            };
            let images = &mut self.result.images;
            let slot = images.iter().position(|other| *other == image).unwrap_or_else(|| {
                images.push(image);
                images.len() - 1
            });
            let prefix = self.prefix;
            self.line(format!("imageStore({prefix}img_{slot}, {position}, {color});"));
            return Ok(Ex::new(Ty::Void, ""));
        }

        let use_ = TextureUse {
            texture: index,
            sampler,
            dimension,
            compare,
            kind: ty.kind(),
        };
        let textures = &mut self.result.textures;
        let slot = textures.iter().position(|other| *other == use_).unwrap_or_else(|| {
            textures.push(use_);
            textures.len() - 1
        });
        let uniform = format!("{}tex_{slot}", self.prefix);
        let finish = |color: String| {
            let text = if ty.is_depth && !compare { format!("{color}.x") } else { color };
            Ex::new(result.clone(), text)
        };

        match name {
            "sample" | "sample_compare" => {
                let position = args.next().ok_or("no coordinates")?;
                let position_ty = Ty::Num(Scalar::Float, count);
                let mut position = self.value_as(&position, &position_ty)?;
                if matches!(sampler, SamplerRef::Constant(bits) if bits >> 63 != 0) {
                    let size = Scalar::Float.glsl(count);
                    let part = &"xyz"[..count as usize];
                    position = format!("({position} / {size}(textureSize({uniform}, 0).{part}))");
                }
                let layer = if is_array {
                    let layer = args.next().ok_or("no array index")?;
                    Some(self.value_as(&layer, &Ty::INT)?)
                } else {
                    None
                };
                let mut coordinates = match (dimension, layer) {
                    (Dimension::D1, _) => format!("vec2({position}, 0.5)"),
                    (Dimension::D2Array, Some(layer)) => format!("vec3({position}, {layer})"),
                    (Dimension::CubeArray, Some(layer)) => format!("vec4({position}, {layer})"),
                    _ => position,
                };
                if compare {
                    let reference = args.next().ok_or("nothing to compare with")?;
                    let reference = self.value_as(&reference, &Ty::FLOAT)?;
                    let total = count + is_array as u32 + 1;
                    if total > 4 {
                        return Err("comparing cube map arrays isn't supported".to_string());
                    }
                    coordinates = format!("vec{total}({coordinates}, {reference})");
                }
                let offset = match args.next() {
                    Some(offset) if !matches!(dimension, Dimension::Cube | Dimension::CubeArray) => {
                        Some(self.value_as(&offset, &Ty::Num(Scalar::I32, count))?)
                    }
                    _ => None,
                };
                let suffix = if offset.is_some() { "Offset" } else { "" };
                let offset = offset.map_or(String::new(), |offset| format!(", {offset}"));
                // Without neighbors, there's no way to find out the level.
                if self.stage != Stage::Fragment && gradient.is_none() {
                    level = level.or(Some("0.0".to_string()));
                }
                // OpenGL doesn't have this for all types.
                if compare && dimension != Dimension::D2 {
                    level = None;
                }
                let color = if let Some(gradient) = gradient {
                    format!("textureGrad{suffix}({uniform}, {coordinates}, {gradient}{offset})")
                } else if let Some(level) = level {
                    format!("textureLod{suffix}({uniform}, {coordinates}, {level}{offset})")
                } else {
                    let bias = bias.filter(|_| !compare).map_or(String::new(), |bias| format!(", {bias}"));
                    format!("texture{suffix}({uniform}, {coordinates}{offset}{bias})")
                };
                Ok(finish(color))
            }
            "read" => {
                let position = args.next().ok_or("no coordinates")?;
                let position = self.value_as(&position, &Ty::Num(Scalar::I32, count.min(3)))?;
                let layer = if is_array {
                    let layer = args.next().ok_or("no array index")?;
                    self.value_as(&layer, &Ty::INT)?
                } else {
                    String::new()
                };
                let coordinates = match dimension {
                    Dimension::D1 => format!("ivec2({position}, 0)"),
                    Dimension::D2Array => format!("ivec3({position}, {layer})"),
                    Dimension::Cube | Dimension::CubeArray => {
                        return Err("reading cube maps isn't supported".to_string());
                    }
                    _ => position,
                };
                if dimension == Dimension::Buffer {
                    return Ok(finish(format!("texelFetch({uniform}, {coordinates})")));
                }
                let level = match args.next() {
                    Some(level) => self.value_as(&level, &Ty::INT)?,
                    None => "0".to_string(),
                };
                Ok(finish(format!("texelFetch({uniform}, {coordinates}, {level})")))
            }
            "gather" | "gather_compare" => {
                if dimension != Dimension::D2 {
                    return Err("gather only works with 2D textures".to_string());
                }
                let position = args.next().ok_or("no coordinates")?;
                let position = self.value_as(&position, &Ty::Num(Scalar::Float, 2))?;
                let result = Ty::Num(ty.scalar, 4);
                if compare {
                    let reference = args.next().ok_or("nothing to compare with")?;
                    let reference = self.value_as(&reference, &Ty::FLOAT)?;
                    return Ok(Ex::new(
                        result,
                        format!("ip_gather_compare({uniform}, {position}, {reference})"),
                    ));
                }
                let position = match args.next() {
                    Some(offset) => {
                        let offset = self.value_as(&offset, &Ty::Num(Scalar::Float, 2))?;
                        format!("{position} + {offset} / vec2(textureSize({uniform}, 0))")
                    }
                    None => position,
                };
                Ok(Ex::new(
                    result,
                    format!("ip_gather_part({uniform}, {position}, {component})"),
                ))
            }
            "get_width" | "get_height" | "get_depth" | "get_array_size" => {
                let part = match name {
                    "get_width" => "x",
                    "get_height" => "y",
                    _ => "z",
                };
                let size = if matches!(dimension, Dimension::Buffer | Dimension::D2Multisample) {
                    format!("textureSize({uniform})")
                } else {
                    let level = match args.next() {
                        Some(level) => self.value_as(&level, &Ty::INT)?,
                        None => "0".to_string(),
                    };
                    format!("textureSize({uniform}, {level})")
                };
                let part = if dimension == Dimension::Buffer { String::new() } else { format!(".{part}") };
                Ok(Ex::new(Ty::UINT, format!("uint({size}{part})")))
            }
            "get_num_mip_levels" => Ok(Ex::new(
                Ty::UINT,
                format!("uint(ip_levels(textureSize({uniform}, 0).xy))"),
            )),
            "get_num_samples" => Ok(Ex::new(Ty::UINT, "4u")),
            "fence" => Ok(Ex::new(Ty::Void, "")),
            "calculate_clamped_lod" | "calculate_unclamped_lod" => {
                let position = args.next().ok_or("no coordinates")?;
                let position = self.value_as(&position, &Ty::Num(Scalar::Float, count))?;
                let floats = Scalar::Float.glsl(count);
                let part = &"xyz"[..count as usize];
                let scaled = format!("({position} * {floats}(textureSize({uniform}, 0).{part}))");
                Ok(Ex::new(
                    Ty::FLOAT,
                    format!("max(log2(max(length(dFdx({scaled})), length(dFdy({scaled})))), 0.0)"),
                ))
            }
            _ => Err(format!("unknown texture function {name}")),
        }
    }
}

fn bools_name(count: u32) -> &'static str {
    Scalar::Bool.glsl(count)
}

fn half_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let exponent = (bits >> 23 & 0xff) as i32 - 112;
    if exponent <= 0 {
        return sign;
    }
    if exponent >= 31 {
        return sign | 0x7bff;
    }
    sign | (exponent as u16) << 10 | (bits >> 13 & 0x3ff) as u16
}
