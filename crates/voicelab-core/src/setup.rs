//! Automatic setup: look at this PC, measure which mode it can run, pick the devices, calibrate
//! the microphone and turn all of it into settings and plain-language tips.
//!
//! The decisions are pure functions over measurements (`plan_benchmark`, `recommend`,
//! `plan_devices`, `calibrate`, `tips`) so they can be tested without models or hardware; the
//! thin wrappers that touch the machine are `Hardware::detect`, `benchmark` and `measure_mic`.

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::audio::devices::DeviceInfo;
use crate::audio::record;
use crate::dsp::gate::{peak, rms_db};
use crate::engine::bench::{self, BenchStat, Verdict};
use crate::engine::vc::SAMPLE_RATE;
use crate::engine::{ModelDir, Variant};

// ---------------------------------------------------------------------------------------------
// This PC

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hardware {
    pub cpu: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub ram_gb: f32,
}

impl Hardware {
    pub fn detect() -> Self {
        use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        )
        .ok();
        let logical = std::thread::available_parallelism().map_or(1, |n| n.get());
        let cpu = sys.as_ref().and_then(|s| s.cpus().first()).map(|c| c.brand().trim().to_string());
        Self {
            cpu: cpu.filter(|b| !b.is_empty()).unwrap_or_else(|| "Procesador desconocido".into()),
            physical_cores: System::physical_core_count().unwrap_or((logical / 2).max(1)),
            logical_cores: logical,
            ram_gb: sys.map_or(0.0, |s| s.total_memory() as f32 / (1u64 << 30) as f32),
        }
    }

    /// Automatic thread budget: leave one physical core free when possible.
    pub fn max_threads(&self) -> usize {
        self.physical_cores.min(self.logical_cores).saturating_sub(1).clamp(1, 4)
    }
}

// ---------------------------------------------------------------------------------------------
// Which mode fits

/// What the user cares about when several modes fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    /// The most natural voice: Ultra, then Calidad, then Rápido.
    Realism,
    /// The shortest delay: Rápido, then Calidad, then Ultra.
    Speed,
}

/// Cost of a mode relative to Calidad, used to skip tests that cannot pass.
fn cost_vs_quality(v: Variant) -> f32 {
    match v {
        Variant::Quality => 1.0,
        Variant::LowLatency => 1.5,
        Variant::Ultra => 2.0,
    }
}

/// Keep Ultra a manual choice when the automatic budget is only one thread.
fn thread_options(v: Variant, max_threads: usize) -> std::ops::RangeInclusive<usize> {
    match v {
        Variant::Ultra => 2..=max_threads,
        _ => 1..=max_threads,
    }
}

/// Measure every mode that could work, cheapest first, with as few runs as possible: per mode
/// the fewest threads that are comfortable, nothing heavier once the lighter mode is hopeless.
/// `measure` runs one test; `on_step(label, fraction)` reports progress.
pub fn plan_benchmark(
    max_threads: usize,
    supports: impl Fn(Variant) -> bool,
    mut measure: impl FnMut(Variant, usize) -> Result<BenchStat>,
    mut on_step: impl FnMut(&str, f32),
) -> Result<Vec<BenchStat>> {
    let order = [Variant::Quality, Variant::LowLatency, Variant::Ultra];
    let total: usize = order.iter().filter(|v| supports(**v)).map(|v| thread_options(*v, max_threads).count()).sum();
    let (mut done, mut results) = (0usize, Vec::<BenchStat>::new());
    let mut quality_load = None::<f32>;
    for variant in order {
        if !supports(variant) {
            continue;
        }
        let options = thread_options(variant, max_threads);
        let n = options.clone().count();
        if quality_load.is_some_and(|q| q * cost_vs_quality(variant) > 1.2) {
            done += n; // lighter modes already fall behind: this one cannot work
            continue;
        }
        let mut last: Option<BenchStat> = None;
        for threads in options {
            on_step(&step_label(variant, threads), done as f32 / total.max(1) as f32);
            let stat = measure(variant, threads)?;
            done += 1;
            let enough = stat.verdict == Verdict::Comfortable;
            // More threads that barely help are not worth a core.
            let stalled = last.as_ref().is_some_and(|p| stat.load > p.load * 0.9);
            last = Some(stat.clone());
            results.push(stat);
            if enough || stalled {
                break;
            }
        }
        if variant == Variant::Quality {
            quality_load = results.iter().filter(|r| r.variant == variant).map(|r| r.load).reduce(f32::min);
        }
    }
    on_step("Listo", 1.0);
    Ok(results)
}

