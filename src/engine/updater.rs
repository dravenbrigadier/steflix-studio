//! Aggiornamento di codec e strumenti esterni (cartella `tools`).
//!
//! Usa solo strumenti già presenti in Windows: `curl.exe` per scaricare e `tar.exe` per estrarre
//! (zip e, su Windows 11, anche 7z). Per i .7z, se `tar` non basta, scarica la versione minima di
//! 7-Zip (`7zr.exe`) in `tools\7zip`. Prima di sostituire uno strumento ne conserva una copia in
//! `tools\_backup`; se la nuova versione non supera la verifica, rimette automaticamente la vecchia.

use super::tools::{self, Settings};
use super::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Come si trova l'ultima versione di uno strumento
#[derive(Clone, Copy)]
enum Source {
    /// Release più recente di un repository GitHub; l'asset va scelto con `pick`
    Github { repo: &'static str, pick: fn(&str) -> bool },
    /// Build quotidiane master di ffmpeg di BtbN (statiche, GPL)
    BtbnFfmpeg,
    /// MKVToolNix portatile dal sito ufficiale
    Mkvtoolnix,
    /// Non aggiornabile automaticamente
    Manual { note: &'static str },
}

struct Updatable {
    /// id dello strumento in `tools::TOOLS`
    id: &'static str,
    /// altri strumenti che stanno nella stessa cartella (es. ffprobe con ffmpeg)
    also: &'static [&'static str],
    label: &'static str,
    /// nome della cartella dentro `tools` se lo strumento non è ancora installato
    folder: &'static str,
    /// eseguibile principale da cercare nel pacchetto scaricato
    exe: &'static str,
    source: Source,
    homepage: &'static str,
}

fn pick_nvencc(n: &str) -> bool {
    n.starts_with("NVEncC_") && n.ends_with("_x64.7z")
}
fn pick_qsvencc(n: &str) -> bool {
    n.starts_with("QSVEncC_") && n.ends_with("_x64.7z")
}
fn pick_vceencc(n: &str) -> bool {
    n.starts_with("VCEEncC_") && n.ends_with("_x64.7z")
}
fn pick_dovi(n: &str) -> bool {
    n.starts_with("dovi_tool-") && n.contains("x86_64-pc-windows") && n.ends_with(".zip")
}
fn pick_hdr10p(n: &str) -> bool {
    n.starts_with("hdr10plus_tool-") && n.contains("x86_64-pc-windows") && n.ends_with(".zip")
}

const LIST: &[Updatable] = &[
    Updatable { id: "nvencc", also: &[], label: "NVEncC (NVIDIA)", folder: "NVEncC", exe: "NVEncC64.exe", source: Source::Github { repo: "rigaya/NVEnc", pick: pick_nvencc }, homepage: "https://github.com/rigaya/NVEnc/releases" },
    Updatable { id: "qsvencc", also: &[], label: "QSVEncC (Intel)", folder: "QSVEncC", exe: "QSVEncC64.exe", source: Source::Github { repo: "rigaya/QSVEnc", pick: pick_qsvencc }, homepage: "https://github.com/rigaya/QSVEnc/releases" },
    Updatable { id: "vceencc", also: &[], label: "VCEEncC (AMD)", folder: "VCEEncC", exe: "VCEEncC64.exe", source: Source::Github { repo: "rigaya/VCEEnc", pick: pick_vceencc }, homepage: "https://github.com/rigaya/VCEEnc/releases" },
    Updatable { id: "ffmpeg", also: &["ffprobe"], label: "ffmpeg + ffprobe (build master)", folder: "ffmpeg", exe: "ffmpeg.exe", source: Source::BtbnFfmpeg, homepage: "https://github.com/BtbN/FFmpeg-Builds/releases" },
    Updatable { id: "mkvmerge", also: &[], label: "MKVToolNix", folder: "MKVToolNix", exe: "mkvmerge.exe", source: Source::Mkvtoolnix, homepage: "https://mkvtoolnix.download/" },
    Updatable { id: "dovi_tool", also: &[], label: "dovi_tool (Dolby Vision)", folder: "DoVi_Tool", exe: "dovi_tool.exe", source: Source::Github { repo: "quietvoid/dovi_tool", pick: pick_dovi }, homepage: "https://github.com/quietvoid/dovi_tool/releases" },
    Updatable { id: "hdr10plus_tool", also: &[], label: "hdr10plus_tool (HDR10+)", folder: "HDR10Plus_Tool", exe: "hdr10plus_tool.exe", source: Source::Github { repo: "quietvoid/hdr10plus_tool", pick: pick_hdr10p }, homepage: "https://github.com/quietvoid/hdr10plus_tool/releases" },
    Updatable { id: "x265", also: &[], label: "x265 CLI", folder: "x265", exe: "x265.exe", source: Source::Manual { note: "Build modificate (Patman/DJATOM) senza un canale ufficiale: si aggiornano a mano copiando il nuovo x265.exe." }, homepage: "https://github.com/Patman86/x265-Mod-by-Patman/releases" },
    Updatable { id: "x264", also: &[], label: "x264 CLI", folder: "x264", exe: "x264.exe", source: Source::Manual { note: "Nessun canale ufficiale di build per Windows: si aggiorna a mano." }, homepage: "https://artifacts.videolan.org/x264/release-win64/" },
    Updatable { id: "svtav1", also: &[], label: "SVT-AV1 CLI", folder: "SvtAv1EncApp", exe: "SvtAv1EncApp.exe", source: Source::Manual { note: "Si aggiorna a mano (le build Windows cambiano spesso nome e fonte)." }, homepage: "https://gitlab.com/AOMediaCodec/SVT-AV1/-/releases" },
    Updatable { id: "vspipe", also: &[], label: "VapourSynth + plugin", folder: "VapourSynth", exe: "vspipe.exe", source: Source::Manual { note: "Script e plugin dipendono dalla versione di VapourSynth: aggiornarli insieme a mano evita incompatibilità." }, homepage: "https://github.com/vapoursynth/vapoursynth/releases" },
];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct UpdInfo {
    pub id: String,
    pub label: String,
    pub installed: String,
    pub latest: String,
    /// aggiornato | disponibile | manuale | errore | assente
    pub status: String,
    pub note: String,
    pub url: String,
    pub asset: String,
    pub size: u64,
    /// impronta SHA-256 pubblicata dalla fonte (vuota se non disponibile)
    pub sha256: String,
    pub homepage: String,
    pub folder: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct UpdProgress {
    pub id: String,
    /// download | estrazione | installazione | verifica | fatto | errore
    pub phase: String,
    pub percent: f64,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct BackupInfo {
    pub id: String,
    pub label: String,
    pub name: String,
    pub version: String,
    pub date: String,
    pub path: String,
}

// ───────────────────────────── utilità ─────────────────────────────

/// Cartella `tools` in uso (impostazioni o accanto al programma)
pub fn tools_root(s: &Settings) -> PathBuf {
    if !s.tools_dir.is_empty() {
        return PathBuf::from(&s.tools_dir);
    }
    util::exe_dir().join("tools")
}

/// Prima sequenza numerica "1.2.3" trovata nel testo
pub fn version_of(text: &str) -> Vec<u32> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            let part = text[start..i].trim_end_matches('.');
            let nums: Vec<u32> = part.split('.').filter_map(|x| x.parse().ok()).collect();
            if nums.len() >= 2 || (nums.len() == 1 && nums[0] < 1000) {
                return nums;
            }
        } else {
            i += 1;
        }
    }
    Vec::new()
}

