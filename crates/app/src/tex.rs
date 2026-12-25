//! Esecutore GPU del grafo texture: valuta i nodi, cuoce i flipbook, genera mappe e mipmap.
use crate::gpu::*;
use fucina_core::project::*;
use fucina_core::schema::{Kind, Passes, Props, Spec};
use fucina_core::value::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const HALF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub struct Atlas { pub tex: Tex, pub grid: (u32, u32), pub pixel: bool, pub hash: u64, pub maps: Vec<(&'static str, Tex)> }
/// Ciò che i nodi speciali chiedono al resto del motore.
pub trait Host { fn sim_frame(&mut self, id: &str, phase: f32, looped: bool) -> Option<(Arc<Tex>, Option<(Arc<Tex>, f32)>)>; fn effect_frame(&mut self, eff: &str, p: &Props, phase: f32, size: u32) -> Option<Arc<Tex>>; }

pub struct TexEngine { g: Gpu, bgl: wgpu::BindGroupLayout, pl: wgpu::PipelineLayout, pipes: HashMap<u64, Result<Arc<wgpu::ComputePipeline>, String>>, sr: wgpu::Sampler, sc: wgpu::Sampler, black: Arc<Tex>, pool: Vec<Arc<Tex>>, keep: HashMap<(u64, u32, u32), (Arc<Tex>, u64)>, luts: HashMap<u64, Arc<Tex>>, imgs: HashMap<String, (Arc<String>, Arc<Tex>)>, tick: u64, copy: wgpu::ComputePipeline, bleed: wgpu::ComputePipeline, mip: wgpu::ComputePipeline, pub errors: HashMap<(String, u32), String> }

fn h64(s: impl Hash) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut h); h.finish() }
pub fn hash_json<T: serde::Serialize>(v: &T) -> u64 { h64(serde_json::to_string(v).unwrap_or_default()) }

const COPY: &str = r#"
struct P { off: vec2i, size: vec2i, flags: vec4i }
@group(0) @binding(0) var src: texture_2d<f32>; @group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>; @group(0) @binding(2) var<uniform> p: P;
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id: vec3u) { let q = vec2i(id.xy); if (any(q >= p.size)) { return; } let e = p.flags.y; var c = clamp(textureLoad(src, clamp(q - e, vec2i(0), p.size - 2 * e - 1), 0), vec4f(0.0), vec4f(1.0)); if (p.flags.x == 1) { c = vec4f(1.0, 1.0, 1.0, c.a); } textureStore(dst, q + p.off, c); }
"#;
const BLEED: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>; @group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id: vec3u) { let sz = vec2i(textureDimensions(src)); let q = vec2i(id.xy); if (any(q >= sz)) { return; } let c = textureLoad(src, q, 0); if (c.a > 0.02) { textureStore(dst, q, c); return; } var s = vec4f(0.0); for (var r = 1; r <= 24; r = r * 2) { for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) { let k = textureLoad(src, clamp(q + vec2i(x, y) * r, vec2i(0), sz - 1), 0); let w = k.a / f32(r); s += vec4f(k.rgb * w, w); } } if (s.a > 0.05) { break; } } var rgb = c.rgb; if (s.a > 0.001) { rgb = mix(s.rgb / s.a, c.rgb, c.a / 0.02); } textureStore(dst, q, vec4f(rgb, c.a)); }
"#;
const MIP: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>; @group(0) @binding(1) var dst: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id: vec3u) { let q = vec2i(id.xy) * 2; let m = vec2i(textureDimensions(src)) - 1; var s = vec4f(0.0); for (var i = 0; i < 4; i++) { let c = textureLoad(src, min(q + vec2i(i & 1, i >> 1), m), 0); s += vec4f(c.rgb * (c.a + 0.004), c.a + 0.004); } textureStore(dst, vec2i(id.xy), vec4f(s.rgb / s.a, max(s.a * 0.25 - 0.004, 0.0))); }
"#;

