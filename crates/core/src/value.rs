//! Valori, sequenze, easing e parametri animabili. Tutto il progetto è fatto di questi mattoni.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{json, Value as J};

/// NumberSequence di Roblox: punti (t, valore, envelope). Massimo 20 punti in export.
#[derive(Clone, Debug, PartialEq)]
pub struct NumSeq { pub pts: Vec<[f32; 3]> }
/// ColorSequence di Roblox: punti (t, r, g, b) in sRGB 0..1.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorSeq { pub pts: Vec<[f32; 4]> }

impl NumSeq {
    pub fn constant(v: f32) -> Self { Self { pts: vec![[0.0, v, 0.0], [1.0, v, 0.0]] } }
    pub fn of(p: &[(f32, f32)]) -> Self { Self { pts: p.iter().map(|a| [a.0, a.1, 0.0]).collect() } }
    pub fn sort(&mut self) { self.pts.sort_by(|a, b| a[0].total_cmp(&b[0])); }
    /// r in -1..1: scelta casuale dentro l'envelope.
    pub fn at_env(&self, t: f32, r: f32) -> f32 {
        let p = &self.pts;
        if p.is_empty() { return 0.0; }
        if t <= p[0][0] { return p[0][1] + r * p[0][2]; }
        for w in p.windows(2) {
            if t <= w[1][0] {
                let d = w[1][0] - w[0][0];
                let u = if d > 1e-6 { (t - w[0][0]) / d } else { 1.0 };
                return (w[0][1] + r * w[0][2]) * (1.0 - u) + (w[1][1] + r * w[1][2]) * u;
            }
        }
        let l = p[p.len() - 1];
        l[1] + r * l[2]
    }
    pub fn at(&self, t: f32) -> f32 { self.at_env(t, 0.0) }
    pub fn max(&self) -> f32 { self.pts.iter().fold(f32::MIN, |m, p| m.max(p[1] + p[2])) }
    pub fn scaled(&self, k: f32) -> Self { Self { pts: self.pts.iter().map(|p| [p[0], p[1] * k, p[2] * k]).collect() } }
    pub fn lerp(&self, b: &Self, u: f32) -> Self {
        let mut ts: Vec<f32> = self.pts.iter().chain(&b.pts).map(|p| p[0]).collect();
        ts.sort_by(f32::total_cmp);
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        Self { pts: ts.iter().map(|&t| [t, self.at(t) * (1.0 - u) + b.at(t) * u, 0.0]).collect() }
    }
    /// Riduce a n punti massimo mantenendo gli estremi (limite Roblox: 20).
    pub fn limited(&self, n: usize) -> Self {
        let mut p = self.pts.clone();
        if p.is_empty() { return Self::constant(0.0); }
        if p[0][0] > 0.0 { let a = p[0]; p.insert(0, [0.0, a[1], a[2]]); }
        let l = p[p.len() - 1];
        if l[0] < 1.0 { p.push([1.0, l[1], l[2]]); }
        p[0][0] = 0.0; let k = p.len() - 1; p[k][0] = 1.0;
        while p.len() > n {
            let (mut bi, mut be) = (1, f32::MAX);
            for i in 1..p.len() - 1 {
                let (a, b, c) = (p[i - 1], p[i], p[i + 1]);
                let u = (b[0] - a[0]) / (c[0] - a[0]).max(1e-6);
                let e = (a[1] * (1.0 - u) + c[1] * u - b[1]).abs();
                if e < be { be = e; bi = i; }
            }
            p.remove(bi);
        }
        Self { pts: p }
    }
}