/// Confronto di versioni: -1 se a<b, 0 se uguali, 1 se a>b
pub fn cmp_version(a: &[u32], b: &[u32]) -> i32 {
    let n = a.len().max(b.len());
    for k in 0..n {
        let x = a.get(k).copied().unwrap_or(0);
        let y = b.get(k).copied().unwrap_or(0);
        if x < y {
            return -1;
        }
        if x > y {
            return 1;
        }
    }
    0
}

/// "N-129410" dalla riga di versione o dal nome del pacchetto di una build master di ffmpeg
pub fn ffmpeg_build(text: &str) -> String {
    if let Some(i) = text.find("N-") {
        let d: String = text[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if !d.is_empty() {
            return format!("N-{d}");
        }
    }
    String::new()
}

/// Numeri confrontabili: per le build master di ffmpeg il numero N, altrimenti la versione
pub fn ver_key(text: &str) -> Vec<u32> {
    let b = ffmpeg_build(text);
    if !b.is_empty() {
        return vec![b[2..].parse().unwrap_or(0)];
    }
    version_of(text)
}

fn vstr(v: &[u32]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(".")
}

pub fn curl() -> PathBuf {
    if cfg!(windows) {
        let sys = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let p = sys.join("System32").join("curl.exe");
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from("curl")
}

pub fn tar() -> PathBuf {
    if cfg!(windows) {
        let sys = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let p = sys.join("System32").join("tar.exe");
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from("tar")
}

fn digest(a: &serde_json::Value) -> String {
    a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|h| h.to_lowercase()).unwrap_or_default()
}

/// SHA-256 di un file con gli strumenti di sistema (certutil su Windows, sha256sum altrove)
pub fn file_sha256(p: &Path) -> Result<String, String> {
    let ps = p.display().to_string();
    let (o, e, ok) = if cfg!(windows) {
        util::run_capture(Path::new("certutil"), &["-hashfile", &ps, "SHA256"])?
    } else {
        util::run_capture(Path::new("sha256sum"), &[&ps])?
    };
    if !ok {
        return Err(format!("Calcolo dell'impronta non riuscito: {}", e.trim()));
    }
    for line in o.lines() {
        let h: String = line.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let h = h.split(|c: char| !c.is_ascii_hexdigit()).next().unwrap_or("").to_lowercase();
        if h.len() == 64 {
            return Ok(h);
        }
    }
    Err("Impronta SHA-256 non leggibile".into())
}

fn http_get(url: &str) -> Result<String, String> {
    let (o, e, ok) = util::run_capture(
        &curl(),
        &["-sSL", "-f", "--max-time", "30", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: SteflixStudio-updater", url],
    )?;
    if !ok {
        return Err(format!("Richiesta non riuscita ({url}): {}", e.trim()));
    }
    Ok(o)
}

fn parse_json(s: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str::<serde_json::Value>(s).map_err(|e| format!("Risposta non valida: {e}"))
}

/// Versione installata leggendo la riga di versione dello strumento
fn installed_version(s: &Settings, id: &str) -> (Option<PathBuf>, String) {
    let Some(path) = tools::resolve(s, id) else { return (None, String::new()) };
    let d = tools::def(id);
    let args: Vec<&str> = d.map(|d| d.version_args.to_vec()).unwrap_or_else(|| vec!["--version"]);
    let mut v = String::new();
    if let Ok((o, e, _)) = util::run_capture(&path, &args) {
        let text = format!("{o}\n{e}");
        let line = text.lines().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("").to_string();
        v = match id {
            // "NVEncC (x64) 9.35 (r4120) by rigaya" → salta "x64"
            "nvencc" | "qsvencc" | "vceencc" => line.split(')').nth(1).map(|x| vstr(&version_of(x))).unwrap_or_default(),
            "ffmpeg" | "ffprobe" => {
                let b = ffmpeg_build(&line);
                if b.is_empty() { vstr(&version_of(&line)) } else { b }
            }
            _ => vstr(&version_of(&line)),
        };
        if v.is_empty() {
            v = line.chars().take(40).collect();
        }
    }
    (Some(path), v)
}

// ───────────────────────────── controllo ─────────────────────────────

fn latest_for(u: &Updatable) -> Result<(String, String, String, u64, String), String> {
    match u.source {
        Source::Github { repo, pick } => {
            let j = parse_json(&http_get(&format!("https://api.github.com/repos/{repo}/releases/latest"))?)?;
            let tag = j["tag_name"].as_str().unwrap_or("").to_string();
            let assets = j["assets"].as_array().cloned().unwrap_or_default();
            let a = assets
                .iter()
                .find(|a| pick(a["name"].as_str().unwrap_or("")))
                .ok_or_else(|| format!("Nessun pacchetto Windows x64 nella versione {tag}"))?;
            Ok((
                vstr(&version_of(&tag)),
                a["browser_download_url"].as_str().unwrap_or("").to_string(),
                a["name"].as_str().unwrap_or("").to_string(),
                a["size"].as_u64().unwrap_or(0),
                digest(a),
            ))
        }
        Source::BtbnFfmpeg => {
            // build quotidiane "master" (come quella fornita): ffmpeg-N-129410-g7deb6639f9-win64-gpl.zip
            let j = parse_json(&http_get("https://api.github.com/repos/BtbN/FFmpeg-Builds/releases?per_page=4")?)?;
            for rel in j.as_array().cloned().unwrap_or_default() {
                if !rel["tag_name"].as_str().unwrap_or("").starts_with("autobuild-") {
                    continue;
                }
                for a in rel["assets"].as_array().cloned().unwrap_or_default() {
                    let n = a["name"].as_str().unwrap_or("").to_string();
                    if n.starts_with("ffmpeg-N-") && n.ends_with("-win64-gpl.zip") {
                        return Ok((ffmpeg_build(&n), a["browser_download_url"].as_str().unwrap_or("").into(), n.clone(), a["size"].as_u64().unwrap_or(0), digest(&a)));
                    }
                }
            }
            Err("Nessuna build di ffmpeg trovata".into())
        }
        Source::Mkvtoolnix => {
            let x = http_get("https://mkvtoolnix.download/latest-release.xml")?;
            let ver = x.split("<version>").nth(1).and_then(|r| r.split("</version>").next()).map(|v| v.trim().to_string()).ok_or("Versione di MKVToolNix non trovata")?;
            let name = format!("mkvtoolnix-64-bit-{ver}.zip");
            let url = format!("https://mkvtoolnix.download/windows/releases/{ver}/{name}");
            let sha = http_get(&format!("{url}.sha256")).ok().and_then(|t| t.split_whitespace().next().map(|h| h.to_lowercase())).filter(|h| h.len() == 64).unwrap_or_default();
            Ok((vstr(&version_of(&ver)), url, name, 0, sha))
        }
        Source::Manual { .. } => Err("manuale".into()),
    }
}

/// Controlla tutte le versioni (in parallelo)
pub fn check(s: &Settings) -> Vec<UpdInfo> {
    let handles: Vec<_> = LIST
        .iter()
        .map(|u| {
            let s = s.clone();
            std::thread::spawn(move || {
                let (path, installed) = installed_version(&s, u.id);
                let mut info = UpdInfo {
                    id: u.id.into(),
                    label: u.label.into(),
                    installed: installed.clone(),
                    homepage: u.homepage.into(),
                    folder: path
                        .as_ref()
                        .and_then(|p| folder_of(&s, p, u))
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| tools_root(&s).join(u.folder).display().to_string()),
                    ..Default::default()
                };
                if let Source::Manual { note } = u.source {
                    info.status = if path.is_some() { "manuale".into() } else { "assente".into() };
                    info.note = note.into();
                    return info;
                }
                match latest_for(u) {
                    Ok((latest, url, asset, size, sha)) => {
                        info.sha256 = sha;
                        info.latest = latest.clone();
                        info.url = url;
                        info.asset = asset;
                        info.size = size;
                        let iv = ver_key(&installed);
                        info.status = if path.is_none() {
                            "assente".into()
                        } else if iv.is_empty() || cmp_version(&iv, &ver_key(&latest)) < 0 {
                            "disponibile".into()
                        } else {
                            "aggiornato".into()
                        };
                    }
                    Err(e) => {
                        info.status = "errore".into();
                        info.note = e;
                    }
                }
                info
            })
        })
        .collect();
    handles.into_iter().filter_map(|h| h.join().ok()).collect()
}

/// Cartella dello strumento dentro `tools` (quella che contiene l'eseguibile, o la sua prima sottocartella)
fn folder_of(s: &Settings, exe: &Path, u: &Updatable) -> Option<PathBuf> {
    let root = tools_root(s);
    let rel = exe.strip_prefix(&root).ok()?;
    let first = rel.components().next()?;
    let p = root.join(first.as_os_str());
    if p.is_dir() {
        Some(p)
    } else {
        Some(root.join(u.folder))
    }
}

// ───────────────────────────── aggiornamento ─────────────────────────────

fn download(url: &str, dest: &Path, size: u64, id: &str, emit: &dyn Fn(UpdProgress)) -> Result<(), String> {
    let _ = std::fs::remove_file(dest);
    let mut cmd = std::process::Command::new(curl());
    cmd.args(["-sSL", "-f", "--retry", "3", "--connect-timeout", "20", "-A", "SteflixStudio-updater", "-o"])
        .arg(dest)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    util::prepare_command(&mut cmd, "normal");
    let mut child = cmd.spawn().map_err(|e| format!("curl non avviabile: {e}"))?;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                if !st.success() {
                    return Err(format!("Download non riuscito: {}", err.trim()));
                }
                break;
            }
            Ok(None) => {
                let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                let pc = if size > 0 { (got as f64 / size as f64 * 100.0).min(99.0) } else { -1.0 };
                emit(UpdProgress { id: id.into(), phase: "download".into(), percent: pc, message: format!("Scaricati {:.1} MB", got as f64 / 1048576.0) });
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// 7zr.exe (7-Zip minimo) in tools\7zip, scaricato al primo bisogno
fn sevenzip(s: &Settings) -> Result<PathBuf, String> {
    let p = tools_root(s).join("7zip").join(util::exe_name("7zr"));
    if p.is_file() {
        return Ok(p);
    }
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let (_, e, ok) = util::run_capture(&curl(), &["-sSL", "-f", "-o", &p.display().to_string(), "https://www.7-zip.org/a/7zr.exe"])?;
    if !ok || !p.is_file() {
        return Err(format!("Impossibile scaricare 7-Zip: {}", e.trim()));
    }
    Ok(p)
}

fn extract(s: &Settings, archive: &Path, dest: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dest);
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let a = archive.display().to_string();
    let d = dest.display().to_string();
    // tar di Windows (libarchive) estrae zip e, su Windows 11, anche 7z
    if let Ok((_, _, true)) = util::run_capture(&tar(), &["-xf", &a, "-C", &d]) {
        if std::fs::read_dir(dest).map(|mut r| r.next().is_some()).unwrap_or(false) {
            return Ok(());
        }
    }
    let lower = a.to_lowercase();
    if lower.ends_with(".7z") {
        let z = sevenzip(s)?;
        let (_, e, ok) = util::run_capture(&z, &["x", "-y", &format!("-o{d}"), &a])?;
        return if ok { Ok(()) } else { Err(format!("Estrazione 7z non riuscita: {}", e.trim())) };
    }
    if lower.ends_with(".zip") && !cfg!(windows) {
        let (_, e, ok) = util::run_capture(Path::new("unzip"), &["-q", "-o", &a, "-d", &d])?;
        return if ok { Ok(()) } else { Err(format!("Estrazione zip non riuscita: {}", e.trim())) };
    }
    Err("Formato del pacchetto non riconosciuto".into())
}

fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut dirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            dirs.push(p);
        } else if p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(name)).unwrap_or(false) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    dirs.into_iter().find_map(|d| find_file(&d, name, depth - 1))
}

