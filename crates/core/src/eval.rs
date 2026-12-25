//! Valutazione deterministica: dato un istante, cosa si vede. Ogni particella ha una soluzione chiusa,
//! quindi si può scorrere la timeline avanti e indietro e ottenere sempre lo stesso fotogramma.
use crate::mesh::{bez, euler, MeshData};
use crate::project::*;
use crate::rig::*;
use crate::schema::Props;
use crate::value::*;
use bytemuck::{Pod, Zeroable};
use glam::*;
use std::collections::HashMap;
use std::f32::consts::{LN_2, TAU};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug)]
pub struct Cam { pub pos: Vec3, pub fwd: Vec3, pub up: Vec3 }
#[repr(C)] #[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PInst { pub pos: [f32; 3], pub rot: f32, pub size: [f32; 2], pub mode: f32, pub zoff: f32, pub vel: [f32; 3], pub le: f32, pub col: [f32; 4], pub fr: [f32; 4], pub det: [f32; 4], pub det2: [f32; 4], pub wrp: [f32; 4], pub wrp2: [f32; 4] }
#[repr(C)] #[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct RVert { pub pos: [f32; 3], pub uv: [f32; 2], pub col: [f32; 4] }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surf { Decal, Neon, ForceField, Lit, Glass, Energy }
pub enum Geo { Particles(Vec<PInst>), Ribbon(Vec<RVert>), Mesh { mesh: Arc<MeshData>, key: u64, model: Mat4, uv: [f32; 4], surf: Surf, two: bool } }
/// Un oggetto trasparente da disegnare. `tex` è l'id di un grafo o una texture interna che inizia con '#'.
pub struct Draw { pub geo: Geo, pub tex: String, pub detail: String, pub warp: String, pub col: [f32; 4], pub le: f32, pub center: Vec3, pub zoff: f32, pub layer: u32 }
pub struct Solid { pub mesh: Arc<MeshData>, pub key: u64, pub model: Mat4, pub col: Vec3, pub emis: f32, pub gloss: f32, pub layer: u32, pub rig: bool }
#[derive(Clone, Copy, Debug)]
pub struct LightI { pub pos: Vec3, pub dir: Vec3, pub col: Vec3, pub range: f32, pub cos: f32, pub kind: u32 }
#[derive(Clone, Debug)]
pub struct Post { pub bright: f32, pub contrast: f32, pub sat: f32, pub tint: Vec3, pub blur: f32, pub bloom: f32, pub impact: u32, pub impact_mix: f32, pub flash: [f32; 4], pub vignette: f32, pub overlay: String, pub overlay_col: [f32; 4], pub overlay_t: f32 }
impl Default for Post { fn default() -> Self { Post { bright: 0.0, contrast: 0.0, sat: 0.0, tint: Vec3::ONE, blur: 0.0, bloom: 0.0, impact: 0, impact_mix: 0.0, flash: [0.0; 4], vignette: 0.0, overlay: String::new(), overlay_col: [1.0; 4], overlay_t: 0.0 } } }
#[derive(Clone, Copy, Debug, Default)]
pub struct CamFx { pub offset: Vec3, pub rot: Vec3, pub fov: f32, pub push: f32 }
#[derive(Default)]
pub struct Frame { pub draws: Vec<Draw>, pub solids: Vec<Solid>, pub lights: Vec<LightI>, pub post: Post, pub cam: CamFx, pub highlight: Option<([f32; 4], [f32; 4], bool)>, pub parts: Vec<(String, Cf)>, pub particles: usize, pub tris: usize }

#[derive(Default)]
pub struct Cache { clips: Mutex<HashMap<String, (Clip, Arc<Baked>, usize)>>, meshes: Mutex<HashMap<(String, u32), (MeshAsset, Arc<MeshData>, u64)>>, prim: Mutex<HashMap<String, (Arc<MeshData>, u64)>>, fasi: Mutex<HashMap<(String, i32), (MeshAsset, Arc<Vec<f32>>)>> }
impl Cache {
    /// Chiave unica in tutto il programma: più depositi (progetto, anteprime della libreria) disegnano con la stessa scheda grafica.
    fn key(&self) -> u64 { static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
    pub fn clip(&self, c: &Clip) -> Arc<Baked> { let mut m = self.clips.lock().unwrap(); let rp = c.rig() as *const Rig as usize; if let Some(e) = m.get(&c.id) { if e.2 == rp && e.0 == *c { return e.1.clone(); } } let b = Arc::new(c.bake()); m.insert(c.id.clone(), (c.clone(), b.clone(), rp)); b }
    pub fn mesh(&self, p: &Project, id: &str, morph: f32) -> Option<(Arc<MeshData>, u64)> {
        let a = p.mesh(id)?; let q = if a.animated() { (morph * 120.0).round() as u32 } else { 0 }; let k = (id.to_string(), q); { let m = self.meshes.lock().unwrap(); if let Some(e) = m.get(&k) { if e.0 == *a { return Some((e.1.clone(), e.2)); } } }
        let d = Arc::new(a.build(q as f32 / 120.0, p)); let key = self.key(); let mut m = self.meshes.lock().unwrap(); if m.len() > 400 { m.clear(); } m.insert(k, (a.clone(), d.clone(), key)); Some((d, key))
    }
    /// Le fasi esportate per una mesh che si trasforma: vedi MeshAsset::fasi.
    pub fn fasi(&self, p: &Project, id: &str, n: i32) -> Option<Arc<Vec<f32>>> { let a = p.mesh(id)?; let k = (id.to_string(), n); let mut m = self.fasi.lock().unwrap(); if let Some(e) = m.get(&k) { if e.0 == *a { return Some(e.1.clone()); } } let v = Arc::new(a.fasi(n.max(1) as usize)); if m.len() > 400 { m.clear(); } m.insert(k, (a.clone(), v.clone())); Some(v) }
    pub fn prim(&self, n: &str, f: impl FnOnce() -> MeshData) -> (Arc<MeshData>, u64) { if let Some(e) = self.prim.lock().unwrap().get(n) { return e.clone(); } let e = (Arc::new(f()), self.key()); self.prim.lock().unwrap().insert(n.into(), e.clone()); e }
}

/// Stato del personaggio a un istante.
pub struct RigState { pub world: Vec<Cf>, pub weapon: Cf, pub tip: f32 }
pub struct Ctx<'a> { pub proj: &'a Project, pub eff: &'a Effect, pub cache: &'a Cache, pub cam: Cam, pub dummy: bool }

