//! Utility senza dipendenze esterne: base64, quoting, tempi, percorsi, PATH lookup.

use std::path::{Path, PathBuf};

/// Codifica base64 standard (per le anteprime JPEG inviate all'interfaccia).
pub fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Quoting "alla Windows" per mostrare le righe di comando all'utente.
pub fn quote_arg(a: &str) -> String {
    if a.is_empty() {
        return "\"\"".into();
    }
    if a.chars().any(|c| c.is_whitespace() || c == '"' || c == '&' || c == '|' || c == '^') {
        format!("\"{}\"", a.replace('"', "\\\""))
    } else {
        a.to_string()
    }
}

pub fn cmdline(program: &str, args: &[String]) -> String {
    let mut s = quote_arg(program);
    for a in args {
        s.push(' ');
        s.push_str(&quote_arg(a));
    }
    s
}

/// "24000/1001" -> 23.976...
pub fn parse_rational(s: &str) -> Option<f64> {
    let s = s.trim();
    if let Some((a, b)) = s.split_once('/') {
        let a: f64 = a.trim().parse().ok()?;
        let b: f64 = b.trim().parse().ok()?;
        if b == 0.0 {
            None
        } else {
            Some(a / b)
        }
    } else {
        s.parse().ok()
    }
}

/// Secondi -> "HH:MM:SS.mmm"
pub fn fmt_time(secs: f64) -> String {
    let secs = secs.max(0.0);
    let ms = ((secs.fract()) * 1000.0).round() as u64 % 1000;
    let t = secs.floor() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", t / 3600, (t / 60) % 60, t % 60, ms)
}

/// "HH:MM:SS.xx" -> secondi
pub fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim();
    let parts: Vec<&str> = s.split(':').collect();
    let mut total = 0.0;
    for p in parts {
        total = total * 60.0 + p.trim().parse::<f64>().ok()?;
    }
    Some(total)
}

