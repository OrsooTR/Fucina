//! Viewport 3D: superficie di disegno, camera, manipolatori, selezione col mouse.
use super::theme::*;
use crate::engine::Engine;
use crate::gpu::Tex;
use crate::render::{project, Orbit};
use egui::*;
use egui_wgpu::RenderState;
use fucina_core::rig::Cf;
use glam::{vec3, Mat4, Quat, Vec3};

/// Texture GPU mostrata dentro l'interfaccia; si ricrea solo quando cambia dimensione.
#[derive(Default)]
pub struct Canvas { pub tex: Option<Tex>, pub id: Option<TextureId> }
impl Canvas {
    pub fn fit(&mut self, eng: &Engine, rs: &RenderState, w: u32, h: u32) -> TextureId {
        let (w, h) = (w.clamp(8, 4096), h.clamp(8, 4096)); if self.tex.as_ref().is_none_or(|t| t.w != w || t.h != h) { let t = eng.out(w, h); let mut r = rs.renderer.write(); match self.id { Some(i) => r.update_egui_texture_from_wgpu_texture(&rs.device, &t.view, egui_wgpu::wgpu::FilterMode::Linear, i), None => self.id = Some(r.register_native_texture(&rs.device, &t.view, egui_wgpu::wgpu::FilterMode::Linear)) } self.tex = Some(t); } self.id.unwrap()
    }
    pub fn free(&mut self, rs: &RenderState) { if let Some(i) = self.id.take() { rs.renderer.write().free_texture(&i); } self.tex = None; }
}
pub const FULL: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

/// Camera: sinistro ruota, destro o centrale sposta, rotella avvicina.
pub fn orbit(ui: &Ui, r: &Response, o: &mut Orbit, busy: bool) {
    let d = r.drag_delta(); let sh = ui.input(|i| i.modifiers.shift); let c = o.cam(); if !busy && ((r.dragged_by(PointerButton::Primary) && !sh) || (r.dragged_by(PointerButton::Middle) && !sh)) { o.yaw = (o.yaw - d.x * 0.32).rem_euclid(360.0); o.pitch = (o.pitch + d.y * 0.28).clamp(-89.0, 89.0); }
    else if !busy && (r.dragged_by(PointerButton::Secondary) || r.dragged_by(PointerButton::Middle) || (r.dragged_by(PointerButton::Primary) && sh)) { let k = o.dist * 2.0 * (o.fov.to_radians() * 0.5).tan() / r.rect.height().max(1.0); let right = c.fwd.cross(c.up).normalize_or_zero(); o.target += (-right * d.x + c.up * d.y) * k; }
    if r.contains_pointer() { let (s, z) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta())); if s != 0.0 || z != 1.0 { o.dist = (o.dist * (-s * 0.0017).exp() / z).clamp(0.6, 400.0); } }
}
#[derive(Clone)]
pub struct Eye { pub vp: Mat4, pub rect: Rect, pub pos: Vec3, pub fwd: Vec3, pub up: Vec3, pub k: f32 }
impl Eye {
    /// Dalla camera vera (scossa compresa), non da quella ferma dell'orbita.
    pub fn da(c: fucina_core::eval::Cam, fov: f32, rect: Rect) -> Eye { let o = Orbit { fov, ortho: None, ..Default::default() }; Eye { vp: o.vp(&c, fov, rect.width() / rect.height().max(1.0)), rect, pos: c.pos, fwd: c.fwd, up: c.up, k: rect.height() / (2.0 * (fov.to_radians() * 0.5).tan()) } }
    pub fn new(o: &Orbit, rect: Rect) -> Eye { let c = o.cam(); Eye { vp: o.vp(&c, o.fov, rect.width() / rect.height().max(1.0)), rect, pos: c.pos, fwd: c.fwd, up: c.up, k: rect.height() / (2.0 * (o.fov.to_radians() * 0.5).tan()) } }
    pub fn s(&self, p: Vec3) -> Option<Pos2> { project(&self.vp, p).map(|q| pos2(self.rect.left() + q.x * self.rect.width(), self.rect.top() + q.y * self.rect.height())) }
    /// pixel per stud alla distanza di un punto
    pub fn ppu(&self, p: Vec3) -> f32 { self.k / (p - self.pos).dot(self.fwd).max(0.1) }
    pub fn right(&self) -> Vec3 { self.fwd.cross(self.up).normalize_or(Vec3::X) }
    pub fn ray(&self, q: Pos2) -> Vec3 { let x = (q.x - self.rect.center().x) / self.k; let y = -(q.y - self.rect.center().y) / self.k; (self.fwd + self.right() * x + self.up * y).normalize() }
    /// Distanza a cui il raggio colpisce una scatola orientata
    pub fn hit(&self, q: Pos2, c: &Cf, size: Vec3) -> Option<f32> { let inv = c.inv(); let o = inv.pt(self.pos); let d = inv.r * self.ray(q); let h = size * 0.5; let (mut a, mut b) = (0.0f32, f32::MAX); for i in 0..3 { if d[i].abs() < 1e-7 { if o[i].abs() > h[i] { return None; } continue; } let (t0, t1) = ((-h[i] - o[i]) / d[i], (h[i] - o[i]) / d[i]); a = a.max(t0.min(t1)); b = b.min(t0.max(t1)); } (a <= b).then_some(a) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Move, Rotate, Scale }
#[derive(Clone, Copy)]
struct Grab { h: u8, m0: Pos2, v0: Vec3, q0: Quat, a0: f32 }
#[derive(Default)]
pub struct Gizmo { grab: Option<Grab>, pub hot: Option<u8> }
fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 { let ab = b - a; let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0); (a + ab * t).distance(p) }
pub fn to_euler(q: Quat) -> Vec3 { let (y, x, z) = q.to_euler(glam::EulerRot::YXZ); vec3(x, y, z) * (180.0 / std::f32::consts::PI) }

