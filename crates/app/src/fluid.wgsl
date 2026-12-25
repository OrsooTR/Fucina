struct Src { a: vec4f, b: vec4f, c: vec4f, d: vec4f, e: vec4f }
struct F { n: vec4f, t: vec4f, dy: vec4f, fd: vec4f, ex: vec4f, wind: vec4f, src: array<Src, 12> }
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var vel: texture_3d<f32>;
@group(0) @binding(3) var dye: texture_3d<f32>;
@group(0) @binding(4) var aux: texture_3d<f32>;
@group(0) @binding(5) var prs: texture_3d<f32>;
@group(0) @binding(6) var outv: texture_storage_3d<rgba16float, write>;
@group(0) @binding(7) var outd: texture_storage_3d<rgba16float, write>;
@group(0) @binding(8) var outp: texture_storage_3d<r32float, write>;
fn N() -> vec3i { return vec3i(f.n.xyz); }
fn inside(q: vec3i) -> bool { return all(q >= vec3i(0)) && all(q < N()); }
fn V(q: vec3i) -> vec3f { if (!inside(q)) { if (q.y < 0 && f.ex.z > 0.5) { let c = textureLoad(vel, clamp(q, vec3i(0), N() - 1), 0).xyz; return vec3f(c.x, -c.y, c.z); } return textureLoad(vel, clamp(q, vec3i(0), N() - 1), 0).xyz * f.ex.w; } return textureLoad(vel, q, 0).xyz; }
/// posizione in larghezze: x,z in -0.5..0.5, y da 0
fn wp(q: vec3i) -> vec3f { let p = (vec3f(q) + 0.5) / f.n.x; return vec3f(p.x - 0.5, p.y, p.z - 0.5); }
fn hsh(v: vec3u) -> vec3f { var x = v * 1664525u + 1013904223u; x.x += x.y * x.z; x.y += x.z * x.x; x.z += x.x * x.y; x = x ^ (x >> vec3u(16u)); x.x += x.y * x.z; x.y += x.z * x.x; x.z += x.x * x.y; return vec3f(x) * 4.6566129e-10 - 1.0; }
fn n3(p: vec3f) -> vec3f { let i = floor(p); let w0 = p - i; let w = w0 * w0 * (3.0 - 2.0 * w0); let b = bitcast<vec3u>(vec3i(i)); let o = vec2u(0u, 1u);
  return mix(mix(mix(hsh(b), hsh(b + o.yxx), w.x), mix(hsh(b + o.xyx), hsh(b + o.yyx), w.x), w.y), mix(mix(hsh(b + o.xxy), hsh(b + o.yxy), w.x), mix(hsh(b + o.xyy), hsh(b + o.yyy), w.x), w.y), w.z); }
