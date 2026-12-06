//! Speed test: feed a clip through a variant block by block, as the live engine does, and
//! measure how long each block takes against the time it covers.

use std::time::Instant;

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

use super::models::{ModelDir, Variant};
use super::vc::{BLOCK, SAMPLE_RATE, SPK_DIM, StreamingVc};
use super::{Bwe, bwe};
use crate::dsp::stream_resample::StreamResampler;

/// How the slowest blocks compare with the time each one has (`load` = p99 / block).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Leaves room for the rest of the PC (a game, a browser, the call itself).
    Comfortable,
    /// Keeps up, but any other load can cause cuts.
    Tight,
    /// Falls behind real time.
    TooSlow,
}

impl Verdict {
    pub fn of(load: f32) -> Self {
        if load <= 0.6 {
            Verdict::Comfortable
        } else if load <= 0.85 {
            Verdict::Tight
        } else {
            Verdict::TooSlow
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchStat {
    pub variant: Variant,
    pub threads: usize,
    /// Audio each processing step covers.
    pub block_ms: f32,
    pub p50_ms: f32,
    pub p99_ms: f32,
    /// Total processing time over total audio time (1.0 = exactly real time).
    pub rtf: f32,
    /// p99 over block: the share of each block's time the slowest steps take.
    pub load: f32,
    pub verdict: Verdict,
    /// Delay added by the model itself (no devices, no compute).
    pub latency_ms: f32,
}

/// Run `variant` over `wav` (16 kHz mono). Needs at least a few blocks of audio.
pub fn bench_variant(models: &ModelDir, variant: Variant, threads: usize, wav: &[f32]) -> Result<BenchStat> {
    if wav.len() < BLOCK * 4 {
        bail!("el audio de prueba es demasiado corto");
    }
    let ms = |samples: usize| samples as f32 * 1000.0 / SAMPLE_RATE as f32;
    let mut vc = StreamingVc::new(models, variant, threads)?;
    vc.set_speaker(&[0.05f32; SPK_DIM])?;
    // Ultra: the 16 kHz output goes on through the resampler and the bandwidth extension.
    let mut ultra = match variant.uses_bwe() {
        true => Some((StreamResampler::new(SAMPLE_RATE, bwe::OUTPUT_RATE)?, Bwe::new(models, threads)?)),
        false => None,
    };
    let block = vc.block_samples();
    let (mut x48, mut y48) = (Vec::new(), Vec::new());
    let mut step = |vc: &mut StreamingVc, chunk: &[f32]| -> Result<()> {
        let out = vc.process(chunk)?;
        if let Some((up, bwe)) = &mut ultra {
            x48.clear();
            up.push(&out, &mut x48);
            y48.clear();
            bwe.process(&x48, &mut y48)?;
        }
        Ok(())
    };
    for chunk in wav.chunks(block).take(4) {
        step(&mut vc, chunk)?; // warm-up: the first runs allocate and page in the models
    }
    vc.reset();
    let mut times: Vec<f32> = wav
        .chunks_exact(block)
        .map(|chunk| {
            let t0 = Instant::now();
            step(&mut vc, chunk).map(|_| t0.elapsed().as_secs_f32() * 1000.0)
        })
        .collect::<Result<_>>()?;
    let total: f32 = times.iter().sum();
    times.sort_by(f32::total_cmp);
    let pct = |p: f32| times[((times.len() - 1) as f32 * p) as usize];
    let block_ms = ms(block);
    let bwe_ms = ultra.as_ref().map_or(0.0, |(_, b)| b.latency_samples() as f32 * 1000.0 / bwe::OUTPUT_RATE as f32);
    let load = pct(0.99) / block_ms;
    Ok(BenchStat {
        variant,
        threads,
        block_ms,
        p50_ms: pct(0.5),
        p99_ms: pct(0.99),
        rtf: total / (times.len() as f32 * block_ms),
        load,
        verdict: Verdict::of(load),
        latency_ms: ms(vc.algorithmic_latency_samples()) + bwe_ms,
    })
}

/// Deterministic voice-like test signal (harmonics with a wandering pitch + noise bursts).
pub fn synthetic_speechlike(n: usize) -> Vec<f32> {
    let mut phase = 0.0f32;
    let mut seed = 0x2545F491u32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let f0 = 140.0 + 40.0 * (t * 1.7).sin();
            phase += 2.0 * std::f32::consts::PI * f0 / SAMPLE_RATE as f32;
            let voiced: f32 = (1..8).map(|h| (phase * h as f32).sin() / h as f32).sum();
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let env = 0.5 + 0.5 * (t * 3.0).sin();
            0.15 * env * voiced + 0.01 * noise
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_thresholds() {
        assert_eq!(Verdict::of(0.3), Verdict::Comfortable);
        assert_eq!(Verdict::of(0.6), Verdict::Comfortable);
        assert_eq!(Verdict::of(0.7), Verdict::Tight);
        assert_eq!(Verdict::of(0.86), Verdict::TooSlow);
        assert_eq!(Verdict::of(3.0), Verdict::TooSlow);
    }

    #[test]
    fn synthetic_signal_is_deterministic_and_audible() {
        let a = synthetic_speechlike(16000);
        assert_eq!(a, synthetic_speechlike(16000));
        assert!(a.iter().any(|s| s.abs() > 0.05));
    }
}
