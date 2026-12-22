//! IA locale facoltativa.
//!
//! Steflix Studio non incorpora modelli: se sul PC (o in rete locale) è acceso un servizio compatibile, lo
//! interpella via API; altrimenti tutto funziona come prima.
//! - **Testo e immagini**: Basalt / Strata (API OpenAI, porta 8080), Ollama (11434), LM Studio (1234),
//!   o qualsiasi server compatibile OpenAI.
//! - **Audio**: VoiceStudio (porta 3900) o qualsiasi server con `/v1/audio/transcriptions` (Whisper).
//!
//! Le richieste passano da `curl` (già presente in Windows), come l'aggiornamento automatico.

use super::tools::Settings;
use super::updater::curl;
use super::util;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Service {
    /// openai | ollama | audio
    pub kind: String,
    /// Nome mostrato (Basalt / Strata, Ollama, LM Studio, VoiceStudio, …)
    pub name: String,
    pub url: String,
    pub models: Vec<String>,
    /// Modello che verrà usato
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AiStatus {
    pub enabled: bool,
    pub llm: Option<Service>,
    pub audio: Option<Service>,
    /// Tutti i servizi trovati
    pub found: Vec<Service>,
}

// ───────────────────────────── HTTP con curl ─────────────────────────────

fn split_code(out: &str) -> (u16, String) {
    let t = out.trim_end();
    match t.rfind('\n') {
        Some(p) => (t[p + 1..].trim().parse().unwrap_or(0), t[..p].to_string()),
        None => (t.parse().unwrap_or(0), String::new()),
    }
}

fn get(url: &str, timeout: f64) -> Option<(u16, String)> {
    let t = format!("{timeout}");
    let (o, _, _) = util::run_capture(&curl(), &["-s", "--max-time", &t, "-w", "\n%{http_code}", url]).ok()?;
    let (c, b) = split_code(&o);
    (c > 0).then_some((c, b))
}

/// Stringa JSON (con le virgolette) da testo qualsiasi
pub fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn post_json(url: &str, body: &str, timeout: f64) -> Result<(u16, String), String> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let tmp = std::env::temp_dir().join(format!("steflix-ai-{}-{n}.json", std::process::id()));
    std::fs::write(&tmp, body.as_bytes()).map_err(|e| e.to_string())?;
    let data = format!("@{}", tmp.display());
    let t = format!("{timeout}");
    let r = util::run_capture(&curl(), &["-s", "--max-time", &t, "-H", "Content-Type: application/json", "--data-binary", &data, "-w", "\n%{http_code}", url]);
    let _ = std::fs::remove_file(&tmp);
    let (o, e, _) = r?;
    let (c, b) = split_code(&o);
    if c == 0 {
        return Err(format!("Servizio non raggiungibile ({url}): {}", e.trim()));
    }
    Ok((c, b))
}

fn json(s: &str) -> Option<serde_json::Value> {
    serde_json::from_str(s).ok()
}

fn base(url: &str) -> String {
    url.trim().trim_end_matches('/').trim_end_matches("/v1").to_string()
}

// ───────────────────────────── scoperta ─────────────────────────────

/// Prova un indirizzo come servizio di testo/immagini: prima API di Ollama, poi API OpenAI
fn probe_llm(url: &str, timeout: f64) -> Option<Service> {
    let b = base(url);
    if let Some((200, body)) = get(&format!("{b}/api/tags"), timeout) {
        if let Some(v) = json(&body) {
            let models: Vec<String> = v["models"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default();
            return Some(Service { kind: "ollama".into(), name: "Ollama".into(), url: b, model: models.first().cloned().unwrap_or_default(), models });
        }
    }
    if let Some((200, body)) = get(&format!("{b}/v1/models"), timeout) {
        if let Some(v) = json(&body) {
            let models: Vec<String> = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect()).unwrap_or_default();
            let health = get(&format!("{b}/health"), timeout).map(|x| x.1.to_lowercase()).unwrap_or_default();
            let name = if health.contains("basalt") {
                "Basalt"
            } else if health.contains("strata") {
                "Strata"
            } else if b.ends_with(":8080") && !health.is_empty() {
                "Basalt / Strata"
            } else if b.ends_with(":1234") {
                "LM Studio"
            } else {
                "Server compatibile OpenAI"
            };
            return Some(Service { kind: "openai".into(), name: name.into(), url: b, model: models.first().cloned().unwrap_or_default(), models });
        }
    }
    None
}