impl<'a> Ctx<'a> {
    pub fn rig_layer(&self) -> Option<&'a Layer> { self.eff.rig_layer() }
    pub fn rig_at(&self, t: f32) -> Option<(&'static Rig, RigState)> {
        let l = match self.rig_layer() { Some(l) => l, None if self.dummy => { let rig = Rig::r15(); let c = idle_clip(); let b = self.cache.clip(c); let (p, _) = b.at(t); return Some((rig, RigState { world: rig.fk(Cf::at(0.0, rig.root_y, 0.0), &p), weapon: Cf::ID, tip: 0.0 })); } None => return None };
        let p = &l.props; let lt = t - l.start; let clip = self.proj.clip(p.s("clip")); let rig = clip.map_or(Rig::r15(), |c| c.rig()); let root = Cf::deg(p.v3("pos", lt), p.v3("rot", lt)) * Cf::at(0.0, rig.root_y, 0.0);
        let (pose, wp) = match clip { Some(c) => self.cache.clip(c).at(((lt).max(0.0)) * p.f("speed", 0.0) + p.f("time_offset", 0.0)), None => (vec![Cf::ID; rig.joints.len()], Cf::ID) };
        let world = rig.fk(root, &pose); let hand = rig.part("RightHand").or(rig.part("Right Arm")).unwrap_or(0); let g = if rig.name == "R6" { Cf::new(vec3(0.0, -1.0, 0.0), grip().r) } else { grip() }; let weapon = world[hand] * g * wp; let tip = weapon_tip(p.s("weapon")); Some((rig, RigState { world, weapon, tip }))
    }
    pub fn start(&self, l: &Layer) -> f32 { if l.sync.is_empty() { return l.start; } let Some(r) = self.rig_layer() else { return l.start }; let Some(c) = self.proj.clip(r.props.s("clip")) else { return l.start }; c.markers.iter().find(|m| m.name == l.sync).map_or(l.start, |m| l.start + r.start + (m.t - r.props.f("time_offset", 0.0)) / r.props.f("speed", 0.0).max(0.01)) }
    fn anchor(&self, a: &str, t: f32) -> Mat4 {
        if a == "world" || a.is_empty() { return Mat4::IDENTITY; } let Some((rig, s)) = self.rig_at(t) else { return Mat4::IDENTITY };
        match a { "root" => { let r = s.world[0]; (r * Cf::at(0.0, -rig.root_y, 0.0)).mat() } "Weapon" => s.weapon.mat(), "WeaponTip" => (s.weapon * Cf::at(0.0, s.tip, 0.0)).mat(), n => rig.part(n).map_or(Mat4::IDENTITY, |i| s.world[i].mat()) }
    }
    /// Spazio in cui vivono posizione e rotazione del livello: genitore o parte agganciata.
    pub fn base(&self, l: &Layer, t: f32) -> Mat4 { match l.parent.and_then(|i| self.eff.layer(i)) { Some(q) if q.id != l.id => self.world(q, t, 1), _ => self.anchor(l.props.s("attach"), t) } }
    /// Matrice mondo di un livello a un istante dell'effetto (t assoluto).
    pub fn world(&self, l: &Layer, t: f32, depth: u32) -> Mat4 {
        let p = &l.props; let lt = t - self.start(l); let base = match l.parent.and_then(|i| self.eff.layer(i)) { Some(q) if depth < 8 && q.id != l.id => self.world(q, t, depth + 1), _ => self.anchor(p.s("attach"), t) };
        let mut pos = p.v3("pos", lt); let mut rot = euler(p.v3("rot", lt)); let mut sc = 1.0;
        if p.kind == "null" { sc = p.f("grow", lt); let r = p.f("orbit_radius", lt); let a = (p.f("orbit_phase", lt) + p.f("orbit_speed", lt) * lt) * TAU; let sp = p.v3("spin", lt); let w = p.f("wobble", lt); let h = p.f("wobble_hz", lt); let mut o = vec3(a.sin() * r, p.f("orbit_rise", lt) * lt, -a.cos() * r); if w > 0.0 { o += vec3(sn(lt * h, 11), sn(lt * h, 23), sn(lt * h, 37)) * w; } pos += rot * o; rot = rot * euler(sp * lt); if r > 0.0 { rot = rot * Quat::from_rotation_y(-a); } }
        base * Mat4::from_scale_rotation_translation(Vec3::splat(sc), rot, pos)
    }
}
pub fn weapon_tip(k: &str) -> f32 { static C: std::sync::OnceLock<HashMap<&'static str, f32>> = std::sync::OnceLock::new(); *C.get_or_init(|| ["katana", "greatsword", "sword", "dagger", "spear", "staff", "axe", "scythe", "hammer"].iter().filter_map(|k| weapon(k).map(|w| (*k, w.1))).collect()).get(k).unwrap_or(&0.8) }
pub fn idle_clip() -> &'static Clip { static C: std::sync::OnceLock<Clip> = std::sync::OnceLock::new(); C.get_or_init(|| { let mut c = Clip::new("#idle", "Idle"); c.props.set("length", 3.0); c.props.set("loop", true); let v = |x, y, z| vec3(x, y, z); let a = Ease::Auto;
    c.set_pose("LowerTorso", 0.0, v(0.0, 14.0, 0.0), v(0.0, -0.1, 0.0), a); c.set_pose("UpperTorso", 0.0, v(-3.0, -6.0, 0.0), Vec3::ZERO, a); c.set_pose("Head", 0.0, v(-2.0, -8.0, 0.0), Vec3::ZERO, a); c.set_pose("RightUpperArm", 0.0, v(-6.0, 0.0, 9.0), Vec3::ZERO, a); c.set_pose("LeftUpperArm", 0.0, v(8.0, 0.0, -9.0), Vec3::ZERO, a); c.set_pose("RightLowerArm", 0.0, v(14.0, 0.0, 0.0), Vec3::ZERO, a); c.set_pose("LeftLowerArm", 0.0, v(18.0, 0.0, 0.0), Vec3::ZERO, a);
    for (f, x, z, y) in [("LeftFoot", -0.62, -0.28, 12.0), ("RightFoot", 0.66, 0.35, -18.0)] { c.set_ik(f, IkKey { t: 0.0, p: v(x, 0.0, z), r: v(0.0, y, 0.0), w: 1.0, pole: Vec3::ZERO, e: a }); } c }) }

/// Rumore liscio in -1..1
pub fn sn(x: f32, s: u32) -> f32 { let i = x.floor(); let f = x - i; let w = f * f * (3.0 - 2.0 * f); let h = |k: f32| Rng::new(k as i32 as u32, s).s(); h(i) * (1.0 - w) + h(i + 1.0) * w }
fn axis_basis(d: &str) -> Quat { match d { "Bottom" => Quat::from_rotation_x(std::f32::consts::PI), "Front" => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), "Back" => Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), "Left" => Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), "Right" => Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2), _ => Quat::IDENTITY } }

/// Istanti di nascita (tempo locale, indice) ancora vivi a `lt`.
fn births(p: &Props, lt: f32, dur: f32, life: f32) -> Vec<(f32, u32)> {
    let mut o = vec![]; let n = p.i("EmitCount", 0.0).max(0) as u32; let (rep, iv) = (p.i("burst_repeat", 0.0).max(1) as u32, p.f("burst_interval", 0.0).max(0.001));
    if n > 0 { for b in 0..rep { let tb = b as f32 * iv; if tb > lt || tb > dur + 1e-4 { break; } if lt - tb <= life { for k in 0..n { o.push((tb, b * n + k)); } } } }
    let rp = p.g("Rate"); let base = 1_000_000u32;
    if rp.animated() { let dt = 1.0 / 120.0; let mut acc = 0.0f32; let mut k = 0u32; let mut t = 0.0; while t < lt.min(dur) { acc += rp.f(t).clamp(0.0, 400.0) * dt; while acc >= 1.0 { acc -= 1.0; if lt - t <= life { o.push((t, base + k)); } k += 1; } t += dt; } }
    else { let r = rp.f(0.0).clamp(0.0, 400.0); if r > 0.01 { let k0 = (((lt - life) * r).floor().max(0.0)) as u32; let k1 = (lt.min(dur) * r).floor() as i64; for k in k0 as i64..=k1 { let t = k as f32 / r; if t <= lt && t < dur { o.push((t, base + k as u32)); } } } }
    o
}
fn integ(s: &NumSeq, u: f32, r: f32, life: f32) -> f32 { let n = 8; let mut a = 0.0; for i in 0..n { a += s.at_env(u * (i as f32 + 0.5) / n as f32, r); } a / n as f32 * u * life }

