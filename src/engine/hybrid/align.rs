//! Allineamento fra la **versione guida** (montaggio e audio da tenere) e la **versione HD**.
//!
//! Il risultato è una mappa sulla timeline d'uscita: per ogni fotogramma d'uscita n, il fotogramma HD da usare
//! (oppure −1 = scena presente solo nella guida, da prendere dalla guida stessa).
//!
//! Relazione fra i tempi: j_HD = R·i_guida + e, dove R è il rapporto di velocità fra le due versioni (1 se hanno
//! gli stessi fotogrammi di pellicola; 0,959 se la guida è a 25 fps "in tempo reale" con fotogrammi in più,
//! come Latitudine Zero) ed e è lo sfasamento, costante dentro ogni tratto e diverso da un tratto all'altro.
//! La timeline d'uscita ha R fotogrammi per ogni fotogramma della guida: n = R·i, quindi j = n + e.

use super::feat::{self, Feats, Geom};
use super::fp::Frames;
use std::sync::atomic::{AtomicBool, Ordering};

/// Valore speciale: fotogramma senza corrispondenza HD
pub const NONE: i32 = -1;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Params {
    /// Penalità di cambio tratto nella programmazione dinamica
    pub cut: f32,
    /// Somiglianza minima per considerare un fotogramma "in comune"
    pub none: f32,
    /// Passo della ricerca veloce dei candidati (fotogrammi della guida)
    pub search_step: usize,
}

impl Default for Params {
    fn default() -> Self {
        Params { cut: 2.0, none: 0.88, search_step: 4 }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    /// Durata dell'uscita (s)
    pub duration: f64,
    /// Minuti presi dall'HD / dalla guida
    pub hd_min: f64,
    pub guide_min: f64,
    /// Minuti dell'HD mai usati (scene presenti solo nella versione HD)
    pub hd_unused_min: f64,
    /// Minuti di HD usati più di una volta (riprese ripetute nella guida)
    pub reused_min: f64,
    /// Percentuale dell'uscita in HD
    pub hd_percent: f64,
    /// Somiglianza mediana dei fotogrammi HD con la guida
    pub median_score: f64,
    /// Passaggi HD↔guida e quanti cadono su un taglio
    pub transitions: usize,
    pub transitions_on_cut: usize,
}

pub struct Alignment {
    /// Rapporto di velocità R e fps d'uscita
    pub ratio: f64,
    pub fps_out: f64,
    pub geom: Geom,
    /// Per ogni fotogramma d'uscita: fotogramma HD o NONE
    pub j: Vec<i32>,
    /// Somiglianza fotogramma per fotogramma (NaN dove non c'è HD)
    pub score: Vec<f32>,
    /// Tagli d'inquadratura (sulla timeline d'uscita)
    pub cuts: Vec<bool>,
    pub stats: Stats,
}

impl Alignment {
    /// Fotogramma della guida mostrato al fotogramma d'uscita n
    pub fn guide_index(&self, n: usize, guide_count: usize) -> usize {
        guide_index(n, self.ratio, guide_count)
    }
}

#[inline]
pub fn guide_index(n: usize, r: f64, count: usize) -> usize {
    ((n as f64 / r).round() as usize).min(count.saturating_sub(1))
}

type Progress<'a> = &'a dyn Fn(f64, &str);

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::SeqCst) {
        Err("Annullato".into())
    } else {
        Ok(())
    }
}

// ───────────────────────────── 1. ricerca dei candidati ─────────────────────────────

/// Per ogni fotogramma campione della guida, i migliori fotogrammi HD (bassa risoluzione)
pub struct Candidates {
    pub step: usize,
    /// (indice guida, [(indice HD, somiglianza)])
    pub list: Vec<(usize, Vec<(u32, f32)>)>,
}

pub fn search(gl: &Feats, hl: &Feats, gsd: &[f32], samples: &[usize], allowed: Option<&[u32]>, keep: usize, cancel: &AtomicBool) -> Vec<(usize, Vec<(u32, f32)>)> {
    let m = feat::projector();
    let pool: Vec<u32> = match allowed {
        Some(a) => a.to_vec(),
        None => (0..hl.len() as u32).collect(),
    };
    let hp: Vec<[f32; feat::PROJ]> = feat::par_map(pool.len(), |k| feat::project(hl, pool[k] as usize, &m));
    feat::par_map(samples.len(), |s| {
        let i = samples[s];
        if cancel.load(Ordering::Relaxed) || gsd[i] < 4.0 {
            return (i, Vec::new());
        }
        let q = feat::project(gl, i, &m);
        // i 32 migliori per proiezione
        let mut best: Vec<(f32, u32)> = Vec::with_capacity(33);
        let mut floor = f32::MIN;
        for (k, p) in hp.iter().enumerate() {
            let mut d = 0f32;
            for t in 0..feat::PROJ {
                d += q[t] * p[t];
            }
            if d > floor || best.len() < 32 {
                let pos = best.partition_point(|x| x.0 > d);
                best.insert(pos, (d, pool[k]));
                if best.len() > 32 {
                    best.pop();
                }
                if best.len() == 32 {
                    floor = best[31].0;
                }
            }
        }
        // riordino con la bassa risoluzione completa
        let mut out: Vec<(u32, f32)> = best.iter().map(|&(_, j)| (j, gl.corr(i, hl, j as usize))).collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.truncate(keep);
        (i, out)
    })
}

// ───────────────────────────── 2. rapporto di velocità ─────────────────────────────

