# Changelog

All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-08

### Changed

- First release on the package registries: `signal-core` on [crates.io](https://crates.io/crates/signal-core), `audio-signal-core` on [PyPI](https://pypi.org/project/audio-signal-core/), and `@chethandvg/signal-core` on [npm](https://www.npmjs.com/package/@chethandvg/signal-core). No function and no result has changed since 0.1.0.
- The PyPI project is named `audio-signal-core` because PyPI does not accept `signal-core`: it is too similar to `signalcore`, an unrelated project. The Python module is still `signal_core`. If you installed 0.1.0 from GitHub, run `pip uninstall signal-core` before you install `audio-signal-core`: pip treats the two as different packages and does not replace one with the other, although both install the module `signal_core`.
- The Python package comes as wheels for Linux (x86-64 and arm64), macOS (Intel and Apple silicon) and Windows (x86-64), and as a source package. The wheels and the npm package now carry the LICENSE and NOTICE files.
- The npm package has two builds, each with TypeScript declarations: one for Node, ready as soon as it is loaded, and one for browsers under `/web`.
- The crates this one builds on (rhythm-units) now come from crates.io instead of GitHub tags, as version ranges: a build takes the newest 0.1 release of each.
- A release now runs the repository's whole ci and builds every package before it uploads anything: the crate is built from its packaged form, each wheel and the source package are installed alone and the Python tests run against them, and the npm package is installed alone and loaded. ci does the same on every push, with one wheel.

## [0.1.0] - 2026-11-07

### Added

- A Rust port of the DSP core of the earlier `lifesound.py` toolkit, with `SR = 44100` and `MAX_SAMPLES` (2²⁸).
- Oscillators: `osc` and `osc_sweep` (phase accumulated as in `lifesound.py`) and `additive`; `n_samples` (rounding halves to even, as Python does).
- Envelopes: `adsr`, `exp_decay` (exactly 60 dB per `t60`) and `fade`, for mono or interleaved multichannel signals.
- Deterministic noise: the `SplitMix64` generator, `white_noise`, `tpdf_noise`, `gaussian_noise` (Box–Muller) and Voss–McCartney `pink_noise`.
- Filters: the centred moving average `box_lowpass`, its complement `highpass`, `box_length` and `box_first_null_hz` (built on `rhythm_units::hz_from_period`).
- Space: `reverb` (overlap-add FFT convolution with `rustfft`, both channels in one complex FFT), its `impulse_response`, equal-power `pan` and `mix_into`.
- WAV: `write_wav` (16-bit PCM with TPDF dither: `lifesound.py`'s header, dither formula, rounding and clipping, with the dither drawn from SplitMix64) and `read_wav` (plain and extensible PCM, unknown chunks skipped).
- `SignalError` for invalid input.
- Python (PyO3, results as numpy arrays, `lifesound.py`'s argument names and defaults except in the six functions that take a channel count) and WebAssembly (`Float64Array`, `Uint8Array`) bindings with the same function names.
- Lean 4 proofs of five P-level claims: the moving average's response to a sinusoid, DC gain 1, its nulls at multiples of `sr / L`, gain at most 1, and aliasing; the sampling theorem cited (Shannon 1949).
- Golden vectors (108 cases) shared by Rust, Python and WebAssembly: 74 whose expected outputs come from `lifesound.py`'s code (with SplitMix64 noise and ln 1000 in `exp_decay`) and 34 invalid inputs, from the crate's own input rules, that must be rejected; and property tests.
