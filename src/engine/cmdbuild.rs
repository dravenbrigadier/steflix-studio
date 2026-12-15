//! Costruzione delle righe di comando per tutti gli encoder (ffmpeg, x264, x265, SVT-AV1,
//! NVEncC, QSVEncC, VCEEncC), dei filtri e del mux. Produce un "piano" di step eseguibili.

use super::project::{container_ext, Project};
use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
    /// Variabili d'ambiente (chiave con '+' finale = aggiungi in testa, es. PATH+)
    pub env: Vec<(String, String)>,
}

impl Cmd {
    pub fn display(&self) -> String {
        util::cmdline(&self.program, &self.args)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Step {
    pub label: String,
    pub cmd: Cmd,
    /// Se presente: stdout di `cmd` viene passato allo stdin di questo comando (pipe)
    pub pipe_into: Option<Cmd>,
    /// Durata (s) e numero di frame attesi, per il calcolo della percentuale
    pub duration: f64,
    pub frames: u64,
    /// Peso nel progresso totale del job (somma = 1)
    pub weight: f64,
    /// Insieme parallelo (0 = sequenziale). Step consecutivi con lo stesso valore girano in parallelo per gruppo.
    pub par: u32,
    /// Gruppo dentro l'insieme parallelo: gli step dello stesso gruppo restano in sequenza
    pub group: u32,
}

impl Step {
    pub fn display(&self) -> String {
        match &self.pipe_into {
            Some(p) => format!("{} | {}", self.cmd.display(), p.display()),
            None => self.cmd.display(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub temp_dir: String,
    pub warnings: Vec<String>,
    /// Cartelle extra da creare prima dell'esecuzione
    pub dirs: Vec<String>,
    /// File di supporto da scrivere prima dell'esecuzione (percorso, contenuto)
    pub files: Vec<(String, String)>,
    /// Quanti gruppi paralleli eseguire contemporaneamente
    pub parallel: u32,
}

fn sv(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn push(a: &mut Vec<String>, items: &[&str]) {
    a.extend(items.iter().map(|s| s.to_string()));
}

/// Divide gli argomenti personalizzati rispettando le virgolette.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => {
                q = !q;
                has = true;
            }
            c if c.is_whitespace() && !q => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Opzioni avanzate in stile riga di comando: --k v, --k (true), --no-k (false se `no_prefix`).
pub fn opt_cli(v: &super::project::VideoSettings, no_prefix: bool) -> Vec<String> {
    let mut a = Vec::new();
    for (k, val) in &v.options {
        let k = k.trim().trim_start_matches('-');
        let val = val.trim();
        if k.is_empty() || val.is_empty() {
            continue;
        }
        match val {
            "true" | "on" => a.push(format!("--{k}")),
            "false" => {
                if no_prefix {
                    a.push(format!("--no-{k}"));
                }
            }
            _ => {
                a.push(format!("--{k}"));
                a.push(val.to_string());
            }
        }
    }
    a
}

/// Opzioni avanzate come coppie k=v (per -x265-params, -x264-params, -svtav1-params).
pub fn opt_kv(v: &super::project::VideoSettings) -> Vec<String> {
    let mut a = Vec::new();
    for (k, val) in &v.options {
        let k = k.trim().trim_start_matches('-');
        let val = val.trim();
        if k.is_empty() || val.is_empty() {
            continue;
        }
        let vv = match val {
            "true" => "1".to_string(),
            "false" => "0".to_string(),
            x => x.replace('\\', "/").replace(':', "\\:"),
        };
        a.push(format!("{k}={vv}"));
    }
    a
}

/// Opzioni avanzate come opzioni private di ffmpeg: -k v
fn opt_ff(v: &super::project::VideoSettings) -> Vec<String> {
    let mut a = Vec::new();
    for (k, val) in &v.options {
        let k = k.trim().trim_start_matches('-');
        let val = val.trim();
        if k.is_empty() || val.is_empty() {
            continue;
        }
        a.push(format!("-{k}"));
        a.push(match val {
            "true" => "1".into(),
            "false" => "0".into(),
            x => x.to_string(),
        });
    }
    a
}

// ───────────────────────────── dimensioni & filtri ─────────────────────────────

fn even(x: f64) -> u32 {
    let v = x.round().max(2.0) as u32;
    v + (v & 1)
}

/// Dimensioni di output dopo crop + resize (+ rotazione).
pub fn output_dims(p: &Project) -> (u32, u32) {
    let Some(v) = p.media.as_ref().and_then(|m| m.main_video()) else {
        return (p.filters.width, p.filters.height);
    };
    let f = &p.filters;
    let (mut cw, mut ch) = (v.width, v.height);
    if f.crop.enabled {
        cw = cw.saturating_sub(f.crop.left + f.crop.right).max(16);
        ch = ch.saturating_sub(f.crop.top + f.crop.bottom).max(16);
    }
    let sar = util::parse_rational(&v.sar.replace(':', "/")).filter(|x| *x > 0.0).unwrap_or(1.0);
    let aspect = cw as f64 * sar / ch as f64;
    let (mut w, mut h) = (cw, ch);
    if f.resize {
        let (tw, th) = (f.width as f64, f.height as f64);
        if f.keep_aspect {
            if tw > 0.0 {
                w = even(tw);
                h = even(tw / aspect);
            } else if th > 0.0 {
                h = even(th);
                w = even(th * aspect);
            }
        } else {
            w = if tw > 0.0 { even(tw) } else { cw };
            h = if th > 0.0 { even(th) } else { ch };
        }
    }
    if f.rotate == 90 || f.rotate == 270 {
        (h, w)
    } else {
        (w, h)
    }
}

/// RTX Video HDR (NVEncC --vpp-ngx-truehdr): SDR → HDR10, solo HEVC/AV1 da sorgente SDR.
pub fn truehdr_on(p: &Project) -> bool {
    p.video.encoder == "nvencc" && p.video.options.get("vpp-ngx-truehdr").map(|v| v == "true").unwrap_or(false) && !source_is_hdr(p) && p.video.codec != "h264"
}

fn source_is_hdr(p: &Project) -> bool {
    p.media
        .as_ref()
        .and_then(|m| m.main_video())
        .map(|v| v.hdr.is_hdr)
        .unwrap_or(false)
}

fn sw_resize_algo(a: &str) -> &str {
    match a {
        "spline36" => "spline",
        "bicubic" => "bicubic",
        "bilinear" => "bilinear",
        _ => "lanczos",
    }
}

/// Catena di filtri ffmpeg (-vf) in software. `preview` = per l'anteprima.
pub fn sw_filter_chain(p: &Project, preview: bool) -> Vec<String> {
    let f = &p.filters;
    let mut c: Vec<String> = Vec::new();
    match f.deinterlace.as_str() {
        "yadif" => c.push("yadif=0".into()),
        "yadif_double" => c.push("yadif=1".into()),
        "bwdif" | "nnedi" | "afs" => c.push("bwdif=0".into()),
        "bwdif_double" => c.push("bwdif=1".into()),
        _ => {}
    }
    if f.crop.enabled && (f.crop.left + f.crop.right + f.crop.top + f.crop.bottom) > 0 {
        c.push(format!(
            "crop=iw-{}:ih-{}:{}:{}",
            f.crop.left + f.crop.right,
            f.crop.top + f.crop.bottom,
            f.crop.left,
            f.crop.top
        ));
    }
    if f.tonemap && source_is_hdr(p) {
        c.push(format!(
            "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap={}:desat=0,zscale=t=bt709:m=bt709:r=tv,format={}",
            match f.tonemap_algo.as_str() {
                "mobius" => "mobius",
                "reinhard" => "reinhard",
                _ => "hable",
            },
            // a 10 bit si evita il banding introdotto dal passaggio a 8 bit
            if p.video.bit_depth >= 10 { "yuv420p10le" } else { "yuv420p" }
        ));
    }
    let s = f.denoise_strength.clamp(0.5, 10.0);
    match f.denoise.as_str() {
        "hqdn3d" | "knn" => c.push(format!("hqdn3d={:.1}:{:.1}:{:.1}:{:.1}", s, s * 0.75, s * 1.5, s * 1.1)),
        "nlmeans" => c.push(format!("nlmeans=s={:.1}", s)),
        _ => {}
    }
    if f.resize {
        let (mut w, mut h) = output_dims(p);
        if f.rotate == 90 || f.rotate == 270 {
            std::mem::swap(&mut w, &mut h);
        }
        c.push(format!("scale={}:{}:flags={}", w, h, sw_resize_algo(&f.resize_algo)));
        c.push("setsar=1".into());
    }
    if f.deband {
        c.push("deband".into());
    }
    if f.sharpen {
        c.push(format!("unsharp=5:5:{:.2}:5:5:0", f.sharpen_amount.clamp(0.0, 3.0)));
    }
    match f.rotate {
        90 => c.push("transpose=1".into()),
        180 => c.push("transpose=1,transpose=1".into()),
        270 => c.push("transpose=2".into()),
        _ => {}
    }
    if f.flip_h {
        c.push("hflip".into());
    }
    if f.flip_v {
        c.push("vflip".into());
    }
    if f.fps > 0.0 && !preview {
        c.push(format!("fps={}", f.fps));
    }
    if f.burn_subtitle >= 0 && !p.source.is_empty() {
        let sub = format!("subtitles='{}':si={}", util::ff_filter_path(&p.source), f.burn_subtitle);
        // Con il seek in input i timestamp ripartono da 0: li riallineiamo per i sottotitoli
        if p.trim_start > 0.0 && !preview {
            c.push(format!("setpts=PTS+{:.3}/TB,{},setpts=PTS-STARTPTS", p.trim_start, sub));
        } else if !preview {
            c.push(sub);
        }
    }
    if !f.custom_vf.trim().is_empty() {
        c.push(f.custom_vf.trim().to_string());
    }
    c
}

/// Formato pixel di output per l'encoder scelto.
fn pix_fmt(p: &Project) -> &'static str {
    let v = &p.video;
    let ten = v.bit_depth >= 10;
    match v.encoder.as_str() {
        "ffmpeg_prores" => {
            if v.profile == "4" || v.profile == "5" {
                "yuv444p10le"
            } else {
                "yuv422p10le"
            }
        }
        "ffmpeg_nvenc" | "ffmpeg_amf" => {
            if ten && v.codec != "h264" {
                "p010le"
            } else {
                "yuv420p"
            }
        }
        "ffmpeg_qsv" => {
            if ten && v.codec != "h264" {
                "p010le"
            } else {
                "nv12"
            }
        }
        _ => {
            if ten {
                "yuv420p10le"
            } else {
                "yuv420p"
            }
        }
    }
}

fn color_tags(p: &Project) -> Vec<String> {
    let mut a = Vec::new();
    if p.filters.tonemap && source_is_hdr(p) {
        push(&mut a, &["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"]);
        return a;
    }
    if !p.video.hdr_passthrough {
        return a;
    }
    if let Some(v) = p.media.as_ref().and_then(|m| m.main_video()) {
        if !v.color_primaries.is_empty() && v.color_primaries != "unknown" {
            a.push("-color_primaries".into());
            a.push(v.color_primaries.clone());
        }
        if !v.color_transfer.is_empty() && v.color_transfer != "unknown" {
            a.push("-color_trc".into());
            a.push(v.color_transfer.clone());
        }
        if !v.color_space.is_empty() && v.color_space != "unknown" {
            a.push("-colorspace".into());
            a.push(v.color_space.clone());
        }
        if !v.color_range.is_empty() && v.color_range != "unknown" {
            a.push("-color_range".into());
            a.push(v.color_range.clone());
        }
    }
    a
}

pub fn hdr_keep(p: &Project) -> Option<super::media::HdrInfo> {
    if !p.video.hdr_passthrough || p.filters.tonemap {
        return None;
    }
    p.media
        .as_ref()
        .and_then(|m| m.main_video())
        .filter(|v| v.hdr.is_hdr)
        .map(|v| v.hdr.clone())
}

fn nv_preset(p: &str) -> String {
    let l = p.to_ascii_lowercase();
    if l.len() == 2 && l.starts_with('p') && l[1..].parse::<u8>().is_ok() {
        l
    } else {
        match l.as_str() {
            "veryslow" | "slower" | "quality" => "p7",
            "slow" => "p6",
            "medium" | "default" => "p5",
            "fast" => "p3",
            "faster" | "veryfast" | "performance" => "p2",
            _ => "p5",
        }
        .into()
    }
}

fn aq_level(s: f64) -> u32 {
    ((s * 8.0).round() as u32).clamp(1, 15)
}

/// Argomenti codec video per gli encoder interni di ffmpeg.
/// `pass` = Some((n, logfile)) per il 2 passaggi.
pub fn ff_video_codec(p: &Project, pass: Option<(u8, &str)>) -> Vec<String> {
    let v = &p.video;
    let q = format!("{}", v.quality);
    let br = p.effective_bitrate();
    let brk = format!("{}k", br);
    let maxk = format!("{}k", if v.max_bitrate > 0 { v.max_bitrate } else { br * 2 });
    let bufk = format!("{}k", if v.max_bitrate > 0 { v.max_bitrate * 2 } else { br * 2 });
    let mut a: Vec<String> = Vec::new();
    let two = v.rate == "twopass";
    match v.encoder.as_str() {
        "copy" => {
            push(&mut a, &["-c:v", "copy"]);
            return a;
        }
        "ffmpeg_x264" | "ffmpeg_x265" => {
            let x265 = v.encoder == "ffmpeg_x265";
            push(&mut a, &["-c:v", if x265 { "libx265" } else { "libx264" }]);
            if !v.preset.is_empty() {
                push(&mut a, &["-preset", &v.preset]);
            }
            if !v.tune.is_empty() {
                push(&mut a, &["-tune", &v.tune]);
            }
            if !v.profile.is_empty() {
                push(&mut a, &["-profile:v", &v.profile]);
            } else if x265 && v.bit_depth >= 10 {
                push(&mut a, &["-profile:v", "main10"]);
            } else if !x265 && v.bit_depth >= 10 {
                push(&mut a, &["-profile:v", "high10"]);
            }
            if !v.level.is_empty() {
                push(&mut a, &["-level:v", &v.level]);
            }
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["-qp", &q]),
                "vbr" | "twopass" => {
                    push(&mut a, &["-b:v", &brk]);
                    if v.max_bitrate > 0 {
                        push(&mut a, &["-maxrate", &maxk, "-bufsize", &bufk]);
                    }
                }
                "cbr" => push(&mut a, &["-b:v", &brk, "-minrate", &brk, "-maxrate", &brk, "-bufsize", &bufk]),
                _ => push(&mut a, &["-crf", &q]),
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            if v.bframes >= 0 {
                push(&mut a, &["-bf", &v.bframes.to_string()]);
            }
            if v.ref_frames >= 0 {
                push(&mut a, &["-refs", &v.ref_frames.to_string()]);
            }
            if x265 {
                let mut xp: Vec<String> = Vec::new();
                if v.lookahead > 0 {
                    xp.push(format!("rc-lookahead={}", v.lookahead));
                }
                if v.aq {
                    xp.push(format!("aq-strength={:.2}", v.aq_strength));
                } else {
                    xp.push("aq-mode=0".into());
                }
                if let Some(h) = hdr_keep(p) {
                    xp.push("hdr10=1".into());
                    xp.push("hdr10-opt=1".into());
                    xp.push("repeat-headers=1".into());
                    xp.push("colorprim=bt2020".into());
                    xp.push("colormatrix=bt2020nc".into());
                    xp.push(format!("transfer={}", if h.format == "HLG" { "arib-std-b67" } else { "smpte2084" }));
                    if !h.master_display.is_empty() {
                        xp.push(format!("master-display={}", h.master_display));
                    }
                    if h.max_cll > 0 {
                        xp.push(format!("max-cll={},{}", h.max_cll, h.max_fall));
                    }
                }
                xp.extend(opt_kv(v));
                if let Some((n, log)) = pass.filter(|_| two) {
                    xp.push(format!("pass={}", n));
                    xp.push(format!("stats={}", log.replace('\\', "/").replace(':', "\\:")));
                }
                if !xp.is_empty() {
                    push(&mut a, &["-x265-params", &xp.join(":")]);
                }
            } else {
                if v.lookahead > 0 {
                    push(&mut a, &["-rc-lookahead", &v.lookahead.to_string()]);
                }
                if v.aq {
                    push(&mut a, &["-aq-strength", &format!("{:.2}", v.aq_strength)]);
                } else {
                    push(&mut a, &["-aq-mode", "0"]);
                }
                if let Some((n, log)) = pass.filter(|_| two) {
                    push(&mut a, &["-pass", &n.to_string(), "-passlogfile", log]);
                }
                let kv = opt_kv(v);
                if !kv.is_empty() {
                    push(&mut a, &["-x264-params", &kv.join(":")]);
                }
            }
        }
        "ffmpeg_svtav1" => {
            push(&mut a, &["-c:v", "libsvtav1"]);
            let preset = v.preset.parse::<u32>().unwrap_or(6).min(13);
            push(&mut a, &["-preset", &preset.to_string()]);
            match v.rate.as_str() {
                "vbr" | "twopass" | "cbr" => push(&mut a, &["-b:v", &brk]),
                _ => push(&mut a, &["-crf", &q]),
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            let mut sp: Vec<String> = vec![];
            if !v.tune.is_empty() {
                sp.push(format!("tune={}", v.tune));
            }
            if v.lookahead > 0 {
                sp.push(format!("lookahead={}", v.lookahead.min(120)));
            }
            if let Some(h) = hdr_keep(p) {
                if !h.master_display.is_empty() {
                    sp.push(format!("mastering-display={}", svt_master_display(&h.master_display)));
                }
                if h.max_cll > 0 {
                    sp.push(format!("content-light={},{}", h.max_cll, h.max_fall));
                }
            }
            sp.extend(opt_kv(v));
            if !sp.is_empty() {
                push(&mut a, &["-svtav1-params", &sp.join(":")]);
            }
        }
        "ffmpeg_vp9" => {
            push(&mut a, &["-c:v", "libvpx-vp9", "-row-mt", "1", "-deadline", "good"]);
            let cpu = v.preset.parse::<u32>().unwrap_or(2).min(8);
            push(&mut a, &["-cpu-used", &cpu.to_string()]);
            match v.rate.as_str() {
                "vbr" | "twopass" | "cbr" => push(&mut a, &["-b:v", &brk]),
                _ => push(&mut a, &["-crf", &q, "-b:v", "0"]),
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            if let Some((n, log)) = pass.filter(|_| two) {
                push(&mut a, &["-pass", &n.to_string(), "-passlogfile", log]);
            }
        }
        "ffmpeg_prores" => {
            let prof = if v.profile.is_empty() { "3".to_string() } else { v.profile.clone() };
            push(&mut a, &["-c:v", "prores_ks", "-profile:v", &prof, "-vendor", "apl0"]);
        }
        "ffmpeg_ffv1" => {
            push(&mut a, &["-c:v", "ffv1", "-level", "3", "-g", "1", "-slices", "16", "-slicecrc", "1"]);
        }
        "ffmpeg_nvenc" => {
            let enc = format!("{}_nvenc", v.codec);
            push(&mut a, &["-c:v", &enc, "-preset", &nv_preset(&v.preset)]);
            if !v.tune.is_empty() {
                push(&mut a, &["-tune", &v.tune]);
            }
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["-rc", "constqp", "-qp", &q]),
                "vbr" => push(&mut a, &["-rc", "vbr", "-b:v", &brk, "-maxrate", &maxk, "-bufsize", &bufk]),
                "cbr" => push(&mut a, &["-rc", "cbr", "-b:v", &brk, "-bufsize", &bufk]),
                "twopass" => push(&mut a, &["-rc", "vbr", "-b:v", &brk, "-maxrate", &maxk, "-multipass", "fullres"]),
                _ => push(&mut a, &["-rc", "vbr", "-cq", &q, "-b:v", "0"]),
            }
            if !two && (v.multipass == "qres" || v.multipass == "fullres") {
                push(&mut a, &["-multipass", &v.multipass]);
            }
            if v.lookahead > 0 {
                push(&mut a, &["-rc-lookahead", &v.lookahead.to_string()]);
            }
            if v.aq {
                push(&mut a, &["-spatial-aq", "1", "-temporal-aq", "1", "-aq-strength", &aq_level(v.aq_strength).to_string()]);
            }
            if v.bframes >= 0 {
                push(&mut a, &["-bf", &v.bframes.to_string()]);
                if v.bframes > 0 && v.codec != "av1" {
                    push(&mut a, &["-b_ref_mode", "middle"]);
                }
            }
            if v.ref_frames >= 0 {
                push(&mut a, &["-refs", &v.ref_frames.to_string()]);
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            if v.gpu >= 0 {
                push(&mut a, &["-gpu", &v.gpu.to_string()]);
            }
            if !v.profile.is_empty() {
                push(&mut a, &["-profile:v", &v.profile]);
            } else if v.codec == "hevc" && v.bit_depth >= 10 {
                push(&mut a, &["-profile:v", "main10"]);
            }
        }
        "ffmpeg_qsv" => {
            let enc = format!("{}_qsv", v.codec);
            let preset = match v.preset.as_str() {
                "veryslow" | "slower" | "slow" | "medium" | "fast" | "faster" | "veryfast" => v.preset.clone(),
                _ => "slower".into(),
            };
            push(&mut a, &["-c:v", &enc, "-preset", &preset]);
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["-q:v", &q]),
                "vbr" | "twopass" => push(&mut a, &["-b:v", &brk, "-maxrate", &maxk]),
                "cbr" => push(&mut a, &["-b:v", &brk, "-maxrate", &brk, "-minrate", &brk]),
                _ => push(&mut a, &["-global_quality", &q]),
            }
            if v.lookahead > 0 {
                if v.codec == "h264" {
                    push(&mut a, &["-look_ahead", "1", "-look_ahead_depth", &v.lookahead.to_string()]);
                } else {
                    push(&mut a, &["-extbrc", "1", "-look_ahead_depth", &v.lookahead.to_string()]);
                }
            }
            if v.bframes >= 0 {
                push(&mut a, &["-bf", &v.bframes.to_string()]);
            }
            if v.ref_frames >= 0 {
                push(&mut a, &["-refs", &v.ref_frames.to_string()]);
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            if !v.profile.is_empty() {
                push(&mut a, &["-profile:v", &v.profile]);
            } else if v.codec == "hevc" && v.bit_depth >= 10 {
                push(&mut a, &["-profile:v", "main10"]);
            }
        }
        "ffmpeg_amf" => {
            let enc = format!("{}_amf", v.codec);
            let quality = match v.preset.as_str() {
                "speed" | "fast" | "faster" | "veryfast" => "speed",
                "balanced" | "medium" => "balanced",
                _ => "quality",
            };
            push(&mut a, &["-c:v", &enc, "-usage", "transcoding", "-quality", quality]);
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["-rc", "cqp", "-qp_i", &q, "-qp_p", &q]),
                "vbr" | "twopass" => push(&mut a, &["-rc", "vbr_peak", "-b:v", &brk, "-maxrate", &maxk]),
                "cbr" => push(&mut a, &["-rc", "cbr", "-b:v", &brk]),
                _ => push(&mut a, &["-rc", "qvbr", "-qvbr_quality_level", &q, "-b:v", &brk, "-maxrate", &maxk]),
            }
            if v.rate == "cqp" && v.codec == "h264" {
                push(&mut a, &["-qp_b", &q]);
            }
            if v.lookahead > 0 {
                push(&mut a, &["-preanalysis", "1"]);
            }
            if v.aq && v.codec != "av1" {
                push(&mut a, &["-vbaq", "1"]);
            }
            if v.bframes >= 0 && v.codec == "h264" {
                push(&mut a, &["-bf", &v.bframes.to_string()]);
            }
            if v.keyint > 0 {
                push(&mut a, &["-g", &v.keyint.to_string()]);
            }
            if !v.profile.is_empty() {
                push(&mut a, &["-profile:v", &v.profile]);
            } else if v.codec == "hevc" && v.bit_depth >= 10 {
                push(&mut a, &["-profile:v", "main10"]);
            }
        }
        other => {
            push(&mut a, &["-c:v", other]);
        }
    }
    if matches!(v.encoder.as_str(), "ffmpeg_nvenc" | "ffmpeg_qsv" | "ffmpeg_amf" | "ffmpeg_vp9" | "ffmpeg_prores" | "ffmpeg_ffv1") {
        a.extend(opt_ff(v));
    }
    push(&mut a, &["-pix_fmt", pix_fmt(p)]);
    a.extend(color_tags(p));
    a.extend(split_args(&v.custom_args));
    a
}

/// Converte G(13250,34500)... (unità x265) nel formato decimale di SVT-AV1.
fn svt_master_display(md: &str) -> String {
    let mut out = String::new();
    let mut num = String::new();
    let mut idx = 0;
    let mut in_l = false;
    for c in md.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        if !num.is_empty() {
            let n: f64 = num.parse().unwrap_or(0.0);
            let val = if in_l { n / 10000.0 } else { n / 50000.0 };
            out.push_str(&format!("{:.4}", val));
            num.clear();
            idx += 1;
        }
        if c == 'L' {
            in_l = true;
        }
        out.push(c);
    }
    let _ = idx;
    out
}

