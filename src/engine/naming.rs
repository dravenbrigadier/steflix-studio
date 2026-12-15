//! Nomi automatici del file finale da un modello, es.
//! `{titolo} ({anno}) {risoluzione} {codec} {hdr} {audio}` → "Sciarada (1963) 1080p HEVC ITA ENG".
//! Il modello può contenere sottocartelle (`/` o `\`), es. `{titolo} ({anno})/{titolo} ({anno})`.

use super::cmdbuild;
use super::project::Project;

/// Segnaposto disponibili, con descrizione (per l'interfaccia).
pub const TOKENS: &[(&str, &str)] = &[
    ("{titolo}", "titolo del film, ricavato dal nome del file"),
    ("{anno}", "anno, se presente nel nome del file"),
    ("{nome}", "nome del file originale, senza estensione"),
    ("{risoluzione}", "2160p, 1080p, 720p… del file finale"),
    ("{codec}", "HEVC, AV1, H264…"),
    ("{hdr}", "HDR10, HDR10+, DV, HLG (vuoto se SDR)"),
    ("{audio}", "lingue dell'audio, es. ITA ENG"),
    ("{encoder}", "NVEncC, x265…"),
    ("{suffisso}", "il suffisso delle Impostazioni (es. _orip)"),
    ("{data}", "data di oggi, AAAA-MM-GG"),
];

/// Parole che segnano la fine del titolo nei nomi dei file (scene, remux, rip).
const TAGS: &[&str] = &[
    "2160p", "1440p", "1080p", "1080i", "720p", "576p", "480p", "4k", "uhd", "fhd", "full", "hd", "bluray", "blu-ray", "bdrip", "brrip", "bdremux", "remux",
    "web-dl", "webdl", "webrip", "web", "hdtv", "dvdrip", "dvd", "x264", "x265", "h264", "h265", "hevc", "av1", "avc", "ita", "eng", "multi", "remastered",
    "remaster", "extended", "unrated", "repack", "proper", "hdr", "hdr10", "dv", "dovi", "sdr", "ac3", "dts", "aac", "truehd", "atmos", "criterion", "imax",
    "director's", "directors", "vu", "sub", "subs", "dual",
];

fn this_year() -> i32 {
    // anno corrente da secondi Unix (sufficiente per scartare "2049" in "Blade Runner 2049")
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    1970 + (secs / 31_556_952) as i32
}

