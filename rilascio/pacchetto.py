#!/usr/bin/env python3
"""Prepara i file di una release: pacchetto dell'app, launcher, manifesto e note.

    python3 rilascio/pacchetto.py <cartella con gli exe> <cartella di uscita>
"""
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

RADICE = Path(__file__).resolve().parent.parent
FORMATO = 1  # deve restare uguale a FORMATO in crates/launcher/src/pacchetto.rs
NOTE_NEL_LAUNCHER = 8


def versione(cargo: Path) -> str:
    """La prima `version = "x.y.z"` del file: quella dello spazio di lavoro o del modulo."""
    v = re.search(r'^version = "(\d+\.\d+\.\d+)"', cargo.read_text(encoding="utf-8"), re.M)
    if not v:
        sys.exit(f"nessuna versione x.y.z in {cargo}")
    return v[1]


def novita(testo: str) -> list:
    """Le sezioni `## 0.2.0 - 2026-12-25` di NOVITA.md, dalla più recente."""
    pezzi = re.split(r"^## (\d+\.\d+\.\d+) - (\d{4}-\d{2}-\d{2})\s*$", testo, flags=re.M)
    return [{"versione": v, "data": d, "testo": t.strip()} for v, d, t in zip(pezzi[1::3], pezzi[2::3], pezzi[3::3])]


def voce(p: Path, nome: str = "") -> dict:
    b = p.read_bytes()
    return {"nome": nome or p.name, "byte": len(b), "sha256": hashlib.sha256(b).hexdigest()}


def crea(file: list, launcher: Path, uscita: Path, v: str, v_launcher: str, note: list) -> dict:
    """Scrive in `uscita` tutto quello che va allegato alla release e restituisce il manifesto."""
    uscita.mkdir(parents=True, exist_ok=True)
    zip_ = uscita / f"Fucina-{v}-windows-x64.zip"
    with zipfile.ZipFile(zip_, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for p in file:
            # data fissa: gli stessi file danno sempre lo stesso pacchetto
            i = zipfile.ZipInfo(p.name, (2026, 1, 1, 0, 0, 0))
            i.compress_type, i.external_attr = zipfile.ZIP_DEFLATED, 0o644 << 16
            z.writestr(i, p.read_bytes(), compresslevel=9)
    fuori = uscita / "Fucina-Launcher.exe"
    fuori.write_bytes(launcher.read_bytes())
    m = {
        "formato": FORMATO,
        "versione": v,
        "data": next((n["data"] for n in note if n["versione"] == v), ""),
        "novita": note[:NOTE_NEL_LAUNCHER],
        "pacchetto": voce(zip_),
        "file": [voce(p) for p in file],
        "launcher": {"versione": v_launcher, **voce(fuori)},
    }
    (uscita / "fucina.json").write_text(json.dumps(m, ensure_ascii=False, indent=1), encoding="utf-8")
    return m


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    exe, uscita = map(Path, sys.argv[1:])
    v, vl = versione(RADICE / "Cargo.toml"), versione(RADICE / "crates/launcher/Cargo.toml")
    note = novita((RADICE / "NOVITA.md").read_text(encoding="utf-8"))
    if not note or note[0]["versione"] != v:
        sys.exit(f"NOVITA.md deve cominciare con la sezione della {v}")
    file, launcher = [exe / "fucina.exe", exe / "fucina-cli.exe", RADICE / "LEGGIMI.md"], exe / "fucina-launcher.exe"
    # la versione scritta dentro gli eseguibili deve essere quella che si pubblica
    for p, atteso in [(file[0], v), (launcher, vl)]:
        chiave, valore = "FileVersion\0".encode("utf-16-le"), f"{atteso}\0".encode("utf-16-le")
        if not re.search(re.escape(chiave) + rb"(\0\0)?" + re.escape(valore), p.read_bytes()):
            sys.exit(f"{p.name} non è la versione {atteso}: va ricompilato")
    # sul PC di chi scarica non ci sono le librerie del compilatore
    for p in [*file[:2], launcher]:
        for dll in (b"libgcc_s", b"libwinpthread", b"libstdc++"):
            if dll in p.read_bytes().lower() and re.search(dll + rb"[\w.-]*\.dll\0", p.read_bytes()):
                sys.exit(f"{p.name} ha bisogno di {dll.decode()}: va collegata dentro l'eseguibile")
    m = crea(file, launcher, uscita, v, vl, note)
    (uscita / "note.md").write_text(note[0]["testo"] + "\n\n**Per installare o aggiornare** scarica `Fucina-Launcher.exe` e aprilo: il resto lo fa lui.\n", encoding="utf-8")
    print(f"Fucina {v}, launcher {vl}: {m['pacchetto']['byte'] / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