// ───────────────────────────── audio / sottotitoli / mux ─────────────────────────────

struct MuxParts {
    inputs: Vec<String>,
    outputs: Vec<String>,
    warnings: Vec<String>,
}

/// Opzioni di input del sorgente (hwaccel + taglio).
fn source_input_opts(p: &Project, hw: bool) -> Vec<String> {
    let mut a = Vec::new();
    if hw {
        push(&mut a, &["-hwaccel", "auto"]);
    }
    if p.trim_start > 0.0 {
        push(&mut a, &["-ss", &format!("{:.3}", p.trim_start)]);
    }
    let dur = p.effective_duration();
    if p.trim_end > 0.0 && dur > 0.0 {
        push(&mut a, &["-t", &format!("{:.3}", dur)]);
    }
    a
}

fn audio_codec_ok_in(container: &str, codec: &str) -> bool {
    match container {
        "webm" => matches!(codec, "libopus" | "libvorbis"),
        "mp4" => matches!(codec, "aac" | "ac3" | "eac3" | "libmp3lame" | "flac" | "libopus" | "alac"),
        "mov" => matches!(codec, "aac" | "ac3" | "eac3" | "libmp3lame" | "flac" | "alac" | "pcm_s16le" | "pcm_s24le"),
        _ => true,
    }
}

