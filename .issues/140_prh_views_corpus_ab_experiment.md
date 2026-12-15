# Issue 140: EXPERIMENT — view-augmented corpus (paraphrase twins) vs flat corpus through the corpus-ab V5 gate
**Status:** T1–T2 frozen in `0d82dce2`. Harness `f04c6686` re-queued on amo (8cafe78a: undeclared sibling; 257a4406: mirror-root cwd; 9763ea03508a live with both fixed). T3–T6 await results and disposition.
**Claimed:** codex-views@m3, 1797319487, expires 2026-12-17T07:24:47Z

**Source:** `../katgpt-rs/.research/713_PRH_Good_Views_Pair_Free_Rotation.md`. The paper's law: positive pairs = two observations of one scene dominate sample count for alignment-type learning (42× fewer samples than NTP on the same corpus).

**⚠ Attribution limit (read first):** reflex ships NO contrastive/pair-consuming learner — the corpus is consumed by retrieval + drafter scoring, not by an objective with positive pairs. So this experiment tests whether **view-redundant corpora improve decision quality** (a corpus-composition / augmentation effect). A PASS credits corpus composition, NOT the PRH views law directly — the PRH-faithful version needs a learner that consumes positives, which reflex does not ship (named here, out of scope). The title says view-augmented, not views-law, for that reason.

**Vehicle (all existing, grep-verified):** `src/bin/harness.rs` `--synth-corpus` / `--corpus-ab` (V5 gate: paired LB95, one frozen test read), `runner/{synth,corpus_ab,echo_gates}.rs`, and `src/harness/paraphrase.rs` — the deterministic train-pool-only paraphrase generator (labels never move) as the twin arm.

## The pre-registration (write the arms BEFORE any read)

