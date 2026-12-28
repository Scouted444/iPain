; Shaders of the Cubes demo, written directly in the language that Apple's compiler
; turns Metal shaders into. That way, they can be built without a Mac.
target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64-apple-ios14.0.0"
%Uniforms = type { [4 x <4 x float>], [4 x <4 x float>], <3 x float>, float, i32 }
%Packed = type <{ [3 x float], [3 x float] }>
%Out = type { <4 x float>, <3 x float>, <2 x float>, i32 }
@palette = internal unnamed_addr addrspace(2) constant [3 x <4 x half>] [<4 x half> <half 0xH3C00, half 0xH3400, half 0xH3000, half 0xH3C00>, <4 x half> <half 0xH3000, half 0xH3A00, half 0xH3400, half 0xH3C00>, <4 x half> <half 0xH3200, half 0xH3800, half 0xH3C00, half 0xH3C00>], align 8
@uvs = internal unnamed_addr addrspace(2) constant [4 x i8] c"\00\01\02\03", align 1
@smp = internal addrspace(2) constant i64 34901797600496274, align 8

define internal fastcc <4 x float> @mul(ptr addrspace(2) %m, <4 x float> %v) {
entry:
  br label %loop
loop:
  %i = phi i32 [ 0, %entry ], [ %n, %loop ]
  %sum = phi <4 x float> [ zeroinitializer, %entry ], [ %next, %loop ]
  %idx = sext i32 %i to i64
  %p = getelementptr inbounds [4 x <4 x float>], ptr addrspace(2) %m, i64 0, i64 %idx
  %col = load <4 x float>, ptr addrspace(2) %p, align 16
  %c = extractelement <4 x float> %v, i32 %i
  %s0 = insertelement <4 x float> undef, float %c, i64 0
  %s = shufflevector <4 x float> %s0, <4 x float> undef, <4 x i32> zeroinitializer
  %prod = fmul fast <4 x float> %col, %s
  %next = fadd fast <4 x float> %sum, %prod
  %n = add nuw nsw i32 %i, 1
  %done = icmp eq i32 %n, 4
  br i1 %done, label %exit, label %loop
exit:
  ret <4 x float> %next
}

define %Out @cube_vertex(i32 %vid, i32 %iid, ptr addrspace(1) %verts, ptr addrspace(2) %u) {
  %tmp = alloca [2 x <3 x float>], align 16
  %v64 = zext i32 %vid to i64
  %pp = getelementptr inbounds %Packed, ptr addrspace(1) %verts, i64 %v64, i32 0, i64 0
  %np = getelementptr inbounds %Packed, ptr addrspace(1) %verts, i64 %v64, i32 1, i64 0
  %p3 = load <3 x float>, ptr addrspace(1) %pp, align 4
  %n3 = load <3 x float>, ptr addrspace(1) %np, align 4
  store <3 x float> %p3, ptr %tmp, align 16
  %t1 = getelementptr inbounds [2 x <3 x float>], ptr %tmp, i64 0, i64 1
  store <3 x float> %n3, ptr %t1, align 16
  %p4 = shufflevector <3 x float> %p3, <3 x float> <float 1.0, float undef, float undef>, <4 x i32> <i32 0, i32 1, i32 2, i32 3>
  %n4 = shufflevector <3 x float> %n3, <3 x float> <float 0.0, float undef, float undef>, <4 x i32> <i32 0, i32 1, i32 2, i32 3>
  %fi = tail call fast float @air.convert.f.f32.u.i32(i32 %iid)
  %off1 = fmul fast float %fi, 2.5
  %off = fadd fast float %off1, -2.5
  %rot = getelementptr inbounds %Uniforms, ptr addrspace(2) %u, i64 0, i32 1
  %w = call fastcc <4 x float> @mul(ptr addrspace(2) %rot, <4 x float> %p4)
  %wy = extractelement <4 x float> %w, i64 1
  %wy2 = fadd fast float %wy, %off
  %w2 = insertelement <4 x float> %w, float %wy2, i64 1
  %pos = call fastcc <4 x float> @mul(ptr addrspace(2) %u, <4 x float> %w2)
  %n = call fastcc <4 x float> @mul(ptr addrspace(2) %rot, <4 x float> %n4)
  %nn = shufflevector <4 x float> %n, <4 x float> undef, <3 x i32> <i32 0, i32 1, i32 2>
  %axis = tail call i32 @air.convert.s.i32.f.f32(float 1.0)
  %ay = getelementptr inbounds [2 x <3 x float>], ptr %tmp, i64 0, i64 0, i64 1
  %py = load float, ptr %ay, align 4
  %px = extractelement <3 x float> %p3, i64 0
  %pz = extractelement <3 x float> %p3, i64 2
  %nx = extractelement <3 x float> %n3, i64 0
  %isx = fcmp fast une float %nx, 0.0
  %uu = select i1 %isx, float %pz, float %px
  %ny = extractelement <3 x float> %n3, i64 1
  %isy = fcmp fast une float %ny, 0.0
  %vv = select i1 %isy, float %pz, float %py
  %uv0 = insertelement <2 x float> undef, float %uu, i64 0
  %uv1 = insertelement <2 x float> %uv0, float %vv, i64 1
  %uv2 = fmul fast <2 x float> %uv1, <float 0.5, float 0.5>
  %uv = fadd fast <2 x float> %uv2, <float 0.5, float 0.5>
  %o0 = insertvalue %Out undef, <4 x float> %pos, 0
  %o1 = insertvalue %Out %o0, <3 x float> %nn, 1
  %o2 = insertvalue %Out %o1, <2 x float> %uv, 2
  %o3 = insertvalue %Out %o2, i32 %iid, 3
  ret %Out %o3
}

