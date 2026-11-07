// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Convolution reverb with a synthetic stereo impulse response.

use crate::{
    Result, SplitMix64, box_lowpass, exp_decay, frames, in_range, n_samples, positive, require,
};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

/// Input frames per FFT block in the overlap-add convolution, as in `lifesound.reverb`.
const BLOCK: usize = 1 << 17;

/// The two channels of the impulse response, each `n_samples(t60, sr)` long:
/// Gaussian noise softened by one pass of a 6 kHz [`box_lowpass`], times
/// [`exp_decay`]`(t60)`, scaled to unit energy. The left channel takes the first
/// draws of `SplitMix64::new(seed)`, the right the next.
fn ir_channels(t60: f64, sr: u32, seed: u64) -> Result<[Vec<f64>; 2]> {
    let n = n_samples(positive("t60", t60)?, sr)?;
    require(n > 0, "t60", t60, "at least half a sample long")?;
    let env = exp_decay(n, t60, sr)?;
    let mut rng = SplitMix64::new(seed);
    let mut channel = || -> Result<Vec<f64>> {
        let mut noise = vec![0.0; n];
        rng.fill_normal(&mut noise);
        let mut ir = box_lowpass(&noise, 1, 6000.0, sr, 1)?;
        ir.iter_mut().zip(&env).for_each(|(v, e)| *v *= e);
        let norm = ir.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm > 0.0 {
            ir.iter_mut().for_each(|v| *v /= norm);
        }
        Ok(ir)
    };
    Ok([channel()?, channel()?])
}

/// The stereo impulse response [`reverb`] uses, as interleaved frames
/// `[l0, r0, l1, r1, …]`, `n_samples(t60, sr)` frames long. Each channel is
/// decaying, darkening noise of unit energy (`lifesound.reverb`'s recipe, with
/// the noise drawn from `SplitMix64::new(seed)`).
pub fn impulse_response(t60: f64, sr: u32, seed: u64) -> Result<Vec<f64>> {
    let [l, r] = ir_channels(t60, sr, seed)?;
    Ok(l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]).collect())
}

/// Convolution reverb, as `lifesound.reverb`: `x` (mono, or stereo interleaved)
/// is convolved with [`impulse_response`]`(t60, sr, seed)` and mixed as
/// `(1 − mix) · dry + mix · wet`. The result is stereo interleaved, with
/// `n_ir − 1` more frames than `x` for the tail. `mix` must be in [0, 1].
///
/// The convolution is exact linear convolution, computed by overlap-add FFT
/// blocks; both channels share one complex FFT per block.
pub fn reverb(
    x: &[f64],
    channels: usize,
    t60: f64,
    mix: f64,
    sr: u32,
    seed: u64,
) -> Result<Vec<f64>> {
    let n = frames("x", x, channels)?;
    require(
        channels <= 2,
        "channels",
        channels as f64,
        "1 (mono) or 2 (stereo)",
    )?;
    let mix = in_range("mix", mix, 0.0, 1.0, "between 0 and 1")?;
    let [ir_l, ir_r] = ir_channels(t60, sr, seed)?;
    let mut out = convolve_stereo(x, channels, n, &ir_l, &ir_r, BLOCK);
    for (frame, chunk) in out.chunks_exact_mut(2).enumerate() {
        for (c, wet) in chunk.iter_mut().enumerate() {
            let dry = if frame < n {
                x[frame * channels + c.min(channels - 1)]
            } else {
                0.0
            };
            *wet = (1.0 - mix) * dry + mix * *wet;
        }
    }
    Ok(out)
}

