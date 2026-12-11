//! Aggiornamento di Steflix Studio dalle Release di GitHub.
//!
//! Ogni Release del repository contiene:
//! - `SteflixStudio-<versione>-update.zip`: solo il programma (pochi MB), usato per aggiornare;
//! - `SteflixStudio-Setup-<versione>.exe`: l'installer completo con codec e plugin, per le nuove installazioni.
//!
//! Il programma in esecuzione non si può sovrascrivere, ma in Windows si può rinominare: il vecchio exe diventa
//! `*.exe.old` (cancellato al prossimo avvio) e il nuovo prende il suo posto. Basta poi riavviare.
//! Con un repository privato serve una chiave di accesso GitHub di sola lettura (Impostazioni).

use super::tools::Settings;
use super::updater::{cmp_version, curl, file_sha256, tar, version_of};
use super::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Percorso dell'eseguibile all'avvio (dopo lo scambio `current_exe` potrebbe indicare il file rinominato)
static APP_EXE: OnceLock<PathBuf> = OnceLock::new();

/// Chiave di disinstallazione creata dall'installer (Inno Setup, AppId)
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{83AE9E82-B9C3-46CB-BBA0-31D8265C2838}_is1";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppUpdate {
    pub current: String,
    pub latest: String,
    /// true = la versione pubblicata è più recente di quella in uso
    pub newer: bool,
    pub name: String,
    /// Note della versione (testo della Release, Markdown)
    pub notes: String,
    pub published: String,
    pub html_url: String,
    pub asset: String,
    /// Indirizzo API dell'allegato (funziona anche con i repository privati)
    pub asset_url: String,
    pub size: u64,
    pub sha256: String,
    /// zip = solo il programma | setup = installer completo
    pub kind: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct AppProgress {
    /// download | verifica | installazione | fatto | errore
    pub phase: String,
    pub percent: f64,
    pub message: String,
}