fn step_label(v: Variant, threads: usize) -> String {
    let name = match v {
        Variant::Quality => "Calidad",
        Variant::LowLatency => "Rápido",
        Variant::Ultra => "Ultra",
    };
    format!("Probando {name} con {threads} {}", if threads == 1 { "hilo" } else { "hilos" })
}

/// Test this PC with the real models. A few seconds of audio per run.
pub fn benchmark(
    models: &ModelDir,
    hw: &Hardware,
    seconds: f32,
    on_step: impl FnMut(&str, f32),
) -> Result<Vec<BenchStat>> {
    let wav = bench::synthetic_speechlike((seconds * SAMPLE_RATE as f32) as usize);
    plan_benchmark(hw.max_threads(), |v| models.supports(v), |v, t| bench::bench_variant(models, v, t, &wav), on_step)
}

/// The best test of each mode: the first comfortable one (fewest threads), else the lightest load.
pub fn best_per_mode(results: &[BenchStat]) -> Vec<BenchStat> {
    [Variant::Quality, Variant::LowLatency, Variant::Ultra]
        .into_iter()
        .filter_map(|v| {
            let mine = || results.iter().filter(move |r| r.variant == v);
            mine()
                .find(|r| r.verdict == Verdict::Comfortable)
                .or_else(|| mine().min_by(|a, b| a.load.total_cmp(&b.load)))
        })
        .cloned()
        .collect()
}

/// The mode to use: the first in `priority` order that is comfortable, else one that is at least
/// tight, else the lightest of all (the tips then tell the user what to do).
pub fn recommend(results: &[BenchStat], priority: Priority) -> Option<BenchStat> {
    let best = best_per_mode(results);
    let order: [Variant; 3] = match priority {
        Priority::Realism => [Variant::Ultra, Variant::Quality, Variant::LowLatency],
        Priority::Speed => [Variant::LowLatency, Variant::Quality, Variant::Ultra],
    };
    let pick =
        |verdict: Verdict| order.iter().find_map(|v| best.iter().find(|b| b.variant == *v && b.verdict == verdict));
    pick(Verdict::Comfortable)
        .or_else(|| pick(Verdict::Tight))
        .or_else(|| best.iter().min_by(|a, b| a.load.total_cmp(&b.load)))
        .cloned()
}

// ---------------------------------------------------------------------------------------------
// Devices

#[derive(Debug, Clone, Serialize)]
pub struct DevicePlan {
    /// The microphone to listen to.
    pub input: Option<DeviceInfo>,
    /// The virtual microphone to send the converted voice to (VB-Cable), if installed.
    pub virtual_cable: Option<DeviceInfo>,
    /// Where you hear yourself: the system's real output, never the cable.
    pub monitor: Option<DeviceInfo>,
}

/// Inputs that are loopbacks of other audio, not a person's microphone.
pub fn is_loopback_input(name: &str) -> bool {
    let n = name.to_lowercase();
    ["cable output", "voicemeeter", "stereo mix", "mezcla est", "loopback", "voicelab"].iter().any(|h| n.contains(h))
}

/// Bluetooth headsets switch to the phone-call profile when their microphone is used: about
/// 150-300 ms more delay and 8-16 kHz audio.
pub fn is_bluetooth(name: &str) -> bool {
    let n = name.to_lowercase();
    ["bluetooth", "hands-free", "handsfree", "manos libres", "airpods", "buds"].iter().any(|h| n.contains(h))
}

