//! Pagella di qualità a fine lavoro: confronta il file finale con l'originale (VMAF)
//! in alcuni punti del film e dà un voto con un consiglio.
//!
//! Le due sorgenti vengono lette dallo stesso istante; uno scarto di uno o due fotogrammi
//! (tempi d'inizio diversi tra i contenitori) farebbe crollare il punteggio, quindi prima
//! si prova un breve tratto con piccoli spostamenti e si tiene quello che combacia meglio.

use super::cmdbuild::{self, Cmd};
use super::project::Project;
use super::tools::{self, Settings};
use super::{autoq, queue};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct QualitySample {
    /// Istante nel file finale (secondi)
    pub at: f64,
    pub score: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct QualityReport {
    /// Media VMAF dei campioni (0–100)
    pub score: f64,
    /// Campione peggiore
    pub worst: f64,
    pub worst_at: f64,
    pub samples: Vec<QualitySample>,
    /// "ottima" | "molto buona" | "buona" | "discreta" | "scarsa"
    pub verdict: String,
    pub advice: String,
    /// Spostamento in fotogrammi usato per allineare le due sorgenti
    pub offset: i32,
    /// Secondi impiegati per la misura
    pub secs: f64,
}

/// Perché la pagella non si può fare per questo lavoro (None = si può fare).
pub fn skip_reason(p: &Project) -> Option<&'static str> {
    if p.mux.is_some() {
        return Some("multiplexer");
    }
    if p.video.is_copy() || matches!(p.video.encoder.as_str(), "ffmpeg_prores" | "ffmpeg_ffv1") {
        return Some("video copiato o senza perdita");
    }
    if !p.valid_segments().is_empty() {
        return Some("il film è stato tagliato in più tratti");
    }
    if p.filters.burn_subtitle >= 0 {
        return Some("sottotitoli impressi nel video");
    }
    if p.filters.fps > 0.0 {
        return Some("frequenza dei fotogrammi cambiata");
    }
    if p.video.options.get("vpp-ngx-truehdr").map(|v| v == "true").unwrap_or(false) {
        return Some("conversione SDR → HDR: il confronto con l'originale non ha senso");
    }
    if p.media.as_ref().and_then(|m| m.main_video()).is_none() {
        return Some("nessuna traccia video nell'originale");
    }
    if p.effective_duration() < 30.0 {
        return Some("filmato troppo corto");
    }
    None
}

pub fn verdict(score: f64) -> (&'static str, &'static str) {
    if score >= 97.0 {
        ("ottima", "Qualità praticamente identica all'originale. Se vuoi file più piccoli puoi abbassare un po' il bitrate (o alzare il CRF) senza vedere differenze.")
    } else if score >= 95.0 {
        ("ottima", "Differenze non visibili nella visione normale: impostazioni ben bilanciate.")
    } else if score >= 93.0 {
        ("molto buona", "Differenze minime, visibili solo confrontando i fotogrammi da vicino.")
    } else if score >= 90.0 {
        ("buona", "Buona per la visione normale; sulle scene difficili (buio, grana, movimento) si può notare qualcosa. Per un archivio alza un po' bitrate o qualità.")
    } else if score >= 85.0 {
        ("discreta", "Si notano differenze: aumenta il bitrate (o abbassa il CRF) di un buon margine.")
    } else {
        ("scarsa", "Perdita di qualità evidente: aumenta molto il bitrate o la qualità, oppure controlla i filtri usati.")
    }
}

struct Ctx<'a> {
    ffmpeg: String,
    p: &'a Project,
    vidx: u32,
    w: u32,
    h: u32,
    hdr: bool,
    tin: &'static str,
    priority: &'a str,
    fps: f64,
    /// istante del primo fotogramma video nell'originale e nel file finale
    src_start: f64,
    out_start: f64,
}

fn tonemap(tin: &str) -> String {
    format!("setparams=color_primaries=bt2020:color_trc={tin}:colorspace=bt2020nc:range=tv,zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv")
}

/// VMAF di un tratto: `at` è l'istante nel file finale; `offset` > 0 scarta fotogrammi
/// dal file finale, < 0 dall'originale.
fn window(c: &Ctx, at: f64, len: f64, offset: i32, cancel: &AtomicBool) -> Result<f64, String> {
    // Selezione esatta del fotogramma: lettura veloce qualche secondo prima, poi `trim` sui tempi
    // reali dei fotogrammi (-copyts). Il seek per tempo di ffmpeg, con contenitori che iniziano a
    // istanti diversi (es. audio a -0,023 s, video a 0,042 s), cade a volte sul fotogramma accanto.
    let fd = 1.0 / c.fps;
    let n = (at / fd).round();
    let trim_frames = (c.p.trim_start.max(0.0) / fd).round();
    // il fotogramma n del file finale corrisponde al fotogramma n + taglio iniziale dell'originale
    let out_t = c.out_start + (n - 0.5) * fd;
    let src_t = c.src_start + (n + trim_frames - 0.5) * fd;
    let dur = len + 0.4;
    // dopo il taglio i tempi vengono rinumerati in modo regolare: i due file arrotondano i tempi
    // al millisecondo in modo diverso e il confronto accoppierebbe a volte il fotogramma accanto
    let renum = format!("setpts=N/({:.6}*TB)", c.fps);
    let mut refc = vec![format!("trim=start={src_t:.4}:duration={dur:.3}"), renum.clone()];
    refc.extend(cmdbuild::sw_filter_chain(c.p, false));
    refc.push(format!("scale={}:{}:flags=bicubic", c.w, c.h));
    let mut dist = vec![format!("trim=start={out_t:.4}:duration={dur:.3}"), renum.clone(), format!("scale={}:{}:flags=bicubic", c.w, c.h)];
    if offset > 0 {
        dist.push(format!("trim=start_frame={offset},{renum}"));
    } else if offset < 0 {
        refc.push(format!("trim=start_frame={},{renum}", -offset));
    }
    if c.hdr {
        refc.push(tonemap(c.tin));
        dist.push(tonemap(c.tin));
    }
    refc.push("format=yuv420p10le".into());
    dist.push("format=yuv420p10le".into());
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    let fc = format!(
        "[0:{}]{}[ref];[1:v:0]{}[dist];[dist][ref]libvmaf=n_threads={threads}:shortest=1",
        c.vidx,
        refc.join(","),
        dist.join(",")
    );
    let pre = |t: f64| format!("{:.3}", (t - 3.0).max(0.0));
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(), "-copyts".into(),
        "-ss".into(), pre(src_t), "-t".into(), format!("{:.3}", dur + 4.0), "-i".into(), c.p.source.clone(),
        "-ss".into(), pre(out_t), "-t".into(), format!("{:.3}", dur + 4.0), "-i".into(), c.p.output.clone(),
        "-filter_complex".into(), fc, "-an".into(), "-sn".into(), "-f".into(), "null".into(), "-".into(),
    ];
    let log = queue::run_cmd_blocking(&Cmd { program: c.ffmpeg.clone(), args, env: vec![] }, None, c.priority, cancel)?;
    parse_vmaf(&log).ok_or_else(|| "Impossibile leggere il punteggio VMAF".to_string())
}

