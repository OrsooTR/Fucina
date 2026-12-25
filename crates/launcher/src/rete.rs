//! Il collegamento con GitHub: legge l'ultima release e scarica i file, riprendendo i download interrotti.
use crate::pacchetto::{impronta, Voce};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// La repo da cui arrivano le versioni.
pub const REPO: &str = "OrsooTR/Fucina";
const TENTATIVI: u32 = 5;

#[derive(Debug, PartialEq)]
pub enum Errore {
    /// GitHub risponde, ma non c'è ancora niente di pubblicato (o il file non c'è).
    Assente,
    /// Internet o GitHub non raggiungibili.
    Rete(String),
    /// L'utente ha scelto di non aspettare.
    Fermato,
    Altro(String),
}

impl std::fmt::Display for Errore {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Errore::Assente => write!(f, "su github.com/{REPO} non c'è ancora una versione pubblicata"),
            Errore::Rete(e) => write!(f, "non riesco a raggiungere GitHub ({e})"),
            Errore::Fermato => write!(f, "scaricamento interrotto"),
            Errore::Altro(e) => write!(f, "{e}"),
        }
    }
}

/// Una risposta che arriva a pezzi da un filo a parte: così chi aspetta può sempre smettere di aspettare.
enum Arrivo {
    Testa { codice: u16, da: Option<u64> },
    Dati(Vec<u8>),
    Fine,
    Caduta(String),
}

pub struct Rete {
    agente: ureq::Agent,
    base: String,
}

impl Rete {
    pub fn nuova() -> Rete {
        // per le prove si può puntare a un server su questo stesso computer; mai altrove
        let locale = std::env::var("FUCINA_GITHUB").ok().filter(|u| u.starts_with("http://127.0.0.1:"));
        Rete::verso(&locale.unwrap_or_else(|| "https://github.com".into()))
    }
    pub fn verso(radice: &str) -> Rete {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        let s = |n| Some(Duration::from_secs(n));
        let c = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(radice.starts_with("https://"))
            .http_status_as_error(false)
            .user_agent(concat!("Fucina-Launcher/", env!("CARGO_PKG_VERSION")))
            .timeout_resolve(s(8))
            .timeout_connect(s(8))
            .timeout_recv_response(s(15))
            // non un limite totale, ma quanto si aspetta senza ricevere nulla
            .timeout_per_read(s(20))
            .build();
        Rete { agente: c.new_agent(), base: format!("{radice}/{REPO}/releases") }
    }

