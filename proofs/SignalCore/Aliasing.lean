/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Analysis.SpecialFunctions.Trigonometric.Basic

/-!
# Aliasing

A digital oscillator only ever computes the samples `t = n / sr` of its waveform.
`aliasing` shows that a sinusoid of frequency `f` and one of frequency `f + k·sr`
give exactly the same samples, for every whole number `k`: once sampled, they
cannot be told apart. This is why frequencies above `sr / 2` fold back into the
audible band instead of disappearing.
-/

namespace SignalCore

open Real

/-- Sample `n` of the sinusoid `sin(2πft + φ)` taken `sr` times a second, at `t = n / sr`. -/
noncomputable def sampleSine (f φ sr : ℝ) (n : ℤ) : ℝ :=
  sin (2 * π * f * (n / sr) + φ)

/-- **Aliasing.** Sampled `sr ≠ 0` times a second, the sinusoids of frequency `f` and
`f + k·sr` agree at every sample `n`, for all integers `n` and `k`. -/
theorem aliasing {sr : ℝ} (hsr : sr ≠ 0) (f φ : ℝ) (k n : ℤ) :
    sampleSine (f + k * sr) φ sr n = sampleSine f φ sr n := by
  unfold sampleSine
  have h : 2 * π * (f + k * sr) * (n / sr) + φ =
      2 * π * f * (n / sr) + φ + ((k * n : ℤ) : ℝ) * (2 * π) := by
    push_cast
    field_simp
    ring
  rw [h, sin_add_int_mul_two_pi]

end SignalCore
