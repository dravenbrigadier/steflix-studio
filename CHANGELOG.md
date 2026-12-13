# Changelog

🇮🇹 Le voci sono in italiano, con un riassunto in inglese. · 🇬🇧 Entries are in Italian with an English summary.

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
