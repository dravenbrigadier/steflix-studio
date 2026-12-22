//! Sincronizzazione dell'audio della guida, misurata sull'audio della versione HD.
//!
//! L'audio della versione HD è a tempo con le sue immagini. Nei tratti dove il montaggio usa la versione HD,
//! si sa quale istante HD corrisponde a ogni istante del film finale; musica ed effetti sonori sono gli stessi
//! anche se il doppiaggio è in un'altra lingua. Si confrontano gli attacchi dei suoni (transienti) dei due
//! audio: lo spostamento che li fa coincidere meglio è il ritardo da correggere.
//! Non serve l'IA: è una correlazione su qualche milione di campioni, pochi secondi di calcolo.

use super::feat::par_map;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Campioni al secondo dell'audio analizzato e passo dell'inviluppo (5 ms)
const SR: usize = 8000;
const HOP: usize = 40;
const ENV_HZ: f64 = (SR / HOP) as f64;
/// Ricerca entro ±2 s
const MAX_LAG: i64 = 400;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SyncResult {
    /// Posizione tra le tracce audio della guida
    pub order: u32,
    /// Ritardo da applicare in ms (negativo = anticipare l'audio)
    pub delay_ms: i64,
    /// Affidabilità 0–100
    pub confidence: f64,
    /// alta | media | bassa
    pub level: String,
    /// Ritardo misurato nella prima e nella seconda metà del film (se differiscono, l'audio "scivola")
    pub delay_first_ms: i64,
    pub delay_second_ms: i64,
    /// Tratti usati e quanti di questi concordano con il valore trovato (±40 ms)
    pub segments: usize,
    pub agreeing: usize,
    /// Minuti di audio confrontati
    pub minutes: f64,
    pub note: String,
}

/// Audio mono 8 kHz di una traccia
pub fn read_audio(ffmpeg: &Path, path: &str, order: u32) -> Result<Vec<i16>, String> {
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(), "-loglevel".into(), "error".into(),
        "-i".into(), path.into(), "-map".into(), format!("0:a:{order}"), "-vn".into(), "-sn".into(),
        "-ac".into(), "1".into(), "-ar".into(), SR.to_string(), "-f".into(), "s16le".into(), "-".into(),
    ];
    let (o, e, ok) = super::util::run_capture_bytes(ffmpeg, &args)?;
    if !ok && o.is_empty() {
        return Err(format!("Audio non leggibile ({}): {}", Path::new(path).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default(), e.trim()));
    }
    Ok(o.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect())
}

/// FFT reale-complessa in place (radice 2)
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f32).cos(), (ang * k as f32).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

/// Inviluppo degli attacchi (flusso spettrale): quanto crescono le varie bande di frequenza ogni 5 ms.
/// Funziona per bande, così un colpo, un passo o una nota si vedono anche sotto un dialogo diverso.
pub fn onset_envelope(x: &[i16]) -> Vec<f32> {
    const N: usize = 256;
    const BINS: usize = 116; // fino a ~3,6 kHz
    let n = x.len() / HOP;
    let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos()).collect();
    let chunk = 4096usize;
    let parts: Vec<Vec<f32>> = par_map(n.div_ceil(chunk), |c| {
        let (k0, k1) = (c * chunk, ((c + 1) * chunk).min(n));
        let mut prev = vec![0f32; BINS];
        let mut out = Vec::with_capacity(k1 - k0);
        let (mut re, mut im) = (vec![0f32; N], vec![0f32; N]);
        for k in k0.saturating_sub(1)..k1 {
            let c0 = (k * HOP + HOP / 2) as i64 - (N / 2) as i64;
            for i in 0..N {
                let p = c0 + i as i64;
                re[i] = if p >= 0 && (p as usize) < x.len() { x[p as usize] as f32 * win[i] } else { 0.0 };
                im[i] = 0.0;
            }
            fft(&mut re, &mut im);
            let mut flux = 0f32;
            for b in 1..BINS {
                let l = (1.0 + (re[b] * re[b] + im[b] * im[b]).sqrt() / 64.0).ln();
                flux += (l - prev[b]).max(0.0);
                prev[b] = l;
            }
            if k >= k0 {
                out.push(flux);
            }
        }
        out
    });
    let on: Vec<f32> = parts.into_iter().flatten().collect();
    // si toglie la media locale (≈ 0,5 s): restano gli attacchi netti
    let w = 50usize;
    let mut out = vec![0f32; n];
    let mut acc = 0f64;
    for k in 0..n {
        acc += on[k] as f64;
        if k >= 2 * w + 1 {
            acc -= on[k - 2 * w - 1] as f64;
        }
        if k >= w {
            let c = k - w;
            let cnt = (k + 1).min(2 * w + 1) as f64;
            out[c] = (on[c] as f64 - acc / cnt).max(0.0) as f32;
        }
    }
    out
}

