//! Device-independent real-time processing: device-rate mono in -> device-rate mono out for
//! each sink (virtual cable, optional monitor). Owns the model; runs on the worker thread.
//!
//! Chain: [noise suppression at the input rate] -> 16 kHz -> voice conversion (or your own
//! voice) -> gate -> [Ultra: 48 kHz bandwidth extension] -> pitch / effects -> gain -> sinks.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use anyhow::Result;

use crate::dsp::fx::{Denoiser, Effect, FxChain, FxParams};
use crate::dsp::gate::{Gate, peak, rms_db};
use crate::dsp::stream_resample::StreamResampler;
use crate::engine::bwe::{self, Bwe};
use crate::engine::vc::{SAMPLE_RATE, StreamingVc};

/// f32 stored in an `AtomicU32` (lock-free sharing with audio callbacks and the UI).
#[derive(Debug, Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
    /// Keep the maximum (for peak meters); returns nothing, readers `take` it.
    pub fn fetch_max(&self, v: f32) {
        let mut cur = self.0.load(Ordering::Relaxed);
        while v > f32::from_bits(cur) {
            match self.0.compare_exchange_weak(cur, v.to_bits(), Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(actual) => cur = actual,
            }
        }
    }
    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Ordering::Relaxed))
    }
}

/// Live-tunable settings, written by the UI and read by the audio threads.
#[derive(Debug)]
pub struct Controls {
    /// Voice conversion on; off = your own voice passes through.
    pub enabled: AtomicBool,
    pub muted: AtomicBool,
    /// Also play the result on the monitor device (your headphones).
    pub monitor: AtomicBool,
    pub input_gain: AtomicF32,
    pub output_gain: AtomicF32,
    /// Gate threshold in dBFS; <= -100 disables the gate.
    pub gate_db: AtomicF32,
    /// RNNoise on the microphone before anything else.
    pub denoise: AtomicBool,
    /// Index into `Effect::ALL`.
    pub effect: AtomicU32,
    /// Pitch shift in semitones ("tono"), on top of the effect's own.
    pub pitch: AtomicF32,
}

impl Controls {
    pub fn set_effect(&self, effect: Effect) {
        let i = Effect::ALL.iter().position(|e| *e == effect).unwrap_or(0);
        self.effect.store(i as u32, Ordering::Relaxed);
    }

    pub fn fx_params(&self) -> FxParams {
        let effect = Effect::ALL.get(self.effect.load(Ordering::Relaxed) as usize).copied().unwrap_or_default();
        FxParams { effect, pitch_semitones: self.pitch.load(), mix: 1.0 }
    }
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            monitor: AtomicBool::new(false),
            input_gain: AtomicF32::new(1.0),
            output_gain: AtomicF32::new(1.0),
            gate_db: AtomicF32::new(-50.0),
            denoise: AtomicBool::new(false),
            effect: AtomicU32::new(0),
            pitch: AtomicF32::new(0.0),
        }
    }
}

