//! Mette insieme tutto: tiene aggiornati bake e simulazioni e disegna gli effetti.
use crate::fluid::FluidEngine;
use crate::gpu::*;
use crate::render::*;
use crate::tex::*;
use crate::traccia::*;
use fucina_core::eval::*;
use fucina_core::project::*;
use fucina_core::schema::{Kind, Props};
use std::collections::HashMap;
use std::sync::Arc;

pub struct Engine { pub g: Gpu, tex: Option<TexEngine>, pub fluid: FluidEngine, pub ren: Renderer, pub tra: Tracciatore, pub cache: Arc<Cache>, pub atlas: HashMap<String, Atlas>, pub busy: Option<(String, f32)> }
struct HostRef<'a> { fluid: &'a mut FluidEngine, ren: &'a mut Renderer, cache: &'a Cache, atlas: &'a HashMap<String, Atlas>, pr: &'a Project, g: &'a Gpu }
pub fn tex_of<'a>(a: &'a HashMap<String, Atlas>, id: &str) -> Option<TexRef<'a>> { a.get(id).map(|a| TexRef { view: &a.tex.view, grid: a.grid, pixel: a.pixel, size: a.tex.w }) }

impl Host for HostRef<'_> {
    fn sim_frame(&mut self, id: &str, ph: f32, lp: bool) -> Option<(Arc<Tex>, Option<(Arc<Tex>, f32)>)> { self.fluid.frame(id, ph, lp) }
    fn effect_frame(&mut self, eff: &str, p: &Props, ph: f32, size: u32) -> Option<Arc<Tex>> {
        let e = self.pr.effect(eff)?; let t = p.f("t0", 0.0) + (p.f("t1", 0.0) - p.f("t0", 0.0)) * ph; let orb = Orbit { yaw: p.f("yaw", ph), pitch: p.f("pitch", ph), dist: 60.0, target: p.v3("center", ph), fov: 30.0, ortho: Some(p.f("width", ph).max(0.1)) }; let f = eval(&Ctx { proj: self.pr, eff: e, cache: self.cache, cam: orb.cam(), dummy: false }, t);
        let dst = self.g.target(size, size, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC); let mut enc = self.g.enc(); let at = self.atlas; let mut env = self.pr.env.clone(); env.set("bloom", self.pr.env.f("bloom", 0.0) * 0.6); self.ren.render(&mut enc, &f, &orb, &env, &dst, &|id| tex_of(at, id), true); self.g.q.submit([enc.finish()]); Some(Arc::new(dst))
    }
}
/// Texture usate da un effetto.
pub fn effect_graphs(e: &Effect) -> Vec<String> { let mut o: Vec<String> = vec![]; for l in &e.layers { for s in &l.props.spec().params { if matches!(s.kind, Kind::Asset("graph")) { let v = l.props.s(s.name); if !v.is_empty() && !o.iter().any(|x| x == v) { o.push(v.into()); } } } } o }

