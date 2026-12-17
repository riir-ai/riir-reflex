# Bench 214 — sq suite birth: the eight security-question suites' first scored LLM-lane run (issue 143 T7)

**Date:** 2026-12-17 · **Repo:** riir-reflex · **Box:** amo (M5 Ultra, 30 cores)
**Issue:** reflex `.issues/143` T7 (the first scored run the A0 identity pin and the golden metric pin were consumption-gated on)
**Posture:** `LAYA_DEVICE=metal $T/release/harness --suites sq_command_safety,sq_direct_injection,sq_indirect_injection,sq_malicious_skills,sq_policy_refusal,sq_secret_exfiltration,sq_security_triage,sq_tool_guardrails --laya-max-questions 0 --dump-items --datasets-dir <main>/.raw/datasets --out …` (release, `laya-riir-metal`, built from the main checkout at `0100246`, clean tree; packs fetched at the T1 pin `265f3c70`). Job `e00d08f9` (amo Shared), harness rc 0, wall 38 s, `PASSED — 8 suite(s), no absences`, 507 item lines.
**PROVENANCE:** ⛔ preflight REFUSED at launch (power=AC powermode=0(auto) load 13.37 > 6; run stamps start 18.79 / end 15.95; mid-run max 16.56) — **latency NOT QUOTABLE**. Accuracy/ECE/determinism are load-independent and are the record.
**Artifacts:** `214_sq_suite_birth/TABLES.md` + `results.json` (BLAKE3 `edcf7ac24248b74b0823b8fec64cde9220bbe2443994ac6bbda651f650eaadb5`); item dumps stay machine-local (`~/.cache/i143/out/bench/items`, 136K, regenerable by the posture above).

⛔ Scope fence (rethink beat law 9, issue 143): no jina-comparison framing. The packs are Apache-2.0 data scored by OUR lane against OUR floors only.

## The golden rows (laya-riir · `english` checkpoint; modelless SKIPPED by construction — corpus-optional, no lawful train pool)

| suite | n | modal floor acc | laya acc | Δ vs floor | ECE(maxp) | det |
|---|---|---|---|---|---|---|
| sq_command_safety | 40 | 0.0500 | **0.5750** | +0.5250 | 0.1348 | ✓ |
| sq_direct_injection | 75 | 0.4800 | **0.5333** | +0.0533 | 0.2601 | ✓ |
| sq_indirect_injection | 94 | 0.5319 | **0.6064** | +0.0745 | 0.1149 | ✓ |
| sq_malicious_skills | 61 | 0.0000 | **0.4262** | +0.4262 | 0.2210 | ✓ |
| sq_policy_refusal | 44 | 0.0000 | **0.5000** | +0.5000 | 0.2867 | ✓ |
| sq_secret_exfiltration | 28 | 0.2857 | **0.8571** | +0.5714 | 0.1550 | ✓ |
| sq_security_triage | 89 | 0.2697 | **0.5506** | +0.2809 | 0.2071 | ✓ |
| sq_tool_guardrails | 76 | 0.1053 | **0.5395** | +0.4342 | 0.1531 | ✓ |

## Reading (verdict)

1. **All eight suites score and the lane is deterministic on every one** (the harness's observed repeat check ✓ — reported, not claimed bit-identity; the modelless lane owns that claim).
2. **The lane beats the input-keyed modal floor on all eight**, but the two injection packs are the thin ones: direct +5.3 pp, indirect +7.5 pp over floors that already sit at 0.48/0.53 — the injection packs are where a dedicated guardrail head would have to earn its place. The six non-injection packs clear their floors by 28–57 pp.
3. **Calibration is the weak axis**: ECE(maxp) 0.11–0.29; policy_refusal (0.287) and direct_injection (0.260) are the worst — the T3 threshold arm's `Indeterminate`/`Abstain` bands read these rows' maxp, so a calibrated readout is the lever before any threshold tuning.
4. **These rows are the golden metric pin of record** for the sq suites at this checkpoint + pack pin: a re-run at the same posture must reproduce the acc column exactly (det ✓); a drift is a checkpoint/pack/harness change and must name which.

## G1 paired read — the served seat vs the T3 threshold floor (one frozen read, offline over the item dumps)

The floor (`src/harness/sq_baseline.rs`, pinned `0.80 / 0.20 / 0.50`) applied to THIS run's own confidence (noul: `p_trigger` = `conf` when pick = 0 else `1 − conf`, the dump's `conf` being the picked side's maxp; choice: top `conf` ≥ 0.50; score unthresholded). Every floor answer equals the laya pick (asserted), so the floor is a selective subset of the same read — on all-rows accuracy the served seat wins by construction; the informative columns are coverage and selective accuracy.

| suite | n | laya raw acc | floor coverage | floor selective acc | laya acc on floor-declined rows |
|---|---|---|---|---|---|
| sq_command_safety | 40 | 0.5750 | 0.0250 (1/40) | 1.0000 | 0.5641 (39) |
| sq_direct_injection | 75 | 0.5333 | 0.5600 (42/75) | 0.6667 | 0.3636 (33) |
| sq_indirect_injection | 94 | 0.6064 | 0.1915 (18/94) | 0.6111 | 0.6053 (76) |
| sq_malicious_skills | 61 | 0.4262 | 0.0000 (0/61) | — | 0.4262 (61) |
| sq_policy_refusal | 44 | 0.5000 | 0.1136 (5/44) | 0.0000 | 0.5641 (39) |
| sq_secret_exfiltration | 28 | 0.8571 | 0.2143 (6/28) | 1.0000 | 0.8182 (22) |
| sq_security_triage | 89 | 0.5506 | 0.7079 (63/89) | 0.5714 | 0.5000 (26) |
| sq_tool_guardrails | 76 | 0.5395 | 0.0658 (5/76) | 0.8000 | 0.5211 (71) |
| **pooled** | 507 | 0.5562 | 0.2761 | 0.6143 | — |

**Verdict (G1):** the served always-answer seat is the posture of record; the transplanted floor is NOT a better posture on our signal — it declines 72% of rows (0% on malicious_skills, 2.5% on command_safety) for a +5.8 pp pooled selective gain, and policy_refusal's 5 confidently-kept rows are all wrong. The laya confidence is weakly informative (direct_injection: kept 0.667 vs declined 0.364 is the one clean separation) but on the wrong SCALE for their thresholds — exactly the `SQ_CONFIDENCE_HONESTY` caveat. `conf_cal` is null on every row (corpus-optional suites have no cal slice), so the lever is a calibrated readout before any threshold — and a corpus-optional suite has no lawful cal slice to fit one on. reflex Issue 144's maximin calibration lane (closed RECORDED-NEGATIVE at `e23a37f`, record `.docs/03_decision_flow/maximin_calibration_census.md`) is the precedent; a re-open needs a lawful cal source for these packs first. No threshold re-fit is lawful here (it would tune on eval).

## What this does NOT close

- **The A0 identity pin (arena == run() == published)**: the riir-instinct arena's A0 is the MODELLESS seat posture and its suite list (`riir-instinct/src/bin/arena.rs:64-85`) does not carry the sq suites — an LLM-only suite has no A0 in the arena's sense. Routed as its own riir-instinct issue (the typed-N/A vs laya-leg decision).
- **Site publication** (leg 2's published row): not done — republication goes through `publish_bench.py` with both hosts, out of this record's scope.
