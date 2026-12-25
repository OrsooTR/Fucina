//! Stato condiviso tra interfaccia, server MCP e ponte verso Studio.
use crate::engine::Engine;
use crate::render::Orbit;
use crate::tex::TexEngine;
use fucina_core::poli::{Modo, Poli, Scelta};
use fucina_core::{export, project::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as J};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Space { Effect, Texture, Mesh, Fluid, Anim, Export, Library }
#[derive(Clone, Debug)]
pub struct View { pub space: Space, pub effect: String, pub layer: Option<u32>, pub graph: String, pub node: Option<u32>, pub mesh: String, pub sim: String, pub clip: String, pub joint: String, pub t: f32, pub playing: bool, pub looping: bool, pub speed: f32, pub orbit: Orbit }
impl Default for View { fn default() -> Self { View { space: Space::Effect, effect: String::new(), layer: None, graph: String::new(), node: None, mesh: String::new(), sim: String::new(), clip: String::new(), joint: "RightUpperArm".into(), t: 0.0, playing: true, looping: true, speed: 1.0, orbit: Orbit::default() } } }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config { pub port: u16, pub token: String, pub creator_id: u64, pub creator_type: String, pub publish: bool, pub recent: Vec<String>, pub assets: BTreeMap<String, u64>, pub ui_scale: f32,
    /// dettaglio con cui un effetto parte per Roblox: 1 intero, meno = più leggero
    pub quality: f32,
    /// Blender scelto a mano, quando non basta quello trovato da solo
    pub blender: String }
