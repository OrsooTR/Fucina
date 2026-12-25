//! La libreria: forme ed effetti in stile anime. Ogni famiglia ha pochi comandi chiari (elemento, forma, colori, seme, velocità…) e molte varianti pronte.
//! Ogni elemento nasce dagli stessi mattoni dell'app, quindi dopo averlo aggiunto resta modificabile fino all'ultimo nodo.
mod effetti;
mod mesh;
pub use mesh::anima;
mod particelle;
mod poteri;
pub mod ritocchi;
mod texture;
use crate::pp;
use crate::presets::*;
use crate::project::*;
use crate::schema::{Props, Spec};
use crate::value::*;
use glam::{EulerRot, Quat, Vec3};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tipo { Texture, Mesh, Particelle, Effetto, Colori }
pub const TIPI: [Tipo; 5] = [Tipo::Effetto, Tipo::Mesh, Tipo::Particelle, Tipo::Texture, Tipo::Colori];
impl Tipo {
    pub fn nome(self) -> &'static str { match self { Tipo::Texture => "Texture", Tipo::Mesh => "Forme 3D", Tipo::Particelle => "Particelle", Tipo::Effetto => "Effetti", Tipo::Colori => "Colori" } }
    /// Nome della risorsa del progetto che ne nasce.
    pub fn risorsa(self) -> &'static str { match self { Tipo::Texture => "graph", Tipo::Mesh => "mesh", Tipo::Particelle | Tipo::Effetto => "effect", Tipo::Colori => "colori" } }
    pub fn da(s: &str) -> Option<Tipo> { TIPI.into_iter().find(|t| t.nome().eq_ignore_ascii_case(s) || t.risorsa() == s || format!("{t:?}").eq_ignore_ascii_case(s)) }
}

type Crea = fn(&Props, &mut B, &str) -> String;
pub struct Famiglia { pub id: &'static str, pub nome: &'static str, pub tipo: Tipo, pub cat: &'static str,
    /// secondo (o fase, per le texture) più rappresentativo: serve alla miniatura
    pub picco: f32,
    /// inquadratura: distanza, altezza del bersaglio, rotazione, inclinazione, bersaglio in avanti
    pub vista: [f32; 5], crea: Crea, var: fn() -> V }
