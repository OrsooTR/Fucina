//! Puntare col mouse: quale faccia, spigolo o vertice sta sotto il cursore, e quali sono davvero visibili.
use super::*;

#[derive(Default)]
pub struct Mira { di: Option<Arc<Poli>>, pub tri: Vec<[Vec3; 3]>, pub tf: Vec<u32>, pub rete: Option<Rete>, spigoli: Vec<Spigolo> }
/// Punto di vista espresso nello spazio del modello.
#[derive(Clone)]
pub struct Sguardo { pub eye: Eye, pub m: Mat4, inv: Mat4, pub o: Vec3, vp: Mat4 }
impl Sguardo {
    pub fn new(eye: Eye, m: Mat4) -> Sguardo { let inv = m.inverse(); Sguardo { o: inv.transform_point3(eye.pos), vp: eye.vp * m, eye, m, inv } }
    pub fn s(&self, p: Vec3) -> Option<Pos2> { crate::render::project(&self.vp, p).map(|q| pos2(self.eye.rect.left() + q.x * self.eye.rect.width(), self.eye.rect.top() + q.y * self.eye.rect.height())) }
    pub fn raggio(&self, q: Pos2) -> Vec3 { self.inv.transform_vector3(self.eye.ray(q)).normalize_or(Vec3::NEG_Z) }
    /// pixel per unità del modello a un certo punto
    pub fn ppu(&self, p: Vec3) -> f32 { self.eye.ppu(self.m.transform_point3(p)) * (self.m.determinant().abs().powf(1.0 / 3.0)).max(1e-6) }
    /// spostamento sullo schermo -> spostamento nel modello, alla profondità di `p`
    pub fn sposta(&self, d: Vec2, p: Vec3) -> Vec3 { let k = self.eye.ppu(self.m.transform_point3(p)); self.inv.transform_vector3(self.eye.right() * (d.x / k) - self.eye.up * (d.y / k)) }
}
fn tocca(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> { let (e1, e2) = (t[1] - t[0], t[2] - t[0]); let p = d.cross(e2); let det = e1.dot(p); if det.abs() < 1e-12 { return None; } let k = 1.0 / det; let s = o - t[0]; let u = s.dot(p) * k; if !(-1e-5..=1.00001).contains(&u) { return None; } let q = s.cross(e1); let v = d.dot(q) * k; if v < -1e-5 || u + v > 1.00001 { return None; } let w = e2.dot(q) * k; (w > 1e-5).then_some(w) }
pub fn seg(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) { let ab = b - a; let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0); ((a + ab * t).distance(p), t) }

