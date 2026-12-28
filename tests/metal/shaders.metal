#include <metal_stdlib>
using namespace metal;
constant bool fancy [[function_constant(0)]];
constant int steps [[function_constant(1)]];
struct Particle { packed_float2 pos; packed_float2 vel; half4 color; };
struct Params { float dt; uint count; float2 size; };
kernel void move(device Particle *p [[buffer(0)]], constant Params &u [[buffer(1)]], uint i [[thread_position_in_grid]]) {
    float2 x = float2(p[i].pos) + float2(p[i].vel) * u.dt;
    if (abs(x.x) > 1) { p[i].vel.x = -p[i].vel.x; } if (abs(x.y) > 1) { p[i].vel.y = -p[i].vel.y; }
    p[i].pos = clamp(x, -1.0f, 1.0f); p[i].color.a = half(i % 2 ? 1.0 : 0.5);
}
kernel void paint(texture2d<float, access::write> out [[texture(0)]], texture2d<float, access::read> in [[texture(1)]], uint2 g [[thread_position_in_grid]], uint2 t [[thread_position_in_threadgroup]], uint2 s [[threads_per_grid]]) {
    float4 c = in.read(g % uint2(in.get_width(), in.get_height()));
    out.write(float4(float2(g) / float2(s), t.x / 8.0, 1) * c, g);
}
kernel void sum(device const uint *in [[buffer(0)]], device atomic_uint *out [[buffer(1)]], threadgroup uint *tmp [[threadgroup(0)]], uint i [[thread_position_in_grid]], uint l [[thread_index_in_threadgroup]]) {
    tmp[l] = in[i] * 2; threadgroup_barrier(mem_flags::mem_threadgroup); atomic_fetch_add_explicit(out, tmp[l], memory_order_relaxed);
}
struct V { float4 pos [[position]]; half4 color; float2 uv [[user(TEXCOORD0)]]; float size [[point_size]]; uint layer [[flat]]; };
vertex V dots_vertex(uint i [[vertex_id]], constant Particle *p [[buffer(0)]]) { V o; o.pos = float4(float2(p[i].pos), 0, 1); o.color = p[i].color; o.size = 12; o.uv = 0; o.layer = i; return o; }
fragment half4 dots_fragment(V v [[stage_in]], float2 c [[point_coord]]) { if (length(c - 0.5) > 0.5) discard_fragment(); return v.color; }
struct In { float3 pos [[attribute(0)]]; float2 uv [[attribute(4)]]; };
struct Globals { float4x4 m; float4 tint[3]; };
vertex V full_vertex(In in [[stage_in]], constant Globals &g [[buffer(2)]]) { V o; o.pos = g.m * float4(in.pos, 1); o.uv = in.uv; o.color = half4(g.tint[1]); o.size = 1; o.layer = 2; return o; }
struct Out { half4 a [[color(0)]]; half4 b [[color(1)]]; };
fragment Out full_fragment(V v [[stage_in]], texture2d<half> t [[texture(0)]], depth2d<float> d [[texture(1)]], sampler s [[sampler(0)]], constant Globals &g [[buffer(0)]]) {
    constexpr sampler shadow(compare_func::less_equal, filter::linear);
    half4 c = t.sample(s, v.uv); float k = 0; for (int i = 0; i < steps; i++) { k += d.sample_compare(shadow, v.uv + i * 0.01f, 0.5f + i * 0.1f); if (k > 3) break; }
    if (fancy) c.rgb = pow(c.rgb, 2.2h) + half3(normalize(float3(v.uv, 1))) * half(k); else c = fmod(c * 3, 1);
    c *= half4(g.tint[v.layer]); Out o; o.a = c; o.b = half4(half3(dfdx(v.uv.x)), 1); return o;
}