/// Audio + sottotitoli + capitoli + metadati.
/// `src` = indice input del sorgente (None = non mappare tracce interne).
/// `next_input` = prossimo indice input libero per i file esterni.
/// `int_src`: se presente, audio e sottotitoli interni vengono presi da quell'input
/// (file di tracce estratte) nell'ordine in cui sono abilitati.
fn build_tracks(p: &Project, src: Option<usize>, mut next_input: usize, encode_internal: bool, int_src: Option<usize>) -> MuxParts {
    let mut m = MuxParts { inputs: vec![], outputs: vec![], warnings: vec![] };
    let c = p.container.as_str();
    let mut n = 0usize;
    let mut aud_j = 0usize;
    for t in p.audio.iter().filter(|t| t.enabled) {
        let external = !t.external_path.is_empty();
        let this_aj = aud_j;
        if !external {
            aud_j += 1;
        }
        if !external && (src.is_none() || !encode_internal) {
            // traccia interna già presente nel file base: è già mappata con -map 0
            if src.is_none() && !encode_internal {
                n += 1;
            }
            continue;
        }
        let map = if external {
            m.inputs.push("-i".into());
            m.inputs.push(t.external_path.clone());
            let s = format!("{}:a:0", next_input);
            next_input += 1;
            s
        } else if let Some(x) = int_src {
            format!("{}:a:{}", x, this_aj)
        } else {
            format!("{}:{}", src.unwrap_or(0), t.stream_index)
        };
        m.outputs.push("-map".into());
        m.outputs.push(map);
        let mut codec = t.codec.clone();
        if codec == "copy" && !external && c == "mp4" && matches!(t.src_codec.as_str(), "truehd" | "dts" | "mlp" | "pcm_s16le" | "pcm_s24le") {
            m.warnings.push(format!("Audio #{}: {} non copiabile in MP4 → convertito in E-AC3", n + 1, t.src_codec));
            codec = "eac3".into();
        }
        if codec != "copy" && !audio_codec_ok_in(c, &codec) {
            m.warnings.push(format!("Audio #{}: {} non adatto a {} → Opus/AAC", n + 1, codec, c));
            codec = if c == "webm" { "libopus".into() } else { "aac".into() };
        }
        let k = n.to_string();
        if codec == "copy" {
            push(&mut m.outputs, &[&format!("-c:a:{k}"), "copy"]);
            if t.delay_ms != 0 || t.normalize {
                m.warnings.push(format!("Audio #{}: ritardo/normalizzazione richiedono la ricodifica (ignorati con 'copy').", n + 1));
            }
        } else {
            push(&mut m.outputs, &[&format!("-c:a:{k}"), &codec]);
            if !matches!(codec.as_str(), "flac" | "pcm_s16le" | "pcm_s24le" | "alac") && t.bitrate > 0 {
                push(&mut m.outputs, &[&format!("-b:a:{k}"), &format!("{}k", t.bitrate)]);
            }
            // canali: mai aumentarli (niente finto 5.1 da uno stereo); AC3/E-AC3 di ffmpeg arrivano al massimo a 5.1
            let src_ch = if external { 0 } else { p.media.as_ref().and_then(|mi| mi.audio.iter().find(|x| x.index == t.stream_index)).map(|x| x.channels).unwrap_or(0) };
            let mut ch = t.channels;
            if ch > 0 && src_ch > 0 && ch > src_ch {
                ch = 0;
            }
            if matches!(codec.as_str(), "ac3" | "eac3") && (if ch > 0 { ch } else { src_ch }) > 6 {
                ch = 6;
            }
            if ch > 0 {
                push(&mut m.outputs, &[&format!("-ac:a:{k}"), &ch.to_string()]);
            }
            if t.sample_rate > 0 {
                push(&mut m.outputs, &[&format!("-ar:a:{k}"), &t.sample_rate.to_string()]);
            }
            let mut af: Vec<String> = Vec::new();
            if t.delay_ms > 0 {
                af.push(format!("adelay=delays={}:all=1", t.delay_ms));
            } else if t.delay_ms < 0 {
                af.push(format!("atrim=start={:.3},asetpts=PTS-STARTPTS", -t.delay_ms as f64 / 1000.0));
            }
            if t.normalize {
                af.push("loudnorm=I=-23:TP=-2:LRA=11".into());
            }
            if codec == "libopus" {
                af.push("aformat=channel_layouts=7.1|5.1|stereo|mono".into());
            }
            if !af.is_empty() {
                push(&mut m.outputs, &[&format!("-filter:a:{k}"), &af.join(",")]);
            }
        }
        if !t.language.is_empty() {
            push(&mut m.outputs, &[&format!("-metadata:s:a:{k}"), &format!("language={}", t.language)]);
        }
        push(&mut m.outputs, &[&format!("-metadata:s:a:{k}"), &format!("title={}", t.title)]);
        push(&mut m.outputs, &[&format!("-disposition:a:{k}"), if t.default { "default" } else { "0" }]);
        n += 1;
    }

    let mut sn = 0usize;
    let mut sub_j = 0usize;
    for s in p.subtitles.iter().filter(|s| s.enabled) {
        let this_j = sub_j;
        if s.external_path.is_empty() {
            sub_j += 1;
        }
        let external = !s.external_path.is_empty();
        if !external && (src.is_none() || !encode_internal) {
            // già presente nel file base (mappato con -map 0)
            if src.is_none() && !encode_internal && (s.text || !matches!(c, "mp4" | "mov" | "webm")) {
                sn += 1;
            }
            continue;
        }
        let ext_lower = s.external_path.to_ascii_lowercase();
        let is_text = if external { !(ext_lower.ends_with(".sup") || ext_lower.ends_with(".sub") || ext_lower.ends_with(".idx")) } else { s.text };
        let scodec: &str = match c {
            "mp4" | "mov" => {
                if !is_text {
                    m.warnings.push(format!("Sottotitoli {}: grafici, non supportati in {} → saltati", s.info, c));
                    continue;
                }
                "mov_text"
            }
            "webm" => {
                if !is_text {
                    m.warnings.push(format!("Sottotitoli {}: grafici, non supportati in WebM → saltati", s.info));
                    continue;
                }
                "webvtt"
            }
            "ts" => {
                if is_text || s.codec != "dvb_subtitle" {
                    m.warnings.push(format!("Sottotitoli {}: non supportati in TS → saltati", s.info));
                    continue;
                }
                "copy"
            }
            _ => {
                if external && (ext_lower.ends_with(".srt") || ext_lower.ends_with(".ass") || ext_lower.ends_with(".ssa") || ext_lower.ends_with(".vtt")) {
                    if ext_lower.ends_with(".srt") { "srt" } else if ext_lower.ends_with(".vtt") { "webvtt" } else { "ass" }
                } else {
                    "copy"
                }
            }
        };
        let map = if external {
            m.inputs.push("-i".into());
            m.inputs.push(s.external_path.clone());
            let r = format!("{}:s:0", next_input);
            next_input += 1;
            r
        } else if let Some(si) = int_src {
            format!("{}:s:{}", si, this_j)
        } else {
            format!("{}:{}", src.unwrap_or(0), s.stream_index)
        };
        let k = sn.to_string();
        m.outputs.push("-map".into());
        m.outputs.push(map);
        push(&mut m.outputs, &[&format!("-c:s:{k}"), scodec]);
        if !s.language.is_empty() {
            push(&mut m.outputs, &[&format!("-metadata:s:s:{k}"), &format!("language={}", s.language)]);
        }
        push(&mut m.outputs, &[&format!("-metadata:s:s:{k}"), &format!("title={}", s.title)]);
        let d = match (s.default, s.forced) {
            (true, true) => "default+forced",
            (true, false) => "default",
            (false, true) => "forced",
            _ => "0",
        };
        push(&mut m.outputs, &[&format!("-disposition:s:{k}"), d]);
        sn += 1;
    }

    if let Some(si) = src {
        if encode_internal {
            push(&mut m.outputs, &["-map_metadata", &si.to_string()]);
            if p.copy_chapters {
                push(&mut m.outputs, &["-map_chapters", &si.to_string()]);
            } else {
                push(&mut m.outputs, &["-map_chapters", "-1"]);
            }
            if p.copy_attachments && c == "mkv" {
                push(&mut m.outputs, &["-map", &format!("{}:t?", si), "-c:t", "copy"]);
            }
        }
    }
    if !p.title.is_empty() {
        push(&mut m.outputs, &["-metadata", &format!("title={}", p.title)]);
    }
    match c {
        "mp4" | "mov" => {
            push(&mut m.outputs, &["-movflags", "+faststart"]);
            if p.video.out_codec() == "hevc" {
                push(&mut m.outputs, &["-tag:v", "hvc1"]);
            }
        }
        _ => {}
    }
    push(&mut m.outputs, &["-max_muxing_queue_size", "9999"]);
    m
}

/// Con il seek in input le tracce copiate (audio/sottotitoli) partono dal keyframe precedente
/// o includono sottotitoli già iniziati: "-ss 0" in uscita scarta i pacchetti prima del taglio.
fn drop_before_start(p: &Project) -> Vec<String> {
    if p.trim_start > 0.0 {
        sv(&["-ss", "0"])
    } else {
        vec![]
    }
}

/// Quando il video arriva da un file a parte (encoder esterni), audio e sottotitoli interni del
/// tratto vengono estratti prima, con "-ss 0", così iniziano esattamente al punto di taglio.
fn tracks_extract_step(p: &Project, ffmpeg: &str, tmp: &std::path::Path) -> Option<(Step, String)> {
    if p.trim_start <= 0.0 {
        return None;
    }
    let auds: Vec<u32> = p.audio.iter().filter(|t| t.enabled && t.external_path.is_empty()).map(|t| t.stream_index).collect();
    let subs: Vec<u32> = p.subtitles.iter().filter(|s| s.enabled && s.external_path.is_empty()).map(|s| s.stream_index).collect();
    if auds.is_empty() && subs.is_empty() {
        return None;
    }
    let out = tmp.join("tracks.mkv").display().to_string();
    let mut a = ff_base();
    a.extend(source_input_opts(p, false));
    push(&mut a, &["-i", &p.source]);
    for i in auds.iter().chain(subs.iter()) {
        push(&mut a, &["-map", &format!("0:{}", i)]);
    }
    push(&mut a, &["-c", "copy", "-ss", "0", &out]);
    Some((
        Step { label: "Estrazione tracce del tratto".into(), cmd: Cmd { program: ffmpeg.into(), args: a, env: vec![] }, pipe_into: None, duration: p.effective_duration(), frames: 0, weight: 0.01, par: 0, group: 0 },
        out,
    ))
}

fn ff_base() -> Vec<String> {
    sv(&["-hide_banner", "-nostdin", "-y", "-loglevel", "warning", "-stats"])
}

// ───────────────────────────── encoder da riga di comando ─────────────────────────────

/// ffmpeg che decodifica il sorgente, applica i filtri e invia Y4M sullo stdout.
fn ff_decode_y4m(p: &Project, ffmpeg: &str) -> Cmd {
    let mut a = ff_base();
    a.extend(source_input_opts(p, p.video.hw_decode));
    push(&mut a, &["-i", &p.source]);
    let vidx = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.index).unwrap_or(0);
    push(&mut a, &["-map", &format!("0:{}", vidx)]);
    let chain = sw_filter_chain(p, false);
    if !chain.is_empty() {
        push(&mut a, &["-vf", &chain.join(",")]);
    }
    let pf = if p.video.bit_depth >= 10 { "yuv420p10le" } else { "yuv420p" };
    if p.frames_limit > 0 {
        push(&mut a, &["-frames:v", &p.frames_limit.to_string()]);
    }
    push(&mut a, &["-pix_fmt", pf, "-strict", "-1", "-f", "yuv4mpegpipe", "-"]);
    Cmd { program: ffmpeg.into(), args: a, env: vec![] }
}