pub fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Da chiamare all'avvio: ricorda il percorso dell'exe e cancella i resti di un aggiornamento precedente
pub fn startup() {
    let exe = std::env::current_exe().unwrap_or_default();
    let _ = APP_EXE.set(exe.clone());
    if let Some(dir) = exe.parent() {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.ends_with(".exe.old") || (n.contains(".exe.old-")) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(work_dir());
}

/// Imposta a mano il percorso dell'exe (prove)
pub fn set_app_exe(p: PathBuf) {
    let _ = APP_EXE.set(p);
}

pub fn app_exe() -> PathBuf {
    APP_EXE.get().cloned().unwrap_or_else(|| std::env::current_exe().unwrap_or_default())
}

fn work_dir() -> PathBuf {
    util::config_dir().join("aggiornamento")
}

/// Intestazioni per GitHub, scritte in un file temporaneo: così la chiave non compare nella riga di comando
fn header_file(s: &Settings, accept: &str) -> Result<PathBuf, String> {
    let dir = work_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join(format!("h{}.txt", std::process::id()));
    let mut h = format!("Accept: {accept}\nX-GitHub-Api-Version: 2022-11-28\nUser-Agent: SteflixStudio/{}\n", current_version());
    if !s.update_token.trim().is_empty() {
        h.push_str(&format!("Authorization: Bearer {}\n", s.update_token.trim()));
    }
    std::fs::write(&p, h).map_err(|e| e.to_string())?;
    Ok(p)
}

fn repo(s: &Settings) -> Result<String, String> {
    let r = s.update_repo.trim().trim_start_matches("https://github.com/").trim_end_matches('/').trim_end_matches(".git").to_string();
    if r.split('/').filter(|x| !x.is_empty()).count() != 2 {
        return Err("Indica il repository degli aggiornamenti nel formato utente/repository (Impostazioni)".into());
    }
    Ok(r)
}

/// GET con codice di risposta
fn api_get(s: &Settings, url: &str) -> Result<(u16, String), String> {
    let hf = header_file(s, "application/vnd.github+json")?;
    let hfa = format!("@{}", hf.display());
    let r = util::run_capture(&curl(), &["-sSL", "--max-time", "30", "-H", &hfa, "-w", "\n%{http_code}", url]);
    let _ = std::fs::remove_file(&hf);
    let (o, e, _) = r?;
    let (body, code) = o.trim_end().rsplit_once('\n').unwrap_or(("", o.trim()));
    let code: u16 = code.trim().parse().unwrap_or(0);
    if code == 0 {
        return Err(format!("Nessuna risposta da GitHub (connessione a internet?) {}", e.trim()));
    }
    Ok((code, body.to_string()))
}

/// Controlla l'ultima versione pubblicata
pub fn check(s: &Settings) -> Result<AppUpdate, String> {
    let r = repo(s)?;
    let (code, body) = api_get(s, &format!("https://api.github.com/repos/{r}/releases/latest"))?;
    match code {
        200 => {}
        401 => return Err("La chiave di accesso GitHub non è valida o è scaduta (Impostazioni › Aggiornamento del programma).".into()),
        403 => return Err("GitHub ha rifiutato la richiesta (limite di richieste o chiave senza permesso di lettura). Riprova più tardi.".into()),
        404 if s.update_token.trim().is_empty() => {
            return Err(format!("Nessuna versione trovata su {r}: il repository è privato (serve la chiave di accesso nelle Impostazioni) oppure non ha ancora Release pubblicate."))
        }
        404 => return Err(format!("Nessuna Release pubblicata su {r}, oppure la chiave non può leggere questo repository.")),
        c => return Err(format!("GitHub ha risposto con il codice {c}.")),
    }
    let j: serde_json::Value = serde_json::from_str(&body).map_err(|_| "Risposta di GitHub non valida".to_string())?;
    let tag = j["tag_name"].as_str().unwrap_or("").to_string();
    let latest_v = version_of(&tag);
    let cur = current_version();
    let mut u = AppUpdate {
        current: cur.clone(),
        latest: tag.trim_start_matches(['v', 'V']).to_string(),
        newer: !latest_v.is_empty() && cmp_version(&latest_v, &version_of(&cur)) > 0,
        name: j["name"].as_str().unwrap_or(&tag).to_string(),
        notes: j["body"].as_str().unwrap_or("").to_string(),
        published: j["published_at"].as_str().unwrap_or("").chars().take(10).collect(),
        html_url: j["html_url"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    };
    let assets = j["assets"].as_array().cloned().unwrap_or_default();
    let pick = |pred: &dyn Fn(&str) -> bool| assets.iter().find(|a| pred(&a["name"].as_str().unwrap_or("").to_lowercase())).cloned();
    let (asset, kind) = match pick(&|n| n.ends_with("-update.zip")) {
        Some(a) => (Some(a), "zip"),
        None => (pick(&|n| n.contains("setup") && n.ends_with(".exe")), "setup"),
    };
    if let Some(a) = asset {
        u.asset = a["name"].as_str().unwrap_or("").to_string();
        u.asset_url = a["url"].as_str().unwrap_or("").to_string();
        u.size = a["size"].as_u64().unwrap_or(0);
        u.sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|h| h.to_lowercase()).unwrap_or_default();
        u.kind = kind.into();
    }
    Ok(u)
}

fn download(s: &Settings, u: &AppUpdate, dest: &Path, emit: &dyn Fn(AppProgress)) -> Result<(), String> {
    let hf = header_file(s, "application/octet-stream")?;
    let _ = std::fs::remove_file(dest);
    let mut cmd = std::process::Command::new(curl());
    cmd.args(["-sSL", "-f", "--retry", "3", "--connect-timeout", "20", "-H"])
        .arg(format!("@{}", hf.display()))
        .arg("-o")
        .arg(dest)
        .arg(&u.asset_url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    util::prepare_command(&mut cmd, "normal");
    let mut child = cmd.spawn().map_err(|e| format!("curl non avviabile: {e}"))?;
    let res = loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let mut err = String::new();
                if let Some(mut e) = child.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                break if st.success() { Ok(()) } else { Err(format!("Download non riuscito: {}", err.trim())) };
            }
            Ok(None) => {
                let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                let pc = if u.size > 0 { (got as f64 / u.size as f64 * 100.0).min(99.0) } else { -1.0 };
                emit(AppProgress { phase: "download".into(), percent: pc, message: format!("Scaricati {:.1} MB{}", got as f64 / 1048576.0, if u.size > 0 { format!(" di {:.1} MB", u.size as f64 / 1048576.0) } else { String::new() }) });
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    let _ = std::fs::remove_file(&hf);
    res
}

fn find_exe(dir: &Path, depth: u32) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    let mut exes = Vec::new();
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            dirs.push(p);
        } else if p.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("exe")).unwrap_or(false) {
            exes.push(p);
        }
    }
    // preferisce "Steflix Studio.exe"
    if let Some(p) = exes.iter().find(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase().contains("steflix")).unwrap_or(false)) {
        return Some(p.clone());
    }
    if let Some(p) = exes.into_iter().next() {
        return Some(p);
    }
    if depth == 0 {
        return None;
    }
    dirs.into_iter().find_map(|d| find_exe(&d, depth - 1))
}

