//! Traduzione di un effetto nel pacchetto che il plugin di Studio trasforma in istanze Roblox.
use crate::eval::*;
use crate::mesh::MeshData;
use crate::project::*;
use crate::rig::*;
use crate::schema::{Kind, Props};
use crate::value::*;
use glam::*;
use serde_json::{json, Map, Value as J};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Package { pub json: J, /// hash -> id del grafo (il motore GPU fornisce i pixel)
    pub images: BTreeMap<String, String>, pub meshes: BTreeMap<String, Arc<MeshData>>, pub warnings: Vec<String> }

fn r(x: f32) -> f64 { (x as f64 * 1e5).round() / 1e5 }
fn va(v: Vec3) -> J { json!([r(v.x), r(v.y), r(v.z)]) }
fn cf(c: Cf) -> J { let m = Mat3::from_quat(c.r).transpose(); json!([r(c.p.x), r(c.p.y), r(c.p.z), r(m.x_axis.x), r(m.x_axis.y), r(m.x_axis.z), r(m.y_axis.x), r(m.y_axis.y), r(m.y_axis.z), r(m.z_axis.x), r(m.z_axis.y), r(m.z_axis.z)]) }
pub fn hash_str(b: &[u8]) -> String { let (mut a, mut c) = (0xcbf29ce484222325u64, 0x9E3779B97F4A7C15u64); for x in b { a = (a ^ *x as u64).wrapping_mul(0x100000001b3); c = (c ^ a).rotate_left(23).wrapping_mul(0xBF58476D1CE4E5B9); } format!("{a:016x}{c:016x}") }

/// Campiona un parametro animato in chiavi lineari, tenendo solo quelle che servono. `max` è lo scarto massimo ammesso: le rotazioni veloci non devono sbagliare di gradi interi.
pub fn bake_curve(p: &Param, max: f32) -> J {
    let n = match &p.v { Value::V3(_) => 3, Value::V2(_) => 2, _ => 1 }; let step = matches!(p.v, Value::B(_) | Value::S(_)); let val = |t: f32| -> [f32; 3] { match p.at(t) { Value::F(x) => [x, 0., 0.], Value::B(b) => [b as u8 as f32, 0., 0.], Value::V2(v) => [v.x, v.y, 0.], Value::V3(v) => v.to_array(), _ => [0.; 3] } }; let mut ts: Vec<f32> = vec![];
    for w in p.keys.windows(2) { let d = w[1].t - w[0].t; ts.push(w[0].t); if step || w[0].e == Ease::Hold { ts.push(w[1].t - 1e-4); } else if w[0].e != Ease::Linear { let k = (d * 720.0).ceil().clamp(24.0, 480.0) as i32; for i in 1..k { ts.push(w[0].t + d * i as f32 / k as f32); } } } if let Some(k) = p.keys.last() { ts.push(k.t); }
    let pts: Vec<(f32, [f32; 3])> = ts.iter().map(|t| (*t, val(*t))).collect(); let tol: [f32; 3] = std::array::from_fn(|c| { let (a, b) = pts.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.1[c]), m.1.max(q.1[c]))); ((b - a) * 0.002).min(max).max(1e-5) });
    fn rdp(p: &[(f32, [f32; 3])], a: usize, b: usize, tol: [f32; 3], keep: &mut Vec<bool>) { if b <= a + 1 { return; } let (mut w, mut wi) = (0.0, a); for i in a + 1..b { let u = (p[i].0 - p[a].0) / (p[b].0 - p[a].0).max(1e-6); let e = (0..3).map(|c| (p[a].1[c] + (p[b].1[c] - p[a].1[c]) * u - p[i].1[c]).abs() / tol[c]).fold(0.0, f32::max); if e > w { w = e; wi = i; } } if w > 1.0 { keep[wi] = true; rdp(p, a, wi, tol, keep); rdp(p, wi, b, tol, keep); } }
    let mut keep = vec![false; pts.len()]; if !pts.is_empty() { keep[0] = true; let l = pts.len() - 1; keep[l] = true; rdp(&pts, 0, l, tol, &mut keep); } J::Array(pts.iter().zip(&keep).filter(|x| *x.1).map(|(q, _)| { let mut a = vec![json!(r(q.0))]; a.extend((0..n).map(|c| json!(r(q.1[c])))); J::Array(a) }).collect())
}
/// Unisce i vertici uguali. Sulle superfici senza luce (`fuse`) conta solo posizione e texture e le normali si fondono: stessa immagine, un terzo del peso.
pub fn salda(m: &MeshData, fuse: bool) -> MeshData {
    let q = |x: f32, k: f32| (x * k).round() as i32; let mut mappa: std::collections::HashMap<[i32; 12], u32> = Default::default(); let mut o = MeshData::default(); let mut nuovo = vec![0u32; m.pos.len()];
    for i in 0..m.pos.len() { let (p, n, u, c) = (m.pos[i], if fuse { Vec3::ZERO } else { m.nrm[i] }, m.uv[i], m.col[i]); let k = [q(p.x, 2e3), q(p.y, 2e3), q(p.z, 2e3), q(n.x, 60.0), q(n.y, 60.0), q(n.z, 60.0), q(u.x, 4e3), q(u.y, 4e3), q(c[0], 255.0), q(c[1], 255.0), q(c[2], 255.0), q(c[3], 255.0)]; nuovo[i] = *mappa.entry(k).or_insert_with(|| { let j = o.v(p, Vec3::ZERO, u); o.col[j as usize] = c; j }); o.nrm[nuovo[i] as usize] += m.nrm[i]; }
    for n in &mut o.nrm { *n = n.normalize_or(Vec3::Y); } for t in m.idx.chunks(3) { let t = [nuovo[t[0] as usize], nuovo[t[1] as usize], nuovo[t[2] as usize]]; if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] { o.idx.extend(t); } } if o.idx.is_empty() { return m.clone(); } o
}
/// Quanto pesa una mesh una volta caricata su Roblox, in byte: 40 per vertice e 12 per triangolo.
fn peso(m: &MeshData) -> usize { m.pos.len() * 40 + m.tris() * 12 }
pub fn mesh_blob(m: &MeshData) -> (Vec<u8>, Vec3, Vec3) { let flat; let m = { let (lo, hi) = m.bounds(); let s = hi - lo; if m.pos.len() > 2 && s.min_element() < 0.01 { // una mesh perfettamente piatta ha dimensione zero e in Roblox la scala diventa indefinita
        let mut q = m.clone(); let l = q.pos.len() - 1; for c in 0..3 { if s[c] < 0.01 { q.pos[0][c] -= 0.005; q.pos[l][c] += 0.005; } } flat = q; &flat } else { m } }; let (lo, hi) = m.bounds(); let c = (lo + hi) * 0.5; let mut b = Vec::with_capacity(8 + m.pos.len() * 48 + m.idx.len() * 4); b.extend((m.pos.len() as u32).to_le_bytes()); b.extend((m.idx.len() as u32).to_le_bytes()); for i in 0..m.pos.len() { let p = m.pos[i] - c; for v in [p.x, p.y, p.z, m.nrm[i].x, m.nrm[i].y, m.nrm[i].z, m.uv[i].x, m.uv[i].y, m.col[i][0], m.col[i][1], m.col[i][2], m.col[i][3]] { b.extend(v.to_le_bytes()); } } for i in &m.idx { b.extend(i.to_le_bytes()); } (b, c, (hi - lo).max(Vec3::splat(0.001))) }
