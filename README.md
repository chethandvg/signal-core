# Signal core

**Oscillators, envelopes, noise, filters, reverb and WAV I/O in Rust for Python and WebAssembly, with Lean 4 proofs about the moving-average filter and aliasing.**

[![CI](https://github.com/chethandvg/signal-core/actions/workflows/ci.yml/badge.svg)](https://github.com/chethandvg/signal-core/actions/workflows/ci.yml)
[![Proofs](https://github.com/chethandvg/signal-core/actions/workflows/proofs.yml/badge.svg)](https://github.com/chethandvg/signal-core/actions/workflows/proofs.yml)
[![Licence](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.24038472.svg)](https://doi.org/10.5281/zenodo.24038472)
[![crates.io](https://img.shields.io/crates/v/signal-core)](https://crates.io/crates/signal-core)
[![PyPI](https://img.shields.io/pypi/v/audio-signal-core)](https://pypi.org/project/audio-signal-core/)
[![npm](https://img.shields.io/npm/v/@chethandvg/signal-core)](https://www.npmjs.com/package/@chethandvg/signal-core)

Part of **[Frequencies of Life](https://chethandvg.github.io/frequencies-of-life/)**, open code for the rhythms of life in which every claim says how it is known: proved, verified, tested, referenced or assumed.

## Claims and evidence

<!-- claims-table:start -->
| Claim | Level | Statement | Evidence |
|---|---|---|---|
| `signal:BOX-RESPONSE` | P | Averaging the last L samples of the sinusoid e^{iωn} gives the same sinusoid multiplied by H(ω) = (1/L)·Σ_{k<L} e^{-iωk}, so H is the moving average's frequency response. | [`SignalCore.movingAverage_sinusoid`](proofs/SignalCore/MovingAverage.lean) |
| `signal:BOX-DC-GAIN` | P | The moving average has DC gain 1: H(0) = 1 for every length L ≥ 1, so a constant passes unchanged. | [`SignalCore.boxResponse_zero`](proofs/SignalCore/MovingAverage.lean) |
| `signal:BOX-NULLS` | P | For every integer m not divisible by L, H(2πm/L) = 0: a moving average of L samples removes the frequencies m·sr/L completely (the terms are powers of an L-th root of unity ζ ≠ 1, and their geometric sum is 0). | [`SignalCore.boxResponse_null`](proofs/SignalCore/MovingAverage.lean) |
| `signal:BOX-GAIN-LE-ONE` | P | The moving average never amplifies: \|H(ω)\| ≤ 1 for every length L and every real ω. | [`SignalCore.norm_boxResponse_le_one`](proofs/SignalCore/MovingAverage.lean) |
| `signal:ALIASING` | P | Sampled at t = n/sr (sr ≠ 0), sin(2πft + φ) and sin(2π(f + k·sr)t + φ) give identical samples for all integers n and k. | [`SignalCore.aliasing`](proofs/SignalCore/Aliasing.lean) |
| `signal:SAMPLING-THEOREM` | R | A signal that contains no frequencies above B hertz is completely determined by its samples taken 2B times a second, so audio sampled at sr can represent every frequency below sr/2. | Shannon 1949, Proceedings of the IRE 37(1):10–21, 'Communication in the presence of noise' ([doi:10.1109/JRPROC.1949.232969](https://doi.org/10.1109/JRPROC.1949.232969)) |
| `signal:N-SAMPLES` | T | n_samples(dur, sr) is int(round(dur·sr)) with halves rounded to even, as lifesound.py (Python's round) computes it. | [`vectors/oscillators.json`](vectors/oscillators.json), [`src/lib.rs`](src/lib.rs) |
| `signal:OSC-MATCHES-REFERENCE` | T | osc, osc_sweep and additive accumulate phase as lifesound.py does (sample i has phase 2π·(f₀ + … + fᵢ)/sr + phase) and match it within 1e-12. | [`vectors/oscillators.json`](vectors/oscillators.json) |
| `signal:OSC-ALIASING-IN-CODE` | T | osc at f and at f + k·sr (0 ≤ f < 4000 Hz, \|k\| ≤ 3, sr = 8000) gives the same samples to within 1e-9 over 0.05 s (400 samples). The residue is floating-point rounding in the running phase sum, so it grows with duration and depends on f (whole-hertz frequencies, whose running sum is exact, show almost none): for the tested pairs (f, k) = (440 Hz, 1), (1234.567 Hz, 3), (3999.9 Hz, 3) and (3999.9 Hz, −3) it stays below 1e-7 over 1 s and below 1e-5 over 10 s (1.0e-8 and 2.4e-6 at f = 1234.567 Hz, k = 3). | [`tests/properties.rs`](tests/properties.rs), [`vectors/oscillators.json`](vectors/oscillators.json) |
| `signal:ENVELOPES-MATCH-REFERENCE` | T | adsr and fade match lifesound.py within 1e-12: numpy.linspace segments of int(t·sr) samples, an ADSR exactly n samples long, and fades applied to every channel of a frame. | [`vectors/envelopes.json`](vectors/envelopes.json), [`src/envelope.rs`](src/envelope.rs) |
| `signal:EXP-DECAY-60DB` | T | exp_decay falls by a factor of 1000 (60 dB) every t60 seconds, within 1e-12 relative; it uses ln 1000 where lifesound.py used the rounded 6.907755. | [`vectors/envelopes.json`](vectors/envelopes.json), [`tests/properties.rs`](tests/properties.rs), [`src/envelope.rs`](src/envelope.rs) |
| `signal:BOX-LOWPASS-MATCHES-REFERENCE` | T | box_lowpass and highpass match lifesound.py's cumulative-sum algorithm within 1e-12 (L = 2h + 1 with h = max(⌊⌊0.44·sr/cutoff⌋/2⌋, 1), edges padded with the end samples, channels filtered separately), and highpass + box_lowpass(3 passes) reconstructs the input. | [`vectors/filters.json`](vectors/filters.json), [`tests/properties.rs`](tests/properties.rs), [`src/filter.rs`](src/filter.rs) |
| `signal:BOX-NULLS-IN-CODE` | T | In the floating-point code, one pass of box_lowpass removes sinusoids at every whole multiple of box_first_null_hz = sr/L below sr to under 1e-9 away from the edges, keeps constants to 1e-12, and never raises the peak. | [`tests/properties.rs`](tests/properties.rs), [`vectors/filters.json`](vectors/filters.json) |
| `signal:RNG-REPRODUCIBLE` | T | SplitMix64 reproduces the reference stream (seed 0 starts 0xE220A8397B1DCDAF, 0x6E789E6AA1B965F4, 0x06C45D188009454F); white_noise and tpdf_noise match an independent Python port bit for bit and gaussian_noise within 1e-12, in Rust, Python and WebAssembly. | [`vectors/noise.json`](vectors/noise.json), [`tests/properties.rs`](tests/properties.rs), [`src/noise.rs`](src/noise.rs) |
| `signal:PINK-NOISE-MATCHES-REFERENCE` | T | pink_noise is lifesound.py's Voss–McCartney method driven by SplitMix64 and matches it within 1e-12; the result has zero mean, a peak just below 1, and more low-frequency power than white noise. | [`vectors/pink.json`](vectors/pink.json), [`tests/properties.rs`](tests/properties.rs) |
| `signal:REVERB-MATCHES-REFERENCE` | T | reverb matches the oracle's FFT convolution reverb (lifesound.py's, with the impulse response built from the crate's noise and ln 1000 in exp_decay) within 1e-12; its overlap-add FFT convolution equals direct convolution within 1e-12 for mono and stereo input, in one block and across several (blocks of 8 and 5 frames), a click through a fully wet reverb returns the impulse response, and each impulse-response channel has unit energy. | [`vectors/reverb.json`](vectors/reverb.json), [`tests/properties.rs`](tests/properties.rs), [`src/reverb.rs`](src/reverb.rs) |
| `signal:PAN-EQUAL-POWER` | T | pan matches lifesound.py's equal-power pan and keeps power: left² + right² = x² within 1e-15 for every position in [−1, 1]. | [`vectors/space.json`](vectors/space.json), [`tests/properties.rs`](tests/properties.rs) |
| `signal:MIX-INTO-MATCHES-REFERENCE` | T | mix_into adds gain·sig into a buffer from frame n_samples(start_s, sr), cut off at the buffer's end, as lifesound.py does, for mono and interleaved stereo. | [`vectors/space.json`](vectors/space.json) |
| `signal:WAV-BYTES-MATCH-REFERENCE` | T | write_wav writes the same 44-byte header (Python's wave module), TPDF dither formula, half-to-even rounding and clipping as lifesound.py's write_wav, with the dither drawn from SplitMix64 instead of numpy's PCG64: its bytes equal those of lifesound.py's write_wav with that generator swapped (the oracle), not those of files lifesound.py wrote before. | [`vectors/wav.json`](vectors/wav.json), [`src/wav.rs`](src/wav.rs) |
| `signal:WAV-ROUND-TRIP` | T | read_wav(write_wav(x)) returns the channels and sample rate exactly and every sample in [−1, 1] within 1.5/32767; read_wav agrees with Python's wave module and skips unknown chunks. | [`vectors/wav.json`](vectors/wav.json), [`tests/properties.rs`](tests/properties.rs), [`src/wav.rs`](src/wav.rs), [`bindings/python/tests/test_vectors.py`](bindings/python/tests/test_vectors.py) |
| `signal:INPUT-VALIDATION` | T | Every function rejects a zero or negative sample rate, negative or non-finite durations and parameters, buffers that are not whole frames, requests above MAX_SAMPLES samples and malformed WAV files; Rust returns SignalError, Python raises ValueError (OverflowError for a negative or too-large integer argument such as a count, sample rate or seed, TypeError for a non-integer one) and JavaScript throws an Error (also for a count, sample rate or seed that is not a whole number up to 2^53 − 1). | [`vectors/errors.json`](vectors/errors.json), [`tests/properties.rs`](tests/properties.rs), [`src/lib.rs`](src/lib.rs), [`src/wav.rs`](src/wav.rs) |
| `signal:IMPLEMENTATIONS-AGREE` | T | The Rust crate, the Python bindings and the WebAssembly bindings all reproduce every golden vector. Every expected output comes from the oracle (lifesound.py's code run with numpy, with SplitMix64 in place of numpy's generator and ln 1000 in exp_decay), never from the Rust output; the error cases in errors.json are the crate's own input rules, some of which lifesound.py accepted. | [`vectors/generate.py`](vectors/generate.py), [`tests/vectors.rs`](tests/vectors.rs), [`bindings/python/tests/test_vectors.py`](bindings/python/tests/test_vectors.py), [`bindings/wasm/tests/vectors.test.mjs`](bindings/wasm/tests/vectors.test.mjs) |
<!-- claims-table:end -->

Levels: **P** machine-checked proof (Lean 4) · **V** verified numerics · **T** tested · **R** referenced (DOI or PMID) · **M** model assumption.

## Use

A port of the DSP core of the project's earlier Python toolkit (`lifesound.py`): oscillators, envelopes, seeded noise, a zero-phase moving-average filter, convolution reverb, panning and 16-bit WAV files. Samples are `f64`; every function takes the sample rate `sr` (44 100 is the usual value, exported as `SR`). Mono signals are flat arrays; stereo is interleaved frames `[l0, r0, l1, r1, …]` with an explicit `channels` count. The same arguments always give the same samples: noise comes from a seeded SplitMix64 generator.

**Rust**

```toml
[dependencies]
signal-core = "0.1.1"
```

```rust
use signal_core::{adsr, box_lowpass, osc, pan, reverb, write_wav, SR};

// Half a second of A4 with an envelope, softened, panned a little left, in a small room.
let tone = osc(440.0, 0.5, SR, 0.0)?;
let env = adsr(tone.len(), SR, 0.01, 0.1, 0.7, 0.2)?;
let note: Vec<f64> = tone.iter().zip(&env).map(|(x, e)| 0.5 * x * e).collect();
let soft = box_lowpass(&note, 1, 3000.0, SR, 3)?;
let room = reverb(&pan(&soft, -0.3)?, 2, 1.2, 0.25, SR, 7)?;
std::fs::write("a4.wav", write_wav(&room, 2, SR, 3)?)?;
```

**Python** (wheels for the usual Linux, macOS and Windows platforms, listed in [bindings/python](bindings/python); signals come back as numpy arrays). On PyPI the project is named `audio-signal-core`: PyPI does not accept `signal-core`, because it is too similar to `signalcore`, an unrelated project. The module to import is `signal_core`.

```bash
pip install audio-signal-core
```

```python
import signal_core as sc

tone = sc.osc(440.0, 0.5)  # numpy.ndarray, float64, 22050 samples (sr=SR, phase=0.0)
sc.box_length(2000.0, 44100)  # 9: the box averages 9 samples
sc.box_first_null_hz(2000.0, 44100)  # 4900.0: 4900, 9800, ..., 39200 Hz are removed (to under 1e-9)
noise = sc.pink_noise(1.0, sc.SR, 1, 16)  # the same samples on every machine
wav = sc.write_wav(sc.pan(tone, 0.0), 2, sc.SR, 3)  # bytes
samples, channels, sr = sc.read_wav(wav)
sc.osc(440.0, 0.5, 0, 0.0)  # ValueError: sr must be at least 1 sample per second, got 0
```

**JavaScript / WebAssembly** (the browser build is shown; in Node, `require("@chethandvg/signal-core")` gives the same functions and needs no `init()`; more in [bindings/wasm](bindings/wasm))

```bash
npm install @chethandvg/signal-core
```

```js
import init, { osc, adsr, reverb, write_wav } from "@chethandvg/signal-core/web";

await init();
const tone = osc(440, 0.5, 44100, 0);                     // Float64Array
const env = adsr(tone.length, 44100, 0.01, 0.1, 0.7, 0.2);
const room = reverb(tone.map((v, i) => 0.5 * v * env[i]), 1, 1.2, 0.25, 44100, 7);
const wav = write_wav(room, 2, 44100, 3);                 // Uint8Array, ready for a Blob
```

Ten seconds of 44.1 kHz stereo (additive tone, pink noise, filters, a 2.5 s reverb and the WAV file) take about 0.2 s in Node; the WebAssembly test checks that this render finishes in under 10 s.

The functions are `n_samples`, `osc`, `osc_sweep`, `additive`, `adsr`, `exp_decay`, `fade`, `white_noise`, `tpdf_noise`, `gaussian_noise`, `pink_noise`, `box_length`, `box_first_null_hz`, `box_lowpass`, `highpass`, `impulse_response`, `reverb`, `pan`, `mix_into`, `write_wav` and `read_wav`, with the same names and positional arguments in all three languages (Rust also has the `SplitMix64` generator itself). Python adds `lifesound.py`'s argument names and defaults (`sr=SR`, `phase=0.0`, `partial_amps`, and so on), except in the six functions that take a channel count (`fade`, `box_lowpass`, `highpass`, `reverb`, `mix_into` and `write_wav`). There the channel count is an explicit argument after the signal, where `lifesound.py` read it from the array's shape, and every argument is required, so a call in `lifesound.py`'s order raises an error (`TypeError` for the missing argument) instead of reading another argument as the channel count. In JavaScript, counts, sample rates and seeds are numbers that must be whole and at most 2⁵³ − 1 (`Number.MAX_SAFE_INTEGER`), so larger seeds work only in Rust and Python. In Python and JavaScript, `mix_into` returns a new buffer instead of changing its argument, and `read_wav` returns `(samples, channels, sample_rate)`. Errors are `SignalError` in Rust, `ValueError` in Python (`OverflowError` for a negative or too-large integer argument, `TypeError` for a non-integer one) and `Error` in JavaScript.

### Differences from `lifesound.py`

- **Noise:** the noise comes from SplitMix64, not numpy's PCG64, so the random samples differ from the old toolkit's; the methods (and the order of draws) are the same.
- **`exp_decay`** uses ln 1000 = 6.907755278982137 where `lifesound.py` used 6.907755, so the decay is exactly 60 dB at `t60` (the old constant was 2.8 × 10⁻⁷ short).
- **Strict input:** invalid arguments are errors instead of numpy broadcasting or wrap-around, and empty signals give empty results where numpy raised an error.
- **Not ported here:** the triangle wave, per-sample partial amplitudes in `additive`, the instruments (they go to `synthesis-theory`), `rms_dbfs` and `normalize` (they go to `audio-safety-math`).

## How it is verified

- **Proofs:** the Lean 4 files in [`proofs/`](proofs) prove the five P-level claims about the moving average's frequency response `H(ω) = (1/L)·Σ_{k<L} e^{-iωk}` and about sampling: averaging a complex sinusoid multiplies it by `H(ω)`, `H(0) = 1`, `H(2πm/L) = 0` whenever `L` does not divide `m` (a geometric sum of roots of unity), `|H(ω)| ≤ 1`, and sinusoids `sr` hertz apart give identical samples. CI rebuilds the proofs with Mathlib, rejects `sorry`, and allows only the standard axioms (`propext`, `Classical.choice`, `Quot.sound`).
- **Referenced, not proved:** the sampling theorem (Shannon 1949) is cited as an R claim. Nothing here proves that sampling at `sr` captures everything below `sr / 2`.
- **Implementation:** one Rust implementation, compiled to Python (PyO3, numpy arrays) and WebAssembly. The same 108 golden vectors in [`vectors/`](vectors) are checked in all three; CI runs the Rust and Python checks on Linux and Windows and the WebAssembly checks on Linux. Their oracle, [`vectors/generate.py`](vectors/generate.py), runs the functions of `lifesound.py` with numpy, copied with two deliberate changes: a Python port of SplitMix64 replaces numpy's random generator, and `exp_decay` (which the reverb also uses) has ln 1000 in place of the rounded 6.907755. Nothing in it calls the Rust code. Every expected output comes from the oracle; the error cases in `errors.json` are the crate's own input rules. Property tests in [`tests/properties.rs`](tests/properties.rs) check the proved filter facts, aliasing, equal-power panning, the WAV round trip and NaN handling over many inputs.
- **What the proofs don't cover:** they are about exact complex numbers and infinite sequences. The code's filter is the centred version of the same average (`L = 2h + 1`, so `H` is multiplied by `e^{iωh}`, which changes neither `|H|` nor the nulls), it pads the edges with the end samples, it works in 64-bit floating point through running sums, and it may run several passes (response `H^p`). Those are tested: away from the edges one pass removes the null frequencies to below 1e-9. The mapping from a cutoff to `L` is a rule of thumb, not a theorem: one pass puts roughly −3 dB at the cutoff, and `p` passes (response `H^p`) put `p` times that in decibels, about −9 dB for the default three. `signal:BOX-NULLS` proves that the frequencies `m·sr/L` are removed, not the converse: that no other frequency is removed (so that `sr / L` is the lowest null) is true but not proved here. Oscillators, envelopes, noise, reverb, panning and WAV I/O are tested against the reference, not proved.

## Cite

If you use this work, please cite it. GitHub's **Cite this repository** button gives APA and BibTeX from [CITATION.cff](CITATION.cff).

## Licence

Code: Apache-2.0 ([LICENSE](LICENSE)). Copyright notices are in [NOTICE](NOTICE).