/// Prova un indirizzo come servizio audio (VoiceStudio o compatibile OpenAI)
fn probe_audio(url: &str, timeout: f64) -> Option<Service> {
    let b = base(url);
    if let Some((200, body)) = get(&format!("{b}/.well-known/voicestudio-speech"), timeout) {
        if body.contains("voicestudio") || json(&body).is_some() {
            return Some(Service { kind: "audio".into(), name: "VoiceStudio".into(), url: b, models: vec![], model: String::new() });
        }
    }
    // server Whisper compatibili OpenAI (speaches, faster-whisper-server, …): elencano modelli whisper
    if let Some((200, body)) = get(&format!("{b}/v1/models"), timeout) {
        if let Some(v) = json(&body) {
            let models: Vec<String> = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).filter(|m| m.to_lowercase().contains("whisper")).collect()).unwrap_or_default();
            if !models.is_empty() {
                return Some(Service { kind: "audio".into(), name: "Server Whisper".into(), url: b, model: models[0].clone(), models });
            }
        }
    }
    None
}

/// Cerca i servizi: prima gli indirizzi indicati nelle impostazioni, poi le porte note sul PC
pub fn discover(s: &Settings) -> AiStatus {
    let mut st = AiStatus { enabled: s.ai_enabled, ..Default::default() };
    if !s.ai_enabled {
        return st;
    }
    let mut llm_urls: Vec<String> = Vec::new();
    if !s.ai_llm_url.trim().is_empty() {
        llm_urls.push(s.ai_llm_url.clone());
    }
    for p in [8080, 11434, 1234] {
        llm_urls.push(format!("http://127.0.0.1:{p}"));
    }
    let mut audio_urls: Vec<String> = Vec::new();
    if !s.ai_audio_url.trim().is_empty() {
        audio_urls.push(s.ai_audio_url.clone());
    }
    audio_urls.push("http://127.0.0.1:3900".into());
    audio_urls.push("http://127.0.0.1:8000".into());
    // le prove in parallelo (ognuna attende al massimo poco più di un secondo)
    let llm: Vec<Option<Service>> = std::thread::scope(|sc| {
        let hs: Vec<_> = llm_urls.iter().map(|u| sc.spawn(move || probe_llm(u, 1.5))).collect();
        hs.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    let aud: Vec<Option<Service>> = std::thread::scope(|sc| {
        let hs: Vec<_> = audio_urls.iter().map(|u| sc.spawn(move || probe_audio(u, 1.5))).collect();
        hs.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    for sv in llm.into_iter().flatten() {
        if !st.found.iter().any(|f| f.url == sv.url) {
            st.found.push(sv);
        }
    }
    for sv in aud.into_iter().flatten() {
        if !st.found.iter().any(|f| f.url == sv.url && f.kind == sv.kind) {
            st.found.push(sv);
        }
    }
    let mut l = st.found.iter().find(|f| f.kind != "audio").cloned();
    if let Some(sv) = l.as_mut() {
        if !s.ai_llm_model.trim().is_empty() {
            sv.model = s.ai_llm_model.clone();
        }
    }
    let mut a = st.found.iter().find(|f| f.kind == "audio").cloned();
    if let Some(sv) = a.as_mut() {
        if !s.ai_audio_model.trim().is_empty() {
            sv.model = s.ai_audio_model.clone();
        }
    }
    st.llm = l;
    st.audio = a;
    st
}

// ───────────────────────────── chat (testo e immagini) ─────────────────────────────

/// Domanda al modello; `images` sono JPEG in base64. Temperatura 0: risposte ripetibili.
pub fn chat(sv: &Service, system: &str, prompt: &str, images: &[String], max_tokens: u32, timeout: f64) -> Result<String, String> {
    let sys_msg = if system.is_empty() { String::new() } else { format!("{{\"role\":\"system\",\"content\":{}}},", js(system)) };
    if sv.kind == "ollama" {
        let imgs = if images.is_empty() { String::new() } else { format!(",\"images\":[{}]", images.iter().map(|i| js(i)).collect::<Vec<_>>().join(",")) };
        let body = format!(
            "{{\"model\":{},\"stream\":false,\"options\":{{\"temperature\":0,\"num_predict\":{max_tokens}}},\"messages\":[{sys_msg}{{\"role\":\"user\",\"content\":{}{imgs}}}]}}",
            js(&sv.model),
            js(prompt)
        );
        let (c, b) = post_json(&format!("{}/api/chat", sv.url), &body, timeout)?;
        if c != 200 {
            return Err(format!("{} ha risposto {c}: {}", sv.name, b.chars().take(300).collect::<String>()));
        }
        let v = json(&b).ok_or("Risposta non valida")?;
        return Ok(strip_think(v["message"]["content"].as_str().unwrap_or("")));
    }
    let user = if images.is_empty() {
        js(prompt)
    } else {
        let mut parts = vec![format!("{{\"type\":\"text\",\"text\":{}}}", js(prompt))];
        for im in images {
            parts.push(format!("{{\"type\":\"image_url\",\"image_url\":{{\"url\":{}}}}}", js(&format!("data:image/jpeg;base64,{im}"))));
        }
        format!("[{}]", parts.join(","))
    };
    let body = format!(
        "{{\"model\":{},\"temperature\":0,\"max_tokens\":{max_tokens},\"stream\":false,\"messages\":[{sys_msg}{{\"role\":\"user\",\"content\":{user}}}]}}",
        js(&sv.model)
    );
    let (c, b) = post_json(&format!("{}/v1/chat/completions", sv.url), &body, timeout)?;
    if c != 200 {
        return Err(format!("{} ha risposto {c}: {}", sv.name, b.chars().take(300).collect::<String>()));
    }
    let v = json(&b).ok_or("Risposta non valida")?;
    Ok(strip_think(v["choices"].as_array().and_then(|a| a.first()).map(|x| x["message"]["content"].as_str().unwrap_or("")).unwrap_or("")))
}

/// Alcuni modelli "ragionano" prima di rispondere (<think>…</think>): si tiene solo la risposta
fn strip_think(t: &str) -> String {
    match t.rfind("</think>") {
        Some(p) => t[p + 8..].trim().to_string(),
        None => t.trim().to_string(),
    }
}

pub fn llm_or_err(s: &Settings) -> Result<Service, String> {
    discover(s).llm.ok_or_else(|| "Nessuna IA locale trovata (Basalt, Strata, Ollama, LM Studio…). Avviala o indica l'indirizzo in Impostazioni › IA locale.".to_string())
}

pub fn audio_or_err(s: &Settings) -> Result<Service, String> {
    discover(s).audio.ok_or_else(|| "Nessun servizio audio trovato (VoiceStudio o server Whisper). Avvialo o indica l'indirizzo in Impostazioni › IA locale.".to_string())
}

fn lang_name(ui: &str) -> &'static str {
    match ui {
        "en" => "English",
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        _ => "Italian",
    }
}

/// Spiegazione di un errore di codifica nella lingua dell'interfaccia
pub fn explain_error(s: &Settings, ui_lang: &str, command: &str, log: &str) -> Result<String, String> {
    let sv = llm_or_err(s)?;
    let tail: String = log.lines().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    let system = format!(
        "You are an expert in video encoding (ffmpeg, NVEncC, x265, SVT-AV1, VapourSynth, mkvmerge). \
         Answer in {} in at most 8 short lines: what went wrong, the most likely cause and what to change. \
         Be concrete; do not invent options that do not exist.",
        lang_name(ui_lang)
    );
    let prompt = format!("Command:\n{}\n\nLast lines of the log:\n{}", command.chars().take(3000).collect::<String>(), tail);
    chat(&sv, &system, &prompt, &[], 600, 180.0)
}

/// Seconda opinione su due fotogrammi: sono la stessa inquadratura nello stesso istante?
pub fn same_moment(sv: &Service, a_jpeg_b64: &str, b_jpeg_b64: &str) -> Result<(bool, String), String> {
    let system = "You compare two video frames from two editions of the same film (different colour grading, sharpness and slightly different framing are normal). Reply ONLY with JSON: {\"same\": true|false, \"reason\": \"short reason\"}. same=true only if they show the same shot at the same moment: same people/objects in the same positions and poses. If a person or object is present in only one, or mouths/poses clearly differ, or they are different shots, same=false.";
    let r = chat(sv, system, "Image 1 is the guide edition, image 2 the HD edition.", &[a_jpeg_b64.to_string(), b_jpeg_b64.to_string()], 120, 120.0)?;
    let low = r.to_lowercase();
    let v = r.find('{').and_then(|p| r.rfind('}').map(|q| &r[p..=q])).and_then(json);
    if let Some(v) = v {
        if let Some(b) = v["same"].as_bool() {
            return Ok((b, v["reason"].as_str().unwrap_or("").to_string()));
        }
    }
    if low.contains("\"same\": false") || low.contains("false") {
        return Ok((false, r));
    }
    if low.contains("true") {
        return Ok((true, r));
    }
    Err(format!("Risposta non interpretabile: {}", r.chars().take(200).collect::<String>()))
}

// ───────────────────────────── trascrizione e lingua ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Transcript {
    pub text: String,
    /// lingua dichiarata dal servizio (se la dà)
    pub language: String,
    pub segments: Vec<Segment>,
}

pub fn transcribe(sv: &Service, wav: &Path) -> Result<Transcript, String> {
    let url = format!("{}/v1/audio/transcriptions", sv.url);
    let file = format!("file=@{}", wav.display());
    let model = format!("model={}", if sv.model.is_empty() { "whisper-1" } else { &sv.model });
    let mut last = String::new();
    for fmt in ["verbose_json", "json"] {
        let rf = format!("response_format={fmt}");
        let (o, e, _) = util::run_capture(&curl(), &["-s", "--max-time", "300", "-F", &file, "-F", &model, "-F", &rf, "-w", "\n%{http_code}", &url])?;
        let (c, b) = split_code(&o);
        if c == 200 {
            if let Some(v) = json(&b) {
                let segments = v["segments"]
                    .as_array()
                    .map(|a| a.iter().map(|x| Segment { start: x["start"].as_f64().unwrap_or(0.0), end: x["end"].as_f64().unwrap_or(0.0), text: x["text"].as_str().unwrap_or("").trim().to_string() }).collect())
                    .unwrap_or_default();
                return Ok(Transcript { text: v["text"].as_str().unwrap_or("").trim().to_string(), language: v["language"].as_str().unwrap_or("").to_string(), segments });
            }
            if !b.trim().is_empty() && !b.trim_start().starts_with('{') {
                return Ok(Transcript { text: b.trim().to_string(), ..Default::default() });
            }
        }
        last = if c == 0 { e } else { format!("{c} {}", b.chars().take(200).collect::<String>()) };
    }
    Err(format!("Trascrizione non riuscita ({}): {}", sv.name, last.trim()))
}

/// Codice ISO 639-2 da nome o codice di lingua ("italian", "it", "ita", "Italiano"…)
pub fn iso639_2(s: &str) -> String {
    let l = s.trim().to_lowercase();
    let t = [
        ("ita", &["it", "ita", "italian", "italiano"][..]),
        ("eng", &["en", "eng", "english", "inglese"]),
        ("jpn", &["ja", "jpn", "japanese", "giapponese"]),
        ("fre", &["fr", "fra", "fre", "french", "francese", "français"]),
        ("ger", &["de", "deu", "ger", "german", "tedesco", "deutsch"]),
        ("spa", &["es", "spa", "spanish", "spagnolo", "español"]),
        ("por", &["pt", "por", "portuguese", "portoghese"]),
        ("rus", &["ru", "rus", "russian", "russo"]),
        ("chi", &["zh", "chi", "zho", "chinese", "cinese"]),
        ("kor", &["ko", "kor", "korean", "coreano"]),
        ("dut", &["nl", "nld", "dut", "dutch", "olandese"]),
        ("pol", &["pl", "pol", "polish", "polacco"]),
        ("swe", &["sv", "swe", "swedish", "svedese"]),
        ("ara", &["ar", "ara", "arabic", "arabo"]),
        ("hin", &["hi", "hin", "hindi"]),
    ];
    for (code, names) in t {
        if names.iter().any(|n| *n == l) {
            return code.into();
        }
    }
    String::new()
}

/// Lingua dal testo: alfabeto, poi parole frequenti delle lingue con alfabeto latino
pub fn guess_language(text: &str) -> String {
    let (mut kana, mut hangul, mut han, mut cyr, mut arab, mut latin) = (0, 0, 0, 0, 0, 0);
    for c in text.chars() {
        match c as u32 {
            0x3040..=0x30FF => kana += 1,
            0xAC00..=0xD7AF => hangul += 1,
            0x4E00..=0x9FFF => han += 1,
            0x0400..=0x04FF => cyr += 1,
            0x0600..=0x06FF => arab += 1,
            _ if c.is_ascii_alphabetic() || ('À'..='ÿ').contains(&c) => latin += 1,
            _ => {}
        }
    }
    let total = (kana + hangul + han + cyr + arab + latin).max(1);
    if (kana + han) * 3 > total {
        return if kana > 0 { "jpn".into() } else { "chi".into() };
    }
    if hangul * 3 > total {
        return "kor".into();
    }
    if cyr * 3 > total {
        return "rus".into();
    }
    if arab * 3 > total {
        return "ara".into();
    }
    let words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).map(String::from).collect();
    if words.len() < 5 {
        return String::new();
    }
    let lists: [(&str, &[&str]); 7] = [
        ("ita", &["il", "che", "non", "di", "la", "è", "un", "per", "sono", "questo", "lo", "una", "ma", "gli", "mi", "ci", "della", "anche", "cosa", "ho"]),
        ("eng", &["the", "and", "you", "is", "that", "it", "to", "of", "what", "this", "we", "have", "are", "not", "with", "be", "your", "he", "was", "do"]),
        ("fre", &["le", "et", "les", "est", "pas", "je", "vous", "que", "une", "des", "il", "ce", "nous", "dans", "pour", "qui", "sur", "mais", "bien", "suis"]),
        ("ger", &["der", "die", "und", "ich", "das", "ist", "nicht", "sie", "es", "wir", "zu", "ein", "mit", "den", "was", "auf", "haben", "auch", "noch", "mir"]),
        ("spa", &["el", "que", "de", "no", "la", "es", "y", "en", "lo", "un", "por", "qué", "me", "una", "los", "se", "con", "para", "está", "pero"]),
        ("por", &["não", "que", "de", "o", "a", "é", "um", "eu", "você", "para", "isso", "com", "uma", "os", "se", "do", "da", "mas", "está", "em"]),
        ("dut", &["de", "het", "een", "ik", "je", "niet", "dat", "is", "en", "van", "wat", "we", "zijn", "op", "maar", "hij", "met", "voor", "ze", "er"]),
    ];
    let mut best = (0usize, "");
    for (code, l) in lists {
        let n = words.iter().filter(|w| l.contains(&w.as_str())).count();
        if n > best.0 {
            best = (n, code);
        }
    }
    if best.0 * 10 >= words.len() {
        best.1.to_string()
    } else {
        String::new()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct LangResult {
    /// ISO 639-2 (vuoto = non riconosciuta)
    pub language: String,
    /// Frase di esempio trascritta
    pub sample: String,
    /// Chi l'ha decisa: servizio | testo | ia
    pub method: String,
}

/// Lingua di una traccia audio: 40 s dal 35% del film, trascritti dal servizio audio
pub fn detect_track_language(s: &Settings, path: &str, audio_order: u32, duration: f64) -> Result<LangResult, String> {
    let sv = audio_or_err(s)?;
    let ffmpeg = super::tools::require(s, "ffmpeg")?;
    let wav = std::env::temp_dir().join(format!("steflix-lang-{}-{}.wav", std::process::id(), audio_order));
    let start = (duration * 0.35).max(0.0);
    let args: Vec<String> = vec![
        "-hide_banner".into(), "-nostdin".into(), "-loglevel".into(), "error".into(), "-y".into(),
        "-ss".into(), format!("{start:.2}"), "-t".into(), "40".into(), "-i".into(), path.into(),
        "-map".into(), format!("0:a:{audio_order}"), "-vn".into(), "-ac".into(), "1".into(), "-ar".into(), "16000".into(),
        wav.display().to_string(),
    ];
    let (_, e, ok) = util::run_capture_bytes(&ffmpeg, &args)?;
    if !ok || !wav.is_file() {
        return Err(format!("Estrazione dell'audio non riuscita: {}", e.trim()));
    }
    let tr = transcribe(&sv, &wav);
    let _ = std::fs::remove_file(&wav);
    let tr = tr?;
    let sample: String = tr.text.chars().take(160).collect();
    let mut lang = iso639_2(&tr.language);
    let mut method = "servizio";
    if lang.is_empty() {
        lang = guess_language(&tr.text);
        method = "testo";
    }
    if lang.is_empty() && !tr.text.trim().is_empty() {
        if let Some(l) = discover(s).llm {
            if let Ok(r) = chat(&l, "Reply with only the ISO 639-1 code of the language of the text (e.g. it, en, ja).", &tr.text.chars().take(1500).collect::<String>(), &[], 10, 60.0) {
                lang = iso639_2(r.trim().trim_matches('.'));
                method = "ia";
            }
        }
    }
    Ok(LangResult { language: lang, sample, method: method.into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lingue_dal_testo() {
        assert_eq!(guess_language("Non so che cosa sia questo, ma è una cosa per me molto strana e non mi piace"), "ita");
        assert_eq!(guess_language("What is this? I have no idea what you are talking about, and it is not my problem"), "eng");
        assert_eq!(guess_language("これは何ですか？わかりません。潜水艦は深海へ向かいます"), "jpn");
        assert_eq!(iso639_2("Japanese"), "jpn");
        assert_eq!(iso639_2("it"), "ita");
        assert_eq!(split_code("{\"a\":1}\n200"), (200, "{\"a\":1}".to_string()));
        assert_eq!(js("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