fn stamp() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{t}")
}

fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to).map_err(|e| format!("Copia {}: {e}", from.display()))?;
    let _ = std::fs::remove_dir_all(from);
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

/// Verifica che la nuova versione funzioni (e, per ffmpeg, che abbia i filtri usati dal programma)
fn verify(s: &Settings, u: &Updatable, expect: &str) -> Result<String, String> {
    let (path, v) = installed_version(s, u.id);
    let path = path.ok_or("Eseguibile non trovato dopo l'installazione")?;
    if v.is_empty() {
        return Err("Lo strumento non risponde".into());
    }
    if !expect.is_empty() && cmp_version(&ver_key(&v), &ver_key(expect)) < 0 {
        return Err(format!("Versione inattesa: {v}"));
    }
    if u.id == "ffmpeg" {
        let (o, _, _) = util::run_capture(&path, &["-hide_banner", "-filters"])?;
        for f in ["zscale", "libvmaf", "tonemap"] {
            if !o.contains(&format!(" {f} ")) {
                return Err(format!("La nuova build di ffmpeg non ha il filtro {f}"));
            }
        }
        let (_, e, ok) = util::run_capture(&path, &["-hide_banner", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=1", "-c:v", "libx265", "-f", "null", "-"])?;
        if !ok {
            return Err(format!("Prova di codifica non riuscita: {}", e.trim()));
        }
    }
    for other in u.also {
        if tools::resolve(s, other).is_none() {
            return Err(format!("Manca {other} nel pacchetto"));
        }
    }
    Ok(v)
}

/// Aggiorna uno strumento: scarica, estrae, sostituisce la cartella (con copia di sicurezza), verifica.
pub fn update_one(s: &Settings, info: &UpdInfo, emit: &dyn Fn(UpdProgress)) -> Result<String, String> {
    let u = LIST.iter().find(|x| x.id == info.id).ok_or("Strumento sconosciuto")?;
    if info.url.is_empty() {
        return Err("Nessun pacchetto da scaricare".into());
    }
    let root = tools_root(s);
    let work = root.join("_aggiornamenti");
    let _ = std::fs::create_dir_all(&work);
    let archive = work.join(&info.asset);
    let say = |phase: &str, pc: f64, m: &str| emit(UpdProgress { id: u.id.into(), phase: phase.into(), percent: pc, message: m.into() });

    say("download", 0.0, &format!("Scarico {}…", info.asset));
    download(&info.url, &archive, info.size, u.id, emit)?;

    if !info.sha256.is_empty() {
        say("verifica", -1.0, "Controllo l'integrità del pacchetto (SHA-256)…");
        let h = file_sha256(&archive)?;
        if h != info.sha256 {
            let _ = std::fs::remove_file(&archive);
            return Err("Il pacchetto scaricato è danneggiato o diverso da quello pubblicato (SHA-256 non corrisponde): aggiornamento annullato".into());
        }
    }

    say("estrazione", -1.0, "Estraggo il pacchetto…");
    let staging = work.join(format!("{}_nuovo", u.folder));
    extract(s, &archive, &staging)?;
    let exe = find_file(&staging, &util::exe_name(u.exe.trim_end_matches(".exe")), 4).ok_or_else(|| format!("{} non trovato nel pacchetto", u.exe))?;
    let src_dir = exe.parent().unwrap().to_path_buf();

    say("installazione", -1.0, "Sostituisco la versione installata (con copia di sicurezza)…");
    let target = if info.folder.is_empty() { root.join(u.folder) } else { PathBuf::from(&info.folder) };
    let backups = root.join("_backup");
    let _ = std::fs::create_dir_all(&backups);
    let ver_tag = if info.installed.is_empty() { "?".to_string() } else { info.installed.replace(['/', '\\', ':', ' '], "_") };
    let backup = backups.join(format!("{}__{}__{}", u.id, ver_tag, stamp()));
    let had_old = target.is_dir();
    if had_old {
        move_dir(&target, &backup)?;
    }
    if let Err(e) = move_dir(&src_dir, &target) {
        if had_old {
            let _ = move_dir(&backup, &target);
        }
        return Err(e);
    }
    // MKVToolNix e simili: alcuni file (dati, lingue) stanno accanto all'eseguibile nella stessa cartella → già spostati

    say("verifica", -1.0, "Verifico la nuova versione…");
    match verify(s, u, &info.latest) {
        Ok(v) => {
            let _ = std::fs::remove_dir_all(&staging);
            let _ = std::fs::remove_file(&archive);
            prune_backups(&backups, u.id, 2);
            say("fatto", 100.0, &format!("Aggiornato alla versione {v}"));
            Ok(v)
        }
        Err(e) => {
            // ripristino automatico della versione precedente
            let _ = std::fs::remove_dir_all(&target);
            if had_old {
                let _ = move_dir(&backup, &target);
            }
            let _ = std::fs::remove_dir_all(&staging);
            let _ = std::fs::remove_file(&archive);
            say("errore", 0.0, &format!("{e} — ripristinata la versione precedente"));
            Err(format!("{e} — ripristinata la versione precedente"))
        }
    }
}

/// Aggiorna gli strumenti richiesti uno alla volta
pub fn update(s: &Settings, ids: &[String], emit: &dyn Fn(UpdProgress)) -> Vec<(String, Result<String, String>)> {
    let infos = check(s);
    let mut out = Vec::new();
    for id in ids {
        let r = match infos.iter().find(|i| &i.id == id) {
            Some(i) if i.status == "disponibile" || i.status == "aggiornato" || i.status == "assente" => update_one(s, i, emit),
            Some(i) => Err(if i.note.is_empty() { "Non aggiornabile automaticamente".into() } else { i.note.clone() }),
            None => Err("Strumento sconosciuto".into()),
        };
        if let Err(e) = &r {
            emit(UpdProgress { id: id.clone(), phase: "errore".into(), percent: 0.0, message: e.clone() });
        }
        out.push((id.clone(), r));
    }
    out
}

fn prune_backups(dir: &Path, id: &str, keep: usize) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with(&format!("{id}__"))).unwrap_or(false)).collect())
        .unwrap_or_default();
    v.sort();
    while v.len() > keep {
        let p = v.remove(0);
        let _ = std::fs::remove_dir_all(p);
    }
}

