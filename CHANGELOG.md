# Changelog

🇮🇹 Le voci sono in italiano, con un riassunto in inglese. · 🇬🇧 Entries are in Italian with an English summary.

## 1.2.2

- **Pagella di qualità corretta quando il film cambia velocità** (es. un PAL a 25 fps riportato a 24 con VapourSynth): prima confrontava scene diverse e dava voti vicini allo zero, ora abbina i fotogrammi per numero. *Quality report fixed when the film changes speed (e.g. PAL 25 fps restored to 24): frames are now matched by number.*
- **Pagella più precisa da MP4 a MKV a 23,976 e 24 fps**: i due contenitori arrotondano i tempi in modo diverso e alcuni fotogrammi venivano confrontati con quello accanto, abbassando il voto. Corretto anche il confronto con il deinterlacciamento a frequenza doppia. *More accurate scores for MP4 → MKV at 23.976/24 fps and for double-rate deinterlacing.*
- Se lo script VapourSynth cambia il numero o la frequenza dei fotogrammi in modo non confrontabile, la pagella viene saltata invece di dare un voto senza senso. *The report is skipped when a VapourSynth script makes the two files impossible to compare.*
- **Gli avvisi di VapourSynth sui plugin di vecchia generazione non sono più anomalie**: un lavoro riuscito con filtri VapourSynth risulta di nuovo "Completato", e le anomalie vere non restano più nascoste dietro 25 avvisi innocui. *Harmless VapourSynth "API3 deprecated" plugin warnings are no longer reported as anomalies.*

## 1.2.1

- **Fusione versioni: corretto un errore che fermava il lavoro prima della codifica** con il messaggio "Verifica degli indici: troppo pochi campioni affidabili": il controllo dei fotogrammi della versione HD guardava quelli della guida. *Version merge: fixed a frame check that stopped the job before encoding.*
- **Fusione versioni compatibile con ffmpeg 9**, che ha eliminato una vecchia opzione usata nell'analisi. *Version merge now works with ffmpeg 9.*
- Con ffmpeg 9 non vengono più segnalati come anomalie alcuni avvisi innocui su metadati e sottotitoli. *Harmless ffmpeg 9 warnings are no longer reported as anomalies.*
- A lavoro finito il tempo indicato comprende anche la codifica, non solo la pagella di qualità. *Elapsed time now covers encoding too, not just the quality report.*

## 1.2.0

