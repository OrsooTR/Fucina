//! La cartella di Fucina sul disco: cosa è installato, lo scambio tra due versioni, il ritorno indietro.
//!
//! I percorsi degli eseguibili non cambiano mai tra una versione e l'altra, così restano validi i collegamenti e la
//! configurazione di Claude. Windows permette di rinominare un programma aperto ma non di cancellarlo: per questo
//! l'aggiornamento sposta i file vecchi in `precedente` invece di sovrascriverli, e funziona anche con Fucina aperta.
use crate::pacchetto::{Manifesto, Voce, APP};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const LAUNCHER: &str = "Fucina Launcher.exe";
const VECCHIO: &str = ".vecchio-";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Versione {
    pub numero: String,
    #[serde(default)]
    pub data: String,
    pub file: Vec<Voce>,
}

impl From<&Manifesto> for Versione {
    fn from(m: &Manifesto) -> Self {
        Versione { numero: m.versione.clone(), data: m.data.clone(), file: m.file.clone() }
    }
}

/// `launcher.json`: quello che il launcher ricorda tra un'apertura e l'altra.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stato {
    pub installata: Option<Versione>,
    pub precedente: Option<Versione>,
    /// Versione da non rimettere da sola: l'utente è tornato indietro da lì.
    pub saltata: Option<String>,
    /// Versione della copia installata del launcher.
    pub launcher: String,
    pub avvio_automatico: bool,
}

/// Annotazione di uno scambio in corso: permette di finirlo o annullarlo se il computer si spegne a metà.
#[derive(Serialize, Deserialize)]
struct Cambio {
    nuova: Versione,
    vecchia: Option<Versione>,
}

#[derive(Clone)]
pub struct Cartella {
    pub radice: PathBuf,
}

impl Cartella {
    /// `%LOCALAPPDATA%\Fucina`: cartella dell'utente, non servono permessi di amministratore.
    pub fn predefinita() -> Result<Cartella, String> {
        let b = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
        let b = b.filter(|p| p.is_absolute()).ok_or("non trovo la cartella dei programmi dell'utente (LOCALAPPDATA)")?;
        Ok(Cartella { radice: b.join("Fucina") })
    }
    pub fn app(&self) -> PathBuf {
        self.radice.join(APP)
    }
    pub fn launcher(&self) -> PathBuf {
        self.radice.join(LAUNCHER)
    }
    pub fn scarico(&self) -> PathBuf {
        self.radice.join("scarico")
    }
    pub fn nuova(&self) -> PathBuf {
        self.radice.join("nuova")
    }
    pub fn precedente(&self) -> PathBuf {
        self.radice.join("precedente")
    }
    pub fn registro(&self) -> PathBuf {
        self.radice.join("launcher.log")
    }

