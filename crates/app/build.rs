//! Aggiunge icona e informazioni di versione all'eseguibile Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/fucina.rc"); println!("cargo:rerun-if-changed=assets/icona.ico"); if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("fucina_res.o"); let tool = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    match std::process::Command::new(tool).current_dir("assets").args(["fucina.rc", "-O", "coff", "-o"]).arg(&out).status() { Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", out.display()), _ => println!("cargo:warning=windres non trovato: l'exe non avra' l'icona") }
}