impl Engine {
    pub fn new(g: Gpu) -> Engine { Engine { tex: Some(TexEngine::new(&g)), fluid: FluidEngine::new(&g), ren: Renderer::new(&g), tra: Tracciatore::new(&g), cache: Arc::new(Cache::default()), atlas: HashMap::new(), busy: None, g } }
    pub fn errors(&self) -> Vec<(String, u32, String)> { self.tex.as_ref().unwrap().errors.iter().map(|(k, v)| (k.0.clone(), k.1, v.clone())).collect() }
    /// Porta una texture allo stato corrente del progetto. Con `block` aspetta anche le simulazioni.
    pub fn ensure(&mut self, pr: &Project, id: &str, block: bool, depth: u32) -> bool {
        let Some(g) = pr.graph(id) else { return true }; if depth > 4 { return true; } let h = TexEngine::graph_hash(pr, g); if self.atlas.get(id).is_some_and(|a| a.hash == h) { return true; } let mut ok = true;
        for n in &g.nodes { match n.props.kind.as_str() { "t.fluid" => if let Some(s) = pr.sim(n.props.s("sim")) { if !self.fluid.is_ready(s) { if block { while self.fluid.bake_some(s, 8) < 1.0 {} } else { let k = self.fluid.bake_some(s, 2); self.busy = Some((format!("Simulo {}", s.name), k)); if k < 1.0 { ok = false; } } } }, "t.render" => if let Some(e) = pr.effect(n.props.s("effect")) { for x in effect_graphs(e) { if x != id { ok &= self.ensure(pr, &x, block, depth + 1); } } }, _ => {} } }
        if !ok { return false; } let mut t = self.tex.take().unwrap(); let a = { let mut host = HostRef { fluid: &mut self.fluid, ren: &mut self.ren, cache: &self.cache, atlas: &self.atlas, pr, g: &self.g }; t.bake(pr, g, &mut host) }; self.tex = Some(t);
        match a { Some(a) => { self.atlas.insert(id.into(), a); } None => { let tx = self.g.upload8(1, 1, &[255, 0, 255, 60], false); self.atlas.insert(id.into(), Atlas { tex: tx, grid: (1, 1), pixel: false, hash: h, maps: vec![] }); } } true
    }
    pub fn ensure_effect(&mut self, pr: &Project, e: &Effect, block: bool) -> bool { self.busy = None; let mut ok = true; for id in effect_graphs(e) { ok &= self.ensure(pr, &id, block, 0); if !ok && !block { break; } } ok }
    /// Valuta un singolo nodo (miniature e anteprima del grafo).
    pub fn node(&mut self, enc: &mut wgpu::CommandEncoder, pr: &Project, g: &Graph, node: u32, ph: f32, size: u32) -> Option<Arc<Tex>> { let mut t = self.tex.take().unwrap(); let r = { let mut host = HostRef { fluid: &mut self.fluid, ren: &mut self.ren, cache: &self.cache, atlas: &self.atlas, pr, g: &self.g }; t.eval(enc, pr, g, node, ph, size, &mut host, &mut HashMap::new(), 0) }; self.tex = Some(t); r }
    /// Valuta tutti i nodi di un grafo condividendo i risultati intermedi (miniature).
    pub fn all_nodes(&mut self, enc: &mut wgpu::CommandEncoder, pr: &Project, g: &Graph, ph: f32, size: u32) -> Vec<(u32, Option<Arc<Tex>>)> { let mut t = self.tex.take().unwrap(); let r = { let mut host = HostRef { fluid: &mut self.fluid, ren: &mut self.ren, cache: &self.cache, atlas: &self.atlas, pr, g: &self.g }; let mut memo = HashMap::new(); g.nodes.iter().map(|n| (n.id, t.eval(enc, pr, g, n.id, ph, size, &mut host, &mut memo, 0))).collect() }; self.tex = Some(t); r }
    pub fn draw(&mut self, pr: &Project, e: &Effect, t: f32, orb: &Orbit, dst: &Tex, dummy: bool) -> Frame { let f = eval(&Ctx { proj: pr, eff: e, cache: &self.cache, cam: orb.cam(), dummy }, t); let mut enc = self.g.enc(); let at = &self.atlas; self.ren.render(&mut enc, &f, orb, &pr.env, dst, &|id| tex_of(at, id), false); self.g.q.submit([enc.finish()]); f }
    pub fn out(&self, w: u32, h: u32) -> Tex { self.g.target(w, h, OUT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC) }
    /// Fotogrammi affiancati in un'unica immagine RGBA.
    pub fn sheet(&mut self, pr: &Project, e: &Effect, ts: &[f32], orb: &Orbit, w: u32, h: u32, cols: u32) -> (u32, u32, Vec<u8>) { self.ensure_effect(pr, e, true); let n = ts.len() as u32; let c = cols.clamp(1, n.max(1)); let r = n.div_ceil(c); let mut o = vec![20u8; (c * w * r * h * 4) as usize]; let d = self.out(w, h); for (i, t) in ts.iter().enumerate() { self.draw(pr, e, *t, orb, &d, pr.env.b("show_dummy", 0.0)); let px = self.g.read(&d.tex); let (x, y) = ((i as u32 % c) * w, (i as u32 / c) * h); for k in 0..h { let a = (((y + k) * c * w + x) * 4) as usize; o[a..a + (w * 4) as usize].copy_from_slice(&px[(k * w * 4) as usize..][..(w * 4) as usize]); } } for a in o.chunks_mut(4) { a[3] = 255; } (c * w, r * h, o) }
    pub fn atlas_png(&mut self, pr: &Project, id: &str) -> Option<(u32, Vec<u8>)> { self.ensure(pr, id, true, 0); let a = self.atlas.get(id)?; Some((a.tex.w, self.g.read(&a.tex.tex))) }
}
