// Steflix Studio — encoder video stile StaxRip in Rust + Tauri
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;

use crate::engine::autoq;
use crate::engine::cmdbuild;
use crate::engine::hw::{self, HwReport};
use crate::engine::media::{self, CropResult};
use crate::engine::project::{self, Project};
use crate::engine::queue::{self, Emitter, Job, Queue};
use crate::engine::templates::{self, Template};
use crate::engine::tools::{self, Settings, ToolInfo};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{Emitter as _, Manager, State};

struct AppState {
    queue: Queue,
    settings: Arc<Mutex<Settings>>,
}

impl AppState {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// ───────────── impostazioni & strumenti ─────────────

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    settings.save()?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
async fn detect_tools(state: State<'_, AppState>) -> Result<Vec<ToolInfo>, String> {
    let s = state.settings();
    blocking(move || Ok(tools::detect_all(&s))).await
}

#[tauri::command]
async fn detect_hw(state: State<'_, AppState>) -> Result<HwReport, String> {
    let s = state.settings();
    blocking(move || Ok(hw::detect(&s))).await
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    config_dir: String,
    exe_dir: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        config_dir: engine::util::config_dir().display().to_string(),
        exe_dir: engine::util::exe_dir().display().to_string(),
    }
}

// ───────────── sorgente ─────────────

#[tauri::command]
async fn probe_file(state: State<'_, AppState>, path: String) -> Result<Project, String> {
    let s = state.settings();
    blocking(move || {
        let mi = media::probe(&s, &path)?;
        Ok(Project::from_media(mi, &s))
    })
    .await
}

#[tauri::command]
fn vs_script_text(state: State<'_, AppState>, project: Project) -> Result<String, String> {
    let s = state.settings();
    let (_, _, plugins) = cmdbuild::vs_paths(&s).ok_or("VapourSynth non trovato (tools\\VapourSynth)")?;
    Ok(cmdbuild::vs_script(&project, &plugins))
}

#[tauri::command]
async fn autocrop(state: State<'_, AppState>, project: Project) -> Result<CropResult, String> {
    let s = state.settings();
    blocking(move || {
        let mi = project.media.as_ref().ok_or("Carica prima un sorgente")?;
        media::autocrop(&s, mi)
    })
    .await
}

#[tauri::command]
async fn preview(state: State<'_, AppState>, project: Project, time: f64, filtered: bool, width: Option<u32>) -> Result<String, String> {
    let s = state.settings();
    blocking(move || templates::preview(&s, &project, time, filtered, width.unwrap_or(0))).await
}

#[tauri::command]
async fn thumbnails(state: State<'_, AppState>, project: Project, count: u32, width: u32) -> Result<Vec<String>, String> {
    let s = state.settings();
    blocking(move || Ok(templates::thumbnails(&s, &project, count, width))).await
}

// ───────────── CRF automatico ─────────────

static AUTOQ_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
async fn vmaf_available(state: State<'_, AppState>) -> Result<bool, String> {
    let s = state.settings();
    blocking(move || Ok(autoq::vmaf_available(&s))).await
}

#[tauri::command]
async fn auto_quality(app: tauri::AppHandle, state: State<'_, AppState>, project: Project, request: autoq::AutoQRequest) -> Result<autoq::AutoQResult, String> {
    let s = state.settings();
    AUTOQ_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    blocking(move || {
        let emit = |m: String| {
            let _ = app.emit("autoq", m);
        };
        autoq::run(&project, &s, &request, &AUTOQ_CANCEL, &emit)
    })
    .await
}

