//! Icona, versione e manifesto Windows dell'eseguibile.
use std::{env, fs, path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../app/assets/icona.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let (qui, out) = (env::var("CARGO_MANIFEST_DIR").unwrap(), env::var("OUT_DIR").unwrap());
    let out = Path::new(&out);
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let n = v.split('.').chain(["0"]).collect::<Vec<_>>().join(",");
    let via = |p: &Path| p.display().to_string().replace('\\', "/");
    fs::write(out.join("launcher.manifest"), include_str!("assets/launcher.manifest")).unwrap();
    fs::write(
        out.join("launcher.rc"),
        format!(
            r#"1 ICON "{ico}"
1 24 "{man}"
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
      VALUE "FileDescription", "Fucina Launcher"
      VALUE "ProductName", "Fucina"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "Fucina Launcher.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0410, 0x04B0
  END
END
"#,
            ico = via(&Path::new(&qui).join("../app/assets/icona.ico")),
            man = via(&out.join("launcher.manifest")),
        ),
    )
    .unwrap();
    let o = out.join("launcher.o");
    let strumento = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    match Command::new(strumento).arg(out.join("launcher.rc")).args(["-O", "coff", "-o"]).arg(&o).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", o.display()),
        _ => println!("cargo:warning=windres non trovato: il launcher non avrà icona né versione"),
    }
}
