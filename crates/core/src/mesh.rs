//! Mesh procedurali: generatori con UV pensate per i VFX e una pila di modificatori, tutti animabili.
use crate::schema::{Props, Spec};
use crate::value::*;
use glam::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeshData { pub pos: Vec<Vec3>, pub nrm: Vec<Vec3>, pub uv: Vec<Vec2>, pub col: Vec<[f32; 4]>, pub idx: Vec<u32>,
    /// A quale pezzo appartiene ogni vertice, quando si sa (modelli rotti a mano): due pezzi che si toccano restano distinti. Vuoto = si deduce da chi è attaccato a chi.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub pz: Vec<u32> }

impl MeshData {
    pub fn tris(&self) -> usize { self.idx.len() / 3 }
    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 { self.pos.push(p); self.nrm.push(n); self.uv.push(uv); self.col.push([1.0; 4]); self.pos.len() as u32 - 1 }
    pub fn bounds(&self) -> (Vec3, Vec3) { if self.pos.is_empty() { return (Vec3::ZERO, Vec3::ZERO); } self.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p))) }
    pub fn append(&mut self, o: &MeshData, m: Mat4) {
        let b = self.pos.len() as u32;
        let nm = Mat3::from_mat4(m).inverse().transpose();
        self.pos.extend(o.pos.iter().map(|p| m.transform_point3(*p)));
        self.nrm.extend(o.nrm.iter().map(|n| (nm * *n).normalize_or_zero()));
        self.uv.extend(&o.uv); self.col.extend(&o.col);
        if (self.pz.len() == b as usize && b > 0 || o.pz.len() == o.pos.len()) && !(self.pz.is_empty() && o.pz.is_empty()) { if self.pz.len() != b as usize { self.pz = vec![0; b as usize]; } let k = self.pz.iter().max().map_or(0, |x| x + 1); if o.pz.len() == o.pos.len() { self.pz.extend(o.pz.iter().map(|x| x + k)); } else { self.pz.extend(vec![k; o.pos.len()]); } } else { self.pz.clear(); }
        let flip = Mat3::from_mat4(m).determinant() < 0.0;
        for t in o.idx.chunks(3) { if flip { self.idx.extend([b + t[0], b + t[2], b + t[1]]) } else { self.idx.extend([b + t[0], b + t[1], b + t[2]]) } }
    }
    pub fn recalc(&mut self) {
        // normali morbide: vertici nella stessa posizione condividono la media, così le giunture UV non si vedono
        let mut acc: std::collections::HashMap<[i32; 3], Vec3> = Default::default();
        let k = |p: Vec3| [(p.x * 2048.0).round() as i32, (p.y * 2048.0).round() as i32, (p.z * 2048.0).round() as i32];
        for t in self.idx.chunks(3) { let (a, b, c) = (self.pos[t[0] as usize], self.pos[t[1] as usize], self.pos[t[2] as usize]); let n = (b - a).cross(c - a); for i in t { *acc.entry(k(self.pos[*i as usize])).or_default() += n; } }
        for i in 0..self.pos.len() { self.nrm[i] = acc.get(&k(self.pos[i])).copied().unwrap_or(Vec3::Y).normalize_or(Vec3::Y); }
    }
    pub fn flat(&mut self) {
        let mut o = MeshData::default();
        for t in self.idx.chunks(3) { let i = [t[0] as usize, t[1] as usize, t[2] as usize]; let n = (self.pos[i[1]] - self.pos[i[0]]).cross(self.pos[i[2]] - self.pos[i[0]]).normalize_or(Vec3::Y); for j in i { let v = o.v(self.pos[j], n, self.uv[j]); o.col[v as usize] = self.col[j]; if self.pz.len() == self.pos.len() { o.pz.push(self.pz[j]); } o.idx.push(v); } }
        *self = o;
    }
    fn retro(&mut self, pz: &[u32]) { if !pz.is_empty() { self.pz = [pz, pz].concat(); } }
    /// Numero del pezzo per ogni vertice, da 0 in su, e quanti sono.
    pub fn pezzi(&self) -> (Vec<u32>, usize) {
        let mut nuovo: std::collections::HashMap<u32, u32> = Default::default(); if self.pz.len() == self.pos.len() { let v = self.pz.iter().map(|x| { let n = nuovo.len() as u32; *nuovo.entry(*x).or_insert(n) }).collect(); return (v, nuovo.len()); }
        let mut p: Vec<u32> = (0..self.pos.len() as u32).collect(); fn rad(p: &mut [u32], mut i: u32) -> u32 { while p[i as usize] != i { p[i as usize] = p[p[i as usize] as usize]; i = p[i as usize]; } i }
        let mut m: std::collections::HashMap<[i32; 3], u32> = Default::default(); for i in 0..self.pos.len() { let q = self.pos[i] * 2048.0; let k = [q.x.round() as i32, q.y.round() as i32, q.z.round() as i32]; let j = *m.entry(k).or_insert(i as u32); let (a, b) = (rad(&mut p, i as u32), rad(&mut p, j)); p[a as usize] = b; } for t in self.idx.chunks_exact(3) { let a = rad(&mut p, t[0]); for j in &t[1..] { let b = rad(&mut p, *j); p[b as usize] = a; } }
        let v = (0..self.pos.len() as u32).map(|i| { let r = rad(&mut p, i); let n = nuovo.len() as u32; *nuovo.entry(r).or_insert(n) }).collect(); (v, nuovo.len())
    }
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) { self.idx.extend([a, b, c, a, c, d]); }
    /// Griglia parametrica: f(u, v) -> posizione, UV = (u, 1 - v)
    pub fn grid(nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3) -> MeshData {
        let (nu, nv) = (nu.max(1), nv.max(1)); let mut m = MeshData::default();
        for j in 0..=nv { for i in 0..=nu { let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32); m.v(f(u, v), Vec3::Y, vec2(u, 1.0 - v)); } }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 { for i in 0..nu as u32 { let a = j * w + i; m.quad(a, a + 1, a + w + 1, a + w); } }
        m.recalc(); m
    }
    /// Versione compatta per l'export: (posizioni, normali, uv, colori, indici)
    pub fn sanitize(&mut self) { for p in &mut self.pos { if !p.is_finite() { *p = Vec3::ZERO; } } for n in &mut self.nrm { if !n.is_finite() || n.length_squared() < 1e-6 { *n = Vec3::Y; } } self.idx.truncate(self.idx.len() / 3 * 3); }
}

pub fn euler(d: Vec3) -> Quat { Quat::from_euler(EulerRot::YXZ, d.y.to_radians(), d.x.to_radians(), d.z.to_radians()) }

