<p align="center">
  <img src="docs/banner.jpg" alt="Steflix Studio" width="100%">
</p>

<p align="center">
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases/latest"><img src="https://img.shields.io/github/v/release/dravenbrigadier/steflix-studio?style=for-the-badge&color=00f0ff&labelColor=0a0b14&label=release" alt="Release"></a>
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases"><img src="https://img.shields.io/github/downloads/dravenbrigadier/steflix-studio/total?style=for-the-badge&color=ff2bd6&labelColor=0a0b14" alt="Download"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-e8b64c?style=for-the-badge&labelColor=0a0b14&logo=windows&logoColor=white" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-00f0ff?style=for-the-badge&labelColor=0a0b14&logo=rust&logoColor=white" alt="Rust + Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/dravenbrigadier/steflix-studio?style=for-the-badge&color=39ff9c&labelColor=0a0b14" alt="Licenza MIT"></a>
</p>

<p align="center">
  <b>Encoder video per Windows scritto in Rust, con accelerazione hardware NVIDIA / Intel / AMD</b><br>
  Ispirato a StaxRip · 4K HDR → 1080p SDR · coda con controllo del risultato · profili · multiplexer · fusione di due edizioni · IA locale facoltativa
</p>

<p align="center">
  <a href="https://github.com/dravenbrigadier/steflix-studio/releases/latest"><b>⬇ Scarica l'ultima versione</b></a> ·
  <a href="#funzioni">Funzioni</a> ·
  <a href="#schermate">Schermate</a> ·
  <a href="#compilare-dai-sorgenti">Compilare</a> ·
  🇬🇧 <a href="README.en.md">English</a>
</p>

---

## In breve

<table>
<tr>
<td width="50%" valign="top">

### ⚡ Veloce con la scheda video
NVEncC, QSVEncC e VCEEncC in modalità diretta: decodifica, filtri e codifica restano sulla GPU. Un remux 4K HDR di 2 ore diventa un 1080p HEVC in circa 20 minuti su una RTX 5080.

</td>
<td width="50%" valign="top">

### 🎞️ 4K HDR e Dolby Vision
Conserva HDR10, HDR10+ e Dolby Vision oppure li converte in SDR con il tone mapping di libplacebo. Le bande nere vengono ritagliate in automatico.

</td>
</tr>
<tr>
<td valign="top">

### ✅ Controllo del risultato
Ogni file finale viene analizzato: se manca una traccia audio, un sottotitolo o un pezzo di film, il lavoro risulta *"Completato con anomalie"*. Se l'encoder va in crash, il lavoro riparte da solo in modalità sicura.

</td>
<td valign="top">

### 🧩 Multiplexer e aggiornamenti
Unisce tracce da file diversi senza ricodificare (come MKVToolNix). Aggiorna codec e plugin con un clic e si aggiorna da solo dalle Release di GitHub.

</td>
</tr>
</table>

## Schermate

