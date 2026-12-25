//! Fucina Launcher: installa Fucina dalle release di GitHub, la tiene aggiornata e la avvia.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod installa;
mod lavoro;
mod pacchetto;
mod rete;
mod ui;
mod win;

use installa::Cartella;
use lavoro::{registro, stesso, Comando, Fase, Lavoro, VERSIONE};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use win::Tono;

const AIUTO: &str = "Fucina Launcher
  (senza opzioni)     apre la finestra: aggiorna Fucina e la avvia
  --silenzioso        installa o aggiorna senza finestra
  --avvia             con --silenzioso, alla fine apre Fucina
  --disinstalla       rimuove Fucina (progetti e impostazioni restano)
  --versione          numero di versione del launcher
  <file.fucina>       progetto da aprire";

fn main() {
    let tutti: Vec<String> = std::env::args().skip(1).collect();
    let ha = |o: &str| tutti.iter().any(|a| a == o);
    if ha("--versione") {
        return println!("{VERSIONE}");
    }
    if ha("--aiuto") || ha("--help") {
        return println!("{AIUTO}");
    }
    win::chi_sono();
    let muto = ha("--silenzioso");
    let r = Cartella::predefinita().and_then(|d| {
        let io = std::env::current_exe().map_err(|e| format!("non so dove si trova il launcher: {e}"))?;
        if ha("--disinstalla") { disinstalla(&d, &io, muto) } else { apri(d, io, &tutti, muto) }
    });
    if let Err(e) = r {
        eprintln!("{e}");
        if !muto {
            win::avviso(&lavoro::maiuscola(&e), Tono::Errore);
        }
        std::process::exit(1);
    }
}

fn apri(d: Cartella, io: PathBuf, tutti: &[String], muto: bool) -> Result<(), String> {
    if passa_alla_copia_installata(&d, &io, tutti) {
        return Ok(());
    }
    let ha = |o: &str| tutti.iter().any(|a| a == o);
    let Some(lucchetto) = solo_io(&d, if ha("--interno") || muto { 10 } else { 0 })? else {
        // un altro launcher è già aperto: basta mostrarlo
        win::mostra_launcher();
        return if muto { Err("un altro launcher è già aperto".into()) } else { Ok(()) };
    };
    // i percorsi relativi vanno risolti qui: l'app parte da un'altra cartella
    let file = tutti.iter().filter(|a| !a.starts_with("--")).map(|a| fs::canonicalize(a).map_or(a.clone(), |p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string())).collect();
    let l = Lavoro::nuovo(d.clone(), io, file, Some(lucchetto), muto);
    if muto {
        return silenzioso(l, ha("--avvia"));
    }
    let banco = l.banco();
    if let Err(e) = ui::apri(l) {
        // senza grafica il launcher fa comunque il suo mestiere, con i messaggi di Windows
        registro(&d, &format!("finestra non disponibile: {e}"));
        return senza_finestra(&d);
    }
    // chiudere la finestra durante lo scambio dei file non deve lasciarlo a metà
    let t = Instant::now();
    while banco.vista().fase == Fase::Installo && t.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Il file scaricato serve solo la prima volta. Poi lascia il posto alla copia installata, portandola in pari se è più vecchia.
fn passa_alla_copia_installata(d: &Cartella, io: &Path, tutti: &[String]) -> bool {
    let mut s = d.leggi();
    if s.installata.is_none() || !d.launcher().exists() || stesso(io, &d.launcher()) {
        return false;
    }
    if pacchetto::piu_nuova(VERSIONE, &s.launcher) {
        if let Err(e) = d.metti_launcher(io) {
            registro(d, &e);
        } else {
            s.launcher = VERSIONE.into();
            let _ = d.scrivi(&s);
        }
    }
    let mut c = Command::new(d.launcher());
    c.args(tutti);
    // senza finestra chi chiama aspetta la fine del lavoro, quindi si aspetta anche qui
    if !tutti.iter().any(|a| a == "--silenzioso") {
        return c.spawn().is_ok();
    }
    match c.status() {
        Ok(r) => std::process::exit(r.code().unwrap_or(1)),
        Err(_) => false,
    }
}

/// Un launcher alla volta. `None` se dopo `attesa` secondi ce n'è ancora un altro.
fn solo_io(d: &Cartella, attesa: u64) -> Result<Option<File>, String> {
    // prima dell'installazione non si crea nessuna cartella: il segnaposto sta tra i file temporanei
    let p = if d.radice.exists() { d.radice.join("launcher.lock") } else { std::env::temp_dir().join("fucina-launcher.lock") };
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(&p).map_err(|e| format!("non riesco a scrivere in {}: {e}", p.display()))?;
    let t = Instant::now();
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Some(f)),
            Err(fs::TryLockError::WouldBlock) if t.elapsed().as_secs() >= attesa => return Ok(None),
            Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(100)),
            // un disco che non sa bloccare i file non deve impedire di aprire Fucina
            Err(fs::TryLockError::Error(_)) => return Ok(Some(f)),
        }
    }
}

