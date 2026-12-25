//! Il documento: texture, mesh, fluidi, clip ed effetti. E' tutto JSON leggibile.
use crate::mesh::{self, MeshData};
use crate::poli::Poli;
use crate::rig::Clip;
use crate::schema::Props;
use crate::value::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GNode { pub id: u32, #[serde(flatten)] pub props: Props, #[serde(default)] pub pos: [f32; 2] }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link { pub from: u32, pub to: u32, pub slot: usize }
impl Serialize for Link { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { (self.from, self.to, self.slot).serialize(s) } }
impl<'d> Deserialize<'d> for Link { fn deserialize<D: Deserializer<'d>>(d: D) -> Result<Self, D::Error> { let (from, to, slot) = Deserialize::deserialize(d)?; Ok(Link { from, to, slot }) } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph { pub id: String, pub name: String, pub out: Props, pub nodes: Vec<GNode>, #[serde(default)] pub links: Vec<Link> }
impl Graph {
    pub fn new(id: &str, name: &str) -> Self { Graph { id: id.into(), name: name.into(), out: Props::new("graph"), nodes: vec![GNode { id: 1, props: Props::new("t.out"), pos: [620.0, 160.0] }], links: vec![] } }
    pub fn node(&self, id: u32) -> Option<&GNode> { self.nodes.iter().find(|n| n.id == id) }
    pub fn node_mut(&mut self, id: u32) -> Option<&mut GNode> { self.nodes.iter_mut().find(|n| n.id == id) }
    pub fn out_id(&self) -> Option<u32> { self.nodes.iter().find(|n| n.props.kind == "t.out").map(|n| n.id) }
    pub fn input(&self, to: u32, slot: usize) -> Option<u32> { self.links.iter().find(|l| l.to == to && l.slot == slot).map(|l| l.from) }
    pub fn add(&mut self, props: Props, pos: [f32; 2]) -> u32 { let id = self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1; self.nodes.push(GNode { id, props, pos }); id }
    /// Collega e rifiuta i cicli.
    pub fn link(&mut self, from: u32, to: u32, slot: usize) -> Result<(), String> {
        let Some(n) = self.node(to) else { return Err(format!("nodo {to} inesistente")) }; if self.node(from).is_none() { return Err(format!("nodo {from} inesistente")); }
        if slot >= n.props.spec().inputs.len() { return Err(format!("{} ha solo {} ingressi", n.props.kind, n.props.spec().inputs.len())); }
        if from == to || self.reaches(to, from) { return Err("il collegamento creerebbe un ciclo".into()); }
        self.links.retain(|l| !(l.to == to && l.slot == slot)); self.links.push(Link { from, to, slot }); Ok(())
    }
    fn reaches(&self, a: u32, b: u32) -> bool { let mut st = vec![a]; let mut seen = std::collections::HashSet::new(); while let Some(x) = st.pop() { if x == b { return true; } if seen.insert(x) { st.extend(self.links.iter().filter(|l| l.from == x).map(|l| l.to)); } } false }
    pub fn remove(&mut self, id: u32) { if Some(id) == self.out_id() { return; } self.nodes.retain(|n| n.id != id); self.links.retain(|l| l.from != id && l.to != id); }
    pub fn size(&self) -> u32 { self.out.s("size").parse().unwrap_or(512) }
    /// (colonne, righe) del flipbook
    /// Pixel di bordo attorno a ogni fotogramma del flipbook: (in tutto, quelli che ripetono il disegno). Il resto è trasparente.
    pub fn bordo(&self) -> (u32, u32) { let (c, r) = self.grid(); if c * r < 2 { return (0, 0); } let l = self.size() / c; let e = (self.out.f("extend", 0.0).max(0.0) as u32).min(l / 4); (((l as f32 * self.out.f("padding", 0.0) / 100.0).round() as u32).max(e), e) }
    pub fn grid(&self) -> (u32, u32) { match self.out.s("flipbook") { "2x2" => (2, 2), "4x4" => (4, 4), "8x8" => (8, 8), "5x5" => (5, 5), "6x6" => (6, 6), _ => (1, 1) } }
    pub fn frames(&self) -> u32 { let g = self.grid(); g.0 * g.1 }
    /// Fase 0..1 del fotogramma i
    pub fn phase(&self, i: u32) -> f32 { let n = self.frames(); if n <= 1 { return 0.0; } if self.out.b("loop", 0.0) { i as f32 / n as f32 } else { i as f32 / (n - 1) as f32 } }
    pub fn auto_layout(&mut self) {
        let mut depth: std::collections::HashMap<u32, i32> = Default::default(); let ids: Vec<u32> = self.nodes.iter().map(|n| n.id).collect();
        fn d(g: &Graph, id: u32, m: &mut std::collections::HashMap<u32, i32>, k: i32) { if k > 64 { return; } let e = m.entry(id).or_insert(-1); if *e >= k { return; } *e = k; for l in g.links.iter().filter(|l| l.to == id) { d(g, l.from, m, k + 1); } }
        if let Some(o) = self.out_id() { d(self, o, &mut depth, 0); } let mx = depth.values().copied().max().unwrap_or(0); let mut col: std::collections::HashMap<i32, i32> = Default::default();
        for id in ids { let k = depth.get(&id).copied().unwrap_or(mx + 1); let r = col.entry(k).or_insert(0); let p = [(mx - k) as f32 * 210.0 + 40.0, *r as f32 * 230.0 + 40.0]; *r += 1; self.node_mut(id).unwrap().pos = p; }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modif { #[serde(flatten)] pub props: Props, #[serde(default = "yes")] pub on: bool }
fn yes() -> bool { true }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MeshAsset { pub id: String, pub name: String, pub gen: Props, #[serde(default)] pub mods: Vec<Modif>,
    /// Il modello a poligoni, quando il generatore è g.edit
    #[serde(default, skip_serializing_if = "Option::is_none")] pub poly: Option<Arc<Poli>> }
impl PartialEq for MeshAsset { fn eq(&self, o: &Self) -> bool { self.id == o.id && self.name == o.name && self.gen == o.gen && self.mods == o.mods && match (&self.poly, &o.poly) { (None, None) => true, (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b, _ => false } } }
impl MeshAsset {
    /// Mesh da modellare a mano.
    pub fn modello(id: &str, name: &str, p: Poli) -> Self { MeshAsset { poly: Some(Arc::new(p)), ..MeshAsset::new(id, name, Props::new("g.edit")) } }
    pub fn editabile(&self) -> bool { self.gen.kind == "g.edit" && self.poly.is_some() }
    /// Trasforma questa mesh in un modello a mano. I modificatori accesi fino a `mods` compreso vengono cotti dentro; gli altri restano dal vivo.
    pub fn converti(&mut self, t: f32, proj: &Project, cuoci: bool) { let mut m = self.base(t, proj); if cuoci { for q in std::mem::take(&mut self.mods) { if q.on { mesh::modify(&mut m, &q.props, t); } } } m.sanitize(); let p = Poli::da_mesh(&m); self.gen = Props::new("g.edit"); self.poly = Some(Arc::new(p)); }
    /// La forma prima dei modificatori.
    pub fn base(&self, t: f32, proj: &Project) -> MeshData {
        if self.gen.kind == "g.sequenza" { let Some(b) = proj.blobs.iter().find(|x| x.id == self.gen.s("data")) else { return mesh::box_mesh(glam::Vec3::ONE) }; let mut m = b.fotogramma(self.gen.f("fase", t), self.gen.b("fluida", t)); let k = self.gen.f("scale", t); if k != 1.0 { for p in &mut m.pos { *p *= k; } } return m; }
        if self.gen.kind != "g.edit" { return mesh::generate(&self.gen, t, &|b| proj.blobs.iter().find(|x| x.id == b).map(|x| (*x.mesh).clone())); } let Some(p) = &self.poly else { return Poli::cubo(glam::Vec3::splat(2.0)).mesh(30.0) }; let (sp, liv) = (self.gen.s("specchio"), self.gen.i("suddividi", t).clamp(0, 3) as usize); let a = self.gen.f("angolo", t); if sp == "no" && liv == 0 { return p.mesh(a); }
        let mut q = (**p).clone(); if sp != "no" { let k = match sp { "y" => 1, "z" => 2, _ => 0 }; q.specchia(k, 0.0, Some(true), 1e-3); } let mut liv = liv; while liv > 0 && q.tris() << (2 * liv) > 60000 { liv -= 1; } if liv > 0 { q = q.catmull(liv); } q.mesh(if liv > 0 { a.max(60.0) } else { a })
    }
    pub fn new(id: &str, name: &str, gen: Props) -> Self { MeshAsset { id: id.into(), name: name.into(), gen, mods: vec![], poly: None } }
    pub fn with(mut self, m: Props) -> Self { self.mods.push(Modif { props: m, on: true }); self }
    pub fn animated(&self) -> bool { self.gen.p.values().any(|p| p.animated()) || self.mods.iter().any(|m| m.on && m.props.p.values().any(|p| p.animated())) }
    /// Istanti (0..1) in cui fotografare una mesh che si trasforma: fitti dove cambia in fretta, radi dove è ferma. Con pochi fotogrammi il movimento resta leggibile.
    pub fn fasi(&self, n: usize) -> Vec<f32> {
        if n < 2 { return vec![0.0]; } const N: usize = 120; let mut c = vec![0.0f32; N + 1]; for i in 1..=N { c[i] = 0.3 / N as f32; } let num = |v: Value| -> [f32; 3] { match v { Value::F(x) => [x, 0.0, 0.0], Value::V2(v) => [v.x, v.y, 0.0], Value::V3(v) => v.to_array(), _ => [0.0; 3] } };
        for (k, p) in self.gen.p.iter().chain(self.mods.iter().filter(|m| m.on).flat_map(|m| &m.props.p)) { if !p.animated() { continue; } let v: Vec<[f32; 3]> = (0..=N).map(|i| num(p.at(i as f32 / N as f32))).collect(); let d: Vec<f32> = v.windows(2).map(|w| (0..3).map(|j| (w[1][j] - w[0][j]).abs()).sum()).collect(); let tot: f32 = d.iter().sum(); if tot < 1e-5 { continue; } let peso = if matches!(k.as_str(), "rompe" | "esplode" | "crolla") { 2.2 } else { 1.0 }; for i in 0..N { c[i + 1] += d[i] / tot * peso; } }
        for i in 1..=N { c[i] += c[i - 1]; } let tot = c[N]; let mut o: Vec<f32> = vec![0.0]; let mut i = 0; for k in 1..n - 1 { let z = tot * k as f32 / (n - 1) as f32; while i < N && c[i] < z { i += 1; } let ultimo = (o[k - 1] * N as f32).round() as usize; o.push((i.max(ultimo + 1).min(N - (n - 1 - k))) as f32 / N as f32); } o.push(1.0); o
    }
    pub fn build(&self, t: f32, proj: &Project) -> MeshData { let mut m = self.base(t, proj); for q in &self.mods { if q.on { mesh::modify(&mut m, &q.props, t); } } m.sanitize(); m }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimAsset { pub id: String, pub name: String, pub props: Props, pub sources: Vec<Props> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageAsset { pub id: String, pub name: String, pub w: u32, pub h: u32, pub png: Arc<String> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlobAsset { pub id: String, pub name: String, pub mesh: Arc<MeshData>,
    /// Fotogrammi dopo il primo, per i modelli che si deformano nel tempo (tessuti, fluidi, shape key arrivati da Blender)
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "sequenza")] pub seq: Vec<Arc<MeshData>> }
impl BlobAsset {
    pub fn new(id: &str, name: &str, mesh: MeshData) -> Self { BlobAsset { id: id.into(), name: name.into(), mesh: Arc::new(mesh), seq: vec![] } }
    /// Il modello alla fase 0..1. `fluida`: tra un fotogramma e l'altro si passa gradualmente, quando i vertici sono gli stessi.
    pub fn fotogramma(&self, fase: f32, fluida: bool) -> MeshData {
        let n = self.seq.len(); let q = |i: usize| if i == 0 { &self.mesh } else { &self.seq[i.min(n) - 1] }; let x = fase.clamp(0.0, 1.0) * n as f32; let i = x as usize; let (a, b) = (q(i), q((i + 1).min(n))); let u = x - i as f32; if u < 1e-3 || a.pos.len() != b.pos.len() || a.idx != b.idx || !fluida { return (**if u < 0.5 { a } else { b }).clone(); }
        let mut m = (**a).clone(); for k in 0..m.pos.len() { m.pos[k] = a.pos[k].lerp(b.pos[k], u); m.nrm[k] = a.nrm[k].lerp(b.nrm[k], u).normalize_or(a.nrm[k]); } m
    }
}
/// I fotogrammi si salvano compatti: posizioni a 16 bit dentro il loro ingombro, e ciò che non cambia si scrive una volta sola.
mod sequenza {
    use super::*; use crate::scambio::{b64d, b64e, fj, fl, uj, ul}; use serde_json::{json, Value as J};
    pub fn serialize<S: Serializer>(v: &[Arc<MeshData>], s: S) -> Result<S::Ok, S::Error> {
        let mut o: Vec<J> = vec![]; let mut pr: Option<&Arc<MeshData>> = None; for m in v { let (lo, hi) = m.bounds(); let d = (hi - lo).max(glam::Vec3::splat(1e-6)); let p: Vec<u8> = m.pos.iter().flat_map(|p| ((*p - lo) / d * 65535.0).round().to_array()).flat_map(|x| (x as u16).to_le_bytes()).collect(); let n: Vec<u8> = m.nrm.iter().flat_map(|n| (*n * 127.0).round().to_array()).map(|x| x as i8 as u8).collect(); let mut j = json!({"b": lo.to_array().iter().chain(&d.to_array()).collect::<Vec<_>>(), "p": b64e(&p), "n": b64e(&n)});
            if pr.is_none_or(|q| q.uv != m.uv) { j["u"] = fj(m.uv.iter().flat_map(|u| u.to_array())); } if pr.is_none_or(|q| q.idx != m.idx) { j["i"] = uj(m.idx.iter().copied()); } if pr.is_none_or(|q| q.col != m.col) { j["c"] = if m.col.iter().all(|c| *c == [1.0; 4]) { json!("") } else { fj(m.col.iter().flatten().copied()) }; } pr = Some(m); o.push(j); } o.serialize(s)
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<Arc<MeshData>>, D::Error> {
        let v: Vec<J> = Deserialize::deserialize(d)?; let mut o: Vec<Arc<MeshData>> = vec![]; for j in v { let b: Vec<f32> = j["b"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default(); if b.len() != 6 { return Err(serde::de::Error::custom("fotogramma senza ingombro")); } let (lo, dd) = (glam::Vec3::from_slice(&b), glam::Vec3::from_slice(&b[3..])); let k = |k: &str| j[k].as_str().map(b64d); let pos: Vec<glam::Vec3> = k("p").unwrap_or_default().chunks_exact(6).map(|c| { let q = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]) as f32 / 65535.0; lo + dd * glam::vec3(q(0), q(2), q(4)) }).collect(); let n = pos.len();
            let mut m = MeshData { nrm: k("n").unwrap_or_default().chunks_exact(3).map(|c| glam::vec3(c[0] as i8 as f32, c[1] as i8 as f32, c[2] as i8 as f32).normalize_or(glam::Vec3::Y)).collect(), pos, ..Default::default() }; let pr = o.last(); m.uv = match &j["u"] { J::Null => pr.map(|q| q.uv.clone()).unwrap_or_default(), x => fl(x).chunks_exact(2).map(|c| glam::vec2(c[0], c[1])).collect() }; m.idx = match &j["i"] { J::Null => pr.map(|q| q.idx.clone()).unwrap_or_default(), x => ul(x) }; m.col = match &j["c"] { J::Null => pr.map(|q| q.col.clone()).unwrap_or_default(), x => fl(x).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect() };
            m.nrm.resize(n, glam::Vec3::Y); m.uv.resize(n, glam::Vec2::ZERO); m.col.resize(n, [1.0; 4]); if m.idx.iter().any(|i| *i as usize >= n) { return Err(serde::de::Error::custom("fotogramma con indici fuori posto")); } o.push(Arc::new(m)); } Ok(o)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer { pub id: u32, pub name: String, #[serde(flatten)] pub props: Props, #[serde(default)] pub start: f32, pub dur: f32, #[serde(default = "yes")] pub on: bool, #[serde(default, skip_serializing_if = "Option::is_none")] pub parent: Option<u32>,
    /// Se non vuoto, `start` è relativo a questo marker della clip del personaggio
    #[serde(default, skip_serializing_if = "String::is_empty")] pub sync: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect { pub id: String, pub name: String, pub dur: f32, #[serde(default)] pub looped: bool, pub layers: Vec<Layer> }
impl Effect {
    pub fn new(id: &str, name: &str, dur: f32) -> Self { Effect { id: id.into(), name: name.into(), dur, looped: false, layers: vec![] } }
    pub fn layer(&self, id: u32) -> Option<&Layer> { self.layers.iter().find(|l| l.id == id) }
    pub fn layer_mut(&mut self, id: u32) -> Option<&mut Layer> { self.layers.iter_mut().find(|l| l.id == id) }
    pub fn add(&mut self, name: &str, props: Props, start: f32, dur: f32) -> &mut Layer { let id = self.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1; self.layers.push(Layer { id, name: name.into(), props, start, dur, on: true, parent: None, sync: String::new() }); self.layers.last_mut().unwrap() }
    pub fn rig_layer(&self) -> Option<&Layer> { self.layers.iter().find(|l| l.on && l.props.kind == "rig") }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project { pub fucina: u32, pub name: String, /// identità del progetto: dice a Blender quali oggetti appartengono a questo e non a un altro
    #[serde(default, skip_serializing_if = "String::is_empty")] pub uid: String, pub env: Props, #[serde(default)] pub effects: Vec<Effect>, #[serde(default)] pub graphs: Vec<Graph>, #[serde(default)] pub meshes: Vec<MeshAsset>, #[serde(default)] pub sims: Vec<SimAsset>, #[serde(default)] pub clips: Vec<Clip>, #[serde(default)] pub images: Vec<ImageAsset>, #[serde(default)] pub blobs: Vec<BlobAsset>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub rigs: Vec<crate::rig::Rig> }
impl Default for Project { fn default() -> Self { Project { fucina: 1, name: "Senza titolo".into(), uid: String::new(), env: Props::new("env"), effects: vec![], graphs: vec![], meshes: vec![], sims: vec![], clips: vec![], images: vec![], blobs: vec![], rigs: vec![] } } }
/// JSON a capo e rientrato, ma con gli elenchi di soli numeri (o testi brevi) su una riga: una mesh non diventa un file di centomila righe.
fn scrivi(v: &serde_json::Value, k: usize, o: &mut String) {
    use serde_json::Value as J; // i numeri a 32 bit tornano alla loro forma più corta
    let num = |x: &J| match x.as_f64().filter(|_| x.is_f64()) { Some(f) if (f as f32) as f64 == f => serde_json::to_string(&(f as f32)).unwrap(), _ => x.to_string() }; let a_capo = |o: &mut String, k: usize| { o.push('\n'); for _ in 0..k { o.push_str("  "); } };
    match v { J::Array(a) if a.is_empty() => o.push_str("[]"), J::Array(a) if a.iter().all(|x| !x.is_array() && !x.is_object()) || a.len() < 5 && a.iter().all(|x| x.as_array().is_some_and(|y| y.len() < 5 && y.iter().all(|z| z.is_number()))) => { o.push('['); for (i, x) in a.iter().enumerate() { if i > 0 { o.push(','); } if x.is_array() { scrivi(x, 0, o); } else { o.push_str(&num(x)); } } o.push(']'); } J::Array(a) => { o.push('['); for (i, x) in a.iter().enumerate() { if i > 0 { o.push(','); } a_capo(o, k + 1); scrivi(x, k + 1, o); } a_capo(o, k); o.push(']'); }
        J::Object(m) if m.is_empty() => o.push_str("{}"), J::Object(m) => { o.push('{'); for (i, (n, x)) in m.iter().enumerate() { if i > 0 { o.push(','); } a_capo(o, k + 1); o.push_str(&J::String(n.clone()).to_string()); o.push_str(": "); scrivi(x, k + 1, o); } a_capo(o, k); o.push('}'); } x => o.push_str(&num(x)) }
}
pub fn slug(s: &str) -> String { let mut o: String = s.to_lowercase().chars().map(|c| match c { 'a'..='z' | '0'..='9' => c, 'à' | 'á' => 'a', 'è' | 'é' => 'e', 'ì' => 'i', 'ò' => 'o', 'ù' => 'u', _ => '_' }).collect(); while o.contains("__") { o = o.replace("__", "_"); } let o = o.trim_matches('_').to_string(); if o.is_empty() { "x".into() } else { o } }
macro_rules! find { ($n:ident, $m:ident, $f:ident, $t:ty) => { pub fn $n(&self, id: &str) -> Option<&$t> { self.$f.iter().find(|x| x.id == id) } pub fn $m(&mut self, id: &str) -> Option<&mut $t> { self.$f.iter_mut().find(|x| x.id == id) } }; }
impl Project {
    find!(effect, effect_mut, effects, Effect); find!(graph, graph_mut, graphs, Graph); find!(mesh, mesh_mut, meshes, MeshAsset); find!(sim, sim_mut, sims, SimAsset); find!(clip, clip_mut, clips, Clip); find!(image, image_mut, images, ImageAsset);
    pub fn ids(&self, kind: &str) -> Vec<(String, String)> { macro_rules! l { ($f:ident) => { self.$f.iter().map(|x| (x.id.clone(), x.name.clone())).collect() }; } match kind { "effect" => l!(effects), "graph" => l!(graphs), "mesh" => l!(meshes), "sim" => l!(sims), "clip" => l!(clips), "image" => l!(images), "blob" => l!(blobs), "rig" => [("R15", "R15"), ("R6", "R6")].iter().map(|x| (x.0.to_string(), x.1.to_string())).chain(self.rigs.iter().map(|r| (r.name.clone(), r.name.clone()))).collect(), _ => vec![] } }
    pub fn free_id(&self, kind: &str, name: &str) -> String { let b = slug(name); let ids = self.ids(kind); if !ids.iter().any(|i| i.0 == b) { return b; } (2..).map(|k| format!("{b}_{k}")).find(|c| !ids.iter().any(|i| i.0 == *c)).unwrap() }
    pub fn load(s: &str) -> Result<Project, String> { let p: Project = serde_json::from_str(s).map_err(|e| format!("progetto non leggibile: {e}"))?; p.register_rigs(); Ok(p) }
    pub fn register_rigs(&self) { for r in &self.rigs { crate::rig::Rig::register(r.clone()); } }
    pub fn save(&self) -> String { let mut o = String::new(); scrivi(&serde_json::to_value(self).unwrap(), 0, &mut o); o }
    /// Unisce un altro progetto (preset, libreria): rinomina gli id in conflitto e aggiorna i riferimenti. Restituisce l'id del primo effetto importato.
    pub fn merge(&mut self, o: Project) -> Option<String> { self.merge_mappa(o).0 }
    /// Come merge, ma dice anche quali risorse hanno cambiato nome: (tipo, prima, dopo).
    pub fn merge_mappa(&mut self, mut o: Project) -> (Option<String>, Vec<(&'static str, String, String)>) {
        let mut map: Vec<(&'static str, String, String)> = vec![];
        macro_rules! ren { ($f:ident, $k:literal) => { for x in o.$f.iter_mut() { if let Some(e) = self.$f.iter().find(|e| e.id == x.id) { let mut c = x.clone(); c.name = e.name.clone(); if *e != c || $k == "effect" { let n = self.free_id($k, &x.id); map.push(($k, x.id.clone(), n.clone())); x.id = n; } } } }; }
        ren!(images, "image"); ren!(blobs, "blob"); ren!(sims, "sim"); ren!(graphs, "graph"); ren!(meshes, "mesh"); ren!(clips, "clip"); ren!(effects, "effect");
        let fix = |p: &mut Props| { let sp = p.spec(); for s in &sp.params { if let crate::schema::Kind::Asset(k) = s.kind { if let Some(v) = p.p.get_mut(s.name) { if let Value::S(x) = &mut v.v { if let Some(m) = map.iter().find(|m| m.0 == k && m.1 == *x) { *x = m.2.clone(); } } } } } };
        for g in &mut o.graphs { for n in &mut g.nodes { fix(&mut n.props); } } for m in &mut o.meshes { fix(&mut m.gen); } for e in &mut o.effects { for l in &mut e.layers { fix(&mut l.props); } }
        let first = o.effects.first().map(|e| e.id.clone());
        macro_rules! ext { ($($f:ident),*) => { $(for x in o.$f { if !self.$f.iter().any(|e| e.id == x.id) { self.$f.push(x); } })* }; } ext!(images, blobs, sims, graphs, meshes, clips, effects); for r in o.rigs { if !self.rigs.iter().any(|e| e.name == r.name) { crate::rig::Rig::register(r.clone()); self.rigs.push(r); } } (first, map)
    }
    /// Copia con dentro solo una risorsa e tutto ciò da cui dipende: serve a salvarla da sola o a portarla altrove.
    pub fn estrai(&self, tipo: &'static str, id: &str) -> Project {
        let mut presi: Vec<(&'static str, String)> = vec![(tipo, id.into())]; let mut i = 0;
        while i < presi.len() { let (k, id) = presi[i].clone(); i += 1; let mut vedi = |p: &Props| for s in &p.spec().params { if let crate::schema::Kind::Asset(k) = s.kind { let v = p.s(s.name); if !v.is_empty() && !presi.iter().any(|x| x.0 == k && x.1 == v) { presi.push((k, v.into())); } } };
            match k { "effect" => if let Some(e) = self.effect(&id) { for l in &e.layers { vedi(&l.props); } }, "graph" => if let Some(g) = self.graph(&id) { for n in &g.nodes { vedi(&n.props); } }, "mesh" => if let Some(m) = self.mesh(&id) { vedi(&m.gen); for q in &m.mods { vedi(&q.props); } }, "clip" => if let Some(c) = self.clip(&id) { vedi(&c.props); }, "sim" => if let Some(x) = self.sims.iter().find(|x| x.id == id) { vedi(&x.props); }, _ => {} } }
        let c = |k: &str, id: &str| presi.iter().any(|x| x.0 == k && x.1 == id); let mut o = self.clone(); o.effects.retain(|x| c("effect", &x.id)); o.graphs.retain(|x| c("graph", &x.id)); o.meshes.retain(|x| c("mesh", &x.id)); o.sims.retain(|x| c("sim", &x.id)); o.clips.retain(|x| c("clip", &x.id)); o.images.retain(|x| c("image", &x.id)); o.blobs.retain(|x| c("blob", &x.id));
        // l'effetto chiesto va per primo: chi unisce il progetto riceve il suo identificativo
        if tipo == "effect" { o.effects.sort_by_key(|e| e.id != id); } let usati: Vec<String> = o.effects.iter().flat_map(|e| &e.layers).filter(|l| l.props.kind == "rig").map(|l| l.props.s("rig").to_string()).chain(o.clips.iter().map(|c| c.props.s("rig").to_string())).collect(); o.rigs.retain(|r| usati.contains(&r.name)); o
    }
    /// Riferimenti a risorse che non esistono più.
    pub fn broken(&self) -> Vec<String> { let mut o = vec![]; let mut chk = |w: &str, p: &Props| for s in &p.spec().params { if let crate::schema::Kind::Asset(k) = s.kind { let v = p.s(s.name); if !v.is_empty() && !self.ids(k).iter().any(|i| i.0 == v) { o.push(format!("{w}: {} punta a '{v}' che non esiste", s.name)); } } }; for e in &self.effects { for l in &e.layers { chk(&format!("{}/{}", e.name, l.name), &l.props); } } for g in &self.graphs { for n in &g.nodes { chk(&g.name, &n.props); } } for c in &self.clips { chk(&c.name, &c.props); } o }
}
