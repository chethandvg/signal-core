// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Property tests over many inputs, for what single golden vectors cannot show:
//! the proved filter facts in the floating-point code, aliasing, power and
//! round-trip invariants, NaN and infinity (which JSON cannot hold).

use proptest::prelude::*;
use signal_core::*;
use std::f64::consts::TAU;

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// `n` samples of a sinusoid at `hz`, starting at `phase`.
fn sinusoid(hz: f64, sr: u32, phase: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| (TAU * hz * i as f64 / f64::from(sr) + phase).sin())
        .collect()
}

/// signal:BOX-NULLS-IN-CODE: the proved nulls, in the code. Every whole multiple
/// of sr / L below sr is removed by one pass, away from the padded edges.
#[test]
fn one_pass_removes_every_multiple_of_the_first_null() {
    for (cutoff, sr) in [
        (6000.0, 44_100),
        (2000.0, 44_100),
        (440.0, 8000),
        (100.0, 44_100),
    ] {
        let (len, first) = (
            box_length(cutoff, sr).unwrap(),
            box_first_null_hz(cutoff, sr).unwrap(),
        );
        let h = len / 2;
        for m in 1..len {
            let x = sinusoid(m as f64 * first, sr, 0.3, 4 * len + 200);
            let y = box_lowpass(&x, 1, cutoff, sr, 1).unwrap();
            let interior = peak(&y[h..y.len() - h]);
            assert!(interior < 1e-9, "L = {len}, m = {m}: {interior:e}");
        }
    }
}