/// Le particelle Roblox vogliono al massimo 20 punti con tempi crescenti.
fn seq(v: &Value) -> J { match v { Value::N(n) => Value::N(n.limited(20)).to_json(), Value::C(c) => Value::C(c.limited(20)).to_json(), o => o.to_json() } }

pub fn clip_json(c: &Clip, b: &Baked) -> J { let rig = c.rig(); let par: BTreeMap<&str, &str> = rig.joints.iter().map(|j| (rig.parts[j.p1].name.as_str(), rig.parts[j.p0].name.as_str())).collect(); json!({"id": c.id, "name": c.name, "rig": rig.name, "len": r(b.len), "loop": b.looped, "priority": c.props.s("priority"), "parents": par, "tracks": c.export_keys(b).into_iter().map(|(p0, p1, k)| json!({"part": p1, "parent": p0, "keys": k.into_iter().map(|(t, x)| json!([r(t), cf(x)])).collect::<Vec<_>>()})).collect::<Vec<_>>(), "markers": c.markers.iter().map(|m| json!([r(m.t), m.name, m.value])).collect::<Vec<_>>()}) }

/// Versione più leggera di un effetto, per telefoni o scene affollate: meno fotogrammi nelle mesh che si trasformano, meno pezzi, meno particelle. `k` va da 1 (intero) a 0,3.
pub fn alleggerisci(pr: &Project, id: &str, k: f32) -> Project {
    if k > 0.99 { return pr.clone(); } let k = k.clamp(0.2, 1.0); let mut o = pr.estrai("effect", id); let meno = |p: &mut Props, n: &str, min: f32, k: f32| if p.spec().param(n).is_some() { let q = p.g(n).clone(); if !q.animated() { let v = q.f(0.0); if v > min { p.set(n, (v * k).ceil().max(min)); } } };
    for m in &mut o.meshes { for n in ["quante", "quanti", "dita", "frange", "sbuffi"] { meno(&mut m.gen, n, 5.0, 0.35 + 0.65 * k); } meno(&mut m.gen, "settori", 7.0, 0.5 + 0.5 * k); }
    for l in o.effects.iter_mut().flat_map(|e| &mut e.layers) { let p = &mut l.props; match p.kind.clone().as_str() { "mesh" => meno(p, "morph_frames", 4.0, k), "debris" => meno(p, "count", 3.0, k), "emitter" => { meno(p, "EmitCount", 2.0, k); if !p.g("Rate").animated() { let r = p.f("Rate", 0.0); if r > 4.0 { p.set("Rate", r * k); } } } _ => {} } } o
}