    pub fn leggi(&self) -> Stato {
        fs::read(self.radice.join("launcher.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn scrivi(&self, s: &Stato) -> Result<(), String> {
        scrivi_intero(&self.radice.join("launcher.json"), &serde_json::to_vec_pretty(s).unwrap_or_default()).map_err(|e| format!("non riesco a salvare lo stato: {e}"))
    }

    /// Tutti i file della versione sono al loro posto e intatti?
    pub fn intatta(&self, v: &Versione, dove: &Path) -> bool {
        v.file.iter().any(|f| f.nome == APP) && v.file.iter().all(|f| f.uguale(&dove.join(&f.nome)))
    }

    /// Mette in funzione la versione già pronta e controllata in `nuova`; quella attuale passa in `precedente`.
    pub fn scambia(&self, s: &mut Stato, nuova: Versione) -> Result<(), String> {
        let vecchia = s.installata.clone().filter(|v| self.intatta(v, &self.radice));
        let c = Cambio { nuova, vecchia };
        passo("annota")?;
        scrivi_intero(&self.radice.join("cambio.json"), &serde_json::to_vec(&c).unwrap_or_default()).map_err(|e| format!("non riesco a preparare l'aggiornamento: {e}"))?;
        fs::create_dir_all(self.precedente()).map_err(|e| format!("non riesco a creare la cartella della versione precedente: {e}"))?;
        for n in nomi(&self.precedente()) {
            passo("svuota precedente")?;
            togli(&self.precedente().join(n)).map_err(|e| format!("non riesco a liberare la versione precedente: {e}"))?;
        }
        self.completa(s, c)
    }

    /// La seconda metà dello scambio, ripetibile: ogni file già al suo posto viene saltato.
    fn completa(&self, s: &mut Stato, c: Cambio) -> Result<(), String> {
        for f in c.vecchia.iter().flat_map(|v| &v.file) {
            let (qui, la) = (self.radice.join(&f.nome), self.precedente().join(&f.nome));
            if f.uguale(&la) || !f.uguale(&qui) {
                continue;
            }
            passo("metti da parte")?;
            sposta(&qui, &la).map_err(|e| format!("non riesco a mettere da parte {}: {e}", f.nome))?;
        }
        for f in &c.nuova.file {
            let (qui, pronto) = (self.radice.join(&f.nome), self.nuova().join(&f.nome));
            if f.uguale(&qui) {
                continue;
            }
            passo("metti il nuovo")?;
            sposta(&pronto, &qui).map_err(|e| format!("non riesco a installare {}: {e}", f.nome))?;
        }
        passo("salva stato")?;
        s.installata = Some(c.nuova);
        s.precedente = c.vecchia;
        self.scrivi(s)?;
        passo("chiudi")?;
        let _ = fs::remove_file(self.radice.join("cambio.json"));
        let _ = fs::remove_dir_all(self.nuova());
        Ok(())
    }

    /// Chiude uno scambio rimasto a metà: lo finisce se ci sono tutti i file, altrimenti rimette la versione di prima.
    pub fn ripara(&self, s: &mut Stato) -> Result<bool, String> {
        let p = self.radice.join("cambio.json");
        let Ok(b) = fs::read(&p) else { return Ok(false) };
        let Ok(c) = serde_json::from_slice::<Cambio>(&b) else {
            let _ = fs::remove_file(&p);
            return Ok(false);
        };
        let _ = fs::create_dir_all(self.precedente());
        let c_e = |f: &Voce, altrove: &Path| f.uguale(&self.radice.join(&f.nome)) || f.uguale(&altrove.join(&f.nome));
        if c.nuova.file.iter().all(|f| c_e(f, &self.nuova())) {
            self.completa(s, c)?;
            return Ok(true);
        }
        if let Some(v) = c.vecchia.filter(|v| v.file.iter().all(|f| c_e(f, &self.precedente()))) {
            for f in &v.file {
                let qui = self.radice.join(&f.nome);
                if !f.uguale(&qui) {
                    passo("rimetti il vecchio")?;
                    sposta(&self.precedente().join(&f.nome), &qui).map_err(|e| format!("non riesco a ripristinare {}: {e}", f.nome))?;
                }
            }
            s.installata = Some(v);
            s.precedente = None;
        } else {
            s.installata = None;
        }
        self.scrivi(s)?;
        passo("chiudi ripristino")?;
        let _ = fs::remove_file(&p);
        Ok(true)
    }

    /// Torna alla versione precedente e ricorda di non rimettere da sola quella appena lasciata.
    pub fn indietro(&self, s: &mut Stato) -> Result<String, String> {
        let v = s.precedente.clone().filter(|v| self.intatta(v, &self.precedente())).ok_or("la versione precedente non è più disponibile")?;
        let lasciata = s.installata.as_ref().map(|v| v.numero.clone());
        self.svuota_nuova()?;
        for f in &v.file {
            passo("prepara il ritorno")?;
            sposta(&self.precedente().join(&f.nome), &self.nuova().join(&f.nome)).map_err(|e| format!("non riesco a riprendere {}: {e}", f.nome))?;
        }
        let n = v.numero.clone();
        self.scambia(s, v)?;
        s.saltata = lasciata.filter(|l| *l != n);
        self.scrivi(s)?;
        Ok(n)
    }

    pub fn svuota_nuova(&self) -> Result<(), String> {
        let _ = fs::remove_dir_all(self.nuova());
        fs::create_dir_all(self.nuova()).map_err(|e| format!("non riesco a scrivere in {}: {e}", self.radice.display()))
    }

    /// Porta via i resti degli aggiornamenti passati. Quello che è ancora in uso resta per la prossima volta.
    pub fn pulisci(&self, tieni: Option<&str>) {
        for d in [self.radice.clone(), self.precedente()] {
            for n in nomi(&d).into_iter().filter(|n| n.contains(VECCHIO)) {
                let _ = fs::remove_file(d.join(n));
            }
        }
        for n in nomi(&self.scarico()) {
            if tieni.is_none_or(|t| !n.starts_with(t)) {
                let _ = fs::remove_file(self.scarico().join(n));
            }
        }
        let _ = fs::remove_dir(self.scarico());
    }

    /// Sostituisce il launcher installato, anche se è proprio quello in esecuzione.
    pub fn metti_launcher(&self, da: &Path) -> Result<(), String> {
        let qui = self.launcher();
        // si riscrive il contenuto invece di copiare il file: la copia porterebbe con sé il blocco "scaricato da internet"
        let b = fs::read(da).map_err(|e| format!("non riesco a leggere il launcher: {e}"))?;
        let pronto = self.radice.join("launcher.nuovo");
        scrivi_intero(&pronto, &b).map_err(|e| format!("non riesco a copiare il launcher: {e}"))?;
        #[cfg(unix)]
        let _ = fs::set_permissions(&pronto, std::os::unix::fs::PermissionsExt::from_mode(0o755));
        // se nessuno lo sta usando il cambio è un colpo solo; altrimenti prima si sposta quello aperto
        let r = fs::rename(&pronto, &qui).or_else(|_| togli(&qui).and_then(|_| riprova(|| fs::rename(&pronto, &qui))));
        r.map_err(|e| format!("non riesco a sostituire il launcher: {e}"))
    }

    /// Toglie i file installati. Progetti e impostazioni stanno altrove e non vengono toccati.
    pub fn disinstalla(&self) -> Result<(), String> {
        let s = self.leggi();
        let mut resti = vec![];
        for v in [&s.installata, &s.precedente].into_iter().flatten() {
            for f in &v.file {
                for d in [&self.radice, &self.precedente(), &self.nuova()] {
                    if d.join(&f.nome).exists() && fs::remove_file(d.join(&f.nome)).is_err() {
                        resti.push(f.nome.clone());
                    }
                }
            }
        }
        if !resti.is_empty() {
            resti.dedup();
            return Err(format!("{} è ancora in uso: chiudi Fucina (e Claude, se la sta usando) e riprova", resti.join(", ")));
        }
        self.pulisci(None);
        for n in ["cambio.json", "launcher.nuovo", "launcher.json", "launcher.json.tmp", "launcher.log", "launcher.lock"] {
            let _ = fs::remove_file(self.radice.join(n));
        }
        for d in [self.precedente(), self.nuova(), self.scarico()] {
            let _ = fs::remove_dir(d);
        }
        Ok(())
    }
}

/// I file (non le cartelle) contenuti in una cartella.
fn nomi(d: &Path) -> Vec<String> {
    let Ok(l) = fs::read_dir(d) else { return vec![] };
    l.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).filter_map(|e| e.file_name().into_string().ok()).collect()
}

/// Scrive un file per intero o per niente: prima accanto, poi al suo posto.
fn scrivi_intero(p: &Path, b: &[u8]) -> io::Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let mut n = p.as_os_str().to_owned();
    n.push(".tmp");
    let t = PathBuf::from(n);
    let mut f = File::create(&t)?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    riprova(|| fs::rename(&t, p))
}

