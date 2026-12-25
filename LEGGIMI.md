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
| Mesh | Modellazione a mano, 45 generatori e 19 modificatori |
| Fluidi | Fuoco, fumo ed esplosioni simulati in 3D, poi trasformati in flipbook |
| Animazione | R15, R6 o rig tuoi, con IK, molle, inerzia, equilibrio, marker e controllo qualità |
| Export | Collegamento con Studio e Blender, pubblicazione degli asset, file PNG, OBJ, GLB e JSON |

## Libreria
- **24 elementi** (fuoco, ghiaccio, fulmine, ombra, manga…): cambiano forma delle lame, texture e colori. Le palline colorate a sinistra filtrano, quelle a destra vestono l'elemento scelto.
- Ogni elemento ha i suoi comandi: seme, scala, velocità, quantità, colori e i parametri della sua forma. Il dado prova una variante a caso.
- **Stella** = preferito. **Segnalibro** = salva tra i tuoi, con le regolazioni. *Salva l'effetto aperto* mette lì un tuo effetto intero, da riusare in altri progetti.
- Quello che aggiungi diventa livelli normali: puoi cambiare tutto. Il livello **Centro** sposta l'effetto intero.
- Le texture si possono mettere nel livello scelto, i colori applicare all'effetto aperto.

## Modellare
In **Mesh** premi *Nuova* e scegli una forma, oppure apri una mesh qualunque e premi *Modella a mano* (`Tab`). Dalla scena di un effetto: scegli un livello mesh e premi *Modella nella scena*, così vedi il resto dell'effetto attorno.

| Tasto | Cosa fa |
|---|---|
| `1` `2` `3` | Vertici, spigoli, facce |
| `Q` `I` `B` | Estrudi, rientra, smussa: muovi il mouse o scrivi un numero, la rotella cambia i passi |
| `L` `K` | Taglio ad anello, taglio con una linea |
| `W` `E` `R` | Sposta, ruota, scala; con Maiusc trascinando una freccia estrudi |
| `S` `P` `V` | Scolpisci, dipingi, torna a scegliere |
| `A` `Ctrl+I` `+` `-` | Tutto, inverti, allarga, restringi la selezione |
| `Z` `O` `.` | Raggi X, spostamento morbido, inquadra |
| Tasto destro | Ruota la vista; un clic apre il menu delle operazioni |

Ogni operazione resta regolabile nel riquadro in alto a destra finché non ne fai un'altra. **Rompi in pezzi** divide un solido chiuso; *Fai volare i pezzi* li lancia, già animati. Sotto trovi la texture stesa sul modello, lo specchio e la suddivisione dal vivo.

## Blender
1. Nel menu **Blender** in alto scegli cosa portare: l'effetto, la mesh o l'animazione. Blender si apre da solo; la prima volta Fucina ci aggiunge il suo collegamento, un add-on. Serve Blender 4.2 o più recente.
2. In Blender il pannello **Fucina** è nella barra laterale della vista 3D (`N`).

- **Mesh**: le due copie restano allineate. Modifichi da una parte e l'altra segue, anche a metà di un'estrusione in Blender. Un oggetto con modificatori arriva già calcolato, ma allora comanda Blender.
- **Oggetti di Blender nell'effetto**: *Manda › Nell'effetto* li mette al loro posto con movimento, comparsa, colori e luce. Tessuti, fluidi, shape key e nodi diventano una sequenza di forme.
- **Materiali**: quelli fatti con i nodi (rumore, rampe di colore, maschere, miscele) si cuociono in una texture con la loro trasparenza e la loro luce. Se si muovono diventano un flipbook con gli stessi tempi. Lato e fotogrammi si scelgono in *Manda*. Ciò che dipende dallo sguardo o dalle luci (Fresnel, ombre toon) resta fermo.
- **Copie**: particelle, nodi geometrici e raccolte. Quelle ferme si fondono in un modello solo, quelle in movimento diventano un pezzo ciascuna, fino a 150 per oggetto.
- **Animazioni**: *Prendi personaggio e animazione* crea il rig di Roblox con ossa e chiavi. *Manda l'animazione* accetta anche armature tue, di Mixamo o di Rigify, e le adatta a R15.
- **Effetti**: arrivano in Blender i pezzi 3D in movimento, con le texture. Particelle, nastri e luci restano in Fucina.

Senza collegamento: *File › Importa* o trascina un file nella finestra. GLB, GLTF e OBJ li apre Fucina; FBX, BLEND, STL, PLY, USD, ABC, DAE e BVH li legge Blender, senza aprirsi. Nello spazio Effetto i modelli diventano livelli, negli altri finiscono tra le mesh. *Esporta in GLB* è nel menu di effetti e mesh (tasto destro) e nella pagina Export.

## Collegare Roblox Studio
1. In Fucina apri **Export** e premi **Installa il plugin di Studio** (scrive `Fucina.lua` nella cartella dei plugin locali).
2. Riavvia Studio e apri un posto. Il pannello **Fucina** dice *Collegato a Fucina*: di solito Studio non chiede permessi, perché è un plugin locale. Se il pannello è chiuso, aprilo dalla scheda *Plugin*.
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
L'add-on di Blender è in `blender/fucina_ponte` (licenza GPL 3 o successiva, come chiede Blender). `cargo run --release -p fucina` avvia l'app. `cargo test` prova il nucleo. `tests/roblox/run.sh` prova plugin e runtime in un Roblox simulato costruito dal dump ufficiale delle API.
Font Inter e JetBrains Mono (`crates/app/assets`), Bangers e Dela Gothic One (`crates/core/assets`), licenza OFL.
