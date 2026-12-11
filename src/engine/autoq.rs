//! CRF automatico: codifica alcuni campioni del film a qualità diverse, misura VMAF (o SSIM)
//! rispetto al sorgente e trova il valore più alto (file più piccolo) che rispetta l'obiettivo.

use super::cmdbuild::{self, Cmd};
use super::project::Project;
use super::queue;
use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AutoQRequest {
    /// "vmaf" | "ssim"
    pub metric: String,
    /// es. 95 per VMAF, 0.985 per SSIM
    pub target: f64,
    pub samples: u32,
    pub sample_len: f64,
}

impl Default for AutoQRequest {
    fn default() -> Self {
        AutoQRequest { metric: "vmaf".into(), target: 95.0, samples: 4, sample_len: 8.0 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AutoQTry {
    pub quality: f64,
    pub score: f64,
    pub kbps: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AutoQResult {
    pub quality: f64,
    pub score: f64,
    pub metric: String,
    pub met: bool,
    pub tries: Vec<AutoQTry>,
    pub est_size_mb: f64,
    pub note: String,
}

pub fn vmaf_available(settings: &Settings) -> bool {
    let Some(ff) = tools::resolve(settings, "ffmpeg") else { return false };
    util::run_capture(&ff, &["-hide_banner", "-filters"])
        .map(|(o, _, _)| o.contains("libvmaf"))
        .unwrap_or(false)
}

/// Intervallo di ricerca (min, max) per l'encoder: valori più alti = file più piccolo.
fn range_for(p: &Project) -> (i32, i32) {
    match p.video.encoder.as_str() {
        "ffmpeg_x264" | "x264" | "ffmpeg_x265" | "x265" => (12, 34),
        "ffmpeg_svtav1" | "svtav1" | "ffmpeg_vp9" => (15, 55),
        _ => (14, 42),
    }
}

fn parse_score(metric: &str, log: &str) -> Option<f64> {
    if metric == "vmaf" {
        let i = log.rfind("VMAF score")?;
        let rest = &log[i..];
        let j = rest.find(|c: char| c.is_ascii_digit())?;
        let num: String = rest[j..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        num.parse().ok()
    } else {
        let i = log.rfind("All:")?;
        let num: String = log[i + 4..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        num.parse().ok()
    }
}

#[allow(clippy::too_many_arguments)]
fn measure(ffmpeg: &str, p: &Project, sample_proj: &Project, sample_file: &str, metric: &str, start: f64, len: f64, priority: &str, cancel: &AtomicBool) -> Result<f64, String> {
    let (w, h) = cmdbuild::output_dims(sample_proj);
    let _ = p;
    let vidx = 0;
    let mut chain = cmdbuild::sw_filter_chain(sample_proj, false);
    chain.push(format!("scale={}:{}:flags=bicubic", w, h));
    chain.push("setpts=PTS-STARTPTS".into());
    // VMAF è addestrato su SDR: per un HDR non convertito confrontiamo entrambi dopo lo stesso tonemapping
    let hdr = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.hdr.is_hdr).unwrap_or(false) && !p.filters.tonemap;
    // parametri di ingresso espliciti: i campioni codificati possono non dichiarare lo spazio colore
    let tin = if p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.hdr.format == "HLG").unwrap_or(false) { "arib-std-b67" } else { "smpte2084" };
    let tm_s = format!("setparams=color_primaries=bt2020:color_trc={tin}:colorspace=bt2020nc:range=tv,zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv");
    let tm = tm_s.as_str();
    if hdr {
        chain.push(tm.into());
    }
    chain.push("format=yuv420p10le".into());
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    let cmp = if metric == "vmaf" { format!("libvmaf=n_threads={threads}") } else { "ssim".into() };
    let dist_tm = if hdr { format!("{tm},") } else { String::new() };
    let fc = format!(
        "[0:{vidx}]{}[ref];[1:v:0]scale={w}:{h}:flags=bicubic,setpts=PTS-STARTPTS,{dist_tm}format=yuv420p10le[dist];[dist][ref]{cmp}",
        chain.join(",")
    );
    let _ = (start, len);
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(),
        "-i".into(), sample_proj.source.clone(),
        "-i".into(), sample_file.into(),
        "-filter_complex".into(), fc, "-f".into(), "null".into(), "-".into(),
    ];
    let log = queue::run_cmd_blocking(&Cmd { program: ffmpeg.into(), args, env: vec![] }, None, priority, cancel)?;
    parse_score(metric, &log).ok_or_else(|| "Impossibile leggere il punteggio di qualità".to_string())
}

fn autoq_tmp(p: &Project, settings: &Settings) -> std::path::PathBuf {
    std::path::PathBuf::from(if settings.temp_dir.is_empty() {
        util::parent_dir(&p.output).display().to_string()
    } else {
        settings.temp_dir.clone()
    })
    .join(format!("{}_orip_autoq", util::file_stem(&p.output)))
}

pub fn run(p: &Project, settings: &Settings, req: &AutoQRequest, cancel: &AtomicBool, progress: &dyn Fn(String)) -> Result<AutoQResult, String> {
    let r = run_inner(p, settings, req, cancel, progress);
    // pulizia dei temporanei anche in caso di errore o annullamento
    let _ = std::fs::remove_dir_all(autoq_tmp(p, settings));
    r
}

fn run_inner(p: &Project, settings: &Settings, req: &AutoQRequest, cancel: &AtomicBool, progress: &dyn Fn(String)) -> Result<AutoQResult, String> {
    let ffmpeg = tools::require(settings, "ffmpeg")?.display().to_string();
    let mi = p.media.as_ref().ok_or("Carica prima un sorgente")?;
    if p.video.is_copy() || matches!(p.video.encoder.as_str(), "ffmpeg_prores" | "ffmpeg_ffv1") {
        return Err("Il CRF automatico serve solo per encoder con controllo qualità (CRF/CQ/ICQ/QVBR).".into());
    }
    let metric = if req.metric == "ssim" { "ssim" } else { "vmaf" };
    if metric == "vmaf" && !vmaf_available(settings) {
        return Err("Questo ffmpeg non include libvmaf: scegli SSIM come metrica.".into());
    }
    let n = req.samples.clamp(1, 10) as usize;
    let len = req.sample_len.clamp(2.0, 60.0);
    // Intervallo del film da cui prendere i campioni (rispetta taglio e segmenti)
    let (a, b) = {
        let segs = p.valid_segments();
        if !segs.is_empty() {
            (segs[0].start, segs[segs.len() - 1].end)
        } else {
            let end = if p.trim_end > 0.0 { p.trim_end } else { mi.duration };
            (p.trim_start, end)
        }
    };
    let span = (b - a).max(len + 1.0);
    let starts: Vec<f64> = (0..n)
        .map(|i| {
            let f = if n == 1 { 0.5 } else { 0.15 + 0.7 * i as f64 / (n - 1) as f64 };
            (a + span * f).min(b - len).max(a)
        })
        .collect();

    let tmp = autoq_tmp(p, settings);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut sub_settings = settings.clone();
    sub_settings.temp_dir = tmp.display().to_string();

    let mut base = p.clone();
    if !matches!(base.video.rate.as_str(), "crf" | "cqp" | "qvbr" | "icq") {
        base.video.rate = "crf".into();
    }
    base.video.target_size_mb = 0.0;
    base.segments.clear();
    base.container = "mkv".into();
    base.copy_chapters = false;
    base.copy_attachments = false;
    for t in base.audio.iter_mut() {
        t.enabled = false;
    }
    for s in base.subtitles.iter_mut() {
        s.enabled = false;
    }

    // Campioni estratti una volta sola in forma lossless: encoder e misura lavorano sugli
    // stessi identici fotogrammi (il seek dei vari encoder non è preciso al fotogramma).
    let vidx = mi.main_video().map(|v| v.index).unwrap_or(0);
    let ten = mi.main_video().map(|v| v.bit_depth > 8).unwrap_or(false);
    let mut sample_files: Vec<String> = Vec::new();
    for (i, st) in starts.iter().enumerate() {
        progress(format!("Estrazione campione {}/{} (lossless)…", i + 1, n));
        let f = tmp.join(format!("ref_{i}.mkv")).display().to_string();
        let mut args: Vec<String> = vec![
            "-hide_banner".into(), "-nostdin".into(), "-y".into(), "-loglevel".into(), "error".into(),
            "-ss".into(), format!("{:.3}", st), "-t".into(), format!("{:.3}", len), "-i".into(), p.source.clone(),
            "-map".into(), format!("0:{vidx}"), "-an".into(), "-sn".into(), "-dn".into(),
            "-c:v".into(), "libx264".into(), "-qp".into(), "0".into(), "-preset".into(), "ultrafast".into(),
            "-pix_fmt".into(), if ten { "yuv420p10le".into() } else { "yuv420p".into() },
        ];
        if let Some(v) = mi.main_video() {
            for (k, val) in [("-color_primaries", &v.color_primaries), ("-color_trc", &v.color_transfer), ("-colorspace", &v.color_space), ("-color_range", &v.color_range)] {
                if !val.is_empty() && val != "unknown" {
                    args.push(k.into());
                    args.push(val.clone());
                }
            }
        }
        args.push(f.clone());
        queue::run_cmd_blocking(&Cmd { program: ffmpeg.clone(), args, env: vec![] }, None, &settings.priority, cancel)
            .map_err(|e| format!("Estrazione campione: {e}"))?;
        sample_files.push(f);
    }
    let mut sample_media = mi.clone();
    if let Some(v) = sample_media.video.first_mut() {
        v.index = 0;
        v.frames = (len * v.fps).round() as u64;
    }
    sample_media.duration = len;
    sample_media.audio.clear();
    sample_media.subtitles.clear();
    sample_media.chapters.clear();
    base.audio.clear();
    base.subtitles.clear();
    base.filters.burn_subtitle = -1;
    base.trim_start = 0.0;
    base.trim_end = 0.0;
    // il campione intermedio non porta RPU Dolby Vision né metadati HDR10+: non servono per misurare
    base.video.hdr_passthrough = false;
    // NVDEC/QSV non decodificano H.264 10-bit: il campione intermedio va decodificato in software
    base.video.hw_decode = false;

    let mut tries: Vec<AutoQTry> = Vec::new();
    let mut eval = |q: i32| -> Result<AutoQTry, String> {
        if let Some(t) = tries.iter().find(|t| t.quality as i32 == q) {
            return Ok(t.clone());
        }
        let mut scores = Vec::new();
        let mut bytes = 0u64;
        for (i, st) in starts.iter().enumerate() {
            progress(format!("Qualità {q}: campione {}/{} — codifica…", i + 1, n));
            let mut sp = base.clone();
            sp.video.quality = q as f64;
            sp.source = sample_files[i].clone();
            let mut sm = sample_media.clone();
            sm.path = sp.source.clone();
            sp.media = Some(sm);
            sp.output = tmp.join(format!("q{q}_{i}.mkv")).display().to_string();
            let plan = cmdbuild::build_plan(&sp, &sub_settings)?;
            queue::run_plan_blocking(&plan, &settings.priority, cancel)?;
            bytes += std::fs::metadata(&sp.output).map(|m| m.len()).unwrap_or(0);
            progress(format!("Qualità {q}: campione {}/{} — misura {}…", i + 1, n, metric.to_uppercase()));
            let sc = measure(&ffmpeg, p, &sp, &sp.output, metric, *st, len, &settings.priority, cancel)?;
            let _ = std::fs::remove_dir_all(util::parent_dir(&sp.output).join(format!("{}_orip_temp", util::file_stem(&sp.output))));
            scores.push(sc);
            let _ = std::fs::remove_file(&sp.output);
            let _ = std::fs::remove_dir_all(&plan.temp_dir);
        }
        let score = scores.iter().sum::<f64>() / scores.len().max(1) as f64;
        let kbps = bytes as f64 * 8.0 / 1000.0 / (len * n as f64);
        let t = AutoQTry { quality: q as f64, score, kbps };
        progress(format!("Qualità {q} → {} {:.3} · {:.0} kbps", metric.to_uppercase(), score, kbps));
        tries.push(t.clone());
        Ok(t)
    };

    // Ricerca binaria: il valore più alto che rispetta l'obiettivo
    let (mut lo, mut hi) = range_for(p);
    let mut best: Option<AutoQTry> = None;
    let mut iter = 0;
    while lo <= hi && iter < 8 {
        iter += 1;
        let mid = (lo + hi) / 2;
        let t = eval(mid)?;
        if t.score >= req.target {
            best = Some(t);
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let mut tries_sorted = tries.clone();
    tries_sorted.sort_by(|a, b| a.quality.partial_cmp(&b.quality).unwrap_or(std::cmp::Ordering::Equal));
    let dur = p.effective_duration();
    let (chosen, met, note) = match best {
        Some(t) => (t, true, String::new()),
        None => {
            let t = tries_sorted.first().cloned().unwrap_or_default();
            (t, false, "Obiettivo non raggiunto nemmeno alla qualità più alta provata: uso quella.".to_string())
        }
    };
    let audio_kbps: f64 = p
        .audio
        .iter()
        .filter(|a| a.enabled)
        .map(|a| if a.codec == "copy" { mi.audio.iter().find(|x| x.index == a.stream_index).map(|x| x.bitrate as f64 / 1000.0).unwrap_or(640.0) } else { a.bitrate as f64 })
        .sum();
    Ok(AutoQResult {
        quality: chosen.quality,
        score: chosen.score,
        metric: metric.into(),
        met,
        est_size_mb: (chosen.kbps + audio_kbps) * dur / 8.0 / 1024.0,
        tries: tries_sorted,
        note,
    })
}