/// Scarica e installa la nuova versione. Restituisce "riavvia" (programma sostituito) o "installer" (avviato l'installer completo)
pub fn install(s: &Settings, u: &AppUpdate, emit: &dyn Fn(AppProgress)) -> Result<String, String> {
    if u.asset_url.is_empty() {
        return Err("Questa Release non contiene il pacchetto di aggiornamento (SteflixStudio-…-update.zip) né l'installer.".into());
    }
    let say = |phase: &str, pc: f64, m: &str| emit(AppProgress { phase: phase.into(), percent: pc, message: m.into() });
    let dir = work_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(&u.asset);
    say("download", 0.0, &format!("Scarico {}…", u.asset));
    download(s, u, &file, emit)?;
    if !u.sha256.is_empty() {
        say("verifica", -1.0, "Controllo l'integrità del pacchetto (SHA-256)…");
        if file_sha256(&file)? != u.sha256 {
            let _ = std::fs::remove_file(&file);
            return Err("Il file scaricato è danneggiato o diverso da quello pubblicato (SHA-256 non corrisponde): aggiornamento annullato.".into());
        }
    }

    if u.kind == "setup" {
        // installer completo: si avvia e il programma si chiude per lasciargli sostituire i file
        say("installazione", -1.0, "Avvio l'installer completo…");
        let mut cmd = std::process::Command::new(&file);
        cmd.args(["/SILENT", "/SP-", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"]);
        cmd.spawn().map_err(|e| format!("Impossibile avviare l'installer: {e}"))?;
        say("fatto", 100.0, "L'installer è partito: Steflix Studio si chiude e si riaprirà alla fine.");
        return Ok("installer".into());
    }

    say("installazione", -1.0, "Estraggo il pacchetto…");
    let ex = dir.join("nuovo");
    std::fs::create_dir_all(&ex).map_err(|e| e.to_string())?;
    let (_, e, mut ok) = util::run_capture(&tar(), &["-xf", &file.display().to_string(), "-C", &ex.display().to_string()])?;
    if !ok && !cfg!(windows) {
        ok = util::run_capture(Path::new("unzip"), &["-q", "-o", &file.display().to_string(), "-d", &ex.display().to_string()]).map(|x| x.2).unwrap_or(false);
    }
    if !ok {
        return Err(format!("Estrazione non riuscita: {}", e.trim()));
    }
    let new_exe = find_exe(&ex, 2).ok_or("Il pacchetto non contiene il programma (.exe)")?;
    let size = std::fs::metadata(&new_exe).map(|m| m.len()).unwrap_or(0);
    if size < 500_000 {
        return Err("Il programma nel pacchetto sembra incompleto: aggiornamento annullato.".into());
    }

    say("installazione", -1.0, "Sostituisco il programma…");
    let cur = app_exe();
    let mut old = cur.with_extension("exe.old");
    if old.exists() && std::fs::remove_file(&old).is_err() {
        old = cur.with_extension(format!("exe.old-{}", std::process::id()));
    }
    std::fs::rename(&cur, &old).map_err(|e| format!("Non riesco a spostare il programma attuale ({e}). Prova ad avviare Steflix Studio una volta sola e a ripetere."))?;
    if let Err(e) = std::fs::copy(&new_exe, &cur) {
        // rimette tutto com'era
        let _ = std::fs::remove_file(&cur);
        let _ = std::fs::rename(&old, &cur);
        return Err(format!("Copia del nuovo programma non riuscita: {e}"));
    }
    // altri file del pacchetto (es. LEGGIMI) accanto al programma, senza toccare tools
    if let (Some(src_dir), Some(dst_dir)) = (new_exe.parent(), cur.parent()) {
        for e in std::fs::read_dir(src_dir).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
            let p = e.path();
            if p.is_file() && p != new_exe {
                let _ = std::fs::copy(&p, dst_dir.join(e.file_name()));
            }
        }
    }
    // versione mostrata in "App installate"
    if cfg!(windows) && !u.latest.is_empty() {
        if let Ok((_, _, true)) = util::run_capture(Path::new("reg"), &["query", UNINSTALL_KEY, "/v", "DisplayVersion"]) {
            let _ = util::run_capture(Path::new("reg"), &["add", UNINSTALL_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", &u.latest, "/f"]);
        }
    }
    let _ = std::fs::remove_dir_all(&ex);
    let _ = std::fs::remove_file(&file);
    say("fatto", 100.0, &format!("Versione {} installata: riavvia Steflix Studio per usarla.", u.latest));
    Ok("riavvia".into())
}

/// Avvia la nuova versione (il chiamante poi chiude il programma)
pub fn relaunch() -> Result<(), String> {
    let exe = app_exe();
    let mut cmd = std::process::Command::new(&exe);
    if let Some(d) = exe.parent() {
        cmd.current_dir(d);
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("Impossibile riavviare: {e}"))
}