/// Trova R cercando il valore per cui gli sfasamenti e = j − R·i dei migliori abbinamenti si concentrano di più
pub fn estimate_ratio(cands: &[(usize, Vec<(u32, f32)>)], fps_g: f64, fps_h: f64) -> f64 {
    let pairs: Vec<(f64, f64)> = cands
        .iter()
        .filter_map(|(i, l)| l.first().filter(|x| x.1 >= 0.95).map(|x| (*i as f64, x.0 as f64)))
        .collect();
    if pairs.len() < 20 {
        return 1.0;
    }
    let concentration = |r: f64| -> f64 {
        let mut es: Vec<i64> = pairs.iter().map(|(i, j)| (j - r * i).round() as i64).collect();
        es.sort_unstable();
        let mut s = 0f64;
        let mut run = 1f64;
        for w in es.windows(2) {
            if w[1] == w[0] {
                run += 1.0;
            } else {
                s += run * run;
                run = 1.0;
            }
        }
        s + run * run
    };
    let mut best = (0f64, 1f64);
    let mut r = 0.85;
    while r <= 1.15 {
        let c = concentration(r);
        if c > best.0 {
            best = (c, r);
        }
        r += 0.0002;
    }
    // affinamento
    let (lo, hi) = (best.1 - 0.0004, best.1 + 0.0004);
    let mut rr = lo;
    while rr <= hi {
        let c = concentration(rr);
        if c > best.0 {
            best = (c, rr);
        }
        rr += 0.00001;
    }
    let lo = best.1;
    // aggancio ai rapporti tipici, se molto vicini
    let known = [1.0, fps_h / fps_g, fps_g / fps_h, 24000.0 / 25025.0, 25025.0 / 24000.0, 24.0 / 25.0, 25.0 / 24.0];
    for k in known {
        if (k - lo).abs() < 0.00025 && concentration(k) >= 0.97 * best.0 {
            return k;
        }
    }
    lo
}

// ───────────────────────────── 3. geometria ─────────────────────────────

fn mean_corr(guide: &Frames, hd: &Frames, pairs: &[(usize, usize)], hd_ref: &[Vec<f32>], g: &Geom) -> f64 {
    let v: Vec<f64> = feat::par_map(pairs.len(), |k| corr_f32(&feat::det_vec(&feat::warp(guide.frame(pairs[k].0), g)), &hd_ref[k]) as f64);
    let _ = hd;
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

pub fn corr_f32(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut s, mut sa, mut sb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        let (dx, dy) = (x - ma, y - mb);
        s += dx * dy;
        sa += dx * dx;
        sb += dy * dy;
    }
    s / ((sa * sb).sqrt() + 1e-6)
}

/// Stima di scala e spostamento (separati in orizzontale e verticale) che portano la guida sull'HD
pub fn estimate_geom(guide: &Frames, hd: &Frames, pairs: &[(usize, usize)]) -> Geom {
    estimate_geom_from(guide, hd, pairs, None)
}

pub fn estimate_geom_from(guide: &Frames, hd: &Frames, pairs: &[(usize, usize)], start: Option<Geom>) -> Geom {
    if pairs.is_empty() {
        return start.unwrap_or_default();
    }
    let he: Vec<Vec<f32>> = feat::par_map(pairs.len(), |k| feat::det_vec(hd.frame(pairs[k].1)));
    // parametri: scala e centro (posizione nella guida del centro dell'HD), separati per asse
    let mk = |sx: f64, cx: f64, sy: f64, cy: f64| Geom { ax: sx, bx: cx - sx / 2.0, ay: sy, by: cy - sy / 2.0 };
    let eval = |q: &[f64; 4]| mean_corr(guide, hd, pairs, &he, &mk(q[0], q[1], q[2], q[3]));
    // griglia grossolana su scala uniforme e centro (con un sottoinsieme di coppie)
    let few: Vec<(usize, usize)> = pairs.iter().step_by((pairs.len() / 60).max(1)).copied().collect();
    let few_e: Vec<Vec<f32>> = feat::par_map(few.len(), |k| feat::det_vec(hd.frame(few[k].1)));
    let grid: Vec<[f64; 4]> = if start.is_some() { vec![[1.0, 0.5, 1.0, 0.5]] } else {
        let mut g = Vec::new();
        let mut s = 0.80;
        while s <= 1.2001 {
            for dx in -4..=4 {
                for dy in -4..=4 {
                    g.push([s, 0.5 + dx as f64 * 0.01, s, 0.5 + dy as f64 * 0.01]);
                }
            }
            s += 0.02;
        }
        g
    };
    let gv: Vec<f64> = feat::par_map(grid.len(), |k| {
        let t = grid[k];
        let g = mk(t[0], t[1], t[2], t[3]);
        few.iter().zip(&few_e).map(|(&(i, _), e)| corr_f32(&feat::det_vec(&feat::warp(guide.frame(i), &g)), e) as f64).sum::<f64>()
    });
    let kbest = (0..grid.len()).max_by(|&a, &b| gv[a].total_cmp(&gv[b])).unwrap_or(0);
    let mut q = match start {
        Some(g) => [g.ax, g.bx + g.ax / 2.0, g.ay, g.by + g.ay / 2.0],
        None => grid[kbest],
    };
    let mut cur = eval(&q);
    // discesa per coordinate con passi sempre più fini (scala e centro non si influenzano)
    for &(ds, dc) in &[(0.01, 0.01), (0.004, 0.004), (0.002, 0.002), (0.001, 0.001), (0.0005, 0.0005), (0.00025, 0.00025)] {
        let mut guard = 0;
        loop {
            guard += 1;
            let mut improved = false;
            for p in 0..4 {
                let d = if p % 2 == 0 { ds } else { dc };
                for sign in [-1.0, 1.0] {
                    let mut t = q;
                    t[p] += sign * d;
                    let c = eval(&t);
                    if c > cur + 1e-7 {
                        cur = c;
                        q = t;
                        improved = true;
                    }
                }
            }
            if !improved || guard > 30 {
                break;
            }
        }
    }
    mk(q[0], q[1], q[2], q[3])
}

// ───────────────────────────── 4. programmazione dinamica (Viterbi) ─────────────────────────────

