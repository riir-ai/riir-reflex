# Issue 147 — v0.03 gate arm: does Engramer 0.0.3's calibrated admission clear the i146 negative-edit bar?

**Status:** OPEN — pre-registered; delegated verdict round 1 REVISE (session `e17d8c37`) — five fixes applied below; round 2 pending before any run
**Claimed:** zed-f689c6c6@m3, 1797688131, expires 2026-12-21T18:00:00Z

Origin: the owner asked (2026-12-19) whether upstream Engramer ver.0.03 changes bench 215's
NEGATIVE on the suffix-correction arm. The engramer-rs port re-synced to ver.0.03 (`b5c1652`):
hard-negative mining, scope-aware gates (`SemanticIndex`/`Scope`/`SemanticGate`), a calibrated
FPR-budget threshold (`calibrated()`), and a guarded multi-token continuation processor. The
multi-token guard is N/A here (this surface corrects ONE pick per question — noted, not hidden).
This issue re-runs bench 215's frozen read ONCE with the 0.0.3 admission machinery applied at
correction-row grain. Corrections-as-data unchanged: the bench 215 table is reused byte-identically,
no fit moves in-tree, no new dependency.

## Design (pre-registered — nothing below is chosen after a run)

- **Table frozen:** `.benchmarks/215_suffix_correction_arm/banking77.suffix_table.json`,
  blake3 `d92664e9b3b22c5007d0c8f3557e345ab87855af58b5ef710eef8ee8193dbd66`, λ* = 0.001
  (the harness re-derives λ on cal under its existing law — ascending grid, first tie; the
  canary arm asserts it lands on 0.001 again).
- **Row admission score (the mined signal):** during the cal pass at λ*, replay per-question
  application (longest-match exact row, the harness's own lookup) and tally per row:
  **helped** (literal wrong → corrected pick = gold), **hurt** (literal right → corrected ≠ gold),
  **churn** (literal wrong → corrected ≠ gold, still wrong). Row score `s(r) = helped − hurt`;
  a row with zero cal application support gets `s = 0` (admitted only where the sweep places τ).
- **Sweep unit and classes (fixed now):** the sweep's unit is ONE APPLICATION (one cal question's
  application of its longest-match row). positive = helped, negative = hurt, **churn is EXCLUDED**
  from `fp`/`n_neg`/`n_pos` (it never enters the FPR budget — it stays counted in the census and
  in per-row stats, and it does not enter `s(r)`). Census floor: **20 helped applications and 20
  hurt applications**; below it the arm is UNMEASURABLE and the cal split is NOT grown after the
  fact (no question moves from test to cal, ever).
- **Score range and sentinels:** `s(r)` is a signed integer, so upstream's [0, 1] probability
  sentinels do NOT apply. Sentinels are `min(s)−1` and `max(s)+1` over rows with ≥ 1 cal
  application; every τ is a half-integer midpoint between adjacent achievable scores, so no
  achievable score ever equals τ and admission is unambiguous (`s(r) ≥ τ`; the strict-τ spelling
  cannot disagree). The sweep ports the rest of the port's `calibrated()` law verbatim
  (engramer-rs `SemanticGate::calibrated` @ `b5c1652`): distinct boundaries descending,
  accumulate from the top, FPR break (`fp > max_fpr · n_neg` stops the sweep), tie tuple
  `(utility, −fp, −wrong, width, cutoff)` kept-max with first-seen-wins on exact tuple ties
  (descending iteration → the highest cutoff wins a tie).
- **Refusal fallback (fixed now):** a refused row means the LITERAL pick — no shorter-row retry,
  no partial application (a refused application behaves exactly like a miss under the
  decline-on-miss law). The ungated `hits` counter stays the canary's; the gated arm counts
  **admitted applications** separately.