fn particles(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let st = c.start(l); let ts = p.f("TimeScale", 0.0).max(0.0); let lt = (t - st) * ts; if lt < 0.0 { return; }
    let life = p.v2("Lifetime", 0.0).clamp(Vec2::ZERO, Vec2::splat(20.0)); let b = births(p, lt, l.dur * ts, life.y.max(life.x)); if b.is_empty() { return; }
    let (speed, spread, rot, rs, drag, acc, inh, lock) = (p.v2("Speed", 0.0), p.v2("SpreadAngle", 0.0), p.v2("Rotation", 0.0), p.v2("RotSpeed", 0.0), p.f("Drag", 0.0), p.v3("Acceleration", 0.0), p.f("VelocityInheritance", 0.0), p.b("LockedToPart", 0.0));
    let (size, sq, tr, colr, er) = (p.n("Size", 0.0), p.n("Squash", 0.0), p.n("Transparency", 0.0), p.c("Color", 0.0), p.n("AlphaErosion", 0.0)); let (le, li, br, zo) = (p.f("LightEmission", 0.0), p.f("LightInfluence", 0.0), p.f("Brightness", 0.0), p.f("ZOffset", 0.0));
    let mode = match p.s("Orientation") { "FacingCameraWorldUp" => 1.0, "VelocityParallel" => 2.0, "VelocityPerpendicular" => 3.0, _ => 0.0 }; let bq = axis_basis(p.s("EmissionDirection")); let (shape, surf, io, part) = (p.s("Shape").to_string(), p.s("ShapeStyle") == "Surface", p.s("ShapeInOut").to_string(), p.f("ShapePartial", 0.0)); let ps = p.v3("size", 0.0);
    let tex = p.s("Texture").to_string(); let g = c.proj.graph(&tex); let nf = g.map_or(1, |g| g.frames()) as f32; let fm = p.s("FlipbookMode").to_string(); let (fps, fr, fb) = (p.v2("FlipbookFramerate", 0.0), p.b("FlipbookStartRandom", 0.0), p.b("FlipbookBlendFrames", 0.0));
    let (den, wen) = (p.b("DetailEnabled", 0.0), p.b("WarpEnabled", 0.0)); let ds: Vec<NumSeq> = ["DetailSize", "DetailScrollSpeedX", "DetailScrollSpeedY", "DetailWarpStrength", "WarpSize", "WarpScrollSpeedX", "WarpScrollSpeedY", "BaseWarpStrength"].iter().map(|n| p.n(n, 0.0)).collect(); let (dr, drs, wr, wrs) = (p.v2("DetailRotation", 0.0), p.v2("DetailRotSpeed", 0.0), p.v2("WarpRotation", 0.0), p.v2("WarpRotSpeed", 0.0));
    let seed = (p.i("seed", 0.0) as u32).wrapping_mul(7919).wrapping_add(l.id * 131); let k = drag * LN_2; let now = c.world(l, t, 0); let stat = !lock && { let a = c.world(l, st, 0); a.abs_diff_eq(now, 1e-5) && l.parent.is_none() && p.s("attach") == "world" && !p.g("pos").animated() && !p.g("rot").animated() }; let amb = c.proj.env.f("ambient", 0.0) + c.proj.env.f("sun", 0.0) * 0.6;
    let mut v = Vec::with_capacity(b.len()); let mut ctr = Vec3::ZERO;
    for (tb, id) in b {
        let mut r = Rng::new(seed, id); let lf = r.range(life.x, life.y); let age = lt - tb; if age >= lf || lf <= 0.0 { let _ = r.f(); continue; } let u = age / lf; let env = r.s();
        let q = r.range(speed.x, speed.y); let (sa, sb) = (r.s() * spread.x, r.s() * spread.y); let (r0, r1) = (r.range(rot.x, rot.y), r.range(rs.x, rs.y)); let h = [r.f(), r.f(), r.f(), r.f()];
        let o; let mut d = Vec3::Y; let hs = bq.inverse() * (ps * 0.5); let hs = hs.abs();
        match shape.as_str() {
            "Sphere" => { let z = 1.0 - h[0] * (1.0 - (part.max(0.0) * std::f32::consts::PI).cos()); let a = h[1] * TAU; let s = (1.0 - z * z).max(0.0).sqrt(); d = vec3(s * a.cos(), z, s * a.sin()); o = d * hs * if surf { 1.0 } else { h[2].cbrt() }; }
            "Cylinder" => { let a = h[0] * TAU; let y = h[1] * 2.0 - 1.0; let rr = 1.0 + (part - 1.0) * (y * 0.5 + 0.5); d = vec3(a.cos(), 0.0, a.sin()); o = vec3(a.cos() * rr * if surf { 1.0 } else { h[2].sqrt() }, y, a.sin() * rr * if surf { 1.0 } else { h[2].sqrt() }) * hs; }
            "Disc" => { let a = h[0] * TAU; let inn = part.clamp(0.0, 1.0); let rr = if surf { 1.0 } else { (inn * inn + (1.0 - inn * inn) * h[2]).sqrt() }; d = vec3(a.cos(), 0.0, a.sin()); o = d * rr * hs; }
            _ => { o = vec3(h[0] * 2.0 - 1.0, if surf { 1.0 } else { h[1] * 2.0 - 1.0 }, h[2] * 2.0 - 1.0) * hs; }
        }
        if io == "Inward" || (io == "InAndOut" && h[3] < 0.5) { d = -d; } let db = if d == Vec3::Y { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, d) }; let d = db * (Quat::from_rotation_x(sa.to_radians()) * Quat::from_rotation_z(sb.to_radians()) * Vec3::Y); let (o, d) = (bq * o, bq * d);
        let m = if lock || stat { now } else { c.world(l, st + tb / ts.max(1e-3), 0) }; let mut v0 = m.transform_vector3(d).normalize_or(Vec3::Y) * q * m.x_axis.truncate().length(); if inh > 0.0 && !lock { let h = 1.0 / 60.0; let tt = st + tb / ts.max(1e-3); v0 += (c.world(l, tt, 0).w_axis - c.world(l, tt - h, 0).w_axis).truncate() / h * inh; }
        let (dp, vel) = if k.abs() < 1e-3 { (v0 * age + acc * 0.5 * age * age, v0 + acc * age) } else { let e = (-k * age).exp(); let vt = acc / k; (vt * age + (v0 - vt) * (1.0 - e) / k, vt + (v0 - vt) * e) }; let pos = m.transform_point3(o) + dp;
        let s = size.at_env(u, env).max(0.0) * m.x_axis.truncate().length(); let sk = 2f32.powf(sq.at_env(u, env)); let a = (1.0 - tr.at_env(u, env)).clamp(0.0, 1.0); if a <= 0.002 || s <= 1e-4 { continue; }
        let col = to_lin(colr.at(u)) * br * (1.0 - li + li * amb); let st0 = if fr { (r.f() * nf).floor() } else { 0.0 }; let ff = r.range(fps.x, fps.y).min(30.0);
        let x = if nf <= 1.0 { 0.0 } else { match fm.as_str() { "Loop" => (st0 + age * ff) % nf, "PingPong" => { let m = (st0 + age * ff) % (2.0 * (nf - 1.0)); if m > nf - 1.0 { 2.0 * (nf - 1.0) - m } else { m } } "Random" => { let z = age * ff; let i = z.floor(); (Rng::new(id, seed + i as u32).f() * nf).floor() } _ => (st0 + u * nf).min(nf - 0.001) } }; let (fa, bl) = (x.floor(), if fb { x.fract() } else { 0.0 }); let fbn = if fm == "OneShot" { (fa + 1.0).min(nf - 1.0) } else { (fa + 1.0) % nf };
        let e2 = r.s(); let det = if den { [ds[0].at_env(u, e2), (r.range(dr.x, dr.y) + r.range(drs.x, drs.y) * age).to_radians(), integ(&ds[1], u, e2, lf), integ(&ds[2], u, e2, lf)] } else { [0.0; 4] }; let wrp = if wen { [ds[4].at_env(u, e2), (r.range(wr.x, wr.y) + r.range(wrs.x, wrs.y) * age).to_radians(), integ(&ds[5], u, e2, lf), integ(&ds[6], u, e2, lf)] } else { [0.0; 4] };
        ctr += pos; v.push(PInst { pos: pos.into(), rot: (r0 + r1 * age).to_radians(), size: [s / sk, s * sk], mode, zoff: zo, vel: if vel.length_squared() > 1e-10 { vel.into() } else { (m.transform_vector3(d)).into() }, le, col: [col.x, col.y, col.z, a], fr: [fa, fbn, bl, er.at_env(u, env)], det, det2: [ds[3].at_env(u, e2), den as u8 as f32, 0.0, 0.0], wrp, wrp2: [ds[7].at_env(u, e2), wen as u8 as f32, 0.0, 0.0] });
    }
    if v.is_empty() { return; } ctr /= v.len() as f32; let e = c.cam.fwd; v.sort_by(|a, b| Vec3::from(b.pos).dot(e).total_cmp(&Vec3::from(a.pos).dot(e))); f.particles += v.len(); f.draws.push(Draw { geo: Geo::Particles(v), tex, detail: p.s("DetailTexture").into(), warp: p.s("WarpTexture").into(), col: [1.0; 4], le, center: ctr, zoff: zo, layer: l.id });
}