fn x26x_cmd(p: &Project, tool: &str, out: &str, pass: Option<(u8, &str)>, extra: &[String]) -> Cmd {
    let v = &p.video;
    let x265 = v.encoder == "x265";
    let q = format!("{}", v.quality);
    let br = p.effective_bitrate().to_string();
    let mut a: Vec<String> = if x265 { sv(&["--y4m", "--input", "-"]) } else { sv(&["--demuxer", "y4m"]) };
    if !v.preset.is_empty() {
        push(&mut a, &["--preset", &v.preset]);
    }
    if !v.tune.is_empty() {
        push(&mut a, &["--tune", &v.tune]);
    }
    if !v.profile.is_empty() {
        push(&mut a, &["--profile", &v.profile]);
    } else if x265 && v.bit_depth >= 10 {
        push(&mut a, &["--profile", "main10"]);
    }
    if !v.level.is_empty() {
        push(&mut a, &[if x265 { "--level-idc" } else { "--level" }, &v.level]);
    }
    match v.rate.as_str() {
        "cqp" => push(&mut a, &["--qp", &q]),
        "vbr" | "twopass" => {
            push(&mut a, &["--bitrate", &br]);
            if v.max_bitrate > 0 {
                push(&mut a, &["--vbv-maxrate", &v.max_bitrate.to_string(), "--vbv-bufsize", &(v.max_bitrate * 2).to_string()]);
            }
        }
        "cbr" => {
            push(&mut a, &["--bitrate", &br, "--vbv-maxrate", &br, "--vbv-bufsize", &br]);
            if !x265 {
                push(&mut a, &["--nal-hrd", "cbr"]);
            }
        }
        _ => push(&mut a, &["--crf", &q]),
    }
    if let Some((n, stats)) = pass.filter(|_| v.rate == "twopass") {
        push(&mut a, &["--pass", &n.to_string(), "--stats", stats]);
    }
    if v.bit_depth >= 10 {
        push(&mut a, &["--output-depth", "10"]);
    }
    if v.keyint > 0 {
        push(&mut a, &["--keyint", &v.keyint.to_string()]);
    }
    if v.bframes >= 0 {
        push(&mut a, &["--bframes", &v.bframes.to_string()]);
    }
    if v.ref_frames >= 0 {
        push(&mut a, &["--ref", &v.ref_frames.to_string()]);
    }
    if v.lookahead > 0 {
        push(&mut a, &["--rc-lookahead", &v.lookahead.to_string()]);
    }
    if v.aq {
        push(&mut a, &["--aq-strength", &format!("{:.2}", v.aq_strength)]);
    } else {
        push(&mut a, &["--aq-mode", "0"]);
    }
    if x265 {
        if let Some(h) = hdr_keep(p) {
            push(&mut a, &["--colorprim", "bt2020", "--colormatrix", "bt2020nc", "--range", "limited", "--hdr10", "--hdr10-opt", "--repeat-headers"]);
            push(&mut a, &["--transfer", if h.format == "HLG" { "arib-std-b67" } else { "smpte2084" }]);
            if !h.master_display.is_empty() {
                push(&mut a, &["--master-display", &h.master_display]);
            }
            if h.max_cll > 0 {
                push(&mut a, &["--max-cll", &format!("{},{}", h.max_cll, h.max_fall)]);
            }
        }
    }
    a.extend(extra.iter().cloned());
    a.extend(opt_cli(v, true));
    a.extend(split_args(&v.custom_args));
    push(&mut a, &["--output", out]);
    if !x265 {
        a.push("-".into());
    }
    Cmd { program: tool.into(), args: a, env: vec![] }
}

fn svt_cmd(p: &Project, tool: &str, out: &str) -> Cmd {
    let v = &p.video;
    let mut a = sv(&["-i", "stdin"]);
    let preset = v.preset.parse::<u32>().unwrap_or(6).min(13);
    push(&mut a, &["--preset", &preset.to_string()]);
    let br = p.effective_bitrate().to_string();
    match v.rate.as_str() {
        "cqp" => push(&mut a, &["--rc", "0", "--qp", &format!("{}", v.quality), "--aq-mode", "0"]),
        "vbr" | "twopass" => push(&mut a, &["--rc", "1", "--tbr", &br]),
        "cbr" => push(&mut a, &["--rc", "2", "--tbr", &br]),
        _ => push(&mut a, &["--crf", &format!("{}", v.quality)]),
    }
    if v.keyint > 0 {
        push(&mut a, &["--keyint", &v.keyint.to_string()]);
    }
    if !v.tune.is_empty() {
        push(&mut a, &["--tune", &v.tune]);
    }
    if v.lookahead > 0 {
        push(&mut a, &["--lookahead", &v.lookahead.min(120).to_string()]);
    }
    if let Some(h) = hdr_keep(p) {
        push(&mut a, &["--color-primaries", "9", "--matrix-coefficients", "9"]);
        push(&mut a, &["--transfer-characteristics", if h.format == "HLG" { "18" } else { "16" }]);
        if !h.master_display.is_empty() {
            push(&mut a, &["--mastering-display", &svt_master_display(&h.master_display)]);
        }
        if h.max_cll > 0 {
            push(&mut a, &["--content-light", &format!("{},{}", h.max_cll, h.max_fall)]);
        }
    }
    a.extend(opt_cli(v, false));
    a.extend(split_args(&v.custom_args));
    push(&mut a, &["-b", out]);
    Cmd { program: tool.into(), args: a, env: vec![] }
}

// ───────────────────────────── rigaya: NVEncC / QSVEncC / VCEEncC ─────────────────────────────

fn rg_resize_algo(enc: &str, a: &str) -> String {
    match a {
        "ngx-vsr" | "nvvfx-superres" if enc == "nvencc" => a.into(),
        "spline36" => "spline36".into(),
        "bicubic" => "bicubic".into(),
        "bilinear" => "bilinear".into(),
        _ => "lanczos3".into(),
    }
}

/// Argomenti di codifica comuni ai tool rigaya (senza input/output).
fn rigaya_encode_args(p: &Project, piped: bool) -> Vec<String> {
    let v = &p.video;
    let enc = v.encoder.as_str();
    let q = format!("{}", v.quality);
    let br = p.effective_bitrate().to_string();
    let mut a: Vec<String> = Vec::new();
    push(&mut a, &["--codec", &v.codec]);
    match enc {
        "nvencc" => {
            push(&mut a, &["--preset", &nv_preset(&v.preset).to_uppercase()]);
            if !v.tune.is_empty() {
                push(&mut a, &["--tune", &v.tune]);
            }
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["--cqp", &q]),
                "vbr" => push(&mut a, &["--vbr", &br]),
                "cbr" => push(&mut a, &["--cbr", &br]),
                "twopass" => push(&mut a, &["--vbr", &br, "--multipass", "2pass-full"]),
                _ => push(&mut a, &["--qvbr", &q]),
            }
            if v.rate != "twopass" {
                match v.multipass.as_str() {
                    "qres" => push(&mut a, &["--multipass", "2pass-quarter"]),
                    "fullres" => push(&mut a, &["--multipass", "2pass-full"]),
                    _ => {}
                }
            }
            if v.lookahead > 0 {
                push(&mut a, &["--lookahead", &v.lookahead.min(32).to_string()]);
            }
            if v.aq {
                push(&mut a, &["--aq", "--aq-temporal", "--aq-strength", &aq_level(v.aq_strength).to_string()]);
            }
        }
        "qsvencc" => {
            let qual = match v.preset.as_str() {
                "best" | "higher" | "high" | "balanced" | "fast" | "faster" | "fastest" => v.preset.clone(),
                "veryslow" | "slower" => "best".into(),
                "slow" => "higher".into(),
                "medium" => "balanced".into(),
                "veryfast" | "ultrafast" => "fastest".into(),
                _ => "best".into(),
            };
            push(&mut a, &["--quality", &qual]);
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["--cqp", &q]),
                "vbr" | "twopass" => {
                    if v.lookahead > 0 {
                        push(&mut a, &["--la", &br]);
                    } else {
                        push(&mut a, &["--vbr", &br]);
                    }
                }
                "cbr" => push(&mut a, &["--cbr", &br]),
                "qvbr" => push(&mut a, &["--qvbr", &br, "--qvbr-quality", &q]),
                _ => {
                    if v.lookahead > 0 && v.codec == "h264" {
                        push(&mut a, &["--la-icq", &q]);
                    } else {
                        push(&mut a, &["--icq", &q]);
                    }
                }
            }
            if v.lookahead > 0 {
                push(&mut a, &["--la-depth", &v.lookahead.min(100).to_string()]);
            }
        }
        _ => {
            // vceencc
            let preset = match v.preset.as_str() {
                "slower" | "veryslow" => "slower",
                "slow" | "quality" => "slow",
                "fast" | "faster" | "veryfast" | "speed" => "fast",
                _ => "balanced",
            };
            push(&mut a, &["--preset", preset]);
            match v.rate.as_str() {
                "cqp" => push(&mut a, &["--cqp", &q]),
                "vbr" | "twopass" => push(&mut a, &["--vbr", &br]),
                "cbr" => push(&mut a, &["--cbr", &br]),
                _ => push(&mut a, &["--qvbr", &q]),
            }
            if v.lookahead > 0 {
                push(&mut a, &["--pa"]);
            }
            if v.aq && v.codec != "av1" {
                push(&mut a, &["--vbaq"]);
            }
        }
    }
    if v.max_bitrate > 0 && matches!(v.rate.as_str(), "vbr" | "twopass" | "qvbr" | "crf") {
        push(&mut a, &["--max-bitrate", &v.max_bitrate.to_string()]);
    } else if (enc == "nvencc" || enc == "vceencc") && matches!(v.rate.as_str(), "crf" | "qvbr") {
        // in QVBR NVEncC/VCEEncC usano un tetto di bitrate predefinito basso che limita la qualità in 4K
        push(&mut a, &["--max-bitrate", "400000"]);
    }
    // l'HDR creato da RTX Video HDR richiede 10 bit
    if (v.bit_depth >= 10 || truehdr_on(p)) && v.codec != "h264" {
        push(&mut a, &["--output-depth", "10"]);
    }
    if !v.profile.is_empty() {
        push(&mut a, &["--profile", &v.profile]);
    }
    if !v.level.is_empty() {
        push(&mut a, &["--level", &v.level]);
    }
    if v.keyint > 0 {
        push(&mut a, &["--gop-len", &v.keyint.to_string()]);
    }
    if v.bframes >= 0 && !(enc == "vceencc" && v.codec != "h264") {
        push(&mut a, &["--bframes", &v.bframes.to_string()]);
    }
    if v.ref_frames >= 0 {
        push(&mut a, &["--ref", &v.ref_frames.to_string()]);
    }
    if v.gpu >= 0 {
        push(&mut a, &["--device", &v.gpu.to_string()]);
    }
    if let (Some(h), true) = (hdr_keep(p), piped) {
        // Ingresso Y4M: i metadati non si possono copiare, vanno scritti esplicitamente.
        push(&mut a, &["--colormatrix", "bt2020nc", "--colorprim", "bt2020", "--colorrange", "limited"]);
        push(&mut a, &["--transfer", if h.format == "HLG" { "arib-std-b67" } else { "smpte2084" }]);
        if !h.master_display.is_empty() {
            push(&mut a, &["--master-display", &h.master_display]);
        }
        if h.max_cll > 0 {
            push(&mut a, &["--max-cll", &format!("{},{}", h.max_cll, h.max_fall)]);
        }
    } else if let Some(h) = hdr_keep(p) {
        push(&mut a, &[
            "--colormatrix", "auto", "--colorprim", "auto", "--transfer", "auto",
            "--colorrange", "auto", "--chromaloc", "auto", "--master-display", "copy", "--max-cll", "copy",
        ]);
        if h.hdr10_plus {
            push(&mut a, &["--dhdr10-info", "copy"]);
        }
        if h.dolby_vision && v.codec != "h264" {
            push(&mut a, &["--dolby-vision-rpu", "copy", "--dolby-vision-profile", "8.1"]);
        }
    } else if truehdr_on(p) {
        // SDR → HDR10 con RTX Video HDR: il file finale va dichiarato BT.2020 / PQ
        push(&mut a, &["--colormatrix", "bt2020nc", "--colorprim", "bt2020", "--transfer", "smpte2084", "--colorrange", "limited"]);
    } else if !piped && !source_is_hdr(p) {
        // sorgente SDR: le informazioni colore (BT.709 ecc.) passano al file finale, utili alle TV
        push(&mut a, &["--colormatrix", "auto", "--colorprim", "auto", "--transfer", "auto", "--colorrange", "auto", "--chromaloc", "auto"]);
    }
    a
}

/// Filtri GPU (--vpp-*) dei tool rigaya.
fn rigaya_vpp(p: &Project) -> Vec<String> {
    let f = &p.filters;
    let enc = p.video.encoder.as_str();
    let mut a: Vec<String> = Vec::new();
    if f.crop.enabled && (f.crop.left + f.crop.right + f.crop.top + f.crop.bottom) > 0 {
        push(&mut a, &["--crop", &format!("{},{},{},{}", f.crop.left, f.crop.top, f.crop.right, f.crop.bottom)]);
    }
    match f.deinterlace.as_str() {
        "yadif" | "bwdif" => push(&mut a, &["--vpp-yadif"]),
        "yadif_double" | "bwdif_double" => push(&mut a, &["--vpp-yadif", "mode=bob"]),
        "nnedi" => push(&mut a, &["--vpp-nnedi"]),
        "afs" => push(&mut a, &["--vpp-afs"]),
        _ => {}
    }
    if f.tonemap && source_is_hdr(p) {
        let hdr = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.hdr.clone()).unwrap_or_default();
        let hlg = hdr.format == "HLG";
        if let Some(func) = f.tonemap_algo.strip_prefix("pl_") {
            // libplacebo: conversione completa (luminanza, gamut BT.2020→BT.709, transfer) con rilevamento dinamico del picco
            let func = match func {
                "spline" => "spline",
                "st2094" => "st2094-40",
                "bt2446a" => "bt2446a",
                _ => "bt2390",
            };
            let src = if hlg { "hlg" } else { "hdr10" };
            push(&mut a, &["--vpp-libplacebo-tonemapping", &format!("src_csp={src},dst_csp=sdr,tonemapping_function={func},gamut_mapping=perceptual")]);
        } else {
            let algo = match f.tonemap_algo.as_str() {
                "mobius" => "mobius",
                "reinhard" => "reinhard",
                "bt2390" => "bt2390",
                _ => "hable",
            };
            // picco reale del film: MaxCLL, altrimenti luminanza massima del mastering display, altrimenti 1000 nit
            let md_max = hdr.master_display.rsplit("L(").next().and_then(|x| x.split(',').next()).and_then(|x| x.trim().parse::<f64>().ok()).map(|x| if x > 100000.0 { x / 10000.0 } else { x }).unwrap_or(0.0);
            let peak = if hdr.max_cll >= 100 { hdr.max_cll as f64 } else if md_max >= 100.0 { md_max } else { 1000.0 };
            let tf = if hlg { "arib-std-b67" } else { "smpte2084" };
            push(&mut a, &["--vpp-colorspace", &format!("matrix=bt2020nc:bt709,colorprim=bt2020:bt709,transfer={tf}:bt709,range=limited:limited,hdr2sdr={algo},source_peak={peak:.0},ldr_nits=100")]);
        }
        push(&mut a, &["--colormatrix", "bt709", "--colorprim", "bt709", "--transfer", "bt709", "--colorrange", "limited"]);
    }
    let s = f.denoise_strength.clamp(0.5, 10.0);
    match f.denoise.as_str() {
        "knn" | "hqdn3d" => {
            if enc == "qsvencc" {
                push(&mut a, &["--vpp-denoise", &((s * 10.0).round() as u32).min(100).to_string()]);
            } else {
                push(&mut a, &["--vpp-knn", &format!("strength={:.3}", (s * 0.02).min(0.25))]);
            }
        }
        "nlmeans" => push(&mut a, &["--vpp-nlmeans", &format!("sigma={:.4}", s * 0.005)]),
        _ => {}
    }
    if f.resize {
        let (mut w, mut h) = output_dims(p);
        if f.rotate == 90 || f.rotate == 270 {
            std::mem::swap(&mut w, &mut h);
        }
        push(&mut a, &["--output-res", &format!("{}x{}", w, h), "--vpp-resize", &rg_resize_algo(enc, &f.resize_algo)]);
    }
    if f.deband {
        push(&mut a, &["--vpp-deband"]);
    }
    if f.sharpen {
        push(&mut a, &["--vpp-unsharp", &format!("weight={:.2}", f.sharpen_amount.clamp(0.0, 10.0))]);
    }
    if f.rotate == 90 || f.rotate == 180 || f.rotate == 270 {
        push(&mut a, &["--vpp-rotate", &f.rotate.to_string()]);
    }
    if f.flip_h || f.flip_v {
        push(&mut a, &["--vpp-transform", &format!("flip_x={},flip_y={}", f.flip_h, f.flip_v)]);
    }
    if f.burn_subtitle >= 0 {
        push(&mut a, &["--vpp-subburn", &format!("track={}", f.burn_subtitle + 1)]);
    }
    a
}