impl ColorSeq {
    pub fn constant(c: [f32; 3]) -> Self { Self { pts: vec![[0.0, c[0], c[1], c[2]], [1.0, c[0], c[1], c[2]]] } }
    pub fn of(p: &[(f32, u32)]) -> Self { Self { pts: p.iter().map(|a| { let c = hex(a.1); [a.0, c.x, c.y, c.z] }).collect() } }
    pub fn sort(&mut self) { self.pts.sort_by(|a, b| a[0].total_cmp(&b[0])); }
    pub fn at(&self, t: f32) -> Vec3 {
        let p = &self.pts;
        if p.is_empty() { return Vec3::ONE; }
        let v = |q: &[f32; 4]| Vec3::new(q[1], q[2], q[3]);
        if t <= p[0][0] { return v(&p[0]); }
        for w in p.windows(2) {
            if t <= w[1][0] {
                let d = w[1][0] - w[0][0];
                let u = if d > 1e-6 { (t - w[0][0]) / d } else { 1.0 };
                return v(&w[0]).lerp(v(&w[1]), u);
            }
        }
        v(&p[p.len() - 1])
    }
    pub fn lerp(&self, b: &Self, u: f32) -> Self {
        let mut ts: Vec<f32> = self.pts.iter().chain(&b.pts).map(|p| p[0]).collect();
        ts.sort_by(f32::total_cmp);
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        Self { pts: ts.iter().map(|&t| { let c = self.at(t).lerp(b.at(t), u); [t, c.x, c.y, c.z] }).collect() }
    }
    pub fn limited(&self, n: usize) -> Self {
        let mut p = self.pts.clone();
        if p.is_empty() { return Self::constant([1.0; 3]); }
        if p[0][0] > 0.0 { let a = p[0]; p.insert(0, [0.0, a[1], a[2], a[3]]); }
        let l = p[p.len() - 1];
        if l[0] < 1.0 { p.push([1.0, l[1], l[2], l[3]]); }
        p[0][0] = 0.0; let k = p.len() - 1; p[k][0] = 1.0;
        while p.len() > n {
            let (mut bi, mut be) = (1, f32::MAX);
            for i in 1..p.len() - 1 {
                let u = (p[i][0] - p[i - 1][0]) / (p[i + 1][0] - p[i - 1][0]).max(1e-6);
                let e: f32 = (1..4).map(|c| (p[i - 1][c] * (1.0 - u) + p[i + 1][c] * u - p[i][c]).abs()).sum();
                if e < be { be = e; bi = i; }
            }
            p.remove(bi);
        }
        Self { pts: p }
    }
}

pub fn hex(h: u32) -> Vec3 { Vec3::new(((h >> 16) & 255) as f32, ((h >> 8) & 255) as f32, (h & 255) as f32) / 255.0 }
pub fn to_lin(c: Vec3) -> Vec3 { let f = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }; Vec3::new(f(c.x), f(c.y), f(c.z)) }
pub fn parse_hex(s: &str) -> Option<Vec3> { let h = s.trim().trim_start_matches('#'); if h.len() == 6 { u32::from_str_radix(h, 16).ok().map(hex) } else { None } }

#[derive(Clone, Debug, PartialEq)]
pub enum Value { F(f32), B(bool), V2(Vec2), V3(Vec3), S(String), N(NumSeq), C(ColorSeq) }

fn r4(x: f32) -> J { let v = (x as f64 * 1e5).round() / 1e5; if v.fract() == 0.0 && v.abs() < 1e15 { json!(v as i64) } else { json!(v) } }