fn strip(pts: &[(Vec3, Vec3, f32, [f32; 4])], out: &mut Vec<RVert>) { for w in pts.windows(2) { let (a, b) = (&w[0], &w[1]); let v = |p: &(Vec3, Vec3, f32, [f32; 4]), s: f32| RVert { pos: (p.0 + p.1 * s).into(), uv: [0.5 + s, p.2], col: p.3 }; out.extend([v(a, -0.5), v(a, 0.5), v(b, 0.5), v(a, -0.5), v(b, 0.5), v(b, -0.5)]); } }
fn poly_ribbon(p: &[Vec3], w: impl Fn(f32) -> f32, col: [f32; 4], cam: &Cam, out: &mut Vec<RVert>) { let n = p.len(); if n < 2 { return; } let v: Vec<_> = (0..n).map(|i| { let d = p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]; let s = d.cross(p[i] - cam.pos).normalize_or(Vec3::X); let u = i as f32 / (n - 1) as f32; (p[i], s * w(u), u, col) }).collect(); strip(&v, out); }

fn beam(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let lt = t - c.start(l); let m0 = c.world(l, t, 0); let sc = m0.x_axis.truncate().length(); let n = p.i("Segments", lt).clamp(1, 200) as usize; let (w0, w1, face) = (p.f("Width0", lt).max(0.0), p.f("Width1", lt).max(0.0), p.b("FaceCamera", lt)); let (cl, tr) = (p.c("Color", lt), p.n("Transparency", lt)); let fade = 1.0 - p.f("fade", lt).clamp(0.0, 1.0); if fade <= 0.002 { return; }
    let (tl, ts, md) = (p.f("TextureLength", lt).max(0.01), p.f("TextureSpeed", 0.0), p.s("TextureMode").to_string()); let br = p.f("Brightness", lt); let mut v = vec![]; let mut ctr = Vec3::ZERO; let cr = p.v3("copy_rot", lt);
    for k in 0..p.i("copies", 0.0).clamp(1, 32) { let m = m0 * Mat4::from_quat(euler(cr * k as f32)); let (a, b) = (m.transform_point3(p.v3("p0", lt)), m.transform_point3(p.v3("p1", lt))); let (q0, q1) = (euler(p.v3("dir0", lt)), euler(p.v3("dir1", lt))); let (x0, x1) = (m.transform_vector3(q0 * Vec3::X).normalize_or(Vec3::X), m.transform_vector3(q1 * Vec3::X).normalize_or(Vec3::X)); let (z0, z1) = (m.transform_vector3(q0 * Vec3::Z).normalize_or(Vec3::Z), m.transform_vector3(q1 * Vec3::Z).normalize_or(Vec3::Z)); let (h0, h1) = (a + x0 * p.f("CurveSize0", lt) * sc, b - x1 * p.f("CurveSize1", lt) * sc);
        let pt: Vec<Vec3> = (0..=n).map(|i| bez(a, h0, h1, b, i as f32 / n as f32)).collect(); let mut dist = 0.0; let mut r = vec![]; for i in 0..=n { let u = i as f32 / n as f32; if i > 0 { dist += pt[i].distance(pt[i - 1]); } let d = pt[(i + 1).min(n)] - pt[i.saturating_sub(1)]; let s = if face { d.cross(pt[i] - c.cam.pos).normalize_or(Vec3::X) } else { let z = z0.lerp(z1, u); (z - d * z.dot(d) / d.length_squared().max(1e-6)).normalize_or(z0) }; let co = to_lin(cl.at(u)) * br; let tv = if md == "Stretch" { u * tl } else { dist / tl } - ts * lt; r.push((pt[i], s * (w0 + (w1 - w0) * u) * sc, tv, [co.x, co.y, co.z, (1.0 - tr.at(u)).clamp(0.0, 1.0) * fade])); } strip(&r, &mut v); ctr += (a + b) * 0.5; }
    let le = p.f("LightEmission", lt); f.draws.push(Draw { geo: Geo::Ribbon(v), tex: p.s("Texture").into(), detail: String::new(), warp: String::new(), col: [1.0; 4], le, center: ctr / p.i("copies", 0.0).max(1) as f32, zoff: p.f("ZOffset", lt), layer: l.id });
}
/// Spezzata frattale di un fulmine, uguale nel runtime Luau.
pub fn bolt_path(a: Vec3, b: Vec3, n: usize, jit: f32, det: f32, seed: u32) -> Vec<Vec3> { let d = b - a; let (x, y) = d.normalize_or(Vec3::Y).any_orthonormal_pair(); (0..=n).map(|i| { let u = i as f32 / n as f32; let pin = (u * std::f32::consts::PI).sin().max(0.0).powf(0.6); let lo = 3.0; let o = vec2(sn(u * lo + seed as f32 * 1.7, seed), sn(u * lo + seed as f32 * 2.3, seed + 1)) * (1.0 - det) + vec2(Rng::new(i as u32, seed + 2).s(), Rng::new(i as u32, seed + 3).s()) * det; a + d * u + (x * o.x + y * o.y) * jit * pin }).collect() }
fn lightning(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let lt = t - c.start(l); let m = c.world(l, t, 0); let (a, b) = (m.transform_point3(p.v3("p0", lt)), m.transform_point3(p.v3("p1", lt))); let al = 1.0 - p.f("Transparency", lt).clamp(0.0, 1.0); if al < 0.003 { return; } let rf = p.f("refresh", 0.0); let ep = if rf > 0.0 { (lt * rf).floor() as u32 } else { 0 }; let sd = p.i("seed", 0.0) as u32 * 97 + ep * 13; let g = p.f("grow", lt).clamp(0.0, 1.0); let (n, j, dt, w, gw, br) = (p.i("segments", 0.0).clamp(2, 60) as usize, p.f("jitter", lt), p.f("detail", 0.0), p.f("width", lt), p.f("glow_width", lt), p.f("Brightness", lt)); let (cc, gc) = (to_lin(p.v3("core", lt)) * br * 1.5, to_lin(p.v3("Color", lt)) * br); let (mut co, mut gl) = (vec![], vec![]); let ns = p.i("strands", 0.0).max(1);
    for s in 0..ns { let sd = sd + s as u32 * 7; let path = bolt_path(a, b, n, j * if s == 0 { 1.0 } else { 1.5 }, dt, sd); let k = ((n as f32 * g).ceil() as usize + 1).min(n + 1); let sw = if s == 0 { 1.0 } else { 0.45 }; let fl = al * (0.75 + 0.25 * Rng::new(sd, 5).f()); poly_ribbon(&path[..k], |u| w * sw * (1.0 - 0.45 * u), [cc.x, cc.y, cc.z, fl], &c.cam, &mut co); poly_ribbon(&path[..k], |u| gw * sw * (1.0 - 0.3 * u), [gc.x, gc.y, gc.z, fl * 0.55], &c.cam, &mut gl);
        if s == 0 { let bl = p.f("branch_len", 0.0) * a.distance(b); for q in 0..p.i("branches", 0.0).max(0) as u32 { let mut r = Rng::new(sd + 300, q); let i = 1 + (r.f() * (n as f32 * 0.8)) as usize; if i >= k { continue; } let o = path[i]; let dir = ((b - a).normalize_or(Vec3::NEG_Y) * 0.7 + r.dir() * 0.75).normalize_or(Vec3::X); let e = o + dir * bl * r.range(0.4, 1.0); let bp = bolt_path(o, e, 6, j * 0.45, dt, sd + 500 + q); poly_ribbon(&bp, |u| w * 0.5 * (1.0 - u), [cc.x, cc.y, cc.z, fl * 0.85], &c.cam, &mut co); poly_ribbon(&bp, |u| gw * 0.45 * (1.0 - u * 0.8), [gc.x, gc.y, gc.z, fl * 0.4], &c.cam, &mut gl); } } }
    for (v, z) in [(gl, 0.0), (co, 0.3)] { f.draws.push(Draw { geo: Geo::Ribbon(v), tex: "#line".into(), detail: String::new(), warp: String::new(), col: [1.0; 4], le: 1.0, center: (a + b) * 0.5, zoff: z, layer: l.id }); }
}
fn trail(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let st = c.start(l); let lt = t - st; let life = p.f("Lifetime", 0.0).clamp(0.01, 20.0); if lt < 0.0 || lt > l.dur + life { return; } let (a0, a1) = (p.v3("a0", 0.0), p.v3("a1", 0.0)); let step = (life / 80.0).clamp(1.0 / 240.0, 1.0 / 60.0); let hi = t.min(st + l.dur); let lo = (t - life).max(st); let (ws, cl, tr, br, ml, face, tl, md) = (p.n("WidthScale", 0.0), p.c("Color", 0.0), p.n("Transparency", 0.0), p.f("Brightness", lt), p.f("MinLength", 0.0), p.b("FaceCamera", 0.0), p.f("TextureLength", 0.0).max(0.01), p.s("TextureMode").to_string());
    let mut pts: Vec<(f32, Vec3, Vec3)> = vec![]; let mut x = hi; loop { let m = c.world(l, x, 0); let q = (x, m.transform_point3(a0), m.transform_point3(a1)); if pts.last().map_or(true, |w: &(f32, Vec3, Vec3)| w.1.distance(q.1).max(w.2.distance(q.2)) >= ml) || x <= lo { pts.push(q); } if x <= lo { break; } x = (x - step).max(lo); } if pts.len() < 2 { return; }
    let mut r = vec![]; let mut dist = 0.0; for i in 0..pts.len() { let (tm, a, b) = pts[i]; let u = ((t - tm) / life).clamp(0.0, 1.0); let mid = (a + b) * 0.5; if i > 0 { dist += mid.distance((pts[i - 1].1 + pts[i - 1].2) * 0.5); } let mut w = (b - a) * ws.at(u); if face { let d = (pts[(i + 1).min(pts.len() - 1)].1 + pts[(i + 1).min(pts.len() - 1)].2) * 0.5 - (pts[i.saturating_sub(1)].1 + pts[i.saturating_sub(1)].2) * 0.5; w = d.cross(mid - c.cam.pos).normalize_or(Vec3::X) * w.length(); } let co = to_lin(cl.at(u)) * br; r.push((mid, w, if md == "Stretch" { u * tl } else { dist / tl }, [co.x, co.y, co.z, (1.0 - tr.at(u)).clamp(0.0, 1.0)])); }
    let mut v = vec![]; strip(&r, &mut v); let ctr = r[r.len() / 2].0; f.draws.push(Draw { geo: Geo::Ribbon(v), tex: p.s("Texture").into(), detail: String::new(), warp: String::new(), col: [1.0; 4], le: p.f("LightEmission", lt), center: ctr, zoff: 0.0, layer: l.id });
}
fn mesh_fx(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let lt0 = t - c.start(l); let n = p.i("copies", 0.0).clamp(1, 64); let (cp, cr, cs, cd, crn) = (p.v3("copy_pos", 0.0), p.v3("copy_rot", 0.0), p.f("copy_scale", 0.0), p.f("copy_delay", 0.0), p.f("copy_random", 0.0)); let surf = match p.s("surface") { "neon" => Surf::Neon, "forcefield" => Surf::ForceField, "glass" => Surf::Glass, "energia" => Surf::Energy, "plastic" | "pbr" => Surf::Lit, _ => Surf::Decal }; let tex = p.s("texture").to_string(); let g = c.proj.graph(&tex);
    for k in 0..n { let lt = lt0 - cd * k as f32; if lt < 0.0 || lt > l.dur { continue; } let mut r = Rng::new(l.id * 17 + 3, k as u32); let kf = k as f32; let m = c.world(l, t - cd * kf, 0); let jr = vec3(r.s(), r.s(), r.s()) * crn * if k == 0 && n == 1 { 0.0 } else { 1.0 }; let sc = p.v3("scale", lt) * p.f("grow", lt) * cs.powf(kf) * (1.0 + jr.x * 0.35); if sc.abs().min_element() < 1e-5 && sc.abs().max_element() < 1e-4 { continue; }
        let sz = sc.map(|v| if v.abs() < 1e-3 { 1e-3 } else { v }); let m = m * Mat4::from_translation(cp * kf) * Mat4::from_quat(euler(cr * kf + jr * vec3(18.0, 40.0, 18.0))) * Mat4::from_quat(euler(p.v3("spin", 0.0) * lt)) * Mat4::from_scale(sz); let mo = p.f("morph", lt); let mf = p.i("morph_frames", 0.0); let mo = match c.cache.fasi(c.proj, p.s("mesh"), mf) { Some(v) if mf > 1 => v[(1..v.len()).take_while(|k| mo >= (v[k - 1] + v[*k]) * 0.5).count()], _ => mo }; let Some((md, key)) = c.cache.mesh(c.proj, p.s("mesh"), mo) else { continue }; let a = 1.0 - p.f("Transparency", lt).clamp(0.0, 1.0); if a < 0.003 { continue; } let co = to_lin(p.v3("Color", lt)) * p.f("Brightness", lt);
        let mut uo = p.v2("uv_offset", lt) + p.v2("uv_scroll", 0.0) * lt; let mut us = p.v2("uv_scale", lt); if p.b("flipbook", 0.0) { if let Some(g) = g { let (gc, gr) = g.grid(); let nf = (gc * gr) as f32; let fps = p.f("flip_fps", 0.0); let i = if fps > 0.0 { let x = lt * fps; if g.out.b("loop", 0.0) { x % nf } else { x.min(nf - 1.0) } } else { (lt / l.dur.max(1e-3) * nf).min(nf - 1.0) }.floor() as u32; /* fuori dal bordo: sul confine del riquadro il filtro prenderebbe anche il fotogramma accanto */ let b = g.bordo().0.max(1) as f32 / g.size().max(1) as f32; let k = vec2(1.0 / gc as f32, 1.0 / gr as f32); us = k - 2.0 * b; uo = vec2((i % gc) as f32, (i / gc) as f32) * k + b; } } else if let Some(g) = g { let b = (3.0 / g.size().max(1) as f32).min(0.006); let (x, y) = uv_ferme(p, l.dur); if x { us.x -= 2.0 * b; uo.x += b; } if y { us.y -= 2.0 * b; uo.y += b; } }
        f.tris += md.tris(); let ctr = m.transform_point3((md.bounds().0 + md.bounds().1) * 0.5); f.draws.push(Draw { geo: Geo::Mesh { mesh: md, key, model: m, uv: [uo.x, uo.y, us.x, us.y], surf, two: p.b("DoubleSided", 0.0) }, tex: tex.clone(), detail: String::new(), warp: String::new(), col: [co.x, co.y, co.z, a], le: 0.0, center: ctr, zoff: p.f("ZOffset", lt), layer: l.id }); }
}
/// Assi (u, v) su cui la texture sta ferma e intera: lì resta un soffio dentro il bordo, altrimenti il filtro prende il lato opposto e sul bordo della mesh appare una riga sottile.
fn uv_ferme(p: &Props, dur: f32) -> (bool, bool) {
    let sc = p.v2("uv_scroll", 0.0); let mut f = (sc.x == 0.0, sc.y == 0.0); let n = if p.p.get("uv_offset").is_some_and(|q| q.animated()) || p.p.get("uv_scale").is_some_and(|q| q.animated()) { 8 } else { 0 };
    for i in 0..=n { let t = dur * i as f32 / n.max(1) as f32; let (o, s) = (p.v2("uv_offset", t), p.v2("uv_scale", t)); f = (f.0 && o.x == 0.0 && s.x == 1.0, f.1 && o.y == 0.0 && s.y == 1.0); } f
}
/// Traiettoria balistica con rimbalzi: (posizione, angolo percorso)
pub fn bounce(p0: Vec3, v0: Vec3, g: f32, e: f32, floor: f32, t: f32) -> (Vec3, f32) { let (mut p, mut v, mut t, mut ang, mut sp) = (p0, v0, t, 0.0, 1.0f32); for _ in 0..7 { let h = p.y - floor; let disc = v.y * v.y + 2.0 * g * h.max(0.0); let tc = if g > 0.01 { (v.y + disc.sqrt()) / g } else { 1e9 }; if t <= tc { return (p + v * t - Vec3::Y * 0.5 * g * t * t, ang + sp * t); } p = vec3(p.x + v.x * tc, floor, p.z + v.z * tc); let vy = (g * tc - v.y).abs() * e; v = vec3(v.x * 0.62, vy, v.z * 0.62); ang += sp * tc; sp *= 0.55; t -= tc; if vy < 2.5 { let s = (1.0 - (-t * 6.0).exp()) / 6.0; return (p + vec3(v.x, 0.0, v.z) * s, ang + sp * s); } } (p, ang) }
/// Posizione, angolo e direzione di un pezzo che non rimbalza. La stessa formula è in Player.luau.
#[allow(clippy::too_many_arguments)]
pub fn vola(moto: &str, o: Vec3, q: Vec3, d: Vec3, v: f32, g: f32, dr: f32, rad: f32, vita: f32, w: (f32, f32), t: f32) -> (Vec3, f32, Vec3) {
    let fr = |t: f32| if dr > 0.01 { (1.0 - (-dr * t).exp()) / dr } else { t }; let an = (1.0 - (-1.5 * t).exp()) / 1.5;
    match moto {
        "rise" => { let a = w.0 * TAU + t * 3.0 * (0.5 + w.1); let r = rad * (0.25 + 0.5 * w.0); (vec3(o.x + (q.x - o.x) * 0.6 + a.cos() * r, q.y + v * fr(t) + v * 0.12 * t, o.z + (q.z - o.z) * 0.6 + a.sin() * r), an, Vec3::Y) }
        "orbit" => { let r = rad * (0.75 + 0.35 * w.0); let a = w.1 * TAU + t * v / rad.max(0.1); let h = (w.0 - 0.5) * rad * 0.6 + (t * 2.0 + w.1 * TAU).sin() * rad * 0.06; (vec3(o.x + a.cos() * r, o.y + h, o.z + a.sin() * r), t, vec3(-a.sin(), 0.0, a.cos())) }
        "implode" => { let u = (t / vita).clamp(0.0, 1.0); let k = (1.0 - u * u) * v * vita * 0.5; let a = u * u * 2.2 * (w.0 + 0.4); let e = d * k; let e = vec3(e.x * a.cos() - e.z * a.sin(), e.y, e.x * a.sin() + e.z * a.cos()); (o + e, an, (-e).normalize_or(Vec3::Y)) }
        _ => { let e = (-dr * t).exp(); (q + d * v * fr(t) - Vec3::Y * 0.5 * g * t * t, an, (d * v * e - Vec3::Y * g * t).normalize_or(d)) }
    }
}
fn debris(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let lt = t - c.start(l); let m = c.world(l, c.start(l), 0); let (sp, sz, lf) = (p.v2("Speed", 0.0), p.v2("size", 0.0), p.v2("life", 0.0)); let sd = p.i("seed", 0.0) as u32 + l.id * 31; let mat = p.s("material"); let ener = mat == "Energy"; let em = if mat == "Neon" { p.f("Brightness", lt) } else { 0.0 }; let bx = c.cache.prim("box", || crate::mesh::box_mesh(Vec3::ONE)); let ms = c.cache.mesh(c.proj, p.s("mesh"), 0.0).unwrap_or(bx); let col = p.v3("Color", lt); let o = m.w_axis.truncate(); let moto = p.s("motion"); let (rad, gr) = (p.f("radius", 0.0), p.f("gravity", 0.0)); let en = to_lin(col) * p.f("Brightness", lt); let dr = p.f("Drag", 0.0);
    for i in 0..p.i("count", 0.0).max(0) as u32 {
        let mut r = Rng::new(sd, i); let life = r.range(lf.x, lf.y); if lt > life { continue; } let a = r.f() * TAU; let th = (r.f().sqrt() * p.f("spread", 0.0)).to_radians(); let d = m.transform_vector3(vec3(th.sin() * a.cos(), th.cos(), th.sin() * a.sin())).normalize_or(Vec3::Y); let s = r.range(sz.x, sz.y); let q = o + m.transform_vector3(vec3(a.cos(), 0.0, a.sin())).normalize_or(Vec3::X) * rad * r.f().sqrt(); let fl = (s * 0.35).min(q.y.max(0.05)); let v = r.range(sp.x, sp.y); let ax = r.dir(); let pr = vec3(1.0, 0.6 + 0.5 * r.f(), 0.7 + 0.5 * r.f()); let sh = 0.8 + 0.4 * r.f(); let ph = r.f() * 6.0; let w = (r.f(), r.f()); let u = lt / life;
        let (pos, an, dir, k) = if moto == "bounce" { let (pos, an) = bounce(q, d * v, gr, p.f("bounce", 0.0), fl, lt); (pos, an, d, (1.0 - ((u - 0.8) / 0.2).clamp(0.0, 1.0)) * (lt * 30.0).min(1.0)) } else { let (pos, an, di) = vola(moto, o, q, d, v, gr, dr, rad, life, w, lt); (pos, an, di, if moto == "implode" || moto == "orbit" { (u * 5.0).min(1.0) * (1.0 - ((u - 0.85) / 0.15).clamp(0.0, 1.0)) } else { (1.0 - u.powf(1.7)) * (lt * 40.0).min(1.0) }) };
        let rot = if p.b("align", 0.0) { Quat::from_rotation_arc(Vec3::Y, dir) * Quat::from_rotation_y(ph) } else { Quat::from_axis_angle(ax, an * p.f("spin", 0.0).to_radians() + ph) }; let pr = if ener { Vec3::ONE } else { pr }; let model = Mat4::from_scale_rotation_translation(pr * s * k.max(0.01), rot, pos);
        if ener { f.tris += ms.0.tris(); f.draws.push(Draw { geo: Geo::Mesh { mesh: ms.0.clone(), key: ms.1, model, uv: [0.0, 0.0, 1.0, 1.0], surf: Surf::Energy, two: false }, tex: p.s("texture").into(), detail: String::new(), warp: String::new(), col: [en.x * sh, en.y * sh, en.z * sh, 1.0], le: 0.0, center: pos, zoff: 0.0, layer: l.id }); } else { f.tris += ms.0.tris(); f.solids.push(Solid { mesh: ms.0.clone(), key: ms.1, model, col: col * sh, emis: em, gloss: if mat == "Metal" || mat == "Ice" || mat == "Glass" { 0.8 } else { 0.1 }, layer: l.id, rig: false }); }
    }
}
fn crater(c: &Ctx, l: &Layer, t: f32, f: &mut Frame) {
    let p = &l.props; let lt = t - c.start(l); let m = c.world(l, c.start(l), 0); let bx = c.cache.prim("box", || crate::mesh::box_mesh(Vec3::ONE)); let (n, rg, rn, bl) = (p.i("count", 0.0).max(1), p.i("rings", 0.0).max(1), p.f("random", 0.0), p.v3("block", 0.0)); let sd = p.i("seed", 0.0) as u32 + l.id * 7; let (ri, sk, stg, arc) = (p.f("rise", 0.0), p.f("sink", 0.0), p.f("stagger", 0.0), p.f("arc", 0.0)); let col = p.v3("Color", 0.0);
    for r in 0..rg { for i in 0..n { let mut q = Rng::new(sd + r as u32 * 101, i as u32); let u = (i as f32 + if r % 2 == 1 { 0.5 } else { 0.0 }) / n as f32; let d = stg * u + r as f32 * 0.03; let x = ((lt - d) / ri).clamp(0.0, 1.0); if x <= 0.0 { continue; } let up = Ease::F(Fam::Back, Dir::Out).at(x); let dn = ((lt - (l.dur - sk)) / sk).clamp(0.0, 1.0); let h = up * (1.0 - dn * dn); let an = ((u - 0.5) * arc + 180.0 * (arc >= 359.9) as u8 as f32 + q.s() * rn * 8.0).to_radians(); let rad = p.f("radius", 0.0) * (1.0 + r as f32 * 0.32) * (1.0 + q.s() * rn * 0.08); let s = bl * (1.0 + vec3(q.s(), q.s(), q.s()) * rn * 0.5) * (1.0 - r as f32 * 0.18); let o = vec3(an.sin() * rad, (h - 0.62) * s.y * 0.9, -an.cos() * rad); let rot = Quat::from_rotation_y(-an) * Quat::from_rotation_x((p.f("tilt", 0.0) * (1.0 + q.s() * rn * 0.5)).to_radians() * h) * Quat::from_rotation_z(q.s() * rn * 0.35) * Quat::from_rotation_y(q.s() * rn * 0.5); f.solids.push(Solid { mesh: bx.0.clone(), key: bx.1, model: m * Mat4::from_scale_rotation_translation(s, rot, o), col: col * (0.82 + 0.36 * q.f()), emis: 0.0, gloss: 0.0, layer: l.id, rig: false }); } }
}
fn rig_solids(c: &Ctx, rig: &Rig, s: &RigState, l: Option<&Layer>, f: &mut Frame) {
    let bx = c.cache.prim("rbox", rounded_box); let id = l.map_or(0, |l| l.id); for (w, p) in s.world.iter().zip(&rig.parts) { if p.name == "HumanoidRootPart" { continue; } f.solids.push(Solid { mesh: bx.0.clone(), key: bx.1, model: w.mat() * Mat4::from_scale(p.size * if p.name.contains("Lower") { vec3(0.955, 1.0, 0.955) } else { Vec3::ONE }), col: p.color, emis: 0.0, gloss: 0.15, layer: id, rig: true }); f.parts.push((p.name.clone(), *w)); }
    if let Some(h) = rig.part("Head") { let m = s.world[h]; for x in [-0.24f32, 0.24] { f.solids.push(Solid { mesh: bx.0.clone(), key: bx.1, model: m.mat() * Mat4::from_scale_rotation_translation(vec3(0.15, 0.3, 0.06), Quat::IDENTITY, vec3(x, 0.06, -0.59)), col: hex(0x10131c), emis: 0.0, gloss: 0.4, layer: id, rig: true }); } let _ = h; }
    if let Some(l) = l { let k = l.props.s("weapon").to_string(); let wc = l.props.v3("weapon_color", 0.0); for i in 0..3 { let nm = format!("w:{k}:{i}"); if let Some(w) = weapon_part(c.cache, &k, i, &nm) { let (cl, gl) = match w.2 { 0 => (wc, 0.95), 1 => (hex(0xb58a3c), 0.7), _ => (hex(0x2a2230), 0.15) }; f.solids.push(Solid { mesh: w.0, key: w.1, model: s.weapon.mat(), col: cl, emis: 0.0, gloss: gl, layer: l.id, rig: true }); } } }
}
fn weapon_part(c: &Cache, k: &str, i: usize, nm: &str) -> Option<(Arc<MeshData>, u64, u8)> { static M: std::sync::OnceLock<Mutex<HashMap<String, Vec<(MeshData, u8)>>>> = std::sync::OnceLock::new(); let mut m = M.get_or_init(Default::default).lock().unwrap(); let v = m.entry(k.into()).or_insert_with(|| weapon(k).map(|w| w.0).unwrap_or_default()); let (d, r) = v.get(i)?; let e = c.prim(nm, || d.clone()); Some((e.0, e.1, *r)) }
/// Cubo con spigoli smussati, più vicino all'aspetto di un avatar.
fn rounded_box() -> MeshData { let mut m = MeshData::default(); let n = 6; let r = 0.07; for (nx, u, v) in [(Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)] { let b = m.pos.len() as u32; let s = [0.0, r * 0.4, r, 0.5, 1.0 - r, 1.0 - r * 0.4, 1.0]; for j in 0..=n { for i in 0..=n { let p = nx * 0.5 + u * (s[i] - 0.5) + v * (s[j] - 0.5); let c = p.clamp(Vec3::splat(-0.5 + r), Vec3::splat(0.5 - r)); let d = (p - c).normalize_or(nx); m.v(c + d * r, d, vec2(s[i], 1.0 - s[j])); } } let w = n as u32 + 1; for j in 0..n as u32 { for i in 0..n as u32 { let a = b + j * w + i; m.idx.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]); } } } m }

