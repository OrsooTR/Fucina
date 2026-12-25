//! Modellazione poligonale: mesh editabili fatte di facce con quanti lati si vuole, e le operazioni per costruirle, tagliarle, romperle e stenderne le UV.
use crate::mesh::MeshData;
use crate::value::Rng;
use glam::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::f32::consts::{PI, TAU};

pub mod comandi;
mod costruisci;
mod forme;
mod operazioni;
mod solidi;
mod uv;
#[cfg(test)]
mod prove;
pub use forme::FORME;
pub use operazioni::{applica, op_specs, serve_scelta};
pub use solidi::Op;
pub use uv::Stesura;

pub type Spigolo = (u32, u32);
pub fn sp(a: u32, b: u32) -> Spigolo { if a < b { (a, b) } else { (b, a) } }

/// Come si presenta una faccia: sfaccettata anche in mezzo a una superficie morbida, e con una tinta tutta sua dai bordi netti.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Aspetto { pub piatta: bool, pub tinta: Option<[f32; 3]> }
#[derive(Clone, Debug, PartialEq)]
pub struct Faccia { pub v: Vec<u32>, pub uv: Vec<Vec2>, pub asp: Aspetto }
/// Mesh a poligoni. I vertici sono condivisi: chi si tocca resta attaccato.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "Grezza", into = "Grezza")]
pub struct Poli { pub v: Vec<Vec3>, pub f: Vec<Faccia>, /// colore per vertice; vuoto = tutto bianco
    pub col: Vec<[f32; 4]>, /// spigoli che restano vivi con l'ombreggiatura morbida e la suddivisione
    pub vivi: BTreeSet<Spigolo> }

