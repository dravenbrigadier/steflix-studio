//! Script VapourSynth della Fusione: montaggio fotogramma per fotogramma dalle due sorgenti, con le scene
//! della guida ripulite, ingrandite (nnedi3) e portate nel colore e nell'inquadratura dell'HD.

use super::feat::Geom;
use super::fp::{Crop, FH, FW};
use serde::{Deserialize, Serialize};

/// Un pezzo del montaggio: `count` fotogrammi consecutivi dalla sorgente indicata
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Piece {
    Hd { count: usize, from: usize },
    Guide { count: usize, from: usize },
}

/// Montaggio dalla mappa fotogramma per fotogramma: tratti HD consecutivi e tratti della guida consecutivi
pub fn build_edl(j: &[i32], ratio: f64, guide_count: usize) -> Vec<Piece> {
    let gi = |n: usize| super::align::guide_index(n, ratio, guide_count);
    let mut out = Vec::new();
    let mut n = 0;
    while n < j.len() {
        if j[n] >= 0 {
            let mut m = n + 1;
            while m < j.len() && j[m] == j[m - 1] + 1 {
                m += 1;
            }
            out.push(Piece::Hd { count: m - n, from: j[n] as usize });
            n = m;
        } else {
            let mut m = n + 1;
            while m < j.len() && j[m] < 0 && gi(m) == gi(m - 1) + 1 {
                m += 1;
            }
            out.push(Piece::Guide { count: m - n, from: gi(n) });
            n = m;
        }
    }
    out
}

