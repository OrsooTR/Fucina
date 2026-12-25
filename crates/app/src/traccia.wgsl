// Disegno sopra la scena finita: facce scelte, spigoli e punti di un modello, nascosti da ciò che il modello copre.
struct U { vp: mat4x4f, m: mat4x4f, eye: vec4f, k: vec4f }  // k: larghezza, altezza, opacità, quanto avvicinare all'occhio
@group(0) @binding(0) var<uniform> u: U;
struct O { @builtin(position) p: vec4f, @location(0) c: vec4f, @location(1) d: vec2f, @location(2) @interpolate(flat) h: f32 }
fn vicino(p: vec3f, q: f32) -> vec4f { let w = (u.m * vec4f(p, 1.0)).xyz; return u.vp * vec4f(mix(w, u.eye.xyz, u.k.w * q), 1.0); }
@vertex fn vs_dep(@location(0) p: vec3f) -> @builtin(position) vec4f { return u.vp * (u.m * vec4f(p, 1.0)); }
@vertex fn vs_tri(@location(0) p: vec3f, @location(1) c: vec4f) -> O { var o: O; o.p = vicino(p, 0.6); o.c = c; o.d = vec2f(0.0); o.h = 1e3; return o; }
@vertex fn vs_lin(@builtin(vertex_index) i: u32, @location(0) a0: vec4f, @location(1) b0: vec4f, @location(2) c: vec4f, @location(3) c1: vec4f) -> O {
  var o: O; var a = vicino(a0.xyz, 1.0); var b = vicino(b0.xyz, 1.0); let n = 0.02;
  if (a.w < n && b.w < n) { o.p = vec4f(2.0, 2.0, 2.0, 1.0); return o; }
  if (a.w < n) { a = mix(a, b, (n - a.w) / (b.w - a.w)); } if (b.w < n) { b = mix(b, a, (n - b.w) / (a.w - b.w)); }
  let r = u.k.xy * 0.5; let sa = a.xy / a.w * r; let sb = b.xy / b.w * r; var d = sb - sa; let l = length(d); d = select(vec2f(1.0, 0.0), d / max(l, 1e-6), l > 1e-4);
  let t = f32((0x32u >> i) & 1u); let s = f32((0x2cu >> i) & 1u) * 2.0 - 1.0; let hw = a0.w * 0.5; let q = select(a, b, t > 0.5); let off = vec2f(-d.y, d.x) * s * (hw + 1.0) + d * (t * 2.0 - 1.0) * hw * 0.5;
  o.p = vec4f(q.xy + off / r * q.w, q.z, q.w); o.c = mix(c, c1, t); o.d = vec2f(s * (hw + 1.0), 0.0); o.h = hw; return o;
}
@vertex fn vs_pun(@builtin(vertex_index) i: u32, @location(0) a: vec4f, @location(1) c: vec4f) -> O {
  var o: O; let q = vicino(a.xyz, 1.6); let t = vec2f(f32((0x32u >> i) & 1u), f32((0x2cu >> i) & 1u)) * 2.0 - 1.0; let h = a.w * 0.5; o.p = vec4f(q.xy + t * (h + 1.0) / (u.k.xy * 0.5) * q.w, q.z, q.w); o.c = c; o.d = t * (h + 1.0); o.h = -h; return o;
}
@fragment fn fs(o: O) -> @location(0) vec4f {
  var a = o.c.a * u.k.z; if (o.h < 0.0) { let r = length(o.d); a *= clamp(-o.h + 0.5 - r, 0.0, 1.0); let bordo = clamp(r - (-o.h - 1.2), 0.0, 1.0) * smoothstep(2.0, 3.2, -o.h); return vec4f(mix(o.c.rgb, vec3f(0.02), bordo * 0.85) * a, a); }
  a *= clamp(o.h + 0.5 - abs(o.d.x), 0.0, 1.0); return vec4f(o.c.rgb * a, a);
}
