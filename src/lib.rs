#![allow(clippy::excessive_precision)]

use std::f32::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

/// Fast rational Pade approximation of `tanh(x)` bounded to [-1.0, 1.0].
#[inline(always)]
fn fast_tanh(x: f32) -> f32 {
    let xc = x.clamp(-3.0, 3.0);
    let x2 = xc * xc;
    xc * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline(always)]
fn flush_denormal(x: f32) -> f32 {
    if x.abs() < 1.0e-24 { 0.0 } else { x }
}

/// Band-limited PolyBLEP oscillator (Sine, Saw, Square, Triangle) with Hard Sync & Phase Modulation.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct PolyBlepOsc {
    phase: f32,
    sample_rate: f32,
    pulse_width: f32,
    tri_integrator: f32,
}

#[wasm_bindgen]
impl PolyBlepOsc {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            phase: 0.0,
            sample_rate: sample_rate.max(1.0),
            pulse_width: 0.5,
            tri_integrator: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(1.0);
    }

    pub fn set_pulse_width(&mut self, pw: f32) {
        self.pulse_width = pw.clamp(0.02, 0.98);
    }

    #[inline(always)]
    pub fn reset_phase(&mut self) {
        self.phase = 0.0;
        self.tri_integrator = 0.0;
    }

    #[inline(always)]
    fn poly_blep(t: f32, dt: f32) -> f32 {
        if t < dt {
            let n = t / dt;
            n + n - n * n - 1.0
        } else if t > 1.0 - dt {
            let n = (t - 1.0) / dt;
            n * n + n + n + 1.0
        } else {
            0.0
        }
    }

    /// Waveform: 0 = Sine, 1 = Saw, 2 = Square, 3 = Triangle.
    #[inline(always)]
    pub fn tick(&mut self, freq_hz: f32, waveform: u8, pm_offset: f32) -> f32 {
        let dt = (freq_hz / self.sample_rate).clamp(0.0, 0.49);
        let p = (self.phase + pm_offset).rem_euclid(1.0);

        let out = match waveform {
            0 => (p * TAU).sin(),
            1 => {
                let mut v = 2.0 * p - 1.0;
                v -= Self::poly_blep(p, dt);
                v
            }
            2 => {
                let mut v = if p < self.pulse_width { 1.0 } else { -1.0 };
                v += Self::poly_blep(p, dt);
                let p2 = (p - self.pulse_width).rem_euclid(1.0);
                v -= Self::poly_blep(p2, dt);
                v
            }
            _ => {
                let mut sq = if p < 0.5 { 1.0 } else { -1.0 };
                sq += Self::poly_blep(p, dt);
                let p2 = (p - 0.5).rem_euclid(1.0);
                sq -= Self::poly_blep(p2, dt);
                self.tri_integrator = dt * sq + (1.0 - dt * 0.5) * self.tri_integrator;
                (self.tri_integrator * 4.0).clamp(-1.0, 1.0)
            }
        };

        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        out
    }
}

/// Zero-Delay Feedback State Variable Filter (Vadim Zavalishin TPT topology)
/// with nonlinear `tanh` saturation inside the resonance feedback loop.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct ZdfSvf {
    ic1eq: f32,
    ic2eq: f32,
    sample_rate: f32,
    nonlinear: bool,
}

#[wasm_bindgen]
impl ZdfSvf {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32, nonlinear: bool) -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            sample_rate: sample_rate.max(1.0),
            nonlinear,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate.max(1.0);
    }

    pub fn set_nonlinear(&mut self, enabled: bool) {
        self.nonlinear = enabled;
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    /// Mode: 0 = Lowpass, 1 = Bandpass, 2 = Highpass, 3 = Notch.
    #[inline(always)]
    pub fn tick(&mut self, input: f32, cutoff_hz: f32, resonance: f32, mode: u8) -> f32 {
        let fc = cutoff_hz.clamp(10.0, self.sample_rate * 0.47);
        let g = (PI * fc / self.sample_rate).tan();
        let k = (2.0 - 1.98 * resonance.clamp(0.0, 1.0)).max(0.01);

        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        let next_ic1 = 2.0 * v1 - self.ic1eq;
        let next_ic2 = 2.0 * v2 - self.ic2eq;

        if self.nonlinear {
            self.ic1eq = flush_denormal(fast_tanh(next_ic1));
            self.ic2eq = flush_denormal(fast_tanh(next_ic2));
        } else {
            self.ic1eq = flush_denormal(next_ic1);
            self.ic2eq = flush_denormal(next_ic2);
        }

        match mode {
            0 => v2,
            1 => v1,
            2 => input - k * v1 - v2,
            _ => input - k * v1,
        }
    }
}

#[derive(Clone, Debug)]
struct BiquadAntiAlias {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadAntiAlias {
    fn new_4x(base_sample_rate: f32) -> Self {
        let os_rate = base_sample_rate * 4.0;
        let cutoff = (base_sample_rate * 0.42).min(20_000.0);
        let w0 = TAU * cutoff / os_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * 0.70710678);
        let a0 = 1.0 + alpha;

        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline(always)]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

/// 4x Oversampled asymmetric waveshaper with Butterworth anti-aliasing filters.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct OversampledShaper4x {
    up_filter: BiquadAntiAlias,
    down_filter: BiquadAntiAlias,
    prev_sample: f32,
}