/// Copie di sicurezza disponibili
pub fn backups(s: &Settings) -> Vec<BackupInfo> {
    let dir = tools_root(s).join("_backup");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        let name = e.file_name().to_string_lossy().to_string();
        let parts: Vec<&str> = name.split("__").collect();
        if parts.len() != 3 {
            continue;
        }
        let label = LIST.iter().find(|u| u.id == parts[0]).map(|u| u.label).unwrap_or(parts[0]);
        let secs: u64 = parts[2].parse().unwrap_or(0);
        out.push(BackupInfo {
            id: parts[0].into(),
            label: label.into(),
            name: name.clone(),
            version: parts[1].replace('_', " "),
            date: util::fmt_epoch(secs),
            path: e.path().display().to_string(),
        });
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// Rimette una copia di sicurezza al posto della versione attuale (che a sua volta viene salvata)
pub fn restore(s: &Settings, name: &str) -> Result<String, String> {
    let root = tools_root(s);
    let b = root.join("_backup").join(name);
    if !b.is_dir() || name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err("Copia di sicurezza non trovata".into());
    }
    let id = name.split("__").next().unwrap_or("");
    let u = LIST.iter().find(|x| x.id == id).ok_or("Strumento sconosciuto")?;
    let (path, cur) = installed_version(s, u.id);
    let target = path.as_ref().and_then(|p| folder_of(s, p, u)).unwrap_or_else(|| root.join(u.folder));
    if target.is_dir() {
        let keep = root.join("_backup").join(format!("{}__{}__{}", u.id, if cur.is_empty() { "?".into() } else { cur.replace(['/', '\\', ':', ' '], "_") }, stamp()));
        move_dir(&target, &keep)?;
    }
    move_dir(&b, &target)?;
    let (_, v) = installed_version(s, u.id);
    Ok(v)
}