/// Genera il sorgente WGSL completo di un nodo a partire dallo schema.
pub fn node_source(sp: &Spec, code: Option<&str>) -> String {
    let (mut l, mut fns, mut row) = (String::new(), String::new(), 0);
    for (i, p) in sp.params.iter().enumerate() {
        let n = p.name; if n == "code" { continue; }
        match p.kind { Kind::Float => l += &format!("let {n} = u.p[{i}].x; "), Kind::Int | Kind::Enum(_) => l += &format!("let {n} = i32(round(u.p[{i}].x)); "), Kind::Bool => l += &format!("let {n} = u.p[{i}].x > 0.5; "), Kind::Vec2 => l += &format!("let {n} = u.p[{i}].xy; "), Kind::Vec3 | Kind::Color => l += &format!("let {n} = u.p[{i}].xyz; "), Kind::Curve | Kind::Gradient => { fns += &format!("fn L_{n}(x: f32) -> vec4f {{ return lutrow({row}.0, x); }}\n"); row += 1; } _ => {} }
    }
    // il riquadro rimpicciolisce il disegno attorno al centro senza perderne i bordi
    let quadro = if sp.param("riquadro").is_some() { "let uv = (uv - 0.5) / max(riquadro, 0.05) + 0.5;" } else { "" };
    format!("{}\n{fns}\nfn node(uv: vec2f, px: vec2i) -> vec4f {{ {l}\n{{ {quadro}\n{}\n}}\n}}\n@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id: vec3u) {{ let sz = textureDimensions(outt); if (id.x >= sz.x || id.y >= sz.y) {{ return; }} let uv = (vec2f(id.xy) + 0.5) / vec2f(sz); textureStore(outt, id.xy, node(uv, vec2i(id.xy))); }}\n", fucina_core::PRELUDE, code.unwrap_or(sp.wgsl))
}
/// Un nodo dipende dal tempo se il suo codice legge T() o se ha parametri animati.
fn timed(n: &GNode) -> bool { let s = n.props.spec(); n.props.p.values().any(|p| p.animated()) || matches!(s.id, "t.fluid" | "t.render" | "t.image" | "t.wgsl" | "t.time" | "t.echo") || s.wgsl.contains("T()") || s.wgsl.contains("scatto(") || (s.wgsl.contains("fbm(") && s.param("evolve").map_or(s.id == "t.flame" || s.id == "t.puff" || s.id == "t.slash", |_| n.props.f("evolve", 0.0) > 0.0)) || (s.wgsl.contains("worley(") && s.param("evolve").is_some() && n.props.f("evolve", 0.0) > 0.0) }