/// Counters for the UI. Peaks are reset when read.
#[derive(Debug, Default)]
pub struct Stats {
    pub input_peak: AtomicF32,
    pub output_peak: AtomicF32,
    pub process_ms: AtomicF32,
    pub process_ms_peak: AtomicF32,
    pub block_ms: AtomicF32,
    pub output_buffer_ms: AtomicF32,
    pub gate_open: AtomicBool,
    /// The input has been exact digital silence for a few seconds (wrong or muted device,
    /// or Windows microphone privacy blocking the app). A real microphone always has noise.
    pub input_silent: AtomicBool,
    pub blocks: AtomicU64,
    pub late_blocks: AtomicU64,
    pub sleeping: AtomicBool,
    pub extra_latency_ms: AtomicF32,
    pub overruns: AtomicU64,
    pub underruns: AtomicU64,
    /// Glitches reported by the OS audio stack (WASAPI xruns); not fatal.
    pub xruns: AtomicU64,
    pub errors: AtomicU64,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct StatsSnapshot {
    pub input_peak: f32,
    pub output_peak: f32,
    pub process_ms: f32,
    pub process_ms_peak: f32,
    pub block_ms: f32,
    pub load: f32,
    pub output_buffer_ms: f32,
    pub gate_open: bool,
    pub input_silent: bool,
    pub blocks: u64,
    pub late_blocks: u64,
    pub sleeping: bool,
    pub extra_latency_ms: f32,
    pub overruns: u64,
    pub underruns: u64,
    pub xruns: u64,
    pub errors: u64,
}

impl Stats {
    pub fn snapshot(&self) -> StatsSnapshot {
        let block_ms = self.block_ms.load();
        // Peak over the last second of blocks, maintained by the processor (not reset on read,
        // so the UI can poll faster than blocks arrive).
        let process_ms_peak = self.process_ms_peak.load();
        StatsSnapshot {
            input_peak: self.input_peak.take(),
            output_peak: self.output_peak.take(),
            process_ms: self.process_ms.load(),
            process_ms_peak,
            block_ms,
            load: if block_ms > 0.0 { process_ms_peak / block_ms } else { 0.0 },
            output_buffer_ms: self.output_buffer_ms.load(),
            gate_open: self.gate_open.load(Ordering::Relaxed),
            input_silent: self.input_silent.load(Ordering::Relaxed),
            blocks: self.blocks.load(Ordering::Relaxed),
            late_blocks: self.late_blocks.load(Ordering::Relaxed),
            sleeping: self.sleeping.load(Ordering::Relaxed),
            extra_latency_ms: self.extra_latency_ms.load(),
            overruns: self.overruns.load(Ordering::Relaxed),
            underruns: self.underruns.load(Ordering::Relaxed),
            xruns: self.xruns.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
        }
    }
}

/// Ultra mode's last stage: 16 kHz -> 48 kHz resampling, then the bandwidth extension.
struct Ultra {
    up: StreamResampler,
    bwe: Bwe,
    x48: Vec<f32>,
    quiet_context: bool,
}

pub struct Processor {
    vc: StreamingVc,
    block: usize,
    recent_ms: std::collections::VecDeque<f32>,
    silent_samples: usize,
    quiet_samples: usize,
    front_ms: f32,
    resample_ms: f32,
    denoiser: Denoiser,
    denoising: bool,
    denoised: Vec<f32>,
    input: StreamResampler,
    sinks: Vec<StreamResampler>,
    pending: Vec<f32>,
    out16: Vec<f32>,
    ultra: Option<Ultra>,
    /// Final signal at `out_rate` (16 kHz, or 48 kHz in Ultra mode).
    out: Vec<f32>,
    out_rate: u32,
    fx: FxChain,
    gate: Gate,
    was_enabled: bool,
    controls: Arc<Controls>,
    stats: Arc<Stats>,
}

/// Gate hold: longer than the model latency so word endings come through.
const GATE_HOLD_MS: f32 = 450.0;
const GATE_FADE_MS: f32 = 8.0;

impl Processor {
    /// `bwe` turns on Ultra mode's 48 kHz output.
    pub fn new(
        vc: StreamingVc,
        bwe: Option<Bwe>,
        input_rate: u32,
        sink_rates: &[u32],
        controls: Arc<Controls>,
        stats: Arc<Stats>,
    ) -> Result<Self> {
        let block = vc.block_samples();
        stats.block_ms.store(block as f32 * 1000.0 / SAMPLE_RATE as f32);
        let out_rate = if bwe.is_some() { bwe::OUTPUT_RATE } else { SAMPLE_RATE };
        let ultra = match bwe {
            Some(bwe) => Some(Ultra {
                up: StreamResampler::new(SAMPLE_RATE, out_rate)?,
                bwe,
                x48: Vec::new(),
                quiet_context: false,
            }),
            None => None,
        };
        let input = StreamResampler::new(input_rate, SAMPLE_RATE)?;
        let sinks = sink_rates.iter().map(|&r| StreamResampler::new(out_rate, r)).collect::<Result<Vec<_>>>()?;
        let resample_ms = input.delay() as f32 * 1000.0 / SAMPLE_RATE as f32
            + sinks.first().map_or(0.0, |r| r.delay() as f32 * 1000.0 / sink_rates[0] as f32);
        Ok(Self {
            block,
            recent_ms: std::collections::VecDeque::new(),
            silent_samples: 0,
            quiet_samples: 0,
            front_ms: 0.0,
            resample_ms,
            denoiser: Denoiser::new(input_rate),
            denoising: false,
            denoised: Vec::new(),
            input,
            sinks,
            pending: Vec::new(),
            out16: Vec::new(),
            ultra,
            out: Vec::new(),
            out_rate,
            fx: FxChain::new(out_rate),
            gate: Gate::new(SAMPLE_RATE, GATE_HOLD_MS, GATE_FADE_MS),
            was_enabled: true,
            vc,
            controls,
            stats,
        })
    }

    pub fn vc_mut(&mut self) -> &mut StreamingVc {
        &mut self.vc
    }

    /// Input block size in samples at 16 kHz.
    pub fn block(&self) -> usize {
        self.block
    }

    /// Rate of the processed signal before the per-sink resamplers.
    pub fn out_rate(&self) -> u32 {
        self.out_rate
    }

    /// Delay added after the model: resampling to 48 kHz and the bandwidth extension (Ultra).
    pub fn post_latency_ms(&self) -> f32 {
        self.ultra
            .as_ref()
            .map_or(0.0, |u| (u.up.delay() + u.bwe.latency_samples()) as f32 * 1000.0 / bwe::OUTPUT_RATE as f32)
    }

    /// Delay of the noise suppressor, when on.
    pub fn denoise_latency_ms(&self) -> f32 {
        self.denoiser.latency_samples() as f32 * 1000.0 / self.denoiser.sample_rate() as f32
    }