- [x] **T1 — Arm definitions**: **Scene = the original item** (the paper's "one source, several observations" — NOT a label class; grouping by label would be supervised-contrastive grouping, a different lever). Views = the item + its paraphrase twins. Arm A (control) = the suite's flat corpus, N distinct items, incumbent construction. Arm B (treatment) = view-augmented corpus at the SAME total size N: ~N/2 distinct sources, each represented by the original + 1 twin (2 views per source; the equal-N consequence is stated up front: **B halves the distinct-source count — this cell is a views-vs-diversity trade, and the bar below reads it as such**). Twins via `harness/paraphrase.rs` deterministic arm (labels never move); a hosted-expert arm is NOT part of this experiment (see T6). Disclose twin-generator provenance in the run (the paper's own contamination caveat: its caption twins were LLaVA-generated through a CLIP vision encoder — our arms must state their generator and hold it fixed).
- [x] **T2 — Budget-equality pin**: identical corpus size, identical engine posture, identical seeds' discipline; tuning budget EQUAL across arms (the paper tuned only its good-view arm — we must not repeat that; record any arm-specific knob and why).
- [ ] **T3 — Echo gates BEFORE any test read**: run the lane's echo machinery (`runner/echo_gates.rs`) on both arms — a paraphrase-based construction is exactly the shape the echo gates exist to police (features that read label content die here). ECHO = the lane dies, no test read.
- [ ] **T4 — ONE frozen test read** through `--corpus-ab` V5 (paired LB95). Pre-registered bars, read as the views-vs-diversity trade T1 declares: B ≥ A with paired LB95 > 0 = PASS (view redundancy helps composition — credited to corpus composition per the attribution limit, not to the PRH law); inside seed noise = NEGATIVE (record it); B < A = NEGATIVE + keep the corpus flat.
- [ ] **T5 — Secondary readout (report-only, same run)**: corpus geometry per arm — `data_probe` excitation census (Issue 1273's T1 when it lands; else effective_rank + avg_cosine) — so the result carries a WHY, not just a win/loss.
- [ ] **T6 — Disposition**: PASS → view-augmented construction becomes a named intake option for the synth lane (its own lane task); NEGATIVE → file the negative in `.benchmarks/` and close; **UNINTERPRETABLE** → deterministic arm reads NEGATIVE while T5's geometry readout IMPROVED (better spread/excitation on B): record as weak-twins-uninterpretable, never as a negative on views — the twins were too weak to test the hypothesis, not the hypothesis refuted. A hosted twin arm may test the same hypothesis ONLY as a NEW pre-registered experiment (own issue, own frozen read) — never as a rescue of this one; do not open the hosted arm to rescue a failing deterministic arm. Either way one frozen read, no re-tunes.

## Proof path (pre-registered)

The corpus-ab V5 gate IS the proof path (paired LB95 + echo gates + one frozen read — the lane's own standing discipline). Falsifier = T4's NEGATIVE branch; the UNINTERPRETABLE branch (T6) is the honest third verdict for the weak-twins case. Cost gate: the deterministic paraphrase arm is zero-hosted-cost; this experiment does NOT open a hosted arm (T6 names the only lawful path to one — a new pre-registered experiment).

## Relation to other filings

- `katgpt-rs/.issues/1273` (SADL excitation census): supplies T5's secondary readout.
- `katgpt-rs/.issues/1274` (kNN-overlap probe): a LATER consumer — if the views corpus wins, the view-geometry across paraphrase twins is a natural probe surface. Not a dependency of this experiment.

## Frozen protocol (codex-views@m3, before reading cases)

- [x] T1. Use MASSIVE English, the Bench 197 default engine with the registry cap of 48 rows per label and shared gold-fit posture. Preserve every gold training row in A. In B, within each label retain the first row of every consecutive pair, replace the second with its twin and keep an unpaired last row intact. Preserve row order and label counts. Use only retained originals as the same-label token source in `paraphrase_docs`, seed 140. Unchanged twins stay in the budget and their count is disclosed.
- [x] T2. Zero arm-specific tuning. Freeze corpus size and per-label counts before either evaluation. Use the same stratified 200 calibration cases for preflight, followed only on success by the single 300-case evaluation. Fit once on gold. Refuse an arm-A miss of 0.7800, a changed corpus or a label-universe mismatch.
- [ ] T3. Apply the existing entropy KL ≤ 0.05 and word-dropout echo gates to the calibration slice before opening frozen test cases. Refuse an echo or a calibration split mismatch. Apply the same guards again on the frozen read.
- [ ] T4–T6. Use V5 and the stated three-way disposition. Measure report-only excitation of the 256-dimensional document embeddings on each full pool (gain 1, energy floor 1e-12). Improvement means strictly higher centered excitation. No hosted model and no additional seed.

## Execution record

- [x] Scoped Clippy and all seven corpus A/B tests passed, including discarded-text isolation. Verified the training shard is present on amo.
- [x] First exclusive `01a2789f-…8cafe78a` FAILED at worktree setup — amo's runner refused the undeclared sibling `katgpt-rs` (sprint!326 T2 mirror law). The command never ran: `~/riir-bench/reflex140/` absent on amo, no preflight, no `read` — not a repeated evaluation read.
- [x] Retry `01a278b3-…257a4406` (mirrors declared: `katgpt-rs@67596747df`, `riir-infer@11d2223df`, `riir-reflexer@c6baf05c5` — pushed origin/develop tips) FAILED at the command's first statement, 21 s in: under `--mirror` the job cwd is the MIRROR ROOT (`/Users/katopz/git/.agent-mail-mirror-<id>`), not the repo worktree — `test -f .git` refuses there. No preflight, no `read` — still not a repeated read.
- [ ] Collect amo exclusive job `01a278df-…9763ea03508a` (retry of 257a4406: identical command + mirrors, plus `cd riir-reflex` into the mirror's repo worktree as the runner's header directs; 15m estimate, 2h timeout, notify `codex-views@m3`). Collect `~/riir-bench/reflex140/preflight.log` and `read/{commit,report.json,harness.log}` from that directory. The job creates `read` exclusively after preflight. If present, inspect the log before any recovery. Never repeat an evaluation read.
