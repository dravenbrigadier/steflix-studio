//! Stima di tempo e dimensione, imparata dai lavori già fatti.
//!
//! Ogni codifica completata lascia una riga in `statistiche.json` (cartella delle impostazioni): encoder, preset,
//! modalità e qualità, risoluzioni, filtri principali, velocità ottenuta (× tempo reale) e bitrate video finale.
//! Per un nuovo lavoro si cercano i lavori più simili:
//! - tempo = durata ÷ velocità dei lavori simili (contiene già audio e mux);
//! - dimensione = esatta se il bitrate è fisso; con CRF/CQ si stima dal bitrate dei lavori simili, corretto per
//!   risoluzione e differenza di qualità.
//! Senza storico si usa una stima di massima per tipo di encoder, dichiarata come tale.

use super::cmdbuild;
use super::project::Project;
use super::util;
use serde::{Deserialize, Serialize};

const MAX_RECORDS: usize = 400;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct JobStat {
    pub ts: u64,
    pub name: String,
    pub encoder: String,
    pub rate: String,
    pub quality: f64,
    pub preset: String,
    pub bit_depth: u32,
    pub out_w: u32,
    pub out_h: u32,
    pub src_w: u32,
    pub src_h: u32,
    pub src_hdr: bool,
    pub tonemap: bool,
    pub vapoursynth: bool,
    pub chunks: u32,
    /// durata codificata (s)
    pub duration: f64,
    /// tempo impiegato (s)
    pub elapsed: f64,
    /// velocità: durata ÷ tempo impiegato
    pub speed: f64,
    pub video_kbps: f64,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Estimate {
    /// secondi previsti (0 = sconosciuto)
    pub secs: f64,
    /// MB previsti (0 = sconosciuto)
    pub size_mb: f64,
    pub video_kbps: f64,
    /// storico | di massima | "" (tempo)
    pub time_basis: String,
    /// esatta | storico | di massima | "" (dimensione)
    pub size_basis: String,
    /// lavori simili usati
    pub samples: u32,
}

fn file() -> std::path::PathBuf {
    util::config_dir().join("statistiche.json")
}

pub fn load() -> Vec<JobStat> {
    std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<Vec<JobStat>>(&s).ok()).unwrap_or_default()
}

fn save(v: &Vec<JobStat>) {
    if let Ok(s) = serde_json::to_string_pretty(v) {
        let _ = std::fs::create_dir_all(util::config_dir());
        let _ = std::fs::write(file(), s);
    }
}

fn audio_kbps(p: &Project) -> f64 {
    let media = p.media.as_ref();
    p.audio
        .iter()
        .filter(|a| a.enabled)
        .map(|a| {
            if a.codec == "copy" {
                media.and_then(|m| m.audio.iter().find(|x| x.index == a.stream_index)).map(|x| x.bitrate as f64 / 1000.0).filter(|b| *b > 0.0).unwrap_or(640.0)
            } else {
                a.bitrate as f64
            }
        })
        .sum()
}

fn src_dims(p: &Project) -> (u32, u32, bool) {
    p.media
        .as_ref()
        .and_then(|m| m.video.first())
        .map(|v| (v.width, v.height, v.hdr.is_hdr))
        .unwrap_or((0, 0, false))
}

/// Registra un lavoro completato (non per Multiplexer e copia)
pub fn record(p: &Project, elapsed: f64, size: u64) {
    let Some(st) = make_record(p, elapsed, size) else { return };
    let mut v = load();
    v.push(st);
    if v.len() > MAX_RECORDS {
        let n = v.len() - MAX_RECORDS;
        v.drain(0..n);
    }
    save(&v);
}

/// Riga di statistica per un lavoro completato
pub fn make_record(p: &Project, elapsed: f64, size: u64) -> Option<JobStat> {
    if p.mux.is_some() || p.video.encoder == "copy" || elapsed < 5.0 {
        return None;
    }
    let dur = p.effective_duration();
    if dur < 10.0 {
        return None;
    }
    let (ow, oh) = cmdbuild::output_dims(p);
    let (sw, sh, hdr) = src_dims(p);
    let total_kbps = size as f64 * 8.0 / 1000.0 / dur;
    let video_kbps = (total_kbps - audio_kbps(p)).max(total_kbps * 0.3);
    let st = JobStat {
        ts: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        name: p.name.clone(),
        encoder: p.video.encoder.clone(),
        rate: p.video.rate.clone(),
        quality: p.video.quality,
        preset: p.video.preset.clone(),
        bit_depth: p.video.bit_depth,
        out_w: ow,
        out_h: oh,
        src_w: sw,
        src_h: sh,
        src_hdr: hdr,
        tonemap: p.filters.tonemap,
        vapoursynth: p.filters.vs_enabled,
        chunks: p.video.chunks,
        duration: dur,
        elapsed,
        speed: dur / elapsed,
        video_kbps,
        size,
    };
    Some(st)
}

fn near(a: u32, b: u32, tol: f64) -> bool {
    a > 0 && b > 0 && ((a as f64 / b as f64) - 1.0).abs() <= tol
}

