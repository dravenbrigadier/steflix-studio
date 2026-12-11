//! Multiplexer: unisce tracce prese da file diversi in un unico MKV con mkvmerge (come la GUI di MKVToolNix).
//!
//! Esempio tipico: stesso film da due fonti, il video migliore da una e l'audio italiano dall'altra.
//! Ogni traccia si può includere/escludere, riordinare, rinominare, cambiare lingua e flag, spostare nel
//! tempo (ritardo in ms) e così via. Il lavoro va nella coda come gli altri.

use super::cmdbuild::{Cmd, Plan, Step};
use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MuxTrack {
    /// ID della traccia per mkvmerge (nel suo file)
    pub id: u32,
    /// video | audio | subtitles
    pub kind: String,
    pub codec: String,
    pub codec_id: String,
    /// Descrizione breve (risoluzione, canali, frequenza…)
    pub info: String,
    pub orig_language: String,
    pub orig_name: String,
    // ── scelte dell'utente ──
    pub copy: bool,
    pub language: String,
    pub name: String,
    pub default: bool,
    pub forced: bool,
    pub enabled: bool,
    pub hearing_impaired: bool,
    pub visual_impaired: bool,
    pub text_descriptions: bool,
    pub original: bool,
    pub commentary: bool,
    /// Ritardo in millisecondi (negativo = anticipa)
    pub delay_ms: i64,
    /// Fattore di "stiramento" per mkvmerge --sync (es. "1001/1000"), vuoto = nessuno
    pub stretch: String,
    /// Solo video: fotogrammi al secondo forzati (es. "24000/1001"), vuoto = invariato
    pub fps: String,
    /// Solo video: rapporto d'aspetto di visualizzazione (es. "16/9"), vuoto = invariato
    pub aspect: String,
    /// Solo video: ritaglio "sinistra,alto,destra,basso" in pixel (solo segnalato al lettore)
    pub crop: String,
    /// "" = automatica | none | zlib
    pub compression: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MuxAttachment {
    pub id: u32,
    pub file_name: String,
    pub mime: String,
    pub size: u64,
    pub description: String,
    pub copy: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MuxSource {
    pub path: String,
    pub container: String,
    /// secondi
    pub duration: f64,
    pub size: u64,
    pub title: String,
    pub tracks: Vec<MuxTrack>,
    pub attachments: Vec<MuxAttachment>,
    pub chapters: u32,
    pub global_tags: u32,
    pub keep_chapters: bool,
    pub keep_tags: bool,
    /// Accodato al file precedente (seconda parte di un film diviso): stesse tracce, una dopo l'altra
    pub append: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ExtAttachment {
    pub path: String,
    pub name: String,
    pub mime: String,
    pub description: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MuxJob {
    pub sources: Vec<MuxSource>,
    /// Ordine delle tracce nel file finale: "indice_file:id_traccia"
    pub order: Vec<String>,
    pub output: String,
    pub title: String,
    /// File di capitoli esterno (XML/OGM), vuoto = nessuno
    pub chapters_file: String,
    pub chapter_language: String,
    pub attachments: Vec<ExtAttachment>,
    /// "" | size | duration | chapters
    pub split: String,
    /// es. "4G", "01:30:00", "all"
    pub split_value: String,
    /// Opzioni aggiuntive di mkvmerge
    pub extra: String,
}

fn yn(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

/// Legge le tracce di un file con `mkvmerge -J`
pub fn identify(s: &Settings, path: &str, first: bool) -> Result<MuxSource, String> {
    let mkv = tools::resolve(s, "mkvmerge").ok_or("mkvmerge non trovato: serve MKVToolNix nella cartella tools")?;
    let (o, e, _) = util::run_capture(&mkv, &["-J", path])?;
    let j: serde_json::Value = serde_json::from_str(&o).map_err(|_| format!("mkvmerge non riesce a leggere il file: {}", e.trim()))?;
    let cont = &j["container"];
    if cont["recognized"].as_bool() == Some(false) || cont["supported"].as_bool() == Some(false) {
        return Err(format!("Formato non supportato da mkvmerge: {}", Path::new(path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()));
    }
    let props = &cont["properties"];
    let mut src = MuxSource {
        path: path.to_string(),
        container: cont["type"].as_str().unwrap_or("").to_string(),
        duration: props["duration"].as_f64().unwrap_or(0.0) / 1e9,
        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        title: props["title"].as_str().unwrap_or("").to_string(),
        keep_chapters: true,
        keep_tags: true,
        ..Default::default()
    };
    for t in j["tracks"].as_array().cloned().unwrap_or_default() {
        let p = &t["properties"];
        let kind = t["type"].as_str().unwrap_or("").to_string();
        if !matches!(kind.as_str(), "video" | "audio" | "subtitles") {
            continue;
        }
        let b = |k: &str, d: bool| p[k].as_bool().unwrap_or(d);
        let lang = p["language"].as_str().unwrap_or("und").to_string();
        let name = p["track_name"].as_str().unwrap_or("").to_string();
        let mut info: Vec<String> = Vec::new();
        if let Some(d) = p["pixel_dimensions"].as_str() {
            info.push(d.to_string());
        }
        if let Some(dd) = p["default_duration"].as_f64() {
            if dd > 0.0 && kind == "video" {
                info.push(format!("{:.3} fps", 1e9 / dd));
            }
        }
        if let Some(ch) = p["audio_channels"].as_u64() {
            info.push(match ch {
                1 => "1.0".into(),
                2 => "2.0".into(),
                6 => "5.1".into(),
                8 => "7.1".into(),
                n => format!("{n} canali"),
            });
        }
        if let Some(hz) = p["audio_sampling_frequency"].as_u64() {
            info.push(format!("{} kHz", hz as f64 / 1000.0));
        }
        if let Some(bps) = p["tag_bps"].as_str().and_then(|x| x.parse::<u64>().ok()) {
            if bps > 0 {
                info.push(if kind == "video" { format!("{:.1} Mbps", bps as f64 / 1e6) } else { format!("{} kbps", bps / 1000) });
            }
        }
        if let Some(n) = p["num_index_entries"].as_u64() {
            if kind == "subtitles" && n > 0 {
                info.push(format!("{n} righe"));
            }
        }
        // nei file successivi al primo il video di solito non serve: lo si prende dal primo
        let copy = first || kind != "video";
        src.tracks.push(MuxTrack {
            id: t["id"].as_u64().unwrap_or(0) as u32,
            codec: t["codec"].as_str().unwrap_or("").to_string(),
            codec_id: p["codec_id"].as_str().unwrap_or("").to_string(),
            info: info.join(" · "),
            orig_language: lang.clone(),
            orig_name: name.clone(),
            copy,
            language: lang,
            name,
            default: b("default_track", true),
            forced: b("forced_track", false),
            enabled: b("enabled_track", true),
            hearing_impaired: b("flag_hearing_impaired", false),
            visual_impaired: b("flag_visual_impaired", false),
            text_descriptions: b("flag_text_descriptions", false),
            original: b("flag_original", false),
            commentary: b("flag_commentary", false),
            kind,
            ..Default::default()
        });
    }
    for a in j["attachments"].as_array().cloned().unwrap_or_default() {
        src.attachments.push(MuxAttachment {
            id: a["id"].as_u64().unwrap_or(0) as u32,
            file_name: a["file_name"].as_str().unwrap_or("").to_string(),
            mime: a["content_type"].as_str().unwrap_or("").to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            description: a["description"].as_str().unwrap_or("").to_string(),
            copy: true,
        });
    }
    src.chapters = j["chapters"].as_array().map(|c| c.iter().map(|x| x["num_entries"].as_u64().unwrap_or(0) as u32).sum()).unwrap_or(0);
    src.global_tags = j["global_tags"].as_array().map(|c| c.iter().map(|x| x["num_entries"].as_u64().unwrap_or(0) as u32).sum()).unwrap_or(0);
    Ok(src)
}

/// Selezione delle tracce di un tipo per un file: None = tutte, Some(vuoto) = nessuna, Some(lista) = solo queste
fn select(src: &MuxSource, kind: &str) -> Option<Vec<u32>> {
    let all: Vec<&MuxTrack> = src.tracks.iter().filter(|t| t.kind == kind).collect();
    let sel: Vec<u32> = all.iter().filter(|t| t.copy).map(|t| t.id).collect();
    if sel.len() == all.len() {
        None
    } else {
        Some(sel)
    }
}

/// Argomenti di mkvmerge per il lavoro
pub fn build_args(job: &MuxJob) -> Result<Vec<String>, String> {
    if job.sources.is_empty() {
        return Err("Aggiungi almeno un file sorgente".into());
    }
    if job.output.trim().is_empty() {
        return Err("Indica il file di destinazione".into());
    }
    let out_l = job.output.trim().to_lowercase();
    if job.sources.iter().any(|s| s.path.to_lowercase() == out_l) {
        return Err("Il file di destinazione non può essere uno dei file sorgente".into());
    }
    if job.sources[0].append {
        return Err("Il primo file non può essere accodato: deve esserci un file a cui accodarlo".into());
    }
    let any = job.sources.iter().filter(|s| !s.append).any(|s| s.tracks.iter().any(|t| t.copy));
    if !any {
        return Err("Nessuna traccia selezionata".into());
    }
    let mut a: Vec<String> = vec!["--gui-mode".into(), "-o".into(), job.output.trim().to_string()];
    if !job.title.trim().is_empty() {
        a.push("--title".into());
        a.push(job.title.trim().to_string());
    }
    match job.split.as_str() {
        "size" if !job.split_value.trim().is_empty() => a.extend(["--split".into(), format!("size:{}", job.split_value.trim())]),
        "duration" if !job.split_value.trim().is_empty() => a.extend(["--split".into(), format!("duration:{}", job.split_value.trim())]),
        "chapters" => a.extend(["--split".into(), format!("chapters:{}", if job.split_value.trim().is_empty() { "all" } else { job.split_value.trim() })]),
        _ => {}
    }
    a.extend(util_split(&job.extra));

    // l'ultimo file "normale": le parti accodate copiano la sua selezione di tracce
    let mut base: Option<&MuxSource> = None;
    for src in job.sources.iter() {
        let sel_src: &MuxSource = if src.append { base.unwrap_or(src) } else { src };
        if src.append {
            a.push("+".into());
        }
        for (kind, none, list) in [("video", "-D", "--video-tracks"), ("audio", "-A", "--audio-tracks"), ("subtitles", "-S", "--subtitle-tracks")] {
            if !sel_src.tracks.iter().any(|t| t.kind == kind) {
                continue;
            }
            match select(sel_src, kind) {
                None => {}
                Some(v) if v.is_empty() => a.push(none.into()),
                Some(v) => {
                    a.push(list.into());
                    a.push(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
                }
            }
        }
        if !src.append {
            for t in src.tracks.iter().filter(|t| t.copy) {
                let id = t.id;
                if !t.language.trim().is_empty() {
                    a.extend(["--language".into(), format!("{id}:{}", t.language.trim())]);
                }
                a.extend(["--track-name".into(), format!("{id}:{}", t.name)]);
                a.extend(["--default-track-flag".into(), format!("{id}:{}", yn(t.default))]);
                a.extend(["--forced-display-flag".into(), format!("{id}:{}", yn(t.forced))]);
                a.extend(["--track-enabled-flag".into(), format!("{id}:{}", yn(t.enabled))]);
                for (flag, v) in [
                    ("--hearing-impaired-flag", t.hearing_impaired),
                    ("--visual-impaired-flag", t.visual_impaired),
                    ("--text-descriptions-flag", t.text_descriptions),
                    ("--original-flag", t.original),
                    ("--commentary-flag", t.commentary),
                ] {
                    a.extend([flag.into(), format!("{id}:{}", yn(v))]);
                }
                if t.delay_ms != 0 || !t.stretch.trim().is_empty() {
                    let mut v = format!("{id}:{}", t.delay_ms);
                    if !t.stretch.trim().is_empty() {
                        v.push(',');
                        v.push_str(t.stretch.trim());
                    }
                    a.extend(["--sync".into(), v]);
                }
                if t.kind == "video" {
                    if !t.fps.trim().is_empty() {
                        let f = t.fps.trim();
                        a.extend(["--default-duration".into(), format!("{id}:{}{}", f, if f.ends_with('p') || f.ends_with('i') { "" } else { "p" })]);
                    }
                    if !t.aspect.trim().is_empty() {
                        a.extend(["--aspect-ratio".into(), format!("{id}:{}", t.aspect.trim())]);
                    }
                    if !t.crop.trim().is_empty() {
                        a.extend(["--cropping".into(), format!("{id}:{}", t.crop.trim())]);
                    }
                }
                if !t.compression.is_empty() {
                    a.extend(["--compression".into(), format!("{id}:{}", t.compression)]);
                }
            }
        }
        if !src.keep_chapters {
            a.push("--no-chapters".into());
        }
        if !src.keep_tags {
            a.push("--no-global-tags".into());
        }
        if !src.attachments.is_empty() {
            let keep: Vec<String> = src.attachments.iter().filter(|x| x.copy).map(|x| x.id.to_string()).collect();
            if keep.is_empty() {
                a.push("--no-attachments".into());
            } else if keep.len() < src.attachments.len() {
                a.extend(["--attachments".into(), keep.join(",")]);
            }
        }
        a.push(src.path.clone());
        if !src.append {
            base = Some(src);
        }
    }

    // ordine delle tracce
    let mut order: Vec<String> = Vec::new();
    for o in &job.order {
        let mut it = o.split(':');
        let (Some(f), Some(t)) = (it.next().and_then(|x| x.parse::<usize>().ok()), it.next().and_then(|x| x.parse::<u32>().ok())) else { continue };
        if let Some(src) = job.sources.get(f) {
            if !src.append && src.tracks.iter().any(|x| x.id == t && x.copy) {
                order.push(format!("{f}:{t}"));
            }
        }
    }
    // le tracce selezionate che mancano nell'ordine vanno in fondo
    for (f, src) in job.sources.iter().enumerate() {
        if src.append {
            continue;
        }
        for t in src.tracks.iter().filter(|t| t.copy) {
            let k = format!("{f}:{}", t.id);
            if !order.contains(&k) {
                order.push(k);
            }
        }
    }
    if order.len() > 1 {
        a.extend(["--track-order".into(), order.join(",")]);
    }

    if !job.chapters_file.trim().is_empty() {
        if !job.chapter_language.trim().is_empty() {
            a.extend(["--chapter-language".into(), job.chapter_language.trim().to_string()]);
        }
        a.extend(["--chapters".into(), job.chapters_file.trim().to_string()]);
    }
    for x in &job.attachments {
        if x.path.trim().is_empty() {
            continue;
        }
        if !x.name.trim().is_empty() {
            a.extend(["--attachment-name".into(), x.name.trim().to_string()]);
        }
        if !x.mime.trim().is_empty() {
            a.extend(["--attachment-mime-type".into(), x.mime.trim().to_string()]);
        }
        if !x.description.trim().is_empty() {
            a.extend(["--attachment-description".into(), x.description.trim().to_string()]);
        }
        a.extend(["--attach-file".into(), x.path.trim().to_string()]);
    }
    Ok(a)
}

fn util_split(s: &str) -> Vec<String> {
    super::cmdbuild::split_args(s)
}

fn hms(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Avvisi prima di partire (non bloccanti)
pub fn warnings(job: &MuxJob) -> Vec<String> {
    let mut w = Vec::new();
    let used: Vec<(usize, &MuxSource)> = job.sources.iter().enumerate().filter(|(_, s)| !s.append && s.tracks.iter().any(|t| t.copy)).collect();
    // durate diverse tra i file usati → possibile fuori sincrono
    if used.len() > 1 {
        let ds: Vec<f64> = used.iter().map(|(_, s)| s.duration).filter(|d| *d > 0.0).collect();
        if ds.len() > 1 {
            let (mn, mx) = ds.iter().fold((f64::MAX, 0.0f64), |(a, b), d| (a.min(*d), b.max(*d)));
            if mx - mn > 1.0 {
                let list: Vec<String> = used.iter().map(|(i, s)| format!("{} {}", letter(*i), hms(s.duration))).collect();
                w.push(format!(
                    "Le durate dei file sono diverse ({}): possono essere versioni diverse del film (tagli, PAL/NTSC). Controlla la sincronia: clicca la traccia audio e usa 🎯 Sincronizza automaticamente, oppure imposta un ritardo (ms) a mano.",
                    list.join(", ")
                ));
            }
        }
    }
    for kind in ["video", "audio", "subtitles"] {
        let sel: Vec<&MuxTrack> = used.iter().flat_map(|(_, s)| s.tracks.iter().filter(|t| t.copy && t.kind == kind)).collect();
        let defs = sel.iter().filter(|t| t.default).count();
        let nome = match kind {
            "video" => "video",
            "audio" => "audio",
            _ => "sottotitoli",
        };
        if defs > 1 {
            w.push(format!("Ci sono {defs} tracce {nome} con il flag \"predefinita\": il lettore ne userà una a caso, lasciane una sola."));
        }
        if kind == "video" && sel.len() > 1 {
            w.push(format!("Hai selezionato {} tracce video: di solito se ne tiene una sola.", sel.len()));
        }
        if kind == "video" && sel.is_empty() && !used.is_empty() {
            w.push("Nessuna traccia video selezionata: il file finale avrà solo audio/sottotitoli.".into());
        }
    }
    for (i, s) in &used {
        for t in s.tracks.iter().filter(|t| t.copy && t.kind != "video") {
            if t.language.trim().is_empty() || t.language == "und" {
                w.push(format!("File {} traccia {} ({}): lingua non indicata.", letter(*i), t.id, t.codec));
            }
        }
    }
    if Path::new(job.output.trim()).exists() {
        w.push("Il file di destinazione esiste già e verrà sovrascritto.".into());
    }
    w
}

pub fn letter(i: usize) -> String {
    ((b'A' + (i % 26) as u8) as char).to_string()
}

/// Piano per la coda: un solo passaggio con mkvmerge
pub fn plan(job: &MuxJob, s: &Settings) -> Result<Plan, String> {
    let mkv = tools::resolve(s, "mkvmerge").ok_or("mkvmerge non trovato: serve MKVToolNix nella cartella tools")?;
    let args = build_args(job)?;
    let dur = job.sources.iter().filter(|x| !x.append).map(|x| x.duration).fold(0.0, f64::max);
    let out = Path::new(job.output.trim());
    let tmp = util::parent_dir(job.output.trim()).join(format!("{}_mux_temp", out.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()));
    Ok(Plan {
        steps: vec![Step {
            label: "Multiplexer (mkvmerge)".into(),
            cmd: Cmd { program: mkv.display().to_string(), args, env: vec![] },
            pipe_into: None,
            duration: dur,
            frames: 0,
            weight: 1.0,
            par: 0,
            group: 0,
        }],
        temp_dir: tmp.display().to_string(),
        warnings: warnings(job),
        dirs: vec![],
        files: vec![],
        parallel: 1,
    })
}

/// Nome del primo file prodotto (con la divisione mkvmerge aggiunge -001, -002…)
pub fn first_output(job: &MuxJob) -> String {
    if job.split.is_empty() {
        return job.output.trim().to_string();
    }
    let p = Path::new(job.output.trim());
    let stem = p.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let ext = p.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
    p.with_file_name(format!("{stem}-001{ext}")).display().to_string()
}