pub fn plan_devices(inputs: &[DeviceInfo], outputs: &[DeviceInfo], cable: Option<DeviceInfo>) -> DevicePlan {
    let real: Vec<&DeviceInfo> = inputs.iter().filter(|d| !is_loopback_input(&d.name)).collect();
    let default = real.iter().find(|d| d.is_default).copied();
    // The system default, unless it is a Bluetooth headset and a wired microphone exists.
    let input = match default {
        Some(d) if !is_bluetooth(&d.name) => Some(d),
        other => real.iter().find(|d| !is_bluetooth(&d.name)).copied().or(other).or(real.first().copied()),
    };
    let monitor = outputs
        .iter()
        .find(|d| d.is_default && !d.is_virtual_cable)
        .or_else(|| outputs.iter().find(|d| !d.is_virtual_cable));
    DevicePlan { input: input.cloned(), virtual_cable: cable, monitor: monitor.cloned() }
}

// ---------------------------------------------------------------------------------------------
// Microphone

/// What the microphone delivered over a few seconds, in dBFS.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MicLevel {
    /// Quietest 10 % of the 20 ms frames.
    pub floor_db: f32,
    /// Loud end (90th percentile) of the frames: the level of speech, or of the room's noise
    /// when nobody speaks.
    pub level_db: f32,
    pub peak_db: f32,
}

const FRAME_MS: usize = 20;
const SETTLE_MS: usize = 200;

