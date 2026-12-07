//! Tauri backend: exposes the VoiceLab engine to the web UI.

mod mods;
mod settings;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use base64::prelude::{BASE64_STANDARD, Engine};
use serde::Serialize;
use settings::Settings;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use voicelab_core::audio::devices::{self, DeviceInfo, Direction};
use voicelab_core::audio::{Controls, LiveConfig, LiveEngine, LiveInfo, StatsSnapshot, VB_CABLE_URL, record};
use voicelab_core::engine::bench::BenchStat;
use voicelab_core::engine::download;
use voicelab_core::engine::vc::SAMPLE_RATE;
use voicelab_core::setup::{self as auto, DevicePlan, Hardware, MicLevel, MicSuggestion, Priority, SetupReport, Tip};
use voicelab_core::update::{self, UpdateInfo};
use voicelab_core::voice::{self, Voice};
use voicelab_core::{ModelDir, SpeakerEncoder, audio_file, paths};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Default)]
struct Inner {
    settings: Settings,
    engine: Option<LiveEngine>,
    models: Option<ModelDir>,
    /// What the last automatic setup found; the tips are built from it.
    report: Option<SetupReport>,
}

pub struct AppState {
    inner: Mutex<Inner>,
    controls: Arc<Controls>,
    /// Global shortcuts that mods (and their scenes) asked for; pressing one tells the UI.
    mod_hotkeys: Mutex<Vec<String>>,
}

impl AppState {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn apply_controls(c: &Controls, s: &Settings) {
    c.gate_db.store(s.gate_db);
    c.input_gain.store(s.input_gain);
    c.output_gain.store(s.output_gain);
    c.monitor.store(s.monitor_enabled, Ordering::Relaxed);
    c.denoise.store(s.denoise, Ordering::Relaxed);
    c.set_effect(s.effect);
    c.pitch.store(s.pitch);
}

fn open_models() -> Option<ModelDir> {
    let dir = paths::models_dir();
    download::is_complete(&dir).then(|| ModelDir::open(&dir).ok()).flatten()
}

#[derive(Serialize)]
struct VoiceDto {
    id: String,
    name: String,
    description: String,
    source: String,
    license: String,
    builtin: bool,
    print: Vec<f32>,
    /// The voice's picture as a `data:` URL, ready for an `<img>` (the CSP allows `data:`).
    portrait: Option<String>,
    /// The picture is the user's own, so it can be removed.
    custom_portrait: bool,
}

impl VoiceDto {
    fn new(v: Voice, builtin: bool, user_dir: &Path) -> Self {
        let portrait = v.portrait(user_dir);
        Self {
            builtin,
            print: v.fingerprint(),
            custom_portrait: portrait.as_ref().is_some_and(|p| p.custom),
            portrait: portrait.and_then(|p| data_url(&p.path)),
            id: v.id,
            name: v.name,
            description: v.description,
            source: v.source,
            license: v.license,
        }
    }
}

/// A portrait file as a `data:` URL; `None` if unreadable or too big to be a thumbnail.
fn data_url(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?;
    let (_, mime) = voice::PORTRAIT_TYPES.iter().find(|(e, _)| e.eq_ignore_ascii_case(ext))?;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(voice::PORTRAIT_MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= voice::PORTRAIT_MAX_BYTES)
        .then(|| format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)))
}

fn voices() -> Vec<VoiceDto> {
    let builtin = paths::builtin_voices_dir();
    let user_dir = paths::user_voices_dir();
    voice::list_voices(&paths::voice_dirs())
        .into_iter()
        .map(|v| {
            let is_builtin = match (&builtin, &v.path) {
                (Some(b), Some(p)) => p.starts_with(b),
                _ => false,
            };
            VoiceDto::new(v, is_builtin, &user_dir)
        })
        .collect()
}

fn find_voice(id: &str) -> CmdResult<Voice> {
    voice::list_voices(&paths::voice_dirs())
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| format!("no existe la voz «{id}»"))
}

