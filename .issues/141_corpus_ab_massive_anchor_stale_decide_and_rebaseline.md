# Issue 141: corpus-ab massive A0 anchor stale at the current tree — decide the drift (arm-A incumbent test), then re-baseline deliberately

**Status:** Filed from Bench 210's disposition. T1 is the deciding test.
**Claimed:** codex-views@m3, 1797326354, expires 2026-12-17T09:19:14Z

**Source:** Bench 210 (issue 140's frozen read refused INVALID on the arm-A anchor: 0.78667 vs `PUBLISHED_MASSIVE_A0 = 0.7800`). Precedent: Bench 089 — the anchor's first firing, root-caused to a lane posture bug, fixed, re-run reproduced exactly.

## The facts

- The anchor was published at **Bench 052** (the arena re-baseline) and **reproduced exactly at Bench 197** (reflex `1796ad6`, katgpt-core **0.5.0**, 2026-11-15).
- Bench 210 measured arm A at **0.78667** at reflex `f04c6686` with katgpt-core **0.6.1** (196 reflex commits + 39 katgpt-core/src commits in between). Corpus size (11,314) and posture knobs are identical across the trees; the miss is 2 of 300 cases.
- Attribution NOT isolated: substrate drift / the `@views` lane's arm-A construction / another lane-level difference all fit.

## The pre-registration (write the arms before any read)

- [ ] **T1 — the deciding arm-A test** (two legs, one variable each; arm A is artifact-content-independent — the synth artifact only feeds arm B — so any valid loadable artifact serves; arm-A-only reads do NOT spend a hypothesis read):
  - **Leg A (decisive):** the INCUMBENT `--corpus-ab` lane's arm A at reflex `f04c6686` + katgpt-rs `67596747df` (current). Reads 0.7867 → substrate drift confirmed; reads 0.7800 → the `@views` lane's arm-A construction differs → defect against `runner/corpus_ab.rs` views mode. QUEUED: amo exclusive `01a27902-…5e2` (est 10m, timeout 1h; accuracy read — no preflight, load-invariant per Bench 197's own note; worktree pinned at the leg sha directly per sprint!326 T3).
  - **Leg B (control):** the same incumbent lane at reflex `1796ad6` + katgpt-rs `675b02ce80c1b2` (the last katgpt-core-touching commit before Bench 197's read, katgpt-core = 0.5.0 at that tree) + then-current `riir-infer@b301892c6` / `riir-reflexer@549f3a988` mirrors. Must read **0.7800 exactly** — else the test's own setup is broken (diagnose before any conclusion). QUEUED: amo exclusive `01a27903-…45b4c`.
  - Invocation: the incumbent lane needs a synth artifact to load (no arm-A-only mode exists). Using amo's `.raw/corpus_synth/massive_intent_en_synth.jsonl` (2,049 lines, SYNT v2, blake3 **`8fe10f8fabde6471034333bd295983c440ecccba02d16de705e7e5c87cb0edf9`** — byte-verified against Bench 171's recorded digest on 2026-12-15). Its `.blake3` sidecar was MISSING on amo — RESTORED 2026-12-15 as a verified re-seal (the digest cross-checked against Bench 171's record before the write; disclosed here). Arm-B numbers from these legs are incidental (a different artifact than Bench 197's) — never quoted.
  - Worktree law: pin `--worktree riir-reflex@<leg-sha>` DIRECTLY (never fetch-and-switch inside the job — sprint!326 T3 refused Bench 210's job for exactly that). Mirrors per sprint!326 T2: leg A `--mirror katgpt-rs@67596747df…,riir-infer@…,riir-reflexer@…`; leg B `--mirror katgpt-rs@675b02ce8…` + the same siblings.
  - Verdict rule: the two legs' arm-A numbers decide the attribution; no verdict text beyond the numbers + the attribution they select.
- [ ] **T2 — re-baseline (gated on T1's attribution):** a deliberate new cell re-publishing the massive modelless row at the current tree (its own pre-registration, its own frozen read, its own bench record), then the anchor constant is re-pinned in the same commit as the re-baseline record. Gates every future massive corpus-ab V5 read. If T1 selects the views-lane-defect branch instead, fix the defect first (Bench 089's pattern) and re-run issue 140's hypothesis ONLY as a new pre-registered experiment (own issue, own read) — never a rescue.
- [ ] **T3 — the pre-read anchor requirement (the design lesson):** add the lane requirement (and, where cheap, the code seam) that any future corpus-ab pre-registration reproduces the arm-A anchor with an arm-A-only incumbent read BEFORE arm B is opened — an anchor miss must never burn a hypothesis read again.

## Boundary notes

- Bench 197's record gets a stale-note in the same commit as this issue's landing (done in the allocation commit): the 0.7800 row is stale at `f04c6686` pending this re-baseline.
- The anchor constant's doc comment cites Bench 052 (the origin) — correct as written; Bench 197 is the reproduction. Both are named in Bench 210.