- **Fusione versioni: sincronizzazione dell'audio misurata da sola.** Il pulsante *Misura il ritardo* confronta musica ed effetti sonori di ogni traccia audio della guida con l'audio della versione HD (che è a tempo con le sue immagini) nei tratti in comune: funziona anche se la lingua è diversa e dice quanto è affidabile il valore, segnalando se il ritardo cambia lungo il film. Provato su *Latitudine Zero*: −240 ms per la traccia italiana, il valore trovato a orecchio era −250. *Version merge: automatic audio delay measurement against the HD audio, even across languages.*
- **Tracce audio della guida una per una**: includi/escludi, lingua, ritardo e traccia predefinita; **prova A/B** con due spezzoni di 30 secondi (audio com'è e audio corretto) da ascoltare prima di codificare. *Per-track language, delay and default flag, with A/B test clips.*
- **IA locale facoltativa**: se sul PC (o in rete) è acceso **Basalt / Strata**, **Ollama**, **LM Studio** o **VoiceStudio**, Steflix Studio lo trova da solo e lo usa via API; altrimenti tutto funziona come prima. Nessun modello è incluso nel programma. Sezione *Impostazioni › IA locale* con stato dei servizi, indirizzi e modello. *Optional local AI: Basalt/Strata, Ollama, LM Studio and VoiceStudio are detected automatically and used through their APIs.*
- **🤖 Spiega con IA**: sui lavori non riusciti, l'IA legge comando e log e spiega nella lingua dell'interfaccia cosa è andato storto e cosa cambiare. *Explain failed jobs with AI.*
- **🎧 Riconosci lingua**: nella pagina *Audio* e nella Fusione, un servizio audio (VoiceStudio o server Whisper) ascolta 40 secondi della traccia e ne imposta la lingua. *Detect audio track language.*
- **Seconda opinione IA nella Fusione**: un modello che legge le immagini ricontrolla i tratti HD brevi (dove un errore si vedrebbe di più) mostrando guida e HD affiancate; le scene giudicate diverse si possono riportare alla guida con un clic. *AI second opinion on short HD stretches in Version merge.*

## 1.1.0

- **Nuova sezione "Fusione versioni"**: ricostruisce un film da due edizioni diverse dello stesso titolo. Dalla *guida* (es. la versione italiana) si tengono montaggio, audio e sottotitoli; dove le scene coincidono si usa il video della *versione HD* (anche con montaggio diverso); le scene presenti solo nella guida vengono ripulite, ingrandite e adattate in colore e inquadratura. *New "Version merge" section: rebuilds a film from two editions, keeping the cut/audio of one and the HD video of the other where scenes match.*
- Tutto automatico: riconosce da solo la velocità relativa (stessi fotogrammi, PAL accelerato, 25 fps in tempo reale), l'inquadratura e il colore; abbina le scene fotogramma per fotogramma, sistema i passaggi sui tagli, evita i fermo immagine quando la guida allunga un'inquadratura e controlla ogni fotogramma prima della codifica. *Automatic speed, framing and colour matching, frame-by-frame verification.*
- **Rapporto visivo** (HTML): percentuale in HD, barra del film, elenco con miniature delle scene presenti solo nella guida. *Visual report with timeline and thumbnails.*
- Prima di codificare viene verificata la numerazione dei fotogrammi in VapourSynth; la codifica usa NVEncC HEVC 10 bit (o x265) e unisce audio, sottotitoli e capitoli della guida, con ritardo regolabile. *Index check in VapourSynth, NVEncC/x265 encode, mux with the guide's audio and subtitles.*
- Procedimento messo a punto ricostruendo *Latitudine Zero* (1969): versione italiana SD + versione giapponese HD. *Developed while rebuilding Latitude Zero (1969).*

## 1.0.8

- **Nuove lingue: francese, tedesco e spagnolo**, oltre a italiano e inglese. Si scelgono in *Impostazioni* o con il selettore IT · EN · FR · DE · ES in basso a sinistra; il programma parte sempre in italiano finché non scegli un'altra lingua. Sono tradotti anche i messaggi del motore (anomalie, avvisi, errori). *New languages: French, German and Spanish.*
- Date e orari (fine prevista della coda) nel formato della lingua scelta. *Dates and times follow the chosen language.*

## 1.0.7

- **Niente sospensione durante la coda**: finché la coda è attiva Windows non va in sospensione (lo schermo può spegnersi). *The PC no longer goes to sleep while the queue is running.*
- **Controllo dello spazio su disco**: prima di ogni lavoro si confronta il peso stimato con lo spazio libero; se non basta il lavoro non parte e compare un avviso. Durante la codifica, se restano meno di 1 GB, la coda va in pausa. *Disk space check before each job and pause when the disk is nearly full.*
- **Nomi automatici dei file**: modello del nome in *Impostazioni* con {titolo}, {anno}, {risoluzione}, {codec}, {hdr}, {audio}… Titolo e anno vengono ricavati dal nome del file; si possono creare sottocartelle (stile Plex/Jellyfin). Il nome si aggiorna da solo quando cambi codec o risoluzione. *Automatic file names from a template, with subfolders.*
- **Sottotitoli forzati**: all'apertura vengono riconosciute le tracce che coprono solo i tratti in lingua straniera (dalle statistiche di mkvmerge o dal titolo) e segnate come forzate; se sono nella lingua dell'audio diventano anche predefinite. Pulsante *Cerca sottotitoli forzati* per l'analisi completa del file. *Forced subtitle detection.*

## 1.0.6

- **Pagella di qualità**: a fine lavoro il file viene confrontato con l'originale (VMAF) in 6 punti del film. In coda compare il voto; cliccandolo si apre la pagella con grafico, tratto peggiore e consiglio (alzare o abbassare il bitrate). Si può disattivare in *Impostazioni*. *Quality report: VMAF comparison with the original at the end of each job, with chart and advice.*
- **Grana pellicola** per SVT-AV1: selettore Nessuna / Leggera / Media / Forte / Molto forte nella pagina *Video*. *Film grain synthesis for SVT-AV1.*
- **IA NVIDIA RTX** nella pagina *Filtri* (NVEncC): upscaling RTX Video Super Resolution con un clic (→ 4K, 1440p, 1080p) e RTX Video HDR (SDR → HDR10) con 10 bit e metadati BT.2020/PQ impostati da soli. *One-click RTX Video Super Resolution and RTX Video HDR.*
- **Coda**: "Togli dalla lista" al posto della X rossa (il file non viene mai cancellato), percorso completo del file finale, pulsante "Cartella". *Clearer queue buttons and full output path.*
- Tolta l'opzione Maxine artifact reduction, non più presente nelle versioni recenti di NVEncC. *Removed an option dropped by recent NVEncC.*

## 1.0.5

- **Stima di tempo e dimensione**: il riepilogo mostra quanto durerà la codifica e quanto peserà il file. La stima nasce dai lavori già fatti sul tuo PC (stesso encoder, preset e risoluzione simili): più lavori, più è precisa. Senza storico usa una stima di massima; con bitrate fisso il peso è esatto. *Time and size estimate, learned from your previous jobs.*
- **Coda**: ogni lavoro in attesa mostra durata e peso previsti; in alto il tempo rimanente e l'orario di fine. *Queue: per-job estimates, time left and expected finish time.*
- **Temi grafici**: oltre a Obsidian Neon ci sono Synthwave '84, Matrix, Steflix Gold, Blood Moon, Ocean Abyss e il tema chiaro Arctic, da scegliere in *Impostazioni*. *Seven themes, including a light one.*

## 1.0.4

- **Sincronizzazione automatica dell'audio** nel Multiplexer: il pulsante 🎯 confronta la traccia da allineare con una traccia di riferimento (musica ed effetti, quindi funziona anche tra lingue diverse) in tre punti del film e imposta da solo ritardo e, per le fonti PAL/24 fps, il ridimensionamento del tempo. Indica l'affidabilità e si può annullare. *Automatic audio sync in the Multiplexer: delay and PAL/24 fps speed detection, with reliability and undo.*
- Traduzioni: anche i suggerimenti dentro i campi. *Field hints are translated too.*

## 1.0.3

- **Interfaccia in inglese**: si sceglie tra italiano e inglese in *Impostazioni* o con il selettore IT/EN in basso a sinistra. Il programma parte in italiano; la scelta viene ricordata. Sono tradotti anche i messaggi del motore (errori, anomalie, avvisi); i registri tecnici restano invariati. *English interface: switch between Italian and English in Settings or with the IT/EN switch; starts in Italian, choice remembered.*

## 1.0.2

- **Aggiornamento del programma** dalle Release di GitHub: controllo all'avvio, novità, download con SHA-256, sostituzione dell'exe e riavvio; chiave di accesso per i repository privati. `build_setup.bat` crea anche il pacchetto `-update.zip` e usa la versione di `Cargo.toml` per l'installer. *Self-update from GitHub Releases.*
- **Multiplexer (mkvmerge)**: unisce tracce da file diversi senza ricodificare, con ordine, flag, ritardi, capitoli, allegati e divisione. *Merge tracks from different files without re-encoding.*
- **Anomalie e controllo del file finale**: segnalazioni durante la codifica, verifica delle tracce a fine lavoro, riepilogo a fine coda. *Live anomaly reports, final file verification, end-of-queue summary.*
- **Tracce perse da NVEncC**: lettura più lunga all'apertura (`--input-analyze 30`) e, se manca ancora una traccia, ripartenza immediata in modalità sicura. *Fix for NVEncC dropping late-starting tracks ("failed to find stream in preread").*
- **Aggiornamenti di codec e plugin** con SHA-256, copia di sicurezza e ripristino automatico. *One-click codec/plugin updates with checksum, backup and rollback.*

## 1.0.1

- **Modalità sicura automatica** se l'encoder GPU va in crash. *Automatic safe-mode retry when the GPU encoder crashes.*
- Avanzamento nel registro ogni 5%. *Progress logged every 5%.*

## 1.0.0

- Prima versione **Steflix Studio**: nome, marchio, schermata di avvio, installer Inno Setup con disinstallazione, profili Steflix 4K e Steflix 1080p. *First Steflix Studio release: branding, splash screen, installer, Steflix profiles.*