impl TexEngine {
    pub fn new(g: &Gpu) -> TexEngine {
        let d = &g.dev; let vis = wgpu::ShaderStages::COMPUTE; let t = |b: u32| wgpu::BindGroupLayoutEntry { binding: b, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None }; let s = |b: u32| wgpu::BindGroupLayoutEntry { binding: b, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }, s(1), s(2), t(3), t(4), t(5), t(6), t(7), t(8), wgpu::BindGroupLayoutEntry { binding: 9, visibility: vis, ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: HALF, view_dimension: wgpu::TextureViewDimension::D2 }, count: None }] });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bgl], push_constant_ranges: &[] }); let smp = |m| d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        TexEngine { bgl, pl, pipes: HashMap::new(), sr: smp(wgpu::AddressMode::Repeat), sc: smp(wgpu::AddressMode::ClampToEdge), black: Arc::new(g.upload8(1, 1, &[0, 0, 0, 0], false)), pool: vec![], keep: HashMap::new(), luts: HashMap::new(), imgs: HashMap::new(), tick: 0, copy: g.compute(COPY, "main", None).unwrap(), bleed: g.compute(BLEED, "main", None).unwrap(), mip: g.compute(MIP, "main", None).unwrap(), errors: HashMap::new(), g: g.clone() }
    }
    fn alloc(&mut self, s: u32) -> Arc<Tex> {
        if let Some(t) = self.pool.iter().find(|t| t.w == s && Arc::strong_count(t) == 1) { return t.clone(); } if self.pool.len() > 260 { let mut k = 0; self.pool.retain(|t| { k += 1; Arc::strong_count(t) > 1 || k % 2 == 0 }); }
        let t = Arc::new(self.g.target(s, s, HALF, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC)); self.pool.push(t.clone()); t
    }
    fn pipe(&mut self, p: &Props) -> Result<Arc<wgpu::ComputePipeline>, String> {
        let sp = p.spec(); let code = (sp.id == "t.wgsl").then(|| p.s("code").to_string()); let k = h64((sp.id, &code)); if let Some(r) = self.pipes.get(&k) { return r.clone(); }
        let r = self.g.compute(&node_source(sp, code.as_deref()), "main", Some(&self.pl)).map(Arc::new); self.pipes.insert(k, r.clone()); r
    }
    fn lut(&mut self, p: &Props, ph: f32) -> Arc<Tex> {
        let sp = p.spec(); let c: Vec<Value> = sp.params.iter().filter(|q| matches!(q.kind, Kind::Curve | Kind::Gradient)).map(|q| p.g(q.name).at(ph)).collect(); if c.is_empty() { return self.black.clone(); }
        let k = h64(format!("{c:?}")); if let Some(t) = self.luts.get(&k) { return t.clone(); } if self.luts.len() > 600 { self.luts.clear(); } let mut d = vec![0u16; 256 * 4 * 4];
        for (r, v) in c.iter().enumerate().take(4) { for x in 0..256 { let u = x as f32 / 255.0; let q = match v { Value::N(n) => [n.at(u); 4], Value::C(g) => { let c = g.at(u); [c.x, c.y, c.z, 1.0] } _ => [0.0; 4] }; for i in 0..4 { d[(r * 256 + x) * 4 + i] = f16(q[i]); } } }
        let t = self.g.target(256, 4, HALF, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST); self.g.q.write_texture(t.tex.as_image_copy(), bytemuck::cast_slice(&d), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256 * 8), rows_per_image: None }, wgpu::Extent3d { width: 256, height: 4, depth_or_array_layers: 1 }); let t = Arc::new(t); self.luts.insert(k, t.clone()); t
    }
    fn image(&mut self, pr: &Project, id: &str) -> Option<Arc<Tex>> { let a = pr.image(id)?; if let Some(e) = self.imgs.get(id) { if Arc::ptr_eq(&e.0, &a.png) { return Some(e.1.clone()); } } use base64::Engine; let b = base64::engine::general_purpose::STANDARD.decode(a.png.as_bytes()).ok()?; let (w, h, px) = unpng(&b).ok()?; let t = Arc::new(self.g.upload8(w, h, &px, false)); self.imgs.insert(id.into(), (a.png.clone(), t.clone())); Some(t) }
    fn campo(&self, pz: &[fucina_core::sagome::Pezzo], r: usize) -> Arc<Tex> { let d: Vec<u16> = fucina_core::sagome::campo(pz, r, 2.4).iter().flat_map(|v| [f16(*v), 0, 0, 0]).collect(); let t = self.g.target(r as u32, r as u32, HALF, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST); self.g.q.write_texture(t.tex.as_image_copy(), bytemuck::cast_slice(&d), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(r as u32 * 8), rows_per_image: None }, wgpu::Extent3d { width: r as u32, height: r as u32, depth_or_array_layers: 1 }); Arc::new(t) }
    /// Il campo di distanza di una sagoma, calcolato una volta e riusato.
    fn sagoma(&mut self, p: &Props, ph: f32, size: u32) -> Arc<Tex> {
        use fucina_core::sagome::*; let testo = p.kind == "t.testo"; let r = if size <= 128 { 96 } else if testo { 384 } else { 224 }; if testo { let (a, b, c) = (p.s("testo"), p.f("stretta", 0.0), p.f("inclina", 0.0)); let h = h64(("testo", a, (b * 200.0) as i32, (c * 10.0) as i32, r)); if let Some(t) = self.luts.get(&h) { return t.clone(); } let t = self.campo(&scritta(a, b, c), r); self.luts.insert(h, t.clone()); return t; } let id = p.s("forma"); let n = p.f("punte", ph); let n = if n < 0.5 { trova(id).map_or(0.0, |s| s.n) } else { n.round() }; let k = p.f("carattere", ph); let sm = p.i("seme", 0.0) as u32; let h = h64(("sagoma", id, n.to_bits(), (k * 500.0) as i32, sm, r)); if let Some(t) = self.luts.get(&h) { return t.clone(); }
        let t = self.campo(&disegna(id, n, k, sm), r); self.luts.insert(h, t.clone()); t
    }
    fn run(&mut self, enc: &mut wgpu::CommandEncoder, p: &Props, pipe: &wgpu::ComputePipeline, ph: f32, lp: bool, size: u32, pass: (u32, u32), inp: &[Option<Arc<Tex>>], prev: Option<&Arc<Tex>>) -> Arc<Tex> {
        let sp = p.spec(); let mut u = [[0f32; 4]; 30]; let mask = inp.iter().enumerate().fold(0, |m, (i, t)| m | ((t.is_some() as i32) << i)); u[0] = [ph, lp as u8 as f32, size as f32, 0.0]; u[1] = [pass.0 as f32, pass.1 as f32, mask as f32, 0.0];
        for (i, q) in sp.params.iter().enumerate().take(28) { let g = p.g(q.name); u[i + 2] = match &q.kind { Kind::Vec2 => { let v = g.v2(ph); [v.x, v.y, 0.0, 0.0] } Kind::Vec3 | Kind::Color => { let v = g.v3(ph); [v.x, v.y, v.z, 0.0] } Kind::Enum(o) => [o.iter().position(|x| *x == g.s()).unwrap_or(0) as f32, 0.0, 0.0, 0.0], Kind::Float | Kind::Int | Kind::Bool => [g.f(ph), 0.0, 0.0, 0.0], _ => [0.0; 4] }; }
        let ub = self.g.uni(&u); let lut = self.lut(p, ph); let out = self.alloc(size); let bk = self.black.clone(); let v = |i: usize| inp.get(i).and_then(|t| t.as_ref()).map_or(&bk.view, |t| &t.view); let tv = wgpu::BindingResource::TextureView;
        let bg = self.g.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sr) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sc) }, wgpu::BindGroupEntry { binding: 3, resource: tv(v(0)) }, wgpu::BindGroupEntry { binding: 4, resource: tv(v(1)) }, wgpu::BindGroupEntry { binding: 5, resource: tv(v(2)) }, wgpu::BindGroupEntry { binding: 6, resource: tv(v(3)) }, wgpu::BindGroupEntry { binding: 7, resource: tv(prev.map_or(&bk.view, |t| &t.view)) }, wgpu::BindGroupEntry { binding: 8, resource: tv(&lut.view) }, wgpu::BindGroupEntry { binding: 9, resource: tv(&out.view) }] });
        let mut c = enc.begin_compute_pass(&Default::default()); c.set_pipeline(pipe); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), 1); drop(c); out
    }
    /// Hash del sottoalbero di un nodo (parametri + ingressi).
    pub fn sub_hash(pr: &Project, g: &Graph, id: u32, d: u32) -> u64 { if d > 64 { return 0; } let Some(n) = g.node(id) else { return 0 }; let mut h = std::collections::hash_map::DefaultHasher::new(); hash_json(&n.props).hash(&mut h); match n.props.kind.as_str() { "t.fluid" => pr.sim(n.props.s("sim")).map(hash_json).hash(&mut h), "t.image" => pr.image(n.props.s("image")).map(|i| h64(&*i.png)).hash(&mut h), "t.render" => Self::effect_hash(pr, n.props.s("effect"), d + 1).hash(&mut h), _ => {} } for s in 0..n.props.spec().inputs.len() { g.input(id, s).map(|f| Self::sub_hash(pr, g, f, d + 1)).hash(&mut h); } h.finish() }
    pub fn effect_hash(pr: &Project, id: &str, d: u32) -> u64 { if d > 6 { return 0; } let Some(e) = pr.effect(id) else { return 0 }; let mut h = std::collections::hash_map::DefaultHasher::new(); hash_json(e).hash(&mut h); for l in &e.layers { for s in &l.props.spec().params { if let Kind::Asset(k) = s.kind { let v = l.props.s(s.name); match k { "graph" => if let Some(g) = pr.graph(v) { Self::graph_hash_d(pr, g, d + 1).hash(&mut h) }, "mesh" => pr.mesh(v).map(hash_json).hash(&mut h), "clip" => pr.clip(v).map(hash_json).hash(&mut h), _ => {} } } } } h.finish() }
    fn graph_hash_d(pr: &Project, g: &Graph, d: u32) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); hash_json(&g.out).hash(&mut h); g.out_id().map(|o| Self::sub_hash(pr, g, o, d)).hash(&mut h); h.finish() }
    pub fn graph_hash(pr: &Project, g: &Graph) -> u64 { Self::graph_hash_d(pr, g, 0) }
    fn dep_time(g: &Graph, id: u32, d: u32) -> bool { d < 64 && g.node(id).is_some_and(|n| timed(n) || (0..n.props.spec().inputs.len()).any(|s| g.input(id, s).is_some_and(|f| Self::dep_time(g, f, d + 1)))) }

    /// Valuta un nodo a una fase e risoluzione date.
    pub fn eval(&mut self, enc: &mut wgpu::CommandEncoder, pr: &Project, g: &Graph, id: u32, ph: f32, size: u32, host: &mut dyn Host, memo: &mut HashMap<(u32, u32), Arc<Tex>>, depth: u32) -> Option<Arc<Tex>> {
        if depth > 64 { return None; } let n = g.node(id)?; let ph = if Self::dep_time(g, id, 0) { ph } else { 0.0 }; let mk = (id, ph.to_bits()); if let Some(t) = memo.get(&mk) { return Some(t.clone()); } let lp = g.out.b("loop", 0.0) && g.frames() > 1; let p = &n.props; let sp = p.spec();
        let hk = (Self::sub_hash(pr, g, id, 0) ^ (lp as u64), ph.to_bits(), size); self.tick += 1; if let Some(e) = self.keep.get_mut(&hk) { e.1 = self.tick; let t = e.0.clone(); memo.insert(mk, t.clone()); return Some(t); }
        let ek = (g.id.clone(), id); let pipe = match self.pipe(p) { Ok(x) => { self.errors.remove(&ek); x } Err(e) => { self.errors.insert(ek, e); return None; } };
        let out = match sp.id {
            "t.time" => { let k = p.n("remap", ph).at(ph); let s = g.input(id, 0)?; self.eval(enc, pr, g, s, k, size, host, memo, depth + 1)? }
            "t.echo" => { let s = g.input(id, 0)?; let k = p.i("samples", 0.0).clamp(2, 24) as u32; let span = p.f("span", ph); let mut prev = None; for i in 0..k { let q = ph - span * (1.0 - (i + 1) as f32 / k as f32); let q = if lp { q.rem_euclid(1.0) } else { q.max(0.0) }; let a = self.eval(enc, pr, g, s, q, size, host, memo, depth + 1); let r = self.run(enc, p, &pipe, ph, lp, size, (i, k), &[a], prev.as_ref()); prev = Some(r); } prev? }
            _ => {
                let mut inp: Vec<Option<Arc<Tex>>> = vec![]; match sp.id {
                    "t.image" => inp.push(self.image(pr, p.s("image"))), "t.sagoma" | "t.testo" => inp.push(Some(self.sagoma(p, ph, size))), "t.render" => { let q = p.clone(); inp.push(host.effect_frame(p.s("effect"), &q, ph, size)) }
                    "t.fluid" => { if let Some((a, b)) = host.sim_frame(p.s("sim"), ph, lp) { if let Some((b, w)) = b { let mix = Props::new("t.mix").with("amount", w); let mp = self.pipe(&mix).ok()?; let m = self.run(enc, &mix, &mp, 0.0, false, size, (0, 1), &[Some(a), Some(b)], None); inp.push(Some(m)); } else { inp.push(Some(a)); } } else { inp.push(None) } }
                    _ => for s in 0..sp.inputs.len().min(4) { inp.push(match g.input(id, s) { Some(f) => self.eval(enc, pr, g, f, ph, size, host, memo, depth + 1), None => None }); } }
                let np = match sp.passes { Passes::One => 1, Passes::Fixed(k) => k, Passes::Blur => 2, Passes::Jfa => 32 - (size - 1).leading_zeros() + 2, Passes::Steps => p.i("steps", ph).max(1) as u32 }; let mut prev = None; for i in 0..np { let r = self.run(enc, p, &pipe, ph, lp, size, (i, np), &inp, prev.as_ref()); prev = Some(r); } prev?
            }
        };
        memo.insert(mk, out.clone()); let bytes: usize = self.keep.iter().map(|k| (k.0 .2 * k.0 .2 * 8) as usize).sum(); if bytes > 220_000_000 { let mut v: Vec<u64> = self.keep.values().map(|x| x.1).collect(); v.sort(); let m = v[v.len() / 2]; self.keep.retain(|_, x| x.1 > m); } if !Self::dep_time(g, id, 0) || size <= 128 { self.keep.insert(hk, (out.clone(), self.tick)); } Some(out)
    }
    /// `est`: pixel di bordo ripetuti oltre il disegno, su ogni lato.
    fn blit(&self, enc: &mut wgpu::CommandEncoder, s: &Tex, dst: &wgpu::TextureView, off: (u32, u32), size: u32, white: bool, est: u32) { let (off, size) = ((off.0 - est, off.1 - est), size + 2 * est); let ub = self.g.uni(&[off.0 as i32, off.1 as i32, size as i32, size as i32, white as i32, est as i32, 0, 0]); let bg = self.g.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.copy.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&s.view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(dst) }, wgpu::BindGroupEntry { binding: 2, resource: ub.as_entire_binding() }] }); let mut c = enc.begin_compute_pass(&Default::default()); c.set_pipeline(&self.copy); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), 1); }
    fn two(&self, enc: &mut wgpu::CommandEncoder, p: &wgpu::ComputePipeline, a: &wgpu::TextureView, b: &wgpu::TextureView, w: u32) { let bg = self.g.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) }] }); let mut c = enc.begin_compute_pass(&Default::default()); c.set_pipeline(p); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(w.div_ceil(8), w.div_ceil(8), 1); }
    /// Cuoce l'intero grafo: una texture o un atlante flipbook, più le mappe PBR se richieste.
    pub fn bake(&mut self, pr: &Project, g: &Graph, host: &mut dyn Host) -> Option<Atlas> {
        let hash = Self::graph_hash(pr, g); let o = g.out_id()?; let size = g.size(); let (cx, cy) = g.grid(); let nf = cx * cy; let cell = size / cx; let (pad, est) = g.bordo(); let inner = cell - 2 * pad; let use_ = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST; let f8 = wgpu::TextureFormat::Rgba8Unorm;
        let mut one = |me: &mut Self, slot: Option<usize>, kind: &str| -> Option<Tex> {
            let raw = me.g.tex2d(size, size, f8, use_, 1, 1); let rv = raw.create_view(&Default::default()); let step = if inner >= 512 { 1 } else { 8 }; let mut i = 0;
            while i < nf { let mut enc = me.g.enc(); for _ in 0..step { if i >= nf { break; } let mut memo = HashMap::new(); let ph = g.phase(i); let t = match slot { None => me.eval(&mut enc, pr, g, o, ph, inner, host, &mut memo, 0), Some(s) => match g.input(o, s) { Some(f) => { let t = me.eval(&mut enc, pr, g, f, ph, inner, host, &mut memo, 0); if kind == "normal" { let q = Props::new("t.normal").with("strength", g.node(o)?.props.f("normal_strength", 0.0)); let pp = me.pipe(&q).ok()?; Some(me.run(&mut enc, &q, &pp, 0.0, false, inner, (0, 1), &[t], None)) } else { t } } None => { let n = &g.node(o)?.props; let c = match kind { "roughness" => glam::Vec3::splat(n.f("roughness", 0.0)), "metalness" => glam::Vec3::splat(n.f("metalness", 0.0)), "normal" => glam::vec3(0.5, 0.5, 1.0), _ => return None }; let q = Props::new("t.color").with("color", c); let pp = me.pipe(&q).ok()?; Some(me.run(&mut enc, &q, &pp, 0.0, false, inner, (0, 1), &[], None)) } } }; if let Some(t) = t { me.blit(&mut enc, &t, &rv, ((i % cx) * cell + pad, (i / cx) * cell + pad), inner, slot.is_none() && g.out.b("white_rgb", 0.0), est); } i += 1; } me.g.q.submit([enc.finish()]); }
            let mips = 32 - size.leading_zeros(); let tex = me.g.tex2d(size, size, f8, use_, mips, 1); let mv = |l: u32| tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() }); let mut enc = me.g.enc(); if slot.is_none() && g.out.b("bleed", 0.0) { me.two(&mut enc, &me.bleed, &rv, &mv(0), size); } else { enc.copy_texture_to_texture(raw.as_image_copy(), tex.as_image_copy(), wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 }); } for l in 1..mips { me.two(&mut enc, &me.mip, &mv(l - 1), &mv(l), (size >> l).max(1)); } me.g.q.submit([enc.finish()]);
            let view = tex.create_view(&wgpu::TextureViewDescriptor { mip_level_count: Some(if nf > 1 { mips.saturating_sub(3).max(1) } else { mips }), ..Default::default() }); Some(Tex { tex, view, w: size, h: size })
        };
        let tex = one(self, None, "color")?; let mut maps = vec![]; if g.out.s("maps") == "pbr" { for (s, k) in [(2, "normal"), (3, "roughness"), (4, "metalness"), (5, "emissive")] { if let Some(t) = one(self, Some(s), k) { maps.push((k, t)); } } } Some(Atlas { tex, grid: (cx, cy), pixel: g.out.b("pixel", 0.0), hash, maps })
    }
}
/// Quanto il disegno è opaco lungo il perimetro delle celle (0..255): sopra poche unità si vede un taglio netto attorno alla particella.
pub fn taglio(px: &[u8], g: &Graph) -> u8 {
    let (w, (gx, gy)) = (g.size(), g.grid()); let (cw, ch) = (w / gx.max(1), w / gy.max(1)); let pad = g.bordo().0; if cw < 8 + 2 * pad || ch < 8 + 2 * pad { return 0; }
    let a = |x: u32, y: u32| px.get(((y * w + x) * 4 + 3) as usize).copied().unwrap_or(0); let mut conta = [0u32; 256]; let (x1, y1) = (cw - 1 - pad, ch - 1 - pad);
    for r in 0..gy { for c in 0..gx { let (x0, y0) = (c * cw, r * ch); for i in pad..=x1 { conta[a(x0 + i, y0 + pad) as usize] += 1; conta[a(x0 + i, y0 + y1) as usize] += 1; } for i in pad..=y1 { conta[a(x0 + pad, y0 + i) as usize] += 1; conta[a(x0 + x1, y0 + i) as usize] += 1; } } }
    // i punti isolati non contano: serve almeno una decina di pixel
    let mut s = 0; for v in (0..256).rev() { s += conta[v]; if s >= 10 { return v as u8; } } 0
}
