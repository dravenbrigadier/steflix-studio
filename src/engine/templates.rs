//! Template (profili) salvati dall'utente + template predefiniti, e anteprima fotogrammi.

use super::cmdbuild;
use super::project::{AudioTrack, FilterSettings, Project, VideoSettings};
use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};

/// Un template conserva impostazioni video, filtri, contenitore e regole audio,
/// non il sorgente (come i "Template" di StaxRip).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Template {
    pub name: String,
    pub builtin: bool,
    pub description: String,
    pub container: String,
    pub video: VideoSettings,
    pub filters: FilterSettings,
    /// Regola audio applicata a tutte le tracce: codec/bitrate/canali ("" = non cambiare)
    pub audio_codec: String,
    pub audio_bitrate: u32,
    pub audio_channels: u32,
    /// Copia senza ricodificare le tracce già AC3/E-AC3 con bitrate non superiore a quello della regola
    pub audio_keep_lossy: bool,
    /// Lingue audio da tenere, in ordine di preferenza (es. "ita,eng"); vuoto = tutte.
    /// La prima lingua presente diventa la traccia predefinita.
    pub audio_languages: String,
    /// Una sola traccia per lingua: la migliore (lossless > DTS > E-AC3 > AC3 > altre), commenti esclusi
    pub audio_one_per_language: bool,
}

impl Template {
    pub fn from_project(name: &str, p: &Project) -> Template {
        let first = p.audio.iter().find(|a| a.enabled);
        let mut f = p.filters.clone();
        // crop e sottotitoli impressi dipendono dal sorgente
        f.crop = Default::default();
        f.burn_subtitle = -1;
        Template {
            name: name.into(),
            builtin: false,
            description: String::new(),
            container: p.container.clone(),
            video: p.video.clone(),
            filters: f,
            audio_codec: first.map(|a| a.codec.clone()).unwrap_or_default(),
            audio_bitrate: first.map(|a| a.bitrate).unwrap_or(0),
            audio_channels: first.map(|a| a.channels).unwrap_or(0),
            audio_keep_lossy: false,
            audio_languages: String::new(),
            audio_one_per_language: false,
        }
    }

    pub fn apply(&self, p: &mut Project, settings: &Settings) {
        p.container = self.container.clone();
        p.video = self.video.clone();
        let crop = p.filters.crop.clone();
        let burn = p.filters.burn_subtitle;
        let (w, h) = (p.filters.width, p.filters.height);
        p.filters = self.filters.clone();
        p.filters.crop = crop;
        p.filters.burn_subtitle = burn;
        if !self.filters.resize {
            p.filters.width = w;
            p.filters.height = h;
        }
        self.select_audio(p);
        if !self.audio_codec.is_empty() {
            let media = p.media.clone();
            for a in p.audio.iter_mut() {
                if !a.external_path.is_empty() {
                    apply_audio(a, self);
                    continue;
                }
                let src = media.as_ref().and_then(|m| m.audio.iter().find(|x| x.index == a.stream_index));
                let keep = src.map(|x| self.copyable(x)).unwrap_or(false);
                if keep {
                    a.codec = "copy".into();
                    a.channels = 0;
                } else {
                    apply_audio(a, self);
                    // il titolo del sorgente (es. "TrueHD Atmos 7.1") non descrive più la traccia ricodificata
                    if a.codec != "copy" && !a.title.is_empty() {
                        let src_ch = src.map(|x| x.channels).unwrap_or(0);
                        let mut ch = if a.channels > 0 && (src_ch == 0 || a.channels <= src_ch) { a.channels } else { src_ch };
                        if matches!(a.codec.as_str(), "ac3" | "eac3") && ch > 6 {
                            ch = 6;
                        }
                        let codec = match a.codec.as_str() {
                            "eac3" => "E-AC3",
                            "ac3" => "AC3",
                            "aac" => "AAC",
                            "libopus" => "Opus",
                            "flac" => "FLAC",
                            "libmp3lame" => "MP3",
                            other => other,
                        };
                        let lay = match ch {
                            1 => " 1.0",
                            2 => " 2.0",
                            6 => " 5.1",
                            8 => " 7.1",
                            _ => "",
                        };
                        a.title = format!("{codec}{lay}");
                    }
                }
            }
        }
        // Il percorso scelto dall'utente resta: cambia solo l'estensione se il contenitore è diverso.
        if p.output.trim().is_empty() || p.source.trim().is_empty() {
            p.output = super::project::default_output(p, settings);
        } else {
            let ext = super::project::container_ext(&p.container);
            let path = std::path::Path::new(&p.output);
            if path.extension().map(|e| !e.to_string_lossy().eq_ignore_ascii_case(ext)).unwrap_or(true) {
                p.output = path.with_extension(ext).display().to_string();
            }
        }
    }
}

