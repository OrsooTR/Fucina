//! Simulazioni di partenza.
use fucina_core::project::SimAsset;
use fucina_core::schema::Props;
use fucina_core::value::*;
pub const LIST: &[(&str, &str, &str)] = &[("fire", "Fuoco", "Fiamma continua, pronta per il ciclo"), ("blast", "Esplosione", "Palla di fuoco che diventa fumo"), ("smoke", "Fumo", "Colonna di fumo morbida"), ("ring", "Anello di fuoco", "Onda circolare a terra"), ("jet", "Getto", "Soffio di fuoco laterale"), ("swirl", "Vortice", "Fiamme che ruotano attorno a un asse"), ("poof", "Sbuffo", "Nuvoletta rapida per passi, scatti e atterraggi"), ("magic", "Energia", "Fluido luminoso senza fumo")];
pub fn make(k: &str, id: &str, name: &str) -> SimAsset {
    let mut p = Props::new("fluid"); let s = |v: Props| v; let src = Props::new("source"); let mut o = vec![];
    match k {
        "blast" => { p.set("frames", 64); p.set("cooling", 1.9); p.set("burn_smoke", 1.3); p.set("buoyancy", 1.1); p.set("vorticity", 0.8); o.push(s(src.with("shape", "sphere").with("pos", [0.0f32, 0.25, 0.0]).with("radius", 0.14).with("dur", 0.12).with("fuel", 6.0).with("heat", 4.0).with("smoke", 1.2).with("blast", 5.0).with("push", 0.4).with("noise", 1.1))); }
        "smoke" => { p.set("frames", 96); p.set("warmup", 30); p.set("smoke_fade", 0.35); p.set("fire_gain", 0.0); o.push(s(src.with("fuel", 0.0).with("heat", 0.9).with("smoke", 3.0).with("radius", 0.09).with("push", 0.9))); }
        "ring" => { p.set("aspect", 0.75); p.set("frames", 48); p.set("center", 0.35); o.push(s(src.with("shape", "ring").with("radius", 0.12).with("thickness", 0.04).with("dur", 0.14).with("fuel", 5.0).with("heat", 3.0).with("blast", 6.0).with("push", 0.2).with("smoke", 0.4))); }
        "jet" => { p.set("aspect", 0.75); p.set("frames", 64); p.set("warmup", 16); p.set("buoyancy", 0.4); p.set("yaw", 90.0); o.push(s(src.with("shape", "disc").with("pos", [0.0f32, 0.3, 0.42]).with("dir", [0.0f32, 0.05, -1.0]).with("radius", 0.05).with("push", 5.0).with("fuel", 3.0).with("heat", 2.0))); }
        "swirl" => { p.set("frames", 96); p.set("warmup", 40); p.set("vorticity", 0.9); o.push(s(src.with("shape", "ring").with("radius", 0.2).with("thickness", 0.06).with("swirl", 5.0).with("push", 1.8).with("fuel", 1.6))); }
        "poof" => { p.set("aspect", 0.75); p.set("frames", 36); p.set("fire_gain", 0.0); p.set("smoke_fade", 1.4); p.set("smoke_color", hex(0xe8e4dc)); p.set("center", 0.35); o.push(s(src.with("shape", "disc").with("radius", 0.12).with("dur", 0.09).with("fuel", 0.0).with("heat", 0.3).with("smoke", 6.0).with("blast", 4.0).with("push", 0.3))); }
        "magic" => { p.set("frames", 96); p.set("warmup", 40); p.set("fire", ColorSeq::of(&[(0.0, 0x000000), (0.2, 0x0a1a5c), (0.5, 0x2f7dff), (0.8, 0x86c8ff), (1.0, 0xf2fbff)])); p.set("burn_smoke", 0.0); p.set("density", 1.5); p.set("turbulence", 1.2); p.set("buoyancy", 0.9); o.push(s(src.with("shape", "points").with("points", 5).with("radius", 0.2).with("fuel", 1.4).with("noise", 1.0))); }
        _ => { p.set("frames", 96); p.set("warmup", 40); o.push(s(src.with("shape", "disc").with("radius", 0.13).with("fuel", 1.5).with("heat", 1.3))); }
    }
    SimAsset { id: id.into(), name: name.into(), props: p, sources: o }
}
