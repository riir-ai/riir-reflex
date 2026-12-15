# Bench 211 — Issue 142's frozen views-vs-flat read at the repaired posture: UNINTERPRETABLE (weak twins) — the first valid read of the hypothesis

**Status:** MEASURED 2026-12-15, amo exclusive, reflex @ `c56d444d` (the repaired instrument: the seat derivation fix `2dbbc09b` + the posture guard `8ac22de` + the guard-arm fix `c56d444d`), job `01a279b9-6dbb-7b81-81b0-4d82c2b486d5` (the frozen read) after job `01a279b9-3d30-7742-927a-d797a90f9922` (the T0 pre-read anchor — **PASS**: `gold 0.7800` exact, same tree). **Verdict: UNINTERPRETABLE — the deterministic twins were too weak to test the views hypothesis, never a negative on views** (i140 T6's third branch, applied at a valid instrument for the first time).

## The read (T0-gated, single-use, one frozen 300-case test read)

- **T0 pre-read (job `…9922`):** the incumbent arm-A anchor at the same tree — `gold 0.7800` EXACTLY (`T0 ARM-A ANCHOR: PASS`, 68 s). The attempt-1 refusal of the read job (`…5dce` first queue) was the `8ac22de` guard's own head/ridge arms misreading "selected 0" as None — fixed `c56d444d`, the read never taken, the evidence preserved as `read.attempt1/` on amo.
- **The ladder (cal-side, in-run):** matches the published face exactly — head selected 0, nb **scale 4 α observed-laplace** (the i140-missed posture), oc DECLINED, ridge selected 0. The structural guard (`8ac22de` + `c56d444d`) held it.
- **Cal guards: ALL PASS** — abstention-entropy KL(gold‖synth) **0.0000** both directions (the deterministic paraphrase twins are clean of label leakage), echo verdict `no-clean-win` (not echo-suspect), determinism true, abstention pass.
- **Frozen test read:** arm A (gold) **0.7800** — the anchor held through the full views run for the first time — vs arm B (views) **0.77667**, paired LB95 (B−A) **−0.0319**; cal face 0.5450 → 0.5250 (LB95 −0.0539). Abstain 0.5133 → 0.52.
- **T5 excitation (report-only):** A raw 0.8307 / centered 0.8543; B raw 0.8390 / centered **0.8622** — B's spread IMPROVED while accuracy read NEGATIVE-direction.
- **Generator disclosure:** 5,675 sources → 1,357 unchanged twins stayed in budget; 5,636 replaced rows actually changed (`paraphrase_docs`, seed 140, labels never moved).
- Load watch (sprint!136): window HELD under 6 (`load_mid_run_max=3.38`).

## The verdict chain (the lane's own logic, valid instrument)

`!PASS` (B < A with paired LB95 < 0) ∧ `eb.centered > ea.centered` → **UNINTERPRETABLE**: the geometry readout improved on B while the decision accuracy did not — the twins carry usable spread but too weak a decision signal. Per the pre-registration: **weak-twins-uninterpretable, never a negative on views**; no re-tunes; the hypothesis is neither confirmed nor refuted by this read.

## Disposition (T6, applied)

- The view-augmented construction does NOT become a synth-lane intake option (that needed PASS).
- The negative-of-record is on the TWINS' STRENGTH, not on views: any future test of the hypothesis needs a stronger twin generator (e.g. hosted-teacher paraphrases) — which is, per i140 T6's law, its OWN new pre-registered experiment (own issue, own read), never a rescue or a re-tune of this one.
- The instrument lessons are structural: the seat-derivation fix + the posture guard mean an arm-A miss can no longer burn a hypothesis read silently (the guard refuses pre-read; the pre-read anchor assert is the experiment's own duty, discharged here at the same tree).

## Provenance

- amo exclusive, both jobs `01a279b9-*`; box: load watch HELD; the preflight discipline was not pre-registered for this lane (accuracy read, load-invariant per Bench 197's own note) — the run's PROVENANCE is the rig job's environment + the load watch line.
- amo artifacts: `~/riir-bench/i142/{preread/armA.md,read/{commit,report.json,harness.log}}`; attempt-1 evidence `read.attempt1/` (the guard misread, `c56d444d`'s fix).
- The report.json carries the load-watch trailer after the JSON (the lane's stdout shape — parsers strip it).