    /// Apre un indirizzo, eventualmente da un certo punto in poi.
    fn flusso(&self, url: &str, da: u64) -> Receiver<Arrivo> {
        let (tx, rx) = sync_channel(8);
        let mut r = self.agente.get(url);
        if da > 0 {
            r = r.header("Range", format!("bytes={da}-"));
        }
        std::thread::spawn(move || {
            let r = match r.call() {
                Ok(r) => r,
                Err(e) => return drop(tx.send(Arrivo::Caduta(e.to_string()))),
            };
            let da = r.headers().get("content-range").and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("bytes ")?.split('-').next()?.parse().ok());
            if tx.send(Arrivo::Testa { codice: r.status().as_u16(), da }).is_err() {
                return;
            }
            let mut corpo = r.into_body().into_reader();
            loop {
                let mut b = vec![0u8; 1 << 16];
                let a = match corpo.read(&mut b) {
                    Ok(0) => Arrivo::Fine,
                    Ok(n) => {
                        b.truncate(n);
                        Arrivo::Dati(b)
                    }
                    Err(e) => Arrivo::Caduta(e.to_string()),
                };
                let ultimo = !matches!(a, Arrivo::Dati(_));
                if tx.send(a).is_err() || ultimo {
                    return;
                }
            }
        });
        rx
    }

    /// Il manifesto dell'ultima release. Passa dall'indirizzo fisso `latest`, che non ha i limiti orari delle API.
    pub fn ultima(&self, ferma: &AtomicBool) -> Result<Vec<u8>, Errore> {
        let url = format!("{}/latest/download/fucina.json", self.base);
        let t = Instant::now();
        loop {
            match self.testo(&url, ferma) {
                // un inciampo veloce merita un secondo tentativo, un'attesa lunga no
                Err(Errore::Rete(_)) if t.elapsed() < Duration::from_secs(3) => pausa(700, ferma)?,
                r => return r,
            }
        }
    }
    fn testo(&self, url: &str, ferma: &AtomicBool) -> Result<Vec<u8>, Errore> {
        let rx = self.flusso(url, 0);
        let mut o = vec![];
        loop {
            match prossimo(&rx, ferma)? {
                Arrivo::Testa { codice: 200, .. } => {}
                Arrivo::Testa { codice: 404, .. } => return Err(Errore::Assente),
                Arrivo::Testa { codice, .. } => return Err(Errore::Rete(format!("risposta {codice}"))),
                Arrivo::Dati(b) if o.len() + b.len() > 1 << 20 => return Err(Errore::Altro("il manifesto pubblicato è troppo grande".into())),
                Arrivo::Dati(b) => o.extend(b),
                Arrivo::Fine => return Ok(o),
                Arrivo::Caduta(e) => return Err(Errore::Rete(e)),
            }
        }
    }

    /// Scarica un file di una release in `dest` e ne verifica l'impronta. `avanza` riceve i byte già arrivati.
    pub fn scarica(&self, versione: &str, v: &Voce, dest: &Path, ferma: &AtomicBool, avanza: &mut dyn FnMut(u64)) -> Result<(), Errore> {
        let disco = |e: std::io::Error| Errore::Altro(format!("non riesco a scrivere {}: {e}", v.nome));
        if v.uguale(dest) {
            avanza(v.byte);
            return Ok(());
        }
        let url = format!("{}/download/v{versione}/{}", self.base, v.nome);
        let parte = dest.with_file_name(format!("{}.parte", v.nome));
        let (mut falliti, mut diverso) = (0, false);
        loop {
            let prima = fs::metadata(&parte).map_or(0, |m| m.len());
            match self.pezzo(&url, v, &parte, ferma, avanza) {
                Ok(()) => {
                    if impronta(&parte).map_err(disco)? == v.sha256 {
                        return fs::rename(&parte, dest).map_err(disco);
                    }
                    // completo ma diverso (per esempio la ripresa di un file ripubblicato): da capo, una volta sola
                    fs::remove_file(&parte).map_err(disco)?;
                    if std::mem::replace(&mut diverso, true) {
                        return Err(Errore::Altro(format!("{} scaricato non corrisponde all'impronta pubblicata", v.nome)));
                    }
                }
                Err(Errore::Rete(e)) => {
                    // finché arriva qualcosa si continua: su una linea ballerina conta avanzare
                    let dopo = fs::metadata(&parte).map_or(0, |m| m.len());
                    falliti = if dopo > prima { 1 } else { falliti + 1 };
                    if falliti >= TENTATIVI {
                        return Err(Errore::Rete(e));
                    }
                    pausa(falliti as u64 * 500, ferma)?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Un tentativo: riparte da dove si era fermato e scrive finché la connessione regge.
    fn pezzo(&self, url: &str, v: &Voce, parte: &Path, ferma: &AtomicBool, avanza: &mut dyn FnMut(u64)) -> Result<(), Errore> {
        let disco = |e: std::io::Error| Errore::Altro(format!("non riesco a scrivere {}: {e}", v.nome));
        let mut gia = fs::metadata(parte).map_or(0, |m| m.len());
        if gia > v.byte {
            fs::remove_file(parte).map_err(disco)?;
            gia = 0;
        }
        if gia == v.byte {
            return Ok(());
        }
        let rx = self.flusso(url, gia);
        let mut f: File = match prossimo(&rx, ferma)? {
            Arrivo::Testa { codice: 206, da } if da == Some(gia) => OpenOptions::new().append(true).open(parte).map_err(disco)?,
            Arrivo::Testa { codice: 200, .. } => {
                gia = 0;
                File::create(parte).map_err(disco)?
            }
            Arrivo::Testa { codice: 404, .. } => return Err(Errore::Assente),
            Arrivo::Testa { codice: 206 | 416, .. } => {
                let _ = fs::remove_file(parte);
                return Err(Errore::Rete("ripresa rifiutata".into()));
            }
            Arrivo::Testa { codice, .. } => return Err(Errore::Rete(format!("risposta {codice}"))),
            Arrivo::Caduta(e) => return Err(Errore::Rete(e)),
            _ => return Err(Errore::Rete("risposta vuota".into())),
        };
        avanza(gia);
        loop {
            match prossimo(&rx, ferma)? {
                Arrivo::Dati(b) => {
                    gia += b.len() as u64;
                    if gia > v.byte {
                        drop(f);
                        let _ = fs::remove_file(parte);
                        return Err(Errore::Altro(format!("{} è più grande di quanto dichiarato", v.nome)));
                    }
                    f.write_all(&b).map_err(disco)?;
                    avanza(gia);
                }
                Arrivo::Caduta(e) => return Err(Errore::Rete(e)),
                _ => break,
            }
        }
        f.sync_all().map_err(disco)?;
        if gia < v.byte { Err(Errore::Rete("connessione caduta".into())) } else { Ok(()) }
    }
}

/// Aspetta il prossimo pezzo, ma smette appena l'utente non vuole più aspettare.
fn prossimo(rx: &Receiver<Arrivo>, ferma: &AtomicBool) -> Result<Arrivo, Errore> {
    loop {
        if ferma.load(Ordering::Relaxed) {
            return Err(Errore::Fermato);
        }
        match rx.recv_timeout(Duration::from_millis(60)) {
            Ok(a) => return Ok(a),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Errore::Rete("connessione interrotta".into())),
        }
    }
}
fn pausa(ms: u64, ferma: &AtomicBool) -> Result<(), Errore> {
    for _ in 0..ms / 50 {
        if ferma.load(Ordering::Relaxed) {
            return Err(Errore::Fermato);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}