/// Forma compatta salvata nel progetto: elenchi piatti di numeri.
#[derive(Clone, Serialize, Deserialize)]
struct Grezza { v: Vec<f64>, f: Vec<u32>, uv: Vec<f64>, #[serde(default, skip_serializing_if = "Vec::is_empty")] c: Vec<f64>, #[serde(default, skip_serializing_if = "Vec::is_empty")] vivi: Vec<u32>, #[serde(default, skip_serializing_if = "Vec::is_empty")] piatte: Vec<u32>, /// gruppi di quattro: faccia, rosso, verde, blu
    #[serde(default, skip_serializing_if = "Vec::is_empty")] tinte: Vec<f64> }
impl From<Poli> for Grezza {
    fn from(p: Poli) -> Grezza { let r = |x: f32| (x as f64 * 1e5).round() / 1e5; let mut g = Grezza { v: vec![], f: vec![], uv: vec![], c: vec![], vivi: vec![], piatte: vec![], tinte: vec![] }; for q in &p.v { g.v.extend(q.to_array().map(r)); } for (i, f) in p.f.iter().enumerate() { g.f.push(f.v.len() as u32); g.f.extend(&f.v); for u in &f.uv { g.uv.extend([r(u.x), r(u.y)]); } if f.asp.piatta { g.piatte.push(i as u32); } if let Some(t) = f.asp.tinta { g.tinte.push(i as f64); g.tinte.extend(t.map(|x| (x as f64 * 1e4).round() / 1e4)); } } for c in &p.col { g.c.extend(c.map(r)); } for (a, b) in &p.vivi { g.vivi.extend([*a, *b]); } g }
}
impl TryFrom<Grezza> for Poli {
    type Error = String;
    fn try_from(g: Grezza) -> Result<Poli, String> {
        let mut p = Poli { v: g.v.chunks_exact(3).map(|q| vec3(q[0] as f32, q[1] as f32, q[2] as f32)).collect(), ..Default::default() }; let n = p.v.len() as u32; let (mut i, mut u) = (0, 0);
        while i < g.f.len() { let k = g.f[i] as usize; let v = g.f.get(i + 1..i + 1 + k).ok_or("mesh editabile interrotta")?.to_vec(); if k < 3 || v.iter().any(|x| *x >= n) { return Err("mesh editabile con una faccia non valida".into()); } let uv = (0..k).map(|j| { let a = (u + j) * 2; vec2(g.uv.get(a).copied().unwrap_or(0.0) as f32, g.uv.get(a + 1).copied().unwrap_or(0.0) as f32) }).collect(); p.f.push(Faccia { v, uv, asp: Aspetto::default() }); i += k + 1; u += k; }
        for i in g.piatte { if let Some(f) = p.f.get_mut(i as usize) { f.asp.piatta = true; } } for t in g.tinte.chunks_exact(4) { if let Some(f) = p.f.get_mut(t[0] as usize) { f.asp.tinta = Some([t[1] as f32, t[2] as f32, t[3] as f32]); } } p.col = g.c.chunks_exact(4).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32]).collect(); if p.col.len() != p.v.len() { p.col.clear(); } p.vivi = g.vivi.chunks_exact(2).filter(|e| e[0] < n && e[1] < n).map(|e| sp(e[0], e[1])).collect(); Ok(p)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Modo { Vertici, Spigoli, #[default] Facce }
/// Ciò che è selezionato, sempre coerente ai tre livelli.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scelta { pub v: BTreeSet<u32>, pub e: BTreeSet<Spigolo>, pub f: BTreeSet<u32> }
impl Scelta {
    pub fn vuota(&self) -> bool { self.v.is_empty() }
    pub fn facce(p: &Poli, f: impl IntoIterator<Item = u32>) -> Scelta { let mut s = Scelta { f: f.into_iter().filter(|i| (*i as usize) < p.f.len()).collect(), ..Default::default() }; for i in &s.f { for (a, b) in p.lati(*i) { s.v.insert(a); s.e.insert(sp(a, b)); } } s }
    pub fn spigoli(p: &Poli, e: impl IntoIterator<Item = Spigolo>) -> Scelta { let e: BTreeSet<Spigolo> = e.into_iter().map(|(a, b)| sp(a, b)).collect(); let v = e.iter().flat_map(|(a, b)| [*a, *b]).collect(); let f = (0..p.f.len() as u32).filter(|i| p.lati(*i).all(|(a, b)| e.contains(&sp(a, b)))).collect(); Scelta { v, e, f } }
    pub fn vertici(p: &Poli, v: impl IntoIterator<Item = u32>) -> Scelta { let v: BTreeSet<u32> = v.into_iter().filter(|i| (*i as usize) < p.v.len()).collect(); let mut s = Scelta { v, ..Default::default() }; for i in 0..p.f.len() as u32 { let mut tutti = true; for (a, b) in p.lati(i) { if s.v.contains(&a) && s.v.contains(&b) { s.e.insert(sp(a, b)); } else { tutti = false; } } if tutti { s.f.insert(i); } } s }
    pub fn tutto(p: &Poli) -> Scelta { Scelta::facce(p, 0..p.f.len() as u32) }
    /// La stessa selezione vista da un altro modo.
    pub fn in_modo(&self, p: &Poli, m: Modo) -> Scelta { match m { Modo::Vertici => Scelta::vertici(p, self.v.iter().copied()), Modo::Spigoli => Scelta::spigoli(p, self.e.iter().copied()), Modo::Facce => Scelta::facce(p, self.f.iter().copied()) } }
}

/// Chi tocca chi.
pub struct Rete { /// spigolo -> (faccia, angolo da cui parte), nel verso in cui la faccia lo percorre
    pub e: HashMap<Spigolo, Vec<(u32, usize)>>, pub v: Vec<Vec<u32>> }

impl Faccia { pub fn nuova(v: Vec<u32>) -> Faccia { let uv = vec![Vec2::ZERO; v.len()]; Faccia { v, uv, asp: Aspetto::default() } } pub fn con(v: Vec<u32>, uv: Vec<Vec2>) -> Faccia { Faccia { v, uv, asp: Aspetto::default() } } }

impl Poli {
    /// Lati di una faccia nel verso di percorrenza.
    pub fn lati(&self, f: u32) -> impl Iterator<Item = Spigolo> + '_ { let v = &self.f[f as usize].v; (0..v.len()).map(move |i| (v[i], v[(i + 1) % v.len()])) }
    pub fn rete(&self) -> Rete { let mut r = Rete { e: HashMap::with_capacity(self.f.len() * 2), v: vec![vec![]; self.v.len()] }; for (i, f) in self.f.iter().enumerate() { for (k, a) in f.v.iter().enumerate() { r.e.entry(sp(*a, f.v[(k + 1) % f.v.len()])).or_default().push((i as u32, k)); r.v[*a as usize].push(i as u32); } } r }
    /// Normale di Newell, lunga il doppio dell'area.
    pub fn area2(&self, f: u32) -> Vec3 { let v = &self.f[f as usize].v; let mut n = Vec3::ZERO; for i in 0..v.len() { let (a, b) = (self.v[v[i] as usize], self.v[v[(i + 1) % v.len()] as usize]); n += a.cross(b); } n }
    pub fn normale(&self, f: u32) -> Vec3 { self.area2(f).normalize_or(Vec3::Y) }
    pub fn centro(&self, f: u32) -> Vec3 { let v = &self.f[f as usize].v; v.iter().map(|i| self.v[*i as usize]).sum::<Vec3>() / v.len() as f32 }
    pub fn normali_v(&self) -> Vec<Vec3> { let mut n = vec![Vec3::ZERO; self.v.len()]; for i in 0..self.f.len() as u32 { let a = self.area2(i); for v in &self.f[i as usize].v { n[*v as usize] += a; } } n.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect() }
    pub fn bounds(&self) -> (Vec3, Vec3) { if self.v.is_empty() { return (Vec3::ZERO, Vec3::ZERO); } self.v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p))) }
    pub fn tris(&self) -> usize { self.f.iter().map(|f| f.v.len() - 2).sum() }
    pub fn volume(&self) -> f32 { (0..self.f.len() as u32).map(|i| { let f = &self.f[i as usize].v; self.triangoli(i).iter().map(|t| { let [a, b, c] = t.map(|j| self.v[f[j] as usize].as_dvec3()); a.dot(b.cross(c)) / 6.0 }).sum::<f64>() }).sum::<f64>() as f32 }
    /// Bordi aperti: spigoli toccati da una faccia sola.
    pub fn aperti(&self) -> Vec<Spigolo> { let mut o: Vec<Spigolo> = self.rete().e.into_iter().filter(|(_, f)| f.len() == 1).map(|(e, _)| e).collect(); o.sort(); o }
    /// Chiusa e orientata: ogni spigolo è percorso due volte, in versi opposti.
    pub fn chiusa(&self) -> bool { self.rete().e.iter().all(|(e, f)| f.len() == 2 && { let d = |(i, k): (u32, usize)| self.f[i as usize].v[k] == e.0; d(f[0]) != d(f[1]) }) }
    pub fn colore(&self, v: u32) -> [f32; 4] { self.col.get(v as usize).copied().unwrap_or([1.0; 4]) }
    fn nuovo_v(&mut self, p: Vec3, da: u32) -> u32 { if !self.col.is_empty() { let c = self.colore(da); self.col.push(c); } self.v.push(p); self.v.len() as u32 - 1 }
    fn duplica_v(&mut self, v: u32) -> u32 { self.nuovo_v(self.v[v as usize], v) }

    /// Toglie facce degeneri e vertici orfani. Restituisce dove è finito ogni vertice.
    pub fn compatta(&mut self) -> Vec<Option<u32>> {
        for f in &mut self.f { let n = f.v.len(); let tieni: Vec<usize> = (0..n).filter(|i| f.v[*i] != f.v[(*i + 1) % n]).collect(); if tieni.len() < n { f.v = tieni.iter().map(|i| f.v[*i]).collect(); f.uv = tieni.iter().map(|i| f.uv[*i]).collect(); } }
        self.f.retain(|f| f.v.len() >= 3 && f.v.iter().collect::<HashSet<_>>().len() >= 3); let mut usa = vec![false; self.v.len()]; for f in &self.f { for v in &f.v { usa[*v as usize] = true; } } let mut m = vec![None; self.v.len()]; let mut k = 0u32; for (i, u) in usa.iter().enumerate() { if *u { m[i] = Some(k); k += 1; } }
        let tieni = |i: usize| m[i].is_some(); let mut i = 0; self.v.retain(|_| { i += 1; tieni(i - 1) }); if !self.col.is_empty() { let mut i = 0; self.col.retain(|_| { i += 1; tieni(i - 1) }); } for f in &mut self.f { for v in &mut f.v { *v = m[*v as usize].unwrap(); } } self.vivi = self.vivi.iter().filter_map(|(a, b)| Some(sp(m[*a as usize]?, m[*b as usize]?))).collect(); m
    }
    /// Sostituisce dei vertici con altri.
    fn rimpiazza(&mut self, m: &HashMap<u32, u32>) { let g = |v: u32| m.get(&v).copied().unwrap_or(v); for f in &mut self.f { for v in &mut f.v { *v = g(*v); } } self.vivi = self.vivi.iter().map(|(a, b)| sp(g(*a), g(*b))).filter(|(a, b)| a != b).collect(); }

    // -------------------------------------------------------------- da e verso i triangoli
    /// Triangoli di una faccia: ventaglio se è convessa, altrimenti orecchie.
    pub fn triangoli(&self, f: u32) -> Vec<[usize; 3]> {
        let v = &self.f[f as usize].v; let n = v.len(); if n == 3 { return vec![[0, 1, 2]]; } let no = self.normale(f); let x = no.any_orthonormal_vector(); let y = no.cross(x); let p: Vec<Vec2> = v.iter().map(|i| { let q = self.v[*i as usize]; vec2(q.dot(x), q.dot(y)) }).collect(); let cr = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
        if (0..n).all(|i| cr(p[i], p[(i + 1) % n], p[(i + 2) % n]) >= -1e-9) { if n == 4 && (p[0] - p[2]).length_squared() > (p[1] - p[3]).length_squared() * 1.0001 { return vec![[1, 2, 3], [1, 3, 0]]; } return (1..n - 1).map(|i| [0, i, i + 1]).collect(); }
        let mut q: Vec<usize> = (0..n).collect(); let mut o = vec![]; while q.len() > 3 { let m = q.len(); let mut meglio: Option<(f32, usize)> = None; for i in 0..m { let (a, b, c) = (p[q[(i + m - 1) % m]], p[q[i]], p[q[(i + 1) % m]]); let area = cr(a, b, c); if area <= 1e-12 { continue; } if q.iter().any(|j| { let t = p[*j]; t != a && t != b && t != c && cr(a, b, t) > 0.0 && cr(b, c, t) > 0.0 && cr(c, a, t) > 0.0 }) { continue; } let l = (b - a).length_squared() + (c - b).length_squared() + (a - c).length_squared(); let k = area / l.max(1e-12); if meglio.is_none_or(|x| k > x.0) { meglio = Some((k, i)); } } let i = meglio.map_or(0, |x| x.1); o.push([q[(i + m - 1) % m], q[i], q[(i + 1) % m]]); q.remove(i); } o.push([q[0], q[1], q[2]]); o
    }
    /// Mesh pronta da disegnare: normali morbide tra facce che formano un angolo minore di `angolo` gradi.
    pub fn mesh(&self, angolo: f32) -> MeshData {
        let mut m = MeshData::default(); let r = self.rete(); let n: Vec<Vec3> = (0..self.f.len() as u32).map(|i| self.normale(i)).collect(); let k = angolo.to_radians().cos(); let morbido = |e: Spigolo| -> bool { let f = &r.e[&e]; f.len() == 2 && !self.vivi.contains(&e) && !self.f[f[0].0 as usize].asp.piatta && !self.f[f[1].0 as usize].asp.piatta && n[f[0].0 as usize].dot(n[f[1].0 as usize]) >= k };
        // gli angoli di faccia attorno a un vertice si uniscono attraverso gli spigoli morbidi
        let mut inizio = vec![0usize; self.f.len() + 1]; for (i, f) in self.f.iter().enumerate() { inizio[i + 1] = inizio[i] + f.v.len(); } let mut padre: Vec<usize> = (0..inizio[self.f.len()]).collect(); fn radice(p: &mut [usize], mut i: usize) -> usize { while p[i] != i { p[i] = p[p[i]]; i = p[i]; } i }
        for (e, fs) in &r.e { if !morbido(*e) { continue; } let ((fa, a), (fb, b)) = (fs[0], fs[1]); let (na, nb) = (self.f[fa as usize].v.len(), self.f[fb as usize].v.len()); let ang = |f: u32, i: usize| inizio[f as usize] + i; for (ia, ib) in [(a, (b + 1) % nb), ((a + 1) % na, b)] { if self.f[fa as usize].v[ia] == self.f[fb as usize].v[ib] { let (x, y) = (radice(&mut padre, ang(fa, ia)), radice(&mut padre, ang(fb, ib))); padre[x] = y; } } }
        let mut somma = vec![Vec3::ZERO; padre.len()]; for (i, f) in self.f.iter().enumerate() { let l = f.v.len(); for j in 0..l { let (a, b, c) = (self.v[f.v[(j + l - 1) % l] as usize], self.v[f.v[j] as usize], self.v[f.v[(j + 1) % l] as usize]); let w = (a - b).angle_between(c - b); let g = radice(&mut padre, inizio[i] + j); somma[g] += n[i] * if w.is_finite() { w.max(1e-3) } else { 1e-3 }; } }
        let is = self.isole(); let mut di = vec![0u32; if is.len() > 1 { self.f.len() } else { 0 }]; if is.len() > 1 { for (k, l) in is.iter().enumerate() { for f in l { di[*f as usize] = k as u32; } } } let mut fatti: HashMap<(usize, [i32; 2], [u32; 3]), u32> = HashMap::new(); for (i, f) in self.f.iter().enumerate() { let id: Vec<u32> = (0..f.v.len()).map(|j| { let g = radice(&mut padre, inizio[i] + j); let u = f.uv[j]; let ti = f.asp.tinta.unwrap_or([1.0; 3]); *fatti.entry((g, [(u.x * 1e5).round() as i32, (u.y * 1e5).round() as i32], ti.map(f32::to_bits))).or_insert_with(|| { let k = m.v(self.v[f.v[j] as usize], somma[g].normalize_or(n[i]), u); let c = self.colore(f.v[j]); m.col[k as usize] = [c[0] * ti[0], c[1] * ti[1], c[2] * ti[2], c[3]]; if !di.is_empty() { m.pz.push(di[i]); } k }) }).collect(); for t in self.triangoli(i as u32) { m.idx.extend(t.map(|j| id[j])); } } m
    }
    /// Rende editabile qualunque mesh: salda i vertici vicini e ricompone i quadrilateri.
    pub fn da_mesh(m: &MeshData) -> Poli {
        let (lo, hi) = m.bounds(); let passo = 1.0 / ((hi - lo).max_element() * 2e-5).clamp(1e-6, 1e-3); let mut o = Poli::default(); let mut mappa: HashMap<([i64; 3], u32), u32> = HashMap::new(); let pz = m.pz.len() == m.pos.len(); let colori = m.col.iter().any(|c| *c != [1.0; 4]);
        let id: Vec<u32> = (0..m.pos.len()).map(|i| { let p = m.pos[i]; *mappa.entry(([(p.x * passo).round() as i64, (p.y * passo).round() as i64, (p.z * passo).round() as i64], if pz { m.pz[i] } else { 0 })).or_insert_with(|| { o.v.push(p); if colori { o.col.push(m.col[i]); } o.v.len() as u32 - 1 }) }).collect();
        // colori netti: lo stesso punto ha tinte diverse da una faccia all'altra e ogni triangolo è di un colore solo
        let netti = colori && { let mut visti: HashMap<u32, [f32; 4]> = HashMap::new(); (0..m.pos.len()).any(|i| *visti.entry(id[i]).or_insert(m.col[i]) != m.col[i]) } && m.idx.chunks_exact(3).all(|t| t.iter().all(|i| m.col[*i as usize] == m.col[t[0] as usize]));
        for t in m.idx.chunks_exact(3) { let v: Vec<u32> = t.iter().map(|i| id[*i as usize]).collect(); if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] { let mut f = Faccia::con(v, t.iter().map(|i| m.uv[*i as usize]).collect()); let c = m.col[t[0] as usize]; if colori && netti && t.iter().all(|i| m.col[*i as usize] == c) { f.asp.tinta = (c[..3] != [1.0; 3]).then_some([c[0], c[1], c[2]]); } o.f.push(f); } } if netti { o.col.clear(); }
        // spigoli vivi dove le normali della mesh si interrompono
        let mut nv: HashMap<(u32, u32), (Vec3, Vec3)> = HashMap::new(); for t in m.idx.chunks_exact(3) { for k in 0..3 { let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize); let (ia, ib) = (id[a], id[b]); if let Some((nb, na)) = nv.get(&(ib, ia)) { if na.dot(m.nrm[a]) < 0.86 || nb.dot(m.nrm[b]) < 0.86 { o.vivi.insert(sp(ia, ib)); } } else { nv.insert((ia, ib), (m.nrm[a], m.nrm[b])); } } }
        o.quadrangola(None, 8.0); o.compatta(); o
    }
    /// Unisce coppie di triangoli quasi complanari in quadrilateri, partendo dai migliori.
    pub fn quadrangola(&mut self, solo: Option<&BTreeSet<u32>>, angolo: f32) {
        let r = self.rete(); let k = angolo.to_radians().cos(); let mut c: Vec<(f32, u32, usize, u32, usize)> = vec![];
        for (e, f) in &r.e { if f.len() != 2 || self.vivi.contains(e) { continue; } let ((a, i), (b, j)) = (f[0], f[1]); if a == b || self.f[a as usize].v.len() != 3 || self.f[b as usize].v.len() != 3 || solo.is_some_and(|s| !s.contains(&a) || !s.contains(&b)) || self.f[a as usize].asp != self.f[b as usize].asp || self.normale(a).dot(self.normale(b)) < k { continue; } let (fa, fb) = (&self.f[a as usize], &self.f[b as usize]); if fa.v[i] != fb.v[(j + 1) % 3] || (fa.uv[i] - fb.uv[(j + 1) % 3]).length() > 1e-3 || (fa.uv[(i + 1) % 3] - fb.uv[j]).length() > 1e-3 { continue; }
            let q = [fa.v[(i + 1) % 3], fa.v[(i + 2) % 3], fa.v[i], fb.v[(j + 2) % 3]].map(|v| self.v[v as usize]); let mut peggio = 0.0f32; for z in 0..4 { let (x, y) = ((q[(z + 3) % 4] - q[z]).normalize_or_zero(), (q[(z + 1) % 4] - q[z]).normalize_or_zero()); peggio = peggio.max(x.dot(y).abs()); if self.normale(a).dot((q[(z + 1) % 4] - q[z]).cross(q[(z + 3) % 4] - q[z])) <= 0.0 { peggio = 9.0; } } if peggio < 0.94 { c.push((peggio, a, i, b, j)); } }
        c.sort_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.3).cmp(&(y.1, y.3)))); let mut via = HashSet::new(); for (_, a, i, b, j) in c { if via.contains(&a) || via.contains(&b) || self.f[a as usize].v.len() != 3 || self.f[b as usize].v.len() != 3 { continue; } let (fa, fb) = (self.f[a as usize].clone(), self.f[b as usize].clone()); let g = |f: &Faccia, i: usize| (f.v[i % 3], f.uv[i % 3]); let q = [g(&fa, i + 1), g(&fa, i + 2), g(&fa, i), g(&fb, j + 2)]; self.f[a as usize] = Faccia { v: q.iter().map(|x| x.0).collect(), uv: q.iter().map(|x| x.1).collect(), asp: fa.asp }; via.insert(b); } let mut i = 0; self.f.retain(|_| { i += 1; !via.contains(&(i - 1)) });
    }

    // -------------------------------------------------------------- selezione
    pub fn isola(&self, da: &BTreeSet<u32>) -> BTreeSet<u32> { let r = self.rete(); let mut visti = vec![false; self.v.len()]; let mut q: VecDeque<u32> = da.iter().copied().collect(); for v in da { visti[*v as usize] = true; } while let Some(v) = q.pop_front() { for f in &r.v[v as usize] { for w in &self.f[*f as usize].v { if !visti[*w as usize] { visti[*w as usize] = true; q.push_back(*w); } } } } (0..self.v.len() as u32).filter(|i| visti[*i as usize]).collect() }
    /// Pezzi staccati tra loro, come elenchi di facce.
    pub fn isole(&self) -> Vec<Vec<u32>> { let mut p: Vec<u32> = (0..self.v.len() as u32).collect(); fn rad(p: &mut [u32], mut i: u32) -> u32 { while p[i as usize] != i { p[i as usize] = p[p[i as usize] as usize]; i = p[i as usize]; } i } for f in &self.f { let a = rad(&mut p, f.v[0]); for v in &f.v[1..] { let b = rad(&mut p, *v); p[b as usize] = a; } } let mut o: BTreeMap<u32, Vec<u32>> = BTreeMap::new(); let mut prima: HashMap<u32, u32> = HashMap::new(); for (i, f) in self.f.iter().enumerate() { let r = rad(&mut p, f.v[0]); let k = *prima.entry(r).or_insert(i as u32); o.entry(k).or_default().push(i as u32); } o.into_values().collect() }
    /// Cresce la selezione di vertici di un passo, o la restringe.
    pub fn cresci(&self, v: &BTreeSet<u32>, piu: bool) -> BTreeSet<u32> { if piu { let mut o = v.clone(); for f in &self.f { if f.v.iter().any(|x| v.contains(x)) { o.extend(&f.v); } } o } else { let mut o = v.clone(); for f in &self.f { if f.v.iter().any(|x| !v.contains(x)) { for x in &f.v { o.remove(x); } } } o } }
    /// Anello di spigoli paralleli che attraversa i quadrilateri, a partire da uno spigolo.
    pub fn anello(&self, e: Spigolo) -> Vec<Spigolo> { let r = self.rete(); let e = sp(e.0, e.1); if !r.e.contains_key(&e) { return vec![]; } let mut o = vec![e]; let mut visti: HashSet<Spigolo> = [e].into(); for verso in 0..2 { let mut c = e; let mut da = u32::MAX; if verso == 1 { da = match r.e[&e].first() { Some(x) => x.0, None => break }; } loop { let Some((f, k)) = r.e[&c].iter().find(|x| x.0 != da && self.f[x.0 as usize].v.len() == 4).copied() else { break }; let v = &self.f[f as usize].v; let n = sp(v[(k + 2) % 4], v[(k + 3) % 4]); da = f; if !visti.insert(n) { break; } if verso == 0 { o.push(n); } else { o.insert(0, n); } c = n; } } o }
    /// Catena di spigoli che prosegue dritta attraverso i vertici con quattro spigoli (o lungo un bordo aperto).
    pub fn catena(&self, e: Spigolo) -> Vec<Spigolo> {
        let r = self.rete(); let e = sp(e.0, e.1); if !r.e.contains_key(&e) { return vec![]; } let mut di: HashMap<u32, Vec<u32>> = HashMap::new(); for (a, b) in r.e.keys() { di.entry(*a).or_default().push(*b); di.entry(*b).or_default().push(*a); } let bordo = r.e[&e].len() == 1; let mut o = vec![e]; let mut visti: HashSet<Spigolo> = [e].into();
        for (mut da, mut a) in [(e.0, e.1), (e.1, e.0)] { loop { let nv = &di[&a]; let n = if bordo { nv.iter().copied().find(|x| *x != da && r.e[&sp(a, *x)].len() == 1 && !visti.contains(&sp(a, *x))) } else if nv.len() == 4 { let mie: HashSet<u32> = r.e[&sp(da, a)].iter().map(|x| x.0).collect(); nv.iter().copied().find(|x| *x != da && r.e[&sp(a, *x)].iter().all(|f| !mie.contains(&f.0))) } else { None }; let Some(n) = n else { break }; if !visti.insert(sp(a, n)) { break; } o.push(sp(a, n)); da = a; a = n; } } o
    }

    // -------------------------------------------------------------- spostare
    pub fn trasforma(&mut self, v: &BTreeSet<u32>, m: Mat4) { for i in v { self.v[*i as usize] = m.transform_point3(self.v[*i as usize]); } }
    /// Sposta anche ciò che sta attorno, sempre meno fino al raggio dato.
    pub fn trasforma_morbida(&mut self, v: &BTreeSet<u32>, m: Mat4, raggio: f32, solo_attaccati: bool) {
        if raggio <= 1e-5 { return self.trasforma(v, m); } let s: Vec<Vec3> = v.iter().map(|i| self.v[*i as usize]).collect(); let isola = solo_attaccati.then(|| self.isola(v));
        for i in 0..self.v.len() { let p = self.v[i]; let w = if v.contains(&(i as u32)) { 1.0 } else { if isola.as_ref().is_some_and(|x| !x.contains(&(i as u32))) { continue; } let d = s.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt() / raggio; if d >= 1.0 { continue; } let k = 1.0 - d; k * k * (3.0 - 2.0 * k) }; self.v[i] = p.lerp(m.transform_point3(p), w); }
    }
    /// Spinge i vertici lungo la loro normale.
    pub fn gonfia(&mut self, v: &BTreeSet<u32>, q: f32) { let n = self.normali_v(); for i in v { self.v[*i as usize] += n[*i as usize] * q; } }
    /// Media con i vicini: leviga senza cambiare le facce.
    pub fn leviga(&mut self, v: &BTreeSet<u32>, forza: f32, volte: usize) { let r = self.rete(); let mut vic: Vec<Vec<u32>> = vec![vec![]; self.v.len()]; let mut bordo = vec![false; self.v.len()]; for (e, f) in &r.e { if f.len() == 1 { bordo[e.0 as usize] = true; bordo[e.1 as usize] = true; } } for (e, f) in &r.e { let b = f.len() == 1; for (a, c) in [(e.0, e.1), (e.1, e.0)] { if !bordo[a as usize] || b { vic[a as usize].push(c); } } } for w in &mut vic { w.sort(); } for _ in 0..volte { let p = self.v.clone(); for i in v { let w = &vic[*i as usize]; if w.is_empty() { continue; } let m = w.iter().map(|j| p[*j as usize]).sum::<Vec3>() / w.len() as f32; self.v[*i as usize] = p[*i as usize].lerp(m, forza); } } }
    pub fn a_sfera(&mut self, v: &BTreeSet<u32>, k: f32) { if v.is_empty() { return; } let c = v.iter().map(|i| self.v[*i as usize]).sum::<Vec3>() / v.len() as f32; let r = v.iter().map(|i| self.v[*i as usize].distance(c)).sum::<f32>() / v.len() as f32; for i in v { let p = &mut self.v[*i as usize]; *p = p.lerp(c + (*p - c).normalize_or(Vec3::Y) * r, k); } }
    /// Porta i vertici sul piano medio della selezione, o su un piano perpendicolare a un asse.
    pub fn appiattisci(&mut self, v: &BTreeSet<u32>, asse: Option<Vec3>, k: f32) { if v.len() < 3 && asse.is_none() || v.is_empty() { return; } let c = v.iter().map(|i| self.v[*i as usize]).sum::<Vec3>() / v.len() as f32; let n = asse.unwrap_or_else(|| { let s = Scelta::vertici(self, v.iter().copied()); let n: Vec3 = s.f.iter().map(|f| self.area2(*f)).sum(); if n.length() > 1e-6 { n } else { let nv = self.normali_v(); v.iter().map(|i| nv[*i as usize]).sum() } }).normalize_or(Vec3::Y); for i in v { let p = &mut self.v[*i as usize]; *p -= n * (*p - c).dot(n) * k; } }
    pub fn sporca(&mut self, v: &BTreeSet<u32>, q: f32, seme: u32) { for i in v { let mut r = Rng::new(seme * 31 + 7, *i); self.v[*i as usize] += vec3(r.s(), r.s(), r.s()) * q; } }
    pub fn dipingi(&mut self, v: &BTreeSet<u32>, c: [f32; 4], k: f32) { if self.col.len() != self.v.len() { self.col = vec![[1.0; 4]; self.v.len()]; } for i in v { let d = &mut self.col[*i as usize]; for j in 0..4 { d[j] += (c[j] - d[j]) * k; } } if self.col.iter().all(|c| *c == [1.0; 4]) { self.col.clear(); } }

    // -------------------------------------------------------------- scultura
    /// Una pennellata. `dir` è lo spostamento del mouse per «afferra», ignorato dagli altri pennelli.
    #[allow(clippy::too_many_arguments)]
    pub fn scolpisci(&mut self, pennello: &str, c: Vec3, raggio: f32, forza: f32, dir: Vec3, togli: bool, n: &[Vec3], vicini: &[Vec<u32>]) {
        let t: Vec<(usize, f32)> = (0..self.v.len()).filter_map(|i| { let d = self.v[i].distance(c) / raggio; (d < 1.0).then(|| { let k = 1.0 - d * d; (i, k * k) }) }).collect(); if t.is_empty() { return; } let se = if togli { -1.0 } else { 1.0 }; let peso: f32 = t.iter().map(|x| x.1).sum(); let nm = t.iter().map(|(i, w)| n[*i] * *w).sum::<Vec3>().normalize_or(Vec3::Y); let cm = t.iter().map(|(i, w)| self.v[*i] * *w).sum::<Vec3>() / peso.max(1e-6); let q = raggio * forza * 0.12;
        let p = self.v.clone(); for (i, w) in t { self.v[i] += match pennello { "gonfia" => n[i] * q * w * se, "afferra" => dir * w, "leviga" => { let v = &vicini[i]; if v.is_empty() { Vec3::ZERO } else { (v.iter().map(|j| p[*j as usize]).sum::<Vec3>() / v.len() as f32 - p[i]) * w * forza.min(1.0) } } "appiattisci" => -nm * (p[i] - cm).dot(nm) * w * forza.min(1.0), "pizzica" => { let d = c - p[i]; (d - nm * d.dot(nm)) * w * forza * 0.25 * se } "cresta" => { let d = c - p[i]; (d - nm * d.dot(nm)) * w * forza * 0.18 + nm * q * w * w * se } _ => nm * q * w * se }; }
    }
    pub fn vicini(&self) -> Vec<Vec<u32>> { let mut o = vec![vec![]; self.v.len()]; let mut e: Vec<Spigolo> = self.rete().e.into_keys().collect(); e.sort(); for (a, b) in e { o[a as usize].push(b); o[b as usize].push(a); } o }

    // -------------------------------------------------------------- unire e separare
    pub fn accoda(&mut self, o: &Poli, m: Mat4) -> Scelta { let b = self.v.len() as u32; let fb = self.f.len() as u32; if !o.col.is_empty() && self.col.is_empty() { self.col = vec![[1.0; 4]; self.v.len()]; } self.v.extend(o.v.iter().map(|p| m.transform_point3(*p))); if !self.col.is_empty() { self.col.extend((0..o.v.len() as u32).map(|i| o.colore(i))); } let gira = m.determinant() < 0.0; for f in &o.f { let mut g = f.clone(); for v in &mut g.v { *v += b; } if gira { g.v.reverse(); g.uv.reverse(); } self.f.push(g); } self.vivi.extend(o.vivi.iter().map(|(x, y)| (x + b, y + b))); Scelta::facce(self, fb..self.f.len() as u32) }
    /// Copia delle sole facce date.
    pub fn parte(&self, f: &BTreeSet<u32>) -> Poli { let mut o = self.clone(); let mut i = 0; o.f.retain(|_| { i += 1; f.contains(&(i - 1)) }); o.compatta(); o }
    pub fn duplica(&mut self, f: &BTreeSet<u32>) -> Scelta { let p = self.parte(f); self.accoda(&p, Mat4::IDENTITY) }
    pub fn capovolgi(&mut self, f: &BTreeSet<u32>) { for i in f { let g = &mut self.f[*i as usize]; g.v.reverse(); g.uv.reverse(); } }
    /// Rende coerente il verso delle facce e lo gira verso l'esterno.
    pub fn verso_fuori(&mut self) { for is in self.isole() { let r = self.rete(); let mut giro: HashMap<u32, bool> = HashMap::new(); for s in &is { if giro.contains_key(s) { continue; } giro.insert(*s, false); let mut q = VecDeque::from([*s]); while let Some(f) = q.pop_front() { let gf = giro[&f]; for (k, (a, b)) in self.lati(f).enumerate() { let _ = k; let v = &r.e[&sp(a, b)]; if v.len() != 2 { continue; } let (g, j) = if v[0].0 == f { v[1] } else { v[0] }; if g == f || giro.contains_key(&g) { continue; } let stesso = self.f[g as usize].v[j] == a; giro.insert(g, gf != stesso); q.push_back(g); } } } let da: BTreeSet<u32> = giro.iter().filter(|x| *x.1).map(|x| *x.0).collect(); self.capovolgi(&da); let c = is.iter().flat_map(|f| &self.f[*f as usize].v).map(|v| self.v[*v as usize]).sum::<Vec3>() / is.iter().map(|f| self.f[*f as usize].v.len()).sum::<usize>().max(1) as f32; let vol: f32 = is.iter().map(|f| (self.centro(*f) - c).dot(self.area2(*f))).sum(); if vol < 0.0 { self.capovolgi(&is.iter().copied().collect()); } } }
    /// Fonde i vertici più vicini della distanza data. Restituisce quanti ne ha tolti.
    pub fn salda(&mut self, v: &BTreeSet<u32>, dist: f32) -> usize { let d = dist.max(1e-6); let c = |p: Vec3| (p / d).floor().as_ivec3(); let mut g: HashMap<IVec3, Vec<u32>> = HashMap::new(); let mut m = HashMap::new(); for i in v { let p = self.v[*i as usize]; let k = c(p); let mut t = None; 'f: for x in -1..=1 { for y in -1..=1 { for z in -1..=1 { if let Some(l) = g.get(&(k + ivec3(x, y, z))) { for j in l { if self.v[*j as usize].distance(p) <= d { t = Some(*j); break 'f; } } } } } } match t { Some(j) => { m.insert(*i, j); } None => g.entry(k).or_default().push(*i) } } let n = m.len(); if n > 0 { self.rimpiazza(&m); self.compatta(); } n }
    pub fn unisci_al_centro(&mut self, v: &BTreeSet<u32>) -> Scelta { let Some(a) = v.iter().next().copied() else { return Scelta::default() }; let c = v.iter().map(|i| self.v[*i as usize]).sum::<Vec3>() / v.len() as f32; self.v[a as usize] = c; self.rimpiazza(&v.iter().skip(1).map(|i| (*i, a)).collect()); let m = self.compatta(); Scelta::vertici(self, m[a as usize]) }
    /// Copia riflessa attorno a un asse passante per `c`. Ogni vertice che sta sul piano si salda alla propria immagine, mai ad altri pezzi; le facce che ci giacciono sopra finirebbero dentro il solido e spariscono.
    pub fn specchia(&mut self, asse: usize, c: f32, tieni_positivo: Option<bool>, soglia: f32) {
        let mut n = Vec3::ZERO; n[asse] = 1.0; if let Some(p) = tieni_positivo { self.taglia(Vec3::ZERO.with_axis(asse, c), if p { -n } else { n }, true, false); } let sul: Vec<bool> = self.v.iter().map(|v| (v[asse] - c).abs() < soglia).collect(); for (v, s) in self.v.iter_mut().zip(&sul) { if *s { v[asse] = c; } } self.f.retain(|f| !f.v.iter().all(|v| sul[*v as usize]));
        // si salda solo dove il taglio ha lasciato un bordo aperto: chi sfiora il piano con uno spigolo resta un pezzo a sé
        let bordo: BTreeSet<u32> = self.rete().e.into_iter().filter(|(e, f)| f.len() == 1 && sul[e.0 as usize] && sul[e.1 as usize]).flat_map(|(e, _)| [e.0, e.1]).collect(); let k = self.v.len() as u32; let mut o = self.clone(); for p in &mut o.v { p[asse] = 2.0 * c - p[asse]; } o.capovolgi(&(0..o.f.len() as u32).collect()); self.accoda(&o, Mat4::IDENTITY); self.rimpiazza(&bordo.into_iter().map(|i| (i + k, i)).collect()); self.compatta();
    }

    // -------------------------------------------------------------- semplificare
    /// Riduce i triangoli togliendo prima gli spigoli che si notano meno (errore quadrico). I bordi aperti e gli spigoli vivi resistono.
    pub fn riduci(&mut self, arrivo: usize) {
        if self.tris() <= arrivo { return; } let mut t: Vec<Faccia> = vec![]; for i in 0..self.f.len() as u32 { let f = &self.f[i as usize]; for q in self.triangoli(i) { t.push(Faccia { v: q.map(|j| f.v[j]).to_vec(), uv: q.map(|j| f.uv[j]).to_vec(), asp: f.asp }); } } self.f = t; let nv = self.v.len(); type Q = [f64; 10]; let mut q: Vec<Q> = vec![[0.0; 10]; nv];
        let piano = |n: DVec3, d: f64, w: f64| -> Q { [n.x * n.x, n.x * n.y, n.x * n.z, n.x * d, n.y * n.y, n.y * n.z, n.y * d, n.z * n.z, n.z * d, d * d].map(|x| x * w) }; let somma = |a: &mut Q, b: &Q| for i in 0..10 { a[i] += b[i]; }; let err = |q: &Q, p: DVec3| q[0] * p.x * p.x + 2.0 * q[1] * p.x * p.y + 2.0 * q[2] * p.x * p.z + 2.0 * q[3] * p.x + q[4] * p.y * p.y + 2.0 * q[5] * p.y * p.z + 2.0 * q[6] * p.y + q[7] * p.z * p.z + 2.0 * q[8] * p.z + q[9];
        let r = self.rete(); for i in 0..self.f.len() as u32 { let a = self.area2(i).as_dvec3(); let n = a.normalize_or_zero(); let p = self.v[self.f[i as usize].v[0] as usize].as_dvec3(); let k = piano(n, -n.dot(p), a.length()); for v in &self.f[i as usize].v { somma(&mut q[*v as usize], &k); } } for (e, f) in &r.e { if f.len() == 1 || self.vivi.contains(e) { for x in f { let (a, b) = (self.v[e.0 as usize].as_dvec3(), self.v[e.1 as usize].as_dvec3()); let n = (b - a).cross(self.normale(x.0).as_dvec3()).normalize_or_zero(); let k = piano(n, -n.dot(a), (b - a).length_squared() * 8.0); somma(&mut q[e.0 as usize], &k); somma(&mut q[e.1 as usize], &k); } } }
        let mut di: Vec<HashSet<u32>> = r.v.iter().map(|f| f.iter().copied().collect()).collect(); let mut viva = vec![true; self.f.len()]; let mut giro = vec![0u32; nv]; let mut n = self.f.len(); #[derive(PartialEq)] struct C(f64, u32, u32, u32, u32, Vec3); impl Eq for C {} impl PartialOrd for C { fn partial_cmp(&self, o: &C) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } } impl Ord for C { fn cmp(&self, o: &C) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)).then(o.2.cmp(&self.2)) } } let mut h = std::collections::BinaryHeap::new();
        let costo = |v: &[Vec3], q: &[Q], a: u32, b: u32| -> (f64, Vec3) { let mut k = q[a as usize]; somma(&mut k, &q[b as usize]); let (pa, pb) = (v[a as usize].as_dvec3(), v[b as usize].as_dvec3()); let m = DMat3::from_cols(dvec3(k[0], k[1], k[2]), dvec3(k[1], k[4], k[5]), dvec3(k[2], k[5], k[7])); let mut c = vec![pa, pb, (pa + pb) * 0.5]; if m.determinant().abs() > 1e-9 { let x = m.inverse() * -dvec3(k[3], k[6], k[8]); if x.is_finite() && x.distance(pa) < pa.distance(pb) * 2.0 { c.push(x); } } let l = pa.distance_squared(pb) * 1e-6; c.into_iter().map(|p| (err(&k, p).max(0.0) + l, p.as_vec3())).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap() }; for e in r.e.keys() { let (c, p) = costo(&self.v, &q, e.0, e.1); h.push(C(c, e.0, e.1, 0, 0, p)); }
        while n > arrivo { let Some(C(_, a, b, ga, gb, p)) = h.pop() else { break }; if giro[a as usize] != ga || giro[b as usize] != gb || di[a as usize].is_empty() || di[b as usize].is_empty() { continue; }
            // non deve ribaltare facce né pizzicare la superficie
            let mut male = false; for (x, y) in [(a, b), (b, a)] { for f in &di[x as usize] { let g = &self.f[*f as usize]; if g.v.contains(&y) { continue; } let q: Vec<Vec3> = g.v.iter().map(|v| self.v[*v as usize]).collect(); let s: Vec<Vec3> = g.v.iter().map(|v| if *v == x { p } else { self.v[*v as usize] }).collect(); let (na, nb) = ((q[1] - q[0]).cross(q[2] - q[0]), (s[1] - s[0]).cross(s[2] - s[0])); if na.normalize_or_zero().dot(nb.normalize_or_zero()) < 0.2 { male = true; } } } let vic = |x: u32| -> HashSet<u32> { di[x as usize].iter().flat_map(|f| self.f[*f as usize].v.clone()).collect() }; if !male && vic(a).intersection(&vic(b)).count() > 4 { male = true; } if male { continue; }
            self.v[a as usize] = p; let qb = q[b as usize]; somma(&mut q[a as usize], &qb); let fb: Vec<u32> = di[b as usize].drain().collect(); for f in fb { if self.f[f as usize].v.contains(&a) { viva[f as usize] = false; n -= 1; for v in self.f[f as usize].v.clone() { di[v as usize].remove(&f); } } else { for v in &mut self.f[f as usize].v { if *v == b { *v = a; } } di[a as usize].insert(f); } } giro[a as usize] += 1; giro[b as usize] += 1; let vv: BTreeSet<u32> = di[a as usize].iter().flat_map(|f| self.f[*f as usize].v.clone()).filter(|v| *v != a).collect(); for v in vv { let (x, y) = sp(a, v); let (c, p) = costo(&self.v, &q, x, y); h.push(C(c, x, y, giro[x as usize], giro[y as usize], p)); } }
        let mut i = 0; self.f.retain(|_| { i += 1; viva[i - 1] }); self.vivi.clear(); self.compatta(); self.quadrangola(None, 6.0);
    }
}
trait ConAsse { fn with_axis(self, i: usize, x: f32) -> Self; }
impl ConAsse for Vec3 { fn with_axis(mut self, i: usize, x: f32) -> Vec3 { self[i] = x; self } }
