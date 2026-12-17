# Bench 213 — Truncation-ceiling probe (riir-train Plan 484 T0)

**Date:** 2026-12-17 · **Box:** amo (M5 Ultra) · **Posture:** Metal laya lane (`twt_profile,laya-riir-metal`, `LAYA_DEVICE=metal`), english F16 weights (default variant), 29 stages (embedding + 28 layers; ½ = stage 14, ¾ = stage 21, full = 28) · ≤100 eval / ≤200 cal case(s)/suite · instrument `--truncation-probe` at reflex `8672383` · sidecar: `truncation_ceiling_probe/{truncation_probe.json,TRUNCATION_PROBE.md}`

**Load disclosure (sprint!136 watch):** `load_mid_run_max=27.32` — the box carried 3 concurrent shared compile lanes through the window. This cell asserts NO timing: every number is an accuracy/retention read (deterministic head fits + deterministic forwards; load-invariant axes). The out-of-spec watch line is recorded as the disclosure, not a refusal — the launch-gate latency discipline binds timing claims only, and this record makes none.

**Provenance note (the T0.1 job):** the rig-queued first attempt (`agent-mail` job `fd1bde3f`) failed exit 2 — the harness was built without `laya-riir-metal` while `LAYA_DEVICE=metal` was set (fail-loud config refusal, correct behavior). Re-run manually from the main clone at the same commit with the correct feature set. The stale-binary path trap (`/tmp/plan484/release/harness` vs the fresh `/tmp/plan484/release/release/harness` under `CARGO_TARGET_DIR=/tmp/plan484/release`) cost one wasted run — recorded here so the next cell doesn't repeat it.

## What ran (Plan 484 T0.1)

Per (case, question) of each seated suite: one `encoder_forward_capture` (the Issue-1106 seam) pooling EVERY stage two ways — MEAN over positions and LAST position — so one forward yields the whole depth curve. Per suite × pool × stage, one-vs-rest `DynLabelHeads` (deterministic SGD, sigmoid never softmax) are REFIT on the suite's cal slice and read on the eval stride. The control is the SAME refit at full depth, so retention isolates DEPTH, not head-fitting noise. The seated gold overlay applied to BOTH lanes (typed_decisions: 15 rows relabelled, issue 126 / Bench 202 addendum). The serving pick (`system_one`) rides beside as the incumbent reference.

## The board

| suite | pool | cal q | eval q | labels | unseen | serving | ½ (stage) | ¾ (stage) | full | ret ½ | ret ¾ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| typed_decisions | Mean | 300 | 300 | 25 | 2 | 0.367 | 0.450 (14) | 0.447 (21) | 0.447 | 1.007 | 1.000 |
| typed_decisions | Last | 300 | 300 | 25 | 2 | 0.367 | 0.480 (14) | 0.483 (21) | 0.463 | 1.036 | 1.043 |
| ag_news | Mean | 200 | 100 | 4 | 0 | 0.900 | 0.530 (14) | 0.400 (21) | 0.470 | 1.128 | 0.851 |
| ag_news | Last | 200 | 100 | 4 | 0 | 0.900 | 0.480 (14) | 0.570 (21) | 0.460 | 1.043 | 1.239 |
| emotion | Mean | 200 | 100 | 6 | 0 | 0.540 | 0.240 (14) | 0.100 (21) | 0.270 | 0.889 | 0.370 |
| emotion | Last | 200 | 100 | 6 | 0 | 0.540 | 0.270 (14) | 0.350 (21) | 0.260 | 1.038 | 1.346 |
| prompt_injections | Mean | 100 | 58 | 2 | 0 | 0.724 | 0.810 (14) | 0.862 (21) | 0.879 | 0.922 | 0.980 |
| prompt_injections | Last | 100 | 58 | 2 | 0 | 0.724 | 0.862 (14) | 0.897 (21) | 0.793 | 1.087 | 1.130 |
| xnli_en | Mean | 200 | 100 | 3 | 0 | 0.870 | 0.200 (14) | 0.200 (21) | 0.870 | **0.230** | **0.230** |
| xnli_en | Last | 200 | 100 | 3 | 0 | 0.870 | 0.200 (14) | 0.860 (21) | 0.840 | **0.238** | 1.024 |
| massive_intent_en | Mean | 200 | 100 | 60 | 0 | 0.720 | 0.100 (14) | 0.080 (21) | 0.080 | 1.250 | 1.000 |
| massive_intent_en | Last | 200 | 100 | 60 | 0 | 0.720 | 0.190 (14) | 0.230 (21) | 0.200 | 0.950 | 1.150 |
| banking77 | Mean | 200 | 100 | 77 | 0 | 0.450 | 0.120 (14) | 0.050 (21) | 0.030 | 4.000 | 1.667 |
| banking77 | Last | 200 | 100 | 77 | 0 | 0.450 | 0.020 (14) | 0.020 (21) | 0.030 | 0.667 | 0.667 |
| semantic_defects | Mean | 18 | 51 | 6 | 0 | 0.314 | 0.157 (14) | 0.157 (21) | 0.157 | 1.000 | 1.000 |
| semantic_defects | Last | 18 | 51 | 6 | 0 | 0.314 | 0.157 (14) | 0.157 (21) | 0.157 | 1.000 | 1.000 |