<table>
<tr>
<td width="50%"><a href="docs/screenshots/it/01-encoder.jpg"><img src="docs/screenshots/it/01-encoder.jpg" alt="Scelta dell'encoder"></a><p align="center"><sub><b>Encoder</b> · software, NVIDIA, Intel, AMD o copia</sub></p></td>
<td width="50%"><a href="docs/screenshots/it/04-coda.jpg"><img src="docs/screenshots/it/04-coda.jpg" alt="Coda con anomalie"></a><p align="center"><sub><b>Coda</b> · avanzamento e anomalie segnalate</sub></p></td>
</tr>
<tr>
<td><a href="docs/screenshots/it/03-filtri.jpg"><img src="docs/screenshots/it/03-filtri.jpg" alt="Filtri e anteprima"></a><p align="center"><sub><b>Filtri e anteprima</b> · ritaglio, ridimensionamento, HDR→SDR</sub></p></td>
<td><a href="docs/screenshots/it/05-multiplexer.jpg"><img src="docs/screenshots/it/05-multiplexer.jpg" alt="Multiplexer"></a><p align="center"><sub><b>Multiplexer</b> · tracce da più file, senza ricodificare</sub></p></td>
</tr>
<tr>
<td><a href="docs/screenshots/it/02-sorgente.jpg"><img src="docs/screenshots/it/02-sorgente.jpg" alt="Analisi del sorgente"></a><p align="center"><sub><b>Sorgente</b> · tracce, HDR, Dolby Vision, capitoli</sub></p></td>
<td><a href="docs/screenshots/it/06-profili.jpg"><img src="docs/screenshots/it/06-profili.jpg" alt="Profili"></a><p align="center"><sub><b>Profili</b> · regole audio, importazione ed esportazione</sub></p></td>
</tr>
<tr>
<td colspan="2"><a href="docs/screenshots/it/07-aggiornamenti.jpg"><img src="docs/screenshots/it/07-aggiornamenti.jpg" alt="Aggiornamenti"></a><p align="center"><sub><b>Aggiornamenti</b> · programma, codec e plugin con un clic</sub></p></td>
</tr>
</table>

## Che cos'è

