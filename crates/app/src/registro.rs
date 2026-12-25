//! `registro.txt` nella cartella delle impostazioni: cosa è successo in questa sessione, utile quando qualcosa non parte.
use crate::state::config_dir;
use std::io::Write;
use std::path::PathBuf;

pub fn file() -> PathBuf { config_dir().join("registro.txt") }

/// Comincia un registro nuovo; quello della volta scorsa resta come `registro-precedente.txt`.
pub fn apri() {
    let _ = std::fs::create_dir_all(config_dir()); let _ = std::fs::rename(file(), config_dir().join("registro-precedente.txt"));
    riga(&format!("Fucina {} su {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::var("WGPU_BACKEND").map(|b| format!("(grafica: {b})")).unwrap_or_default()));
    let prima = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| { riga(&format!("ERRORE INTERNO: {p}\n{}", std::backtrace::Backtrace::force_capture())); prima(p); }));
}
pub fn riga(s: &str) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86400;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file()) { let _ = writeln!(f, "{:02}:{:02}:{:02}  {s}", t / 3600, t / 60 % 60, t % 60); }
}

/// Apre un file, una cartella o un indirizzo con il programma predefinito.
pub fn mostra(cosa: &str) {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        extern "system" { fn ShellExecuteW(h: isize, op: *const u16, f: *const u16, p: *const u16, d: *const u16, s: i32) -> isize; }
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); let (o, c) = (w("open"), w(cosa)); unsafe { ShellExecuteW(0, o.as_ptr(), c.as_ptr(), std::ptr::null(), std::ptr::null(), 1); }
    }
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(cosa).spawn();
}
/// Stessa identità del launcher sulla barra delle applicazioni: fissare l'app fissa il collegamento che la aggiorna.
pub fn identita() {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        extern "system" { fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32; }
        let w: Vec<u16> = "OrsooTR.Fucina".encode_utf16().chain([0]).collect(); unsafe { SetCurrentProcessExplicitAppUserModelID(w.as_ptr()); }
    }
}
/// Il launcher installato accanto all'app, se c'è.
pub fn launcher() -> Option<PathBuf> { let p = std::env::current_exe().ok()?.with_file_name("Fucina Launcher.exe"); p.exists().then_some(p) }
