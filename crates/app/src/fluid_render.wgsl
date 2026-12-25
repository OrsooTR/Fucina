struct R { n: vec4f, cam: vec4f, dirx: vec4f, diry: vec4f, dirz: vec4f, light: vec4f, sc: vec4f, sh: vec4f, k: vec4f }
@group(0) @binding(0) var<uniform> r: R;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var dye: texture_3d<f32>;
@group(0) @binding(3) var lit: texture_3d<f32>;
@group(0) @binding(4) var fire: texture_2d<f32>;
@group(0) @binding(5) var outl: texture_storage_3d<rgba16float, write>;
@group(0) @binding(6) var outc: texture_storage_2d<rgba16float, write>;
fn at(p: vec3f) -> vec4f { let u = vec3f(p.x + 0.5, p.y * r.n.x / r.n.y, p.z + 0.5); if (any(u < vec3f(0.0)) || any(u > vec3f(1.0))) { return vec4f(0.0); } return textureSampleLevel(dye, smp, u, 0.0); }
@compute @workgroup_size(4,4,4) fn shade(@builtin(global_invocation_id) id: vec3u) { let sz = textureDimensions(outl); if (any(id >= sz)) { return; } let p0 = (vec3f(id) + 0.5) / vec3f(sz); let p = vec3f(p0.x - 0.5, p0.y * r.n.y / r.n.x, p0.z - 0.5); var s = 0.0; let st = 0.035; for (var i = 1; i <= 20; i++) { s += at(p + r.light.xyz * st * f32(i)).x; } textureStore(outl, vec3i(id), vec4f(exp(-s * st * r.k.x * r.k.y), 0.0, 0.0, 1.0)); }
@compute @workgroup_size(8,8) fn render(@builtin(global_invocation_id) id: vec3u) {
  let sz = textureDimensions(outc); if (id.x >= sz.x || id.y >= sz.y) { return; } let as_ = r.n.y / r.n.x; let uv = (vec2f(id.xy) + 0.5) / vec2f(sz) - 0.5; let half = r.cam.x; let c = vec3f(0.0, r.cam.y, 0.0); var o = c + (r.dirx.xyz * uv.x - r.diry.xyz * uv.y) * half - r.dirz.xyz * 4.0; var d = r.dirz.xyz; if (r.cam.z < 0.5) { let e = c - r.dirz.xyz * 2.6; d = normalize(c + (r.dirx.xyz * uv.x - r.diry.xyz * uv.y) * half - e); o = e; }
  let i = 1.0 / (d + vec3f(1e-6)); let a = (vec3f(-0.5, 0.0, -0.5) - o) * i; let b = (vec3f(0.5, as_, 0.5) - o) * i; let t0 = max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z)); let t1 = min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z)); if (t1 <= max(t0, 0.0)) { textureStore(outc, id.xy, vec4f(0.0)); return; }
  let st = 0.7 / r.n.x; let nst = min(i32((t1 - t0) / st), 420); let j = fract(52.9829189 * fract(dot(vec2f(id.xy), vec2f(0.06711056, 0.00583715)))); var T = 1.0; var C = vec3f(0.0); var E = 0.0;
  for (var k = 0; k < nst; k++) { let p = o + d * (t0 + (f32(k) + j) * st); let s = at(p); if (s.x + s.y < 0.003) { continue; } let ds = s.x * r.k.x; let al = 1.0 - exp(-ds * st); let L = textureSampleLevel(lit, smp, vec3f(p.x + 0.5, p.y / as_, p.z + 0.5), 0.0).x; let w = clamp(L * r.light.w, 0.0, 1.6); let sm = mix(r.sh.xyz * (0.6 + r.sc.w), r.sc.xyz * (1.0 + r.sc.w * 0.4), clamp(w, 0.0, 1.0)) * max(w, 1.0); C += sm * al * T; let h = max(s.y - r.k.w, 0.0); if (h > 0.0) { let fc = textureSampleLevel(fire, smp, vec2f(clamp(h * 0.62, 0.0, 0.995), 0.5), 0.0).rgb; let em = fc * h * r.k.z * st * 6.0 * T; C += em; E += dot(em, vec3f(0.34)); } T *= 1.0 - al; if (T < 0.006) { break; } }
  let A = clamp(max(1.0 - T, 1.0 - exp(-E * 2.2)), 0.0, 1.0); C = C / (1.0 + max(max(C.r, max(C.g, C.b)) - 1.0, 0.0) * 0.45); textureStore(outc, id.xy, vec4f(select(vec3f(0.0), min(C / max(A, 1e-3), vec3f(1.0)), A > 1e-3), A));
}