pub fn mic_level(samples: &[f32], rate: u32) -> MicLevel {
    let skip = (rate as usize * SETTLE_MS / 1000).min(samples.len() / 2); // device start-up pops
    let samples = &samples[skip..];
    let frame = (rate as usize * FRAME_MS / 1000).max(1);
    let mut levels: Vec<f32> = samples.chunks_exact(frame).map(rms_db).collect();
    levels.sort_by(f32::total_cmp);
    let at = |p: f32| levels.get(((levels.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(-120.0);
    MicLevel { floor_db: at(0.1), level_db: at(0.9), peak_db: 20.0 * peak(samples).max(1e-6).log10() }
}

pub fn measure_mic(input: Option<&str>, seconds: f32) -> Result<MicLevel> {
    let (samples, rate) = record::record(input, seconds.clamp(1.0, 10.0))?;
    Ok(mic_level(&samples, rate))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicState {
    /// Exact or near silence: wrong microphone, muted, or blocked by Windows privacy settings.
    Silent,
    /// Speech barely above the room noise.
    TooQuiet,
    Good,
    /// Clipping.
    TooLoud,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MicSuggestion {
    pub state: MicState,
    pub noise_db: f32,
    pub speech_db: f32,
    pub peak_db: f32,
    /// Input gain in dB (0 when no change is needed).
    pub input_gain_db: f32,
    pub gate_db: f32,
    pub denoise: bool,
}

/// The level speech should have at the model's input.
const TARGET_SPEECH_DB: f32 = -20.0;
const DEFAULT_GATE_DB: f32 = -50.0;

/// From a recording of silence and one of speech to input gain, gate threshold and noise
/// suppression. The gate sees the signal after the gain, so both noise and speech move with it.
pub fn calibrate(noise: MicLevel, speech: MicLevel) -> MicSuggestion {
    let base = MicSuggestion {
        state: MicState::Good,
        noise_db: noise.level_db,
        speech_db: speech.level_db,
        peak_db: speech.peak_db,
        input_gain_db: 0.0,
        gate_db: DEFAULT_GATE_DB,
        denoise: false,
    };
    if speech.peak_db < -75.0 {
        return MicSuggestion { state: MicState::Silent, ..base };
    }
    let snr = speech.level_db - noise.level_db;
    let state = if speech.peak_db > -1.0 {
        MicState::TooLoud
    } else if speech.level_db < -42.0 || snr < 10.0 {
        MicState::TooQuiet
    } else {
        MicState::Good
    };
    let gain = (TARGET_SPEECH_DB - speech.level_db).clamp(-12.0, 12.0).round();
    let gain = if gain.abs() < 2.0 { 0.0 } else { gain };
    let (noise_after, speech_after) = (noise.level_db + gain, speech.level_db + gain);
    let gate = (noise_after + 8.0).min(speech_after - 12.0).clamp(-70.0, -30.0).round();
    MicSuggestion { state, input_gain_db: gain, gate_db: gate, denoise: noise.level_db > -55.0 || snr < 25.0, ..base }
}

// ---------------------------------------------------------------------------------------------
// What the setup found, kept for the tips

/// The mode the setup settled on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub variant: Variant,
    pub threads: usize,
}

/// Results of the last automatic setup, saved next to the settings so the tips stay available.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupReport {
    pub hardware: Hardware,
    pub results: Vec<BenchStat>,
    pub chosen: Option<Choice>,
    pub mic: Option<MicSuggestion>,
}

// ---------------------------------------------------------------------------------------------
// Tips

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipLevel {
    /// Something to fix.
    Warn,
    Info,
    /// Already as it should be.
    Ok,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tip {
    pub level: TipLevel,
    pub title: String,
    pub body: String,
}

fn tip(level: TipLevel, title: &str, body: &str) -> Tip {
    Tip { level, title: title.into(), body: body.into() }
}

/// Everything the tips depend on. Anything unknown (no test run yet, no calibration) is `None`.
pub struct TipContext<'a> {
    pub hardware: &'a Hardware,
    pub results: &'a [BenchStat],
    /// The mode and threads in use.
    pub chosen: Option<(Variant, usize)>,
    pub input: Option<&'a DeviceInfo>,
    pub monitor: Option<&'a DeviceInfo>,
    pub virtual_cable: bool,
    pub mic: Option<&'a MicSuggestion>,
}

pub fn tips(ctx: &TipContext) -> Vec<Tip> {
    use TipLevel::{Info, Ok, Warn};
    let mut out = Vec::new();
    let hw = ctx.hardware;

    if !ctx.virtual_cable {
        out.push(tip(
            Warn,
            "Falta el micrófono virtual",
            "Instala VB-Cable (gratis) y reinicia el PC. Después elige «CABLE Output» como micrófono en Discord, OBS o tu juego.",
        ));
    } else {
        out.push(tip(
            Ok,
            "Micrófono virtual listo",
            "En Discord, OBS o tu juego elige «CABLE Output» como micrófono. En Discord apaga la supresión de ruido, la cancelación de eco y el control automático de ganancia: se sumarían a los de VoiceLab y estropean la voz.",
        ));
    }

    if let Some(i) = ctx.input.filter(|d| is_bluetooth(&d.name)) {
        out.push(tip(
            Warn,
            "Tu micrófono es Bluetooth",
            &format!("«{}» añade 150-300 ms de retraso y suena a llamada de teléfono. Con un micrófono de cable o USB la voz sale mucho mejor.", i.name),
        ));
    }
    if ctx.monitor.is_some_and(|d| is_bluetooth(&d.name)) {
        out.push(tip(
            Info,
            "Escucharte por Bluetooth",
            "Te oirás con retraso. Si quieres escucharte, usa auriculares con cable; para el resto no importa.",
        ));
    }

    if hw.ram_gb > 0.0 && hw.ram_gb < 6.5 {
        out.push(tip(
            Warn,
            "Poca memoria",
            &format!(
                "Tienes {:.0} GB de RAM: cierra el navegador y otras apps pesadas mientras usas VoiceLab.",
                hw.ram_gb
            ),
        ));
    }

    let best = best_per_mode(ctx.results);
    let in_use = ctx.chosen.and_then(|(v, _)| best.iter().find(|b| b.variant == v));
    if !best.is_empty() && best.iter().all(|b| b.verdict == Verdict::TooSlow) {
        out.push(tip(
            Warn,
            "Tu procesador va justo",
            "Ningún modo llega con holgura. Cierra navegador, launcher y juegos pesados, y en un portátil conecta el cargador. Si aun así se corta, baja el tamaño de la ventana del juego o usa el modo Calidad.",
        ));
    } else if let Some(b) = in_use {
        match b.verdict {
            Verdict::Tight => out.push(tip(
                Warn,
                "Va justo de CPU",
                "Funciona, pero sin margen: si abres otra app pesada la voz puede cortarse. Cierra lo que no uses o cambia a un modo más ligero en Ajustes.",
            )),
            Verdict::TooSlow => out.push(tip(
                Warn,
                "Este modo no llega a tiempo real",
                "Cambia a un modo más ligero en Ajustes (Calidad es el que menos CPU gasta).",
            )),
            Verdict::Comfortable => {}
        }
        if b.p99_ms > 2.2 * b.p50_ms.max(1.0) {
            out.push(tip(
                Info,
                "Tiempos irregulares",
                "Tu CPU a veces se frena. En portátiles elige el plan de energía «Alto rendimiento» (Configuración → Sistema → Energía) y conecta el cargador; revisa también que el antivirus no esté escaneando en ese momento.",
            ));
        }
    }
    if hw.logical_cores <= 2 {
        out.push(tip(
            Warn,
            "Pocos núcleos",
            "Con 2 núcleos o menos usa el modo Calidad: deja libre lo que el sistema y la llamada necesitan.",
        ));
    }

    match ctx.mic.map(|m| (m.state, m)) {
        Some((MicState::Silent, _)) => out.push(tip(
            Warn,
            "No llega sonido del micrófono",
            "Comprueba que no esté silenciado y que Windows lo permita: Configuración → Privacidad y seguridad → Micrófono → «Permitir que las aplicaciones de escritorio accedan al micrófono».",
        )),
        Some((MicState::TooQuiet, _)) => out.push(tip(
            Warn,
            "Tu micrófono se oye muy bajo",
            "Acércate (15-20 cm) o súbelo en Windows: Sonido → Grabación → tu micrófono → Propiedades → Niveles. La IA convierte mejor una voz clara.",
        )),
        Some((MicState::TooLoud, _)) => out.push(tip(
            Warn,
            "Tu micrófono satura",
            "Bájalo en Windows (Sonido → Grabación → tu micrófono → Propiedades → Niveles) o aléjate un poco: una voz recortada suena mal al convertirla.",
        )),
        Some((MicState::Good, m)) => {
            out.push(tip(
                Ok,
                "Micrófono calibrado",
                &format!(
                    "Puerta de ruido en {:.0} dB{}{}.",
                    m.gate_db,
                    if m.input_gain_db != 0.0 { format!(", ganancia {:+.0} dB", m.input_gain_db) } else { String::new() },
                    if m.denoise { " y reducción de ruido activada porque hay ruido de fondo" } else { "" },
                ),
            ));
        }
        None => {}
    }

    out.push(tip(
        Info,
        "Habla a 15-20 cm del micrófono",
        "La IA copia lo que oye: una habitación con eco, otras voces o música de fondo empeoran el resultado. Unos auriculares evitan además que el altavoz vuelva a entrar al micrófono.",
    ));
    out.push(tip(
        Info,
        "Atajos desde cualquier app",
        "Ctrl+Alt+1…9 cambian de voz y Ctrl+Alt+V alterna entre tu voz y la voz IA, también dentro de un juego.",
    ));

    out.sort_by_key(|t| match t.level {
        Warn => 0,
        Info => 1,
        Ok => 2,
    });
    out
}

// ---------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(variant: Variant, threads: usize, load: f32) -> BenchStat {
        let block_ms = 160.0;
        BenchStat {
            variant,
            threads,
            block_ms,
            p50_ms: load * block_ms * 0.7,
            p99_ms: load * block_ms,
            max_ms: load * block_ms,
            late_blocks: 0,
            rtf: load * 0.7,
            load,
            verdict: Verdict::of(load),
            latency_ms: 200.0,
        }
    }

    fn dev(name: &str, is_default: bool) -> DeviceInfo {
        DeviceInfo {
            id: name.into(),
            name: name.into(),
            is_default,
            is_virtual_cable: name.to_lowercase().contains("cable input"),
        }
    }

    /// A fake machine: load of each (mode, threads) from a table.
    fn run_plan(max_threads: usize, loads: &[(Variant, usize, f32)]) -> (Vec<BenchStat>, Vec<(Variant, usize)>) {
        let mut ran = Vec::new();
        let results = plan_benchmark(
            max_threads,
            |_| true,
            |v, t| {
                ran.push((v, t));
                let load = loads.iter().find(|(lv, lt, _)| *lv == v && *lt == t).map_or(9.0, |l| l.2);
                Ok(stat(v, t, load))
            },
            |_, _| {},
        )
        .unwrap();
        (results, ran)
    }

    #[test]
    fn dual_core_leaves_room_for_the_call() {
        let (_, ran) = run_plan(1, &[(Variant::Quality, 1, 0.3), (Variant::LowLatency, 1, 0.45)]);
        assert_eq!(ran, [(Variant::Quality, 1), (Variant::LowLatency, 1)]);
    }

    #[test]
    fn fast_machine_tests_each_mode_once() {
        let (results, ran) =
            run_plan(3, &[(Variant::Quality, 1, 0.2), (Variant::LowLatency, 1, 0.3), (Variant::Ultra, 2, 0.5)]);
        assert_eq!(ran, [(Variant::Quality, 1), (Variant::LowLatency, 1), (Variant::Ultra, 2)]);
        assert_eq!(recommend(&results, Priority::Realism).unwrap().variant, Variant::Ultra);
        assert_eq!(recommend(&results, Priority::Speed).unwrap().variant, Variant::LowLatency);
    }

    #[test]
    fn slower_machine_adds_threads_until_comfortable() {
        let (results, ran) = run_plan(
            3,
            &[
                (Variant::Quality, 1, 0.5),
                (Variant::LowLatency, 1, 0.9),
                (Variant::LowLatency, 2, 0.5),
                (Variant::Ultra, 2, 0.8),
                (Variant::Ultra, 3, 0.55),
            ],
        );
        assert_eq!(
            ran,
            [
                (Variant::Quality, 1),
                (Variant::LowLatency, 1),
                (Variant::LowLatency, 2),
                (Variant::Ultra, 2),
                (Variant::Ultra, 3)
            ]
        );
        let ultra = recommend(&results, Priority::Realism).unwrap();
        assert_eq!((ultra.variant, ultra.threads), (Variant::Ultra, 3));
    }

    #[test]
    fn hopeless_modes_are_skipped_and_the_lightest_is_recommended() {
        // Calidad already needs 85-90 % of a block: Rápido and Ultra cannot fit, so they are not run.
        let (results, ran) = run_plan(2, &[(Variant::Quality, 1, 0.9), (Variant::Quality, 2, 0.85)]);
        assert_eq!(ran, [(Variant::Quality, 1), (Variant::Quality, 2)]);
        let rec = recommend(&results, Priority::Realism).unwrap();
        assert_eq!((rec.variant, rec.threads, rec.verdict), (Variant::Quality, 2, Verdict::Tight));
    }

    #[test]
    fn threads_that_do_not_help_stop_the_search() {
        let (_, ran) =
            run_plan(4, &[(Variant::Quality, 1, 0.9), (Variant::Quality, 2, 0.88), (Variant::Quality, 3, 0.4)]);
        assert_eq!(ran, [(Variant::Quality, 1), (Variant::Quality, 2)]);
    }

    #[test]
    fn unsupported_modes_are_not_run() {
        let mut ran = Vec::new();
        plan_benchmark(
            2,
            |v| v != Variant::Ultra,
            |v, t| {
                ran.push((v, t));
                Ok(stat(v, t, 0.1))
            },
            |_, _| {},
        )
        .unwrap();
        assert!(ran.iter().all(|(v, _)| *v != Variant::Ultra));
    }

    #[test]
    fn progress_reaches_one() {
        let mut last = 0.0;
        plan_benchmark(2, |_| true, |v, t| Ok(stat(v, t, 0.1)), |_, f| last = f).unwrap();
        assert_eq!(last, 1.0);
    }

    #[test]
    fn nothing_comfortable_still_recommends_the_lightest() {
        let results =
            [stat(Variant::Quality, 1, 1.4), stat(Variant::Quality, 2, 1.1), stat(Variant::LowLatency, 1, 2.0)];
        let rec = recommend(&results, Priority::Speed).unwrap();
        assert_eq!((rec.variant, rec.threads), (Variant::Quality, 2));
        assert!(recommend(&[], Priority::Realism).is_none());
    }

    #[test]
    fn max_threads_leaves_a_core_free() {
        let hw = |physical| Hardware {
            cpu: String::new(),
            physical_cores: physical,
            logical_cores: physical * 2,
            ram_gb: 16.0,
        };
        assert_eq!(hw(1).max_threads(), 1);
        assert_eq!(hw(2).max_threads(), 1);
        assert_eq!(hw(4).max_threads(), 3);
        assert_eq!(hw(16).max_threads(), 4);
    }

    #[test]
    fn devices_skip_loopbacks_and_bluetooth() {
        let inputs = [
            dev("CABLE Output (VB-Audio Virtual Cable)", true),
            dev("Headset (AirPods Hands-Free)", false),
            dev("Micrófono USB", false),
        ];
        let outputs = [dev("CABLE Input (VB-Audio Virtual Cable)", false), dev("Altavoces", true)];
        let cable = outputs[0].clone();
        let plan = plan_devices(&inputs, &outputs, Some(cable));
        assert_eq!(plan.input.unwrap().name, "Micrófono USB");
        assert_eq!(plan.monitor.unwrap().name, "Altavoces");
        assert!(plan.virtual_cable.is_some());
    }

    #[test]
    fn default_microphone_is_kept_when_it_is_fine() {
        let inputs = [dev("Micrófono USB", false), dev("Realtek Array", true)];
        let plan = plan_devices(&inputs, &[], None);
        assert_eq!(plan.input.unwrap().name, "Realtek Array");
        assert!(plan.monitor.is_none());
    }

    #[test]
    fn only_a_bluetooth_microphone_is_still_used() {
        let inputs = [dev("Headset (AirPods Hands-Free)", true)];
        assert_eq!(plan_devices(&inputs, &[], None).input.unwrap().name, "Headset (AirPods Hands-Free)");
    }

    fn tone(rate: u32, secs: f32, amp: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize).map(|i| amp * (i as f32 * 0.3).sin()).collect()
    }

    #[test]
    fn mic_level_ignores_the_start_up_pop() {
        let mut x = vec![0.9; 1600]; // 100 ms click
        x.extend(tone(16000, 1.5, 0.1));
        let level = mic_level(&x, 16000);
        // A 0.1 sine is -23 dBFS RMS; the click is inside the skipped 200 ms.
        assert!((level.level_db - -23.0).abs() < 1.0, "{level:?}");
        assert!(level.peak_db < -15.0, "{level:?}");
    }

    #[test]
    fn digital_silence_is_reported_as_silent() {
        let level = mic_level(&vec![0.0; 32000], 16000);
        let s = calibrate(level, level);
        assert_eq!(s.state, MicState::Silent);
        assert_eq!((s.input_gain_db, s.gate_db, s.denoise), (0.0, DEFAULT_GATE_DB, false));
    }

    fn level(floor: f32, level: f32, peak: f32) -> MicLevel {
        MicLevel { floor_db: floor, level_db: level, peak_db: peak }
    }

    #[test]
    fn good_microphone_needs_little() {
        let s = calibrate(level(-80.0, -72.0, -60.0), level(-45.0, -21.0, -6.0));
        assert_eq!(s.state, MicState::Good);
        assert_eq!(s.input_gain_db, 0.0); // within 2 dB of the target
        assert!(!s.denoise);
        // Gate: 8 dB over the room noise (-72), well under the speech.
        assert_eq!(s.gate_db, -64.0);
    }

    #[test]
    fn quiet_microphone_gets_gain_and_a_gate_that_follows_it() {
        let s = calibrate(level(-75.0, -62.0, -50.0), level(-50.0, -34.0, -18.0));
        assert_eq!(s.input_gain_db, 12.0); // asked for +14, capped
        assert_eq!(s.gate_db, -42.0); // noise -62 + 12 dB gain + 8 dB; speech after the gain is -22, so -34 would be the limit
        assert_eq!(s.state, MicState::Good);
    }

    #[test]
    fn too_quiet_when_speech_barely_beats_the_noise() {
        let s = calibrate(level(-60.0, -50.0, -40.0), level(-58.0, -46.0, -35.0));
        assert_eq!(s.state, MicState::TooQuiet);
        assert!(s.denoise);
    }

    #[test]
    fn loud_microphone_is_lowered_and_clipping_is_flagged() {
        let s = calibrate(level(-70.0, -60.0, -50.0), level(-20.0, -8.0, 0.0));
        assert_eq!(s.state, MicState::TooLoud);
        assert_eq!(s.input_gain_db, -12.0);
    }

    #[test]
    fn noisy_room_turns_noise_suppression_on() {
        let s = calibrate(level(-55.0, -45.0, -35.0), level(-40.0, -20.0, -5.0));
        assert!(s.denoise);
        assert!(s.gate_db <= -20.0 - 12.0 && s.gate_db >= -70.0);
    }

    fn ctx<'a>(hw: &'a Hardware, results: &'a [BenchStat]) -> TipContext<'a> {
        TipContext { hardware: hw, results, chosen: None, input: None, monitor: None, virtual_cable: true, mic: None }
    }

    fn hw(ram_gb: f32, logical: usize) -> Hardware {
        Hardware { cpu: "Test CPU".into(), physical_cores: logical / 2, logical_cores: logical, ram_gb }
    }

    fn titles(tips: &[Tip]) -> Vec<&str> {
        tips.iter().map(|t| t.title.as_str()).collect()
    }

    #[test]
    fn missing_cable_is_the_first_tip() {
        let hw = hw(16.0, 8);
        let mut c = ctx(&hw, &[]);
        c.virtual_cable = false;
        let t = tips(&c);
        assert_eq!(t[0].title, "Falta el micrófono virtual");
        assert_eq!(t[0].level, TipLevel::Warn);
    }

    #[test]
    fn bluetooth_low_ram_and_tight_cpu_are_flagged() {
        let hw = hw(4.0, 8);
        let results = [stat(Variant::Quality, 1, 0.7)];
        let bt = dev("Headset (AirPods Hands-Free)", true);
        let mut c = ctx(&hw, &results);
        c.chosen = Some((Variant::Quality, 1));
        c.input = Some(&bt);
        let t = titles(&tips(&c)).join("|");
        assert!(t.contains("Bluetooth") && t.contains("Poca memoria") && t.contains("justo de CPU"), "{t}");
    }

    #[test]
    fn healthy_setup_has_no_warnings() {
        let hw = hw(16.0, 8);
        let results = [stat(Variant::Quality, 1, 0.2)];
        let mic = calibrate(level(-80.0, -72.0, -60.0), level(-45.0, -21.0, -6.0));
        let mut c = ctx(&hw, &results);
        c.chosen = Some((Variant::Quality, 1));
        c.mic = Some(&mic);
        let t = tips(&c);
        assert!(t.iter().all(|t| t.level != TipLevel::Warn), "{:?}", titles(&t));
        assert!(titles(&t).contains(&"Micrófono calibrado"));
    }

    #[test]
    fn warnings_come_before_infos_before_oks() {
        let hw = hw(4.0, 8);
        let t = tips(&ctx(&hw, &[]));
        let levels: Vec<u8> = t.iter().map(|t| t.level as u8).collect();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]), "{levels:?}");
        assert_eq!(t[0].level, TipLevel::Warn);
        assert_eq!(t.last().unwrap().level, TipLevel::Ok);
    }

    #[test]
    fn uneven_timing_suggests_the_power_plan() {
        let hw = hw(16.0, 8);
        let mut s = stat(Variant::Quality, 1, 0.4);
        s.p50_ms = 20.0;
        s.p99_ms = 64.0;
        let results = [s];
        let mut c = ctx(&hw, &results);
        c.chosen = Some((Variant::Quality, 1));
        assert!(titles(&tips(&c)).contains(&"Tiempos irregulares"));
    }

    #[test]
    fn silent_microphone_points_at_windows_privacy() {
        let hw = hw(16.0, 8);
        let silent = mic_level(&vec![0.0; 32000], 16000);
        let mic = calibrate(silent, silent);
        let mut c = ctx(&hw, &[]);
        c.mic = Some(&mic);
        let t = tips(&c);
        assert!(t.iter().any(|t| t.title == "No llega sonido del micrófono" && t.body.contains("Privacidad")));
    }
}
