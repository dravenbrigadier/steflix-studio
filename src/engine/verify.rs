//! Controllo del file finale e riconoscimento delle anomalie durante la codifica.
//!
//! Dopo ogni lavoro il file prodotto viene analizzato con ffprobe e confrontato con quello che il
//! progetto chiedeva (tracce audio per lingua, sottotitoli, capitoli, durata). Ogni differenza diventa
//! un'"anomalia" mostrata nella coda: il lavoro risulta completato, ma l'utente sa che manca qualcosa.

use super::media::MediaInfo;
use super::project::Project;

/// Lingua normalizzata a 3 lettere per i confronti
pub fn norm_lang(l: &str) -> String {
    let l = l.trim().to_lowercase();
    match l.as_str() {
        "it" | "ita" | "italian" | "italiano" => "ita".into(),
        "en" | "eng" | "english" | "inglese" => "eng".into(),
        "fr" | "fra" | "fre" | "french" | "francese" => "fra".into(),
        "de" | "deu" | "ger" | "german" | "tedesco" => "deu".into(),
        "es" | "spa" | "spanish" | "spagnolo" => "spa".into(),
        "ja" | "jpn" | "japanese" | "giapponese" => "jpn".into(),
        "" | "und" | "unknown" => "und".into(),
        _ => l,
    }
}

fn lang_label(l: &str) -> String {
    match l {
        "ita" => "italiano".into(),
        "eng" => "inglese".into(),
        "fra" => "francese".into(),
        "deu" => "tedesco".into(),
        "spa" => "spagnolo".into(),
        "jpn" => "giapponese".into(),
        "und" => "lingua non indicata".into(),
        x => x.to_uppercase(),
    }
}

