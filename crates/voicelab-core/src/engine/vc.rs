//! Streaming voice conversion: 16 kHz mono in, 16 kHz mono out.
//!
//! Port of `tools/export/voicelab_export/onnx_pipeline.py::OnnxVC` (itself a port of MeanVC2's
//! `runtime/run_rt.py`). Pipeline per 160 ms block:
//! fbank -> Fast-U2++ BN features (sliding window, cached attention/conv state) ->
//! linear upsampling to 16 frames -> DiT mean-flow (2 ODE steps, KV cache) -> Vocos -> iSTFT ->
//! overlap-add crossfade.

use anyhow::{Context, Result, ensure};
use ort::session::Session;
use ort::value::TensorRef;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use rand_distr::{Distribution, StandardNormal};

use super::models::{ModelDir, Variant, VariantSpec};
use crate::dsp::fbank::{FRAME_LEN, FRAME_SHIFT, Fbank, N_MELS};
use crate::dsp::istft::Istft;

pub const SAMPLE_RATE: u32 = 16000;
/// Samples per `process` call in the reference implementation (160 ms).
pub const BLOCK: usize = 2560;
/// Each BN frame covers 40 ms; the DiT works on 10 ms mel frames.
const UPSAMPLE_BN: usize = 4;
pub const SPK_DIM: usize = 256;
const BN_DIM: usize = 256;
const VOCODER_OVERLAP: usize = 2;
const UPSAMPLE: usize = 160;
const MEM_SLOTS: usize = 32;
const OFFSET_WRAP: i64 = 4000;

/// Fills a buffer with the ODE start noise (standard normal).
pub type NoiseSource = Box<dyn FnMut(&mut [f32]) + Send>;

pub fn gaussian_noise(seed: u64) -> NoiseSource {
    let mut rng = SmallRng::seed_from_u64(seed);
    Box::new(move |buf: &mut [f32]| {
        for v in buf {
            *v = StandardNormal.sample(&mut rng);
        }
    })
}

/// Per-stage intermediates, recorded only when `StreamingVc::trace` is set (tests).
#[doc(hidden)]
#[derive(Default)]
pub struct Trace {
    pub bn: Vec<f32>,
    pub mel: Vec<f32>,
}

pub struct StreamingVc {
    #[doc(hidden)]
    pub trace: Option<Trace>,
    variant: Variant,
    spec: VariantSpec,
    asr: Session,
    dit: Session,
    gtm: Session,
    vocos: Session,
    fbank: Fbank,
    istft: Istft,
    noise: NoiseSource,
    ramp_down: Vec<f32>,
    ramp_up: Vec<f32>,

    spk: Vec<f32>,
    k_mem: Vec<f32>,
    v_mem: Vec<f32>,

    samples_cache: Vec<f32>,
    frame_cache: Vec<f32>,
    enc_cache: Vec<f32>,
    asr_offset: i64,
    att_cache: Vec<f32>,
    cnn_cache: Vec<f32>,
    kv: Vec<f32>,
    kv_valid: usize,
    vc_offset: i64,
    noise_cache: Vec<f32>,
    noise_input: Vec<f32>,
    mel: Vec<f32>,
    voc_in: Vec<f32>,
    wav: Vec<f32>,
    vocoder_cache: Vec<f32>,
    last_wav: Vec<f32>,
    bn_buffer: Vec<f32>,
}

pub(crate) fn run_err(e: ort::Error) -> anyhow::Error {
    anyhow::anyhow!("ONNX Runtime: {e}")
}

