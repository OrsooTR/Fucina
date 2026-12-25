//! Il lavoro del launcher, in un filo separato dalla finestra: controlla, scarica, installa, avvia.
use crate::installa::{Cartella, Stato, Versione};
use crate::pacchetto::{estrai, piu_nuova, Manifesto, Nota, Testa};
use crate::rete::{Errore, Rete};
use crate::win;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const VERSIONE: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum Fase {
    Controllo,
    DaInstallare,
    Scarico { fatti: u64, totale: u64, al_secondo: f64 },
    Installo,
    Pronta,
    Apro,
    /// Non c'è niente da avviare e non si può andare avanti.
    Errore(String),
    /// L'app si è chiusa da sola appena aperta.
    Caduta(String),
}

/// Quello che la finestra mostra.
#[derive(Clone)]
pub struct Vista {
    pub fase: Fase,
    pub installata: Option<String>,
    pub ultima: Option<String>,
    pub precedente: Option<String>,
    /// Versione da cui si è appena passati: serve a dire "aggiornata dalla 0.1.0".
    pub da: Option<String>,
    pub novita: Arc<Vec<Nota>>,
    /// Qualcosa da sapere che non impedisce di lavorare.
    pub avviso: Option<String>,
    pub automatico: bool,
    pub aperta: bool,
    pub chiudi: bool,
}

pub enum Comando {
    Controlla,
    Installa { collegamenti: bool },
    Avvia,
    Indietro,
    Reinstalla,
    Automatico(bool),
    Collegamenti,
}

/// La parte del lavoro che la finestra può toccare.
#[derive(Clone)]
pub struct Banco {
    vista: Arc<Mutex<Vista>>,
    ferma: Arc<AtomicBool>,
    tx: Sender<Comando>,
    pub dir: Cartella,
}

impl Banco {
    pub fn vista(&self) -> MutexGuard<'_, Vista> {
        self.vista.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn manda(&self, c: Comando) {
        let _ = self.tx.send(c);
    }
    /// Avvia subito quello che c'è, lasciando il download a metà: riprenderà la prossima volta.
    pub fn avvia_subito(&self) {
        self.ferma.store(true, Ordering::Relaxed);
        self.manda(Comando::Avvia);
    }
}

type Sveglia = Box<dyn Fn(&Fase) + Send>;

pub struct Lavoro {
    banco: Banco,
    rx: Receiver<Comando>,
    rete: Rete,
    sveglia: Sveglia,
    /// L'eseguibile di questo launcher e gli argomenti da passare all'app.
    io: PathBuf,
    file: Vec<String>,
    lucchetto: Option<File>,
    /// Senza finestra chi chiama aspetta la fine: anche il passaggio al launcher nuovo va aspettato.
    muto: bool,
    ultimo: Option<Manifesto>,
}

impl Lavoro {
    pub fn nuovo(dir: Cartella, io: PathBuf, file: Vec<String>, lucchetto: Option<File>, muto: bool) -> Lavoro {
        let (tx, rx) = channel();
        let s = dir.leggi();
        let ultimo = fs::read(dir.radice.join("fucina.json")).ok().and_then(|b| Manifesto::leggi(&b).ok());
        let vista = Vista {
            fase: Fase::Controllo,
            installata: s.installata.as_ref().map(|v| v.numero.clone()),
            ultima: None,
            precedente: None,
            da: None,
            novita: Arc::new(ultimo.as_ref().map(|m| m.novita.clone()).unwrap_or_default()),
            avviso: None,
            automatico: s.avvio_automatico,
            aperta: false,
            chiudi: false,
        };
        let banco = Banco { vista: Arc::new(Mutex::new(vista)), ferma: Arc::default(), tx, dir };
        Lavoro { banco, rx, rete: Rete::nuova(), sveglia: Box::new(|_| ()), io, file, lucchetto, muto, ultimo }
    }
    pub fn banco(&self) -> Banco {
        self.banco.clone()
    }
    pub fn con_sveglia(mut self, f: impl Fn(&Fase) + Send + 'static) -> Lavoro {
        self.sveglia = Box::new(f);
        self
    }

