//! Riga di comando e server MCP di Fucina. Parla con l'app aperta; se è chiusa la avvia.
use base64::Engine;
use serde_json::{json, Value as J};
use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const HELP: &str = "fucina-cli mcp [--headless]                 server MCP su stdio (per Claude)
fucina-cli call <strumento> [json|@file|-]   esegue uno strumento e stampa il risultato
      --out <cartella>                       dove salvare le immagini (predefinita: cartella corrente)
      --headless                             se l'app è chiusa la avvia senza finestra
fucina-cli tools                             elenco degli strumenti
fucina-cli quit                              chiude l'app avviata senza finestra";

fn home() -> PathBuf { if let Ok(d) = std::env::var("FUCINA_HOME") { return d.into(); } let b = if cfg!(windows) { std::env::var("APPDATA").map(PathBuf::from).ok() } else { std::env::var("HOME").map(|h| PathBuf::from(h).join(".config")).ok() }; b.unwrap_or_else(|| ".".into()).join("Fucina") }
fn config() -> Option<(u16, String)> { let j: J = serde_json::from_str(&std::fs::read_to_string(home().join("config.json")).ok()?).ok()?; Some((j["port"].as_u64()? as u16, j["token"].as_str()?.to_string())) }
fn post(path: &str, body: &J) -> Result<Option<J>, String> {
    let (port, tok) = config().ok_or("Fucina non è ancora stata avviata su questo PC")?; let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(800)).map_err(|_| "chiusa".to_string())?; let _ = s.set_read_timeout(Some(Duration::from_secs(900)));
    let b = body.to_string(); let e = |e: std::io::Error| format!("collegamento interrotto: {e}"); s.write_all(format!("POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Fucina: {tok}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).as_bytes()).map_err(e)?; s.write_all(b.as_bytes()).map_err(e)?;
    let mut o = vec![]; s.read_to_end(&mut o).map_err(e)?; let i = o.windows(4).position(|w| w == b"\r\n\r\n").ok_or("risposta illeggibile")?; let code: u16 = String::from_utf8_lossy(&o[..i]).split_whitespace().nth(1).and_then(|x| x.parse().ok()).unwrap_or(0); let t = &o[i + 4..]; if code == 202 { return Ok(None); } if code != 200 { return Err(format!("Fucina risponde {code}: {}", String::from_utf8_lossy(t))); } serde_json::from_slice(t).map(Some).map_err(|e| e.to_string())
}
/// Come post, ma se l'app è chiusa la apre e aspetta che sia pronta.
/// I canali con cui Claude parla a questo programma non devono passare all'app aperta in sottofondo: resterebbero aperti anche dopo la fine.
#[cfg(windows)]
fn non_ereditare() {
    #[link(name = "kernel32")] unsafe extern "system" { fn GetStdHandle(n: u32) -> isize; fn SetHandleInformation(h: isize, maschera: u32, valori: u32) -> i32; }
    for n in [-10i32, -11, -12] { unsafe { let h = GetStdHandle(n as u32); if h != 0 && h != -1 { SetHandleInformation(h, 1, 0); } } }
}
#[cfg(not(windows))]
fn non_ereditare() {}

fn ask(path: &str, body: &J, headless: bool) -> Result<Option<J>, String> {
    match post(path, body) { Err(e) if e == "chiusa" || config().is_none() => {} r => return r }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(if cfg!(windows) { "fucina.exe" } else { "fucina" }); let mut c = std::process::Command::new(&exe); if headless { c.arg("--headless"); } c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()); non_ereditare(); c.spawn().map_err(|e| format!("non riesco ad aprire {}: {e}", exe.display()))?;
    let t = Instant::now(); while t.elapsed().as_secs() < 60 { std::thread::sleep(Duration::from_millis(300)); match post("/api/project", &json!({})) { Ok(_) => return post(path, body), Err(_) => continue } } Err("Fucina non si è avviata entro un minuto".into())
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect(); let mut take = |f: &str| a.iter().position(|x| x == f).map(|i| { a.remove(i); i }); let headless = take("--headless").is_some(); let out = take("--out").map(|i| if i < a.len() { PathBuf::from(a.remove(i)) } else { ".".into() }).unwrap_or_else(|| ".".into());
    let r = match a.first().map(|s| s.as_str()) { Some("mcp") => mcp(headless), Some("tools") => ask("/mcp", &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), headless).map(|r| { for t in r.unwrap_or_default()["result"]["tools"].as_array().cloned().unwrap_or_default() { println!("{:<10} {}", t["name"].as_str().unwrap_or(""), t["description"].as_str().unwrap_or("")); } }), Some("quit") => post("/api/quit", &json!({})).map(|_| ()), Some("call") if a.len() > 1 => call(&a[1], a.get(2).map(|s| s.as_str()), &out, headless), _ => { println!("{HELP}"); Ok(()) } };
    if let Err(e) = r { eprintln!("{e}"); std::process::exit(1); }
}
fn call(tool: &str, arg: Option<&str>, out: &std::path::Path, headless: bool) -> Result<(), String> {
    let s = match arg { None => "{}".into(), Some("-") => { let mut s = String::new(); std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?; s } Some(x) if x.starts_with('@') => std::fs::read_to_string(&x[1..]).map_err(|e| format!("{}: {e}", &x[1..]))?, Some(x) => x.into() }; let j: J = serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| format!("JSON non valido: {e}"))?;
    let r = ask(&format!("/api/{tool}"), &j, headless)?.unwrap_or_default(); if r["ok"].as_bool() != Some(true) { return Err(r["error"].as_str().unwrap_or("errore").into()); }
    match &r["result"] { J::String(s) => println!("{s}"), x => println!("{}", serde_json::to_string_pretty(x).unwrap()) } let _ = std::fs::create_dir_all(out); for (i, m) in r["images"].as_array().cloned().unwrap_or_default().iter().enumerate() { let f = out.join(if i == 0 { format!("{tool}.png") } else { format!("{tool}_{i}.png") }); std::fs::write(&f, base64::engine::general_purpose::STANDARD.decode(m.as_str().unwrap_or("")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; println!("immagine: {}", f.display()); } Ok(())
}
fn mcp(headless: bool) -> Result<(), String> {
    let mut so = std::io::stdout(); for l in std::io::stdin().lock().lines() { let l = l.map_err(|e| e.to_string())?; if l.trim().is_empty() { continue; } let Ok(m) = serde_json::from_str::<J>(&l) else { continue }; let id = m.get("id").cloned();
        // le richieste di apertura rispondono anche ad app chiusa: Fucina si apre solo quando serve davvero
        let r = match m["method"].as_str() { Some("initialize") => Some(json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "fucina", "title": "Fucina", "version": env!("CARGO_PKG_VERSION")}, "instructions": "Fucina: editor 3D di VFX e animazioni per Roblox. Leggi `guide`, poi `project`; modifica con `edit`, guarda con `look`, controlla con `check`, manda in Studio con `studio`."}})), Some("ping") => Some(json!({"jsonrpc": "2.0", "id": id, "result": {}})), Some(x) if x.starts_with("notifications/") => None, _ => match ask("/mcp", &m, headless) { Ok(r) => r, Err(e) => id.map(|i| json!({"jsonrpc": "2.0", "id": i, "error": {"code": -32000, "message": e}})) } };
        if let Some(r) = r { writeln!(so, "{r}").and_then(|_| so.flush()).map_err(|e| e.to_string())?; } } Ok(())
}
