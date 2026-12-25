//! Fucina: editor 3D di VFX e animazioni per Roblox.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod blender; mod engine; mod fluid; mod gpu;
mod libreria; mod ops; mod registro; mod render; mod server; mod sims; mod state; mod tex; mod traccia; mod ui;
use std::sync::{Arc, Mutex};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let file = a.iter().find(|x| !x.starts_with("--")).cloned();
    registro::apri(); registro::identita();
    if a.iter().any(|x| x == "--headless") { if let Err(e) = headless(file) { registro::riga(&e); eprintln!("{e}"); std::process::exit(1); } return; }
    if let Err(e) = ui::run(file) {
        registro::riga(&e);
        // se un'interfaccia grafica non parte (driver vecchi o difettosi) riprova con l'altra prima di arrendersi
        let next = match std::env::var("WGPU_BACKEND").as_deref() { Err(_) => Some("vulkan"), Ok("vulkan") if cfg!(windows) => Some("dx12"), _ => None }; if let (Some(b), Ok(x)) = (next, std::env::current_exe()) { eprintln!("{e}\nriprovo con {b}"); if std::process::Command::new(x).args(std::env::args().skip(1)).env("WGPU_BACKEND", b).spawn().is_ok() { return; } } eprintln!("{e}"); let _ = rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Fucina").set_description(&e).show(); std::process::exit(1); }
}
/// Senza finestra: stesso motore e stesso server, per script, prove e computer senza schermo.
fn headless(file: Option<String>) -> Result<(), String> {
    let mut c = state::Core::new(engine::Engine::new(gpu::Gpu::headless()?)); if let Some(f) = file { c.open(std::path::Path::new(&f))?; }
    let c: state::Shared = Arc::new(Mutex::new(c)); let p = server::start(c.clone())?; println!("Fucina in ascolto su 127.0.0.1:{p}"); while !server::lock(&c).quit { std::thread::sleep(std::time::Duration::from_millis(100)); } Ok(())
}