#[tauri::command]
fn auto_quality_cancel() {
    AUTOQ_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[derive(Serialize)]
struct PlanInfo {
    commands: Vec<String>,
    labels: Vec<String>,
    warnings: Vec<String>,
    bitrate: u32,
    width: u32,
    height: u32,
    duration: f64,
    frames: u64,
    estimate: engine::stats::Estimate,
}

#[tauri::command]
fn plan(state: State<'_, AppState>, project: Project) -> Result<PlanInfo, String> {
    let s = state.settings();
    let (w, h) = cmdbuild::output_dims(&project);
    match cmdbuild::build_plan(&project, &s) {
        Ok(p) => Ok(PlanInfo {
            commands: p.steps.iter().map(|x| x.display()).collect(),
            labels: p.steps.iter().map(|x| x.label.clone()).collect(),
            warnings: p.warnings,
            bitrate: project.effective_bitrate(),
            width: w,
            height: h,
            duration: project.effective_duration(),
            frames: project.total_frames(),
            estimate: engine::stats::estimate(&project, project.effective_bitrate()),
        }),
        Err(e) => Ok(PlanInfo {
            commands: vec![],
            labels: vec![],
            warnings: {
                let mut v = project::validate(&project);
                if !project.source.is_empty() && !v.contains(&e) {
                    v.insert(0, e);
                }
                v
            },
            bitrate: project.effective_bitrate(),
            width: w,
            height: h,
            duration: project.effective_duration(),
            frames: project.total_frames(),
            estimate: engine::stats::estimate(&project, project.effective_bitrate()),
        }),
    }
}

#[tauri::command]
fn default_output(state: State<'_, AppState>, project: Project) -> String {
    project::default_output(&project, &state.settings())
}

#[derive(Serialize)]
struct ForcedScan {
    project: Project,
    found: Vec<String>,
}

/// Ricerca dei sottotitoli forzati con conteggio completo dei sottotitoli di ogni traccia.
#[tauri::command]
async fn forced_scan(state: State<'_, AppState>, project: Project) -> Result<ForcedScan, String> {
    let s = state.settings();
    blocking(move || {
        let mut p = project;
        let path = engine::project::plain_source(&p.source).to_string();
        let counts = engine::forced::count_events(&s, &path)?;
        if let Some(mi) = p.media.as_mut() {
            for st in mi.subtitles.iter_mut() {
                if let Some((_, n)) = counts.iter().find(|(i, _)| *i == st.index) {
                    st.events = *n;
                }
            }
        }
        let found = engine::forced::apply(&mut p);
        Ok(ForcedScan { project: p, found })
    })
    .await
}

/// Anteprima del nome con un modello non ancora salvato (Impostazioni).
#[tauri::command]
fn output_name_preview(state: State<'_, AppState>, project: Project, template: String) -> String {
    let mut s = state.settings();
    s.output_template = template;
    project::default_output(&project, &s)
}

// ───────────── progetti & template ─────────────

#[tauri::command]
fn save_project(path: String, project: Project) -> Result<(), String> {
    let s = serde_json::to_string_pretty(&project).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_project(path: String) -> Result<Project, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| format!("Progetto non valido: {e}"))
}

#[tauri::command]
fn list_templates() -> Vec<Template> {
    templates::list()
}

#[tauri::command]
fn save_template(name: String, description: String, project: Project) -> Result<(), String> {
    let mut t = Template::from_project(&name, &project);
    t.description = description;
    templates::save(&t)
}

#[tauri::command]
fn delete_template(name: String) -> Result<(), String> {
    templates::delete(&name)
}

#[tauri::command]
fn put_template(template: Template, old_name: Option<String>) -> Result<Template, String> {
    templates::put(template, old_name.as_deref())
}

#[tauri::command]
fn template_from_project(name: String, project: Project) -> Template {
    Template::from_project(&templates::free_name(&name), &project)
}

#[tauri::command]
fn free_template_name(name: String) -> String {
    templates::free_name(&name)
}

#[tauri::command]
fn export_template(template: Template, path: String) -> Result<(), String> {
    templates::export(&template, &path)
}

#[tauri::command]
fn export_all_templates(path: String) -> Result<usize, String> {
    templates::export_all(&path)
}

#[tauri::command]
fn import_templates(path: String, replace: Option<bool>) -> Result<Vec<String>, String> {
    templates::import(&path, replace.unwrap_or(false))
}

#[tauri::command]
fn apply_template(state: State<'_, AppState>, project: Project, template: Template) -> Project {
    let mut p = project;
    template.apply(&mut p, &state.settings());
    p
}

// ───────────── coda ─────────────

#[tauri::command]
fn queue_add(state: State<'_, AppState>, project: Project) -> Result<u64, String> {
    state.queue.add(project, &state.settings())
}

#[derive(Serialize)]
struct QueueSnapshot {
    jobs: Vec<Job>,
    running: bool,
    paused: bool,
}

#[tauri::command]
fn queue_get(state: State<'_, AppState>) -> QueueSnapshot {
    let (jobs, running, paused) = state.queue.snapshot();
    QueueSnapshot { jobs, running, paused }
}