    pub fn gira(mut self) {
        self.controlla();
        while let Ok(c) = self.rx.recv() {
            self.banco.ferma.store(false, Ordering::Relaxed);
            self.banco.vista().avviso = None;
            match c {
                Comando::Controlla => self.controlla(),
                Comando::Installa { collegamenti } => self.prima_volta(collegamenti),
                Comando::Avvia => self.avvia(),
                Comando::Indietro => self.indietro(),
                Comando::Reinstalla => self.reinstalla(),
                Comando::Automatico(si) => {
                    let mut s = self.banco.dir.leggi();
                    s.avvio_automatico = si;
                    if let Err(e) = self.banco.dir.scrivi(&s) {
                        self.scrivi_registro(&e);
                    }
                }
                Comando::Collegamenti => {
                    let r = win::collegamenti(&self.banco.dir.launcher());
                    self.cambia(|v| v.avviso = Some(r.map_or_else(|e| format!("Non riesco a creare i collegamenti: {e}"), |_| "Collegamenti creati sul Desktop e nel menu Start.".into())));
                }
            }
        }
    }

    fn cambia(&self, f: impl FnOnce(&mut Vista)) {
        let fase = {
            let mut v = self.banco.vista();
            f(&mut v);
            v.fase.clone()
        };
        (self.sveglia)(&fase);
    }
    fn fase(&self, f: Fase) {
        self.cambia(|v| v.fase = f);
    }
    /// Riporta nella finestra quello che c'è sul disco.
    fn mostra(&self, s: &Stato) {
        let d = &self.banco.dir;
        let prec = s.precedente.as_ref().filter(|v| d.intatta(v, &d.precedente())).map(|v| v.numero.clone());
        let aperta = win::app_aperta();
        self.cambia(|v| {
            v.installata = s.installata.as_ref().map(|x| x.numero.clone());
            v.precedente = prec;
            v.automatico = s.avvio_automatico;
            v.aperta = aperta;
        });
    }
    pub fn scrivi_registro(&self, s: &str) {
        registro(&self.banco.dir, s);
    }

    /// Il giro che parte a ogni apertura: ripara, chiede a GitHub, aggiorna se serve.
    fn controlla(&mut self) {
        self.fase(Fase::Controllo);
        let d = self.banco.dir.clone();
        let mut s = d.leggi();
        match d.ripara(&mut s) {
            Ok(true) => self.scrivi_registro("aggiornamento rimasto a metà: sistemato"),
            Ok(false) => {}
            Err(e) => self.scrivi_registro(&format!("riparazione non riuscita: {e}")),
        }
        let sana = s.installata.as_ref().is_some_and(|v| d.intatta(v, &d.radice));
        self.mostra(&s);
        let letto = self.rete.ultima(&self.banco.ferma).and_then(|b| self.launcher_nuovo(&b).map(|fatto| (b, fatto)));
        let m = match letto {
            Ok((_, true)) => return self.cambia(|v| v.chiudi = true),
            Ok((b, false)) => Manifesto::leggi(&b).map_err(Errore::Altro).inspect(|_| {
                if s.installata.is_some() {
                    let _ = fs::write(d.radice.join("fucina.json"), &b);
                }
            }),
            Err(e) => Err(e),
        };
        let m = match m {
            Ok(m) => m,
            Err(e) => {
                self.scrivi_registro(&format!("controllo non riuscito: {e}"));
                return self.ripiega(sana, e, false);
            }
        };
        self.cambia(|v| {
            v.ultima = Some(m.versione.clone());
            v.novita = Arc::new(m.novita.clone());
        });
        self.ultimo = Some(m.clone());
        match &s.installata {
            None => self.fase(Fase::DaInstallare),
            Some(v) if !sana || (piu_nuova(&m.versione, &v.numero) && s.saltata.as_ref() != Some(&m.versione)) => {
                if !sana {
                    self.scrivi_registro(&format!("file della {} rovinati o mancanti: li rimetto", v.numero));
                }
                if self.aggiorna(&m, &mut s, sana) {
                    self.fase(Fase::Pronta);
                }
            }
            Some(_) => {
                d.pulisci(None);
                self.fase(Fase::Pronta);
            }
        }
    }