impl Mira {
    pub fn su(&mut self, p: &Arc<Poli>) { if self.di.as_ref().is_some_and(|d| Arc::ptr_eq(d, p)) { return; } self.tri.clear(); self.tf.clear(); for i in 0..p.f.len() as u32 { for t in p.triangoli(i) { self.tri.push(t.map(|j| p.v[p.f[i as usize].v[j] as usize])); self.tf.push(i); } } let r = p.rete(); self.spigoli = r.e.keys().copied().collect(); self.spigoli.sort(); self.rete = Some(r); self.di = Some(p.clone()); }
    /// Prima faccia colpita: distanza, faccia, punto.
    pub fn colpo(&self, g: &Sguardo, q: Pos2) -> Option<(f32, u32, Vec3)> { let d = g.raggio(q); let mut m: Option<(f32, u32)> = None; for (t, f) in self.tri.iter().zip(&self.tf) { if let Some(k) = tocca(g.o, d, t) { if m.is_none_or(|x| k < x.0) { m = Some((k, *f)); } } } m.map(|(k, f)| (k, f, g.o + d * k)) }
    fn vede(&self, g: &Sguardo, p: Vec3) -> bool { let d = p - g.o; let l = d.length(); if l < 1e-6 { return true; } let d = d / l; !self.tri.iter().any(|t| tocca(g.o, d, t).is_some_and(|k| k < l * 0.996 - 1e-4)) }
    /// Elemento sotto il cursore nel modo scelto. Con i raggi X si prende anche ciò che sta dietro.
    pub fn sotto(&self, p: &Poli, g: &Sguardo, q: Pos2, m: Modo, raggi: bool) -> Option<Scelta> {
        match m {
            Modo::Facce => self.colpo(g, q).map(|x| Scelta::facce(p, [x.1])),
            Modo::Vertici => { let mut c: Vec<(f32, u32)> = p.v.iter().enumerate().filter_map(|(i, v)| g.s(*v).map(|s| (s.distance(q), i as u32))).filter(|x| x.0 < 15.0).collect(); c.sort_by(|a, b| a.0.total_cmp(&b.0)); c.into_iter().take(12).find(|x| raggi || self.vede(g, p.v[x.1 as usize])).map(|x| Scelta::vertici(p, [x.1])) }
            Modo::Spigoli => { let sc: Vec<Option<Pos2>> = p.v.iter().map(|v| g.s(*v)).collect(); let mut c: Vec<(f32, Spigolo, f32)> = self.spigoli.iter().filter_map(|e| { let (a, b) = (sc[e.0 as usize]?, sc[e.1 as usize]?); let (d, t) = seg(q, a, b); (d < 11.0).then_some((d, *e, t)) }).collect(); c.sort_by(|a, b| a.0.total_cmp(&b.0)); c.into_iter().take(12).find(|x| raggi || self.vede(g, p.v[x.1 .0 as usize].lerp(p.v[x.1 .1 as usize], x.2.clamp(0.08, 0.92)))).map(|x| Scelta::spigoli(p, [x.1])) }
        }
    }
    /// Tutto ciò che sta nel riquadro. Senza raggi X conta solo quello che si vede: si riempie una piccola mappa di profondità.
    pub fn riquadro(&self, p: &Poli, g: &Sguardo, r: Rect, m: Modo, raggi: bool) -> Scelta {
        let k = 0.5; let w = ((r.width() * k) as usize + 3).max(1); let h = ((r.height() * k) as usize + 3).max(1); let mut z = vec![f32::MAX; if raggi { 0 } else { w * h }]; let px = |s: Pos2| ((s.x - r.left()) * k + 1.0, (s.y - r.top()) * k + 1.0); let dist = |v: Vec3| (g.m.transform_point3(v) - g.eye.pos).dot(g.eye.fwd);
        if !raggi { for t in &self.tri { let (Some(a), Some(b), Some(c)) = (g.s(t[0]), g.s(t[1]), g.s(t[2])) else { continue }; let (a, b, c) = (px(a), px(b), px(c)); let ar = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0); if ar.abs() < 1e-6 { continue; } let d = [1.0 / dist(t[0]).max(1e-3), 1.0 / dist(t[1]).max(1e-3), 1.0 / dist(t[2]).max(1e-3)]; let (x0, x1) = (a.0.min(b.0).min(c.0).floor().max(0.0) as usize, (a.0.max(b.0).max(c.0).ceil().max(0.0) as usize).min(w - 1)); let (y0, y1) = (a.1.min(b.1).min(c.1).floor().max(0.0) as usize, (a.1.max(b.1).max(c.1).ceil().max(0.0) as usize).min(h - 1)); for y in y0..=y1 { for x in x0..=x1 { let (fx, fy) = (x as f32, y as f32); let u = ((b.0 - fx) * (c.1 - fy) - (b.1 - fy) * (c.0 - fx)) / ar; let v = ((c.0 - fx) * (a.1 - fy) - (c.1 - fy) * (a.0 - fx)) / ar; let s = 1.0 - u - v; if u < -0.001 || v < -0.001 || s < -0.001 { continue; } let q = 1.0 / (d[0] * u + d[1] * v + d[2] * s); let e = &mut z[y * w + x]; if q < *e { *e = q; } } } } }
        let ok = |v: Vec3| -> bool { let Some(s) = g.s(v) else { return false }; if !r.contains(s) { return false; } if raggi { return true; } let q = px(s); let d = dist(v); let (cx, cy) = (q.0.round() as i32, q.1.round() as i32); (-1..=1).any(|i| (-1..=1).any(|j| { let (x, y) = (cx + i, cy + j); x < 0 || y < 0 || x as usize >= w || y as usize >= h || d <= z[y as usize * w + x as usize] * 1.006 + 0.004 })) };
        match m { Modo::Vertici => Scelta::vertici(p, (0..p.v.len() as u32).filter(|i| ok(p.v[*i as usize]))), Modo::Spigoli => Scelta::spigoli(p, self.spigoli.iter().copied().filter(|e| { let (a, b) = (p.v[e.0 as usize], p.v[e.1 as usize]); g.s(a).is_some_and(|s| r.contains(s)) && g.s(b).is_some_and(|s| r.contains(s)) && ok((a + b) * 0.5) })), Modo::Facce => Scelta::facce(p, (0..p.f.len() as u32).filter(|i| ok(p.centro(*i)))) }
    }
}