const A: &str = "Attacco"; const R: &str = "Rotazione e volume"; const SO: &str = "Solidi"; const ST: &str = "Strisce";
pub fn gen_specs() -> Vec<Spec> {
    let n = Spec::new;
    vec![
        n("g.crescent", "Mezzaluna", A, "Lama d'arco per fendenti: U dalla coda alla testa, V dal bordo interno a quello esterno").f("radius", 6.0, 0.1, 200.0, "Raggio esterno").f("width", 2.6, 0.01, 100.0, "Larghezza al centro").f("arc", 170.0, 5.0, 360.0, "Apertura in gradi, centrata in avanti (-Z)").f("tail", 0.05, 0.0, 1.0, "Larghezza della coda").f("head", 0.35, 0.0, 1.0, "Larghezza della testa").f("peak", 0.62, 0.05, 0.95, "Dove è più larga").f("dome", 0.35, -10.0, 10.0, "Bombatura").f("rise", 0.0, -30.0, 30.0, "Differenza di altezza tra coda e testa").i("segments", 40, 3, 200, "Dettaglio").i("rows", 4, 1, 16, "Righe"),
        n("g.quad", "Piano", A, "Quadrato per segni a terra o carte").f("width", 4.0, 0.01, 500.0, "Larghezza").f("height", 4.0, 0.01, 500.0, "Altezza").en("plane", &["ground", "front", "side"], "Orientamento").i("div", 1, 1, 64, "Suddivisioni"),
        n("g.ring", "Anello", A, "Corona piatta o svasata: U attorno, V dall'interno all'esterno").f("radius", 5.0, 0.01, 300.0, "Raggio esterno").f("width", 1.6, 0.01, 300.0, "Larghezza").f("lift", 0.0, -50.0, 50.0, "Altezza del bordo esterno").f("curl", 0.0, -3.0, 3.0, "Curvatura del profilo").f("arc", 360.0, 1.0, 360.0, "Apertura").i("segments", 64, 3, 256, "Dettaglio").i("rows", 2, 1, 16, "Righe").f("tile", 1.0, 0.1, 32.0, "Ripetizioni UV attorno"),
        n("g.disc", "Disco", A, "Disco con UV piatte (per texture disegnate) o radiali").f("radius", 4.0, 0.01, 300.0, "Raggio").f("cone", 0.0, -50.0, 50.0, "Altezza del centro").i("segments", 48, 3, 256, "Dettaglio").en("uvs", &["planar", "radial"], "UV"),
        n("g.crown", "Corona / splash", A, "Corona svasata con punte, per impatti e schizzi").f("radius", 3.0, 0.1, 100.0, "Raggio alla base").f("height", 3.0, 0.01, 100.0, "Altezza").f("flare", 1.7, 0.1, 6.0, "Quanto si apre in cima").i("spikes", 11, 0, 64, "Punte").f("spike", 0.6, 0.0, 1.0, "Profondità delle punte").f("random", 0.5, 0.0, 1.0, "Irregolarità").f("curl", 0.5, -2.0, 3.0, "Curvatura").i("segments", 72, 6, 256, "Dettaglio").i("rows", 6, 1, 24, "Righe").i("seed", 1, 0, 9999, "Seme"),
        n("g.burst", "Esplosione di punte", A, "Coni che partono dal centro: impatti e lampi").i("count", 18, 1, 200, "Punte").v2("length", [3.0, 6.0], 0.01, 200.0, "Lunghezza minima e massima").f("base", 0.28, 0.005, 20.0, "Spessore").i("sides", 4, 3, 12, "Lati").f("inner", 0.4, 0.0, 50.0, "Distanza dal centro").f("cone", 180.0, 1.0, 180.0, "Apertura: 180 = sfera, 90 = mezza, verso l'alto").f("flat", 0.0, 0.0, 1.0, "Schiaccia sul piano").i("seed", 1, 0, 9999, "Seme"),
        n("g.lathe", "Tornio", R, "Superficie di rivoluzione con profilo libero: tornado, colonne di fuoco, cupole, onde").cv("profile", &[(0.0, 0.35), (0.5, 0.55), (1.0, 1.0)], 0.0, 1.0, "Raggio lungo l'altezza").f("radius", 3.0, 0.01, 200.0, "Raggio massimo").f("height", 8.0, 0.0, 500.0, "Altezza").f("twist", 0.0, -3600.0, 3600.0, "Avvitamento delle UV e della forma").f("sway", 0.0, -20.0, 20.0, "Serpeggia lungo l'altezza").f("sway_turns", 1.0, 0.0, 10.0, "Quante volte serpeggia").f("sway_phase", 0.0, -10.0, 10.0, "Fase").i("segments", 40, 3, 200, "Dettaglio attorno").i("rows", 16, 1, 100, "Dettaglio in altezza").f("tile", 1.0, 0.1, 32.0, "Ripetizioni UV attorno").f("arc", 360.0, 1.0, 360.0, "Apertura"),
        n("g.tube", "Tubo / cono", R, "Cilindro aperto").f("r0", 2.0, 0.0, 200.0, "Raggio in basso").f("r1", 2.0, 0.0, 200.0, "Raggio in alto").f("height", 6.0, 0.0, 500.0, "Altezza").f("bulge", 0.0, -5.0, 5.0, "Rigonfiamento").f("twist", 0.0, -3600.0, 3600.0, "Avvitamento").i("segments", 32, 3, 200, "Dettaglio").i("rows", 8, 1, 100, "Righe").f("tile", 1.0, 0.1, 32.0, "Ripetizioni UV").b("caps", false, "Chiudi le estremità"),
        n("g.sphere", "Sfera / cupola", R, "Sfera, cupola o calotta").f("radius", 3.0, 0.01, 300.0, "Raggio").f("cover", 1.0, 0.02, 1.0, "1 = sfera, 0.5 = cupola").i("segments", 40, 3, 200, "Dettaglio").i("rows", 20, 2, 100, "Righe").f("tile", 1.0, 0.1, 32.0, "Ripetizioni UV"),
        n("g.torus", "Ciambella", R, "Toro").f("radius", 3.0, 0.01, 200.0, "Raggio").f("tube", 0.5, 0.001, 100.0, "Raggio del tubo").i("segments", 48, 3, 200, "Dettaglio").i("sides", 12, 3, 64, "Lati").f("tile", 4.0, 0.1, 64.0, "Ripetizioni UV"),
        n("g.helix", "Elica", ST, "Nastro che sale a spirale: aure, cariche, scie").f("r0", 2.0, 0.0, 200.0, "Raggio iniziale").f("r1", 2.0, 0.0, 200.0, "Raggio finale").f("height", 6.0, -500.0, 500.0, "Altezza").f("turns", 2.0, 0.01, 40.0, "Giri").f("width", 0.8, 0.001, 100.0, "Larghezza").cv("taper", &[(0.0, 0.0), (0.2, 1.0), (0.8, 1.0), (1.0, 0.0)], 0.0, 1.0, "Larghezza lungo il nastro").f("lean", 0.0, -90.0, 90.0, "Inclinazione del nastro").i("strands", 1, 1, 16, "Nastri").i("segments", 80, 4, 600, "Dettaglio"),
        n("g.path", "Nastro su curva", ST, "Nastro o tubo lungo una curva di Bezier").v3("a", [0.0, 0.0, 0.0], -500.0, 500.0, "Inizio").v3("ha", [0.0, 4.0, 0.0], -500.0, 500.0, "Maniglia iniziale (relativa)").v3("hb", [0.0, 4.0, 0.0], -500.0, 500.0, "Maniglia finale (relativa)").v3("b", [0.0, 0.0, -10.0], -500.0, 500.0, "Fine").f("width", 1.0, 0.001, 100.0, "Larghezza").cv("taper", &[(0.0, 0.2), (0.7, 1.0), (1.0, 0.0)], 0.0, 1.0, "Larghezza lungo la curva").i("sides", 0, 0, 24, "0 = nastro piatto, 3 o più = tubo").f("roll", 0.0, -3600.0, 3600.0, "Torsione").i("segments", 40, 2, 400, "Dettaglio"),
        n("g.cross", "Piani incrociati", ST, "Strisce incrociate visibili da ogni lato: fulmini, raggi di luce").f("width", 1.5, 0.001, 100.0, "Larghezza").f("height", 20.0, 0.01, 1000.0, "Altezza").i("planes", 2, 1, 8, "Piani").f("top", 1.0, 0.0, 5.0, "Larghezza in cima rispetto alla base"),
        n("g.spike", "Spuntone / cristallo", SO, "Cristallo sfaccettato: ghiaccio, roccia, lame").f("radius", 0.7, 0.001, 100.0, "Raggio").f("height", 4.0, 0.01, 300.0, "Altezza").i("sides", 6, 3, 16, "Lati").f("shoulder", 0.62, 0.05, 0.98, "Dove inizia la punta").f("base", 0.65, 0.0, 2.0, "Raggio alla base").f("lean", 0.0, -10.0, 10.0, "Inclinazione della punta").f("random", 0.25, 0.0, 1.0, "Irregolarità").i("seed", 1, 0, 9999, "Seme"),
        n("g.rock", "Roccia", SO, "Sasso sfaccettato").f("radius", 1.0, 0.01, 200.0, "Raggio").i("detail", 2, 0, 5, "Suddivisioni").f("rough", 0.35, 0.0, 1.5, "Asperità").f("scale", 1.2, 0.1, 10.0, "Dimensione dell'asperita'").v3("shape", [1.0, 0.8, 0.95], 0.05, 10.0, "Proporzioni").i("cuts", 5, 0, 24, "Tagli piatti").b("faceted", true, "Facce piatte").i("seed", 1, 0, 9999, "Seme"),
        n("g.box", "Blocco", SO, "Parallelepipedo").v3("size", [1.0; 3], 0.001, 500.0, "Dimensioni"),
        n("g.shards", "Schegge sparse", SO, "Frammenti sparsi in un volume").i("count", 24, 1, 400, "Quanti").f("radius", 3.0, 0.0, 200.0, "Raggio").v2("size", [0.2, 0.9], 0.001, 100.0, "Dimensione").f("long", 2.2, 0.1, 10.0, "Allungamento").f("outward", 0.6, 0.0, 1.0, "Orientati verso l'esterno").i("seed", 1, 0, 9999, "Seme"),
        n("g.petals", "Petali", SO, "Petali curvi attorno a un centro: loto, artigli, lame rotanti").i("count", 8, 1, 64, "Quanti").f("length", 4.0, 0.01, 200.0, "Lunghezza").f("width", 1.4, 0.001, 100.0, "Larghezza").f("open", 45.0, -180.0, 180.0, "Apertura: 0 = in verticale, 90 = piatti").f("curl", 40.0, -360.0, 360.0, "Curvatura").f("inner", 0.4, 0.0, 100.0, "Distanza dal centro").f("cup", 0.25, -2.0, 2.0, "Concavità").i("rows", 10, 1, 60, "Dettaglio"),
        n("g.blade", "Lama", SO, "Lama d'arma con filo e punta").f("length", 4.2, 0.05, 100.0, "Lunghezza").f("width", 0.34, 0.001, 20.0, "Larghezza").f("thick", 0.09, 0.0005, 10.0, "Spessore").f("curve", 0.25, -10.0, 10.0, "Curvatura").f("tip", 0.16, 0.01, 1.0, "Lunghezza della punta").i("rows", 18, 2, 100, "Dettaglio"),
        n("g.edit", "Modello a mano", SO, "Modello costruito faccia per faccia: estrudi, smussa, taglia, scolpisci, rompi in pezzi").f("angolo", 40.0, 0.0, 180.0, "Le facce che si incontrano con un angolo minore di questo sembrano una superficie unica. 0 = tutte sfaccettate").i("suddividi", 0, 0, 3, "Superficie morbida: ogni livello arrotonda la forma e quadruplica le facce").en("specchio", &["no", "x", "y", "z"], "Specchio dal vivo: modelli una metà (quella positiva) e l'altra segue"),
        n("g.import", "Mesh importata", SO, "Modello importato da un file").asset("data", "blob", "File importato").f("scale", 1.0, 0.0001, 1000.0, "Scala"),
        n("g.sequenza", "Sequenza di forme", SO, "Un modello che cambia forma fotogramma per fotogramma: tessuti, fluidi, muscoli e simulazioni arrivati da Blender").asset("data", "blob", "Fotogrammi importati").f("fase", 0.0, 0.0, 1.0, "A che punto della sequenza siamo: 0 il primo fotogramma, 1 l'ultimo").b("fluida", true, "Passa gradualmente da un fotogramma all'altro (se i vertici restano gli stessi)").f("scale", 1.0, 0.0001, 1000.0, "Scala"),
    ]
}
pub fn mod_specs() -> Vec<Spec> {
    let n = Spec::new; const O: &str = "Modificatori";
    vec![
        n("m.transform", "Trasforma", O, "Sposta, ruota, scala i vertici").v3("pos", [0.0; 3], -500.0, 500.0, "Spostamento").v3("rot", [0.0; 3], -3600.0, 3600.0, "Rotazione").v3("scale", [1.0; 3], -100.0, 100.0, "Scala"),
        n("m.uvluce", "Ombra cartoon nelle UV", O, "Stende la texture secondo la luce: in basso i toni in ombra, in alto quelli chiari. Con la superficie energia dà volumi in stile anime senza bisogno di luci").v2("luce", [55.0, 40.0], -180.0, 180.0, "Altezza e direzione della luce").f("contrasto", 1.0, 0.1, 4.0, "Quanto è netto il passaggio").f("sposta", 0.0, -1.0, 1.0, "Più in luce o più in ombra").i("colonne", 4, 1, 8, "Colonne del foglio di texture"),
        n("m.twist", "Torci", O, "Avvita lungo un asse").f("angle", 90.0, -7200.0, 7200.0, "Gradi in totale").en("axis", &["y", "x", "z"], "Asse"),
        n("m.bend", "Piega", O, "Curva la mesh").f("angle", 45.0, -720.0, 720.0, "Gradi").en("axis", &["y", "x", "z"], "Lungo quale asse").f("dir", 0.0, -360.0, 360.0, "Verso quale lato"),
        n("m.taper", "Rastrema", O, "Scala la sezione lungo un asse").cv("curve", &[(0.0, 1.0), (1.0, 0.2)], 0.0, 3.0, "Scala dal basso all'alto").en("axis", &["y", "x", "z"], "Asse"),
        n("m.noise", "Rumore", O, "Deforma con rumore").f("amount", 0.4, -50.0, 50.0, "Ampiezza").f("scale", 0.6, 0.01, 20.0, "Frequenza").b("normal", true, "Lungo la normale, altrimenti in tutte le direzioni").f("phase", 0.0, -100.0, 100.0, "Fase: animala per far ribollire la forma").i("seed", 1, 0, 9999, "Seme"),
        n("m.wave", "Onda", O, "Ondulazione sinusoidale").f("amount", 0.5, -50.0, 50.0, "Ampiezza").f("length", 3.0, 0.01, 200.0, "Lunghezza d'onda").en("along", &["radial", "x", "y", "z"], "Lungo").en("push", &["y", "normal", "radial"], "Sposta verso").f("phase", 0.0, -100.0, 100.0, "Fase, in cicli"),
        n("m.inflate", "Gonfia", O, "Sposta lungo le normali").f("amount", 0.2, -50.0, 50.0, "Quantità"),
        n("m.radial", "Copia radiale", O, "Ripete attorno all'asse Y").i("count", 6, 1, 128, "Copie").f("radius", 0.0, -200.0, 200.0, "Distanza dal centro").f("arc", 360.0, 1.0, 360.0, "Apertura").f("tilt", 0.0, -180.0, 180.0, "Inclinazione verso l'esterno").f("random", 0.0, 0.0, 1.0, "Variazione").i("seed", 1, 0, 9999, "Seme"),
        n("m.array", "Copia in fila", O, "Ripete lungo una direzione").i("count", 3, 1, 128, "Copie").v3("offset", [2.0, 0.0, 0.0], -200.0, 200.0, "Spostamento").v3("rot", [0.0; 3], -360.0, 360.0, "Rotazione per copia").f("scale", 1.0, 0.1, 3.0, "Scala per copia"),
        n("m.mirror", "Specchia", O, "Aggiunge la copia speculare").en("axis", &["x", "y", "z"], "Asse"),
        n("m.solid", "Spessore", O, "Dà spessore a una superficie").f("thickness", 0.15, 0.0001, 50.0, "Spessore"),
        n("m.flip", "Facce", O, "Inverte o raddoppia le facce").en("mode", &["double", "flip"], "double = visibile da entrambi i lati anche senza DoubleSided"),
        n("m.uv", "UV", O, "Trasforma o riproietta le UV").en("project", &["keep", "planar_y", "planar_z", "cylinder", "sphere"], "Proiezione").v2("scale", [1.0, 1.0], -64.0, 64.0, "Scala").v2("offset", [0.0, 0.0], -64.0, 64.0, "Spostamento").f("rotate", 0.0, -360.0, 360.0, "Rotazione").b("swap", false, "Scambia U e V"),
        n("m.color", "Colore vertici", O, "Sfumatura nei vertici, moltiplicata alla texture").col("bottom", 0xffffff, "In basso").col("top", 0xffffff, "In alto").en("axis", &["y", "x", "z", "u", "v"], "Lungo"),
        n("m.shade", "Ombreggiatura", O, "Facce piatte o morbide").en("mode", &["flat", "smooth"], "Tipo"),
        n("m.subdivide", "Suddividi", O, "Più triangoli, utile prima di deformare").i("times", 1, 1, 4, "Quante volte"),
        n("m.pezzi", "Fai volare i pezzi", O, "Prende ogni pezzo staccato della mesh e lo lancia via: rompi un modello, poi anima questo da 0 a 1 (al contrario per ricomporlo)").f("esplode", 0.5, 0.0, 1.0, "Quanto è avanti l'esplosione: animalo da 0 a 1").f("spinta", 5.0, -200.0, 200.0, "Quanto lontano arrivano, in stud. Negativo = verso il centro").v3("centro", [0.0; 3], -200.0, 200.0, "Da dove parte la spinta").v3("verso", [0.0; 3], -200.0, 200.0, "Spinta in più uguale per tutti, ad esempio nella direzione del colpo").f("cade", 0.0, -200.0, 200.0, "Quanto scendono alla fine").f("giro", 260.0, 0.0, 3600.0, "Gradi di rotazione alla fine").f("ritardo", 0.25, 0.0, 0.95, "I pezzi lontani dal centro partono dopo: la rottura si propaga").f("svanisce", 1.0, 0.0, 1.0, "Quanto si rimpiccioliscono alla fine: 1 = spariscono, come nelle scene anime").f("caso", 0.5, 0.0, 1.0, "Quanto ogni pezzo fa di testa sua").i("seed", 1, 0, 9999, "Seme"),
        n("m.pivot", "Centra", O, "Sposta l'origine").en("to", &["center", "bottom", "top"], "Dove"),
    ]
}

