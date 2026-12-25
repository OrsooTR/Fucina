//! Gabbia di un modello disegnata sopra la scena: facce scelte, spigoli, vertici. Profondità propria, così il lato nascosto si vede appena o per niente.
use crate::gpu::*;
use crate::render::{Orbit, OUT};
use bytemuck::{Pod, Zeroable};
use fucina_core::poli::{Modo, Poli, Scelta};
use glam::*;

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] pub struct Tri { p: Vec3, c: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] pub struct Linea { a: Vec3, w: f32, b: Vec3, z: f32, c: [f32; 4], c1: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] pub struct Punto { p: Vec3, w: f32, c: [f32; 4] }
/// Ciò che si disegna in un fotogramma, nello spazio del modello. `copre` sono i triangoli che nascondono quello che sta dietro.
#[derive(Default, Clone)]
pub struct Traccia { pub copre: Vec<Vec3>, pub tri: Vec<Tri>, pub linee: Vec<Linea>, pub punti: Vec<Punto>, pub raggi_x: bool }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)] struct Un { vp: Mat4, m: Mat4, eye: Vec4, k: Vec4 }
const DEP: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

impl Traccia {
    pub fn tri(&mut self, t: [Vec3; 3], c: [f32; 4]) { self.tri.extend(t.map(|p| Tri { p, c })); }
    pub fn linea(&mut self, a: Vec3, b: Vec3, w: f32, c: [f32; 4]) { self.linee.push(Linea { a, w, b, z: 0.0, c, c1: c }); }
    pub fn sfumata(&mut self, a: Vec3, b: Vec3, w: f32, c: [f32; 4], c1: [f32; 4]) { self.linee.push(Linea { a, w, b, z: 0.0, c, c1 }); }
    pub fn punto(&mut self, p: Vec3, w: f32, c: [f32; 4]) { self.punti.push(Punto { p, w, c }); }
    /// Gabbia di un modello con la selezione accesa. `px` = punti dello schermo per unità dell'interfaccia.
    pub fn gabbia(&mut self, p: &Poli, s: &Scelta, m: Modo, px: f32) {
        const CALDO: [f32; 4] = [1.0, 0.56, 0.16, 1.0]; const FILO: [f32; 4] = [0.05, 0.06, 0.09, 0.62]; const VIVO: [f32; 4] = [0.25, 0.75, 1.0, 1.0];
        for i in 0..p.f.len() as u32 { let f = &p.f[i as usize]; for t in p.triangoli(i) { let q = t.map(|j| p.v[f.v[j] as usize]); self.copre.extend(q); if s.f.contains(&i) { self.tri(q, [1.0, 0.5, 0.1, if m == Modo::Facce { 0.38 } else { 0.16 }]); } } } let n = p.f.len(); let (fw, sw) = (if n > 2500 { 0.8 } else { 1.15 } * px, 2.3 * px); let mut viste: std::collections::HashSet<(u32, u32)> = Default::default();
        for f in &p.f { for k in 0..f.v.len() { let (a, b) = (f.v[k], f.v[(k + 1) % f.v.len()]); let e = if a < b { (a, b) } else { (b, a) }; if !viste.insert(e) { continue; } let (pa, pb) = (p.v[e.0 as usize], p.v[e.1 as usize]); if s.e.contains(&e) { self.linea(pa, pb, sw, CALDO); } else if m == Modo::Vertici && (s.v.contains(&e.0) || s.v.contains(&e.1)) { let c = |v: u32| if s.v.contains(&v) { CALDO } else { FILO }; self.sfumata(pa, pb, fw * 1.4, c(e.0), c(e.1)); } else if p.vivi.contains(&e) { self.linea(pa, pb, fw * 1.5, VIVO); } else { self.linea(pa, pb, fw, FILO); } } }
        if m == Modo::Vertici { let r = if p.v.len() > 1500 { 4.5 } else { 6.5 } * px; for (i, q) in p.v.iter().enumerate() { let on = s.v.contains(&(i as u32)); self.punto(*q, if on { r * 1.25 } else { r }, if on { CALDO } else { [0.86, 0.89, 0.95, 1.0] }); } } if m == Modo::Facce && n < 1500 { for i in 0..n as u32 { let on = s.f.contains(&i); self.punto(p.centro(i), (if on { 5.0 } else { 3.6 }) * px, if on { CALDO } else { [0.75, 0.79, 0.88, 0.75] }); } }
    }
}
pub struct Tracciatore { p: std::collections::HashMap<&'static str, wgpu::RenderPipeline>, bg: wgpu::BindGroupLayout, dep: Option<Tex> }
impl Tracciatore {
    pub fn new(g: &Gpu) -> Tracciatore {
        let d = &g.dev; let sh = g.shader(include_str!("traccia.wgsl")).unwrap(); let bg = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] }); let lay = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bg], push_constant_ranges: &[] });
        let ta = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4]; let la = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4]; let pa = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4]; let da = wgpu::vertex_attr_array![0 => Float32x3]; let vb = |st: u64, a, inst: bool| wgpu::VertexBufferLayout { array_stride: st, step_mode: if inst { wgpu::VertexStepMode::Instance } else { wgpu::VertexStepMode::Vertex }, attributes: a }; let fonde = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let mk = |vs: &str, b: wgpu::VertexBufferLayout, solo: bool, cmp: wgpu::CompareFunction| d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(vs), layout: Some(&lay), vertex: wgpu::VertexState { module: &sh, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[b] }, primitive: Default::default(), depth_stencil: Some(wgpu::DepthStencilState { format: DEP, depth_write_enabled: solo, depth_compare: cmp, stencil: Default::default(), bias: wgpu::DepthBiasState { constant: if solo { 2 } else { 0 }, slope_scale: if solo { 1.5 } else { 0.0 }, clamp: 0.0 } }), multisample: Default::default(), fragment: (!solo).then(|| wgpu::FragmentState { module: &sh, entry_point: Some("fs"), compilation_options: Default::default(), targets: std::slice::from_ref(Box::leak(Box::new(Some(wgpu::ColorTargetState { format: OUT, blend: Some(fonde), write_mask: wgpu::ColorWrites::ALL })))) }), multiview: None, cache: None });
        use wgpu::CompareFunction::*; let mut p = std::collections::HashMap::new(); p.insert("dep", mk("vs_dep", vb(12, &da, false), true, LessEqual)); for (n, c) in [("", LessEqual), ("x", Always)] { let k = |s: &str| -> &'static str { match (s, n) { ("tri", "") => "tri", ("lin", "") => "lin", ("pun", "") => "pun", ("tri", _) => "trix", ("lin", _) => "linx", _ => "punx" } }; p.insert(k("tri"), mk("vs_tri", vb(28, &ta, false), false, c)); p.insert(k("lin"), mk("vs_lin", vb(64, &la, true), false, c)); p.insert(k("pun"), mk("vs_pun", vb(32, &pa, true), false, c)); }
        Tracciatore { p, bg, dep: None }
    }
    /// Disegna sopra `dst`, già pieno. `m` porta il modello nel mondo.
    pub fn disegna(&mut self, g: &Gpu, t: &Traccia, orb: &Orbit, m: Mat4, dst: &Tex) {
        if self.dep.as_ref().is_none_or(|d| d.w != dst.w || d.h != dst.h) { self.dep = Some(g.target(dst.w, dst.h, DEP, wgpu::TextureUsages::RENDER_ATTACHMENT)); } let c = orb.cam(); let vp = orb.vp(&c, orb.fov, dst.w as f32 / dst.h as f32); let un = |op: f32| { let b = g.uni(&[Un { vp, m, eye: c.pos.extend(1.0), k: vec4(dst.w as f32, dst.h as f32, op, 0.0016) }]); g.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bg, entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }] }) }; let (pieno, velo) = (un(1.0), un(if t.raggi_x { 0.34 } else { 0.0 }));
        let vb = wgpu::BufferUsages::VERTEX; let (bc, bt, bl, bp) = (g.buf(&t.copre, vb), g.buf(&t.tri, vb), g.buf(&t.linee, vb), g.buf(&t.punti, vb)); let mut enc = g.enc();
        { let dv = &self.dep.as_ref().unwrap().view; { let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: dv, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), ..Default::default() }); if !t.copre.is_empty() { p.set_pipeline(&self.p["dep"]); p.set_bind_group(0, &pieno, &[]); p.set_vertex_buffer(0, bc.slice(..)); p.draw(0..t.copre.len() as u32, 0..1); } }
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &dst.view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: dv, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            let mut giro = |b: &wgpu::BindGroup, n: [&'static str; 3]| { p.set_bind_group(0, b, &[]); for (n, b, k, inst) in [(n[0], &bt, t.tri.len(), false), (n[1], &bl, t.linee.len(), true), (n[2], &bp, t.punti.len(), true)] { if k == 0 { continue; } p.set_pipeline(&self.p[n]); p.set_vertex_buffer(0, b.slice(..)); if inst { p.draw(0..6, 0..k as u32); } else { p.draw(0..k as u32, 0..1); } } }; if t.raggi_x { giro(&velo, ["trix", "linx", "punx"]); } giro(&pieno, ["tri", "lin", "pun"]); }
        g.q.submit([enc.finish()]);
    }
}
