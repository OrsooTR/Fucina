//! Registro di tutti i "mattoni" dell'app: ogni livello, nodo, mesh e modificatore dichiara qui i suoi
//! parametri. UI, salvataggio, MCP ed export leggono lo stesso schema, quindi aggiungere uno strumento
//! significa aggiungere una sola dichiarazione.
use crate::value::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as J};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Float, Int, Bool, Vec2, Vec3, Color, Enum(&'static [&'static str]), Text, Code, Curve, Gradient, Asset(&'static str), /// nome di una parte del rig
    Part }

#[derive(Clone, Debug)]
pub struct PSpec { pub name: &'static str, pub kind: Kind, pub def: Param, pub min: f32, pub max: f32, pub doc: &'static str, pub group: &'static str, pub when: Option<(&'static str, &'static str)> }
#[derive(Clone, Debug)]
pub struct Spec { pub id: &'static str, pub label: &'static str, pub cat: &'static str, pub doc: &'static str, pub inputs: Vec<&'static str>, pub params: Vec<PSpec>, pub wgsl: &'static str, pub passes: Passes, grp: &'static str }
/// Quante passate GPU richiede un nodo texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Passes { One, Fixed(u32), /// una coppia orizzontale/verticale
    Blur, /// jump flood: log2(dimensione) passate
    Jfa, /// numero di passate letto dal parametro intero "steps"
    Steps }

impl Spec {
    pub fn new(id: &'static str, label: &'static str, cat: &'static str, doc: &'static str) -> Self { Spec { id, label, cat, doc, inputs: vec![], params: vec![], wgsl: "", passes: Passes::One, grp: "" } }
    fn add(mut self, name: &'static str, kind: Kind, def: Param, min: f32, max: f32, doc: &'static str) -> Self { let group = self.grp; self.params.push(PSpec { name, kind, def, min, max, doc, group, when: None }); self }
    pub fn grp(mut self, g: &'static str) -> Self { self.grp = g; self }
    /// L'ultimo parametro è visibile solo se `p` vale uno dei valori separati da `|`.
    pub fn when(mut self, p: &'static str, v: &'static str) -> Self { self.params.last_mut().unwrap().when = Some((p, v)); self }
    pub fn f(self, n: &'static str, d: f32, a: f32, b: f32, doc: &'static str) -> Self { self.add(n, Kind::Float, d.into(), a, b, doc) }
    pub fn i(self, n: &'static str, d: i32, a: i32, b: i32, doc: &'static str) -> Self { self.add(n, Kind::Int, d.into(), a as f32, b as f32, doc) }
    pub fn b(self, n: &'static str, d: bool, doc: &'static str) -> Self { self.add(n, Kind::Bool, d.into(), 0.0, 1.0, doc) }
    pub fn v2(self, n: &'static str, d: [f32; 2], a: f32, b: f32, doc: &'static str) -> Self { self.add(n, Kind::Vec2, d.into(), a, b, doc) }
    pub fn v3(self, n: &'static str, d: [f32; 3], a: f32, b: f32, doc: &'static str) -> Self { self.add(n, Kind::Vec3, d.into(), a, b, doc) }
    pub fn col(self, n: &'static str, h: u32, doc: &'static str) -> Self { self.add(n, Kind::Color, hex(h).into(), 0.0, 1.0, doc) }
    pub fn en(self, n: &'static str, o: &'static [&'static str], doc: &'static str) -> Self { self.add(n, Kind::Enum(o), o[0].into(), 0.0, 0.0, doc) }
    pub fn txt(self, n: &'static str, d: &'static str, doc: &'static str) -> Self { self.add(n, Kind::Text, d.into(), 0.0, 0.0, doc) }
    pub fn code(self, n: &'static str, d: &'static str, doc: &'static str) -> Self { self.add(n, Kind::Code, d.into(), 0.0, 0.0, doc) }
    pub fn cv(self, n: &'static str, d: &[(f32, f32)], a: f32, b: f32, doc: &'static str) -> Self { self.add(n, Kind::Curve, NumSeq::of(d).into(), a, b, doc) }
    pub fn gr(self, n: &'static str, d: &[(f32, u32)], doc: &'static str) -> Self { self.add(n, Kind::Gradient, ColorSeq::of(d).into(), 0.0, 1.0, doc) }
    pub fn part(self, n: &'static str, doc: &'static str) -> Self { self.add(n, Kind::Part, "world".into(), 0.0, 0.0, doc) }
    pub fn asset(self, n: &'static str, t: &'static str, doc: &'static str) -> Self { self.add(n, Kind::Asset(t), "".into(), 0.0, 0.0, doc) }
    pub fn inp(mut self, v: &[&'static str]) -> Self { self.inputs = v.to_vec(); self }
    pub fn wgsl(mut self, s: &'static str) -> Self { self.wgsl = s; self }
    pub fn passes(mut self, p: Passes) -> Self { self.passes = p; self }
    pub fn param(&self, n: &str) -> Option<&PSpec> { self.params.iter().find(|p| p.name == n) }
    pub fn index(&self, n: &str) -> Option<usize> { self.params.iter().position(|p| p.name == n) }
    pub fn to_json(&self) -> J {
        json!({"kind": self.id, "label": self.label, "category": self.cat, "doc": self.doc, "inputs": self.inputs,
            "params": self.params.iter().map(|p| { let mut o = json!({"name": p.name, "type": match &p.kind { Kind::Float => "float", Kind::Int => "int", Kind::Bool => "bool", Kind::Vec2 => "vec2", Kind::Vec3 => "vec3", Kind::Color => "color", Kind::Enum(_) => "enum", Kind::Text => "text", Kind::Code => "wgsl", Kind::Curve => "curve", Kind::Gradient => "gradient", Kind::Asset(_) => "asset", Kind::Part => "rig part" }, "default": p.def.to_json(), "doc": p.doc});
                if p.max > p.min { o["range"] = json!([p.min, p.max]); }
                if let Kind::Enum(e) = &p.kind { o["options"] = json!(e); } if let Kind::Asset(a) = &p.kind { o["asset"] = json!(a); } if matches!(p.kind, Kind::Part) { o["options"] = json!(PARTS); }
                if !p.group.is_empty() { o["group"] = json!(p.group); } o }).collect::<Vec<_>>()})
    }
}

/// Un'istanza di un mattone: tipo + parametri modificati (gli altri restano al default dello schema).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Props { pub kind: String, #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub p: BTreeMap<String, Param> }
impl Props {
    pub fn new(kind: &str) -> Self { Props { kind: kind.into(), p: BTreeMap::new() } }
    pub fn with(mut self, n: &str, v: impl Into<Param>) -> Self { self.set(n, v); self }
    pub fn set(&mut self, n: &str, v: impl Into<Param>) { debug_assert!(self.spec().param(n).is_some(), "{} non ha il parametro {}", self.kind, n); let mut p: Param = v.into(); if let Some(s) = self.spec().param(n) { p.v = coerce(&s.kind, p.v.clone()).unwrap_or(p.v); for k in &mut p.keys { k.v = coerce(&s.kind, k.v.clone()).unwrap_or(k.v.clone()); } } self.p.insert(n.into(), p); }
    pub fn spec(&self) -> &'static Spec { spec(&self.kind) }
    pub fn g(&self, n: &str) -> &Param { if let Some(p) = self.p.get(n) { return p; } match self.spec().param(n) { Some(s) => &s.def, None => { static Z: OnceLock<Param> = OnceLock::new(); Z.get_or_init(|| 0.0.into()) } } }
    pub fn f(&self, n: &str, t: f32) -> f32 { self.g(n).f(t) }
    pub fn b(&self, n: &str, t: f32) -> bool { self.g(n).b(t) }
    pub fn v2(&self, n: &str, t: f32) -> glam::Vec2 { self.g(n).v2(t) }
    pub fn v3(&self, n: &str, t: f32) -> glam::Vec3 { self.g(n).v3(t) }
    pub fn s(&self, n: &str) -> &str { self.g(n).s() }
    pub fn n(&self, n: &str, t: f32) -> NumSeq { self.g(n).n(t) }
    pub fn c(&self, n: &str, t: f32) -> ColorSeq { self.g(n).c(t) }
    pub fn i(&self, n: &str, t: f32) -> i32 { self.g(n).f(t).round() as i32 }
    /// Converte un valore JSON libero nel tipo richiesto dallo schema (accetta colori "#rrggbb", numeri per curve costanti ecc.)
    pub fn set_json(&mut self, n: &str, j: &J) -> Result<(), String> {
        let sp = self.spec().param(n).ok_or_else(|| format!("'{}' non ha il parametro '{}'. Disponibili: {}", self.kind, n, self.spec().params.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")))?;
        if j.is_null() { self.p.remove(n); return Ok(()); }
        let mut p = Param::from_json(j).ok_or_else(|| format!("valore non valido per '{n}': {j}"))?;
        let fix = |v: Value| -> Result<Value, String> { coerce(&sp.kind, v).map_err(|e| format!("{n}: {e}")) };
        for k in p.keys.iter_mut() { k.v = fix(k.v.clone())?; }
        p.v = if let Some(k) = p.keys.first() { k.v.clone() } else { fix(p.v)? };
        self.p.insert(n.into(), p); Ok(())
    }
    /// Un parametro è visibile se la sua condizione è soddisfatta.
    pub fn visible(&self, p: &PSpec) -> bool { match p.when { None => true, Some((n, v)) => { let cur = match &self.g(n).v { Value::S(s) => s.clone(), Value::B(b) => b.to_string(), Value::F(x) => x.to_string(), _ => String::new() }; if let Some(r) = v.strip_prefix('!') { r != cur } else { v.split('|').any(|x| x == cur) } } } }
}
pub fn coerce(k: &Kind, v: Value) -> Result<Value, String> {
    Ok(match (k, v) {
        (Kind::Float | Kind::Int, Value::F(x)) => Value::F(x),
        (Kind::Float | Kind::Int, Value::B(b)) => Value::F(b as u8 as f32),
        (Kind::Bool, Value::B(b)) => Value::B(b), (Kind::Bool, Value::F(x)) => Value::B(x > 0.5),
        (Kind::Vec2, Value::V2(v)) => Value::V2(v), (Kind::Vec2, Value::F(x)) => Value::V2(glam::Vec2::splat(x)),
        (Kind::Vec3 | Kind::Color, Value::V3(v)) => Value::V3(v), (Kind::Vec3 | Kind::Color, Value::F(x)) => Value::V3(glam::Vec3::splat(x)),
        (Kind::Color, Value::S(s)) => Value::V3(parse_hex(&s).ok_or("colore non valido, usa #rrggbb")?),
        (Kind::Enum(o), Value::S(s)) => { let m = o.iter().find(|x| x.eq_ignore_ascii_case(&s)).ok_or_else(|| format!("'{s}' non è tra {}", o.join(", ")))?; Value::S(m.to_string()) }
        (Kind::Text | Kind::Code | Kind::Asset(_) | Kind::Part, Value::S(s)) => Value::S(s), (Kind::Text, Value::F(x)) => Value::S(x.to_string()),
        (Kind::Curve, Value::N(n)) => Value::N(n), (Kind::Curve, Value::F(x)) => Value::N(NumSeq::constant(x)),
        (Kind::Gradient, Value::C(n)) => Value::C(n), (Kind::Gradient, Value::V3(x)) => Value::C(ColorSeq::constant(x.to_array())),
        (Kind::Gradient, Value::S(s)) => Value::C(ColorSeq::constant(parse_hex(&s).ok_or("colore non valido")?.to_array())),
        (k, v) => return Err(format!("atteso {k:?}, ricevuto {}", v.kind_name())),
    })
}

pub struct Registry { pub layers: Vec<&'static str>, pub tex: Vec<&'static str>, pub gens: Vec<&'static str>, pub mods: Vec<&'static str>, /// operazioni di modellazione
    pub ops: Vec<&'static str>, pub map: HashMap<&'static str, Spec> }
pub fn reg() -> &'static Registry {
    static R: OnceLock<Registry> = OnceLock::new();
    R.get_or_init(|| {
        let mut r = Registry { layers: vec![], tex: vec![], gens: vec![], mods: vec![], ops: vec![], map: HashMap::new() };
        for s in layer_specs() { r.layers.push(s.id); r.map.insert(s.id, s); }
        for s in crate::texnodes::specs().into_iter().chain(crate::anime::specs()) { r.tex.push(s.id); r.map.insert(s.id, s); }
        for s in crate::fx3d::specs().into_iter().chain(crate::mesh::gen_specs()).chain(crate::forme3d::specs()) { r.gens.push(s.id); r.map.insert(s.id, s); }
        for s in crate::mesh::mod_specs() { r.mods.push(s.id); r.map.insert(s.id, s); }
        for s in crate::poli::op_specs() { r.ops.push(s.id); r.map.insert(s.id, s); }
        for s in misc_specs().into_iter().chain(crate::libreria::specs()) { r.map.insert(s.id, s); }
        r
    })
}
pub fn spec(id: &str) -> &'static Spec { static U: OnceLock<Spec> = OnceLock::new(); reg().map.get(id).unwrap_or_else(|| U.get_or_init(|| Spec::new("unknown", "Sconosciuto", "?", ""))) }
pub fn exists(id: &str) -> bool { reg().map.contains_key(id) }

pub const PARTS: &[&str] = &["world", "root", "HumanoidRootPart", "LowerTorso", "UpperTorso", "Head", "RightHand", "LeftHand", "RightLowerArm", "LeftLowerArm", "RightUpperArm", "LeftUpperArm", "RightFoot", "LeftFoot", "RightLowerLeg", "LeftLowerLeg", "Weapon", "WeaponTip"];

trait Common { fn xf(self) -> Self; }
impl Common for Spec {
    fn xf(self) -> Self {
        self.grp("Transform").v3("pos", [0.0; 3], -500.0, 500.0, "Posizione in stud rispetto al punto di origine dell'effetto (o alla parte agganciata)").v3("rot", [0.0; 3], -3600.0, 3600.0, "Orientamento in gradi, come Orientation in Studio (Y, poi X, poi Z)")
            .part("attach", "A cosa è agganciato: world resta dove nasce, root segue il personaggio, le altre seguono quella parte del rig")
    }
}

fn layer_specs() -> Vec<Spec> {
    vec![
        Spec::new("emitter", "Particelle", "Particelle", "ParticleEmitter di Roblox, proprietà 1:1, comprese Detail, Warp e AlphaErosion").xf().v3("size", [0.0; 3], 0.0, 500.0, "Dimensione della Part che emette. 0 = un punto (Attachment)")
            .grp("Emissione").i("EmitCount", 0, 0, 1000, "Quante particelle partono tutte insieme all'inizio (Emit)").i("burst_repeat", 1, 1, 200, "Quante volte ripetere la raffica").f("burst_interval", 0.1, 0.005, 5.0, "Secondi tra una raffica e la successiva")
            .f("Rate", 0.0, 0.0, 400.0, "Particelle al secondo mentre il livello è attivo (tetto Roblox 400, 100 su mobile)").v2("Lifetime", [0.5, 1.0], 0.0, 20.0, "Durata minima e massima di ogni particella (tetto 20 s)").v2("Speed", [5.0, 5.0], -200.0, 400.0, "Velocità iniziale in stud/s").v2("SpreadAngle", [0.0, 0.0], -180.0, 180.0, "Apertura del cono in gradi su X e Z")
            .en("EmissionDirection", &["Top", "Bottom", "Front", "Back", "Left", "Right"], "Faccia della Part da cui partono").i("seed", 1, 0, 9999, "Seme casuale (solo anteprima e bake)")
            .grp("Forma").en("Shape", &["Box", "Sphere", "Cylinder", "Disc"], "Volume di emissione").en("ShapeStyle", &["Volume", "Surface"], "Dentro il volume o solo sulla superficie").en("ShapeInOut", &["Outward", "Inward", "InAndOut"], "Verso l'esterno o l'interno").f("ShapePartial", 1.0, 0.0, 1.0, "Angolo della sfera, raggio superiore del cilindro, raggio interno del disco")
            .grp("Aspetto").asset("Texture", "graph", "Texture o flipbook dal grafo a nodi").gr("Color", &[(0.0, 0xffffff), (1.0, 0xffffff)], "Colore durante la vita").cv("Transparency", &[(0.0, 0.0), (0.7, 0.2), (1.0, 1.0)], 0.0, 1.0, "Trasparenza durante la vita").cv("Size", &[(0.0, 1.0), (1.0, 1.0)], 0.0, 60.0, "Dimensione in stud durante la vita").cv("Squash", &[(0.0, 0.0), (1.0, 0.0)], -3.0, 3.0, "Allunga (+) o schiaccia (-)")
            .f("LightEmission", 0.0, -1.0, 1.0, "0 normale, 1 additivo").f("LightInfluence", 0.0, 0.0, 1.0, "0 ignora la luce della scena").f("Brightness", 1.0, 0.0, 50.0, "Moltiplica la luce emessa: sopra 1 accende il bloom").en("Orientation", &["FacingCamera", "FacingCameraWorldUp", "VelocityParallel", "VelocityPerpendicular"], "Come è orientato il quad").f("ZOffset", 0.0, -50.0, 50.0, "Avvicina o allontana dalla camera senza cambiare dimensione")
            .v2("Rotation", [0.0, 0.0], -360.0, 360.0, "Rotazione iniziale").v2("RotSpeed", [0.0, 0.0], -2000.0, 2000.0, "Gradi al secondo")
            .grp("Movimento").v3("Acceleration", [0.0; 3], -500.0, 500.0, "Accelerazione nel mondo (gravità = Y negativa)").f("Drag", 0.0, -5.0, 40.0, "Quanto in fretta rallentano").f("VelocityInheritance", 0.0, 0.0, 1.0, "Quanta velocità ereditano dalla Part").b("LockedToPart", false, "Le particelle restano rigide con la Part").b("WindAffectsDrag", false, "Reagiscono al vento globale").f("TimeScale", 1.0, 0.0, 1.0, "Rallenta l'emettitore")
            .grp("Flipbook").en("FlipbookMode", &["OneShot", "Loop", "PingPong", "Random"], "Come scorre il flipbook").v2("FlipbookFramerate", [24.0, 24.0], 0.0, 30.0, "Fotogrammi al secondo (tetto 30, ignorato da OneShot)").b("FlipbookStartRandom", false, "Ogni particella parte da un frame casuale").b("FlipbookBlendFrames", true, "Sfuma tra un frame e l'altro")
            .grp("Detail, Warp, Erosion (beta Studio)").cv("AlphaErosion", &[(0.0, 0.0), (1.0, 0.0)], 0.0, 1.0, "Scioglie la particella partendo dalle zone con alpha basso")
            .b("DetailEnabled", false, "Seconda texture sopra la particella").asset("DetailTexture", "graph", "Texture di dettaglio, tileable").when("DetailEnabled", "true").cv("DetailSize", &[(0.0, 1.0), (1.0, 1.0)], 0.0, 8.0, "Scala del dettaglio (0.5 = ripetuto 2 volte)").when("DetailEnabled", "true").cv("DetailScrollSpeedX", &[(0.0, 0.0), (1.0, 0.0)], -5.0, 5.0, "Scorrimento X").when("DetailEnabled", "true").cv("DetailScrollSpeedY", &[(0.0, 0.0), (1.0, 0.0)], -5.0, 5.0, "Scorrimento Y").when("DetailEnabled", "true").v2("DetailRotation", [0.0, 0.0], -360.0, 360.0, "Rotazione del dettaglio").when("DetailEnabled", "true").v2("DetailRotSpeed", [0.0, 0.0], -720.0, 720.0, "Velocità di rotazione").when("DetailEnabled", "true").cv("DetailWarpStrength", &[(0.0, 1.0), (1.0, 1.0)], -10.0, 10.0, "Quanto il warp piega il dettaglio").when("DetailEnabled", "true")
            .b("WarpEnabled", false, "Piega la lettura delle texture con una mappa vettoriale").asset("WarpTexture", "graph", "Mappa warp: R e G sono il vettore, grigio 0.5 = fermo").when("WarpEnabled", "true").cv("BaseWarpStrength", &[(0.0, 1.0), (1.0, 1.0)], -10.0, 10.0, "Forza sulla texture base (1 = 10% del quad)").when("WarpEnabled", "true").cv("WarpSize", &[(0.0, 1.0), (1.0, 1.0)], 0.0, 8.0, "Scala della mappa").when("WarpEnabled", "true").cv("WarpScrollSpeedX", &[(0.0, 0.0), (1.0, 0.0)], -5.0, 5.0, "Scorrimento X").when("WarpEnabled", "true").cv("WarpScrollSpeedY", &[(0.0, 0.0), (1.0, 0.0)], -5.0, 5.0, "Scorrimento Y").when("WarpEnabled", "true").v2("WarpRotation", [0.0, 0.0], -360.0, 360.0, "Rotazione della mappa").when("WarpEnabled", "true").v2("WarpRotSpeed", [0.0, 0.0], -720.0, 720.0, "Velocità di rotazione").when("WarpEnabled", "true"),
        Spec::new("mesh", "Mesh FX", "Mesh", "Una mesh texturizzata e animata: fendenti, anelli, cupole, tornado, colonne").xf().v3("scale", [1.0; 3], 0.0, 200.0, "Scala per asse").f("grow", 1.0, 0.0, 100.0, "Scala uniforme, comoda da animare").v3("spin", [0.0; 3], -5000.0, 5000.0, "Rotazione continua in gradi al secondo")
            .grp("Aspetto").asset("mesh", "mesh", "Quale mesh usare").asset("texture", "graph", "Texture con alpha").en("surface", &["decal", "energia", "neon", "forcefield", "plastic", "glass", "pbr"], "decal = trasparente con texture; energia = solido luminoso con texture, per schegge e lame; neon = tinta unita luminosa; pbr = SurfaceAppearance").col("Color", 0xffffff, "Tinta").f("Transparency", 0.0, 0.0, 1.0, "0 visibile, 1 invisibile").f("Brightness", 1.0, 0.0, 30.0, "Sopra 1 accende il bloom").f("ZOffset", 0.0, -10.0, 10.0, "Ordine di disegno in anteprima").b("DoubleSided", true, "Visibile da entrambi i lati")
            .grp("UV").v2("uv_offset", [0.0, 0.0], -20.0, 20.0, "Sposta la texture (Decal.UVOffset): animalo per far scorrere o rivelare").v2("uv_scale", [1.0, 1.0], -20.0, 20.0, "Ripetizioni della texture (Decal.UVScale)").v2("uv_scroll", [0.0, 0.0], -20.0, 20.0, "Scorrimento continuo in UV al secondo").b("flipbook", false, "Usa la texture come flipbook sulla mesh").f("flip_fps", 24.0, 0.0, 60.0, "Fotogrammi al secondo; 0 = spalmati sulla durata del livello").when("flipbook", "true")
            .grp("Copie").i("copies", 1, 1, 64, "Quante copie").v3("copy_pos", [0.0; 3], -100.0, 100.0, "Spostamento per copia").v3("copy_rot", [0.0; 3], -360.0, 360.0, "Rotazione per copia").f("copy_scale", 1.0, 0.1, 3.0, "Scala per copia (moltiplicata)").f("copy_delay", 0.0, 0.0, 2.0, "Ritardo per copia in secondi").f("copy_random", 0.0, 0.0, 1.0, "Variazione casuale tra le copie")
            .grp("Deformazione").f("morph", 0.0, 0.0, 1.0, "Fase della deformazione: 0..1 lungo i parametri animati della mesh").i("morph_frames", 1, 1, 60, "Quante mesh esportare per riprodurre la deformazione (1 = mesh fissa)"),
        Spec::new("beam", "Beam", "Nastri", "Beam di Roblox tra due punti, con curva di Bezier e texture che scorre").xf().v3("p0", [0.0, 0.0, 0.0], -500.0, 500.0, "Attachment0").v3("p1", [0.0, 0.0, -10.0], -500.0, 500.0, "Attachment1").v3("dir0", [0.0; 3], -360.0, 360.0, "Orientamento Attachment0: l'asse X decide dove curva").v3("dir1", [0.0; 3], -360.0, 360.0, "Orientamento Attachment1").f("CurveSize0", 0.0, -100.0, 100.0, "Tensione all'inizio").f("CurveSize1", 0.0, -100.0, 100.0, "Tensione alla fine")
            .grp("Forma").f("Width0", 1.0, 0.0, 100.0, "Larghezza iniziale").f("Width1", 1.0, 0.0, 100.0, "Larghezza finale").i("Segments", 20, 1, 200, "Segmenti della curva").b("FaceCamera", true, "Rivolto alla camera").f("ZOffset", 0.0, -20.0, 20.0, "Ordine verso la camera")
            .grp("Aspetto").asset("Texture", "graph", "Texture: Y corre lungo il beam").gr("Color", &[(0.0, 0xffffff), (1.0, 0xffffff)], "Colore lungo il beam").cv("Transparency", &[(0.0, 0.0), (1.0, 0.0)], 0.0, 1.0, "Trasparenza lungo il beam").f("fade", 0.0, 0.0, 1.0, "Dissolvenza globale animabile").f("LightEmission", 1.0, 0.0, 1.0, "0 normale, 1 additivo").f("LightInfluence", 0.0, 0.0, 1.0, "Influenza della luce").f("Brightness", 1.0, 0.0, 50.0, "Luminosità").en("TextureMode", &["Stretch", "Wrap", "Static"], "Come si ripete").f("TextureLength", 1.0, 0.01, 100.0, "Ripetizioni (Stretch) o stud (Wrap)").f("TextureSpeed", 0.0, -30.0, 30.0, "Cicli al secondo")
            .grp("Copie").i("copies", 1, 1, 32, "Quanti beam").v3("copy_rot", [0.0, 0.0, 0.0], -360.0, 360.0, "Rotazione per copia"),
        Spec::new("lightning", "Fulmine", "Nastri", "Fulmini procedurali: nastri che si rigenerano, con diramazioni").xf().v3("p0", [0.0, 30.0, 0.0], -500.0, 500.0, "Partenza").v3("p1", [0.0, 0.0, 0.0], -500.0, 500.0, "Arrivo")
            .grp("Forma").i("strands", 2, 1, 12, "Fulmini paralleli").i("segments", 14, 2, 60, "Spezzate per fulmine").f("jitter", 2.0, 0.0, 30.0, "Ampiezza dello zig-zag").f("detail", 0.45, 0.0, 1.0, "Zig-zag fine sopra quello grande").i("branches", 4, 0, 24, "Diramazioni").f("branch_len", 0.35, 0.0, 1.0, "Lunghezza delle diramazioni").f("refresh", 24.0, 0.0, 60.0, "Rigenerazioni al secondo").f("grow", 1.0, 0.0, 1.0, "Quanto è uscito: anima da 0 a 1 per farlo scendere").i("seed", 1, 0, 9999, "Seme")
            .grp("Aspetto").f("width", 0.35, 0.0, 10.0, "Spessore del nucleo").f("glow_width", 2.2, 0.0, 30.0, "Spessore dell'alone").col("Color", 0x7fb4ff, "Colore dell'alone").col("core", 0xffffff, "Colore del nucleo").f("Transparency", 0.0, 0.0, 1.0, "Trasparenza").f("Brightness", 3.0, 0.0, 50.0, "Luminosità"),
        Spec::new("trail", "Trail", "Nastri", "Trail di Roblox: scia dietro una parte del rig, un'arma o un Null").xf().v3("a0", [0.0, 0.5, 0.0], -50.0, 50.0, "Primo bordo, relativo all'aggancio").v3("a1", [0.0, -0.5, 0.0], -50.0, 50.0, "Secondo bordo")
            .grp("Forma").f("Lifetime", 0.25, 0.01, 20.0, "Durata della scia").cv("WidthScale", &[(0.0, 1.0), (1.0, 0.0)], 0.0, 10.0, "Larghezza lungo la scia").f("MinLength", 0.05, 0.0, 10.0, "Distanza minima tra segmenti").b("FaceCamera", false, "Rivolta alla camera")
            .grp("Aspetto").asset("Texture", "graph", "Texture").gr("Color", &[(0.0, 0xffffff), (1.0, 0xffffff)], "Colore lungo la vita").cv("Transparency", &[(0.0, 0.0), (1.0, 1.0)], 0.0, 1.0, "Trasparenza lungo la vita").f("LightEmission", 1.0, 0.0, 1.0, "0 normale, 1 additivo").f("LightInfluence", 0.0, 0.0, 1.0, "Influenza della luce").f("Brightness", 1.0, 0.0, 50.0, "Luminosità").en("TextureMode", &["Stretch", "Wrap", "Static"], "Come si ripete").f("TextureLength", 1.0, 0.01, 100.0, "Lunghezza texture"),
        Spec::new("light", "Luce", "Luci", "PointLight, SpotLight o SurfaceLight animabili").xf().grp("Luce").en("type", &["Point", "Spot", "Surface"], "Tipo di luce").f("Brightness", 4.0, 0.0, 100.0, "Intensità").f("Range", 16.0, 0.0, 60.0, "Raggio in stud (tetto 60)").col("Color", 0xffffff, "Colore").f("Angle", 90.0, 0.0, 180.0, "Apertura").when("type", "Spot|Surface").b("Shadows", false, "Proietta ombre in Roblox").f("flicker", 0.0, 0.0, 1.0, "Tremolio").f("flicker_hz", 18.0, 1.0, 60.0, "Frequenza del tremolio"),
        Spec::new("null", "Null / Gruppo", "Struttura", "Punto invisibile: trascinaci sopra altri livelli per muoverli insieme").xf().f("grow", 1.0, 0.0, 50.0, "Scala dei figli").v3("spin", [0.0; 3], -5000.0, 5000.0, "Rotazione continua in gradi/s").grp("Traiettoria").f("orbit_radius", 0.0, 0.0, 200.0, "Raggio dell'orbita").f("orbit_speed", 1.0, -30.0, 30.0, "Giri al secondo").f("orbit_phase", 0.0, 0.0, 1.0, "Punto di partenza").f("orbit_rise", 0.0, -200.0, 200.0, "Salita in stud/s").f("wobble", 0.0, 0.0, 50.0, "Oscillazione casuale morbida").f("wobble_hz", 1.0, 0.0, 30.0, "Frequenza dell'oscillazione"),
        Spec::new("debris", "Detriti", "Fisica", "Pezzi 3D che volano: sassi che rimbalzano, schegge che schizzano via, frammenti sospesi, in orbita o risucchiati").xf().grp("Lancio").en("motion", &["bounce", "drift", "rise", "orbit", "implode"], "Come si muovono: bounce rimbalza a terra, drift scatta e frena in aria, rise sale girando, orbit gira attorno, implode viene risucchiato").i("count", 14, 1, 300, "Quanti pezzi").v2("Speed", [25.0, 45.0], 0.0, 300.0, "Velocità").f("spread", 55.0, 0.0, 180.0, "Apertura del cono verso l'alto").f("gravity", 120.0, 0.0, 500.0, "Gravità").f("bounce", 0.35, 0.0, 1.0, "Rimbalzo").f("spin", 600.0, 0.0, 3000.0, "Rotazione in gradi/s").f("radius", 1.0, 0.0, 60.0, "Raggio di partenza").f("Drag", 5.0, 0.0, 40.0, "Quanto frenano in aria").when("motion", "drift|rise").b("align", false, "Puntano dove stanno andando").i("seed", 1, 0, 9999, "Seme")
            .grp("Aspetto").asset("mesh", "mesh", "Mesh del pezzo (vuoto = blocco)").asset("texture", "graph", "Texture, con il materiale Energy").v2("size", [0.4, 1.1], 0.01, 30.0, "Dimensione minima e massima").v2("life", [0.8, 1.4], 0.05, 20.0, "Durata").col("Color", 0x6b6660, "Colore").en("material", &["Slate", "Neon", "SmoothPlastic", "Rock", "Ice", "Wood", "Metal", "Glass", "Energy"], "Materiale: Energy è il solido luminoso con texture").f("Brightness", 1.0, 0.0, 20.0, "Solo Neon ed Energy"),
        Spec::new("crater", "Cratere", "Fisica", "Anello di blocchi di terreno che si alzano, tipico dei combat Roblox").xf().grp("Forma").i("count", 18, 3, 120, "Blocchi").f("radius", 9.0, 0.5, 200.0, "Raggio").i("rings", 1, 1, 6, "Anelli").v3("block", [2.6, 2.2, 3.2], 0.1, 50.0, "Dimensione del blocco").f("tilt", 28.0, -90.0, 90.0, "Inclinazione verso l'esterno").f("random", 0.45, 0.0, 1.0, "Irregolarità").f("arc", 360.0, 1.0, 360.0, "Apertura dell'arco").i("seed", 1, 0, 9999, "Seme")
            .grp("Tempo").f("rise", 0.09, 0.01, 3.0, "Secondi per salire").f("stagger", 0.0, 0.0, 2.0, "Ritardo da un capo all'altro").f("sink", 0.6, 0.05, 5.0, "Secondi per rientrare alla fine").grp("Aspetto").col("Color", 0x5c5852, "Colore").b("match_ground", true, "In Roblox copia colore e materiale dal terreno sotto"),
        Spec::new("rig", "Personaggio", "Personaggio", "Il rig che esegue una clip. Gli altri livelli possono agganciarsi alle sue parti").grp("Animazione").asset("clip", "clip", "Clip da eseguire").f("speed", 1.0, 0.0, 5.0, "Velocità").f("time_offset", 0.0, -20.0, 20.0, "Spostamento in secondi").b("hold", true, "Tiene l'ultima posa dopo la fine").v3("pos", [0.0; 3], -500.0, 500.0, "Spostamento").v3("rot", [0.0; 3], -3600.0, 3600.0, "Orientamento").grp("Arma").en("weapon", &["none", "katana", "greatsword", "sword", "dagger", "spear", "staff", "axe", "scythe", "hammer", "fists"], "Arma nella mano destra").col("weapon_color", 0xcfd6e4, "Colore della lama").grp("Aspetto").f("Transparency", 0.0, 0.0, 1.0, "Trasparenza"),
        Spec::new("afterimage", "Afterimage", "Personaggio", "Copie fantasma del personaggio che svaniscono").grp("Copie").f("interval", 0.045, 0.01, 1.0, "Secondi tra una copia e l'altra").f("life", 0.28, 0.02, 5.0, "Durata").f("expand", 0.0, -0.5, 1.0, "Quanto si gonfia").grp("Aspetto").col("Color", 0x7fb4ff, "Colore iniziale").col("ColorEnd", 0x2a3cff, "Colore finale").f("Transparency", 0.35, 0.0, 1.0, "Trasparenza iniziale").f("Brightness", 1.4, 0.0, 20.0, "Luminosità"),
        Spec::new("highlight", "Highlight", "Personaggio", "Highlight di Roblox sul personaggio: riempimento e contorno").grp("Highlight").col("FillColor", 0xffffff, "Riempimento").f("FillTransparency", 0.0, 0.0, 1.0, "Trasparenza riempimento").col("OutlineColor", 0x000000, "Contorno").f("OutlineTransparency", 0.0, 0.0, 1.0, "Trasparenza contorno").en("DepthMode", &["AlwaysOnTop", "Occluded"], "Visibile attraverso gli oggetti"),
        Spec::new("camera", "Camera", "Camera e schermo", "Scossa, zoom e spinta della camera").grp("Scossa").f("shake", 0.6, 0.0, 10.0, "Ampiezza in stud").f("shake_rot", 1.2, 0.0, 30.0, "Ampiezza in gradi").f("frequency", 22.0, 0.5, 60.0, "Frequenza").f("decay", 6.0, 0.0, 40.0, "Quanto in fretta si spegne").i("seed", 1, 0, 9999, "Seme").grp("Obiettivo").f("fov", 0.0, -60.0, 60.0, "Gradi aggiunti al campo visivo").f("push", 0.0, -60.0, 60.0, "Stud verso il bersaglio").v3("offset", [0.0; 3], -100.0, 100.0, "Spostamento"),
        Spec::new("screen", "Schermo", "Camera e schermo", "Correzione colore, bloom, sfocatura, flash e impact frame").grp("ColorCorrection").f("Brightness", 0.0, -1.0, 1.0, "Luminosità").f("Contrast", 0.0, -1.0, 5.0, "Contrasto").f("Saturation", 0.0, -1.0, 2.0, "Saturazione").col("TintColor", 0xffffff, "Tinta").grp("Effetti").f("Blur", 0.0, 0.0, 56.0, "BlurEffect.Size").f("BloomAdd", 0.0, 0.0, 5.0, "Bloom extra").en("impact", &["none", "white_on_black", "black_on_white", "invert"], "Impact frame in stile anime").f("impact_mix", 1.0, 0.0, 1.0, "Forza dell'impact frame").when("impact", "white_on_black|black_on_white|invert").col("flash_color", 0xffffff, "Colore del flash").f("flash", 0.0, 0.0, 1.0, "Opacità del flash a tutto schermo").f("vignette", 0.0, 0.0, 1.0, "Vignettatura").asset("overlay", "graph", "Texture a tutto schermo (linee cinetiche ecc.)").f("overlay_alpha", 1.0, 0.0, 1.0, "Opacità della texture").col("overlay_color", 0xffffff, "Tinta della texture"),
        Spec::new("sound", "Suono", "Logica", "Riproduce un Sound nel punto dell'effetto").xf().grp("Suono").txt("SoundId", "", "rbxassetid://...").txt("file", "", "File locale sul PC, solo come promemoria").f("Volume", 0.7, 0.0, 10.0, "Volume").v2("PlaybackSpeed", [0.95, 1.05], 0.1, 4.0, "Velocità casuale").f("TimePosition", 0.0, 0.0, 60.0, "Da dove parte").f("RollOffMaxDistance", 150.0, 1.0, 10000.0, "Distanza massima"),
        Spec::new("event", "Evento", "Logica", "Marcatore con nome: il tuo codice lo riceve al momento giusto").grp("Evento").txt("name", "Hit", "Nome dell'evento").txt("value", "", "Valore passato al codice"),
    ]
}

fn misc_specs() -> Vec<Spec> {
    vec![
        Spec::new("env", "Ambiente", "Scena", "Scena di anteprima: luce, sfondo, terreno").grp("Scena").en("sky", &["night", "dusk", "day", "studio", "dark", "black", "white"], "Sfondo").col("ground", 0x555b68, "Colore del terreno").b("grid", true, "Griglia in stud").b("show_ground", true, "Mostra il terreno").b("show_dummy", true, "Mostra il manichino anche senza clip").f("ambient", 0.7, 0.0, 2.0, "Luce ambiente").f("sun", 1.5, 0.0, 4.0, "Intensità del sole").v2("sun_dir", [50.0, 35.0], -180.0, 180.0, "Altezza e direzione del sole")
            .grp("Bloom").f("bloom", 0.55, 0.0, 4.0, "BloomEffect.Intensity").f("bloom_size", 24.0, 0.0, 56.0, "BloomEffect.Size").f("bloom_threshold", 1.0, 0.0, 4.0, "BloomEffect.Threshold").b("tonemap", true, "Curva filmica simile a quella di Roblox"),
        Spec::new("graph", "Impostazioni texture", "Texture", "Uscita del grafo").grp("Uscita").en("size", &["512", "1024", "256", "128", "64"], "Lato della texture").en("flipbook", &["none", "4x4", "8x8", "2x2", "5x5", "6x6"], "Griglia del flipbook").b("loop", false, "Il flipbook si ripete: il primo e l'ultimo frame combaciano").f("padding", 3.0, 0.0, 20.0, "Bordo trasparente per cella, in percento").i("extend", 0, 0, 24, "Pixel attorno a ogni fotogramma che ne ripetono il bordo: per i flipbook stesi sulle mesh, così da lontano non si vedono righe del fotogramma accanto").b("bleed", true, "Estende il colore sotto i bordi trasparenti (niente aloni scuri)").b("white_rgb", false, "RGB tutto bianco, forma solo in alpha (si colora in Roblox)").b("pixel", false, "Filtro a pixel").en("maps", &["color", "pbr"], "pbr esporta anche normal, roughness, metalness ed emissive"),
        Spec::new("fluid", "Simulazione fluido", "Fluidi", "Griglia 3D con fuoco, fumo ed esplosioni").grp("Griglia").en("res", &["96", "64", "128", "160", "192", "48"], "Voxel sul lato").f("aspect", 1.5, 0.5, 2.5, "Altezza rispetto alla larghezza").i("frames", 64, 4, 128, "Frame da calcolare").f("fps", 30.0, 5.0, 120.0, "Frame al secondo della simulazione").i("warmup", 0, 0, 240, "Frame scartati all'inizio").i("substeps", 1, 1, 8, "Passi per frame").i("iterations", 28, 4, 120, "Precisione della pressione")
            .grp("Dinamica").f("buoyancy", 1.6, -10.0, 20.0, "Spinta del calore verso l'alto").f("weight", 0.15, -5.0, 10.0, "Peso del fumo").f("vorticity", 0.55, 0.0, 4.0, "Riccioli").f("turbulence", 0.35, 0.0, 6.0, "Rumore aggiunto alla velocità").f("turb_scale", 3.0, 0.3, 16.0, "Dimensione della turbolenza").f("turb_speed", 1.0, 0.0, 10.0, "Velocità della turbolenza").v3("wind", [0.0; 3], -10.0, 10.0, "Vento").f("vel_damp", 0.25, 0.0, 10.0, "Attrito").f("smoke_fade", 0.55, 0.0, 10.0, "Dissolvenza del fumo").f("cooling", 1.6, 0.0, 20.0, "Raffreddamento").f("burn", 2.2, 0.0, 20.0, "Velocità di combustione").f("burn_heat", 2.4, 0.0, 10.0, "Calore prodotto").f("burn_smoke", 0.6, 0.0, 5.0, "Fumo prodotto").f("expansion", 0.7, 0.0, 10.0, "Espansione dei gas").b("floor", true, "Pavimento solido").b("open_top", true, "Il fumo esce dai bordi")
            .grp("Render").gr("fire", &[(0.0, 0x000000), (0.18, 0x3a0a02), (0.42, 0xd8420a), (0.7, 0xffa92e), (1.0, 0xfff6d8)], "Colore del fuoco dal freddo al caldo").f("fire_gain", 3.2, 0.0, 30.0, "Intensità del fuoco").f("fire_low", 0.12, 0.0, 1.0, "Soglia minima del calore visibile").col("smoke_color", 0x8d8a92, "Colore del fumo").col("shadow_color", 0x15131c, "Colore in ombra").f("density", 9.0, 0.0, 80.0, "Opacità del fumo").f("shadow", 1.0, 0.0, 6.0, "Ombra propria").v2("light", [55.0, 30.0], -180.0, 180.0, "Altezza e direzione della luce").f("light_gain", 1.3, 0.0, 6.0, "Luce").f("ambient", 0.35, 0.0, 3.0, "Luce ambiente")
            .grp("Camera").f("yaw", 25.0, -360.0, 360.0, "Rotazione").f("pitch", 8.0, -89.0, 89.0, "Inclinazione").f("zoom", 1.0, 0.2, 4.0, "Zoom").f("center", 0.5, 0.0, 1.0, "Altezza inquadrata").b("ortho", true, "Proiezione ortografica (migliore per i flipbook)"),
        Spec::new("source", "Sorgente", "Fluidi", "Dove e quando entra materiale nella simulazione").grp("Forma").en("shape", &["sphere", "disc", "ring", "box", "line", "cone", "points"], "Forma").v3("pos", [0.0, 0.12, 0.0], -1.0, 2.5, "Posizione: 0 = centro, Y 0 = pavimento, 1 = una larghezza").f("radius", 0.13, 0.0, 1.0, "Raggio").f("thickness", 0.05, 0.0, 0.6, "Spessore").v3("dir", [0.0, 1.0, 0.0], -1.0, 1.0, "Direzione").f("noise", 0.7, 0.0, 2.0, "Irregolarità").f("noise_scale", 6.0, 0.5, 30.0, "Dimensione dell'irregolarita'").i("points", 6, 1, 32, "Quanti punti").when("shape", "points").i("seed", 1, 0, 9999, "Seme")
            .grp("Tempo").f("start", 0.0, 0.0, 20.0, "Inizio in secondi").f("dur", 100.0, 0.0, 100.0, "Durata").cv("strength", &[(0.0, 1.0), (1.0, 1.0)], 0.0, 2.0, "Intensità durante la vita").grp("Materia").f("smoke", 0.0, 0.0, 20.0, "Fumo").f("heat", 1.0, 0.0, 20.0, "Calore").f("fuel", 1.0, 0.0, 20.0, "Combustibile").f("push", 1.2, -20.0, 20.0, "Spinta lungo la direzione").f("blast", 0.0, -40.0, 40.0, "Spinta radiale").f("swirl", 0.0, -30.0, 30.0, "Rotazione attorno alla direzione"),
        Spec::new("clip", "Impostazioni clip", "Animazione", "Fisica e finitura della clip").grp("Clip").asset("rig", "rig", "R15, R6 o un rig inviato da Studio (vuoto = R15)").f("length", 1.0, 0.05, 60.0, "Durata").b("loop", false, "In ciclo").en("priority", &["Action", "Action2", "Action3", "Action4", "Movement", "Idle", "Core"], "Priorità").f("bake_fps", 60.0, 10.0, 60.0, "Campionamento in export").f("tolerance", 0.25, 0.0, 5.0, "Gradi di errore ammessi quando si tolgono chiavi superflue")
            .grp("Fisica secondaria").f("overlap", 0.35, 0.0, 1.0, "Trascinamento: braccia, testa e polsi arrivano dopo e superano la posa").f("spring", 3.2, 0.5, 12.0, "Frequenza della molla (basso = molle)").f("damping", 0.42, 0.05, 1.5, "Smorzamento (basso = oscilla di più)").f("balance", 0.35, 0.0, 1.0, "Il bacino si sposta sopra i piedi d'appoggio").f("breath", 0.6, 0.0, 4.0, "Respiro in gradi").f("breath_hz", 0.45, 0.05, 3.0, "Ritmo del respiro").f("life", 0.5, 0.0, 5.0, "Micro movimento casuale in gradi").f("inertia", 0.3, 0.0, 1.0, "Il busto reagisce alle accelerazioni del bacino").i("seed", 1, 0, 9999, "Seme")
            .grp("Piedi").b("foot_lock", true, "I piedi bloccati restano fermi (IK)").f("floor", 0.0, -5.0, 5.0, "Altezza del pavimento"),
    ]
}
