struct P { a: vec4f, b: vec4f, tint: vec4f, flash: vec4f, fill: vec4f, line: vec4f, ov: vec4f, ovg: vec4f, px: vec4f }
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var s: sampler;
@group(0) @binding(2) var a: texture_2d<f32>;
@group(0) @binding(3) var b: texture_2d<f32>;
@group(0) @binding(4) var m: texture_2d<f32>;
@group(0) @binding(5) var o: texture_2d<f32>;
struct V { @builtin(position) p: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y)); }
fn lin(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }
fn srgb(c: vec3f) -> vec3f { return select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308)); }
@fragment fn fs_bright(i: V) -> @location(0) vec4f { let t = 1.0 / vec2f(textureDimensions(a)); var c = vec3f(0.0); for (var k = 0; k < 4; k++) { let q = textureSampleLevel(a, s, i.uv + (vec2f(f32(k & 1), f32(k >> 1)) - 0.5) * t, 0.0).rgb; c += q / (1.0 + max(q.r, max(q.g, q.b)) * 0.25); } c *= 0.3; let l = max(c.r, max(c.g, c.b)); let k = max(l - p.a.x * 0.8, 0.0); return vec4f(min(c * k / max(l, 1e-4), vec3f(24.0)), 1.0); }
@fragment fn fs_down(i: V) -> @location(0) vec4f { let t = 1.0 / vec2f(textureDimensions(a)); var c = textureSampleLevel(a, s, i.uv, 0.0).rgb * 4.0; for (var k = 0; k < 4; k++) { c += textureSampleLevel(a, s, i.uv + (vec2f(f32(k & 1), f32(k >> 1)) * 2.0 - 1.0) * t, 0.0).rgb; } return vec4f(c / 8.0, 1.0); }
@fragment fn fs_up(i: V) -> @location(0) vec4f { let t = 1.0 / vec2f(textureDimensions(a)); var c = vec3f(0.0); for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let w = f32((2 - abs(x)) * (2 - abs(y))) / 16.0; c += textureSampleLevel(a, s, i.uv + vec2f(f32(x), f32(y)) * t, 0.0).rgb * w; } } return vec4f(c * p.a.y + textureSampleLevel(b, s, i.uv, 0.0).rgb * p.a.z, 1.0); }
fn tm(x0: vec3f) -> vec3f { let x = x0 * 0.62; return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3f(0.0), vec3f(1.0)); }
@fragment fn fs_final(i: V) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(a)); var c = textureSampleLevel(a, s, i.uv, 0.0).rgb; if (p.b.w > 0.2) { var w = 1.0; let r = p.b.w * t.y * p.px.y / 900.0 * 1.4; for (var k = 0; k < 40; k++) { let an = f32(k) * 2.39996; let q = vec2f(cos(an) * t.x / t.y, sin(an)) * sqrt(f32(k + 1) / 40.0) * r; c += textureSampleLevel(a, s, i.uv + q, 0.0).rgb; w += 1.0; } c /= w; } c += textureSampleLevel(b, s, i.uv, 0.0).rgb * p.a.w; let k = textureSampleLevel(m, s, i.uv, 0.0).r;
  if (p.a.x > 0.5) { c = tm(c); } else { c = clamp(c, vec3f(0.0), vec3f(1.0)); } var e = srgb(c);
  let im = i32(p.ovg.w); if (im > 0) { let l = dot(e, vec3f(0.299, 0.587, 0.114)); var v = 0.0; if (im == 1) { v = max(k, smoothstep(0.52, 0.58, l)); } else if (im == 2) { v = 1.0 - max(k, smoothstep(0.52, 0.58, l)); } let z = select(vec3f(v), 1.0 - e, im == 3); e = mix(e, z, p.ov.w * 0.0 + p.ovg.z); }
  if (p.fill.w + p.line.w > 0.0) { e = mix(e, srgb(p.fill.rgb), k * p.fill.w); var mx = 0.0; for (var q = 0; q < 12; q++) { let an = f32(q) * 0.5236; mx = max(mx, textureSampleLevel(m, s, i.uv + vec2f(cos(an), sin(an)) * t * 2.2, 0.0).r); } e = mix(e, srgb(p.line.rgb), clamp(mx - k, 0.0, 1.0) * p.line.w); }
  e += p.b.x; e = (e - 0.5) * (1.0 + p.b.y) + 0.5; let g = dot(e, vec3f(0.299, 0.587, 0.114)); e = mix(vec3f(g), e, 1.0 + p.b.z); e *= p.tint.rgb; e = clamp(e, vec3f(0.0), vec3f(1.0));
  if (p.ov.w > 0.0) { let gs = max(p.ovg.x, 1.0); let f = p.ovg.y; let q = (vec2f(f - gs * floor(f / gs), floor(f / gs)) + i.uv) / vec2f(gs, max(p.px.z, 1.0)); let z = textureSampleLevel(o, s, q, 0.0); e = mix(e, z.rgb * srgb(p.ov.rgb), z.a * p.ov.w); }
  let q = (i.uv - 0.5) * 2.0; e *= 1.0 - p.tint.w * smoothstep(0.35, 1.45, length(q)); e = mix(e, srgb(p.flash.rgb), p.flash.w); return vec4f(lin(e), 1.0); }
@fragment fn fs_cut(i: V) -> @location(0) vec4f { let c0 = textureSampleLevel(a, s, i.uv, 0.0); let c = c0.rgb + textureSampleLevel(b, s, i.uv, 0.0).rgb * p.a.w; let l = clamp(max(c.r, max(c.g, c.b)), 0.0, 1.0); let al = clamp(max(c0.a, l), 0.0, 1.0); return vec4f(srgb(clamp(c / max(al, 1e-3), vec3f(0.0), vec3f(1.0))), al); }
/// Anteprima 2D di una texture su scacchiera. tint.xy = scala uv, tint.zw = offset, a.x = canale (0 rgba, 1 rgb, 2 alpha)
@fragment fn fs_prev(i: V) -> @location(0) vec4f { let c = textureSampleLevel(a, s, i.uv * p.tint.xy + p.tint.zw, 0.0); let q = floor(i.uv * p.a.y); let k = select(0.13, 0.19, (i32(q.x) + i32(q.y)) % 2 == 0); var o = mix(vec3f(k), clamp(c.rgb, vec3f(0.0), vec3f(1.0)), clamp(c.a, 0.0, 1.0)); if (p.a.x == 1.0) { o = c.rgb; } if (p.a.x == 2.0) { o = vec3f(c.a); } return vec4f(lin(clamp(o, vec3f(0.0), vec3f(1.0))), 1.0); }
