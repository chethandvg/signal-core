/-
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama
-/
import Mathlib.Algebra.Field.GeomSum
import Mathlib.Analysis.Complex.Trigonometric
import Mathlib.Analysis.SpecialFunctions.Complex.Log

/-!
# The moving-average filter

`box_lowpass` in the Rust crate replaces each sample by the mean of `L = 2h + 1`
neighbouring samples. At `ω` radians per sample (a frequency `f` sampled `sr`
times a second has `ω = 2πf / sr`), the frequency response of a length-`L`
moving average is

  `H(ω) = (1/L) · ∑_{k<L} e^{-iωk}`  (`boxResponse`).

The code's centred average is this one shifted by `h` samples, which multiplies
`H(ω)` by `e^{iωh}`, a number of modulus 1, so the gain `‖H(ω)‖` and the zeros
below are the same for both.

* `movingAverage_sinusoid`: averaging the sinusoid `e^{iωn}` multiplies it by `H(ω)`.
* `boxResponse_zero`: `H(0) = 1`, so a constant (DC) passes unchanged.
* `boxResponse_null`: `H(2πm/L) = 0` whenever `L` does not divide `m`, so the
  average removes the frequencies `m · sr / L` completely.
* `norm_boxResponse_le_one`: `‖H(ω)‖ ≤ 1`, so no frequency is amplified.

These are statements about exact complex numbers and infinite sequences; the
Rust code's edges and floating-point rounding are tested, not proved.
-/

namespace SignalCore

open Complex Finset

/-- The frequency response of the length-`L` moving average at `ω` radians per sample:
`H(ω) = (1/L) · ∑_{k<L} e^{-iωk}`. -/
noncomputable def boxResponse (L : ℕ) (ω : ℝ) : ℂ :=
  (L : ℂ)⁻¹ * ∑ k ∈ range L, exp (-(ω * k * I))

/-- The length-`L` moving average of the sequence `x`: the mean of `x (n - k)` for `k < L`. -/
noncomputable def movingAverage (L : ℕ) (x : ℤ → ℂ) (n : ℤ) : ℂ :=
  (L : ℂ)⁻¹ * ∑ k ∈ range L, x (n - k)

/-- **The response is `H`.** Averaging the sinusoid `n ↦ e^{iωn}` gives the same sinusoid
multiplied by `H(ω)`. -/
theorem movingAverage_sinusoid (L : ℕ) (ω : ℝ) (n : ℤ) :
    movingAverage L (fun m => exp (ω * m * I)) n = boxResponse L ω * exp (ω * n * I) := by
  unfold movingAverage boxResponse
  rw [mul_assoc, sum_mul]
  congr 1
  refine sum_congr rfl fun k _ => ?_
  rw [← Complex.exp_add]
  push_cast
  ring_nf

/-- **DC gain 1.** `H(0) = 1` for every length `L ≥ 1`. -/
theorem boxResponse_zero {L : ℕ} (hL : 1 ≤ L) : boxResponse L 0 = 1 := by
  have hLc : (L : ℂ) ≠ 0 := by exact_mod_cast (by omega : L ≠ 0)
  simp [boxResponse, hLc]

/-- **Nulls.** For every integer `m` that `L` does not divide, `H(2πm/L) = 0`: the terms
`e^{-2πimk/L}` are the powers of an `L`-th root of unity `ζ ≠ 1`, and their sum is
`(ζ^L - 1)/(ζ - 1) = 0`. -/
theorem boxResponse_null {L : ℕ} {m : ℤ} (hm : ¬(L : ℤ) ∣ m) :
    boxResponse L (2 * Real.pi * m / L) = 0 := by
  rcases Nat.eq_zero_or_pos L with rfl | hL
  · simp [boxResponse]
  have hLc : (L : ℂ) ≠ 0 := by exact_mod_cast hL.ne'
  set ζ := exp (-(2 * Real.pi * m / L * I)) with hζ
  have hterm : ∀ k : ℕ, exp (-(((2 * Real.pi * m / L : ℝ) : ℂ) * k * I)) = ζ ^ k := by
    intro k
    rw [hζ, ← Complex.exp_nat_mul]
    congr 1
    push_cast
    ring
  have hζL : ζ ^ L = 1 := by
    rw [hζ, ← Complex.exp_nat_mul]
    have h : (L : ℂ) * -(2 * Real.pi * m / L * I) = ((-m : ℤ) : ℂ) * (2 * Real.pi * I) := by
      push_cast
      field_simp
    rw [h, Complex.exp_int_mul_two_pi_mul_I]
  have hζ1 : ζ ≠ 1 := by
    intro h
    obtain ⟨n, hn⟩ := Complex.exp_eq_one_iff.mp h
    have h2 : (-(m : ℂ) / L) * (2 * Real.pi * I) = n * (2 * Real.pi * I) := by
      rw [← hn]
      ring
    have h3 := mul_right_cancel₀ Complex.two_pi_I_ne_zero h2
    rw [div_eq_iff hLc] at h3
    have h4 : m = -n * L := by
      have h5 : (m : ℂ) = -(n : ℂ) * L := by linear_combination -h3
      exact_mod_cast h5
    exact hm ⟨-n, by rw [h4]; ring⟩
  unfold boxResponse
  rw [sum_congr rfl fun k _ => hterm k, geom_sum_eq hζ1, hζL, sub_self, zero_div, mul_zero]

/-- **Gain at most 1.** `‖H(ω)‖ ≤ 1` for every length `L` and every real `ω`: the average of
`L` numbers of modulus 1 has modulus at most 1. -/
theorem norm_boxResponse_le_one (L : ℕ) (ω : ℝ) : ‖boxResponse L ω‖ ≤ 1 := by
  rcases Nat.eq_zero_or_pos L with rfl | hL
  · simp [boxResponse]
  have hsum : ‖∑ k ∈ range L, exp (-(ω * k * I))‖ ≤ L := by
    calc ‖∑ k ∈ range L, exp (-(ω * k * I))‖
        ≤ ∑ k ∈ range L, ‖exp (-(ω * k * I))‖ := norm_sum_le _ _
      _ = ∑ _k ∈ range L, (1 : ℝ) := by
          refine sum_congr rfl fun k _ => ?_
          have h : -((ω : ℂ) * k * I) = ((-(ω * k) : ℝ) : ℂ) * I := by
            push_cast
            ring
          rw [h, Complex.norm_exp_ofReal_mul_I]
      _ = L := by simp
  have hLr : (0 : ℝ) < L := by exact_mod_cast hL
  unfold boxResponse
  rw [norm_mul, norm_inv, Complex.norm_natCast]
  calc (L : ℝ)⁻¹ * ‖∑ k ∈ range L, exp (-(ω * k * I))‖ ≤ (L : ℝ)⁻¹ * L := by gcongr
    _ = 1 := inv_mul_cancel₀ hLr.ne'

end SignalCore