@compute @workgroup_size(4,4,4) fn forces(@builtin(global_invocation_id) id: vec3u) {
  let q = vec3i(id); if (!inside(q)) { return; } let dt = f.n.w; let p = wp(q); var v = textureLoad(vel, q, 0).xyz; var d = textureLoad(dye, q, 0);
  let b = d.z * (1.0 - exp(-f.fd.z * dt)); d.z -= b; d.y += b * f.fd.w; d.x += b * f.ex.x; d.w = b / max(dt, 1e-4);
  d.y *= exp(-f.fd.y * dt * (0.45 + 0.55 * d.y)); d.x *= exp(-f.fd.x * dt); v.y += (f.dy.x * d.y - f.dy.y * d.x) * dt * 2.0; v += f.wind.xyz * dt;
  let act = d.x + d.y + d.z; if (f.dy.z > 0.0 && act > 0.004) { let s = f.t.y; let tm = vec3f(0.0, -f.t.x * f.t.z, f.t.x * f.t.z * 0.37); let k = n3(p * s * 2.0 + tm) + 0.5 * n3(p * s * 4.3 - tm * 1.7 + 9.0); v += k * f.dy.z * dt * 6.0 * clamp(act * 2.0, 0.0, 1.0); }
  v *= exp(-f.dy.w * dt);
  for (var i = 0; i < i32(f.t.w); i++) {
    let S = f.src[i]; let dir = S.b.xyz; let r = p - S.a.xyz; let R = S.a.w; let th = S.b.w; let ax = dot(r, dir); let rad = r - dir * ax; let rl = length(rad); var sd = 0.0;
    switch i32(S.c.x) { case 1: { sd = max(rl - R, abs(ax) - th); } case 2: { sd = length(vec2f(rl - R, ax)) - th; } case 3: { let k = abs(r) - vec3f(R, th, R); sd = length(max(k, vec3f(0.0))) + min(max(k.x, max(k.y, k.z)), 0.0); } case 4: { let h = clamp(ax, -R, R); sd = length(r - dir * h) - th; } case 5: { sd = max(rl - th - clamp(ax, 0.0, R) * 0.6, max(-ax, ax - R)); }
      case 6: { sd = 9.0; for (var k = 0; k < i32(S.e.w); k++) { let h = hsh(vec3u(u32(k), u32(S.e.z), 7u)); sd = min(sd, length(r - normalize(h + 1e-4) * R * (0.4 + 0.6 * abs(h.x))) - th * (0.6 + 0.6 * abs(h.y))); } } default: { sd = length(r) - R; } }
    let nz = n3(p * S.c.z * 2.0 + vec3f(S.e.z * 3.1, f.t.x * 2.3, 0.0)).x * 0.65 + n3(p * S.c.z * 4.7 - vec3f(0.0, f.t.x * 3.7, S.e.z)).y * 0.35; let m = clamp(0.5 - (sd + nz * S.c.y * max(R, th) * 0.55) / (max(R, th) * 0.35), 0.0, 1.0); if (m <= 0.0) { continue; } let k = m * S.c.w;
    d += vec4f(S.d.xyz, 0.0) * k * dt * 7.0; let vt = dir * S.d.w + normalize(r + 1e-5) * S.e.x + cross(dir, rad) / max(R, 0.02) * S.e.y; v = mix(v, vt * (1.0 + nz * S.c.y * 0.6), clamp(k * dt * 14.0, 0.0, 1.0));
  }
  if (f.ex.z > 0.5 && q.y == 0) { v.y = max(v.y, 0.0); } let e = min(min(p.x + 0.5, 0.5 - p.x), min(min(p.z + 0.5, 0.5 - p.z), f.n.y / f.n.x - p.y)); let ed = mix(1.0, smoothstep(0.0, 0.04, e), f.ex.w); textureStore(outv, q, vec4f(clamp(v, vec3f(-30.0), vec3f(30.0)), 0.0)); textureStore(outd, q, vec4f(clamp(d.xyz, vec3f(0.0), vec3f(12.0)) * ed, d.w));
}
@compute @workgroup_size(4,4,4) fn curl(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let o = vec2i(1, 0); let x = V(q + o.xyy) - V(q - o.xyy); let y = V(q + o.yxy) - V(q - o.yxy); let z = V(q + o.yyx) - V(q - o.yyx); let c = 0.5 * vec3f(y.z - z.y, z.x - x.z, x.y - y.x); textureStore(outv, q, vec4f(c, length(c))); }
fn CM(q: vec3i) -> f32 { return textureLoad(aux, clamp(q, vec3i(0), N() - 1), 0).w; }
@compute @workgroup_size(4,4,4) fn vort(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let o = vec2i(1, 0); let c = textureLoad(aux, q, 0); let g = vec3f(CM(q + o.xyy) - CM(q - o.xyy), CM(q + o.yxy) - CM(q - o.yxy), CM(q + o.yyx) - CM(q - o.yyx)); let n = g / (length(g) + 1e-4); let v = textureLoad(vel, q, 0).xyz + cross(n, c.xyz) * f.wind.w * f.n.w * 22.0; textureStore(outv, q, vec4f(clamp(v, vec3f(-30.0), vec3f(30.0)), 0.0)); }
@compute @workgroup_size(4,4,4) fn diverg(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let o = vec2i(1, 0); let d = 0.5 * (V(q + o.xyy).x - V(q - o.xyy).x + V(q + o.yxy).y - V(q - o.yxy).y + V(q + o.yyx).z - V(q - o.yyx).z); let b = textureLoad(dye, q, 0).w; textureStore(outp, q, vec4f(d - b * f.ex.y * 1.6 / f.n.x, 0.0, 0.0, 0.0)); }
fn PR(q: vec3i, c: f32) -> f32 { if (inside(q)) { return textureLoad(prs, q, 0).x; } if (q.y < 0 && f.ex.z > 0.5) { return c; } return c * (1.0 - f.ex.w); }
@compute @workgroup_size(4,4,4) fn jacobi(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let o = vec2i(1, 0); let c = textureLoad(prs, q, 0).x; let s = PR(q + o.xyy, c) + PR(q - o.xyy, c) + PR(q + o.yxy, c) + PR(q - o.yxy, c) + PR(q + o.yyx, c) + PR(q - o.yyx, c); let p = (s - textureLoad(aux, q, 0).x) / 6.0; textureStore(outp, q, vec4f(p, 0.0, 0.0, 0.0)); }
@compute @workgroup_size(4,4,4) fn project(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let o = vec2i(1, 0); let c = textureLoad(prs, q, 0).x; var v = textureLoad(vel, q, 0).xyz - 0.5 * vec3f(PR(q + o.xyy, c) - PR(q - o.xyy, c), PR(q + o.yxy, c) - PR(q - o.yxy, c), PR(q + o.yyx, c) - PR(q - o.yyx, c)); if (f.ex.z > 0.5 && q.y == 0) { v.y = max(v.y, 0.0); } textureStore(outv, q, vec4f(v, 0.0)); }
fn uvw(p: vec3f) -> vec3f { return p / f.n.xyz; }
fn back(q: vec3i, s: f32) -> vec3f { let c = vec3f(q) + 0.5; let k = f.n.w * f.n.x * s; let v1 = textureLoad(vel, q, 0).xyz; let v2 = textureSampleLevel(vel, smp, uvw(c - v1 * k * 0.5), 0.0).xyz; return c - v2 * k; }
@compute @workgroup_size(4,4,4) fn advect(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let p = uvw(back(q, 1.0)); textureStore(outv, q, vec4f(textureSampleLevel(vel, smp, p, 0.0).xyz, 0.0)); textureStore(outd, q, textureSampleLevel(dye, smp, p, 0.0)); }
/// Correzione di MacCormack: recupera il dettaglio che l'advezione semplice sfoca
@compute @workgroup_size(4,4,4) fn correct(@builtin(global_invocation_id) id: vec3u) { let q = vec3i(id); if (!inside(q)) { return; } let a = textureLoad(aux, q, 0); let p = back(q, 1.0); let r = textureSampleLevel(aux, smp, uvw(back(q, -1.0)), 0.0); var o = a + 0.5 * (textureLoad(dye, q, 0) - r); let b = vec3i(floor(p - 0.5)); var lo = vec4f(1e9); var hi = vec4f(-1e9); for (var i = 0; i < 8; i++) { let s = textureLoad(dye, clamp(b + vec3i(i & 1, (i >> 1) & 1, i >> 2), vec3i(0), N() - 1), 0); lo = min(lo, s); hi = max(hi, s); } o = clamp(o, lo, hi); textureStore(outd, q, vec4f(max(o.xyz, vec3f(0.0)), o.w)); }
