// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
// The shared golden vectors, checked against the WebAssembly build.

import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { checkDir } from "golden-vectors";

const impl = createRequire(import.meta.url)("../pkg/node/signal_core_wasm.js");

test("golden vectors", () => {
  assert.ok(checkDir(new URL("../../../vectors/", import.meta.url), impl) > 0);
});

test("signals are typed arrays and errors throw", () => {
  assert.ok(impl.osc(440, 0.01, 44100, 0) instanceof Float64Array);
  assert.ok(impl.write_wav([0.5, -0.5], 1, 8000, 3) instanceof Uint8Array);
  const [samples, channels, sr] = impl.read_wav(impl.write_wav([0.5, -0.5, 0.25, -0.25], 2, 8000, 3));
  assert.ok(samples instanceof Float64Array);
  assert.deepEqual([samples.length, channels, sr], [4, 2, 8000]);
  assert.throws(() => impl.osc(440, 0.01, -1, 0), /sr must be a whole number/);
  assert.throws(() => impl.osc(440, 0.01, 0, 0), /sr must be at least 1 sample per second/);
  assert.throws(() => impl.white_noise(1.5, 0), /n must be a whole number/);
});

test("10 s of 44.1 kHz stereo audio synthesises quickly", () => {
  const sr = 44100;
  const start = performance.now();
  const tone = impl.additive(220, 10, [1, 0.25, 0.08, 0.03], sr);
  const env = impl.adsr(tone.length, sr, 0.08, 0.2, 0.8, 0.4);
  const noise = impl.pink_noise(10, sr, 1, 16);
  const voice = tone.map((v, i) => 0.3 * v * env[i] + 0.05 * noise[i]);
  const soft = impl.highpass(impl.box_lowpass(voice, 1, 4000, sr, 3), 1, 12, sr);
  const room = impl.reverb(soft, 1, 2.5, 0.25, sr, 7);
  const wav = impl.write_wav(room, 2, sr, 3);
  const seconds = (performance.now() - start) / 1000;
  assert.equal(wav.length, 44 + 2 * room.length);
  console.log(`# synthesised 10 s (additive, pink noise, filters, 2.5 s reverb, WAV) in ${seconds.toFixed(2)} s`);
  assert.ok(seconds < 10, `took ${seconds} s`);
});
