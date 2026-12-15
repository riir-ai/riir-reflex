# Issue 140: EXPERIMENT — view-augmented corpus (paraphrase twins) vs flat corpus through the corpus-ab V5 gate

**Status:** Open — pre-registered experiment (Research 713, arXiv:2610.39302); unclaimed — the synth-corpus/corpus-ab lane owns it; twin generation via the deterministic paraphrase module by default.

**Source:** `../katgpt-rs/.research/713_PRH_Good_Views_Pair_Free_Rotation.md`. The paper's law: positive pairs = two observations of one scene dominate sample count for alignment-type learning (42× fewer samples than NTP on the same corpus).

**⚠ Attribution limit (read first):** reflex ships NO contrastive/pair-consuming learner — the corpus is consumed by retrieval + drafter scoring, not by an objective with positive pairs. So this experiment tests whether **view-redundant corpora improve decision quality** (a corpus-composition / augmentation effect). A PASS credits corpus composition, NOT the PRH views law directly — the PRH-faithful version needs a learner that consumes positives, which reflex does not ship (named here, out of scope). The title says view-augmented, not views-law, for that reason.

**Vehicle (all existing, grep-verified):** `src/bin/harness.rs` `--synth-corpus` / `--corpus-ab` (V5 gate: paired LB95, one frozen test read), `runner/{synth,corpus_ab,echo_gates}.rs`, and `src/harness/paraphrase.rs` — the deterministic train-pool-only paraphrase generator (labels never move) as the twin arm.

## The pre-registration (write the arms BEFORE any read)

- [ ] **T1 — Arm definitions**: **Scene = the original item** (the paper's "one source, several observations" — NOT a label class; grouping by label would be supervised-contrastive grouping, a different lever). Views = the item + its paraphrase twins. Arm A (control) = the suite's flat corpus, N distinct items, incumbent construction. Arm B (treatment) = view-augmented corpus at the SAME total size N: ~N/2 distinct sources, each represented by the original + 1 twin (2 views per source; the equal-N consequence is stated up front: **B halves the distinct-source count — this cell is a views-vs-diversity trade, and the bar below reads it as such**). Twins via `harness/paraphrase.rs` deterministic arm (labels never move); a hosted-expert arm is NOT part of this experiment (see T6). Disclose twin-generator provenance in the run (the paper's own contamination caveat: its caption twins were LLaVA-generated through a CLIP vision encoder — our arms must state their generator and hold it fixed).
- [ ] **T2 — Budget-equality pin**: identical corpus size, identical engine posture, identical seeds' discipline; tuning budget EQUAL across arms (the paper tuned only its good-view arm — we must not repeat that; record any arm-specific knob and why).
- [ ] **T3 — Echo gates BEFORE any test read**: run the lane's echo machinery (`runner/echo_gates.rs`) on both arms — a paraphrase-based construction is exactly the shape the echo gates exist to police (features that read label content die here). ECHO = the lane dies, no test read.
- [ ] **T4 — ONE frozen test read** through `--corpus-ab` V5 (paired LB95). Pre-registered bars, read as the views-vs-diversity trade T1 declares: B ≥ A with paired LB95 > 0 = PASS (view redundancy helps composition — credited to corpus composition per the attribution limit, not to the PRH law); inside seed noise = NEGATIVE (record it); B < A = NEGATIVE + keep the corpus flat.
- [ ] **T5 — Secondary readout (report-only, same run)**: corpus geometry per arm — `data_probe` excitation census (Issue 1273's T1 when it lands; else effective_rank + avg_cosine) — so the result carries a WHY, not just a win/loss.
- [ ] **T6 — Disposition**: PASS → view-augmented construction becomes a named intake option for the synth lane (its own lane task); NEGATIVE → file the negative in `.benchmarks/` and close; **UNINTERPRETABLE** → deterministic arm reads NEGATIVE while T5's geometry readout IMPROVED (better spread/excitation on B): record as weak-twins-uninterpretable, never as a negative on views — the twins were too weak to test the hypothesis, not the hypothesis refuted. A hosted twin arm may test the same hypothesis ONLY as a NEW pre-registered experiment (own issue, own frozen read) — never as a rescue of this one; do not open the hosted arm to rescue a failing deterministic arm. Either way one frozen read, no re-tunes.

## Proof path (pre-registered)

The corpus-ab V5 gate IS the proof path (paired LB95 + echo gates + one frozen read — the lane's own standing discipline). Falsifier = T4's NEGATIVE branch; the UNINTERPRETABLE branch (T6) is the honest third verdict for the weak-twins case. Cost gate: the deterministic paraphrase arm is zero-hosted-cost; this experiment does NOT open a hosted arm (T6 names the only lawful path to one — a new pre-registered experiment).

## Relation to other filings

- `katgpt-rs/.issues/1273` (SADL excitation census): supplies T5's secondary readout.
- `katgpt-rs/.issues/1274` (kNN-overlap probe): a LATER consumer — if the views corpus wins, the view-geometry across paraphrase twins is a natural probe surface. Not a dependency of this experiment.
