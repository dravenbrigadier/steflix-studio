//! Coda dei job: esecuzione sequenziale dei piani, pipe tra processi, progresso, pausa/stop.

use super::cmdbuild::{self, Cmd, Plan, Step};
use super::project::Project;
use super::tools::Settings;
use super::util;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Segnale interno: l'encoder GPU in modalità diretta non ha trovato una traccia da copiare/convertire
const MISSING_STREAM: &str = "[traccia-non-trovata]";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Waiting,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub name: String,
    pub project: Project,
    pub status: JobStatus,
    pub progress: f64,
    pub step: String,
    pub step_index: usize,
    pub step_count: usize,
    pub fps: f64,
    pub eta: String,
    pub elapsed: String,
    pub error: String,
    pub commands: Vec<String>,
    pub warnings: Vec<String>,
    pub output_size: u64,
    pub added: u64,
    /// Anomalie trovate durante la codifica o nel controllo del file finale
    #[serde(default)]
    pub anomalies: Vec<String>,
    /// Pagella di qualità (VMAF) del file finale
    #[serde(default)]
    pub quality: Option<super::quality::QualityReport>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind")]
pub enum QueueEvent {
    #[serde(rename = "jobs")]
    Jobs { jobs: Vec<Job>, running: bool, paused: bool },
    #[serde(rename = "progress")]
    Progress { id: u64, progress: f64, step: String, step_index: usize, step_count: usize, fps: f64, eta: String, elapsed: String, line: String },
    #[serde(rename = "log")]
    Log { id: u64, line: String },
    /// Avviso da mostrare subito all'utente (es. spazio su disco esaurito)
    #[serde(rename = "notice")]
    Notice { msg: String, level: String },
}

/// Spazio minimo da lasciare libero durante la codifica: sotto questa soglia la coda va in pausa.
const LOW_SPACE: u64 = 1_073_741_824;

pub type Emitter = Arc<dyn Fn(QueueEvent) + Send + Sync>;

/// Stato aggregato del progresso di un job (anche con step in parallelo).
pub struct Agg {
    done: f64,
    /// chiave step → (peso, percentuale, fps)
    live: std::collections::HashMap<usize, (f64, f64, f64)>,
    last: Instant,
}

/// Variabili d'ambiente del comando. Una chiave che termina con '+' aggiunge in testa al valore esistente (es. PATH+).
pub fn apply_env(cmd: &mut Command, c: &Cmd) {
    for (k, v) in &c.env {
        if let Some(base) = k.strip_suffix('+') {
            let old = std::env::var(base).unwrap_or_default();
            let sep = if cfg!(windows) { ";" } else { ":" };
            cmd.env(base, if old.is_empty() { v.clone() } else { format!("{v}{sep}{old}") });
        } else {
            cmd.env(k, v);
        }
    }
}

struct State {
    jobs: Vec<Job>,
    running: bool,
    paused: bool,
    next_id: u64,
    pids: std::collections::HashMap<u64, Vec<u32>>,
}

#[derive(Clone)]
pub struct Queue {
    st: Arc<Mutex<State>>,
    cancel: Arc<AtomicBool>,
    stop_after: Arc<AtomicBool>,
    emit: Emitter,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn fmt_dur(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "--:--".into();
    }
    let s = secs.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

fn queue_file() -> std::path::PathBuf {
    util::config_dir().join("queue.json")
}

fn log_dir() -> std::path::PathBuf {
    let d = util::config_dir().join("logs");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn log_path(id: u64) -> std::path::PathBuf {
    log_dir().join(format!("job_{id}.log"))
}

// ───────────────────────────── parsing del progresso ─────────────────────────────

#[derive(Default, Debug)]
pub struct Prog {
    pub percent: Option<f64>,
    pub fps: Option<f64>,
}

fn num_before(s: &str, end: usize) -> Option<f64> {
    let b = s[..end].trim_end();
    let start = b.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map(|i| i + 1).unwrap_or(0);
    b[start..].parse().ok()
}

fn num_after(s: &str) -> Option<f64> {
    let t = s.trim_start();
    let end = t.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(t.len());
    t[..end].parse().ok()
}

/// Riconosce il progresso di ffmpeg, x264, x265, SVT-AV1, NVEncC/QSVEncC/VCEEncC.
pub fn parse_progress(line: &str, duration: f64, frames: u64) -> Prog {
    let mut p = Prog::default();
    // "[12.3%]" (x264, x265, rigaya)
    if let Some(e) = line.find("%]") {
        if let Some(b) = line[..e].rfind('[') {
            p.percent = line[b + 1..e].trim().parse().ok();
        }
    }
    // mkvmerge: "#GUI#progress 45%" (--gui-mode) oppure "Progress: 45%"
    if p.percent.is_none() {
        for key in ["#GUI#progress ", "Progress: "] {
            if let Some(i) = line.find(key) {
                let n: String = line[i + key.len()..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                if let Ok(v) = n.parse::<f64>() {
                    p.percent = Some(v);
                }
            }
        }
    }
    // ffmpeg: time=00:01:02.33
    if p.percent.is_none() {
        if let Some(i) = line.find("time=") {
            let tok: String = line[i + 5..].chars().take_while(|c| c.is_ascii_digit() || *c == ':' || *c == '.').collect();
            if let Some(t) = util::parse_time(&tok) {
                if duration > 0.0 {
                    p.percent = Some(t / duration * 100.0);
                }
            }
        }
    }
    // SVT-AV1: "Encoding frame  123"
    if p.percent.is_none() {
        if let Some(i) = line.find("Encoding frame") {
            if let Some(n) = num_after(&line[i + 14..]) {
                if frames > 0 {
                    p.percent = Some(n / frames as f64 * 100.0);
                }
            }
        }
    }
    // fps: "fps=123" oppure "123.4 fps"
    if let Some(i) = line.find("fps=") {
        p.fps = num_after(&line[i + 4..]);
    } else if let Some(i) = line.find(" fps") {
        p.fps = num_before(line, i);
    }
    if let Some(x) = p.percent {
        p.percent = Some(x.clamp(0.0, 100.0));
    }
    p
}

// ───────────────────────────── sospensione processi ─────────────────────────────

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn CloseHandle(h: Handle) -> i32;
    }
    #[link(name = "ntdll", kind = "raw-dylib")]
    extern "system" {
        fn NtSuspendProcess(h: Handle) -> i32;
        fn NtResumeProcess(h: Handle) -> i32;
    }
    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
    pub fn set_suspended(pid: u32, suspend: bool) {
        unsafe {
            let h = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if !h.is_null() {
                if suspend {
                    NtSuspendProcess(h);
                } else {
                    NtResumeProcess(h);
                }
                CloseHandle(h);
            }
        }
    }
}

fn set_suspended(pid: u32, suspend: bool) {
    #[cfg(windows)]
    win::set_suspended(pid, suspend);
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").arg(if suspend { "-STOP" } else { "-CONT" }).arg(pid.to_string()).status();
    }
}

