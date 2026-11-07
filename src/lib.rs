// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! # Signal core
//!
//! Oscillators, envelopes, noise, filters, reverb and WAV I/O in Rust for Python and WebAssembly, with Lean 4 proofs about the moving-average filter and aliasing.
//!
//! Part of [Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/). Each public function corresponds to
//! claims in `claims.yaml`; the README lists what is proved and how.
//!
//! This is a port of the DSP core of the project's earlier Python toolkit,
//! `lifesound.py`, which is kept as the golden-vector oracle. Samples are `f64`,
//! nominally in [−1, 1]. Every function takes the sample rate `sr` in samples
//! per second ([`SR`] = 44 100 is the usual choice). Mono signals are plain
//! slices; multichannel signals are interleaved frames (`[l0, r0, l1, r1, …]`)
//! with an explicit `channels` count. Everything is deterministic: random
//! elements come from a seeded [`SplitMix64`], so the same arguments always give
//! the same samples, in Rust, Python and JavaScript alike.
//!
//! ```
//! use signal_core::{adsr, box_lowpass, osc, pan, write_wav, SR};
//!
//! // Half a second of A4 with an envelope, softened, panned a little left, as a WAV file.
//! let tone = osc(440.0, 0.5, SR, 0.0)?;
//! let env = adsr(tone.len(), SR, 0.01, 0.1, 0.7, 0.2)?;
//! let note: Vec<f64> = tone.iter().zip(&env).map(|(x, e)| 0.5 * x * e).collect();
//! let soft = box_lowpass(&note, 1, 3000.0, SR, 3)?;
//! let stereo = pan(&soft, -0.3)?;
//! let wav = write_wav(&stereo, 2, SR, 3)?;
//! assert_eq!(wav.len(), 44 + 2 * stereo.len());
//! # Ok::<(), signal_core::SignalError>(())
//! ```
//!
//! Invalid arguments (a zero sample rate, a negative duration, NaN, a buffer
//! that is not a whole number of frames, a request for more than
//! [`MAX_SAMPLES`] samples) are a [`SignalError`], never a panic.

use std::fmt;

mod envelope;
mod filter;
mod noise;
mod osc;
mod reverb;
mod space;
mod wav;

pub use envelope::{adsr, exp_decay, fade};
pub use filter::{box_first_null_hz, box_length, box_lowpass, highpass};
pub use noise::{SplitMix64, gaussian_noise, pink_noise, tpdf_noise, white_noise};
pub use osc::{additive, osc, osc_sweep};
pub use reverb::{impulse_response, reverb};
pub use space::{mix_into, pan};
pub use wav::{Wav, read_wav, write_wav};

/// CD-quality sample rate, 44 100 samples per second: the default of `lifesound.py`.
pub const SR: u32 = 44_100;

/// The most samples any one buffer may hold: 2²⁸, over 100 minutes of mono
/// audio at 44.1 kHz. Larger requests are an error rather than an attempt to
/// allocate gigabytes.
pub const MAX_SAMPLES: usize = 1 << 28;

/// An argument outside the range the function accepts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalError {
    name: &'static str,
    value: f64,
    requirement: &'static str,
}

impl SignalError {
    /// The parameter that was out of range.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The offending value (for a length or a count, the number as an `f64`).
    pub fn value(&self) -> f64 {
        self.value
    }
}

impl fmt::Display for SignalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} must be {}, got {}",
            self.name, self.requirement, self.value
        )
    }
}

impl std::error::Error for SignalError {}

/// The result type of this crate.
pub type Result<T> = std::result::Result<T, SignalError>;

const FINITE: &str = "a finite number";
const POSITIVE: &str = "a finite number greater than 0";
const SECONDS: &str = "a finite, non-negative duration of at most MAX_SAMPLES samples";

fn require(ok: bool, name: &'static str, value: f64, requirement: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(SignalError {
            name,
            value,
            requirement,
        })
    }
}

fn finite(name: &'static str, x: f64) -> Result<f64> {
    require(x.is_finite(), name, x, FINITE).map(|()| x)
}

fn positive(name: &'static str, x: f64) -> Result<f64> {
    require(x.is_finite() && x > 0.0, name, x, POSITIVE).map(|()| x)
}

fn in_range(
    name: &'static str,
    x: f64,
    lo: f64,
    hi: f64,
    requirement: &'static str,
) -> Result<f64> {
    require((lo..=hi).contains(&x), name, x, requirement).map(|()| x)
}

fn all_finite(name: &'static str, xs: &[f64]) -> Result<()> {
    match xs.iter().find(|x| !x.is_finite()) {
        Some(&bad) => Err(SignalError {
            name,
            value: bad,
            requirement: "finite in every sample",
        }),
        None => Ok(()),
    }
}

/// The sample rate as an `f64`; it must be at least 1.
fn rate(sr: u32) -> Result<f64> {
    require(sr > 0, "sr", 0.0, "at least 1 sample per second").map(|()| f64::from(sr))
}

/// A sample count of at most [`MAX_SAMPLES`].
fn count(name: &'static str, n: usize) -> Result<usize> {
    require(n <= MAX_SAMPLES, name, n as f64, "at most MAX_SAMPLES").map(|()| n)
}

/// `seconds · sr` samples: rounded half to even like Python's `int(round(x))`
/// when `round` is set, truncated like `int(x)` otherwise.
fn samples_of(name: &'static str, seconds: f64, sr: f64, round: bool) -> Result<usize> {
    let x = seconds * sr;
    let n = if round {
        x.round_ties_even()
    } else {
        x.trunc()
    };
    let ok = seconds >= 0.0 && n <= MAX_SAMPLES as f64; // false for NaN
    require(ok, name, seconds, SECONDS).map(|()| n as usize)
}

/// The number of frames in an interleaved buffer of `channels` channels.
fn frames(name: &'static str, x: &[f64], channels: usize) -> Result<usize> {
    require(
        (1..=MAX_SAMPLES).contains(&channels),
        "channels",
        channels as f64,
        "at least 1",
    )?;
    require(
        x.len() % channels == 0,
        name,
        x.len() as f64,
        "a whole number of frames long (a multiple of channels)",
    )?;
    count(name, x.len() / channels)
}

/// Number of samples in `dur` seconds at `sr`: `int(round(dur · sr))`, rounding
/// halves to even as Python does.
pub fn n_samples(dur: f64, sr: u32) -> Result<usize> {
    samples_of("dur", dur, rate(sr)?, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n_samples_rounds_half_to_even_like_python() {
        assert_eq!(n_samples(0.5, 1).unwrap(), 0);
        assert_eq!(n_samples(1.5, 1).unwrap(), 2);
        assert_eq!(n_samples(2.5, 1).unwrap(), 2);
        assert_eq!(n_samples(1.0, SR).unwrap(), 44_100);
    }

    #[test]
    fn errors_name_the_argument() {
        assert_eq!(n_samples(-1.0, SR).unwrap_err().name(), "dur");
        assert_eq!(n_samples(1.0, 0).unwrap_err().name(), "sr");
        assert_eq!(n_samples(f64::NAN, SR).unwrap_err().name(), "dur");
        assert_eq!(n_samples(1e9, SR).unwrap_err().name(), "dur");
        assert_eq!(
            frames("x", &[0.0; 3], 2).unwrap_err().to_string(),
            "x must be a whole number of frames long (a multiple of channels), got 3"
        );
        assert_eq!(frames("x", &[], 0).unwrap_err().name(), "channels");
    }
}
