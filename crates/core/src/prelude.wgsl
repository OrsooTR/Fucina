// Libreria comune a tutti i nodi texture di Fucina.
struct U { g: vec4f, h: vec4f, p: array<vec4f, 28> }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var sr: sampler;
@group(0) @binding(2) var sc: sampler;
@group(0) @binding(3) var i0: texture_2d<f32>;
@group(0) @binding(4) var i1: texture_2d<f32>;
@group(0) @binding(5) var i2: texture_2d<f32>;
@group(0) @binding(6) var i3: texture_2d<f32>;
@group(0) @binding(7) var prv: texture_2d<f32>;
@group(0) @binding(8) var lut: texture_2d<f32>;
@group(0) @binding(9) var outt: texture_storage_2d<rgba16float, write>;
const PI = 3.14159265;
const TAU = 6.2831853;
fn T() -> f32 { return u.g.x; }            // fase 0..1 del flipbook
fn looped() -> bool { return u.g.y > 0.5; }
fn res() -> f32 { return u.g.z; }
fn gseed() -> f32 { return u.g.w; }
fn npass() -> i32 { return i32(u.h.x); }
fn passes() -> i32 { return i32(u.h.y); }
fn has(i: i32) -> bool { return ((i32(u.h.z) >> u32(i)) & 1) == 1; }
fn A(uv: vec2f) -> vec4f { return textureSampleLevel(i0, sr, uv, 0.0); }
fn B(uv: vec2f) -> vec4f { return textureSampleLevel(i1, sr, uv, 0.0); }
fn C(uv: vec2f) -> vec4f { return textureSampleLevel(i2, sr, uv, 0.0); }
fn D(uv: vec2f) -> vec4f { return textureSampleLevel(i3, sr, uv, 0.0); }
fn Ac(uv: vec2f) -> vec4f { return textureSampleLevel(i0, sc, uv, 0.0); }
fn Az(uv: vec2f) -> vec4f { if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return vec4f(0.0); } return textureSampleLevel(i0, sc, uv, 0.0); }
fn Prev(uv: vec2f) -> vec4f { return textureSampleLevel(prv, sc, uv, 0.0); }
fn lutrow(r: f32, x: f32) -> vec4f { return textureSampleLevel(lut, sc, vec2f(clamp(x, 0.0, 1.0) * 0.99609375 + 0.001953125, (r + 0.5) / 4.0), 0.0); }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.299, 0.587, 0.114)); }
/// valore scalare di un ingresso: luminosita' per alpha
fn val(c: vec4f) -> f32 { return luma(c.rgb) * c.a; }
fn gray(v: f32) -> vec4f { return vec4f(v, v, v, 1.0); }
fn wa(v: f32) -> vec4f { return vec4f(1.0, 1.0, 1.0, clamp(v, 0.0, 1.0)); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn rot2(p: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(c * p.x - s * p.y, s * p.x + c * p.y); }
fn fmod(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = clamp((x - a) / (b - a + 1e-7), 0.0, 1.0); return t * t * (3.0 - 2.0 * t); }
fn pcg4(v: vec4u) -> vec4u { var x = v * 1664525u + 1013904223u; x.x += x.y * x.w; x.y += x.z * x.x; x.z += x.x * x.y; x.w += x.y * x.z; x = x ^ (x >> vec4u(16u)); x.x += x.y * x.w; x.y += x.z * x.x; x.z += x.x * x.y; x.w += x.y * x.z; return x; }
fn h4(p: vec4i) -> vec4f { return vec4f(pcg4(bitcast<vec4u>(p))) * 2.3283064e-10; }
fn h2(p: vec2f, s: f32) -> vec4f { return h4(vec4i(vec2i(floor(p)), i32(s), 7)); }
fn h1(x: f32, s: f32) -> vec4f { return h4(vec4i(i32(floor(x)), i32(s), 3, 11)); }
fn wrapi(x: i32, p: i32) -> i32 { if (p <= 0) { return x; } return ((x % p) + p) % p; }
/// coordinate temporali del rumore: su un cerchio se il flipbook e' in loop
fn tcoord(evolve: f32) -> vec2f { if (looped()) { let r = max(evolve, 0.0) * 0.32; return vec2f(cos(T() * TAU), sin(T() * TAU)) * r; } return vec2f(T() * evolve, 0.0); }
/// Perlin 4D con periodo intero su x,y (quindi sempre tileable se scale e' intero)
fn pnoise(p: vec4f, per: vec2f) -> f32 {
  let i = floor(p); let f = p - i; let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  var r = array<f32, 8>();
  for (var k = 0; k < 8; k++) {
    let o = vec3f(f32(k & 1), f32((k >> 1) & 1), f32((k >> 2) & 1));
    let b = vec2i(wrapi(i32(i.x + o.x), i32(per.x)), wrapi(i32(i.y + o.y), i32(per.y)));
    let g0 = h4(vec4i(b, i32(i.z + o.z), i32(i.w))) * 2.0 - 1.0; let g1 = h4(vec4i(b, i32(i.z + o.z), i32(i.w) + 1)) * 2.0 - 1.0;
    let d = f - vec4f(o, 0.0);
    r[k] = mix(dot(g0, d), dot(g1, d - vec4f(0.0, 0.0, 0.0, 1.0)), w.w);
  }
  return mix(mix(mix(r[0], r[1], w.x), mix(r[2], r[3], w.x), w.y), mix(mix(r[4], r[5], w.x), mix(r[6], r[7], w.x), w.y), w.z);
}
/// fbm: 0 morbido, 1 creste, 2 nuvole, 3 turbolenza. Ritorna circa 0..1
fn fbm(p0: vec2f, scale: vec2f, oct: i32, gain: f32, k: i32, evolve: f32, seed: f32) -> f32 {
  var p = p0 * scale; var per = max(round(scale), vec2f(1.0)); if (any(abs(per - scale) > vec2f(0.01))) { per = vec2f(0.0); }
  var a = 1.0; var s = 0.0; var n = 0.0; let tc = tcoord(evolve); var tz = 1.0;
  for (var o = 0; o < oct; o++) {
    var v = pnoise(vec4f(p + 0.137, tc.x * tz + seed * 17.31 + f32(o) * 5.7, tc.y * tz + 3.1), per);
    switch k { case 1: { v = 1.0 - abs(v) * 2.2; v = v * v; } case 2: { v = abs(v) * 2.0; } case 3: { v = 1.0 - abs(v * 1.6); } default: { v = v * 0.72 + 0.5; } }
    s += v * a; n += a; a *= gain; p *= 2.0; per *= 2.0; tz *= 1.35;
  }
  return s / n;
}
/// Worley tileable: x = F1, y = F2, z = id casuale, w = distanza dal bordo
fn worley(p0: vec2f, scale: vec2f, jit: f32, evolve: f32, seed: f32) -> vec4f {
  let p = p0 * scale; let per = max(round(scale), vec2f(1.0)); let i = floor(p); let f = p - i;
  var f1 = 9.0; var f2 = 9.0; var id = 0.0; var c1 = vec2f(0.0);
  for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
    let o = vec2f(f32(x), f32(y)); let c = i + o; let h = h4(vec4i(wrapi(i32(c.x), i32(per.x)), wrapi(i32(c.y), i32(per.y)), i32(seed), 5));
    let a = (h.xy + vec2f(T() * round(evolve) * select(1.0, 1.0, looped()))) * TAU;
    let q = o + 0.5 + (select(h.xy - 0.5, 0.5 * sin(a), evolve > 0.001)) * jit - f; let d = length(q);
    if (d < f1) { f2 = f1; f1 = d; id = h.z; c1 = q; } else if (d < f2) { f2 = d; }
  } }
  var e = 9.0;
  for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
    let o = vec2f(f32(x), f32(y)); let c = i + o; let h = h4(vec4i(wrapi(i32(c.x), i32(per.x)), wrapi(i32(c.y), i32(per.y)), i32(seed), 5));
    let a = (h.xy + vec2f(T() * round(evolve))) * TAU;
    let q = o + 0.5 + (select(h.xy - 0.5, 0.5 * sin(a), evolve > 0.001)) * jit - f;
    if (dot(q - c1, q - c1) > 1e-5) { e = min(e, dot(0.5 * (c1 + q), normalize(q - c1))); }
  } }
  return vec4f(f1, f2, id, e);
}
fn n1(x: f32, seed: f32) -> f32 { let i = floor(x); let f = x - i; let w = f * f * (3.0 - 2.0 * f); return mix(h1(i, seed).x, h1(i + 1.0, seed).x, w); }
/// rumore 1D periodico su un angolo 0..1
fn nang(a: f32, freq: f32, seed: f32) -> f32 { let x = fract(a) * freq; let i = floor(x); let f = x - i; let w = f * f * (3.0 - 2.0 * f); return mix(h1(fmod(i, freq), seed).x, h1(fmod(i + 1.0, freq), seed).x, w); }
fn sdSeg(p: vec2f, a: vec2f, b: vec2f) -> f32 { let pa = p - a; let ba = b - a; return length(pa - ba * clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0)); }
fn sdPoly(p: vec2f, r: f32, n: f32) -> f32 { let a = atan2(p.x, p.y); let s = TAU / n; return cos(floor(0.5 + a / s) * s - a) * length(p) - r * cos(PI / n); }
fn sdStar(p0: vec2f, r: f32, n: f32, m: f32) -> f32 { let an = PI / n; let en = PI / mix(2.0, n, clamp(m, 0.0, 1.0)); let acs = vec2f(cos(an), sin(an)); let ecs = vec2f(cos(en), sin(en)); let bn = fmod(atan2(p0.x, p0.y), 2.0 * an) - an; var p = length(p0) * vec2f(cos(bn), abs(sin(bn))); p -= r * acs; p += ecs * clamp(-dot(p, ecs), 0.0, r * acs.y / ecs.y); return length(p) * sign(p.x); }
fn sdBox(p: vec2f, b: vec2f, r: f32) -> f32 { let q = abs(p) - b + r; return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r; }
fn rgb2hsv(c: vec3f) -> vec3f { let K = vec4f(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0); let p = mix(vec4f(c.bg, K.wz), vec4f(c.gb, K.xy), step(c.b, c.g)); let q = mix(vec4f(p.xyw, c.r), vec4f(c.r, p.yzx), step(p.x, c.r)); let d = q.x - min(q.w, q.y); return vec3f(abs(q.z + (q.w - q.y) / (6.0 * d + 1e-10)), d / (q.x + 1e-10), q.x); }
fn hsv2rgb(c: vec3f) -> vec3f { let p = abs(fract(c.xxx + vec3f(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0); return c.z * mix(vec3f(1.0), clamp(p - 1.0, vec3f(0.0), vec3f(1.0)), c.y); }
fn over(b: vec4f, f: vec4f) -> vec4f { let a = f.a + b.a * (1.0 - f.a); if (a < 1e-5) { return vec4f(mix(b.rgb, f.rgb, 0.5), 0.0); } return vec4f((f.rgb * f.a + b.rgb * b.a * (1.0 - f.a)) / a, a); }
/// Tavolozza a quattro colori lungo un tono 0..1: inchiostro, corpo (0.4), chiaro (0.75), nucleo (1).
fn pal4(t0: f32, a: vec3f, b: vec3f, c: vec3f, d: vec3f) -> vec3f { let t = sat(t0); if (t < 0.4) { return mix(a, b, t / 0.4); } if (t < 0.75) { return mix(b, c, (t - 0.4) / 0.35); } return mix(c, d, (t - 0.75) / 0.25); }
/// Gradino morbido di un pixel attorno a zero: 0 sotto, 1 sopra.
fn aa(x: f32) -> f32 { let w = 0.75 / res(); return ss(-w, w, x); }
/// Tempo a scatti: il disegno cambia `k` volte per ciclo, come un'animazione fatta a mano.
fn scatto(k: i32) -> f32 { return floor(T() * f32(max(k, 1)) + 0.001) * step(0.5, f32(k)); }
/// Distanza da un segmento che va dallo spessore `ra` allo spessore `rb`. y = posizione lungo il segmento.
fn cuneo(p: vec2f, a: vec2f, b: vec2f, ra: f32, rb: f32) -> vec2f { let pa = p - a; let ba = b - a; let h = sat(dot(pa, ba) / max(dot(ba, ba), 1e-7)); return vec2f(length(pa - ba * h) - mix(ra, rb, h), h); }
/// Unisce due distanze con un raccordo morbido.
fn fuso(a: f32, b: f32, k: f32) -> f32 { let h = sat(0.5 + 0.5 * (b - a) / max(k, 1e-5)); return mix(b, a, h) - k * h * (1.0 - h); }