impl Template {
    /// La traccia del sorgente si può copiare così com'è: stesso formato della regola
    /// (AC3 va bene anche se la regola è E-AC3, non il contrario) e bitrate non superiore.
    fn copyable(&self, x: &super::media::AudioStream) -> bool {
        if !self.audio_keep_lossy || self.audio_codec.is_empty() || self.audio_codec == "copy" {
            return false;
        }
        let same = x.codec == self.audio_codec || (self.audio_codec == "eac3" && x.codec == "ac3");
        same && (x.bitrate == 0 || x.bitrate <= self.audio_bitrate.max(1) as u64 * 1000)
    }

    /// Scelta delle tracce audio: lingue volute e una sola traccia (la migliore) per lingua.
    fn select_audio(&self, p: &mut Project) {
        let langs: Vec<String> = self.audio_languages.split([',', ' ', ';']).map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
        if langs.is_empty() && !self.audio_one_per_language {
            return;
        }
        let media = p.media.clone();
        let src_of = |a: &AudioTrack| media.as_ref().and_then(|m| m.audio.iter().find(|x| x.index == a.stream_index)).cloned();
        let norm = |l: &str| -> String {
            let l = l.trim().to_lowercase();
            match l.as_str() {
                "it" | "ita" | "italian" | "italiano" => "ita".into(),
                "en" | "eng" | "english" | "inglese" => "eng".into(),
                _ => l,
            }
        };
        let internal: Vec<usize> = (0..p.audio.len()).filter(|&i| p.audio[i].external_path.is_empty()).collect();
        // 1) lingue
        if !langs.is_empty() {
            let wanted: Vec<String> = langs.iter().map(|l| norm(l)).collect();
            let any = internal.iter().any(|&i| wanted.contains(&norm(&p.audio[i].language)));
            if any {
                for &i in &internal {
                    p.audio[i].enabled = wanted.contains(&norm(&p.audio[i].language));
                }
            }
        }
        // 2) una per lingua, la migliore
        if self.audio_one_per_language {
            let rank = |a: &AudioTrack| -> (i32, u32, u64) {
                let s = src_of(a);
                let codec = s.as_ref().map(|x| x.codec.as_str()).unwrap_or(a.src_codec.as_str()).to_string();
                let prof = s.as_ref().map(|x| x.profile.to_lowercase()).unwrap_or_default();
                let title = format!("{} {}", a.title, s.as_ref().map(|x| x.title.as_str()).unwrap_or("")).to_lowercase();
                if title.contains("comment") || title.contains("commento") {
                    return (-10, 0, 0);
                }
                // una traccia già nel formato giusto e di buona qualità si copia senza perdite: ha la precedenza
                if let Some(x) = s.as_ref() {
                    if self.copyable(x) && (x.bitrate == 0 || x.bitrate as f64 >= self.audio_bitrate as f64 * 600.0) {
                        return (10, x.channels, x.bitrate);
                    }
                }
                let r = match codec.as_str() {
                    "truehd" | "mlp" | "flac" | "pcm_s16le" | "pcm_s24le" | "alac" => 6,
                    "dts" if prof.contains("ma") || prof.contains(":x") || prof.ends_with(" x") => 6,
                    "dts" if prof.contains("hd") || prof.contains("hra") => 5,
                    "dts" => 4,
                    "eac3" => 3,
                    "ac3" => 2,
                    _ => 1,
                };
                (r, s.as_ref().map(|x| x.channels).unwrap_or(0), s.as_ref().map(|x| x.bitrate).unwrap_or(0))
            };
            let mut best: std::collections::BTreeMap<String, usize> = Default::default();
            for &i in &internal {
                if !p.audio[i].enabled {
                    continue;
                }
                let l = norm(&p.audio[i].language);
                match best.get(&l) {
                    Some(&j) if rank(&p.audio[j]) >= rank(&p.audio[i]) => {}
                    _ => {
                        best.insert(l, i);
                    }
                }
            }
            for &i in &internal {
                if p.audio[i].enabled {
                    p.audio[i].enabled = best.values().any(|&j| j == i);
                }
            }
        }
        // traccia predefinita: la prima lingua della lista presente
        if !langs.is_empty() {
            let wanted: Vec<String> = langs.iter().map(|l| norm(l)).collect();
            if let Some(&d) = wanted.iter().find_map(|w| internal.iter().find(|&&i| p.audio[i].enabled && norm(&p.audio[i].language) == *w)) {
                for &i in &internal {
                    p.audio[i].default = i == d;
                }
            }
        }
        // l'ordine in uscita segue la lista delle lingue
        if !langs.is_empty() {
            let wanted: Vec<String> = langs.iter().map(|l| norm(l)).collect();
            let pos = |a: &AudioTrack| wanted.iter().position(|w| *w == norm(&a.language)).unwrap_or(usize::MAX);
            p.audio.sort_by_key(|a| (!a.enabled, pos(a)));
        }
    }
}

