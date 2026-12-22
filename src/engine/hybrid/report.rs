//! Rapporto visivo della Fusione (HTML autonomo, miniature incorporate).

use super::super::util;
use std::path::Path;

pub struct Scene {
    /// inizio e durata sulla timeline d'uscita (s)
    pub start: f64,
    pub duration: f64,
    /// miniatura JPEG in base64 (può mancare)
    pub thumb: Option<String>,
}

pub struct ReportData<'a> {
    pub guide_name: &'a str,
    pub hd_name: &'a str,
    pub duration: f64,
    pub hd_percent: f64,
    pub hd_min: f64,
    pub guide_min: f64,
    pub hd_unused_min: f64,
    pub reused_min: f64,
    pub ratio: f64,
    pub fps_out: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub colour_before: f64,
    pub colour_after: f64,
    pub transitions: usize,
    pub transitions_on_cut: usize,
    pub median_score: f64,
    /// (inizio, fine, true = HD) in secondi
    pub bar: Vec<(f64, f64, bool)>,
    pub scenes: Vec<Scene>,
}

/// Miniatura JPEG di un fotogramma (base64)
pub fn thumb(ffmpeg: &Path, path: &str, index: usize, fps: f64) -> Option<String> {
    let t = ((index as f64 - 0.5) / fps).max(0.0);
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(), "-loglevel".into(), "error".into(),
        "-ss".into(), format!("{t:.4}"), "-i".into(), path.into(), "-map".into(), "0:v:0".into(),
        "-frames:v".into(), "1".into(), "-vf".into(), "scale=320:-2".into(),
        "-f".into(), "image2pipe".into(), "-c:v".into(), "mjpeg".into(), "-q:v".into(), "5".into(), "-".into(),
    ];
    let (out, _, _) = util::run_capture_bytes(ffmpeg, &args).ok()?;
    (out.len() > 200).then(|| util::base64_encode(&out))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn hms(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

fn speed_text(r: f64, fps: f64) -> String {
    if (r - 1.0).abs() < 1e-4 {
        "stessi fotogrammi di pellicola (nessuna differenza di velocità)".into()
    } else if (r - 24000.0 / 25025.0).abs() < 1e-4 {
        format!("guida a 25 fps in tempo reale con fotogrammi in più: uscita a {fps:.3} fps, audio invariato")
    } else {
        format!("rapporto {r:.5}: uscita a {fps:.3} fps, audio della guida invariato")
    }
}

pub fn html(d: &ReportData) -> String {
    let mut o = String::new();
    o.push_str("<!DOCTYPE html><html lang=\"it\"><head><meta charset=\"utf-8\"><title>Fusione versioni – rapporto</title><style>");
    o.push_str(
        "body{font-family:system-ui,Segoe UI,sans-serif;background:#0d0f14;color:#e6e6ea;margin:28px;max-width:1200px}\
         h1{font-weight:600;margin:0 0 4px}h2{margin:28px 0 10px;font-weight:600}.sub{color:#9aa0ad;margin-bottom:18px}\
         .cards{display:flex;flex-wrap:wrap;gap:12px}.card{background:#171a22;border:1px solid #262b38;border-radius:10px;padding:12px 16px;min-width:150px}\
         .card .v{font-size:22px;font-weight:700;color:#d4af37}.card .l{color:#9aa0ad;font-size:13px}\
         .bar{display:flex;height:26px;border-radius:6px;overflow:hidden;border:1px solid #333a4a;margin:8px 0 4px}\
         .bar span{display:block;height:100%}.hd{background:#2bb673}.gd{background:#e0a030}\
         .legend{color:#9aa0ad;font-size:13px}.legend b{display:inline-block;width:12px;height:12px;border-radius:3px;vertical-align:-1px;margin:0 4px 0 12px}\
         .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px}\
         figure{margin:0;background:#171a22;border:1px solid #262b38;border-radius:8px;padding:8px}figure img{width:100%;border-radius:4px;display:block}\
         figcaption{font-size:13px;color:#c8ccd6;margin-top:6px}.note{color:#9aa0ad;font-size:14px;line-height:1.5}</style></head><body>",
    );
    o.push_str("<h1>Fusione versioni – rapporto</h1>");
    o.push_str(&format!(
        "<div class=\"sub\">Guida (montaggio e audio): <b>{}</b><br>Versione HD: <b>{}</b></div>",
        esc(d.guide_name),
        esc(d.hd_name)
    ));
    o.push_str("<div class=\"cards\">");
    let card = |o: &mut String, v: String, l: &str| o.push_str(&format!("<div class=\"card\"><div class=\"v\">{v}</div><div class=\"l\">{l}</div></div>"));
    card(&mut o, format!("{:.1}%", d.hd_percent), "del film in HD");
    card(&mut o, format!("{:.1} min", d.hd_min), "presi dall'HD");
    card(&mut o, format!("{:.1} min", d.guide_min), "solo nella guida (ingranditi)");
    card(&mut o, format!("{:.1} min", d.hd_unused_min), "dell'HD non presenti nella guida");
    card(&mut o, hms(d.duration), "durata (come la guida)");
    card(&mut o, format!("{:.3}", d.median_score), "somiglianza mediana HD/guida");
    card(&mut o, format!("{}/{}", d.transitions_on_cut, d.transitions), "passaggi su un taglio");
    o.push_str("</div>");

    o.push_str("<h2>Il film</h2><div class=\"bar\">");
    let total = d.duration.max(1.0);
    for &(a, b, hd) in &d.bar {
        o.push_str(&format!("<span class=\"{}\" style=\"width:{:.4}%\" title=\"{} – {}\"></span>", if hd { "hd" } else { "gd" }, (b - a) / total * 100.0, hms(a), hms(b)));
    }
    o.push_str("</div><div class=\"legend\"><b class=\"hd\"></b>video HD <b class=\"gd\"></b>video della guida (ingrandito e adattato)</div>");

    o.push_str("<h2>Come sono state accordate</h2><div class=\"note\">");
    o.push_str(&format!("Velocità: {}.<br>", speed_text(d.ratio, d.fps_out)));
    o.push_str(&format!(
        "Inquadratura: la guida mostra il {:.1}% × {:.1}% dell'area dell'HD (ritaglio e scala corretti automaticamente).<br>",
        d.scale_x * 100.0,
        d.scale_y * 100.0
    ));
    o.push_str(&format!(
        "Colore delle scene della guida: differenza media dall'HD {:.1} → {:.1} (su 255).<br>",
        d.colour_before, d.colour_after
    ));
    if d.reused_min > 0.05 {
        o.push_str(&format!("Riprese HD usate più volte (la guida le ripete): {:.1} min.<br>", d.reused_min));
    }
    o.push_str("Audio e sottotitoli: quelli della guida, sulla sua stessa timeline.</div>");

    o.push_str(&format!("<h2>Scene presenti solo nella guida ({})</h2><div class=\"grid\">", d.scenes.len()));
    for s in &d.scenes {
        o.push_str("<figure>");
        if let Some(t) = &s.thumb {
            o.push_str(&format!("<img src=\"data:image/jpeg;base64,{t}\" alt=\"\">"));
        }
        o.push_str(&format!("<figcaption>{} · {:.1} s</figcaption></figure>", hms(s.start), s.duration));
    }
    o.push_str("</div></body></html>");
    o
}
