use std::io::Cursor;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DspOptions {
    pub trim_start_ms: Option<u64>,
    pub trim_end_ms: Option<u64>,
    pub trim_silence: Option<bool>,
    pub highpass_hz: Option<f32>,
    pub noise_gate: Option<f32>,
    pub compressor_threshold: Option<f32>,
    pub compressor_ratio: Option<f32>,
    pub speed_factor: Option<f32>,
    pub normalize_peak: Option<f32>,
}

impl AudioBuffer {
    pub fn silence(sample_rate: u32, duration_ms: u64) -> Self {
        let len = ((duration_ms as usize) * (sample_rate as usize)) / 1000;
        Self {
            sample_rate,
            samples: vec![0.0; len],
        }
    }

    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        (self.samples.len() as u64 * 1000) / self.sample_rate as u64
    }

    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let spec = reader.spec();
        let ch = spec.channels.max(1) as usize;
        let raw: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
            (SampleFormat::Float, 32) => reader
                .samples::<f32>()
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?,
            (SampleFormat::Int, 16) => reader
                .samples::<i16>()
                .map(|s| s.map(|v| v as f32 / i16::MAX as f32))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?,
            (SampleFormat::Int, 24) => reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / 8_388_607.0))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?,
            (SampleFormat::Int, 32) => reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / i32::MAX as f32))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?,
            _ => return Err("format WAV tidak didukung".into()),
        };

        let mono = if ch == 1 {
            raw
        } else {
            raw.chunks(ch)
                .map(|f| f.iter().sum::<f32>() / f.len() as f32)
                .collect()
        };
        Ok(Self {
            sample_rate: spec.sample_rate,
            samples: mono,
        })
    }

    pub fn to_wav_bytes(&self) -> Result<Vec<u8>, String> {
        let spec = WavSpec {
            channels: 1,
            sample_rate: self.sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let mut out = Cursor::new(Vec::with_capacity(self.samples.len() * 2 + 44));
        {
            let mut w = WavWriter::new(&mut out, spec).map_err(|e| e.to_string())?;
            for &s in &self.samples {
                w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
                    .map_err(|e| e.to_string())?;
            }
            w.finalize().map_err(|e| e.to_string())?;
        }
        Ok(out.into_inner())
    }

    pub fn trim(&mut self, start_ms: Option<u64>, end_ms: Option<u64>) {
        let total = self.samples.len();
        let s = start_ms
            .map(|ms| ((ms as usize) * self.sample_rate as usize) / 1000)
            .unwrap_or(0)
            .min(total);
        let e = end_ms
            .map(|ms| ((ms as usize) * self.sample_rate as usize) / 1000)
            .unwrap_or(total)
            .min(total);
        if s < e {
            self.samples = self.samples[s..e].to_vec();
        } else {
            self.samples.clear();
        }
    }

    pub fn trim_silence(&mut self, th: f32) {
        let first = self.samples.iter().position(|&s| s.abs() >= th);
        let last = self.samples.iter().rposition(|&s| s.abs() >= th);
        if let (Some(f), Some(l)) = (first, last) {
            if f <= l {
                self.samples = self.samples[f..=l].to_vec();
            }
        }
    }

    pub fn apply_highpass(&mut self, cutoff_hz: f32) {
        if cutoff_hz <= 0.0 || self.samples.is_empty() {
            return;
        }
        let dt = 1.0 / self.sample_rate as f32;
        let rc = 1.0 / (std::f32::consts::TAU * cutoff_hz);
        let alpha = rc / (rc + dt);
        let mut prev_in = self.samples[0];
        let mut prev_out = 0.0_f32;
        for s in &mut self.samples {
            let cur = *s;
            let out = alpha * (prev_out + cur - prev_in);
            prev_in = cur;
            prev_out = out;
            *s = out;
        }
    }

    pub fn apply_noise_gate(&mut self, threshold: f32) {
        let th = threshold.clamp(0.0, 0.5);
        let mut env = 0.0_f32;
        for s in &mut self.samples {
            let lvl = s.abs();
            env += if lvl > env { 0.25 } else { 0.02 } * (lvl - env);
            if env < th && th > 0.0 {
                *s *= (env / th).powi(2);
            }
        }
    }

    pub fn apply_compressor(&mut self, threshold: f32, ratio: f32) {
        let th = threshold.clamp(0.05, 0.95);
        let r = ratio.max(1.0);
        for s in &mut self.samples {
            let a = s.abs();
            if a > th {
                *s = (th + (a - th) / r) * s.signum();
            }
        }
    }

    pub fn normalize(&mut self, target: f32) {
        let peak = self.samples.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        if peak > 1e-6 {
            let g = target.clamp(0.05, 1.0) / peak;
            for s in &mut self.samples {
                *s = (*s * g).clamp(-1.0, 1.0);
            }
        }
    }

    pub fn time_stretch(&mut self, speed: f32) {
        let speed = speed.clamp(0.5, 2.0);
        if (speed - 1.0).abs() < 0.02 || self.samples.len() < 1024 {
            return;
        }
        let win = ((self.sample_rate as usize) / 40).clamp(256, 1024);
        let hop_out = win / 2;
        let hop_in = ((hop_out as f32) * speed).round().max(1.0) as usize;
        let out_len = ((self.samples.len() as f32) / speed).ceil() as usize + win;
        let mut out = vec![0.0_f32; out_len];
        let mut norm = vec![0.0_f32; out_len];
        let hann: Vec<f32> = (0..win)
            .map(|i| 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (win - 1) as f32).cos()))
            .collect();
        let (mut ip, mut op) = (0usize, 0usize);
        while ip + win <= self.samples.len() && op + win <= out.len() {
            for i in 0..win {
                let w = hann[i];
                out[op + i] += self.samples[ip + i] * w;
                norm[op + i] += w;
            }
            ip += hop_in;
            op += hop_out;
        }
        let n = op.min(out.len());
        self.samples = (0..n)
            .map(|i| {
                let v = if norm[i] > 1e-4 { out[i] / norm[i] } else { out[i] };
                v.clamp(-1.0, 1.0)
            })
            .collect();
    }

    pub fn resample_linear(&mut self, target_rate: u32) {
        if target_rate == 0 || target_rate == self.sample_rate || self.samples.is_empty() {
            return;
        }
        let ratio = self.sample_rate as f64 / target_rate as f64;
        let new_len = ((self.samples.len() as f64) / ratio).round().max(1.0) as usize;
        let mut res = Vec::with_capacity(new_len);
        for i in 0..new_len {
            let pos = i as f64 * ratio;
            let idx = (pos.floor() as usize).min(self.samples.len() - 1);
            let next = (idx + 1).min(self.samples.len() - 1);
            let frac = (pos - idx as f64) as f32;
            res.push(self.samples[idx] * (1.0 - frac) + self.samples[next] * frac);
        }
        self.sample_rate = target_rate;
        self.samples = res;
    }

    pub fn process(&mut self, opts: &DspOptions) {
        if opts.trim_start_ms.is_some() || opts.trim_end_ms.is_some() {
            self.trim(opts.trim_start_ms, opts.trim_end_ms);
        }
        if opts.trim_silence.unwrap_or(false) {
            self.trim_silence(0.01);
        }
        if let Some(hz) = opts.highpass_hz {
            self.apply_highpass(hz);
        }
        if let Some(g) = opts.noise_gate {
            self.apply_noise_gate(g);
        }
        if let Some(th) = opts.compressor_threshold {
            self.apply_compressor(th, opts.compressor_ratio.unwrap_or(2.5));
        }
        if let Some(sp) = opts.speed_factor {
            self.time_stretch(sp);
        }
        if let Some(pk) = opts.normalize_peak {
            self.normalize(pk);
        }
    }

    pub fn concat(buffers: &[AudioBuffer], pause_ms: u64, sample_rate: u32) -> Self {
        let pause = ((pause_ms as usize) * sample_rate as usize) / 1000;
        let mut merged = Vec::new();
        for (i, b) in buffers.iter().enumerate() {
            let mut tmp = b.clone();
            tmp.resample_linear(sample_rate);
            merged.extend_from_slice(&tmp.samples);
            if i + 1 < buffers.len() && pause > 0 {
                merged.resize(merged.len() + pause, 0.0);
            }
        }
        Self {
            sample_rate,
            samples: merged,
        }
    }

    pub fn mix_at(&mut self, other: &AudioBuffer, offset_ms: u64) {
        let mut src = other.clone();
        src.resample_linear(self.sample_rate);
        let start = ((offset_ms as usize) * self.sample_rate as usize) / 1000;
        let need = start + src.samples.len();
        if need > self.samples.len() {
            self.samples.resize(need, 0.0);
        }
        for (i, &s) in src.samples.iter().enumerate() {
            self.samples[start + i] = (self.samples[start + i] + s).clamp(-1.0, 1.0);
        }
    }
}
