<p align="center">
  <img src="ui/brand/steflix-studio.svg" alt="Steflix Studio" width="260">
</p>

<h1 align="center">Steflix Studio</h1>

<p align="center">
  <b>Encoder video per Windows scritto in Rust, con accelerazione hardware NVIDIA / Intel / AMD</b><br>
  Ispirato a StaxRip · interfaccia "Dark Obsidian Neon" · 4K HDR → 1080p SDR · coda, profili, multiplexer
</p>

<p align="center">
  🇮🇹 <b>Italiano</b> · 🇬🇧 <a href="README.en.md">English</a>
</p>

---

## Che cos'è

**Steflix Studio** è un programma desktop per convertire film e serie (per esempio un remux 4K HDR da 60 GB in un MKV 1080p HEVC da 6–9 GB) sfruttando la scheda video. È nato come rifacimento in **Rust + Tauri** di [StaxRip](https://github.com/staxrip/staxrip): stessi strumenti esterni (NVEncC, x265, ffmpeg, MKVToolNix, VapourSynth…), interfaccia nuova e più automatismi, in particolare per la scelta delle tracce audio, il ritaglio delle bande nere e il controllo del risultato.

Il programma costruisce le righe di comando, le esegue in coda, legge l'avanzamento e controlla che il file finale contenga davvero tutto quello che era stato chiesto.

> Interfaccia in **italiano** (predefinita) o **inglese**, a scelta. Sistema: Windows 10 / 11 a 64 bit (WebView2 già presente).

## Funzioni

### Codifica video
- **Encoder hardware in modalità diretta**: **NVEncC** (NVIDIA), **QSVEncC** (Intel), **VCEEncC** (AMD). Decodifica, filtri e codifica restano sulla GPU.
- **Encoder hardware tramite ffmpeg**: NVENC, QSV, AMF.
- **Encoder software**: x265 e x264 (CLI o ffmpeg), SVT-AV1 (CLI o ffmpeg), VP9, ProRes, FFV1, oppure **copia** del video.
- Modalità di qualità: CRF / CQ / QVBR, bitrate costante o variabile, **2 passate**, **dimensione obiettivo** in MB con limiti minimo e massimo di kbps.
- **CRF automatico**: prova alcuni campioni del film e misura la qualità con **VMAF** o SSIM, per trovare il valore che raggiunge il punteggio voluto.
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
- **VapourSynth**: script personalizzati con preset pronti (QTGMC, IVTC, KNLMeansCL, BM3D CUDA, DFTTest, f3kdb, CAS).

### Editor e tagli
- Inizio/fine e **più segmenti** da tenere, con tagli precisi.

### Audio e sottotitoli
- Ogni traccia: copia o conversione (AAC, Opus, AC-3, E-AC-3, FLAC, MP3, Vorbis, PCM), bitrate, canali (downmix 7.1 → 5.1, senza upmix), normalizzazione EBU R128, ritardo, lingua, titolo e traccia predefinita.
- **Regole audio nei profili**: lingue da tenere in ordine (es. `ita,eng`), **una sola traccia per lingua** (la migliore) e **copia senza perdite** quando la traccia è già nel formato e nel bitrate giusti.
- Audio e sottotitoli esterni (trascinali nella finestra), sottotitoli forzati e predefiniti, conversione per MP4.
- Capitoli e allegati (font). La copertina si può escludere: alcuni lettori la mostrano come seconda traccia video.

### Sorgenti
- Tutti i formati letti da ffmpeg (MKV, MP4, M2TS, TS, AVI…), anche da **cartelle di rete / NAS**.
- **Blu-ray** (cartella BDMV) tramite la playlist principale.
- **Batch**: più file insieme, con un profilo dedicato.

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

### Multiplexer (mkvmerge)
- Come la GUI di MKVToolNix: unisce in un MKV tracce prese da **file diversi senza ricodificare**. Esempio: il video migliore da una fonte e l'audio italiano da un'altra.
- Selezione e **ordine delle tracce**, lingua, nome, tutti i flag (predefinita, forzata, abilitata, non udenti, ipovedenti, commento, lingua originale…), **ritardo in ms** e correzione dei tempi (PAL ↔ film).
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
  updater.rs           aggiornamento di codec e plugin
  appupdate.rs         aggiornamento del programma dalle Release di GitHub
  templates.rs         profili e regole audio
  media.rs             analisi dei file (ffprobe), Blu-ray
  autoq.rs             CRF automatico (VMAF/SSIM)
  hw.rs                rilevamento hardware
  project.rs, tools.rs, util.rs
ui/                    interfaccia (HTML, CSS e JavaScript senza framework)
  i18n.js, i18n-en.js  traduzione inglese (il codice resta in italiano; dizionario italiano → inglese)
installer/             script e immagini dell'installer (Inno Setup)
profiles/              profili Steflix 4K e Steflix 1080p
```

## In programma

- [ ] Sincronizzazione automatica dell'audio nel Multiplexer, per stimare il ritardo tra due fonti.
- [ ] Altri profili pronti, ad esempio serie TV e 4K HDR → 4K.

Le versioni pubblicate sono descritte in [CHANGELOG.md](CHANGELOG.md).

## Riconoscimenti

Steflix Studio usa strumenti di altri autori, ognuno con la propria licenza: [StaxRip](https://github.com/staxrip/staxrip) (ispirazione), [FFmpeg](https://ffmpeg.org), [NVEnc / QSVEnc / VCEEnc di rigaya](https://github.com/rigaya), [x265](https://www.videolan.org/developers/x265.html), [x264](https://www.videolan.org/developers/x264.html), [SVT-AV1](https://gitlab.com/AOMediaCodec/SVT-AV1), [MKVToolNix](https://mkvtoolnix.download), [dovi_tool e hdr10plus_tool](https://github.com/quietvoid), [VapourSynth](https://www.vapoursynth.com), [libplacebo](https://code.videolan.org/videolan/libplacebo) e [Tauri](https://tauri.app).

## Licenza

Il codice di Steflix Studio è distribuito con licenza [MIT](LICENSE). Gli strumenti esterni restano soggetti alle loro licenze (GPL, LGPL ecc.).