/// Sfasamento (in fotogrammi HD) assegnato a ogni fotogramma della guida, NaN se nessuno
fn viterbi(gd: &Feats, hd: &Feats, gsd: &[f32], hsd: &[f32], cands: &[(usize, Vec<(u32, f32)>)], ratio: f64, p: &Params) -> Vec<f32> {
    let ng = gd.len();
    let nh = hd.len() as i64;
    let step = 2usize;
    let samples: Vec<usize> = (0..ng).step_by(step).collect();
    // sfasamenti candidati di ogni campione: quelli dei candidati vicini (±6 ricerche), arrotondati a 0,5
    let cstep = cands.get(1).map(|c| c.0 - cands[0].0).unwrap_or(4).max(1);
    let offs: Vec<Vec<f32>> = feat::par_map(samples.len(), |s| {
        let i = samples[s];
        let c0 = i / cstep;
        let mut sup: Vec<(f32, f32)> = Vec::new();
        for c in c0.saturating_sub(6)..(c0 + 7).min(cands.len()) {
            let (ci, ref l) = cands[c];
            for (rank, &(j, sc)) in l.iter().enumerate() {
                if sc < 0.80 {
                    continue;
                }
                let e = ((j as f64 - ratio * ci as f64) * 2.0).round() as f32 / 2.0;
                let w = sc * if rank == 0 { 2.0 } else { 1.0 };
                match sup.iter_mut().find(|x| x.0 == e) {
                    Some(x) => x.1 += w,
                    None => sup.push((e, w)),
                }
            }
        }
        sup.sort_by(|a, b| b.1.total_cmp(&a.1));
        sup.truncate(14);
        let mut v: Vec<f32> = sup.iter().map(|x| x.0).collect();
        // anche ±0,5 del migliore (l'arrotondamento può cadere a metà)
        if let Some(&b) = v.first() {
            for d in [-0.5f32, 0.5] {
                if !v.contains(&(b + d)) {
                    v.push(b + d);
                }
            }
        }
        v
    });
    // punteggi
    let scores: Vec<Vec<f32>> = feat::par_map(samples.len(), |s| {
        let i = samples[s];
        offs[s]
            .iter()
            .map(|&e| {
                let j = (ratio * i as f64 + e as f64).round() as i64;
                if j < 0 || j >= nh {
                    return -1.0;
                }
                match dark_pair(gsd[i], hsd[j as usize]) {
                    Some(v) if v > 0.0 => p.none + 0.01,
                    Some(_) => -1.0,
                    None => gd.corr(i, hd, j as usize),
                }
            })
            .collect()
    });
    // Viterbi: stato 0 = nessuna corrispondenza, poi i candidati
    let n = samples.len();
    let mut back: Vec<Vec<u16>> = Vec::with_capacity(n);
    let mut prev_e: Vec<f32> = vec![f32::NAN];
    let mut prev_v: Vec<f32> = vec![0.0];
    for s in 0..n {
        let mut cur_e = vec![f32::NAN];
        cur_e.extend_from_slice(&offs[s]);
        let mut cur_v = vec![0f32; cur_e.len()];
        let mut bk = vec![0u16; cur_e.len()];
        for (a, &ea) in cur_e.iter().enumerate() {
            let gain = if a == 0 { p.none } else { scores[s][a - 1] };
            let mut best = (f32::MIN, 0u16);
            for (b, &eb) in prev_e.iter().enumerate() {
                let cost = if ea.is_nan() && eb.is_nan() {
                    0.0
                } else if ea.is_nan() || eb.is_nan() {
                    p.cut
                } else {
                    let d = (ea - eb).abs();
                    if d == 0.0 {
                        0.0
                    } else if d <= 1.0 {
                        0.1
                    } else {
                        p.cut
                    }
                };
                let v = prev_v[b] - cost;
                if v > best.0 {
                    best = (v, b as u16);
                }
            }
            cur_v[a] = best.0 + gain;
            bk[a] = best.1;
        }
        back.push(bk);
        prev_e = cur_e;
        prev_v = cur_v;
        // per non far crescere troppo i valori
        let m = prev_v.iter().cloned().fold(f32::MIN, f32::max);
        for v in prev_v.iter_mut() {
            *v -= m;
        }
    }
    // ricostruzione
    let mut state = prev_v.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|x| x.0).unwrap_or(0);
    let mut path = vec![f32::NAN; n];
    for s in (0..n).rev() {
        path[s] = if state == 0 { f32::NAN } else { offs[s][state - 1] };
        state = back[s][state] as usize;
    }
    // da campioni a fotogrammi della guida: dentro un tratto lo stesso sfasamento; ai confini si decide
    // fotogramma per fotogramma
    let mut e = vec![f32::NAN; ng];
    for s in 0..n {
        let i0 = samples[s];
        let i1 = (i0 + step).min(ng);
        let (a, b) = (path[s], if s + 1 < n { path[s + 1] } else { path[s] });
        for i in i0..i1 {
            e[i] = if a == b || (a.is_nan() && b.is_nan()) {
                a
            } else {
                let sc = |x: f32| -> f32 {
                    if x.is_nan() {
                        return p.none;
                    }
                    let j = (ratio * i as f64 + x as f64).round() as i64;
                    if j < 0 || j >= nh {
                        -1.0
                    } else {
                        match dark_pair(gsd[i], hsd[j as usize]) {
                            Some(v) if v > 0.0 => p.none + 0.01,
                            Some(_) => -1.0,
                            None => gd.corr(i, hd, j as usize),
                        }
                    }
                };
                if sc(a) >= sc(b) {
                    a
                } else {
                    b
                }
            };
        }
    }
    e
}

// ───────────────────────────── 5. lavoro sulla timeline d'uscita ─────────────────────────────

struct Ctx<'a> {
    guide: &'a Frames,
    hd: &'a Frames,
    gd: &'a Feats,
    hdf: &'a Feats,
    gsd: &'a [f32],
    hsd: &'a [f32],
    ratio: f64,
    geom: Geom,
    n: usize,
}

