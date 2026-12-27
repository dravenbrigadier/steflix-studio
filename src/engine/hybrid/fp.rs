//! Impronte video: ogni fotogramma ridotto a una piccola immagine in scala di grigi (FW × FH).
//!
//! L'estrazione è fatta in **una sola passata** con ffmpeg e timestamp passanti (`-fps_mode passthrough`; il vecchio -vsync non esiste più da ffmpeg 9):
//! niente salti con `-ss` a pezzi, che con molti formati duplicano il primo fotogramma di ogni pezzo e
//! spostano di uno la numerazione (esperienza di Latitudine Zero).

use super::super::util;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Dimensione delle impronte (proporzione ~2.4:1, adatta anche ad altri formati dopo il ritaglio delle bande)
pub const FW: usize = 96;
pub const FH: usize = 40;
pub const FS: usize = FW * FH;

/// Sequenza di impronte di un file
#[derive(Clone, Default)]
pub struct Frames {
    pub data: Vec<u8>,
    pub count: usize,
}

impl Frames {
    #[inline]
    pub fn frame(&self, i: usize) -> &[u8] {
        &self.data[i * FS..(i + 1) * FS]
    }
    pub fn from_raw(data: Vec<u8>) -> Frames {
        let count = data.len() / FS;
        let mut data = data;
        data.truncate(count * FS);
        Frames { data, count }
    }
    /// Deviazione standard della luminosità (per riconoscere fotogrammi neri o quasi uniformi)
    pub fn sd(&self, i: usize) -> f32 {
        let f = self.frame(i);
        let n = f.len() as f32;
        let m = f.iter().map(|&v| v as f32).sum::<f32>() / n;
        (f.iter().map(|&v| (v as f32 - m).powi(2)).sum::<f32>() / n).sqrt()
    }
}

/// Ritaglio (bande nere) in pixel del file originale
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Estrae le impronte di tutto il video. `expected` serve solo per l'avanzamento (0 = sconosciuto).
pub fn extract(
    ffmpeg: &Path,
    path: &str,
    crop: Crop,
    expected: usize,
    cancel: &AtomicBool,
    progress: &dyn Fn(f64),
) -> Result<Frames, String> {
    let vf = format!(
        "crop={}:{}:{}:{},scale={}:{}:flags=area,format=gray",
        crop.w, crop.h, crop.x, crop.y, FW, FH
    );
    let mut cmd = std::process::Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-threads", "0", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-an", "-sn", "-dn", "-fps_mode", "passthrough", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "gray", "-"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    util::prepare_command(&mut cmd, "below_normal");
    let mut child = cmd.spawn().map_err(|e| format!("ffmpeg non avviabile: {e}"))?;
    let mut out = child.stdout.take().ok_or("ffmpeg: nessuna uscita")?;
    let mut err = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    let mut data: Vec<u8> = Vec::with_capacity(expected.max(1000) * FS + FS);
    let mut buf = vec![0u8; FS * 256];
    let mut last = 0usize;
    loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            return Err("Annullato".into());
        }
        let n = out.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        let frames = data.len() / FS;
        if expected > 0 && frames - last >= 2000 {
            last = frames;
            progress((frames as f64 / expected as f64).min(1.0));
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let log = err_thread.join().unwrap_or_default();
    let fr = Frames::from_raw(data);
    if fr.count == 0 {
        return Err(format!("Decodifica del video non riuscita ({}): {}", path, log.trim()));
    }
    if !status.success() && fr.count < 100 {
        return Err(format!("ffmpeg si è fermato: {}", log.trim()));
    }
    progress(1.0);
    Ok(fr)
}

/// Salva/legge le impronte in cache (evita di ridecodificare il film se si ripete l'analisi)
pub fn save(path: &Path, f: &Frames) -> Result<(), String> {
    std::fs::write(path, &f.data).map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> Option<Frames> {
    let d = std::fs::read(path).ok()?;
    if d.len() < FS * 100 {
        return None;
    }
    Some(Frames::from_raw(d))
}
