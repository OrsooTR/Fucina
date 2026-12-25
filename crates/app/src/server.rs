//! Server locale su 127.0.0.1: ponte con Studio, API per la riga di comando, MCP per Claude.
use crate::{ops, state::*};
use serde_json::{json, Value as J};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY: usize = 160 << 20;
const MCP_NOTE: &str = "Fucina: editor 3D di VFX e animazioni per Roblox. Leggi prima `guide`, poi `project`. Modifica con `edit`, guarda sempre il risultato con `look`, controlla con `check`, manda in Studio con `studio`.";

pub fn lock(c: &Shared) -> MutexGuard<'_, Core> { c.lock().unwrap_or_else(|e| e.into_inner()) }

/// Avvia il server. Se la porta è occupata da un altro programma passa alla successiva libera.
pub fn start(core: Shared) -> Result<u16, String> {
    let first = lock(&core).cfg.port; let mut found = None;
    for p in first..first.saturating_add(20) { if let Ok(l) = TcpListener::bind((Ipv4Addr::LOCALHOST, p)) { found = Some((l, p)); break; } }
    let (l, port) = found.ok_or("nessuna porta libera per il collegamento con Studio")?;
    if port != first && other(first) { lock(&core).fail("Un'altra finestra di Fucina è già aperta: Studio e Claude restano collegati a quella."); } else if port != first { let mut c = lock(&core); c.cfg.port = port; c.cfg.save(); c.fail(format!("La porta {first} è occupata: uso la {port}. Se Studio è aperto, riavvialo.")); }
    { let mut c = lock(&core); if c.cfg.port == port { c.aggiorna_plugin(); } }
    let live = Arc::new(AtomicUsize::new(0));
    // Studio chiama "localhost", che può voler dire anche ::1: si ascolta su tutti e due, sempre e solo dentro questo PC
    let mut tutti = vec![l]; if let Ok(l) = TcpListener::bind((std::net::Ipv6Addr::LOCALHOST, port)) { tutti.push(l); }
    for l in tutti { let (core, live) = (core.clone(), live.clone());
    std::thread::Builder::new().name("server".into()).spawn(move || for s in l.incoming() {
        let Ok(s) = s else { continue }; if live.load(Ordering::Relaxed) >= 48 { let _ = reply(&s, 503, "text/plain", b"troppe connessioni"); continue; }
        let (c, n) = (core.clone(), live.clone()); n.fetch_add(1, Ordering::Relaxed);
        std::thread::spawn(move || { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(s, &c))); n.fetch_sub(1, Ordering::Relaxed); });
    }).map_err(|e| e.to_string())?;
    }
    Ok(port)
}

/// La porta e' occupata da un'altra copia di Fucina?
fn other(port: u16) -> bool { let Ok(mut s) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(400)) else { return false }; let _ = s.set_read_timeout(Some(Duration::from_millis(800))); let _ = s.write_all(b"GET /ping HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"); let mut b = String::new(); let _ = s.take(4096).read_to_string(&mut b); b.contains("\"app\":\"Fucina\"") }

