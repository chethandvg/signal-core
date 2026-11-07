// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! A seeded random number generator and the noises built on it.

use crate::{Result, count, n_samples, require};
use std::f64::consts::TAU;

/// The SplitMix64 increment: 2⁶⁴ divided by the golden ratio, rounded to odd.
const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64 (Steele, Lea and Flood 2014): a tiny, fast generator whose whole
/// state is one `u64`, so a seed fixes the stream on every platform.
///
/// Each step adds [`GAMMA`] to the state and returns a bijective mix of it, as in
/// the public-domain reference implementation by Sebastiano Vigna. It is not
/// cryptographically secure, and is not meant to be: it makes noise repeatable.
///
/// ```
/// use signal_core::SplitMix64;
///
/// let mut rng = SplitMix64::new(0);
/// assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// A generator whose state starts at `seed`.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Skips the next `n` outputs at once (the state just moves on by `n · GAMMA`).
    pub fn skip(&mut self, n: u64) {
        self.state = self.state.wrapping_add(n.wrapping_mul(GAMMA));
    }

    /// A uniform number in [0, 1): the top 53 bits of [`next_u64`](Self::next_u64) times 2⁻⁵³, exactly.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// A uniform number in [low, high): `low + (high − low) · u`, the formula of
    /// `numpy.random.Generator.uniform`.
    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next_f64()
    }

    /// Two independent standard normal numbers from two uniforms (Box–Muller):
    /// with `u₁ = 1 − next_f64()` in (0, 1] and `u₂ = next_f64()`,
    /// `r = √(−2 ln u₁)` and the pair is `(r cos 2πu₂, r sin 2πu₂)`.
    pub fn normal_pair(&mut self) -> (f64, f64) {
        let u1 = 1.0 - self.next_f64();
        let u2 = self.next_f64();
        let r = (-2.0 * u1.ln()).sqrt();
        let t = TAU * u2;
        (r * t.cos(), r * t.sin())
    }

    /// Fills `out` with standard normal numbers, two per [`normal_pair`](Self::normal_pair);
    /// an odd last element takes the first of a fresh pair.
    pub(crate) fn fill_normal(&mut self, out: &mut [f64]) {
        let mut pairs = out.chunks_exact_mut(2);
        for pair in &mut pairs {
            (pair[0], pair[1]) = self.normal_pair();
        }
        if let [last] = pairs.into_remainder() {
            *last = self.normal_pair().0;
        }
    }
}

/// `n` samples of white noise, uniform in [−1, 1), from `SplitMix64::new(seed)`.
pub fn white_noise(n: usize, seed: u64) -> Result<Vec<f64>> {
    let mut rng = SplitMix64::new(seed);
    Ok((0..count("n", n)?)
        .map(|_| rng.uniform(-1.0, 1.0))
        .collect())
}

/// `n` samples of TPDF (triangular) dither noise in (−1, 1), in units of one
/// quantisation step: sample `i` is `aᵢ + bᵢ`, where `a` is the first `n` uniform
/// draws in [−0.5, 0.5) and `b` the next `n`, the order in which
/// `lifesound.write_wav` drew its two arrays. The second stream starts `n` steps
/// ahead ([`SplitMix64::skip`]), so no extra buffer is needed.
pub fn tpdf_noise(n: usize, seed: u64) -> Result<Vec<f64>> {
    Ok(tpdf_stream(count("n", n)?, seed).collect())
}

/// The samples of [`tpdf_noise`], one at a time.
pub(crate) fn tpdf_stream(n: usize, seed: u64) -> impl Iterator<Item = f64> {
    let (mut a, mut b) = (SplitMix64::new(seed), SplitMix64::new(seed));
    b.skip(n as u64);
    (0..n).map(move |_| a.uniform(-0.5, 0.5) + b.uniform(-0.5, 0.5))
}

/// `n` samples of Gaussian noise (mean 0, standard deviation 1) from
/// `SplitMix64::new(seed)`, by [`SplitMix64::normal_pair`].
pub fn gaussian_noise(n: usize, seed: u64) -> Result<Vec<f64>> {
    let mut out = vec![0.0; count("n", n)?];
    SplitMix64::new(seed).fill_normal(&mut out);
    Ok(out)
}

/// Pink (1/f) noise lasting `dur` seconds by the Voss–McCartney method of
/// `lifesound.pink_noise`: the sum of `rows` rows of uniform noise in [−1, 1),
/// row `k` holding each value for 2ᵏ samples, then shifted to zero mean and
/// scaled to a peak just below 1.
///
/// The draws come from `SplitMix64::new(seed)` in `lifesound.py`'s order: `n`
/// values for row 0, then `n / 2ᵏ + 2` values for each row `k` (the last ones
/// unused, as there). `rows` must be from 1 to 32.
pub fn pink_noise(dur: f64, sr: u32, seed: u64, rows: u32) -> Result<Vec<f64>> {
    let n = n_samples(dur, sr)?;
    require(
        (1..=32).contains(&rows),
        "rows",
        f64::from(rows),
        "from 1 to 32",
    )?;
    let mut rng = SplitMix64::new(seed);
    let mut out: Vec<f64> = (0..n).map(|_| rng.uniform(-1.0, 1.0)).collect();
    for k in 1..rows {
        let hold = 1usize << k;
        for j in 0..n / hold + 2 {
            let v = rng.uniform(-1.0, 1.0);
            let start = (j * hold).min(n);
            out[start..(start + hold).min(n)]
                .iter_mut()
                .for_each(|o| *o += v);
        }
    }
    if n > 0 {
        let mean = out.iter().sum::<f64>() / n as f64;
        out.iter_mut().for_each(|o| *o -= mean);
        let scale = out.iter().fold(0.0_f64, |m, o| m.max(o.abs())) + 1e-12;
        out.iter_mut().for_each(|o| *o /= scale);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_jumps_ahead() {
        let mut a = SplitMix64::new(42);
        let mut b = a.clone();
        for _ in 0..5 {
            a.next_u64();
        }
        b.skip(5);
        assert_eq!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn uniforms_are_in_range() {
        let mut rng = SplitMix64::new(7);
        for _ in 0..10_000 {
            let u = rng.next_f64();
            assert!((0.0..1.0).contains(&u));
        }
        assert!(tpdf_noise(10_000, 1).unwrap().iter().all(|d| d.abs() < 1.0));
    }
}