#[tauri::command]
fn queue_remove(state: State<'_, AppState>, id: u64) {
    state.queue.remove(id)
}

#[tauri::command]
fn queue_move(state: State<'_, AppState>, id: u64, delta: i32) {
    state.queue.move_job(id, delta)
}

#[tauri::command]
fn queue_reset(state: State<'_, AppState>, id: u64) {
    state.queue.reset(id)
}

#[tauri::command]
fn queue_clear(state: State<'_, AppState>) {
    state.queue.clear_finished()
}

#[tauri::command]
fn queue_update(state: State<'_, AppState>, id: u64, project: Project) -> Result<(), String> {
    state.queue.update_project(id, project, &state.settings())
}

#[tauri::command]
fn queue_start(state: State<'_, AppState>) {
    let s = state.settings.clone();
    state.queue.start(Arc::new(move || s.lock().unwrap().clone()));
}

#[tauri::command]
fn queue_stop(state: State<'_, AppState>) {
    state.queue.stop()
}

#[tauri::command]
fn queue_pause(state: State<'_, AppState>, pause: bool) {
    state.queue.pause(pause)
}

#[tauri::command]
fn queue_stop_after(state: State<'_, AppState>, value: bool) {
    state.queue.stop_after_current(value)
}

#[tauri::command]
fn job_log(id: u64) -> String {
    queue::read_log(id)
}

// ───────────── sistema ─────────────

#[tauri::command]
fn open_path(path: String, select: bool) -> Result<(), String> {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        if select {
            c.arg(format!("/select,{}", path));
        } else {
            c.arg(&path);
        }
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        let p = if select { engine::util::parent_dir(&path).display().to_string() } else { path };
        c.arg(p);
        c
    };
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn file_exists(path: String) -> bool {
    std::path::Path::new(&path).exists()
}

#[derive(Serialize)]
struct JobEstimate {
    id: u64,
    estimate: engine::stats::Estimate,
}

#[tauri::command]
fn queue_estimates(state: State<'_, AppState>) -> Vec<JobEstimate> {
    state.queue.estimates().into_iter().map(|(id, estimate)| JobEstimate { id, estimate }).collect()
}

// ───────────── Fusione versioni ─────────────

#[tauri::command]
async fn hybrid_analyze(app: tauri::AppHandle, state: State<'_, AppState>, guide: String, hd: String) -> Result<engine::hybrid::HybridPlan, String> {
    let s = state.settings();
    blocking(move || {
        let emit = |p: engine::hybrid::HybridProgress| {
            let _ = app.emit("hybrid", p);
        };
        engine::hybrid::analyze(&s, &guide, &hd, &emit)
    })
    .await
}

#[tauri::command]
async fn hybrid_encode(app: tauri::AppHandle, state: State<'_, AppState>, work_dir: String, options: engine::hybrid::EncodeOptions) -> Result<String, String> {
    let s = state.settings();
    blocking(move || {
        let plan = engine::hybrid::load_plan(&work_dir)?;
        let emit = |p: engine::hybrid::HybridProgress| {
            let _ = app.emit("hybrid", p);
        };
        engine::util::keep_awake(true);
        let r = engine::hybrid::encode(&s, &plan, &options, &emit);
        engine::util::keep_awake(false);
        r
    })
    .await
}

#[tauri::command]
async fn hybrid_sync(app: tauri::AppHandle, state: State<'_, AppState>, work_dir: String) -> Result<Vec<engine::hybrid::sync::SyncResult>, String> {
    let s = state.settings();
    blocking(move || {
        let emit = |p: engine::hybrid::HybridProgress| {
            let _ = app.emit("hybrid", p);
        };
        engine::hybrid::measure_sync(&s, &work_dir, &emit)
    })
    .await
}

#[tauri::command]
async fn hybrid_ab(state: State<'_, AppState>, work_dir: String, order: u32, delay_ms: i64) -> Result<(String, String), String> {
    let s = state.settings();
    blocking(move || engine::hybrid::ab_clips(&s, &work_dir, order, delay_ms)).await
}

#[tauri::command]
async fn hybrid_ai_review(app: tauri::AppHandle, state: State<'_, AppState>, work_dir: String) -> Result<engine::hybrid::ReviewResult, String> {
    let s = state.settings();
    blocking(move || {
        let emit = |p: engine::hybrid::HybridProgress| {
            let _ = app.emit("hybrid", p);
        };
        engine::hybrid::ai_review(&s, &work_dir, &emit)
    })
    .await
}