impl Value {
    pub fn to_json(&self) -> J {
        match self {
            Value::F(x) => r4(*x),
            Value::B(b) => json!(b),
            Value::V2(v) => json!([r4(v.x), r4(v.y)]),
            Value::V3(v) => json!([r4(v.x), r4(v.y), r4(v.z)]),
            Value::S(s) => json!(s),
            Value::N(n) => json!({"points": n.pts.iter().map(|p| if p[2] != 0.0 { json!([r4(p[0]), r4(p[1]), r4(p[2])]) } else { json!([r4(p[0]), r4(p[1])]) }).collect::<Vec<_>>()}),
            Value::C(c) => json!({"colors": c.pts.iter().map(|p| json!([r4(p[0]), r4(p[1]), r4(p[2]), r4(p[3])])).collect::<Vec<_>>()}),
        }
    }
    pub fn from_json(j: &J) -> Option<Value> {
        let n = |x: &J| x.as_f64().map(|v| v as f32);
        Some(match j {
            J::Number(_) => Value::F(n(j)?),
            J::Bool(b) => Value::B(*b),
            J::String(s) => Value::S(s.clone()),
            J::Array(a) if a.len() == 2 && a[0].is_number() => Value::V2(Vec2::new(n(&a[0])?, n(&a[1])?)),
            J::Array(a) if a.len() == 3 && a[0].is_number() => Value::V3(Vec3::new(n(&a[0])?, n(&a[1])?, n(&a[2])?)),
            J::Object(o) => {
                if let Some(J::Array(p)) = o.get("points") {
                    let mut s = NumSeq { pts: p.iter().filter_map(|q| { let q = q.as_array()?; Some([n(q.first()?)?, n(q.get(1)?)?, q.get(2).and_then(n).unwrap_or(0.0)]) }).collect() };
                    s.sort(); Value::N(s)
                } else if let Some(J::Array(p)) = o.get("colors") {
                    let mut s = ColorSeq { pts: p.iter().filter_map(|q| { let q = q.as_array()?; let t = n(q.first()?)?;
                        if let Some(h) = q.get(1).and_then(|x| x.as_str()) { let c = parse_hex(h)?; return Some([t, c.x, c.y, c.z]); }
                        Some([t, n(q.get(1)?)?, n(q.get(2)?)?, n(q.get(3)?)?]) }).collect() };
                    s.sort(); Value::C(s)
                } else { return None; }
            }
            _ => return None,
        })
    }
    pub fn kind_name(&self) -> &'static str { match self { Value::F(_) => "number", Value::B(_) => "bool", Value::V2(_) => "vec2", Value::V3(_) => "vec3/color", Value::S(_) => "text", Value::N(_) => "curve", Value::C(_) => "gradient" } }
    pub fn lerp(&self, b: &Value, u: f32) -> Value {
        match (self, b) {
            (Value::F(a), Value::F(b)) => Value::F(a + (b - a) * u),
            (Value::V2(a), Value::V2(b)) => Value::V2(*a + (*b - *a) * u),
            (Value::V3(a), Value::V3(b)) => Value::V3(*a + (*b - *a) * u),
            (Value::N(a), Value::N(b)) => Value::N(a.lerp(b, u)),
            (Value::C(a), Value::C(b)) => Value::C(a.lerp(b, u)),
            _ => if u >= 1.0 { b.clone() } else { self.clone() },
        }
    }
    fn comps(&self) -> [f32; 3] { match self { Value::F(x) => [*x, 0.0, 0.0], Value::V2(v) => [v.x, v.y, 0.0], Value::V3(v) => v.to_array(), Value::B(b) => [*b as u8 as f32, 0.0, 0.0], _ => [0.0; 3] } }
    fn with(&self, c: [f32; 3]) -> Value { match self { Value::F(_) => Value::F(c[0]), Value::V2(_) => Value::V2(Vec2::new(c[0], c[1])), Value::V3(_) => Value::V3(Vec3::from(c)), o => o.clone() } }
}
impl Serialize for Value { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { self.to_json().serialize(s) } }
impl<'de> Deserialize<'de> for Value { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { let j = J::deserialize(d)?; Value::from_json(&j).ok_or_else(|| serde::de::Error::custom(format!("valore non valido: {j}"))) } }

impl From<f32> for Value { fn from(v: f32) -> Self { Value::F(v) } }
impl From<i32> for Value { fn from(v: i32) -> Self { Value::F(v as f32) } }
impl From<bool> for Value { fn from(v: bool) -> Self { Value::B(v) } }
impl From<&str> for Value { fn from(v: &str) -> Self { Value::S(v.into()) } }
impl From<String> for Value { fn from(v: String) -> Self { Value::S(v) } }
impl From<[f32; 2]> for Value { fn from(v: [f32; 2]) -> Self { Value::V2(v.into()) } }
impl From<[f32; 3]> for Value { fn from(v: [f32; 3]) -> Self { Value::V3(v.into()) } }
impl From<Vec3> for Value { fn from(v: Vec3) -> Self { Value::V3(v) } }
impl From<NumSeq> for Value { fn from(v: NumSeq) -> Self { Value::N(v) } }
impl From<ColorSeq> for Value { fn from(v: ColorSeq) -> Self { Value::C(v) } }