#[derive(Serialize)]
struct Overview {
    /// This VoiceLab's version.
    version: &'static str,
    models_ready: bool,
    models_dir: String,
    model_source: String,
    voices: Vec<VoiceDto>,
    inputs: Vec<DeviceInfo>,
    outputs: Vec<DeviceInfo>,
    virtual_cable: Option<DeviceInfo>,
    vb_cable_url: &'static str,
    settings: Settings,
    running: bool,
    info: Option<LiveInfo>,
}

#[tauri::command]
fn overview(state: State<'_, AppState>) -> Overview {
    let inner = state.lock();
    Overview {
        version: env!("CARGO_PKG_VERSION"),
        models_ready: inner.models.is_some(),
        models_dir: paths::models_dir().display().to_string(),
        model_source: download::source(),
        voices: voices(),
        inputs: devices::list(Direction::Input),
        outputs: devices::list(Direction::Output),
        virtual_cable: devices::find_virtual_cable(),
        vb_cable_url: VB_CABLE_URL,
        settings: inner.settings.clone(),
        running: inner.engine.is_some(),
        info: inner.engine.as_ref().map(|e| e.info().clone()),
    }
}

#[derive(Serialize)]
struct LiveStatus {
    running: bool,
    enabled: bool,
    muted: bool,
    stats: Option<StatsSnapshot>,
    error: Option<String>,
}

#[tauri::command]
fn live_status(state: State<'_, AppState>) -> LiveStatus {
    let mut inner = state.lock();
    let mut error = inner.engine.as_ref().and_then(|e| e.last_error());
    if inner.engine.as_ref().is_some_and(|e| !e.is_running()) {
        error = error.or(Some("el motor de audio se detuvo".into()));
        inner.engine = None;
    }
    LiveStatus {
        running: inner.engine.is_some(),
        enabled: state.controls.enabled.load(Ordering::Relaxed),
        muted: state.controls.muted.load(Ordering::Relaxed),
        stats: inner.engine.as_ref().map(|e| e.stats()),
        error,
    }
}

fn start_blocking(app: &AppHandle) -> CmdResult<LiveInfo> {
    let state = app.state::<AppState>();
    let (models, settings) = {
        let mut inner = state.lock();
        inner.engine = None; // stop a previous engine first: it holds the devices
        let models = inner.models.clone().ok_or("faltan los modelos: descárgalos en Ajustes")?;
        (models, inner.settings.clone())
    };
    let voice_id = settings.voice.clone().ok_or("elige una voz primero")?;
    let voice = find_voice(&voice_id)?;
    apply_controls(&state.controls, &settings);
    // Open a monitor stream only when it is a different device than the main output.
    let monitor = settings.monitor.clone().filter(|m| Some(m) != settings.output.as_ref());
    let cfg = LiveConfig {
        input: settings.input.clone(),
        output: settings.output.clone(),
        monitor: monitor.or_else(|| {
            devices::list(Direction::Output).into_iter().find(|d| d.is_default && !d.is_virtual_cable).map(|d| d.id)
        }),
        variant: Some(settings.variant),
        threads: settings.threads,
    };
    let engine =
        LiveEngine::start(&models, cfg, &voice.embedding, state.controls.clone()).map_err(|e| format!("{e:#}"))?;
    let info = engine.info().clone();
    state.lock().engine = Some(engine);
    Ok(info)
}

#[tauri::command]
async fn start_engine(app: AppHandle) -> CmdResult<LiveInfo> {
    tauri::async_runtime::spawn_blocking(move || start_blocking(&app)).await.map_err(err)?
}

#[tauri::command]
fn stop_engine(state: State<'_, AppState>) {
    let engine = state.lock().engine.take();
    drop(engine);
}

#[tauri::command]
fn set_voice(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    switch_voice(&state, id)
}