- **The τ calibration is IN-SAMPLE — disclosed, not a calibration claim:** row scores and τ are
  both computed on cal (the same applications that set the tallies are adjudicated), so the
  "0.05 budget" bounds IN-SAMPLE admissions. No cross-fit is performed; the TEST read below is
  the only evidence (the same disclosure class as bench 215's λ). The RESULTS must carry this
  label verbatim beside every gated number.
- **EMPTY-GATE type:** if a gated arm admits ZERO test applications, or its test picks are
  byte-identical to the literal arm's, the arm is typed **EMPTY-GATE** — the law is NOT
  adjudicated for it and it counts as no evidence for or against 0.0.3 (a gate that does
  nothing cannot "clear the law").
- **Multiplicity (fixed now):** max_fpr = 0.05 is the PRIMARY arm (upstream's default);
  max_fpr = None (balanced, utility = correct·n_neg − fp·n_pos) is SECONDARY. If only the
  SECONDARY arm clears with `delta_lcb95 > 0`, the outcome files a CONFIRMATION issue on a new
  holdout — never a GOAT plan.
- **UNMEASURABLE meaning (fixed now):** an UNMEASURABLE census answers the owner's question
  directly: "0.0.3 cannot overturn the bench 215 rejection at this data scale; the REJECTED
  verdict stands." It is a result, not a gap.
- **Fit-canary drift meaning (fixed now):** if the `fit_suite` refit at `b5c1652` does not
  byte-match the frozen table, the read STILL uses the frozen table and the drift is filed as a
  separate engramer-rs issue — it is never a reason to re-run the read against the refit table.
- **Cal-split pin:** the record carries `cal_set_blake3` (blake3 over the sorted cal question
  identifiers) beside the table digest, so any future re-check can attribute a split drift. No
  historical comparison exists for this pin (bench 215 did not record one — disclosed).
- **Multiplicity (fixed now):** max_fpr = 0.05 is the PRIMARY arm (upstream's default; utility
  = correct); max_fpr = None (balanced, utility = correct·n_neg − fp·n_pos) is SECONDARY. If
  only the SECONDARY arm clears with `delta_lcb95 > 0`, the outcome files a CONFIRMATION issue
  on a new holdout — never a GOAT plan. Every gated arm's RESULTS row splits its admitted test
  applications and flips into **cal-supported rows** vs **zero-support rows** (a zero-support
  row has s = 0 by default and was never scored by the sweep — a pass driven by such rows must
  not hide inside the totals).
- **Census FIRST:** the cal helped/hurt/churn counts print before any sweep. If helped < 20 or
  hurt < 20, that arm is typed **UNMEASURABLE** (Sparse census) — recorded, never adjudicated,
  never pooled with the other arm's verdict.
- **Arms on identical prompts, ONE frozen test read** (`.benchmarks/suffix_read_ledger.json`
  entry 3, `--suffix-new-holdout` supersede-disclosed — this is a re-adjudication of the same
  (suite, split) with a new mechanism set, disclosed in the record):
  1. **literal** — CANARY: accuracy must equal **0.3940**.
  2. **ungated corrected** — CANARY: accuracy must equal **0.3280**, flips **+31/−64**, law
     REJECTED. Any drift means the surface moved since bench 215 — the re-check is **VOID**
     (diagnose before any verdict; never adjudicate on a drifted canary).
  3. **corrected × row-gate @ max_fpr 0.05** — PRIMARY.
  4. **corrected × row-gate @ balanced** — SECONDARY (multiplicity law above).
- **Rejection law (Research 716, verbatim, per arm):** REJECTED iff `flips_to_correct > 0 &&
  flips_to_wrong >= flips_to_correct`. A NOT-REJECTED arm with `delta_lcb95 ≤ 0` is
  law-clearance only — typed **WITHHELD**, never a gain claim. A PRIMARY arm cleared with
  `delta_lcb95 > 0` files its own GOAT plan (none pre-filed here); a SECONDARY-only clearance
  files a confirmation issue instead.
- **Fit-side canary (bonus, cheap):** re-run `../engramer-rs` `fit_suite` at `b5c1652` on the
  same dump and byte-compare with the bench 215 table — proves the 0.0.3 port did not move the
  correction fit. Drift is disclosed; the read uses the frozen table either way.
- **Scope:** banking77 ONLY (the i146 per-suite law). m3-local (~2 s modelless wall);
  `scripts/bench_preflight.sh` PROVENANCE required beside every number.

## Why row grain (scope honesty)

The −64 negative edits of bench 215 are WITHIN-suite near-misses: questions sharing a suffix
whose fitted correction points elsewhere. A question-level in-scope/out-of-scope gate cannot see
that failure (every test question is in-scope). The 0.0.3 thesis — separate look-alikes with
mined negatives and refuse low-margin fires under a calibrated budget — lands at ROW grain:
`s(r)` is the mined help/hurt separation, τ is the calibrated refusal margin.

## Tasks

- [ ] harness: per-row application replay on cal (row identity out of the longest-match walk)
      + helped/hurt/churn tallies + the census print
- [ ] harness: the τ sweep per the calibrated() law + the gated corrected-picks variant
      + record fields (per-arm flips/lcb/law verdicts + the full τ sweep table)
- [ ] unit test: the τ sweep law fixture (FPR break + tie order + midpoint cutoffs)
- [ ] canaries: fit_suite refit byte-compare + arms 1–2 reproduction
- [ ] run: bench_preflight → the one frozen read (arms 1–4)
- [ ] record: `.benchmarks/216_suffix_gate_v003_arm/RESULTS.md` + ledger entry 3 supersede
- [ ] close: verdict row here + status fold

**Route:** harness lane; m3-eligible (the whole read is seconds; the gate sweep is cal-sized).
**Prior (expect negative):** every arm in this family so far — corpus-cap i013, accuracy-lever
i044, NLI pair-features i047, set-refine i090 C2, routing-state i107, pick-latch i116, suffix
correction i146. The value is the cheap, honest answer to "is 0.0.3 better on accuracy", not the
odds.

**Related:** riir-reflex `.issues/146` (CLOSED NEGATIVE — the surface this re-adjudicates) ·
riir-infer issues 1348/1349 · katgpt-rs Research 716 · engramer-rs `b5c1652` (the ver.0.03 port).
