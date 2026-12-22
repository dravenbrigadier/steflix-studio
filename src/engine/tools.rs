//! Impostazioni dell'applicazione e ricerca dei programmi esterni (ffmpeg, x265, NVEncC...).

use super::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Cartella con gli strumenti (oltre a <exe>\tools e al PATH)
    pub tools_dir: String,
    /// Percorsi forzati per singolo strumento (chiave = id strumento)
    pub tool_paths: BTreeMap<String, String>,
    /// Cartella di output predefinita (vuota = stessa del sorgente)
    pub output_dir: String,
    /// Cartella file temporanei (vuota = accanto all'output)
    pub temp_dir: String,
    /// Suffisso aggiunto al nome del file di output
    pub output_suffix: String,
    /// Modello del nome del file finale (vuoto = nome originale + suffisso), es. "{titolo} ({anno}) {risoluzione} {codec}"
    pub output_template: String,
    pub default_container: String,
    /// idle | below_normal | normal | above_normal | high
    pub priority: String,
    pub keep_temp: bool,
    pub shutdown_after_queue: bool,
    /// Lingua predefinita per tracce senza tag (ISO 639-2)
    pub default_language: String,
    /// Sovrascrivi output esistente senza chiedere
    pub overwrite: bool,
    /// Job della coda eseguiti contemporaneamente (1-4)
    pub parallel_jobs: u32,
    /// Profilo applicato a ogni nuovo video aperto (vuoto = mantieni le impostazioni correnti)
    pub default_template: String,
    /// Profilo usato per i file aggiunti in batch (vuoto = impostazioni correnti)
    pub batch_template: String,
    /// NVEncC/QSVEncC/VCEEncC sempre in modalità sicura (solo video; audio e sottotitoli con ffmpeg)
    pub nvenc_safe_mode: bool,
    /// Repository GitHub da cui scaricare le nuove versioni del programma ("utente/repository")
    pub update_repo: String,
    /// Chiave di accesso GitHub (solo lettura) per un repository privato; vuota = repository pubblico
    pub update_token: String,
    /// Controlla da solo, all'avvio, se c'è una nuova versione del programma
    pub update_auto: bool,
    /// Lingua dell'interfaccia: it (predefinita) | en
    pub language: String,
    /// Pagella di qualità (VMAF) a fine lavoro
    pub quality_report: bool,
    /// Tema grafico: obsidian (predefinito) | synthwave | matrix | gold | bloodmoon | abyss | arctic
    pub theme: String,
    /// IA locale facoltativa (Basalt, Strata, Ollama, LM Studio…): indirizzo e modello; vuoto = ricerca automatica
    pub ai_llm_url: String,
    pub ai_llm_model: String,
    /// Servizio audio facoltativo (VoiceStudio o server compatibile con l'API di trascrizione OpenAI)
    pub ai_audio_url: String,
    pub ai_audio_model: String,
    /// Usa i servizi IA locali quando sono disponibili
    pub ai_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            tools_dir: String::new(),
            tool_paths: BTreeMap::new(),
            output_dir: String::new(),
            temp_dir: String::new(),
            output_suffix: "_orip".into(),
            output_template: String::new(),
            default_container: "mkv".into(),
            priority: "below_normal".into(),
            keep_temp: false,
            shutdown_after_queue: false,
            default_language: "ita".into(),
            overwrite: true,
            parallel_jobs: 1,
            default_template: String::new(),
            batch_template: String::new(),
            nvenc_safe_mode: false,
            update_repo: "dravenbrigadier/steflix-studio".into(),
            update_token: String::new(),
            update_auto: true,
            language: "it".into(),
            theme: "obsidian".into(),
            quality_report: true,
            ai_llm_url: String::new(),
            ai_llm_model: String::new(),
            ai_audio_url: String::new(),
            ai_audio_model: String::new(),
            ai_enabled: true,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        util::config_dir().join("settings.json")
    }
    pub fn load() -> Settings {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::path(), s).map_err(|e| e.to_string())
    }
}

/// Definizione di uno strumento esterno.
pub struct ToolDef {
    pub id: &'static str,
    pub label: &'static str,
    /// Nomi di file possibili (senza .exe)
    pub names: &'static [&'static str],
    pub version_args: &'static [&'static str],
    pub url: &'static str,
    pub purpose: &'static str,
}