/// Valori modificabili da un manipolatore, tutti nello spazio del genitore.
pub struct Edit<'a> { pub base: Mat4, pub pos: Option<&'a mut Vec3>, pub at: Vec3, pub rot: Option<&'a mut Vec3>, pub scale: Option<&'a mut f32>, /// scala per asse, al posto di quella unica
    pub assi: Option<&'a mut Vec3> }
impl Gizmo {
    pub fn busy(&self) -> bool { self.grab.is_some() }
    pub fn show(&mut self, ui: &Ui, r: &Response, e: &Eye, tool: Tool, d: Edit) -> bool {
        let p = ui.painter().with_clip_rect(e.rect); let o = d.base.transform_point3(d.at); let Some(c) = e.s(o) else { self.grab = None; return false }; let ln = 78.0 / e.ppu(o); let ax: [Vec3; 3] = std::array::from_fn(|i| d.base.transform_vector3(Vec3::AXES[i]).normalize_or(Vec3::AXES[i])); let ms = ui.input(|i| i.pointer.latest_pos()).unwrap_or(pos2(-1e4, -1e4)); let mut near: Option<(u8, f32)> = None; let mut see = |h: u8, x: f32| if x < 9.0 && near.is_none_or(|n| x < n.1) { near = Some((h, x)); }; let cur = self.grab.map(|g| g.h).or(self.hot); let col = |i: usize| if cur == Some(i as u8) { HOT } else { AX[i] }; let snap = ui.input(|i| i.modifiers.command);
        match tool {
            Tool::Move if d.pos.is_some() => { for i in 0..3 { if let Some(q) = e.s(o + ax[i] * ln) { if q.distance(c) > 6.0 { p.line_segment([c, q], Stroke::new(2.4_f32, col(i))); let u = (q - c).normalized(); let n = vec2(-u.y, u.x); p.add(Shape::convex_polygon(vec![q + u * 11.0, q + n * 5.0, q - n * 5.0], col(i), Stroke::NONE)); see(i as u8, seg_dist(ms, c + u * 12.0, q + u * 11.0)); } } } p.rect(Rect::from_center_size(c, vec2(11.0, 11.0)), 2.0, if cur == Some(3) { HOT } else { alpha(Color32::WHITE, 0.75) }, Stroke::new(1.0_f32, BG0), StrokeKind::Middle); see(3, (ms.distance(c) - 4.0).max(0.0)); }
            Tool::Rotate if d.rot.is_some() => for i in 0..3 { let (a, b) = (ax[(i + 1) % 3], ax[(i + 2) % 3]); let v: Vec<Option<(Pos2, bool)>> = (0..=56).map(|k| { let t = k as f32 / 56.0 * std::f32::consts::TAU; let w = (a * t.cos() + b * t.sin()) * ln; e.s(o + w).map(|q| (q, w.dot(e.fwd) <= ln * 0.05)) }).collect(); for w in v.windows(2) { if let [Some(x), Some(y)] = w { p.line_segment([x.0, y.0], Stroke::new(if x.1 { 2.4 } else { 1.0_f32 }, if x.1 { col(i) } else { alpha(col(i), 0.3) })); if x.1 { see(i as u8, seg_dist(ms, x.0, y.0)); } } } },
            Tool::Scale if d.assi.is_some() => { for i in 0..3 { if let Some(q) = e.s(o + ax[i] * ln) { if q.distance(c) > 6.0 { p.line_segment([c, q], Stroke::new(2.4_f32, col(i))); p.rect_filled(Rect::from_center_size(q, vec2(11.0, 11.0)), 2.0, col(i)); let u = (q - c).normalized(); see(i as u8, seg_dist(ms, c + u * 14.0, q)); } } } p.rect(Rect::from_center_size(c, vec2(14.0, 14.0)), 3.0, if cur == Some(4) { HOT } else { alpha(Color32::WHITE, 0.8) }, Stroke::new(1.0_f32, BG0), StrokeKind::Middle); see(4, (ms.distance(c) - 5.0).max(0.0)); }
            Tool::Scale if d.scale.is_some() => { let q = c + vec2(58.0, -58.0); p.line_segment([c, q], Stroke::new(2.0_f32, if cur == Some(4) { HOT } else { alpha(Color32::WHITE, 0.8) })); p.rect_filled(Rect::from_center_size(q, vec2(13.0, 13.0)), 2.0, if cur == Some(4) { HOT } else { Color32::WHITE }); see(4, seg_dist(ms, c, q)); } _ => return false }
        if self.grab.is_none() { self.hot = near.map(|n| n.0).filter(|_| r.contains_pointer()); } if self.hot.is_some() { ui.ctx().set_cursor_icon(CursorIcon::Grab); }
        let ang = |q: Pos2| (q - c).angle(); if r.drag_started_by(PointerButton::Primary) { if let (Some(h), Some(m)) = (self.hot, ui.input(|i| i.pointer.press_origin())) { self.grab = Some(Grab { h, m0: m, v0: match tool { Tool::Move => d.pos.as_deref().copied().unwrap_or_default(), Tool::Scale => d.assi.as_deref().copied().unwrap_or_else(|| Vec3::splat(d.scale.as_deref().copied().unwrap_or(1.0))), _ => Vec3::ZERO }, q0: d.rot.as_deref().map_or(Quat::IDENTITY, |v| fucina_core::mesh::euler(*v)), a0: ang(m) }); } }
        let Some(g) = self.grab else { return false }; if !ui.input(|i| i.pointer.primary_down()) { self.grab = None; return false; } let mv = ms - g.m0; if mv.length() < 0.5 { return false; }
        match tool {
            Tool::Move => { let Some(pos) = d.pos else { return false }; let mut n = if g.h < 3 { let i = g.h as usize; let Some(q) = e.s(o + ax[i] * ln) else { return false }; let s = q - c; let w = mv.dot(s) / s.length_sq().max(1.0) * ln; g.v0 + Vec3::AXES[i] * (w / d.base.transform_vector3(Vec3::AXES[i]).length().max(1e-4)) } else { let k = e.ppu(o); g.v0 + d.base.inverse().transform_vector3(e.right() * (mv.x / k) - e.up * (mv.y / k)) }; if snap { n = (n * 2.0).round() / 2.0; } else { n = (n * 1000.0).round() / 1000.0; } let ch = *pos != n; *pos = n; ch }
            Tool::Rotate => { let Some(rot) = d.rot else { return false }; let i = g.h as usize; if i > 2 { return false; } let mut a = ang(ms) - g.a0; if ax[i].dot(e.fwd) < 0.0 { a = -a; } if snap { let st = 15f32.to_radians(); a = (a / st).round() * st; } let n = to_euler(Quat::from_axis_angle(Vec3::AXES[i], a) * g.q0); let n = (n * 100.0).round() / 100.0; let ch = *rot != n; *rot = n; p.text(c + vec2(0.0, -92.0), Align2::CENTER_CENTER, format!("{:.0}°", (a.to_degrees() + 540.0).rem_euclid(360.0) - 180.0), semi(13.0), HOT); ch }
            Tool::Scale if d.assi.is_some() => { let sc = d.assi.unwrap(); let giro = |x: f32| if snap { (x * 4.0).round() / 4.0 } else { (x * 1000.0).round() / 1000.0 }; let mut n = g.v0; if g.h < 3 { let i = g.h as usize; let Some(q) = e.s(o + ax[i] * ln) else { return false }; let s = q - c; n[i] = giro(g.v0[i] * (1.0 + mv.dot(s) / s.length_sq().max(1.0))); } else { let k = (1.0 + (mv.x - mv.y) * 0.007).max(0.0); n = (g.v0 * k).map(giro); } let ch = *sc != n; *sc = n; p.text(c + vec2(0.0, -96.0), Align2::CENTER_CENTER, if g.h < 3 { format!("{:.0}%", n[g.h as usize] * 100.0) } else { format!("{:.0}%", n.x * 100.0) }, semi(13.0), HOT); ch }
            Tool::Scale => { let Some(sc) = d.scale else { return false }; let mut n = (g.v0.x * (1.0 + (mv.x - mv.y) * 0.007)).max(0.01); if snap { n = (n * 4.0).round() / 4.0; } let ch = *sc != n; *sc = (n * 1000.0).round() / 1000.0; ch }
        }
    }
}
/// Punti trascinabili nel piano della camera (estremi di beam, fulmini, scie).
#[derive(Default)]
pub struct Dots { grab: Option<(usize, Pos2, Vec3)>, pub hot: bool }
impl Dots { pub fn busy(&self) -> bool { self.grab.is_some() } pub fn show(&mut self, ui: &Ui, r: &Response, e: &Eye, base: Mat4, pts: &mut [(&str, Vec3)]) -> Option<usize> { let p = ui.painter().with_clip_rect(e.rect); let ms = ui.input(|i| i.pointer.latest_pos()).unwrap_or(pos2(-1e4, -1e4)); let sc: Vec<Option<Pos2>> = pts.iter().map(|q| e.s(base.transform_point3(q.1))).collect(); if let (Some(Some(a)), Some(Some(b))) = (sc.first(), sc.get(1)) { p.add(Shape::dashed_line(&[*a, *b], Stroke::new(1.0_f32, alpha(HOT, 0.6)), 5.0, 4.0)); } let hot = sc.iter().position(|q| q.is_some_and(|q| q.distance(ms) < 11.0)).filter(|_| r.contains_pointer()); self.hot = hot.is_some(); for (i, q) in sc.iter().enumerate() { if let Some(q) = q { let on = hot == Some(i) || self.grab.is_some_and(|g| g.0 == i); p.circle(*q, if on { 7.0 } else { 5.5 }, if on { HOT } else { alpha(HOT, 0.75) }, Stroke::new(1.5_f32, BG0)); p.text(*q + vec2(10.0, -8.0), Align2::LEFT_CENTER, pts[i].0, med(11.0), TEXT); } }
    if r.drag_started_by(PointerButton::Primary) { if let (Some(i), Some(m)) = (hot, ui.input(|i| i.pointer.press_origin())) { self.grab = Some((i, m, pts[i].1)); } } let (i, m0, v0) = self.grab?; if !ui.input(|i| i.pointer.primary_down()) { self.grab = None; return None; } let k = e.ppu(base.transform_point3(v0)); let d = ms - m0; let n = v0 + base.inverse().transform_vector3(e.right() * (d.x / k) - e.up * (d.y / k)); let n = (n * 100.0).round() / 100.0; if pts[i].1 != n { pts[i].1 = n; Some(i) } else { None } } }

/// Bussola degli assi in un angolo del viewport.
pub fn compass(ui: &Ui, e: &Eye) { let c = e.rect.right_top() + vec2(-38.0, 40.0); let p = ui.painter(); let mut v: Vec<(f32, Vec2, usize, bool)> = vec![]; for i in 0..3 { for s in [1.0, -1.0] { let a = Vec3::AXES[i] * s; v.push((a.dot(e.fwd), vec2(a.dot(e.right()), -a.dot(e.up)) * 21.0, i, s > 0.0)); } } v.sort_by(|a, b| b.0.total_cmp(&a.0)); for (_, d, i, pos) in v { let q = c + d; if pos { p.line_segment([c, q], Stroke::new(2.0_f32, AX[i])); p.circle_filled(q, 7.0, AX[i]); p.text(q, Align2::CENTER_CENTER, ["X", "Y", "Z"][i], semi(9.0), BG0); } else { p.circle(q, 4.0, BG1, Stroke::new(1.3_f32, alpha(AX[i], 0.7))); } } }