define <4 x half> @cube_fragment(<4 x float> %pos, <3 x float> %n, <2 x float> %uv, i32 %id, ptr addrspace(1) %tex, ptr addrspace(2) %u) {
  %len = tail call fast <3 x float> @air.fast_normalize.v3f32(<3 x float> %n)
  %lp = getelementptr inbounds %Uniforms, ptr addrspace(2) %u, i64 0, i32 2
  %l = load <3 x float>, ptr addrspace(2) %lp, align 16
  %d = tail call fast float @air.dot.v3f32(<3 x float> %len, <3 x float> %l)
  %ds = tail call fast float @air.fast_saturate.f32(float %d)
  %ap = getelementptr inbounds %Uniforms, ptr addrspace(2) %u, i64 0, i32 3
  %a = load float, ptr addrspace(2) %ap, align 4
  %light = fadd fast float %ds, %a
  %id64 = zext i32 %id to i64
  %bp = getelementptr inbounds [4 x i8], ptr addrspace(2) @uvs, i64 0, i64 %id64
  %b = load i8, ptr addrspace(2) %bp, align 1
  %b64 = zext i8 %b to i64
  %cp = getelementptr inbounds [3 x <4 x half>], ptr addrspace(2) @palette, i64 0, i64 %b64
  %c = load <4 x half>, ptr addrspace(2) %cp, align 8
  %s = tail call { <4 x half>, i8 } @air.sample_texture_2d.v4f16(ptr addrspace(1) %tex, ptr addrspace(2) @smp, <2 x float> %uv, i1 true, <2 x i32> zeroinitializer, i1 false, float 0.0, float 0.0, i32 0)
  %t = extractvalue { <4 x half>, i8 } %s, 0
  %hl = fptrunc float %light to half
  %h0 = insertelement <4 x half> <half undef, half undef, half undef, half 0xH3C00>, half %hl, i64 0
  %h1 = insertelement <4 x half> %h0, half %hl, i64 1
  %h2 = insertelement <4 x half> %h1, half %hl, i64 2
  %r1 = fmul fast <4 x half> %c, %h2
  %r2 = fmul fast <4 x half> %r1, %t
  %ux = extractelement <2 x float> %uv, i64 0
  %uy = extractelement <2 x float> %uv, i64 1
  %e1 = fcmp fast olt float %ux, 6.250000e-02
  %e2 = fcmp fast olt float %uy, 6.250000e-02
  %e = or i1 %e1, %e2
  br i1 %e, label %edge, label %inner
edge:
  switch i32 %id, label %white [ i32 0, label %black
    i32 1, label %white ]
black:
  br label %white
white:
  %k = phi half [ 0xH3C00, %edge ], [ 0xH3C00, %edge ], [ 0xH0000, %black ]
  %ec = insertelement <4 x half> <half 0xH3C00, half 0xH3C00, half undef, half 0xH3C00>, half %k, i64 2
  br label %inner
inner:
  %res = phi <4 x half> [ %r2, %0 ], [ %ec, %white ]
  ret <4 x half> %res
}
declare float @air.convert.f.f32.u.i32(i32)
declare i32 @air.convert.s.i32.f.f32(float)
declare <3 x float> @air.fast_normalize.v3f32(<3 x float>)
declare float @air.dot.v3f32(<3 x float>, <3 x float>)
declare float @air.fast_saturate.f32(float)
declare { <4 x half>, i8 } @air.sample_texture_2d.v4f16(ptr addrspace(1), ptr addrspace(2), <2 x float>, i1, <2 x i32>, i1, float, float, i32)

