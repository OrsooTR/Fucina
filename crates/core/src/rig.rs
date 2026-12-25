//! Rig R15/R6, cinematica diretta e inversa, clip con fisica secondaria (molle, inerzia, equilibrio).
use crate::mesh::{euler, MeshData};
use crate::schema::Props;
use crate::value::*;
use glam::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// CFrame: posizione + rotazione, stessa composizione di Roblox.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cf { pub p: Vec3, pub r: Quat }
impl Default for Cf { fn default() -> Self { Cf::ID } }
impl Cf {
    pub const ID: Cf = Cf { p: Vec3::ZERO, r: Quat::IDENTITY };
    pub fn new(p: Vec3, r: Quat) -> Self { Cf { p, r } }
    pub fn at(x: f32, y: f32, z: f32) -> Self { Cf { p: vec3(x, y, z), r: Quat::IDENTITY } }
    pub fn deg(p: Vec3, d: Vec3) -> Self { Cf { p, r: euler(d) } }
    pub fn inv(&self) -> Cf { let r = self.r.inverse(); Cf { p: r * -self.p, r } }
    pub fn pt(&self, v: Vec3) -> Vec3 { self.r * v + self.p }
    pub fn mat(&self) -> Mat4 { Mat4::from_rotation_translation(self.r, self.p) }
    pub fn lerp(&self, b: &Cf, u: f32) -> Cf { Cf { p: self.p.lerp(b.p, u), r: self.r.slerp(b.r, u) } }
}
impl std::ops::Mul for Cf { type Output = Cf; fn mul(self, o: Cf) -> Cf { Cf { p: self.p + self.r * o.p, r: (self.r * o.r).normalize() } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigPart { pub name: String, pub size: Vec3, pub color: Vec3 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RigJoint { pub name: String, pub p0: usize, pub p1: usize, pub c0: Cf, pub c1: Cf }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rig { pub name: String, pub parts: Vec<RigPart>, pub joints: Vec<RigJoint>, /** altezza del centro di HumanoidRootPart dal pavimento */ pub root_y: f32 }

fn customs() -> &'static std::sync::RwLock<std::collections::HashMap<String, &'static Rig>> { static C: std::sync::OnceLock<std::sync::RwLock<std::collections::HashMap<String, &'static Rig>>> = std::sync::OnceLock::new(); C.get_or_init(Default::default) }
impl Rig {
    pub fn part(&self, n: &str) -> Option<usize> { self.parts.iter().position(|p| p.name == n) }
    /// Indice della giuntura che muove una parte
    pub fn joint_of(&self, part: &str) -> Option<usize> { let i = self.part(part)?; self.joints.iter().position(|j| j.p1 == i) }
    pub fn r15() -> &'static Rig { static R: std::sync::OnceLock<Rig> = std::sync::OnceLock::new(); R.get_or_init(|| {
        let (skin, suit, dark, cloth) = (hex(0xf0c4a2), hex(0x4a62a0), hex(0x3a4366), hex(0x6f86c4));
        let defs: [(&str, [f32; 3], Vec3); 16] = [("HumanoidRootPart", [2.0, 2.0, 1.0], suit), ("LowerTorso", [2.0, 0.4, 1.0], hex(0x2f3a5c)), ("UpperTorso", [2.0, 1.6, 1.0], suit), ("Head", [1.2, 1.2, 1.2], skin),
            ("RightUpperArm", [1.0, 1.169, 1.0], cloth), ("RightLowerArm", [1.0, 1.052, 1.0], skin), ("RightHand", [1.0, 0.3, 1.0], dark), ("LeftUpperArm", [1.0, 1.169, 1.0], cloth), ("LeftLowerArm", [1.0, 1.052, 1.0], skin), ("LeftHand", [1.0, 0.3, 1.0], dark),
            ("RightUpperLeg", [1.0, 1.217, 1.0], dark), ("RightLowerLeg", [1.0, 1.193, 1.0], hex(0x4d5880)), ("RightFoot", [1.0, 0.3, 1.0], hex(0x2a2f45)), ("LeftUpperLeg", [1.0, 1.217, 1.0], dark), ("LeftLowerLeg", [1.0, 1.193, 1.0], hex(0x4d5880)), ("LeftFoot", [1.0, 0.3, 1.0], hex(0x2a2f45))];
        let parts: Vec<RigPart> = defs.iter().map(|d| RigPart { name: d.0.into(), size: d.1.into(), color: d.2 }).collect();
        let ix = |n: &str| parts.iter().position(|p| p.name == n).unwrap();
        let mut joints = vec![];
        let mut j = |n: &str, a: &str, b: &str, c0: [f32; 3], c1: [f32; 3]| joints.push(RigJoint { name: n.into(), p0: ix(a), p1: ix(b), c0: Cf::new(c0.into(), Quat::IDENTITY), c1: Cf::new(c1.into(), Quat::IDENTITY) });
        j("Root", "HumanoidRootPart", "LowerTorso", [0.0, -1.0, 0.0], [0.0, -0.2, 0.0]); j("Waist", "LowerTorso", "UpperTorso", [0.0, 0.2, 0.0], [0.0, -0.8, 0.0]); j("Neck", "UpperTorso", "Head", [0.0, 0.8, 0.0], [0.0, -0.6, 0.0]);
        for (s, k) in [("Right", 1.0), ("Left", -1.0)] {
            let n = |x: &str| format!("{s}{x}");
            j(&n("Shoulder"), "UpperTorso", &n("UpperArm"), [k, 0.563, 0.0], [-0.5 * k, 0.394, 0.0]); j(&n("Elbow"), &n("UpperArm"), &n("LowerArm"), [0.0, -0.334, 0.0], [0.0, 0.259, 0.0]); j(&n("Wrist"), &n("LowerArm"), &n("Hand"), [0.0, -0.501, 0.0], [0.0, 0.125, 0.0]);
            j(&n("Hip"), "LowerTorso", &n("UpperLeg"), [0.5 * k, -0.2, 0.0], [0.0, 0.421, 0.0]); j(&n("Knee"), &n("UpperLeg"), &n("LowerLeg"), [0.0, -0.401, 0.0], [0.0, 0.379, 0.0]); j(&n("Ankle"), &n("LowerLeg"), &n("Foot"), [0.0, -0.547, 0.0], [0.0, 0.102, 0.0]);
        }
        Rig { name: "R15".into(), parts, joints, root_y: 3.0 }
    }) }
    pub fn r6() -> &'static Rig { static R: std::sync::OnceLock<Rig> = std::sync::OnceLock::new(); R.get_or_init(|| {
        let (skin, suit, dark) = (hex(0xe8b998), hex(0x3d4f7a), hex(0x23283a));
        let parts = [("HumanoidRootPart", [2.0, 2.0, 1.0], suit), ("Torso", [2.0, 2.0, 1.0], suit), ("Head", [1.2, 1.2, 1.2], skin), ("Right Arm", [1.0, 2.0, 1.0], skin), ("Left Arm", [1.0, 2.0, 1.0], skin), ("Right Leg", [1.0, 2.0, 1.0], dark), ("Left Leg", [1.0, 2.0, 1.0], dark)].iter().map(|d| RigPart { name: d.0.into(), size: d.1.into(), color: d.2 }).collect();
        let m = |x: Vec3, y: Vec3, z: Vec3| Quat::from_mat3(&Mat3::from_cols(x, y, z));
        // matrici di Roblox (righe): Root/Neck = -1,0,0 / 0,0,1 / 0,1,0 ; destra = 0,0,1 / 0,1,0 / -1,0,0 ; sinistra = 0,0,-1 / 0,1,0 / 1,0,0
        let (rn, rr, rl) = (m(vec3(-1., 0., 0.), vec3(0., 0., 1.), vec3(0., 1., 0.)), m(vec3(0., 0., -1.), Vec3::Y, vec3(1., 0., 0.)), m(vec3(0., 0., 1.), Vec3::Y, vec3(-1., 0., 0.)));
        let j = |n: &str, a: usize, b: usize, p0: [f32; 3], p1: [f32; 3], r: Quat| RigJoint { name: n.into(), p0: a, p1: b, c0: Cf::new(p0.into(), r), c1: Cf::new(p1.into(), r) };
        Rig { name: "R6".into(), parts, root_y: 3.0, joints: vec![j("RootJoint", 0, 1, [0.; 3], [0.; 3], rn), j("Neck", 1, 2, [0., 1., 0.], [0., -0.5, 0.], rn), j("Right Shoulder", 1, 3, [1., 0.5, 0.], [-0.5, 0.5, 0.], rr), j("Left Shoulder", 1, 4, [-1., 0.5, 0.], [0.5, 0.5, 0.], rl), j("Right Hip", 1, 5, [1., -1., 0.], [0.5, 1., 0.], rr), j("Left Hip", 1, 6, [-1., -1., 0.], [-0.5, 1., 0.], rl)] }
    }) }
    pub fn get(n: &str) -> &'static Rig { match n { "R6" => Rig::r6(), "R15" | "" => Rig::r15(), _ => customs().read().unwrap().get(n).copied().unwrap_or_else(Rig::r15) } }
    /// Tutti i rig conosciuti, quelli standard per primi.
    pub fn tutti() -> Vec<&'static Rig> { let mut v = vec![Rig::r15(), Rig::r6()]; let mut a: Vec<&'static Rig> = customs().read().unwrap().values().copied().collect(); a.sort_by(|x, y| x.name.cmp(&y.name)); v.extend(a); v }
    /// Aggiunge un rig personalizzato (mob, boss, creature) a quelli disponibili.
    pub fn register(r: Rig) { if customs().read().unwrap().get(&r.name).is_some_and(|x| **x == r) { return; } customs().write().unwrap().insert(r.name.clone(), Box::leak(Box::new(r))); }
    /// Rotazione di riposo tra le due parti: identità nei rig standard, qualunque in quelli personalizzati.
    fn rest(j: &RigJoint) -> Quat { (j.c0.r * j.c1.r.inverse()).normalize() }
    /// Costruisce il rig dai Motor6D letti dal plugin di Studio: ordina la gerarchia e scarta le parti scollegate.
    pub fn from_studio(j: &serde_json::Value) -> Result<Rig, String> {
        let v3 = |a: &serde_json::Value| Some(vec3(a.get(0)?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32)).filter(|v| v.is_finite());
        let cf = |a: &serde_json::Value| -> Option<Cf> { let v: Vec<f32> = a.as_array()?.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect(); if v.len() != 12 || v.iter().any(|x| !x.is_finite()) { return None; } Some(Cf::new(vec3(v[0], v[1], v[2]), Quat::from_mat3(&Mat3::from_cols(vec3(v[3], v[6], v[9]), vec3(v[4], v[7], v[10]), vec3(v[5], v[8], v[11]))).normalize())) };
        let ps = j["parts"].as_array().ok_or("rig senza parti")?; let js = j["joints"].as_array().ok_or("rig senza Motor6D")?; if ps.len() > 400 { return Err("rig con troppe parti (massimo 400)".into()); }
        let parts: Vec<RigPart> = ps.iter().map(|p| Some(RigPart { name: p["name"].as_str()?.chars().take(60).collect(), size: v3(&p["size"])?, color: v3(&p["color"])? })).collect::<Option<_>>().ok_or("parti illeggibili")?;
        let mut left: Vec<RigJoint> = js.iter().filter_map(|x| { let (a, b) = (x["p0"].as_u64()? as usize, x["p1"].as_u64()? as usize); if a >= parts.len() || b >= parts.len() || a == b { return None; } Some(RigJoint { name: x["name"].as_str()?.into(), p0: a, p1: b, c0: cf(&x["c0"])?, c1: cf(&x["c1"])? }) }).collect(); if left.is_empty() { return Err("il modello non ha Motor6D: serve un rig animabile".into()); }
        let root = parts.iter().position(|p| p.name == "HumanoidRootPart").filter(|r| left.iter().any(|j| j.p0 == *r)).or_else(|| (0..parts.len()).find(|i| left.iter().any(|j| j.p0 == *i) && !left.iter().any(|j| j.p1 == *i))).ok_or("non trovo la parte radice del rig")?;
        let mut map = vec![usize::MAX; parts.len()]; map[root] = 0; let mut op = vec![parts[root].clone()]; let mut oj = vec![];
        loop { let Some(i) = left.iter().position(|j| map[j.p0] != usize::MAX && map[j.p1] == usize::MAX) else { break }; let mut j = left.remove(i); map[j.p1] = op.len(); op.push(parts[j.p1].clone()); j.p0 = map[j.p0]; j.p1 = map[j.p1]; oj.push(j); }
        let mut names = std::collections::HashSet::new(); for p in &op { if !names.insert(p.name.clone()) { return Err(format!("due parti animate si chiamano '{}': Roblox abbina le pose per nome, rinominane una", p.name)); } }
        let mut r = Rig { name: j["name"].as_str().unwrap_or("Rig").chars().take(40).collect(), parts: op, joints: oj, root_y: 0.0 }; if matches!(r.name.as_str(), "R15" | "R6" | "") { r.name = format!("{} personalizzato", r.name).trim().into(); }
        let w = r.fk(Cf::ID, &vec![Cf::ID; r.joints.len()]); let lo = w.iter().zip(&r.parts).skip(1).flat_map(|(c, p)| (0..8).map(move |k| c.pt(p.size * 0.5 * vec3(if k & 1 > 0 { 1.0 } else { -1.0 }, if k & 2 > 0 { 1.0 } else { -1.0 }, if k & 4 > 0 { 1.0 } else { -1.0 })).y)).fold(f32::MAX, f32::min); r.root_y = if lo.is_finite() { -lo } else { 3.0 }; Ok(r)
    }
    /// FK: le pose sono rotazioni allineate agli assi della parte (come le scrive chi anima), la conversione al frame del Motor6D è interna.
    pub fn fk(&self, root: Cf, pose: &[Cf]) -> Vec<Cf> {
        let mut w = vec![root; self.parts.len()];
        for (i, j) in self.joints.iter().enumerate() { w[j.p1] = w[j.p0] * Cf::new(j.c0.p, Quat::IDENTITY) * pose[i] * Cf::new(Vec3::ZERO, Self::rest(j)) * Cf::new(-j.c1.p, Quat::IDENTITY); }
        w
    }
    /// Trasforma una posa "allineata alla parte" nel Transform del Motor6D.
    pub fn to_motor(&self, i: usize, c: Cf) -> Cf { let k = self.joints[i].c0.r; Cf { p: k.inverse() * c.p, r: (k.inverse() * c.r * k).normalize() } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseKey { pub t: f32, #[serde(default)] pub r: Vec3, #[serde(default, skip_serializing_if = "is_zero")] pub p: Vec3, #[serde(with = "ease_s", default = "ease_auto")] pub e: Ease }
/// Bersaglio IK nello spazio della radice (origine al suolo, sotto il personaggio): posizione della suola o del palmo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IkKey { pub t: f32, pub p: Vec3, #[serde(default)] pub r: Vec3, #[serde(default = "one")] pub w: f32, #[serde(default, skip_serializing_if = "is_zero")] pub pole: Vec3, #[serde(with = "ease_s", default = "ease_auto")] pub e: Ease }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker { pub t: f32, pub name: String, #[serde(default)] pub value: String }
fn is_zero(v: &Vec3) -> bool { *v == Vec3::ZERO }
fn one() -> f32 { 1.0 }
fn ease_auto() -> Ease { Ease::Auto }
mod ease_s { use super::Ease; use serde::*; pub fn serialize<S: Serializer>(e: &Ease, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&e.name()) } pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Ease, D::Error> { let s = String::deserialize(d)?; Ease::parse(&s).ok_or_else(|| de::Error::custom(format!("easing sconosciuto: {s}"))) } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip { pub id: String, pub name: String, pub props: Props, #[serde(default)] pub tracks: BTreeMap<String, Vec<PoseKey>>, #[serde(default)] pub ik: BTreeMap<String, Vec<IkKey>>, #[serde(default)] pub markers: Vec<Marker> }

pub fn rotvec(q: Quat) -> Vec3 { let q = if q.w < 0.0 { -q } else { q }; let (a, an) = q.to_axis_angle(); if an < 1e-7 { Vec3::ZERO } else { a * an } }
pub fn exp(v: Vec3) -> Quat { let a = v.length(); if a < 1e-7 { Quat::IDENTITY } else { Quat::from_axis_angle(v / a, a) } }

fn sample<K, V: Clone>(keys: &[K], t: f32, looped: Option<f32>, tm: impl Fn(&K) -> f32, ease: impl Fn(&K) -> Ease, val: impl Fn(&K) -> V, seg: impl Fn(&V, &V, f32) -> V, auto: impl Fn(Option<(&V, f32)>, &V, &V, Option<(&V, f32)>, f32, f32) -> V) -> V {
    let n = keys.len(); let (first, last) = (tm(&keys[0]), tm(&keys[n - 1]));
    if n == 1 || t <= first { return val(&keys[0]); } if t >= last { return val(&keys[n - 1]); }
    let i = keys.partition_point(|k| tm(k) <= t) - 1; let (a, b) = (&keys[i], &keys[i + 1]); let d = (tm(b) - tm(a)).max(1e-5); let u = (t - tm(a)) / d; let (va, vb) = (val(a), val(b));
    if ease(a) == Ease::Auto {
        let wrap = looped.filter(|l| first < 1e-3 && (last - l).abs() < 1e-3 && n > 2);
        let pre = if i > 0 { Some((val(&keys[i - 1]), tm(a) - tm(&keys[i - 1]))) } else if wrap.is_some() { Some((val(&keys[n - 2]), last - tm(&keys[n - 2]))) } else { None };
        let nxt = if i + 2 < n { Some((val(&keys[i + 2]), tm(&keys[i + 2]) - tm(b))) } else if wrap.is_some() { Some((val(&keys[1]), tm(&keys[1]) - first)) } else { None };
        return auto(pre.as_ref().map(|x| (&x.0, x.1)), &va, &vb, nxt.as_ref().map(|x| (&x.0, x.1)), d, u);
    }
    seg(&va, &vb, ease(a).at(u))
}
/// Tangente limitata: continua ma senza sbordare quando il movimento inverte direzione.
fn tan3(prev: Vec3, h0: f32, next: Vec3, h1: f32) -> Vec3 { let (s0, s1) = (prev / h0.max(1e-4), next / h1.max(1e-4)); let m = ((s0 * h1 + s1 * h0) / (h0 + h1)).clamp_length_max(3.0 * s0.length().min(s1.length())); let c = s0.normalize_or_zero().dot(s1.normalize_or_zero()); if c <= 0.0 { m * (0.35 + 0.35 * c) } else { m } }
/// Come sopra ma asse per asse: un piede che atterra non sfonda il pavimento anche se continua a scivolare in avanti.
fn tanp(prev: Vec3, h0: f32, next: Vec3, h1: f32) -> Vec3 { let (s0, s1) = (prev / h0.max(1e-4), next / h1.max(1e-4)); let m = (s0 * h1 + s1 * h0) / (h0 + h1); Vec3::from_array(std::array::from_fn(|i| if s0[i] * s1[i] <= 0.0 { 0.0 } else { let k = 3.0 * s0[i].abs().min(s1[i].abs()); m[i].clamp(-k, k) })) }
fn herm(a: Vec3, b: Vec3, ma: Vec3, mb: Vec3, d: f32, u: f32) -> Vec3 { let (u2, u3) = (u * u, u * u * u); a * (2.0 * u3 - 3.0 * u2 + 1.0) + ma * d * (u3 - 2.0 * u2 + u) + b * (3.0 * u2 - 2.0 * u3) + mb * d * (u3 - u2) }
fn auto_v(p: Option<(&Vec3, f32)>, a: &Vec3, b: &Vec3, n: Option<(&Vec3, f32)>, d: f32, u: f32) -> Vec3 { let ma = p.map_or(Vec3::ZERO, |(q, h)| tanp(*a - *q, h, *b - *a, d)); let mb = n.map_or(Vec3::ZERO, |(q, h)| tanp(*b - *a, d, *q - *b, h)); herm(*a, *b, ma, mb, d, u) }
fn auto_q(p: Option<(&Quat, f32)>, a: &Quat, b: &Quat, n: Option<(&Quat, f32)>, d: f32, u: f32) -> Quat {
    let dl = |x: Quat, y: Quat| rotvec(y * x.inverse()); let ab = dl(*a, *b);
    let ma = p.map_or(Vec3::ZERO, |(q, h)| tan3(dl(*q, *a), h, ab, d)); let mb = n.map_or(Vec3::ZERO, |(q, h)| tan3(ab, d, dl(*b, *q), h));
    (exp(herm(Vec3::ZERO, ab, ma, mb, d, u)) * *a).normalize()
}

/// Clip campionata a passo fisso, pronta per essere riprodotta o esportata.
#[derive(Clone, Debug, Default)]
pub struct Baked { pub fps: f32, pub len: f32, pub looped: bool, pub frames: Vec<Vec<Cf>>, pub weapon: Vec<Cf> }
impl Baked {
    pub fn at(&self, t: f32) -> (Vec<Cf>, Cf) {
        if self.frames.is_empty() { return (vec![], Cf::ID); }
        let t = if self.looped { t.rem_euclid(self.len.max(1e-4)) } else { t.clamp(0.0, self.len) }; let x = t * self.fps; let i = (x as usize).min(self.frames.len() - 1); let k = (i + 1).min(self.frames.len() - 1); let u = (x - i as f32).clamp(0.0, 1.0);
        (self.frames[i].iter().zip(&self.frames[k]).map(|(a, b)| a.lerp(b, u)).collect(), self.weapon[i].lerp(&self.weapon[k], u))
    }
}

struct Limb { up: usize, lo: usize, end: usize, arm: bool, tip: Vec3 }
fn limb(rig: &Rig, n: &str) -> Option<Limb> {
    let (s, k) = if let Some(s) = n.strip_suffix("Foot") { (s, false) } else { (n.strip_suffix("Hand")?, true) };
    let j = |x: &str| rig.joint_of(&format!("{s}{x}")); let tip = vec3(0.0, -rig.parts[rig.part(n)?].size.y * 0.5, 0.0); Some(if k { Limb { up: j("UpperArm")?, lo: j("LowerArm")?, end: j("Hand")?, arm: true, tip } } else { Limb { up: j("UpperLeg")?, lo: j("LowerLeg")?, end: j("Foot")?, arm: false, tip } })
}
fn frame(y: Vec3, x: Vec3) -> Quat { let y = y.normalize_or(Vec3::Y); let x = (x - y * x.dot(y)).normalize_or(y.any_orthonormal_vector()); Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))) }

