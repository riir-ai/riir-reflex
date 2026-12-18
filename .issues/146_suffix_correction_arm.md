# Issue 146 — Suffix-correction arm for the drafter (Research 716 F2)

**Status:** CLOSED NEGATIVE — bench 215 (2026-12-19); the one frozen test read landed and REJECTED the combination (the negative retires Research 716's calibration question either way)
**Lease closed:** Bytegram@m3, 1797615901, expires 2026-12-20T17:45:01Z — closed same day by bench 215 (claim record: Bytegram@m3, epoch 1797615901, was expires 2026-12-20T17:45:01+00:00)

Origin: katgpt-rs `.research/716_Engramer_Sparse_Residual_Memory.md` — "A suffix score would need
held-out calibration against existing option scores and abstention." This issue runs that
experiment ONCE on reflex's harness and closes it either way. Delegated verdict (Claude,
2026-12-19, session `b7d529c5-1b96-48a2-9efe-b208eb68e809`, 2 rounds): round 1 AGREE with three
fixes, round 2 AGREE — all three fixes incorporated below.

## Design

- **Corrections-as-data — adds no new dependency; BOUNDARY untouched in both directions.** The
  out-of-tree `../engramer-rs` checkout fits a per-suite correction table from that suite's CAL
  split via its own `examples/` fit path; the harness arm loads the emitted tables as plain data
  files, each with a provenance header naming the fitting tool, its commit, and the corpus digest.
  No fit reimplementation inside riir-reflex. (The `engramer-rs` path-dep feature-flag posture is
  the named fallback ONLY if a future lane needs in-process fitting — its BOUNDARY.md row would
  ride that future commit.)
- **The correction weight is a calibration step.** The additive scale fit happens on the
  calibration split ONLY and never leaves it. The arm claims no confidence/calibration surface
  (Report-the-Floor is not triggered); it claims a score correction, fit on cal — nothing more.

## Tasks

- [x] Harness arm: per-suite suffix-keyed additive correction on drafter scores; decline on miss
      (the Engramer law — a suffix with no informative row leaves the drafter's scores untouched)
      — `src/harness/runner/suffix_correction.rs` + `src/harness/suffix_table.rs` + `--suffix-correction`;
      post-hoc on the lane's own eval surface, engine untouched; decline-identity asserted per question
- [x] ONE frozen test read per (suite, split) via its own suffix read ledger (`.benchmarks/suffix_read_ledger.json`;
      same shape as the derived ledger, never mutating it); hold out ≥1 ENTIRE wording family — the largest cal
      family ("how do i", 7 cal docs excluded from the fit; its test slice reported separately)
- [x] Four arms on identical prompts: literal-only 0.3940 / suffix-corrected 0.3280 / base 0.2600 /
      base+existing-abstention 0.5485 (+ corrected×gate-mask 0.2020); paired LB95 −11.58 pp
- [x] Rejection law (Research 716, verbatim): **FIRED — REJECTED** (recall +31 bought with −64 negative edits)
- [x] Close with the read recorded in `.benchmarks/` either way — **NEGATIVE recorded** (`.benchmarks/215_suffix_correction_arm/RESULTS.md`);
      the question retires; no GOAT plan files

**Prior (expect negative):** corpus-cap i013, accuracy-lever i044, NLI pair-features i047 —
REFUTED; set-refine i090 C2, routing-state i107, pick-latch i116 — NEGATIVE. The value is the
cheap close of an open question, not the odds.

**Route:** harness lane; the datasets posture is amo/bmo (`.raw/datasets_t20k`); m3-eligible only
if the whole read stays under 30 minutes. Filed unowned — the claiming lane appends its
`**Claimed:**` lease on its own line.

**Scope note (zed-7f6ce1b5@amo, 2026-12-18, first reviewer):** a fresh multi-repo lane — the
harness arm, the `engramer-rs` fit path and the derived-read ledger EACH need real context
budget; not a drive-by. The claiming session should plan accordingly.

**Related:** riir-infer issue 1349 (bytegram — the bytepatch-lane sibling of this arm, deferred,
consumer-gated on riir-ai 1330 T1 + sprint!528) · riir-infer issue 1348 (the league-lane
sibling census).

## Verdict (delegated, recorded)

Round 1 AGREE with three fixes: (1) the mixing weight named a calibration step, fit stays inside
the cal split; (2) Engramer acquisition stated — corrections-as-data with provenance headers, no
fit reimplementation, no new dep; (3) the existing-abstention baseline added to the arm list.
Round 2 AGREE (session `b7d529c5-1b96-48a2-9efe-b208eb68e809`) with one wording correction,
applied: riir-reflex's BOUNDARY.md lists katgpt-core as the one code-level dependency AND
`riir-infer-laya` as non-optional — so this issue claims no "one foreign dep" posture, only "adds
no new dependency; BOUNDARY untouched."
