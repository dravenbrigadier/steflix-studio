//! Ricerca dei sottotitoli forzati: le tracce che coprono solo i tratti in lingua straniera
//! (es. i dialoghi in tedesco di un film doppiato in italiano).
//!
//! Una traccia forzata ha pochissimi sottotitoli rispetto a quella completa della stessa lingua
//! (o, se è l'unica della sua lingua, rispetto alla traccia più ricca del film). Il numero di
//! sottotitoli viene dalle statistiche che mkvmerge scrive nel file; se mancano si può fare il
//! conteggio completo (lettura di tutto il file).

use super::project::Project;
use super::tools::{self, Settings};
use super::util;

/// Parole nel titolo della traccia che indicano sottotitoli forzati.
const FORCED_WORDS: &[&str] = &["forced", "forzat", "forcé", "forces", "erzwungen", "solo parti", "parti in lingua", "foreign", "non-english", "signs"];

#[derive(Debug, Clone)]
pub struct Found {
    /// Ordine della traccia tra i sottotitoli (0 = prima)
    pub order: u32,
    pub reason: String,
}

fn by_title(title: &str) -> bool {
    let t = title.to_lowercase();
    FORCED_WORDS.iter().any(|w| t.contains(w))
}

/// Tracce forzate trovate tra i sottotitoli dell'originale.
pub fn detect(p: &Project) -> Vec<Found> {
    let Some(mi) = p.media.as_ref() else { return vec![] };
    let subs = &mi.subtitles;
    let mut out = Vec::new();
    let global_max = subs.iter().map(|s| s.events).max().unwrap_or(0);
    for s in subs {
        let lang = s.language.to_lowercase();
        if s.forced {
            out.push(Found { order: s.order, reason: "già segnata come forzata nel file".into() });
            continue;
        }
        if by_title(&s.title) {
            out.push(Found { order: s.order, reason: format!("titolo «{}»", s.title) });
            continue;
        }
        if s.events == 0 {
            continue;
        }
        // confronto con la traccia più ricca della stessa lingua…
        let same_max = subs.iter().filter(|x| x.language.to_lowercase() == lang && x.order != s.order).map(|x| x.events).max().unwrap_or(0);
        if same_max >= 150 && (s.events as f64) < same_max as f64 * 0.25 {
            out.push(Found { order: s.order, reason: format!("{} sottotitoli contro {} della traccia completa", s.events, same_max) });
            continue;
        }
        // …oppure, se è l'unica della sua lingua, con la più ricca del film
        if same_max == 0 && global_max >= 300 && (s.events as f64) < global_max as f64 * 0.15 {
            out.push(Found { order: s.order, reason: format!("{} sottotitoli contro {} della traccia più completa", s.events, global_max) });
        }
    }
    out
}

/// Lingua dell'audio principale (la traccia predefinita, altrimenti la prima attiva).
fn main_audio_lang(p: &Project) -> String {
    let a = p.audio.iter().find(|a| a.enabled && a.default).or_else(|| p.audio.iter().find(|a| a.enabled));
    a.map(|a| a.language.to_lowercase()).unwrap_or_default()
}

/// Segna come forzate le tracce trovate. Se una è nella lingua dell'audio principale diventa
/// anche predefinita, così il lettore la mostra da sola nei tratti in lingua straniera.
/// Ritorna le descrizioni per l'utente.
pub fn apply(p: &mut Project) -> Vec<String> {
    let found = detect(p);
    let audio_lang = main_audio_lang(p);
    let mut msgs = Vec::new();
    let mut make_default: Option<u32> = None;
    for f in &found {
        if let Some(t) = p.subtitles.iter_mut().find(|t| t.external_path.is_empty() && t.order == f.order) {
            t.forced = true;
            if !t.info.contains("forzati") {
                t.info = format!("{} · forzati", t.info.trim());
            }
            let lang = if t.language.is_empty() { "und".to_string() } else { t.language.clone() };
            msgs.push(format!("Sottotitoli #{} ({}): forzati — {}", f.order + 1, lang, f.reason));
            if make_default.is_none() && !audio_lang.is_empty() && t.language.to_lowercase() == audio_lang {
                make_default = Some(f.order);
            }
        }
    }
    if let Some(o) = make_default {
        for t in p.subtitles.iter_mut() {
            t.default = t.external_path.is_empty() && t.order == o;
        }
        msgs.push(format!("Sottotitoli #{}: predefiniti, nella lingua dell'audio principale.", o + 1));
    }
    msgs
}

/// Conteggio completo dei sottotitoli di ogni traccia (legge tutto il file: può richiedere minuti).
pub fn count_events(settings: &Settings, path: &str) -> Result<Vec<(u32, u64)>, String> {
    let fp = tools::require(settings, "ffprobe")?;
    let (o, e, ok) = util::run_capture(&fp, &["-v", "error", "-select_streams", "s", "-count_packets", "-show_entries", "stream=index,nb_read_packets", "-of", "csv=p=0", path])?;
    if !ok && o.trim().is_empty() {
        return Err(format!("ffprobe: {}", e.trim()));
    }
    Ok(o.lines()
        .filter_map(|l| {
            let mut it = l.split(',');
            let idx = it.next()?.trim().parse().ok()?;
            let n = it.next()?.trim().parse().ok()?;
            Some((idx, n))
        })
        .collect())
}
