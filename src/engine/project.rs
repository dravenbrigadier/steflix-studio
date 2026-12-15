//! Modello del progetto (equivalente di un progetto .srip di StaxRip).

use super::media::MediaInfo;
use super::tools::Settings;
use super::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct VideoSettings {
    /// ffmpeg_x264 | ffmpeg_x265 | ffmpeg_svtav1 | ffmpeg_vp9 | ffmpeg_prores | ffmpeg_ffv1 |
    /// ffmpeg_nvenc | ffmpeg_qsv | ffmpeg_amf | x264 | x265 | svtav1 | nvencc | qsvencc | vceencc | copy
    pub encoder: String,
    /// h264 | hevc | av1 | vp9 (usato dagli encoder hardware)
    pub codec: String,
    /// crf | cqp | vbr | cbr | twopass | icq | qvbr
    pub rate: String,
    pub quality: f64,
    pub bitrate: u32,
    pub max_bitrate: u32,
    /// Dimensione obiettivo in MB (0 = disattivato, sovrascrive bitrate)
    pub target_size_mb: f64,
    /// Con la dimensione obiettivo: bitrate video minimo e massimo (0 = nessun limite).
    /// Film corto → non supera il massimo (file più piccolo); film lungo → non scende sotto il minimo (file più grande).
    pub size_min_kbps: u32,
    pub size_max_kbps: u32,
    pub preset: String,
    pub tune: String,
    pub profile: String,
    pub level: String,
    pub bit_depth: u32,
    pub keyint: u32,
    pub bframes: i32,
    pub ref_frames: i32,
    pub lookahead: u32,
    pub aq: bool,
    pub aq_strength: f64,
    /// Decodifica in hardware (ffmpeg -hwaccel / rigaya --avhw)
    pub hw_decode: bool,
    /// NVENC multipass: disabled | qres | fullres
    pub multipass: String,
    /// Indice GPU (-1 = automatico)
    pub gpu: i32,
    /// Conserva metadati HDR10 / HDR10+ / Dolby Vision quando possibile
    pub hdr_passthrough: bool,
    /// Argomenti extra aggiunti al comando dell'encoder
    pub custom_args: String,
    /// Codifica a chunk paralleli: quanti pezzi codificare contemporaneamente (0/1 = disattivata)
    pub chunks: u32,
    /// Opzioni avanzate dell'encoder (nome opzione senza "--" → valore).
    /// "true"/"false" per le opzioni booleane.
    pub options: BTreeMap<String, String>,
}

impl Default for VideoSettings {
    fn default() -> Self {
        VideoSettings {
            encoder: "ffmpeg_x265".into(),
            codec: "hevc".into(),
            rate: "crf".into(),
            quality: 20.0,
            bitrate: 5000,
            max_bitrate: 0,
            target_size_mb: 0.0,
            size_min_kbps: 0,
            size_max_kbps: 0,
            preset: "slow".into(),
            tune: String::new(),
            profile: String::new(),
            level: String::new(),
            bit_depth: 10,
            keyint: 0,
            bframes: -1,
            ref_frames: -1,
            lookahead: 0,
            aq: true,
            aq_strength: 1.0,
            hw_decode: true,
            multipass: "qres".into(),
            gpu: -1,
            hdr_passthrough: true,
            custom_args: String::new(),
            chunks: 0,
            options: BTreeMap::new(),
        }
    }
}