/// Istante del primo fotogramma video (tempo reale nel file; 0 se non si riesce a leggerlo).
fn video_start(settings: &Settings, file: &str) -> f64 {
    let Ok(fp) = tools::require(settings, "ffprobe") else { return 0.0 };
    super::util::run_capture(&fp, &["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=start_time", "-of", "csv=p=0", file])
        .ok()
        .and_then(|(o, _, _)| o.trim().lines().next().and_then(|l| l.trim().trim_end_matches(',').parse::<f64>().ok()))
        .unwrap_or(0.0)
}

pub fn parse_vmaf(log: &str) -> Option<f64> {
    let i = log.rfind("VMAF score")?;
    let rest = &log[i..];
    let j = rest.find(|c: char| c.is_ascii_digit())?;
    let num: String = rest[j..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    num.parse().ok()
}

/// Istanti (nel file finale) dei campioni, distribuiti tra il 10% e il 90% del film.
pub fn sample_times(duration: f64, n: usize, len: f64) -> Vec<f64> {
    let n = n.max(1);
    (0..n)
        .map(|i| {
            let f = if n == 1 { 0.5 } else { 0.10 + 0.80 * i as f64 / (n - 1) as f64 };
            (duration * f).min(duration - len - 1.0).max(0.0)
        })
        .collect()
}

pub fn run(p: &Project, settings: &Settings, cancel: &AtomicBool, progress: &dyn Fn(f64, String)) -> Result<QualityReport, String> {
    if let Some(r) = skip_reason(p) {
        return Err(format!("non disponibile ({r})"));
    }
    if !autoq::vmaf_available(settings) {
        return Err("questo ffmpeg non include VMAF".into());
    }
    let started = std::time::Instant::now();
    let mi = p.media.as_ref().ok_or("manca l'analisi dell'originale")?;
    let v = mi.main_video().ok_or("nessuna traccia video")?;
    let (w, h) = cmdbuild::output_dims(p);
    let c = Ctx {
        ffmpeg: tools::require(settings, "ffmpeg")?.display().to_string(),
        p,
        vidx: v.index,
        w,
        h,
        hdr: v.hdr.is_hdr && !p.filters.tonemap,
        tin: if v.hdr.format == "HLG" { "arib-std-b67" } else { "smpte2084" },
        priority: &settings.priority,
        fps: if v.fps > 1.0 { v.fps } else { 24.0 },
        src_start: video_start(settings, &p.source),
        out_start: video_start(settings, &p.output),
    };
    let dur = p.effective_duration();
    let n = 6usize;
    let len = 8.0;
    let times = sample_times(dur, n, len);
    let total = (5 + n) as f64;

    // 1) allineamento: tratto breve a metà film, spostamenti da -2 a +2 fotogrammi
    let probe_at = times[n / 2];
    let mut best = (0i32, f64::MIN);
    for (k, off) in [0, 1, -1, 2, -2].into_iter().enumerate() {
        progress(k as f64 / total * 100.0, format!("Pagella: allineamento ({}/5)…", k + 1));
        let s = window(&c, probe_at, 2.5, off, cancel)?;
        // a parità (entro 0,05) si preferisce lo spostamento più piccolo, provato prima
        if s > best.1 + 0.05 {
            best = (off, s);
        }
    }
    let offset = best.0;

    // 2) misura sui campioni
    let mut samples = Vec::new();
    for (i, at) in times.iter().enumerate() {
        progress((5 + i) as f64 / total * 100.0, format!("Pagella: campione {}/{} ({})…", i + 1, n, fmt_t(*at)));
        let s = window(&c, *at, len, offset, cancel)?;
        samples.push(QualitySample { at: *at, score: s });
    }
    progress(100.0, "Pagella completata".into());
    let score = samples.iter().map(|s| s.score).sum::<f64>() / samples.len().max(1) as f64;
    let worst = samples.iter().cloned().fold(QualitySample { at: 0.0, score: f64::MAX }, |a, b| if b.score < a.score { b } else { a });
    let (vd, adv) = verdict(score);
    Ok(QualityReport {
        score,
        worst: worst.score,
        worst_at: worst.at,
        samples,
        verdict: vd.into(),
        advice: adv.into(),
        offset,
        secs: started.elapsed().as_secs_f64(),
    })
}

pub fn fmt_t(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