/// Frazione semplice per gli fps d'uscita
pub fn fps_rational(fps: f64) -> (u64, u64) {
    for (n, d) in [(24000u64, 1001u64), (24, 1), (25, 1), (30000, 1001), (30, 1), (50, 1), (60000, 1001), (60, 1), (48, 1), (25025, 1001)] {
        if (n as f64 / d as f64 - fps).abs() < 2e-4 {
            return (n, d);
        }
    }
    ((fps * 1000.0).round() as u64, 1000)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VsData {
    pub guide: String,
    pub hd: String,
    pub guide_cache: String,
    pub hd_cache: String,
    pub guide_crop: Crop,
    pub hd_crop: Crop,
    /// "470bg" (SD) oppure "709"
    pub guide_matrix: String,
    pub out_w: u32,
    pub out_h: u32,
    pub fps: (u64, u64),
    pub geom: Geom,
    pub poly: Vec<[f64; 3]>,
    /// Spostamento fra la numerazione dell'analisi e quella di VapourSynth (verificato)
    pub guide_offset: i64,
    pub hd_offset: i64,
    pub deblock: u32,
    pub denoise: bool,
    pub sharp: f64,
    pub grain: f64,
    pub frames: usize,
    pub edl: Vec<Piece>,
}

pub fn py_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn header(plugins: &str) -> String {
    let mut o = String::from("# Generato da Steflix Studio – Fusione versioni\nimport sys, os, json\nimport vapoursynth as vs\ncore = vs.core\n");
    o.push_str(&format!("PLUG = {}\n", py_str(plugins)));
    o.push_str(
        r#"_SKIP = ("-alderlake", "-haswell", "-icelake", "-skylake", "-znver", "_rtc")
if os.path.isdir(PLUG):
    for _d in sorted(os.listdir(PLUG)):
        _full = os.path.join(PLUG, _d)
        if _d == "Scripts" or not os.path.isdir(_full):
            continue
        for _f in sorted(os.listdir(_full)):
            _fl = _f.lower()
            if _fl.endswith(".dll") and not any(x in _fl for x in _SKIP):
                try:
                    core.std.LoadPlugin(os.path.join(_full, _f))
                except Exception:
                    pass

def crop(c, x, y, w, h):
    if x == 0 and y == 0 and w == c.width and h == c.height:
        return c
    return core.std.Crop(c, left=x, top=y, right=c.width - x - w, bottom=c.height - y - h)
"#,
    );
    o
}

/// Script di verifica: per ogni indice campione e per gli scarti −3…+3 esce un'impronta 96×40 in grigio.
pub fn verify_script(plugins: &str, d: &VsData, guide_idx: &[usize], hd_idx: &[usize]) -> String {
    let mut o = header(plugins);
    o.push_str(&format!(
        "G = crop(core.lsmas.LWLibavSource({}, cachefile={}), {}, {}, {}, {})\n",
        py_str(&d.guide), py_str(&d.guide_cache), d.guide_crop.x, d.guide_crop.y, d.guide_crop.w, d.guide_crop.h
    ));
    o.push_str(&format!(
        "H = crop(core.lsmas.LWLibavSource({}, cachefile={}), {}, {}, {}, {})\n",
        py_str(&d.hd), py_str(&d.hd_cache), d.hd_crop.x, d.hd_crop.y, d.hd_crop.w, d.hd_crop.h
    ));
    o.push_str(&format!(
        "def tiny(c):\n    c = core.resize.Bilinear(c, width={}, height={})\n    return core.resize.Bilinear(c, width={}, height={}, format=vs.GRAY8)\nG, H = tiny(G), tiny(H)\n",
        FW * 4, FH * 4, FW, FH
    ));
    let list = |v: &[usize]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
    o.push_str(&format!("GI = [{}]\nHI = [{}]\n", list(guide_idx), list(hd_idx)));
    o.push_str(
        r#"out = []
for src, idx in ((G, GI), (H, HI)):
    for i in idx:
        for d in range(-3, 4):
            k = min(max(i + d, 0), src.num_frames - 1)
            out.append(src[k])
core.std.Splice(out).set_output()
"#,
    );
    o
}

/// Script principale
pub fn main_script(plugins: &str, data_json: &str) -> String {
    let mut o = header(plugins);
    o.push_str(&format!("D = json.load(open({}, encoding=\"utf-8\"))\n", py_str(data_json)));
    o.push_str(
        r#"fn, fd = D["fps"]
OW, OH = D["out_w"], D["out_h"]
gc, hc = D["guide_crop"], D["hd_crop"]
G0 = core.lsmas.LWLibavSource(D["guide"], cachefile=D["guide_cache"])
H0 = core.lsmas.LWLibavSource(D["hd"], cachefile=D["hd_cache"])
H = crop(H0, hc["x"], hc["y"], hc["w"], hc["h"])
H = core.resize.Spline36(H, width=OW, height=OH, format=vs.YUV420P10) if (H.width, H.height) != (OW, OH) else core.resize.Point(H, format=vs.YUV420P10)
H = core.std.AssumeFPS(H, fpsnum=fn, fpsden=fd)

# guida: pulizia, raddoppio nnedi3, poi ritaglio/scala nella geometria dell'HD
I = G0
if D["deblock"] and hasattr(core, "deblock"):
    I = core.deblock.Deblock(I, quant=D["deblock"])
I = core.resize.Spline36(I, format=vs.YUV444PS)
if D["denoise"]:
    for ns in ("bm3dcuda_rtc", "bm3dcuda", "bm3dcpu"):
        if hasattr(core, ns) and hasattr(getattr(core, ns), "BM3Dv2"):
            try:
                I = getattr(core, ns).BM3Dv2(I, sigma=[2.0, 1.2, 1.2], radius=1)
            except Exception:
                pass
            break
I = core.resize.Point(I, format=vs.YUV444P16)
k2, off2 = 1.0, 0.0
for ns, fname in (("znedi3", "nnedi3"), ("nnedi3", "nnedi3"), ("nnedi3cl", "NNEDI3CL")):
    if hasattr(core, ns):
        f = getattr(getattr(core, ns), fname)
        kw = dict(field=0, dh=True, nsize=4, nns=3, qual=2)
        I = core.std.Transpose(f(core.std.Transpose(f(I, **kw)), **kw))
        k2, off2 = 2.0, -0.5      # field=0: la riga y finisce in 2y → coordinate 2s − 0.5
        break
g = D["geom"]
sl = gc["x"] + g["bx"] * gc["w"]; sw = g["ax"] * gc["w"]
st = gc["y"] + g["by"] * gc["h"]; sh = g["ay"] * gc["h"]
c = core.resize.Spline36(I, width=OW, height=OH, src_left=k2 * sl + off2, src_top=k2 * st + off2,
                         src_width=k2 * sw, src_height=k2 * sh, format=vs.RGBS,
                         matrix_in_s=D["guide_matrix"], range_in_s="limited")
P = D["poly"]
T = ["1", "x", "y", "z", "x x *", "y y *", "z z *", "x y *", "x z *", "y z *"]
def expr(ch):
    parts = ["%s %.10g *" % (T[k], P[k][ch]) for k in range(10)]
    return parts[0] + " " + " ".join(p + " +" for p in parts[1:]) + " 0 max 1 min"
pl = [core.std.ShufflePlanes(c, p, vs.GRAY) for p in range(3)]
c = core.std.ShufflePlanes([core.std.Expr(pl, expr(ch)) for ch in range(3)], [0, 0, 0], vs.RGB)
c = core.resize.Spline36(c, format=vs.YUV420P10, matrix_s="709", range_s="limited", dither_type="error_diffusion")
if D["sharp"] and hasattr(core, "cas"):
    c = core.cas.CAS(c, sharpness=D["sharp"])
if D["grain"] and hasattr(core, "grain"):
    c = core.grain.Add(c, var=D["grain"], uvar=0.0, constant=False)
GP = core.std.AssumeFPS(c, fpsnum=fn, fpsden=fd)

def take(src, start, count):
    start = min(max(start, 0), src.num_frames - 1)
    end = min(start + count, src.num_frames)
    piece = src[start:end]
    if piece.num_frames < count:   # oltre la fine: si ripete l'ultimo fotogramma
        piece = piece + src[src.num_frames - 1] * (count - piece.num_frames)
    return piece

pieces = []
for e in D["edl"]:
    if "Hd" in e:
        pieces.append(take(H, e["Hd"]["from"] + D["hd_offset"], e["Hd"]["count"]))
    else:
        pieces.append(take(GP, e["Guide"]["from"] + D["guide_offset"], e["Guide"]["count"]))
out = core.std.Splice(pieces)
out = core.std.SetFrameProps(out, _Matrix=1, _Primaries=1, _Transfer=1, _ColorRange=1)
out.set_output()
"#,
    );
    o
}

/// Confronta le impronte uscite da VapourSynth con quelle dell'analisi: per ogni campione lo scarto migliore.
/// Restituisce lo scarto comune se almeno il 90% dei campioni affidabili concorda.
pub fn verify_offsets(raw: &[u8], ours: &dyn Fn(usize) -> Option<Vec<u8>>, idx: &[usize], base: usize) -> Result<i64, String> {
    let fs = FW * FH;
    let mut votes: Vec<i64> = Vec::new();
    for (k, &i) in idx.iter().enumerate() {
        let Some(mine) = ours(i) else { continue };
        let mut best = (f32::MIN, 0i64);
        for d in -3i64..=3 {
            let p = (base + k * 7 + (d + 3) as usize) * fs;
            if p + fs > raw.len() {
                continue;
            }
            let c = super::align::corr_f32(
                &raw[p..p + fs].iter().map(|&v| v as f32).collect::<Vec<_>>(),
                &mine.iter().map(|&v| v as f32).collect::<Vec<_>>(),
            );
            if c > best.0 {
                best = (c, d);
            }
        }
        if best.0 > 0.85 {
            votes.push(best.1);
        }
    }
    if votes.len() < 8 {
        return Err(format!("Verifica degli indici: troppo pochi campioni affidabili ({})", votes.len()));
    }
    let mut cnt = std::collections::BTreeMap::new();
    for v in &votes {
        *cnt.entry(*v).or_insert(0usize) += 1;
    }
    let (&d, &c) = cnt.iter().max_by_key(|x| x.1).unwrap();
    if c * 10 < votes.len() * 9 {
        return Err(format!("La numerazione dei fotogrammi di VapourSynth non è uniforme rispetto all'analisi: {cnt:?}"));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn montaggio_da_mappa() {
        // 10 fotogrammi: HD 100..104, poi guida, poi HD che ripete
        let j = vec![100, 101, 102, 103, 104, -1, -1, -1, 50, 51];
        let e = build_edl(&j, 1.0, 1000);
        assert_eq!(e, vec![Piece::Hd { count: 5, from: 100 }, Piece::Guide { count: 3, from: 5 }, Piece::Hd { count: 2, from: 50 }]);
        // con R < 1 i fotogrammi della guida saltano: il tratto si spezza dove salta
        let j = vec![-1; 30];
        let e = build_edl(&j, 24000.0 / 25025.0, 1000);
        assert_eq!(e.iter().map(|p| match p { Piece::Guide { count, .. } => *count, _ => 0 }).sum::<usize>(), 30);
        assert!(e.len() >= 2);
        assert_eq!(fps_rational(25.0 * 24000.0 / 25025.0), (24000, 1001));
    }
}