impl StreamingVc {
    pub fn new(models: &ModelDir, variant: Variant, threads: usize) -> Result<Self> {
        let spec = models.variant(variant)?.clone();
        let voc = &models.manifest.vocoder;
        let ramp = |a: f32, b: f32| (0..UPSAMPLE).map(|i| a + (b - a) * i as f32 / (UPSAMPLE - 1) as f32).collect();
        let mut vc = Self {
            trace: None,
            variant,
            asr: models.session(&spec.asr, threads)?,
            dit: models.session(&spec.dit, threads)?,
            gtm: models.session(&spec.gtm, 1)?,
            vocos: models.session(&voc.file, threads)?,
            fbank: Fbank::new(),
            istft: Istft::new(voc.n_fft, voc.hop),
            noise: gaussian_noise(0),
            ramp_down: ramp(1.0, 0.0),
            ramp_up: ramp(0.0, 1.0),
            spk: vec![0.0; SPK_DIM],
            k_mem: Vec::new(),
            v_mem: Vec::new(),
            samples_cache: Vec::new(),
            frame_cache: Vec::new(),
            enc_cache: Vec::new(),
            asr_offset: 0,
            att_cache: vec![0.0; 6 * 4 * spec.asr_cache * 128],
            cnn_cache: vec![0.0; 6 * 256 * 8],
            kv: vec![0.0; spec.kv_shape.iter().product()],
            kv_valid: 0,
            vc_offset: 0,
            noise_cache: Vec::new(),
            noise_input: vec![0.0; (spec.chunk_size + spec.block_size) * N_MELS],
            mel: Vec::new(),
            voc_in: Vec::new(),
            wav: Vec::new(),
            vocoder_cache: Vec::new(),
            last_wav: Vec::new(),
            bn_buffer: Vec::new(),
            spec,
        };
        ensure!(voc.hop == UPSAMPLE, "vocoder hop {} != {UPSAMPLE}", voc.hop);
        vc.set_speaker(&[0.0; SPK_DIM])?;
        vc.reset();
        Ok(vc)
    }

    pub fn variant(&self) -> Variant {
        self.variant
    }

    /// Smallest useful input block: one ASR stride (160 ms for 120ms, 80 ms for 40ms).
    /// Feeding blocks of this size gives the same output as the 160 ms reference cadence,
    /// with less buffering delay.
    pub fn block_samples(&self) -> usize {
        self.spec.bn_stride * FRAME_SHIFT
    }

    /// Algorithmic delay in samples: one input block, ASR lookahead, DiT lookahead and the
    /// vocoder overlap. Excludes audio-device buffering and compute time.
    pub fn algorithmic_latency_samples(&self) -> usize {
        let s = &self.spec;
        let asr_lookahead = (s.bn_window - s.bn_stride) * FRAME_SHIFT + (FRAME_LEN - FRAME_SHIFT);
        self.block_samples() + asr_lookahead + (s.block_size + VOCODER_OVERLAP) * UPSAMPLE
    }

    pub fn set_noise_source(&mut self, noise: NoiseSource) {
        self.noise = noise;
    }

    /// Switch the target voice. Takes effect on the next window; streaming state is kept,
    /// so voices can be changed while talking.
    pub fn set_speaker(&mut self, emb: &[f32]) -> Result<()> {
        ensure!(emb.len() == SPK_DIM, "speaker embedding must have {SPK_DIM} values");
        let out = self
            .gtm
            .run(ort::inputs!["spk" => TensorRef::from_array_view(([1usize, SPK_DIM], emb)).map_err(run_err)?])
            .map_err(run_err)?;
        self.k_mem = out["k_mem"].try_extract_tensor::<f32>().map_err(run_err)?.1.to_vec();
        self.v_mem = out["v_mem"].try_extract_tensor::<f32>().map_err(run_err)?.1.to_vec();
        drop(out);
        self.spk = emb.to_vec();
        Ok(())
    }

    /// Clear all streaming state (call when the input stream restarts).
    pub fn reset(&mut self) {
        let s = &self.spec;
        self.samples_cache.clear();
        self.frame_cache.clear();
        self.enc_cache.clear();
        self.asr_offset = s.asr_offset_init;
        self.att_cache.fill(0.0);
        self.cnn_cache.fill(0.0);
        self.kv.fill(0.0);
        self.kv_valid = 0;
        self.vc_offset = 0;
        self.noise_cache.clear();
        self.vocoder_cache.clear();
        self.last_wav.clear();
        self.bn_buffer.clear();
    }

    /// Feed 16 kHz mono samples (any length; 2560 = 160 ms matches the reference cadence).
    /// Returns the converted audio produced so far (possibly empty).
    pub fn process(&mut self, samples: &[f32]) -> Result<Vec<f32>> {
        let mut out = Vec::new();
        self.process_into(samples, &mut out)?;
        Ok(out)
    }