fn apply_audio(a: &mut AudioTrack, t: &Template) {
    a.codec = t.audio_codec.clone();
    if t.audio_bitrate > 0 {
        a.bitrate = t.audio_bitrate;
    }
    a.channels = t.audio_channels;
}

fn dir() -> std::path::PathBuf {
    let d = util::config_dir().join("templates");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn safe_name(n: &str) -> String {
    n.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn vs(encoder: &str, codec: &str, rate: &str, q: f64, preset: &str, depth: u32) -> VideoSettings {
    VideoSettings {
        encoder: encoder.into(),
        codec: codec.into(),
        rate: rate.into(),
        quality: q,
        preset: preset.into(),
        bit_depth: depth,
        ..Default::default()
    }
}

pub fn builtin() -> Vec<Template> {
    let mk = |name: &str, desc: &str, cont: &str, v: VideoSettings, ac: &str, ab: u32| Template {
        name: name.into(),
        builtin: true,
        description: desc.into(),
        container: cont.into(),
        video: v,
        filters: FilterSettings::default(),
        audio_codec: ac.into(),
        audio_bitrate: ab,
        audio_channels: 0,
        audio_keep_lossy: false,
        audio_languages: String::new(),
        audio_one_per_language: false,
    };
    let mut twopass = vs("ffmpeg_x264", "h264", "twopass", 20.0, "slow", 8);
    twopass.bitrate = 4000;
    let mut nv_av1 = vs("nvencc", "av1", "crf", 30.0, "p7", 10);
    nv_av1.lookahead = 32;
    let mut nv_hevc = vs("nvencc", "hevc", "crf", 24.0, "p7", 10);
    nv_hevc.lookahead = 32;
    vec![
        mk("x265 Alta qualità (CRF 20)", "HEVC 10-bit software, slow — archivio di qualità", "mkv", vs("ffmpeg_x265", "hevc", "crf", 20.0, "slow", 10), "copy", 0),
        mk("x264 Compatibilità (CRF 19)", "H.264 8-bit, riproducibile ovunque", "mp4", vs("ffmpeg_x264", "h264", "crf", 19.0, "slow", 8), "aac", 192),
        mk("x264 2 passaggi 4000 kbps", "Bitrate controllato, utile per dimensione obiettivo", "mp4", twopass, "aac", 192),
        mk("SVT-AV1 Efficiente (CRF 30)", "AV1 10-bit software, ottimo rapporto qualità/peso", "mkv", vs("ffmpeg_svtav1", "av1", "crf", 30.0, "6", 10), "libopus", 160),
        mk("NVIDIA NVEncC HEVC 10-bit (QVBR 24)", "GPU NVIDIA, HDR/Dolby Vision passthrough, filtri CUDA", "mkv", nv_hevc, "copy", 0),
        mk("NVIDIA NVEncC AV1 (QVBR 30)", "GPU RTX 40/50 — AV1 velocissimo", "mkv", nv_av1, "copy", 0),
        mk("NVIDIA ffmpeg NVENC HEVC (CQ 24)", "NVENC tramite ffmpeg, nessun tool esterno", "mkv", vs("ffmpeg_nvenc", "hevc", "crf", 24.0, "p7", 10), "copy", 0),
        mk("Intel QSVEncC HEVC (ICQ 23)", "GPU Intel Quick Sync", "mkv", vs("qsvencc", "hevc", "crf", 23.0, "best", 10), "copy", 0),
        mk("Intel ffmpeg QSV AV1 (ICQ 28)", "Arc / Core Ultra AV1 tramite ffmpeg", "mkv", vs("ffmpeg_qsv", "av1", "crf", 28.0, "slower", 10), "copy", 0),
        mk("AMD VCEEncC HEVC (QVBR 24)", "GPU AMD AMF", "mkv", vs("vceencc", "hevc", "crf", 24.0, "slow", 10), "copy", 0),
        mk("AMD ffmpeg AMF HEVC (QVBR 24)", "AMF tramite ffmpeg", "mkv", vs("ffmpeg_amf", "hevc", "crf", 24.0, "quality", 10), "copy", 0),
        mk("Remux (solo copia)", "Cambia contenitore/tracce senza ricodificare", "mkv", vs("copy", "copy", "crf", 0.0, "", 8), "copy", 0),
        mk("ProRes 422 HQ (montaggio)", "Intermedio per editing", "mov", vs("ffmpeg_prores", "prores", "crf", 0.0, "", 10), "pcm_s16le", 0),
        mk("Web VP9 (WebM)", "VP9 + Opus per il web", "webm", vs("ffmpeg_vp9", "vp9", "crf", 32.0, "2", 8), "libopus", 128),
    ]
}

pub fn list() -> Vec<Template> {
    let mut v = builtin();
    if let Ok(rd) = std::fs::read_dir(dir()) {
        let mut user: Vec<Template> = rd
            .flatten()
            .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|s| serde_json::from_str::<Template>(&s).ok())
            .collect();
        user.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        v.extend(user);
    }
    v
}

pub fn save(t: &Template) -> Result<(), String> {
    let s = serde_json::to_string_pretty(t).map_err(|e| e.to_string())?;
    std::fs::write(dir().join(format!("{}.json", safe_name(&t.name))), s).map_err(|e| e.to_string())
}

pub fn delete(name: &str) -> Result<(), String> {
    let f = file_of(name).ok_or_else(|| format!("Profilo \"{name}\" non trovato (i profili predefiniti non si possono eliminare)"))?;
    std::fs::remove_file(f).map_err(|e| e.to_string())
}

/// File del profilo utente con quel nome (cerca anche dentro i file, se il nome del file è diverso)
fn file_of(name: &str) -> Option<std::path::PathBuf> {
    let direct = dir().join(format!("{}.json", safe_name(name)));
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir()).ok()?.flatten().map(|e| e.path()).find(|p| {
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Template>(&s).ok()).map(|t| t.name == name).unwrap_or(false)
    })
}

