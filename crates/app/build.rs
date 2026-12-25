//! Aggiunge icona e informazioni di versione all'eseguibile Windows.
use std::{env, fs, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs"); println!("cargo:rerun-if-changed=assets/icona.ico"); if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let (qui, out, v) = (env::var("CARGO_MANIFEST_DIR").unwrap(), env::var("OUT_DIR").unwrap(), env::var("CARGO_PKG_VERSION").unwrap()); let n = v.split('.').chain(["0"]).collect::<Vec<_>>().join(","); let ico = Path::new(&qui).join("assets/icona.ico").display().to_string().replace('\\', "/");
    let rc = Path::new(&out).join("fucina.rc"); let o = Path::new(&out).join("fucina_res.o"); fs::write(&rc, format!(r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {n}
PRODUCTVERSION {n}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041004B0"
    BEGIN
      VALUE "FileDescription", "Fucina"
      VALUE "ProductName", "Fucina"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "fucina.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0410, 0x04B0
  END
END
"#)).unwrap();
    let tool = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    match Command::new(tool).arg(&rc).args(["-O", "coff", "-o"]).arg(&o).status() { Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", o.display()), _ => println!("cargo:warning=windres non trovato: l'exe non avra' l'icona") }
}