fn switch_voice(state: &AppState, id: String) -> CmdResult<()> {
    let voice = find_voice(&id)?;
    let mut inner = state.lock();
    if let Some(engine) = &inner.engine {
        engine.set_voice(voice.embedding);
    }
    inner.settings.voice = Some(id);
    inner.settings.save();
    Ok(())
}

/// Voices in the order the UI numbers them: your own first, then the included ones.
fn slot_order() -> Vec<VoiceDto> {
    let (mine, builtin): (Vec<_>, Vec<_>) = voices().into_iter().partition(|v| !v.builtin);
    mine.into_iter().chain(builtin).collect()
}

#[tauri::command]
fn set_flags(state: State<'_, AppState>, enabled: Option<bool>, muted: Option<bool>, monitor: Option<bool>) {
    let c = &state.controls;
    if let Some(v) = enabled {
        c.enabled.store(v, Ordering::Relaxed);
    }
    if let Some(v) = muted {
        c.muted.store(v, Ordering::Relaxed);
    }
    if let Some(v) = monitor {
        c.monitor.store(v, Ordering::Relaxed);
        let mut inner = state.lock();
        inner.settings.monitor_enabled = v;
        inner.settings.save();
    }
}

/// Save settings. Live values (gains, gate) apply at once; device or model changes restart
/// the engine if it is running.
#[tauri::command]
async fn update_settings(app: AppHandle, mut settings: Settings) -> CmdResult<()> {
    settings.sanitize();
    let state = app.state::<AppState>();
    let restart = {
        let mut inner = state.lock();
        let old = &inner.settings;
        let needs_restart = old.input != settings.input
            || old.output != settings.output
            || old.monitor != settings.monitor
            || old.variant != settings.variant
            || old.threads != settings.threads;
        let hotkey_changed = old.hotkey != settings.hotkey
            || old.voice_hotkeys != settings.voice_hotkeys
            || old.hotkey_mute != settings.hotkey_mute
            || old.hotkey_monitor != settings.hotkey_monitor;
        apply_controls(&state.controls, &settings);
        settings.save();
        inner.settings = settings.clone();
        if hotkey_changed {
            let _ = register_hotkeys(&app, &settings);
        }
        needs_restart && inner.engine.is_some()
    };
    if restart {
        tauri::async_runtime::spawn_blocking(move || start_blocking(&app)).await.map_err(err)??;
    }
    Ok(())
}

fn save_cloned(models: &ModelDir, wav16k: &[f32], name: &str, description: &str, source: &str) -> CmdResult<VoiceDto> {
    let name = name.trim();
    if name.is_empty() {
        return Err("ponle un nombre a la voz".into());
    }
    let emb = SpeakerEncoder::new(models, 4).and_then(|mut e| e.embed(wav16k)).map_err(|e| format!("{e:#}"))?;
    let mut v = Voice::new(voice::slug(name), name, emb);
    v.description = description.trim().to_string();
    v.source = source.to_string();
    v.license = "propia".into();
    // Ids are unique across all voices, built-in ones included: pictures are matched by id.
    let taken: Vec<String> = voice::list_voices(&paths::voice_dirs()).into_iter().map(|v| v.id).collect();
    let dir = paths::user_voices_dir();
    let mut path = dir.join(format!("{}.{}", v.id, voice::EXTENSION));
    let mut n = 2;
    while path.exists() || taken.contains(&v.id) {
        v.id = format!("{}-{n}", voice::slug(name));
        path = dir.join(format!("{}.{}", v.id, voice::EXTENSION));
        n += 1;
    }
    v.save(&path).map_err(err)?;
    v.path = Some(path);
    Ok(VoiceDto::new(v, false, &dir))
}

fn models_of(app: &AppHandle) -> CmdResult<ModelDir> {
    app.state::<AppState>().lock().models.clone().ok_or_else(|| "faltan los modelos: descárgalos en Ajustes".into())
}

