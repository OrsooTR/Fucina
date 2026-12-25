# Fucina

Editor 3D di VFX e animazioni per Roblox, per Windows 10 e 11: una libreria di migliaia di effetti anime, modellazione, particelle, fulmini, fluidi, texture a nodi, animazioni R15, R6 e creature tue, collegamento dal vivo con Blender. Quello che crei passa in Roblox Studio con un clic.

![Fucina: un effetto con mesh, particelle e luci nella finestra principale](docs/schermata.jpg)

## Installare

**[Scarica Fucina Launcher](https://github.com/OrsooTR/Fucina/releases/latest/download/Fucina-Launcher.exe)**, aprilo e premi *Installa*. Da quel momento si aggiorna da solo a ogni apertura.

L'eseguibile non è firmato, quindi la prima volta Windows può fermarlo: *Ulteriori informazioni* → *Esegui comunque*.

Il manuale è in [LEGGIMI.md](LEGGIMI.md), le novità di ogni versione in [NOVITA.md](NOVITA.md).

## Pubblicare una versione

1. Alza `version` in `Cargo.toml`.
2. Aggiungi in cima a `NOVITA.md` una sezione `## x.y.z - aaaa-mm-gg`: è il testo che mostra il launcher.
3. Fai push su `main`.

GitHub Actions esegue le prove, compila gli eseguibili Windows e crea la release; il launcher la trova alla prossima apertura. Se la versione in `Cargo.toml` è già pubblicata partono solo le prove. Il launcher ha una versione sua, in `crates/launcher/Cargo.toml`: va alzata solo quando cambia lui.

## Sorgenti

| Cartella | Contenuto |
|---|---|
| `crates/core` | Dati del progetto, timeline, animazione, mesh, export |
| `crates/app` | Motore grafico, interfaccia, server locale per Studio e Claude |
| `crates/cli` | Riga di comando e server MCP |
| `crates/launcher` | Installazione, aggiornamenti, avvio |
| `studio` | Plugin di Roblox Studio e runtime che riproduce gli effetti in gioco |
| `blender` | Add-on che collega Blender a Fucina |
| `tests` | Prove del plugin in un Roblox simulato e del launcher contro un GitHub finto |

```
cargo run --release -p fucina     avvia l'app
cargo test --workspace            prove
./build_win.sh                    eseguibili Windows da Linux, con mingw-w64
```
