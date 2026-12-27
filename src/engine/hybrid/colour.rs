//! Colore: trasformazione che porta i colori della guida su quelli dell'HD, stimata da coppie di fotogrammi
//! identici. Polinomio di secondo grado per canale (1, r, g, b, r², g², b², rg, rb, gb), robusto agli
//! scarti; applicato poi nello script VapourSynth alle sole scene prese dalla guida.

use super::feat::{par_map, Geom};
use super::fp::Crop;
use super::super::util;
use std::path::Path;

pub const CW: usize = 192;
pub const CH: usize = 80;

/// Matrice colore usata per leggere un video: BT.601 per l'SD, BT.709 per l'HD
pub fn matrix_for(height: u32) -> &'static str {
    if height <= 576 {
        "bt601"
    } else {
        "bt709"
    }
}

/// Un fotogramma RGB (CW×CH, valori 0–255) del ritaglio indicato
pub fn grab_rgb(ffmpeg: &Path, path: &str, index: usize, fps: f64, crop: Crop, matrix: &str) -> Option<Vec<u8>> {
    let t = ((index as f64 - 0.5) / fps).max(0.0);
    let vf = format!(
        "crop={}:{}:{}:{},scale={}:{}:flags=area:in_color_matrix={}:in_range=tv:out_range=pc,format=rgb24",
        crop.w, crop.h, crop.x, crop.y, CW, CH, matrix
    );
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(), "-loglevel".into(), "error".into(),
        "-ss".into(), format!("{t:.5}"), "-i".into(), path.into(),
        "-map".into(), "0:v:0".into(), "-fps_mode".into(), "passthrough".into(), "-frames:v".into(), "1".into(),
        "-vf".into(), vf, "-f".into(), "rawvideo".into(), "-pix_fmt".into(), "rgb24".into(), "-".into(),
    ];
    let (out, _, _) = util::run_capture_bytes(ffmpeg, &args).ok()?;
    (out.len() >= CW * CH * 3).then(|| out[..CW * CH * 3].to_vec())
}

/// Riporta un'immagine RGB della guida nella geometria dell'HD
pub fn warp_rgb(src: &[u8], g: &Geom) -> Vec<f32> {
    let (w, h) = (CW as f64, CH as f64);
    let mut out = vec![0f32; CW * CH * 3];
    for y in 0..CH {
        let sy = ((g.ay * (y as f64 + 0.5) / h + g.by) * h - 0.5).clamp(0.0, h - 1.0);
        let (y0, fy) = (sy.floor() as usize, (sy - sy.floor()) as f32);
        let y1 = (y0 + 1).min(CH - 1);
        for x in 0..CW {
            let sx = ((g.ax * (x as f64 + 0.5) / w + g.bx) * w - 0.5).clamp(0.0, w - 1.0);
            let (x0, fx) = (sx.floor() as usize, (sx - sx.floor()) as f32);
            let x1 = (x0 + 1).min(CW - 1);
            for c in 0..3 {
                let p = |yy: usize, xx: usize| src[(yy * CW + xx) * 3 + c] as f32;
                let a = p(y0, x0) * (1.0 - fx) + p(y0, x1) * fx;
                let b = p(y1, x0) * (1.0 - fx) + p(y1, x1) * fx;
                out[(y * CW + x) * 3 + c] = a * (1.0 - fy) + b * fy;
            }
        }
    }
    out
}

fn blur_rgb(img: &mut [f32]) {
    for _ in 0..2 {
        let t = img.to_vec();
        for y in 0..CH {
            for x in 0..CW {
                for c in 0..3 {
                    let g = |yy: usize, xx: usize| t[(yy * CW + xx) * 3 + c];
                    let (xl, xr) = (x.saturating_sub(1), (x + 1).min(CW - 1));
                    let (yu, yd) = (y.saturating_sub(1), (y + 1).min(CH - 1));
                    img[(y * CW + x) * 3 + c] = (4.0 * g(y, x) + g(y, xl) + g(y, xr) + g(yu, x) + g(yd, x)) / 8.0;
                }
            }
        }
    }
}

#[inline]
pub fn terms(r: f64, g: f64, b: f64) -> [f64; 10] {
    [1.0, r, g, b, r * r, g * g, b * b, r * g, r * b, g * b]
}

/// Risolve il sistema (A + λI)x = y con eliminazione di Gauss (A simmetrica 10×10)
fn solve(mut a: [[f64; 10]; 10], mut y: [f64; 10]) -> [f64; 10] {
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += 1e-6;
    }
    for c in 0..10 {
        let p = (c..10).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs())).unwrap_or(c);
        a.swap(c, p);
        y.swap(c, p);
        let d = a[c][c];
        if d.abs() < 1e-12 {
            continue;
        }
        for r in 0..10 {
            if r != c {
                let f = a[r][c] / d;
                for k in c..10 {
                    a[r][k] -= f * a[c][k];
                }
                y[r] -= f * y[c];
            }
        }
    }
    let mut x = [0f64; 10];
    for i in 0..10 {
        x[i] = if a[i][i].abs() > 1e-12 { y[i] / a[i][i] } else { 0.0 };
    }
    x
}

