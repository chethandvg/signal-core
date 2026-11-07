# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
"""The shared golden vectors, checked against the Python bindings."""

from pathlib import Path

import numpy as np
import pytest
import signal_core
from evidence_kernel.vectors import check_dir

VECTORS = Path(__file__).resolve().parents[3] / "vectors"


def plain(value):
    """numpy arrays and bytes as lists, and tuples as lists, for the vector comparison."""
    if isinstance(value, np.ndarray):
        return value.tolist()
    if isinstance(value, bytes):
        return list(value)
    if isinstance(value, tuple):
        return [plain(v) for v in value]
    return value


def by_name(module):
    """Every public function of `module`, under its own name, returning plain values."""

    def wrap(fn):
        return lambda *args: plain(fn(*args))

    return {name: wrap(fn) for name, fn in vars(module).items() if callable(fn) and not name.startswith("_")}


def test_golden_vectors():
    assert check_dir(VECTORS, by_name(signal_core)) > 0


def test_signals_are_numpy_arrays_and_accept_any_sequence():
    tone = signal_core.osc(440.0, 0.01, signal_core.SR, 0.0)
    assert isinstance(tone, np.ndarray) and tone.dtype == np.float64 and tone.shape == (441,)
    assert np.array_equal(
        signal_core.box_lowpass(tone, 1, 3000.0, 44100, 3), signal_core.box_lowpass(tone.tolist(), 1, 3000.0, 44100, 3)
    )
    strided = np.arange(20.0)[::2]  # not contiguous: copied, not rejected
    assert signal_core.pan(strided, 0.0).shape == (20,)


def test_wav_round_trip_and_errors():
    wav = signal_core.write_wav([0.5, -0.5, 0.25, -0.25], 2, 8000, 3)
    assert isinstance(wav, bytes) and len(wav) == 52
    samples, channels, sr = signal_core.read_wav(wav)
    assert (channels, sr) == (2, 8000) and np.allclose(samples, [0.5, -0.5, 0.25, -0.25], atol=1.5 / 32767)
    assert signal_core.read_wav(list(wav))[1:] == (2, 8000)
    with pytest.raises(ValueError, match="sr must be at least 1 sample per second"):
        signal_core.osc(440.0, 0.01, 0, 0.0)
    with pytest.raises(ValueError, match="x must be finite in every sample"):
        signal_core.write_wav([float("nan")], 1, 8000, 3)
    with pytest.raises(OverflowError):
        signal_core.white_noise(-1, 0)
    with pytest.raises(OverflowError):
        signal_core.osc(440.0, 0.5, -1, 0.0)


def test_defaults_and_names_follow_lifesound():
    sc = signal_core
    x = sc.osc(220.0, 0.01)
    assert np.array_equal(x, sc.osc(220.0, 0.01, sc.SR, 0.0))
    assert np.array_equal(sc.adsr(100), sc.adsr(100, sc.SR, 0.01, 0.1, 0.7, 0.2))
    assert np.array_equal(sc.pink_noise(0.01), sc.pink_noise(0.01, sc.SR, 1, 16))
    assert np.array_equal(sc.impulse_response(t60=0.05), sc.impulse_response(0.05, sc.SR, 7))
    assert np.array_equal(sc.additive(220.0, 0.01, partial_amps=[1.0, 0.5]), sc.additive(220.0, 0.01, [1.0, 0.5]))


def test_channel_count_functions_reject_lifesound_order():
    """The channel count sits where lifesound.py had another argument, so these calls fail instead of misreading it."""
    sc = signal_core
    x, buf = sc.osc(220.0, 0.1), np.zeros(8820)
    calls = [
        lambda: sc.fade(x, 2),
        lambda: sc.fade(x, 0.1, 0.1, 44100),
        lambda: sc.box_lowpass(x, 4, 2000),
        lambda: sc.box_lowpass(x, 3000.0, 44100, 3),
        lambda: sc.highpass(x, 20),
        lambda: sc.highpass(x, 12.0, 44100),
        lambda: sc.reverb(x, 2),
        lambda: sc.reverb(x, 1.2, 0.25, 44100, 7),
        lambda: sc.reverb(x, t60=0.05),
        lambda: sc.mix_into(buf, x, 1, 0.5),
        lambda: sc.mix_into(buf, x, 0.5, 1.0, 44100),
        lambda: sc.write_wav(x, 22050),
        lambda: sc.write_wav("a.wav", x),
    ]
    for call in calls:
        with pytest.raises(TypeError, match="missing"):
            call()
    with pytest.raises(ValueError):
        sc.write_wav("a.wav", x, 44100, 3)
