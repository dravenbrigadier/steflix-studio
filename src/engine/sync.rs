//! Sincronizzazione automatica dell'audio (Multiplexer).
//!
//! Confronta una traccia audio da allineare (es. l'italiano preso da un'altra fonte) con una traccia di
//! riferimento (l'audio del file da cui si prende il video). Non si basa sul parlato, che cambia da una lingua
//! all'altra, ma sugli attacchi sonori di musica ed effetti, che nei doppiaggi restano identici:
//! 1. da entrambe le tracce si decodificano tre finestre (inizio, metà, fine del film) a 8 kHz mono;
//! 2. di ogni finestra si calcola l'"inviluppo degli attacchi" (dove il suono cresce bruscamente), 250 valori al secondo;
//! 3. la correlazione (con FFT) trova di quanto va spostata la traccia; se le tre finestre danno spostamenti
//!    diversi, la traccia scorre a un'altra velocità (es. fonte PAL a 25 fps) e serve anche il ridimensionamento.
//!
//! Il risultato è nel formato di mkvmerge `--sync`: ritardo in ms e fattore o/p.

use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Campionamento usato per l'analisi e passo dell'inviluppo (32 campioni = 4 ms)
const RATE: usize = 8000;
const HOP: usize = 32;
const FPS: f64 = RATE as f64 / HOP as f64;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SyncPoint {
    /// Istante nel riferimento (s)
    pub at: f64,
    /// Spostamento trovato in quel punto (ms): positivo = nella traccia da allineare l'evento arriva dopo
    pub offset_ms: f64,
    /// Somiglianza 0–1 nel punto
    pub score: f64,
    pub ok: bool,
    /// uso interno: termine noto della retta tempo_traccia = velocità × tempo_riferimento + b (ms)
    pub b_ms: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SyncResult {
    /// Valori da usare in mkvmerge --sync
    pub delay_ms: i64,
    /// "" = nessuno, altrimenti "o/p" (es. "25025/24000")
    pub stretch: String,
    /// Velocità relativa trovata (1 = stessa velocità)
    pub speed: f64,
    /// 0–1
    pub confidence: f64,
    /// alta | media | bassa
    pub level: String,
    pub points: Vec<SyncPoint>,
    pub note: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SyncProgress {
    pub percent: f64,
    pub message: String,
}

/// Una traccia da analizzare: file e posizione tra le tracce audio del file (0, 1, …), durata del file
#[derive(Deserialize, Clone, Debug)]
pub struct SyncTrack {
    pub path: String,
    pub audio_index: usize,
    pub duration: f64,
}

// ───────────────────────────── decodifica ─────────────────────────────

fn decode(ffmpeg: &Path, t: &SyncTrack, start: f64, len: f64) -> Result<Vec<f32>, String> {
    let mut cmd = std::process::Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-loglevel", "error", "-ss"])
        .arg(format!("{:.3}", start.max(0.0)))
        .args(["-t"])
        .arg(format!("{:.3}", len))
        .arg("-i")
        .arg(&t.path)
        .args(["-map"])
        .arg(format!("0:a:{}", t.audio_index))
        .args(["-vn", "-sn", "-dn", "-ac", "1", "-ar", &RATE.to_string(), "-af", "highpass=f=60,lowpass=f=3400", "-f", "s16le", "-acodec", "pcm_s16le", "-"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    util::prepare_command(&mut cmd, "below_normal");
    let out = cmd.output().map_err(|e| format!("ffmpeg non avviabile: {e}"))?;
    if !out.status.success() && out.stdout.is_empty() {
        return Err(format!("Decodifica dell'audio non riuscita: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect())
}

/// Inviluppo degli attacchi: energia in dB ogni 4 ms, solo le salite, normalizzato
fn onset_envelope(pcm: &[f32]) -> Vec<f64> {
    let n = pcm.len() / HOP;
    let mut e = Vec::with_capacity(n);
    for i in 0..n {
        let fr = &pcm[i * HOP..(i + 1) * HOP];
        let p: f64 = fr.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / HOP as f64;
        e.push(10.0 * (p + 1e-9).log10());
    }
    // salite rispetto a un breve passato (16 ms), così conta l'attacco e non il livello
    let mut on = vec![0.0; n];
    for i in 4..n {
        let prev = (e[i - 1] + e[i - 2] + e[i - 3] + e[i - 4]) / 4.0;
        on[i] = (e[i] - prev).max(0.0);
    }
    // toglie la media locale (~1 s) e normalizza
    let w = 250usize;
    let mut out = vec![0.0; n];
    let mut acc = 0.0;
    for i in 0..n {
        acc += on[i];
        if i >= w {
            acc -= on[i - w];
        }
        let m = acc / (i.min(w - 1) + 1) as f64;
        out[i] = on[i] - m;
    }
    let mean = out.iter().sum::<f64>() / n.max(1) as f64;
    let sd = (out.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n.max(1) as f64).sqrt().max(1e-9);
    out.iter().map(|x| (x - mean) / sd).collect()
}

/// Ricampiona un inviluppo: il campione k dell'uscita è l'ingresso alla posizione k * factor
fn resample(v: &[f64], factor: f64) -> Vec<f64> {
    if (factor - 1.0).abs() < 1e-9 {
        return v.to_vec();
    }
    let n = ((v.len() as f64 - 1.0) / factor).floor().max(0.0) as usize;
    (0..n)
        .map(|k| {
            let x = k as f64 * factor;
            let i = x.floor() as usize;
            let f = x - i as f64;
            if i + 1 < v.len() {
                v[i] * (1.0 - f) + v[i + 1] * f
            } else {
                v[v.len() - 1]
            }
        })
        .collect()
}

// ───────────────────────────── FFT e correlazione ─────────────────────────────

fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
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
        let ang = 2.0 * std::f64::consts::PI / len as f64 * if inverse { 1.0 } else { -1.0 };
        let (wr, wi) = (ang.cos(), ang.sin());
        let mut i = 0;
        while i < n {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (ur, ui) = (re[i + k], im[i + k]);
                let (xr, xi) = (re[i + k + len / 2], im[i + k + len / 2]);
                let (vr, vi) = (xr * cr - xi * ci, xr * ci + xi * cr);
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        for k in 0..n {
            re[k] /= n as f64;
            im[k] /= n as f64;
        }
    }
}

/// Miglior spostamento L (in passi) tale che a[i] ≈ b[i + L], con L tra 0 e b.len() - a.len().
/// Restituisce (L, correlazione di Pearson nel punto, rapporto con il secondo picco lontano).
fn best_lag(a: &[f64], b: &[f64]) -> Option<(usize, f64, f64)> {
    if a.len() < 100 || b.len() <= a.len() {
        return None;
    }
    let n = (a.len() + b.len()).next_power_of_two();
    let (mut ar, mut ai) = (vec![0.0; n], vec![0.0; n]);
    let (mut br, mut bi) = (vec![0.0; n], vec![0.0; n]);
    ar[..a.len()].copy_from_slice(a);
    br[..b.len()].copy_from_slice(b);
    fft(&mut ar, &mut ai, false);
    fft(&mut br, &mut bi, false);
    // correlazione: B · conj(A)
    let (mut cr, mut ci) = (vec![0.0; n], vec![0.0; n]);
    for k in 0..n {
        cr[k] = br[k] * ar[k] + bi[k] * ai[k];
        ci[k] = bi[k] * ar[k] - br[k] * ai[k];
    }
    fft(&mut cr, &mut ci, true);
    let max_lag = b.len() - a.len();
    let mut best = (0usize, f64::MIN);
    for l in 0..=max_lag {
        if cr[l] > best.1 {
            best = (l, cr[l]);
        }
    }
    // secondo picco ad almeno 0,4 s dal primo
    let guard = (0.4 * FPS) as usize;
    let mut second = f64::MIN;
    for l in 0..=max_lag {
        if (l as i64 - best.0 as i64).unsigned_abs() as usize > guard && cr[l] > second {
            second = cr[l];
        }
    }
    // Pearson nel punto migliore
    let seg = &b[best.0..best.0 + a.len()];
    let ma = a.iter().sum::<f64>() / a.len() as f64;
    let mb = seg.iter().sum::<f64>() / seg.len() as f64;
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..a.len() {
        let (x, y) = (a[i] - ma, seg[i] - mb);
        num += x * y;
        da += x * x;
        db += y * y;
    }
    let r = num / (da.sqrt() * db.sqrt()).max(1e-12);
    let ratio = if second > 0.0 { best.1 / second } else { 10.0 };
    Some((best.0, r, ratio))
}

// ───────────────────────────── analisi ─────────────────────────────

/// Velocità note tra fonti diverse: (rapporto tempo_traccia / tempo_riferimento, fattore o/p per mkvmerge, descrizione)
const KNOWN: &[(f64, &str, &str)] = &[
    (24000.0 / 25025.0, "25025/24000", "fonte PAL (25 fps) su video a 23,976 fps"),
    (25025.0 / 24000.0, "24000/25025", "fonte a 23,976 fps su video PAL (25 fps)"),
    (24.0 / 25.0, "25/24", "fonte PAL (25 fps) su video a 24 fps"),
    (25.0 / 24.0, "24/25", "fonte a 24 fps su video PAL (25 fps)"),
    (1000.0 / 1001.0, "1001/1000", "fonte a 24 fps su video a 23,976 fps"),
    (1001.0 / 1000.0, "1000/1001", "fonte a 23,976 fps su video a 24 fps"),
];

/// Stima ritardo e velocità della traccia `tgt` rispetto a `rf`.
pub fn analyze(s: &Settings, rf: &SyncTrack, tgt: &SyncTrack, emit: &dyn Fn(SyncProgress)) -> Result<SyncResult, String> {
    let ffmpeg = tools::resolve(s, "ffmpeg").ok_or("ffmpeg non trovato")?;
    if rf.duration < 60.0 || tgt.duration < 60.0 {
        return Err("Le tracce sono troppo corte per la sincronizzazione automatica (serve almeno 1 minuto).".into());
    }
    let say = |p: f64, m: String| emit(SyncProgress { percent: p, message: m });

    // velocità di partenza: se il rapporto delle durate è vicino a una velocità nota, si parte da quella
    let ratio = tgt.duration / rf.duration;
    let mut speed = 1.0;
    for (k, _, _) in KNOWN {
        if (ratio / k - 1.0).abs() < 0.004 {
            speed = *k;
        }
    }

    let win = 75.0_f64.min(rf.duration / 4.0); // lunghezza della finestra di riferimento (s)
    let search = 40.0; // quanto può essere spostata la traccia, in più o in meno (s)
    let fracs = [0.15, 0.5, 0.82];
    let total = fracs.len() as f64;

    // confronto in un punto con una certa velocità: (punto, termine b in secondi)
    let probe = |a: &[f64], rs: f64, sp: f64, b_guess: f64| -> Result<(SyncPoint, f64), String> {
        let centre = sp * (rs + win / 2.0) + b_guess;
        let ts = (centre - (win / 2.0) * sp - search * sp).max(0.0);
        let tlen = win * sp + 2.0 * search * sp;
        let braw = onset_envelope(&decode(&ffmpeg, tgt, ts, tlen)?);
        // porta la traccia alla velocità del riferimento prima di confrontarle
        let b = resample(&braw, sp);
        let at = rs + win / 2.0;
        let Some((lag, r, peak)) = best_lag(a, &b) else {
            return Ok((SyncPoint { at, ..Default::default() }, 0.0));
        };
        // evento al riferimento t ↔ nella traccia a: ts + sp × (t − rs) + sp × lag / FPS
        let bb = ts - sp * rs + sp * lag as f64 / FPS;
        let ok = r > 0.12 && peak > 1.15;
        let off = (sp - 1.0) * at + bb;
        Ok((SyncPoint { at, offset_ms: off * 1000.0, score: r.clamp(0.0, 1.0), ok, b_ms: bb * 1000.0 }, bb))
    };

    let mut pts: Vec<SyncPoint> = Vec::new();
    let mut b_guess: Option<f64> = None;
    for (n, f) in fracs.iter().enumerate() {
        let rs = (rf.duration * f - win / 2.0).max(0.0);
        say(n as f64 / total * 100.0, format!("Punto {}/{}: leggo l'audio di riferimento…", n + 1, fracs.len()));
        let a = onset_envelope(&decode(&ffmpeg, rf, rs, win)?);
        say((n as f64 + 0.4) / total * 100.0, format!("Punto {}/{}: confronto con la traccia da allineare…", n + 1, fracs.len()));
        let (mut pt, mut bb) = probe(&a, rs, speed, b_guess.unwrap_or(0.0))?;
        // primo punto senza riscontro: prova le velocità note (fonte PAL, 24 fps…)
        if n == 0 && !(pt.ok && pt.score > 0.2) {
            for (k, _, _) in KNOWN.iter().chain([(1.0, "", "")].iter()) {
                if (*k - speed).abs() < 1e-9 {
                    continue;
                }
                say(15.0, format!("Provo la velocità {:.4}×…", 1.0 / k));
                let (p2, b2) = probe(&a, rs, *k, 0.0)?;
                if p2.ok && p2.score > pt.score {
                    pt = p2;
                    bb = b2;
                    speed = *k;
                }
            }
        }
        if pt.ok && b_guess.is_none() {
            b_guess = Some(bb);
        }
        pts.push(pt);
    }
    say(100.0, "Calcolo il risultato…".into());

    let good: Vec<&SyncPoint> = pts.iter().filter(|p| p.ok).collect();
    if good.is_empty() {
        return Err("Non ho trovato una corrispondenza affidabile tra le due tracce: forse non sono lo stesso film, o il montaggio è diverso. Imposta il ritardo a mano.".into());
    }
    // con più punti: retta che lega i tempi (velocità residua + ritardo)
    let (mut a_fin, mut b_fin) = (speed, good.iter().map(|p| p.b_ms / 1000.0).sum::<f64>() / good.len() as f64);
    let mut note = String::new();
    if good.len() >= 2 {
        let n = good.len() as f64;
        let mx = good.iter().map(|p| p.at).sum::<f64>() / n;
        let my = good.iter().map(|p| p.b_ms / 1000.0).sum::<f64>() / n;
        let sxx: f64 = good.iter().map(|p| (p.at - mx).powi(2)).sum();
        let sxy: f64 = good.iter().map(|p| (p.at - mx) * (p.b_ms / 1000.0 - my)).sum();
        let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        // deriva sensibile (più di 0,05 s ogni ora): la velocità non è quella supposta
        if (slope * 3600.0).abs() > 0.05 {
            a_fin = speed + slope;
            b_fin = my - slope * mx;
        }
    }
    // aggancio a una velocità nota, se vicina
    let mut stretch = String::new();
    if (a_fin - 1.0).abs() > 0.0002 {
        let mut snapped = false;
        for (k, op, desc) in KNOWN {
            if (a_fin / k - 1.0).abs() < 0.0006 {
                // ricalcola il ritardo con la velocità esatta, mediando i punti
                let b2 = good.iter().map(|p| p.b_ms / 1000.0 - (k - speed) * p.at).sum::<f64>() / good.len() as f64;
                a_fin = *k;
                b_fin = b2;
                stretch = (*op).to_string();
                note = format!("Velocità diversa: {desc}.");
                snapped = true;
                break;
            }
        }
        if !snapped {
            let p = (a_fin * 1_000_000.0).round() as i64;
            stretch = format!("1000000/{p}");
            note = format!("La traccia scorre a una velocità diversa ({:.4}×).", 1.0 / a_fin);
        }
    }
    // mkvmerge: nuovo_tempo = tempo × fattore + ritardo, con fattore = 1/a e ritardo = -b/a
    let delay_ms = (-b_fin / a_fin * 1000.0).round() as i64;

    // affidabilità: quanti punti concordano e quanto sono simili
    let resid: Vec<f64> = good.iter().map(|p| (p.b_ms / 1000.0 - ((a_fin - speed) * p.at + b_fin)).abs()).collect();
    let agree = resid.iter().filter(|r| **r < 0.06).count();
    let mean_score = good.iter().map(|p| p.score).sum::<f64>() / good.len() as f64;
    let confidence = ((agree as f64 / pts.len() as f64) * 0.7 + (mean_score / 0.5).min(1.0) * 0.3).clamp(0.0, 1.0);
    let level = if agree >= 3 && mean_score > 0.2 {
        "alta"
    } else if agree >= 2 {
        "media"
    } else {
        "bassa"
    };
    if level == "bassa" && note.is_empty() {
        note = "Un solo punto di confronto affidabile: controlla la sincronia guardando il film.".into();
    }
    Ok(SyncResult { delay_ms, stretch, speed: a_fin, confidence, level: level.into(), points: pts, note })
}