    /// Qualcosa non è andato: se c'è una versione che funziona si usa quella, altrimenti ci si ferma.
    fn ripiega(&self, sana: bool, e: Errore, scaricando: bool) {
        let t = match (&e, sana) {
            (Errore::Fermato, _) => return self.fase(Fase::Pronta),
            (Errore::Assente, true) => "Su GitHub non trovo versioni pubblicate: usi quella installata.".to_string(),
            (Errore::Rete(_), true) if scaricando => "La connessione è caduta: finisco l'aggiornamento alla prossima apertura.".into(),
            (Errore::Rete(_), true) => "Non riesco a raggiungere GitHub: usi la versione installata.".into(),
            (Errore::Altro(m), true) => format!("Aggiornamento non riuscito: {m}. Puoi usare la versione installata."),
            (Errore::Rete(_), false) => "Non riesco a raggiungere GitHub. Per installare Fucina serve la connessione a internet.".into(),
            (e, false) => maiuscola(&format!("{e}.")),
        };
        if sana {
            self.cambia(|v| {
                v.avviso = Some(t);
                v.fase = Fase::Pronta;
            });
        } else {
            self.fase(Fase::Errore(t));
        }
    }

    /// Scarica, controlla e mette in funzione una versione. Se non riesce, ha già spiegato perché.
    fn aggiorna(&self, m: &Manifesto, s: &mut Stato, sana: bool) -> bool {
        let d = &self.banco.dir;
        let da = s.installata.as_ref().map(|v| v.numero.clone()).filter(|n| *n != m.versione);
        let r = (|| -> Result<(), Errore> {
            // resta solo il pacchetto che serve, anche se iniziato in un'altra occasione
            d.pulisci(Some(&m.pacchetto.nome));
            fs::create_dir_all(d.scarico()).map_err(|e| Errore::Altro(format!("non riesco a scrivere in {}: {e}", d.radice.display())))?;
            let zip = d.scarico().join(&m.pacchetto.nome);
            self.scarica(&m.versione, &m.pacchetto, &zip)?;
            self.fase(Fase::Installo);
            d.svuota_nuova().map_err(Errore::Altro)?;
            estrai(&zip, &m.file, &d.nuova()).map_err(|e| {
                let _ = fs::remove_file(&zip);
                Errore::Altro(e)
            })?;
            d.scambia(s, Versione::from(m)).map_err(Errore::Altro)?;
            s.saltata = None;
            d.scrivi(s).map_err(Errore::Altro)?;
            d.pulisci(None);
            Ok(())
        })();
        match r {
            Ok(()) => {
                self.scrivi_registro(&format!("installata la {}{}", m.versione, da.as_ref().map(|d| format!(" (prima la {d})")).unwrap_or_default()));
                let kb = m.file.iter().map(|f| f.byte / 1024).sum::<u64>() as u32;
                if d.launcher().exists() {
                    if let Err(e) = win::registra(&d.launcher(), &m.versione, kb) {
                        self.scrivi_registro(&format!("elenco delle app installate non aggiornato: {e}"));
                    }
                }
                self.mostra(s);
                self.cambia(|v| v.da = da);
                true
            }
            Err(e) => {
                self.scrivi_registro(&format!("aggiornamento alla {} non riuscito: {e}", m.versione));
                // lo scambio può essersi fermato a metà: si sistema subito, senza aspettare la prossima apertura
                let _ = d.ripara(s);
                self.mostra(s);
                let ora = s.installata.as_ref().is_some_and(|v| d.intatta(v, &d.radice));
                self.ripiega(sana && ora, e, true);
                false
            }
        }
    }