/// Titolo e anno da un nome di file: "Wall.Street.1987.REMASTERED.iTA" → ("Wall Street", Some(1987)).
pub fn parse_title(stem: &str) -> (String, Option<i32>) {
    let mut s = stem.to_string();
    // nomi in stile scene: punti e trattini bassi come separatori
    if !s.contains(' ') || s.matches('.').count() >= 2 || s.matches('_').count() >= 2 {
        s = s.replace(['.', '_'], " ");
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    let max_year = this_year() + 1;
    let clean = |w: &str| w.trim_matches(|c: char| "()[]{}-,".contains(c)).to_string();
    // l'anno: l'ultima parola di 4 cifre plausibile che non sia la prima (es. "1917 (2019)")
    let mut year_at = None;
    for (i, w) in words.iter().enumerate() {
        let c = clean(w);
        if i > 0 && c.len() == 4 && c.chars().all(|ch| ch.is_ascii_digit()) {
            let y: i32 = c.parse().unwrap_or(0);
            if (1900..=max_year).contains(&y) {
                year_at = Some((i, y));
            }
        }
    }
    let tag_at = words.iter().enumerate().skip(1).find(|(_, w)| TAGS.contains(&clean(w).to_lowercase().as_str())).map(|(i, _)| i);
    let end = match (year_at, tag_at) {
        (Some((y, _)), Some(t)) => y.min(t),
        (Some((y, _)), None) => y,
        (None, Some(t)) => t,
        (None, None) => words.len(),
    };
    let title = words[..end.max(1).min(words.len())].join(" ");
    let title = title.trim().trim_end_matches(|c: char| "([{-–,".contains(c) || c.is_whitespace()).trim().to_string();
    (if title.is_empty() { stem.to_string() } else { title }, year_at.map(|(_, y)| y))
}

fn res_label(w: u32, h: u32) -> String {
    match w {
        x if x >= 3200 => "2160p".into(),
        x if x >= 2200 => "1440p".into(),
        x if x >= 1700 => "1080p".into(),
        x if x >= 1200 => "720p".into(),
        _ if h > 0 => format!("{h}p"),
        _ => String::new(),
    }
}

fn codec_label(p: &Project) -> String {
    match p.video.out_codec() {
        "hevc" => "HEVC".into(),
        "h264" => "H264".into(),
        "av1" => "AV1".into(),
        "vp9" => "VP9".into(),
        "prores" => "ProRes".into(),
        "ffv1" => "FFV1".into(),
        "copy" => p.media.as_ref().and_then(|m| m.main_video()).map(|v| v.codec.to_uppercase()).unwrap_or_default(),
        x => x.to_uppercase(),
    }
}

fn hdr_label(p: &Project) -> String {
    if cmdbuild::truehdr_on(p) {
        return "HDR10".into();
    }
    match cmdbuild::hdr_keep(p) {
        Some(h) if h.dolby_vision && p.video.out_codec() != "h264" => "DV".into(),
        Some(h) if h.hdr10_plus => "HDR10+".into(),
        Some(h) if h.format == "HLG" => "HLG".into(),
        Some(_) => "HDR10".into(),
        None => String::new(),
    }
}

fn audio_label(p: &Project) -> String {
    let mut langs: Vec<String> = Vec::new();
    for a in p.audio.iter().filter(|a| a.enabled) {
        let l = a.language.trim().to_uppercase();
        if !l.is_empty() && l != "UND" && !langs.contains(&l) {
            langs.push(l);
        }
    }
    langs.join(" ")
}

fn encoder_label(p: &Project) -> String {
    match p.video.encoder.as_str() {
        "nvencc" => "NVEncC".into(),
        "qsvencc" => "QSVEncC".into(),
        "vceencc" => "VCEEncC".into(),
        "ffmpeg_nvenc" => "NVENC".into(),
        "ffmpeg_qsv" => "QSV".into(),
        "ffmpeg_amf" => "AMF".into(),
        e => e.trim_start_matches("ffmpeg_").to_string(),
    }
}

fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // da giorni Unix a data civile (algoritmo di H. Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Toglie i caratteri non ammessi da Windows e sistema gli spazi lasciati dai segnaposto vuoti.
fn tidy_segment(s: &str) -> String {
    let mut t: String = s.chars().map(|c| if "<>:\"|?*".contains(c) || c.is_control() { ' ' } else { c }).collect();
    // parentesi rimaste vuote: "Titolo () 1080p" → "Titolo 1080p"
    for e in ["()", "[]", "{}", "( )", "[ ]"] {
        t = t.replace(e, " ");
    }
    let mut out = t.split_whitespace().collect::<Vec<_>>().join(" ");
    // separatori rimasti soli o in fondo
    while out.ends_with([' ', '-', '.', '_', ',']) {
        out.pop();
    }
    out = out.replace(" - - ", " - ").replace("- -", "-");
    out.trim_start_matches([' ', '-', '_', ',']).trim().to_string()
}

/// Applica il modello (senza estensione né cartella di base).
pub fn render(template: &str, p: &Project, stem: &str, suffix: &str) -> String {
    let (title, year) = parse_title(stem);
    let (w, h) = cmdbuild::output_dims(p);
    let vals: Vec<(&str, String)> = vec![
        ("{titolo}", title),
        ("{anno}", year.map(|y| y.to_string()).unwrap_or_default()),
        ("{nome}", stem.to_string()),
        ("{risoluzione}", res_label(w, h)),
        ("{codec}", codec_label(p)),
        ("{hdr}", hdr_label(p)),
        ("{audio}", audio_label(p)),
        ("{encoder}", encoder_label(p)),
        ("{suffisso}", suffix.to_string()),
        ("{data}", today()),
    ];
    let mut s = template.to_string();
    for (k, v) in &vals {
        s = s.replace(k, v);
    }
    let segs: Vec<String> = s.split(['/', '\\']).map(tidy_segment).filter(|x| !x.is_empty()).collect();
    if segs.is_empty() {
        format!("{stem}{suffix}")
    } else {
        segs.join(std::path::MAIN_SEPARATOR_STR)
    }
}