    /// Append to caller-owned storage. Keep overlap and scratch buffers across blocks.
    pub fn process_into(&mut self, samples: &[f32], out: &mut Vec<f32>) -> Result<()> {
        self.encode(samples)?;
        let window = (self.spec.chunk_size + self.spec.block_size) * BN_DIM;
        let mut used = 0;
        while self.bn_buffer.len() - used >= window {
            self.vc_step(used)?;
            self.decode(out)?;
            used += self.spec.chunk_size * BN_DIM;
        }
        self.bn_buffer.drain(..used);
        Ok(())
    }

    fn encode(&mut self, samples: &[f32]) -> Result<()> {
        self.samples_cache.extend_from_slice(samples);
        if self.samples_cache.len() < FRAME_LEN {
            return Ok(());
        }
        let fb = &mut self.frame_cache;
        let n = self.fbank.compute(&self.samples_cache, fb);
        self.samples_cache.drain(..FRAME_SHIFT * n);

        let s = &self.spec;
        if self.asr_offset >= OFFSET_WRAP {
            self.asr_offset = (s.asr_cache as i64).max(self.asr_offset - OFFSET_WRAP);
        }
        let frames = fb.len() / N_MELS;
        let mut i = 0;
        while i + s.bn_window <= frames {
            let window = &fb[i * N_MELS..(i + s.bn_window) * N_MELS];
            let offset = [self.asr_offset];
            let rcs = [s.asr_cache as i64];
            let out = self
                .asr
                .run(ort::inputs![
                    "fbank" => TensorRef::from_array_view(([1usize, s.bn_window, N_MELS], window)).map_err(run_err)?,
                    "offset" => TensorRef::from_array_view(((), &offset[..])).map_err(run_err)?,
                    "required_cache_size" => TensorRef::from_array_view(((), &rcs[..])).map_err(run_err)?,
                    "att_cache" => TensorRef::from_array_view(([6usize, 4, s.asr_cache, 128], &self.att_cache[..])).map_err(run_err)?,
                    "cnn_cache" => TensorRef::from_array_view(([6usize, 1, 256, 8], &self.cnn_cache[..])).map_err(run_err)?,
                ])
                .map_err(run_err)?;
            let new_bn = out["bn"].try_extract_tensor::<f32>().map_err(run_err)?.1;
            if let Some(t) = &mut self.trace {
                t.bn.extend_from_slice(new_bn);
            }
            // Each adjacent pair yields four align_corners samples. At stream start,
            // replicate the first frame; retain just one left neighbour across calls.
            for next in new_bn.as_chunks::<BN_DIM>().0 {
                let prev = &mut self.enc_cache;
                if prev.is_empty() {
                    prev.extend_from_slice(next);
                }
                for step in 1..=UPSAMPLE_BN {
                    let w = step as f32 / UPSAMPLE_BN as f32;
                    if step == UPSAMPLE_BN {
                        self.bn_buffer.extend_from_slice(next);
                    } else {
                        self.bn_buffer.extend(prev.iter().zip(next).map(|(&a, &b)| a * (1.0 - w) + b * w));
                    }
                }
                prev.copy_from_slice(next);
            }
            self.att_cache.copy_from_slice(out["att_cache_out"].try_extract_tensor::<f32>().map_err(run_err)?.1);
            self.cnn_cache.copy_from_slice(out["cnn_cache_out"].try_extract_tensor::<f32>().map_err(run_err)?.1);
            drop(out);
            self.asr_offset += s.asr_offset_step;
            i += s.bn_stride;
        }
        fb.drain(..i * N_MELS);
        Ok(())
    }

