# Issue 151: Normalization arms — BM25 floor strength + normalized embedder lever (Racine distill)

**Status:** Open — T1/T2 done (Bench 217, the flip gate FIRED); T3/T4 remain
**Claimed:** zed-b79829b7@amo, 1797968564, expires 2026-12-24T19:42:44+00:00
**Routing:** reflex harness/floor lane (`src/bm25_floor.rs`, Research 679 doctrine, Issue 121 instruments) — claimable, no lease held
**Source:** [riir-infer/.research/069_Racine_Retrieval_Normalization_Design_Debt.md](../.research/069_Racine_Retrieval_Normalization_Design_Debt.md) (arXiv:2612.31336)
**Date:** 2026-12-23

## Problem

Two decision-serving surfaces read text with only casefold + edge-punctuation normalization (`src/embed.rs` `fnv1a_word`, `src/bm25_floor.rs` word rule — deliberately the same rule, "apples-to-apples"). The Racine paper shows (1) stemming/stopword normalization is what makes lexical matching reach 0.98 term-variant recall, and (2) a *weaker-than-standard* BM25 is a known measurement hazard: if our floor is N1-class while the literature's BM25 floor is N3/N5-class, existing `FLOOR-PARITY@n` verdicts and engine-over-floor margins may be measured against a handicapped baseline. The BM25 floor doctrine (Research 679; Issue 121 instruments) demands the floor be honest — this issue makes it stronger, then offers the embedder the same normalization as an opt-in lever.

## Deliverables

- [-] **T1. Stemmed-floor arm (report-only):** a `--bm25-floor-stemmed` variant applying stemming to the floor's word rule, run over the standing bench cells (Benches 200/204/205 corpus). DONE — Bench 217: the flag landed (feature `snowball`, the katgpt-core Issue-1285 hoist CONSUMED — no third copy), two-run byte-identical census over the 7-suite standing lane; per-suite deltas + the flip table in `.benchmarks/217_i151_stemmed_floor_flip_census.md`. Notable: xnli_en's stemmed floor is WEAKER (−4.3 pp — over-stemming collides the entailment vocabulary; the Racine lift is not monotone across suites).
- [-] **T2. Floor re-baseline decision gate:** FIRED — one recorded verdict class flips: **semantic_defects `FLOOR-PARITY@102` → `CORPUS-DEFECT`** (stemmed floor 0.5784 → 0.6471, engine deficit −0.98 → −7.84 pp; the parity clause's own 2.0 pp deficit cap refuses the retirement — the N1 floor WAS load-bearing there; McNemar p = 0.169, the cap is the load-bearing arm, as the delegated verdict designed). The four PASS suites stay PASS. Adjudication + caveats in Bench 217 §T2; the bench-205 record is NOT rewritten (record-preserving law) — the next harness re-run adopts the stronger floor only with disclosure, via the T3/T4 lane.
- [ ] **T3. Normalized embedder lever (opt-in, calibration-gate discipline):** feature-gated variant of the hashed-feature embedder adding stem + stopword-minus-`no`/`not` in the FNV path (casefold already in-hash). Pre-registered paired A/B on the harness suites (LB95, one frozen read, `scripts/bench_preflight.sh` provenance). Prior: the paper keeps `no`/`not` precisely because negation carries signal — expect sst5/emotion to punish aggressive stopword removal; that is the interesting arm. T1's xnli_en finding carries forward: stemming alone was NEGATIVE there (−4.3 pp on the floor) — the lever arm should pre-register xnli_en as the suite most likely to punish.
- [ ] **T4. Verdict + demote:** the lever promotes to a standing harness lever only if it wins its pre-registered bar on a suite; otherwise it lands as a recorded negative (the mattr_k_poc posture — kept for replication, never default).

## Proof path

T1/T2's flip-census is the falsifier for the floor claim; T3/T4's frozen read is the gate for the lever. Both report-only until a gate passes.

## Caveats

- Do not touch serving postures or published table rows in this issue; the laya/ENC lanes are out of scope (checkpoint tokenizers are frozen by parity law).
- Reflex is public: this issue describes measurement methodology only.