impl VideoSettings {
    pub fn is_rigaya(&self) -> bool {
        matches!(self.encoder.as_str(), "nvencc" | "qsvencc" | "vceencc")
    }
    pub fn is_cli(&self) -> bool {
        matches!(self.encoder.as_str(), "x264" | "x265" | "svtav1")
    }
    pub fn is_copy(&self) -> bool {
        self.encoder == "copy"
    }
    /// Codec effettivo prodotto
    pub fn out_codec(&self) -> &str {
        match self.encoder.as_str() {
            "ffmpeg_x264" | "x264" => "h264",
            "ffmpeg_x265" | "x265" => "hevc",
            "ffmpeg_svtav1" | "svtav1" => "av1",
            "ffmpeg_vp9" => "vp9",
            "ffmpeg_prores" => "prores",
            "ffmpeg_ffv1" => "ffv1",
            "copy" => "copy",
            _ => self.codec.as_str(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Crop {
    pub enabled: bool,
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct FilterSettings {
    pub crop: Crop,
    pub resize: bool,
    pub width: u32,
    pub height: u32,
    /// lanczos | spline36 | bicubic | bilinear | nvvfx-superres | ngx-vsr (solo NVEncC)
    pub resize_algo: String,
    pub keep_aspect: bool,
    /// off | yadif | yadif_double | bwdif | bwdif_double | nnedi (NVEncC) | afs (NVEncC)
    pub deinterlace: String,
    /// off | hqdn3d | nlmeans | knn (GPU)
    pub denoise: String,
    /// 1..10
    pub denoise_strength: f64,
    pub sharpen: bool,
    pub sharpen_amount: f64,
    pub deband: bool,
    /// HDR -> SDR
    pub tonemap: bool,
    /// hable | mobius | reinhard | bt2390 | pl_bt2390 | pl_spline | pl_st2094 (pl_* = libplacebo, NVEncC/QSVEncC/VCEEncC)
    pub tonemap_algo: String,
    /// Ritaglio automatico delle bande nere all'apertura del video (si salva nei profili)
    pub auto_crop: bool,
    /// 0 = invariato
    pub fps: f64,
    /// 0 | 90 | 180 | 270
    pub rotate: u32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// Ordine della traccia sottotitoli da imprimere (-1 = nessuna)
    pub burn_subtitle: i32,
    /// Filtri ffmpeg personalizzati (-vf), aggiunti in coda
    pub custom_vf: String,
    /// Con NVEncC/QSVEncC/VCEEncC usa i filtri GPU (--vpp-*)
    pub gpu_filters: bool,
    /// Filtri tramite script VapourSynth
    pub vs_enabled: bool,
    /// Corpo dello script: lavora sulla variabile `clip` (sorgente già caricato e tagliato)
    pub vs_script: String,
}

impl Default for FilterSettings {
    fn default() -> Self {
        FilterSettings {
            crop: Crop::default(),
            resize: false,
            width: 1920,
            height: 0,
            resize_algo: "lanczos".into(),
            keep_aspect: true,
            deinterlace: "off".into(),
            denoise: "off".into(),
            denoise_strength: 3.0,
            sharpen: false,
            sharpen_amount: 0.5,
            deband: false,
            tonemap: false,
            tonemap_algo: "hable".into(),
            auto_crop: false,
            fps: 0.0,
            rotate: 0,
            flip_h: false,
            flip_v: false,
            burn_subtitle: -1,
            custom_vf: String::new(),
            gpu_filters: true,
            vs_enabled: false,
            vs_script: "# Scrivi qui i filtri: la variabile `clip` contiene il video.\n# Esempio: clip = haf.QTGMC(clip, Preset='Slower', TFF=True)\n".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AudioTrack {
    pub enabled: bool,
    /// Indice assoluto dello stream nel file (ffprobe index)
    pub stream_index: u32,
    /// Posizione tra le tracce audio del sorgente (0-based)
    pub order: u32,
    /// File audio esterno (vuoto = dal sorgente)
    pub external_path: String,
    /// copy | aac | libopus | ac3 | eac3 | flac | libmp3lame | pcm_s16le | dts
    pub codec: String,
    pub bitrate: u32,
    /// 0 = invariato
    pub channels: u32,
    pub sample_rate: u32,
    pub language: String,
    pub title: String,
    pub delay_ms: i32,
    pub normalize: bool,
    pub default: bool,
    /// Solo descrizione per l'interfaccia
    pub info: String,
    pub src_codec: String,
}

impl Default for AudioTrack {
    fn default() -> Self {
        AudioTrack {
            enabled: true,
            stream_index: 0,
            order: 0,
            external_path: String::new(),
            codec: "copy".into(),
            bitrate: 192,
            channels: 0,
            sample_rate: 0,
            language: String::new(),
            title: String::new(),
            delay_ms: 0,
            normalize: false,
            default: false,
            info: String::new(),
            src_codec: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SubTrack {
    pub enabled: bool,
    pub stream_index: u32,
    pub order: u32,
    pub external_path: String,
    pub language: String,
    pub title: String,
    pub default: bool,
    pub forced: bool,
    pub codec: String,
    pub text: bool,
    pub info: String,
}

/// Segmento da conservare (tagli multipli), in secondi.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Project {
    pub name: String,
    pub source: String,
    pub media: Option<MediaInfo>,
    pub output: String,
    /// mkv | mp4 | mov | webm | ts
    pub container: String,
    pub video: VideoSettings,
    pub filters: FilterSettings,
    pub audio: Vec<AudioTrack>,
    pub subtitles: Vec<SubTrack>,
    pub copy_chapters: bool,
    pub copy_attachments: bool,
    /// Copia anche la copertina (poster) del sorgente
    pub copy_cover: bool,
    /// Modalità sicura NVEncC/QSVEncC/VCEEncC: l'encoder fa solo il video, audio/sottotitoli/capitoli con ffmpeg
    pub safe_mux: bool,
    /// Lavoro del Multiplexer (mkvmerge): se presente il job unisce tracce da più file invece di codificare
    pub mux: Option<super::mux::MuxJob>,
    pub title: String,
    /// Inizio taglio in secondi (0 = dall'inizio)
    pub trim_start: f64,
    /// Fine taglio in secondi (0 = fino alla fine)
    pub trim_end: f64,
    /// Tagli multipli: segmenti da conservare (se non vuoto sostituisce trim_start/trim_end)
    pub segments: Vec<Segment>,
    /// (interno) RPU Dolby Vision già estratto da usare e fotogrammi da saltare all'inizio
    pub dv_rpu: String,
    pub dv_offset: u64,
    /// (interno) JSON HDR10+ già estratto e fotogrammi da saltare
    pub hdr10p_json: String,
    pub hdr10p_offset: u64,
    /// (interno) numero esatto di fotogrammi da codificare (0 = tutti), per i chunk
    pub frames_limit: u64,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            name: String::new(),
            source: String::new(),
            media: None,
            output: String::new(),
            container: "mkv".into(),
            video: VideoSettings::default(),
            filters: FilterSettings::default(),
            audio: vec![],
            subtitles: vec![],
            copy_chapters: true,
            copy_attachments: true,
            copy_cover: false,
            safe_mux: false,
            mux: None,
            title: String::new(),
            trim_start: 0.0,
            trim_end: 0.0,
            segments: vec![],
            dv_rpu: String::new(),
            dv_offset: 0,
            hdr10p_json: String::new(),
            hdr10p_offset: 0,
            frames_limit: 0,
        }
    }
}

impl Project {
    /// Durata effettiva dopo il taglio
    pub fn effective_duration(&self) -> f64 {
        let segs = self.valid_segments();
        if !segs.is_empty() {
            return segs.iter().map(|s| s.end - s.start).sum();
        }
        let d = self.media.as_ref().map(|m| m.duration).unwrap_or(0.0);
        let end = if self.trim_end > 0.0 && self.trim_end < d { self.trim_end } else { d };
        (end - self.trim_start.max(0.0)).max(0.0)
    }

    /// Segmenti validi, ordinati e limitati alla durata del sorgente.
    pub fn valid_segments(&self) -> Vec<Segment> {
        let d = self.media.as_ref().map(|m| m.duration).unwrap_or(f64::MAX);
        let mut v: Vec<Segment> = self
            .segments
            .iter()
            .map(|s| Segment { start: s.start.max(0.0), end: if s.end <= 0.0 { d } else { s.end.min(d) } })
            .filter(|s| s.end - s.start > 0.05)
            .collect();
        v.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
        v
    }

    pub fn source_fps(&self) -> f64 {
        self.media
            .as_ref()
            .and_then(|m| m.main_video())
            .map(|v| v.fps)
            .filter(|f| *f > 0.0)
            .unwrap_or(25.0)
    }

    pub fn out_fps(&self) -> f64 {
        if self.filters.fps > 0.0 {
            self.filters.fps
        } else {
            self.source_fps()
        }
    }

    pub fn total_frames(&self) -> u64 {
        (self.effective_duration() * self.out_fps()).round() as u64
    }

    /// Calcola il bitrate video (kbps) per la dimensione obiettivo.
    pub fn video_bitrate_for_size(&self) -> Option<u32> {
        if self.video.target_size_mb <= 0.0 {
            return None;
        }
        let dur = self.effective_duration();
        if dur <= 0.0 {
            return None;
        }
        let total_kbits = self.video.target_size_mb * 8.0 * 1024.0 * 1024.0 / 1000.0;
        let audio_kbps: f64 = self
            .audio
            .iter()
            .filter(|a| a.enabled)
            .map(|a| {
                if a.codec == "copy" {
                    self.media
                        .as_ref()
                        .and_then(|m| m.audio.iter().find(|x| x.index == a.stream_index))
                        .map(|x| x.bitrate as f64 / 1000.0)
                        .filter(|b| *b > 0.0)
                        .unwrap_or(640.0)
                } else {
                    a.bitrate as f64
                }
            })
            .sum();
        // ~1% di overhead del container
        let mut v = total_kbits * 0.99 / dur - audio_kbps;
        if self.video.size_max_kbps > 0 {
            v = v.min(self.video.size_max_kbps as f64);
        }
        if self.video.size_min_kbps > 0 {
            v = v.max(self.video.size_min_kbps as f64);
        }
        Some(v.max(100.0) as u32)
    }

    pub fn effective_bitrate(&self) -> u32 {
        self.video_bitrate_for_size().unwrap_or(self.video.bitrate)
    }

    /// Crea un progetto predefinito a partire dall'analisi del sorgente.
    pub fn from_media(mi: MediaInfo, settings: &Settings) -> Project {
        let mut p = Project::default();
        p.container = settings.default_container.clone();
        p.source = mi.path.clone();
        p.name = if is_bluray(&mi.path) {
            std::path::Path::new(plain_source(&mi.path).trim_end_matches(['\\', '/'])).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "bluray".into())
        } else {
            util::file_stem(&mi.path)
        };
        p.title = mi.title.clone();
        for (i, a) in mi.audio.iter().enumerate() {
            let lang = if a.language.is_empty() { settings.default_language.clone() } else { a.language.clone() };
            p.audio.push(AudioTrack {
                enabled: true,
                stream_index: a.index,
                order: a.order,
                codec: "copy".into(),
                bitrate: if a.channels > 2 { 448 } else { 192 },
                language: lang,
                title: a.title.clone(),
                default: a.default || (i == 0 && !mi.audio.iter().any(|x| x.default)),
                info: format!(
                    "#{} {} {} {}ch {}Hz {}",
                    a.order + 1,
                    a.codec.to_uppercase(),
                    a.profile,
                    a.channels,
                    a.sample_rate,
                    if a.bitrate > 0 { format!("{} kbps", a.bitrate / 1000) } else { String::new() }
                ),
                src_codec: a.codec.clone(),
                ..Default::default()
            });
        }
        for s in &mi.subtitles {
            p.subtitles.push(SubTrack {
                enabled: true,
                stream_index: s.index,
                order: s.order,
                external_path: String::new(),
                language: s.language.clone(),
                title: s.title.clone(),
                default: s.default,
                forced: s.forced,
                codec: s.codec.clone(),
                text: s.text,
                info: format!("#{} {} {}", s.order + 1, s.codec, if s.forced { "(forced)" } else { "" }),
            });
        }
        if let Some(v) = mi.main_video() {
            if v.field_order == "tt" || v.field_order == "bb" || v.field_order == "tb" || v.field_order == "bt" {
                p.filters.deinterlace = "bwdif".into();
            }
            p.filters.width = v.width;
            p.filters.height = 0;
        }
        p.media = Some(mi);
        // sottotitoli forzati (tratti in lingua straniera): segnati e, se nella lingua dell'audio, predefiniti
        let _ = super::forced::apply(&mut p);
        p.output = default_output(&p, settings);
        p
    }
}

pub fn container_ext(c: &str) -> &str {
    match c {
        "mp4" => "mp4",
        "mov" => "mov",
        "webm" => "webm",
        "ts" => "ts",
        _ => "mkv",
    }
}

/// Percorso del sorgente senza prefissi di protocollo (es. "bluray:")
pub fn plain_source(src: &str) -> &str {
    src.strip_prefix("bluray:").unwrap_or(src)
}

pub fn is_bluray(src: &str) -> bool {
    src.starts_with("bluray:")
}

pub fn default_output(p: &Project, settings: &Settings) -> String {
    if p.source.trim().is_empty() {
        return String::new();
    }
    let src = plain_source(&p.source).trim_end_matches(['\\', '/']);
    let dir = if settings.output_dir.is_empty() {
        util::parent_dir(src)
    } else {
        std::path::PathBuf::from(&settings.output_dir)
    };
    let stem = if is_bluray(&p.source) {
        std::path::Path::new(src).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "bluray".into())
    } else {
        util::file_stem(src)
    };
    let base = if settings.output_template.trim().is_empty() {
        format!("{}{}", stem, settings.output_suffix)
    } else {
        super::naming::render(&settings.output_template, p, &stem, &settings.output_suffix)
    };
    let name = format!("{}.{}", base, container_ext(&p.container));
    dir.join(name).display().to_string()
}

/// Controlli di coerenza: ritorna avvisi leggibili (non bloccanti).
pub fn validate(p: &Project) -> Vec<String> {
    let mut w = Vec::new();
    let v = &p.video;
    let c = p.container.as_str();
    let oc = v.out_codec();
    if p.source.is_empty() {
        w.push("Nessun file sorgente caricato.".into());
    }
    if p.output.is_empty() {
        w.push("Percorso di output vuoto.".into());
    }
    if p.output.eq_ignore_ascii_case(&p.source) && !p.source.is_empty() {
        w.push("L'output coincide con il sorgente: verrebbe sovrascritto!".into());
    }
    if c == "webm" && !matches!(oc, "vp9" | "av1") {
        w.push(format!("WebM supporta solo VP9/AV1: il codec {oc} non è compatibile."));
    }
    if c == "mp4" && matches!(oc, "ffv1" | "prores") {
        w.push(format!("{oc} non è adatto al contenitore MP4: usa MKV o MOV."));
    }
    if v.encoder == "ffmpeg_nvenc" && v.codec == "h264" && v.bit_depth > 8 {
        w.push("NVENC H.264 a 10 bit è supportato solo dalle GPU RTX 50: verrà usato 8 bit se la GPU non lo supporta.".into());
    }
    if v.encoder == "svtav1" && v.rate == "twopass" {
        w.push("SVT-AV1 da riga di comando con input in pipe non supporta il 2 passaggi: verrà usato VBR a passaggio singolo.".into());
    }
    if p.filters.tonemap && v.hdr_passthrough {
        w.push("Tonemapping HDR→SDR attivo: i metadati HDR non verranno conservati.".into());
    }
    if v.is_rigaya() && p.filters.fps > 0.0 {
        w.push("Il cambio fps non è gestito dai filtri GPU rigaya: verrà ignorato.".into());
    }
    if v.is_rigaya() && !p.filters.custom_vf.is_empty() {
        w.push("I filtri ffmpeg personalizzati non si applicano a NVEncC/QSVEncC/VCEEncC: usa gli argomenti extra (--vpp-*).".into());
    }
    for a in p.audio.iter().filter(|a| a.enabled) {
        let src = a.src_codec.as_str();
        if c == "mp4" && a.codec == "copy" && matches!(src, "truehd" | "dts" | "pcm_s16le" | "pcm_s24le" | "mlp") {
            w.push(format!("Audio {}: {src} non può essere copiato in MP4, scegli AAC/AC3/E-AC3.", a.info));
        }
        if c == "webm" && !matches!(a.codec.as_str(), "libopus" | "libvorbis") {
            w.push(format!("Audio {}: WebM accetta solo Opus/Vorbis.", a.info));
        }
    }
    for s in p.subtitles.iter().filter(|s| s.enabled) {
        if c == "mp4" && !s.text && s.external_path.is_empty() {
            w.push(format!("Sottotitoli {}: i sottotitoli grafici (PGS/VobSub) non sono supportati in MP4 e verranno saltati.", s.info));
        }
    }
    if !p.segments.is_empty() {
        if p.valid_segments().is_empty() {
            w.push("Tagli multipli: nessun segmento valido (la fine deve essere dopo l'inizio).".into());
        } else {
            w.push(format!("Tagli multipli: {} segmenti, codificati separatamente e poi uniti. I capitoli non vengono conservati.", p.valid_segments().len()));
            if v.is_copy() {
                w.push("Con 'Copia' i tagli avvengono sui keyframe: i punti di taglio possono spostarsi di qualche secondo.".into());
            }
        }
    }
    if p.filters.vs_enabled && is_bluray(&p.source) {
        w.push("VapourSynth non può leggere direttamente un Blu-ray (bluray:): disattivalo o rimuxa prima in MKV.".into());
    }
    if p.filters.vs_enabled {
        let f = &p.filters;
        if f.deinterlace != "off" || f.denoise != "off" || f.sharpen || f.deband || f.tonemap || f.burn_subtitle >= 0 || !f.custom_vf.is_empty() {
            w.push("Con VapourSynth attivo si applicano solo lo script, il crop, il ridimensionamento e la rotazione: gli altri filtri vanno messi nello script.".into());
        }
    }
    if v.chunks > 1 && v.is_copy() {
        w.push("La codifica a chunk non serve con 'Copia'.".into());
    }
    if p.trim_end > 0.0 && p.trim_end <= p.trim_start {
        w.push("Taglio: la fine deve essere dopo l'inizio.".into());
    }
    w
}
