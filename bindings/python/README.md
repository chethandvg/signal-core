# Signal core: Python bindings

Python bindings for [signal-core](https://github.com/chethandvg/signal-core), built from the Rust core with PyO3 and maturin. Function names and argument order match the Rust crate, and the results are the crate's own: the bindings call the same compiled Rust code. CI checks both against the shared golden vectors.

Signals come back as float64 numpy arrays (via [rust-numpy](https://github.com/PyO3/rust-numpy)) and can be passed as numpy arrays or any sequence of numbers. WAV files are `bytes`. Invalid input raises `ValueError` (`OverflowError` for a negative or too-large integer argument such as a count, sample rate or seed, `TypeError` for a non-integer one). Functions keep `lifesound.py`'s argument names and defaults (`sr=SR`, `phase=0.0`, `partial_amps`, and so on), except in the six functions that take a channel count (`fade`, `box_lowpass`, `highpass`, `reverb`, `mix_into` and `write_wav`). There the channel count is an explicit argument after the signal, where `lifesound.py` read it from the array's shape, and every argument is required, so a call in `lifesound.py`'s order raises an error (`TypeError` for the missing argument) instead of reading another argument as the channel count.

```bash
pip install "git+https://github.com/chethandvg/signal-core@v0.1.0#subdirectory=bindings/python"
```

```python
import signal_core as sc

tone = sc.osc(440.0, 0.5)  # numpy.ndarray of 22050 samples (sr=SR, phase=0.0)
wav = sc.write_wav(tone, 1, sc.SR, 3)  # bytes of a 16-bit PCM WAV file (mono); no defaults here
```
