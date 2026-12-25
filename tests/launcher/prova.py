#!/usr/bin/env python3
"""Prove del launcher contro il GitHub finto, su una cartella usa e getta.

    python3 tests/launcher/prova.py <fucina-launcher>             sul sistema attuale
    python3 tests/launcher/prova.py --wine <fucina-launcher.exe>  con Wine (vedi WINE_AVVIO)
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

QUI = Path(__file__).resolve().parent
sys.path[:0] = [str(QUI), str(QUI.parent.parent / "rilascio")]
import pacchetto
from finto_github import GitHub

EXE = Path(sys.argv[-1]).resolve()
T = Path(tempfile.mkdtemp(prefix="fucina launcher è "))
NOTE = [{"versione": v, "data": "2026-12-25", "testo": f"- Novità della {v}"} for v in ("0.4.0", "0.3.0", "0.2.0", "0.1.0")]
gh = GitHub()
fatte = 0


def ok(c, cosa):
    global fatte
    if not c:
        for f in sorted(T.rglob("Fucina/**/*")):
            print("   ", f.relative_to(T))
        sys.exit(f"FALLITA: {cosa}")
    fatte += 1
    print("  ok ", cosa)


def pubblica(v, esce=0, v_launcher="1.0.0", launcher=None, dimensione=400_000):
    """Una versione finta: al posto dell'app c'è uno script che annota di essere stato aperto."""
    d = T / "file" / v
    d.mkdir(parents=True, exist_ok=True)
    app = d / "fucina.exe"
    app.write_text(f"#!/bin/sh\necho '{v}' \"$@\" >> \"$PROVA_AVVII\"\n[ {esce} = 0 ] && sleep ${{PROVA_RESTA:-0}}\nexit {esce}\n")
    app.write_bytes(app.read_bytes() + b"\n# " + os.urandom(dimensione // 2).hex().encode())
    (d / "fucina-cli.exe").write_text(f"cli {v}")
    (d / "LEGGIMI.md").write_text("manuale")
    pacchetto.crea([app, d / "fucina-cli.exe", d / "LEGGIMI.md"], launcher or EXE, T / "rel" / v, v, v_launcher, [n for n in NOTE if n["versione"] <= v])
    gh.pubblica(v, T / "rel" / v)


class Computer:
    """Un utente finto con la sua cartella dei programmi."""

    def __init__(self, nome):
        self.casa = T / nome
        self.casa.mkdir()
        self.dir = self.casa / "Fucina"
        self.avvii = self.casa / "avvii.txt"
        self.env = {"PATH": "/usr/bin:/bin", "HOME": str(self.casa), "LOCALAPPDATA": str(self.casa), "TMPDIR": str(self.casa), "FUCINA_HOME": str(self.casa / "dati"), "FUCINA_GITHUB": gh.indirizzo, "PROVA_AVVII": str(self.avvii)}

    def gira(self, *a, exe=EXE, attesa=90, **env):
        r = subprocess.run([str(exe), *a], env={**self.env, **env}, capture_output=True, text=True, timeout=attesa)
        self.testo = r.stdout + r.stderr
        return r.returncode

    def stato(self):
        return json.loads((self.dir / "launcher.json").read_text())

    def sano(self, v):
        s = self.stato()
        ok(s["installata"]["numero"] == v and all(pacchetto.voce(self.dir / f["nome"]) == f for f in s["installata"]["file"]), f"{v} installata, impronte giuste")

    def avviate(self):
        return self.avvii.read_text().split("\n")[:-1] if self.avvii.exists() else []


def giro_normale():
    print("installazione, aggiornamento, avvio")
    pubblica("0.1.0")
    pc = Computer("normale")
    r = pc.gira("--silenzioso"); print(pc.testo) if r else None
    ok(r == 0, "prima installazione")
    pc.sano("0.1.0")
    mio = pc.dir / "Fucina Launcher.exe"
    ok(mio.read_bytes() == EXE.read_bytes(), "il launcher si è messo nella cartella di Fucina")
    ok(not (pc.dir / "scarico").exists() and not (pc.dir / "nuova").exists(), "nessun file di lavoro lasciato in giro")
    n = len(gh.richieste)
    ok(pc.gira("--silenzioso", exe=mio) == 0 and len(gh.richieste) - n == 3, "già aggiornata: scarica solo il manifesto")
    pubblica("0.2.0")
    ok(pc.gira("--silenzioso", "--avvia", "mio progetto.fucina", exe=mio) == 0, "aggiorna e apre")
    pc.sano("0.2.0")
    ok(pc.avviate() == ["0.2.0 mio progetto.fucina"], "apre la versione nuova passando il progetto")
    ok(pc.stato()["precedente"]["numero"] == "0.1.0" and "0.1.0" in (pc.dir / "precedente/fucina.exe").read_text(errors="ignore"), "tiene da parte la 0.1.0")
    ok(pc.gira("--silenzioso") == 0 and pc.stato()["installata"]["numero"] == "0.2.0", "il file scaricato all'inizio passa la mano alla copia installata")
    (pc.dir / "fucina.exe").write_text("rovinata")
    ok(pc.gira("--silenzioso", exe=mio) == 0, "file rovinato: lo rimette")
    pc.sano("0.2.0")
    (pc.dir / "fucina-cli.exe").unlink()
    ok(pc.gira("--silenzioso", exe=mio) == 0, "file mancante: lo rimette")
    pc.sano("0.2.0")
    return pc, mio


def rete(pc, mio):
    print("rete capricciosa")
    pubblica("0.3.0", dimensione=3_000_000)
    gh.guasti = {"taglia": 400_000}
    n = len(gh.richieste)
    ok(pc.gira("--silenzioso", exe=mio) == 0, "connessione che cade di continuo")
    pc.sano("0.3.0")
    ripresi = [r for u, r in gh.richieste[n:] if u.startswith("/oggetti") and r]
    ok(len(ripresi) >= 3, f"il download riprende da dove era ({len(ripresi)} riprese)")
    pubblica("0.4.0", dimensione=600_000)
    for nome, g in [("GitHub risponde 503", {"codice": 503}), ("release sparita", {"codice": 404}), ("GitHub finto spento", None)]:
        gh.guasti = g or {}
        ind = {} if g else {"FUCINA_GITHUB": "http://127.0.0.1:9"}
        ok(pc.gira("--silenzioso", "--avvia", exe=mio, **ind) == 0 and pc.avviate()[-1].startswith("0.3.0"), f"{nome}: apre la versione installata")
    gh.guasti = {"rovina": 1}
    ok(pc.gira("--silenzioso", exe=mio) == 0, "un file arrivato rovinato viene riscaricato")
    pc.sano("0.4.0")
    pubblica("0.4.1")
    gh.guasti = {"rovina": 99}
    ok(pc.gira("--silenzioso", exe=mio) == 0 and "impronta" in pc.testo, "file sempre rovinato: non lo installa e lo dice")
    pc.sano("0.4.0")
    gh.guasti = {"niente_ripresa": True, "taglia": 0}
    ok(pc.gira("--silenzioso", exe=mio) == 0, "server senza ripresa")
    pc.sano("0.4.1")
    gh.guasti = {}
    vuoto = Computer("vuoto")
    ok(vuoto.gira("--silenzioso", FUCINA_GITHUB="http://127.0.0.1:9") == 1 and "internet" in vuoto.testo, "prima installazione senza rete: lo spiega")
    ok(not vuoto.dir.exists(), "e non lascia cartelle a metà")


def interrotto():
    print("spento a metà download")
    pubblica("0.5.0", dimensione=6_000_000)
    pc = Computer("spento")
    gh.guasti = {"lento": 0.01}
    p = subprocess.Popen([str(EXE), "--silenzioso"], env=pc.env, stdout=subprocess.PIPE, text=True)
    parte = pc.dir / "scarico/Fucina-0.5.0-windows-x64.zip.parte"
    t = time.time()
    while not (parte.exists() and parte.stat().st_size > 500_000) and time.time() - t < 30:
        time.sleep(0.05)
    p.kill()
    p.wait()
    gia = parte.stat().st_size
    gh.guasti = {}
    n = len(gh.richieste)
    ok(pc.gira("--silenzioso") == 0, "riaperto dopo lo spegnimento")
    ok(f"bytes={gia}-" in [r for _, r in gh.richieste[n:]], f"riprende da {gia} byte")
    pc.sano("0.5.0")


def launcher_nuovo(pc, mio):
    print("il launcher aggiorna sé stesso")
    nuovo = T / "launcher nuovo"
    nuovo.write_text(f"#!/bin/sh\n[ \"$1\" = --versione ] && {{ echo 9.0.0; exit; }}\necho \"launcher 9.0.0 $@\" >> \"$PROVA_AVVII\"\n")
    pubblica("0.6.0", v_launcher="9.0.0", launcher=nuovo)
    ok(pc.gira("--silenzioso", exe=mio) == 0, "trova un launcher più recente")
    ok(pc.avviate()[-1] == "launcher 9.0.0 --interno --silenzioso", "lo mette al suo posto e gli passa la mano")
    ok(pc.stato()["launcher"] == "9.0.0" and mio.read_bytes() == nuovo.read_bytes(), "la copia installata è quella nuova")
    shutil.copy(EXE, mio)
    guasto = T / "launcher guasto"
    guasto.write_text("#!/bin/sh\nexit 3\n")
    pubblica("0.6.1", v_launcher="9.1.0", launcher=guasto)
    ok(pc.gira("--silenzioso", exe=mio) == 0, "launcher nuovo che non si apre: resta quello attuale")
    ok(mio.read_bytes() == EXE.read_bytes(), "l'eseguibile non è stato toccato")
    pc.sano("0.6.1")


def app_che_cade(pc, mio):
    print("app che si chiude da sola")
    pubblica("0.7.0", esce=7)
    ok(pc.gira("--silenzioso", "--avvia", exe=mio) == 1 and "codice 7" in pc.testo, "lo riconosce e riporta il codice")


def disinstalla(pc, mio):
    print("rimozione")
    (pc.dir / "appunti.txt").write_text("miei")
    ok(pc.gira("--silenzioso", "--disinstalla", exe=mio) == 0, "rimuove Fucina")
    ok([p.name for p in pc.dir.iterdir()] == ["appunti.txt"], "toglie solo i propri file")
    ok(pc.gira("--silenzioso", "--disinstalla") == 1, "una seconda volta dice che non c'è nulla")


try:
    pc, mio = giro_normale()
    rete(pc, mio)
    interrotto()
    launcher_nuovo(pc, mio)
    app_che_cade(pc, mio)
    disinstalla(pc, mio)
    print(f"{fatte} controlli superati")
finally:
    shutil.rmtree(T, ignore_errors=True)