    fn scarica(&self, versione: &str, v: &crate::pacchetto::Voce, dest: &Path) -> Result<(), Errore> {
        let totale = v.byte;
        self.fase(Fase::Scarico { fatti: 0, totale, al_secondo: 0.0 });
        let (mut t, mut prima, mut vel) = (Instant::now(), None::<u64>, 0.0f64);
        self.rete.scarica(versione, v, dest, &self.banco.ferma, &mut |fatti| {
            let dt = t.elapsed().as_secs_f64();
            if prima.is_none() || dt >= 0.1 || fatti == totale {
                if let (Some(p), true) = (prima, dt > 0.0) {
                    let ora = fatti.saturating_sub(p) as f64 / dt;
                    vel = if vel == 0.0 { ora } else { vel * 0.8 + ora * 0.2 };
                }
                (t, prima) = (Instant::now(), Some(fatti));
                self.fase(Fase::Scarico { fatti, totale, al_secondo: vel });
            }
        })
    }

    fn prima_volta(&mut self, collegamenti: bool) {
        let Some(m) = self.ultimo.clone() else { return self.controlla() };
        let d = self.banco.dir.clone();
        let mut s = d.leggi();
        if !self.aggiorna(&m, &mut s, false) {
            return;
        }
        let r = (|| {
            if !stesso(&self.io, &d.launcher()) {
                d.metti_launcher(&self.io)?;
            }
            s.launcher = VERSIONE.into();
            d.scrivi(&s)?;
            let kb = m.file.iter().map(|f| f.byte / 1024).sum::<u64>() as u32;
            win::registra(&d.launcher(), &m.versione, kb)?;
            if collegamenti { win::collegamenti(&d.launcher()) } else { Ok(()) }
        })();
        if let Ok(b) = serde_json::to_vec(&m) {
            let _ = fs::write(d.radice.join("fucina.json"), b);
        }
        if let Err(e) = &r {
            self.scrivi_registro(&format!("collegamenti: {e}"));
        }
        self.cambia(|v| {
            v.avviso = r.err().map(|e| format!("Fucina è installata, ma {e}."));
            v.fase = Fase::Pronta;
        });
    }

    fn reinstalla(&mut self) {
        let Some(m) = self.ultimo.clone().filter(|_| self.banco.vista().ultima.is_some()) else { return self.controlla() };
        let mut s = self.banco.dir.leggi();
        let sana = s.installata.as_ref().is_some_and(|v| self.banco.dir.intatta(v, &self.banco.dir.radice));
        if self.aggiorna(&m, &mut s, sana) {
            self.fase(Fase::Pronta);
        }
    }

    fn indietro(&self) {
        self.fase(Fase::Installo);
        let mut s = self.banco.dir.leggi();
        let r = self.banco.dir.indietro(&mut s);
        if r.is_err() {
            let _ = self.banco.dir.ripara(&mut s);
        }
        self.mostra(&s);
        match r {
            Ok(n) => {
                self.scrivi_registro(&format!("tornato alla {n}"));
                self.cambia(|v| {
                    v.da = None;
                    v.avviso = s.saltata.as_ref().map(|x| format!("La {x} non verrà rimessa da sola: Fucina si aggiorna di nuovo alla versione successiva."));
                    v.fase = Fase::Pronta;
                });
            }
            Err(e) => {
                self.scrivi_registro(&format!("ritorno indietro non riuscito: {e}"));
                let sana = s.installata.as_ref().is_some_and(|v| self.banco.dir.intatta(v, &self.banco.dir.radice));
                self.ripiega(sana, Errore::Altro(e), false);
            }
        }
    }