fn name_taken(name: &str) -> bool {
    list().iter().any(|t| t.name.eq_ignore_ascii_case(name))
}

/// Primo nome libero: "Nome", "Nome (2)", "Nome (3)"...
pub fn free_name(base: &str) -> String {
    let base = base.trim();
    let base = if base.is_empty() { "Profilo" } else { base };
    if !name_taken(base) {
        return base.to_string();
    }
    (2..1000).map(|i| format!("{base} ({i})")).find(|n| !name_taken(n)).unwrap_or_else(|| base.to_string())
}

/// Salva un profilo utente; con `old_name` diverso lo rinomina (il vecchio file viene sostituito).
pub fn put(mut t: Template, old_name: Option<&str>) -> Result<Template, String> {
    t.name = t.name.trim().to_string();
    if t.name.is_empty() {
        return Err("Il nome del profilo non può essere vuoto".into());
    }
    let renaming = old_name.map(|o| o != t.name).unwrap_or(true);
    if renaming && builtin().iter().any(|b| b.name.eq_ignore_ascii_case(&t.name)) {
        return Err("Esiste già un profilo predefinito con questo nome".into());
    }
    if renaming && old_name.is_some() && list().iter().any(|x| !x.builtin && x.name.eq_ignore_ascii_case(&t.name) && Some(x.name.as_str()) != old_name) {
        return Err(format!("Esiste già un profilo \"{}\"", t.name));
    }
    t.builtin = false;
    if let Some(old) = old_name {
        if let Some(f) = file_of(old) {
            let _ = std::fs::remove_file(f);
        }
    }
    save(&t)?;
    Ok(t)
}

/// Esporta un profilo (anche predefinito) in un file .json
pub fn export(t: &Template, path: &str) -> Result<(), String> {
    let mut t = t.clone();
    t.builtin = false;
    let s = serde_json::to_string_pretty(&t).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())
}

/// Importa uno o più profili da file .json (un profilo o un array di profili). Ritorna i nomi importati.
pub fn import(path: &str, replace: bool) -> Result<Vec<String>, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| format!("File non valido: {e}"))?;
    let items: Vec<serde_json::Value> = match v {
        serde_json::Value::Array(a) => a,
        other => vec![other],
    };
    let mut out = Vec::new();
    for it in items {
        let mut t: Template = serde_json::from_value(it).map_err(|e| format!("Profilo non valido: {e}"))?;
        t.builtin = false;
        let existing_user = list().iter().any(|x| !x.builtin && x.name == t.name);
        if replace && existing_user {
            // sostituisce il profilo omonimo (stesso file)
            if let Some(f) = file_of(&t.name) {
                let _ = std::fs::remove_file(f);
            }
        } else {
            t.name = free_name(&t.name);
        }
        save(&t)?;
        out.push(t.name);
    }
    if out.is_empty() {
        return Err("Il file non contiene profili".into());
    }
    Ok(out)
}