pub fn exe_name(base: &str) -> String {
    if cfg!(windows) && !base.to_ascii_lowercase().ends_with(".exe") {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Cerca un eseguibile nel PATH.
pub fn which(base: &str) -> Option<PathBuf> {
    let name = exe_name(base);
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let p = dir.join(&name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Cerca `name` dentro `dir` fino a `depth` livelli di sottocartelle.
pub fn find_in_dir(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let target = name.to_ascii_lowercase();
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if p
            .file_name()
            .map(|f| f.to_string_lossy().to_ascii_lowercase() == target)
            .unwrap_or(false)
        {
            return Some(p);
        }
    }
    if depth > 0 {
        for d in subdirs {
            if let Some(p) = find_in_dir(&d, name, depth - 1) {
                return Some(p);
            }
        }
    }
    None
}

/// Cartella di configurazione: %APPDATA%\Steflix Studio oppure ~/.config/steflix-studio.
/// Al primo avvio copia le impostazioni della vecchia cartella ObsidianRip (profili, coda, impostazioni).
pub fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    let base = base.unwrap_or_else(std::env::temp_dir);
    let dir = base.join(if cfg!(windows) { "Steflix Studio" } else { "steflix-studio" });
    if !dir.exists() {
        let old = base.join(if cfg!(windows) { "ObsidianRip" } else { "obsidianrip" });
        if old.is_dir() {
            let _ = copy_dir(&old, &dir);
        }
    }
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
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

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn null_device() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

/// Escape di un percorso dentro un filtro ffmpeg (es. subtitles='...').
pub fn ff_filter_path(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut out = String::new();
    for c in p.chars() {
        match c {
            ':' => out.push_str("\\:"),
            '\'' => out.push_str("'\\''"),
            '[' | ']' | ',' | ';' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn file_stem(p: &str) -> String {
    Path::new(p)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into())
}

pub fn parent_dir(p: &str) -> PathBuf {
    Path::new(p)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Applica i flag Windows (nessuna finestra console + priorità) a un Command.
pub fn prepare_command(cmd: &mut std::process::Command, priority: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let prio: u32 = match priority {
            "idle" => 0x0000_0040,
            "below_normal" => 0x0000_4000,
            "above_normal" => 0x0000_8000,
            "high" => 0x0000_0080,
            _ => 0x0000_0020,
        };
        cmd.creation_flags(CREATE_NO_WINDOW | prio);
    }
    #[cfg(not(windows))]
    {
        let _ = priority;
        let _ = cmd;
    }
}

/// Esegue un programma e ritorna (stdout, stderr, successo). Per comandi brevi.
pub fn run_capture(program: &Path, args: &[&str]) -> Result<(String, String, bool), String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    prepare_command(&mut cmd, "normal");
    let out = cmd
        .output()
        .map_err(|e| format!("Impossibile avviare {}: {e}", program.display()))?;
    Ok((
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.success(),
    ))
}

pub fn run_capture_bytes(program: &Path, args: &[String]) -> Result<(Vec<u8>, String, bool), String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    prepare_command(&mut cmd, "normal");
    let out = cmd
        .output()
        .map_err(|e| format!("Impossibile avviare {}: {e}", program.display()))?;
    Ok((
        out.stdout,
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.success(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn b64() {
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
    }
    #[test]
    fn times() {
        assert_eq!(parse_time("01:02:03.5"), Some(3723.5));
        assert_eq!(fmt_time(3723.5), "01:02:03.500");
        assert!((parse_rational("24000/1001").unwrap() - 23.976).abs() < 0.001);
    }
}

/// Data e ora locali approssimate (UTC) da secondi Unix: "AAAA-MM-GG HH:MM"
pub fn fmt_epoch(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    // algoritmo civil_from_days (H. Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rem / 3600, (rem % 3600) / 60)
}

// ───────────────────────────── spazio su disco e sospensione ─────────────────────────────

#[cfg(windows)]
mod winsys {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    pub fn free_space(dir: &str) -> Option<u64> {
        let w: Vec<u16> = dir.encode_utf16().chain(std::iter::once(0)).collect();
        let (mut a, mut t, mut f) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut a, &mut t, &mut f) };
        if ok != 0 { Some(a) } else { None }
    }
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    /// Vale per il thread che la chiama, finché non viene revocata o il thread termina.
    pub fn keep_awake(on: bool) {
        unsafe {
            SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
        }
    }
}

/// Spazio libero (byte) sul disco che contiene `path` (file o cartella, anche non ancora esistente).
pub fn free_space(path: &str) -> Option<u64> {
    // risale fino a una cartella esistente
    let mut dir = std::path::PathBuf::from(path);
    if !dir.is_dir() {
        dir = parent_dir(path);
    }
    while !dir.exists() {
        match dir.parent() {
            Some(p) if p != dir => dir = p.to_path_buf(),
            _ => return None,
        }
    }
    let d = dir.display().to_string();
    #[cfg(windows)]
    {
        winsys::free_space(&d)
    }
    #[cfg(not(windows))]
    {
        let o = std::process::Command::new("df").args(["-Pk", &d]).output().ok()?;
        let s = String::from_utf8_lossy(&o.stdout);
        let line = s.lines().nth(1)?;
        let kb: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
        Some(kb * 1024)
    }
}

/// Disco (o condivisione di rete) di un percorso, per i messaggi: "E:\", "\\NAS\Film", "/mnt".
pub fn drive_label(path: &str) -> String {
    let p = path.replace('/', "\\");
    if let Some(rest) = p.strip_prefix("\\\\") {
        let parts: Vec<&str> = rest.split('\\').filter(|x| !x.is_empty()).take(2).collect();
        return format!("\\\\{}", parts.join("\\"));
    }
    if p.len() >= 2 && p.as_bytes()[1] == b':' {
        return format!("{}\\", &p[..2].to_uppercase());
    }
    parent_dir(path).display().to_string()
}

/// Impedisce che Windows vada in sospensione (lo schermo può comunque spegnersi).
/// Va chiamata e revocata dallo stesso thread.
pub fn keep_awake(on: bool) {
    #[cfg(windows)]
    winsys::keep_awake(on);
    #[cfg(not(windows))]
    let _ = on;
}

pub fn fmt_gb(bytes: u64) -> String {
    if bytes < 1_073_741_824 {
        format!("{} MB", bytes / 1_048_576)
    } else {
        format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
    }
}