fn noise3(p: Vec3, seed: f32) -> f32 {
    let i = p.floor(); let f = p - i; let w = f * f * (Vec3::splat(3.0) - f * 2.0); let mut r = [0f32; 8];
    for (k, x) in r.iter_mut().enumerate() { let o = vec3((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2 & 1) as f32); let c = i + o; let mut g = Rng::new((c.x as i32 as u32).wrapping_mul(73856093) ^ (c.y as i32 as u32).wrapping_mul(19349663) ^ (c.z as i32 as u32).wrapping_mul(83492791), seed as u32); *x = g.dir().dot(f - o); }
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(l(r[0], r[1], w.x), l(r[2], r[3], w.x), w.y), l(l(r[4], r[5], w.x), l(r[6], r[7], w.x), w.y), w.z) * 1.6
}
pub fn fbm3(p: Vec3, oct: i32, seed: f32) -> f32 { let (mut s, mut a, mut q) = (0.0, 0.5, p); for i in 0..oct { s += noise3(q, seed + i as f32 * 7.0) * a; a *= 0.5; q *= 2.03; } s }

fn revolve(nu: usize, nv: usize, tile: f32, arc: f32, f: impl Fn(f32) -> (f32, f32), twist: f32, off: impl Fn(f32) -> Vec3) -> MeshData {
    let mut m = MeshData::grid(nu, nv, |u, v| { let (r, y) = f(v); let a = (u * arc + twist * v).to_radians(); vec3(a.sin() * r, y, -a.cos() * r) + off(v) });
    for u in &mut m.uv { u.x *= tile; }
    m
}
fn ribbon(n: usize, f: impl Fn(f32) -> (Vec3, Vec3, f32)) -> MeshData { MeshData::grid(n, 1, |u, v| { let (c, side, w) = f(u); c + side * w * (v - 0.5) }) }
fn cone(base: Vec3, tip: Vec3, r: f32, sides: usize) -> MeshData {
    let d = (tip - base).normalize_or(Vec3::Y); let (a, b) = d.any_orthonormal_pair(); let mut m = MeshData::default();
    for i in 0..sides { let (t0, t1) = (i as f32 / sides as f32 * TAU, (i + 1) as f32 / sides as f32 * TAU); let p = |t: f32| base + (a * t.cos() + b * t.sin()) * r; let (p0, p1) = (p(t0), p(t1)); let n = (p1 - p0).cross(tip - p0).normalize_or(Vec3::Y); let v0 = m.v(p0, n, vec2(i as f32 / sides as f32, 1.0)); let v1 = m.v(p1, n, vec2((i + 1) as f32 / sides as f32, 1.0)); let v2 = m.v(tip, n, vec2((i as f32 + 0.5) / sides as f32, 0.0)); m.idx.extend([v0, v1, v2]); }
    m
}
pub fn ico(detail: i32) -> MeshData {
    let t = (1.0 + 5f32.sqrt()) / 2.0; let mut p: Vec<Vec3> = [(-1., t, 0.), (1., t, 0.), (-1., -t, 0.), (1., -t, 0.), (0., -1., t), (0., 1., t), (0., -1., -t), (0., 1., -t), (t, 0., -1.), (t, 0., 1.), (-t, 0., -1.), (-t, 0., 1.)].iter().map(|a| vec3(a.0, a.1, a.2).normalize()).collect();
    let mut f: Vec<[u32; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    for _ in 0..detail { let mut c = std::collections::HashMap::new(); let mut g = vec![]; for t in &f { let mut mid = |a: u32, b: u32| *c.entry((a.min(b), a.max(b))).or_insert_with(|| { p.push(((p[a as usize] + p[b as usize]) * 0.5).normalize()); p.len() as u32 - 1 }); let (a, b, d) = (mid(t[0], t[1]), mid(t[1], t[2]), mid(t[2], t[0])); g.extend([[t[0], a, d], [t[1], b, a], [t[2], d, b], [a, b, d]]); } f = g; }
    let mut m = MeshData::default(); for q in p { m.v(q, q, vec2(q.x.atan2(-q.z) / TAU + 0.5, 0.5 - q.y.asin() / PI)); } m.idx = f.concat(); m
}
pub fn box_mesh(s: Vec3) -> MeshData {
    let mut m = MeshData::default(); let h = s * 0.5;
    for (n, u, v) in [(Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)] {
        let q = |a: f32, b: f32| (n + u * a + v * b) * h; let (a, b, c, d) = (m.v(q(-1., -1.), n, vec2(0., 1.)), m.v(q(1., -1.), n, vec2(1., 1.)), m.v(q(1., 1.), n, vec2(1., 0.)), m.v(q(-1., 1.), n, vec2(0., 0.))); m.quad(a, b, c, d);
    }
    m
}
pub fn bez(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 { let i = 1.0 - t; a * i * i * i + b * 3.0 * i * i * t + c * 3.0 * i * t * t + d * t * t * t }

pub fn generate(g: &Props, t: f32, blob: &dyn Fn(&str) -> Option<MeshData>) -> MeshData {
    let f = |n: &str| g.f(n, t); let i = |n: &str| g.i(n, t).max(0) as usize; let seed = g.p.get("seed").map(|s| s.f(t)).unwrap_or(1.0);
    match g.kind.as_str() {
        "g.crescent" => {
            let (r, w, arc, tail, head, peak, dome, rise) = (f("radius"), f("width"), f("arc"), f("tail"), f("head"), f("peak").clamp(0.02, 0.98), f("dome"), f("rise"));
            MeshData::grid(i("segments"), i("rows"), |u, v| {
                let a = ((u - 0.5) * arc).to_radians();
                let p = if u < peak { let x = u / peak; tail + (1.0 - tail) * (x * PI * 0.5).sin().max(0.0).powf(1.15) } else { let x = (u - peak) / (1.0 - peak); head + (1.0 - head) * (x * PI * 0.5).cos().max(0.0).powf(0.75) };
                let rr = r - w * p * (1.0 - v);
                vec3(a.sin() * rr, dome * (v * PI).sin() * p + rise * (u - 0.5), -a.cos() * rr)
            })
        }
        "g.quad" => { let (w, h) = (f("width"), f("height")); let pl = g.s("plane").to_string(); MeshData::grid(i("div"), i("div"), |u, v| match pl.as_str() { "front" => vec3((u - 0.5) * w, (v - 0.5) * h, 0.0), "side" => vec3(0.0, (v - 0.5) * h, (0.5 - u) * w), _ => vec3((u - 0.5) * w, 0.0, (0.5 - v) * h) }) }
        "g.ring" => { let (r, w, l, c) = (f("radius"), f("width"), f("lift"), f("curl")); let mut m = revolve(i("segments"), i("rows"), f("tile"), f("arc"), |v| (r - w * (1.0 - v), l * v.powf((1.0 + c.max(-0.9)).max(0.1))), 0.0, |_| Vec3::ZERO); if g.f("arc", t) < 359.9 { let k = euler(vec3(0.0, f("arc") * 0.5, 0.0)); for p in &mut m.pos { *p = k * *p; } m.recalc(); } m }
        "g.disc" => { let (r, c) = (f("radius"), f("cone")); let pl = g.s("uvs") == "planar"; let mut m = revolve(i("segments"), 4, 1.0, 360.0, |v| (r * v, c * (1.0 - v)), 0.0, |_| Vec3::ZERO); if pl { for k in 0..m.pos.len() { m.uv[k] = vec2(m.pos[k].x / r * 0.5 + 0.5, m.pos[k].z / r * 0.5 + 0.5); } } m }
        "g.crown" => {
            let (r, h, fl, sp, dp, rn, cu) = (f("radius"), f("height"), f("flare"), i("spikes") as f32, f("spike"), f("random"), f("curl")); let sd = seed as u32;
            MeshData::grid(i("segments"), i("rows"), |u, v| { let x = (u * sp).fract(); let id = (u * sp).floor() as u32 % (sp as u32).max(1); let mut q = Rng::new(id, sd); let k = 1.0 - rn * q.f() * 0.6; let tri = if sp > 0.0 { 1.0 - dp * (1.0 - (1.0 - (x * 2.0 - 1.0).abs()).powf(0.8)) } else { 1.0 }; let hh = h * tri * (1.0 - dp * 0.6 + dp * 0.6 * k); let a = u * TAU; let rr = r * (1.0 + (fl - 1.0) * v.powf(1.0 + cu)); vec3(a.sin() * rr, hh * v, -a.cos() * rr) })
        }
        "g.burst" => { let l = g.v2("length", t); let (b, inn, cn, fl, sides) = (f("base"), f("inner"), f("cone"), f("flat"), i("sides").max(3)); let mut m = MeshData::default(); for k in 0..i("count") { let mut q = Rng::new(k as u32, seed as u32); let z = 1.0 - q.f() * (1.0 - cn.to_radians().cos()); let a = q.f() * TAU; let s = (1.0 - z * z).max(0.0).sqrt(); let d = vec3(s * a.cos(), z * (1.0 - fl), s * a.sin()).normalize_or(Vec3::Y); let ln = q.range(l.x, l.y); m.append(&cone(d * inn, d * (inn + ln), b * (0.6 + 0.8 * q.f()), sides), Mat4::IDENTITY); } m }
        "g.lathe" => { let pr = g.n("profile", t); let (r, h, sw, st, sp) = (f("radius"), f("height"), f("sway"), f("sway_turns"), f("sway_phase")); revolve(i("segments"), i("rows"), f("tile"), f("arc"), |v| (pr.at(v) * r, v * h), f("twist"), |v| { let a = (v * st + sp) * TAU; vec3(a.sin(), 0.0, a.cos()) * sw * v }) }
        "g.tube" => { let (a, b, h, bu) = (f("r0"), f("r1"), f("height"), f("bulge")); let mut m = revolve(i("segments"), i("rows"), f("tile"), 360.0, |v| ((a + (b - a) * v) * (1.0 + bu * (v * PI).sin()), v * h), f("twist"), |_| Vec3::ZERO); if g.b("caps", t) { for (r, y, up) in [(a, 0.0, false), (b, h, true)] { let mut d = revolve(i("segments"), 1, 1.0, 360.0, |v| (r * v, y), 0.0, |_| Vec3::ZERO); if !up { for q in d.idx.chunks_mut(3) { q.swap(1, 2); } } d.recalc(); m.append(&d, Mat4::IDENTITY); } } m }
        "g.sphere" => { let (r, c) = (f("radius"), f("cover")); let mut m = revolve(i("segments"), i("rows"), f("tile"), 360.0, |v| { let a = PI * (c * (1.0 - v)); (a.sin() * r, a.cos() * r) }, 0.0, |_| Vec3::ZERO); for k in 0..m.pos.len() { m.nrm[k] = m.pos[k].normalize_or(Vec3::Y); } m }
        "g.torus" => { let (r, w, tl) = (f("radius"), f("tube"), f("tile")); let mut m = MeshData::grid(i("segments"), i("sides"), |u, v| { let (a, b) = (u * TAU, -v * TAU); let q = r + w * b.cos(); vec3(a.sin() * q, b.sin() * w, -a.cos() * q) }); for u in &mut m.uv { u.x *= tl; } m }
        "g.helix" => { let (a, b, h, tn, w, ln) = (f("r0"), f("r1"), f("height"), f("turns"), f("width"), f("lean").to_radians()); let tp = g.n("taper", t); let ns = i("strands").max(1); let mut m = MeshData::default(); for s in 0..ns { let ph = s as f32 / ns as f32 * TAU; m.append(&ribbon(i("segments"), |u| { let an = u * tn * TAU + ph; let r = a + (b - a) * u; let d = vec3(an.sin(), 0.0, -an.cos()); (d * r + Vec3::Y * h * u, (Vec3::Y * ln.cos() + d * ln.sin()).normalize(), w * tp.at(u)) }), Mat4::IDENTITY); } m }
        "g.path" => {
            let (a, ha, hb, b) = (g.v3("a", t), g.v3("ha", t), g.v3("hb", t), g.v3("b", t)); let (w, tp, rl) = (f("width"), g.n("taper", t), f("roll").to_radians());
            let at = |u: f32| bez(a, a + ha, b + hb, b, u); let tan = |u: f32| (at((u + 0.01).min(1.0)) - at((u - 0.01).max(0.0))).normalize_or(Vec3::NEG_Z);
            let side = |u: f32| { let d = tan(u); let up = if d.y.abs() > 0.98 { Vec3::X } else { Vec3::Y }; Quat::from_axis_angle(d, rl * u) * d.cross(up).normalize_or(Vec3::X) };
            let s = i("sides"); if s >= 3 { let mut m = MeshData::grid(i("segments"), s, |u, v| { let d = tan(u); let x = side(u); let y = x.cross(d); let an = -v * TAU; at(u) + (x * an.cos() + y * an.sin()) * w * 0.5 * tp.at(u) }); m.recalc(); m } else { ribbon(i("segments"), |u| (at(u), side(u), w * tp.at(u))) }
        }
        "g.cross" => { let (w, h, tp) = (f("width"), f("height"), f("top")); let n = i("planes").max(1); let mut m = MeshData::default(); for k in 0..n { let q = MeshData::grid(1, 1, |u, v| vec3((u - 0.5) * w * (1.0 + (tp - 1.0) * v), v * h, 0.0)); m.append(&q, Mat4::from_rotation_y(k as f32 / n as f32 * PI)); } m }
        "g.spike" => {
            let (r, h, sh, bs, ln, rn) = (f("radius"), f("height"), f("shoulder"), f("base"), f("lean"), f("random")); let n = i("sides").max(3); let mut m = MeshData::default();
            let off: Vec<f32> = (0..n).map(|k| 1.0 + (Rng::new(k as u32, seed as u32).f() - 0.5) * rn).collect(); let ys: Vec<f32> = (0..n).map(|k| sh * (1.0 + (Rng::new(k as u32 + 50, seed as u32).f() - 0.5) * rn * 0.8)).collect();
            let p = |k: usize, rr: f32, y: f32| { let k = k % n; let a = k as f32 / n as f32 * TAU; vec3(a.sin() * rr * r * off[k], y * h, -a.cos() * rr * r * off[k]) + vec3(ln * y, 0.0, 0.0) }; let tip = vec3(ln, h, 0.0);
            for k in 0..n { let (a, b, c, d) = (p(k, bs, 0.0), p(k + 1, bs, 0.0), p(k + 1, 1.0, ys[(k + 1) % n]), p(k, 1.0, ys[k])); let (u0, u1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32); let n1 = (b - a).cross(d - a).normalize_or(Vec3::Y); let q = [m.v(a, n1, vec2(u0, 1.0)), m.v(b, n1, vec2(u1, 1.0)), m.v(c, n1, vec2(u1, 1.0 - sh)), m.v(d, n1, vec2(u0, 1.0 - sh))]; m.quad(q[0], q[1], q[2], q[3]); let n2 = (c - d).cross(tip - d).normalize_or(Vec3::Y); let q = [m.v(d, n2, vec2(u0, 1.0 - sh)), m.v(c, n2, vec2(u1, 1.0 - sh)), m.v(tip, n2, vec2((u0 + u1) * 0.5, 0.0))]; m.idx.extend(q); }
            m
        }
        "g.rock" => {
            let (r, rg, sc, sh) = (f("radius"), f("rough"), f("scale"), g.v3("shape", t)); let mut m = ico(g.i("detail", t));
            for p in &mut m.pos { *p *= 1.0 + fbm3(*p * sc + Vec3::splat(seed * 3.7), 4, seed) * rg; }
            for k in 0..i("cuts") { let d = Rng::new(k as u32, seed as u32 + 77).dir(); let h = 0.68 + 0.2 * Rng::new(k as u32, seed as u32 + 78).f(); for p in &mut m.pos { let x = p.dot(d); if x > h { *p -= d * (x - h); } } }
            for p in &mut m.pos { *p = *p * sh * r; } m.recalc(); if g.b("faceted", t) { m.flat(); } m
        }
        "g.box" => box_mesh(g.v3("size", t)),
        "g.shards" => { let (r, ln, ou, sz) = (f("radius"), f("long"), f("outward"), g.v2("size", t)); let mut m = MeshData::default(); for k in 0..i("count") { let mut q = Rng::new(k as u32, seed as u32); let d = q.dir(); let p = d * r * q.f().powf(0.4); let s = q.range(sz.x, sz.y); let o = q.dir().lerp(d, ou).normalize_or(Vec3::Y); m.append(&cone(p - o * s * ln * 0.3, p + o * s * ln, s * 0.4, 3), Mat4::IDENTITY); m.append(&cone(p - o * s * ln * 0.3, p - o * s * ln * 0.7, s * 0.4, 3), Mat4::IDENTITY); } m }
        "g.petals" => { let (l, w, op, cu, inn, cup) = (f("length"), f("width"), f("open"), f("curl"), f("inner"), f("cup")); let n = i("count").max(1); let one = MeshData::grid(4, i("rows"), |u, v| { let x = (u - 0.5) * 2.0; let pw = (v * PI).sin().max(0.0).powf(0.7) * (1.0 - v * 0.25) + 0.12 * (1.0 - v); let steps = 24; let mut p = Vec2::ZERO; for s in 0..steps { let q = (s as f32 + 0.5) / steps as f32; if q > v { break; } let a = (90.0 - op - cu * q).to_radians(); p += vec2(a.cos(), a.sin()) * l / steps as f32; } vec3(x * w * 0.5 * pw, p.y + cup * x * x * pw, -(inn + p.x)) }); let mut m = MeshData::default(); for k in 0..n { m.append(&one, Mat4::from_rotation_y(k as f32 / n as f32 * TAU)); } m }
        "g.blade" => { let (l, w, th, cv, tp) = (f("length"), f("width"), f("thick"), f("curve"), f("tip")); let mut m = MeshData::grid(4, i("rows"), |u, v| { let k = if v > 1.0 - tp { ((1.0 - v) / tp).max(0.0).powf(0.6) } else { 1.0 }; let a = u * TAU; let c = vec3(0.0, v * l, cv * v * v); let (sx, sz) = match (u * 4.0).round() as i32 % 4 { 0 => (0.0, 1.0), 1 => (1.0, 0.0), 2 => (0.0, -1.0), _ => (-1.0, 0.0) }; let _ = a; c + vec3(sx * th * 0.5 * k, 0.0, sz * w * 0.5 * k) }); m.flat(); m }
        "g.import" => { let mut m = blob(g.s("data")).unwrap_or_else(|| box_mesh(Vec3::ONE)); let s = f("scale"); for p in &mut m.pos { *p *= s; } m }
        _ => crate::fx3d::genera(g, t).or_else(|| crate::forme3d::genera(g, t)).unwrap_or_else(|| box_mesh(Vec3::ONE)),
    }
}

pub fn modify(m: &mut MeshData, g: &Props, t: f32) {
    let f = |n: &str| g.f(n, t); let (lo, hi) = m.bounds(); let ax = |n: &str| match g.s(n) { "x" => 0usize, "z" => 2, _ => 1 }; let ext = (hi - lo).max(Vec3::splat(1e-5));
    match g.kind.as_str() {
        "m.transform" => { let x = Mat4::from_scale_rotation_translation(g.v3("scale", t), euler(g.v3("rot", t)), g.v3("pos", t)); let o = m.clone(); *m = MeshData::default(); m.append(&o, x); }
        "m.uvluce" => { let l = g.v2("luce", t); let (a, b) = (l.x.to_radians(), l.y.to_radians()); let l = Vec3::new(a.cos() * b.sin(), a.sin(), -a.cos() * b.cos()); let c = g.i("colonne", t).max(1) as f32; let (k, sp) = (f("contrasto"), f("sposta")); for i in 0..m.pos.len() { let q = (0.5 + 0.5 * m.nrm[i].dot(l) - 0.5) * k + 0.5 + sp; let col = ((m.pos[i] * 0.21).dot(Vec3::new(1.0, 0.6, 0.8)).sin() * 0.5 + 0.5) * 0.7 + 0.15; m.uv[i] = Vec2::new(col / c, q.clamp(0.01, 0.99)); } }
        "m.twist" => { let a = ax("axis"); let an = f("angle").to_radians(); for p in &mut m.pos { let k = (p[a] - lo[a]) / ext[a]; let d = [Vec3::X, Vec3::Y, Vec3::Z][a]; *p = Quat::from_axis_angle(d, an * k) * *p; } m.recalc(); }
        "m.bend" => { let a = ax("axis"); let tot = f("angle").to_radians(); if tot.abs() > 1e-4 { let d = [Vec3::X, Vec3::Y, Vec3::Z][a]; let side = Quat::from_axis_angle(d, f("dir").to_radians()) * if a == 1 { Vec3::X } else { Vec3::Y }; let r = ext[a] / tot; for p in &mut m.pos { let h = p[a] - lo[a]; let s = p.dot(side); let rest = *p - d * p[a] - side * s; let th = h / r; let q = r - s; *p = rest + d * (lo[a] + th.sin() * q) + side * (r - th.cos() * q); } m.recalc(); } }
        "m.taper" => { let a = ax("axis"); let c = g.n("curve", t); for p in &mut m.pos { let k = c.at((p[a] - lo[a]) / ext[a]); for j in 0..3 { if j != a { p[j] *= k; } } } m.recalc(); }
        "m.noise" => { let (am, sc, ph, sd) = (f("amount"), f("scale"), f("phase"), f("seed")); let nr = g.b("normal", t); for k in 0..m.pos.len() { let p = m.pos[k]; let q = p * sc + vec3(0.0, ph, ph * 0.37); if nr { m.pos[k] = p + m.nrm[k] * fbm3(q, 4, sd) * am * 2.0; } else { m.pos[k] = p + vec3(fbm3(q, 3, sd), fbm3(q + Vec3::splat(31.7), 3, sd), fbm3(q - Vec3::splat(17.3), 3, sd)) * am * 2.0; } } m.recalc(); }
        "m.wave" => { let (am, l, ph) = (f("amount"), f("length").max(1e-3), f("phase")); let (al, pu) = (g.s("along").to_string(), g.s("push").to_string()); for k in 0..m.pos.len() { let p = m.pos[k]; let x = match al.as_str() { "x" => p.x, "y" => p.y, "z" => p.z, _ => vec2(p.x, p.z).length() }; let w = ((x / l - ph) * TAU).sin() * am; m.pos[k] += match pu.as_str() { "normal" => m.nrm[k] * w, "radial" => vec3(p.x, 0.0, p.z).normalize_or_zero() * w, _ => Vec3::Y * w }; } m.recalc(); }
        "m.inflate" => { let a = f("amount"); for k in 0..m.pos.len() { let n = m.nrm[k]; m.pos[k] += n * a; } }
        "m.radial" => { let o = m.clone(); *m = MeshData::default(); let (n, r, arc, tl, rn) = (g.i("count", t).max(1), f("radius"), f("arc"), f("tilt"), f("random")); for k in 0..n { let mut q = Rng::new(k as u32, f("seed") as u32); let a = arc * k as f32 / if arc > 359.9 { n as f32 } else { (n - 1).max(1) as f32 } + q.s() * rn * arc / n as f32 * 0.4; let s = 1.0 + q.s() * rn * 0.45; m.append(&o, Mat4::from_rotation_y(-a.to_radians()) * Mat4::from_translation(vec3(0.0, 0.0, -r * (1.0 + q.s() * rn * 0.15))) * Mat4::from_rotation_x(-(tl + q.s() * rn * 12.0).to_radians()) * Mat4::from_scale(Vec3::splat(s))); } }
        "m.array" => { let o = m.clone(); *m = MeshData::default(); let (of, ro, sc) = (g.v3("offset", t), euler(g.v3("rot", t)), f("scale")); let st = Mat4::from_scale_rotation_translation(Vec3::splat(sc), ro, of); let mut x = Mat4::IDENTITY; for _ in 0..g.i("count", t).max(1) { m.append(&o, x); x = x * st; } }
        "m.mirror" => { let o = m.clone(); let s = match g.s("axis") { "y" => vec3(1., -1., 1.), "z" => vec3(1., 1., -1.), _ => vec3(-1., 1., 1.) }; m.append(&o, Mat4::from_scale(s)); }
        "m.solid" => { let h = f("thickness"); let o = m.clone(); let mut b = o.clone(); for k in 0..b.pos.len() { b.pos[k] -= b.nrm[k] * h; b.nrm[k] = -b.nrm[k]; } for q in b.idx.chunks_mut(3) { q.swap(1, 2); } let n = m.pos.len() as u32; m.append(&b, Mat4::IDENTITY); m.retro(&o.pz); let mut e: std::collections::HashMap<(u32, u32), i32> = Default::default(); for q in o.idx.chunks(3) { for (a, c) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] { *e.entry((a, c)).or_default() += 1; } } let ed: Vec<_> = e.keys().filter(|(a, c)| !e.contains_key(&(*c, *a))).copied().collect(); for (a, c) in ed { m.idx.extend([a, a + n, c + n, a, c + n, c]); } }
        "m.flip" => { if g.s("mode") == "flip" { for q in m.idx.chunks_mut(3) { q.swap(1, 2); } for n in &mut m.nrm { *n = -*n; } } else { let mut b = m.clone(); for q in b.idx.chunks_mut(3) { q.swap(1, 2); } for n in &mut b.nrm { *n = -*n; } let pz = m.pz.clone(); m.append(&b, Mat4::IDENTITY); m.retro(&pz); } }
        "m.uv" => { let (s, o, r, sw) = (g.v2("scale", t), g.v2("offset", t), f("rotate").to_radians(), g.b("swap", t)); let pj = g.s("project").to_string(); let c = (lo + hi) * 0.5; for k in 0..m.uv.len() { let p = m.pos[k]; let mut u = match pj.as_str() { "planar_y" => vec2((p.x - lo.x) / ext.x, (p.z - lo.z) / ext.z), "planar_z" => vec2((p.x - lo.x) / ext.x, 1.0 - (p.y - lo.y) / ext.y), "cylinder" => vec2((p.x - c.x).atan2(-(p.z - c.z)) / TAU + 0.5, 1.0 - (p.y - lo.y) / ext.y), "sphere" => { let d = (p - c).normalize_or(Vec3::Y); vec2(d.x.atan2(-d.z) / TAU + 0.5, 0.5 - d.y.asin() / PI) } _ => m.uv[k] }; if sw { u = vec2(u.y, u.x); } let q = u - 0.5; let q = vec2(q.x * r.cos() - q.y * r.sin(), q.x * r.sin() + q.y * r.cos()); m.uv[k] = q * s + 0.5 + o; } }
        "m.color" => { let (a, b) = (g.v3("bottom", t), g.v3("top", t)); let x = g.s("axis").to_string(); for k in 0..m.pos.len() { let u = match x.as_str() { "u" => m.uv[k].x, "v" => 1.0 - m.uv[k].y, "x" => (m.pos[k].x - lo.x) / ext.x, "z" => (m.pos[k].z - lo.z) / ext.z, _ => (m.pos[k].y - lo.y) / ext.y }.clamp(0.0, 1.0); let c = a.lerp(b, u); m.col[k] = [c.x, c.y, c.z, 1.0]; } }
        "m.shade" => if g.s("mode") == "flat" { m.flat() } else { m.recalc() },
        "m.subdivide" => for _ in 0..g.i("times", t).clamp(1, 4) { if m.tris() > 40000 { break; } let o = m.clone(); m.idx.clear(); let mut c = std::collections::HashMap::new(); for q in o.idx.chunks(3) { let mut mid = |a: u32, b: u32| *c.entry((a.min(b), a.max(b))).or_insert_with(|| { let (a, b) = (a as usize, b as usize); let v = m.v((o.pos[a] + o.pos[b]) * 0.5, (o.nrm[a] + o.nrm[b]).normalize_or(Vec3::Y), (o.uv[a] + o.uv[b]) * 0.5); m.col[v as usize] = std::array::from_fn(|i| (o.col[a][i] + o.col[b][i]) * 0.5); if o.pz.len() == o.pos.len() { m.pz.push(o.pz[a]); } v }); let (a, b, d) = (mid(q[0], q[1]), mid(q[1], q[2]), mid(q[2], q[0])); m.idx.extend([q[0], a, d, a, q[1], b, d, b, q[2], a, b, d]); } },
        "m.pezzi" => {
            let (id, n) = m.pezzi(); let e = f("esplode").clamp(0.0, 1.0); if e < 1e-5 || n == 0 { return; } let (sp, o, vs, ca, gi, ri, sv, cs, sd) = (f("spinta"), g.v3("centro", t), g.v3("verso", t), f("cade"), f("giro").to_radians(), f("ritardo"), f("svanisce"), f("caso"), g.i("seed", t) as u32);
            let mut c = vec![(Vec3::MAX, Vec3::MIN); n]; for (i, k) in id.iter().enumerate() { let q = &mut c[*k as usize]; q.0 = q.0.min(m.pos[i]); q.1 = q.1.max(m.pos[i]); } let c: Vec<Vec3> = c.iter().map(|q| (q.0 + q.1) * 0.5).collect(); let lon = c.iter().map(|q| q.distance(o)).fold(1e-4f32, f32::max);
            let x: Vec<(Vec3, Quat, f32)> = c.iter().enumerate().map(|(i, q)| { let mut r = Rng::new(i as u32, sd * 7 + 3); let d = *q - o; let da = ri * d.length() / lon * (1.0 - cs * 0.3 * r.f()); let u = ((e - da) / (1.0 - da)).clamp(0.0, 1.0); let caso = r.dir(); let dir = (d.normalize_or(caso) + caso * cs * 0.55).normalize_or(caso); let k = 1.0 - (1.0 - u).powf(2.4); let forza = 1.0 - cs * 0.65 * r.f(); let s = 1.0 - sv * { let w = ((u - 0.35) / 0.65).clamp(0.0, 1.0); w * w * (3.0 - 2.0 * w) }; (dir * sp * forza * k + vs * k * (1.0 - cs * 0.4 * r.f()) - Vec3::Y * ca * u * u, Quat::from_axis_angle(r.dir(), gi * (0.45 + r.f() * 0.75) * k), s) }).collect();
            for (i, k) in id.iter().enumerate() { let (mv, q, s) = x[*k as usize]; let ce = c[*k as usize]; m.pos[i] = ce + q * (m.pos[i] - ce) * s + mv; m.nrm[i] = q * m.nrm[i]; }
        }
        "m.pivot" => { let c = (lo + hi) * 0.5; let o = match g.s("to") { "bottom" => vec3(c.x, lo.y, c.z), "top" => vec3(c.x, hi.y, c.z), _ => c }; for p in &mut m.pos { *p -= o; } }
        _ => {}
    }
}

/// Importa un OBJ (posizioni, UV, normali, facce poligonali).
pub fn parse_obj(s: &str) -> Result<MeshData, String> {
    let (mut p, mut u, mut n): (Vec<Vec3>, Vec<Vec2>, Vec<Vec3>) = Default::default(); let mut m = MeshData::default(); let mut has_n = true; let mut map = std::collections::HashMap::new();
    for l in s.lines() {
        let mut w = l.split_whitespace(); let k = w.next().unwrap_or("");
        let nums = || -> Vec<f32> { l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect() };
        match k {
            "v" => { let v = nums(); if v.len() < 3 { return Err("vertice incompleto".into()); } p.push(vec3(v[0], v[1], v[2])) }
            "vt" => { let v = nums(); if v.len() < 2 { continue; } u.push(vec2(v[0], 1.0 - v[1])) }
            "vn" => { let v = nums(); if v.len() < 3 { continue; } n.push(vec3(v[0], v[1], v[2])) }
            "f" => {
                let mut ids = vec![];
                for q in w {
                    let e: Vec<i64> = q.split('/').map(|x| x.parse().unwrap_or(0)).collect(); let r = |x: i64, len: usize| if x > 0 { x as usize - 1 } else if x < 0 { (len as i64 + x) as usize } else { usize::MAX };
                    let key = (r(e[0], p.len()), e.get(1).map_or(usize::MAX, |x| r(*x, u.len())), e.get(2).map_or(usize::MAX, |x| r(*x, n.len()))); if key.0 >= p.len() { return Err(format!("indice fuori limite: {q}")); } if key.2 >= n.len() { has_n = false; }
                    ids.push(*map.entry(key).or_insert_with(|| m.v(p[key.0], n.get(key.2).copied().unwrap_or(Vec3::Y), u.get(key.1).copied().unwrap_or(Vec2::ZERO))));
                }
                for k in 1..ids.len().saturating_sub(1) { m.idx.extend([ids[0], ids[k], ids[k + 1]]); }
            }
            _ => {}
        }
    }
    if m.idx.is_empty() { return Err("nessuna faccia nel file OBJ".into()); } if !has_n { m.recalc(); } Ok(m)
}
pub fn to_obj(m: &MeshData, name: &str) -> String { let mut s = format!("# Fucina\no {name}\n"); for p in &m.pos { s += &format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z); } for u in &m.uv { s += &format!("vt {:.5} {:.5}\n", u.x, 1.0 - u.y); } for n in &m.nrm { s += &format!("vn {:.4} {:.4} {:.4}\n", n.x, n.y, n.z); } for t in m.idx.chunks(3) { s += &format!("f {0}/{0}/{0} {1}/{1}/{1} {2}/{2}/{2}\n", t[0] + 1, t[1] + 1, t[2] + 1); } s }