impl Ctx<'_> {
    fn gi(&self, n: usize) -> usize {
        guide_index(n, self.ratio, self.guide.count)
    }
    fn dark(&self, n: usize) -> bool {
        self.gsd[self.gi(n)] < 4.0
    }
    fn c(&self, n: usize, j: i64) -> f32 {
        if j < 0 || j >= self.hd.count as i64 {
            return -1.0;
        }
        self.gd.corr(self.gi(n), self.hdf, j as usize)
    }
    /// Guida buia e HD buio insieme: coppia neutra, accettabile
    fn both_dark(&self, n: usize, j: i64) -> bool {
        j >= 0 && (j as usize) < self.hd.count && dark_pair(self.gsd[self.gi(n)], self.hsd[j as usize]) == Some(1.0)
    }
    fn ld(&self, n: usize, j: usize) -> f32 {
        feat::local_diff(&feat::warp(self.guide.frame(self.gi(n)), &self.geom), self.hd.frame(j))
    }
    /// La guida mostra la stessa immagine ai fotogrammi d'uscita a e b? (inquadratura ferma)
    fn guide_same(&self, a: usize, b: usize) -> bool {
        let (ia, ib) = (self.gi(a), self.gi(b));
        ia == ib || (self.gd.corr(ia, self.gd, ib) >= 0.995 && feat::local_diff(self.guide.frame(ia), self.guide.frame(ib)) <= 0.30)
    }
}

fn runs<F: Fn(usize) -> bool>(n: usize, pred: F) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut a = 0;
    while a < n {
        if !pred(a) {
            a += 1;
            continue;
        }
        let mut b = a;
        while b < n && pred(b) {
            b += 1;
        }
        out.push((a, b));
        a = b;
    }
    out
}

/// Ripasso dei buchi: scene in comune sfuggite alla prima passata (l'offset giusto non era fra i candidati)
fn gap_fill(cx: &Ctx, gl: &Feats, hl: &Feats, e: &mut [f32], cancel: &AtomicBool) {
    for _round in 0..2 {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        let mut used = vec![false; cx.hd.count];
        for n in 0..cx.n {
            if !e[n].is_nan() {
                let j = (n as f64 + e[n] as f64).round() as i64;
                if j >= 0 && (j as usize) < used.len() {
                    used[j as usize] = true;
                }
            }
        }
        let free: Vec<u32> = (0..cx.hd.count as u32).filter(|&j| !used[j as usize]).collect();
        if free.is_empty() {
            return;
        }
        let gaps: Vec<(usize, usize)> = runs(cx.n, |n| e[n].is_nan()).into_iter().filter(|(a, b)| b - a >= 12).collect();
        // campioni dei buchi → candidati fra i fotogrammi HD liberi
        let mut samples: Vec<usize> = Vec::new();
        let mut owner: Vec<usize> = Vec::new();
        for (g, &(a, b)) in gaps.iter().enumerate() {
            let k = (b - a).min(8);
            for t in 0..k {
                let n = if k == 1 { a + (b - a) / 2 } else { a + (b - a - 1) * t / (k - 1) };
                samples.push(cx.gi(n));
                owner.push(g);
            }
        }
        let found = search(gl, hl, cx.gsd, &samples, Some(&free), 1, cancel);
        let mut cand: Vec<Vec<f32>> = vec![Vec::new(); gaps.len()];
        for (k, (i, l)) in found.iter().enumerate() {
            if let Some(&(j, sc)) = l.first() {
                if sc > 0.86 {
                    let n = (*i as f64 * cx.ratio).round();
                    cand[owner[k]].push((j as f64 - n).round() as f32);
                }
            }
        }
        let new: Vec<Vec<(usize, usize, f32)>> = feat::par_map(gaps.len(), |g| {
            let (a, b) = gaps[g];
            let mut best: Option<(usize, f32, Vec<bool>, Vec<f32>)> = None;
            let mut es = cand[g].clone();
            es.sort_by(|x, y| x.total_cmp(y));
            es.dedup();
            for &e0 in &es {
                let mut ee = e0 - 3.0;
                while ee <= e0 + 3.0 {
                    let mut ok = Vec::with_capacity(b - a);
                    let mut cs = Vec::with_capacity(b - a);
                    for n in a..b {
                        let j = (n as f64 + ee as f64).round() as i64;
                        let c = cx.c(n, j);
                        let fr = j >= 0 && (j as usize) < used.len() && !used[j as usize];
                        ok.push(fr && (c >= 0.93 || cx.both_dark(n, j)));
                        cs.push(c);
                    }
                    let cnt = ok.iter().filter(|x| **x).count();
                    if best.as_ref().map(|x| cnt > x.0).unwrap_or(true) {
                        best = Some((cnt, ee, ok, cs));
                    }
                    ee += 0.5;
                }
            }
            let mut out = Vec::new();
            if let Some((cnt, ee, ok, cs)) = best {
                if cnt < 12 {
                    return out;
                }
                for (x, y) in runs(ok.len(), |k| ok[k]) {
                    if y - x < 12 {
                        continue;
                    }
                    let bright: Vec<f32> = (x..y).filter(|&k| !cx.dark(a + k)).map(|k| cs[k]).collect();
                    let mean = if bright.is_empty() { 1.0 } else { bright.iter().sum::<f32>() / bright.len() as f32 };
                    if mean < 0.94 {
                        continue;
                    }
                    // differenza locale su alcuni fotogrammi: niente oggetti presenti in uno solo
                    let probe: Vec<f32> = (0..6)
                        .map(|t| a + x + (y - x - 1) * t / 5)
                        .filter(|&n| !cx.dark(n))
                        .map(|n| cx.ld(n, (n as f64 + ee as f64).round() as usize))
                        .collect();
                    let mut pr = probe.clone();
                    pr.sort_by(|p, q| p.total_cmp(q));
                    if !pr.is_empty() && pr[pr.len() / 2] > 0.62 {
                        continue;
                    }
                    out.push((a + x, a + y, ee));
                }
            }
            out
        });
        let mut added = 0;
        for l in new {
            for (a, b, ee) in l {
                for v in e.iter_mut().take(b).skip(a) {
                    *v = ee;
                }
                added += 1;
            }
        }
        if added == 0 {
            return;
        }
    }
}