/// Coefficienti: poly[k][canale], k sui 10 termini; valori RGB 0–1
pub type Poly = Vec<[f64; 3]>;

pub fn identity() -> Poly {
    let mut p = vec![[0.0; 3]; 10];
    p[1][0] = 1.0;
    p[2][1] = 1.0;
    p[3][2] = 1.0;
    p
}

pub fn apply(p: &Poly, r: f64, g: f64, b: f64) -> [f64; 3] {
    let t = terms(r, g, b);
    let mut o = [0.0; 3];
    for (c, v) in o.iter_mut().enumerate() {
        *v = (0..10).map(|k| t[k] * p[k][c]).sum::<f64>().clamp(0.0, 1.0);
    }
    o
}

/// Stima del polinomio da coppie (guida riportata in geometria HD, HD). Restituisce anche l'errore medio
/// per pixel (0–255) prima e dopo la correzione.
pub fn fit(pairs: &[(Vec<u8>, Vec<u8>)], geom: &Geom) -> (Poly, f64, f64) {
    let samples: Vec<Vec<([f64; 3], [f64; 3])>> = par_map(pairs.len(), |k| {
        let (g, h) = &pairs[k];
        let mut a = warp_rgb(g, geom);
        let mut b: Vec<f32> = h.iter().map(|&v| v as f32).collect();
        blur_rgb(&mut a);
        blur_rgb(&mut b);
        let mut v = Vec::new();
        for y in (6..CH - 6).step_by(3) {
            for x in (8..CW - 8).step_by(3) {
                let i = (y * CW + x) * 3;
                v.push((
                    [a[i] as f64 / 255.0, a[i + 1] as f64 / 255.0, a[i + 2] as f64 / 255.0],
                    [b[i] as f64 / 255.0, b[i + 1] as f64 / 255.0, b[i + 2] as f64 / 255.0],
                ));
            }
        }
        v
    });
    let all: Vec<([f64; 3], [f64; 3])> = samples.into_iter().flatten().collect();
    if all.len() < 100 {
        return (identity(), 0.0, 0.0);
    }
    let err0 = all.iter().map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f64>() / 3.0).sum::<f64>() / all.len() as f64 * 255.0;
    let mut keep: Vec<bool> = vec![true; all.len()];
    let mut poly = identity();
    for _round in 0..3 {
        let mut ata = [[0f64; 10]; 10];
        let mut aty = [[0f64; 10]; 3];
        for (k, (a, b)) in all.iter().enumerate() {
            if !keep[k] {
                continue;
            }
            let t = terms(a[0], a[1], a[2]);
            for i in 0..10 {
                for j in 0..10 {
                    ata[i][j] += t[i] * t[j];
                }
                for c in 0..3 {
                    aty[c][i] += t[i] * b[c];
                }
            }
        }
        for c in 0..3 {
            let x = solve(ata, aty[c]);
            for k in 0..10 {
                poly[k][c] = x[k];
            }
        }
        // scarta il 10% peggiore (oggetti diversi, sottotitoli impressi, ecc.)
        let mut e: Vec<(f64, usize)> = all
            .iter()
            .enumerate()
            .map(|(k, (a, b))| {
                let o = apply(&poly, a[0], a[1], a[2]);
                ((0..3).map(|c| (o[c] - b[c]).abs()).sum::<f64>(), k)
            })
            .collect();
        e.sort_by(|x, y| x.0.total_cmp(&y.0));
        let cut = e.len() * 9 / 10;
        keep = vec![false; all.len()];
        for &(_, k) in &e[..cut] {
            keep[k] = true;
        }
    }
    let err1 = all
        .iter()
        .map(|(a, b)| {
            let o = apply(&poly, a[0], a[1], a[2]);
            (0..3).map(|c| (o[c] - b[c]).abs()).sum::<f64>() / 3.0
        })
        .sum::<f64>()
        / all.len() as f64
        * 255.0;
    (poly, err0, err1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ritrova_una_trasformazione_nota() {
        // guida = HD con contrasto ridotto e dominante calda
        let mut pairs = Vec::new();
        for s in 0..6u32 {
            let h: Vec<u8> = (0..CW * CH * 3).map(|i| (((i as u32 / 3 * (7 + s)) ^ (i as u32 / 3 / CW as u32 * 13)) % 256) as u8).collect();
            let g: Vec<u8> = h.chunks(3).flat_map(|p| [(p[0] as f32 * 0.8 + 30.0) as u8, (p[1] as f32 * 0.85 + 20.0) as u8, (p[2] as f32 * 0.7 + 10.0) as u8]).collect();
            pairs.push((g, h));
        }
        let (_p, e0, e1) = fit(&pairs, &Geom::default());
        assert!(e1 < e0 / 4.0, "{e0} → {e1}");
    }
}
