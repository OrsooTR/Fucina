# Fucina

Editor 3D di VFX e animazioni per Roblox. Serve Windows 10 o 11 con una scheda grafica Vulkan o DirectX 12.

## Installazione e aggiornamenti
Apri **Fucina Launcher** e premi *Installa*: scarica l'ultima versione da [GitHub](https://github.com/OrsooTR/Fucina/releases) e crea i collegamenti. La prima volta Windows può fermarlo perché non è firmato: *Ulteriori informazioni* → *Esegui comunque*.

Poi usa sempre il collegamento **Fucina**: a ogni apertura il launcher controlla se c'è una versione nuova, la installa da solo e ti fa partire con quella. Senza internet apre la versione che hai.

- Fucina sta in `%LOCALAPPDATA%\Fucina`; impostazioni e recupero automatico in `%APPDATA%\Fucina`. Gli aggiornamenti non toccano né quelle né i tuoi progetti.
- Se una versione nuova ti dà problemi: menu `•••` → *Torna alla…*. Quella versione non verrà rimessa da sola.
- Per toglierla: menu `•••` → *Disinstalla*, oppure *App installate* di Windows.
- Da script: `"Fucina Launcher.exe" --silenzioso` aggiorna senza finestra, con `--avvia` la apre alla fine.

## Primo giro
1. Apri **Libreria** (`F7`), passa il mouse su una scheda per vederla muoversi, cliccala per regolarla e premi *Crea un nuovo effetto*.
2. Clicca un livello nella timeline o un oggetto nella scena; i parametri sono a destra.
3. Il rombo accanto a un valore crea una chiave nel punto della testina: da lì in poi il valore è animato.
4. `F12` mostra tutte le scorciatoie.

| Spazio | A cosa serve |
|---|---|
| Libreria | Circa 4.900 elementi in stile anime da regolare e aggiungere: effetti completi, forme 3D, particelle, texture, colori |
| Effetto | Livelli, timeline, curve: particelle, mesh, beam, fulmini, scie, luci, detriti, crateri, camera, schermo |
| Texture | Grafo di 95 nodi per texture, gradienti, materiali PBR e flipbook; nodo WGSL per scrivere shader tuoi |
| Mesh | 46 generatori e 18 modificatori; importa OBJ |
| Fluidi | Fuoco, fumo ed esplosioni simulati in 3D, poi trasformati in flipbook |
| Animazione | R15, R6 o rig tuoi, con IK, molle, inerzia, equilibrio, marker e controllo qualità |
| Export | Collegamento con Studio, pubblicazione degli asset, file PNG, OBJ e JSON |

## Libreria
- **24 elementi** (fuoco, ghiaccio, fulmine, ombra, manga…): cambiano forma delle lame, texture e colori. Le palline colorate a sinistra filtrano, quelle a destra vestono l'elemento scelto.
- Ogni elemento ha i suoi comandi: seme, scala, velocità, quantità, colori e i parametri della sua forma. Il dado prova una variante a caso.
- **Stella** = preferito. **Segnalibro** = salva tra i tuoi, con le regolazioni. *Salva l'effetto aperto* mette lì un tuo effetto intero, da riusare in altri progetti.
- Quello che aggiungi diventa livelli normali: puoi cambiare tutto. Il livello **Centro** sposta l'effetto intero.
- Le texture si possono mettere nel livello scelto, i colori applicare all'effetto aperto.

## Collegare Roblox Studio
1. In Fucina apri **Export** e premi **Installa il plugin di Studio** (scrive `Fucina.lua` nella cartella dei plugin locali).
2. Riavvia Studio e apri un posto. Alla prima connessione accetta la richiesta di parlare con `127.0.0.1`.
3. **Invia a Studio** costruisce l'effetto in `ReplicatedStorage.Fucina` e lo riproduce con un manichino.

**Dettaglio** decide quanto pesa: *Pieno* per i computer, *Leggero* per i telefoni. Il riquadro mostra quello che parte davvero.

Senza pubblicazione, texture e mesh esistono solo in quella sessione di Studio. Per usarle nel gioco attiva **Pubblica gli asset** e, in Studio, *File > Studio Settings > Advanced > Allow Local Plugins To Create Assets*.
Detail, Warp e AlphaErosion delle particelle sono ancora una beta di Studio: Fucina ti avvisa se li usi.

Nel gioco, da un LocalScript:

```lua
local Fucina = require(game.ReplicatedStorage.Fucina.Player)
local fx = Fucina.play("fendente_pesante", character)
fx.Event:Connect(function(nome) if nome == "Hit" then --[[ danno ]] end end)
```

Il danno e le regole restano sul server: `Fucina.play` è solo grafica e va eseguita su ogni client.
Per animare una creatura tua, selezionala in Studio e premi **Invia il rig selezionato a Fucina** nel pannello del plugin.

## Claude
`fucina-cli.exe mcp` è un server MCP: dà a Claude gli stessi comandi dell'interfaccia, con immagini di ciò che crea. Configurazione:

```json
{ "mcpServers": { "fucina": { "command": "C:\\Users\\IL_TUO_NOME\\AppData\\Local\\Fucina\\fucina-cli.exe", "args": ["mcp"] } } }
```

`fucina-cli.exe call look "{\"effect\":\"slash\"}"` esegue un singolo strumento da script; `fucina-cli.exe tools` li elenca.
L'app ascolta solo su questo PC (`127.0.0.1`), con un codice segreto, e rifiuta le richieste delle pagine web.

## Sorgenti
Rust, quattro moduli: `crates/core` (dati, animazione, mesh, export), `crates/app` (GPU, interfaccia, server), `crates/cli`, `crates/launcher`.
`cargo run --release -p fucina` avvia l'app. `cargo test` prova il nucleo. `tests/roblox/run.sh` prova plugin e runtime in un Roblox simulato costruito dal dump ufficiale delle API.
Font Inter e JetBrains Mono (`crates/app/assets`), Bangers e Dela Gothic One (`crates/core/assets`), licenza OFL.