/// Un fotogramma HD conteso da più punti della guida: vince chi ha la differenza locale più bassa;
/// gli altri restano solo se sono davvero la stessa ripresa riusata.
fn resolve_conflicts(cx: &Ctx, e: &mut [f32]) -> usize {
    let mut claim: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for n in 0..cx.n {
        if !e[n].is_nan() {
            let j = (n as f64 + e[n] as f64).round() as i64;
            if j >= 0 && (j as usize) < cx.hd.count {
                claim.entry(j as usize).or_default().push(n);
            }
        }
    }
    let contested: Vec<(usize, Vec<usize>)> = claim.into_iter().filter(|(_, v)| v.len() > 1).collect();
    // i pretendenti vicini nel tempo (±2) sono lo stesso tratto che ripete un fotogramma: non è un conflitto
    let losers: Vec<Vec<usize>> = feat::par_map(contested.len(), |k| {
        let (j, ref ns) = contested[k];
        let far: bool = ns.iter().any(|&a| ns.iter().any(|&b| a.abs_diff(b) > 3));
        if !far {
            return Vec::new();
        }
        let mut l: Vec<(f32, usize)> = ns.iter().map(|&n| (if cx.dark(n) { 0.3 } else { cx.ld(n, j) }, n)).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (b0, nb) = l[0];
        let near = (10.0 * cx.ratio * 25.0) as usize; // ~10 s: entro questa distanza non è una ripresa riusata
        l.iter()
            .skip(1)
            .filter(|(d, n)| {
                let dist = n.abs_diff(nb);
                dist > 3 && if dist <= near { !cx.guide_same(*n, nb) } else { !(*d <= 0.45 && d - b0 < 0.03) }
            })
            .map(|x| x.1)
            .collect()
    });
    let mut cnt = 0;
    for l in losers {
        for n in l {
            if !e[n].is_nan() {
                e[n] = f32::NAN;
                cnt += 1;
            }
        }
    }
    cnt
}

/// Dati di base calcolati una volta: luminosità e caratteristiche a bassa risoluzione
pub struct Prepared {
    pub gsd: Vec<f32>,
    pub hsd: Vec<f32>,
    pub gl: Feats,
    pub hl: Feats,
}

pub fn prepare(guide: &Frames, hd: &Frames) -> Prepared {
    Prepared {
        gsd: feat::par_map(guide.count, |i| guide.sd(i)),
        hsd: feat::par_map(hd.count, |j| hd.sd(j)),
        gl: feat::low_feats(guide),
        hl: feat::low_feats(hd),
    }
}

/// Un fotogramma della guida quasi uniforme (nero, dissolvenza) non dice nulla: è "neutro" solo se anche
/// il fotogramma HD lo è; se l'HD mostra qualcosa (un cartello, una scena) è una discordanza.
#[inline]
fn dark_pair(gsd: f32, hsd: f32) -> Option<f32> {
    if gsd < 4.0 {
        Some(if hsd < 8.0 { 1.0 } else { -1.0 })
    } else {
        None
    }
}

/// Campioni della guida usati nella ricerca veloce
pub fn search_samples(guide: &Frames, p: &Params) -> Vec<usize> {
    (0..guide.count).step_by(p.search_step.max(1)).collect()
}