// ---------------------------------------------------------------- easing

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease { Linear, Hold, Auto, Bez([f32; 4]), F(Fam, Dir) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fam { Sine, Quad, Cubic, Quart, Quint, Expo, Circ, Back, Elastic, Bounce }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir { In, Out, InOut }
pub const FAMS: [(Fam, &str); 10] = [(Fam::Sine, "sine"), (Fam::Quad, "quad"), (Fam::Cubic, "cubic"), (Fam::Quart, "quart"), (Fam::Quint, "quint"), (Fam::Expo, "expo"), (Fam::Circ, "circ"), (Fam::Back, "back"), (Fam::Elastic, "elastic"), (Fam::Bounce, "bounce")];

fn fam_in(f: Fam, x: f32) -> f32 {
    match f {
        Fam::Sine => 1.0 - (x * std::f32::consts::FRAC_PI_2).cos(),
        Fam::Quad => x * x, Fam::Cubic => x * x * x, Fam::Quart => x.powi(4), Fam::Quint => x.powi(5),
        Fam::Expo => if x <= 0.0 { 0.0 } else { (2f32.powf(10.0 * x - 10.0) - 0.0009765625) / 0.9990234 },
        Fam::Circ => 1.0 - (1.0 - x * x).max(0.0).sqrt(),
        Fam::Back => { let c = 1.70158; (c + 1.0) * x * x * x - c * x * x }
        Fam::Elastic => if x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 } else { let p = 0.3; -(2f32.powf(10.0 * (x - 1.0))) * ((x - 1.0 - p / 4.0) * std::f32::consts::TAU / p).sin() },
        Fam::Bounce => { let mut y = 1.0 - x; let n = 7.5625; let d = 2.75;
            1.0 - if y < 1.0 / d { n * y * y } else if y < 2.0 / d { y -= 1.5 / d; n * y * y + 0.75 } else if y < 2.5 / d { y -= 2.25 / d; n * y * y + 0.9375 } else { y -= 2.625 / d; n * y * y + 0.984375 } }
    }
}
pub fn bezier_ease(b: [f32; 4], x: f32) -> f32 {
    let c = |a: f32, d: f32, t: f32| { let i = 1.0 - t; 3.0 * i * i * t * a + 3.0 * i * t * t * d + t * t * t };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    let mut t = x;
    for _ in 0..22 { let v = c(b[0], b[2], t); if (v - x).abs() < 1e-5 { break; } if v < x { lo = t } else { hi = t } t = (lo + hi) * 0.5; }
    c(b[1], b[3], t)
}
impl Ease {
    pub fn at(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Ease::Linear | Ease::Auto => u,
            Ease::Hold => if u >= 1.0 { 1.0 } else { 0.0 },
            Ease::Bez(b) => bezier_ease(*b, u),
            Ease::F(f, Dir::In) => fam_in(*f, u),
            Ease::F(f, Dir::Out) => 1.0 - fam_in(*f, 1.0 - u),
            Ease::F(f, Dir::InOut) => if u < 0.5 { fam_in(*f, u * 2.0) * 0.5 } else { 1.0 - fam_in(*f, 2.0 - u * 2.0) * 0.5 },
        }
    }
    pub fn name(&self) -> String {
        match self {
            Ease::Linear => "linear".into(), Ease::Hold => "hold".into(), Ease::Auto => "auto".into(),
            Ease::Bez(b) => format!("bez:{},{},{},{}", b[0], b[1], b[2], b[3]),
            Ease::F(f, d) => format!("{}.{}", FAMS.iter().find(|x| x.0 == *f).unwrap().1, match d { Dir::In => "in", Dir::Out => "out", Dir::InOut => "inout" }),
        }
    }
    pub fn parse(s: &str) -> Option<Ease> {
        let s = s.trim().to_lowercase();
        Some(match s.as_str() {
            "linear" | "" => Ease::Linear, "hold" | "constant" | "step" => Ease::Hold, "auto" | "smooth" | "spline" => Ease::Auto,
            _ => {
                if let Some(r) = s.strip_prefix("bez:") { let v: Vec<f32> = r.split(',').filter_map(|x| x.trim().parse().ok()).collect(); if v.len() == 4 { return Some(Ease::Bez([v[0].clamp(0.0, 1.0), v[1], v[2].clamp(0.0, 1.0), v[3]])); } return None; }
                let (f, d) = s.split_once('.')?;
                let f = FAMS.iter().find(|x| x.1 == f)?.0;
                Ease::F(f, match d { "in" => Dir::In, "out" => Dir::Out, "inout" => Dir::InOut, _ => return None })
            }
        })
    }
    pub fn all() -> Vec<Ease> { let mut v = vec![Ease::Auto, Ease::Linear, Ease::Hold]; for (f, _) in FAMS { for d in [Dir::Out, Dir::In, Dir::InOut] { v.push(Ease::F(f, d)); } } v }
}

