//! Cosa contiene una versione pubblicata: il manifesto `fucina.json`, le impronte dei file, i numeri di versione.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Formato del manifesto che questo launcher sa leggere.
pub const FORMATO: u32 = 1;
/// L'eseguibile che ogni versione deve contenere.
pub const APP: &str = "fucina.exe";
/// Limite di buon senso: nessun file di Fucina ci si avvicina.
const MAX_BYTE: u64 = 1 << 30;

/// Un file con la sua impronta.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Voce {
    pub nome: String,
    pub byte: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoceLauncher {
    pub versione: String,
    #[serde(flatten)]
    pub file: Voce,
}

/// Le novità di una versione, nel testo scritto in `NOVITA.md`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Nota {
    pub versione: String,
    #[serde(default)]
    pub data: String,
    pub testo: String,
}

/// `fucina.json`: l'allegato che descrive una release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifesto {
    pub formato: u32,
    pub versione: String,
    #[serde(default)]
    pub data: String,
    #[serde(default)]
    pub novita: Vec<Nota>,
    pub pacchetto: Voce,
    pub file: Vec<Voce>,
    pub launcher: VoceLauncher,
}

/// La parte del manifesto che non cambia mai: basta a un launcher vecchio per aggiornare sé stesso.
#[derive(Clone, Debug, Deserialize)]
pub struct Testa {
    pub formato: u32,
    pub versione: String,
    pub launcher: VoceLauncher,
}

/// "1.2.3" come numeri confrontabili.
pub fn numero(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|p| if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) { None } else { p.parse().ok() });
    let r = [n.next()??, n.next()??, n.next()??];
    if n.next().is_some() { None } else { Some(r) }
}

/// Vero se `a` è più recente di `b`. Un numero illeggibile non è mai più recente.
pub fn piu_nuova(a: &str, b: &str) -> bool {
    match (numero(a), numero(b)) {
        (Some(a), Some(b)) => a > b,
        (Some(_), None) => true,
        _ => false,
    }
}

impl Voce {
    /// I nomi finiscono in percorsi su disco e in indirizzi: niente cartelle, niente nomi riservati di Windows.
    fn valida(&self) -> Result<(), String> {
        let n = &self.nome;
        let base = n.split('.').next().unwrap_or("").to_ascii_uppercase();
        let riservato = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")));
        let caratteri = !n.is_empty() && n.len() <= 80 && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        if !caratteri || riservato || n.starts_with('.') || n.ends_with('.') || n.contains("..") {
            return Err(format!("nome di file non ammesso: {n:?}"));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("impronta non valida per {n}"));
        }
        if self.byte == 0 || self.byte > MAX_BYTE {
            return Err(format!("dimensione non valida per {n}"));
        }
        Ok(())
    }
    /// Il file su disco è esattamente questo?
    pub fn uguale(&self, p: &Path) -> bool {
        p.metadata().is_ok_and(|m| m.is_file() && m.len() == self.byte) && impronta(p).is_ok_and(|h| h == self.sha256)
    }
}

impl Testa {
    pub fn leggi(b: &[u8]) -> Result<Testa, String> {
        let t: Testa = serde_json::from_slice(b).map_err(|e| format!("manifesto illeggibile: {e}"))?;
        numero(&t.versione).ok_or("versione non valida nel manifesto")?;
        numero(&t.launcher.versione).ok_or("versione del launcher non valida nel manifesto")?;
        t.launcher.file.valida()?;
        Ok(t)
    }
}

impl Manifesto {
    pub fn leggi(b: &[u8]) -> Result<Manifesto, String> {
        let t = Testa::leggi(b)?;
        if t.formato != FORMATO {
            return Err(format!("questa versione di Fucina richiede un launcher più recente (formato {})", t.formato));
        }
        let m: Manifesto = serde_json::from_slice(b).map_err(|e| format!("manifesto illeggibile: {e}"))?;
        m.pacchetto.valida()?;
        for (i, f) in m.file.iter().enumerate() {
            f.valida()?;
            if m.file[..i].iter().any(|g| g.nome.eq_ignore_ascii_case(&f.nome)) {
                return Err(format!("{} compare due volte nel manifesto", f.nome));
            }
        }
        if !m.file.iter().any(|f| f.nome == APP) {
            return Err(format!("nel manifesto manca {APP}"));
        }
        Ok(m)
    }
}