/// Linear convolution of the channels of `x` (`frames` frames; a mono `x` feeds
/// both) with `ir_l` and `ir_r`: interleaved stereo, `frames + ir.len() − 1` frames,
/// summed by overlap-add from blocks of at most `block` input frames.
///
/// Both input channels go into one complex signal `z = l + i·r`. With `H` and `G`
/// the spectra of the two impulse responses, `P = (H + G)/2` and `Q = (H − G)/2`,
/// the spectrum `W(k) = Z(k)·P(k) + conj(Z(−k))·Q(k)` is that of `l∗h + i·(r∗g)`, so
/// one forward and one inverse FFT per block convolve both channels.
fn convolve_stereo(
    x: &[f64],
    channels: usize,
    frames: usize,
    ir_l: &[f64],
    ir_r: &[f64],
    block: usize,
) -> Vec<f64> {
    let m = ir_l.len();
    let mut wet = vec![0.0; 2 * (frames + m - 1)];
    if frames == 0 {
        return wet;
    }
    let block = frames.min(block.max(1));
    let size = (block + m - 1).next_power_of_two();
    let mut planner = FftPlanner::<f64>::new();
    let (forward, inverse) = (
        planner.plan_fft_forward(size),
        planner.plan_fft_inverse(size),
    );
    let scratch_len = forward
        .get_inplace_scratch_len()
        .max(inverse.get_inplace_scratch_len());
    let mut scratch = vec![Complex::default(); scratch_len];
    let mirror = |k: usize| (size - k) % size;

    // P and Q from one FFT of ir_l + i·ir_r, whose spectrum Y gives
    // H(k) = (Y(k) + conj Y(−k)) / 2 and i·G(k) = (Y(k) − conj Y(−k)) / 2.
    let mut spectrum: Vec<Complex<f64>> = (0..size)
        .map(|j| match (ir_l.get(j), ir_r.get(j)) {
            (Some(&l), Some(&r)) => Complex::new(l, r),
            _ => Complex::default(),
        })
        .collect();
    forward.process_with_scratch(&mut spectrum, &mut scratch);
    let pq: Vec<(Complex<f64>, Complex<f64>)> = (0..size)
        .map(|k| {
            let (y, yc) = (spectrum[k], spectrum[mirror(k)].conj());
            let h = (y + yc) * 0.5;
            let g = (y - yc) * Complex::new(0.0, -0.5);
            ((h + g) * 0.5, (h - g) * 0.5)
        })
        .collect();

    let scale = 1.0 / size as f64;
    let mut buf = spectrum; // reuse the allocation
    for start in (0..frames).step_by(block) {
        let len = block.min(frames - start);
        for (j, z) in buf.iter_mut().enumerate() {
            *z = if j < len {
                let frame = &x[(start + j) * channels..][..channels];
                Complex::new(frame[0], frame[channels - 1])
            } else {
                Complex::default()
            };
        }
        forward.process_with_scratch(&mut buf, &mut scratch);
        for k in 0..=size / 2 {
            let k2 = mirror(k);
            let (z1, z2) = (buf[k], buf[k2]);
            buf[k] = z1 * pq[k].0 + z2.conj() * pq[k].1;
            buf[k2] = z2 * pq[k2].0 + z1.conj() * pq[k2].1;
        }
        inverse.process_with_scratch(&mut buf, &mut scratch);
        let tail = &mut wet[2 * start..2 * (start + len + m - 1)];
        for (out, z) in tail.chunks_exact_mut(2).zip(&buf) {
            out[0] += z.re * scale;
            out[1] += z.im * scale;
        }
    }
    wet
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct O(n·m) convolution, the definition the FFT must reproduce.
    fn direct(x: &[f64], h: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0; x.len() + h.len() - 1];
        for (i, xi) in x.iter().enumerate() {
            for (j, hj) in h.iter().enumerate() {
                y[i + j] += xi * hj;
            }
        }
        y
    }

    /// One block, and blocks of 8 and 5 frames so that the overlap-add spans
    /// several blocks, for stereo input and for mono input feeding both channels.
    #[test]
    fn fft_convolution_equals_direct_convolution() {
        let l: Vec<f64> = (0..37).map(|i| ((i * 7 % 11) as f64 - 5.0) / 5.0).collect();
        let r: Vec<f64> = (0..37).map(|i| ((i * 3 % 13) as f64 - 6.0) / 6.0).collect();
        let x: Vec<f64> = l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect();
        let (h, g) = (
            [0.5, -0.25, 0.125, 1.0, 0.0, 0.3],
            [1.0, 0.2, -0.7, 0.1, 0.05, -0.4],
        );
        let (dl, dr, dm) = (direct(&l, &h), direct(&r, &g), direct(&l, &g));
        let matches = |wet: &[f64], left: &[f64], right: &[f64]| {
            wet.len() == 2 * left.len()
                && wet
                    .chunks_exact(2)
                    .zip(left.iter().zip(right))
                    .all(|(f, (a, b))| (f[0] - a).abs() < 1e-12 && (f[1] - b).abs() < 1e-12)
        };
        for block in [BLOCK, 8, 5] {
            let stereo = convolve_stereo(&x, 2, 37, &h, &g, block);
            assert!(matches(&stereo, &dl, &dr), "stereo, block {block}");
            let mono = convolve_stereo(&l, 1, 37, &h, &g, block);
            assert!(matches(&mono, &dl, &dm), "mono, block {block}");
        }
    }

    #[test]
    fn impulse_response_has_unit_energy_per_channel() {
        let [l, r] = ir_channels(0.05, 8000, 7).unwrap();
        assert_eq!(l.len(), 400);
        for ch in [l, r] {
            assert!((ch.iter().map(|v| v * v).sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
}
