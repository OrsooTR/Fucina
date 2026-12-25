//! Stendere le UV: proiezioni, isole automatiche, e la stesura per lame che usa il foglio della libreria.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stesura { /// sei proiezioni secondo la direzione della faccia
    Scatola, /// un piano perpendicolare alla direzione data
    Piana(Vec3), Cilindro, Sfera, /// isole per angolo, impacchettate nel quadrato
    Isole, /// V lungo la lunghezza (base in basso, punta in alto) e U da un filo all'altro: per la texture delle lame
    Lama }

impl Poli {
    pub fn stendi(&mut self, f: &BTreeSet<u32>, s: Stesura, scala: f32) {
        if f.is_empty() { return; } let v: BTreeSet<u32> = f.iter().flat_map(|i| self.f[*i as usize].v.clone()).collect(); let (lo, hi) = v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), i| (a.min(self.v[*i as usize]), b.max(self.v[*i as usize]))); let c = (lo + hi) * 0.5; let g = (hi - lo).max_element().max(1e-6); let k = scala.max(1e-4);
        match s {
            Stesura::Scatola => for i in f { let n = self.normale(*i); let a = n.abs(); let h = &mut self.f[*i as usize]; for (j, w) in h.v.iter().enumerate() { let p = (self.v[*w as usize] - c) / g * k; h.uv[j] = 0.5 + if a.y >= a.x && a.y >= a.z { vec2(p.x * n.y.signum(), p.z) } else if a.x >= a.z { vec2(-p.z * n.x.signum(), -p.y) } else { vec2(p.x * n.z.signum(), -p.y) }; } },
            Stesura::Piana(d) => { let d = d.normalize_or(Vec3::Y); let (x, y) = if d.y.abs() > 0.9 { (Vec3::X * d.y.signum(), Vec3::Z) } else { let x = Vec3::Y.cross(d).normalize(); (x, -Vec3::Y) }; for i in f { let h = &mut self.f[*i as usize]; for (j, w) in h.v.iter().enumerate() { let p = (self.v[*w as usize] - c) / g * k; h.uv[j] = vec2(p.dot(x), p.dot(y)) + 0.5; } } }
            Stesura::Cilindro | Stesura::Sfera => for i in f { let m = self.centro(*i) - c; let am = m.x.atan2(-m.z) / TAU; let h = &mut self.f[*i as usize]; for (j, w) in h.v.iter().enumerate() { let p = self.v[*w as usize] - c; let asse = p.xz().length() < g * 1e-4; let mut a = if asse { am } else { p.x.atan2(-p.z) / TAU }; if a - am > 0.5 { a -= 1.0; } else if am - a > 0.5 { a += 1.0; } h.uv[j] = vec2((a + 0.5) * k, if s == Stesura::Sfera { p.normalize_or(Vec3::Y).y.clamp(-1.0, 1.0).acos() / PI } else { 1.0 - (self.v[*w as usize].y - lo.y) / (hi.y - lo.y).max(1e-6) }); } },
            Stesura::Lama => for is in self.isole() { let q: Vec<u32> = is.into_iter().filter(|i| f.contains(i)).collect(); if q.is_empty() { continue; } let w: BTreeSet<u32> = q.iter().flat_map(|i| self.f[*i as usize].v.clone()).collect(); let m = w.iter().map(|i| self.v[*i as usize]).sum::<Vec3>() / w.len() as f32; // asse più lungo con qualche giro di potenze sulla covarianza
                let cov = |d: Vec3| w.iter().map(|i| { let p = self.v[*i as usize] - m; p * p.dot(d) }).sum::<Vec3>(); let mut d = vec3(0.31, 0.87, 0.38); for _ in 0..24 { d = cov(d).normalize_or(d); } if d.y < -0.02 || d.y.abs() <= 0.02 && d.z > 0.0 { d = -d; } let mut e = d.any_orthonormal_vector(); for _ in 0..24 { let t = cov(e); e = (t - d * t.dot(d)).normalize_or(e); } let est = |a: Vec3| w.iter().map(|i| (self.v[*i as usize] - m).dot(a)).fold((f32::MAX, f32::MIN), |(x, y), t| (x.min(t), y.max(t))); let ((a0, a1), (b0, b1)) = (est(d), est(e)); for i in &q { let h = &mut self.f[*i as usize]; for (j, v) in h.v.iter().enumerate() { let p = self.v[*v as usize] - m; h.uv[j] = vec2(((p.dot(e) - b0) / (b1 - b0).max(1e-6)).clamp(0.0, 1.0), 1.0 - (p.dot(d) - a0) / (a1 - a0).max(1e-6)); } } },
            Stesura::Isole => self.isole_uv(f, 0.02 / k),
        }
    }
    /// Raggruppa le facce che guardano dalla stessa parte, le proietta sul loro piano medio e le dispone nel quadrato senza sovrapporle.
    fn isole_uv(&mut self, f: &BTreeSet<u32>, margine: f32) {
        let r = self.rete(); let mut resto = f.clone(); let mut is: Vec<(Vec<u32>, Vec2, Vec<Vec<Vec2>>)> = vec![]; let limite = 58f32.to_radians().cos();
        while let Some(a) = resto.iter().copied().max_by(|a, b| self.area2(*a).length().total_cmp(&self.area2(*b).length())) { resto.remove(&a); let mut g = vec![a]; let mut n = self.area2(a); let mut q = VecDeque::from([a]); while let Some(x) = q.pop_front() { for (u, v) in self.lati(x).collect::<Vec<_>>() { if self.vivi.contains(&sp(u, v)) { continue; } for (y, _) in &r.e[&sp(u, v)] { if resto.contains(y) && self.normale(*y).dot(n.normalize_or(Vec3::Y)) > limite { resto.remove(y); n += self.area2(*y); g.push(*y); q.push_back(*y); } } } }
            let n = n.normalize_or(Vec3::Y); // orienta l'isola sul suo lato più lungo
            let x = { let mut m = (0.0, n.any_orthonormal_vector()); for i in &g { for (u, v) in self.lati(*i) { let d = self.v[v as usize] - self.v[u as usize]; let d = d - n * d.dot(n); if d.length() > m.0 { m = (d.length(), d.normalize()); } } } m.1 }; let y = n.cross(x); let mut lo = Vec2::MAX; let mut hi = Vec2::MIN; let p: Vec<Vec<Vec2>> = g.iter().map(|i| self.f[*i as usize].v.iter().map(|v| { let q = self.v[*v as usize]; let t = vec2(q.dot(x), -q.dot(y)); lo = lo.min(t); hi = hi.max(t); t }).collect()).collect(); is.push((g, hi - lo, p.into_iter().map(|l| l.into_iter().map(|t| t - lo).collect()).collect())); }
        // scaffali: le isole più alte prima; si cerca la scala più grande che ci sta
        let mut ord: Vec<usize> = (0..is.len()).collect(); ord.sort_by(|a, b| is[*b].1.y.total_cmp(&is[*a].1.y)); let prova = |k: f32| -> Option<Vec<Vec2>> { let mut o = vec![Vec2::ZERO; is.len()]; let (mut x, mut y, mut alto) = (margine, margine, 0.0f32); for i in &ord { let s = is[*i].1 * k; if x + s.x + margine > 1.0 { x = margine; y += alto + margine; alto = 0.0; } if x + s.x + margine > 1.0 || y + s.y + margine > 1.0 { return None; } o[*i] = vec2(x, y); x += s.x + margine; alto = alto.max(s.y); } Some(o) };
        let area: f32 = is.iter().map(|x| x.1.x * x.1.y).sum(); let (mut a, mut b) = (0.0f32, 2.0 / area.max(1e-9).sqrt()); for _ in 0..26 { let m = (a + b) * 0.5; if prova(m).is_some() { a = m; } else { b = m; } } if let Some(o) = prova(a) { for (i, (g, _, p)) in is.into_iter().enumerate() { for (f, l) in g.into_iter().zip(p) { self.f[f as usize].uv = l.into_iter().map(|t| t * a + o[i]).collect(); } } }
    }
    /// Sposta, gira e scala le UV delle facce attorno al loro centro.
    pub fn muovi_uv(&mut self, f: &BTreeSet<u32>, sposta: Vec2, scala: Vec2, giro: f32) { let mut c = Vec2::ZERO; let mut n = 0.0; for i in f { for u in &self.f[*i as usize].uv { c += *u; n += 1.0; } } if n == 0.0 { return; } let c = c / n; let q = Vec2::from_angle(giro.to_radians()); for i in f { for u in &mut self.f[*i as usize].uv { *u = c + q.rotate((*u - c) * scala) + sposta; } } }
}