// ---------------------------------------------------------------- parametri animabili

#[derive(Clone, Debug, PartialEq)]
pub struct Key { pub t: f32, pub v: Value, pub e: Ease }
#[derive(Clone, Debug, PartialEq)]
pub struct Param { pub v: Value, pub keys: Vec<Key> }

impl<T: Into<Value>> From<T> for Param { fn from(v: T) -> Self { Param { v: v.into(), keys: vec![] } } }

impl Param {
    pub fn keyed<T: Into<Value> + Clone>(k: &[(f32, T, &str)]) -> Param {
        let keys: Vec<Key> = k.iter().map(|(t, v, e)| Key { t: *t, v: v.clone().into(), e: Ease::parse(e).unwrap_or(Ease::Linear) }).collect();
        Param { v: keys[0].v.clone(), keys }
    }
    pub fn animated(&self) -> bool { !self.keys.is_empty() }
    pub fn sort(&mut self) { self.keys.sort_by(|a, b| a.t.total_cmp(&b.t)); }
    pub fn at(&self, t: f32) -> Value {
        let k = &self.keys;
        if k.is_empty() { return self.v.clone(); }
        if t <= k[0].t { return k[0].v.clone(); }
        let n = k.len();
        if t >= k[n - 1].t { return k[n - 1].v.clone(); }
        let i = k.partition_point(|x| x.t <= t) - 1;
        let (a, b) = (&k[i], &k[i + 1]);
        let d = (b.t - a.t).max(1e-6);
        let u = (t - a.t) / d;
        if a.e == Ease::Auto && !matches!(a.v, Value::N(_) | Value::C(_) | Value::S(_) | Value::B(_)) {
            // Hermite con tangenti di Catmull-Rom non uniformi: velocità continua tra le chiavi
            let (pa, pb) = (a.v.comps(), b.v.comps());
            let tan = |j: usize| -> [f32; 3] {
                if j == 0 || j == n - 1 { return [0.0; 3]; }
                let (p, q) = (&k[j - 1], &k[j + 1]);
                let (c, vp, vq) = (k[j].v.comps(), p.v.comps(), q.v.comps());
                let (h0, h1) = ((k[j].t - p.t).max(1e-6), (q.t - k[j].t).max(1e-6));
                std::array::from_fn(|i| { let (s0, s1) = ((c[i] - vp[i]) / h0, (vq[i] - c[i]) / h1); if s0 * s1 <= 0.0 { 0.0 } else { let m = (s0 * h1 + s1 * h0) / (h0 + h1); m.signum() * m.abs().min(3.0 * s0.abs().min(s1.abs())) } })
            };
            let (ma, mb) = (tan(i), tan(i + 1));
            let (u2, u3) = (u * u, u * u * u);
            return a.v.with(std::array::from_fn(|c| (2.0 * u3 - 3.0 * u2 + 1.0) * pa[c] + (u3 - 2.0 * u2 + u) * d * ma[c] + (-2.0 * u3 + 3.0 * u2) * pb[c] + (u3 - u2) * d * mb[c]));
        }
        a.v.lerp(&b.v, a.e.at(u))
    }
    pub fn f(&self, t: f32) -> f32 { match if self.keys.is_empty() { self.v.clone() } else { self.at(t) } { Value::F(x) => x, Value::B(b) => b as u8 as f32, Value::N(n) => n.at(0.0), Value::V2(v) => v.x, Value::V3(v) => v.x, _ => 0.0 } }
    pub fn b(&self, t: f32) -> bool { match self.at(t) { Value::B(b) => b, Value::F(x) => x > 0.5, _ => false } }
    pub fn v2(&self, t: f32) -> Vec2 { match self.at(t) { Value::V2(v) => v, Value::F(x) => Vec2::splat(x), Value::V3(v) => v.truncate(), _ => Vec2::ZERO } }
    pub fn v3(&self, t: f32) -> Vec3 { match self.at(t) { Value::V3(v) => v, Value::F(x) => Vec3::splat(x), Value::V2(v) => v.extend(0.0), _ => Vec3::ZERO } }
    pub fn s(&self) -> &str { if let Value::S(s) = &self.v { s } else { "" } }
    pub fn n(&self, t: f32) -> NumSeq { match self.at(t) { Value::N(n) => n, Value::F(x) => NumSeq::constant(x), _ => NumSeq::constant(1.0) } }
    pub fn c(&self, t: f32) -> ColorSeq { match self.at(t) { Value::C(n) => n, Value::V3(x) => ColorSeq::constant(x.to_array()), _ => ColorSeq::constant([1.0; 3]) } }
    pub fn set_key(&mut self, t: f32, v: Value, e: Option<Ease>) {
        if let Some(k) = self.keys.iter_mut().find(|k| (k.t - t).abs() < 1e-3) { k.v = v; if let Some(e) = e { k.e = e; } }
        else { let e = e.unwrap_or_else(|| self.keys.iter().rev().find(|k| k.t < t).map(|k| k.e).unwrap_or(Ease::Auto)); self.keys.push(Key { t, v, e }); self.sort(); }
    }
    pub fn to_json(&self) -> J {
        if self.keys.is_empty() { self.v.to_json() } else { json!({"keys": self.keys.iter().map(|k| json!([r4(k.t), k.v.to_json(), k.e.name()])).collect::<Vec<_>>()}) }
    }
    pub fn from_json(j: &J) -> Option<Param> {
        if let Some(J::Array(a)) = j.get("keys") {
            let mut p = Param { v: Value::F(0.0), keys: a.iter().filter_map(|k| { let k = k.as_array()?; Some(Key { t: k.first()?.as_f64()? as f32, v: Value::from_json(k.get(1)?)?, e: k.get(2).and_then(|e| e.as_str()).and_then(Ease::parse).unwrap_or(Ease::Auto) }) }).collect() };
            p.sort();
            p.v = p.keys.first()?.v.clone();
            return Some(p);
        }
        Value::from_json(j).map(|v| Param { v, keys: vec![] })
    }
}
impl Serialize for Param { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { self.to_json().serialize(s) } }
impl<'de> Deserialize<'de> for Param { fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> { let j = J::deserialize(d)?; Param::from_json(&j).ok_or_else(|| serde::de::Error::custom(format!("parametro non valido: {j}"))) } }

// ---------------------------------------------------------------- casualità deterministica

/// Hash PCG: stesso seme, stesso risultato, in ogni frame e in ogni ordine (serve per lo scrubbing).
pub fn hash_u(mut x: u32) -> u32 { x = x.wrapping_mul(747796405).wrapping_add(2891336453); let w = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737); (w >> 22) ^ w }
#[derive(Clone, Copy)]
pub struct Rng(pub u32);
impl Rng {
    pub fn new(a: u32, b: u32) -> Self { Rng(hash_u(a.wrapping_mul(0x9E3779B9) ^ hash_u(b.wrapping_add(0x7F4A7C15)))) }
    pub fn f(&mut self) -> f32 { self.0 = hash_u(self.0.wrapping_add(0x6D2B79F5)); (self.0 >> 8) as f32 / 16777216.0 }
    pub fn s(&mut self) -> f32 { self.f() * 2.0 - 1.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    pub fn dir(&mut self) -> Vec3 { let z = self.s(); let a = self.f() * std::f32::consts::TAU; let r = (1.0 - z * z).max(0.0).sqrt(); Vec3::new(r * a.cos(), z, r * a.sin()) }
}