/// Costruisce il fotogramma all'istante t (secondi) di un effetto.
pub fn eval(c: &Ctx, t: f32) -> Frame {
    let mut f = Frame::default(); let rs = c.rig_at(t); let rl = c.rig_layer(); if let Some((rig, s)) = &rs { if rl.map_or(true, |l| l.props.f("Transparency", t - l.start) < 0.5) { rig_solids(c, rig, s, rl, &mut f); } }
    for l in c.eff.layers.iter().filter(|l| l.on) {
        let p = &l.props; let st = c.start(l); let lt = t - st; let live = lt >= 0.0 && lt <= l.dur;
        match p.kind.as_str() {
            "emitter" => particles(c, l, t, &mut f), "trail" => trail(c, l, t, &mut f), "mesh" => if lt >= 0.0 { mesh_fx(c, l, t, &mut f) }, "beam" if live => beam(c, l, t, &mut f), "lightning" if live => lightning(c, l, t, &mut f), "debris" if lt >= 0.0 => debris(c, l, t, &mut f), "crater" if live => crater(c, l, t, &mut f),
            "light" if live => { let m = c.world(l, t, 0); let fl = p.f("flicker", lt); let k = 1.0 - fl * (0.5 + 0.5 * sn(lt * p.f("flicker_hz", 0.0), l.id)); f.lights.push(LightI { pos: m.w_axis.truncate(), dir: m.transform_vector3(Vec3::NEG_Z).normalize_or(Vec3::NEG_Z), col: to_lin(p.v3("Color", lt)) * p.f("Brightness", lt) * k, range: p.f("Range", lt).min(60.0), cos: (p.f("Angle", lt).to_radians() * 0.5).cos(), kind: match p.s("type") { "Spot" => 1, "Surface" => 2, _ => 0 } }); }
            "camera" if live => { let d = (-p.f("decay", lt) * lt).exp(); let fq = p.f("frequency", 0.0) * lt; let s = p.i("seed", 0.0) as u32 * 5; let a = p.f("shake", lt) * d; let r = p.f("shake_rot", lt) * d; f.cam.offset += vec3(sn(fq, s), sn(fq, s + 1), sn(fq, s + 2)) * a + p.v3("offset", lt); f.cam.rot += vec3(sn(fq, s + 3), sn(fq, s + 4), sn(fq, s + 5) * 1.3) * r; f.cam.fov += p.f("fov", lt); f.cam.push += p.f("push", lt); }
            "screen" if live => { let o = &mut f.post; o.bright += p.f("Brightness", lt); o.contrast += p.f("Contrast", lt); o.sat += p.f("Saturation", lt); o.tint *= p.v3("TintColor", lt); o.blur = o.blur.max(p.f("Blur", lt)); o.bloom += p.f("BloomAdd", lt); let im = match p.s("impact") { "white_on_black" => 1, "black_on_white" => 2, "invert" => 3, _ => 0 }; if im > 0 { o.impact = im; o.impact_mix = p.f("impact_mix", lt); } let fl = p.f("flash", lt); if fl > o.flash[3] { let k = to_lin(p.v3("flash_color", lt)); o.flash = [k.x, k.y, k.z, fl]; } o.vignette = o.vignette.max(p.f("vignette", lt)); if !p.s("overlay").is_empty() { let k = to_lin(p.v3("overlay_color", lt)); o.overlay = p.s("overlay").into(); o.overlay_col = [k.x, k.y, k.z, p.f("overlay_alpha", lt)]; o.overlay_t = lt; } }
            "highlight" if live => { let (a, b) = (to_lin(p.v3("FillColor", lt)), to_lin(p.v3("OutlineColor", lt))); f.highlight = Some(([a.x, a.y, a.z, 1.0 - p.f("FillTransparency", lt)], [b.x, b.y, b.z, 1.0 - p.f("OutlineTransparency", lt)], p.s("DepthMode") == "AlwaysOnTop")); }
            "afterimage" if lt >= 0.0 && rs.is_some() => { let (iv, lf) = (p.f("interval", 0.0).max(0.01), p.f("life", 0.0).max(0.01)); let k1 = (lt.min(l.dur) / iv).floor() as i32; let k0 = (((lt - lf) / iv).ceil() as i32).max(0); let bx = c.cache.prim("rbox", rounded_box); for k in k0..=k1 { let tk = k as f32 * iv; let u = ((lt - tk) / lf).clamp(0.0, 1.0); let a = (1.0 - p.f("Transparency", 0.0)) * (1.0 - u) * (1.0 - u * 0.5); if a < 0.01 { continue; } if let Some((rig, s)) = c.rig_at(st + tk) { let col = to_lin(p.v3("Color", 0.0).lerp(p.v3("ColorEnd", 0.0), u)) * p.f("Brightness", 0.0); for (w, q) in s.world.iter().zip(&rig.parts) { if q.name == "HumanoidRootPart" { continue; } f.draws.push(Draw { geo: Geo::Mesh { mesh: bx.0.clone(), key: bx.1, model: w.mat() * Mat4::from_scale(q.size * (1.0 + p.f("expand", 0.0) * u)), uv: [0.0, 0.0, 1.0, 1.0], surf: Surf::Neon, two: false }, tex: String::new(), detail: String::new(), warp: String::new(), col: [col.x, col.y, col.z, a], le: 0.0, center: w.p, zoff: -0.6, layer: l.id }); } } } }
            _ => {}
        }
    }
    let e = c.cam; f.draws.sort_by(|a, b| { let k = |d: &Draw| (d.center - e.pos).dot(e.fwd) - d.zoff; k(b).total_cmp(&k(a)) }); f
}
/// Durata reale: ultimo istante in cui qualcosa è visibile.
pub fn real_end(c: &Ctx) -> f32 { c.eff.layers.iter().filter(|l| l.on).map(|l| { let e = c.start(l) + l.dur; match l.props.kind.as_str() { "emitter" => { let b = if l.props.i("EmitCount", 0.0) > 0 { (l.props.i("burst_repeat", 0.0) - 1).max(0) as f32 * l.props.f("burst_interval", 0.0) } else { 0.0 }; let s = if l.props.g("Rate").f(0.0) > 0.0 || l.props.g("Rate").animated() { l.dur } else { b }; c.start(l) + s + l.props.v2("Lifetime", 0.0).max_element() / l.props.f("TimeScale", 0.0).max(0.05) } "trail" => e + l.props.f("Lifetime", 0.0), "afterimage" => e + l.props.f("life", 0.0), "debris" => c.start(l) + l.props.v2("life", 0.0).max_element(), "mesh" => e + l.props.f("copy_delay", 0.0) * (l.props.i("copies", 0.0) - 1).max(0) as f32, "null" | "sound" | "event" => 0.0, _ => e } }).fold(0.05, f32::max) }
