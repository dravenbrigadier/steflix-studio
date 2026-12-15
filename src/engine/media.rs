//! Analisi del sorgente con ffprobe (equivalente del MediaInfo di StaxRip) + autocrop.

use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct HdrInfo {
    pub is_hdr: bool,
    /// "HDR10", "HLG", "Dolby Vision", "HDR10+" ...
    pub format: String,
    /// Stringa master-display in formato x265: G(x,y)B(x,y)R(x,y)WP(x,y)L(max,min)
    pub master_display: String,
    pub max_cll: u32,
    pub max_fall: u32,
    pub dolby_vision: bool,
    pub hdr10_plus: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct VideoStream {
    pub index: u32,
    pub codec: String,
    pub profile: String,
    pub width: u32,
    pub height: u32,
    pub sar: String,
    pub dar: String,
    pub fps: f64,
    pub fps_str: String,
    pub pix_fmt: String,
    pub bit_depth: u32,
    pub color_primaries: String,
    pub color_transfer: String,
    pub color_space: String,
    pub color_range: String,
    pub field_order: String,
    pub bitrate: u64,
    pub frames: u64,
    pub hdr: HdrInfo,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AudioStream {
    pub index: u32,
    /// Posizione tra le sole tracce audio (0-based)
    pub order: u32,
    pub codec: String,
    pub profile: String,
    pub channels: u32,
    pub layout: String,
    pub sample_rate: u32,
    pub bitrate: u64,
    pub language: String,
    pub title: String,
    pub default: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SubStream {
    pub index: u32,
    pub order: u32,
    pub codec: String,
    pub language: String,
    pub title: String,
    pub default: bool,
    pub forced: bool,
    /// true per sottotitoli testuali (srt/ass/...), false per bitmap (PGS/VobSub)
    pub text: bool,
    /// Numero di sottotitoli nella traccia (statistiche di mkvmerge o conteggio completo; 0 = sconosciuto)
    pub events: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Chapter {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct MediaInfo {
    pub path: String,
    pub format: String,
    pub format_long: String,
    pub duration: f64,
    pub size: u64,
    pub bitrate: u64,
    pub title: String,
    pub video: Vec<VideoStream>,
    pub audio: Vec<AudioStream>,
    pub subtitles: Vec<SubStream>,
    pub chapters: Vec<Chapter>,
    /// Allegati non immagine (font per i sottotitoli ASS, ecc.)
    pub attachments: u32,
    /// Copertine/poster (immagini allegate, che alcuni lettori mostrano come seconda traccia video)
    pub covers: u32,
}

impl MediaInfo {
    pub fn main_video(&self) -> Option<&VideoStream> {
        self.video.first()
    }
}

fn s(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(x) => x.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn num(v: &Value, k: &str) -> f64 {
    match &v[k] {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(x) => x.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
fn tag(v: &Value, k: &str) -> String {
    let t = &v["tags"];
    if let Some(obj) = t.as_object() {
        for (key, val) in obj {
            if key.eq_ignore_ascii_case(k) {
                return val.as_str().unwrap_or("").to_string();
            }
        }
    }
    String::new()
}
/// Tag il cui nome inizia con `prefix` (mkvmerge scrive es. "NUMBER_OF_FRAMES-eng").
fn tag_prefix(v: &Value, prefix: &str) -> String {
    if let Some(obj) = v["tags"].as_object() {
        for (key, val) in obj {
            if key.to_uppercase().starts_with(prefix) {
                return val.as_str().unwrap_or("").to_string();
            }
        }
    }
    String::new()
}
fn disp(v: &Value, k: &str) -> bool {
    v["disposition"][k].as_i64().unwrap_or(0) != 0
}

fn bit_depth_of(pix_fmt: &str, raw: &str) -> u32 {
    if let Ok(b) = raw.parse::<u32>() {
        if b > 0 {
            return b;
        }
    }
    if pix_fmt.contains("12") {
        12
    } else if pix_fmt.contains("10") || pix_fmt.contains("p010") {
        10
    } else {
        8
    }
}

fn rat(v: &Value, k: &str) -> f64 {
    match &v[k] {
        Value::String(x) => util::parse_rational(x).unwrap_or(0.0),
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Legge i side_data HDR (mastering display / content light / DOVI / HDR10+).
fn apply_side_data(hdr: &mut HdrInfo, list: &Value) {
    let Some(arr) = list.as_array() else { return };
    for sd in arr {
        let t = s(sd, "side_data_type").to_ascii_lowercase();
        if t.contains("mastering display") {
            let gx = rat(sd, "green_x") * 50000.0;
            let gy = rat(sd, "green_y") * 50000.0;
            let bx = rat(sd, "blue_x") * 50000.0;
            let by = rat(sd, "blue_y") * 50000.0;
            let rx = rat(sd, "red_x") * 50000.0;
            let ry = rat(sd, "red_y") * 50000.0;
            let wx = rat(sd, "white_point_x") * 50000.0;
            let wy = rat(sd, "white_point_y") * 50000.0;
            let lmax = rat(sd, "max_luminance") * 10000.0;
            let lmin = rat(sd, "min_luminance") * 10000.0;
            if lmax > 0.0 {
                hdr.master_display = format!(
                    "G({:.0},{:.0})B({:.0},{:.0})R({:.0},{:.0})WP({:.0},{:.0})L({:.0},{:.0})",
                    gx, gy, bx, by, rx, ry, wx, wy, lmax, lmin
                );
            }
        } else if t.contains("content light") {
            hdr.max_cll = num(sd, "max_content") as u32;
            hdr.max_fall = num(sd, "max_average") as u32;
        } else if t.contains("dovi") || t.contains("dolby vision") {
            hdr.dolby_vision = true;
        } else if t.contains("hdr dynamic metadata smpte2094-40") || t.contains("hdr10+") {
            hdr.hdr10_plus = true;
        }
    }
}

pub fn parse_ffprobe(path: &str, json: &str, frame_json: Option<&str>) -> Result<MediaInfo, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| format!("JSON ffprobe non valido: {e}"))?;
    let f = &root["format"];
    let mut mi = MediaInfo {
        path: path.to_string(),
        format: s(f, "format_name"),
        format_long: s(f, "format_long_name"),
        duration: num(f, "duration"),
        size: num(f, "size") as u64,
        bitrate: num(f, "bit_rate") as u64,
        title: tag(f, "title"),
        ..Default::default()
    };
    let (mut ao, mut so) = (0u32, 0u32);
    if let Some(streams) = root["streams"].as_array() {
        for st in streams {
            let idx = num(st, "index") as u32;
            match s(st, "codec_type").as_str() {
                "video" => {
                    if disp(st, "attached_pic") {
                        mi.covers += 1;
                        continue;
                    }
                    let pix = s(st, "pix_fmt");
                    let mut fps_str = s(st, "avg_frame_rate");
                    let mut fps = util::parse_rational(&fps_str).unwrap_or(0.0);
                    if fps <= 0.0 || fps > 1000.0 {
                        fps_str = s(st, "r_frame_rate");
                        fps = util::parse_rational(&fps_str).unwrap_or(25.0);
                    }
                    let transfer = s(st, "color_transfer");
                    let mut hdr = HdrInfo::default();
                    apply_side_data(&mut hdr, &st["side_data_list"]);
                    if transfer == "smpte2084" {
                        hdr.is_hdr = true;
                        hdr.format = "HDR10".into();
                    } else if transfer == "arib-std-b67" {
                        hdr.is_hdr = true;
                        hdr.format = "HLG".into();
                    }
                    let mut frames = num(st, "nb_frames") as u64;
                    if frames == 0 {
                        let d = num(st, "duration").max(mi.duration);
                        frames = (d * fps).round() as u64;
                    }
                    mi.video.push(VideoStream {
                        index: idx,
                        codec: s(st, "codec_name"),
                        profile: s(st, "profile"),
                        width: num(st, "width") as u32,
                        height: num(st, "height") as u32,
                        sar: s(st, "sample_aspect_ratio"),
                        dar: s(st, "display_aspect_ratio"),
                        fps,
                        fps_str,
                        bit_depth: bit_depth_of(&pix, &s(st, "bits_per_raw_sample")),
                        pix_fmt: pix,
                        color_primaries: s(st, "color_primaries"),
                        color_transfer: transfer,
                        color_space: s(st, "color_space"),
                        color_range: s(st, "color_range"),
                        field_order: s(st, "field_order"),
                        bitrate: num(st, "bit_rate") as u64,
                        frames,
                        hdr,
                    });
                }
                "audio" => {
                    mi.audio.push(AudioStream {
                        index: idx,
                        order: ao,
                        codec: s(st, "codec_name"),
                        profile: s(st, "profile"),
                        channels: num(st, "channels") as u32,
                        layout: s(st, "channel_layout"),
                        sample_rate: num(st, "sample_rate") as u32,
                        bitrate: num(st, "bit_rate") as u64,
                        language: tag(st, "language"),
                        title: tag(st, "title"),
                        default: disp(st, "default"),
                    });
                    ao += 1;
                }
                "subtitle" => {
                    let codec = s(st, "codec_name");
                    let text = !matches!(
                        codec.as_str(),
                        "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub"
                    );
                    mi.subtitles.push(SubStream {
                        index: idx,
                        order: so,
                        codec,
                        language: tag(st, "language"),
                        title: tag(st, "title"),
                        default: disp(st, "default"),
                        forced: disp(st, "forced"),
                        text,
                        events: tag_prefix(st, "NUMBER_OF_FRAMES").trim().parse().unwrap_or(0),
                    });
                    so += 1;
                }
                "attachment" => {
                    let mime = st["tags"]["mimetype"].as_str().unwrap_or("").to_lowercase();
                    if mime.starts_with("image/") {
                        mi.covers += 1;
                    } else {
                        mi.attachments += 1;
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(ch) = root["chapters"].as_array() {
        for c in ch {
            mi.chapters.push(Chapter {
                start: num(c, "start_time"),
                end: num(c, "end_time"),
                title: tag(c, "title"),
            });
        }
    }
    // Side data a livello di frame (mastering display spesso è solo qui)
    if let (Some(fj), Some(v)) = (frame_json, mi.video.first_mut()) {
        if let Ok(fr) = serde_json::from_str::<Value>(fj) {
            if let Some(frames) = fr["frames"].as_array() {
                for frm in frames {
                    apply_side_data(&mut v.hdr, &frm["side_data_list"]);
                }
            }
        }
    }
    if let Some(v) = mi.video.first_mut() {
        let h = &mut v.hdr;
        if h.dolby_vision {
            h.is_hdr = true;
            h.format = if h.format.is_empty() { "Dolby Vision".into() } else { format!("Dolby Vision + {}", h.format) };
        }
        if h.hdr10_plus {
            h.is_hdr = true;
            h.format = "HDR10+".into();
        }
    }
    Ok(mi)
}

/// Una cartella Blu-ray (quella che contiene BDMV, o BDMV stessa) diventa un sorgente leggibile:
/// "bluray:<cartella>" se ffmpeg ha libbluray (segue la playlist principale), altrimenti il .m2ts più grande.
pub fn resolve_bluray(settings: &Settings, dir: &str) -> Result<String, String> {
    let mut root = std::path::PathBuf::from(dir.trim_end_matches(['\\', '/']));
    if root.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("BDMV")).unwrap_or(false) {
        root = root.parent().map(|x| x.to_path_buf()).unwrap_or(root);
    }
    let bdmv = ["BDMV", "bdmv"].iter().map(|n| root.join(n)).find(|x| x.is_dir()).ok_or("La cartella scelta non contiene BDMV: non sembra un Blu-ray.")?;
    if let Ok(ff) = tools::require(settings, "ffmpeg") {
        if let Ok((out, _, _)) = util::run_capture(&ff, &["-hide_banner", "-protocols"]) {
            if out.lines().any(|l| l.trim() == "bluray") {
                return Ok(format!("bluray:{}", root.display()));
            }
        }
    }
    let stream = ["STREAM", "stream"].iter().map(|n| bdmv.join(n)).find(|x| x.is_dir()).ok_or("Cartella BDMV\\STREAM non trovata.")?;
    let mut best: Option<(u64, std::path::PathBuf)> = None;
    for e in std::fs::read_dir(&stream).map_err(|e| e.to_string())?.flatten() {
        let pth = e.path();
        if pth.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("m2ts")).unwrap_or(false) {
            let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
            if best.as_ref().map(|b| sz > b.0).unwrap_or(true) {
                best = Some((sz, pth));
            }
        }
    }
    best.map(|b| b.1.display().to_string()).ok_or("Nessun file .m2ts nel Blu-ray.".into())
}

pub fn probe(settings: &Settings, path: &str) -> Result<MediaInfo, String> {
    let resolved;
    let path = if !path.starts_with("bluray:") && std::path::Path::new(path).is_dir() {
        resolved = resolve_bluray(settings, path)?;
        resolved.as_str()
    } else {
        path
    };
    let ffprobe = tools::require(settings, "ffprobe")?;
    let (out, err, ok) = util::run_capture(
        &ffprobe,
        &["-v", "error", "-print_format", "json", "-show_format", "-show_streams", "-show_chapters", path],
    )?;
    if !ok || out.trim().is_empty() {
        return Err(format!("ffprobe non riesce a leggere il file: {}", err.trim()));
    }
    // Primo frame video per i metadati HDR
    let frames = util::run_capture(
        &ffprobe,
        &[
            "-v", "error", "-select_streams", "v:0", "-read_intervals", "%+#1",
            "-show_frames", "-show_entries", "frame=side_data_list", "-print_format", "json", path,
        ],
    )
    .ok()
    .map(|(o, _, _)| o);
    parse_ffprobe(path, &out, frames.as_deref())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CropResult {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// Autocrop: campiona più punti del video con cropdetect e tiene il rettangolo più grande.
pub fn autocrop(settings: &Settings, mi: &MediaInfo) -> Result<CropResult, String> {
    let ffmpeg = tools::require(settings, "ffmpeg")?;
    let v = mi.main_video().ok_or("Nessuna traccia video")?;
    let (w, h) = (v.width, v.height);
    let limit = if v.bit_depth > 8 { "96" } else { "24" };
    let points = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85];
    let handles: Vec<_> = points
        .iter()
        .map(|p| {
            let ffmpeg = ffmpeg.clone();
            let t = format!("{:.3}", mi.duration * p);
            let path = mi.path.clone();
            let lim = limit.to_string();
            std::thread::spawn(move || {
                let args = [
                    "-hide_banner", "-ss", &t, "-i", &path, "-map", "0:v:0", "-frames:v", "12",
                    "-vf", &format!("cropdetect=limit={lim}:round=2:reset=0"), "-f", "null", "-",
                ];
                util::run_capture(&ffmpeg, &args).map(|(_, e, _)| e).unwrap_or_default()
            })
        })
        .collect();
    // Rettangolo più grande tra tutti i campioni (evita di tagliare scene scure)
    let (mut x1, mut y1, mut x2, mut y2) = (w, h, 0u32, 0u32);
    let mut found = false;
    for hnd in handles {
        let log = hnd.join().unwrap_or_default();
        if let Some(pos) = log.rfind("crop=") {
            let rest = &log[pos + 5..];
            let token: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == ':').collect();
            let p: Vec<u32> = token.split(':').filter_map(|x| x.parse().ok()).collect();
            if p.len() == 4 && p[0] > 0 && p[1] > 0 {
                found = true;
                x1 = x1.min(p[2]);
                y1 = y1.min(p[3]);
                x2 = x2.max(p[2] + p[0]);
                y2 = y2.max(p[3] + p[1]);
            }
        }
    }
    if !found {
        return Ok(CropResult::default());
    }
    let even = |x: u32| x & !1;
    Ok(CropResult {
        left: even(x1),
        top: even(y1),
        right: even(w.saturating_sub(x2.min(w))),
        bottom: even(h.saturating_sub(y2.min(h))),
    })
}