pub fn package(pr: &Project, e: &Effect, cache: &Cache, ghash: &dyn Fn(&Graph) -> u64) -> Package {
    let ctx = Ctx { proj: pr, eff: e, cache, cam: Cam { pos: Vec3::Z, fwd: Vec3::NEG_Z, up: Vec3::Y }, dummy: false }; let (mut imgs, mut im, mut ms, mut mj, mut warn) = (BTreeMap::new(), Map::new(), BTreeMap::new(), Map::new(), vec![]); let mut layers = vec![]; let mut clip = J::Null; let end = real_end(&ctx).max(e.dur); let mut npart = 0;
    let mut add_img = |id: &str| { if id.is_empty() || im.contains_key(id) { return; } if let Some(g) = pr.graph(id) { let h = format!("{:016x}", ghash(g)); let (c, rw) = g.grid(); let mut maps = Map::new(); if g.out.s("maps") == "pbr" { for k in ["normal", "roughness", "metalness", "emissive"] { let s = match k { "normal" => 2, "roughness" => 3, "metalness" => 4, _ => 5 }; if g.input(g.out_id().unwrap_or(0), s).is_some() { maps.insert(k.into(), json!(format!("{h}-{k}"))); imgs.insert(format!("{h}-{k}"), id.to_string()); } } } im.insert(id.into(), json!({"hash": h, "name": g.name, "size": g.size(), "cols": c, "rows": rw, "loop": g.out.b("loop", 0.0), "border": g.bordo().0, "pixel": g.out.b("pixel", 0.0), "maps": maps})); imgs.insert(h, id.to_string()); } };
    let mut byte = 0usize; let mut add_mesh = |id: &str, morph: f32, two: bool, fuse: bool| -> Option<String> { let (mut m, _) = cache.mesh(pr, id, morph)?; if m.tris() == 0 { let mut q = MeshData::default(); let k = [Vec3::ZERO, Vec3::X, Vec3::Y].map(|p| q.v(p * 0.004, Vec3::Z, Vec2::ZERO)); q.idx.extend(k); m = Arc::new(q); } if two { let mut q = (*m).clone(); crate::mesh::modify(&mut q, &crate::schema::Props::new("m.flip").with("mode", "double"), 0.0); m = Arc::new(q); } m = Arc::new(salda(&m, fuse)); let (b, c, s) = mesh_blob(&m); let h = hash_str(&b); if !mj.contains_key(&h) { byte += peso(&m); mj.insert(h.clone(), json!({"name": pr.mesh(id).map_or(id, |x| x.name.as_str()), "tris": m.tris(), "center": va(c), "size": va(s)})); ms.insert(h.clone(), m); } Some(h) };
    for l in e.layers.iter().filter(|l| l.on) {
        let p = &l.props; let (mut st, mut cv) = (Map::new(), Map::new()); for s in &p.spec().params { let v = p.g(s.name); if v.animated() { if matches!(s.kind, Kind::Curve | Kind::Gradient) { warn.push(format!("{}: {} è animato nel tempo, in Roblox uso il valore iniziale", l.name, s.name)); st.insert(s.name.into(), seq(&v.at(0.0))); } else { cv.insert(s.name.into(), bake_curve(v, if s.name == "rot" { 0.4 } else { f32::MAX })); } } else { st.insert(s.name.into(), seq(&v.v)); } if let Kind::Asset("graph") = s.kind { add_img(v.s()); } }
        let mut o = json!({"id": l.id, "name": l.name, "kind": p.kind, "t0": r(ctx.start(l)), "dur": r(l.dur), "p": st, "c": cv}); if let Some(q) = l.parent { if e.layer(q).is_some() { o["parent"] = json!(q); } }
        match p.kind.as_str() {
            "mesh" => { let n = p.i("morph_frames", 0.0).max(1); let two = p.s("surface") == "decal" && p.b("DoubleSided", 0.0) && cache.mesh(pr, p.s("mesh"), 0.0).is_some_and(|m| m.0.tris() <= 10000); if two { o["p"]["DoubleSided"] = json!(false); } // facce doppie nella geometria: visibili da entrambi i lati qualunque cosa faccia Studio con le decal
                let fasi = cache.fasi(pr, p.s("mesh"), n); if let Some(v) = fasi.as_ref().filter(|_| n > 1) { o["phases"] = json!(v.iter().map(|x| r(*x)).collect::<Vec<_>>()); } let ids: Vec<String> = (0..n).filter_map(|i| add_mesh(p.s("mesh"), if n == 1 { p.f("morph", 0.0) } else { fasi.as_ref().map_or(0.0, |v| v[i as usize]) }, two, p.s("surface") == "energia")).collect(); if ids.is_empty() { warn.push(format!("{}: nessuna mesh scelta", l.name)); continue; } o["meshes"] = json!(ids); if let Some(m) = pr.mesh(p.s("mesh")) { let t = cache.mesh(pr, &m.id, 0.0).map_or(0, |x| x.0.tris()); if t > 20000 { warn.push(format!("{}: {t} triangoli, il limite Roblox è 20.000", m.name)); } if m.animated() && n == 1 { warn.push(format!("{}: la mesh ha parametri animati ma morph_frames è 1, in Roblox resterà ferma", l.name)); } } }
            "debris" if !p.s("mesh").is_empty() => if let Some(h) = add_mesh(p.s("mesh"), 0.0, false, p.s("material") == "Energy") { o["meshes"] = json!([h]); },
            "emitter" => { if p.f("LightInfluence", 0.0) > 0.0 { } let g = pr.graph(p.s("Texture")); if let Some(g) = g { if g.frames() > 1 && g.size() < 1024 { warn.push(format!("{}: il flipbook '{}' è {}px, Roblox lo vuole 1024", l.name, g.name, g.size())); } } npart += p.i("EmitCount", 0.0).max(0) * p.i("burst_repeat", 0.0).max(1) + (p.f("Rate", 0.0) * l.dur) as i32; if p.b("DetailEnabled", 0.0) || p.b("WarpEnabled", 0.0) || p.n("AlphaErosion", 0.0).max() > 0.0 { warn.push(format!("{}: usa Detail/Warp/AlphaErosion, ancora in beta: funziona in Studio ma non nei giochi pubblicati", l.name)); } }
            "rig" => { o["tip"] = json!(r(weapon_tip(p.s("weapon")))); if let Some(c) = pr.clip(p.s("clip")) { let b = cache.clip(c); clip = clip_json(c, &b); } } _ => {} }
        layers.push(o);
    }
    if npart > 400 { warn.push(format!("{npart} particelle in totale: controlla su telefono")); } let name = slug(&e.name); Package { json: json!({"v": 1, "id": e.id, "name": name, "title": e.name, "dur": r(end), "loop": e.looped, "mb": r(byte as f32 / 1048576.0), "images": im, "meshes": mj, "clip": clip, "layers": layers}), images: imgs, meshes: ms, warnings: warn }
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::libreria as lib;
    /// Il peso delle mesh di ogni famiglia della libreria deve restare adatto a un gioco.
    #[test]
    fn peso_libreria() {
        let c = Cache::default(); let mut v: Vec<(f64, usize, String)> = vec![]; for f in lib::famiglie().iter().filter(|f| matches!(f.tipo, lib::Tipo::Effetto)) { for l in ["fuoco", "ghiaccio", "vento"] { let mut p = crate::schema::Props::new(f.id); lib::cambia_elemento(&mut p, l); let (pr, id) = lib::costruisci(&p, f.nome).unwrap(); let k = package(&pr, pr.effect(&id).unwrap(), &c, &|_| 0); v.push((k.json["mb"].as_f64().unwrap(), k.meshes.len(), format!("{} {l}", f.id))); } }
        // chi pesa di più, livello per livello
        for f in ["e.vulcano", "e.ciclone", "e.faglia", "e.iai", "e.croce", "e.buco_nero"] { let (pr, id) = lib::costruisci(&crate::schema::Props::new(f), "x").unwrap(); let e = pr.effect(&id).unwrap(); let k = package(&pr, e, &c, &|_| 0); let mut o = vec![]; for l in k.json["layers"].as_array().unwrap() { if let Some(m) = l["meshes"].as_array() { let b: usize = m.iter().map(|h| peso(&k.meshes[h.as_str().unwrap()])).sum(); o.push(format!("{} {}x{}K", l["name"].as_str().unwrap(), m.len(), b / 1024 / m.len())); } } println!("{f}: {}", o.join(", ")); }
        v.sort_by(|a, b| b.0.total_cmp(&a.0)); let tot: f64 = v.iter().map(|x| x.0).sum(); println!("media {:.2} MB, {} mesh", tot / v.len() as f64, v.iter().map(|x| x.1).sum::<usize>() / v.len()); for x in v.iter().take(16) { println!("{:.2} MB {} mesh {}", x.0, x.1, x.2); }
    }
}
