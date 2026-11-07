// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Python bindings for `signal-core`. Every function keeps the Rust name and
//! argument order, so the golden vectors can call it by name. Most also take
//! `lifesound.py`'s argument names and defaults (`sr` defaults to `SR`, 44100).
//! The six that take a channel count (`fade`, `box_lowpass`, `highpass`,
//! `reverb`, `mix_into`, `write_wav`) have no defaults: the count sits where
//! `lifesound.py` had another argument, so a call in that order must raise an
//! error instead of reading that argument as the channel count. Signals
//! come back as float64 numpy arrays and are accepted as numpy arrays or any
//! sequence of numbers; invalid input raises `ValueError` (`OverflowError` for a
//! negative or too-large integer argument such as a count, sample rate or seed,
//! `TypeError` for a non-integer one).

use pyo3::prelude::*;

#[pymodule]
mod signal_core {
    use numpy::{AllowTypeChange, IntoPyArray, PyArray1, PyArrayLike1};
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;
    use pyo3::types::PyBytes;
    use signal_core_rs as imp;
    use std::borrow::Cow;

    /// A signal argument: a float64 numpy array, or anything numpy can convert to one.
    type Samples<'py> = PyArrayLike1<'py, f64, AllowTypeChange>;
    /// A signal result.
    type Array<'py> = Bound<'py, PyArray1<f64>>;