proptest! {
    /// signal:BOX-NULLS-IN-CODE: DC gain 1 (a constant passes unchanged, edges included).
    #[test]
    fn constants_pass_unchanged(c in -1e3..1e3f64, n in 1usize..300, cutoff in 50.0..20_000.0f64, passes in 1u32..5) {
        let y = box_lowpass(&vec![c; n], 1, cutoff, 44_100, passes).unwrap();
        prop_assert!(y.iter().all(|v| (v - c).abs() <= 1e-12 * c.abs().max(1.0)));
    }

    /// signal:BOX-NULLS-IN-CODE: gain at most 1, so the peak never grows.
    #[test]
    fn the_peak_never_grows(x in prop::collection::vec(-1.0..1.0f64, 1..400), cutoff in 50.0..20_000.0f64, passes in 1u32..4) {
        let y = box_lowpass(&x, 1, cutoff, 44_100, passes).unwrap();
        prop_assert!(peak(&y) <= peak(&x) + 1e-12);
    }

    /// signal:BOX-LOWPASS-MATCHES-REFERENCE: high-pass and low-pass add up to the input.
    #[test]
    fn highpass_is_the_complement(x in prop::collection::vec(-1.0..1.0f64, 1..300), cutoff in 5.0..5000.0f64) {
        let (lo, hi) = (box_lowpass(&x, 1, cutoff, 8000, 3).unwrap(), highpass(&x, 1, cutoff, 8000).unwrap());
        prop_assert!(x.iter().zip(lo.iter().zip(&hi)).all(|(v, (l, h))| (l + h - v).abs() < 1e-12));
    }

    /// signal:OSC-ALIASING-IN-CODE: f and f + k·sr give the same samples.
    #[test]
    fn frequencies_a_sample_rate_apart_alias(f in 0.0..4000.0f64, k in -3i32..=3, phase in -3.0..3.0f64) {
        let sr = 8000;
        let base = osc(f, 0.05, sr, phase).unwrap();
        let alias = osc(f + f64::from(k) * f64::from(sr), 0.05, sr, phase).unwrap();
        prop_assert!(base.iter().zip(&alias).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    /// signal:PAN-EQUAL-POWER: left² + right² = x².
    #[test]
    fn panning_keeps_power(x in prop::collection::vec(-1.0..1.0f64, 1..100), position in -1.0..=1.0f64) {
        let stereo = pan(&x, position).unwrap();
        for (v, lr) in x.iter().zip(stereo.chunks_exact(2)) {
            prop_assert!((lr[0] * lr[0] + lr[1] * lr[1] - v * v).abs() <= 1e-15);
        }
    }

    /// signal:WAV-ROUND-TRIP: reading back what was written loses at most 1.5 steps of 1/32767.
    #[test]
    fn wav_round_trip(frames in prop::collection::vec(-1.0..=1.0f64, 0..200), stereo: bool, sr in 1u32..200_000, seed: u64) {
        let channels = if stereo { 2 } else { 1 };
        let x = &frames[..frames.len() / channels * channels];
        let wav = read_wav(&write_wav(x, channels, sr, seed).unwrap()).unwrap();
        prop_assert_eq!((wav.channels, wav.sample_rate, wav.samples.len()), (channels, sr, x.len()));
        prop_assert!(x.iter().zip(&wav.samples).all(|(a, b)| (a - b).abs() <= 1.5 / 32767.0));
    }

    /// signal:RNG-REPRODUCIBLE: a seed fixes the stream; the ranges are as documented.
    #[test]
    fn noise_is_reproducible_and_in_range(n in 0usize..500, seed: u64) {
        let white = white_noise(n, seed).unwrap();
        prop_assert_eq!(&white, &white_noise(n, seed).unwrap());
        prop_assert!(white.iter().all(|v| (-1.0..1.0).contains(v)));
        prop_assert!(tpdf_noise(n, seed).unwrap().iter().all(|v| v.abs() < 1.0));
        prop_assert_eq!(gaussian_noise(n, seed).unwrap(), gaussian_noise(n, seed).unwrap());
    }

    /// signal:EXP-DECAY-60DB: a factor of 1000 every t60 seconds.
    #[test]
    fn exp_decay_drops_60_db_per_t60(t60_samples in 1usize..500, sr in 100u32..96_000) {
        let t60 = t60_samples as f64 / f64::from(sr);
        let env = exp_decay(3 * t60_samples + 1, t60, sr).unwrap();
        for k in 1..=3 {
            let want = 1000f64.powi(-k);
            let got = env[k as usize * t60_samples];
            prop_assert!((got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
        }
    }
}

/// signal:OSC-ALIASING-IN-CODE: over longer sounds the rounding in the running
/// phase sum builds up, so the agreement loosens with duration: below 1e-7 over
/// 1 s and below 1e-5 over 10 s.
#[test]
fn aliasing_residue_grows_with_duration() {
    let sr = 8000;
    for (f, k) in [(440.0, 1.0), (1234.567, 3.0), (3999.9, 3.0), (3999.9, -3.0)] {
        for (dur, bound) in [(1.0, 1e-7), (10.0, 1e-5)] {
            let base = osc(f, dur, sr, 0.3).unwrap();
            let alias = osc(f + k * f64::from(sr), dur, sr, 0.3).unwrap();
            let diff: Vec<f64> = base.iter().zip(&alias).map(|(a, b)| a - b).collect();
            assert!(
                peak(&diff) < bound,
                "f = {f}, k = {k}, {dur} s: {:e}",
                peak(&diff)
            );
        }
    }
}

/// signal:RNG-REPRODUCIBLE: the reference outputs of SplitMix64 for seed 0.
#[test]
fn splitmix64_matches_the_reference_stream() {
    let mut rng = SplitMix64::new(0);
    let got: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
    assert_eq!(
        got,
        [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F
        ]
    );
    let g = gaussian_noise(100_000, 9).unwrap();
    let mean = g.iter().sum::<f64>() / g.len() as f64;
    let var = g.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / g.len() as f64;
    assert!(
        mean.abs() < 0.01 && (var - 1.0).abs() < 0.02,
        "{mean} {var}"
    );
}

/// signal:PINK-NOISE-MATCHES-REFERENCE: zero mean, peak just below 1, and tilted
/// towards low frequencies: far more of its power lies below 200 Hz than white noise's.
#[test]
fn pink_noise_is_centred_scaled_and_tilted() {
    let x = pink_noise(2.0, 8000, 1, 16).unwrap();
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    assert!(mean.abs() < 1e-12 && (peak(&x) - 1.0).abs() < 1e-9);
    let low = box_lowpass(&x, 1, 200.0, 8000, 3).unwrap();
    let power = |v: &[f64]| v.iter().map(|s| s * s).sum::<f64>();
    let white = white_noise(x.len(), 1).unwrap();
    let white_low = box_lowpass(&white, 1, 200.0, 8000, 3).unwrap();
    assert!(power(&low) / power(&x) > 10.0 * power(&white_low) / power(&white));
}

/// signal:REVERB-MATCHES-REFERENCE: a click through a fully wet reverb is the
/// impulse response, and a dry mix is the input padded with silence.
#[test]
fn reverb_of_a_click_is_the_impulse_response() {
    let ir = impulse_response(0.05, 8000, 7).unwrap();
    let wet = reverb(&[1.0], 1, 0.05, 1.0, 8000, 7).unwrap();
    assert_eq!(wet.len(), ir.len());
    assert!(wet.iter().zip(&ir).all(|(a, b)| (a - b).abs() < 1e-12));
    let x = [0.5, -0.25, 0.125, 0.0, 1.0, -1.0];
    let stereo: Vec<f64> = x.iter().flat_map(|v| [*v, -v]).collect();
    let dry = reverb(&stereo, 2, 0.05, 0.0, 8000, 7).unwrap();
    assert_eq!(&dry[..stereo.len()], &stereo[..]);
    assert!(dry[stereo.len()..].iter().all(|v| *v == 0.0));
}

/// Empty input gives empty output (where `lifesound.py` raised an error).
#[test]
fn empty_signals_stay_empty() {
    assert!(box_lowpass(&[], 1, 1000.0, 8000, 3).unwrap().is_empty());
    assert!(highpass(&[], 2, 1000.0, 8000).unwrap().is_empty());
    assert!(pink_noise(0.0, 44_100, 1, 16).unwrap().is_empty());
    assert_eq!(write_wav(&[], 1, 44_100, 3).unwrap().len(), 44);
}

/// signal:INPUT-VALIDATION: NaN and infinity, which JSON vectors cannot hold.
#[test]
fn rejects_nan_and_infinity_everywhere() {
    let x = [0.1, 0.2];
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(n_samples(bad, SR).is_err());
        assert!(osc(bad, 0.01, SR, 0.0).is_err() && osc(440.0, 0.01, SR, bad).is_err());
        assert!(osc_sweep(&[440.0, bad], SR, 0.0).is_err());
        assert!(additive(bad, 0.01, &[1.0], SR, None).is_err());
        assert!(additive(220.0, 0.01, &[bad], SR, None).is_err());
        assert!(adsr(10, SR, 0.0, 0.0, bad, 0.0).is_err());
        assert!(exp_decay(10, bad, SR).is_err());
        assert!(fade(&x, 1, bad, 0.0, SR).is_err());
        assert!(pink_noise(bad, SR, 1, 16).is_err());
        assert!(box_lowpass(&x, 1, bad, SR, 1).is_err());
        assert!(
            reverb(&x, 1, bad, 0.2, SR, 7).is_err() && reverb(&x, 1, 0.01, bad, SR, 7).is_err()
        );
        assert!(pan(&x, bad).is_err());
        assert!(mix_into(&mut [0.0; 2], &x, 1, bad, 1.0, SR).is_err());
        assert!(mix_into(&mut [0.0; 2], &x, 1, 0.0, bad, SR).is_err());
        assert!(write_wav(&[0.0, bad], 1, SR, 3).is_err());
    }
    let e = write_wav(&[0.0, f64::NAN], 1, SR, 3).unwrap_err();
    assert_eq!(e.to_string(), "x must be finite in every sample, got NaN");
}