/// SHA-256 di un file, in esadecimale.
pub fn impronta(p: &Path) -> io::Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 18];
    loop {
        match f.read(&mut b)? {
            0 => return Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()),
            n => h.update(&b[..n]),
        }
    }
}

/// Estrae in `dove` solo i file elencati e controlla ogni impronta.
pub fn estrai(zip: &Path, file: &[Voce], dove: &Path) -> Result<(), String> {
    let z = File::open(zip).map_err(|e| format!("non riesco ad aprire il pacchetto: {e}"))?;
    let mut z = zip::ZipArchive::new(io::BufReader::new(z)).map_err(|e| format!("pacchetto rovinato: {e}"))?;
    for f in file {
        let mut dentro = z.by_name(&f.nome).map_err(|_| format!("nel pacchetto manca {}", f.nome))?;
        let p = dove.join(&f.nome);
        let mut fuori = File::create(&p).map_err(|e| format!("non riesco a scrivere {}: {e}", f.nome))?;
        // un byte in più del previsto basta a capire che il contenuto non è quello dichiarato
        io::copy(&mut (&mut dentro).take(f.byte + 1), &mut fuori).map_err(|e| format!("non riesco a scrivere {}: {e}", f.nome))?;
        fuori.sync_all().map_err(|e| format!("non riesco a scrivere {}: {e}", f.nome))?;
        drop(fuori);
        if !f.uguale(&p) {
            return Err(format!("{} non corrisponde all'impronta pubblicata", f.nome));
        }
        #[cfg(unix)]
        let _ = std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755));
    }
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;

    fn voce(nome: &str) -> Voce {
        Voce { nome: nome.into(), byte: 3, sha256: "a".repeat(64) }
    }
    fn manifesto() -> Manifesto {
        Manifesto { formato: 1, versione: "0.2.0".into(), data: "2026-12-25".into(), novita: vec![], pacchetto: voce("Fucina.zip"), file: vec![voce(APP), voce("fucina-cli.exe")], launcher: VoceLauncher { versione: "1.0.0".into(), file: voce("Fucina-Launcher.exe") } }
    }
    fn riletto(m: &Manifesto) -> Result<Manifesto, String> {
        Manifesto::leggi(&serde_json::to_vec(m).unwrap())
    }

    #[test]
    fn versioni() {
        assert!(piu_nuova("0.10.0", "0.9.9"));
        assert!(piu_nuova("1.0.0", "0.99.99"));
        assert!(!piu_nuova("0.2.0", "0.2.0"));
        assert!(!piu_nuova("0.1.9", "0.2.0"));
        for v in ["", "1", "1.2", "1.2.3.4", "1.2.x", "1.2.3-beta", "+1.2.3", "1..3", "99999999999.0.0"] {
            assert_eq!(numero(v), None, "{v}");
        }
        assert!(!piu_nuova("boh", "0.1.0"));
    }

    #[test]
    fn manifesto_valido_e_nomi_pericolosi() {
        assert_eq!(riletto(&manifesto()).unwrap(), manifesto());
        for n in ["../fucina.exe", "a/b.exe", "a\\b.exe", "C:x.exe", "", ".x", "x.", "NUL", "con.txt", "COM1.exe", "a..b", "x y.exe", "è.exe"] {
            let mut m = manifesto();
            m.file.push(voce(n));
            assert!(riletto(&m).is_err(), "{n:?} accettato");
        }
        let mut m = manifesto();
        m.file.push(voce("FUCINA.EXE"));
        assert!(riletto(&m).unwrap_err().contains("due volte"));
        let mut m = manifesto();
        m.file.remove(0);
        assert!(riletto(&m).unwrap_err().contains("manca fucina.exe"));
        let mut m = manifesto();
        m.pacchetto.sha256 = "zz".into();
        assert!(riletto(&m).is_err());
    }

    #[test]
    fn formato_futuro_ma_launcher_leggibile() {
        let b = br#"{"formato":2,"versione":"3.0.0","tutto":"diverso","launcher":{"versione":"2.0.0","nome":"Fucina-Launcher.exe","byte":9,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","altro":1}}"#;
        assert!(Manifesto::leggi(b).unwrap_err().contains("launcher più recente"));
        assert_eq!(Testa::leggi(b).unwrap().launcher.versione, "2.0.0");
    }
}
