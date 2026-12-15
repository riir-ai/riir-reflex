# Issue 142: EXPERIMENT — the views-vs-flat hypothesis re-test at the repaired posture (the i140 law, re-registered clean)

**Status:** Filed from issue 141's close (T1 answered: views defect, fixed `2dbbc09b`). Pre-registered BEFORE any read. T1–T2 frozen; T3 awaits exclusive execution.
**Claimed:** codex-views@m3, 1797331919, expires 2026-12-17T10:51:59Z

**Source:** issue 140's hypothesis (view-augmented corpus vs flat corpus through the corpus-ab V5 gate — MASSIVE English), unadjudicated at Bench 210 because the views lane's own seat defect moved arm A off the published anchor. Issue 141 T1 proved the incumbent lane reproduces the anchor exactly at the current tree (substrate refuted); the defect is fixed (`2dbbc09b`: run_view_ab consumes `seat::prepare_seat` — the ONE derivation; the posture pin verifies nb scale 4 / observed-laplace). This issue RE-REGISTERS the same hypothesis under the repaired instrument — a new pre-registered experiment with its own frozen read, per the law (never a rescue of i140; i140 stays closed).

## The attribution limit (carried from i140 verbatim)

Reflex ships NO contrastive/pair-consuming learner — the corpus is consumed by retrieval + drafter scoring. This experiment tests whether **view-redundant corpora improve decision quality** (a corpus-composition effect). A PASS credits corpus composition, NOT the PRH views law. Title says view-augmented, not views-law.

## The pre-registration (arms before any read)

- [ ] **T0 — pre-read instrument asserts (refuse before the frozen read on any miss):**
  - The posture ladder assert is STRUCTURAL: the views lane refuses a non-published posture selection before any read (`8ac22de` — the guard asserts nb scale 4 / observed-laplace / bag / no noul; head + ridge unselected). The ladder lines are still captured from harness.log and quoted in the record.
  - The arm-A anchor reproduction: the incumbent lane's arm A at THE FIX's tree reads **0.7800 exactly** (an arm-A-only incumbent read — leg A measured it at `f04c6686`; this cell re-measures at the fix commit `2dbbc09b`, whose diff touches only the views path — the read asserts the claim). Miss = refuse before arm B.
- [ ] **T1 — arms (unchanged from i140's frozen T1):** Arm A = the suite's flat corpus (N distinct items, the incumbent construction — now THE seat's). Arm B = view-augmented at the SAME total size N: ~N/2 distinct sources × (original + 1 twin) via `harness/paraphrase.rs`'s deterministic arm (labels never move, seed 140, unchanged twins stay in budget and are disclosed). The equal-N consequence stands: B halves the distinct-source count — a views-vs-diversity trade, read as such.
- [ ] **T2 — budget-equality pin (unchanged):** identical corpus size, engine posture, seeds' discipline; zero arm-specific tuning; the stratified 200-case calibration preflight, then ONE 300-case frozen read; fit once on gold; refuse an arm-A miss of 0.7800, a changed corpus, or a label-universe mismatch.
- [ ] **T3 — echo gates BEFORE the test read** (the lane's own machinery, applied at cal AND at the frozen read): entropy KL ≤ 0.05, word-dropout; ECHO = the lane dies.
- [ ] **T4 — ONE frozen test read** through `--corpus-ab @views` V5 at the fix tree: B ≥ A with paired LB95 > 0 = PASS (credited to corpus composition per the attribution limit); inside seed noise = NEGATIVE; B < A = NEGATIVE, corpus stays flat.
- [ ] **T5 — secondary readout (report-only, same run):** full-pool excitation per arm (the report carries it) — the WHY beside the verdict.
- [ ] **T6 — disposition:** PASS → the view-augmented construction becomes a named intake option for the synth lane (its own lane task); NEGATIVE → the negative lands in `.benchmarks/` and closes; UNINTERPRETABLE (deterministic arm NEGATIVE while excitation IMPROVED) → weak-twins-uninterpretable, never a negative on views. One frozen read, no re-tunes. The third-outcome rule (disposition verdict 8541d37e amendment 1): an arm-A read that lands on NEITHER 0.78667 NOR 0.7800 says nothing about any cause — investigate before any disposition; the read's disposition stays gated.

## Proof path + cost gate

The corpus-ab V5 gate IS the proof path (paired LB95 + echo gates + one frozen read). The deterministic paraphrase arm is zero-hosted-cost; no hosted twin arm opens (i140 T6's law carries over: a hosted arm would need its OWN new pre-registered experiment).

## Execution notes

- Rig: amo exclusive (the t20k training shard + the restored sidecar live there: `.raw/corpus_synth/massive_intent_en_synth.jsonl` is NOT this experiment's artifact — the views lane synthesizes internally; the artifact path is only the incumbent arm-A cell's input).
- Worktree law: pin `--worktree riir-reflex@<fix-sha>` DIRECTLY; mirrors per sprint!326 T2 (`katgpt-rs@67596747df…,riir-infer@…,riir-reflexer@…`). The run tree: `c56d444d` or its docs-only descendants (the code is `2dbbc09b` + the `8ac22de` guard + the `c56d444d` guard fix; docs-only descendants never move the code).
- The plain `--corpus-ab` lane prints MARKDOWN (not JSON) — any result-parsing line must match the Markdown shape (`gold 0.7800 → synth … · LB95 …`; the i141 leg jobs' exit-1 was exactly this class).
- Results: `~/riir-bench/i142/{preread,read}` on amo; the frozen read is single-use (the job refuses if `read/` exists).
- QUEUED (2026-12-15): T0 pre-read job `01a2798f-…982ef` → **PASS** (`gold 0.7800` exact at `fa3b649e`, 68 s) → the frozen-read job `01a2798f-…5dce`: attempt 1 REFUSED PRE-READ by the `8ac22de` posture guard — **the guard's own head/ridge arms misread "selected 0" as None** (the dataset-path selections carry Some(scale 0); the ladder lines matched the published face exactly, report.json EMPTY — the read was never taken). Fixed `c56d444d` (the guard accepts Some(scale 0) or None; the pin test asserts the guard's full set, 54s release PASS). The attempt-1 evidence is preserved as `read.attempt1/` on amo; the re-queue runs BOTH jobs at `c56d444d` (the anchor re-measured at the same tree as the read — same-tree T0+read pair), the ordering still enforced by the anchor artifact.