impl Default for Config { fn default() -> Self { let mut s = std::collections::hash_map::RandomState::new(); use std::hash::BuildHasher; let mut t = String::new(); for i in 0..2 { t += &format!("{:016x}", s.hash_one((i, std::time::SystemTime::now()))); s = Default::default(); } Config { port: 7825, token: t, creator_id: 0, creator_type: "User".into(), publish: false, recent: vec![], assets: BTreeMap::new(), ui_scale: 1.0, quality: 1.0, blender: String::new() } } }
pub fn config_dir() -> PathBuf { if let Ok(d) = std::env::var("FUCINA_HOME") { return d.into(); } let b = if cfg!(windows) { std::env::var("APPDATA").map(PathBuf::from).ok() } else { std::env::var("HOME").map(|h| PathBuf::from(h).join(".config")).ok() }; b.unwrap_or_else(|| ".".into()).join("Fucina") }
impl Config { pub fn load() -> Config { let c: Config = std::fs::read_to_string(config_dir().join("config.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); c.save(); c } pub fn save(&self) { let _ = std::fs::create_dir_all(config_dir()); let _ = std::fs::write(config_dir().join("config.json"), serde_json::to_string_pretty(self).unwrap()); } }

/// Cosa è scelto nel modello a mano: lo condividono l'interfaccia e Claude, così ognuno vede ciò che ha scelto l'altro.
#[derive(Clone, Debug, Default)]
pub struct Mani { pub id: String, pub s: Scelta, pub modo: Modo, di: Option<Arc<Poli>> }
impl Mani {
    /// Modello aperto, con la selezione rimessa in regola se nel frattempo è cambiato (annulla, un altro comando).
    pub fn su(&mut self, pr: &Project, id: &str) -> Option<Arc<Poli>> { let p = pr.mesh(id).filter(|m| m.editabile())?.poly.clone()?; if self.id != id { *self = Mani { id: id.into(), modo: self.modo, ..Default::default() }; } if self.di.as_ref().is_none_or(|d| !Arc::ptr_eq(d, &p)) { let r = p.rete(); let (nv, nf) = (p.v.len() as u32, p.f.len() as u32); self.s.v.retain(|i| *i < nv); self.s.e.retain(|e| r.e.contains_key(e)); self.s.f.retain(|i| *i < nf); self.s = self.s.in_modo(&p, self.modo); self.di = Some(p.clone()); } Some(p) }
    /// Registra il modello appena scritto e la selezione che ne risulta.
    pub fn scrivi(&mut self, pr: &mut Project, p: Arc<Poli>, s: Scelta) { if let Some(m) = pr.mesh_mut(&self.id) { m.poly = Some(p.clone()); } self.s = s; self.di = Some(p); }
}
#[derive(Default)]
pub struct Studio { pub jobs: VecDeque<J>, pub results: HashMap<u64, J>, pub last: Option<Instant>, pub place: String, pub blobs: HashMap<String, Arc<String>>, pub progress: String, pub next: u64, pub pending: Option<u64>, pub warnings: Vec<String>, pub places: HashMap<String, Instant>, pub target: Option<String> }
impl Studio { pub fn connected(&self) -> bool { self.last.is_some_and(|t| t.elapsed().as_secs() < 25) } }

pub struct Core { pub pr: Project, pub rev: u64, pub path: Option<PathBuf>, pub dirty: bool, undo: Vec<Arc<Project>>, redo: Vec<Arc<Project>>, snap: Arc<Project>, pub eng: Engine, pub view: View, pub studio: Studio, pub cfg: Config, pub log: VecDeque<(bool, String)>, pub quit: bool, pub gui: bool, pub shot: Shot, pub logged: u64, pub wake: Option<egui::Context>, pub banco: crate::libreria::Banco, pub sue: crate::libreria::Sue, pub mani: Mani, pub ble: crate::blender::Ponte }
#[derive(Default)]
pub enum Shot { #[default] None, Want, Asked, Done(u32, u32, Vec<u8>) }
pub type Shared = Arc<Mutex<Core>>;
pub const RUNTIME: &str = include_str!("../../../studio/Player.luau");
pub const PLUGIN: &str = include_str!("../../../studio/Plugin.luau");

impl Core {
    pub fn new(eng: Engine) -> Core { let mut c = Core { pr: Project::default(), rev: 0, path: None, dirty: false, undo: vec![], redo: vec![], snap: Arc::new(Project::default()), eng, view: View::default(), studio: Studio::default(), cfg: Config::load(), log: VecDeque::new(), quit: false, gui: false, shot: Shot::None, logged: 0, wake: None, banco: Default::default(), sue: crate::libreria::Sue::load(), mani: Mani::default(), ble: Default::default() }; c.starter(); c }
    fn starter(&mut self) { self.pr = Project { name: "Nuovo progetto".into(), ..Default::default() }; self.add_preset("slash", None); self.snap = Arc::new(self.pr.clone()); self.undo.clear(); self.redo.clear(); self.dirty = false; self.path = None; }
    pub fn new_project(&mut self, empty: bool) { self.mani = Mani::default(); self.eng.atlas.clear(); if empty { self.pr = Project { name: "Nuovo progetto".into(), ..Default::default() }; self.pr.effects.push(Effect::new("effetto", "Effetto", 1.5)); self.snap = Arc::new(self.pr.clone()); self.undo.clear(); self.redo.clear(); self.path = None; self.dirty = false; } else { self.starter(); } self.view = View { orbit: self.view.orbit, ..Default::default() }; self.fix_view(); self.touch(); self.dirty = false; }
    pub fn say(&mut self, s: impl Into<String>) { self.logged += 1; self.log.push_back((false, s.into())); if self.log.len() > 200 { self.log.pop_front(); } }
    pub fn fail(&mut self, s: impl Into<String>) { let s = s.into(); crate::registro::riga(&s); self.logged += 1; self.log.push_back((true, s)); if self.log.len() > 200 { self.log.pop_front(); } }
    pub fn touch(&mut self) { self.rev += 1; self.dirty = true; }
    /// Chiude una modifica: da qui in poi Annulla torna allo stato precedente.
    pub fn commit(&mut self) { if self.pr != *self.snap { self.undo.push(self.snap.clone()); if self.undo.len() > 200 { self.undo.remove(0); } self.redo.clear(); self.snap = Arc::new(self.pr.clone()); } }
    pub fn undo(&mut self) -> bool { self.commit(); let Some(p) = self.undo.pop() else { return false }; let uid = std::mem::take(&mut self.pr.uid); self.redo.push(self.snap.clone()); self.pr = (*p).clone(); if self.pr.uid.is_empty() { self.pr.uid = uid; } self.snap = p; self.touch(); self.fix_view(); true }
    pub fn redo(&mut self) -> bool { let Some(p) = self.redo.pop() else { return false }; let uid = std::mem::take(&mut self.pr.uid); self.undo.push(self.snap.clone()); self.pr = (*p).clone(); if self.pr.uid.is_empty() { self.pr.uid = uid; } self.snap = p; self.touch(); self.fix_view(); true }
    pub fn can_undo(&self) -> (bool, bool) { (!self.undo.is_empty(), !self.redo.is_empty()) }
    /// Fa in modo che la selezione punti sempre a qualcosa che esiste.
    pub fn fix_view(&mut self) { let v = &mut self.view; let p = &self.pr; macro_rules! f { ($a:ident, $b:ident, $c:ident) => { if p.$b(&v.$a).is_none() { v.$a = p.$c.first().map(|x| x.id.clone()).unwrap_or_default(); } }; } f!(effect, effect, effects); f!(graph, graph, graphs); f!(mesh, mesh, meshes); f!(sim, sim, sims); f!(clip, clip, clips); if let Some(l) = v.layer { if p.effect(&v.effect).and_then(|e| e.layer(l)).is_none() { v.layer = None; } } if let Some(n) = v.node { if p.graph(&v.graph).and_then(|g| g.node(n)).is_none() { v.node = None; } } }
    pub fn add_preset(&mut self, id: &str, pal: Option<usize>) -> Option<String> { let p = fucina_core::presets::build(id, pal)?; let e = self.pr.merge(p); if let Some(e) = &e { self.view.effect = e.clone(); self.view.layer = None; self.view.t = 0.0; } self.fix_view(); self.touch(); e }
    pub fn save(&mut self, p: Option<&Path>) -> Result<PathBuf, String> { let mut f = p.map(|p| p.to_path_buf()).or(self.path.clone()).ok_or("scegli dove salvare")?; if f.extension().is_none() { f.set_extension("fucina"); } self.pr.name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); let tmp = f.with_extension("fucina.tmp"); std::fs::write(&tmp, self.pr.save()).map_err(|e| format!("non riesco a salvare: {e}"))?; std::fs::rename(&tmp, &f).map_err(|e| format!("non riesco a salvare: {e}"))?; self.path = Some(f.clone()); self.dirty = false; self.recent(&f); self.say(format!("Salvato in {}", f.display())); Ok(f) }
    pub fn open(&mut self, f: &Path) -> Result<(), String> { let s = std::fs::read_to_string(f).map_err(|e| format!("non riesco ad aprire {}: {e}", f.display()))?; let p = Project::load(&s)?; self.mani = Mani::default(); self.eng.atlas.clear(); self.pr = p; self.snap = Arc::new(self.pr.clone()); self.undo.clear(); self.redo.clear(); self.view = View { orbit: self.view.orbit, ..Default::default() }; self.fix_view(); self.path = Some(f.into()); self.touch(); self.dirty = false; self.recent(f); for b in self.pr.broken() { self.fail(b); } Ok(()) }
    fn recent(&mut self, f: &Path) { let s = f.display().to_string(); self.cfg.recent.retain(|x| *x != s); self.cfg.recent.insert(0, s); self.cfg.recent.truncate(10); self.cfg.save(); }
    /// Apre un'immagine, un modello 3D o un altro progetto. Con `effetto`, i modelli diventano livelli di quell'effetto, ognuno al suo posto.
    pub fn import(&mut self, f: &Path, effetto: Option<&str>) -> Result<String, String> {
        let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("import".into()); let intero = f.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); let b = std::fs::read(f).map_err(|e| format!("non riesco a leggere {intero}: {e}"))?;
        match ext.as_str() {
            "png" | "jpg" | "jpeg" => { let p = crate::blender::in_png(&b).ok_or_else(|| format!("{intero} non è un'immagine leggibile"))?; let (id, _) = fucina_core::scambio::immagine(&mut self.pr, &name, "", &p)?; self.touch(); self.say(format!("Importato {intero}")); Ok(id) }
            "obj" => { let m = fucina_core::mesh::parse_obj(&String::from_utf8_lossy(&b))?; let p = Poli::da_mesh(&m); let j = json!({"effect": effetto, "objects": [{"name": name, "mesh": fucina_core::scambio::rete_json(&p, 180.0), "loc": [0, 0, 0], "rot": [0, 0, 0, 1], "scale": [1, 1, 1], "mat": {}}]}); let o = self.accogli(&j, &intero)?; Ok(o["objects"][0]["id"].as_str().unwrap_or("").to_string()) }
            "glb" | "gltf" => { let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default(); let c = fucina_core::gltf::leggi(&b, &|n| { let n = Path::new(n); if n.is_absolute() || n.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return None; } std::fs::read(d.join(n)).ok() })?; let mut j = c.pacco(effetto, &crate::blender::in_png); j["clips"] = J::Array(c.clip.iter().cloned().map(|mut k| { if k["name"].as_str().is_none_or(|n| n.is_empty() || n == "Animazione") { k["name"] = json!(name); } k }).collect()); let o = self.accogli(&j, &intero)?; if c.saltate > 0 { self.fail(format!("{intero}: {} parti fatte di punti o linee sono rimaste fuori", c.saltate)); } Ok(o["objects"][0]["id"].as_str().or(o["clips"][0].as_str()).unwrap_or("").to_string()) }
            "fucina" => { let p = Project::load(&String::from_utf8_lossy(&b))?; let e = self.pr.merge(p); self.touch(); self.fix_view(); self.say(format!("Importato {intero}")); Ok(e.unwrap_or_default()) }
            e if crate::blender::CON_BLENDER.contains(&e) => Err(format!("i file .{e} li apre Blender: usa File › Importa")), e => Err(format!("formato .{e} non supportato: usa GLB, GLTF, OBJ, FBX, BLEND, STL, PLY, PNG, JPG o FUCINA")) }
    }
    /// Rig arrivato da Studio: parti, giunture Motor6D e colori del Model selezionato.
    pub fn import_rig(&mut self, j: &J) -> Result<String, String> { let r = fucina_core::rig::Rig::from_studio(j)?; let id = r.name.clone(); fucina_core::rig::Rig::register(r.clone()); self.pr.rigs.retain(|x| x.name != id); self.pr.rigs.push(r); self.say(format!("Rig '{id}' ricevuto da Studio: sceglilo nelle impostazioni della clip")); self.touch(); self.commit(); Ok(id) }
    /// Prepara il pacchetto di un effetto con tutti i dati binari pronti da servire al plugin.
    pub fn package(&mut self, id: &str) -> Result<export::Package, String> {
        use base64::Engine as _; let b64 = base64::engine::general_purpose::STANDARD; if self.pr.effect(id).is_none() { return Err(format!("effetto '{id}' inesistente")); } let pr = export::alleggerisci(&self.pr, id, self.cfg.quality); let e = pr.effect(id).unwrap(); self.eng.ensure_effect(&pr, e, true); let cache = self.eng.cache.clone(); let mut p = export::package(&pr, e, &cache, &|g| TexEngine::graph_hash(&pr, g));
        for (h, g) in &p.images { if self.studio.blobs.contains_key(h) { continue; } let Some(a) = self.eng.atlas.get(g) else { continue }; let t = match h.split_once('-') { Some((_, k)) => a.maps.iter().find(|m| m.0 == k).map(|m| &m.1), None => Some(&a.tex) }; if let Some(t) = t { let px = self.eng.g.read(&t.tex); self.studio.blobs.insert(h.clone(), Arc::new(b64.encode(px))); } }
        for (h, m) in &p.meshes { if !self.studio.blobs.contains_key(h) { self.studio.blobs.insert(h.clone(), Arc::new(b64.encode(export::mesh_blob(m).0))); } }
        if e.layers.iter().any(|l| l.on && l.props.kind == "lightning") { let h = "builtin-line-1"; let mut px = vec![255u8; 64 * 64 * 4]; for (i, c) in px.chunks_mut(4).enumerate() { let u = ((i % 64) as f32 + 0.5) / 32.0 - 1.0; c[3] = ((1.0 - u * u).max(0.0).powf(2.2) * 255.0) as u8; } self.studio.blobs.insert(h.into(), Arc::new(b64.encode(px))); p.json["images"]["#line"] = json!({"hash": h, "name": "Linea morbida", "size": 64, "cols": 1, "rows": 1, "loop": false, "pixel": false, "maps": {}}); p.images.insert(h.into(), "#line".into()); }
        for w in fucina_core::project::Project::broken(&pr) { p.warnings.push(w); } Ok(p)
    }
    pub fn send(&mut self, id: &str, publish: bool, preview: bool) -> Result<u64, String> { let p = self.package(id)?; let title = p.json["title"].clone(); let hash = export::hash_str(p.json.to_string().as_bytes()); let ch = export::hash_str(p.json["clip"].to_string().as_bytes()); self.studio.warnings = p.warnings; let assets: BTreeMap<&String, &u64> = self.cfg.assets.iter().filter(|(h, _)| p.images.contains_key(*h) || p.meshes.contains_key(*h) || **h == ch).collect(); let mut j = json!({"kind": "build", "title": title, "package": p.json, "publish": publish, "preview": preview, "assets": assets, "hash": hash, "clipHash": ch, "runtimeHash": export::hash_str(RUNTIME.as_bytes())}); if self.cfg.creator_id > 0 { j["creator"] = json!({"id": self.cfg.creator_id, "type": self.cfg.creator_type}); } Ok(self.job(j)) }
    pub fn job(&mut self, mut j: J) -> u64 { let s = &mut self.studio; s.next += 1; j["id"] = json!(s.next); s.pending = Some(s.next); s.progress = "In attesa di Studio".into(); s.jobs.push_back(j); s.next }
    pub fn plugin_source(&self) -> String { PLUGIN.replace("__PORT__", &self.cfg.port.to_string()).replace("__TOKEN__", &self.cfg.token) }
    fn cartella_plugin() -> Result<PathBuf, String> { Ok(if cfg!(windows) { PathBuf::from(std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA non trovata")?).join("Roblox").join("Plugins") } else { config_dir().join("Plugins") }) }
    /// Il plugin già installato segue la versione dell'app (e la sua porta). Se non c'è, non si mette da solo.
    pub fn aggiorna_plugin(&mut self) { let Ok(d) = Self::cartella_plugin() else { return }; let f = d.join("Fucina.lua"); let Ok(v) = std::fs::read_to_string(&f) else { return }; let n = self.plugin_source(); if v != n && std::fs::write(&f, n).is_ok() { self.say("Plugin di Studio aggiornato: riavvia Studio se è aperto"); } }
    pub fn install_plugin(&mut self) -> Result<PathBuf, String> { let d = Self::cartella_plugin()?; std::fs::create_dir_all(&d).map_err(|e| e.to_string())?; let f = d.join("Fucina.lua"); std::fs::write(&f, self.plugin_source()).map_err(|e| e.to_string())?; self.say(format!("Plugin installato in {}", f.display())); Ok(f) }
    pub fn export_files(&mut self, id: &str, dir: &Path) -> Result<Vec<String>, String> {
        let p = self.package(id)?; let d = dir.join(p.json["name"].as_str().unwrap_or("effetto")); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?; let mut o = vec![]; let mut put = |n: String, b: Vec<u8>| -> Result<(), String> { std::fs::write(d.join(&n), b).map_err(|e| e.to_string())?; o.push(d.join(n).display().to_string()); Ok(()) };
        for (h, g) in &p.images { let Some(a) = self.eng.atlas.get(g) else { continue }; let (n, t) = match h.split_once('-') { Some((_, k)) => (format!("{g}_{k}.png"), a.maps.iter().find(|m| m.0 == k).map(|m| &m.1)), None => (format!("{g}.png"), Some(&a.tex)) }; if let Some(t) = t { put(n, crate::gpu::png(t.w, t.h, &self.eng.g.read(&t.tex)))?; } } for (h, m) in &p.meshes { let n = slug(p.json["meshes"][h]["name"].as_str().unwrap_or("mesh")); put(format!("{n}_{}.obj", &h[..4]), fucina_core::mesh::to_obj(m, &n).into_bytes())?; } put("effetto.json".into(), serde_json::to_vec_pretty(&p.json).unwrap())?; put("Player.luau".into(), RUNTIME.as_bytes().to_vec())?; Ok(o)
    }
}
