//! Caratteristiche numeriche delle impronte e strumenti di calcolo (tutto in Rust puro, multi-thread).
//!
//! - **bassa risoluzione** (48×20 ritagliata, 672 valori): per cercare velocemente i candidati;
//! - **dettagliata** (96×40 ritagliata, 2688 valori): per decidere davvero se due fotogrammi sono lo stesso;
//! - **differenza locale**: la zona più diversa fra due fotogrammi, per scoprire oggetti o persone presenti
//!   in uno solo (stessa inquadratura ma momento diverso).

use super::fp::{Frames, FH, FS, FW};

/// Numero di thread da usare
pub fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32)
}

/// Esegue `f(i)` per i in 0..n in parallelo e raccoglie i risultati in ordine
pub fn par_map<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let t = threads().min(n.max(1));
    let chunk = n.div_ceil(t.max(1)).max(1);
    let mut parts: Vec<Vec<T>> = Vec::new();
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..t)
            .map(|k| {
                let f = &f;
                s.spawn(move || ((k * chunk)..((k + 1) * chunk).min(n)).map(f).collect::<Vec<T>>())
            })
            .collect();
        for h in hs {
            parts.push(h.join().expect("thread di calcolo"));
        }
    });
    parts.into_iter().flatten().collect()
}

// ───────────────────────────── geometria ─────────────────────────────

/// Corrispondenza geometrica: coordinate normalizzate (0–1, sui bordi) del fotogramma HD → della guida.
/// u_guida = ax·u_hd + bx ; v_guida = ay·v_hd + by
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Geom {
    pub ax: f64,
    pub bx: f64,
    pub ay: f64,
    pub by: f64,
}

impl Default for Geom {
    fn default() -> Self {
        Geom { ax: 1.0, bx: 0.0, ay: 1.0, by: 0.0 }
    }
}

/// Riporta un'impronta della guida nella geometria dell'HD (interpolazione bilineare)
pub fn warp(src: &[u8], g: &Geom) -> Vec<u8> {
    let mut out = vec![0u8; FS];
    let (w, h) = (FW as f64, FH as f64);
    let xs: Vec<(usize, usize, f32)> = (0..FW)
        .map(|x| {
            let sx = ((g.ax * (x as f64 + 0.5) / w + g.bx) * w - 0.5).clamp(0.0, w - 1.0);
            let x0 = sx.floor() as usize;
            (x0, (x0 + 1).min(FW - 1), (sx - x0 as f64) as f32)
        })
        .collect();
    for y in 0..FH {
        let sy = ((g.ay * (y as f64 + 0.5) / h + g.by) * h - 0.5).clamp(0.0, h - 1.0);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(FH - 1);
        let fy = (sy - y0 as f64) as f32;
        let (r0, r1) = (&src[y0 * FW..(y0 + 1) * FW], &src[y1 * FW..(y1 + 1) * FW]);
        for (x, &(x0, x1, fx)) in xs.iter().enumerate() {
            let a = r0[x0] as f32 * (1.0 - fx) + r0[x1] as f32 * fx;
            let b = r1[x0] as f32 * (1.0 - fx) + r1[x1] as f32 * fx;
            out[y * FW + x] = (a * (1.0 - fy) + b * fy + 0.5) as u8;
        }
    }
    out
}

// ───────────────────────────── filtri ─────────────────────────────

/// Sfocatura separabile [1 2 1]/4 (≈ σ 0,7 px)
fn blur121(img: &mut [f32], w: usize, h: usize) {
    let mut t = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let l = img[y * w + x.saturating_sub(1)];
            let r = img[y * w + (x + 1).min(w - 1)];
            t[y * w + x] = 0.25 * l + 0.5 * img[y * w + x] + 0.25 * r;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let u = t[y.saturating_sub(1) * w + x];
            let d = t[(y + 1).min(h - 1) * w + x];
            img[y * w + x] = 0.25 * u + 0.5 * t[y * w + x] + 0.25 * d;
        }
    }
}