impl Clip {
    pub fn new(id: &str, name: &str) -> Self { Clip { id: id.into(), name: name.into(), props: Props::new("clip"), tracks: BTreeMap::new(), ik: BTreeMap::new(), markers: vec![] } }
    pub fn rig(&self) -> &'static Rig { Rig::get(self.props.s("rig")) }
    pub fn len(&self) -> f32 { self.props.f("length", 0.0).max(0.02) }
    pub fn looped(&self) -> bool { self.props.b("loop", 0.0) }
    pub fn set_pose(&mut self, joint: &str, t: f32, r: Vec3, p: Vec3, e: Ease) { let v = self.tracks.entry(joint.into()).or_default(); if let Some(k) = v.iter_mut().find(|k| (k.t - t).abs() < 1e-3) { k.r = r; k.p = p; k.e = e; } else { v.push(PoseKey { t, r, p, e }); v.sort_by(|a, b| a.t.total_cmp(&b.t)); } }
    pub fn set_ik(&mut self, eff: &str, k: IkKey) { let v = self.ik.entry(eff.into()).or_default(); if let Some(o) = v.iter_mut().find(|o| (o.t - k.t).abs() < 1e-3) { *o = k; } else { v.push(k); v.sort_by(|a, b| a.t.total_cmp(&b.t)); } }
    pub fn local(&self, joint: &str, t: f32) -> Cf {
        let Some(k) = self.tracks.get(joint).filter(|k| !k.is_empty()) else { return Cf::ID }; let lp = self.looped().then(|| self.len());
        Cf { p: sample(k, t, lp, |k| k.t, |k| k.e, |k| k.p, |a, b, u| a.lerp(*b, u), auto_v), r: sample(k, t, lp, |k| k.t, |k| k.e, |k| euler(k.r), |a, b, u| a.slerp(*b, u), auto_q) }
    }
    pub fn raw(&self, t: f32) -> Vec<Cf> { let r = self.rig(); r.joints.iter().map(|j| self.local(&r.parts[j.p1].name, t)).collect() }
    pub fn ik_at(&self, e: &str, t: f32) -> Option<(Vec3, Quat, f32, Vec3)> {
        let k = self.ik.get(e).filter(|k| !k.is_empty())?; let lp = self.looped().then(|| self.len());
        let v = |f: fn(&IkKey) -> Vec3| sample(k, t, lp, |k| k.t, |k| k.e, f, |a, b, u| a.lerp(*b, u), auto_v);
        Some((v(|k| k.p), sample(k, t, lp, |k| k.t, |k| k.e, |k| euler(k.r), |a, b, u| a.slerp(*b, u), auto_q), v(|k| vec3(k.w, 0.0, 0.0)).x.clamp(0.0, 1.0), v(|k| k.pole)))
    }
    fn solve_limb(&self, rig: &Rig, pose: &mut [Cf], l: &Limb, tgt: Vec3, rot: Quat, w: f32, pole: Vec3) {
        if w < 1e-3 { return; } let root = Cf::at(0.0, rig.root_y, 0.0); let ws = rig.fk(root, pose); let (ju, jl, je) = (&rig.joints[l.up], &rig.joints[l.lo], &rig.joints[l.end]);
        let s = ws[ju.p0].pt(ju.c0.p); let wrist = tgt + rot * (je.c1.p - l.tip); let (v1, v2) = (jl.c0.p - ju.c1.p, je.c0.p - jl.c1.p); let (a, b) = (v1.length(), v2.length());
        let mut d = wrist - s; let len = d.length().clamp((a - b).abs() + 0.02, (a + b) * 0.9995); d = d.normalize_or(Vec3::NEG_Y);
        let dflt = if l.arm { ws[ju.p0].r * vec3(if v1.x > 0.0 { 0.45 } else { -0.45 }, -0.35, 1.0) } else { (rot * Vec3::NEG_Z + ws[ju.p0].r * Vec3::NEG_Z * 0.5).normalize_or(Vec3::NEG_Z) };
        let pl = if pole.length_squared() > 1e-6 { pole } else { dflt }; let pp = (pl - d * pl.dot(d)).normalize_or(d.any_orthonormal_vector()); let ca = ((a * a + len * len - b * b) / (2.0 * a * len)).clamp(-1.0, 1.0);
        let el = s + d * (a * ca) + pp * (a * (1.0 - ca * ca).max(0.0).sqrt()); let wr = s + d * len; let hinge = d.cross(pp) * if l.arm { -1.0 } else { 1.0 };
        let ru = frame(-(el - s), hinge) * frame(-v1, Vec3::X).inverse(); let rl = frame(-(wr - el), hinge) * frame(-v2, Vec3::X).inverse();
        let lu = ws[ju.p0].r.inverse() * ru; let ll = ru.inverse() * rl; let le = rl.inverse() * rot; for (i, q) in [(l.up, lu), (l.lo, ll), (l.end, le)] { pose[i].r = pose[i].r.slerp(q, w).normalize(); }
    }
    /// Campiona la clip applicando fisica secondaria, equilibrio e IK.
    pub fn bake(&self) -> Baked {
        let rig = self.rig(); let p = &self.props; let len = self.len(); let looped = self.looped(); let fps = 120.0f32; let n = (len * fps).round().max(1.0) as usize; let dt = len / n as f32; let nj = rig.joints.len();
        let (ov, fr, dm, bal, br, bhz, lf, inr, sd) = (p.f("overlap", 0.), p.f("spring", 0.), p.f("damping", 0.), p.f("balance", 0.), p.f("breath", 0.), p.f("breath_hz", 0.), p.f("life", 0.), p.f("inertia", 0.), p.i("seed", 0.) as u32);
        let lag = ov * 0.55 * dm / (std::f32::consts::PI * fr.max(0.2)); let wr = |t: f32| if looped { t.rem_euclid(len) } else { t.clamp(0.0, len) };
        // peso della molla: più lontano dal bacino, più ritardo
        let depth: Vec<(f32, f32)> = rig.joints.iter().map(|j| { let nm = rig.parts[j.p1].name.as_str(); match nm { "UpperTorso" => (0.35, 1.7), "Head" => (0.75, 1.15), _ if nm.ends_with("UpperArm") || nm.ends_with(" Arm") => (0.7, 1.35), _ if nm.ends_with("LowerArm") => (0.9, 1.1), _ if nm.ends_with("Hand") => (1.0, 0.9), _ => (0.0, 1.0) } }).collect();
        let limbs: Vec<(&str, Limb)> = ["LeftFoot", "RightFoot", "LeftHand", "RightHand"].iter().filter_map(|e| Some((*e, limb(rig, e)?))).collect();
        let vol: Vec<f32> = rig.parts.iter().enumerate().map(|(i, q)| if i == 0 { 0.0 } else { q.size.x * q.size.y * q.size.z }).collect(); let vt: f32 = vol.iter().sum();
        let root = Cf::at(0.0, rig.root_y, 0.0); let hips = |t: f32| self.local(&rig.parts[rig.joints[0].p1].name, wr(t)).p;
        let mut st: Vec<(Quat, Vec3)> = vec![(Quat::IDENTITY, Vec3::ZERO); nj + 1]; let mut lean = (Vec3::ZERO, Vec3::ZERO); let mut shift = Vec3::ZERO; let mut init = false;
        let ns = |t: f32, k: u32| -> f32 { let c = if looped { (0.7 * len).round().max(1.0) / len } else { 0.7 }; let mut s = 0.0; for h in 0..3u32 { let mut r = Rng::new(k * 31 + h, sd + 5); s += ((t * c * (h + 1) as f32 + r.f()) * TAU).sin() * [0.6, 0.3, 0.18][h as usize]; } s };
        let has_w = self.tracks.contains_key("Weapon"); let cycles = if looped && ov + inr + bal > 0.0 { 3 } else { 1 }; let pre = if looped { 0 } else { (0.25 / dt) as i32 };
        let mut out = Baked { fps: n as f32 / len, len, looped, frames: vec![], weapon: vec![] }; let total = n as i32 * cycles;
        for step in -pre..=total {
            let t = step as f32 * dt; let tt = wr(t + lag); let mut pose = self.raw(tt); let tm = wr(t);
            // vita: respiro e micro movimento, più forti quando il corpo è fermo
            let bz = if looped { (bhz * len).round().max(1.0) / len } else { bhz }; let b = (t * bz * TAU).sin() * br;
            for (i, j) in rig.joints.iter().enumerate() { let nm = rig.parts[j.p1].name.as_str(); let (a, sc) = match nm { "UpperTorso" | "Torso" => (vec3(-b * 0.8, 0.0, 0.0), 0.8), "Head" => (vec3(b * 0.55, 0.0, 0.0), 1.2), _ if nm.contains("UpperArm") || nm.contains(" Arm") => (vec3(0.0, 0.0, if nm.starts_with("Right") { b } else { -b } * 0.7), 1.0), _ if nm.ends_with("LowerArm") => (vec3(b * 0.6, 0.0, 0.0), 0.8), _ if nm.ends_with("Hand") => (Vec3::ZERO, 1.2), _ => continue }; let k = i as u32 * 3; pose[i].r = pose[i].r * euler(a + vec3(ns(t, k), ns(t, k + 1), ns(t, k + 2)) * lf * sc); }
            // inerzia: il busto resta indietro rispetto alle accelerazioni del bacino
            if inr > 0.0 && nj > 1 { let h = 0.02; let acc = (hips(tt + h) - hips(tt) * 2.0 + hips(tt - h)) / (h * h); let tg = vec3(acc.z, 0.0, -acc.x) * 0.0042 * inr; let (k, c) = (170.0, 17.0); if !init { lean.0 = tg; } lean.1 += ((tg - lean.0) * k - lean.1 * c) * dt; lean.0 += lean.1 * dt; let l = lean.0.clamp_length_max(0.5); pose[1].r = exp(l) * pose[1].r; if let Some(hd) = rig.joint_of("Head") { pose[hd].r = exp(-l * 0.6) * pose[hd].r; } }
            // molle in spazio mondo: ogni parte insegue la sua posa e la supera
            let ws = rig.fk(root, &pose);
            if ov > 0.0 { let mut fin: Vec<Quat> = ws.iter().map(|w| w.r).collect(); for (i, j) in rig.joints.iter().enumerate() { let (dw, df) = depth[i]; let par = fin[j.p0]; let tq = ws[j.p1].r; if dw <= 0.0 { fin[j.p1] = par * pose[i].r; continue; }
                if !init { st[i] = (tq, Vec3::ZERO); } let om = TAU * fr * df; let e = rotvec(tq * st[i].0.inverse()); let a = e * om * om - st[i].1 * 2.0 * dm * om; st[i].1 += a * dt; st[i].0 = (exp(st[i].1 * dt) * st[i].0).normalize(); let dev = rotvec(st[i].0 * tq.inverse()); let mx = 1.15; if dev.length() > mx { st[i].0 = (exp(dev.clamp_length_max(mx)) * tq).normalize(); let n = dev.normalize(); let out = st[i].1.dot(n); if out > 0.0 { st[i].1 -= n * out; } } let q = tq.slerp(st[i].0, (ov * dw).min(1.0)); pose[i].r = (par.inverse() * q).normalize(); fin[j.p1] = q; } }
            // equilibrio: il bacino si porta sopra l'appoggio; se una gamba non arriva, il bacino scende
            if limbs.len() == 4 { let feet: Vec<(Vec3, f32)> = ["LeftFoot", "RightFoot"].iter().filter_map(|f| self.ik_at(f, tm).map(|k| (k.0, if k.0.y < 0.25 { k.2 } else { 0.0 }))).collect(); let fw: f32 = feet.iter().map(|f| f.1).sum();
                if bal > 0.0 && fw > 0.01 { let ws = rig.fk(root, &pose); let com = ws.iter().zip(&vol).map(|(w, v)| w.p * *v).sum::<Vec3>() / vt; let sup = feet.iter().map(|f| f.0 * f.1).sum::<Vec3>() / fw; let g = (vec3(sup.x - com.x, 0.0, sup.z - com.z) * bal * 0.75).clamp_length_max(1.2); if !init { shift = g; } shift += (g - shift) * (1.0 - (-dt * 9.0).exp()); } else { shift *= (-dt * 6.0).exp(); } pose[0].p += shift;
                for _ in 0..3 { for (e, l) in limbs.iter().filter(|l| !l.1.arm) { if let Some((tg, q, w, _)) = self.ik_at(e, tm) { if w < 0.5 { continue; } let ws = rig.fk(root, &pose); let ju = &rig.joints[l.up]; let hp = ws[ju.p0].pt(ju.c0.p); let an = tg + q * (rig.joints[l.end].c1.p - l.tip); let mx = (rig.joints[l.lo].c0.p - ju.c1.p).length() + (rig.joints[l.end].c0.p - rig.joints[l.lo].c1.p).length(); let d = an - hp; let ex = d.length() - mx * 0.997; if ex > 0.0 { pose[0].p += d.normalize_or_zero() * ex * w * vec3(0.55, 1.0, 0.55); } } } }
            }
            if p.b("foot_lock", 0.0) || !self.ik.is_empty() { for (e, l) in &limbs { if let Some((tg, q, w, pl)) = self.ik_at(e, tm) { self.solve_limb(rig, &mut pose, l, tg, q, w, pl); } } }
            init = true; if step >= total - n as i32 { out.frames.push(pose); out.weapon.push(if has_w { self.local("Weapon", tm) } else { Cf::ID }); }
        }
        if looped { let f0 = out.frames[0].clone(); let k = out.frames.len() - 1; out.frames[k] = f0; }
        out
    }
    /// Controllo qualità: scatti, piedi sotto il pavimento, pose congelate, arti staccati.
    pub fn lint(&self) -> Vec<String> {
        let b = self.bake(); let rig = self.rig(); let mut o = vec![]; let root = Cf::at(0.0, rig.root_y, 0.0); let fl = self.props.f("floor", 0.0);
        let mut worst: BTreeMap<String, (f32, f32)> = BTreeMap::new(); let mut pen = (0.0f32, 0.0f32, String::new());
        for (i, f) in b.frames.iter().enumerate() { let t = i as f32 / b.fps; if i > 1 { for (k, j) in rig.joints.iter().enumerate() { let (a, c, d) = (&b.frames[i - 2][k], &b.frames[i - 1][k], &f[k]); let (v0, v1) = (rotvec(c.r * a.r.inverse()) * b.fps, rotvec(d.r * c.r.inverse()) * b.fps); let ac = (v1 - v0).length().to_degrees() * b.fps / 1000.0; let e = worst.entry(rig.parts[j.p1].name.clone()).or_default(); if ac > e.0 { *e = (ac, t); } } }
            for (w, q) in rig.fk(root, f).iter().zip(&rig.parts) { if q.name == "HumanoidRootPart" { continue; } for k in [-0.5f32, 0.5] { let y = w.pt(vec3(0.0, q.size.y * k, 0.0)).y; if fl - y > pen.0 { pen = (fl - y, t, q.name.clone()); } } } }
        for (n, (a, t)) in worst { if a > 900.0 { o.push(format!("SCATTO: {n} cambia velocità di colpo a {t:.2}s ({a:.0}k gradi/s2)")); } }
        if pen.0 > 0.12 { o.push(format!("PAVIMENTO: {} scende di {:.2} stud sotto il suolo a {:.2}s", pen.2, pen.0, pen.1)); }
        if !self.looped() && !self.markers.iter().any(|m| m.name == "Hit" || m.name == "Impact" || m.name == "Release") { o.push("MARKER: nessun marker Hit, Impact o Release: gli effetti non sanno quando partire".into()); }
        for (j, k) in &self.tracks { for w in k.windows(2) { let d = euler(w[0].r).angle_between(euler(w[1].r)).to_degrees(); if d > 165.0 { o.push(format!("GIRO AMBIGUO: {j} ruota di {d:.0} gradi tra {:.2}s e {:.2}s, aggiungi una chiave intermedia", w[0].t, w[1].t)); } if w[0].e == Ease::Linear && w[1].t - w[0].t > 0.12 && d > 20.0 { o.push(format!("LINEARE: {j} tra {:.2}s e {:.2}s si muove in modo robotico, usa auto o un easing", w[0].t, w[1].t)); } } }
        o
    }
    /// Chiavi ridotte per l'export: per giuntura, i frame necessari a restare entro la tolleranza usando l'interpolazione lineare di Roblox.
    pub fn export_keys(&self, b: &Baked) -> Vec<(String, String, Vec<(f32, Cf)>)> {
        let rig = self.rig(); let fps = self.props.f("bake_fps", 0.0).clamp(10.0, 60.0); let n = (b.len * fps).round().max(1.0) as usize; let tol = self.props.f("tolerance", 0.0); let mut out = vec![]; let fr: Vec<(f32, Vec<Cf>, Cf)> = (0..=n).map(|i| { let t = b.len * i as f32 / n as f32; let (p, w) = if i == n && b.looped { (b.frames[0].clone(), b.weapon[0]) } else { b.at(t) }; (t, p, w) }).collect();
        let marks: Vec<usize> = self.markers.iter().map(|m| (m.t / b.len * n as f32).round() as usize).collect(); let mut all: Vec<(String, String, Vec<Cf>)> = rig.joints.iter().enumerate().map(|(k, j)| (rig.parts[j.p0].name.clone(), rig.parts[j.p1].name.clone(), fr.iter().map(|f| rig.to_motor(k, f.1[k])).collect())).collect();
        if self.tracks.contains_key("Weapon") { all.push(("RightHand".into(), "Weapon".into(), fr.iter().map(|f| f.2).collect())); }
        for (p0, p1, v) in all { if v.iter().all(|c| c.p.length() < 1e-4 && rotvec(c.r).length() < 1e-4) { continue; } let mut keep = vec![0usize]; let mut a = 0; while a < n { let mut e = (a + 1).min(n); for c in a + 2..=n { let ok = (a + 1..c).all(|m| { let u = (m - a) as f32 / (c - a) as f32; let (va, vc) = (rotvec(v[a].r), rotvec(v[c].r)); let q = exp(va.lerp(vc, u)); let q2 = v[a].r.slerp(v[c].r, u); q.angle_between(v[m].r).max(q2.angle_between(v[m].r)).to_degrees() <= tol.max(0.02) && v[a].p.lerp(v[c].p, u).distance(v[m].p) < 0.012 }); if !ok || c - a > 24 || marks.contains(&(c - 1)) { break; } e = c; } keep.push(e); a = e; } out.push((p0, p1, keep.iter().map(|&i| (fr[i].0, v[i])).collect())); }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// L'interpolazione morbida non supera mai le chiavi: atterraggi e tenute restano fermi.
    #[test]
    fn interpolazione_senza_sfondamenti() { let mut c = Clip::new("x", "x"); for (t, y, z) in [(0.0, 0.0, 0.0), (0.2, 2.0, -1.0), (0.3, 0.0, -2.0), (0.6, 0.0, -3.0), (1.0, 0.0, -3.0)] { c.set_ik("LeftFoot", IkKey { t, p: vec3(0.0, y, z), r: Vec3::ZERO, w: 1.0, pole: Vec3::ZERO, e: Ease::Auto }); } for i in 0..=200 { let p = c.ik_at("LeftFoot", i as f32 / 200.0).unwrap().0; assert!(p.y >= -1e-4 && p.y <= 2.0001 && p.z >= -3.0001, "sfonda a {i}: {p:?}"); } }
    /// Le clip di esempio devono superare il controllo qualità che Fucina applica a quelle dell'utente.
    #[test]
    fn clip_di_esempio_pulite() { let bad: Vec<String> = crate::presets::clips().iter().flat_map(|c| c.lint().into_iter().map(|x| format!("{}: {x}", c.id)).collect::<Vec<_>>()).collect(); assert!(bad.is_empty(), "{bad:#?}"); }
}

/// Mesh e punta di un'arma: lama lungo +Y, impugnatura all'origine.
pub fn weapon(kind: &str) -> Option<(Vec<(MeshData, u8)>, f32)> {
    use crate::mesh::*; let b = |s: [f32; 3], y: f32| { let mut m = box_mesh(s.into()); for p in &mut m.pos { p.y += y; } m }; let bl = |l: f32, w: f32, th: f32, c: f32, tip: f32, y: f32| { let mut m = generate(&Props::new("g.blade").with("length", l).with("width", w).with("thick", th).with("curve", c).with("tip", tip), 0.0, &|_| None); for p in &mut m.pos { p.y += y; } m };
    // 0 = lama, 1 = guardia/dettagli, 2 = manico
    Some(match kind { "katana" => (vec![(bl(4.3, 0.3, 0.08, 0.32, 0.1, 0.62), 0), (b([0.12, 0.08, 0.62], 0.58), 1), (b([0.16, 1.3, 0.2], -0.08), 2)], 4.9), "sword" => (vec![(bl(3.7, 0.46, 0.12, 0.0, 0.16, 0.5), 0), (b([0.18, 0.16, 1.15], 0.44), 1), (b([0.18, 0.9, 0.2], -0.08), 2), (b([0.28, 0.28, 0.28], -0.6), 1)], 4.2),
        "greatsword" => (vec![(bl(6.4, 0.95, 0.2, 0.0, 0.14, 0.85), 0), (b([0.28, 0.26, 1.8], 0.78), 1), (b([0.24, 1.7, 0.26], -0.15), 2), (b([0.4, 0.4, 0.4], -1.1), 1)], 7.25), "dagger" => (vec![(bl(1.7, 0.3, 0.09, 0.12, 0.3, 0.32), 0), (b([0.12, 0.1, 0.55], 0.28), 1), (b([0.15, 0.7, 0.18], -0.08), 2)], 2.0),
        "spear" => (vec![(bl(1.7, 0.42, 0.12, 0.0, 0.5, 3.6), 0), (b([0.16, 7.6, 0.16], 0.0), 2), (b([0.3, 0.2, 0.3], 3.6), 1)], 5.3), "staff" => (vec![(b([0.18, 6.4, 0.18], 0.4), 2), ({ let mut m = generate(&Props::new("g.spike").with("radius", 0.34).with("height", 1.2).with("base", 0.2f32), 0.0, &|_| None); for p in &mut m.pos { p.y += 3.6; } m }, 0), (b([0.4, 0.18, 0.4], 3.55), 1)], 4.8),
        "axe" => (vec![(b([0.18, 4.4, 0.2], 1.1), 2), ({ let mut m = generate(&Props::new("g.crescent").with("radius", 1.5).with("width", 1.0).with("arc", 95.0).with("tail", 0.8).with("head", 0.8).with("peak", 0.5).with("dome", 0.0).with("segments", 14).with("rows", 2), 0.0, &|_| None); modify(&mut m, &Props::new("m.solid").with("thickness", 0.16), 0.0); for p in &mut m.pos { *p = vec3(p.y, 2.7 + p.x, p.z); } m }, 0)], 3.6),
        "scythe" => (vec![(b([0.16, 6.2, 0.18], 0.6), 2), ({ let mut m = generate(&Props::new("g.crescent").with("radius", 2.7).with("width", 0.75).with("arc", 105.0).with("tail", 0.6).with("head", 0.02).with("peak", 0.3).with("dome", 0.0).with("segments", 24).with("rows", 2), 0.0, &|_| None); modify(&mut m, &Props::new("m.solid").with("thickness", 0.12), 0.0); for p in &mut m.pos { *p = vec3(p.y, 1.5 - p.z, p.x - 2.0); } m }, 0)], 4.2),
        "hammer" => (vec![(b([0.24, 5.0, 0.26], 1.2), 2), (b([1.5, 1.4, 2.6], 3.9), 0), (b([1.7, 0.4, 2.8], 3.9), 1)], 4.6), _ => return None })
}
/// Impugnatura standard di Roblox: RightGripAttachment.
pub fn grip() -> Cf { Cf::new(vec3(0.0, -0.15, 0.0), Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)) }
