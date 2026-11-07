// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! WebAssembly bindings for `signal-core`. Every function keeps the Rust name, so
//! the golden vectors can call it by name; invalid input throws a JS `Error`.
//! Signals cross the boundary as `Float64Array` (plain arrays of numbers are
//! accepted too) and WAV files as `Uint8Array`. Counts, sample rates and seeds
//! are ordinary JS numbers that must be whole, so JavaScript never sees a `BigInt`.

use signal_core_rs as imp;
use wasm_bindgen::prelude::*;

/// The largest whole number a JS number holds exactly, 2⁵³ − 1.
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// `x` as a whole number of type `T`, or an error naming the parameter.
fn whole<T: TryFrom<u64>>(name: &str, x: f64) -> Result<T, JsError> {
    if (0.0..=MAX_SAFE_INTEGER).contains(&x)
        && x.fract() == 0.0
        && let Ok(v) = T::try_from(x as u64)
    {
        return Ok(v);
    }
    Err(JsError::new(&format!(
        "{name} must be a whole number in range, got {x}"
    )))
}

/// The crate version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Number of samples in `dur` seconds: round(dur · sr), halves to even.
#[wasm_bindgen]
pub fn n_samples(dur: f64, sr: f64) -> Result<usize, JsError> {
    Ok(imp::n_samples(dur, whole("sr", sr)?)?)
}

/// Sine wave of `freq` Hz for `dur` seconds; sample i is sin(2π·freq·(i + 1)/sr + phase).
#[wasm_bindgen]
pub fn osc(freq: f64, dur: f64, sr: f64, phase: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::osc(freq, dur, whole("sr", sr)?, phase)?)
}

/// Sine wave with instantaneous frequency `freqs[i]` Hz at sample i (phase integrated).
#[wasm_bindgen]
pub fn osc_sweep(freqs: &[f64], sr: f64, phase: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::osc_sweep(freqs, whole("sr", sr)?, phase)?)
}

/// Sum of sine partials amps[k] · osc(f0 · ratios[k]); harmonics 1, 2, 3, … when `ratios` is omitted.
#[wasm_bindgen]
pub fn additive(
    f0: f64,
    dur: f64,
    amps: &[f64],
    sr: f64,
    ratios: Option<Vec<f64>>,
) -> Result<Vec<f64>, JsError> {
    Ok(imp::additive(
        f0,
        dur,
        amps,
        whole("sr", sr)?,
        ratios.as_deref(),
    )?)
}

/// Attack–decay–sustain–release envelope exactly `n` samples long.
#[wasm_bindgen]
pub fn adsr(n: f64, sr: f64, a: f64, d: f64, s: f64, r: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::adsr(whole("n", n)?, whole("sr", sr)?, a, d, s, r)?)
}

/// Exponential decay of `n` samples, falling 60 dB every `t60` seconds.
#[wasm_bindgen]
pub fn exp_decay(n: f64, t60: f64, sr: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::exp_decay(whole("n", n)?, t60, whole("sr", sr)?)?)
}

/// Linear fade-in and fade-out (in seconds) of `x`, interleaved with `channels` channels.
#[wasm_bindgen]
pub fn fade(
    x: &[f64],
    channels: f64,
    fade_in: f64,
    fade_out: f64,
    sr: f64,
) -> Result<Vec<f64>, JsError> {
    let channels = whole("channels", channels)?;
    Ok(imp::fade(x, channels, fade_in, fade_out, whole("sr", sr)?)?)
}

/// `n` samples of white noise, uniform in [−1, 1), from SplitMix64(seed).
#[wasm_bindgen]
pub fn white_noise(n: f64, seed: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::white_noise(whole("n", n)?, whole("seed", seed)?)?)
}

/// `n` samples of TPDF dither noise in (−1, 1) quantisation steps.
#[wasm_bindgen]
pub fn tpdf_noise(n: f64, seed: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::tpdf_noise(whole("n", n)?, whole("seed", seed)?)?)
}

/// `n` samples of standard Gaussian noise (Box–Muller on SplitMix64(seed)).
#[wasm_bindgen]
pub fn gaussian_noise(n: f64, seed: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::gaussian_noise(whole("n", n)?, whole("seed", seed)?)?)
}