#[wasm_bindgen]
impl OversampledShaper4x {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            up_filter: BiquadAntiAlias::new_4x(sample_rate),
            down_filter: BiquadAntiAlias::new_4x(sample_rate),
            prev_sample: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.up_filter.reset();
        self.down_filter.reset();
        self.prev_sample = 0.0;
    }

    #[inline(always)]
    pub fn tick(&mut self, input: f32, drive: f32, asymmetry: f32) -> f32 {
        let mut out = 0.0;
        let step = (input - self.prev_sample) * 0.25;
        for i in 1..=4 {
            let interp = self.prev_sample + step * (i as f32);
            let upsampled = self.up_filter.tick(interp);
            let biased = upsampled * drive + asymmetry * (upsampled * upsampled);
            let shaped = fast_tanh(biased);
            out = self.down_filter.tick(shaped);
        }
        self.prev_sample = input;
        out
    }
}

/// Universal WebAssembly DSP Graph Processor with zero-copy Shared/Linear WASM memory buffers.
/// Designed to run inside an `AudioWorkletProcessor`.
#[wasm_bindgen]
pub struct WebDspGraph {
    sample_rate: f32,
    sample_clock: u64,

    osc1: PolyBlepOsc,
    osc2: PolyBlepOsc,
    filter: ZdfSvf,
    shaper: OversampledShaper4x,

    // Controllable parameters
    freq_hz: f32,
    detune_ratio: f32,
    waveform1: u8,
    waveform2: u8,
    osc_mix: f32,
    cutoff_hz: f32,
    resonance: f32,
    filter_mode: u8,
    drive: f32,
    asymmetry: f32,
    output_gain: f32,

    // Pre-allocated linear WASM buffers (zero-allocation in real-time callback)
    in_left: Vec<f32>,
    in_right: Vec<f32>,
    out_left: Vec<f32>,
    out_right: Vec<f32>,
}

#[wasm_bindgen]
impl WebDspGraph {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: f32, max_block_size: usize) -> Self {
        let sr = sample_rate.max(8000.0);
        let cap = max_block_size.max(128);
        Self {
            sample_rate: sr,
            sample_clock: 0,
            osc1: PolyBlepOsc::new(sr),
            osc2: PolyBlepOsc::new(sr),
            filter: ZdfSvf::new(sr, true),
            shaper: OversampledShaper4x::new(sr),
            freq_hz: 110.0,
            detune_ratio: 1.005,
            waveform1: 1, // Saw
            waveform2: 2, // Square
            osc_mix: 0.35,
            cutoff_hz: 1400.0,
            resonance: 0.45,
            filter_mode: 0, // Lowpass
            drive: 1.8,
            asymmetry: 0.06,
            output_gain: 0.8,
            in_left: vec![0.0; cap],
            in_right: vec![0.0; cap],
            out_left: vec![0.0; cap],
            out_right: vec![0.0; cap],
        }
    }

    pub fn set_osc_params(&mut self, freq_hz: f32, detune_ratio: f32, wf1: u8, wf2: u8, mix: f32) {
        self.freq_hz = freq_hz.clamp(10.0, self.sample_rate * 0.45);
        self.detune_ratio = detune_ratio.clamp(0.25, 4.0);
        self.waveform1 = wf1;
        self.waveform2 = wf2;
        self.osc_mix = mix.clamp(0.0, 1.0);
    }

    pub fn set_filter_params(&mut self, cutoff_hz: f32, resonance: f32, mode: u8, nonlinear: bool) {
        self.cutoff_hz = cutoff_hz;
        self.resonance = resonance;
        self.filter_mode = mode;
        self.filter.set_nonlinear(nonlinear);
    }

    pub fn set_drive_params(&mut self, drive: f32, asymmetry: f32, output_gain: f32) {
        self.drive = drive.clamp(0.1, 25.0);
        self.asymmetry = asymmetry.clamp(-0.5, 0.5);
        self.output_gain = output_gain.clamp(0.0, 2.0);
    }

    /// Processes `frames` samples. If `use_external_input` is true, processes `in_left`/`in_right`
    /// through the ZDF-SVF + 4x Oversampled Shaper; otherwise synthesizes from internal PolyBLEP oscillators.
    pub fn process(&mut self, frames: usize, use_external_input: bool) {
        let n = frames.min(self.out_left.len());
        for i in 0..n {
            let source = if use_external_input {
                0.5 * (self.in_left[i] + self.in_right[i])
            } else {
                let s1 = self.osc1.tick(self.freq_hz, self.waveform1, 0.0);
                let s2 = self.osc2.tick(self.freq_hz * self.detune_ratio, self.waveform2, 0.0);
                s1 * (1.0 - self.osc_mix) + s2 * self.osc_mix
            };

            let filtered = self
                .filter
                .tick(source, self.cutoff_hz, self.resonance, self.filter_mode);
            let shaped = self.shaper.tick(filtered, self.drive, self.asymmetry);
            let final_sample = shaped * self.output_gain;

            self.out_left[i] = final_sample;
            self.out_right[i] = final_sample;
            self.sample_clock = self.sample_clock.wrapping_add(1);
        }
    }

    pub fn in_left_ptr(&mut self) -> *mut f32 {
        self.in_left.as_mut_ptr()
    }

    pub fn in_right_ptr(&mut self) -> *mut f32 {
        self.in_right.as_mut_ptr()
    }

    pub fn out_left_ptr(&self) -> *const f32 {
        self.out_left.as_ptr()
    }

    pub fn out_right_ptr(&self) -> *const f32 {
        self.out_right.as_ptr()
    }

    pub fn sample_clock(&self) -> u64 {
        self.sample_clock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_dsp_graph_synth_and_fx() {
        let mut graph = WebDspGraph::new(48_000.0, 128);
        graph.process(128, false);
        assert_eq!(graph.sample_clock(), 128);
        for &s in &graph.out_left {
            assert!(s.is_finite() && s.abs() <= 2.0);
        }

        graph.in_left.fill(0.5);
        graph.in_right.fill(0.5);
        graph.process(128, true);
        assert_eq!(graph.sample_clock(), 256);
    }
}