pub fn align(
    guide: &Frames,
    hd: &Frames,
    fps_g: f64,
    fps_h: f64,
    p: &Params,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<Alignment, String> {
    progress(0.0, "Caratteristiche delle impronte");
    let pr = prepare(guide, hd);
    check(cancel)?;
    progress(0.05, "Ricerca delle scene in comune");
    let cands = search(&pr.gl, &pr.hl, &pr.gsd, &search_samples(guide, p), None, 6, cancel);
    check(cancel)?;
    align_from(guide, hd, fps_g, fps_h, p, &pr, cands, cancel, progress)
}

/// Seconda parte dell'allineamento, a partire dai candidati della ricerca veloce
#[allow(clippy::too_many_arguments)]
pub fn align_from(
    guide: &Frames,
    hd: &Frames,
    fps_g: f64,
    fps_h: f64,
    p: &Params,
    pr: &Prepared,
    cands: Vec<(usize, Vec<(u32, f32)>)>,
    cancel: &AtomicBool,
    progress: Progress,
) -> Result<Alignment, String> {
    let (gsd, hsd, gl, hl) = (&pr.gsd, &pr.hsd, &pr.gl, &pr.hl);
    progress(0.35, "Velocità relativa delle due versioni");
    let ratio = estimate_ratio(&cands, fps_g, fps_h);
    let fps_out = fps_g * ratio;

    progress(0.38, "Geometria (inquadratura) della guida rispetto all'HD");
    // Coppie per la geometria. Servono fotogrammi fermi: in un'inquadratura in movimento un errore di
    // posizione si confonde con uno sfasamento di un fotogramma. Nelle inquadrature ferme il "migliore" HD
    // cambia a caso fra fotogrammi identici, quindi lì non si chiede coerenza fra campioni vicini.
    let motion = |f: &Frames, i: usize| -> f32 {
        if i < 2 || i + 2 >= f.count {
            return f32::MAX;
        }
        let (a, b) = (f.frame(i - 2), f.frame(i + 2));
        a.iter().zip(b).map(|(x, y)| (*x as f32 - *y as f32).abs()).sum::<f32>() / a.len() as f32
    };
    let mut cand_pairs: Vec<(f32, bool, (usize, usize))> = Vec::new();
    for w in cands.windows(3) {
        let (Some(a), Some(b), Some(c)) = (w[0].1.first(), w[1].1.first(), w[2].1.first()) else { continue };
        if b.1 < 0.96 || gsd[w[1].0] < 10.0 {
            continue;
        }
        let e = |i: usize, j: u32| j as f64 - ratio * i as f64;
        let (ea, eb, ec) = (e(w[0].0, a.0), e(w[1].0, b.0), e(w[2].0, c.0));
        let consistent = (ea - eb).abs() <= 1.0 && (ec - eb).abs() <= 1.0;
        let (i, j) = (w[1].0, b.0 as usize);
        cand_pairs.push((motion(guide, i).max(motion(hd, j)), consistent, (i, j)));
    }
    cand_pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let floor = cand_pairs.get(cand_pairs.len() / 10).map(|x| x.0).unwrap_or(0.0);
    let lim = floor * 1.3 + 0.3;
    let mut chosen: Vec<(usize, usize)> = cand_pairs.iter().filter(|x| x.0 <= lim).map(|x| x.2).collect();
    if chosen.len() < 40 {
        chosen = cand_pairs.iter().filter(|x| x.1).take(60).map(|x| x.2).collect();
    }
    let step = (chosen.len() / 300).max(1);
    let pairs: Vec<(usize, usize)> = chosen.into_iter().step_by(step).collect();
    let mut geom = estimate_geom(guide, hd, &pairs);
    // alternanza: per ogni coppia si riprende il fotogramma HD più somigliante (±3) con la geometria attuale,
    // poi si riaffina la geometria. Scioglie l'ambiguità fra spostamento dell'immagine e scarto di tempo.
    let mut pairs = pairs;
    for _ in 0..3 {
        let g = geom;
        pairs = feat::par_map(pairs.len(), |k| {
            let (i, j) = pairs[k];
            let a = feat::det_vec(&feat::warp(guide.frame(i), &g));
            let lo = j.saturating_sub(3);
            let hi = (j + 3).min(hd.count - 1);
            let jb = (lo..=hi).max_by(|&x, &y| corr_f32(&a, &feat::det_vec(hd.frame(x))).total_cmp(&corr_f32(&a, &feat::det_vec(hd.frame(y))))).unwrap_or(j);
            (i, jb)
        });
        let ng = estimate_geom_from(guide, hd, &pairs, Some(geom));
        let moved = (ng.ax - geom.ax).abs() + (ng.bx - geom.bx).abs() + (ng.ay - geom.ay).abs() + (ng.by - geom.by).abs();
        geom = ng;
        if moved < 0.0005 {
            break;
        }
    }
    check(cancel)?;

    progress(0.45, "Impronte dettagliate");
    let gd = feat::det_feats(guide, Some(&geom));
    let hdf = feat::det_feats(hd, None);
    check(cancel)?;

    progress(0.55, "Abbinamento dettagliato (Viterbi)");
    let eg = viterbi(&gd, &hdf, gsd, hsd, &cands, ratio, p);
    check(cancel)?;

    // timeline d'uscita
    let n_out = ((guide.count as f64) * ratio).round() as usize;
    let cx = Ctx { guide, hd, gd: &gd, hdf: &hdf, gsd, hsd, ratio, geom, n: n_out };
    let mut e: Vec<f32> = (0..n_out).map(|n| eg[cx.gi(n)]).collect();

    progress(0.65, "Ripasso delle scene sfuggite");
    gap_fill(&cx, gl, hl, &mut e, cancel);
    check(cancel)?;

    progress(0.75, "Fotogrammi HD contesi");
    resolve_conflicts(&cx, &mut e);

    // tagli d'inquadratura della guida (bassa risoluzione, fotogrammi consecutivi poco simili)
    let gcut: Vec<bool> = feat::par_map(guide.count, |i| i > 0 && gsd[i] >= 4.0 && gl.corr(i, &gl, i - 1) < 0.6);
    let mut cuts = vec![false; n_out];
    for (i, &c) in gcut.iter().enumerate() {
        if c {
            let n = ((i as f64) * ratio).round() as usize;
            if n < n_out {
                cuts[n] = true;
            }
        }
    }

    progress(0.8, "Sfasamento intero per ogni inquadratura");
    let none = i64::MIN;
    let mut k = vec![none; n_out];
    {
        let mut n = 0;
        let mut groups = Vec::new();
        while n < n_out {
            if e[n].is_nan() {
                n += 1;
                continue;
            }
            let mut m = n + 1;
            while m < n_out && !e[m].is_nan() && !cuts[m] && (e[m] - e[m - 1]).abs() <= 1.5 {
                m += 1;
            }
            groups.push((n, m));
            n = m;
        }
        let ks: Vec<i64> = feat::par_map(groups.len(), |g| {
            let (a, b) = groups[g];
            let lo = e[a..b].iter().cloned().fold(f32::MAX, f32::min).floor() as i64 - 1;
            let hi = e[a..b].iter().cloned().fold(f32::MIN, f32::max).ceil() as i64 + 1;
            let stepn = ((b - a) / 40).max(1);
            let mut best = (f32::MIN, ((e[a] + e[b - 1]) / 2.0).round() as i64);
            for kk in lo..=hi {
                let v: Vec<f32> = (a..b).step_by(stepn).filter(|&n| !cx.dark(n)).map(|n| cx.c(n, n as i64 + kk)).collect();
                if v.is_empty() {
                    continue;
                }
                let m = v.iter().sum::<f32>() / v.len() as f32;
                if m > best.0 {
                    best = (m, kk);
                }
            }
            best.1
        });
        for (g, &(a, b)) in groups.iter().enumerate() {
            for x in k.iter_mut().take(b).skip(a) {
                *x = ks[g];
            }
        }
    }
    let mut j: Vec<i32> = (0..n_out).map(|n| if k[n] == none { NONE } else { (n as i64 + k[n]).clamp(-1, hd.count as i64 - 1) as i32 }).collect();
    for v in j.iter_mut() {
        if *v < 0 {
            *v = NONE;
        }
    }
    check(cancel)?;

    progress(0.85, "Estensione fino ai tagli");
    extend_to_cuts(&cx, &mut j, &cuts);
    short_fill(&cx, &mut j);
    progress(0.92, "Verifica di ogni fotogramma");
    let score = validate(&cx, &mut j);
    micro_fill(&mut j, hd.count);
    near_duplicates(&cx, &mut j);
    micro_fill(&mut j, hd.count);
    let score: Vec<f32> = (0..n_out).map(|n| if j[n] >= 0 { if score[n].is_nan() { cx.c(n, j[n] as i64) } else { score[n] } } else { f32::NAN }).collect();

    let stats = make_stats(&j, &score, &cuts, hd.count, fps_out);
    progress(1.0, "Allineamento completato");
    Ok(Alignment { ratio, fps_out, geom, j, score, cuts, stats })
}

/// Allunga i tratti HD dentro i buchi finché la corrispondenza regge e non si incontra un taglio
fn extend_to_cuts(cx: &Ctx, j: &mut [i32], cuts: &[bool]) {
    let n = j.len();
    let mut used = vec![false; cx.hd.count];
    for &v in j.iter() {
        if v >= 0 {
            used[v as usize] = true;
        }
    }
    let ok = |x: usize, jj: i64, used: &Vec<bool>| -> bool {
        jj >= 0 && (jj as usize) < used.len() && !used[jj as usize] && (cx.both_dark(x, jj) || cx.c(x, jj) >= 0.88)
    };
    for (a, b) in runs(n, |x| j[x] < 0) {
        let mut a2 = a;
        if a > 0 && j[a - 1] >= 0 {
            let kk = j[a - 1] as i64 - (a as i64 - 1);
            let mut dark = 0;
            while a2 < b && !cuts[a2] && ok(a2, a2 as i64 + kk, &used) {
                dark = if cx.dark(a2) { dark + 1 } else { 0 };
                if dark > 12 {
                    break;
                }
                j[a2] = (a2 as i64 + kk) as i32;
                used[j[a2] as usize] = true;
                a2 += 1;
            }
            if dark > 12 {
                for v in j.iter_mut().take(a2).skip(a2.saturating_sub(12)) {
                    used[*v as usize] = false;
                    *v = NONE;
                }
                a2 = a2.saturating_sub(12);
            }
        }
        if b < n && j[b] >= 0 && a2 < b {
            let kk = j[b] as i64 - b as i64;
            let mut x = b - 1;
            let mut dark = 0;
            loop {
                if x < a2 || cuts[x + 1] || !ok(x, x as i64 + kk, &used) {
                    break;
                }
                dark = if cx.dark(x) { dark + 1 } else { 0 };
                if dark > 12 {
                    break;
                }
                j[x] = (x as i64 + kk) as i32;
                used[j[x] as usize] = true;
                if x == 0 {
                    break;
                }
                x -= 1;
            }
        }
    }
}

/// Buchi corti (< 12 fotogrammi) fra due tratti HD: per ogni fotogramma il giapponese che corrisponde meglio,
/// preferendo la continuazione; si tiene fermo un fotogramma solo se è chiaramente meglio.
fn short_fill(cx: &Ctx, j: &mut [i32]) {
    let n = j.len();
    for (a, b) in runs(n, |x| j[x] < 0) {
        if a == 0 || b >= n || b - a >= 12 {
            continue;
        }
        let (jl, jr) = (j[a - 1] as i64, j[b] as i64);
        for x in a..b {
            let cl = jl + (x - a + 1) as i64;
            let cr = jr - (b - x) as i64;
            if cx.dark(x) {
                let o = if cl < cx.hd.count as i64 { cl } else { jl };
                if cx.both_dark(x, o) {
                    j[x] = o as i32;
                }
                continue;
            }
            let opts = [cl, cr, jl, jr];
            let sc: Vec<f32> = opts.iter().map(|&o| cx.c(x, o)).collect();
            let best = sc.iter().cloned().fold(f32::MIN, f32::max);
            let cont = [(sc[0], cl), (sc[1], cr)];
            if let Some(&(_, o)) = cont.iter().filter(|(s, _)| *s >= 0.85 && *s >= best - 0.03).max_by(|p, q| p.0.total_cmp(&q.0)) {
                j[x] = o as i32;
            } else if best >= 0.85 {
                let k = sc.iter().position(|&s| s == best).unwrap_or(2);
                j[x] = opts[k] as i32;
            }
        }
    }
}

/// Verifica di ogni fotogramma HD: i gruppi che non somigliano alla guida tornano alla guida
fn validate(cx: &Ctx, j: &mut [i32]) -> Vec<f32> {
    let n = j.len();
    let c: Vec<f32> = feat::par_map(n, |x| {
        if j[x] < 0 {
            f32::NAN
        } else if cx.dark(x) && !cx.both_dark(x, j[x] as i64) {
            -1.0
        } else {
            cx.c(x, j[x] as i64)
        }
    });
    let bad: Vec<bool> = (0..n).map(|x| j[x] >= 0 && !cx.both_dark(x, j[x] as i64) && (cx.dark(x) || c[x] < 0.80)).collect();
    for (a, b) in runs(n, |x| bad[x]) {
        let edge = (a > 0 && (j[a - 1] < 0 || (j[a] - j[a - 1]).abs() != 1)) || (b < n && (j[b] < 0 || (j[b] - j[b - 1]).abs() != 1));
        let mut cs: Vec<f32> = c[a..b].to_vec();
        cs.sort_by(|p, q| p.total_cmp(q));
        let med = cs[cs.len() / 2];
        if (edge && b - a >= 2) || (!edge && b - a >= 3 && med < 0.55) {
            for v in j.iter_mut().take(b).skip(a) {
                *v = NONE;
            }
        }
    }
    c
}

/// Lo stesso tratto di HD usato due volte a breve distanza (meno di ~10 s) vuol dire che la guida ha allungato
/// un'inquadratura: ripetere l'HD congelerebbe l'immagine (bocche ferme nei primi piani). Per ogni coppia di
/// tratti che si sovrappongono, la parte comune resta al tratto più somigliante; l'altro torna alla guida.
/// Se però anche la guida mostra le stesse immagini (pellicola ripetuta nel montaggio), il riuso è fedele e resta.
fn near_duplicates(cx: &Ctx, j: &mut [i32]) {
    let near = (10.0 * cx.ratio * 25.0) as usize;
    let n = j.len();
    // tratti continui
    let mut runs_v: Vec<(usize, usize)> = Vec::new();
    let mut a = 0;
    while a < n {
        if j[a] < 0 {
            a += 1;
            continue;
        }
        let mut b = a + 1;
        while b < n && j[b] == j[b - 1] + 1 {
            b += 1;
        }
        runs_v.push((a, b));
        a = b;
    }
    // per ogni fotogramma HD, i tratti che lo usano
    let mut owner: std::collections::HashMap<i32, Vec<usize>> = std::collections::HashMap::new();
    for (r, &(a, b)) in runs_v.iter().enumerate() {
        for x in a..b {
            owner.entry(j[x]).or_default().push(r);
        }
    }
    let mut pairs: std::collections::BTreeSet<(usize, usize)> = std::collections::BTreeSet::new();
    for rs in owner.values() {
        for (p, &ra) in rs.iter().enumerate() {
            for &rb in &rs[p + 1..] {
                let (x, y) = (ra.min(rb), ra.max(rb));
                if runs_v[y].0.saturating_sub(runs_v[x].1) <= near && x != y {
                    pairs.insert((x, y));
                }
            }
        }
    }
    let mut drop: Vec<(usize, usize)> = Vec::new();
    for (ra, rb) in pairs {
        let (a0, a1) = runs_v[ra];
        let (b0, b1) = runs_v[rb];
        // sovrapposizione in HD
        let h0 = j[a0].max(j[b0]);
        let h1 = (j[a1 - 1]).min(j[b1 - 1]);
        if h1 < h0 {
            continue;
        }
        let na = |h: i32| a0 + (h - j[a0]) as usize;
        let nb = |h: i32| b0 + (h - j[b0]) as usize;
        let len = (h1 - h0 + 1) as usize;
        if len <= 3 && (na(h0).abs_diff(nb(h0)) <= 3) {
            continue;
        }
        let probe: Vec<i32> = (0..len.min(10)).map(|t| h0 + (t * len / len.min(10).max(1)) as i32).collect();
        let same = probe.iter().filter(|&&h| cx.dark(na(h)) || cx.guide_same(na(h), nb(h))).count();
        if same * 10 >= probe.len() * 9 {
            continue; // la guida ripete davvero le stesse immagini
        }
        let ma: f32 = probe.iter().map(|&h| cx.c(na(h), h as i64)).sum::<f32>();
        let mb: f32 = probe.iter().map(|&h| cx.c(nb(h), h as i64)).sum::<f32>();
        if ma >= mb {
            drop.push((nb(h0), nb(h1) + 1));
        } else {
            drop.push((na(h0), na(h1) + 1));
        }
    }
    for (x, y) in drop {
        for v in j.iter_mut().take(y).skip(x) {
            *v = NONE;
        }
    }
}

/// Buchi di 1–2 fotogrammi fra tratti HD: si continua il tratto precedente (un fotogramma SD in mezzo all'HD si nota)
fn micro_fill(j: &mut [i32], nh: usize) {
    let n = j.len();
    let mut used = vec![false; nh];
    for &v in j.iter() {
        if v >= 0 {
            used[v as usize] = true;
        }
    }
    for (a, b) in runs(n, |x| j[x] < 0) {
        if a > 0 && b < n && b - a <= 2 {
            let ok = (a..b).all(|x| {
                let v = j[a - 1] + 1 + (x - a) as i32;
                v < nh as i32 && (!used[v as usize] || v == j[b])
            });
            if ok {
                for x in a..b {
                    j[x] = j[a - 1] + 1 + (x - a) as i32;
                    used[j[x] as usize] = true;
                }
            }
        }
    }
}

fn make_stats(j: &[i32], score: &[f32], cuts: &[bool], nh: usize, fps: f64) -> Stats {
    let n = j.len();
    let hd_frames = j.iter().filter(|&&v| v >= 0).count();
    let mut cnt = vec![0u16; nh];
    for &v in j {
        if v >= 0 {
            cnt[v as usize] = cnt[v as usize].saturating_add(1);
        }
    }
    let unused = cnt.iter().filter(|&&c| c == 0).count();
    let reused = cnt.iter().filter(|&&c| c > 1).count();
    let mut sc: Vec<f32> = score.iter().cloned().filter(|x| !x.is_nan()).collect();
    sc.sort_by(|a, b| a.total_cmp(b));
    let tr: Vec<usize> = (1..n).filter(|&x| (j[x] >= 0) != (j[x - 1] >= 0)).collect();
    let on = tr.iter().filter(|&&x| cuts[x.saturating_sub(1)..(x + 2).min(n)].iter().any(|c| *c)).count();
    let m = |f: usize| f as f64 / fps / 60.0;
    let guide_only = m(n - hd_frames);
    let hd_only = m(unused);
    Stats {
        duration: n as f64 / fps,
        hd_min: m(hd_frames),
        guide_min: guide_only,
        hd_unused_min: hd_only,
        reused_min: m(reused),
        hd_percent: if n > 0 { hd_frames as f64 * 100.0 / n as f64 } else { 0.0 },
        median_score: sc.get(sc.len() / 2).copied().unwrap_or(0.0) as f64,
        transitions: tr.len(),
        transitions_on_cut: on,
    }
}
