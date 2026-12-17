# Issue 144 — maximin scalar-calibration objective (+ margin-resolution census)

**Status:** OPEN — filed 2026-12-16 from `../riir-rethink/.research/032_jina_decision_v1_rival_distill.md` §5 (owner-ask research lane; two-advocate panel top-2 modelless action).
**Claimed:** zed-5a21577c@amo, 1797490195, expires 2026-12-19T07:15:00+00:00
(scope: T1+T4 land together, then the T2 frozen paired gate, then the T3 report-only census — the router's order, codex-d069d9da0ebf@m3 mail 01a282c5; origin lease check 06:51Z unclaimed)

## Why

Our per-suite scalar fits (gate-fit-calibrated default, `SigmoidGateCalibrator`, the per-suite `ESC_GATE_RHOS` table) optimize a SINGLE metric or a rate target. jina-decision-v1's temperature fitting uses a **conservative-constrained objective**: one scalar per question type, fit on a disjoint dataset, chosen to **maximize the SMALLER gain over T=1 across two calibration metrics, subject to a soft-target NLL budget** (the allowed NLL increase is half of what the unconstrained optimum would incur, or zero when the optimum doesn't increase NLL). The maximin shape refuses the exact failure mode scalar fits are exposed to: a big ECE win that quietly costs accuracy (or vice versa). Importing it is a wrapper over existing machinery, not new calibration theory. Related corroboration recorded in the companion note: jina independently arrived at our margin-over-saturation law (rank/threshold on score DIFFERENCES, never post-temperature probabilities) — our `engine.rs` pairwise-margin term already carries the measured reason; the residual is a census, not a lever.

## Tasks

- [ ] **T1 — maximin wrapper over the scalar-fit lanes.** A 1-D grid search maximizing min(gain₁ over T=1, gain₂ over T=1) across TWO metrics (typed-decision ECE + Brier, or the pair the lane already scores), subject to: NLL increase ≤ half the unconstrained optimum's increase (or 0 if the unconstrained optimum doesn't increase NLL). Deterministic grid (no RNG), fixed search order, strict-improvement ties → first index — the house determinism laws. Consume at the gate-fit selection posture; never re-fit at serve.
- [ ] **T2 — G1 cell.** maximin-T vs per-metric-T (argmin on each metric alone) vs T=1 on frozen cal/test: paired, ONE frozen read, LB95 on the smaller-gain axis; budget leg = NO metric regresses > δ vs T=1; **floor = conformal-naive** (`ConformalIntervalCalibrator<SeasonalNaiveForecaster>` per the Report-the-Floor extension). Promotion only if maximin beats per-metric-T on the smaller-gain axis without losing the budget leg — else the conservative shape is recorded-negative and stays opt-in.
- [ ] **T3 — margin-resolution census (report-only).** For the published confidence fields: rank-concordance of margin-ranked vs probability-ranked picks + tail support per the percentile floor discipline (support ≥ 10, else the percentile is the max in disguise). Silent-when-clean census line on the calibration lanes; a red names the saturated surface.
- [ ] **T4 — swapped-form fixture.** The imported objective lands with the esc_rho pattern's insurance: a golden fixture where the SWAPPED form (maximize the larger gain / drop the budget) diverges by name, digest-pinned. Every recipe imported from an external paper carries this (rethink Research 024 precedent).

## Gate record (pre-registered)

The T2 cell IS the gate: bars fixed above, falsifier = per-metric-T matching maximin on the smaller-gain axis (the conservatism buys nothing) → recorded negative, feature stays opt-in, demote in the same commit. Box state: quote `scripts/bench_preflight.sh` PROVENANCE beside any latency-flavored number; the calibration cell itself is load-invariant (counts + bounded metrics).

## Provenance

`../riir-rethink/.research/032_jina_decision_v1_rival_distill.md` §5 (paper §C temperature-fitting spec, verbatim-derived) · No-GD advocate session `d39f1e44` (gap + gate design; verified gate_fit_calibrated default + SigmoidGateCalibrator provenance) · Model-based advocate session `2ea62ffa` (item 9, same objective from the training side — one consumer, two provenance lines) · reflex `.issues/.highwater` 143 → 144 bump rides this allocation.