/// Tratti del montaggio presi dalla versione HD, con la corrispondenza lineare tempo finale → tempo HD
fn hd_runs(j: &[i32], fps_out: f64, hd_fps: f64) -> Vec<(f64, f64, f64, f64)> {
    let mut out = Vec::new();
    let n = j.len();
    let mut t = 0;
    while t < n {
        if j[t] < 0 {
            t += 1;
            continue;
        }
        let mut u = t + 1;
        while u < n && j[u] >= 0 && (j[u] - j[u - 1]).abs() <= 3 && j[u] >= j[u - 1] {
            u += 1;
        }
        let len = u - t;
        if len as f64 / fps_out >= 8.0 {
            // regressione lineare: tempo HD = a + b · tempo finale
            let (mut sx, mut sy, mut sxx, mut sxy) = (0f64, 0f64, 0f64, 0f64);
            for k in t..u {
                let x = k as f64 / fps_out;
                let y = j[k] as f64 / hd_fps;
                sx += x;
                sy += y;
                sxx += x * x;
                sxy += x * y;
            }
            let m = len as f64;
            let b = (m * sxy - sx * sy) / (m * sxx - sx * sx).max(1e-9);
            let a = (sy - b * sx) / m;
            if (0.8..1.25).contains(&b) {
                out.push((t as f64 / fps_out, u as f64 / fps_out, a, b));
            }
        }
        t = u;
    }
    out
}

fn interp(e: &[f32], pos: f64) -> f32 {
    if pos < 0.0 {
        return 0.0;
    }
    let i = pos as usize;
    if i + 1 >= e.len() {
        return 0.0;
    }
    let f = (pos - i as f64) as f32;
    e[i] * (1.0 - f) + e[i + 1] * f
}

/// Correlazione normalizzata di un tratto per ogni spostamento
fn run_corr(g: &[f32], h: &[f32], run: (f64, f64, f64, f64)) -> Option<(Vec<f64>, usize)> {
    let (t0, t1, a, b) = run;
    let i0 = ((t0 + 1.0) * ENV_HZ) as i64;
    let i1 = ((t1 - 1.0) * ENV_HZ) as i64;
    if i1 - i0 < (5.0 * ENV_HZ) as i64 {
        return None;
    }
    let hv: Vec<f32> = (i0..i1).map(|i| interp(h, (a + b * (i as f64 / ENV_HZ)) * ENV_HZ)).collect();
    let hn: f64 = hv.iter().map(|v| (*v as f64).powi(2)).sum::<f64>().sqrt();
    if hn < 1e-6 {
        return None;
    }
    let mut c = vec![0f64; (2 * MAX_LAG + 1) as usize];
    for (li, lag) in (-MAX_LAG..=MAX_LAG).enumerate() {
        let (mut s, mut gn) = (0f64, 0f64);
        for (k, hvk) in hv.iter().enumerate() {
            let gi = i0 + k as i64 + lag;
            if gi < 0 || gi as usize >= g.len() {
                continue;
            }
            let gv = g[gi as usize] as f64;
            s += gv * *hvk as f64;
            gn += gv * gv;
        }
        c[li] = if gn > 1e-9 { s / (gn.sqrt() * hn) } else { 0.0 };
    }
    Some((c, hv.len()))
}

/// Picco con raffinamento parabolico (in passi di inviluppo) e la sua evidenza (z rispetto al resto)
fn peak(c: &[f64]) -> (f64, f64) {
    let (mut bi, mut bv) = (0usize, f64::MIN);
    for (i, v) in c.iter().enumerate() {
        if *v > bv {
            bv = *v;
            bi = i;
        }
    }
    let mut pos = bi as f64;
    if bi > 0 && bi + 1 < c.len() {
        let (l, m, r) = (c[bi - 1], c[bi], c[bi + 1]);
        let den = l - 2.0 * m + r;
        if den.abs() > 1e-12 {
            pos += (0.5 * (l - r) / den).clamp(-0.5, 0.5);
        }
    }
    let rest: Vec<f64> = c.iter().enumerate().filter(|(i, _)| (*i as i64 - bi as i64).abs() > 12).map(|(_, v)| *v).collect();
    let mean = rest.iter().sum::<f64>() / rest.len().max(1) as f64;
    let sd = (rest.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / rest.len().max(1) as f64).sqrt();
    (pos - MAX_LAG as f64, if sd > 1e-12 { (bv - mean) / sd } else { 0.0 })
}

fn lag_to_delay_ms(lag: f64) -> i64 {
    // audio della guida in ritardo di `lag` passi → va anticipato
    (-lag * 1000.0 / ENV_HZ).round() as i64
}