// ───────────────────────────── vettori quantizzati ─────────────────────────────

/// Insieme di vettori a media nulla quantizzati a 8 bit, con la norma di ciascuno
#[derive(Clone, Default)]
pub struct Feats {
    pub dim: usize,
    pub data: Vec<i8>,
    pub norm: Vec<f32>,
}

impl Feats {
    pub fn len(&self) -> usize {
        self.norm.len()
    }
    pub fn is_empty(&self) -> bool {
        self.norm.is_empty()
    }
    #[inline]
    pub fn v(&self, i: usize) -> &[i8] {
        &self.data[i * self.dim..(i + 1) * self.dim]
    }
    /// Correlazione (−1…1) tra il vettore i di self e il vettore j di other
    #[inline]
    pub fn corr(&self, i: usize, other: &Feats, j: usize) -> f32 {
        let d = dot_i8(self.v(i), other.v(j));
        d as f32 / (self.norm[i] * other.norm[j] + 1e-3)
    }
    pub fn from_vecs(dim: usize, vs: Vec<Vec<f32>>) -> Feats {
        let mut data = Vec::with_capacity(vs.len() * dim);
        let mut norm = Vec::with_capacity(vs.len());
        for v in vs {
            let (q, n) = quantize(&v);
            data.extend_from_slice(&q);
            norm.push(n);
        }
        Feats { dim, data, norm }
    }
}

#[inline]
pub fn dot_i8(a: &[i8], b: &[i8]) -> i32 {
    let mut acc = [0i32; 8];
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for k in 0..8 {
            acc[k] += x[k] as i32 * y[k] as i32;
        }
    }
    let mut s: i32 = acc.iter().sum();
    for (x, y) in ra.iter().zip(rb) {
        s += *x as i32 * *y as i32;
    }
    s
}

fn quantize(v: &[f32]) -> (Vec<i8>, f32) {
    let m = v.iter().sum::<f32>() / v.len().max(1) as f32;
    let mx = v.iter().map(|x| (x - m).abs()).fold(0f32, f32::max).max(1e-6);
    let k = 127.0 / mx;
    let q: Vec<i8> = v.iter().map(|x| ((x - m) * k).round().clamp(-127.0, 127.0) as i8).collect();
    let n = (q.iter().map(|&x| (x as f32) * (x as f32)).sum::<f32>()).sqrt();
    (q, n)
}

// ───────────────────────────── caratteristiche ─────────────────────────────

pub const LOW_W: usize = 42;
pub const LOW_H: usize = 16;
pub const LOW_DIM: usize = LOW_W * LOW_H;
pub const DET_W: usize = FW - 12;
pub const DET_H: usize = FH - 8;
pub const DET_DIM: usize = DET_W * DET_H;

/// Bassa risoluzione: media 2×2 → 48×20, sfocatura, ritaglio dei bordi
pub fn low_vec(f: &[u8]) -> Vec<f32> {
    let (w, h) = (FW / 2, FH / 2);
    let mut s = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = |dy: usize, dx: usize| f[(2 * y + dy) * FW + 2 * x + dx] as f32;
            s[y * w + x] = 0.25 * (p(0, 0) + p(0, 1) + p(1, 0) + p(1, 1));
        }
    }
    blur121(&mut s, w, h);
    let mut out = Vec::with_capacity(LOW_DIM);
    for y in 2..2 + LOW_H {
        out.extend_from_slice(&s[y * w + 3..y * w + 3 + LOW_W]);
    }
    out
}

/// Dettagliata: sfocatura leggera, ritaglio dei bordi (dove la geometria è meno sicura)
pub fn det_vec(f: &[u8]) -> Vec<f32> {
    let mut s: Vec<f32> = f.iter().map(|&v| v as f32).collect();
    blur121(&mut s, FW, FH);
    let mut out = Vec::with_capacity(DET_DIM);
    for y in 4..4 + DET_H {
        out.extend_from_slice(&s[y * FW + 6..y * FW + 6 + DET_W]);
    }
    out
}

