//! Libreria nell'app: anteprime, aggiunta al progetto e strumento per Claude. Le anteprime usano un deposito di texture a parte, così non toccano il progetto aperto.
use crate::engine::Engine;
use crate::render::Orbit;
use crate::state::*;
use crate::gpu::Tex;
use crate::tex::Atlas;
use fucina_core::eval::Cache;
use fucina_core::libreria::{self as lib, Tipo};
use fucina_core::presets::Pal;
use fucina_core::project::*;
use fucina_core::schema::Props;
use fucina_core::value::hex;
use glam::vec3;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as J};
use std::collections::HashMap;
use std::sync::Arc;

/// Come vestire una forma 3D: i colori, e se deve muoversi da sola o restare ferma.
#[derive(Clone, Copy)]
pub struct Veste { pub pal: Pal, pub viva: bool,
    /// quanto davanti al personaggio nasce ciò che si aggiunge; None = secondo il tipo di effetto
    pub avanti: Option<f32> }
/// Ciò che serve per disegnare un elemento: il suo progetto, cosa riprodurre, l'inquadratura. Con `tex` si mostra una texture invece di una scena 3D.
pub struct Scena { pub pr: Project, pub eff: Effect, pub orb: Orbit, pub picco: f32, pub fine: f32, pub tex: Option<String>,
    /// gradi al secondo con cui la vista gira da sola: per le forme ferme
    pub gira: f32 }
/// Deposito di texture e mesh a parte: le anteprime non toccano quello del progetto aperto.
#[derive(Default)]
pub struct Banco { atlas: HashMap<String, Atlas>, cache: Arc<Cache> }
impl Banco {
    /// Esegue `f` con il deposito della libreria al posto di quello del progetto.
    pub fn con<R>(&mut self, e: &mut Engine, f: impl FnOnce(&mut Engine) -> R) -> R { if self.atlas.len() > 260 { self.svuota(); } std::mem::swap(&mut e.atlas, &mut self.atlas); std::mem::swap(&mut e.cache, &mut self.cache); let r = f(e); std::mem::swap(&mut e.atlas, &mut self.atlas); std::mem::swap(&mut e.cache, &mut self.cache); r }
    pub fn svuota(&mut self) { self.atlas.clear(); self.cache = Default::default(); }
    /// Una sola immagine nel momento migliore. Delle texture animate calcola solo il fotogramma che serve.
    pub fn miniatura(&mut self, e: &mut Engine, s: &Scena, dst: &Tex) {
        let Some(id) = &s.tex else { return self.disegna(e, s, s.picco, &s.orb, dst) }; self.con(e, |e| { let Some(g) = s.pr.graph(id) else { return }; let Some(o) = g.out_id() else { return }; let n = g.frames(); let i = ((s.picco * 16.0) as u32).min(n - 1); let mut enc = e.g.enc(); let t = e.node(&mut enc, &s.pr, g, o, g.phase(i), 256); if let Some(t) = &t { e.ren.preview(&mut enc, &t.view, dst, [1.0, 1.0, 0.0, 0.0], 0, 7.0); } e.g.q.submit([enc.finish()]); })
    }
    /// Disegna la scena all'istante t. Le texture animate scorrono a 16 fotogrammi al secondo.
    pub fn disegna(&mut self, e: &mut Engine, s: &Scena, t: f32, orb: &Orbit, dst: &Tex) {
        self.con(e, |e| match &s.tex {
            None => { e.ensure_effect(&s.pr, &s.eff, true); let mut o = *orb; o.yaw += t * s.gira; e.draw(&s.pr, &s.eff, t, &o, dst, false); }
            Some(id) => { e.ensure(&s.pr, id, true, 0); if let Some(a) = e.atlas.get(id) { let (gx, gy) = a.grid; let n = (gx * gy).max(1); let f = if n > 1 { (t * 16.0) as u32 % n } else { 0 }; let mut enc = e.g.enc(); e.ren.preview(&mut enc, &a.tex.view, dst, [1.0 / gx as f32, 1.0 / gy as f32, (f % gx) as f32 / gx as f32, (f / gx) as f32 / gy as f32], 0, 7.0); e.g.q.submit([enc.finish()]); } }
        })
    }
}
impl Banco { /// Tutti i fotogrammi di una texture insieme.
    pub fn atlante(&mut self, e: &mut Engine, s: &Scena, dst: &Tex) { let Some(id) = &s.tex else { return }; self.con(e, |e| { e.ensure(&s.pr, id, true, 0); if let Some(a) = e.atlas.get(id) { let mut enc = e.g.enc(); e.ren.preview(&mut enc, &a.tex.view, dst, [1.0, 1.0, 0.0, 0.0], 0, 7.0); e.g.q.submit([enc.finish()]); } }) } }