fn kill_tree(pid: u32) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    } else {
        let mut c = Command::new("kill");
        c.args(["-9", &pid.to_string()]);
        c
    };
    c.stdout(Stdio::null()).stderr(Stdio::null());
    util::prepare_command(&mut c, "normal");
    let _ = c.status();
}

// ───────────────────────────── coda ─────────────────────────────

impl Queue {
    pub fn new(emit: Emitter) -> Queue {
        let mut jobs: Vec<Job> = std::fs::read_to_string(queue_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for j in &mut jobs {
            if j.status == JobStatus::Running || j.status == JobStatus::Paused {
                j.status = JobStatus::Waiting;
                j.progress = 0.0;
            }
        }
        let next_id = jobs.iter().map(|j| j.id).max().unwrap_or(0) + 1;
        Queue {
            st: Arc::new(Mutex::new(State { jobs, running: false, paused: false, next_id, pids: std::collections::HashMap::new() })),
            cancel: Arc::new(AtomicBool::new(false)),
            stop_after: Arc::new(AtomicBool::new(false)),
            emit,
        }
    }

    fn persist_and_emit(&self) {
        let (jobs, running, paused) = {
            let st = self.st.lock().unwrap();
            (st.jobs.clone(), st.running, st.paused)
        };
        if let Ok(s) = serde_json::to_string(&jobs) {
            let _ = std::fs::write(queue_file(), s);
        }
        (self.emit)(QueueEvent::Jobs { jobs, running, paused });
    }

    pub fn snapshot(&self) -> (Vec<Job>, bool, bool) {
        let st = self.st.lock().unwrap();
        (st.jobs.clone(), st.running, st.paused)
    }

    pub fn add(&self, project: Project, settings: &Settings) -> Result<u64, String> {
        let plan = cmdbuild::build_plan(&project, settings)?;
        let id = {
            let mut st = self.st.lock().unwrap();
            let id = st.next_id;
            st.next_id += 1;
            st.jobs.push(Job {
                id,
                name: if project.name.is_empty() { util::file_stem(&project.source) } else { project.name.clone() },
                commands: plan.steps.iter().map(|s| s.display()).collect(),
                warnings: plan.warnings.clone(),
                step_count: plan.steps.len(),
                project,
                status: JobStatus::Waiting,
                progress: 0.0,
                step: String::new(),
                step_index: 0,
                fps: 0.0,
                eta: String::new(),
                elapsed: String::new(),
                error: String::new(),
                output_size: 0,
                added: now_secs(),
                anomalies: Vec::new(),
                quality: None,
            });
            id
        };
        self.persist_and_emit();
        Ok(id)
    }

    pub fn remove(&self, id: u64) {
        {
            let mut st = self.st.lock().unwrap();
            st.jobs.retain(|j| j.id != id || j.status == JobStatus::Running || j.status == JobStatus::Paused);
        }
        self.persist_and_emit();
    }

    pub fn move_job(&self, id: u64, delta: i32) {
        {
            let mut st = self.st.lock().unwrap();
            if let Some(i) = st.jobs.iter().position(|j| j.id == id) {
                let ni = (i as i64 + delta as i64).clamp(0, st.jobs.len() as i64 - 1) as usize;
                let j = st.jobs.remove(i);
                st.jobs.insert(ni, j);
            }
        }
        self.persist_and_emit();
    }

    pub fn reset(&self, id: u64) {
        {
            let mut st = self.st.lock().unwrap();
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                if j.status != JobStatus::Running && j.status != JobStatus::Paused {
                    j.status = JobStatus::Waiting;
                    j.progress = 0.0;
                    j.error.clear();
                    j.anomalies.clear();
                    j.quality = None;
                }
            }
        }
        self.persist_and_emit();
    }

    pub fn clear_finished(&self) {
        {
            let mut st = self.st.lock().unwrap();
            st.jobs.retain(|j| !matches!(j.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled));
        }
        self.persist_and_emit();
    }