    fn avvia(&self) {
        let d = &self.banco.dir;
        if self.file.is_empty() && win::mostra_app() {
            return self.cambia(|v| v.chiudi = true);
        }
        self.fase(Fase::Apro);
        let mut p = match Command::new(d.app()).args(&self.file).current_dir(&d.radice).spawn() {
            Ok(p) => p,
            Err(e) => {
                self.scrivi_registro(&format!("avvio non riuscito: {e}"));
                return self.fase(Fase::Caduta(format!("Windows non riesce ad aprirla: {e}")));
            }
        };
        win::aspetta_finestra(&p, 20_000);
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(3500) {
            match p.try_wait() {
                Ok(Some(c)) if c.success() => break,
                Ok(Some(c)) => {
                    let c = c.code().map_or("sconosciuto".into(), |c| if (0..1000).contains(&c) { c.to_string() } else { format!("0x{:08X}", c as u32) });
                    self.scrivi_registro(&format!("Fucina si è chiusa appena aperta, codice {c}"));
                    return self.fase(Fase::Caduta(format!("Si è chiusa appena aperta (codice {c}).")));
                }
                _ => std::thread::sleep(Duration::from_millis(40)),
            }
        }
        self.cambia(|v| v.chiudi = true);
    }

    /// Se la release porta un launcher più recente lo mette al posto di questo e lo apre. Vero se ha passato la mano.
    fn launcher_nuovo(&mut self, manifesto: &[u8]) -> Result<bool, Errore> {
        let d = self.banco.dir.clone();
        let t = Testa::leggi(manifesto).map_err(Errore::Altro)?;
        if !stesso(&self.io, &d.launcher()) || !piu_nuova(&t.launcher.versione, VERSIONE) {
            return Ok(false);
        }
        let r = (|| -> Result<(), String> {
            fs::create_dir_all(d.scarico()).map_err(|e| e.to_string())?;
            let f = d.scarico().join(&t.launcher.file.nome);
            self.rete.scarica(&t.versione, &t.launcher.file, &f, &self.banco.ferma, &mut |_| ()).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            let _ = fs::set_permissions(&f, std::os::unix::fs::PermissionsExt::from_mode(0o755));
            // prima di fidarsi: su questo computer deve almeno aprirsi e dire la versione giusta
            let o = Command::new(&f).arg("--versione").output().map_err(|e| format!("il launcher nuovo non si apre: {e}"))?;
            let detta = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !o.status.success() || detta != t.launcher.versione {
                return Err(format!("il launcher nuovo risponde {detta:?} invece di {}", t.launcher.versione));
            }
            d.metti_launcher(&f)?;
            let mut s = d.leggi();
            s.launcher = t.launcher.versione.clone();
            d.scrivi(&s)?;
            let _ = fs::remove_file(&f);
            self.scrivi_registro(&format!("launcher aggiornato dalla {VERSIONE} alla {}", t.launcher.versione));
            self.lucchetto = None;
            let mut p = Command::new(d.launcher()).arg("--interno").args(std::env::args().skip(1).filter(|a| a != "--interno")).spawn().map_err(|e| format!("non riesco a riaprire il launcher: {e}"))?;
            if self.muto {
                let _ = p.wait();
            }
            Ok(())
        })();
        if let Err(e) = &r {
            // il launcher attuale funziona: l'app si aggiorna lo stesso
            self.scrivi_registro(&format!("launcher non aggiornato: {e}"));
        }
        Ok(r.is_ok())
    }
}

/// Due percorsi portano allo stesso file?
pub fn stesso(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

pub fn maiuscola(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Aggiunge una riga a `launcher.log`, che non cresce mai oltre qualche centinaio di righe.
pub fn registro(d: &Cartella, s: &str) {
    if !d.radice.exists() {
        return;
    }
    let p = d.registro();
    if p.metadata().is_ok_and(|m| m.len() > 60_000) {
        if let Ok(t) = fs::read_to_string(&p) {
            let r: Vec<&str> = t.lines().collect();
            let _ = fs::write(&p, r[r.len() / 2..].join("\n") + "\n");
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}  {s}", adesso());
    }
}

/// Data e ora UTC, senza dipendere da altre librerie.
fn adesso() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (g, s) = ((t / 86400) as i64 + 719468, t % 86400);
    let era = g / 146097;
    let doe = g - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02} {:02}:{:02}:{:02} UTC", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}
