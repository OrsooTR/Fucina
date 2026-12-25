//! Ritocchi su un effetto intero: ingrandire, accelerare, cambiare colori. Valgono per qualunque effetto, non solo per quelli della libreria.
use super::*;

/// Applica `f` al valore fermo e a tutte le chiavi di un parametro già impostato o al suo valore di partenza.
fn tocca(p: &mut Props, n: &str, f: &dyn Fn(&mut Value)) { if p.spec().param(n).is_none() { return; } let mut x = p.g(n).clone(); f(&mut x.v); for k in &mut x.keys { f(&mut k.v); } if x != *p.g(n) { p.p.insert(n.into(), x); } }
fn per(p: &mut Props, nomi: &[&str], k: f32) { let (lo, hi) = (f32::MIN, f32::MAX); for n in nomi { let lim = p.spec().param(n).map_or((lo, hi), |s| if s.max > s.min { (s.min, s.max) } else { (lo, hi) }); tocca(p, n, &|v| match v { Value::F(x) => *x = (*x * k).clamp(lim.0, lim.1), Value::V2(x) => *x = (*x * k).clamp(glam::Vec2::splat(lim.0), glam::Vec2::splat(lim.1)), Value::V3(x) => *x = (*x * k).clamp(glam::Vec3::splat(lim.0), glam::Vec3::splat(lim.1)), Value::N(s) => for q in &mut s.pts { q[1] = (q[1] * k).clamp(lim.0, lim.1); q[2] *= k; }, _ => {} }); } }

/// Ingrandisce o rimpicciolisce tutto l'effetto attorno all'origine.
pub fn scala(e: &mut Effect, k: f32) {
    if (k - 1.0).abs() < 1e-4 { return; }
    for l in &mut e.layers { let agganciato = !matches!(l.props.s("attach"), "" | "world" | "root"); let p = &mut l.props; match p.kind.as_str() {
        "emitter" => per(p, &["pos", "size", "Speed", "Acceleration", "Size"], k), "mesh" => per(p, &["pos", "grow", "copy_pos"], k), "beam" => per(p, &["pos", "p0", "p1", "CurveSize0", "CurveSize1", "Width0", "Width1", "TextureLength"], k),
        "lightning" => per(p, &["pos", "p0", "p1", "jitter", "width", "glow_width"], k), "trail" => if !agganciato { per(p, &["pos", "a0", "a1"], k) }, "light" => per(p, &["pos", "Range"], k), "debris" => per(p, &["pos", "Speed", "size", "radius", "gravity"], k), "crater" => per(p, &["pos", "radius", "block"], k), "camera" => per(p, &["shake"], k.sqrt()), _ => per(p, &["pos"], k) } }
}
/// Accelera (k > 1) o rallenta (k < 1) tutto l'effetto.
pub fn tempo(e: &mut Effect, k: f32) {
    if (k - 1.0).abs() < 1e-4 { return; } let i = 1.0 / k; e.dur *= i;
    for l in &mut e.layers { l.start *= i; l.dur *= i; let p = &mut l.props; for x in p.p.values_mut() { for q in &mut x.keys { q.t *= i; } } match p.kind.as_str() {
        "emitter" => { per(p, &["Lifetime", "burst_interval"], i); per(p, &["Speed", "Drag", "RotSpeed", "Rate", "FlipbookFramerate"], k); per(p, &["Acceleration"], k * k); } "mesh" => { per(p, &["spin", "uv_scroll", "flip_fps"], k); per(p, &["copy_delay"], i); } "beam" => per(p, &["TextureSpeed"], k), "lightning" => per(p, &["refresh"], k), "trail" => per(p, &["Lifetime"], i),
        "debris" => { per(p, &["Speed", "spin", "Drag"], k); per(p, &["gravity"], k * k); per(p, &["life"], i); } "camera" => per(p, &["decay"], k), "afterimage" => per(p, &["interval", "life"], i), "rig" => per(p, &["speed"], k), _ => {} } }
}
/// Dà una tavolozza nuova a un colore, tenendone la luminosità. I grigi (fumo, polvere, pietra) restano com'erano.
fn colora(c: glam::Vec3, p: Pal, grigi: bool) -> glam::Vec3 {
    let (hi, lo) = (c.max_element(), c.min_element()); let sat = if hi > 1e-3 { (hi - lo) / hi } else { 0.0 }; let l = c.dot(glam::Vec3::new(0.3, 0.5, 0.2)); if !grigi && sat < 0.16 && l < 0.93 && l > 0.02 { return c; }
    let t = [(0.0, p.ink), (0.42, p.body), (0.74, p.light), (1.0, p.core)]; let k = t.windows(2).position(|w| l <= w[1].0).unwrap_or(2); let u = ((l - t[k].0) / (t[k + 1].0 - t[k].0)).clamp(0.0, 1.0); hex(t[k].1).lerp(hex(t[k + 1].1), u)
}
fn colora_props(q: &mut Props, p: Pal) { let nomi: Vec<&'static str> = q.spec().params.iter().filter(|s| matches!(s.kind, crate::schema::Kind::Color | crate::schema::Kind::Gradient)).map(|s| s.name).collect(); let tav = ["inchiostro", "corpo", "chiaro", "nucleo"]; let intera = tav.iter().all(|n| q.spec().param(n).is_some_and(|s| matches!(s.kind, crate::schema::Kind::Color))); for n in nomi { if intera { if let Some(i) = tav.iter().position(|t| *t == n) { q.set(n, hex([p.ink, p.body, p.light, p.core][i])); continue; } } if q.p.contains_key(n) { tocca(q, n, &|v| match v { Value::V3(c) => *c = colora(*c, p, false), Value::C(s) => for k in &mut s.pts { let c = colora(glam::vec3(k[1], k[2], k[3]), p, false); *k = [k[0], c.x, c.y, c.z]; }, _ => {} }); } } }
/// Ricolora un effetto con tutte le texture e le mesh che usa. Il fumo e la polvere grigi non cambiano.
pub fn ricolora(pr: &mut Project, effetto: &str, p: Pal) -> bool {
    let Some(e) = pr.effects.iter_mut().find(|e| e.id == effetto) else { return false }; let mut usati: Vec<(&'static str, String)> = vec![];
    for l in &mut e.layers { for s in &l.props.spec().params { if let crate::schema::Kind::Asset(k) = s.kind { let v = l.props.s(s.name).to_string(); if !v.is_empty() { usati.push((k, v)); } } } colora_props(&mut l.props, p); }
    for g in &mut pr.graphs { if usati.iter().any(|u| u.0 == "graph" && u.1 == g.id) { for n in &mut g.nodes { colora_props(&mut n.props, p); } } } for m in &mut pr.meshes { if usati.iter().any(|u| u.0 == "mesh" && u.1 == m.id) { colora_props(&mut m.gen, p); } } true
}
/// Ricolora una sola texture o una sola mesh.
pub fn ricolora_risorsa(pr: &mut Project, tipo: &str, id: &str, p: Pal) -> bool { match tipo { "graph" => if let Some(g) = pr.graph_mut(id) { for n in &mut g.nodes { colora_props(&mut n.props, p); } true } else { false }, "mesh" => if let Some(m) = pr.mesh_mut(id) { colora_props(&mut m.gen, p); true } else { false }, "effect" => ricolora(pr, id, p), _ => false } }