!air.vertex = !{!0}
!air.fragment = !{!20}
!air.sampler_states = !{!40}
!0 = !{ptr @cube_vertex, !1, !6}
!1 = !{!2, !3, !4, !5}
!2 = !{!"air.position", !"air.arg_type_name", !"float4", !"air.arg_name", !"position"}
!3 = !{!"air.vertex_output", !"generated(6normalDv3_f)", !"air.arg_type_name", !"float3", !"air.arg_name", !"normal"}
!4 = !{!"air.vertex_output", !"generated(2uvDv2_f)", !"air.arg_type_name", !"float2", !"air.arg_name", !"uv"}
!5 = !{!"air.vertex_output", !"user(id)", !"air.arg_type_name", !"uint", !"air.arg_name", !"id"}
!6 = !{!7, !8, !9, !10}
!7 = !{i32 0, !"air.vertex_id", !"air.arg_type_name", !"uint", !"air.arg_name", !"vid"}
!8 = !{i32 1, !"air.instance_id", !"air.arg_type_name", !"uint", !"air.arg_name", !"iid"}
!9 = !{i32 2, !"air.buffer", !"air.location_index", i32 0, i32 1, !"air.read", !"air.address_space", i32 1, !"air.arg_type_size", i32 24, !"air.arg_type_align_size", i32 4, !"air.arg_type_name", !"Packed", !"air.arg_name", !"verts"}
!10 = !{i32 3, !"air.buffer", !"air.buffer_size", i32 160, !"air.location_index", i32 1, i32 1, !"air.read", !"air.address_space", i32 2, !"air.arg_type_size", i32 160, !"air.arg_type_align_size", i32 16, !"air.arg_type_name", !"Uniforms", !"air.arg_name", !"u"}
!20 = !{ptr @cube_fragment, !21, !23}
!21 = !{!22}
!22 = !{!"air.render_target", i32 0, i32 0, !"air.arg_type_name", !"half4"}
!23 = !{!24, !25, !26, !27, !28, !29}
!24 = !{i32 0, !"air.position", !"air.center", !"air.no_perspective", !"air.arg_type_name", !"float4", !"air.arg_name", !"position"}
!25 = !{i32 1, !"air.fragment_input", !"generated(6normalDv3_f)", !"air.center", !"air.perspective", !"air.arg_type_name", !"float3", !"air.arg_name", !"normal"}
!26 = !{i32 2, !"air.fragment_input", !"generated(2uvDv2_f)", !"air.center", !"air.perspective", !"air.arg_type_name", !"float2", !"air.arg_name", !"uv"}
!27 = !{i32 3, !"air.fragment_input", !"user(id)", !"air.flat", !"air.arg_type_name", !"uint", !"air.arg_name", !"id"}
!28 = !{i32 4, !"air.texture", !"air.location_index", i32 0, i32 1, !"air.sample", !"air.arg_type_name", !"texture2d<half, sample>", !"air.arg_name", !"tex"}
!29 = !{i32 5, !"air.buffer", !"air.buffer_size", i32 160, !"air.location_index", i32 1, i32 1, !"air.read", !"air.address_space", i32 2, !"air.arg_type_size", i32 160, !"air.arg_type_align_size", i32 16, !"air.arg_type_name", !"Uniforms", !"air.arg_name", !"u"}
!40 = !{!"air.sampler_state", ptr addrspace(2) @smp}
