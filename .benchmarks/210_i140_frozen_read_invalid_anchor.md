# Bench 210 — Issue 140's frozen views-vs-flat read: INVALID by the arm-A anchor (the instrument refused; hypothesis unadjudicated)

**Status:** MEASURED 2026-12-15, amo exclusive job `01a278df-…ea03508a`, reflex @ `f04c6686` (the executed tree's HEAD, verified in-job before the read; the runner's wrong-tree sentinel still refused the JOB because the spec pinned `772ffaaa` — disclosed below). **The V5 verdict is INVALID by the lane's own anchor law — recorded here as the instrument finding + the diagnostic datum, never as a views-vs-flat answer.**

## The run (issue 140's one frozen test read, consumed)

- Posture: `--corpus-ab @views --suites massive_intent_en`, the t20k datasets, gold corpus 11,314 docs (== Bench 197's arm A exactly), cal slice 200 stratified cases → guards → the single 300-case frozen read.
- **Cal guards: all PASS** — abstention-entropy KL(gold‖synth) **0.0000** both directions (the deterministic paraphrase twins are clean of label leakage by the T3 gate), echo verdict `no-clean-win` (not echo-suspect), determinism true.
- **Frozen read: arm A (gold) 0.78666… vs arm B (views) 0.77**, paired LB95 (B−A) **−0.0419** — B lost by 1.67 pp on the read's own numbers.
- **Excitation (T5, report-only):** A centered 0.8543 / B centered 0.8622 — B higher.
- **Verdict: INVALID** — the ONLY failing leg is the arm-A identity anchor: `|0.78667 − 0.7800| > 1e-6` (`corpus_ab.rs:1353`; the lane's aliveness column: "the instrument is NOT reproducing the anchor"). Every other guard passed. **No views-vs-flat disposition (PASS/NEGATIVE/UNINTERPRETABLE) may be quoted from this read** — the numbers above are diagnostics only, and the "would have been UNINTERPRETABLE" reading (T6's weak-twins branch) is a counterfactual that decides nothing.

## Provenance disclosures

- **Poisoned:** macOS `airportd` (pid 211) ran ~15 s inside the exclusive window (08:53:29–08:53:44Z) — during the `sleep 90` settle, entirely BEFORE the harness's own ~35 s read window (load watch: window HELD under 6). No measurement-window impact; the decide-window lapsed and the job record stands FAILED.
- **Sentinel-refused:** the command pinned the worktree at `772ffaaa` and fetched+switched to `f04c6686` inside the job; sprint!326 T3's wrong-tree sentinel refused the run at end (`green-over-a-foreign-clone laundering class`). The report content is valid evidence of what `f04c6686` computes (in-job `rev-parse` verification + the report's git field agree), but the job is not a blessed measurement. Future runs on this lane pin `--worktree riir-reflex@f04c6686` directly.
- **Substrate provenance (recovered from the job log's mirror manifest):** katgpt-rs @ **`67596747df`** (the exact commit i141 T1 Leg A is pinned to — Leg A compares like with like on the substrate axis), riir-infer @ `11d2223df`, riir-reflexer @ `c6baf05c`; katgpt-core **0.6.1** per the lock pin. The mirror manifest line in `~/riir-bench`'s job log (`01a278df`) is the citation; it is not restated by the harness report itself.
- Two earlier attempts died at runner setup (undeclared sibling → mirrors declared per sprint!326 T2; mirror-root cwd → `cd riir-reflex`).

## Why the anchor missed — attributed provisionally, NOT isolated

The anchor (`PUBLISHED_MASSIVE_A0 = 0.7800`) was published at Bench 052 (the arena re-baseline — the constant's own citation) and **reproduced exactly at Bench 197** (reflex `1796ad6`, katgpt-core **0.5.0**). This run is the same lane at reflex `f04c6686` with katgpt-core **0.6.1** — 196 reflex commits + 39 katgpt-core/src commits in between. Corpus size and posture knobs are identical across the two trees (11,314 docs both; the diff only refactored the knobs into `published_posture()` with the same values). The miss is **2 of 300 cases** (236 vs 234 correct). Candidate causes that all fit: substrate drift (katgpt-core 0.5.0→0.6.1), the `@views` lane's own arm-A construction differing from the incumbent lane's, or another lane-level difference. **The attribution is a hypothesis; the deciding test is filed as Issue 141 T1.**

Precedent: Bench 089 — the same anchor voided a verdict once before; its root cause was a lane-level engine-posture bug, fixed same day, re-run reproduced 0.7800 exactly. The anchor law ("a drift there means the instrument is mis-built, and the verdict is void before it is read") has now fired twice and done its job both times.

**Postscript (2026-12-15, issue 141 T1 — the attribution RESOLVED):** the deciding arm-A test ran both legs (amo exclusive; the incumbent `--corpus-ab` lane, corpus_synth artifact — arm A is artifact-content-independent, and the B-arm numbers reproduced Bench 197's exactly because the i117 synthesis reproduced the 089-era synthesis bit-for-bit). Leg A at `f04c6686` + katgpt-core 0.6.1: arm A **0.7800 EXACTLY**. Leg B at `1796ad6` + katgpt-core 0.5.0 (control): **0.7800 exactly**. The anchor never moved — substrate drift REFUTED; the miss was the `@views` lane's own seat defect (a hand-rolled Seat fed `fit_posture` a labels list in intent-file order; the order-sensitive stratified selection slices fitted nb scale 1 where the published posture selects scale 4). Fixed `2dbbc09b` (the lane consumes `seat::prepare_seat`; posture pin verified). Issue 141 T2's re-baseline is NOT-FIRED — the anchor is alive at the current tree. The two legs' exit-1 job verdicts were a result-parsing shape (the plain lane prints Markdown), post-measurement.

## Design lesson (carried into Issue 141 as a requirement)

The anchor check runs only AFTER the frozen read — an anchor miss burns the hypothesis read. Any future pre-registration on this lane must reproduce the arm-A anchor with an **arm-A-only incumbent read BEFORE arm B is opened**.

## Artifacts

- amo: `~/riir-bench/reflex140/{preflight.log,read/{commit,report.json,harness.log}}` (the consumed read's report; preflight PROVENANCE `power=AC Power load=3.28 swap=3340.25M canary=skipped powermode=0(auto) ane=ok`).
- Committed beside this record: [`210_i140_frozen_read_report.json`](210_i140_frozen_read_report.json) — byte-exact copy of amo's `read/report.json` (sha256 `2b7046e8534a412b0581a3e2f601e2fb51f8682bccb88d3a1b848fbc2c615b4a`; the trailing load-watch line after the JSON object is the runner's own provenance append, kept byte-exact). The earlier session-scratch copy at `/tmp/reflex140-report.json` on m3 no longer exists; this committed copy is the local record of record.
