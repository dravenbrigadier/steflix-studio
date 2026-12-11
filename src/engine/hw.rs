//! Rilevamento delle GPU e degli encoder hardware realmente funzionanti.

use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct HwEncoder {
    /// es. "hevc_nvenc"
    pub name: String,
    /// nvidia | intel | amd
    pub vendor: String,
    pub codec: String,
    /// compilato in ffmpeg
    pub listed: bool,
    /// test di codifica reale riuscito
    pub working: bool,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct HwReport {
    pub gpus: Vec<String>,
    pub ffmpeg_hwaccels: Vec<String>,
    pub encoders: Vec<HwEncoder>,
    /// Output di NVEncC/QSVEncC/VCEEncC --check-hw
    pub rigaya: Vec<(String, String)>,
    /// Suggerimento sull'encoder migliore disponibile
    pub suggestion: String,
}

const CANDIDATES: &[(&str, &str, &str)] = &[
    ("h264_nvenc", "nvidia", "h264"),
    ("hevc_nvenc", "nvidia", "hevc"),
    ("av1_nvenc", "nvidia", "av1"),
    ("h264_qsv", "intel", "h264"),
    ("hevc_qsv", "intel", "hevc"),
    ("av1_qsv", "intel", "av1"),
    ("vp9_qsv", "intel", "vp9"),
    ("h264_amf", "amd", "h264"),
    ("hevc_amf", "amd", "hevc"),
    ("av1_amf", "amd", "av1"),
];

fn gpu_names() -> Vec<String> {
    let mut out = Vec::new();
    if cfg!(windows) {
        let ps = std::path::PathBuf::from("powershell");
        if let Ok((o, _, _)) = util::run_capture(
            &ps,
            &["-NoProfile", "-Command", "Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name + ' — driver ' + $_.DriverVersion }"],
        ) {
            out.extend(o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()));
        }
    } else if let Ok((o, _, _)) = util::run_capture(std::path::Path::new("sh"), &["-c", "lspci 2>/dev/null | grep -Ei 'vga|3d|display'"]) {
        out.extend(o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()));
    }
    if let Ok((o, _, ok)) = util::run_capture(std::path::Path::new("nvidia-smi"), &["--query-gpu=name,driver_version,memory.total", "--format=csv,noheader"]) {
        if ok {
            for l in o.lines().filter(|l| !l.trim().is_empty()) {
                out.push(format!("NVIDIA (nvidia-smi): {}", l.trim()));
            }
        }
    }
    out
}

pub fn detect(settings: &Settings) -> HwReport {
    let mut rep = HwReport::default();
    let gpu_thread = std::thread::spawn(gpu_names);

    // Tool rigaya in parallelo
    let rig_threads: Vec<_> = ["nvencc", "qsvencc", "vceencc"]
        .iter()
        .filter_map(|id| tools::resolve(settings, id).map(|p| (id.to_string(), p)))
        .map(|(id, p)| {
            std::thread::spawn(move || {
                let r = util::run_capture(&p, &["--check-hw"]).map(|(o, e, _)| format!("{}{}", o, e)).unwrap_or_else(|e| e);
                (id, r.trim().chars().take(4000).collect::<String>())
            })
        })
        .collect();

    if let Some(ff) = tools::resolve(settings, "ffmpeg") {
        if let Ok((o, _, _)) = util::run_capture(&ff, &["-hide_banner", "-hwaccels"]) {
            rep.ffmpeg_hwaccels = o.lines().skip(1).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        }
        let listed = util::run_capture(&ff, &["-hide_banner", "-encoders"]).map(|(o, _, _)| o).unwrap_or_default();
        let tests: Vec<_> = CANDIDATES
            .iter()
            .map(|(name, vendor, codec)| {
                let ff = ff.clone();
                let is_listed = listed.contains(&format!(" {name} "));
                std::thread::spawn(move || {
                    let mut e = HwEncoder { name: name.to_string(), vendor: vendor.to_string(), codec: codec.to_string(), listed: is_listed, ..Default::default() };
                    if is_listed {
                        let pix = if name.ends_with("_qsv") { "nv12" } else { "yuv420p" };
                        let args = [
                            "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=320x240:r=25:d=0.4",
                            "-pix_fmt", pix, "-c:v", name, "-f", "null", "-",
                        ];
                        match util::run_capture(&ff, &args) {
                            Ok((_, err, ok)) => {
                                e.working = ok;
                                if !ok {
                                    e.error = err.lines().last().unwrap_or("").trim().chars().take(200).collect();
                                }
                            }
                            Err(x) => e.error = x,
                        }
                    }
                    e
                })
            })
            .collect();
        rep.encoders = tests.into_iter().filter_map(|t| t.join().ok()).collect();
    }
    rep.gpus = gpu_thread.join().unwrap_or_default();
    rep.rigaya = rig_threads.into_iter().filter_map(|t| t.join().ok()).collect();

    let works = |n: &str| rep.encoders.iter().any(|e| e.name == n && e.working);
    let rig_ok = |id: &str| rep.rigaya.iter().any(|(i, o)| i == id && !o.to_lowercase().contains("error") && !o.is_empty());
    rep.suggestion = if rig_ok("nvencc") {
        "NVEncC (NVIDIA): massima qualità/velocità con filtri CUDA e HDR/Dolby Vision passthrough".into()
    } else if works("av1_nvenc") {
        "ffmpeg NVENC AV1 (GPU NVIDIA RTX 40/50)".into()
    } else if works("hevc_nvenc") {
        "ffmpeg NVENC HEVC 10-bit".into()
    } else if rig_ok("qsvencc") {
        "QSVEncC (Intel Quick Sync)".into()
    } else if works("av1_qsv") || works("hevc_qsv") {
        "ffmpeg Quick Sync (Intel)".into()
    } else if rig_ok("vceencc") {
        "VCEEncC (AMD AMF)".into()
    } else if works("hevc_amf") {
        "ffmpeg AMF (AMD)".into()
    } else {
        "Nessun encoder hardware funzionante: usa x265 / SVT-AV1 software".into()
    };
    rep
}