/// Tracce audio/sottotitoli gestite direttamente dal muxer interno dei tool rigaya.
fn rigaya_tracks(p: &Project, warnings: &mut Vec<String>) -> Vec<String> {
    let mut a: Vec<String> = Vec::new();
    let c = p.container.as_str();
    let mut copy_list: Vec<String> = Vec::new();
    for t in p.audio.iter().filter(|t| t.enabled && t.external_path.is_empty()) {
        let n = (t.order + 1).to_string();
        let mut codec = t.codec.clone();
        if codec == "copy" && c == "mp4" && matches!(t.src_codec.as_str(), "truehd" | "dts" | "mlp" | "pcm_s16le" | "pcm_s24le") {
            warnings.push(format!("Audio #{}: {} non copiabile in MP4 → E-AC3", n, t.src_codec));
            codec = "eac3".into();
        }
        if codec == "copy" {
            copy_list.push(n.clone());
            if t.delay_ms != 0 || t.normalize {
                warnings.push(format!("Audio #{n}: ritardo/normalizzazione richiedono la ricodifica."));
            }
        } else {
            push(&mut a, &["--audio-codec", &format!("{n}?{codec}")]);
            if !matches!(codec.as_str(), "flac" | "pcm_s16le" | "pcm_s24le") && t.bitrate > 0 {
                push(&mut a, &["--audio-bitrate", &format!("{n}?{}", t.bitrate)]);
            }
            if t.sample_rate > 0 {
                push(&mut a, &["--audio-samplerate", &format!("{n}?{}", t.sample_rate)]);
            }
            let mut af: Vec<String> = Vec::new();
            let src_ch = p.media.as_ref().and_then(|mi| mi.audio.iter().find(|x| x.index == t.stream_index)).map(|x| x.channels).unwrap_or(0);
            let mut ch = t.channels;
            if ch > 0 && src_ch > 0 && ch > src_ch {
                ch = 0;
            }
            if matches!(codec.as_str(), "ac3" | "eac3") && (if ch > 0 { ch } else { src_ch }) > 6 {
                ch = 6;
            }
            // NVEncC/QSVEncC/VCEEncC: il cambio di canali (downmix) va dichiarato con --audio-stream,
            // altrimenti l'encoder viene aperto con il layout del sorgente (es. 7.1) e rifiuta il remap
            let layout = match ch {
                1 => "mono",
                2 => "stereo",
                6 => "5.1",
                8 => "7.1",
                _ => "",
            };
            if !layout.is_empty() && ch != src_ch {
                push(&mut a, &["--audio-stream", &format!("{n}?:{layout}")]);
            }
            if t.normalize {
                af.push("loudnorm=I=-23:TP=-2:LRA=11".into());
            }
            if t.delay_ms > 0 {
                af.push(format!("adelay=delays={}:all=1", t.delay_ms));
            }
            if !af.is_empty() {
                push(&mut a, &["--audio-filter", &format!("{n}?{}", af.join(","))]);
            }
        }
        if !t.language.is_empty() {
            push(&mut a, &["--audio-metadata", &format!("{n}?language={}", t.language)]);
        }
        if !t.title.is_empty() {
            push(&mut a, &["--audio-metadata", &format!("{n}?title={}", t.title)]);
        }
        if t.default {
            push(&mut a, &["--audio-disposition", &format!("{n}?default")]);
        }
    }
    if !copy_list.is_empty() {
        push(&mut a, &["--audio-copy", &copy_list.join(",")]);
    }
    let mut sub_copy: Vec<String> = Vec::new();
    for s in p.subtitles.iter().filter(|s| s.enabled && s.external_path.is_empty()) {
        let n = (s.order + 1).to_string();
        if (c == "mp4" || c == "mov" || c == "webm") && !s.text {
            warnings.push(format!("Sottotitoli {}: grafici, non supportati in {} → saltati", s.info, c));
            continue;
        }
        sub_copy.push(n.clone());
        if c == "mp4" || c == "mov" {
            push(&mut a, &["--sub-codec", &format!("{n}?mov_text")]);
        }
        if !s.language.is_empty() {
            push(&mut a, &["--sub-metadata", &format!("{n}?language={}", s.language)]);
        }
        if !s.title.is_empty() {
            push(&mut a, &["--sub-metadata", &format!("{n}?title={}", s.title)]);
        }
        let d = match (s.default, s.forced) {
            (true, true) => Some("default,forced"),
            (true, false) => Some("default"),
            (false, true) => Some("forced"),
            _ => None,
        };
        if let Some(d) = d {
            push(&mut a, &["--sub-disposition", &format!("{n}?{d}")]);
        }
    }
    if !sub_copy.is_empty() {
        push(&mut a, &["--sub-copy", &sub_copy.join(",")]);
    }
    if p.copy_chapters {
        push(&mut a, &["--chapter-copy"]);
    }
    let (fonts, covers) = p.media.as_ref().map(|m| (m.attachments, m.covers)).unwrap_or((0, 0));
    // la copertina viene copiata solo se richiesta; i font (sottotitoli ASS) sempre
    if p.copy_attachments && c == "mkv" && (fonts > 0 || (covers > 0 && p.copy_cover) || (fonts == 0 && covers == 0)) {
        if covers > 0 && !p.copy_cover {
            warnings.push("La copertina del sorgente resta perché il file contiene anche font allegati (servono ai sottotitoli).".into());
        }
        push(&mut a, &["--attachment-copy"]);
    }
    push(&mut a, &["--metadata", "copy"]);
    if !p.title.is_empty() {
        push(&mut a, &["--metadata", &format!("title={}", p.title)]);
    }
    a
}

// ───────────────────────────── piano completo ─────────────────────────────

fn temp_dir_for(p: &Project, s: &Settings) -> PathBuf {
    let base = if s.temp_dir.is_empty() { util::parent_dir(&p.output) } else { PathBuf::from(&s.temp_dir) };
    base.join(format!("{}_orip_temp", util::file_stem(&p.output)))
}

fn tool_str(s: &Settings, id: &str) -> Result<String, String> {
    tools::require(s, id).map(|p| p.display().to_string())
}

fn has_externals(p: &Project) -> bool {
    p.audio.iter().any(|a| a.enabled && !a.external_path.is_empty())
        || p.subtitles.iter().any(|s| s.enabled && !s.external_path.is_empty())
}

/// Step finale ffmpeg che mette insieme video già codificato + tracce del sorgente.
fn mux_step(p: &Project, ffmpeg: &str, video_file: &str, raw_fps: Option<String>, dur: f64, subs_file: Option<&str>) -> (Step, Vec<String>) {
    let mut a = ff_base();
    if let Some(fps) = raw_fps {
        push(&mut a, &["-framerate", &fps]);
    }
    push(&mut a, &["-i", video_file]);
    a.extend(source_input_opts(p, false));
    push(&mut a, &["-i", &p.source]);
    let tracks = if let Some(sf) = subs_file {
        push(&mut a, &["-i", sf]);
        build_tracks(p, Some(1), 3, true, Some(2))
    } else {
        build_tracks(p, Some(1), 2, true, None)
    };
    a.extend(tracks.inputs);
    push(&mut a, &["-map", "0:v:0", "-c:v", "copy"]);
    a.extend(tracks.outputs);
    a.push(p.output.clone());
    (
        Step { label: "Mux finale".into(), cmd: Cmd { program: ffmpeg.into(), args: a, env: vec![] }, pipe_into: None, duration: dur, frames: 0, weight: 0.0, par: 0, group: 0 },
        tracks.warnings,
    )
}

// ───────────────────────────── frame rate, VapourSynth, metadati dinamici ─────────────────────────────

/// Frame rate come frazione (num, den)
pub fn fps_rational(p: &Project) -> (u64, u64) {
    if p.filters.fps > 0.0 {
        return ((p.filters.fps * 1000.0).round() as u64, 1000);
    }
    src_fps_rational(p)
}

/// Frame rate del sorgente (ignora la conversione impostata nei filtri)
pub fn src_fps_rational(p: &Project) -> (u64, u64) {
    let s = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.fps_str.clone()).unwrap_or_default();
    if let Some((a, b)) = s.split_once('/') {
        if let (Ok(a), Ok(b)) = (a.trim().parse::<u64>(), b.trim().parse::<u64>()) {
            if a > 0 && b > 0 {
                return (a, b);
            }
        }
    }
    ((p.source_fps() * 1000.0).round() as u64, 1000)
}

fn fps_f(p: &Project) -> f64 {
    let (n, d) = fps_rational(p);
    n as f64 / d as f64
}

fn py_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Percorsi del VapourSynth portatile: (vspipe, cartella VapourSynth, cartella plugin)
pub fn vs_paths(s: &Settings) -> Option<(PathBuf, PathBuf, PathBuf)> {
    let vspipe = tools::resolve(s, "vspipe")?;
    // ...\VapourSynth\Lib\site-packages\vapoursynth\vspipe.exe
    let root = vspipe.parent()?.parent()?.parent()?.parent()?.to_path_buf();
    let plugins = root.parent().map(|x| x.join("VSPlugins")).unwrap_or_default();
    Some((vspipe, root, plugins))
}