/// Un elemento salvato dall'utente: una famiglia con i suoi comandi, oppure un pezzo di progetto intero.
#[derive(Clone, Serialize, Deserialize)]
pub struct Sua { pub id: String, pub nome: String, pub tipo: String, #[serde(default)] pub famiglia: String, #[serde(default)] pub comandi: J, #[serde(default)] pub risorsa: String, #[serde(default)] pub progetto: Arc<String> }
/// Preferiti ed elementi propri, in libreria.json nella cartella delle impostazioni.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sue { pub preferiti: std::collections::BTreeSet<String>, pub mie: Vec<Sua>, #[serde(skip)] pub rev: u64 }
impl Sue {
    fn file() -> std::path::PathBuf { config_dir().join("libreria.json") }
    pub fn load() -> Sue { std::fs::read_to_string(Self::file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    pub fn save(&mut self) -> Result<(), String> { self.rev += 1; let _ = std::fs::create_dir_all(config_dir()); let f = Self::file(); let t = f.with_extension("tmp"); std::fs::write(&t, serde_json::to_string(self).unwrap()).and_then(|_| std::fs::rename(&t, &f)).map_err(|e| format!("non riesco a salvare la libreria: {e}")) }
    pub fn preferisci(&mut self, id: &str) -> Result<bool, String> { let on = !self.preferiti.remove(id); if on { self.preferiti.insert(id.into()); } self.save()?; Ok(on) }
    fn libero(&self, nome: &str) -> String { let b = format!("mio/{}", slug(nome)); if !self.mie.iter().any(|x| x.id == b) { return b; } (2..).map(|k| format!("{b}_{k}")).find(|c| !self.mie.iter().any(|x| x.id == *c)).unwrap() }
    pub fn tieni(&mut self, nome: &str, p: &Props) -> Result<String, String> { let f = lib::famiglia(&p.kind).ok_or("famiglia inesistente")?; let id = self.libero(nome); let c: serde_json::Map<String, J> = p.p.iter().map(|(k, v)| (k.clone(), v.to_json())).collect(); self.mie.push(Sua { id: id.clone(), nome: nome.into(), tipo: f.tipo.nome().into(), famiglia: p.kind.clone(), comandi: J::Object(c), risorsa: String::new(), progetto: Default::default() }); self.save()?; Ok(id) }
    /// Salva un effetto, una mesh o una texture del progetto, con tutto ciò che gli serve.
    pub fn tieni_da(&mut self, nome: &str, pr: &Project, tipo: &'static str, id: &str) -> Result<String, String> { let t = match tipo { "effect" => Tipo::Effetto, "mesh" => Tipo::Mesh, "graph" => Tipo::Texture, _ => return Err("si possono salvare effetti, mesh e texture".into()) }; if !pr.ids(tipo).iter().any(|x| x.0 == id) { return Err(format!("'{id}' non esiste")); } let q = pr.estrai(tipo, id); let n = self.libero(nome); self.mie.push(Sua { id: n.clone(), nome: nome.into(), tipo: t.nome().into(), famiglia: String::new(), comandi: J::Null, risorsa: id.into(), progetto: Arc::new(q.save()) }); self.save()?; Ok(n) }
    pub fn mia(&self, id: &str) -> Option<&Sua> { self.mie.iter().find(|x| x.id == id) }
}
impl Sua {
    pub fn tipo(&self) -> Tipo { Tipo::da(&self.tipo).unwrap_or(Tipo::Effetto) }
    pub fn props(&self) -> Option<Props> { lib::famiglia(&self.famiglia)?; let mut p = Props::new(&self.famiglia); if let Some(o) = self.comandi.as_object() { for (k, v) in o { let _ = p.set_json(k, v); } } Some(p) }
    fn apri(&self) -> Option<Project> { Project::load(&self.progetto).ok() }
}
/// Foglio di texture adatto a una forma, con i colori scelti.
fn vestito(pr: &mut Project, gen: &str, pal: Pal) -> String {
    let ruolo = match gen { "g.vetro" => "vetro", "g.rocce" => "roccia", "g.tagli" | "g.crepe" | "g.folgore" => "linea", "g.mezzaluna" => "luna", "g.fendente" | "g.onda" => "striscia", "g.tornado" | "g.curva" => "nastro", "g.nuvola" => "nube", _ => "calda" }; lib::vesti(pr, ruolo, pal)
}
/// Livello pronto per una forma: superficie, texture e luminosità adatte al tipo.
fn livello(pr: &mut Project, gen: &str, mesh: &str, pal: Pal) -> Props { let tx = vestito(pr, gen, pal); let pieno = !matches!(gen, "g.fendente" | "g.onda" | "g.tornado" | "g.curva"); Props::new("mesh").with("mesh", mesh).with("texture", tx.as_str()).with("surface", if pieno { "energia" } else { "decal" }).with("Brightness", if gen == "g.nuvola" { 1.25 } else { 2.2 }).with("DoubleSided", !pieno) }
/// Ambiente notturno uguale per tutte le anteprime.
fn ambiente(pr: &mut Project) { for (k, v) in [("show_dummy", false), ("grid", false), ("show_ground", true)] { pr.env.set(k, v); } pr.env.set("sky", "night"); pr.env.set("ground", hex(0x20264e)); pr.env.set("ambient", 0.5); pr.env.set("sun", 0.6); pr.env.set("bloom", 0.75); }
fn alleggerisci(pr: &mut Project) { for g in &mut pr.graphs { let l = g.size(); let (c, _) = g.grid(); if c > 1 { if l > 1024 { g.out.set("size", "1024"); } } else if l > 256 { g.out.set("size", "256"); } g.out.set("bleed", false); } }
/// Una mesh da sola: inquadrata sulla sua misura, girata in piedi se nasce sdraiata. Restituisce effetto, vista e momento migliore.
fn scena_mesh(pr: &mut Project, id: &str, nome: &str, v: Veste) -> Option<(Effect, Orbit, f32)> {
    let gen = pr.mesh(id)?.gen.kind.clone(); let (lo, hi) = pr.mesh(id)?.build(0.0, pr).bounds(); let mut q = livello(pr, &gen, id, v.pal); let piedi = gen == "g.mezzaluna" || gen == "g.fendente"; if piedi { q.set("rot", [62.0f32, 0.0, 0.0]); }
    let d = if v.viva && !pr.mesh(id)?.animated() { lib::anima(pr.mesh_mut(id)?, &mut q) } else { 10.0 }; let mut e = Effect::new("anteprima", nome, if v.viva { d } else { 4.0 }); e.looped = !v.viva || gen == "g.fiamme"; e.add(nome, q, 0.0, d); pr.env.set("show_ground", false); let c = (lo + hi) * 0.5;
    let picco = match gen.as_str() { "g.onda" => 0.16, "g.fendente" => 0.14, "g.spruzzo" => 0.42, "g.tagli" => 0.24, _ if v.viva => d * 0.34, _ => 0.0 };
    Some((e, Orbit { yaw: 205.0, pitch: if gen == "g.crepe" || gen == "g.onda" { 42.0 } else { 14.0 }, dist: (hi - lo).length() * 1.02 + 0.6, target: if piedi { vec3(0.0, c.z.abs() * 0.8, 0.0) } else { c }, fov: 50.0, ortho: None }, picco))
}
/// Prepara la scena di anteprima. `piccola` alleggerisce le texture per le miniature.
pub fn scena(p: &Props, nome: &str, v: Veste, piccola: bool) -> Option<Scena> {
    let f = lib::famiglia(&p.kind)?; if f.tipo == Tipo::Colori { return None; } let (mut pr, id) = lib::costruisci(p, nome)?; ambiente(&mut pr); let [d, y, yaw, pitch, z] = f.vista;
    let (eff, orb, picco, tex) = match f.tipo {
        Tipo::Mesh => { let (e, o, t) = scena_mesh(&mut pr, &id, nome, v)?; (e, o, t, None) }
        Tipo::Texture => { let n = pr.graph(&id)?.frames() as f32; (Effect::new("anteprima", nome, (n / 16.0).max(1.0)), Orbit::default(), f.picco * n / 16.0, Some(id)) }
        _ => (pr.effect(&id)?.clone(), Orbit { yaw, pitch, dist: d, target: vec3(0.0, y, -z), fov: 50.0, ortho: None }, f.picco, None),
    };
    if piccola { alleggerisci(&mut pr); } let gira = if f.tipo == Tipo::Mesh && !v.viva { 38.0 } else { 0.0 }; let v = |k: &str| if p.spec().param(k).is_some() { p.f(k, 0.0).max(0.05) } else { 1.0 }; let (sc, ve) = (v("scala"), v("velocita")); let mut orb = orb; orb.dist *= sc; orb.target *= sc; let fine = eff.dur; Some(Scena { pr, eff, orb, picco: picco / ve, fine, tex, gira })
}
/// Anteprima di un elemento salvato dall'utente.
pub fn scena_sua(s: &Sua, piccola: bool) -> Option<Scena> {
    if let Some(p) = s.props() { return scena(&p, &s.nome, GHIACCIO, piccola); } let mut pr = s.apri()?; ambiente(&mut pr);
    let r = match s.tipo() { Tipo::Mesh => { let (eff, orb, picco) = scena_mesh(&mut pr, &s.risorsa, &s.nome, Veste { viva: false, ..GHIACCIO })?; Scena { fine: eff.dur, picco, eff, orb, tex: None, gira: 38.0, pr } } Tipo::Texture => { let n = pr.graph(&s.risorsa)?.frames() as f32; Scena { eff: Effect::new("anteprima", &s.nome, (n / 16.0).max(1.0)), orb: Orbit::default(), picco: n / 40.0, fine: (n / 16.0).max(1.0), tex: Some(s.risorsa.clone()), gira: 0.0, pr } } _ => { let eff = pr.effect(&s.risorsa)?.clone(); pr.env.set("show_dummy", eff.rig_layer().is_some()); Scena { fine: eff.dur, picco: eff.dur * 0.3, orb: Orbit::default(), eff, tex: None, gira: 0.0, pr } } };
    let mut r = r; if piccola { alleggerisci(&mut r.pr); } Some(r)
}
/// Colori e movimento chiesti da Claude: `palette` è un elemento, `animated` falso tiene ferma la forma.
fn veste(a: &J) -> Veste { Veste { pal: a["palette"].as_str().and_then(|s| lib::EL.iter().find(|e| e.id == s)).map_or(GHIACCIO.pal, |e| e.p), viva: a["animated"].as_bool().unwrap_or(true), avanti: a["front"].as_f64().map(|x| x as f32) } }
pub const GHIACCIO: Veste = Veste { pal: lib::EL[12].p, viva: true, avanti: None };
/// Applica valori JSON ai comandi di un elemento; cambiando elemento i colori lo seguono.
pub fn regola(p: &mut Props, j: &J) -> Result<(), String> { if let Some(o) = j.as_object() { if let Some(e) = o.get("elemento").and_then(|e| e.as_str()) { if !lib::EL.iter().any(|x| x.id == e) { return Err(format!("elemento '{e}' inesistente: {}", lib::EL.iter().map(|x| x.id).collect::<Vec<_>>().join(", "))); } lib::cambia_elemento(p, e); } for (k, v) in o { if k != "elemento" { p.set_json(k, v)?; } } } Ok(()) }

impl Core {
    /// Aggiunge un elemento al progetto. `dentro`: i livelli entrano nell'effetto aperto a partire da `t`, altrimenti nasce un effetto nuovo.
    pub fn aggiungi(&mut self, p: &Props, nome: &str, dentro: bool, t: f32, v: Veste) -> Result<J, String> {
        let f = lib::famiglia(&p.kind).ok_or("famiglia inesistente")?; if f.tipo == Tipo::Colori { let e = self.view.effect.clone(); return if lib::ritocchi::ricolora(&mut self.pr, &e, lib::pal_di(p)) { self.touch(); Ok(json!({"recolored": e})) } else { Err("apri prima un effetto da ricolorare".into()) }; }
        let (pr, id) = lib::costruisci(p, nome).ok_or("non riesco a costruire l'elemento")?; let v = Veste { avanti: Some(v.avanti.unwrap_or(match f.cat { "Aure" | "Difese" | "Movimento" => 0.0, _ => 7.0 })), ..v }; self.innesta(pr, &id, f.tipo, nome, dentro, t, v)
    }
    /// Aggiunge al progetto un elemento salvato dall'utente.
    pub fn aggiungi_suo(&mut self, id: &str, dentro: bool, t: f32) -> Result<J, String> { let s = self.sue.mia(id).cloned().ok_or("elemento inesistente")?; if let Some(p) = s.props() { return self.aggiungi(&p, &s.nome, dentro, t, GHIACCIO); } let pr = s.apri().ok_or("il file di questo elemento non è leggibile")?; self.innesta(pr, &s.risorsa, s.tipo(), &s.nome, dentro, t, GHIACCIO) }
    #[allow(clippy::too_many_arguments)]
    fn innesta(&mut self, mut pr: Project, id: &str, tipo: Tipo, nome: &str, dentro: bool, t: f32, v: Veste) -> Result<J, String> {
        if tipo == Tipo::Mesh { let g = pr.mesh(id).ok_or("mesh inesistente")?.gen.kind.clone(); let mut q = livello(&mut pr, &g, id, v.pal); if g == "g.mezzaluna" || g == "g.fendente" { q.set("rot", [62.0f32, 0.0, 0.0]); } let d = if v.viva && !pr.mesh(id).unwrap().animated() { lib::anima(pr.mesh_mut(id).unwrap(), &mut q) } else { 1.0 }; let mut e = Effect::new(&slug(nome), nome, d + 0.2); if g == "g.fiamme" && v.viva { e.looped = true; e.dur = d; } e.add(nome, q, 0.0, d); pr.effects.insert(0, e); }
        // un livello vuoto fa da centro: spostandolo si sposta tutto l'effetto
        if let (Some(z), Some(e)) = (v.avanti, pr.effects.first_mut()) { let c = e.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1; let mut figli = 0; for l in &mut e.layers { let p = &l.props; if l.parent.is_none() && p.kind != "rig" && p.spec().param("pos").is_some() && matches!(p.s("attach"), "world" | "") { l.parent = Some(c); figli += 1; } } if figli > 0 { let d = e.dur; e.add("Centro", Props::new("null").with("pos", [0.0f32, 0.0, -z]), 0.0, d); let l = e.layers.pop().unwrap(); e.layers.insert(0, l); } }
        let (nuovo, mappa) = self.pr.merge_mappa(pr); let rin = |k: &str, i: &str| mappa.iter().find(|m| m.0 == k && m.1 == i).map_or(i.to_string(), |m| m.2.clone());
        if tipo == Tipo::Texture { let g = rin("graph", id); self.view.graph = g.clone(); self.touch(); self.fix_view(); return Ok(json!({"graph": g})); } let nuovo = nuovo.ok_or("l'elemento è vuoto")?; let mesh = (tipo == Tipo::Mesh).then(|| rin("mesh", id)); if let Some(m) = &mesh { self.view.mesh = m.clone(); }
        if dentro && self.pr.effect(&self.view.effect).is_some() && self.view.effect != nuovo {
            let k = self.pr.effects.iter().position(|e| e.id == nuovo).unwrap(); let src = self.pr.effects.remove(k); let dst = self.view.effect.clone(); let e = self.pr.effect_mut(&dst).unwrap(); let base = e.layers.iter().map(|l| l.id).max().unwrap_or(0); let rig = e.rig_layer().is_some(); let mut ids = vec![]; for mut l in src.layers { if rig && l.props.kind == "rig" { continue; } l.id += base; l.parent = l.parent.map(|x| x + base); l.start += t; ids.push(l.id); e.dur = e.dur.max(l.start + l.dur); e.layers.push(l); } self.view.layer = ids.first().copied(); self.touch(); self.fix_view(); let mut j = json!({"effect": dst, "layers": ids}); if let Some(m) = mesh { j["mesh"] = json!(m); } return Ok(j);
        }
        self.view.effect = nuovo.clone(); self.view.layer = None; self.view.t = 0.0; self.touch(); self.fix_view(); let mut j = json!({"effect": nuovo}); if let Some(m) = mesh { j["mesh"] = json!(m); } Ok(j)
    }
    /// Mette una texture o una mesh nel livello scelto dell'effetto aperto.
    pub fn usa_nel_livello(&mut self, tipo: &str, id: &str) -> Result<String, String> { let l = self.view.layer.ok_or("scegli prima un livello nello spazio Effetto")?; let e = self.view.effect.clone(); let l = self.pr.effect_mut(&e).and_then(|e| e.layer_mut(l)).ok_or("livello inesistente")?; let k = l.props.spec().params.iter().find(|p| matches!(p.kind, fucina_core::schema::Kind::Asset(a) if a == tipo)).map(|p| p.name).ok_or_else(|| format!("il livello '{}' non usa {}", l.name, if tipo == "mesh" { "mesh" } else { "texture" }))?; l.props.set(k, id); let n = l.name.clone(); self.touch(); Ok(n) }
    pub fn strumento_libreria(&mut self, a: &J) -> Result<crate::ops::Reply, String> {
        let ok = |j: J| Ok(crate::ops::Reply { json: j, images: vec![] }); let tipo = match a["type"].as_str() { Some(s) => Some(Tipo::da(s).ok_or("type: effetti, forme 3d, particelle, texture o colori")?), None => None };
        let di = |a: &J| -> Result<(Props, String), String> { let i = a["id"].as_str().ok_or("manca 'id'")?; let (mut p, n) = match lib::voce(i) { Some(v) => (v.props(), v.nome.clone()), None if lib::famiglia(i).is_some() => (Props::new(i), lib::famiglia(i).unwrap().nome.to_string()), None => match self.sue.mia(i) { Some(m) => (m.props().ok_or_else(|| format!("'{i}' è un pezzo di progetto salvato: si può solo guardare e aggiungere"))?, m.nome.clone()), None => return Err(format!("'{i}' non è nella libreria: usa action search")) } }; regola(&mut p, &a["params"])?; Ok((p, a["name"].as_str().map_or(n, String::from))) };
        match a["action"].as_str().unwrap_or("search") {
            "categories" => ok(json!({"total": lib::voci().len(), "elements": lib::EL.iter().map(|e| e.id).collect::<Vec<_>>(), "types": lib::TIPI.iter().map(|t| json!({"type": t.nome(), "categories": lib::categorie(Some(*t)).into_iter().map(|(c, n)| json!([c, n])).collect::<Vec<_>>()})).collect::<Vec<_>>(), "families": lib::famiglie().iter().map(|f| json!({"id": f.id, "name": f.nome, "type": f.tipo.nome(), "category": f.cat})).collect::<Vec<_>>()})),
            "search" => { let v = lib::cerca(a["query"].as_str().unwrap_or(""), tipo, a["category"].as_str()); let n = a["limit"].as_u64().unwrap_or(40) as usize; ok(json!({"found": v.len(), "items": v.iter().take(n).map(|i| { let v = &lib::voci()[*i]; json!({"id": v.id, "name": v.nome, "type": v.tipo.nome(), "category": v.cat}) }).collect::<Vec<_>>()})) }
            "info" => { let (p, n) = di(a)?; let mut j = p.spec().to_json(); if let Some(v) = j["params"].as_array_mut() { for x in v.iter_mut() { let k = x["name"].as_str().unwrap_or("").to_string(); x["value"] = p.g(&k).to_json(); } } j["name"] = json!(n); ok(j) }
            "mine" => ok(json!({"items": self.sue.mie.iter().map(|m| json!({"id": m.id, "name": m.nome, "type": m.tipo})).collect::<Vec<_>>(), "favorites": self.sue.preferiti})),
            "save" => { let id = match a["source"].as_str() { Some(t) => { let t = ["effect", "mesh", "graph"].into_iter().find(|x| *x == t).ok_or("source: effect, mesh o graph")?; let i = a["id"].as_str().unwrap_or(if t == "effect" { &self.view.effect } else if t == "mesh" { &self.view.mesh } else { &self.view.graph }).to_string(); let n = a["name"].as_str().map(String::from).or_else(|| self.pr.ids(t).into_iter().find(|x| x.0 == i).map(|x| x.1)).unwrap_or(i.clone()); self.sue.tieni_da(&n, &self.pr, t, &i)? } None => { let (p, n) = di(a)?; self.sue.tieni(&n, &p)? } }; ok(json!({"saved": id})) }
            "add" if a["id"].as_str().is_some_and(|i| self.sue.mia(i).is_some_and(|m| m.famiglia.is_empty())) => { self.commit(); let t = a["at"].as_f64().map_or(self.view.t, |x| x as f32); let r = self.aggiungi_suo(a["id"].as_str().unwrap(), a["into"].as_str() == Some("open"), t); self.commit(); ok(r?) }
            "add" => { let (p, n) = di(a)?; self.commit(); let t = a["at"].as_f64().map_or(self.view.t, |x| x as f32); let r = self.aggiungi(&p, &n, a["into"].as_str() == Some("open"), t, veste(a)); self.commit(); ok(r?) }
            "look" => { let v: Vec<J> = match a["ids"].as_array() { Some(v) => v.iter().take(24).map(|i| { let mut b = a.clone(); b["id"] = i.clone(); b }).collect(), None => vec![a.clone()] }; let uno = v.len() == 1; let lato = a["size"].as_u64().unwrap_or(if uno { 480 } else { 240 }).clamp(64, 900) as u32 & !1; let nf = a["count"].as_u64().unwrap_or(if uno { 8 } else { 1 }).clamp(1, 24) as usize; let mut img: Vec<(u32, u32, Vec<u8>)> = vec![]; let mut nomi = vec![];
                for x in &v { if let Some(m) = x["id"].as_str().and_then(|i| self.sue.mia(i)).filter(|m| m.famiglia.is_empty()) { nomi.push(m.nome.clone()); let sc = scena_sua(m, false).ok_or("elemento salvato non leggibile")?; let mut b = std::mem::take(&mut self.banco); let r = match &sc.tex { Some(t) => b.con(&mut self.eng, |e| e.atlas_png(&sc.pr, t)).map(|(s, px)| rimpicciolisci(s, &px, lato)), None => Some(b.con(&mut self.eng, |e| { let ts: Vec<f32> = if nf == 1 { vec![sc.picco] } else { (0..nf).map(|i| sc.fine * i as f32 / nf as f32).collect() }; e.sheet(&sc.pr, &sc.eff, &ts, &sc.orb, lato, lato * 3 / 4 & !1, if uno { 4 } else { ts.len() as u32 }) })) }; self.banco = b; img.push(r.ok_or("vuoto")?); continue; }
                    let (p, n) = di(x)?; nomi.push(n.clone()); let f = lib::famiglia(&p.kind).unwrap(); if f.tipo == Tipo::Texture { let (pr, id) = lib::costruisci(&p, &n).ok_or("vuoto")?; let mut b = std::mem::take(&mut self.banco); let r = b.con(&mut self.eng, |e| e.atlas_png(&pr, &id)); self.banco = b; let (s, px) = r.ok_or("texture vuota")?; img.push(rimpicciolisci(s, &px, lato)); continue; } if f.tipo == Tipo::Colori { img.push((lato, lato, vec![128; (lato * lato * 4) as usize])); continue; }
                    let s = scena(&p, &n, veste(a), false).ok_or("non riesco a costruirlo")?; let ts: Vec<f32> = match a["times"].as_array() { Some(t) => t.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect(), None if nf == 1 => vec![s.picco], None => (0..nf).map(|i| s.fine * (i as f32 / nf as f32).powf(1.35)).collect() }; let mut b = std::mem::take(&mut self.banco); let r = b.con(&mut self.eng, |e| e.sheet(&s.pr, &s.eff, &ts, &s.orb, lato, lato * 3 / 4 & !1, if uno { 4 } else { ts.len() as u32 })); self.banco = b; img.push(r); }
                let er: Vec<String> = self.eng.errors().into_iter().map(|e| format!("{} nodo {}: {}", e.0, e.1, e.2)).collect(); let col = if uno { 1 } else { (v.len() as f32).sqrt().ceil() as usize + 1 }; let (w, h, px) = affianca(&img, col); Ok(crate::ops::Reply { json: json!({"items": nomi, "columns": col, "errors": er}), images: vec![crate::gpu::png(w, h, &px)] }) }
            "recolor" => { let id = a["target"].as_str().unwrap_or(&self.view.effect).to_string(); let pal = if let Some(e) = a["palette"].as_str() { lib::EL.iter().find(|x| x.id == e).map(|x| x.p).or_else(|| lib::cerca(e, Some(Tipo::Colori), None).first().map(|i| lib::pal_di(&lib::voci()[*i].props()))).ok_or("palette sconosciuta")? } else { return Err("manca 'palette': un elemento o il nome di una tavolozza".into()) }; self.commit(); let ok2 = ["effect", "graph", "mesh"].iter().any(|k| self.pr.ids(k).iter().any(|x| x.0 == id) && lib::ritocchi::ricolora_risorsa(&mut self.pr, k, &id, pal)); self.touch(); self.commit(); if ok2 { ok(json!({"recolored": id})) } else { Err(format!("'{id}' non esiste")) } }
            x => Err(format!("azione '{x}' sconosciuta: categories, search, info, look, add, recolor, save, mine")),
        }
    }
}
fn rimpicciolisci(s: u32, px: &[u8], lato: u32) -> (u32, u32, Vec<u8>) { let k = s as f32 / lato as f32; let mut o = vec![255u8; (lato * lato * 4) as usize]; for y in 0..lato { for x in 0..lato { let (mut c, mut n) = ([0.0f32; 4], 0.0); let (x0, y0) = ((x as f32 * k) as u32, (y as f32 * k) as u32); let q = (k.ceil() as u32).max(1); for j in 0..q { for i in 0..q { let p = ((((y0 + j).min(s - 1)) * s + (x0 + i).min(s - 1)) * 4) as usize; let a = px[p + 3] as f32 / 255.0; for z in 0..3 { c[z] += px[p + z] as f32 * a; } c[3] += a; n += 1.0; } } let b = if (x / 8 + y / 8) % 2 == 0 { 26.0 } else { 40.0 }; let d = ((y * lato + x) * 4) as usize; for z in 0..3 { o[d + z] = (c[z] / n + b * (1.0 - c[3] / n)) as u8; } } } (lato, lato, o) }
fn affianca(v: &[(u32, u32, Vec<u8>)], col: usize) -> (u32, u32, Vec<u8>) { let (w, h) = (v.iter().map(|x| x.0).max().unwrap_or(1), v.iter().map(|x| x.1).max().unwrap_or(1)); let r = v.len().div_ceil(col); let (tw, th) = (w * col.min(v.len()) as u32, h * r as u32); let mut o = vec![18u8; (tw * th * 4) as usize]; for (i, (a, b, p)) in v.iter().enumerate() { let (x, y) = ((i % col) as u32 * w, (i / col) as u32 * h); for k in 0..*b { let d = (((y + k) * tw + x) * 4) as usize; let s = (k * a * 4) as usize; o[d..d + (*a * 4) as usize].copy_from_slice(&p[s..s + (*a * 4) as usize]); } } for a in o.chunks_mut(4) { a[3] = 255; } (tw, th, o) }

#[cfg(test)]
mod prove {
    use super::*;
    /// Lunga (cuoce tutte le texture): cargo test -p fucina --release -- --ignored texture_intere
    #[test]
    #[ignore]
    fn texture_intere() {
        let mut eng = Engine::new(crate::gpu::Gpu::headless().unwrap()); let mut male: HashMap<String, Vec<(u8, String)>> = HashMap::new(); let mut vuote = vec![]; let mut n = 0; let pieno = ["f.lama", "f.linee", "f.trama", "f.scheggia"];
        for v in lib::voci().iter().filter(|v| v.tipo == Tipo::Texture) { let p = v.props(); let (mut pr, id) = lib::costruisci(&p, &v.nome).unwrap(); let fam = v.id.split('/').next().unwrap().to_string(); for g in &mut pr.graphs { if g.size() > 512 { g.out.set("size", "512"); } } eng.atlas.clear(); let Some((_, px)) = eng.atlas_png(&pr, &id) else { vuote.push(v.id.clone()); continue }; n += 1; let g = pr.graph(&id).unwrap(); if px.chunks(4).filter(|c| c[3] > 24).count() * 400 < px.len() / 4 { vuote.push(v.id.clone()); } let k = crate::tex::taglio(&px, g); if k > 40 && !pieno.contains(&fam.as_str()) && !v.id.contains("saetta_dritta") { male.entry(fam).or_default().push((k, v.id.clone())); } }
        // le particelle dentro effetti e sciami: stessa regola
        let mut fatte = std::collections::HashSet::new(); for f in lib::famiglie().iter().filter(|f| matches!(f.tipo, Tipo::Effetto | Tipo::Particelle)) { for l in lib::EL.iter().step_by(5) { let mut p = Props::new(f.id); lib::cambia_elemento(&mut p, l.id); let (pr, id) = lib::costruisci(&p, f.nome).unwrap(); for q in &pr.effect(&id).unwrap().layers { if q.props.kind != "emitter" { continue; } let t = q.props.s("Texture"); let Some(g) = pr.graph(t) else { continue }; if g.nodes.iter().any(|n| n.props.kind == "t.linee") || !fatte.insert(crate::tex::hash_json(g)) { continue; } eng.atlas.clear(); let (_, px) = eng.atlas_png(&pr, t).unwrap(); let k = crate::tex::taglio(&px, g); if k > 40 { male.entry(format!("{} (livello)", f.id)).or_default().push((k, format!("{} / {} / {}", l.id, q.name, g.name))); } } } } println!("{} texture di particelle", fatte.len());
        println!("{n} texture cotte"); for (f, v) in &male { println!("{f}: {} tagliate: {:?}", v.len(), &v[..v.len().min(12)]); } println!("quasi vuote: {vuote:?}"); println!("errori: {:?}", eng.errors()); assert!(male.is_empty() && vuote.is_empty() && eng.errors().is_empty());
    }
}