skipped: sst5 — "no choice/noul captures" (score-only suite: every question is Score kind; a refit head has no honest score target in this readout — the probe's documented skip, not a failure).

**Honest-floor disclosure (noise-dominated rows):** banking77's full-depth control reads 0.03 (77 labels vs 200 cal cases — the heads barely fit; ratios on it are noise, the 4.00 is the floor artifact); massive_intent_en's control reads 0.08 (60 labels); semantic_defects is flat 0.157 at EVERY stage (18 cal cases, 6 labels — degenerate). The min-retention that drives the branch is NOT from these rows.

## T0.2 — the pre-registered branch

min ½-depth refit retention: **mean-pool 0.230 · last-pool 0.238** — both from xnli_en, a clean row (control 0.87, 3 labels, 200 cal cases).

**Branch: TRAIN — ½-depth refit retention 0.238 < 0.95 on at least one seated suite ⇒ Phase 1 justified.** The no-training seam-only branch is REFUSED by the pre-registered bar; the measured GAP is the baseline the Phase-2 curriculum must beat (the ½-depth curve above, not the 0.95 bar alone).

The sharper shape behind the branch: **¾ depth is nearly free** — Last-pool retention ≥ 1.0 on five suites (typed 1.043, xnli 1.024, massive 1.150, prompt 1.130, emotion 1.346). **½ depth is where fine-grained suites break** (xnli 0.238, banking77 floor-bound) while coarse suites hold (≥ 0.89 retention on 6 of 8 at Mean or Last). The curriculum's named target: the ½-depth collapse class, xnli_en first among them.

**Pooling finding (feeds Phase 1/3 design):** LAST pooling dominates MEAN on the collapsed suite exactly where it matters — xnli at ¾ depth: Last 1.024 vs Mean 0.230. Mean-over-positions dilutes the late-layer signal on this checkpoint; the early-exit read (T1.1/T3.1) should pool LAST.

## T0.3 — trough fingerprint vs retention (the Bench-157 join)

Bench 157's settle-depth fingerprint (trough p50, CPU posture) beside this cell's ½/¾ retention (Metal):

| suite | trough p50 (157) | ret ½ (best pool) | ret ¾ (best pool) | reading |
|---|---|---|---|---|
| typed_decisions | 3 | 1.036 | 1.043 | holds everywhere |
| ag_news | 3 | 1.128 | 1.239 | holds |
| emotion | 2 | 1.038 | 1.346 | holds (Mean-tail collapse beside) |
| prompt_injections | 3 | 1.087 | 1.130 | holds |
| xnli_en | **2** | **0.238** | 1.024 | **the counterexample** |
| massive_intent_en | 2 | 0.950 | 1.150 | near-floor noise |
| banking77 | 4-or-never (79%) | 0.667 | 0.667 | head-fit floor, not depth |
| semantic_defects | 3 | 1.000 | 1.000 | degenerate control |
| sst5 | 2 | — (score-only, skipped) | — | — |

**Recorded finding: the stability trough does NOT fingerprint truncation survivability.** xnli_en settles EARLIEST (trough p50 = 2, tied with emotion/massive) yet has the WORST ½-depth retention (0.238) — its Last-pool signal recovers exactly at the ¾ cut (stage 21), i.e. its decision needs the LATE tail that Bench 157 measured re-accelerating (final layers ≈ 90–130 l2). banking77's late-or-never trough reads as a different stream shape (157's own note) but here its failure is the head-fit floor, not depth. This closes the loop on 157's distinction — depth-as-confidence was NEGATIVE, and now depth-as-representation-ceiling is measured suite-dependent in a way the trough does not predict. The checkpoint-fingerprint artifact 157 named as a keeper extends with these curves: **the fingerprint that matters for truncation is the suite's tail-dependence, which only a truncated-refit readout (this probe) measures.** The growing-depth curriculum (Plan 484 Phase 2) targets exactly the tail-dependence class.

## Verdict

Plan 484 Phase 0 (KILL GATE) LANDED: the ceiling is measured, the seam-only branch is refused, Phase 1 is justified with 0.238 as the baseline-to-beat. No serving edit, no exit-code coupling (report-only instrument, unchanged). Next: Plan 484 T1.2's latency projection (the ≥ 1.3× bar at the exit depth) — a TIMING claim; needs the quiet-box preflight posture, its own cell.
