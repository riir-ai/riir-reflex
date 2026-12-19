# Issue 147 — v0.03 gate arm: does Engramer 0.0.3's calibrated admission clear the i146 negative-edit bar?

**Status:** CLOSED UNMEASURABLE — bench 216 (2026-12-19); the frozen read's census fired the pre-registered floor (hurt 3 < 20): the gate arms typed UNMEASURABLE, whose pre-registered meaning answers the owner — **0.0.3 cannot overturn the bench 215 rejection at this data scale; the REJECTED verdict stands.** Both canaries reproduced exactly (fit refit byte-identical at `b5c1652`; literal 0.3940 / corrected 0.3280 / flips +31/−64), so the read is valid. The suffix question stays retired.
**Claimed:** zed-f689c6c6@m3, 1797688131, expires 2026-12-21T18:00:00Z
**Lease closed:** zed-f689c6c6@m3, 1797689294 — closed same day by bench 216 (was expires 2026-12-21T18:00:00Z)
**Verdict (delegated, recorded):** round 1 REVISE (session `e17d8c37-fc4f-4e50-9e95-a591abf6df70`, five pre-registration fixes: sentinels/range, sweep unit + churn exclusion, refusal fallback, in-sample disclosure, EMPTY-GATE type; + multiplicity, UNMEASURABLE meaning, fit-drift meaning, cal pin, zero-support reporting) → round 2 **AGREE** (same session, condition: pre-registration committed+pushed before the run — satisfied, `746d01581241`). Non-blocking notes (both honored): zero-support admissions reported separately in the record schema; the duplicate `calibrated()` bullet removed.

**Verdict (finality, owner-asked, recorded):** round 1 **AGREE** (session `19b2dd67-ccc0-4058-8789-7f6da436a6e2`, 2026-12-19) — the UNMEASURABLE close is sound and final; the question retires. Grounding: with cal hurt n = 3 the smallest FPR a τ threshold can distinguish is ~1/3 — `max_fpr = 0.05` is unestimable on this split (even 0 hurt of 3 carries a one-sided 95% upper bound ≈ 0.63). No sound in-scope path remains: (a) split rotation — in-sample, cal lacks the hurt class; (b) oracle-gate read — a third bite at the frozen test split, and its ceiling needs no read (arithmetic: 0.3940 + 31/500 ≈ 0.456); (c) K-fold over cal+test — every fold overlaps the frozen split; (d) fresh holdout — a NEW question (i146 scopes this arm to banking77); (f) cross-fit-on-cal (out-of-fold table refit + help/hurt mining) — a NEW mechanism, underpowered (~1 application/row/fold over 107 supported rows) and still needing a third test read; recorded so the "you missed one" challenge is closed on the record. **The gate is UNPROVEN on this surface, not disproven; REJECTED stands by pre-registration.** Reopen conditions: a fresh-holdout NEW question pre-registering a hurt-count floor ≈ ≥ 3/FPR and cross-fitted out-of-fold calibration from the first read (forward law carried at riir-infer issue 1349 seat-b).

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

- [x] harness: per-row application replay on cal (row identity out of the longest-match walk)
      + helped/hurt/churn tallies + the census print
- [x] harness: the τ sweep per the calibrated() law + the gated corrected-picks variant
      + record fields (per-arm flips/lcb/law verdicts + the full τ sweep table)
- [x] unit test: the τ sweep law fixture (FPR break + tie order + midpoint cutoffs)
- [x] canaries: fit_suite refit byte-compare + arms 1–2 reproduction
- [x] run: bench_preflight → the one frozen read (arms 1–4) — preflight REFUSED at launch
      (load 12.16; disclosed in the record — accuracy-only read, canaries = the corruption
      detector, determinism ×2 + canary equality prove the load did not touch the read)
- [x] record: `.benchmarks/216_suffix_gate_v003_arm/RESULTS.md` + ledger entry 3 supersede
- [x] close: verdict row here + status fold

**Route:** harness lane; m3-eligible (the whole read is seconds; the gate sweep is cal-sized).
**Prior (expect negative):** every arm in this family so far — corpus-cap i013, accuracy-lever
i044, NLI pair-features i047, set-refine i090 C2, routing-state i107, pick-latch i116, suffix
correction i146. The value is the cheap, honest answer to "is 0.0.3 better on accuracy", not the
odds.

**Related:** riir-reflex `.issues/146` (CLOSED NEGATIVE — the surface this re-adjudicates) ·
riir-infer issues 1348/1349 · katgpt-rs Research 716 · engramer-rs `b5c1652` (the ver.0.03 port).