#[tauri::command]
async fn clone_voice_file(app: AppHandle, path: PathBuf, name: String, description: String) -> CmdResult<VoiceDto> {
    let models = models_of(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let wav = audio_file::read_mono_at(&path, SAMPLE_RATE).map_err(|e| format!("{e:#}"))?;
        let source = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        save_cloned(&models, &wav, &name, &description, &source)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn record_and_clone(app: AppHandle, seconds: f32, name: String, description: String) -> CmdResult<VoiceDto> {
    let models = models_of(&app)?;
    let input = app.state::<AppState>().lock().settings.input.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (wav, rate) = record::record(input.as_deref(), seconds.clamp(3.0, 30.0)).map_err(|e| format!("{e:#}"))?;
        let wav = voicelab_core::dsp::resample::resample_clip(&wav, rate, SAMPLE_RATE).map_err(err)?;
        save_cloned(&models, &wav, &name, &description, "grabación")
    })
    .await
    .map_err(err)?
}

#[tauri::command]
fn delete_voice(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let v = find_voice(&id)?;
    let path = v.path.ok_or("voz sin archivo")?;
    let user_dir = paths::user_voices_dir();
    if !path.starts_with(&user_dir) {
        return Err("las voces incluidas no se pueden borrar".into());
    }
    // Picture first: if anything fails, the voice is still there.
    voice::clear_portrait(&user_dir, &v.id).map_err(err)?;
    std::fs::remove_file(path).map_err(err)?;
    let mut inner = state.lock();
    if inner.settings.voice.as_deref() == Some(id.as_str()) {
        inner.settings.voice = None;
        inner.settings.save();
    }
    Ok(())
}

/// Gives a voice the user's own picture, sent as a `data:image/…;base64,…` URL (the UI crops
/// and shrinks it first). It replaces the built-in illustration until removed.
#[tauri::command]
fn set_voice_portrait(id: String, data_url: String) -> CmdResult<()> {
    let v = find_voice(&id)?;
    let (mime, data) =
        data_url.strip_prefix("data:").and_then(|s| s.split_once(";base64,")).ok_or("la imagen no es válida")?;
    let (ext, _) = voice::PORTRAIT_TYPES.iter().find(|(_, m)| *m == mime).ok_or("formato de imagen no admitido")?;
    let bytes = BASE64_STANDARD.decode(data).map_err(|_| "la imagen no es válida")?;
    voice::set_portrait(&paths::user_voices_dir(), &v.id, &bytes, ext).map_err(err)?;
    Ok(())
}

/// Removes the user's own picture of a voice (built-in voices get their illustration back).
#[tauri::command]
fn clear_voice_portrait(id: String) -> CmdResult<()> {
    let v = find_voice(&id)?;
    voice::clear_portrait(&paths::user_voices_dir(), &v.id).map_err(err)
}

#[derive(Clone, Serialize)]
struct DownloadEvent {
    done: u64,
    total: u64,
    file: String,
}

#[tauri::command]
async fn download_models(app: AppHandle) -> CmdResult<()> {
    let dir = paths::models_dir();
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut last = 0u64;
        download::download(&dir, &download::source(), |p, file| {
            // ~1 event per MB keeps the UI smooth without flooding it.
            if p.done - last >= 1 << 20 || p.done == p.total {
                last = p.done;
                let _ =
                    handle.emit("download-progress", DownloadEvent { done: p.done, total: p.total, file: file.into() });
            }
        })
        .map_err(|e| format!("{e:#}"))?;
        let models = ModelDir::open(&dir).map_err(err)?;
        app.state::<AppState>().lock().models = Some(models);
        Ok(())
    })
    .await
    .map_err(err)?
}

// ---- Updates --------------------------------------------------------------------------------