struct Req { method: String, path: String, query: String, head: Vec<(String, String)>, body: Vec<u8> }
impl Req { fn h(&self, k: &str) -> Option<&str> { self.head.iter().find(|h| h.0 == k).map(|h| h.1.as_str()) } fn q(&self, k: &str) -> Option<String> { self.query.split('&').find_map(|p| p.split_once('=').filter(|x| x.0 == k).map(|x| unescape(x.1))) } fn json(&self) -> Result<J, String> { serde_json::from_slice(&self.body).map_err(|e| format!("JSON non valido: {e}")) } }
fn unescape(s: &str) -> String { let b = s.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' && i + 2 < b.len() { if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue; } } o.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; } String::from_utf8_lossy(&o).to_string() }

fn read(s: &TcpStream, token: &str) -> Result<Req, (u16, String)> {
    let bad = |m: &str| (400, m.to_string()); let _ = s.set_read_timeout(Some(Duration::from_secs(20))); let mut r = BufReader::new(s); let mut l = String::new(); let mut used = 0;
    (&mut r).take(8192).read_line(&mut l).map_err(|_| bad("richiesta illeggibile"))?; let mut it = l.split_whitespace(); let method = it.next().unwrap_or("").to_string(); let full = it.next().ok_or(bad("richiesta vuota"))?.to_string(); let (path, query) = full.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((full, String::new())); let mut head = vec![];
    loop { let mut l = String::new(); let n = (&mut r).take(16384).read_line(&mut l).map_err(|_| bad("intestazioni illeggibili"))?; used += n; if n == 0 || l.trim().is_empty() { break; } if used > 65536 { return Err((431, "intestazioni troppo lunghe".into())); } if let Some((k, v)) = l.split_once(':') { head.push((k.trim().to_lowercase(), v.trim().to_string())); } }
    let mut q = Req { method, path, query, head, body: vec![] }; let n: usize = q.h("content-length").and_then(|x| x.parse().ok()).unwrap_or(0); if let Err(e) = allowed(&q, token) { let _ = std::io::copy(&mut r.take(n.min(1 << 20) as u64), &mut std::io::sink()); return Err(e); } if n > MAX_BODY { return Err((413, "corpo troppo grande".into())); } q.body = vec![0; n]; r.read_exact(&mut q.body).map_err(|_| bad("corpo incompleto"))?; Ok(q)
}
fn reply(mut s: &TcpStream, code: u16, ty: &str, body: &[u8]) -> std::io::Result<()> { let t = match code { 200 => "OK", 202 => "Accepted", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 413 => "Payload Too Large", _ => "Error" }; s.write_all(format!("HTTP/1.1 {code} {t}\r\nContent-Type: {ty}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len()).as_bytes())?; s.write_all(body)?; s.flush() }
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (p, q)| x | (p ^ q)) == 0 }

/// Solo programmi su questo PC che conoscono il token. Le pagine web mandano sempre Origin e vengono respinte.
fn allowed(r: &Req, token: &str) -> Result<(), (u16, String)> {
    let host = r.h("host").unwrap_or(""); let name = host.rsplit_once(':').map_or(host, |h| h.0); if !matches!(name, "127.0.0.1" | "localhost") { return Err((403, "host non ammesso".into())); }
    if r.h("origin").is_some_and(|o| o != "null") || r.h("sec-fetch-site").is_some() { return Err((403, "richieste dal browser non ammesse".into())); } if r.path == "/ping" { return Ok(()); }
    let t = r.h("x-fucina").or_else(|| r.h("authorization").and_then(|a| a.strip_prefix("Bearer "))).unwrap_or(""); if same(t, token) { Ok(()) } else { Err((401, "token mancante o errato".into())) }
}

fn handle(s: TcpStream, core: &Shared) {
    let _ = s.set_write_timeout(Some(Duration::from_secs(30))); let token = lock(core).cfg.token.clone(); let r = match read(&s, &token) { Ok(r) => r, Err((c, m)) => { let _ = reply(&s, c, "text/plain; charset=utf-8", m.as_bytes()); return; } };
    let js = |v: &J| reply(&s, 200, "application/json", v.to_string().as_bytes()); let no = |c: u16, m: &str| reply(&s, c, "text/plain; charset=utf-8", m.as_bytes());
    let _ = match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/ping") => js(&json!({"app": "Fucina", "version": VERSION})),
        ("GET", "/studio/poll") => js(&poll(core, r.q("place").unwrap_or_default())),
        ("GET", "/studio/runtime") => js(&json!({"source": RUNTIME})),
        ("GET", "/blender/effect") => { let r = lock(core).glb_di(&r.q("id").unwrap_or_default(), r.q("fps").and_then(|x| x.parse().ok()).unwrap_or(30.0)); match r { Ok(b) => reply(&s, 200, "model/gltf-binary", &b), Err(e) => no(400, &e) } } ("GET", "/blender/mesh") => { let mut c = lock(core); let id = r.q("id").unwrap_or_default(); match c.blender_mesh(&id) { Ok(j) => { drop(c); js(&j) } Err(e) => { drop(c); no(400, &e) } } } ("GET", "/blender/addon") => reply(&s, 200, "text/x-python", crate::blender::ADDON.as_bytes()),
        ("GET", p) if p.starts_with("/studio/blob/") => { let b = lock(core).studio.blobs.get(&p[13..]).cloned(); match b { Some(b) => reply(&s, 200, "text/plain", b.as_bytes()), None => no(404, "dati non trovati") } }
        ("POST", p) => match r.json() { Err(e) => no(400, &e), Ok(b) => match p {
            "/studio/progress" => { let mut c = lock(core); c.studio.last = Some(Instant::now()); c.studio.progress = b["text"].as_str().unwrap_or("").chars().take(300).collect(); js(&json!({})) }
            "/studio/result" => { result(core, b); js(&json!({})) }
            "/blender/pulse" => js(&crate::blender::polso(core, &b)), "/blender/done" => { crate::blender::fatto(core, &b); wake(core); js(&json!({})) }
            "/blender/push" => { let r = { let mut c = lock(core); if b["pr"].is_string() && b["live"].as_bool() == Some(true) && b["pr"] != json!(c.pr.identita()) { Err("il progetto aperto in Fucina è un altro".into()) } else { let mut b = b; if b["into"] == "effect" { b["effect"] = json!(c.view.effect); } c.accogli(&b, "Da Blender") } }; wake(core); match r { Ok(j) => js(&j), Err(e) => no(400, &e) } }
            "/blender/clip" => { let r = (|| { let (pr, id) = { let mut c = lock(core); c.pr.identita(); (c.pr.clone(), b["clip"].as_str().unwrap_or(&c.view.clip).to_string()) }; let o = if b["bones"].is_array() { Some(fucina_core::scambio::ossa_da(&b["bones"])?) } else { None }; let mut j = fucina_core::scambio::clip_json(&pr, &id, b["fps"].as_f64().unwrap_or(60.0) as f32, o.as_deref())?; j["pr"] = json!(pr.uid); Ok::<J, String>(j) })(); match r { Ok(j) => js(&j), Err(e) => no(400, &e) } }
            "/studio/rig" => { let r = lock(core).import_rig(&b); match r { Ok(n) => js(&json!({"id": n})), Err(e) => no(400, &e) } }
            "/mcp" => { let many = b.as_array().cloned(); let out: Vec<J> = many.clone().unwrap_or_else(|| vec![b]).iter().filter_map(|m| rpc(core, m)).collect(); if out.is_empty() { reply(&s, 202, "text/plain", b"") } else if many.is_some() { js(&J::Array(out)) } else { js(&out[0]) } }
            p if p.starts_with("/api/") => js(&match dispatch(core, &p[5..], &b) { Ok(o) => json!({"ok": true, "result": o.json, "images": o.images.iter().map(|i| ops::b64(i)).collect::<Vec<_>>()}), Err(e) => json!({"ok": false, "error": e}) }), _ => no(404, "indirizzo sconosciuto") } },
        ("GET", "/mcp") => no(405, "usa POST"), _ => no(404, "indirizzo sconosciuto"),
    };
}

/// Attesa lunga: Studio chiede e la risposta arriva appena c'e' un lavoro.
fn poll(core: &Shared, place: String) -> J {
    let t = Instant::now(); loop {
        { let mut c = lock(core); let st = &mut c.studio; st.last = Some(Instant::now()); st.places.retain(|_, t| t.elapsed().as_secs() < 25); st.places.insert(place.clone(), Instant::now()); if st.target.as_ref().is_some_and(|p| !st.places.contains_key(p)) { st.target = None; }
            if st.target.as_ref().is_none_or(|p| *p == place) { st.place = place.clone(); if let Some(j) = st.jobs.pop_front() { st.progress = "Studio ha ricevuto l'effetto".into(); return j; } } }
        if t.elapsed().as_secs() >= 12 { return json!({}); } std::thread::sleep(Duration::from_millis(80));
    }
}
fn result(core: &Shared, b: J) {
    let mut c = lock(core); let id = b["job"].as_u64().unwrap_or(0); c.studio.last = Some(Instant::now()); if c.studio.pending == Some(id) { c.studio.pending = None; }
    if let Some(m) = b["result"]["ids"].as_object() { let mut n = 0; for (h, v) in m { if h.len() <= 80 { if let Some(v) = v.as_u64() { c.cfg.assets.insert(h.clone(), v); n += 1; } } } if n > 0 { c.cfg.save(); c.say(format!("{n} asset pubblicati su Roblox")); } }
    if b["ok"].as_bool() == Some(true) { let p = b["result"]["path"].as_str().map(|p| format!("Costruito in Studio: {p}")).unwrap_or("Fatto in Studio".into()); c.studio.progress = p.clone(); c.say(p); for w in b["result"]["warnings"].as_array().cloned().unwrap_or_default() { c.fail(format!("Studio: {}", w.as_str().unwrap_or(""))); } } else { let e = format!("Studio: {}", b["error"].as_str().unwrap_or("errore sconosciuto")); c.studio.progress = e.clone(); c.fail(e); }
    if c.studio.results.len() > 64 { c.studio.results.clear(); } c.studio.results.insert(id, b); drop(c); wake(core);
}

/// Esegue uno strumento. Le attese (Studio, schermata) avvengono senza tenere bloccata l'app.
pub fn dispatch(core: &Shared, tool: &str, a: &J) -> Result<ops::Reply, String> {
    if tool == "window" { return window(core, a); } if tool == "blender" { let mut r = crate::blender::strumento(core, a)?; ops::tidy(&mut r.json); wake(core); return Ok(r); }
    if tool == "file" && a["action"] == "import" { let p = a["path"].as_str().ok_or("manca 'path'")?; let e = if a["into"] == "effect" { Some(a["effect"].as_str().map(|s| s.to_string()).unwrap_or_else(|| lock(core).view.effect.clone())) } else { None }; let id = crate::blender::importa(core, std::path::Path::new(p), e.as_deref())?; lock(core).commit(); wake(core); return Ok(ops::Reply { json: json!({"id": id}), images: vec![] }); }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { let mut c = lock(core); ops::call(&mut c, tool, a) })).map_err(|e| format!("errore interno: {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()))?; let mut r = r?; ops::tidy(&mut r.json); wake(core);
    if tool == "studio" && matches!(a["action"].as_str(), Some("send" | "preview")) { if let Some(j) = r.json["job"].as_u64() { let on = r.json["connected"].as_bool().unwrap_or(false); let w = a["wait"].as_f64().unwrap_or(if on { 60.0 } else { 0.0 }).clamp(0.0, 600.0); let t = Instant::now(); while t.elapsed().as_secs_f64() < w { if let Some(x) = lock(core).studio.results.get(&j) { r.json["result"] = x.clone(); break; } std::thread::sleep(Duration::from_millis(100)); } if r.json.get("result").is_none() { r.json["pending"] = json!(true); r.json["progress"] = json!(lock(core).studio.progress); } } }
    Ok(r)
}
fn wake(core: &Shared) { if let Some(w) = &lock(core).wake { w.request_repaint(); } }
/// Fotografia della finestra dell'app, per vedere esattamente ciò che vede l'utente.
fn window(core: &Shared, _a: &J) -> Result<ops::Reply, String> { { let mut c = lock(core); if !c.gui { return Err("la finestra non è aperta (modalità senza interfaccia)".into()); } c.shot = Shot::Want; } wake(core); let t = Instant::now(); while t.elapsed().as_secs() < 20 { { let mut c = lock(core); if let Shot::Done(w, h, p) = std::mem::take(&mut c.shot) { return Ok(ops::Reply { json: json!({"width": w, "height": h}), images: vec![crate::gpu::png(w, h, &p)] }); } else if matches!(c.shot, Shot::None) { c.shot = Shot::Want; } } std::thread::sleep(Duration::from_millis(60)); } Err("la finestra non risponde (è ridotta a icona?)".into()) }

pub fn rpc(core: &Shared, m: &J) -> Option<J> {
    let id = m.get("id").cloned()?; if id.is_null() { return None; } let ok = |r: J| json!({"jsonrpc": "2.0", "id": id, "result": r}); let er = |c: i32, t: String| json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": t}});
    Some(match m["method"].as_str().unwrap_or("") {
        "initialize" => ok(json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "fucina", "title": "Fucina", "version": VERSION}, "instructions": MCP_NOTE})), "ping" => ok(json!({})), "tools/list" => ok(json!({"tools": ops::tools()})), "resources/list" => ok(json!({"resources": []})), "prompts/list" => ok(json!({"prompts": []})),
        "tools/call" => { let n = m["params"]["name"].as_str().unwrap_or(""); let a = match &m["params"]["arguments"] { J::Null => json!({}), x => x.clone() }; ok(match dispatch(core, n, &a) { Ok(r) => { let t = match &r.json { J::String(s) => s.clone(), x => x.to_string() }; let mut c = vec![json!({"type": "text", "text": t})]; for i in &r.images { c.push(json!({"type": "image", "data": ops::b64(i), "mimeType": "image/png"})); } json!({"content": c}) } Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}) }) } x => er(-32601, format!("metodo '{x}' sconosciuto")),
    })
}
