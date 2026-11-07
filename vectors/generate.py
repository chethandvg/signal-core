# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
"""Write the golden vectors for signal-core from the reference implementation.

The oracle is the DSP core of the project's earlier Python toolkit,
`lifesound.py`. Its functions are copied below unchanged, with two deliberate
differences, both documented in the README:

* randomness comes from `SplitMix64`, a pure-Python port of the crate's
  generator that offers the two `numpy.random.Generator` methods lifesound.py
  calls (`uniform` and `standard_normal`), so the copied code runs as written;
* `exp_decay` uses ln(1000) = 6.907755278982137 where lifesound.py had 6.907755.

The `api_*` adapters turn the crate's flat, interleaved arguments into the
(n, channels) arrays lifesound.py works on and flatten the results again.
Nothing here calls the Rust code. Run with numpy installed:

    python vectors/generate.py
"""

from __future__ import annotations

import io
import json
import math
import wave
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SR = 44100
EXACT = {"rel": 0, "abs": 0}
CLOSE = {"rel": 1e-12, "abs": 1e-12}


def write(name: str, description: str, cases: list[dict], tolerance: dict = CLOSE) -> None:
    doc = {"schema": "golden-vectors@1", "description": description, "tolerance": tolerance, "cases": cases}
    (HERE / f"{name}.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


# The crate's random number generator, ported ------------------------------------

MASK = (1 << 64) - 1
GAMMA = 0x9E3779B97F4A7C15


class SplitMix64:
    """SplitMix64 (Steele, Lea and Flood 2014), with numpy Generator-style methods."""

    def __init__(self, seed: int) -> None:
        self.state = seed & MASK

    def next_u64(self) -> int:
        self.state = (self.state + GAMMA) & MASK
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
        return z ^ (z >> 31)

    def random(self) -> float:
        return (self.next_u64() >> 11) * 2.0**-53  # exact: 53 bits times a power of two

    def uniform(self, low: float, high: float, size) -> np.ndarray:
        shape = (size,) if isinstance(size, int) else tuple(size)
        count = math.prod(shape)
        return np.array([low + (high - low) * self.random() for _ in range(count)], dtype=float).reshape(shape)

    def standard_normal(self, size: int) -> np.ndarray:
        """Box-Muller pairs (r cos 2 pi u2, r sin 2 pi u2), r = sqrt(-2 ln u1), u1 = 1 - random()."""
        out: list[float] = []
        while len(out) < size:
            u1, u2 = 1.0 - self.random(), self.random()
            r, t = math.sqrt(-2.0 * math.log(u1)), math.tau * u2
            out += [r * math.cos(t), r * math.sin(t)]
        return np.array(out[:size], dtype=float)


class _Random:
    """Stands in for `np.random` inside the copied lifesound.py code."""

    default_rng = SplitMix64


rng_module = _Random()


# The reference implementation: lifesound.py ------------------------------------


def n_samples(dur: float, sr: int = SR) -> int:
    return int(round(dur * sr))  # noqa: RUF046 - copied unchanged


def osc(freq, dur: float, sr: int = SR, phase: float = 0.0, shape: str = "sine") -> np.ndarray:
    n = n_samples(dur, sr)
    f = np.broadcast_to(np.asarray(freq, dtype=float), (n,))
    ph = 2 * np.pi * np.cumsum(f) / sr + phase
    if shape == "sine":
        return np.sin(ph)
    if shape == "triangle":
        return 2 / np.pi * np.arcsin(np.sin(ph))
    raise ValueError(shape)


def additive(f0, dur: float, partial_amps, sr: int = SR, ratios=None) -> np.ndarray:
    ratios = ratios if ratios is not None else np.arange(1, len(partial_amps) + 1)
    out = np.zeros(n_samples(dur, sr))
    for r, a in zip(ratios, partial_amps):
        out += np.asarray(a) * osc(np.asarray(f0) * r, dur, sr)
    return out


def adsr(n: int, sr: int = SR, a=0.01, d=0.1, s=0.7, r=0.2) -> np.ndarray:
    na, nd, nr = int(a * sr), int(d * sr), int(r * sr)
    ns = max(n - na - nd - nr, 0)
    env = np.concatenate(
        [
            np.linspace(0, 1, na, endpoint=False),
            np.linspace(1, s, nd, endpoint=False),
            np.full(ns, s),
            np.linspace(s, 0, nr),
        ]
    )
    return np.pad(env, (0, max(n - len(env), 0)))[:n]


def exp_decay(n: int, t60: float, sr: int = SR) -> np.ndarray:
    return np.exp(-math.log(1000) * np.arange(n) / (sr * t60))  # lifesound.py: 6.907755


def fade(x: np.ndarray, fade_in: float = 0.05, fade_out: float = 0.05, sr: int = SR) -> np.ndarray:
    y = x.copy()
    ni, no = int(fade_in * sr), int(fade_out * sr)
    if ni:
        y[:ni] *= np.linspace(0, 1, ni)[:, None] if y.ndim == 2 else np.linspace(0, 1, ni)
    if no:
        y[-no:] *= np.linspace(1, 0, no)[:, None] if y.ndim == 2 else np.linspace(1, 0, no)
    return y


def pink_noise(dur: float, sr: int = SR, seed: int = 1, rows: int = 16) -> np.ndarray:
    rng = rng_module.default_rng(seed)
    n = n_samples(dur, sr)
    out = rng.uniform(-1, 1, n)
    for k in range(1, rows):
        hold = 2**k
        vals = rng.uniform(-1, 1, n // hold + 2)
        out += np.repeat(vals, hold)[:n]
    out -= out.mean()
    return out / (np.max(np.abs(out)) + 1e-12)


def box_lowpass(x: np.ndarray, cutoff_hz: float, sr: int = SR, passes: int = 3) -> np.ndarray:
    h = max(int(0.44 * sr / cutoff_hz) // 2, 1)
    L = 2 * h + 1
    y = x.astype(float)
    for _ in range(passes):
        padded = np.pad(y, [(h + 1, h)] + [(0, 0)] * (y.ndim - 1), mode="edge")
        c = np.cumsum(padded, axis=0)
        y = (c[L:] - c[:-L]) / L
    return y


def highpass(x: np.ndarray, cutoff_hz: float = 12.0, sr: int = SR) -> np.ndarray:
    return x - box_lowpass(x, cutoff_hz, sr)


def reverb_ir(t60: float, sr: int, seed: int) -> np.ndarray:
    """The first lines of lifesound.reverb: its synthetic stereo impulse response, (n_ir, 2)."""
    rng = rng_module.default_rng(seed)
    n_ir = n_samples(t60, sr)
    env = exp_decay(n_ir, t60, sr)
    ir = np.stack([box_lowpass(rng.standard_normal(n_ir), 6000, sr, 1) * env for _ in range(2)], axis=1)
    ir /= np.sqrt(np.sum(ir**2, axis=0, keepdims=True))
    return ir


def reverb(
    x: np.ndarray, t60: float = 2.5, mix: float = 0.25, sr: int = SR, seed: int = 7, block: int = 2**17
) -> np.ndarray:
    if x.ndim == 1:
        x = x[:, None]
    if x.shape[1] == 1:
        x = np.repeat(x, 2, axis=1)
    ir = reverb_ir(t60, sr, seed)
    n_ir = len(ir)
    nfft = 1
    while nfft < block + n_ir - 1:
        nfft *= 2
    IR = np.fft.rfft(ir, nfft, axis=0)
    wet = np.zeros((len(x) + n_ir - 1, 2))
    for start in range(0, len(x), block):
        seg = x[start : start + block]
        Y = np.fft.irfft(np.fft.rfft(seg, nfft, axis=0) * IR, nfft, axis=0)
        m = len(seg) + n_ir - 1
        wet[start : start + m] += Y[:m]
    dry = np.vstack([x, np.zeros((n_ir - 1, 2))])
    return (1 - mix) * dry + mix * wet


def pan(x: np.ndarray, position: float) -> np.ndarray:
    a = (position + 1) * np.pi / 4
    return np.stack([x * np.cos(a), x * np.sin(a)], axis=1)


def mix_into(buf: np.ndarray, sig: np.ndarray, start_s: float, gain: float = 1.0, sr: int = SR) -> None:
    i = n_samples(start_s, sr)
    if i >= len(buf):
        return
    m = min(len(sig), len(buf) - i)
    buf[i : i + m] += gain * sig[:m]


def write_wav(path, x: np.ndarray, sr: int = SR, seed: int = 3) -> None:
    x = np.asarray(x, dtype=float)
    if x.ndim == 1:
        x = x[:, None]
    rng = rng_module.default_rng(seed)
    dither = (rng.uniform(-0.5, 0.5, x.shape) + rng.uniform(-0.5, 0.5, x.shape)) / 32768
    pcm = np.clip(np.round((x + dither) * 32767), -32768, 32767).astype("<i2")
    with wave.open(path, "wb") as w:
        w.setnchannels(x.shape[1])
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())


# Adapters from the crate's API to the reference ---------------------------------


def frames(x: list, channels: int) -> np.ndarray:
    a = np.asarray(x, dtype=float)
    return a if channels == 1 else a.reshape(-1, channels)


def flat(a: np.ndarray) -> list:
    return np.asarray(a, dtype=float).reshape(-1).tolist()


def api_box_length(cutoff_hz, sr):
    return 2 * max(int(0.44 * sr / cutoff_hz) // 2, 1) + 1


def api_tpdf_noise(n, seed):
    """lifesound.write_wav's dither, before the division by 32768: two arrays of uniform draws."""
    rng = SplitMix64(seed)
    return (rng.uniform(-0.5, 0.5, n) + rng.uniform(-0.5, 0.5, n)).tolist()


def api_mix_into(buf, sig, channels, start_s, gain, sr):
    b = frames(buf, channels).copy()
    mix_into(b, frames(sig, channels), start_s, gain, sr)
    return flat(b)


def api_write_wav(x, channels, sr, seed):
    f = io.BytesIO()
    write_wav(f, frames(x, channels), sr, seed)
    return list(f.getvalue())


def api_read_wav(data):
    """An independent reader: Python's wave module."""
    with wave.open(io.BytesIO(bytes(data)), "rb") as w:
        assert w.getsampwidth() == 2
        pcm = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2")
        return [(pcm / 32767).tolist(), w.getnchannels(), w.getframerate()]


ORACLE = {
    "n_samples": n_samples,
    "osc": lambda freq, dur, sr, phase: osc(freq, dur, sr, phase).tolist(),
    "osc_sweep": lambda freqs, sr, phase: osc(np.asarray(freqs, dtype=float), len(freqs) / sr, sr, phase).tolist(),
    "additive": lambda f0, dur, amps, sr, ratios: additive(f0, dur, amps, sr, ratios).tolist(),
    "adsr": lambda n, sr, a, d, s, r: adsr(n, sr, a, d, s, r).tolist(),
    "exp_decay": lambda n, t60, sr: exp_decay(n, t60, sr).tolist(),
    "fade": lambda x, ch, fade_in, fade_out, sr: flat(fade(frames(x, ch), fade_in, fade_out, sr)),
    "white_noise": lambda n, seed: SplitMix64(seed).uniform(-1, 1, n).tolist(),
    "tpdf_noise": api_tpdf_noise,
    "gaussian_noise": lambda n, seed: SplitMix64(seed).standard_normal(n).tolist(),
    "pink_noise": lambda dur, sr, seed, rows: pink_noise(dur, sr, seed, rows).tolist(),
    "box_length": api_box_length,
    "box_first_null_hz": lambda cutoff_hz, sr: sr / api_box_length(cutoff_hz, sr),
    "box_lowpass": lambda x, ch, cutoff_hz, sr, passes: flat(box_lowpass(frames(x, ch), cutoff_hz, sr, passes)),
    "highpass": lambda x, ch, cutoff_hz, sr: flat(highpass(frames(x, ch), cutoff_hz, sr)),
    "impulse_response": lambda t60, sr, seed: flat(reverb_ir(t60, sr, seed)),
    "reverb": lambda x, ch, t60, mix, sr, seed: flat(reverb(frames(x, ch), t60, mix, sr, seed)),
    "pan": lambda x, position: flat(pan(np.asarray(x, dtype=float), position)),
    "mix_into": api_mix_into,
    "write_wav": api_write_wav,
    "read_wav": api_read_wav,
}


def case(claim: str, fn: str, *args, note: str | None = None, tolerance: dict | None = None) -> dict:
    """A case whose expected value comes from the oracle."""
    c = {"claim": claim, "fn": fn, "args": list(args), "expected": ORACLE[fn](*args)}
    if tolerance is not None:
        c["tolerance"] = tolerance
    if note:
        c["note"] = note
    return c


def error(fn: str, *args, note: str) -> dict:
    return {"claim": "signal:INPUT-VALIDATION", "fn": fn, "args": list(args), "error": True, "note": note}


# Inputs ---------------------------------------------------------------------------


def ramp(n: int, scale: float = 1.0) -> list[float]:
    """A deterministic, irregular test signal: sin(1.3 i) + 0.3 cos(0.37 i^2), times `scale`."""
    return [scale * (math.sin(1.3 * i) + 0.3 * math.cos(0.37 * i * i)) for i in range(n)]


STEREO = [v for i in range(10) for v in (math.sin(0.9 * i), 0.5 - 0.1 * i)]


# The cases ------------------------------------------------------------------------


def oscillators() -> list[dict]:
    o, alias = "signal:OSC-MATCHES-REFERENCE", "signal:OSC-ALIASING-IN-CODE"
    sweep = np.linspace(200.0, 2000.0, 20).tolist()
    return [
        case("signal:N-SAMPLES", "n_samples", 0.5, 44100),
        case("signal:N-SAMPLES", "n_samples", 1 / 3, 44100),
        case("signal:N-SAMPLES", "n_samples", 2.5, 1, note="halves round to even: 2.5 -> 2"),
        case("signal:N-SAMPLES", "n_samples", 3.5, 1, note="halves round to even: 3.5 -> 4"),
        case("signal:N-SAMPLES", "n_samples", 0.0, 8000),
        case(o, "osc", 440.0, 0.0005, 44100, 0.0, note="22 samples of A4; sample i is sin(2 pi f (i + 1) / sr)"),
        case(o, "osc", 1000.0, 0.001, 8000, 0.5),
        case(o, "osc", -250.0, 0.001, 8000, 0.0, note="a negative frequency runs the phase backwards"),
        case(o, "osc", 0.0, 0.0005, 44100, 1.0, note="0 Hz: the constant sin(phase)"),
        case(o, "osc", 261.6255653005986, 0.0004, 44100, 0.0, note="middle C; 17.64 samples round to 18"),
        case(o, "osc", 440.0, 0.0, 44100, 0.0, note="zero duration: no samples"),
        case(o, "osc_sweep", [100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0], 44100, 0.0),
        case(o, "osc_sweep", sweep, 8000, 0.25, note="a linear sweep from 200 to 2000 Hz"),
        case(
            o,
            "additive",
            220.0,
            0.0005,
            [1.0, 0.25, 0.08, 0.03],
            44100,
            None,
            note="harmonics 1-4 with lifesound.soft_voice's amplitudes",
        ),
        case(
            o,
            "additive",
            110.0,
            0.001,
            [1.0, 0.55, 0.3025],
            22050,
            [1.0, 2.756, 5.404],
            note="the first free-bar mode ratios of lifesound.modal_chime",
        ),
        case(alias, "osc", 8440.0, 0.001, 8000, 0.0, note="8440 Hz sampled at 8 kHz: the samples of 440 Hz"),
        case(alias, "osc", 440.0, 0.001, 8000, 0.0),
    ]


def envelopes() -> list[dict]:
    e = "signal:ENVELOPES-MATCH-REFERENCE"
    return [
        case(e, "adsr", 40, 1000, 0.005, 0.01, 0.7, 0.01, note="5 attack, 10 decay, 15 sustain, 10 release"),
        case(e, "adsr", 20, 1000, 0.01, 0.01, 0.5, 0.01, note="segments add up to 30 > n: cut off at 20"),
        case(e, "adsr", 30, 1000, 0.0, 0.0, 1.0, 0.0, note="all sustain"),
        case(e, "adsr", 12, 1000, 0.003, 0.0, 0.8, 0.001, note="a one-sample release is the sustain level"),
        case(e, "adsr", 0, 44100, 0.01, 0.1, 0.7, 0.2),
        case(e, "adsr", 16, 1000, 0.0029, 0.0041, 0.6, 0.0049, note="segment lengths truncate: 2, 4 and 4"),
        case("signal:EXP-DECAY-60DB", "exp_decay", 11, 0.01, 1000, note="exactly 1e-3 (-60 dB) at i = 10"),
        case("signal:EXP-DECAY-60DB", "exp_decay", 8, 2.5, 44100),
        case(e, "fade", [1.0] * 12, 1, 0.004, 0.003, 1000, note="4-sample fade-in, 3-sample fade-out"),
        case(e, "fade", STEREO[:16], 2, 0.003, 0.003, 1000, note="stereo: both channels of a frame get one gain"),
        case(e, "fade", [0.5] * 5, 1, 0.005, 0.005, 1000, note="fades overlapping over the whole signal"),
        case(e, "fade", ramp(8), 1, 0.0029, 0.0, 1000, note="int(2.9) = 2 frames"),
    ]


def filters() -> list[dict]:
    b, nulls = "signal:BOX-LOWPASS-MATCHES-REFERENCE", "signal:BOX-NULLS-IN-CODE"
    impulse = [0.0] * 7 + [1.0] + [0.0] * 8
    return [
        case(b, "box_length", 6000.0, 44100, note="int(3.23) // 2 = 1, so L = 3"),
        case(b, "box_length", 2000.0, 44100),
        case(b, "box_length", 12.0, 44100, note="the 12 Hz high-pass of lifesound.normalize"),
        case(b, "box_length", 1e6, 44100, note="h is at least 1"),
        case(nulls, "box_first_null_hz", 2000.0, 44100, note="44100 / 9 = 4900 Hz"),
        case(nulls, "box_first_null_hz", 12.0, 44100),
        case(b, "box_lowpass", impulse, 1, 2000.0, 44100, 1, note="the impulse response: 9 samples of 1/9"),
        case(b, "box_lowpass", impulse, 1, 2000.0, 44100, 3, note="three passes: a smoother, wider bump"),
        case(b, "box_lowpass", ramp(24), 1, 3000.0, 44100, 3),
        case(b, "box_lowpass", ramp(24), 1, 3000.0, 44100, 0, note="no passes: unchanged"),
        case(b, "box_lowpass", STEREO, 2, 1000.0, 8000, 2),
        case(b, "box_lowpass", [0.3, -0.2, 0.9], 1, 100.0, 44100, 3, note="a box (L = 195) far longer than x"),
        case(b, "highpass", [v + 0.4 for v in ramp(24)], 1, 2000.0, 44100, note="DC offset 0.4 removed"),
        case(b, "highpass", STEREO, 2, 500.0, 8000),
    ]


def noise() -> list[dict]:
    rng = "signal:RNG-REPRODUCIBLE"
    return [
        case(rng, "white_noise", 8, 0),
        case(rng, "white_noise", 8, 42),
        case(rng, "white_noise", 5, 2**53 - 1, note="the largest seed JavaScript can pass exactly"),
        case(rng, "white_noise", 0, 5),
        case(rng, "tpdf_noise", 8, 3, note="first 8 draws plus the next 8, each uniform in [-0.5, 0.5)"),
        case(rng, "gaussian_noise", 7, 1, tolerance=CLOSE, note="Box-Muller uses ln, sqrt, cos and sin"),
    ]


def pink() -> list[dict]:
    p = "signal:PINK-NOISE-MATCHES-REFERENCE"
    return [
        case(p, "pink_noise", 0.001, 44100, 1, 16, note="44 samples with lifesound.py's defaults"),
        case(p, "pink_noise", 0.004, 8000, 7, 4),
        case(p, "pink_noise", 0.002, 8000, 1, 1, note="one row: normalised white noise"),
    ]


def reverbs() -> list[dict]:
    r = "signal:REVERB-MATCHES-REFERENCE"
    click = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    return [
        case(r, "impulse_response", 0.002, 8000, 7, note="16 stereo frames"),
        case(r, "reverb", click, 1, 0.002, 0.25, 8000, 7, note="a click: dry click plus a quarter of the IR"),
        case(r, "reverb", STEREO[:12], 2, 0.001, 0.5, 8000, 3),
        case(r, "reverb", ramp(9), 1, 0.002, 0.0, 8000, 7, note="mix 0: the dry signal, padded"),
        case(r, "reverb", ramp(9), 1, 0.002, 1.0, 8000, 7, note="mix 1: fully wet"),
        case(r, "reverb", [], 1, 0.001, 0.25, 8000, 7, note="silence in, a silent tail out"),
    ]


def space() -> list[dict]:
    p, m = "signal:PAN-EQUAL-POWER", "signal:MIX-INTO-MATCHES-REFERENCE"
    x = [1.0, 0.5, -0.25]
    return [
        case(p, "pan", x, -1.0, note="hard left"),
        case(p, "pan", x, 0.0, note="centre: both channels times cos(pi/4)"),
        case(p, "pan", x, 1.0, note="hard right"),
        case(p, "pan", x, 0.3),
        case(m, "mix_into", [0.0] * 10, [1.0, 2.0, 3.0], 1, 0.002, 0.5, 1000),
        case(m, "mix_into", [0.1] * 6, [1.0, 1.0, 1.0, 1.0], 1, 0.004, 1.0, 1000, note="clipped at the end"),
        case(m, "mix_into", [0.1] * 6, [1.0], 1, 0.006, 1.0, 1000, note="starts at the end: no change"),
        case(m, "mix_into", [0.0] * 8, [1.0, -1.0, 2.0, -2.0], 2, 0.001, 1.0, 1000, note="stereo, from frame 1"),
        case(m, "mix_into", [0.0] * 6, [1.0], 1, 0.0025, 1.0, 1000, note="2.5 samples rounds to frame 2"),
    ]


def wavs() -> list[dict]:
    w, rt = "signal:WAV-BYTES-MATCH-REFERENCE", "signal:WAV-ROUND-TRIP"
    mono = api_write_wav([0.0, 0.5, -0.5, 1.0, -1.0, 0.25], 1, 8000, 3)
    stereo = api_write_wav([0.1, -0.1, 0.9, -0.9], 2, 44100, 3)
    extra = list(b"LIST\x05\x00\x00\x00hello\x00")  # an odd-sized chunk and its pad byte
    listed = list(b"RIFF") + list((len(mono) + len(extra) - 8).to_bytes(4, "little")) + mono[8:12] + extra + mono[12:]
    return [
        case(w, "write_wav", [0.0, 0.5, -0.5, 1.0, -1.0, 0.25], 1, 8000, 3),
        case(w, "write_wav", [0.1, -0.1, 0.9, -0.9], 2, 44100, 3),
        case(w, "write_wav", [1.5, -1.5, 0.99999], 1, 8000, 0, note="clipped to 32767 and -32768"),
        case(w, "write_wav", [], 1, 44100, 3, note="just the 44-byte header"),
        case(rt, "read_wav", mono, tolerance=CLOSE),
        case(rt, "read_wav", stereo, tolerance=CLOSE),
        case(rt, "read_wav", listed, tolerance=CLOSE, note="a LIST chunk before fmt is skipped"),
    ]


def errors() -> list[dict]:
    x = ramp(8)
    good = api_write_wav([0.0, 0.5], 1, 8000, 3)
    bits24 = good[:34] + [24, 0] + good[36:]
    return [
        error("n_samples", -1.0, 44100, note="dur must be >= 0"),
        error("n_samples", 1.0, 0, note="sr must be >= 1"),
        error("n_samples", 1e9, 44100, note="more than MAX_SAMPLES samples"),
        error("osc", 440.0, 0.01, -44100, 0.0, note="a negative sample rate"),
        error("osc", 440.0, -0.1, 44100, 0.0, note="a negative duration"),
        error("additive", 220.0, 0.01, [1.0, 0.5], 44100, [1.0], note="ratios and amps differ in length"),
        error("adsr", 100, 1000, -0.01, 0.1, 0.7, 0.2, note="a negative attack"),
        error("exp_decay", 10, 0.0, 44100, note="t60 must be > 0"),
        error("exp_decay", 10, -1.0, 44100, note="t60 must be > 0"),
        error("fade", [0.1] * 4, 1, 1.0, 0.0, 10, note="a fade longer than the signal"),
        error("fade", [0.1, 0.2, 0.3], 2, 0.0, 0.0, 10, note="not a whole number of stereo frames"),
        error("white_noise", -1, 0, note="a negative count"),
        error("white_noise", 2**28 + 1, 0, note="more than MAX_SAMPLES samples"),
        error("white_noise", 4, -1, note="a negative seed"),
        error("pink_noise", 0.01, 44100, 1, 0, note="rows must be 1 to 32"),
        error("pink_noise", 0.01, 44100, 1, 33, note="rows must be 1 to 32"),
        error("box_lowpass", x, 0, 1000.0, 8000, 3, note="channels must be >= 1"),
        error("box_lowpass", x, 1, 0.0, 8000, 3, note="cutoff_hz must be > 0"),
        error("box_lowpass", x, 1, -100.0, 8000, 3, note="cutoff_hz must be > 0"),
        error("highpass", x, 1, 1e-9, 44100, note="a box longer than MAX_SAMPLES"),
        error("reverb", x[:6], 3, 0.01, 0.25, 8000, 7, note="reverb takes mono or stereo"),
        error("reverb", x, 1, 0.01, 1.5, 8000, 7, note="mix must be in [0, 1]"),
        error("reverb", x, 1, 0.0, 0.25, 8000, 7, note="t60 must be > 0"),
        error("reverb", x, 1, 1e-6, 0.25, 8000, 7, note="an impulse response of no samples"),
        error("impulse_response", -1.0, 8000, 7, note="t60 must be > 0"),
        error("pan", x, 1.5, note="position must be in [-1, 1]"),
        error("mix_into", [0.0] * 4, [1.0], 1, -0.1, 1.0, 1000, note="a negative start time"),
        error("mix_into", [0.0] * 3, [1.0, 1.0], 2, 0.0, 1.0, 1000, note="buf is not whole stereo frames"),
        error("write_wav", [0.1, 0.2, 0.3], 2, 8000, 3, note="not a whole number of stereo frames"),
        error("write_wav", [0.1], 1, 0, 3, note="sr must be >= 1"),
        error("read_wav", list(b"RIFF"), note="too short to be a WAV file"),
        error("read_wav", good[:12], note="no fmt or data chunk"),
        error("read_wav", bits24, note="24-bit samples are not supported"),
        error("read_wav", good[:-1], note="the data chunk runs past the end"),
    ]


if __name__ == "__main__":
    write("oscillators", "n_samples, osc, osc_sweep and additive against lifesound.py.", oscillators())
    write("envelopes", "adsr, exp_decay and fade against lifesound.py.", envelopes())
    write("filters", "box_length, box_first_null_hz, box_lowpass and highpass against lifesound.py.", filters())
    write("noise", "SplitMix64 noises, reproduced bit for bit by a Python port of the generator.", noise(), EXACT)
    write("pink", "pink_noise: lifesound.py's Voss-McCartney method driven by SplitMix64.", pink())
    write(
        "reverb", "impulse_response and reverb: lifesound.py's FFT convolution reverb with SplitMix64 noise.", reverbs()
    )
    write("space", "pan and mix_into against lifesound.py.", space())
    write(
        "wav", "write_wav (byte for byte, as lifesound.py's writer with SplitMix64 dither) and read_wav.", wavs(), EXACT
    )
    write("errors", "Invalid input is rejected with an error in every binding.", errors())