/// Velocità tipica (× tempo reale) per un'uscita 1080p, usata quando non c'è storico
fn default_speed(p: &Project) -> f64 {
    let e = p.video.encoder.as_str();
    let base = match e {
        "nvencc" | "qsvencc" | "vceencc" => 6.0,
        x if x.contains("nvenc") || x.contains("qsv") || x.contains("amf") => 5.0,
        "x264" | "ffmpeg_x264" => 1.6,
        "x265" | "ffmpeg_x265" => 0.45,
        "svtav1" | "ffmpeg_svtav1" => 0.9,
        x if x.contains("prores") || x.contains("ffv1") => 2.5,
        x if x.contains("vp9") => 0.5,
        _ => 1.0,
    };
    // preset più lenti / più veloci (scala approssimata)
    let pr = p.video.preset.to_lowercase();
    let preset_k = if pr.contains("veryslow") || pr == "p7" || pr.contains("placebo") {
        0.55
    } else if pr.contains("slower") || pr == "p6" {
        0.7
    } else if pr.contains("slow") || pr == "p5" {
        0.85
    } else if pr.contains("fast") || pr == "p1" || pr == "p2" || pr == "p3" {
        1.5
    } else {
        1.0
    };
    // risoluzione d'uscita rispetto al 1080p
    let (w, h) = cmdbuild::output_dims(p);
    let px = (w.max(1) as f64 * h.max(1) as f64) / (1920.0 * 1080.0);
    let res_k = px.max(0.05).powf(-0.85);
    let chunk_k = if p.video.chunks > 1 && !matches!(e, "nvencc" | "qsvencc" | "vceencc") { 1.0 + 0.5 * (p.video.chunks.min(8) as f64 - 1.0).sqrt() } else { 1.0 };
    base * preset_k * res_k * chunk_k
}

/// Stima per un progetto (con lo storico salvato)
pub fn estimate(p: &Project, bitrate_kbps: u32) -> Estimate {
    estimate_with(p, bitrate_kbps, &load())
}

/// Stima per un progetto con uno storico dato
pub fn estimate_with(p: &Project, bitrate_kbps: u32, all: &[JobStat]) -> Estimate {
    let mut est = Estimate::default();
    let dur = p.effective_duration();
    if dur <= 0.0 || p.source.is_empty() || p.mux.is_some() {
        return est;
    }
    let a_kbps = audio_kbps(p);
    let v = &p.video;
    let fixed_rate = v.encoder != "copy" && (v.target_size_mb > 0.0 || matches!(v.rate.as_str(), "vbr" | "cbr" | "twopass" | "qvbr"));
    if v.encoder == "copy" {
        let src_kbps = p.media.as_ref().map(|m| m.video.first().map(|x| x.bitrate).filter(|b| *b > 0).unwrap_or(m.bitrate) as f64 / 1000.0).unwrap_or(0.0);
        if src_kbps > 0.0 {
            est.video_kbps = src_kbps;
            est.size_mb = (src_kbps + a_kbps) * dur / 8.0 / 1024.0;
            est.size_basis = "esatta".into();
        }
        est.secs = dur / 30.0;
        est.time_basis = "di massima".into();
        return est;
    }
    if fixed_rate && bitrate_kbps > 0 {
        est.video_kbps = bitrate_kbps as f64;
        est.size_mb = (bitrate_kbps as f64 + a_kbps) * dur / 8.0 / 1024.0 * 1.01;
        est.size_basis = "esatta".into();
    }

    // lavori simili
    let (ow, oh) = cmdbuild::output_dims(p);
    let (_sw, sh, _hdr) = src_dims(p);
    let mut cand: Vec<(i32, &JobStat)> = all
        .iter()
        .filter(|r| r.encoder == v.encoder && r.speed > 0.0)
        .map(|r| {
            let mut sc = 0;
            if r.preset == v.preset {
                sc += 3;
            }
            if near(r.out_h, oh, 0.12) {
                sc += 3;
            }
            if r.tonemap == p.filters.tonemap {
                sc += 2;
            }
            if near(r.src_h, sh, 0.12) {
                sc += 2;
            }
            if r.rate == v.rate {
                sc += 1;
            }
            if (r.chunks > 1) == (v.chunks > 1) {
                sc += 1;
            }
            if r.vapoursynth == p.filters.vs_enabled {
                sc += 1;
            }
            (sc, r)
        })
        .filter(|(sc, _)| *sc >= 6)
        .collect();
    cand.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.ts.cmp(&a.1.ts)));
    cand.truncate(6);

    if !cand.is_empty() {
        // tempo: mediana delle velocità, corretta per la risoluzione d'uscita
        let px_now = ow.max(1) as f64 * oh.max(1) as f64;
        let mut speeds: Vec<f64> = cand
            .iter()
            .map(|(_, r)| {
                let px_r = r.out_w.max(1) as f64 * r.out_h.max(1) as f64;
                r.speed * (px_r / px_now).powf(0.85)
            })
            .collect();
        speeds.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let speed = speeds[speeds.len() / 2];
        est.secs = dur / speed;
        est.time_basis = "storico".into();
        est.samples = cand.len() as u32;

        // dimensione con qualità costante: bitrate dei lavori simili con la stessa modalità
        if est.size_basis.is_empty() {
            let same: Vec<&JobStat> = cand.iter().map(|(_, r)| *r).filter(|r| r.rate == v.rate && (r.quality - v.quality).abs() <= 4.0 && r.video_kbps > 0.0).collect();
            if !same.is_empty() {
                let mut ks: Vec<f64> = same
                    .iter()
                    .map(|r| {
                        let px_r = r.out_w.max(1) as f64 * r.out_h.max(1) as f64;
                        // +6 di CRF ≈ metà bitrate
                        r.video_kbps * (px_now / px_r).powf(0.75) * 2f64.powf(-(v.quality - r.quality) / 6.0)
                    })
                    .collect();
                ks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let k = ks[ks.len() / 2];
                est.video_kbps = k;
                est.size_mb = (k + a_kbps) * dur / 8.0 / 1024.0;
                est.size_basis = "storico".into();
            }
        }
    } else {
        est.secs = dur / default_speed(p);
        est.time_basis = "di massima".into();
    }
    est
}
