# Novità di Fucina

Il launcher mostra queste note. La sezione più in alto è la versione che verrà pubblicata.

## 0.4.2 - 2026-12-25

- **Collegamento con Studio** riparato: le versioni recenti di Studio rifiutano l'indirizzo `127.0.0.1`, ora il plugin usa `localhost`.
- Nel pannello di Studio lo stato è in alto, sopra i pulsanti.

## 0.4.1 - 2026-12-25

- **Plugin di Studio**: il pannello si apre da solo e il suo pulsante lo apre e lo chiude. Prima il primo clic metteva in pausa il collegamento.
- Il pannello dice se è collegato e, quando non lo è, perché. Studio non chiede permessi: le istruzioni che lo dicevano erano sbagliate.
- Il plugin già installato si aggiorna da solo quando apri Fucina.

## 0.4.0 - 2026-12-25

- **Materiali di Blender**: rumore, rampe, maschere e miscele di nodi arrivano come texture, con trasparenza e luce. Quelli animati diventano un flipbook con gli stessi tempi. Basta mandare gli oggetti, o importare il file .blend.
- **Particelle, nodi geometrici e raccolte** di Blender diventano pezzi dell'effetto, con il loro movimento.
- Più immagini sullo stesso oggetto finiscono in una texture sola.
- Sul bordo di anelli, onde e strisce non compare più una riga sottile, e i flipbook sulle mesh non mostrano più pezzi del fotogramma accanto.
- Sulle superfici Energia la texture scorre anche in Roblox, non solo nell'anteprima.

## 0.3.1 - 2026-12-25

- Da Blender passano anche gli oggetti con immagini incorporate nel file: prima l'invio si fermava con un errore.
- Le texture moltiplicate per un colore tengono la loro tinta.
- Se un oggetto non si può leggere, gli altri partono lo stesso e Fucina dice quale e perché.

## 0.3.0 - 2026-12-25

- **Modellazione 3D** dentro Fucina: vertici, spigoli e facce con estrusione, rientro, smusso, tagli, scultura, pittura, operazioni tra solidi e texture stesa sul modello. Si lavora anche nella scena, con l'effetto attorno.
- **Rompi in pezzi** e falli volare: ogni frammento è chiuso, con le facce interne da colorare.
- **Blender collegato dal vivo**: una mesh aperta nei due programmi si aggiorna da sola da entrambe le parti. Oggetti animati, tessuti, fluidi e shape key di Blender diventano livelli dell'effetto.
- **Animazioni con Blender**: il rig di Roblox con ossa e chiavi, andata e ritorno. Le animazioni di Mixamo e Rigify si adattano a R15.
- **Importa** GLB, GLTF, OBJ, FBX, BLEND, STL, PLY, USD, ABC, DAE, BVH e JPG, anche trascinando il file. **Esporta** effetti e mesh in GLB.
- Un'operazione regolata col mouse è un solo passo di Annulla, e i pannelli laterali tengono la larghezza scelta.
- Se qualcosa va storto l'app si riprende e il lavoro resta al sicuro.

## 0.2.0 - 2026-12-25

- **Libreria** con circa 4.900 elementi in stile anime, tutti regolabili: effetti completi, forme 3D, particelle, texture e colori. Lame, vetri che si spaccano, mezzelune, eruzioni, raggi, aure, ali, scudi, spine, fulmini, fumo.
- **24 elementi** (fuoco, ghiaccio, fulmine, ombra, manga…) cambiano insieme forma, texture e colori di un effetto.
- Anteprime dal vivo, ricerca, preferiti e una sezione **I miei** per salvare le tue varianti e i tuoi effetti.
- 26 generatori nuovi di forme 3D e 20 nodi nuovi per le texture disegnate.
- Superficie **energia**: forme solide che brillano, con la profondità giusta anche in Studio.
- Export con tre livelli di **dettaglio** e il peso dell'effetto sempre in vista. Le mesh pesano molto meno di prima.
- Il controllo qualità avvisa se una particella mostra un bordo tagliato.
- **Fucina Launcher** installa Fucina, la aggiorna da solo a ogni apertura e la avvia.
- Menu **Aiuto**: manuale, ricerca degli aggiornamenti, registro degli errori e versione in uso.

## 0.1.0 - 2026-12-25

- **Effetti**: 16 tipi di livello su una timeline con curve, dalle particelle ai crateri, e 14 preset da modificare.
- **Texture e materiali**: grafo di 75 nodi per texture, gradienti, materiali PBR e flipbook, con un nodo per scrivere shader tuoi.
- **Mesh e fluidi**: 20 generatori, 17 modificatori, fuoco e fumo simulati in 3D.
- **Animazione**: R15, R6 e creature tue, con IK, molle, inerzia ed equilibrio.
- **Export**: un plugin di Studio costruisce l'effetto nel posto aperto e lo riproduce.
- **Claude** può usare gli stessi comandi dell'interfaccia.