/// A newer release, if there is one. Offline or GitHub down counts as "nothing new".
#[tauri::command]
async fn check_update() -> Option<UpdateInfo> {
    tauri::async_runtime::spawn_blocking(|| update::check(env!("CARGO_PKG_VERSION")).ok().flatten())
        .await
        .ok()
        .flatten()
}

#[derive(Clone, Serialize)]
struct UpdateProgress {
    done: u64,
    total: u64,
}

/// Downloads the newest installer and hands over to it: it updates the existing installation in
/// place with just a progress bar and starts VoiceLab again. Voices, settings and models are kept.
#[tauri::command]
async fn install_update(app: AppHandle) -> CmdResult<()> {
    let handle = app.clone();
    let installer = tauri::async_runtime::spawn_blocking(move || {
        // Ask again instead of trusting what the UI remembers: the installer must come from here.
        let info = update::check(env!("CARGO_PKG_VERSION"))
            .map_err(|e| format!("{e:#}"))?
            .ok_or("ya tienes la última versión")?;
        let mut last = 0u64;
        update::download_installer(&info, &std::env::temp_dir().join("voicelab-update"), |done, total| {
            if done - last >= 1 << 20 || done == total {
                last = done;
                let _ = handle.emit("update-progress", UpdateProgress { done, total });
            }
        })
        .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(err)??;
    launch_installer(&app, &installer)
}

#[cfg(windows)]
fn launch_installer(app: &AppHandle, installer: &Path) -> CmdResult<()> {
    // /P: only a progress bar, /UPDATE: keep shortcuts and the install folder, /R: start VoiceLab after.
    std::process::Command::new(installer).args(["/P", "/UPDATE", "/R"]).spawn().map_err(err)?;
    let engine = app.state::<AppState>().lock().engine.take();
    drop(engine); // free the audio devices before the installer replaces the files
    app.exit(0);
    Ok(())
}

#[cfg(not(windows))]
fn launch_installer(_app: &AppHandle, _installer: &Path) -> CmdResult<()> {
    Err("La actualización automática solo existe en Windows: descarga el instalador desde la página de la versión."
        .into())
}

// ---- Automatic setup ------------------------------------------------------------------------

fn report_path() -> PathBuf {
    paths::data_dir().join("setup.json")
}

fn load_report() -> Option<SetupReport> {
    std::fs::read_to_string(report_path()).ok().and_then(|t| serde_json::from_str(&t).ok())
}

fn save_report(report: &SetupReport) {
    let path = report_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(report) {
        let _ = std::fs::write(path, text);
    }
}

fn hardware() -> &'static Hardware {
    static HARDWARE: std::sync::OnceLock<Hardware> = std::sync::OnceLock::new();
    HARDWARE.get_or_init(Hardware::detect)
}

#[derive(Serialize)]
struct SetupProbe {
    hardware: Hardware,
    devices: DevicePlan,
    models_ready: bool,
    report: Option<SetupReport>,
    tips: Vec<Tip>,
}

fn probe(state: &AppState) -> SetupProbe {
    let inputs = devices::list(Direction::Input);
    let outputs = devices::list(Direction::Output);
    let plan = auto::plan_devices(&inputs, &outputs, devices::find_virtual_cable());
    let inner = state.lock();
    let hw = hardware();
    let (results, mic) = inner.report.as_ref().map_or((&[][..], None), |r| (&r.results[..], r.mic.as_ref()));
    // The microphone in use: the one chosen in Settings, else what the setup would pick.
    let input =
        inner.settings.input.as_ref().and_then(|id| inputs.iter().find(|d| &d.id == id)).or(plan.input.as_ref());
    let tips = auto::tips(&auto::TipContext {
        hardware: hw,
        results,
        chosen: Some((inner.settings.variant, inner.settings.threads)),
        input,
        monitor: plan.monitor.as_ref(),
        virtual_cable: plan.virtual_cable.is_some(),
        mic,
    });
    SetupProbe {
        hardware: hw.clone(),
        devices: plan,
        models_ready: inner.models.is_some(),
        report: inner.report.clone(),
        tips,
    }
}

/// Looks at this PC: hardware, the devices the setup would pick, and the tips so far.
#[tauri::command]
async fn setup_probe(app: AppHandle) -> CmdResult<SetupProbe> {
    tauri::async_runtime::spawn_blocking(move || probe(&app.state::<AppState>())).await.map_err(err)
}

#[derive(Clone, Serialize)]
struct SetupProgress {
    label: String,
    fraction: f32,
}

#[derive(Serialize)]
struct BenchOutcome {
    results: Vec<BenchStat>,
    /// The best test of each mode.
    best: Vec<BenchStat>,
    realism: Option<BenchStat>,
    speed: Option<BenchStat>,
}

/// Times each mode on this CPU with the real models (a few seconds). Stops the engine first:
/// the test needs the cores to itself.
#[tauri::command]
async fn setup_benchmark(app: AppHandle) -> CmdResult<BenchOutcome> {
    let models = models_of(&app)?;
    let engine = app.state::<AppState>().lock().engine.take();
    drop(engine);
    tauri::async_runtime::spawn_blocking(move || {
        let results = auto::benchmark(&models, hardware(), 4.0, |label, fraction| {
            let _ = app.emit("setup-progress", SetupProgress { label: label.into(), fraction });
        })
        .map_err(|e| format!("{e:#}"))?;
        Ok(BenchOutcome {
            best: auto::best_per_mode(&results),
            realism: auto::recommend(&results, Priority::Realism),
            speed: auto::recommend(&results, Priority::Speed),
            results,
        })
    })
    .await
    .map_err(err)?
}

/// Listens to the microphone for `seconds` and reports its levels.
#[tauri::command]
async fn setup_measure_mic(input: Option<String>, seconds: f32) -> CmdResult<MicLevel> {
    tauri::async_runtime::spawn_blocking(move || {
        auto::measure_mic(input.as_deref(), seconds).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(err)?
}

#[tauri::command]
fn setup_calibrate(noise: MicLevel, speech: MicLevel) -> MicSuggestion {
    auto::calibrate(noise, speech)
}

/// Applies the settings the setup chose, keeps its findings and returns the tips for them.
#[tauri::command]
async fn setup_finish(app: AppHandle, settings: Settings, report: SetupReport) -> CmdResult<Vec<Tip>> {
    update_settings(app.clone(), settings).await?;
    save_report(&report);
    app.state::<AppState>().lock().report = Some(report);
    tauri::async_runtime::spawn_blocking(move || probe(&app.state::<AppState>()).tips).await.map_err(err)
}

#[derive(Serialize)]
struct HotkeyError {
    accel: String,
    error: String,
}

/// Registers every global shortcut: the built-in ones from the settings, then the mods'.
/// Returns the mod shortcuts that could not be taken (invalid, or already in use).
fn register_hotkeys(app: &AppHandle, settings: &Settings) -> Vec<HotkeyError> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let _ = gs.on_shortcut(settings.hotkey.as_str(), |app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let c = &app.state::<AppState>().controls;
            let enabled = !c.enabled.load(Ordering::Relaxed);
            c.enabled.store(enabled, Ordering::Relaxed);
            let _ = app.emit("enabled-changed", enabled);
        }
    });
    if !settings.hotkey_mute.is_empty() {
        let _ = gs.on_shortcut(settings.hotkey_mute.as_str(), |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let c = &app.state::<AppState>().controls;
                c.muted.store(!c.muted.load(Ordering::Relaxed), Ordering::Relaxed);
                let _ = app.emit("flags-changed", ());
            }
        });
    }
    if !settings.hotkey_monitor.is_empty() {
        let _ = gs.on_shortcut(settings.hotkey_monitor.as_str(), |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let state = app.state::<AppState>();
                let on = !state.controls.monitor.load(Ordering::Relaxed);
                state.controls.monitor.store(on, Ordering::Relaxed);
                let mut inner = state.lock();
                inner.settings.monitor_enabled = on;
                inner.settings.save();
                let _ = app.emit("flags-changed", ());
            }
        });
    }
    if settings.voice_hotkeys {
        for n in 1..=9usize {
            let _ = gs.on_shortcut(format!("CommandOrControl+Alt+{n}").as_str(), move |app, _shortcut, event| {
                if event.state() != ShortcutState::Pressed {
                    return;
                }
                if let Some(v) = slot_order().into_iter().nth(n - 1)
                    && switch_voice(&app.state::<AppState>(), v.id.clone()).is_ok()
                {
                    let _ = app.emit("voice-changed", v.id);
                }
            });
        }
    }
    let wanted = app.state::<AppState>().mod_hotkeys.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let mut errors = Vec::new();
    for accel in wanted {
        let name = accel.clone();
        let taken = gs.on_shortcut(accel.as_str(), move |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let _ = app.emit("mod-hotkey", name.clone());
            }
        });
        if let Err(e) = taken {
            errors.push(HotkeyError { accel, error: e.to_string() });
        }
    }
    errors
}

