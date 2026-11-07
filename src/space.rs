// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Placing sounds: equal-power panning and mixing at a time offset.

use crate::{Result, finite, frames, in_range, rate, samples_of};
use std::f64::consts::PI;

/// Equal-power pan of the mono signal `x` to `position`, from −1 (left) through
/// 0 (centre) to +1 (right), as `lifesound.pan`: with `a = (position + 1)·π/4`,
/// the stereo result (interleaved) is `[x·cos a, x·sin a]` per sample, so
/// `left² + right² = x²` everywhere.
pub fn pan(x: &[f64], position: f64) -> Result<Vec<f64>> {
    let position = in_range("position", position, -1.0, 1.0, "between -1 and 1")?;
    let a = (position + 1.0) * PI / 4.0;
    let (gain_l, gain_r) = (a.cos(), a.sin());
    let mut out = vec![0.0; 2 * x.len()];
    for (frame, v) in out.chunks_exact_mut(2).zip(x) {
        frame[0] = v * gain_l;
        frame[1] = v * gain_r;
    }
    Ok(out)
}

/// Adds `gain · sig` into `buf` starting at `start_s` seconds (frame
/// `n_samples(start_s, sr)`), as `lifesound.mix_into`. Both are interleaved with
/// the same number of `channels`; whatever runs past the end of `buf` is dropped,
/// and a start at or after the end changes nothing.
pub fn mix_into(
    buf: &mut [f64],
    sig: &[f64],
    channels: usize,
    start_s: f64,
    gain: f64,
    sr: u32,
) -> Result<()> {
    let len = frames("buf", buf, channels)?;
    frames("sig", sig, channels)?;
    let start = samples_of("start_s", start_s, rate(sr)?, true)?;
    let gain = finite("gain", gain)?;
    if start < len {
        let target = &mut buf[start * channels..];
        target.iter_mut().zip(sig).for_each(|(b, s)| *b += gain * s);
    }
    Ok(())
}