    /// Feed device-rate input; appends device-rate output to `outs[i]` for each sink.
    pub fn push(&mut self, input: &[f32], outs: &mut [Vec<f32>]) -> Result<()> {
        let started = Instant::now();
        let denoise = self.controls.denoise.load(Ordering::Relaxed);
        if denoise && !self.denoising {
            self.denoiser.reset();
        }
        self.denoising = denoise;
        if denoise {
            self.denoised.clear();
            self.denoiser.process(input, &mut self.denoised);
            self.input.push(&self.denoised, &mut self.pending);
        } else {
            self.input.push(input, &mut self.pending);
        }
        // Charge the microphone processing from all callbacks, including those that
        // didn't yet complete a block. A backlog can deliver several blocks in one push.
        self.front_ms += started.elapsed().as_secs_f32() * 1000.0;
        let count = self.pending.len() / self.block;
        if count == 0 {
            return Ok(());
        }
        let front_ms = std::mem::take(&mut self.front_ms) / count as f32;
        let mut pending = std::mem::take(&mut self.pending);
        let mut used = 0;
        let result = pending.chunks_exact(self.block).try_for_each(|block| {
            used += block.len();
            let t0 = Instant::now();
            self.process_block(block, outs)?;
            self.record_time(front_ms + t0.elapsed().as_secs_f32() * 1000.0);
            Ok(())
        });
        pending.drain(..used);
        self.pending = pending;
        result
    }

    fn record_time(&mut self, ms: f32) {
        self.stats.process_ms.store(ms);
        let window = (SAMPLE_RATE as usize).div_ceil(self.block);
        self.recent_ms.push_back(ms);
        if self.recent_ms.len() > window {
            self.recent_ms.pop_front();
        }
        self.stats.process_ms_peak.store(self.recent_ms.iter().copied().fold(0.0, f32::max));
        self.stats.blocks.fetch_add(1, Ordering::Relaxed);
        if ms > self.stats.block_ms.load() {
            self.stats.late_blocks.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn process_block(&mut self, block: &[f32], outs: &mut [Vec<f32>]) -> Result<()> {
        let c = &self.controls;
        let enabled = c.enabled.load(Ordering::Relaxed);
        let threshold = c.gate_db.load();
        let level = rms_db(block);
        // A peak (e.g. a consonant) wakes the model even before RMS opens the gate.
        // Keep the quiet context and the exact streaming phase: resetting here would
        // lose a block to lookahead on every wake-up. Never suspend an open gate.
        let quiet = enabled && threshold > -100.0 && level < threshold && peak(block) < 10.0_f32.powf(threshold / 20.0);
        self.quiet_samples = if quiet { self.quiet_samples.saturating_add(block.len()) } else { 0 };
        let sleeping = self.quiet_samples >= SAMPLE_RATE as usize && !self.gate.is_open();
        self.stats.sleeping.store(sleeping, Ordering::Relaxed);
        self.out16.clear();
        if !enabled {
            self.out16.extend_from_slice(block);
        } else if sleeping {
            self.out16.resize(block.len(), 0.0);
        } else {
            if !self.was_enabled {
                self.vc.reset();
            }
            self.vc.process_into(block, &mut self.out16)?;
        }
        self.was_enabled = enabled;
        self.silent_samples = if block.iter().all(|&s| s == 0.0) { self.silent_samples + block.len() } else { 0 };
        self.stats.input_silent.store(self.silent_samples >= 3 * SAMPLE_RATE as usize, Ordering::Relaxed);

        let gain = if c.muted.load(Ordering::Relaxed) { 0.0 } else { c.output_gain.load() };
        self.gate.process(level, threshold, &mut self.out16);
        self.out.clear();
        match &mut self.ultra {
            Some(u) => {
                u.x48.clear();
                u.up.push(&self.out16, &mut u.x48);
                // The bandwidth model can synthesize a faint signal even from
                // digital silence. Drain its tail once, then keep a silent context
                // and feed exact zeros to both sinks until the gate opens again.
                let silent = !self.gate.is_open() && u.x48.iter().all(|&s| s == 0.0);
                if silent && u.quiet_context {
                    self.out.resize(u.x48.len(), 0.0);
                } else {
                    u.bwe.process(&u.x48, &mut self.out)?;
                    u.quiet_context = silent && u.x48.len() >= 2 * u.bwe.latency_samples();
                }
            }
            None => std::mem::swap(&mut self.out, &mut self.out16),
        }
        self.fx.set_params(c.fx_params());
        self.fx.process(&mut self.out);
        let extra = self.resample_ms
            + self.fx.latency_samples() as f32 * 1000.0 / self.out_rate as f32
            + if self.denoising { self.denoise_latency_ms() } else { 0.0 };
        self.stats.extra_latency_ms.store(extra);
        for s in &mut self.out {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
        self.stats.gate_open.store(self.gate.is_open(), Ordering::Relaxed);
        self.stats.output_peak.fetch_max(peak(&self.out));
        for (sink, out) in self.sinks.iter_mut().zip(outs.iter_mut()) {
            sink.push(&self.out, out);
        }
        Ok(())
    }
}