/// Voss–McCartney pink noise of `dur` seconds, zero mean, peak just below 1.
#[wasm_bindgen]
pub fn pink_noise(dur: f64, sr: f64, seed: f64, rows: f64) -> Result<Vec<f64>, JsError> {
    let (sr, seed) = (whole("sr", sr)?, whole("seed", seed)?);
    Ok(imp::pink_noise(dur, sr, seed, whole("rows", rows)?)?)
}

/// Length L = 2h + 1 of the box that `box_lowpass` uses for `cutoff_hz`.
#[wasm_bindgen]
pub fn box_length(cutoff_hz: f64, sr: f64) -> Result<usize, JsError> {
    Ok(imp::box_length(cutoff_hz, whole("sr", sr)?)?)
}

/// The first null of one box pass: sr / L Hz.
#[wasm_bindgen]
pub fn box_first_null_hz(cutoff_hz: f64, sr: f64) -> Result<f64, JsError> {
    Ok(imp::box_first_null_hz(cutoff_hz, whole("sr", sr)?)?)
}

/// Zero-phase low-pass: `passes` centred moving averages over each channel.
#[wasm_bindgen]
pub fn box_lowpass(
    x: &[f64],
    channels: f64,
    cutoff_hz: f64,
    sr: f64,
    passes: f64,
) -> Result<Vec<f64>, JsError> {
    let (channels, sr) = (whole("channels", channels)?, whole("sr", sr)?);
    Ok(imp::box_lowpass(
        x,
        channels,
        cutoff_hz,
        sr,
        whole("passes", passes)?,
    )?)
}

/// Zero-phase high-pass: x − box_lowpass(x, channels, cutoff_hz, sr, 3).
#[wasm_bindgen]
pub fn highpass(x: &[f64], channels: f64, cutoff_hz: f64, sr: f64) -> Result<Vec<f64>, JsError> {
    let channels = whole("channels", channels)?;
    Ok(imp::highpass(x, channels, cutoff_hz, whole("sr", sr)?)?)
}

/// The stereo (interleaved) impulse response that `reverb` uses.
#[wasm_bindgen]
pub fn impulse_response(t60: f64, sr: f64, seed: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::impulse_response(
        t60,
        whole("sr", sr)?,
        whole("seed", seed)?,
    )?)
}

/// Convolution reverb of mono or stereo `x`: (1 − mix) · dry + mix · wet, stereo interleaved.
#[wasm_bindgen]
pub fn reverb(
    x: &[f64],
    channels: f64,
    t60: f64,
    mix: f64,
    sr: f64,
    seed: f64,
) -> Result<Vec<f64>, JsError> {
    let (channels, sr) = (whole("channels", channels)?, whole("sr", sr)?);
    Ok(imp::reverb(
        x,
        channels,
        t60,
        mix,
        sr,
        whole("seed", seed)?,
    )?)
}

/// Equal-power pan of mono `x` to `position` in [−1, 1]; stereo interleaved.
#[wasm_bindgen]
pub fn pan(x: &[f64], position: f64) -> Result<Vec<f64>, JsError> {
    Ok(imp::pan(x, position)?)
}

/// A copy of `buf` with gain · sig added from `start_s` seconds (cut off at the end).
#[wasm_bindgen]
pub fn mix_into(
    mut buf: Vec<f64>,
    sig: &[f64],
    channels: f64,
    start_s: f64,
    gain: f64,
    sr: f64,
) -> Result<Vec<f64>, JsError> {
    let (channels, sr) = (whole("channels", channels)?, whole("sr", sr)?);
    imp::mix_into(&mut buf, sig, channels, start_s, gain, sr)?;
    Ok(buf)
}

/// A 16-bit PCM WAV file (`Uint8Array`) of `x`, with TPDF dither from `seed`.
#[wasm_bindgen]
pub fn write_wav(x: &[f64], channels: f64, sr: f64, seed: f64) -> Result<Vec<u8>, JsError> {
    let (channels, sr) = (whole("channels", channels)?, whole("sr", sr)?);
    Ok(imp::write_wav(x, channels, sr, whole("seed", seed)?)?)
}

/// Reads a 16-bit PCM WAV file: `[samples (Float64Array), channels, sampleRate]`.
#[wasm_bindgen]
pub fn read_wav(bytes: &[u8]) -> Result<Vec<JsValue>, JsError> {
    let wav = imp::read_wav(bytes)?;
    Ok(vec![
        wav.samples.into(),
        (wav.channels as f64).into(),
        wav.sample_rate.into(),
    ])
}