    fn ok<T>(r: imp::Result<T>) -> PyResult<T> {
        r.map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn array<'py>(py: Python<'py>, r: imp::Result<Vec<f64>>) -> PyResult<Array<'py>> {
        Ok(ok(r)?.into_pyarray(py))
    }

    /// The samples of `x`, borrowed when the array is contiguous.
    fn slice<'a>(x: &'a Samples<'_>) -> Cow<'a, [f64]> {
        x.as_slice()
            .map_or_else(|_| Cow::Owned(x.as_array().to_vec()), Cow::Borrowed)
    }

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add("__version__", env!("CARGO_PKG_VERSION"))?;
        m.add("SR", imp::SR)?;
        m.add("MAX_SAMPLES", imp::MAX_SAMPLES)
    }

    /// Number of samples in `dur` seconds: int(round(dur * sr)), halves to even.
    #[pyfunction]
    #[pyo3(signature = (dur, sr = imp::SR))]
    fn n_samples(dur: f64, sr: u32) -> PyResult<usize> {
        ok(imp::n_samples(dur, sr))
    }

    /// Sine wave of `freq` Hz for `dur` seconds; sample i is sin(2 pi freq (i + 1) / sr + phase).
    #[pyfunction]
    #[pyo3(signature = (freq, dur, sr = imp::SR, phase = 0.0))]
    fn osc(py: Python<'_>, freq: f64, dur: f64, sr: u32, phase: f64) -> PyResult<Array<'_>> {
        array(py, imp::osc(freq, dur, sr, phase))
    }

    /// Sine wave with instantaneous frequency `freqs[i]` Hz at sample i (phase integrated).
    #[pyfunction]
    #[pyo3(signature = (freqs, sr = imp::SR, phase = 0.0))]
    fn osc_sweep<'py>(
        py: Python<'py>,
        freqs: Samples<'py>,
        sr: u32,
        phase: f64,
    ) -> PyResult<Array<'py>> {
        array(py, imp::osc_sweep(&slice(&freqs), sr, phase))
    }

    /// Sum of sine partials partial_amps[k] * osc(f0 * ratios[k]); harmonics 1, 2, 3, ... by default.
    #[pyfunction]
    #[pyo3(signature = (f0, dur, partial_amps, sr = imp::SR, ratios = None))]
    fn additive<'py>(
        py: Python<'py>,
        f0: f64,
        dur: f64,
        partial_amps: Samples<'py>,
        sr: u32,
        ratios: Option<Samples<'py>>,
    ) -> PyResult<Array<'py>> {
        let ratios = ratios.as_ref().map(slice);
        array(
            py,
            imp::additive(f0, dur, &slice(&partial_amps), sr, ratios.as_deref()),
        )
    }

    /// Attack-decay-sustain-release envelope exactly `n` samples long.
    #[pyfunction]
    #[pyo3(signature = (n, sr = imp::SR, a = 0.01, d = 0.1, s = 0.7, r = 0.2))]
    fn adsr(
        py: Python<'_>,
        n: usize,
        sr: u32,
        a: f64,
        d: f64,
        s: f64,
        r: f64,
    ) -> PyResult<Array<'_>> {
        array(py, imp::adsr(n, sr, a, d, s, r))
    }

    /// Exponential decay of `n` samples, falling 60 dB every `t60` seconds.
    #[pyfunction]
    #[pyo3(signature = (n, t60, sr = imp::SR))]
    fn exp_decay(py: Python<'_>, n: usize, t60: f64, sr: u32) -> PyResult<Array<'_>> {
        array(py, imp::exp_decay(n, t60, sr))
    }

    /// Linear fade-in and fade-out (in seconds) of `x`, interleaved with `channels` channels.
    #[pyfunction]
    fn fade<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        fade_in: f64,
        fade_out: f64,
        sr: u32,
    ) -> PyResult<Array<'py>> {
        array(py, imp::fade(&slice(&x), channels, fade_in, fade_out, sr))
    }

    /// `n` samples of white noise, uniform in [-1, 1), from SplitMix64(seed).
    #[pyfunction]
    fn white_noise(py: Python<'_>, n: usize, seed: u64) -> PyResult<Array<'_>> {
        array(py, imp::white_noise(n, seed))
    }

    /// `n` samples of TPDF dither noise in (-1, 1) quantisation steps.
    #[pyfunction]
    fn tpdf_noise(py: Python<'_>, n: usize, seed: u64) -> PyResult<Array<'_>> {
        array(py, imp::tpdf_noise(n, seed))
    }

    /// `n` samples of standard Gaussian noise (Box-Muller on SplitMix64(seed)).
    #[pyfunction]
    fn gaussian_noise(py: Python<'_>, n: usize, seed: u64) -> PyResult<Array<'_>> {
        array(py, imp::gaussian_noise(n, seed))
    }

    /// Voss-McCartney pink noise of `dur` seconds, zero mean, peak just below 1.
    #[pyfunction]
    #[pyo3(signature = (dur, sr = imp::SR, seed = 1, rows = 16))]
    fn pink_noise(py: Python<'_>, dur: f64, sr: u32, seed: u64, rows: u32) -> PyResult<Array<'_>> {
        array(py, imp::pink_noise(dur, sr, seed, rows))
    }

    /// Length L = 2h + 1 of the box that box_lowpass uses for `cutoff_hz`.
    #[pyfunction]
    #[pyo3(signature = (cutoff_hz, sr = imp::SR))]
    fn box_length(cutoff_hz: f64, sr: u32) -> PyResult<usize> {
        ok(imp::box_length(cutoff_hz, sr))
    }

    /// The first null of one box pass: sr / L Hz.
    #[pyfunction]
    #[pyo3(signature = (cutoff_hz, sr = imp::SR))]
    fn box_first_null_hz(cutoff_hz: f64, sr: u32) -> PyResult<f64> {
        ok(imp::box_first_null_hz(cutoff_hz, sr))
    }

    /// Zero-phase low-pass: `passes` centred moving averages over each channel.
    #[pyfunction]
    fn box_lowpass<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        cutoff_hz: f64,
        sr: u32,
        passes: u32,
    ) -> PyResult<Array<'py>> {
        array(
            py,
            imp::box_lowpass(&slice(&x), channels, cutoff_hz, sr, passes),
        )
    }

    /// Zero-phase high-pass: x - box_lowpass(x, channels, cutoff_hz, sr, 3).
    #[pyfunction]
    fn highpass<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        cutoff_hz: f64,
        sr: u32,
    ) -> PyResult<Array<'py>> {
        array(py, imp::highpass(&slice(&x), channels, cutoff_hz, sr))
    }

    /// The stereo (interleaved) impulse response that reverb uses.
    #[pyfunction]
    #[pyo3(signature = (t60 = 2.5, sr = imp::SR, seed = 7))]
    fn impulse_response(py: Python<'_>, t60: f64, sr: u32, seed: u64) -> PyResult<Array<'_>> {
        array(py, imp::impulse_response(t60, sr, seed))
    }

    /// Convolution reverb of mono or stereo `x`: (1 - mix) * dry + mix * wet, stereo interleaved.
    #[pyfunction]
    fn reverb<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        t60: f64,
        mix: f64,
        sr: u32,
        seed: u64,
    ) -> PyResult<Array<'py>> {
        array(py, imp::reverb(&slice(&x), channels, t60, mix, sr, seed))
    }

    /// Equal-power pan of mono `x` to `position` in [-1, 1]; stereo interleaved.
    #[pyfunction]
    fn pan<'py>(py: Python<'py>, x: Samples<'py>, position: f64) -> PyResult<Array<'py>> {
        array(py, imp::pan(&slice(&x), position))
    }

    /// A copy of `buf` with gain * sig added from `start_s` seconds (cut off at the end).
    #[pyfunction]
    fn mix_into<'py>(
        py: Python<'py>,
        buf: Samples<'py>,
        sig: Samples<'py>,
        channels: usize,
        start_s: f64,
        gain: f64,
        sr: u32,
    ) -> PyResult<Array<'py>> {
        let mut out = slice(&buf).into_owned();
        ok(imp::mix_into(
            &mut out,
            &slice(&sig),
            channels,
            start_s,
            gain,
            sr,
        ))?;
        Ok(out.into_pyarray(py))
    }

    /// A 16-bit PCM WAV file (bytes) of `x`, with TPDF dither from `seed`.
    #[pyfunction]
    fn write_wav<'py>(
        py: Python<'py>,
        x: Samples<'py>,
        channels: usize,
        sr: u32,
        seed: u64,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let wav = ok(imp::write_wav(&slice(&x), channels, sr, seed))?;
        Ok(PyBytes::new(py, &wav))
    }

    /// Reads a 16-bit PCM WAV file (bytes, or a sequence of byte values):
    /// (samples, channels, sample_rate).
    #[pyfunction]
    fn read_wav<'py>(
        py: Python<'py>,
        data: &Bound<'py, PyAny>,
    ) -> PyResult<(Array<'py>, usize, u32)> {
        let wav = match data.cast::<PyBytes>() {
            Ok(bytes) => imp::read_wav(bytes.as_bytes()),
            Err(_) => imp::read_wav(&data.extract::<Vec<u8>>()?),
        };
        let wav = ok(wav)?;
        Ok((wav.samples.into_pyarray(py), wav.channels, wav.sample_rate))
    }
}