/// Esporta tutti i profili utente in un unico file
pub fn export_all(path: &str) -> Result<usize, String> {
    let user: Vec<Template> = list().into_iter().filter(|t| !t.builtin).collect();
    let s = serde_json::to_string_pretty(&user).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())?;
    Ok(user.len())
}

/// Anteprima JPEG (data URL) del fotogramma al tempo `t`, con o senza filtri.
/// Anteprima del fotogramma passato attraverso lo script VapourSynth.
fn preview_vs(settings: &Settings, p: &Project, t: f64, max_width: u32) -> Result<String, String> {
    let ff = tools::require(settings, "ffmpeg")?;
    let (vspipe, root, plugins) = cmdbuild::vs_paths(settings).ok_or("VapourSynth non trovato")?;
    let dir = util::config_dir().join("vsprev");
    let _ = std::fs::create_dir_all(&dir);
    let mut pp = p.clone();
    pp.trim_start = t.max(0.0);
    pp.trim_end = 0.0;
    pp.frames_limit = 1;
    let script = dir.join("preview.vpy");
    let y4m = dir.join("preview.y4m");
    std::fs::write(&script, cmdbuild::vs_script(&pp, &plugins)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&y4m);
    let mut cmd = std::process::Command::new(&vspipe);
    cmd.args(["-c", "y4m", &script.display().to_string(), &y4m.display().to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let old = std::env::var("PATH").unwrap_or_default();
    let sep = if cfg!(windows) { ";" } else { ":" };
    cmd.env("PATH", format!("{}{}{}", root.display(), sep, old));
    util::prepare_command(&mut cmd, "normal");
    let out = cmd.output().map_err(|e| format!("Impossibile avviare vspipe: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = msg[msg.len().saturating_sub(6)..].join("\n");
        return Err(format!("Errore nello script VapourSynth:\n{}", tail));
    }
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-i"].iter().map(|x| x.to_string()).collect();
    a.push(y4m.display().to_string());
    a.extend(["-frames:v", "1"].iter().map(|x| x.to_string()));
    if max_width > 0 {
        a.extend(["-vf".to_string(), format!("scale='min({max_width},iw)':-2")]);
    }
    a.extend(["-q:v", "3", "-f", "image2", "-c:v", "mjpeg", "pipe:1"].iter().map(|x| x.to_string()));
    let (bytes, err, ok) = util::run_capture_bytes(&ff, &a)?;
    let _ = std::fs::remove_file(&y4m);
    if !ok || bytes.is_empty() {
        return Err(err.lines().last().unwrap_or("errore anteprima").to_string());
    }
    Ok(format!("data:image/jpeg;base64,{}", util::base64_encode(&bytes)))
}

pub fn preview(settings: &Settings, p: &Project, t: f64, filtered: bool, max_width: u32) -> Result<String, String> {
    if filtered && p.filters.vs_enabled {
        return preview_vs(settings, p, t, max_width);
    }
    let ff = tools::require(settings, "ffmpeg")?;
    let try_run = |tm: bool| -> Result<Vec<u8>, String> {
        let args = cmdbuild::preview_args(p, t, filtered, tm, max_width);
        let (out, err, ok) = util::run_capture_bytes(&ff, &args)?;
        if ok && !out.is_empty() {
            Ok(out)
        } else {
            Err(err.lines().last().unwrap_or("errore anteprima").to_string())
        }
    };
    let bytes = match try_run(true) {
        Ok(b) => b,
        Err(_) => try_run(false)?, // ffmpeg senza zimg: anteprima senza tonemap
    };
    Ok(format!("data:image/jpeg;base64,{}", util::base64_encode(&bytes)))
}

/// Miniature per la timeline dell'editor (generate in parallelo).
pub fn thumbnails(settings: &Settings, p: &Project, count: u32, width: u32) -> Vec<String> {
    let dur = p.media.as_ref().map(|m| m.duration).unwrap_or(0.0);
    if dur <= 0.0 {
        return vec![];
    }
    let n = count.clamp(1, 40);
    let handles: Vec<_> = (0..n)
        .map(|i| {
            let s = settings.clone();
            let pp = p.clone();
            let t = dur * (i as f64 + 0.5) / n as f64;
            std::thread::spawn(move || preview(&s, &pp, t, false, width).unwrap_or_default())
        })
        .collect();
    handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
}