// ---- Mods and extra settings ----------------------------------------------------------------

#[tauri::command]
fn mods_list() -> Vec<mods::Entry> {
    mods::list(&mods::root())
}

#[tauri::command]
fn mod_read(id: String, file: String) -> CmdResult<String> {
    mods::read_file(&mods::root(), &id, &file)
}

/// Installs a `.vlmod` document (the editor, the gallery and pasted code all come through here).
#[tauri::command]
fn mod_install(bundle: String) -> CmdResult<mods::Entry> {
    let bundle = mods::parse_bundle(&bundle)?;
    mods::install(&mods::root(), &bundle)?;
    Ok(mods::Entry { id: bundle.manifest.id.clone(), manifest: Some(bundle.manifest), error: None })
}

/// A mod as one document with all its files (what the editor opens).
#[tauri::command]
fn mod_bundle(id: String) -> CmdResult<mods::Bundle> {
    mods::export(&mods::root(), &id)
}

#[tauri::command]
fn mod_import_file(path: PathBuf) -> CmdResult<mods::Entry> {
    let mut text = String::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(2 << 20).read_to_string(&mut text))
        .map_err(|e| format!("no se pudo leer el archivo: {e}"))?;
    mod_install(text)
}

#[tauri::command]
fn mod_export_file(id: String, path: PathBuf) -> CmdResult<()> {
    let bundle = mods::export(&mods::root(), &id)?;
    let text = serde_json::to_string_pretty(&bundle).map_err(err)?;
    std::fs::write(path, text).map_err(|e| format!("no se pudo guardar el archivo: {e}"))
}

