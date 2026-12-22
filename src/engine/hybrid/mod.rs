//! Fusione versioni: ricostruzione ibrida di un film da due edizioni diverse.
//!
//! Dalla **guida** si tengono montaggio, audio e sottotitoli; dalla **versione HD** si prende il video dove le
//! scene coincidono. Le scene presenti solo nella guida restano della guida, ingrandite e adattate in colore e
//! inquadratura. Procedimento messo a punto ricostruendo "Latitudine Zero" (1969).
//!
//! Fasi: impronte (una passata ffmpeg per file) → allineamento → colore → rapporto; poi, a richiesta,
//! verifica degli indici in VapourSynth → codifica (vspipe | NVEncC o x265) → mux con audio/sottotitoli della guida.

pub mod align;
pub mod colour;
pub mod feat;
pub mod fp;
pub mod report;
pub mod script;

use super::media;
use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize, Clone, Debug)]
pub struct HybridProgress {
    pub percent: f64,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SourceInfo {
    pub path: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frames: usize,
    pub duration: f64,
    pub crop: fp::Crop,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SceneInfo {
    pub start: f64,
    pub duration: f64,
}

/// Risultato dell'analisi (salvato nella cartella di lavoro, riusato dalla codifica)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct HybridPlan {
    pub id: String,
    pub work_dir: String,
    pub guide: SourceInfo,
    pub hd: SourceInfo,
    pub ratio: f64,
    pub fps_out: f64,
    pub frames: usize,
    pub geom: feat::Geom,
    pub poly: Vec<[f64; 3]>,
    pub colour_before: f64,
    pub colour_after: f64,
    pub stats: align::Stats,
    pub edl: Vec<script::Piece>,
    pub guide_scenes: Vec<SceneInfo>,
    pub report: String,
    pub warnings: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct EncodeOptions {
    pub output: String,
    /// "nvencc" | "x265"
    pub encoder: String,
    /// NVEncC: qvbr; x265: crf
    pub quality: f64,
    /// Ritardo da applicare ad audio e sottotitoli della guida (ms, negativo = anticipare)
    pub audio_delay_ms: i64,
    pub denoise: bool,
    pub keep_temp: bool,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        EncodeOptions { output: String::new(), encoder: "nvencc".into(), quality: 20.0, audio_delay_ms: 0, denoise: true, keep_temp: false }
    }
}

pub static CANCEL: AtomicBool = AtomicBool::new(false);

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn work_dir_for(guide: &str, hd: &str) -> PathBuf {
    let size = |p: &str| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let id = format!("{:016x}", hash(&format!("{guide}|{}|{hd}|{}", size(guide), size(hd))));
    util::config_dir().join("hybrid").join(id)
}

fn source_info(s: &Settings, path: &str) -> Result<SourceInfo, String> {
    let mi = media::probe(s, path)?;
    let v = mi.main_video().ok_or_else(|| format!("{path}: nessuna traccia video"))?.clone();
    let c = media::autocrop(s, &mi).unwrap_or_default();
    let even = |x: u32| x & !1;
    let w = even(v.width.saturating_sub(c.left + c.right).max(16));
    let h = even(v.height.saturating_sub(c.top + c.bottom).max(16));
    let frames = if v.frames > 0 { v.frames as usize } else { (mi.duration * v.fps).round() as usize };
    Ok(SourceInfo {
        path: path.into(),
        name: Path::new(path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(),
        width: v.width,
        height: v.height,
        fps: v.fps,
        frames,
        duration: mi.duration,
        crop: fp::Crop { x: c.left, y: c.top, w, h },
    })
}

/// Impronte di un file, dalla cache se già calcolate
fn fingerprints(ffmpeg: &Path, si: &SourceInfo, cache: &Path, emit: &dyn Fn(f64)) -> Result<fp::Frames, String> {
    if let Some(f) = fp::load(cache) {
        let ok = si.frames == 0 || (f.count as f64 - si.frames as f64).abs() <= (si.frames as f64 * 0.02).max(50.0);
        if ok {
            emit(1.0);
            return Ok(f);
        }
    }
    let f = fp::extract(ffmpeg, &si.path, si.crop, si.frames, &CANCEL, emit)?;
    let _ = fp::save(cache, &f);
    Ok(f)
}

pub fn analyze(s: &Settings, guide: &str, hd: &str, emit: &(dyn Fn(HybridProgress) + Sync)) -> Result<HybridPlan, String> {
    CANCEL.store(false, Ordering::SeqCst);
    let say = |p: f64, m: &str| emit(HybridProgress { percent: (p * 100.0).clamp(0.0, 100.0), message: m.into() });
    let ffmpeg = tools::require(s, "ffmpeg")?;
    say(0.0, "Lettura dei due file");
    let gi = source_info(s, guide)?;
    let hi = source_info(s, hd)?;
    let wd = work_dir_for(guide, hd);
    std::fs::create_dir_all(&wd).map_err(|e| e.to_string())?;

    // impronte: le due decodifiche in parallelo
    say(0.01, "Impronte video (decodifica completa dei due film)");
    let pg = std::sync::Mutex::new((0.0f64, 0.0f64));
    let (rg, rh) = std::thread::scope(|sc| {
        let a = sc.spawn(|| fingerprints(&ffmpeg, &gi, &wd.join("guide.fp"), &|f| {
            let mut p = pg.lock().unwrap();
            p.0 = f;
            say(0.01 + 0.44 * (p.0 + p.1) / 2.0, "Impronte video (decodifica completa dei due film)");
        }));
        let b = sc.spawn(|| fingerprints(&ffmpeg, &hi, &wd.join("hd.fp"), &|f| {
            let mut p = pg.lock().unwrap();
            p.1 = f;
            say(0.01 + 0.44 * (p.0 + p.1) / 2.0, "Impronte video (decodifica completa dei due film)");
        }));
        (a.join().map_err(|_| "errore interno".to_string()), b.join().map_err(|_| "errore interno".to_string()))
    });
    let gf = rg??;
    let hf = rh??;
    let mut gi = gi;
    let mut hi = hi;
    gi.frames = gf.count;
    hi.frames = hf.count;

    let al = align::align(&gf, &hf, gi.fps, hi.fps, &align::Params::default(), &CANCEL, &|f, m| say(0.45 + 0.4 * f, m))?;
    let mut warnings = Vec::new();
    if al.stats.hd_percent < 30.0 {
        warnings.push("Le due versioni hanno poche scene in comune: controlla che siano lo stesso film.".to_string());
    }

    // colore: coppie sicure, lontane dai tagli, sparse in tutto il film
    say(0.86, "Colore delle scene della guida");
    let mut cand: Vec<(usize, usize)> = Vec::new();
    let n = al.j.len();
    for x in (12..n.saturating_sub(12)).step_by(7) {
        if al.j[x] >= 0 && al.score[x] >= 0.97 && !al.cuts[x - 6..x + 6].iter().any(|c| *c) && (x - 6..x + 6).all(|y| al.j[y] >= 0) {
            cand.push((al.guide_index(x, gf.count), al.j[x] as usize));
        }
    }
    let step = (cand.len() / 90).max(1);
    let cand: Vec<(usize, usize)> = cand.into_iter().step_by(step).take(90).collect();
    let (gm, hm) = (colour::matrix_for(gi.height), colour::matrix_for(hi.height));
    let pairs: Vec<(Vec<u8>, Vec<u8>)> = feat::par_map(cand.len(), |k| {
        let (i, j) = cand[k];
        match (colour::grab_rgb(&ffmpeg, &gi.path, i, gi.fps, gi.crop, gm), colour::grab_rgb(&ffmpeg, &hi.path, j, hi.fps, hi.crop, hm)) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    })
    .into_iter()
    .flatten()
    .collect();
    let (poly, c0, c1) = colour::fit(&pairs, &al.geom);

    // montaggio, scene della guida, rapporto
    say(0.92, "Rapporto");
    let edl = script::build_edl(&al.j, al.ratio, gf.count);
    let fps = al.fps_out;
    let mut bar = Vec::new();
    let mut scenes = Vec::new();
    let mut t = 0usize;
    while t < n {
        let hd_run = al.j[t] >= 0;
        let mut u = t + 1;
        while u < n && (al.j[u] >= 0) == hd_run {
            u += 1;
        }
        bar.push((t as f64 / fps, u as f64 / fps, hd_run));
        if !hd_run && (u - t) as f64 / fps >= 1.0 {
            scenes.push((t, u));
        }
        t = u;
    }
    let thumbs: Vec<Option<String>> = feat::par_map(scenes.len().min(200), |k| {
        let (a, b) = scenes[k];
        report::thumb(&ffmpeg, &gi.path, al.guide_index((a + b) / 2, gf.count), gi.fps)
    });
    let rep_scenes: Vec<report::Scene> = scenes
        .iter()
        .enumerate()
        .map(|(k, &(a, b))| report::Scene { start: a as f64 / fps, duration: (b - a) as f64 / fps, thumb: thumbs.get(k).cloned().flatten() })
        .collect();
    let html = report::html(&report::ReportData {
        guide_name: &gi.name,
        hd_name: &hi.name,
        duration: al.stats.duration,
        hd_percent: al.stats.hd_percent,
        hd_min: al.stats.hd_min,
        guide_min: al.stats.guide_min,
        hd_unused_min: al.stats.hd_unused_min,
        reused_min: al.stats.reused_min,
        ratio: al.ratio,
        fps_out: al.fps_out,
        scale_x: al.geom.ax,
        scale_y: al.geom.ay,
        colour_before: c0,
        colour_after: c1,
        transitions: al.stats.transitions,
        transitions_on_cut: al.stats.transitions_on_cut,
        median_score: al.stats.median_score,
        bar,
        scenes: rep_scenes,
    });
    let report_path = wd.join("rapporto.html");
    std::fs::write(&report_path, html).map_err(|e| e.to_string())?;

    let plan = HybridPlan {
        id: wd.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(),
        work_dir: wd.display().to_string(),
        guide: gi,
        hd: hi,
        ratio: al.ratio,
        fps_out: al.fps_out,
        frames: n,
        geom: al.geom,
        poly,
        colour_before: c0,
        colour_after: c1,
        stats: al.stats.clone(),
        edl,
        guide_scenes: scenes.iter().map(|&(a, b)| SceneInfo { start: a as f64 / fps, duration: (b - a) as f64 / fps }).collect(),
        report: report_path.display().to_string(),
        warnings,
    };
    let js = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
    std::fs::write(wd.join("plan.json"), js).map_err(|e| e.to_string())?;
    say(1.0, "Analisi completata");
    Ok(plan)
}

pub fn load_plan(work_dir: &str) -> Result<HybridPlan, String> {
    let s = std::fs::read_to_string(Path::new(work_dir).join("plan.json")).map_err(|_| "Analisi non trovata: ripetila.".to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

// ───────────────────────────── codifica ─────────────────────────────

fn spawn(program: &Path, args: &[String], path_prefix: &Path, stdin: std::process::Stdio, stdout: std::process::Stdio) -> Result<std::process::Child, String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args).stdin(stdin).stdout(stdout).stderr(std::process::Stdio::piped());
    let sep = if cfg!(windows) { ";" } else { ":" };
    let path = format!("{}{}{}", path_prefix.display(), sep, std::env::var("PATH").unwrap_or_default());
    cmd.env("PATH", path);
    util::prepare_command(&mut cmd, "below_normal");
    cmd.spawn().map_err(|e| format!("{} non avviabile: {e}", program.display()))
}

/// Campioni per la verifica degli indici: fotogrammi con dettaglio e movimento (così lo scarto si vede)
fn verify_samples(f: &fp::Frames, count: usize) -> Vec<usize> {
    let mut out = Vec::new();
    if f.count < 1000 {
        return out;
    }
    let band = (f.count - 400) / count;
    for k in 0..count {
        let lo = 200 + k * band;
        let mut best: Option<(f32, usize)> = None;
        for i in (lo..lo + band).step_by((band / 40).max(1)) {
            if i < 4 || i + 4 >= f.count || f.sd(i) < 18.0 {
                continue;
            }
            let d = |a: usize, b: usize| f.frame(a).iter().zip(f.frame(b)).map(|(x, y)| (*x as f32 - *y as f32).abs()).sum::<f32>() / fp::FS as f32;
            let (m1, m3) = (d(i, i + 1), d(i - 3, i + 3));
            // movimento visibile ma niente taglio
            if m1 > 1.0 && m3 < 25.0 {
                let sc = m1.min(6.0);
                if best.map(|b| sc > b.0).unwrap_or(true) {
                    best = Some((sc, i));
                }
            }
        }
        if let Some((_, i)) = best {
            out.push(i);
        }
    }
    out
}

pub fn encode(s: &Settings, plan: &HybridPlan, o: &EncodeOptions, emit: &(dyn Fn(HybridProgress) + Sync)) -> Result<String, String> {
    CANCEL.store(false, Ordering::SeqCst);
    let say = |p: f64, m: &str| emit(HybridProgress { percent: (p * 100.0).clamp(0.0, 100.0), message: m.into() });
    if o.output.trim().is_empty() {
        return Err("Indica il file da creare.".into());
    }
    let (vspipe, vsroot, plugins) = super::cmdbuild::vs_paths(s).ok_or("VapourSynth non trovato: serve tools\\VapourSynth (installato con Steflix Studio).")?;
    let mkvmerge = tools::require(s, "mkvmerge")?;
    let wd = PathBuf::from(&plan.work_dir);
    let cache = wd.join("lwi");
    let _ = std::fs::create_dir_all(&cache);

    let mut data = script::VsData {
        guide: plan.guide.path.clone(),
        hd: plan.hd.path.clone(),
        guide_cache: cache.join("guide.lwi").display().to_string(),
        hd_cache: cache.join("hd.lwi").display().to_string(),
        guide_crop: plan.guide.crop,
        hd_crop: plan.hd.crop,
        guide_matrix: if plan.guide.height <= 576 { "470bg".into() } else { "709".into() },
        out_w: plan.hd.crop.w,
        out_h: plan.hd.crop.h,
        fps: script::fps_rational(plan.fps_out),
        geom: plan.geom,
        poly: plan.poly.clone(),
        guide_offset: 0,
        hd_offset: 0,
        deblock: if plan.guide.height <= 576 { 18 } else { 0 },
        denoise: o.denoise,
        sharp: 0.35,
        grain: 1.2,
        frames: plan.frames,
        edl: plan.edl.clone(),
    };

    // 1. verifica della numerazione dei fotogrammi in VapourSynth (la prima volta crea anche gli indici)
    say(0.0, "Verifica dei fotogrammi in VapourSynth (la prima volta indicizza i file)");
    let gf = fp::load(&wd.join("guide.fp")).ok_or("Impronte della guida mancanti: ripeti l'analisi.")?;
    let hf = fp::load(&wd.join("hd.fp")).ok_or("Impronte HD mancanti: ripeti l'analisi.")?;
    let gs = verify_samples(&gf, 30);
    let hs = verify_samples(&hf, 30);
    let vpath = wd.join("verifica.vpy");
    std::fs::write(&vpath, script::verify_script(&plugins.display().to_string(), &data, &gs, &hs)).map_err(|e| e.to_string())?;
    let mut ch = spawn(&vspipe, &[vpath.display().to_string(), "-".into()], &vsroot, std::process::Stdio::null(), std::process::Stdio::piped())?;
    let mut raw = Vec::new();
    ch.stdout.take().ok_or("vspipe")?.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let mut err = String::new();
    if let Some(mut e) = ch.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let st = ch.wait().map_err(|e| e.to_string())?;
    if !st.success() {
        return Err(format!("VapourSynth: {}", err.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }
    data.guide_offset = script::verify_offsets(&raw, &|i| (i < gf.count).then(|| gf.frame(i).to_vec()), &gs, 0)?;
    data.hd_offset = script::verify_offsets(&raw, &|i| (i < hf.count).then(|| hf.frame(i).to_vec()), &hs, gs.len())?;
    drop(gf);
    drop(hf);
    if CANCEL.load(Ordering::SeqCst) {
        return Err("Annullato".into());
    }

    // 2. script e codifica
    let djson = wd.join("montaggio.json");
    std::fs::write(&djson, serde_json::to_string(&data).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mpath = wd.join("fusione.vpy");
    std::fs::write(&mpath, script::main_script(&plugins.display().to_string(), &djson.display().to_string())).map_err(|e| e.to_string())?;
    let out_dir = util::parent_dir(&o.output);
    let video = out_dir.join(format!("{}.fusione.hevc", util::file_stem(&o.output)));
    let use_nv = o.encoder != "x265" && tools::resolve(s, "nvencc").is_some();
    let (enc, eargs): (PathBuf, Vec<String>) = if use_nv {
        let q = if o.quality > 0.0 { o.quality } else { 20.0 };
        (
            tools::require(s, "nvencc")?,
            [
                "--y4m", "-i", "-", "--codec", "hevc", "--profile", "main10", "--output-depth", "10", "--preset", "quality",
                "--qvbr", &format!("{q}"), "--lookahead", "32", "--aq", "--aq-temporal", "--bframes", "3", "--ref", "4",
                "--colormatrix", "bt709", "--colorprim", "bt709", "--transfer", "bt709", "--colorrange", "limited", "-o",
            ]
            .iter()
            .map(|x| x.to_string())
            .chain([video.display().to_string()])
            .collect(),
        )
    } else {
        let q = if o.quality > 0.0 { o.quality } else { 18.0 };
        (
            tools::require(s, "x265")?,
            [
                "--y4m", "--input", "-", "--preset", "slow", "--crf", &format!("{q}"), "--profile", "main10", "--output-depth", "10",
                "--colormatrix", "bt709", "--colorprim", "bt709", "--transfer", "bt709", "--range", "limited", "--output",
            ]
            .iter()
            .map(|x| x.to_string())
            .chain([video.display().to_string()])
            .collect(),
        )
    };
    say(0.02, "Codifica del film");
    let mut vp = spawn(&vspipe, &["-p".into(), "-c".into(), "y4m".into(), mpath.display().to_string(), "-".into()], &vsroot, std::process::Stdio::null(), std::process::Stdio::piped())?;
    let vout = vp.stdout.take().ok_or("vspipe")?;
    let mut ep = spawn(&enc, &eargs, &vsroot, std::process::Stdio::from(vout), std::process::Stdio::null())?;
    // avanzamento dalle righe di vspipe "Frame: N/M"
    let total = plan.frames.max(1) as f64;
    let mut vserr = vp.stderr.take();
    let mut log = String::new();
    let mut buf = [0u8; 4096];
    let mut line = String::new();
    let mut eerr_h = ep.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = e.read_to_string(&mut s);
            s
        })
    });
    if let Some(e) = vserr.as_mut() {
        loop {
            if CANCEL.load(Ordering::SeqCst) {
                let _ = vp.kill();
                let _ = ep.kill();
                return Err("Annullato".into());
            }
            let k = e.read(&mut buf).unwrap_or(0);
            if k == 0 {
                break;
            }
            for &c in &buf[..k] {
                if c == b'\r' || c == b'\n' {
                    if let Some(p) = line.find("Frame:") {
                        let t: String = line[p + 6..].trim().chars().take_while(|c| c.is_ascii_digit()).collect();
                        if let Ok(f) = t.parse::<f64>() {
                            say(0.02 + 0.93 * (f / total), &format!("Codifica del film: fotogramma {} di {}", f as u64, total as u64));
                        }
                    } else if !line.trim().is_empty() {
                        log.push_str(&line);
                        log.push('\n');
                    }
                    line.clear();
                } else {
                    line.push(c as char);
                }
            }
        }
    }
    let vs_ok = vp.wait().map(|x| x.success()).unwrap_or(false);
    let enc_ok = ep.wait().map(|x| x.success()).unwrap_or(false);
    let elog = eerr_h.take().and_then(|h| h.join().ok()).unwrap_or_default();
    if !vs_ok || !enc_ok {
        let tail = |s: &str| s.lines().rev().take(5).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" | ");
        return Err(format!("Codifica non riuscita. VapourSynth: {} · Encoder: {}", tail(&log), tail(&elog)));
    }

    // 3. mux con audio, sottotitoli e capitoli della guida
    say(0.96, "Unione con audio e sottotitoli della guida");
    let (fnum, fden) = data.fps;
    let mut margs: Vec<String> = vec![
        "-o".into(), o.output.clone(),
        "--title".into(), util::file_stem(&o.output),
        "--default-duration".into(), format!("0:{fnum}/{fden}p"),
        "--track-name".into(), "0:Video (Fusione versioni)".into(),
        video.display().to_string(),
        "--no-video".into(),
    ];
    if o.audio_delay_ms != 0 {
        margs.push("--sync".into());
        margs.push(format!("-1:{}", o.audio_delay_ms));
    }
    margs.push(plan.guide.path.clone());
    let refs: Vec<&str> = margs.iter().map(|x| x.as_str()).collect();
    let (_, merr, mok) = util::run_capture(&mkvmerge, &refs)?;
    if !mok && !Path::new(&o.output).is_file() {
        return Err(format!("mkvmerge: {}", merr.trim()));
    }
    if !o.keep_temp {
        let _ = std::fs::remove_file(&video);
    }
    say(1.0, "Fusione completata");
    Ok(o.output.clone())
}
