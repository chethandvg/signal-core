// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The centred moving-average (box) low-pass filter and its high-pass complement.

use crate::{MAX_SAMPLES, Result, SignalError, frames, positive, rate, require};

/// Passes of [`box_lowpass`] inside [`highpass`], as in `lifesound.py`.
const HIGHPASS_PASSES: u32 = 3;

/// The half-width `h` of the box for `cutoff_hz`: `max(int(0.44 · sr / cutoff) // 2, 1)`.
fn half_width(cutoff_hz: f64, sr: u32) -> Result<usize> {
    let span = 0.44 * rate(sr)? / positive("cutoff_hz", cutoff_hz)?;
    require(
        span <= MAX_SAMPLES as f64,
        "cutoff_hz",
        cutoff_hz,
        "high enough that the box is at most MAX_SAMPLES long",
    )?;
    Ok((span as usize / 2).max(1))
}

/// The length `L = 2h + 1` (always odd) of the box [`box_lowpass`] uses for
/// `cutoff_hz`, with `h = max(⌊⌊0.44 · sr / cutoff_hz⌋ / 2⌋, 1)`. A box of length
/// `L` has its first null at `sr / L` hertz, so this rule of thumb puts roughly
/// −3 dB at the cutoff for one pass; `p` passes (response `Hᵖ`) give `p` times
/// that in decibels.
pub fn box_length(cutoff_hz: f64, sr: u32) -> Result<usize> {
    Ok(2 * half_width(cutoff_hz, sr)? + 1)
}

/// The first null of one pass of the box: `sr / L` hertz, the frequency of a
/// rhythm whose period is `L` samples ([`rhythm_units::hz_from_period`] of
/// `L / sr` seconds). Every whole multiple of it below `sr` is removed too
/// (proved as `signal:BOX-NULLS`). That the box removes no other frequency, so
/// that this is the lowest null, is true but not proved here.
pub fn box_first_null_hz(cutoff_hz: f64, sr: u32) -> Result<f64> {
    let period_s = box_length(cutoff_hz, sr)? as f64 / f64::from(sr);
    rhythm_units::hz_from_period(period_s).map_err(|e| SignalError {
        name: "result",
        value: e.value(),
        requirement: crate::POSITIVE,
    })
}

/// One pass of the centred moving average of length `2h + 1`, in place, by the
/// cumulative-sum method of `lifesound.box_lowpass`: pad with `h + 1` copies of
/// the first sample and `h` of the last, take the running sum `c`, and set
/// `yᵢ = (c[i + L] − c[i]) / L`. `sums` is scratch space of length `y.len() + L`.
fn box_pass(y: &mut [f64], h: usize, sums: &mut [f64]) {
    let (n, len) = (y.len(), 2 * h + 1);
    let (first, last) = (y[0], y[n - 1]);
    let mut total = 0.0;
    for (j, c) in sums.iter_mut().enumerate() {
        total += match j.checked_sub(h + 1) {
            None => first,
            Some(i) if i < n => y[i],
            Some(_) => last,
        };
        *c = total;
    }
    let l = len as f64;
    for (i, v) in y.iter_mut().enumerate() {
        *v = (sums[i + len] - sums[i]) / l;
    }
}

/// Zero-phase low-pass: `passes` passes of a centred moving average of length
/// [`box_length`]`(cutoff_hz, sr)` over each of the `channels` interleaved
/// channels of `x`, exactly as `lifesound.box_lowpass` (edges are padded with
/// the first and last sample). Repeated passes approach a Gaussian low-pass;
/// `passes = 0` returns `x` unchanged.
pub fn box_lowpass(
    x: &[f64],
    channels: usize,
    cutoff_hz: f64,
    sr: u32,
    passes: u32,
) -> Result<Vec<f64>> {
    let n = frames("x", x, channels)?;
    let h = half_width(cutoff_hz, sr)?;
    let mut y = x.to_vec();
    if n == 0 || passes == 0 {
        return Ok(y);
    }
    let mut sums = vec![0.0; n + 2 * h + 1];
    let mut run = |chan: &mut [f64]| (0..passes).for_each(|_| box_pass(chan, h, &mut sums));
    if channels == 1 {
        run(&mut y);
    } else {
        let mut chan = vec![0.0; n];
        for c in 0..channels {
            let column = || y.iter().skip(c).step_by(channels);
            chan.iter_mut().zip(column()).for_each(|(d, s)| *d = *s);
            run(&mut chan);
            let column = y.iter_mut().skip(c).step_by(channels);
            column.zip(&chan).for_each(|(d, s)| *d = *s);
        }
    }
    Ok(y)
}

/// Zero-phase high-pass: `x − box_lowpass(x, channels, cutoff_hz, sr, 3)`, which
/// removes DC and slow drift (`lifesound.highpass`).
pub fn highpass(x: &[f64], channels: usize, cutoff_hz: f64, sr: u32) -> Result<Vec<f64>> {
    let mut y = box_lowpass(x, channels, cutoff_hz, sr, HIGHPASS_PASSES)?;
    y.iter_mut().zip(x).for_each(|(lo, &v)| *lo = v - *lo);
    Ok(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_length_follows_lifesound() {
        assert_eq!(box_length(6000.0, 44_100).unwrap(), 3); // int(3.23) // 2 = 1
        assert_eq!(box_length(12.0, 44_100).unwrap(), 2 * 808 + 1); // int(1617) // 2 = 808
        assert_eq!(box_length(1e9, 44_100).unwrap(), 3); // h is at least 1
        assert!(box_length(1e-9, 44_100).is_err());
        assert!((box_first_null_hz(2000.0, 44_100).unwrap() - 4900.0).abs() < 1e-9); // 44100 / 9
    }

    #[test]
    fn one_pass_is_a_centred_mean() {
        let y = box_lowpass(&[0.0, 0.0, 3.0, 0.0, 0.0], 1, 0.44 * 3.0, 3, 1).unwrap();
        assert_eq!(box_length(0.44 * 3.0, 3).unwrap(), 3);
        assert_eq!(y, [0.0, 1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn channels_are_filtered_separately() {
        let left = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
        let right = [5.0, -1.0, 0.0, 2.0, 7.0, 1.0];
        let stereo: Vec<f64> = left
            .iter()
            .zip(&right)
            .flat_map(|(l, r)| [*l, *r])
            .collect();
        let both = box_lowpass(&stereo, 2, 3000.0, 8000, 2).unwrap();
        let l = box_lowpass(&left, 1, 3000.0, 8000, 2).unwrap();
        let r = box_lowpass(&right, 1, 3000.0, 8000, 2).unwrap();
        let expected: Vec<f64> = l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]).collect();
        assert_eq!(both, expected);
    }
}
