# Bench 216 — i147 v0.03 gate arm: the frozen read (UNMEASURABLE census — the bench 215 REJECTED verdict stands)

**Status:** RECORD — the one frozen test read landed 2026-12-19 (issue 147); the calibrated-admission question closes **UNMEASURABLE**, which per the pre-registered meaning answers the owner's question: **0.0.3 cannot overturn the bench 215 rejection at this data scale; the REJECTED verdict stands.**

**Pre-registration:** riir-reflex `.issues/147_suffix_gate_v003_arm.md` — delegated verdict round 1 REVISE (session `e17d8c37-fc4f-4e50-9e95-a591abf6df70`, five fixes) → round 2 **AGREE** (same session, condition: pre-registration committed before the run). **Pre-registration commit: `746d01581241`** (pushed before the read; the read ran after).

## Run provenance

`PROVENANCE: power=AC Power load=12.16 swap=460.19M canary=skipped powermode=2(high) ane=ok` — `scripts/bench_preflight.sh` **REFUSED** at launch (load 12.16 > MAX_LOAD=6.0 — a sibling lane was on the box). **Disclosure:** this read is ACCURACY-ONLY (deterministic f64 arithmetic; no latency claims exist in the arm), and the pre-registered canary equalities are the corruption detector — a loaded box can only produce a VOID (the run's own refusal), never a false green. The in-process determinism ×2 pass and both canary reproductions below are the evidence the load did not touch the read. Commit at read time: this tree (gate arm landed, unpushed at read — the code hash is the diff set in the landing commit). Fit tool: engramer-rs `b5c1652` (main, pushed; ver.0.03 port). Datasets: `.raw/datasets_t20k/banking77` (local). Build: isolated `CARGO_TARGET_DIR=/tmp/i147-gate` (release), per the sibling-coordination note on the box.

## Canaries (both PASSED — the read is valid)

- **Fit-side refit:** `engramer-rs examples/fit_suite.rs` at `b5c1652` over the SAME dump with `--commit dd598bb` → **byte-identical** to the frozen table (`cmp` clean; 193 docs · 149 rows · 207 entries · orders 1..=3 · l1 0.05 · min_count 2). The ver.0.03 port did not move the correction fit.
- **Literal arm:** **0.3940** == bench 215. **Ungated corrected arm:** **0.3280**, flips **+31/−64**, λ* = 0.001, cal 0.3950→0.7150, base-gated 0.2600 / corrected-gated 0.2020 — ALL equal bench 215 (the in-code guard would have refused any drift and voided the read). The suffix surface is unchanged by the port re-sync.

## Cells (banking77, 500 test / 193 cal applications, one question per case, 77 options)

| arm | outcome |
|---|---|
| literal (raw drafter pick) | **0.3940** (canary ✓) |
| suffix-corrected ungated (λ*=0.001) | **0.3280**, flips +31/−64, law REJECTED (canary ✓ — reproduces bench 215 exactly) |
| corrected × row-gate @ max_fpr 0.05 (PRIMARY) | **UNMEASURABLE** (census floor) |
| corrected × row-gate @ balanced (SECONDARY) | **UNMEASURABLE** (census floor) |

## The census (the deciding cell — printed before any sweep, per the pre-registration)

`applications 141 (helped 67 / hurt 3 / churn 8 / noop 63) · rows-with-support 107 · measurable=false (floor 20/20, unit=application, churn EXCLUDED from the budget)`

**Hurt = 3 < 20** → the FPR budget has no measurable negative class on cal → both gate arms typed UNMEASURABLE; no sweep ran; no τ exists; the law was never adjudicated for the gated arms. Per the pre-registered meaning (verbatim): **"0.0.3 cannot overturn the bench 215 rejection at this data scale; the REJECTED verdict stands."** This is a RESULT, not a gap.

**The census is itself evidence:** the cal split loves the correction (67 helped vs 3 hurt at application grain — cal accuracy 0.395 → 0.715), while the same table on the test split reads +31/−64. The calibration split **cannot see the failure mode that decides the question** — the hurt class it would need to fit a refusal margin is ~20× smaller than the test split's realized hurt. Any admission threshold fitted on this cal (λ, τ, or a learned gate) inherits the blindness; this is the memorization signature of bench 215, now measured at application grain. It is why the 0.0.3-style calibrated admission cannot be trusted FROM cal statistics on this surface — and why the negative-edit law must be adjudicated on a held-out read, which this lane will not spend (the question is retired).

## Scope + in-sample disclosures (pre-registered labels)

- The τ calibration would have been IN-SAMPLE (row scores and τ both on cal; "the 0.05 budget bounds IN-SAMPLE admissions; the TEST read is the only evidence") — moot here: no τ was computed.
- Row-grain translation: this tests the 0.0.3 MECHANISMS moved to correction rows; it says nothing for or against upstream's own routing-surface claims.
- The multi-token continuation guard is N/A on this single-pick surface.
- `cal_set_blake3: aba56db33aa917fa…` (blake3 over sorted cal question texts; full digest in `results.json`) — recorded for future attribution; **no historical comparison exists** (bench 215 did not record one — disclosed).
- Ledger: `.benchmarks/suffix_read_ledger.json` entry 3 (stamp `1797689294`, `--suffix-new-holdout`, supersedes the frozen-table read) — this is the re-adjudication disclosure: same (suite, split) as bench 215, new mechanism set.

## T-verdict

**UNMEASURABLE — the bench 215 REJECTED verdict stands.** The suffix-correction question (Research 716 F2) stays retired; the ver.0.03 port changes nothing about the decision-use verdict. The deferred bytegram sibling (riir-infer 1349) keeps its own consumer gate; this record is evidence for ITS seat-b note (a pre-classifier counted rung needs a different bar — and, per the census, a different calibration source than the cal split).

## Finality verdict (owner-asked, 2026-12-19)

Delegated verdict round 1 **AGREE** (session `19b2dd67-ccc0-4058-8789-7f6da436a6e2`): the UNMEASURABLE close is sound and final. Statistical grounding: with cal hurt n = 3, the smallest false-positive rate a τ threshold can distinguish is ~1/3 — `max_fpr = 0.05` cannot be estimated on this split (zero hurt of 3 still carries a one-sided 95% upper bound ≈ 0.63). Adjudicated paths: (a) split rotation — in-sample, cal lacks the hurt class; (b) oracle-gate read — a third test-split read, and its ceiling needs no read (arithmetic: 0.3940 + 31/500 ≈ **0.456**, not a claim); (c) K-fold over cal+test — every fold overlaps the frozen split; (d) fresh holdout — a new question (banking77-only scope); (f) cross-fit-on-cal — a new mechanism, underpowered (~1 application/row/fold; 107 supported rows / 141 applications), still needing a third test read. **The gate is unproven on this surface, not disproven; the bench 215 REJECTED verdict stands by pre-registration.** Reopen: a fresh-holdout NEW question pre-registering a hurt-count floor ≈ ≥ 3/FPR + cross-fitted out-of-fold calibration from the first read (forward law: riir-infer issue 1349 seat-b).

## Records

- Gate arm + census + sweep + cal pin: `src/harness/runner/suffix_correction.rs` (GateCensus / GateArmRecord / `gate_tau_sweep` / `gated_picks` + the bench 215 canary guard), `src/harness/suffix_table.rs` (`corrections_for_row` — the row-identifying walk; `corrections_for` is its bool spelling).
- Sweep-law unit tests (6): FPR break + admit-nothing sentinel, churn exclusion (budget/utility/τ), half-integer midpoint τ, exact-tie first-seen, zero-support exclusion, the all-breach sentinel resolution.
- Results: `results.json` (`suites[0].modelless.suffix_correction.gate_census` / `.gate_arms` / `.cal_set_blake3`) + `TABLES.md`.
- Cleanup at close: `/tmp/i147-refit.json` (the refit canary artifact), `/tmp/i147-gate` (the isolated target dir).