#[tauri::command]
async fn hybrid_use_guide(work_dir: String, ranges: Vec<(f64, f64)>) -> Result<engine::hybrid::HybridPlan, String> {
    blocking(move || engine::hybrid::use_guide_for(&work_dir, &ranges, "Revisione IA")).await
}

#[tauri::command]
fn hybrid_cancel() {
    engine::hybrid::CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
}

// ───────────── IA locale (facoltativa) ─────────────

#[tauri::command]
async fn ai_status(state: State<'_, AppState>) -> Result<engine::ai::AiStatus, String> {
    let s = state.settings();
    blocking(move || Ok(engine::ai::discover(&s))).await
}

#[tauri::command]
async fn ai_test(state: State<'_, AppState>) -> Result<String, String> {
    let s = state.settings();
    blocking(move || {
        let sv = engine::ai::llm_or_err(&s)?;
        let t = std::time::Instant::now();
        let r = engine::ai::chat(&sv, "", "Reply with the single word OK.", &[], 20, 120.0)?;
        Ok(format!("{} · {} · {:.1} s · «{}»", sv.name, sv.model, t.elapsed().as_secs_f64(), r.chars().take(60).collect::<String>()))
    })
    .await
}

#[tauri::command]
async fn ai_explain_job(state: State<'_, AppState>, id: u64, ui_lang: String) -> Result<String, String> {
    let s = state.settings();
    let job = state.queue.snapshot().0.into_iter().find(|j| j.id == id).ok_or("Lavoro non trovato")?;
    blocking(move || {
        let mut log = queue::read_log(id);
        if !job.error.is_empty() {
            log.push_str("\nERROR: ");
            log.push_str(&job.error);
        }
        engine::ai::explain_error(&s, &ui_lang, &job.commands.join("\n"), &log)
    })
    .await
}

#[tauri::command]
async fn ai_track_language(state: State<'_, AppState>, path: String, audio_order: u32, duration: f64) -> Result<engine::ai::LangResult, String> {
    let s = state.settings();
    blocking(move || engine::ai::detect_track_language(&s, &path, audio_order, duration)).await
}

// ───────────── multiplexer (mkvmerge) ─────────────

#[tauri::command]
async fn mux_identify(state: State<'_, AppState>, path: String, first: bool) -> Result<engine::mux::MuxSource, String> {
    let s = state.settings();
    blocking(move || engine::mux::identify(&s, &path, first)).await
}

#[derive(Serialize)]
struct MuxPreview {
    command: String,
    warnings: Vec<String>,
    error: String,
}

#[tauri::command]
fn mux_preview(state: State<'_, AppState>, job: engine::mux::MuxJob) -> MuxPreview {
    let s = state.settings();
    let mkv = tools::resolve(&s, "mkvmerge").map(|p| p.display().to_string()).unwrap_or_else(|| "mkvmerge".into());
    match engine::mux::build_args(&job) {
        Ok(a) => MuxPreview { command: engine::util::cmdline(&mkv, &a), warnings: engine::mux::warnings(&job), error: String::new() },
        Err(e) => MuxPreview { command: String::new(), warnings: engine::mux::warnings(&job), error: e },
    }
}

#[tauri::command]
async fn mux_autosync(app: tauri::AppHandle, state: State<'_, AppState>, reference: engine::sync::SyncTrack, target: engine::sync::SyncTrack) -> Result<engine::sync::SyncResult, String> {
    let s = state.settings();
    blocking(move || {
        let emit = |p: engine::sync::SyncProgress| {
            let _ = app.emit("muxsync", p);
        };
        engine::sync::analyze(&s, &reference, &target, &emit)
    })
    .await
}

// ───────────── aggiornamento del programma ─────────────

#[tauri::command]
async fn app_update_check(state: State<'_, AppState>) -> Result<engine::appupdate::AppUpdate, String> {
    let s = state.settings();
    blocking(move || engine::appupdate::check(&s)).await
}