pub const TOOLS: &[ToolDef] = &[
    ToolDef { id: "ffmpeg", label: "FFmpeg", names: &["ffmpeg"], version_args: &["-hide_banner", "-version"], url: "https://www.gyan.dev/ffmpeg/builds/", purpose: "Decodifica, filtri, encoder software e HW, audio, mux (obbligatorio)" },
    ToolDef { id: "ffprobe", label: "FFprobe", names: &["ffprobe"], version_args: &["-hide_banner", "-version"], url: "https://www.gyan.dev/ffmpeg/builds/", purpose: "Analisi del sorgente (obbligatorio)" },
    ToolDef { id: "x264", label: "x264", names: &["x264", "x264-10bit"], version_args: &["--version"], url: "https://artifacts.videolan.org/x264/release-win64/", purpose: "Encoder H.264 software da riga di comando" },
    ToolDef { id: "x265", label: "x265", names: &["x265"], version_args: &["--version"], url: "https://github.com/Patman86/x265-Mod-by-Patman/releases", purpose: "Encoder HEVC software da riga di comando" },
    ToolDef { id: "svtav1", label: "SVT-AV1", names: &["SvtAv1EncApp"], version_args: &["--version"], url: "https://gitlab.com/AOMediaCodec/SVT-AV1", purpose: "Encoder AV1 software da riga di comando" },
    ToolDef { id: "nvencc", label: "NVEncC (NVIDIA)", names: &["NVEncC64", "NVEncC"], version_args: &["--version"], url: "https://github.com/rigaya/NVEnc/releases", purpose: "Encoder hardware NVIDIA + filtri GPU (CUDA)" },
    ToolDef { id: "qsvencc", label: "QSVEncC (Intel)", names: &["QSVEncC64", "QSVEncC"], version_args: &["--version"], url: "https://github.com/rigaya/QSVEnc/releases", purpose: "Encoder hardware Intel Quick Sync + filtri GPU" },
    ToolDef { id: "vceencc", label: "VCEEncC (AMD)", names: &["VCEEncC64", "VCEEncC"], version_args: &["--version"], url: "https://github.com/rigaya/VCEEnc/releases", purpose: "Encoder hardware AMD AMF + filtri GPU" },
    ToolDef { id: "mkvmerge", label: "mkvmerge", names: &["mkvmerge"], version_args: &["--version"], url: "https://mkvtoolnix.download/", purpose: "Incapsulamento HEVC/Dolby Vision in MKV" },
    ToolDef { id: "dovi_tool", label: "dovi_tool", names: &["dovi_tool"], version_args: &["--version"], url: "https://github.com/quietvoid/dovi_tool/releases", purpose: "Dolby Vision: estrazione e conversione RPU per x265" },
    ToolDef { id: "hdr10plus_tool", label: "hdr10plus_tool", names: &["hdr10plus_tool"], version_args: &["--version"], url: "https://github.com/quietvoid/hdr10plus_tool/releases", purpose: "HDR10+: estrazione metadati dinamici per x265" },
    ToolDef { id: "vspipe", label: "VapourSynth (vspipe)", names: &["vspipe"], version_args: &["--version"], url: "https://github.com/vapoursynth/vapoursynth/releases", purpose: "Script di filtri VapourSynth (QTGMC, BM3D, …)" },
];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ToolInfo {
    pub id: String,
    pub label: String,
    pub path: String,
    pub found: bool,
    pub version: String,
    pub url: String,
    pub purpose: String,
}

pub fn def(id: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.id == id)
}

/// Trova il percorso di uno strumento: override → <exe>\tools → tools_dir → PATH.
pub fn resolve(settings: &Settings, id: &str) -> Option<PathBuf> {
    let d = def(id)?;
    if let Some(p) = settings.tool_paths.get(id) {
        let pb = PathBuf::from(p);
        if !p.is_empty() && pb.is_file() {
            return Some(pb);
        }
    }
    let mut dirs: Vec<PathBuf> = vec![util::exe_dir().join("tools"), util::exe_dir()];
    if !settings.tools_dir.is_empty() {
        dirs.insert(0, PathBuf::from(&settings.tools_dir));
    }
    for dir in &dirs {
        if !dir.is_dir() {
            continue;
        }
        if id == "vspipe" {
            // VapourSynth portatile: tools\VapourSynth\Lib\site-packages\vapoursynth\vspipe.exe
            let pb = dir.join("VapourSynth").join("Lib").join("site-packages").join("vapoursynth").join(util::exe_name("vspipe"));
            if pb.is_file() {
                return Some(pb);
            }
            continue;
        }
        for n in d.names {
            if let Some(p) = util::find_in_dir(dir, &util::exe_name(n), 3) {
                return Some(p);
            }
        }
    }
    for n in d.names {
        if let Some(p) = util::which(n) {
            return Some(p);
        }
    }
    None
}

pub fn require(settings: &Settings, id: &str) -> Result<PathBuf, String> {
    resolve(settings, id).ok_or_else(|| {
        let d = def(id);
        format!(
            "Strumento '{}' non trovato. Mettilo nella cartella 'tools' accanto a Steflix Studio.exe, \
             oppure indica il percorso in Impostazioni › Strumenti. Download: {}",
            d.map(|d| d.label).unwrap_or(id),
            d.map(|d| d.url).unwrap_or("")
        )
    })
}

fn first_meaningful_line(s: &str) -> String {
    s.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(140)
        .collect()
}

/// Rileva tutti gli strumenti e le loro versioni (in parallelo).
pub fn detect_all(settings: &Settings) -> Vec<ToolInfo> {
    let handles: Vec<_> = TOOLS
        .iter()
        .map(|d| {
            let s = settings.clone();
            std::thread::spawn(move || {
                let path = resolve(&s, d.id);
                let mut info = ToolInfo {
                    id: d.id.into(),
                    label: d.label.into(),
                    path: path.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
                    found: path.is_some(),
                    version: String::new(),
                    url: d.url.into(),
                    purpose: d.purpose.into(),
                };
                if let Some(p) = path {
                    if let Ok((o, e, _)) = util::run_capture(&p, d.version_args) {
                        let mut v = first_meaningful_line(&o);
                        if v.is_empty() {
                            v = first_meaningful_line(&e);
                        }
                        info.version = v;
                    }
                }
                info
            })
        })
        .collect();
    handles.into_iter().filter_map(|h| h.join().ok()).collect()
}