fn hms(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Confronta il file finale con il progetto. Restituisce le anomalie (vuoto = tutto a posto).
pub fn compare(p: &Project, out: &MediaInfo) -> Vec<String> {
    if let Some(m) = &p.mux {
        return compare_mux(m, out);
    }
    let mut a: Vec<String> = Vec::new();
    let c = p.container.as_str();

    // video
    if !p.video.is_copy() || p.media.as_ref().map(|m| !m.video.is_empty()).unwrap_or(true) {
        let real_video = out.video.len().saturating_sub(out.covers as usize);
        if out.video.is_empty() || (real_video == 0 && out.covers > 0) {
            a.push("Il file finale non contiene la traccia video.".into());
        }
    }

    // durata
    let exp = p.effective_duration();
    if exp > 0.0 && out.duration > 0.0 {
        let diff = out.duration - exp;
        if diff.abs() > (exp * 0.01).max(3.0) {
            if diff < 0.0 {
                a.push(format!("Il file finale dura {} invece di {}: mancano circa {} (codifica interrotta prima della fine?).", hms(out.duration), hms(exp), hms(-diff)));
            } else {
                a.push(format!("Il file finale dura {} invece di {} ({} in più).", hms(out.duration), hms(exp), hms(diff)));
            }
        }
    }

    // audio: per lingua
    let want: Vec<&super::project::AudioTrack> = p.audio.iter().filter(|t| t.enabled).collect();
    let mut need: std::collections::BTreeMap<String, usize> = Default::default();
    for t in &want {
        *need.entry(norm_lang(&t.language)).or_default() += 1;
    }
    let mut have: std::collections::BTreeMap<String, usize> = Default::default();
    for t in &out.audio {
        *have.entry(norm_lang(&t.language)).or_default() += 1;
    }
    if out.audio.len() < want.len() {
        let mut missing: Vec<String> = Vec::new();
        for (l, n) in &need {
            let h = have.get(l).copied().unwrap_or(0);
            if h < *n {
                // descrizione della traccia richiesta che manca
                let desc: Vec<String> = want
                    .iter()
                    .filter(|t| norm_lang(&t.language) == *l)
                    .map(|t| {
                        let src = if t.external_path.is_empty() { t.src_codec.to_uppercase() } else { "file esterno".into() };
                        let what = if t.codec == "copy" { "copia".to_string() } else { format!("→ {}", t.codec.to_uppercase()) };
                        format!("{src} {what}")
                    })
                    .collect();
                missing.push(format!("{} ({})", lang_label(l), desc.join(", ")));
            }
        }
        if missing.is_empty() {
            a.push(format!("Tracce audio nel file finale: {} invece di {}.", out.audio.len(), want.len()));
        } else {
            let n = out.audio.len();
            a.push(format!(
                "Manca l'audio {}: nel file finale {} su {} richieste.",
                missing.join(" e "),
                if n == 1 { "c'è 1 traccia audio".to_string() } else { format!("ci sono {n} tracce audio") },
                want.len()
            ));
        }
    } else if out.audio.len() > want.len() {
        a.push(format!("Il file finale ha {} tracce audio, ne erano richieste {}.", out.audio.len(), want.len()));
    } else {
        // stesso numero: controlla che le lingue corrispondano
        for (l, n) in &need {
            if l != "und" && have.get(l).copied().unwrap_or(0) < *n {
                a.push(format!("La traccia audio {} non risulta nel file finale con la lingua giusta.", lang_label(l)));
            }
        }
    }

    // sottotitoli
    let subs_want = p
        .subtitles
        .iter()
        .filter(|s| s.enabled && !((c == "mp4" || c == "mov" || c == "webm") && !s.text))
        .count();
    if out.subtitles.len() < subs_want {
        a.push(format!("Sottotitoli nel file finale: {} su {} richiesti.", out.subtitles.len(), subs_want));
    }

    // capitoli
    let src_ch = p.media.as_ref().map(|m| m.chapters.len()).unwrap_or(0);
    if p.copy_chapters && src_ch > 1 && out.chapters.is_empty() && c != "webm" && p.trim_start <= 0.0 && p.trim_end <= 0.0 {
        a.push(format!("Il sorgente ha {src_ch} capitoli ma il file finale non ne ha."));
    }

    a
}

/// Righe dell'output degli strumenti che meritano di essere segnalate.
/// Restituisce il testo dell'anomalia, oppure None se la riga è normale.
pub fn line_anomaly(line: &str) -> Option<String> {
    // mkvmerge --gui-mode
    if let Some(x) = line.strip_prefix("#GUI#warning ") {
        return Some(format!("avviso: {}", x.trim()));
    }
    if let Some(x) = line.strip_prefix("#GUI#error ") {
        return Some(format!("errore: {}", x.trim()));
    }
    if line.starts_with("#GUI#") {
        return None;
    }
    let l = line.to_lowercase();
    // righe normali che contengono parole "sospette"
    const OK: &[&str] = &[
        "error-resilience",
        "err_detect",
        "warnings:",
        "0 errors",
        "no errors",
        "last message repeated",
        "--audio-",
        "--sub-",
        "discarding stream metadata",      // ffmpeg 9: ripete le statistiche di mkvmerge, non perde nulla
        "generating non standard yuv",     // 10 bit in pipe verso x265: normale
        "is using api3 which is deprecated", // VapourSynth: plugin di vecchia generazione, ma funzionante
        "> ", // la riga del comando nel registro
    ];
    if OK.iter().any(|k| l.contains(k)) {
        return None;
    }
    // sottotitoli PGS che iniziano tardi: ffmpeg non ne conosce ancora la dimensione, ma la traccia viene copiata lo stesso
    if l.contains("could not find codec parameters") && l.contains("(subtitle") {
        return None;
    }
    const BAD: &[&str] = &[
        "error",
        "failed",
        "could not",
        "cannot",
        "can't",
        "unable to",
        "not supported",
        "unsupported",
        "invalid",
        "skipping",
        "skipped",
        "discard",
        "mismatch",
        "missing",
        "non monotonous",
        "non-monotonous",
        "too many packets",
        "corrupt",
        "truncat",
        "warning",
        "[warn]",
    ];
    if BAD.iter().any(|k| l.contains(k)) {
        let t: String = line.trim().chars().take(240).collect();
        return Some(t);
    }
    None
}

/// Controllo del file prodotto dal Multiplexer: ci sono tutte le tracce scelte, con la lingua giusta?
pub fn compare_mux(m: &super::mux::MuxJob, out: &MediaInfo) -> Vec<String> {
    let mut a = Vec::new();
    let sel: Vec<&super::mux::MuxTrack> = m.sources.iter().filter(|s| !s.append).flat_map(|s| s.tracks.iter().filter(|t| t.copy)).collect();
    let real_video = out.video.len().saturating_sub(out.covers as usize);
    for (kind, nome, have) in [("video", "video", real_video), ("audio", "audio", out.audio.len()), ("subtitles", "sottotitoli", out.subtitles.len())] {
        let want: Vec<&&super::mux::MuxTrack> = sel.iter().filter(|t| t.kind == kind).collect();
        if have < want.len() {
            let mut need: std::collections::BTreeMap<String, usize> = Default::default();
            for t in &want {
                *need.entry(norm_lang(&t.language)).or_default() += 1;
            }
            let langs_out: Vec<String> = match kind {
                "audio" => out.audio.iter().map(|x| norm_lang(&x.language)).collect(),
                "subtitles" => out.subtitles.iter().map(|x| norm_lang(&x.language)).collect(),
                _ => vec![],
            };
            let missing: Vec<String> = need
                .iter()
                .filter(|(l, n)| langs_out.iter().filter(|x| x == l).count() < **n)
                .map(|(l, _)| lang_label(l))
                .collect();
            let det = if kind != "video" && !missing.is_empty() { format!(" (manca: {})", missing.join(", ")) } else { String::new() };
            a.push(format!("Tracce {nome} nel file finale: {have} su {} scelte{det}.", want.len()));
        }
    }
    let exp = m.sources.iter().filter(|s| !s.append && s.tracks.iter().any(|t| t.copy && t.kind == "video")).map(|s| s.duration).fold(0.0, f64::max);
    let appended: f64 = m.sources.iter().filter(|s| s.append).map(|s| s.duration).sum();
    let exp = exp + appended;
    if exp > 0.0 && out.duration > 0.0 && out.duration < exp - (exp * 0.01).max(3.0) {
        a.push(format!("Il file finale dura {} invece di circa {}.", hms(out.duration), hms(exp)));
    }
    a
}

#[cfg(test)]
mod tests {
    use super::line_anomaly;

    #[test]
    fn avvisi_innocui_dei_plugin_vapoursynth() {
        assert_eq!(line_anomaly(r"Warning: Plugin C:\Steflix Studio\tools\VSPlugins\Curve\Curve.dll is using API3 which is deprecated and will be removed shortly."), None);
        // gli altri avvisi ed errori di VapourSynth restano segnalati
        assert!(line_anomaly("Warning: clip has unknown length").is_some());
        assert!(line_anomaly("Error: Failed to retrieve frame 120 with error: out of memory").is_some());
        assert!(line_anomaly(r"Failed to load C:\VSPlugins\BM3DCUDA\bm3dcuda.dll").is_some());
    }
}