pub fn low_feats(fr: &Frames) -> Feats {
    Feats::from_vecs(LOW_DIM, par_map(fr.count, |i| low_vec(fr.frame(i))))
}

pub fn det_feats(fr: &Frames, geom: Option<&Geom>) -> Feats {
    Feats::from_vecs(
        DET_DIM,
        par_map(fr.count, |i| match geom {
            Some(g) => det_vec(&warp(fr.frame(i), g)),
            None => det_vec(fr.frame(i)),
        }),
    )
}

/// Proiezione casuale a 48 dimensioni (Johnson–Lindenstrauss) per la ricerca veloce dei candidati
pub const PROJ: usize = 48;

pub fn projector() -> Vec<f32> {
    // generatore deterministico: stessi numeri a ogni esecuzione
    let mut s: u64 = 0x5EF1_1A57_2026;
    let mut m = Vec::with_capacity(PROJ * LOW_DIM);
    for _ in 0..PROJ * LOW_DIM {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        m.push(if s & 1 == 0 { 1.0 } else { -1.0 });
    }
    m
}

pub fn project(f: &Feats, i: usize, m: &[f32]) -> [f32; PROJ] {
    let v = f.v(i);
    let mut out = [0f32; PROJ];
    for (k, o) in out.iter_mut().enumerate() {
        let row = &m[k * LOW_DIM..(k + 1) * LOW_DIM];
        *o = row.iter().zip(v).map(|(a, b)| a * *b as f32).sum();
    }
    let n = out.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    for o in out.iter_mut() {
        *o /= n;
    }
    out
}

// ───────────────────────────── differenza locale ─────────────────────────────

fn znorm(f: &[u8]) -> Vec<f32> {
    let mut s: Vec<f32> = f.iter().map(|&v| v as f32).collect();
    blur121(&mut s, FW, FH);
    blur121(&mut s, FW, FH);
    let n = s.len() as f32;
    let m = s.iter().sum::<f32>() / n;
    let sd = (s.iter().map(|x| (x - m).powi(2)).sum::<f32>() / n).sqrt();
    s.iter().map(|x| (x - m) / (sd + 4.0)).collect()
}

/// Massima differenza media su zone 5×5 (dopo normalizzazione) tra guida riportata in geometria HD e HD.
/// Valori bassi = stessi oggetti negli stessi posti.
pub fn local_diff(guide_warped: &[u8], hd: &[u8]) -> f32 {
    let a = znorm(guide_warped);
    let b = znorm(hd);
    let d: Vec<f32> = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).collect();
    // somme integrali per le medie a zone
    let (w, h) = (FW, FH);
    let mut ii = vec![0f32; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0f32;
        for x in 0..w {
            row += d[y * w + x];
            ii[(y + 1) * (w + 1) + x + 1] = ii[y * (w + 1) + x + 1] + row;
        }
    }
    let r = 2usize;
    let mut mx = 0f32;
    for y in (4 + r)..(h - 4 - r) {
        for x in (6 + r)..(w - 6 - r) {
            let (x0, x1, y0, y1) = (x - r, x + r + 1, y - r, y + r + 1);
            let s = ii[y1 * (w + 1) + x1] - ii[y0 * (w + 1) + x1] - ii[y1 * (w + 1) + x0] + ii[y0 * (w + 1) + x0];
            mx = mx.max(s / 25.0);
        }
    }
    mx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn warp_identity_and_corr() {
        let f: Vec<u8> = (0..FS).map(|i| ((i * 37) % 251) as u8).collect();
        assert_eq!(warp(&f, &Geom::default()), f);
        let a = Feats::from_vecs(DET_DIM, vec![det_vec(&f)]);
        assert!((a.corr(0, &a, 0) - 1.0).abs() < 1e-3);
    }
}