/// Una variante: nome, parole per la ricerca, eventuale categoria diversa da quella della famiglia, valori.
pub struct Var { nome: String, tag: String, cat: Option<&'static str>, p: Vec<(&'static str, Param)> }
type V = Vec<Var>;
type Q = Vec<(&'static str, Param)>;
fn var(nome: impl Into<String>, tag: impl Into<String>, p: Q) -> Var { Var { nome: nome.into(), tag: tag.into(), cat: None, p } }
/// Un elemento della libreria, pronto da cercare e da aggiungere.
pub struct Voce { pub id: String, pub nome: String, pub cat: &'static str, pub tipo: Tipo, pub fam: &'static Famiglia,
    /// elemento a cui appartiene, se i suoi colori sono quelli di un elemento
    pub el: Option<&'static El>, testo: String, par: Q }
impl Voce { pub fn props(&self) -> Props { let mut p = Props::new(self.fam.id); for (k, v) in &self.par { p.set(k, v.clone()); } p } }
/// Numero casuale ripetibile per la variante i.
fn ra(i: usize, k: u32, a: f32, b: f32) -> f32 { a + (b - a) * Rng::new(i as u32 * 31 + 7, k).f() }
fn ri(i: usize, k: u32, a: i32, b: i32) -> i32 { ra(i, k, a as f32, b as f32 + 0.999).floor() as i32 }

// ------------------------------------------------------------------ elementi: colori, forma delle lame, comportamento
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cl { Calore, Liquido, Cristallo, Elettrico, Aria, Roccia, Pianta, Luce, Buio, Arcano, Metallo }
#[derive(Clone, Copy)]
pub struct El { pub id: &'static str, pub nome: &'static str, pub p: Pal, pub cl: Cl,
    /// lama principale, larghezza relativa, lama dei frammenti
    lama: &'static str, larga: f32, pezzo: &'static str,
    /// i tre toni del suo fumo
    fumo: [u32; 3] }
const fn el(id: &'static str, nome: &'static str, p: [u32; 4], cl: Cl, lama: (&'static str, f32, &'static str), fumo: [u32; 3]) -> El { El { id, nome, p: Pal { ink: p[0], body: p[1], light: p[2], core: p[3] }, cl, lama: lama.0, larga: lama.1, pezzo: lama.2, fumo } }
pub const EL: [El; 24] = [
    el("fuoco", "Fuoco", [0x160402, 0xff4a10, 0xffae2a, 0xfff4cc], Cl::Calore, ("fiamma", 1.5, "fiamma"), [0x100a0c, 0x33211f, 0x6b4a42]), el("lava", "Lava", [0x0c0302, 0xe02a08, 0xff8a1e, 0xffe58a], Cl::Calore, ("scheggia", 1.3, "scheggia"), [0x0c0808, 0x2c1a18, 0x5a3a32]), el("azzurro", "Fiamma azzurra", [0x030b2c, 0x1f62ff, 0x6fcaff, 0xf4fdff], Cl::Calore, ("fiamma", 1.4, "fiamma"), [0x0a1026, 0x22305e, 0x5a7ab8]),
    el("acqua", "Acqua", [0x03143a, 0x1a86f5, 0x86dcff, 0xffffff], Cl::Liquido, ("petalo", 1.2, "petalo"), [0x2b6fb0, 0x8fd2f5, 0xffffff]), el("veleno", "Veleno", [0x081a04, 0x74c412, 0xd0ff4a, 0xfbffe0], Cl::Liquido, ("tentacolo", 0.8, "petalo"), [0x14280a, 0x477a18, 0xa0d84a]), el("sangue", "Sangue", [0x160104, 0xb80c24, 0xff4a56, 0xffe0dc], Cl::Liquido, ("tentacolo", 0.8, "petalo"), [0x18040a, 0x5a0c18, 0xa82e3c]),
    el("ghiaccio", "Ghiaccio", [0x052436, 0x2fbdf0, 0xa6ecff, 0xffffff], Cl::Cristallo, ("cristallo", 1.5, "scheggia"), [0x7fb8d6, 0xcdeefb, 0xffffff]), el("cristallo", "Cristallo rosa", [0x26042c, 0xff3ec8, 0xffa6ec, 0xffffff], Cl::Cristallo, ("cristallo", 1.4, "scheggia"), [0x6a3a80, 0xc890d4, 0xffffff]), el("smeraldo", "Smeraldo", [0x021a0a, 0x10b848, 0x7cffa2, 0xf6fff4], Cl::Cristallo, ("cristallo", 1.3, "scheggia"), [0x103a22, 0x3f8a5a, 0xa8ecc0]),
    el("fulmine", "Fulmine", [0x050c34, 0x3a78ff, 0xa2d0ff, 0xffffff], Cl::Elettrico, ("saetta", 0.55, "ago"), [0x121a40, 0x384c90, 0x8aa6e8]), el("tuono", "Tuono dorato", [0x1a1200, 0xf5bc0c, 0xffec70, 0xffffff], Cl::Elettrico, ("saetta", 0.55, "ago"), [0x2a2208, 0x6a5820, 0xc0a848]), el("plasma", "Plasma", [0x1a002c, 0xe81ec0, 0xff8cf0, 0xffffff], Cl::Elettrico, ("ago", 0.8, "ago"), [0x200830, 0x6a2478, 0xc85cc0]),
    el("vento", "Vento", [0x0a2a28, 0x4fdcb4, 0xc4ffec, 0xffffff], Cl::Aria, ("piuma", 1.1, "piuma"), [0x9fd8c8, 0xdcfff2, 0xffffff]), el("terra", "Terra", [0x160d07, 0xb06a34, 0xf0b878, 0xfff0d8], Cl::Roccia, ("scheggia", 1.6, "scheggia"), [0x2c2018, 0x745640, 0xb89470]), el("natura", "Natura", [0x04160a, 0x34b03a, 0xa6f060, 0xf8ffe6], Cl::Pianta, ("spina", 1.0, "petalo"), [0x1a3c20, 0x5c9a50, 0xb0e090]), el("sakura", "Ciliegio", [0x340820, 0xff6aa6, 0xffc6dc, 0xffffff], Cl::Pianta, ("petalo", 1.2, "petalo"), [0xa85a7c, 0xf0a8c4, 0xffffff]),
    el("luce", "Luce sacra", [0x3a2806, 0xffcf40, 0xfff0a0, 0xffffff], Cl::Luce, ("ago", 1.0, "ago"), [0xb09038, 0xf0d888, 0xffffff]), el("oro", "Oro", [0x1c0e02, 0xf09a0c, 0xffd860, 0xfffbe4], Cl::Luce, ("lama", 1.0, "scheggia"), [0x5a4014, 0xb08430, 0xffe08a]), el("ombra", "Ombra", [0x04020a, 0x3c1c74, 0x8a56e0, 0xe4d2ff], Cl::Buio, ("tentacolo", 0.8, "spina"), [0x05040a, 0x1a122e, 0x3a2a5e]), el("vuoto", "Vuoto", [0x04010c, 0x5014cc, 0xb83cff, 0xffd6ff], Cl::Buio, ("scheggia", 1.2, "scheggia"), [0x070312, 0x200e4a, 0x54289a]), el("cremisi", "Cremisi", [0x1a0105, 0xd80a22, 0xff5c56, 0xfff0ea], Cl::Buio, ("pennellata", 1.3, "ago"), [0x12040a, 0x440c16, 0x8a2a34]),
    el("arcano", "Arcano", [0x10042a, 0x7c2cff, 0xc890ff, 0xffffff], Cl::Arcano, ("lama", 1.1, "scheggia"), [0x1c0c3c, 0x502a90, 0x9c70e0]), el("spirito", "Spirito", [0x02201f, 0x10c4b0, 0x86ffec, 0xffffff], Cl::Arcano, ("fiamma", 1.2, "petalo"), [0x083a3c, 0x349a90, 0x98f0e2]), el("manga", "Manga", [0x030303, 0x3c3c3c, 0xd4d4d4, 0xffffff], Cl::Metallo, ("pennellata", 1.4, "ago"), [0x141414, 0x8a8a8a, 0xffffff]),
];
pub fn elem(id: &str) -> &'static El { EL.iter().find(|e| e.id == id).unwrap_or(&EL[0]) }
fn nomi_el() -> &'static [&'static str] { static N: OnceLock<Vec<&'static str>> = OnceLock::new(); N.get_or_init(|| EL.iter().map(|e| e.id).collect()) }
/// Nome leggibile di un elemento o di una parola con i trattini bassi.
pub fn bello(s: &str) -> String { if let Some(e) = EL.iter().find(|e| e.id == s) { return e.nome.into(); } let t = s.replace('_', " "); let mut c = t.chars(); c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

/// I quattro colori: nome nella libreria, nome nei nodi, valore, spiegazione.
const COL4: [(&str, &str, u32, &str); 4] = [("col_inchiostro", "inchiostro", 0x160402, "Ombre e bordi d'inchiostro"), ("col_corpo", "corpo", 0xff4a10, "Colore principale"), ("col_chiaro", "chiaro", 0xffae2a, "Zone in luce"), ("col_nucleo", "nucleo", 0xfff4cc, "Punti roventi")];
fn colori(s: Spec) -> Spec { COL4.iter().fold(s.grp("Colori"), |s, (n, _, h, d)| s.col(n, *h, d)) }
fn u(v: Vec3) -> u32 { let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32; f(v.x) << 16 | f(v.y) << 8 | f(v.z) }
pub fn pal_di(p: &Props) -> Pal { let c = |i: usize| u(p.v3(COL4[i].0, 0.0)); Pal { ink: c(0), body: c(1), light: c(2), core: c(3) } }
pub fn vpal(p: Pal) -> Q { COL4.iter().zip([p.ink, p.body, p.light, p.core]).map(|(c, h)| (c.0, hex(h).into())).collect() }
/// Colora i toni di grigio con quattro colori.
fn tav(p: Pal, netto: f32) -> Props { pp!("t.tavolozza", "inchiostro" => hex(p.ink), "corpo" => hex(p.body), "chiaro" => hex(p.light), "nucleo" => hex(p.core), "netto" => netto) }
fn imp(v: &[(&'static str, &str)], ciclo: bool) -> Vec<(&'static str, Value)> { let mut o: Vec<(&'static str, Value)> = v.iter().map(|(k, x)| (*k, s(x))).collect(); if ciclo { o.push(("loop", b(true))); } o }
const FLIP: [(&str, &str); 2] = [("size", "1024"), ("flipbook", "4x4")];

// ------------------------------------------------------------------ geometria di servizio
/// Rotazioni una dopo l'altra (assi del mondo) scritte come Orientation di Roblox.
fn gira(r: &[(char, f32)]) -> [f32; 3] { let q = r.iter().fold(Quat::IDENTITY, |q, (a, g)| { let g = g.to_radians(); let r = match a { 'x' => Quat::from_rotation_x(g), 'y' => Quat::from_rotation_y(g), _ => Quat::from_rotation_z(g) }; r * q }); let (y, x, z) = q.to_euler(EulerRot::YXZ); [x.to_degrees(), y.to_degrees(), z.to_degrees()] }
fn piu(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn su(y: f32) -> [f32; 3] { [0.0, y, 0.0] }

// ------------------------------------------------------------------ texture condivise dagli effetti
impl B {
    fn tx(&mut self, id: String, nome: &str, set: &[(&'static str, Value)], nodi: Vec<Props>) -> String { let set: Vec<(&str, Value)> = set.to_vec(); self.g(&id, nome, &set, |g| { let mut k = 0; for p in nodi { k = n(g, p, &[k]); } k }) }
    /// Il foglio di texture delle lame 3D di un elemento: calda (la principale), scura (inchiostro con i fili accesi), linea, vetro, roccia.
    fn x_lame(&mut self, e: &El, ruolo: &str) -> String {
        let sc = |v: &[(&str, Param)]| { let mut p = Props::new("t.scheggia"); for (k, x) in v { p.set(k, x.clone()); } p }; let f = |x: f32| -> Param { x.into() };
        let calda = || match e.cl {
            Cl::Calore => sc(&[("base", f(1.0)), ("punta", f(0.3)), ("caldo", f(1.0)), ("curva", f(1.1)), ("striature", f(0.6)), ("lunghe", f(3.0)), ("faccette", f(0.12)), ("bordo", f(-0.25)), ("crepe", f(if e.id == "lava" { 0.55 } else { 0.0 }))]), Cl::Liquido => sc(&[("base", f(0.4)), ("punta", f(0.92)), ("bordo", f(0.6)), ("bordo_largo", f(0.2)), ("striature", f(0.5)), ("lunghe", f(1.0)), ("faccette", f(0.1))]),
            Cl::Cristallo => sc(&[("base", f(1.0)), ("punta", f(0.22)), ("caldo", f(0.8)), ("faccette", f(0.26)), ("bordo", f(0.65)), ("bordo_largo", f(0.1)), ("striature", f(0.16)), ("vario", f(0.3))]), Cl::Elettrico => sc(&[("base", f(1.0)), ("punta", f(0.55)), ("caldo", f(1.3)), ("striature", f(0.3)), ("faccette", f(0.05)), ("bordo", f(-0.3)), ("bordo_largo", f(0.3))]), Cl::Aria => sc(&[("base", f(0.95)), ("punta", f(0.45)), ("bordo", f(0.3)), ("striature", f(0.7)), ("fitte", f(11.0)), ("faccette", f(0.08))]),
            Cl::Roccia => sc(&[("base", f(0.62)), ("punta", f(0.3)), ("faccette", f(0.24)), ("bordo", f(-0.4)), ("macchie", f(0.4)), ("striature", f(0.25))]), Cl::Pianta => sc(&[("base", f(0.75)), ("punta", f(0.36)), ("cresta", f(0.55)), ("faccette", f(0.14)), ("striature", f(0.3))]), Cl::Luce => sc(&[("base", f(1.0)), ("punta", f(0.4)), ("caldo", f(1.2)), ("cresta", f(0.5)), ("striature", f(0.3)), ("faccette", f(0.2))]),
            Cl::Buio => sc(&[("base", f(0.78)), ("punta", f(0.16)), ("caldo", f(0.9)), ("striature", f(0.75)), ("bordo", f(if e.id == "cremisi" { -0.4 } else { 0.35 })), ("scure", f(0.2))]), Cl::Arcano => sc(&[("base", f(1.0)), ("punta", f(0.26)), ("bordo", f(0.35)), ("bordo_largo", f(0.12)), ("striature", f(0.4))]), Cl::Metallo => sc(&[("base", f(0.95)), ("punta", f(0.05)), ("bordo", f(-0.8)), ("bordo_largo", f(0.22)), ("striature", f(0.9)), ("faccette", f(0.2))]) };
        let nodo = match ruolo { "scura" => sc(&[("base", f(0.2)), ("punta", f(0.02)), ("caldo", f(0.6)), ("bordo", f(0.5)), ("bordo_largo", f(0.1)), ("striature", f(0.25)), ("faccette", f(0.05)), ("vario", f(0.12)), ("seme", f(7.0))]), "linea" => sc(&[("verso", "centro".into()), ("base", f(1.0)), ("punta", f(0.62)), ("curva", f(0.7)), ("faccette", f(0.0)), ("striature", f(0.1)), ("bordo", f(-0.2)), ("bordo_largo", f(0.4))]),
            "vetro" => sc(&[("verso", "punta".into()), ("base", f(0.52)), ("punta", f(0.03)), ("curva", f(1.6)), ("bordo", f(1.0)), ("bordo_largo", f(0.07)), ("faccette", f(0.2)), ("striature", f(0.12)), ("vario", f(0.22))]), "roccia" => sc(&[("verso", "piatto".into()), ("base", f(0.015)), ("punta", f(0.01)), ("crepe", f(1.0)), ("crepe_fitte", f(2.0)), ("crepe_larghe", f(0.065)), ("faccette", f(0.012)), ("striature", f(0.03)), ("macchie", f(0.03)), ("vario", f(0.02))]), "groviglio" => sc(&[("verso", "centro".into()), ("base", f(0.86)), ("punta", f(0.2)), ("curva", f(1.6)), ("faccette", f(0.26)), ("striature", f(0.7)), ("bordo", f(0.3)), ("bordo_largo", f(0.1)), ("vario", f(0.4)), ("scure", f(0.15))]), "giudizio" => sc(&[("verso", "piatto".into()), ("base", f(0.02)), ("punta", f(0.02)), ("bordo", f(1.0)), ("bordo_largo", f(0.13)), ("cresta", f(0.75)), ("cresta_larga", f(0.05)), ("crepe", f(0.7)), ("crepe_fitte", f(5.0)), ("crepe_larghe", f(0.025)), ("faccette", f(0.01)), ("striature", f(0.03)), ("vario", f(0.02))]), "velo" => sc(&[("base", f(0.55)), ("punta", f(0.9)), ("faccette", f(0.04)), ("striature", f(0.5)), ("bordo", f(0.5))]), "nube" => sc(&[("base", f(0.92)), ("punta", f(0.1)), ("caldo", f(1.1)), ("curva", f(1.1)), ("faccette", f(0.0)), ("striature", f(0.12)), ("macchie", f(0.15)), ("vario", f(0.12))]), "spenta" => sc(&[("verso", "piatto".into()), ("base", f(0.1)), ("punta", f(0.05)), ("faccette", f(0.03)), ("macchie", f(0.25)), ("vario", f(0.12))]), _ => calda() };
        let nome = match ruolo { "scura" => "Inchiostro", "linea" => "Filo", "vetro" => "Vetro", "roccia" => "Roccia accesa", "groviglio" => "Schegge di vetro", "giudizio" => "Lama oscura", "nube" => "Nube", "spenta" => "Roccia", _ => "Lame" }; self.tx(format!("{}_{}", slug(nome), e.id), &format!("{nome} · {}", e.nome), &imp(&[("size", "512")], false), vec![nodo, tav(e.p, if e.cl == Cl::Metallo { 1.0 } else { 0.0 })])
    }
    fn x_sigillo(&mut self, e: &El, k: i32) -> String { let f = ["stella", "poligoni", "fiore", "occhio", "spirali", "sole", "rombi"][k.rem_euclid(7) as usize]; self.tx(format!("sigillo_{}_{k}", e.id), &format!("Sigillo · {}", e.nome), &imp(&[("size", "1024")], false), vec![pp!("t.sigillo", "figura" => f, "punte" => 5 + k.rem_euclid(4), "anelli" => 4 + k.rem_euclid(3), "seme" => k * 7 + 2), tav(e.p, 0.0)]) }
    /// Striscia che gira attorno a un anello o a un fascio.
    fn x_striscia(&mut self, e: &El, k: i32) -> String { self.tx(format!("striscia_{}_{k}", e.id), &format!("Striscia · {}", e.nome), &imp(&[("size", "1024")], false), vec![pp!("t.lama", "ciocche" => [9, 16, 6, 24][k.rem_euclid(4) as usize], "vuoti" => 0.55, "sfrangia" => 0.75, "onda" => 0.12, "bordo" => 0.0, "seme" => 3 + k * 5), tav(e.p, 0.2)]) }
    /// Anello d'urto: gira senza giunte, bordo esterno netto e filamenti verso l'interno.
    fn x_onda(&mut self, e: &El) -> String { let t = tav(e.p, 0.0); self.g(&format!("onda_{}", e.id), &format!("Onda d'urto · {}", e.nome), &[("size", s("1024"))], |g| { let x = nodi_anello(g); let c = n(g, t, &[x]); n(g, pp!("t.mask", "gain" => 1.15), &[c, x]) }) }
    /// Fumo morbido, scuro, che si sfilaccia.
    fn x_fumo(&mut self, e: &El) -> String { self.tx(format!("fumo_morbido_{}", e.id), &format!("Fumo · {}", e.nome), &imp(&FLIP, false), vec![pp!("t.puff", "tones" => 0, "blobs" => 14, "detail" => 0.8, "shade" => 0.6, "size" => 0.27), tav(Pal { ink: e.fumo[0], body: e.fumo[1], light: e.fumo[2], core: e.fumo[2] }, 0.0), pp!("t.blur", "radius" => 0.02)]) }
    fn x_nastro(&mut self, e: &El) -> String { self.tx(format!("nastro_{}", e.id), &format!("Nastro · {}", e.nome), &imp(&[("size", "512")], false), vec![pp!("t.streaks", "scale" => [3.0f32, 14.0], "sharp" => 1.5, "amount" => 0.75, "wavy" => 0.9, "flow" => 0.0), tav(e.p, 0.0), pp!("t.toalpha", "white" => false, "gain" => 1.6), pp!("t.edgefade", "mode" => "vertical", "size" => 0.1)]) }

    // -------------------------------------------------------------- mattoni degli effetti
    fn apri(&mut self, p: &Props, nome: &str, dur: f32) -> (Effect, El) { (Effect::new(&slug(nome), nome, dur), El { p: pal_di(p), ..*elem(p.s("elemento")) }) }
    /// Applica i comandi comuni (dimensione, velocità) e consegna l'effetto al progetto.
    fn chiudi(&mut self, p: &Props, mut e: Effect) -> String { ritocchi::scala(&mut e, p.f("scala", 0.0)); ritocchi::tempo(&mut e, p.f("velocita", 0.0)); let id = e.id.clone(); self.p.effects.push(e); id }
    /// Aggiunge una mesh con un nome sempre libero.
    /// Mesh con il nome dato; se ne esiste già una identica la riusa, così colpi ripetuti non pesano il doppio.
    fn mm(&mut self, nome: &str, g: Props) -> String { if let Some(m) = self.p.meshes.iter().find(|m| m.name == nome && m.gen == g && m.mods.is_empty()) { return m.id.clone(); } let id = self.p.free_id("mesh", nome); self.m(&id, nome, g, vec![]) }
    /// Lame con il carattere dell'elemento.
    fn lame(&mut self, nome: &str, l: &El, g: Props) -> String { let w = g.f("larghezza", 0.0); let q = g.f("quante", 0.0); let g = if g.p.contains_key("lama") { g } else { g.with("lama", l.lama).with("larghezza", w * l.larga) }; let g = if g.s("lama") == "pennellata" && q > 8.0 { g.with("quante", (q * 0.42).ceil()) } else { g }; self.mm(nome, g) }
    /// Livello di forme luminose che si trasforma da 0 a 1 lungo la sua durata.
    #[allow(clippy::too_many_arguments)]
    fn energia(&mut self, e: &mut Effect, nome: &str, t: f32, d: f32, mesh: &str, tex: &str, lum: &[(f32, f32)], fot: i32, f: impl FnOnce(Props) -> Props) { let fot = if fot > 1 { (fot as f32 * 0.6).ceil().max(4.0) as i32 } else { 1 }; let k: Vec<(f32, f32, &str)> = lum.iter().map(|(a, b)| (*a, *b, "cubic.out")).collect(); e.add(nome, f(pp!("mesh", "mesh" => mesh, "texture" => tex, "surface" => "energia", "Brightness" => kf(&k), "morph" => kf(&[(0.0, 0.0, "linear"), (d, 1.0, "linear")]), "morph_frames" => fot, "DoubleSided" => false)), t, d); }
    /// Mezzaluna, anello o fascio con texture trasparente.
    #[allow(clippy::too_many_arguments)]
    fn velo(&mut self, e: &mut Effect, nome: &str, t: f32, d: f32, mesh: &str, tex: &str, lum: f32, f: impl FnOnce(Props) -> Props) { e.add(nome, f(pp!("mesh", "mesh" => mesh, "texture" => tex, "Brightness" => lum, "Transparency" => kf(&[(0.0, 0.0, "linear"), (d * 0.45, 0.0, "quad.in"), (d, 1.0, "linear")]))), t, d); }
    #[allow(clippy::too_many_arguments)]
    fn raffica(&mut self, e: &mut Effect, nome: &str, t: f32, tex: &str, quante: i32, pos: [f32; 3], vel: [f32; 2], apri: f32, vita: [f32; 2], dim: &[(f32, f32)], f: impl FnOnce(Props) -> Props) { let p = pp!("emitter", "EmitCount" => quante, "Texture" => tex, "pos" => pos, "Speed" => vel, "SpreadAngle" => [apri, apri], "Lifetime" => vita, "Size" => ns(dim), "Rotation" => [0.0f32, 360.0], "Transparency" => ns(&[(0.0, 0.0), (0.7, 0.0), (1.0, 1.0)])); e.add(nome, f(p), t, 0.05); }
    /// Lampo bianco a stella con alone colorato: due fotogrammi, dà il via al colpo.
    fn lampo(&mut self, e: &mut Effect, l: &El, t: f32, pos: [f32; 3], k: f32) { let (f, g) = (self.t_flare(), self.t_glow()); self.raffica(e, "Lampo", t, &f, 2, pos, [0.0, 0.0], 0.0, [0.07, 0.11], &[(0.0, 6.0 * k), (0.35, 13.0 * k), (1.0, 2.0 * k)], |q| q.with("Color", cs(&[(0.0, l.p.core), (1.0, l.p.light)])).with("LightEmission", 1.0).with("Brightness", 6.0).with("ZOffset", 3.0)); self.raffica(e, "Alone", t, &g, 1, pos, [0.0, 0.0], 0.0, [0.3, 0.3], &[(0.0, 8.0 * k), (0.2, 15.0 * k), (1.0, 11.0 * k)], |q| q.with("ZOffset", 4.0).with("Transparency", ns(&[(0.0, 0.4), (1.0, 1.0)])).with("Color", cs(&[(0.0, l.p.light), (1.0, l.p.body)])).with("LightEmission", 1.0).with("Brightness", 1.6)); }
    fn luce(&mut self, e: &mut Effect, p: &Props, l: &El, t: f32, pos: [f32; 3], br: f32, range: f32, d: f32) { let k = p.f("luce", 0.0); if k > 0.01 { e.add("Luce", pp!("light", "pos" => pos, "Color" => hex(l.p.body), "Range" => range, "Brightness" => kf(&[(0.0, br * k, "quad.out"), (d * 0.25, br * k * 0.6, "quad.out"), (d, 0.0, "linear")]), "flicker" => 0.25), t, d); } }
    fn scuoti(&mut self, e: &mut Effect, p: &Props, t: f32, k: f32, d: f32) { let s = p.f("scossa", 0.0); if s > 0.01 { self.shake(e, "", t, k * s, d); } }
    /// Schegge 3D che schizzano via e si consumano.
    #[allow(clippy::too_many_arguments)]
    fn frammenti(&mut self, e: &mut Effect, l: &El, t: f32, pos: [f32; 3], n: i32, vel: [f32; 2], apri: f32, dim: [f32; 2], tex: &str) { if n < 1 { return; } let id = format!("frammento_{}", l.pezzo); if self.p.mesh(&id).is_none() { let w = match l.pezzo { "ago" => 0.09, "fiamma" | "petalo" => 0.26, "piuma" => 0.2, _ => 0.24 }; self.m(&id, "Frammento", pp!("g.schegge", "lama" => l.pezzo, "quante" => 1, "forma" => "cupola", "apertura" => 0.0, "raggio" => 0.0, "lunghezza" => 1.6, "larghezza" => w, "eroi" => 0.0, "varia" => 0.0, "disordine" => 0.0, "seme" => 5), vec![pp!("m.pivot")]); } let ali = l.pezzo == "ago"; e.add("Frammenti", pp!("debris", "motion" => "drift", "mesh" => id.as_str(), "texture" => tex, "material" => "Energy", "pos" => pos, "count" => n, "Speed" => vel, "spread" => apri, "gravity" => 16.0, "Drag" => 3.2, "size" => dim, "life" => [0.5f32, 1.15], "radius" => 0.8, "spin" => 420.0, "align" => ali, "Brightness" => kf(&[(0.0, 3.2, "quad.out"), (0.9, 1.4, "linear")])), t, 1.15); }
    /// Sassi scuri che saltano e rimbalzano.
    fn sassi(&mut self, e: &mut Effect, l: &El, t: f32, pos: [f32; 3], n: i32, vel: [f32; 2], dim: [f32; 2]) { if n < 1 { return; } if self.p.mesh("sasso").is_none() { self.m("sasso", "Sasso scheggiato", pp!("g.rocce", "forma" => "singola", "misura" => 1.0, "varia" => 0.0, "allunga" => 1.0, "tagli" => 9, "seme" => 4), vec![pp!("m.pivot")]); } let c = hex(l.p.ink).lerp(hex(0x24222c), 0.6); e.add("Sassi", pp!("debris", "mesh" => "sasso", "pos" => pos, "count" => n, "Speed" => vel, "spread" => 62.0, "size" => dim, "radius" => 1.2, "Color" => c, "material" => "Slate", "life" => [0.8f32, 1.4], "gravity" => 95.0), t, 1.4); }
    /// Crepe luminose a terra che si aprono di scatto e poi si richiudono.
    #[allow(clippy::too_many_arguments)]
    fn crepe(&mut self, e: &mut Effect, l: &El, t: f32, d: f32, pos: [f32; 3], raggio: f32, rami: i32, seme: i32) { let m = self.mm("Crepe a terra", pp!("g.crepe", "rami" => rami, "raggio" => raggio, "larghezza" => 0.045 * raggio.max(3.0), "seme" => seme, "traccia" => kf(&[(0.0, 0.0, "expo.out"), (0.16, 1.0, "linear")]), "sottile" => kf(&[(0.0, 0.0, "linear"), (0.3, 0.0, "quad.in"), (1.0, 1.0, "linear")]))); let x = self.x_lame(l, "linea"); self.energia(e, "Crepe a terra", t, d, &m, &x, &[(0.0, 6.0), (d, 1.2)], 9, |q| q.with("pos", [pos[0], pos[1] + 0.07, pos[2]])); }
    /// Quello che resta nell'aria: fumo dell'elemento, basso e scuro.
    fn fumo(&mut self, e: &mut Effect, l: &El, t: f32, pos: [f32; 3], n: i32, k: f32) { if n < 1 { return; } let f = self.x_fumo(l); self.raffica(e, "Fumo", t, &f, n, pos, [2.0 * k, 8.0 * k], 75.0, [0.7, 1.2], &[(0.0, 1.8 * k), (0.4, 3.6 * k), (1.0, 4.4 * k)], |q| q.with("size", [2.5 * k, 0.6 * k, 2.5 * k]).with("Drag", 2.2).with("Acceleration", [0.0f32, 4.0, 0.0]).with("RotSpeed", [-30.0f32, 30.0]).with("Transparency", ns(&[(0.0, 1.0), (0.15, 0.62), (0.6, 0.72), (1.0, 1.0)])).with("ZOffset", -1.5)); }
    fn scintille(&mut self, e: &mut Effect, p: Pal, t: f32, pos: [f32; 3], q: i32, vel: [f32; 2], apri: f32, k: f32) { let tx = self.t_spark(); self.raffica(e, "Scintille", t, &tx, q, pos, vel, apri, [0.18, 0.55], &[(0.0, 0.7 * k), (0.5, 0.42 * k), (1.0, 0.0)], |x| x.with("Orientation", "VelocityParallel").with("Squash", 1.6).with("Rotation", [0.0f32, 0.0]).with("Drag", 4.0).with("Acceleration", [0.0f32, -30.0, 0.0]).with("Color", cs(&[(0.0, p.core), (0.4, p.light), (1.0, p.body)])).with("LightEmission", 1.0).with("Brightness", 4.0)); }
}
/// Chiavi di un'animazione su tutta la vita della forma (0..1).
fn vita(k: &[(f32, f32, &str)]) -> Param { kf(k) }
fn scatta() -> Param { vita(&[(0.0, 0.25, "expo.out"), (0.12, 1.0, "linear")]) }

// ------------------------------------------------------------------ catalogo
fn tutte() -> Vec<(Famiglia, Option<Spec>)> { let mut v = effetti::famiglie(); v.extend(poteri::famiglie()); v.extend(mesh::famiglie()); v.extend(particelle::famiglie()); v.extend(texture::famiglie()); v }
/// Schemi dei comandi delle famiglie (le forme 3D usano direttamente quello del loro generatore).
pub fn specs() -> Vec<Spec> { tutte().into_iter().filter_map(|x| x.1).collect() }
pub fn famiglie() -> &'static [Famiglia] { static F: OnceLock<Vec<Famiglia>> = OnceLock::new(); F.get_or_init(|| tutte().into_iter().map(|x| x.0).collect()) }
pub fn famiglia(id: &str) -> Option<&'static Famiglia> { famiglie().iter().find(|f| f.id == id) }
/// Minuscole e senza accenti, per cercare senza pensarci.
pub fn piano(s: &str) -> String { s.to_lowercase().chars().map(|c| match c { 'à' | 'á' => 'a', 'è' | 'é' => 'e', 'ì' | 'í' => 'i', 'ò' | 'ó' => 'o', 'ù' | 'ú' => 'u', '_' | '·' | '-' => ' ', c => c }).collect() }
pub fn voci() -> &'static [Voce] {
    static V: OnceLock<Vec<Voce>> = OnceLock::new();
    V.get_or_init(|| { let mut o: Vec<Voce> = vec![]; let mut visti: std::collections::HashSet<String> = Default::default(); let mut nomi: std::collections::HashMap<(Tipo, String), usize> = Default::default(); for f in famiglie() { for mut v in (f.var)() { let n = nomi.entry((f.tipo, v.nome.clone())).or_insert(0); *n += 1; if *n > 1 { v.nome = format!("{} {n}", v.nome); } let base = format!("{}/{}", f.id, slug(&v.nome)); let mut id = base.clone(); let mut k = 2; while !visti.insert(id.clone()) { id = format!("{base}_{k}"); k += 1; } let cat = v.cat.unwrap_or(f.cat); let testo = piano(&format!("{} {} {cat} {} {}", v.nome, v.tag, f.nome, f.tipo.nome())); let par = |k: &str| v.p.iter().find(|x| x.0 == k).map(|x| &x.1); let el = match par("elemento") { Some(e) => EL.iter().find(|x| x.id == e.s()), None => par("col_corpo").and_then(|c| EL.iter().find(|x| x.p.body == u(c.v3(0.0)))) }; o.push(Voce { id, nome: v.nome, cat, tipo: f.tipo, fam: f, el, testo, par: v.p }); } } o })
}
pub fn voce(id: &str) -> Option<&'static Voce> { static M: OnceLock<std::collections::HashMap<&'static str, usize>> = OnceLock::new(); let v = voci(); M.get_or_init(|| v.iter().enumerate().map(|(i, x)| (x.id.as_str(), i)).collect()).get(id).map(|i| &v[*i]) }
/// Categorie di un tipo (o di tutti), nell'ordine del catalogo, con quanti elementi contengono.
pub fn categorie(t: Option<Tipo>) -> Vec<(&'static str, usize)> { let mut o: Vec<(&'static str, usize)> = vec![]; for v in voci() { if t.is_none_or(|t| t == v.tipo) { match o.iter_mut().find(|x| x.0 == v.cat) { Some(x) => x.1 += 1, None => o.push((v.cat, 1)) } } } o }
/// Alterna le famiglie e, dentro ciascuna, gli elementi: così una pagina mostra tante forme diverse invece di venti colori della stessa.
pub fn mescola(v: Vec<usize>) -> Vec<usize> {
    let tutte = voci(); let mut g: Vec<(&str, Vec<usize>)> = vec![]; for i in v { let f = tutte[i].fam.id; match g.iter_mut().find(|x| x.0 == f) { Some(x) => x.1.push(i), None => g.push((f, vec![i])) } }
    let max = g.iter().map(|x| x.1.len()).max().unwrap_or(0); let passo = |n: usize| (n * 5 / 13).max(1) | 1; let mut o = vec![]; let mcd = |mut a: usize, mut b: usize| { while b > 0 { (a, b) = (b, a % b); } a };
    let g: Vec<(usize, usize, Vec<usize>)> = g.into_iter().enumerate().map(|(k, (_, v))| { let mut p = passo(v.len()); while mcd(p, v.len()) != 1 { p += 1; } (k * 7, p, v) }).collect(); for r in 0..max { for (k, p, v) in &g { if r < v.len() { o.push(v[(k + r * p) % v.len()]); } } } o
}
/// Cerca: tutte le parole devono comparire; prima chi le ha nel nome.
pub fn cerca(testo: &str, tipo: Option<Tipo>, cat: Option<&str>) -> Vec<usize> {
    let q = piano(testo); let q: Vec<&str> = q.split_whitespace().collect(); let mut o: Vec<(i32, usize)> = vec![];
    for (i, v) in voci().iter().enumerate() { if tipo.is_some_and(|t| t != v.tipo) || cat.is_some_and(|c| c != v.cat) || !q.iter().all(|w| radice(&v.testo, w)) { continue; } let n = piano(&v.nome); let p = q.iter().map(|w| if n.split_whitespace().any(|x| x == *w) { 3 } else if n.contains(w) { 2 } else { 0 }).sum::<i32>(); o.push((-p, i)); }
    if !q.is_empty() { o.sort_by_key(|x| x.0); } o.into_iter().map(|x| x.1).collect()
}
/// Una parola vale anche al plurale o al femminile: "esplosioni" trova "esplosione".
fn radice(testo: &str, w: &str) -> bool { if testo.contains(w) { return true; } let n = w.chars().count(); n > 4 && { let r: String = w.chars().take(n - 1).collect(); testo.contains(&r) } }
/// Se cambia l'elemento, i colori lo seguono, a meno che non siano stati scelti a mano.
pub fn cambia_elemento(p: &mut Props, id: &str) { let vecchio = elem(p.s("elemento")); let suoi = { let a = pal_di(p); let b = vecchio.p; a.ink == b.ink && a.body == b.body && a.light == b.light && a.core == b.core }; p.set("elemento", id); if suoi { for (k, v) in vpal(elem(id).p) { p.set(k, v); } } }
/// Dà a un elemento della libreria forma e colori di un elemento, anche se l'utente li aveva cambiati.
pub fn tingi(p: &mut Props, e: &El) { if p.spec().param("elemento").is_some() { p.set("elemento", e.id); } if p.spec().param("col_corpo").is_some() { for (k, v) in vpal(e.p) { p.set(k, v); } } }
/// Costruisce l'elemento come progetto a sé: restituisce anche l'identificativo della risorsa principale.
pub fn costruisci(p: &Props, nome: &str) -> Option<(Project, String)> { let f = famiglia(&p.kind)?; let mut b = B { p: Project { name: nome.into(), ..Default::default() } }; let id = (f.crea)(p, &mut b, nome); Some((b.p, id)) }
/// Aggiunge a un progetto il foglio di texture adatto a una forma, con i colori dati.
pub fn vesti(pr: &mut Project, ruolo: &str, pal: Pal) -> String { let mut b = B { p: Project::default() }; let l = El { p: pal, id: "su_misura", nome: "su misura", ..*elem("arcano") }; let id = match ruolo { "luna" => b.x_lama_luna(&l, false), "striscia" => b.x_striscia(&l, 1), "nastro" => b.x_nastro(&l), r => b.x_lame(&l, r) }; let m = pr.merge_mappa(b.p).1; m.iter().find(|x| x.0 == "graph" && x.1 == id).map_or(id.clone(), |x| x.2.clone()) }

#[cfg(test)]
mod prove {
    use super::*;
    use crate::eval::{eval, Cache, Cam, Ctx};
    #[test]
    fn catalogo() {
        let v = voci(); let mut per: Vec<(Tipo, usize)> = vec![]; for x in v { match per.iter_mut().find(|p| p.0 == x.tipo) { Some(p) => p.1 += 1, None => per.push((x.tipo, 1)) } } println!("{} elementi: {per:?}", v.len()); for t in TIPI { println!("  {t:?}: {:?}", categorie(Some(t))); }
        assert!(v.len() > 3000); let mut nomi: Vec<(&str, Tipo)> = v.iter().map(|x| (x.nome.as_str(), x.tipo)).collect(); nomi.sort_by_key(|x| x.0); let dop: Vec<_> = nomi.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0].0).collect(); assert!(dop.is_empty(), "nomi doppi: {:?}", &dop[..dop.len().min(8)]);
        for x in v { let p = x.props(); for (k, _) in &x.par { assert!(p.spec().param(k).is_some(), "{}: comando {k} inesistente", x.id); } if x.tipo == Tipo::Colori { continue; } let (pr, id) = costruisci(&p, &x.nome).unwrap(); assert!(pr.broken().is_empty(), "{}: {:?}", x.id, pr.broken()); assert!(pr.ids(x.tipo.risorsa()).iter().any(|i| i.0 == id), "{}: manca {id}", x.id); for e in &pr.effects { for l in &e.layers { assert!(l.start >= -1e-4 && l.dur > 0.0, "{}: livello {} start {} dur {}", x.id, l.name, l.start, l.dur); } } }
        // ogni forma animata resta valida e si vede nel momento migliore
        for x in v.iter().filter(|x| x.tipo == Tipo::Mesh) { let (mut pr, id) = costruisci(&x.props(), &x.nome).unwrap(); let mut q = Props::new("mesh"); let m = pr.meshes.iter_mut().find(|m| m.id == id).unwrap(); let d = anima(m, &mut q); assert!(d > 0.2); let m = pr.mesh(&id).unwrap(); for t in [0.0, 0.3, 0.8] { let g = m.build(t, &pr); assert!(g.tris() <= 20000 && g.pos.iter().all(|p| p.is_finite()), "{} a {t}: {} triangoli", x.id, g.tris()); if t == 0.3 { assert!(g.tris() > 0, "{}: non si vede", x.id); } } }
        for q in ["esplosioni", "taglio ghiaccio", "fulmini", "scudo sfera", "fuoco", "vetro", "petali", "cristallo", "dash", "slash"] { let n = cerca(q, None, None).len(); println!("  cerca '{q}': {n}"); assert!(n > 0, "'{q}' non trova nulla"); }
        let tutte: Vec<usize> = (0..v.len()).collect(); let m = mescola(tutte.clone()); let mut o = m.clone(); o.sort(); assert_eq!(o, tutte, "mescola perde o ripete elementi"); let prime: std::collections::HashSet<&str> = m[..40].iter().map(|i| v[*i].fam.id).collect(); assert!(prime.len() >= 38, "nella prima pagina solo {} famiglie", prime.len());
        for t in [Tipo::Effetto, Tipo::Particelle, Tipo::Texture] { let n = v.iter().filter(|x| x.tipo == t && x.el.is_none()).count(); println!("  {t:?} senza elemento: {n}"); }
    }
    /// Ogni famiglia con ogni elemento: nessuna mesh oltre i limiti, nessun valore non valido, e nel momento migliore si vede qualcosa.
    #[test]
    fn effetti_vivi() {
        let mut peggio = (0usize, String::new()); let mut n = 0; for f in famiglie().iter().filter(|f| matches!(f.tipo, Tipo::Effetto | Tipo::Particelle)) { for (i, l) in EL.iter().enumerate() { if i % 3 != 0 && f.tipo == Tipo::Particelle { continue; } let mut p = Props::new(f.id); cambia_elemento(&mut p, l.id); let (pr, id) = costruisci(&p, f.nome).unwrap(); let e = pr.effect(&id).unwrap(); let c = Cache::default(); let x = Ctx { proj: &pr, eff: e, cache: &c, cam: Cam { pos: Vec3::new(0.0, 4.0, 20.0), fwd: Vec3::NEG_Z, up: Vec3::Y }, dummy: false };
            for t in [0.02, f.picco, e.dur * 0.5, e.dur * 0.9] { let r = eval(&x, t); n += 1; for d in &r.draws { if let crate::eval::Geo::Mesh { mesh, model, .. } = &d.geo { assert!(mesh.tris() <= 20000, "{} {}: {} triangoli", f.id, l.id, mesh.tris()); assert!(model.is_finite(), "{} {}", f.id, l.id); } } if r.tris > peggio.0 { peggio = (r.tris, format!("{} {}", f.id, l.id)); } if t == f.picco { assert!(!r.draws.is_empty() || !r.solids.is_empty(), "{} {}: al momento migliore non si vede nulla", f.id, l.id); } } } } println!("{n} fotogrammi; il più pesante {peggio:?} triangoli");
    }
    #[test]
    fn ritocchi_interi() {
        let mut p = Props::new("e.croce"); p.set("scala", 2.0); p.set("velocita", 2.0); let (a, i) = costruisci(&p, "x").unwrap(); let (b, j) = costruisci(&Props::new("e.croce"), "x").unwrap(); let (a, b) = (a.effect(&i).unwrap(), b.effect(&j).unwrap()); assert!((a.dur * 2.0 - b.dur).abs() < 1e-3); let g = |e: &Effect| e.layers.iter().find(|l| l.name == "Lame").unwrap().clone(); assert!((g(a).props.f("grow", 0.0) - 2.0).abs() < 1e-3); assert!((g(a).dur * 2.0 - g(b).dur).abs() < 1e-3);
        let (mut pr, i) = costruisci(&Props::new("e.vetro"), "x").unwrap(); let prima = pr.clone(); assert!(ritocchi::ricolora(&mut pr, &i, elem("ghiaccio").p)); assert!(pr != prima); let t = pr.graphs.iter().flat_map(|g| &g.nodes).find(|n| n.props.kind == "t.tavolozza").unwrap(); assert_eq!(u(t.props.v3("corpo", 0.0)), elem("ghiaccio").p.body);
    }
}
