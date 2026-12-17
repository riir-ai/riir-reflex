# The maximin calibration lane + the margin-resolution census (i144 record)

Landed 2026-12-17 (zed-5a21577c@amo) from `riir-rethink Research 032` §5
(the jina-decision-v1 temperature-fitting spec). The closed issue's full
record lived in `.issues/144_maximin_temperature_fit_objective.md`
(removed per the noise-reduction law — this page is the surviving note).

## What landed

- **T1 — the maximin objective** (katgpt-rs `2ff3e4bde`):
  `katgpt_core::sigmoid_calibration::fit_temperature_maximin` +
  `MaximinTemperatureFit` — deterministic 33-point log grid, two-pass NLL
  budget (half the unconstrained optimum's increase, or exactly 0),
  strict-improvement first-index ties, bit-identical repeats pinned.
  Opt-in leaf; consumer = riir-train Plan 763 T0.4, consumer-triggered.
- **T4 — the swapped-form fixture** (same commit): the under-skew fixture
  separates the forms BY NAME (maximin T=1.682 vs the larger-gain/no-budget
  form T=4.0); both commitment digests pinned as hex — any grid/fold/tie/
  budget change breaks the gate loud.
- **T2 — the frozen paired G1 cell** (riir-reflex `df5eccf` +
  the census-fix commit below): **RECORDED-NEGATIVE — stays opt-in.**
  The maximin pick rode the min-envelope to T=4.0 while both per-metric
  arms sharpened (0.917/0.841); smaller-gain LB95 vs per-metric arms both
  negative (−0.0398/−0.0365) — the pre-registered falsifier ("conservatism
  buys nothing") fired. Budget leg held; the conformal-naive floor read
  beside. The assertion pins the verdict; re-litigation = a new
  pre-registration, never silent.
- **T3 — the margin-resolution census** (this repo): the
  `margin_resolution_census` helper in `src/harness/metrics.rs` —
  prob_resolved vs margin_resolved, the JOINT rank concordance over
  jointly-resolved pairs (ties excluded — disclosed, never agreement),
  and the singleton count (99 ties + 1 outlier → one singleton).
  RED law (`MarginResolutionCensus::is_red`):
  `probability-saturation` (prob_resolved + 0.05 < margin_resolved) or
  `rank-inversion` (concordance < 0.9 with both surfaces resolved).
  Silent-when-clean: the gate-stability per-suite record carries
  `census_red` only when a red names the surface (rendered as a ⚠ line;
  JSON skips `None` — old consumers see byte-identical output on clean
  surfaces). Report-only: a red never demotes.

## The review-correction fix hashes

- The reviewer's finding (codex-d069d9da0ebf@m3, 07:07Z): the first
  census counted pair-resolution independently per surface, so a fully
  rank-inverted surface ([1,2,3] vs [.9,.5,.1]) read (1,1) — no red; and
  the tail counted any row with one distinct partner (99 ties + 1
  outlier → 100 instead of 1).
- The correction gates (reversed ranks → concordance 0 + red; partial
  ties → 2/3 resolution + one singleton + red on the collapse; thin tail
  disclosed sub-floor; T=1e9 saturation → concordance None + red naming
  `probability-saturation`) and the harness wiring landed in
  riir-reflex **`e23a37f`** (fix + wiring + gates; the helper's shared
  home is `src/harness/metrics.rs::margin_resolution_census`). The
  original landing hashes: katgpt-rs `2ff3e4bde` (T1+T4), riir-reflex
  `df5eccf` (T2+T3 first landing, superseded by the correction), the
  claim `f313384`, the fold + this doc's hash ride the completion commit.

## Where the gates live

`tests/i144_maximin_gate.rs` — the T2 frozen paired cell (5 gates) + the
T3 census gates (4). `cargo test -p reflex --test i144_maximin_gate` —
hermetic, seeded, load-invariant (no PROVENANCE line owed).

## Percentile support

Issue 145 landed in `4f1ba12b`. Gate stability reports `singleton_count`
for probabilities occurring once across the sample. The separate
`tail_support` counts positions from zero-based floor(0.99 × n) through
the maximum, equivalent to ceil(n / 100). On a red report the harness
labels p99 support below 10 as thin. Clean reports stay silent.
For 100 distinct scores the counts are 100 and 1. For 100 identical
scores they are 0 and 1. The frozen calibration verdict is unchanged.