    pub fn update_project(&self, id: u64, project: Project, settings: &Settings) -> Result<(), String> {
        let plan = cmdbuild::build_plan(&project, settings)?;
        {
            let mut st = self.st.lock().unwrap();
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                if j.status == JobStatus::Running {
                    return Err("Il job è in esecuzione".into());
                }
                j.commands = plan.steps.iter().map(|s| s.display()).collect();
                j.warnings = plan.warnings;
                j.step_count = plan.steps.len();
                j.project = project;
            }
        }
        self.persist_and_emit();
        Ok(())
    }

    /// Interrompe il job corrente e ferma la coda.
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        self.stop_after.store(true, Ordering::SeqCst);
        let pids: Vec<u32> = self.st.lock().unwrap().pids.values().flatten().copied().collect();
        for pid in &pids {
            set_suspended(*pid, false);
        }
        for pid in pids {
            kill_tree(pid);
        }
    }

    /// Termina la coda dopo il job corrente.
    pub fn stop_after_current(&self, v: bool) {
        self.stop_after.store(v, Ordering::SeqCst);
    }

    pub fn pause(&self, pause: bool) {
        {
            let mut st = self.st.lock().unwrap();
            if !st.running {
                return;
            }
            st.paused = pause;
            for pid in st.pids.values().flatten() {
                set_suspended(*pid, pause);
            }
            for j in st.jobs.iter_mut() {
                if pause && j.status == JobStatus::Running {
                    j.status = JobStatus::Paused;
                } else if !pause && j.status == JobStatus::Paused {
                    j.status = JobStatus::Running;
                }
            }
        }
        self.persist_and_emit();
    }

    pub fn start(&self, settings_loader: Arc<dyn Fn() -> Settings + Send + Sync>) {
        {
            let mut st = self.st.lock().unwrap();
            if st.running {
                return;
            }
            st.running = true;
            st.paused = false;
        }
        self.cancel.store(false, Ordering::SeqCst);
        self.stop_after.store(false, Ordering::SeqCst);
        self.persist_and_emit();
        // guardiano: niente sospensione del PC finché la coda è attiva, e sorveglianza dello spazio su disco
        {
            let q = self.clone();
            let loader = settings_loader.clone();
            std::thread::spawn(move || {
                util::keep_awake(true);
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    let (running, paused, outs) = {
                        let st = q.st.lock().unwrap();
                        let outs: Vec<(u64, String)> = st.jobs.iter().filter(|j| j.status == JobStatus::Running).map(|j| (j.id, j.project.output.clone())).collect();
                        (st.running, st.paused, outs)
                    };
                    if !running {
                        break;
                    }
                    if paused || outs.is_empty() {
                        continue;
                    }
                    let tmp = loader().temp_dir;
                    for (id, out) in outs {
                        let mut places = vec![out.clone()];
                        if !tmp.is_empty() {
                            places.push(tmp.clone());
                        }
                        let low = places.iter().find_map(|pl| util::free_space(pl).filter(|f| *f < LOW_SPACE).map(|f| (pl.clone(), f)));
                        if let Some((pl, free)) = low {
                            let msg = format!(
                                "Spazio su disco quasi esaurito su {} ({} liberi): coda in pausa. Libera spazio e premi Riprendi.",
                                util::drive_label(&pl),
                                util::fmt_gb(free)
                            );
                            q.pause(true);
                            q.add_anomaly(id, &msg);
                            (q.emit)(QueueEvent::Notice { msg, level: "err".into() });
                            break;
                        }
                    }
                }
                util::keep_awake(false);
            });
        }
        // più job contemporanei: un worker per job, ognuno prende il prossimo in attesa
        let workers = settings_loader().parallel_jobs.clamp(1, 4) as usize;
        let active = Arc::new(std::sync::atomic::AtomicUsize::new(workers));
        for _ in 0..workers {
            let q = self.clone();
            let loader = settings_loader.clone();
            let active = active.clone();
            std::thread::spawn(move || {
                loop {
                    if q.stop_after.load(Ordering::SeqCst) || q.cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let next = {
                        let mut st = q.st.lock().unwrap();
                        let n = st.jobs.iter_mut().find(|j| j.status == JobStatus::Waiting);
                        n.map(|j| {
                            j.status = JobStatus::Running;
                            j.progress = 0.0;
                            j.error.clear();
                            j.anomalies.clear();
                    j.quality = None;
                            (j.id, j.project.clone())
                        })
                    };
                    let Some((id, project)) = next else { break };
                    q.persist_and_emit();
                    let settings = loader();
                    let result = q.space_check(id, &project, &settings).and_then(|_| q.run_job(id, &project, &settings));
                    {
                        let mut st = q.st.lock().unwrap();
                        st.pids.remove(&id);
                        if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                            match &result {
                                Ok(()) => {
                                    j.status = JobStatus::Done;
                                    j.progress = 100.0;
                                    j.output_size = std::fs::metadata(&j.project.output).map(|m| m.len()).unwrap_or(0);
                                    j.eta.clear();
                                }
                                Err(e) => {
                                    if q.cancel.load(Ordering::SeqCst) {
                                        j.status = JobStatus::Cancelled;
                                        j.error = "Annullato dall'utente".into();
                                    } else {
                                        j.status = JobStatus::Failed;
                                        j.error = e.clone();
                                    }
                                }
                            }
                        }
                    }
                    q.persist_and_emit();
                }
                // l'ultimo worker chiude la coda
                if active.fetch_sub(1, Ordering::SeqCst) == 1 {
                    let shutdown = {
                        let mut st = q.st.lock().unwrap();
                        st.running = false;
                        st.paused = false;
                        let all_ok = !st.jobs.iter().any(|j| j.status == JobStatus::Failed);
                        !q.cancel.load(Ordering::SeqCst) && all_ok
                    };
                    q.persist_and_emit();
                    let s = loader();
                    if shutdown && s.shutdown_after_queue {
                        let _ = if cfg!(windows) {
                            Command::new("shutdown").args(["/s", "/t", "60", "/c", "Steflix Studio: coda completata"]).status()
                        } else {
                            Command::new("shutdown").args(["-h", "+1"]).status()
                        };
                    }
                }
            });
        }
    }

    /// Prima di iniziare: c'è abbastanza spazio per il file finale (e per i temporanei)?
    fn space_check(&self, id: u64, p: &Project, settings: &Settings) -> Result<(), String> {
        if p.mux.is_some() {
            return Ok(());
        }
        let est = super::stats::estimate(p, p.effective_bitrate());
        let est_b = (est.size_mb.max(0.0) * 1_048_576.0) as u64;
        let out_drive = util::drive_label(&p.output);
        let tmp_dir = if settings.temp_dir.is_empty() { util::parent_dir(&p.output).display().to_string() } else { settings.temp_dir.clone() };
        // codifica in più passaggi (video temporaneo + unione finale) sullo stesso disco: serve circa il doppio
        let multi = cmdbuild::build_plan(p, settings).map(|pl| pl.steps.len() > 1).unwrap_or(false);
        let same = util::drive_label(&tmp_dir) == out_drive;
        let need = if est_b == 0 { LOW_SPACE * 2 } else { (est_b as f64 * if multi && same { 2.0 } else { 1.1 }) as u64 + LOW_SPACE };
        let Some(free) = util::free_space(&p.output) else { return Ok(()) };
        if free < need {
            let msg = format!(
                "Spazio insufficiente su {out_drive}: servono circa {}{}, liberi {}. Libera spazio o cambia cartella di destinazione, poi premi ↻.",
                util::fmt_gb(need),
                if est_b == 0 { " (stima minima)" } else { "" },
                util::fmt_gb(free)
            );
            (self.emit)(QueueEvent::Notice { msg: format!("{}: {msg}", p.name), level: "err".into() });
            let _ = id;
            return Err(msg);
        }
        Ok(())
    }

    /// Stima di tempo e dimensione per i job non ancora completati
    pub fn estimates(&self) -> Vec<(u64, super::stats::Estimate)> {
        let st = self.st.lock().unwrap();
        st.jobs
            .iter()
            .filter(|j| matches!(j.status, JobStatus::Waiting | JobStatus::Paused | JobStatus::Running))
            .map(|j| (j.id, super::stats::estimate(&j.project, j.project.effective_bitrate())))
            .collect()
    }

    /// Aggiunge un'anomalia al job (senza doppioni, al massimo 25) e aggiorna l'interfaccia
    pub fn add_anomaly(&self, id: u64, msg: &str) {
        let added = {
            let mut st = self.st.lock().unwrap();
            match st.jobs.iter_mut().find(|j| j.id == id) {
                Some(j) if j.anomalies.len() < 25 && !j.anomalies.iter().any(|x| x == msg) => {
                    j.anomalies.push(msg.to_string());
                    true
                }
                _ => false,
            }
        };
        if added {
            self.persist_and_emit();
        }
    }

    fn log(&self, id: u64, file: &Mutex<Option<std::fs::File>>, line: &str) {
        if let Ok(mut f) = file.lock() {
            if let Some(f) = f.as_mut() {
                let _ = writeln!(f, "{line}");
            }
        }
        (self.emit)(QueueEvent::Log { id, line: line.to_string() });
    }

    fn kill_job(&self, id: u64) {
        let pids = self.st.lock().unwrap().pids.get(&id).cloned().unwrap_or_default();
        for pid in pids {
            set_suspended(pid, false);
            kill_tree(pid);
        }
    }

    /// Esegue il job; se l'encoder GPU in modalità diretta si blocca (crash), riprova una volta in modalità sicura.
    fn run_job(&self, id: u64, p: &Project, settings: &Settings) -> Result<(), String> {
        let r = self.run_job_once(id, p, settings, false);
        if let Err(e) = &r {
            let crashed = e.contains("0xc0000") || e.contains("-1073741") || e.contains("3221225") || e.contains("signal: 11");
            let direct = p.video.is_rigaya() && !cmdbuild::rigaya_piped(p) && !p.safe_mux && !settings.nvenc_safe_mode;
            if e.contains(MISSING_STREAM) && direct && !self.cancel.load(Ordering::SeqCst) {
                let which = e.lines().find(|l| l.contains("failed to find")).map(|l| l.trim().to_string()).unwrap_or_default();
                self.add_anomaly(id, &format!("NVEncC non trova una traccia all'apertura del file ({which}): fermato subito e rifatto in modalità sicura, così audio e sottotitoli li gestisce ffmpeg e non si perde nulla."));
                let mut sp = p.clone();
                sp.safe_mux = true;
                return self.run_job_once(id, &sp, settings, true);
            }
            if crashed && direct && !self.cancel.load(Ordering::SeqCst) {
                let at = e.lines().find_map(|l| l.strip_prefix("Ultimo avanzamento: ")).map(|x| format!(" (ultimo avanzamento: {})", x.chars().take(80).collect::<String>())).unwrap_or_default();
                self.add_anomaly(id, &format!("L'encoder GPU si è bloccato (crash){at}: il lavoro è stato rifatto da capo in modalità sicura, per questo i passaggi sono due."));
                let mut sp = p.clone();
                sp.safe_mux = true;
                return self.run_job_once(id, &sp, settings, true);
            }
        }
        r
    }

    fn run_job_once(&self, id: u64, p: &Project, settings: &Settings, retry: bool) -> Result<(), String> {
        let plan: Plan = cmdbuild::build_plan(p, settings)?;
        let logf = Arc::new(Mutex::new(if retry {
            std::fs::OpenOptions::new().append(true).create(true).open(log_path(id)).ok()
        } else {
            std::fs::File::create(log_path(id)).ok()
        }));
        if retry {
            self.log(id, &logf, "\n!!! Il primo tentativo non è andato a buon fine (vedi sopra). Riprovo automaticamente in MODALITÀ SICURA:\n!!! l'encoder GPU fa solo il video, audio/sottotitoli/capitoli li gestisce ffmpeg.\n");
        }
        self.log(id, &logf, &format!("=== Steflix Studio — job {} — {} ===", id, p.name));
        self.log(id, &logf, &format!("Sorgente: {}", p.source));
        self.log(id, &logf, &format!("Output:   {}", p.output));
        if let Some(m) = &p.media {
            for a in &m.audio {
                let sel = p.audio.iter().find(|t| t.external_path.is_empty() && t.stream_index == a.index);
                let what = match sel {
                    Some(t) if t.enabled => if t.codec == "copy" { "→ COPIA".to_string() } else { format!("→ {} {} kbps", t.codec.to_uppercase(), t.bitrate) },
                    _ => "→ esclusa".to_string(),
                };
                self.log(id, &logf, &format!("Audio sorgente #{} (stream {}): {} {} {}ch {} kbps lingua={} «{}» {what}", a.order + 1, a.index, a.codec, a.profile, a.channels, a.bitrate / 1000, if a.language.is_empty() { "?" } else { &a.language }, a.title));
            }
        }
        for w in &plan.warnings {
            self.log(id, &logf, &format!("[avviso] {w}"));
        }
        if !settings.overwrite && std::path::Path::new(&p.output).exists() {
            return Err("Il file di output esiste già (sovrascrittura disattivata nelle impostazioni)".into());
        }
        std::fs::create_dir_all(&plan.temp_dir).map_err(|e| format!("Cartella temporanea: {e}"))?;
        for d in &plan.dirs {
            let _ = std::fs::create_dir_all(d);
        }
        for (path, content) in &plan.files {
            std::fs::write(path, content).map_err(|e| format!("Scrittura {path}: {e}"))?;
        }
        if let Some(parent) = std::path::Path::new(&p.output).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        {
            let mut st = self.st.lock().unwrap();
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                j.commands = plan.steps.iter().map(|s| s.display()).collect();
                j.warnings = plan.warnings.clone();
                j.step_count = plan.steps.len();
            }
        }
        let started = Instant::now();
        let agg = Arc::new(Mutex::new(Agg { done: 0.0, live: std::collections::HashMap::new(), last: Instant::now() - std::time::Duration::from_secs(5) }));
        let n = plan.steps.len();
        let mut i = 0;
        while i < n {
            if self.cancel.load(Ordering::SeqCst) {
                return Err("Annullato".into());
            }
            let step = &plan.steps[i];
            if step.par == 0 {
                self.log(id, &logf, &format!("\n--- Step {}/{}: {} ---", i + 1, n, step.label));
                self.log(id, &logf, &format!("> {}", step.display()));
                self.run_step(id, step, i, n, started, settings, logf.clone(), agg.clone())?;
                agg.lock().unwrap().done += step.weight;
                i += 1;
                continue;
            }
            // insieme di step paralleli: gruppi indipendenti, ognuno eseguito in sequenza
            let set = step.par;
            let mut j = i;
            while j < n && plan.steps[j].par == set {
                j += 1;
            }
            let mut groups: Vec<(u32, Vec<usize>)> = Vec::new();
            for k in i..j {
                let g = plan.steps[k].group;
                match groups.iter_mut().find(|x| x.0 == g) {
                    Some(e) => e.1.push(k),
                    None => groups.push((g, vec![k])),
                }
            }
            let workers = (plan.parallel.max(1) as usize).min(groups.len()).max(1);
            self.log(id, &logf, &format!("\n=== {} gruppi in parallelo ({} alla volta) ===", groups.len(), workers));
            let next = std::sync::atomic::AtomicUsize::new(0);
            let err: Mutex<Option<String>> = Mutex::new(None);
            std::thread::scope(|sc| {
                for _ in 0..workers {
                    sc.spawn(|| loop {
                        let gi = next.fetch_add(1, Ordering::SeqCst);
                        if gi >= groups.len() || err.lock().unwrap().is_some() || self.cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        for &k in &groups[gi].1 {
                            let st = &plan.steps[k];
                            self.log(id, &logf, &format!("\n--- Step {}/{}: {} ---", k + 1, n, st.label));
                            self.log(id, &logf, &format!("> {}", st.display()));
                            if let Err(e) = self.run_step(id, st, k, n, started, settings, logf.clone(), agg.clone()) {
                                let mut g = err.lock().unwrap();
                                if g.is_none() {
                                    *g = Some(e);
                                }
                                drop(g);
                                self.kill_job(id);
                                break;
                            }
                            agg.lock().unwrap().done += st.weight;
                        }
                    });
                }
            });
            if let Some(e) = err.into_inner().unwrap() {
                return Err(e);
            }
            i = j;
        }
        let out_path = p.mux.as_ref().map(super::mux::first_output).unwrap_or_else(|| p.output.clone());
        if !std::path::Path::new(&out_path).exists() {
            return Err("Il file di output non è stato creato".into());
        }
        let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        // controllo del file finale: c'è tutto quello che era stato chiesto?
        self.log(id, &logf, "\n--- Controllo del file finale ---");
        let split_mux = p.mux.as_ref().map(|m| !m.split.is_empty()).unwrap_or(false);
        match if split_mux { Err("file diviso in parti: controllo saltato".to_string()) } else { super::media::probe(settings, &p.output) } {
            Err(e) if split_mux => self.log(id, &logf, &format!("({e})")),
            Ok(mi) => {
                let found = super::verify::compare(p, &mi);
                let desc: Vec<String> = mi.audio.iter().map(|a| format!("{} {} {}ch", if a.language.is_empty() { "und" } else { &a.language }, a.codec, a.channels)).collect();
                self.log(id, &logf, &format!("Video: {} · Audio: {} [{}] · Sottotitoli: {} · Capitoli: {} · Durata: {:.0}s", mi.video.len(), mi.audio.len(), desc.join(", "), mi.subtitles.len(), mi.chapters.len(), mi.duration));
                if found.is_empty() {
                    self.log(id, &logf, "Tutto presente.");
                }
                for x in found {
                    self.log(id, &logf, &format!("⚠ ANOMALIA: {x}"));
                    self.add_anomaly(id, &x);
                }
            }
            Err(e) => self.add_anomaly(id, &format!("Impossibile analizzare il file finale: {e}")),
        }
        // tempo della sola codifica (per le stime future), senza la pagella
        let enc_secs = started.elapsed().as_secs_f64();
        // pagella di qualità: confronto VMAF con l'originale in alcuni punti del film
        if settings.quality_report && p.mux.is_none() {
            self.log(id, &logf, "\n--- Pagella di qualità (VMAF) ---");
            match super::quality::skip_reason(p) {
                Some(r) => self.log(id, &logf, &format!("Saltata: {r}.")),
                None => {
                    let steps = plan.steps.len();
                    let prog = |pct: f64, msg: String| {
                        self.set_progress(id, pct, "Pagella di qualità", steps, steps + 1, 0.0, "", &fmt_dur(started.elapsed().as_secs_f64()), &msg);
                    };
                    match super::quality::run(p, settings, &self.cancel, &prog) {
                        Ok(r) => {
                            for x in &r.samples {
                                self.log(id, &logf, &format!("  {}  VMAF {:.2}", super::quality::fmt_t(x.at), x.score));
                            }
                            self.log(id, &logf, &format!("Voto: {:.2} ({}) · campione peggiore {:.2} a {} · allineamento {} fotogrammi · {:.0}s", r.score, r.verdict, r.worst, super::quality::fmt_t(r.worst_at), r.offset, r.secs));
                            self.log(id, &logf, &r.advice);
                            if r.worst < 80.0 {
                                self.add_anomaly(id, &format!("Qualità bassa in un tratto: VMAF {:.1} a {}.", r.worst, super::quality::fmt_t(r.worst_at)));
                            }
                            {
                                let mut st = self.st.lock().unwrap();
                                if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                                    j.quality = Some(r);
                                }
                            }
                        }
                        // il file è già completo: un'interruzione o un errore qui non rovinano il lavoro
                        Err(_) if self.cancel.load(Ordering::SeqCst) => self.log(id, &logf, "Pagella interrotta."),
                        Err(e) if e.starts_with("non disponibile") => self.log(id, &logf, &format!("Saltata: {e}.")),
                        Err(e) => self.log(id, &logf, &format!("Pagella non riuscita: {e}")),
                    }
                }
            }
        }
        self.log(id, &logf, &format!("\n✔ Completato in {} — {:.1} MB", fmt_dur(started.elapsed().as_secs_f64()), size as f64 / 1048576.0));
        // per le stime future di tempo e dimensione
        super::stats::record(p, enc_secs, size);
        if !settings.keep_temp {
            let _ = std::fs::remove_dir_all(&plan.temp_dir);
        }
        Ok(())
    }

    fn spawn(&self, id: u64, c: &Cmd, priority: &str, stdin: Stdio, stdout: Stdio) -> Result<Child, String> {
        let mut cmd = Command::new(&c.program);
        cmd.args(&c.args).stdin(stdin).stdout(stdout).stderr(Stdio::piped());
        apply_env(&mut cmd, c);
        util::prepare_command(&mut cmd, priority);
        let child = cmd.spawn().map_err(|e| format!("Impossibile avviare {}: {e}", c.program))?;
        let mut st = self.st.lock().unwrap();
        st.pids.entry(id).or_default().push(child.id());
        if st.paused {
            set_suspended(child.id(), true);
        }
        Ok(child)
    }

    fn unregister(&self, id: u64, pid: u32) {
        if let Some(v) = self.st.lock().unwrap().pids.get_mut(&id) {
            v.retain(|p| *p != pid);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn report(&self, id: u64, agg: &Mutex<Agg>, key: usize, weight: f64, pct: f64, fps: Option<f64>, label: &str, count: usize, started: Instant, line: &str) {
        let mut a = agg.lock().unwrap();
        let e = a.live.entry(key).or_insert((weight, 0.0, 0.0));
        if pct >= e.1 {
            e.1 = pct;
        }
        if let Some(f) = fps {
            e.2 = f;
        }
        if a.last.elapsed().as_millis() < 250 {
            return;
        }
        a.last = Instant::now();
        let total = (a.done + a.live.values().map(|(w, p, _)| w * p / 100.0).sum::<f64>()).clamp(0.0, 1.0);
        let fps_sum: f64 = a.live.values().map(|x| x.2).sum();
        let running = a.live.len();
        drop(a);
        let el = started.elapsed().as_secs_f64();
        let eta = if total > 0.005 { el * (1.0 - total) / total } else { f64::NAN };
        let lbl = if running > 1 { format!("{label} (+{} in parallelo)", running - 1) } else { label.to_string() };
        self.set_progress(id, total * 100.0, &lbl, key, count, fps_sum, &fmt_dur(eta), &fmt_dur(el), line);
    }

    #[allow(clippy::too_many_arguments)]
    fn run_step(
        &self,
        id: u64,
        step: &Step,
        index: usize,
        count: usize,
        started: Instant,
        settings: &Settings,
        logf: Arc<Mutex<Option<std::fs::File>>>,
        agg: Arc<Mutex<Agg>>,
    ) -> Result<(), String> {
        let (mut first, second) = match &step.pipe_into {
            Some(enc) => {
                let mut dec = self.spawn(id, &step.cmd, &settings.priority, Stdio::null(), Stdio::piped())?;
                let out = dec.stdout.take().ok_or("pipe non disponibile")?;
                let encp = self.spawn(id, enc, &settings.priority, Stdio::from(out), Stdio::piped())?;
                (dec, Some(encp))
            }
            None => (self.spawn(id, &step.cmd, &settings.priority, Stdio::null(), Stdio::piped())?, None),
        };

        let tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let mut readers = Vec::new();
        let mut streams: Vec<Box<dyn Read + Send>> = Vec::new();
        if let Some(e) = first.stderr.take() {
            streams.push(Box::new(e));
        }
        if second.is_none() {
            if let Some(o) = first.stdout.take() {
                streams.push(Box::new(o));
            }
        }
        let mut second = second;
        if let Some(s) = second.as_mut() {
            if let Some(e) = s.stderr.take() {
                streams.push(Box::new(e));
            }
            if let Some(o) = s.stdout.take() {
                streams.push(Box::new(o));
            }
        }
        let last_prog: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        // modalità diretta di NVEncC/QSVEncC/VCEEncC: tracce perse all'apertura → si ferma e si riparte in sicura
        let watch_missing = step.pipe_into.is_none() && step.label.starts_with("Codifica ") && step.label.contains("(GPU)") && !step.label.contains("modalità sicura");
        let missing = Arc::new(AtomicBool::new(false));
        for stream in streams {
            let q = self.clone();
            let missing = missing.clone();
            let tail = tail.clone();
            let last_prog = last_prog.clone();
            let logf = logf.clone();
            let agg = agg.clone();
            let label = step.label.clone();
            let (dur, frames, weight) = (step.duration, step.frames, step.weight);
            readers.push(std::thread::spawn(move || {
                let mut last_logged = -5.0f64;
                let mut reader = std::io::BufReader::new(stream);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    // legge fino a \n oppure \r (i tool aggiornano la riga con \r)
                    let mut byte = [0u8; 1];
                    let mut got = false;
                    loop {
                        match reader.read(&mut byte) {
                            Ok(0) => break,
                            Ok(_) => {
                                got = true;
                                if byte[0] == b'\n' || byte[0] == b'\r' {
                                    break;
                                }
                                buf.push(byte[0]);
                            }
                            Err(_) => break,
                        }
                    }
                    if !got {
                        break;
                    }
                    let line = String::from_utf8_lossy(&buf).trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    let pr = parse_progress(&line, dur, frames);
                    let is_progress = pr.percent.is_some();
                    if let Some(pc) = pr.percent {
                        q.report(id, &agg, index, weight, pc, pr.fps, &label, count, started, &line);
                        // nel registro una riga di avanzamento ogni 5%: se il processo si blocca si sa dove
                        if pc >= last_logged + 5.0 {
                            last_logged = (pc / 5.0).floor() * 5.0;
                            q.log(id, &logf, &line);
                        }
                        *last_prog.lock().unwrap() = line.clone();
                    }
                    if !is_progress && watch_missing && line.contains("failed to find") && line.contains("preread") {
                        q.log(id, &logf, &line);
                        q.log(id, &logf, "!!! NVEncC ha perso una traccia audio/sottotitoli: lo fermo subito per ripartire in modalità sicura.");
                        tail.lock().unwrap().push(format!("{MISSING_STREAM} {line}"));
                        missing.store(true, Ordering::SeqCst);
                        q.kill_job(id);
                        continue;
                    }
                    if !is_progress {
                        if let Some(x) = super::verify::line_anomaly(&line) {
                            q.add_anomaly(id, &format!("{label}: {x}"));
                        }
                    }
                    if !is_progress || line.contains("error") || line.contains("Error") {
                        let mut t = tail.lock().unwrap();
                        t.push(line.clone());
                        if t.len() > 30 {
                            t.remove(0);
                        }
                        drop(t);
                        q.log(id, &logf, &line);
                    }
                }
            }));
        }
        let mut st2_ok = true;
        let mut code2 = String::new();
        if let Some(mut s) = second {
            let r = s.wait().map_err(|e| e.to_string())?;
            self.unregister(id, s.id());
            st2_ok = r.success();
            code2 = format!("{r}");
        }
        let r1 = first.wait().map_err(|e| e.to_string())?;
        self.unregister(id, first.id());
        for r in readers {
            let _ = r.join();
        }
        agg.lock().unwrap().live.remove(&index);
        if self.cancel.load(Ordering::SeqCst) {
            return Err("Annullato".into());
        }
        if missing.load(Ordering::SeqCst) {
            let t = tail.lock().unwrap();
            let l = t.iter().rev().find(|x| x.starts_with(MISSING_STREAM)).cloned().unwrap_or_default();
            return Err(format!("{} interrotta: {}\n{}", step.label, MISSING_STREAM, l.trim_start_matches(MISSING_STREAM).trim()));
        }
        // In pipe conta l'esito dell'encoder; il decoder può terminare con "broken pipe"
        let mut ok = if step.pipe_into.is_some() { st2_ok } else { r1.success() };
        // mkvmerge esce con 1 quando ha solo degli avvisi: il file è stato creato
        let is_mkvmerge = std::path::Path::new(&step.cmd.program).file_stem().map(|x| x.to_string_lossy().eq_ignore_ascii_case("mkvmerge")).unwrap_or(false);
        if !ok && step.pipe_into.is_none() && is_mkvmerge && r1.code() == Some(1) {
            ok = true;
            self.add_anomaly(id, "mkvmerge ha terminato con degli avvisi (vedi il Log).");
        }
        if !ok {
            let t = tail.lock().unwrap();
            let mut last: Vec<String> = t.iter().rev().take(8).rev().cloned().collect();
            let lp = last_prog.lock().unwrap().clone();
            if !lp.is_empty() {
                last.push(format!("Ultimo avanzamento: {lp}"));
            }
            let msg = format!(
                "{} fallito ({}). Ultime righe:\n{}",
                step.label,
                if step.pipe_into.is_some() { code2 } else { format!("{r1}") },
                last.join("\n")
            );
            self.log(id, &logf, &format!("\n*** {msg}"));
            return Err(msg);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn set_progress(&self, id: u64, progress: f64, step: &str, step_index: usize, step_count: usize, fps: f64, eta: &str, elapsed: &str, line: &str) {
        {
            let mut st = self.st.lock().unwrap();
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                j.progress = progress;
                j.step = step.to_string();
                j.step_index = step_index;
                j.step_count = step_count;
                j.fps = fps;
                j.eta = eta.to_string();
                j.elapsed = elapsed.to_string();
            }
        }
        (self.emit)(QueueEvent::Progress {
            id,
            progress,
            step: step.to_string(),
            step_index,
            step_count,
            fps,
            eta: eta.to_string(),
            elapsed: elapsed.to_string(),
            line: line.to_string(),
        });
    }
}

/// Legge le ultime righe di log di un job.
pub fn read_log(id: u64) -> String {
    let mut s = String::new();
    if let Ok(f) = std::fs::File::open(log_path(id)) {
        let r = std::io::BufReader::new(f);
        let lines: Vec<String> = r.lines().map_while(Result::ok).collect();
        let start = lines.len().saturating_sub(2000);
        s = lines[start..].join("\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_formats() {
        let p = parse_progress("frame= 1234 fps= 98 q=28.0 size= 1024kB time=00:00:50.00 bitrate=...", 100.0, 0);
        assert_eq!(p.percent.map(|x| x.round()), Some(50.0));
        assert_eq!(p.fps, Some(98.0));
        let p = parse_progress("[12.3%] 123/1000 frames, 45.67 fps, 1234.56 kb/s, eta 0:01:23", 0.0, 0);
        assert_eq!(p.percent, Some(12.3));
        assert_eq!(p.fps, Some(45.67));
        let p = parse_progress("[45.1%] 1234 frames: 345.67 fps, 4567 kb/s, remain 0:01:23, GPU 50%", 0.0, 0);
        assert_eq!(p.percent, Some(45.1));
        assert_eq!(p.fps, Some(345.67));
        let p = parse_progress("Encoding frame  250 1.23 kbps 10.00 fps", 0.0, 1000);
        assert_eq!(p.percent, Some(25.0));
    }
}

/// Esegue un piano senza coda (usato dal CRF automatico). Ritorna errore con le ultime righe.
pub fn run_plan_blocking(plan: &Plan, priority: &str, cancel: &AtomicBool) -> Result<(), String> {
    std::fs::create_dir_all(&plan.temp_dir).map_err(|e| e.to_string())?;
    for d in &plan.dirs {
        let _ = std::fs::create_dir_all(d);
    }
    for (path, content) in &plan.files {
        std::fs::write(path, content).map_err(|e| e.to_string())?;
    }
    for step in &plan.steps {
        if cancel.load(Ordering::SeqCst) {
            return Err("Annullato".into());
        }
        run_cmd_blocking(&step.cmd, step.pipe_into.as_ref(), priority, cancel)
            .map_err(|e| format!("{}: {}", step.label, e))?;
    }
    Ok(())
}

/// Esegue un comando (eventualmente in pipe in un secondo) e ne raccoglie lo stderr.
pub fn run_cmd_blocking(c: &Cmd, pipe: Option<&Cmd>, priority: &str, cancel: &AtomicBool) -> Result<String, String> {
    let mk = |c: &Cmd, stdin: Stdio, stdout: Stdio| -> Result<Child, String> {
        let mut cmd = Command::new(&c.program);
        cmd.args(&c.args).stdin(stdin).stdout(stdout).stderr(Stdio::piped());
        apply_env(&mut cmd, c);
        util::prepare_command(&mut cmd, priority);
        cmd.spawn().map_err(|e| format!("Impossibile avviare {}: {e}", c.program))
    };
    let mut first = match pipe {
        Some(_) => mk(c, Stdio::null(), Stdio::piped())?,
        None => mk(c, Stdio::null(), Stdio::null())?,
    };
    let mut second = match pipe {
        Some(p2) => {
            let out = first.stdout.take().ok_or("pipe non disponibile")?;
            Some(mk(p2, Stdio::from(out), Stdio::null())?)
        }
        None => None,
    };
    let mut handles = Vec::new();
    for ch in std::iter::once(&mut first).chain(second.iter_mut()) {
        if let Some(mut e) = ch.stderr.take() {
            handles.push(std::thread::spawn(move || {
                let mut b = Vec::new();
                let _ = e.read_to_end(&mut b);
                String::from_utf8_lossy(&b).to_string()
            }));
        }
    }
    // attesa con controllo annullamento
    let wait = |ch: &mut Child| -> Result<std::process::ExitStatus, String> {
        loop {
            if let Some(st) = ch.try_wait().map_err(|e| e.to_string())? {
                return Ok(st);
            }
            if cancel.load(Ordering::SeqCst) {
                kill_tree(ch.id());
                let _ = ch.wait();
                return Err("Annullato".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    let st2 = match second.as_mut() {
        Some(s2) => Some(wait(s2)?),
        None => None,
    };
    let st1 = wait(&mut first)?;
    let log: String = handles.into_iter().filter_map(|h| h.join().ok()).collect::<Vec<_>>().join("\n");
    let ok = match st2 {
        Some(s2) => s2.success(),
        None => st1.success(),
    };
    if ok {
        Ok(log)
    } else {
        let last: Vec<&str> = log.lines().rev().filter(|l| !l.trim().is_empty()).take(5).collect();
        Err(last.into_iter().rev().collect::<Vec<_>>().join("\n"))
    }
}