#[tauri::command]
fn mod_delete(id: String) -> CmdResult<()> {
    mods::delete(&mods::root(), &id)
}

#[tauri::command]
fn mod_storage_load(id: String) -> CmdResult<String> {
    mods::storage_load(&mods::storage_dir(), &id)
}

#[tauri::command]
fn mod_storage_save(id: String, json: String) -> CmdResult<()> {
    mods::storage_save(&mods::storage_dir(), &id, &json)
}

/// The global shortcuts mods want, all of them: replaces the previous set. Returns the ones
/// that could not be registered.
#[tauri::command]
fn mod_set_hotkeys(app: AppHandle, state: State<'_, AppState>, shortcuts: Vec<String>) -> Vec<HotkeyError> {
    let mut wanted: Vec<String> = Vec::new();
    let mut errors = Vec::new();
    for accel in shortcuts {
        if !mods::valid_hotkey(&accel) {
            errors.push(HotkeyError { accel, error: "no es un atajo válido".into() });
        } else if !wanted.contains(&accel) {
            wanted.push(accel);
        }
    }
    *state.mod_hotkeys.lock().unwrap_or_else(|p| p.into_inner()) = wanted;
    let settings = state.lock().settings.clone();
    errors.extend(register_hotkeys(&app, &settings));
    errors
}