#[tauri::command]
async fn app_update_install(app: tauri::AppHandle, state: State<'_, AppState>, update: engine::appupdate::AppUpdate) -> Result<String, String> {
    let (_, running, _) = state.queue.snapshot();
    if running {
        return Err("La coda è in esecuzione: aspetta che finisca (o fermala) prima di aggiornare il programma.".into());
    }
    let s = state.settings();
    let h = app.clone();
    let r = blocking(move || {
        let emit = |p: engine::appupdate::AppProgress| {
            let _ = h.emit("appupdate", p);
        };
        engine::appupdate::install(&s, &update, &emit)
    })
    .await?;
    if r == "installer" {
        // l'installer completo deve poter sostituire i file: il programma si chiude
        std::thread::sleep(std::time::Duration::from_millis(800));
        app.exit(0);
    }
    Ok(r)
}

#[tauri::command]
fn app_restart(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (_, running, _) = state.queue.snapshot();
    if running {
        return Err("La coda è in esecuzione: il riavvio la interromperebbe.".into());
    }
    engine::appupdate::relaunch()?;
    app.exit(0);
    Ok(())
}

// ───────────── aggiornamenti codec e plugin ─────────────

#[tauri::command]
async fn updates_check(state: State<'_, AppState>) -> Result<Vec<engine::updater::UpdInfo>, String> {
    let s = state.settings();
    blocking(move || Ok(engine::updater::check(&s))).await
}

#[derive(Serialize)]
struct UpdResult {
    id: String,
    ok: bool,
    message: String,
}

#[tauri::command]
async fn updates_run(app: tauri::AppHandle, state: State<'_, AppState>, ids: Vec<String>) -> Result<Vec<UpdResult>, String> {
    let (_, running, _) = state.queue.snapshot();
    if running {
        return Err("La coda è in esecuzione: aspetta che finisca (o fermala) prima di aggiornare gli strumenti.".into());
    }
    let s = state.settings();
    blocking(move || {
        let emit = |p: engine::updater::UpdProgress| {
            let _ = app.emit("updates", p);
        };
        Ok(engine::updater::update(&s, &ids, &emit)
            .into_iter()
            .map(|(id, r)| match r {
                Ok(v) => UpdResult { id, ok: true, message: format!("Aggiornato a {v}") },
                Err(e) => UpdResult { id, ok: false, message: e },
            })
            .collect())
    })
    .await
}

#[tauri::command]
fn updates_backups(state: State<'_, AppState>) -> Vec<engine::updater::BackupInfo> {
    engine::updater::backups(&state.settings())
}

#[tauri::command]
async fn updates_restore(state: State<'_, AppState>, name: String) -> Result<String, String> {
    let (_, running, _) = state.queue.snapshot();
    if running {
        return Err("La coda è in esecuzione: aspetta che finisca prima di ripristinare.".into());
    }
    let s = state.settings();
    blocking(move || engine::updater::restore(&s, &name)).await
}

fn main() {
    engine::appupdate::startup();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let emit: Emitter = Arc::new(move |ev| {
                let _ = handle.emit("queue", ev);
            });
            let settings = Arc::new(Mutex::new(Settings::load()));
            app.manage(AppState { queue: Queue::new(emit), settings });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            detect_tools,
            detect_hw,
            app_info,
            probe_file,
            vs_script_text,
            autocrop,
            preview,
            thumbnails,
            vmaf_available,
            auto_quality,
            auto_quality_cancel,
            plan,
            default_output,
            output_name_preview,
            forced_scan,
            save_project,
            load_project,
            list_templates,
            save_template,
            delete_template,
            apply_template,
            put_template,
            template_from_project,
            free_template_name,
            export_template,
            export_all_templates,
            import_templates,
            queue_add,
            queue_get,
            queue_remove,
            queue_move,
            queue_reset,
            queue_clear,
            queue_update,
            queue_start,
            queue_stop,
            queue_pause,
            queue_stop_after,
            job_log,
            open_path,
            file_exists,
            queue_estimates,
            mux_identify,
            mux_preview,
            mux_autosync,
            hybrid_analyze,
            hybrid_encode,
            hybrid_cancel,
            hybrid_sync,
            hybrid_ab,
            hybrid_ai_review,
            hybrid_use_guide,
            ai_status,
            ai_test,
            ai_explain_job,
            ai_track_language,
            app_update_check,
            app_update_install,
            app_restart,
            updates_check,
            updates_run,
            updates_backups,
            updates_restore
        ])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di Steflix Studio");
}