fn simple_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Script VapourSynth completo: plugin, sorgente, taglio, script utente, crop/resize/rotazione, formato.
pub fn vs_script(p: &Project, plugins: &std::path::Path) -> String {
    let f = &p.filters;
    let (fn_, fd) = src_fps_rational(p);
    let fps = fn_ as f64 / fd as f64;
    let cache = util::config_dir().join("lwi");
    let _ = std::fs::create_dir_all(&cache);
    let cachefile = cache.join(format!("{:016x}.lwi", simple_hash(&p.source)));
    let mut o = String::new();
    o.push_str("# Generato da Steflix Studio\nimport sys, os\nimport vapoursynth as vs\ncore = vs.core\n");
    o.push_str(&format!("PLUG = {}\n", py_str(&plugins.display().to_string())));
    o.push_str(r#"sys.path.insert(0, os.path.join(PLUG, "Scripts"))
_SKIP = ("-alderlake", "-haswell", "-icelake", "-skylake", "-znver", "_rtc")
for _d in sorted(os.listdir(PLUG)):
    _full = os.path.join(PLUG, _d)
    if _d == "Scripts" or not os.path.isdir(_full):
        continue
    _files = sorted(os.listdir(_full))
    if any(x.lower().endswith(".py") for x in _files):
        sys.path.append(_full)
    for _f in _files:
        _fl = _f.lower()
        if _fl.endswith(".dll") and not any(x in _fl for x in _SKIP):
            try:
                core.std.LoadPlugin(os.path.join(_full, _f))
            except Exception:
                pass
try:
    import havsfunc as haf
except Exception:
    haf = None
try:
    import mvsfunc as mvf
except Exception:
    mvf = None
"#);
    o.push_str(&format!(
        "clip = core.lsmas.LWLibavSource({}, cachefile={})\n",
        py_str(&p.source),
        py_str(&cachefile.display().to_string())
    ));
    o.push_str(&format!("clip = core.std.AssumeFPS(clip, fpsnum={fn_}, fpsden={fd})\n"));
    // taglio in fotogrammi
    let a = (p.trim_start * fps).round() as u64;
    let b = if p.frames_limit > 0 {
        Some(a + p.frames_limit)
    } else if p.trim_end > 0.0 {
        Some((p.trim_end * fps).round() as u64)
    } else {
        None
    };
    match (a, b) {
        (0, None) => {}
        (a, None) => o.push_str(&format!("clip = clip[{a}:]\n")),
        (a, Some(b)) => o.push_str(&format!("clip = clip[{a}:{b}]\n")),
    }
    o.push_str("\n# ── script utente ──\n");
    o.push_str(&f.vs_script);
    o.push_str("\n# ── fine script utente ──\n\n");
    if f.crop.enabled && (f.crop.left + f.crop.right + f.crop.top + f.crop.bottom) > 0 {
        o.push_str(&format!("clip = core.std.Crop(clip, left={}, right={}, top={}, bottom={})\n", f.crop.left, f.crop.right, f.crop.top, f.crop.bottom));
    }
    if f.resize {
        let (mut w, mut h) = output_dims(p);
        if f.rotate == 90 || f.rotate == 270 {
            std::mem::swap(&mut w, &mut h);
        }
        let k = match f.resize_algo.as_str() {
            "spline36" => "Spline36",
            "bicubic" => "Bicubic",
            "bilinear" => "Bilinear",
            _ => "Lanczos",
        };
        o.push_str(&format!("clip = core.resize.{k}(clip, width={w}, height={h})\n"));
    }
    match f.rotate {
        90 => o.push_str("clip = core.std.Transpose(clip).std.FlipHorizontal()\n"),
        180 => o.push_str("clip = core.std.Turn180(clip)\n"),
        270 => o.push_str("clip = core.std.Transpose(clip).std.FlipVertical()\n"),
        _ => {}
    }
    if f.flip_h {
        o.push_str("clip = core.std.FlipHorizontal(clip)\n");
    }
    if f.flip_v {
        o.push_str("clip = core.std.FlipVertical(clip)\n");
    }
    let fmt = if p.video.bit_depth >= 10 { "vs.YUV420P10" } else { "vs.YUV420P8" };
    o.push_str(&format!("if clip.format.id != {fmt}:\n    clip = core.resize.Bicubic(clip, format={fmt}, dither_type=\"error_diffusion\")\n"));
    o.push_str("clip.set_output()\n");
    o
}

/// vspipe → Y4M su stdout
fn vs_cmd(s: &Settings, script: &str) -> Result<Cmd, String> {
    let (vspipe, root, _) = vs_paths(s).ok_or("VapourSynth non trovato: mettilo in tools\\VapourSynth (copiato da StaxRip) o indica vspipe in Impostazioni.")?;
    Ok(Cmd {
        program: vspipe.display().to_string(),
        args: sv(&["-p", "-c", "y4m", script, "-"]),
        env: vec![("PATH+".into(), root.display().to_string())],
    })
}

/// Sorgente video in Y4M per gli encoder esterni: VapourSynth oppure ffmpeg.
fn decode_cmd(p: &Project, s: &Settings, ffmpeg: &str, plan: &mut Plan, tmp: &std::path::Path) -> Result<Cmd, String> {
    if p.filters.vs_enabled {
        let (_, _, plugins) = vs_paths(s).ok_or("VapourSynth non trovato")?;
        let path = tmp.join("script.vpy").display().to_string();
        if !plan.files.iter().any(|f| f.0 == path) {
            plan.files.push((path.clone(), vs_script(p, &plugins)));
        }
        vs_cmd(s, &path)
    } else {
        Ok(ff_decode_y4m(p, ffmpeg))
    }
}

/// I tool rigaya ricevono il video via pipe (filtri CPU, VapourSynth, Blu-ray)
pub fn rigaya_piped(p: &Project) -> bool {
    p.video.is_rigaya()
        && (p.filters.vs_enabled || !p.filters.gpu_filters || !p.filters.custom_vf.trim().is_empty() || super::project::is_bluray(&p.source))
}

fn source_is_dv(p: &Project) -> bool {
    p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.hdr.dolby_vision && v.codec == "hevc").unwrap_or(false)
}

fn source_is_hdr10p(p: &Project) -> bool {
    p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.hdr.hdr10_plus && v.codec == "hevc").unwrap_or(false)
}

/// Il flusso HEVC grezzo del sorgente su stdout (per dovi_tool / hdr10plus_tool)
fn hevc_stream_cmd(p: &Project, ffmpeg: &str) -> Cmd {
    let vidx = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.index).unwrap_or(0);
    Cmd {
        program: ffmpeg.into(),
        args: sv(&["-hide_banner", "-nostdin", "-loglevel", "error", "-i", &p.source, "-map", &format!("0:{vidx}"), "-c:v", "copy", "-bsf:v", "hevc_mp4toannexb", "-f", "hevc", "-"]),
        env: vec![],
    }
}

/// Step di estrazione dell'RPU Dolby Vision (convertito in profilo 8.1) dell'intero film.
fn dv_extract_step(p: &Project, s: &Settings, ffmpeg: &str, out: &str) -> Option<Step> {
    let tool = tools::resolve(s, "dovi_tool")?;
    let mut a = sv(&["-m", "2"]);
    if p.filters.crop.enabled && (p.filters.crop.top + p.filters.crop.bottom + p.filters.crop.left + p.filters.crop.right) > 0 {
        a.push("--crop".into());
    }
    push(&mut a, &["extract-rpu", "-", "-o", out]);
    Some(Step {
        label: "Estrazione RPU Dolby Vision".into(),
        cmd: hevc_stream_cmd(p, ffmpeg),
        pipe_into: Some(Cmd { program: tool.display().to_string(), args: a, env: vec![] }),
        duration: p.media.as_ref().map(|m| m.duration).unwrap_or(0.0),
        frames: 0,
        weight: 0.04,
        par: 0,
        group: 0,
    })
}

fn hdr10p_extract_step(p: &Project, s: &Settings, ffmpeg: &str, out: &str) -> Option<Step> {
    let tool = tools::resolve(s, "hdr10plus_tool")?;
    Some(Step {
        label: "Estrazione metadati HDR10+".into(),
        cmd: hevc_stream_cmd(p, ffmpeg),
        pipe_into: Some(Cmd { program: tool.display().to_string(), args: sv(&["extract", "-", "-o", out]), env: vec![] }),
        duration: p.media.as_ref().map(|m| m.duration).unwrap_or(0.0),
        frames: 0,
        weight: 0.03,
        par: 0,
        group: 0,
    })
}

/// Per x265: prepara RPU Dolby Vision e JSON HDR10+ (estrazione o taglio) e ritorna gli argomenti.
fn dynmeta(p: &Project, s: &Settings, ffmpeg: &str, tmp: &std::path::Path, plan: &mut Plan, x265: bool) -> Vec<String> {
    let mut args = Vec::new();
    if hdr_keep(p).is_none() {
        return args;
    }
    let first_frame = if p.dv_offset > 0 || p.hdr10p_offset > 0 { 0 } else { (p.trim_start * fps_f(p)).round() as u64 };
    // Dolby Vision
    if source_is_dv(p) && p.video.codec != "h264" {
        let (rpu, offset) = if !p.dv_rpu.is_empty() {
            (p.dv_rpu.clone(), p.dv_offset)
        } else {
            let out = tmp.join("RPU.bin").display().to_string();
            match dv_extract_step(p, s, ffmpeg, &out) {
                Some(st) => {
                    plan.steps.push(st);
                    (out, first_frame)
                }
                None => {
                    plan.warnings.push("dovi_tool non trovato: il Dolby Vision non verrà conservato con x265 (resta l'HDR10).".into());
                    (String::new(), 0)
                }
            }
        };
        if !rpu.is_empty() {
            let mut use_rpu = rpu.clone();
            if offset > 0 {
                if let Some(tool) = tools::resolve(s, "dovi_tool") {
                    let json = tmp.join("rpu_edit.json").display().to_string();
                    let cut = tmp.join("RPU_cut.bin").display().to_string();
                    plan.files.push((json.clone(), format!("{{\"remove\": [\"0-{}\"]}}", offset - 1)));
                    plan.steps.push(Step {
                        label: "Taglio RPU Dolby Vision".into(),
                        cmd: Cmd { program: tool.display().to_string(), args: sv(&["editor", "-i", &rpu, "-j", &json, "-o", &cut]), env: vec![] },
                        pipe_into: None,
                        duration: 0.0,
                        frames: 0,
                        weight: 0.005,
                        par: 0,
                        group: 0,
                    });
                    use_rpu = cut;
                }
            }
            push(&mut args, &["--dolby-vision-rpu", &use_rpu, "--dolby-vision-profile", "8.1"]);
            if x265 && p.video.max_bitrate == 0 && !p.video.options.contains_key("vbv-maxrate") {
                // x265 richiede il VBV per il Dolby Vision
                push(&mut args, &["--vbv-maxrate", "160000", "--vbv-bufsize", "160000"]);
            }
        }
    }
    // HDR10+
    if source_is_hdr10p(p) {
        let (json, offset) = if !p.hdr10p_json.is_empty() {
            (p.hdr10p_json.clone(), p.hdr10p_offset)
        } else {
            let out = tmp.join("hdr10plus.json").display().to_string();
            match hdr10p_extract_step(p, s, ffmpeg, &out) {
                Some(st) => {
                    plan.steps.push(st);
                    (out, first_frame)
                }
                None => {
                    plan.warnings.push("hdr10plus_tool non trovato: i metadati HDR10+ non verranno conservati con x265.".into());
                    (String::new(), 0)
                }
            }
        };
        if !json.is_empty() {
            let mut use_json = json.clone();
            if offset > 0 {
                if let Some(tool) = tools::resolve(s, "hdr10plus_tool") {
                    let ej = tmp.join("hdr10p_edit.json").display().to_string();
                    let cut = tmp.join("hdr10plus_cut.json").display().to_string();
                    plan.files.push((ej.clone(), format!("{{\"remove\": [\"0-{}\"]}}", offset - 1)));
                    plan.steps.push(Step {
                        label: "Taglio metadati HDR10+".into(),
                        cmd: Cmd { program: tool.display().to_string(), args: sv(&["editor", &json, "-j", &ej, "-o", &cut]), env: vec![] },
                        pipe_into: None,
                        duration: 0.0,
                        frames: 0,
                        weight: 0.005,
                        par: 0,
                        group: 0,
                    });
                    use_json = cut;
                }
            }
            push(&mut args, &["--dhdr10-info", &use_json]);
        }
    }
    args
}

/// Incapsula un flusso HEVC grezzo: mkvmerge (conserva la configurazione Dolby Vision) o, in mancanza, ffmpeg→MP4.
fn wrap_raw_step(s: &Settings, ffmpeg: &str, raw: &str, tmp: &std::path::Path, p: &Project) -> (Step, String) {
    let (fn_, fd) = fps_rational(p);
    if let Some(mkv) = tools::resolve(s, "mkvmerge") {
        let out = tmp.join("video_wrap.mkv").display().to_string();
        return (
            Step {
                label: "Incapsulamento video (mkvmerge)".into(),
                cmd: Cmd { program: mkv.display().to_string(), args: sv(&["-o", &out, "--default-duration", &format!("0:{fn_}/{fd}p"), raw]), env: vec![] },
                pipe_into: None,
                duration: 0.0,
                frames: 0,
                weight: 0.02,
                par: 0,
                group: 0,
            },
            out,
        );
    }
    let out = tmp.join("video.mp4").display().to_string();
    let mut a = ff_base();
    push(&mut a, &["-framerate", &format!("{fn_}/{fd}"), "-i", raw, "-map", "0:v:0", "-c", "copy", &out]);
    (
        Step { label: "Incapsulamento video".into(), cmd: Cmd { program: ffmpeg.into(), args: a, env: vec![] }, pipe_into: None, duration: 0.0, frames: 0, weight: 0.02, par: 0, group: 0 },
        out,
    )
}

// ───────────────────────────── piano completo ─────────────────────────────

fn finish_plan(mut plan: Plan, p: &Project) -> Plan {
    let mut w = super::project::validate(p);
    w.extend(plan.warnings.drain(..));
    let mut seen = std::collections::HashSet::new();
    w.retain(|x| seen.insert(x.clone()));
    plan.warnings = w;
    plan
}

/// Prepara RPU/HDR10+ una sola volta per tutto il film (usato da chunk e segmenti).
fn shared_dynmeta(p: &Project, s: &Settings, ffmpeg: &str, tmp: &std::path::Path, plan: &mut Plan) -> (String, String) {
    let mut rpu = String::new();
    let mut h10 = String::new();
    if (p.video.encoder == "x265" || rigaya_piped(p)) && hdr_keep(p).is_some() {
        if source_is_dv(p) {
            let out = tmp.join("RPU_full.bin").display().to_string();
            if let Some(st) = dv_extract_step(p, s, ffmpeg, &out) {
                plan.steps.push(st);
                rpu = out;
            }
        }
        if source_is_hdr10p(p) {
            let out = tmp.join("hdr10plus_full.json").display().to_string();
            if let Some(st) = hdr10p_extract_step(p, s, ffmpeg, &out) {
                plan.steps.push(st);
                h10 = out;
            }
        }
    }
    (rpu, h10)
}