/// Un antivirus può tenere aperto per un attimo un file appena scritto: prima di arrendersi si aspetta un po'.
fn riprova(mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let mut n = 0;
    loop {
        match f() {
            Err(e) if n < 25 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) && cfg!(windows) => {
                n += 1;
                std::thread::sleep(Duration::from_millis(80));
            }
            r => return r,
        }
    }
}

/// Libera un nome: cancella il file oppure, se è un programma aperto, lo rinomina e lo lascia alla prossima pulizia.
fn togli(p: &Path) -> io::Result<()> {
    if !p.exists() {
        return Ok(());
    }
    match fs::remove_file(p) {
        Ok(()) if !p.exists() => Ok(()),
        _ => {
            let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let mut n = p.as_os_str().to_owned();
            n.push(format!("{VECCHIO}{t}"));
            riprova(|| fs::rename(p, &n))
        }
    }
}

fn sposta(da: &Path, a: &Path) -> io::Result<()> {
    togli(a)?;
    riprova(|| fs::rename(da, a))
}

/// Punto in cui le prove possono simulare uno spegnimento improvviso. Nel programma vero non fa nulla.
#[cfg(not(test))]
fn passo(_: &str) -> Result<(), String> {
    Ok(())
}
#[cfg(test)]
fn passo(n: &str) -> Result<(), String> {
    prove::passo(n)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::pacchetto::impronta;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU32, Ordering};

    thread_local!(static RESTANO: Cell<i32> = const { Cell::new(-1) });
    /// Dopo `n` passi il prossimo fallisce, come se fosse mancata la corrente.
    fn guasto_dopo(n: i32) {
        RESTANO.set(n);
    }
    pub fn passo(n: &str) -> Result<(), String> {
        match RESTANO.get() {
            0 => Err(format!("GUASTO: {n}")),
            r => {
                if r > 0 {
                    RESTANO.set(r - 1);
                }
                Ok(())
            }
        }
    }

    static N: AtomicU32 = AtomicU32::new(0);
    fn cartella() -> Cartella {
        let c = Cartella { radice: std::env::temp_dir().join(format!("fucina prova è {}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))) };
        let _ = fs::remove_dir_all(&c.radice);
        fs::create_dir_all(&c.radice).unwrap();
        c
    }
    /// Prepara in `nuova` una versione finta: il manuale è uguale per tutte, come può succedere davvero.
    fn pronta(c: &Cartella, n: &str, in_piu: &[&str]) -> Versione {
        c.svuota_nuova().unwrap();
        let mut file = vec![];
        for nome in [APP, "fucina-cli.exe", "LEGGIMI.md"].iter().chain(in_piu) {
            let p = c.nuova().join(nome);
            fs::write(&p, if *nome == "LEGGIMI.md" { "manuale".into() } else { format!("{nome} {n}") }).unwrap();
            file.push(Voce { nome: nome.to_string(), byte: p.metadata().unwrap().len(), sha256: impronta(&p).unwrap() });
        }
        Versione { numero: n.into(), data: String::new(), file }
    }
    fn con_due_versioni() -> (Cartella, Stato) {
        let (c, mut s) = (cartella(), Stato::default());
        for n in ["0.1.0", "0.2.0"] {
            let v = pronta(&c, n, &[]);
            c.scambia(&mut s, v).unwrap();
        }
        (c, s)
    }

    #[test]
    fn installa_aggiorna_torna_indietro() {
        let (c, mut s) = con_due_versioni();
        assert_eq!(s, c.leggi());
        assert_eq!(fs::read_to_string(c.app()).unwrap(), "fucina.exe 0.2.0");
        assert!(c.intatta(s.precedente.as_ref().unwrap(), &c.precedente()));
        assert_eq!(c.indietro(&mut s).unwrap(), "0.1.0");
        assert_eq!(fs::read_to_string(c.app()).unwrap(), "fucina.exe 0.1.0");
        assert_eq!(s.saltata.as_deref(), Some("0.2.0"));
        // e di nuovo avanti
        assert_eq!(c.indietro(&mut s).unwrap(), "0.2.0");
        assert_eq!(s.saltata.as_deref(), Some("0.1.0"));
        assert!(c.intatta(s.installata.as_ref().unwrap(), &c.radice));
        fs::remove_dir_all(&c.radice).unwrap();
    }

    #[test]
    fn i_file_spariti_da_una_versione_non_restano() {
        let (c, mut s) = (cartella(), Stato::default());
        let v = pronta(&c, "0.1.0", &["vecchia.dll"]);
        c.scambia(&mut s, v).unwrap();
        assert!(c.radice.join("vecchia.dll").exists());
        let v = pronta(&c, "0.2.0", &[]);
        c.scambia(&mut s, v).unwrap();
        assert!(!c.radice.join("vecchia.dll").exists() && c.precedente().join("vecchia.dll").exists());
        fs::remove_dir_all(&c.radice).unwrap();
    }

    #[test]
    fn versione_rovinata_non_diventa_precedente() {
        let (c, mut s) = con_due_versioni();
        fs::write(c.app(), "rotto").unwrap();
        assert!(!c.intatta(s.installata.as_ref().unwrap(), &c.radice));
        let v = pronta(&c, "0.2.0", &[]);
        c.scambia(&mut s, v).unwrap();
        assert!(c.intatta(s.installata.as_ref().unwrap(), &c.radice));
        assert_eq!(s.precedente, None);
        assert!(c.indietro(&mut s).is_err());
        fs::remove_dir_all(&c.radice).unwrap();
    }

    /// Spegne il computer in ogni punto possibile dello scambio, e di nuovo in ogni punto della riparazione:
    /// alla fine deve sempre esserci una versione completa, la nuova o la vecchia.
    #[test]
    fn spegnimento_in_ogni_punto() {
        let (mut casi, mut avanti, mut dietro) = (0, 0, 0);
        for ritorno in [false, true] {
            for primo in 0..40 {
                let mut finito = false;
                for secondo in 0..12 {
                    let (c, mut s) = con_due_versioni();
                    let nuova = if ritorno { None } else { Some(pronta(&c, "0.3.0", &["extra.dll"])) };
                    guasto_dopo(primo);
                    let r = match nuova {
                        Some(v) => c.scambia(&mut s, v),
                        None => c.indietro(&mut s).map(|_| ()),
                    };
                    finito = r.is_ok();
                    // nuova accensione: si rilegge tutto dal disco, e la corrente salta ancora
                    guasto_dopo(secondo);
                    let mut s = c.leggi();
                    let seconda = c.ripara(&mut s);
                    guasto_dopo(-1);
                    let mut s = c.leggi();
                    c.ripara(&mut s).unwrap();
                    let v = s.installata.clone().expect("nessuna versione installata");
                    assert!(c.intatta(&v, &c.radice), "{primo}/{secondo}: {} incompleta", v.numero);
                    assert_eq!(s, c.leggi(), "{primo}/{secondo}: stato non salvato");
                    assert!(!c.radice.join("cambio.json").exists());
                    if let Some(p) = &s.precedente {
                        let ok = c.intatta(p, &c.precedente());
                        // durante un ritorno la vecchia copia può essere già stata ripresa: allora il ritorno non è più offerto
                        assert!(ok || ritorno, "{primo}/{secondo}: precedente {} incompleta", p.numero);
                    }
                    casi += 1;
                    if v.numero == "0.2.0" { dietro += 1 } else { avanti += 1 }
                    fs::remove_dir_all(&c.radice).unwrap();
                    if seconda.is_ok() {
                        break;
                    }
                }
                if finito {
                    break;
                }
            }
        }
        assert!(casi > 60 && avanti > 10 && dietro > 0, "{casi} casi: {avanti} avanti, {dietro} indietro");
    }

    /// Se a metà scambio spariscono anche i file nuovi, torna in funzione la versione di prima.
    #[test]
    fn senza_i_file_nuovi_torna_la_vecchia() {
        let (mut vecchie, mut nuove) = (0, 0);
        for n in 1..40 {
            let (c, mut s) = con_due_versioni();
            let v = pronta(&c, "0.3.0", &[]);
            guasto_dopo(n);
            let r = c.scambia(&mut s, v);
            guasto_dopo(-1);
            fs::remove_dir_all(c.nuova()).ok();
            let mut s = c.leggi();
            c.ripara(&mut s).unwrap();
            let v = s.installata.clone().expect("nessuna versione installata");
            assert!(c.intatta(&v, &c.radice), "{n}: {} incompleta", v.numero);
            if v.numero == "0.2.0" { vecchie += 1 } else { nuove += 1 }
            fs::remove_dir_all(&c.radice).unwrap();
            if r.is_ok() {
                break;
            }
        }
        assert!(vecchie >= 5 && nuove >= 2, "{vecchie} vecchie, {nuove} nuove");
    }

    #[test]
    fn disinstalla_solo_i_propri_file() {
        let (c, _) = con_due_versioni();
        fs::write(c.radice.join("mio progetto.fucina"), "importante").unwrap();
        c.disinstalla().unwrap();
        assert_eq!(nomi(&c.radice), ["mio progetto.fucina"]);
        fs::remove_dir_all(&c.radice).unwrap();
    }
}
