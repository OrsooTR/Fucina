//! Simulatore di fluidi 3D su GPU: fumo, calore, combustibile, combustione con espansione, vorticità, pressione.
use crate::gpu::*;
use crate::tex::hash_json;
use fucina_core::project::SimAsset;
use fucina_core::schema::Props;
use fucina_core::value::*;
use glam::*;
use std::collections::HashMap;
use std::sync::Arc;

struct T3 { v: wgpu::TextureView }
pub struct Sim { n: [u32; 3], vel: [T3; 2], dye: [T3; 3], prs: [T3; 2], div: T3, curl: T3, lit: T3, pub time: f32, pub frame: u32 }
pub struct Baked { pub hash: u64, pub frames: Vec<Arc<Tex>>, pub fps: f32, sim: Option<Sim>, total: u32, warm: u32 }
pub struct FluidEngine { g: Gpu, p: HashMap<&'static str, wgpu::ComputePipeline>, smp: wgpu::Sampler, fire: HashMap<u64, Arc<Tex>>, pub baked: HashMap<String, Baked>, pub live: Option<(String, u64, Sim, Tex)> }

impl FluidEngine {
    pub fn new(g: &Gpu) -> Self {
        let mut p = HashMap::new(); for e in ["forces", "curl", "vort", "diverg", "jacobi", "project", "advect", "correct"] { p.insert(e, g.compute(include_str!("fluid.wgsl"), e, None).unwrap()); } for e in ["shade", "render"] { p.insert(e, g.compute(include_str!("fluid_render.wgsl"), e, None).unwrap()); }
        let smp = g.dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }); FluidEngine { g: g.clone(), p, smp, fire: HashMap::new(), baked: HashMap::new(), live: None }
    }
    fn t3(&self, n: [u32; 3], f: wgpu::TextureFormat) -> T3 { let t = self.g.dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: n[0], height: n[1], depth_or_array_layers: n[2] }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format: f, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING, view_formats: &[] }); T3 { v: t.create_view(&Default::default()) } }
    pub fn create(&self, a: &SimAsset) -> Sim { let r: u32 = a.props.s("res").parse().unwrap_or(96); let n = [r, ((r as f32 * a.props.f("aspect", 0.0)) as u32).clamp(8, 400) / 4 * 4, r]; let (h, s) = (wgpu::TextureFormat::Rgba16Float, wgpu::TextureFormat::R32Float); let l = [r / 2, n[1] / 2, r / 2]; Sim { n, vel: [self.t3(n, h), self.t3(n, h)], dye: [self.t3(n, h), self.t3(n, h), self.t3(n, h)], prs: [self.t3(n, s), self.t3(n, s)], div: self.t3(n, s), curl: self.t3(n, h), lit: self.t3(l, h), time: 0.0, frame: 0 } }
    fn go(&self, c: &mut wgpu::ComputePass, p: &'static str, e: &[(u32, wgpu::BindingResource)], n: [u32; 3], wg: u32) { let pl = &self.p[p]; let en: Vec<_> = e.iter().map(|(b, r)| wgpu::BindGroupEntry { binding: *b, resource: r.clone() }).collect(); let bg = self.g.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pl.get_bind_group_layout(0), entries: &en }); c.set_pipeline(pl); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(n[0].div_ceil(wg), n[1].div_ceil(wg), n[2].div_ceil(if n[2] == 1 { 1 } else { wg })); }
    /// Avanza la simulazione di un fotogramma.
    pub fn step(&self, s: &mut Sim, a: &SimAsset, enc: &mut wgpu::CommandEncoder) {
        let p = &a.props; let sub = p.i("substeps", 0.0).clamp(1, 8); let dt = 1.0 / p.f("fps", 0.0).max(1.0) / sub as f32; use wgpu::BindingResource::{Sampler, TextureView as V}; let shapes = ["sphere", "disc", "ring", "box", "line", "cone", "points"];
        for _ in 0..sub {
            let t = s.time; let g = |n: &str| p.f(n, t); let mut u = vec![[s.n[0] as f32, s.n[1] as f32, s.n[2] as f32, dt], [t, g("turb_scale"), g("turb_speed"), 0.0], [g("buoyancy"), g("weight"), g("turbulence"), g("vel_damp")], [g("smoke_fade"), g("cooling"), g("burn"), g("burn_heat")], [g("burn_smoke"), g("expansion"), p.b("floor", t) as u8 as f32, p.b("open_top", t) as u8 as f32]]; let w = p.v3("wind", t); u.push([w.x, w.y, w.z, g("vorticity")]); let mut k = 0;
            for q in a.sources.iter().take(12) { let lt = t - q.f("start", 0.0); let d = q.f("dur", 0.0); if lt < 0.0 || lt > d { continue; } let st = q.n("strength", 0.0).at((lt / d.min(20.0)).clamp(0.0, 1.0)); if st <= 0.0 { continue; } let v = |n: &str| q.f(n, lt); let (ps, dr) = (q.v3("pos", lt), q.v3("dir", lt).normalize_or(Vec3::Y)); let sh = shapes.iter().position(|x| *x == q.s("shape")).unwrap_or(0); u.extend([[ps.x, ps.y, ps.z, v("radius")], [dr.x, dr.y, dr.z, v("thickness")], [sh as f32, v("noise"), v("noise_scale"), st], [v("smoke"), v("heat"), v("fuel"), v("push")], [v("blast"), v("swirl"), v("seed"), v("points")]]); k += 1; }
            u[1][3] = k as f32; u.resize(6 + 12 * 5, [0.0; 4]); let ub = self.g.uni(&u); let ub = || ub.as_entire_binding(); let mut c = enc.begin_compute_pass(&Default::default()); let n = s.n;
            self.go(&mut c, "forces", &[(0, ub()), (2, V(&s.vel[0].v)), (3, V(&s.dye[0].v)), (6, V(&s.vel[1].v)), (7, V(&s.dye[1].v))], n, 4); s.vel.swap(0, 1); s.dye.swap(0, 1);
            if p.f("vorticity", t) > 0.0 { self.go(&mut c, "curl", &[(0, ub()), (2, V(&s.vel[0].v)), (6, V(&s.curl.v))], n, 4); self.go(&mut c, "vort", &[(0, ub()), (2, V(&s.vel[0].v)), (4, V(&s.curl.v)), (6, V(&s.vel[1].v))], n, 4); s.vel.swap(0, 1); }
            self.go(&mut c, "diverg", &[(0, ub()), (2, V(&s.vel[0].v)), (3, V(&s.dye[0].v)), (8, V(&s.div.v))], n, 4); for _ in 0..p.i("iterations", 0.0).clamp(4, 120) { self.go(&mut c, "jacobi", &[(0, ub()), (4, V(&s.div.v)), (5, V(&s.prs[0].v)), (8, V(&s.prs[1].v))], n, 4); s.prs.swap(0, 1); }
            self.go(&mut c, "project", &[(0, ub()), (2, V(&s.vel[0].v)), (5, V(&s.prs[0].v)), (6, V(&s.vel[1].v))], n, 4); s.vel.swap(0, 1);
            self.go(&mut c, "advect", &[(0, ub()), (1, Sampler(&self.smp)), (2, V(&s.vel[0].v)), (3, V(&s.dye[0].v)), (6, V(&s.vel[1].v)), (7, V(&s.dye[2].v))], n, 4); self.go(&mut c, "correct", &[(0, ub()), (1, Sampler(&self.smp)), (2, V(&s.vel[0].v)), (3, V(&s.dye[0].v)), (4, V(&s.dye[2].v)), (7, V(&s.dye[1].v))], n, 4); s.vel.swap(0, 1); s.dye.swap(0, 1); s.time += dt;
        }
        s.frame += 1;
    }
    fn fire(&mut self, p: &Props) -> Arc<Tex> { let c = p.c("fire", 0.0); let k = hash_json(&Param::from(c.clone())); if let Some(t) = self.fire.get(&k) { return t.clone(); } let mut d = vec![0u16; 256 * 4]; for x in 0..256 { let v = c.at(x as f32 / 255.0); for i in 0..3 { d[x * 4 + i] = f16(v[i]); } d[x * 4 + 3] = f16(1.0); } let t = self.g.target(256, 1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST); self.g.q.write_texture(t.tex.as_image_copy(), bytemuck::cast_slice(&d), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(2048), rows_per_image: None }, wgpu::Extent3d { width: 256, height: 1, depth_or_array_layers: 1 }); let t = Arc::new(t); self.fire.insert(k, t.clone()); t }
    pub fn render(&mut self, s: &Sim, a: &SimAsset, enc: &mut wgpu::CommandEncoder, out: &Tex, cam: Option<(f32, f32, f32)>) {
        let p = &a.props; let t = s.time; let (yaw, pitch, zoom) = cam.unwrap_or((p.f("yaw", t), p.f("pitch", t), p.f("zoom", t))); let q = Quat::from_rotation_y(-yaw.to_radians()) * Quat::from_rotation_x(-pitch.to_radians()); let (x, y, z) = (q * Vec3::X, q * Vec3::Y, q * Vec3::NEG_Z); let asp = s.n[1] as f32 / s.n[0] as f32; let l = p.v2("light", t); let ld = Quat::from_rotation_y(-l.y.to_radians()) * Quat::from_rotation_x(l.x.to_radians()) * Vec3::NEG_Z; let ld = vec3(ld.x, ld.y.abs().max(0.05), ld.z).normalize(); let (sc, sh) = (p.v3("smoke_color", t), p.v3("shadow_color", t)); let v = |a: Vec3, w: f32| [a.x, a.y, a.z, w];
        let u = [[s.n[0] as f32, s.n[1] as f32, s.n[2] as f32, 0.0], [asp.max(1.0) / zoom.max(0.05), asp * p.f("center", t), p.b("ortho", t) as u8 as f32, 0.0], v(x, 0.0), v(y, 0.0), v(z, 0.0), v(ld, p.f("light_gain", t)), v(sc, p.f("ambient", t)), v(sh, 0.0), [p.f("density", t) * 6.0, p.f("shadow", t), p.f("fire_gain", t), p.f("fire_low", t)]]; let ub = self.g.uni(&u); let fire = self.fire(p); use wgpu::BindingResource::{Sampler, TextureView as V}; let mut c = enc.begin_compute_pass(&Default::default());
        self.go(&mut c, "shade", &[(0, ub.as_entire_binding()), (1, Sampler(&self.smp)), (2, V(&s.dye[0].v)), (5, V(&s.lit.v))], [s.n[0] / 2, s.n[1] / 2, s.n[2] / 2], 4); self.go(&mut c, "render", &[(0, ub.as_entire_binding()), (1, Sampler(&self.smp)), (2, V(&s.dye[0].v)), (3, V(&s.lit.v)), (4, V(&fire.view)), (6, V(&out.view))], [out.w, out.h, 1], 8);
    }
    fn target(&self, s: u32) -> Tex { self.g.target(s, s, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC) }
    pub fn is_ready(&self, a: &SimAsset) -> bool { self.baked.get(&a.id).is_some_and(|b| b.hash == hash_json(a) && b.sim.is_none()) }
    /// Avanza il bake di `n` fotogrammi. Restituisce il progresso 0..1.
    pub fn bake_some(&mut self, a: &SimAsset, n: u32) -> f32 {
        let h = hash_json(a); if self.baked.get(&a.id).map_or(true, |b| b.hash != h) { let sim = self.create(a); self.baked.insert(a.id.clone(), Baked { hash: h, frames: vec![], fps: a.props.f("fps", 0.0), sim: Some(sim), total: a.props.i("frames", 0.0).clamp(4, 128) as u32, warm: a.props.i("warmup", 0.0).max(0) as u32 }); }
        let mut b = self.baked.remove(&a.id).unwrap(); if let Some(mut s) = b.sim.take() { for _ in 0..n { let mut enc = self.g.enc(); self.step(&mut s, a, &mut enc); if s.frame > b.warm { let t = self.target(256); self.render(&s, a, &mut enc, &t, None); b.frames.push(Arc::new(t)); } self.g.q.submit([enc.finish()]); if self.g.soft { self.g.dev.poll(wgpu::Maintain::Wait); } if b.frames.len() as u32 >= b.total { break; } } if (b.frames.len() as u32) < b.total { b.sim = Some(s); } }
        let k = if b.sim.is_none() { 1.0 } else { (b.frames.len() as f32 / b.total as f32).min(0.999) }; self.baked.insert(a.id.clone(), b); k
    }
    pub fn frame(&self, id: &str, ph: f32, looped: bool) -> Option<(Arc<Tex>, Option<(Arc<Tex>, f32)>)> { let b = self.baked.get(id)?; let n = b.frames.len(); if n == 0 { return None; } if looped && n >= 4 { let l = n / 2; let i = ((ph * l as f32) as usize).min(l - 1); Some((b.frames[(i + l).min(n - 1)].clone(), Some((b.frames[i].clone(), ph)))) } else { Some((b.frames[((ph * (n - 1) as f32).round() as usize).min(n - 1)].clone(), None)) } }
    /// Simulazione dal vivo per il pannello Fluidi: riparte da sola quando cambia qualcosa o finisce.
    pub fn live_step(&mut self, a: &SimAsset, size: u32, cam: (f32, f32, f32), run: bool, restart: bool) -> &Tex {
        let h = hash_json(a); let end = a.props.i("frames", 0.0) + a.props.i("warmup", 0.0); let stale = self.live.as_ref().map_or(true, |l| l.0 != a.id || l.3.w != size || restart || l.2.frame as i32 > end + 10); let res = self.live.as_ref().is_some_and(|l| l.1 != h && { let r: u32 = a.props.s("res").parse().unwrap_or(96); l.2.n[0] != r });
        if stale || res { let s = self.create(a); let t = self.target(size); self.live = Some((a.id.clone(), h, s, t)); } let mut l = self.live.take().unwrap(); l.1 = h; let mut enc = self.g.enc(); if run { self.step(&mut l.2, a, &mut enc); } self.render(&l.2, a, &mut enc, &l.3, Some(cam)); self.g.q.submit([enc.finish()]); self.live = Some(l); &self.live.as_ref().unwrap().3
    }
}