/// Con VapourSynth, indicizza il sorgente una volta prima dei lavori in parallelo.
fn vs_index_step(p: &Project, s: &Settings, tmp: &std::path::Path, plan: &mut Plan) -> Result<(), String> {
    if !p.filters.vs_enabled {
        return Ok(());
    }
    let (vspipe, root, plugins) = vs_paths(s).ok_or("VapourSynth non trovato")?;
    let path = tmp.join("index.vpy").display().to_string();
    let mut ip = p.clone();
    ip.trim_start = 0.0;
    ip.trim_end = 0.0;
    ip.frames_limit = 0;
    plan.files.push((path.clone(), vs_script(&ip, &plugins)));
    plan.steps.push(Step {
        label: "Indicizzazione sorgente (VapourSynth)".into(),
        cmd: Cmd { program: vspipe.display().to_string(), args: sv(&["--info", &path]), env: vec![("PATH+".into(), root.display().to_string())] },
        pipe_into: None,
        duration: 0.0,
        frames: 0,
        weight: 0.03,
        par: 0,
        group: 0,
    });
    Ok(())
}

/// Piano completo: tagli multipli e/o chunk in parallelo, altrimenti piano singolo.
pub fn build_plan(p: &Project, s: &Settings) -> Result<Plan, String> {
    if let Some(m) = &p.mux {
        return super::mux::plan(m, s);
    }
    if p.source.is_empty() {
        return Err("Nessun sorgente".into());
    }
    if p.output.is_empty() {
        return Err("Nessun file di output".into());
    }
    if p.video.options.get("vpp-ngx-truehdr").map(|v| v == "true").unwrap_or(false) && !truehdr_on(p) {
        let mut q = p.clone();
        q.video.options.remove("vpp-ngx-truehdr");
        let mut r = build_plan(&q, s)?;
        let why = if p.video.encoder != "nvencc" {
            "funziona solo con NVEncC"
        } else if p.video.codec == "h264" {
            "l'HDR richiede HEVC o AV1"
        } else {
            "il sorgente è già HDR"
        };
        r.warnings.push(format!("RTX Video HDR (SDR → HDR) ignorato: {why}."));
        return Ok(r);
    }
    let segs = p.valid_segments();
    if !segs.is_empty() {
        return build_plan_segments(p, s, &segs).map(|x| finish_plan(x, p));
    }
    let dur = p.effective_duration();
    if p.video.chunks > 1 && !p.video.is_copy() && dur > 60.0 {
        return build_plan_chunks(p, s).map(|x| finish_plan(x, p));
    }
    build_plan_single(p, s)
}

fn build_plan_segments(p: &Project, s: &Settings, segs: &[super::project::Segment]) -> Result<Plan, String> {
    let ffmpeg = tool_str(s, "ffmpeg")?;
    let tmp = temp_dir_for(p, s);
    let tmps = tmp.display().to_string();
    let mut plan = Plan { steps: vec![], temp_dir: tmps.clone(), warnings: vec![], dirs: vec![], files: vec![], parallel: p.video.chunks.max(1) };
    vs_index_step(p, s, &tmp, &mut plan)?;
    let (rpu, h10) = shared_dynmeta(p, s, &ffmpeg, &tmp, &mut plan);
    let total: f64 = segs.iter().map(|x| x.end - x.start).sum::<f64>().max(0.001);
    let ext = container_ext(&p.container);
    let mut sub_settings = s.clone();
    sub_settings.temp_dir = tmps.clone();
    let fps = fps_f(p);
    let mut list = String::new();
    let n = segs.len();
    for (i, sg) in segs.iter().enumerate() {
        let mut sp = p.clone();
        sp.segments.clear();
        sp.trim_start = sg.start;
        sp.trim_end = sg.end;
        sp.copy_chapters = false;
        sp.video.target_size_mb = 0.0;
        sp.video.chunks = 0;
        if p.video.target_size_mb > 0.0 {
            sp.video.bitrate = p.effective_bitrate();
        }
        let first = (sg.start * fps).round() as u64;
        if !rpu.is_empty() {
            sp.dv_rpu = rpu.clone();
            sp.dv_offset = first;
        }
        if !h10.is_empty() {
            sp.hdr10p_json = h10.clone();
            sp.hdr10p_offset = first;
        }
        let seg_out = tmp.join(format!("seg{:03}.{}", i, ext)).display().to_string();
        sp.output = seg_out.clone();
        let sub = build_plan_single(&sp, &sub_settings)?;
        let frac = (sg.end - sg.start) / total;
        for mut st in sub.steps {
            st.label = format!("Segmento {}/{} · {}", i + 1, n, st.label);
            st.weight *= frac * 0.9;
            st.par = 1;
            st.group = i as u32;
            plan.steps.push(st);
        }
        plan.dirs.push(sub.temp_dir);
        plan.dirs.extend(sub.dirs);
        plan.files.extend(sub.files);
        plan.warnings.extend(sub.warnings.into_iter().filter(|w| !w.starts_with("Tagli multipli")));
        list.push_str(&format!("file '{}'\nduration {:.3}\n", seg_out.replace('\\', "/").replace('\'', "'\\''"), sg.end - sg.start));
    }
    let list_path = tmp.join("segments.txt").display().to_string();
    plan.files.push((list_path.clone(), list));
    let mut a = ff_base();
    push(&mut a, &["-f", "concat", "-safe", "0", "-i", &list_path, "-map", "0", "-c", "copy", "-map_chapters", "-1"]);
    if !p.title.is_empty() {
        push(&mut a, &["-metadata", &format!("title={}", p.title)]);
    }
    if matches!(p.container.as_str(), "mp4" | "mov") {
        push(&mut a, &["-movflags", "+faststart"]);
        if p.video.out_codec() == "hevc" {
            push(&mut a, &["-tag:v", "hvc1"]);
        }
    }
    a.push(p.output.clone());
    plan.steps.push(Step { label: format!("Unione di {} segmenti", n), cmd: Cmd { program: ffmpeg, args: a, env: vec![] }, pipe_into: None, duration: total, frames: 0, weight: 0.03, par: 0, group: 0 });
    normalize_weights(&mut plan);
    Ok(plan)
}

/// Codifica a chunk: il video viene diviso in pezzi a fotogramma esatto, codificati in parallelo,
/// uniti senza ricodifica; audio, sottotitoli e capitoli vengono aggiunti una volta sola alla fine.
fn build_plan_chunks(p: &Project, s: &Settings) -> Result<Plan, String> {
    let ffmpeg = tool_str(s, "ffmpeg")?;
    let tmp = temp_dir_for(p, s);
    let tmps = tmp.display().to_string();
    let workers = p.video.chunks.clamp(2, 16);
    let mut plan = Plan { steps: vec![], temp_dir: tmps.clone(), warnings: vec![], dirs: vec![], files: vec![], parallel: workers };
    let fps = fps_f(p);
    let d = p.media.as_ref().map(|m| m.duration).unwrap_or(0.0);
    let a = p.trim_start.max(0.0);
    let b = if p.trim_end > 0.0 && p.trim_end < d { p.trim_end } else { d };
    let f0 = (a * fps).round() as u64;
    let mut total_frames = ((b - a) * fps).round() as u64;
    let nf = p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.frames).unwrap_or(0);
    if nf > 0 && f0 + total_frames > nf {
        total_frames = nf.saturating_sub(f0);
    }
    let mut pieces = (workers * 2).min(64) as u64;
    while pieces > 2 && total_frames / pieces < (20.0 * fps) as u64 {
        pieces -= 1;
    }
    vs_index_step(p, s, &tmp, &mut plan)?;
    let (rpu, h10) = shared_dynmeta(p, s, &ffmpeg, &tmp, &mut plan);
    let mut sub_settings = s.clone();
    sub_settings.temp_dir = tmps.clone();
    let mut list = String::new();
    for k in 0..pieces {
        let s0 = f0 + total_frames * k / pieces;
        let s1 = f0 + total_frames * (k + 1) / pieces;
        let mut sp = p.clone();
        sp.segments.clear();
        sp.video.chunks = 0;
        sp.trim_start = s0 as f64 / fps;
        sp.trim_end = s1 as f64 / fps;
        sp.frames_limit = s1 - s0;
        for t in sp.audio.iter_mut() {
            t.enabled = false;
        }
        for t in sp.subtitles.iter_mut() {
            t.enabled = false;
        }
        sp.copy_chapters = false;
        sp.copy_attachments = false;
        sp.title.clear();
        sp.container = "mkv".into();
        sp.video.target_size_mb = 0.0;
        if p.video.target_size_mb > 0.0 {
            sp.video.bitrate = p.effective_bitrate();
        }
        if !rpu.is_empty() {
            sp.dv_rpu = rpu.clone();
            sp.dv_offset = s0;
        }
        if !h10.is_empty() {
            sp.hdr10p_json = h10.clone();
            sp.hdr10p_offset = s0;
        }
        let out = tmp.join(format!("chunk{:03}.mkv", k)).display().to_string();
        sp.output = out.clone();
        let sub = build_plan_single(&sp, &sub_settings)?;
        let frac = (s1 - s0) as f64 / total_frames.max(1) as f64;
        for mut st in sub.steps {
            st.label = format!("Chunk {}/{} · {}", k + 1, pieces, st.label);
            st.weight *= frac * 0.9;
            st.par = 1;
            st.group = k as u32;
            plan.steps.push(st);
        }
        plan.dirs.push(sub.temp_dir);
        plan.dirs.extend(sub.dirs);
        plan.files.extend(sub.files);
        plan.warnings.extend(sub.warnings);
        list.push_str(&format!("file '{}'\nduration {:.6}\n", out.replace('\\', "/").replace('\'', "'\\''"), (s1 - s0) as f64 / fps));
    }
    let list_path = tmp.join("chunks.txt").display().to_string();
    plan.files.push((list_path.clone(), list));
    let joined = tmp.join("video_all.mkv").display().to_string();
    let mut c = ff_base();
    push(&mut c, &["-f", "concat", "-safe", "0", "-i", &list_path, "-map", "0:v:0", "-c", "copy", &joined]);
    let dur = p.effective_duration();
    plan.steps.push(Step { label: format!("Unione di {} chunk", pieces), cmd: Cmd { program: ffmpeg.clone(), args: c, env: vec![] }, pipe_into: None, duration: dur, frames: 0, weight: 0.02, par: 0, group: 0 });
    let se = tracks_extract_step(p, &ffmpeg, &tmp);
    if let Some((st, _)) = &se {
        plan.steps.push(st.clone());
    }
    let (mut m, w) = mux_step(p, &ffmpeg, &joined, None, dur, se.as_ref().map(|x| x.1.as_str()));
    m.weight = 0.05;
    plan.steps.push(m);
    plan.warnings.extend(w);
    plan.warnings.push(format!("Codifica a chunk: {} pezzi, {} in parallelo.", pieces, workers));
    normalize_weights(&mut plan);
    Ok(plan)
}

fn normalize_weights(plan: &mut Plan) {
    let tot: f64 = plan.steps.iter().map(|s| s.weight).sum();
    if tot > 0.0 {
        for st in &mut plan.steps {
            st.weight /= tot;
        }
    }
}

