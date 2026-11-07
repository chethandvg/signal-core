// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Phase-accumulating oscillators and additive synthesis.

use crate::{Result, SignalError, all_finite, finite, n_samples, rate};
use std::f64::consts::TAU;
use std::iter::repeat_n;

/// Calls `emit(i, phaseᵢ)` for each sample, with `phaseᵢ = 2π·(f₀ + … + fᵢ)/sr + phase`:
/// the running sum of `lifesound.py`'s `np.cumsum`, evaluated in the same order,
/// so a frequency sweep never jumps in phase.
fn for_each_phase(
    freqs: impl IntoIterator<Item = f64>,
    sr: f64,
    phase: f64,
    mut emit: impl FnMut(usize, f64),
) {
    let mut sum = 0.0;
    for (i, f) in freqs.into_iter().enumerate() {
        sum += f;
        emit(i, TAU * sum / sr + phase);
    }
}

/// A sine wave of `freq` hertz lasting `dur` seconds: sample `i` is
/// `sin(2π·freq·(i + 1)/sr + phase)`, with the phase accumulated sample by sample
/// as in `lifesound.osc`. Negative frequencies run the phase backwards.
pub fn osc(freq: f64, dur: f64, sr: u32, phase: f64) -> Result<Vec<f64>> {
    let n = n_samples(dur, sr)?;
    let (freq, phase) = (finite("freq", freq)?, finite("phase", phase)?);
    let mut out = vec![0.0; n];
    for_each_phase(repeat_n(freq, n), rate(sr)?, phase, |i, p| out[i] = p.sin());
    Ok(out)
}

/// A sine wave whose frequency changes every sample: `freqs[i]` is the
/// instantaneous frequency in hertz of sample `i` (`lifesound.osc` with an
/// array of frequencies). The phase is integrated, so sweeps are click-free.
pub fn osc_sweep(freqs: &[f64], sr: u32, phase: f64) -> Result<Vec<f64>> {
    all_finite("freqs", freqs)?;
    let phase = finite("phase", phase)?;
    let mut out = vec![0.0; freqs.len()];
    for_each_phase(freqs.iter().copied(), rate(sr)?, phase, |i, p| {
        out[i] = p.sin()
    });
    Ok(out)
}

/// Additive synthesis: the sum of sine partials `amps[k] · osc(f0 · ratios[k], dur, sr, 0)`.
///
/// Without `ratios` the partials are the harmonics 1, 2, 3, …; with them,
/// `ratios` and `amps` must have the same length. Partials are added in order,
/// as in `lifesound.additive` (whose per-sample amplitude arrays are not ported).
pub fn additive(
    f0: f64,
    dur: f64,
    amps: &[f64],
    sr: u32,
    ratios: Option<&[f64]>,
) -> Result<Vec<f64>> {
    let n = n_samples(dur, sr)?;
    let (f0, sr) = (finite("f0", f0)?, rate(sr)?);
    all_finite("amps", amps)?;
    if let Some(r) = ratios {
        all_finite("ratios", r)?;
        if r.len() != amps.len() {
            return Err(SignalError {
                name: "ratios",
                value: r.len() as f64,
                requirement: "as long as amps",
            });
        }
    }
    let mut out = vec![0.0; n];
    for (k, &a) in amps.iter().enumerate() {
        let ratio = ratios.map_or((k + 1) as f64, |r| r[k]);
        for_each_phase(repeat_n(f0 * ratio, n), sr, 0.0, |i, p| {
            out[i] += a * p.sin()
        });
    }
    Ok(out)
}