**Steflix Studio** è un programma desktop per convertire film e serie (per esempio un remux 4K HDR da 60 GB in un MKV 1080p HEVC da 6–9 GB) sfruttando la scheda video. È nato come rifacimento in **Rust + Tauri** di [StaxRip](https://github.com/staxrip/staxrip): stessi strumenti esterni (NVEncC, x265, ffmpeg, MKVToolNix, VapourSynth…), interfaccia nuova e più automatismi, in particolare per la scelta delle tracce audio, il ritaglio delle bande nere e il controllo del risultato.

Il programma costruisce le righe di comando, le esegue in coda, legge l'avanzamento e controlla che il file finale contenga davvero tutto quello che era stato chiesto.

> Interfaccia in **italiano** (predefinita), **inglese**, **francese**, **tedesco** o **spagnolo**, a scelta. Sistema: Windows 10 / 11 a 64 bit (WebView2 già presente).

## Funzioni

### Codifica video
- **Encoder hardware in modalità diretta**: **NVEncC** (NVIDIA), **QSVEncC** (Intel), **VCEEncC** (AMD). Decodifica, filtri e codifica restano sulla GPU.
- **Encoder hardware tramite ffmpeg**: NVENC, QSV, AMF.
- **Encoder software**: x265 e x264 (CLI o ffmpeg), SVT-AV1 (CLI o ffmpeg), VP9, ProRes, FFV1, oppure **copia** del video.
- Modalità di qualità: CRF / CQ / QVBR, bitrate costante o variabile, **2 passate**, **dimensione obiettivo** in MB con limiti minimo e massimo di kbps.
- **CRF automatico**: prova alcuni campioni del film e misura la qualità con **VMAF** o SSIM, per trovare il valore che raggiunge il punteggio voluto.
- **Grana pellicola** (SVT-AV1): l'encoder toglie la grana e il lettore la ricrea; a parità di qualità il file è molto più piccolo.
- **Opzioni complete** di ogni encoder, con ricerca, divise per gruppi e con il numero di opzioni modificate.
- **Chunk paralleli**: il film viene diviso in pezzi codificati in contemporanea e poi riuniti senza doppioni né buchi.
- **Più lavori in contemporanea** nella coda.

### HDR
- HDR10 conservato (master display, MaxCLL/MaxFALL).
- **Dolby Vision** conservato (RPU convertito in profilo 8.1 con `dovi_tool`) e **HDR10+** (`hdr10plus_tool`), sia con x265 sia con NVEncC/QSVEncC/VCEEncC.
- **Tone mapping HDR → SDR** di qualità con **libplacebo** (BT.2390, gamut percettivo) sulla GPU, oppure zscale.

### Filtri e anteprima
- Anteprima originale/filtrata e miniature lungo il film.
- **Ritaglio automatico delle bande nere** (anche all'apertura del file o quando applichi un profilo), ridimensionamento con preset (2160p, 1440p, 1080p, 720p, 480p), deinterlacciamento (YADIF, BWDIF), denoise (hqdn3d, NLMeans), deband, nitidezza.
- **IA NVIDIA RTX** (NVEncC): upscaling **RTX Video Super Resolution** e conversione **SDR → HDR10** con RTX Video HDR, con un clic.
- **VapourSynth**: script personalizzati con preset pronti (QTGMC, IVTC, KNLMeansCL, BM3D CUDA, DFTTest, f3kdb, CAS).

### Editor e tagli
- Inizio/fine e **più segmenti** da tenere, con tagli precisi.

### Audio e sottotitoli
- Ogni traccia: copia o conversione (AAC, Opus, AC-3, E-AC-3, FLAC, MP3, Vorbis, PCM), bitrate, canali (downmix 7.1 → 5.1, senza upmix), normalizzazione EBU R128, ritardo, lingua, titolo e traccia predefinita.
- **Regole audio nei profili**: lingue da tenere in ordine (es. `ita,eng`), **una sola traccia per lingua** (la migliore) e **copia senza perdite** quando la traccia è già nel formato e nel bitrate giusti.
- Audio e sottotitoli esterni (trascinali nella finestra), sottotitoli forzati e predefiniti, conversione per MP4.
- **Sottotitoli forzati riconosciuti in automatico**: le tracce che coprono solo i tratti in lingua straniera vengono segnate come forzate (e predefinite, se nella lingua dell'audio).
- Capitoli e allegati (font). La copertina si può escludere: alcuni lettori la mostrano come seconda traccia video.

### Sorgenti
- Tutti i formati letti da ffmpeg (MKV, MP4, M2TS, TS, AVI…), anche da **cartelle di rete / NAS**.
- **Blu-ray** (cartella BDMV) tramite la playlist principale.
- **Batch**: più file insieme, con un profilo dedicato.

### Nomi dei file
- **Modello del nome** con {titolo}, {anno}, {risoluzione}, {codec}, {hdr}, {audio}…: "Sciarada.1963.FULL.HD.ITA.ENG" → `Sciarada (1963) 1080p HEVC ITA ENG.mkv`. Si possono creare sottocartelle (stile Plex/Jellyfin).

### Profili
- Salvano encoder, qualità, opzioni, filtri (anche VapourSynth), contenitore e regole audio.
- Creazione, modifica, duplicazione, **importazione ed esportazione** (`.orprofile.json`), profilo predefinito e profilo per il batch.
- Inclusi nella cartella [`profiles`](profiles): **Steflix 4K** (remux 4K HDR → 1080p HEVC 10 bit SDR, NVEncC, 6800 kbps, 2 passate, AC-3 640) e **Steflix 1080p** (1080p H.264 → 1080p HEVC con le stesse impostazioni).

### Coda e controllo del risultato
- Coda salvata e ripristinata alla riapertura: riordino, pausa/ripresa, ferma dopo il lavoro corrente, spegnimento del PC a fine coda, registro in tempo reale e registro completo di ogni lavoro.
- **Modalità sicura automatica**: se NVEncC/QSVEncC/VCEEncC va in crash, o all'apertura non trova una traccia, il lavoro riparte da solo facendo fare alla GPU solo il video. Audio, sottotitoli e capitoli li gestisce ffmpeg.
- **Anomalie**: gli errori e gli avvisi degli strumenti vengono segnalati mentre il lavoro è in corso.
- **Controllo del file finale**: a fine lavoro il file viene analizzato e confrontato con quanto richiesto (tracce audio per lingua, sottotitoli, capitoli, durata). Se manca qualcosa il lavoro risulta *"Completato con anomalie"*.
- **Riepilogo a fine coda**: file riusciti, file con anomalie e file non riusciti.
- **Niente sospensione del PC** mentre la coda lavora e **controllo dello spazio su disco**: prima di ogni lavoro e durante la codifica (pausa automatica se il disco si riempie).
- **🎯 Pagella di qualità**: a fine lavoro il file viene confrontato con l'originale (VMAF) in 6 punti del film, con voto, grafico e consiglio sul bitrate.
- **Stima di tempo e dimensione**: per ogni lavoro, e per tutta la coda con l'orario di fine. Impara dai lavori già fatti sul tuo PC, quindi diventa più precisa con l'uso.

### 🎬 Fusione versioni
- Ricostruisce un film da **due edizioni diverse**: dalla *guida* (es. la versione italiana, magari SD e con scene in più) si tengono montaggio, audio e sottotitoli; dove le scene coincidono si usa il video della *versione HD* (es. un'edizione straniera restaurata, anche con montaggio diverso).
- Le scene presenti solo nella guida vengono ripulite (deblock, BM3D), ingrandite (nnedi3) e adattate in **colore** e **inquadratura** all'HD, così i passaggi non si notano.
- Tutto automatico: velocità relativa (stessi fotogrammi, PAL accelerato, 25 fps in tempo reale), geometria, abbinamento fotogramma per fotogramma con programmazione dinamica, passaggi allineati ai tagli, niente fermo immagine quando la guida allunga un'inquadratura, verifica di ogni fotogramma.
- **Rapporto visivo** con percentuale in HD, barra del film e miniature delle scene solo nella guida; verifica della numerazione in VapourSynth prima della codifica (NVEncC HEVC 10 bit o x265) e mux con audio, sottotitoli e capitoli della guida.
- **🎚 Sincronizzazione dell'audio (1.2)**: misura da sola il ritardo di ogni traccia audio della guida confrontando musica ed effetti con l'audio della versione HD, anche se la lingua è diversa; per ogni traccia lingua, ritardo e traccia predefinita, con **prova A/B** da ascoltare prima di codificare.
- **🤖 Seconda opinione IA (1.2, facoltativa)**: un modello che legge le immagini ricontrolla i tratti HD brevi e propone di riportare alla guida quelli sbagliati.

### 🤖 IA locale (facoltativa, novità 1.2)
- Steflix Studio **non contiene modelli di IA**: se sul PC o in rete è acceso un servizio compatibile lo trova da solo e lo usa via API, altrimenti tutto funziona come sempre.
- Servizi riconosciuti: **[Basalt](https://github.com/jesdga95/basalt) / Strata** (porta 8080), **Ollama** (11434), **LM Studio** (1234) e qualsiasi server compatibile OpenAI per testo e immagini; **[VoiceStudio](https://github.com/debpalash/voicestudio)** (3900) o un server Whisper per l'audio. Indirizzi e modello si possono indicare in *Impostazioni › IA locale*.
- **Spiega con IA** sui lavori non riusciti (cosa è andato storto e cosa cambiare, nella lingua dell'interfaccia), **riconoscimento della lingua** delle tracce audio, **seconda opinione** nella Fusione versioni.

### Multiplexer (mkvmerge)
- Come la GUI di MKVToolNix: unisce in un MKV tracce prese da **file diversi senza ricodificare**. Esempio: il video migliore da una fonte e l'audio italiano da un'altra.
- Selezione e **ordine delle tracce**, lingua, nome, tutti i flag (predefinita, forzata, abilitata, non udenti, ipovedenti, commento, lingua originale…), **ritardo in ms** e correzione dei tempi (PAL ↔ film).
- **🎯 Sincronizzazione automatica dell'audio**: confronta musica ed effetti della traccia da allineare con quelli di una traccia di riferimento in tre punti del film. Calcola da solo il ritardo e riconosce le fonti a velocità diversa (PAL 25 fps, 24 fps), impostando anche il ridimensionamento del tempo. Funziona anche tra lingue diverse e indica quanto è affidabile il risultato.
- Capitoli, tag e allegati per file, capitoli esterni, divisione per dimensione/durata/capitoli, accodamento di più parti (CD1 + CD2).
- Avvisi prima di partire (durate diverse tra i file, più tracce predefinite, lingue mancanti). I lavori passano dalla coda e il file finale viene controllato.

### Aggiornamenti di codec e plugin
- Pagina **Aggiornamenti**: confronta le versioni installate con le ultime pubblicate e aggiorna con un clic **NVEncC, QSVEncC, VCEEncC, ffmpeg, MKVToolNix, dovi_tool e hdr10plus_tool**.
- Controllo dell'**impronta SHA-256** quando la fonte la pubblica, **copia di sicurezza** della versione precedente, verifica dopo l'installazione e **ripristino automatico** se la nuova versione non funziona.
- Controllo automatico una volta al giorno, in silenzio.

### Aggiornamento del programma
- Steflix Studio controlla da solo, all'avvio, se nelle **Release di GitHub** c'è una versione più recente. Si può anche controllare a mano dalla pagina **Aggiornamenti**.
- Mostra le novità e con un clic scarica solo il programma (pochi MB). Controlla l'impronta SHA-256 e sostituisce l'eseguibile, conservando il vecchio finché non riavvii.
- Profili, impostazioni, coda e codec restano dove sono. Se la Release ha solo l'installer completo, il programma avvia quello.
- Con un repository **privato** serve una chiave di accesso GitHub di sola lettura (*Impostazioni › Aggiornamento del programma*).

### Temi
- Sette temi grafici da scegliere in *Impostazioni*: **Obsidian Neon** (predefinito), **Synthwave '84**, **Matrix**, **Steflix Gold**, **Blood Moon**, **Ocean Abyss** e il tema chiaro **Arctic**.

### Hardware
- Rilevamento reale: ogni encoder GPU viene provato con una breve codifica di test, così vedi cosa funziona davvero sul tuo PC.

## Installazione

Scarica `SteflixStudio-Setup-<versione>.exe` dalle **Release** ed eseguilo. Non servono i permessi di amministratore.

- Programma, codec e plugin vanno in `%LOCALAPPDATA%\Programs\Steflix Studio`.
- Profili, impostazioni, coda e registri vanno in `%APPDATA%\Steflix Studio` e restano anche dopo la disinstallazione.
- Si disinstalla da *Impostazioni › App installate* o dal menu Start.

## Compilare dai sorgenti

Requisiti: [Rust](https://rustup.rs) (stable) e WebView2 (già presente in Windows 10/11).

```powershell
git clone https://github.com/dravenbrigadier/steflix-studio.git
cd steflix-studio
cargo build --release
```

- `build.bat` compila e copia l'eseguibile di sviluppo in `ObsidianRip.exe`.
- `build_setup.bat` compila e crea l'installer con **Inno Setup 7**. Se manca lo scarica e lo installa per l'utente, senza permessi di amministratore. Lo script è [`installer/SteflixStudio.iss`](installer/SteflixStudio.iss).

### Strumenti esterni (cartella `tools`)

Gli strumenti **non sono nel repository** (circa 2,8 GB). Vanno messi in una cartella `tools` accanto all'eseguibile, anche in sottocartelle:

| Strumento | A cosa serve | Fonte |
|---|---|---|
| ffmpeg + ffprobe | **indispensabile** | [BtbN FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases) |
| NVEncC / QSVEncC / VCEEncC | codifica GPU | [rigaya](https://github.com/rigaya) |
| x265 / x264 / SvtAv1EncApp | codifica software | vedi *Impostazioni › Strumenti* |
| MKVToolNix (mkvmerge) | Multiplexer, Dolby Vision | [mkvtoolnix.download](https://mkvtoolnix.download) |
| dovi_tool / hdr10plus_tool | Dolby Vision / HDR10+ | [quietvoid](https://github.com/quietvoid) |
| VapourSynth portatile + plugin | script VapourSynth | `tools\VapourSynth`, `tools\VSPlugins` |

I percorsi si possono anche indicare in **Impostazioni**. Dopo la prima installazione la pagina **Aggiornamenti** tiene aggiornata gran parte degli strumenti.

## Pubblicare una nuova versione

1. Aumenta la versione in `Cargo.toml` (es. `1.0.3`) e aggiungi le novità in `CHANGELOG.md`.
2. Esegui `build_setup.bat`. Nella cartella del progetto crea:
   - `SteflixStudio-<versione>-update.zip`: solo il programma, usato dall'aggiornamento automatico;
   - `SteflixStudio-Setup-<versione>.exe`: l'installer completo con codec e plugin.
3. Su GitHub apri **Releases › Draft a new release**, crea il tag `v<versione>` (es. `v1.0.3`), incolla le novità e allega i due file.
4. Pubblica: alla prossima apertura i programmi già installati propongono l'aggiornamento.

### Chiave di accesso (repository privato)
Su GitHub: *Settings › Developer settings › Personal access tokens › Fine-grained tokens › Generate new token*.
- **Repository access:** *Only select repositories* › `steflix-studio`.
- **Permissions:** *Contents: Read-only*.

Copia la chiave in *Impostazioni › Aggiornamento del programma*. Resta salvata solo sul PC, in `%APPDATA%\Steflix Studio\settings.json`.

## Struttura del progetto

```
src/main.rs            comandi Tauri (ponte tra interfaccia e motore)
src/engine/
  cmdbuild.rs          costruzione delle righe di comando di ogni encoder
  queue.rs             coda, esecuzione, avanzamento, modalità sicura, anomalie
  verify.rs            controllo del file finale e riconoscimento delle anomalie
  mux.rs               Multiplexer (mkvmerge)
  hybrid/              Fusione versioni: impronte, allineamento, colore, sincronizzazione audio, script, rapporto
  ai.rs                IA locale facoltativa (Basalt/Strata, Ollama, LM Studio, VoiceStudio)
  updater.rs           aggiornamento di codec e plugin
  appupdate.rs         aggiornamento del programma dalle Release di GitHub
  templates.rs         profili e regole audio
  media.rs             analisi dei file (ffprobe), Blu-ray
  autoq.rs             CRF automatico (VMAF/SSIM)
  quality.rs           pagella di qualità a fine lavoro (VMAF)
  naming.rs            nomi automatici dei file (modello)
  forced.rs            riconoscimento dei sottotitoli forzati
  hw.rs                rilevamento hardware
  project.rs, tools.rs, util.rs
ui/                    interfaccia (HTML, CSS e JavaScript senza framework)
  i18n.js, i18n-*.js   traduzioni EN/FR/DE/ES (il codice resta in italiano; dizionari italiano → lingua)
installer/             script e immagini dell'installer (Inno Setup)
profiles/              profili Steflix 4K e Steflix 1080p
```

## In programma

- [ ] Altri profili pronti, ad esempio serie TV e 4K HDR → 4K.

Le versioni pubblicate sono descritte in [CHANGELOG.md](CHANGELOG.md).

## Riconoscimenti

Steflix Studio usa strumenti di altri autori, ognuno con la propria licenza: [StaxRip](https://github.com/staxrip/staxrip) (ispirazione), [FFmpeg](https://ffmpeg.org), [NVEnc / QSVEnc / VCEEnc di rigaya](https://github.com/rigaya), [x265](https://www.videolan.org/developers/x265.html), [x264](https://www.videolan.org/developers/x264.html), [SVT-AV1](https://gitlab.com/AOMediaCodec/SVT-AV1), [MKVToolNix](https://mkvtoolnix.download), [dovi_tool e hdr10plus_tool](https://github.com/quietvoid), [VapourSynth](https://www.vapoursynth.com), [libplacebo](https://code.videolan.org/videolan/libplacebo) e [Tauri](https://tauri.app).

## Licenza

Il codice di Steflix Studio è distribuito con licenza [MIT](LICENSE). Gli strumenti esterni restano soggetti alle loro licenze (GPL, LGPL ecc.).