fn build_plan_single(p: &Project, s: &Settings) -> Result<Plan, String> {
    if p.source.is_empty() {
        return Err("Nessun sorgente".into());
    }
    if p.output.is_empty() {
        return Err("Nessun file di output".into());
    }
    let ffmpeg = tool_str(s, "ffmpeg")?;
    let v = &p.video;
    let dur = p.effective_duration();
    let frames = p.total_frames();
    let tmp = temp_dir_for(p, s);
    let tmps = tmp.display().to_string();
    let mut plan = Plan { steps: vec![], temp_dir: tmps.clone(), warnings: super::project::validate(p), dirs: vec![], files: vec![], parallel: 1 };
    let vs = p.filters.vs_enabled && !v.is_copy();
    if source_is_dv(p) && hdr_keep(p).is_some() && !v.is_rigaya() && v.encoder != "x265" && !v.is_copy() {
        plan.warnings.push("Dolby Vision: viene conservato con x265 CLI (tramite dovi_tool) o con NVEncC/QSVEncC/VCEEncC; con questo encoder resta solo l'HDR10.".into());
    }

    if v.is_rigaya() {
        let tool = tool_str(s, v.encoder.as_str())?;
        let use_pipe = rigaya_piped(p);
        if use_pipe {
            // ffmpeg/VapourSynth (filtri CPU) → rigaya (encoder HW) → mux
            let tv = tmp.join("video.mkv").display().to_string();
            let dec = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
            let mut a = sv(&["--y4m", "-i", "-"]);
            a.extend(rigaya_encode_args(p, true));
            a.extend(dynmeta(p, s, &ffmpeg, &tmp, &mut plan, false));
            a.extend(opt_cli(v, false));
            a.extend(split_args(&v.custom_args));
            push(&mut a, &["-o", &tv]);
            let lbl = if vs { format!("Codifica video ({}, VapourSynth)", v.encoder) } else { format!("Codifica video ({}, filtri CPU)", v.encoder) };
            plan.steps.push(Step { label: lbl, cmd: dec, pipe_into: Some(Cmd { program: tool, args: a, env: vec![] }), duration: dur, frames, weight: 0.9, par: 0, group: 0 });
            let se = tracks_extract_step(p, &ffmpeg, &tmp);
            if let Some((st, _)) = &se {
                plan.steps.push(st.clone());
            }
            let (mut m, w) = mux_step(p, &ffmpeg, &tv, None, dur, se.as_ref().map(|x| x.1.as_str()));
            m.weight = 0.1;
            plan.steps.push(m);
            plan.warnings.extend(w);
        } else if p.safe_mux || s.nvenc_safe_mode {
            // modalità sicura: l'encoder GPU fa solo il video; audio, sottotitoli e capitoli li gestisce ffmpeg
            let tv = tmp.join("video.mkv").display().to_string();
            let mut a: Vec<String> = Vec::new();
            push(&mut a, &[if v.hw_decode { "--avhw" } else { "--avsw" }, "-i", &p.source]);
            if p.trim_start > 0.0 {
                push(&mut a, &["--seek", &util::fmt_time(p.trim_start)]);
            }
            if p.frames_limit > 0 {
                push(&mut a, &["--frames", &p.frames_limit.to_string()]);
            } else if p.trim_end > 0.0 {
                push(&mut a, &["--seekto", &util::fmt_time(p.trim_end)]);
            }
            a.extend(rigaya_encode_args(p, false));
            a.extend(rigaya_vpp(p));
            a.extend(opt_cli(v, false));
            a.extend(split_args(&v.custom_args));
            push(&mut a, &["-o", &tv]);
            let label = match v.encoder.as_str() {
                "nvencc" => "Codifica NVIDIA NVEnc (GPU) — solo video, modalità sicura",
                "qsvencc" => "Codifica Intel QuickSync (GPU) — solo video, modalità sicura",
                _ => "Codifica AMD VCE/AMF (GPU) — solo video, modalità sicura",
            };
            plan.steps.push(Step { label: label.into(), cmd: Cmd { program: tool, args: a, env: vec![] }, pipe_into: None, duration: dur, frames, weight: 0.88, par: 0, group: 0 });
            let se = tracks_extract_step(p, &ffmpeg, &tmp);
            if let Some((st, _)) = &se {
                plan.steps.push(st.clone());
            }
            let (mut m, w) = mux_step(p, &ffmpeg, &tv, None, dur, se.as_ref().map(|x| x.1.as_str()));
            m.label = "Audio, sottotitoli e capitoli (ffmpeg) + mux finale".into();
            m.weight = 0.12;
            plan.steps.push(m);
            plan.warnings.extend(w);
        } else {
            let direct_out = if has_externals(p) {
                tmp.join(format!("rigaya.{}", container_ext(&p.container))).display().to_string()
            } else {
                p.output.clone()
            };
            let mut a: Vec<String> = Vec::new();
            push(&mut a, &[if v.hw_decode { "--avhw" } else { "--avsw" }, "-i", &p.source]);
            if p.audio.iter().any(|t| t.enabled && t.external_path.is_empty()) || p.subtitles.iter().any(|t| t.enabled && t.external_path.is_empty()) {
                // all'apertura NVEncC legge solo i primi secondi per trovare le tracce: alcuni file hanno una
                // traccia (es. l'audio italiano) che inizia più avanti e verrebbe persa ("failed to find stream in preread")
                push(&mut a, &["--input-analyze", "30", "--input-probesize", "300000000"]);
            }
            if p.trim_start > 0.0 {
                push(&mut a, &["--seek", &util::fmt_time(p.trim_start)]);
            }
            if p.frames_limit > 0 {
                // chunk: numero esatto di fotogrammi, così i pezzi combaciano senza doppioni né buchi
                push(&mut a, &["--frames", &p.frames_limit.to_string()]);
            } else if p.trim_end > 0.0 {
                push(&mut a, &["--seekto", &util::fmt_time(p.trim_end)]);
            }
            a.extend(rigaya_encode_args(p, false));
            a.extend(rigaya_vpp(p));
            let mut w = Vec::new();
            a.extend(rigaya_tracks(p, &mut w));
            plan.warnings.extend(w);
            a.extend(opt_cli(v, false));
            a.extend(split_args(&v.custom_args));
            push(&mut a, &["-o", &direct_out]);
            let label = match v.encoder.as_str() {
                "nvencc" => "Codifica NVIDIA NVEnc (GPU)",
                "qsvencc" => "Codifica Intel QuickSync (GPU)",
                _ => "Codifica AMD VCE/AMF (GPU)",
            };
            plan.steps.push(Step { label: label.into(), cmd: Cmd { program: tool, args: a, env: vec![] }, pipe_into: None, duration: dur, frames, weight: 0.92, par: 0, group: 0 });
            if has_externals(p) {
                let mut m = ff_base();
                push(&mut m, &["-i", &direct_out]);
                let tr = build_tracks(p, None, 1, false, None);
                m.extend(tr.inputs);
                push(&mut m, &["-map", "0", "-c", "copy"]);
                m.extend(tr.outputs);
                m.push(p.output.clone());
                plan.warnings.extend(tr.warnings);
                plan.steps.push(Step { label: "Aggiunta tracce esterne".into(), cmd: Cmd { program: ffmpeg.clone(), args: m, env: vec![] }, pipe_into: None, duration: dur, frames: 0, weight: 0.08, par: 0, group: 0 });
            }
        }
    } else if v.is_cli() {
        let tool = tool_str(s, v.encoder.as_str())?;
        let ext = match v.encoder.as_str() {
            "x264" => "mkv",
            "x265" => "hevc",
            _ => "ivf",
        };
        let tv = tmp.join(format!("video.{ext}")).display().to_string();
        let stats = tmp.join("stats.log").display().to_string();
        let two = v.rate == "twopass" && v.encoder != "svtav1";
        let extra = if v.encoder == "x265" { dynmeta(p, s, &ffmpeg, &tmp, &mut plan, true) } else { vec![] };
        let lbl = if vs { " + VapourSynth" } else { "" };
        if two {
            let c1 = x26x_cmd(p, &tool, util::null_device(), Some((1, &stats)), &extra);
            let d1 = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
            plan.steps.push(Step { label: format!("{}{} — passaggio 1/2", v.encoder, lbl), cmd: d1, pipe_into: Some(c1), duration: dur, frames, weight: 0.4, par: 0, group: 0 });
            let c2 = x26x_cmd(p, &tool, &tv, Some((2, &stats)), &extra);
            let d2 = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
            plan.steps.push(Step { label: format!("{}{} — passaggio 2/2", v.encoder, lbl), cmd: d2, pipe_into: Some(c2), duration: dur, frames, weight: 0.5, par: 0, group: 0 });
        } else {
            let c = if v.encoder == "svtav1" { svt_cmd(p, &tool, &tv) } else { x26x_cmd(p, &tool, &tv, None, &extra) };
            let d = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
            plan.steps.push(Step { label: format!("Codifica video ({}{})", v.encoder, lbl), cmd: d, pipe_into: Some(c), duration: dur, frames, weight: 0.9, par: 0, group: 0 });
        }
        // L'HEVC grezzo non ha timestamp: va incapsulato prima del mux finale
        let mut video_in = tv.clone();
        if ext == "hevc" {
            let (st, out) = wrap_raw_step(s, &ffmpeg, &tv, &tmp, p);
            plan.steps.push(st);
            video_in = out;
        }
        let se = tracks_extract_step(p, &ffmpeg, &tmp);
        if let Some((st, _)) = &se {
            plan.steps.push(st.clone());
        }
        let (mut m, w) = mux_step(p, &ffmpeg, &video_in, None, dur, se.as_ref().map(|x| x.1.as_str()));
        m.weight = 0.08;
        plan.steps.push(m);
        plan.warnings.extend(w);
    } else if vs {
        // VapourSynth → encoder di ffmpeg (solo video) → mux
        let two = v.rate == "twopass" && matches!(v.encoder.as_str(), "ffmpeg_x264" | "ffmpeg_x265" | "ffmpeg_vp9");
        let passlog = tmp.join("ffpass").display().to_string();
        let tv = tmp.join("video.mkv").display().to_string();
        let enc = |pass: Option<(u8, &str)>, out: &str| -> Cmd {
            let mut a = ff_base();
            push(&mut a, &["-f", "yuv4mpegpipe", "-i", "-", "-map", "0:v:0"]);
            a.extend(ff_video_codec(p, pass));
            a.push("-an".into());
            if out == util::null_device() {
                push(&mut a, &["-f", "null"]);
            }
            a.push(out.into());
            Cmd { program: ffmpeg.clone(), args: a, env: vec![] }
        };
        if two {
            let d1 = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
            plan.steps.push(Step { label: "VapourSynth → video, passaggio 1/2".into(), cmd: d1, pipe_into: Some(enc(Some((1, &passlog)), util::null_device())), duration: dur, frames, weight: 0.45, par: 0, group: 0 });
        }
        let d = decode_cmd(p, s, &ffmpeg, &mut plan, &tmp)?;
        plan.steps.push(Step {
            label: format!("VapourSynth → {}", v.encoder.trim_start_matches("ffmpeg_")),
            cmd: d,
            pipe_into: Some(enc(if two { Some((2, &passlog)) } else { None }, &tv)),
            duration: dur,
            frames,
            weight: if two { 0.45 } else { 0.9 },
            par: 0,
            group: 0,
        });
        let se = tracks_extract_step(p, &ffmpeg, &tmp);
        if let Some((st, _)) = &se {
            plan.steps.push(st.clone());
        }
        let (mut m, w) = mux_step(p, &ffmpeg, &tv, None, dur, se.as_ref().map(|x| x.1.as_str()));
        m.weight = 0.08;
        plan.steps.push(m);
        plan.warnings.extend(w);
    } else {
        // Tutto in ffmpeg (software, NVENC/QSV/AMF via ffmpeg, copia)
        let two = v.rate == "twopass" && matches!(v.encoder.as_str(), "ffmpeg_x264" | "ffmpeg_x265" | "ffmpeg_vp9");
        let passlog = tmp.join("ffpass").display().to_string();
        let vidx = p.media.as_ref().and_then(|m| m.main_video()).map(|x| x.index).unwrap_or(0);
        let chain = if v.is_copy() { vec![] } else { sw_filter_chain(p, false) };
        let hw = v.hw_decode && !v.is_copy();
        let mk_video = |pass: Option<(u8, &str)>| -> Vec<String> {
            let mut a = Vec::new();
            push(&mut a, &["-map", &format!("0:{}", vidx)]);
            if !chain.is_empty() {
                push(&mut a, &["-vf", &chain.join(",")]);
            }
            a.extend(ff_video_codec(p, pass));
            if p.frames_limit > 0 {
                push(&mut a, &["-frames:v", &p.frames_limit.to_string()]);
            }
            a
        };
        if two {
            let mut a = ff_base();
            a.extend(source_input_opts(p, hw));
            push(&mut a, &["-i", &p.source]);
            a.extend(mk_video(Some((1, &passlog))));
            push(&mut a, &["-an", "-sn", "-f", "null", util::null_device()]);
            plan.steps.push(Step { label: "Video — passaggio 1/2".into(), cmd: Cmd { program: ffmpeg.clone(), args: a, env: vec![] }, pipe_into: None, duration: dur, frames, weight: 0.45, par: 0, group: 0 });
        }
        let mut a = ff_base();
        a.extend(source_input_opts(p, hw));
        push(&mut a, &["-i", &p.source]);
        let tracks = build_tracks(p, Some(0), 1, true, None);
        a.extend(tracks.inputs);
        a.extend(mk_video(if two { Some((2, &passlog)) } else { None }));
        a.extend(tracks.outputs);
        a.extend(drop_before_start(p));
        a.push(p.output.clone());
        plan.warnings.extend(tracks.warnings);
        let label = if v.is_copy() {
            "Remux (copia video)".to_string()
        } else if two {
            "Video — passaggio 2/2 + audio + mux".to_string()
        } else {
            format!("Codifica {} + audio + mux", v.encoder.trim_start_matches("ffmpeg_"))
        };
        plan.steps.push(Step { label, cmd: Cmd { program: ffmpeg.clone(), args: a, env: vec![] }, pipe_into: None, duration: dur, frames, weight: if two { 0.55 } else { 1.0 }, par: 0, group: 0 });
    }
    normalize_weights(&mut plan);
    let mut seen = std::collections::HashSet::new();
    plan.warnings.retain(|w| seen.insert(w.clone()));
    Ok(plan)
}

/// Comando per l'anteprima di un fotogramma (JPEG su stdout).
pub fn preview_args(p: &Project, t: f64, filtered: bool, tonemap_hdr: bool, max_width: u32) -> Vec<String> {
    let mut a = sv(&["-hide_banner", "-nostdin", "-loglevel", "error"]);
    push(&mut a, &["-ss", &format!("{:.3}", t), "-i", &p.source]);
    let vidx = p.media.as_ref().and_then(|m| m.main_video()).map(|x| x.index).unwrap_or(0);
    push(&mut a, &["-map", &format!("0:{}", vidx), "-frames:v", "1"]);
    let mut chain: Vec<String> = if filtered { sw_filter_chain(p, true) } else { vec![] };
    let already_tm = filtered && p.filters.tonemap;
    if tonemap_hdr && source_is_hdr(p) && !already_tm {
        let tm = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p".to_string();
        let pos = chain.iter().position(|c| c.starts_with("crop=")).map(|i| i + 1).unwrap_or(0);
        chain.insert(pos, tm);
    }
    if max_width > 0 {
        chain.push(format!("scale='min(iw,{max_width})':-2:flags=bilinear"));
    }
    chain.push("format=yuvj420p".into());
    push(&mut a, &["-vf", &chain.join(",")]);
    push(&mut a, &["-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "3", "-"]);
    a
}