/// Misura dagli inviluppi già calcolati
pub fn measure_env(g: &[f32], h: &[f32], j: &[i32], fps_out: f64, hd_fps: f64, order: u32) -> SyncResult {
    let runs = hd_runs(j, fps_out, hd_fps);
    let rs: Vec<Option<(Vec<f64>, usize)>> = par_map(runs.len(), |k| run_corr(g, h, runs[k]));
    let total_t = j.len() as f64 / fps_out;
    let mut all = vec![0f64; (2 * MAX_LAG + 1) as usize];
    let mut first = all.clone();
    let mut second = all.clone();
    let mut per_run = Vec::new();
    let mut hops = 0usize;
    for (k, r) in rs.iter().enumerate() {
        if let Some((c, len)) = r {
            let w = (*len as f64).sqrt();
            let half = if (runs[k].0 + runs[k].1) / 2.0 < total_t / 2.0 { &mut first } else { &mut second };
            for i in 0..c.len() {
                all[i] += c[i] * w;
                half[i] += c[i] * w;
            }
            hops += len;
            if *len as f64 >= 20.0 * ENV_HZ {
                per_run.push(peak(c).0);
            }
        }
    }
    let mut res = SyncResult { order, segments: per_run.len(), minutes: hops as f64 / ENV_HZ / 60.0, ..Default::default() };
    if hops == 0 {
        res.level = "bassa".into();
        res.note = "Nessun tratto in comune abbastanza lungo per confrontare l'audio.".into();
        return res;
    }
    let (lag, z) = peak(&all);
    res.delay_ms = lag_to_delay_ms(lag);
    let half = |c: &[f64]| if c.iter().any(|v| *v != 0.0) { lag_to_delay_ms(peak(c).0) } else { res.delay_ms };
    res.delay_first_ms = half(&first);
    res.delay_second_ms = half(&second);
    res.agreeing = per_run.iter().filter(|l| ((*l - lag) * 1000.0 / ENV_HZ).abs() <= 40.0).count();
    let agree = if res.segments > 0 { res.agreeing as f64 / res.segments as f64 } else { 0.5 };
    res.confidence = ((z / 12.0).min(1.0) * 70.0 + agree * 30.0).clamp(0.0, 100.0).round();
    res.level = if res.confidence >= 70.0 { "alta" } else if res.confidence >= 45.0 { "media" } else { "bassa" }.into();
    if (res.delay_first_ms - res.delay_second_ms).abs() > 80 && res.confidence >= 45.0 {
        res.note = format!(
            "Il ritardo cambia lungo il film ({} ms nella prima metà, {} ms nella seconda): l'audio della guida potrebbe avere una velocità leggermente diversa.",
            res.delay_first_ms, res.delay_second_ms
        );
    } else if res.level == "bassa" {
        res.note = "Musica ed effetti delle due versioni si somigliano poco: valore incerto, controlla con la prova A/B.".into();
    }
    res
}

pub fn save_j(path: &Path, j: &[i32]) -> Result<(), String> {
    let mut b = Vec::with_capacity(j.len() * 4);
    for v in j {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| e.to_string())
}

pub fn load_j(path: &Path) -> Option<Vec<i32>> {
    let b = std::fs::read(path).ok()?;
    Some(b.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audio sintetico: colpi casuali + rumore; la guida è un'altra "lingua" (colpi in più) e in ritardo
    #[test]
    fn ritardo_ritrovato() {
        let secs = 240usize;
        let mut seed = 12345u64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 10000) as f64 / 10000.0
        };
        let n = secs * SR;
        let mut hd = vec![0f64; n];
        let mut events = Vec::new();
        let mut t = 0.3;
        while t < secs as f64 - 1.0 {
            events.push(t);
            t += 0.2 + rnd() * 0.9;
        }
        let hit = |v: &mut Vec<f64>, at: f64, amp: f64| {
            let s0 = (at * SR as f64) as usize;
            for k in 0..800 {
                if s0 + k < v.len() {
                    v[s0 + k] += amp * (-(k as f64) / 150.0).exp() * ((k as f64) * 1.7).sin();
                }
            }
        };
        for e in &events {
            hit(&mut hd, *e, 8000.0);
        }
        // guida: stessi effetti spostati di +0,26 s, più "parlato" diverso
        let delay = 0.26;
        let mut gd = vec![0f64; n];
        for e in &events {
            hit(&mut gd, e + delay, 6000.0);
        }
        let mut t = 0.1;
        while t < secs as f64 - 1.0 {
            hit(&mut gd, t, 3000.0);
            t += 0.15 + rnd() * 0.6;
        }
        let q = |v: &[f64], r: &mut dyn FnMut() -> f64| v.iter().map(|x| (x + (r() - 0.5) * 400.0).clamp(-32000.0, 32000.0) as i16).collect::<Vec<i16>>();
        let hd16 = q(&hd, &mut rnd);
        let gd16 = q(&gd, &mut rnd);
        let (ge, he) = (onset_envelope(&gd16), onset_envelope(&hd16));
        // montaggio: tutto HD a 25 fps, HD a 25 fps
        let fps = 25.0;
        let j: Vec<i32> = (0..(secs as f64 * fps) as i32).map(|k| if (k / 500) % 3 == 2 { -1 } else { k }).collect();
        let r = measure_env(&ge, &he, &j, fps, fps, 0);
        assert!((r.delay_ms + 260).abs() <= 10, "{r:?}");
        assert_eq!(r.level, "alta", "{r:?}");
    }
}