/// Opens one of VoiceLab's folders in the file explorer.
#[tauri::command]
fn open_folder(app: AppHandle, kind: String) -> CmdResult<()> {
    let dir = match kind.as_str() {
        "data" => paths::data_dir(),
        "voices" => paths::user_voices_dir(),
        "mods" => mods::root(),
        "models" => paths::models_dir(),
        _ => return Err("carpeta desconocida".into()),
    };
    std::fs::create_dir_all(&dir).map_err(err)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(err)
}

/// Saves the settings to a file to carry them to another PC or keep a copy. Mods are left out.
#[tauri::command]
fn settings_export(state: State<'_, AppState>, path: PathBuf) -> CmdResult<()> {
    let mut settings = state.lock().settings.clone();
    settings.mods_enabled.clear();
    let text = serde_json::to_string_pretty(&settings).map_err(err)?;
    std::fs::write(path, text).map_err(|e| format!("no se pudo guardar el archivo: {e}"))
}

/// Loads settings saved by `settings_export`. Devices are PC-specific and the setup flag and the
/// mods stay as they are here.
#[tauri::command]
async fn settings_import(app: AppHandle, path: PathBuf) -> CmdResult<Settings> {
    let mut text = String::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(1 << 20).read_to_string(&mut text))
        .map_err(|e| format!("no se pudo leer el archivo: {e}"))?;
    let mut settings: Settings =
        serde_json::from_str(&text).map_err(|e| format!("no es un archivo de ajustes de VoiceLab: {e}"))?;
    let current = app.state::<AppState>().lock().settings.clone();
    settings.input = None;
    settings.output = None;
    settings.monitor = None;
    settings.setup_done = true;
    settings.mods_enabled = current.mods_enabled;
    if settings.voice.as_deref().is_some_and(|v| find_voice(v).is_err()) {
        settings.voice = current.voice;
    }
    settings.sanitize();
    update_settings(app, settings.clone()).await?;
    Ok(settings)
}

/// Puts every option back to its default; the chosen voice, the mods and the fact that the setup
/// already ran stay.
#[tauri::command]
async fn settings_reset(app: AppHandle) -> CmdResult<Settings> {
    let current = app.state::<AppState>().lock().settings.clone();
    let settings =
        Settings { voice: current.voice, setup_done: true, mods_enabled: current.mods_enabled, ..Settings::default() };
    update_settings(app, settings.clone()).await?;
    Ok(settings)
}

pub fn run() {
    let settings = Settings::load();
    let controls = Arc::new(Controls::default());
    apply_controls(&controls, &settings);
    let hotkey_settings = settings.clone();
    let state = AppState {
        inner: Mutex::new(Inner { settings, engine: None, models: open_models(), report: load_report() }),
        controls,
        mod_hotkeys: Mutex::new(Vec::new()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(state)
        .setup(move |app| {
            let _ = register_hotkeys(app.handle(), &hotkey_settings);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            overview,
            live_status,
            start_engine,
            stop_engine,
            set_voice,
            set_flags,
            update_settings,
            clone_voice_file,
            record_and_clone,
            delete_voice,
            set_voice_portrait,
            clear_voice_portrait,
            download_models,
            setup_probe,
            setup_benchmark,
            setup_measure_mic,
            setup_calibrate,
            setup_finish,
            check_update,
            install_update,
            mods_list,
            mod_read,
            mod_install,
            mod_bundle,
            mod_import_file,
            mod_export_file,
            mod_delete,
            mod_storage_load,
            mod_storage_save,
            mod_set_hotkeys,
            open_folder,
            settings_export,
            settings_import,
            settings_reset,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar VoiceLab");
}