#[cfg(test)]
mod tests {
    use super::*;
    /// Nessun generatore o modificatore deve produrre vertici non validi: `sanitize` li manda all'origine e creano punte.
    #[test]
    fn nessun_vertice_non_valido() {
        let mut bad = vec![]; let r = crate::schema::reg();
        for g in &r.gens { for t in [0.0, 0.5, 1.0] { let m = generate(&Props::new(g), t, &|_| Some(box_mesh(Vec3::ONE))); let n = m.pos.iter().filter(|p| !p.is_finite()).count() + m.nrm.iter().filter(|p| !p.is_finite()).count() + m.uv.iter().filter(|p| !p.is_finite()).count(); if n > 0 { bad.push(format!("{g} t={t}: {n}")); } } }
        for k in &r.mods { let mut m = generate(&Props::new("g.crescent"), 0.0, &|_| None); m.sanitize(); modify(&mut m, &Props::new(k), 0.5); let n = m.pos.iter().filter(|p| !p.is_finite()).count(); if n > 0 { bad.push(format!("{k}: {n}")); } }
        for p in crate::presets::LIST { let pr = crate::presets::build(p.0, None).unwrap(); for a in &pr.meshes { let m = generate(&a.gen, 0.0, &|_| None); let n = m.pos.iter().filter(|p| !p.is_finite()).count(); if n > 0 { bad.push(format!("preset {} mesh {}: {n}", p.0, a.id)); } } }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