/// Installa o aggiorna scrivendo una riga per ogni passaggio.
fn silenzioso(l: Lavoro, avvia: bool) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let banco = l.banco();
    let l = l.con_sveglia(move |f| {
        let _ = tx.send(f.clone());
    });
    std::thread::spawn(move || l.gira());
    let (mut detto, mut chiesto, mut avviato) = (String::new(), false, false);
    let mut di = |t: String| {
        if t != detto {
            println!("{t}");
            detto = t;
        }
    };
    loop {
        let f = rx.recv().map_err(|_| "il lavoro si è interrotto")?;
        let v = banco.vista().clone();
        if v.chiudi {
            return Ok(());
        }
        match f {
            Fase::Controllo => di("Controllo GitHub".into()),
            Fase::DaInstallare => {
                if !std::mem::replace(&mut chiesto, true) {
                    banco.manda(Comando::Installa { collegamenti: true });
                }
            }
            Fase::Scarico { totale, .. } => di(format!("Scarico la {} ({} KB)", v.ultima.unwrap_or_default(), totale / 1024)),
            Fase::Installo => di("Installo".into()),
            Fase::Apro => di("Apro Fucina".into()),
            Fase::Errore(e) | Fase::Caduta(e) => return Err(e),
            Fase::Pronta => {
                if let Some(a) = v.avviso {
                    di(a);
                }
                di(format!("Installata: {}", v.installata.unwrap_or_default()));
                if !avvia {
                    return Ok(());
                }
                if !std::mem::replace(&mut avviato, true) {
                    banco.manda(Comando::Avvia);
                }
            }
        }
    }
}

/// Ripiego per i computer su cui la finestra non si apre: domanda, installazione, avvio.
fn senza_finestra(d: &Cartella) -> Result<(), String> {
    if d.leggi().installata.is_none() && !win::avviso("Installo Fucina su questo PC? La scarico da GitHub.", Tono::Domanda) {
        return Ok(());
    }
    let io = std::env::current_exe().map_err(|e| e.to_string())?;
    silenzioso(Lavoro::nuovo(d.clone(), io, vec![], None, true), true)
}

fn disinstalla(d: &Cartella, io: &Path, muto: bool) -> Result<(), String> {
    if d.leggi().installata.is_none() {
        return Err("Fucina non risulta installata da questo launcher".into());
    }
    if !muto && !win::avviso("Rimuovo Fucina da questo PC?\n\nI tuoi progetti e le impostazioni restano dove sono.", Tono::Domanda) {
        return Ok(());
    }
    if win::app_aperta() {
        return Err("Fucina è aperta: chiudila e riprova".into());
    }
    let _ = std::env::set_current_dir(std::env::temp_dir());
    d.disinstalla()?;
    win::togli_collegamenti(&d.launcher());
    win::deregistra();
    let _ = fs::remove_file(d.radice.join("fucina.json"));
    // un programma non può cancellarsi mentre gira, ma può spostarsi tra i file temporanei
    if d.launcher().exists() && (!stesso(io, &d.launcher()) || cfg!(unix)) {
        let _ = fs::remove_file(d.launcher());
    } else {
        let _ = fs::rename(d.launcher(), std::env::temp_dir().join(format!("fucina-rimossa-{}.tmp", std::process::id())));
    }
    let _ = fs::remove_dir(&d.radice);
    if !muto {
        win::avviso("Fucina è stata rimossa.", Tono::Info);
    }
    Ok(())
}
