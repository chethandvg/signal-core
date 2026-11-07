// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Envelopes: attack–decay–sustain–release, exponential decay and fades.

use crate::{Result, count, finite, frames, positive, rate, require, samples_of};
use std::iter::{repeat, repeat_n};

/// ln 1000: the natural-log drop of a 60 dB (factor 1000) decay.
const LN_1000: f64 = 6.907_755_278_982_137;

/// `num` evenly spaced values from `start` to `stop`, computed exactly as
/// `numpy.linspace` does: `i · step + start`, with the last value set to `stop`
/// when `endpoint` is true.
pub(crate) fn linspace(
    start: f64,
    stop: f64,
    num: usize,
    endpoint: bool,
) -> impl ExactSizeIterator<Item = f64> + Clone {
    let div = if endpoint { num.saturating_sub(1) } else { num };
    let delta = stop - start;
    let step = delta / div as f64;
    (0..num).map(move |i| {
        let x = i as f64;
        if endpoint && num > 1 && i == num - 1 {
            stop
        } else if div == 0 {
            x * delta + start
        } else if step == 0.0 {
            x / div as f64 * delta + start // numpy's branch for subnormal steps
        } else {
            x * step + start
        }
    })
}

/// An attack–decay–sustain–release envelope exactly `n` samples long, as
/// `lifesound.adsr`: a linear rise over `a` seconds from 0 to 1, a fall over `d`
/// seconds to the sustain level `s`, a hold at `s`, and a release over `r`
/// seconds to 0. Segment lengths are `int(t · sr)` samples; if they add up to
/// more than `n`, the envelope is cut off at `n`.
pub fn adsr(n: usize, sr: u32, a: f64, d: f64, s: f64, r: f64) -> Result<Vec<f64>> {
    let (n, sr) = (count("n", n)?, rate(sr)?);
    let na = samples_of("a", a, sr, false)?;
    let nd = samples_of("d", d, sr, false)?;
    let nr = samples_of("r", r, sr, false)?;
    let s = finite("s", s)?;
    let ns = n.saturating_sub(na + nd + nr);
    Ok(linspace(0.0, 1.0, na, false)
        .chain(linspace(1.0, s, nd, false))
        .chain(repeat_n(s, ns))
        .chain(linspace(s, 0.0, nr, true))
        .chain(repeat(0.0))
        .take(n)
        .collect())
}

/// Exponential decay over `n` samples that falls by exactly 60 dB (a factor of
/// 1000) every `t60` seconds: sample `i` is `exp(−ln(1000) · i / (sr · t60))`.
///
/// `lifesound.exp_decay` used the rounded constant 6.907755 for ln 1000; this
/// crate uses the correctly rounded value, so the decay is exact at `t60`.
pub fn exp_decay(n: usize, t60: f64, sr: u32) -> Result<Vec<f64>> {
    let n = count("n", n)?;
    let span = rate(sr)? * positive("t60", t60)?;
    Ok((0..n).map(|i| (-LN_1000 * i as f64 / span).exp()).collect())
}

/// Linear fade-in over the first `fade_in` seconds and fade-out over the last
/// `fade_out` seconds of `x` (`channels` interleaved channels), as
/// `lifesound.fade`. Each fade is `int(t · sr)` frames long and must fit in the
/// signal; the two may overlap.
pub fn fade(x: &[f64], channels: usize, fade_in: f64, fade_out: f64, sr: u32) -> Result<Vec<f64>> {
    let len = frames("x", x, channels)?;
    let sr = rate(sr)?;
    let fits = |name, t| -> Result<usize> {
        let n = samples_of(name, t, sr, false)?;
        require(n <= len, name, t, "no longer than the signal").map(|()| n)
    };
    let (ni, no) = (fits("fade_in", fade_in)?, fits("fade_out", fade_out)?);
    let mut y = x.to_vec();
    let ramp = |y: &mut [f64], gains: &mut dyn Iterator<Item = f64>| {
        for (frame, g) in y.chunks_exact_mut(channels).zip(gains) {
            frame.iter_mut().for_each(|v| *v *= g);
        }
    };
    ramp(&mut y, &mut linspace(0.0, 1.0, ni, true));
    ramp(
        &mut y[(len - no) * channels..],
        &mut linspace(1.0, 0.0, no, true),
    );
    Ok(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linspace_matches_numpy() {
        let v: Vec<f64> = linspace(0.0, 1.0, 5, true).collect();
        assert_eq!(v, [0.0, 0.25, 0.5, 0.75, 1.0]);
        let v: Vec<f64> = linspace(0.0, 1.0, 4, false).collect();
        assert_eq!(v, [0.0, 0.25, 0.5, 0.75]);
        assert_eq!(linspace(0.7, 0.0, 1, true).collect::<Vec<_>>(), [0.7]);
        assert_eq!(linspace(0.0, 1.0, 0, true).count(), 0);
    }

    #[test]
    fn exp_decay_is_60_db_at_t60() {
        let env = exp_decay(1001, 0.5, 2000).unwrap();
        assert_eq!(env[0], 1.0);
        assert!((env[1000] - 1e-3).abs() < 1e-18);
    }

    #[test]
    fn adsr_spans_exactly_n_samples() {
        for n in [0, 1, 10, 100, 1000] {
            assert_eq!(adsr(n, 1000, 0.01, 0.1, 0.7, 0.2).unwrap().len(), n);
        }
        let _: crate::SignalError = adsr(10, 1000, -0.1, 0.0, 1.0, 0.0).unwrap_err();
    }
}