    fn vc_step(&mut self, start: usize) -> Result<()> {
        let s = &self.spec;
        let window = s.chunk_size + s.block_size;
        let cond = &self.bn_buffer[start..start + window * BN_DIM];
        let x = &mut self.noise_input;
        x.fill(0.0);
        (self.noise)(x);
        x[..self.noise_cache.len()].copy_from_slice(&self.noise_cache);
        self.noise_cache.clear();
        self.noise_cache.extend_from_slice(&x[s.chunk_size * N_MELS..]);
        if self.vc_offset >= OFFSET_WRAP {
            self.vc_offset = 0;
            self.kv.fill(0.0);
            self.kv_valid = 0;
        }
        let valid = [self.kv_valid as i64];
        let out = self
            .dit
            .run(ort::inputs![
                "x" => TensorRef::from_array_view(([1usize, window, N_MELS], &x[..])).map_err(run_err)?,
                "cond" => TensorRef::from_array_view(([1usize, window, BN_DIM], cond)).map_err(run_err)?,
                "spk" => TensorRef::from_array_view(([1usize, SPK_DIM], &self.spk[..])).map_err(run_err)?,
                "k_mem" => TensorRef::from_array_view(([1usize, MEM_SLOTS, BN_DIM], &self.k_mem[..])).map_err(run_err)?,
                "v_mem" => TensorRef::from_array_view(([1usize, MEM_SLOTS, BN_DIM], &self.v_mem[..])).map_err(run_err)?,
                "kv" => TensorRef::from_array_view((s.kv_shape.clone(), &self.kv[..])).map_err(run_err)?,
                "kv_valid" => TensorRef::from_array_view(((), &valid[..])).map_err(run_err)?,
            ])
            .map_err(run_err)?;
        let mel = out["mel"].try_extract_tensor::<f32>().map_err(run_err)?.1;
        self.mel.clear();
        self.mel.extend_from_slice(mel);
        self.kv.copy_from_slice(out["kv_out"].try_extract_tensor::<f32>().map_err(run_err)?.1);
        drop(out);
        self.kv_valid = (self.kv_valid + s.chunk_size).min(s.cache_frames);
        self.vc_offset += s.chunk_size as i64;
        if let Some(t) = &mut self.trace {
            t.mel.extend_from_slice(&self.mel);
        }
        Ok(())
    }

    fn decode(&mut self, result: &mut Vec<f32>) -> Result<()> {
        let frames = &mut self.vocoder_cache;
        frames.extend_from_slice(&self.mel);
        let t = frames.len() / N_MELS;
        let voc_in = &mut self.voc_in;
        voc_in.resize(N_MELS * t, 0.0);
        for f in 0..t {
            for m in 0..N_MELS {
                voc_in[m * t + f] = (frames[f * N_MELS + m] + 1.0) * 0.5;
            }
        }
        frames.drain(..(t - VOCODER_OVERLAP) * N_MELS);
        let out = self
            .vocos
            .run(
                ort::inputs!["mel" => TensorRef::from_array_view(([1usize, N_MELS, t], &voc_in[..])).map_err(run_err)?],
            )
            .map_err(run_err)?;
        let real = out["real"].try_extract_tensor::<f32>().map_err(run_err)?.1;
        let imag = out["imag"].try_extract_tensor::<f32>().map_err(run_err)?.1;
        let wav = &mut self.wav;
        self.istft.process_into(real, imag, t, wav);
        let n = wav.len();
        if !self.last_wav.is_empty() {
            for (i, v) in wav[..UPSAMPLE].iter_mut().enumerate() {
                *v = self.last_wav[i] * self.ramp_down[i] + *v * self.ramp_up[i];
            }
        }
        result.extend_from_slice(&wav[..n - UPSAMPLE]);
        self.last_wav.clear();
        self.last_wav.extend_from_slice(&wav[n - UPSAMPLE..]);
        Ok(())
    }

    /// Convert a whole 16 kHz clip, fed in `BLOCK`-sized pieces like the live path.
    pub fn convert_clip(&mut self, wav: &[f32]) -> Result<Vec<f32>> {
        self.reset();
        let mut out = Vec::with_capacity(wav.len());
        for block in wav.chunks(BLOCK) {
            self.process_into(block, &mut out).context("converting block")?;
        }
        // Only files have an end-of-stream. Supply right context and overlap, then
        // discard synthetic padding. Keep a finite bound even for invalid manifests.
        let tail = self.algorithmic_latency_samples() + self.spec.chunk_size * UPSAMPLE;
        for _ in 0..tail.div_ceil(BLOCK) {
            if out.len() >= wav.len() {
                break;
            }
            self.process_into(&[0.0; BLOCK], &mut out).context("flushing final block")?;
        }
        ensure!(out.len() >= wav.len(), "model produced too few samples while flushing");
        out.truncate(wav.len());
        Ok(out)
    }
}
