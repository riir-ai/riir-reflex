# Bench 215 — i146 suffix-correction arm: the frozen read (NEGATIVE — REJECTED by the negative-edit law)

**Status:** RECORD — the one frozen test read landed 2026-12-19 (issue 146's question closes NEGATIVE either way; the negative retires Research 716's calibration question)

**Pre-registration:** riir-reflex `.issues/146_suffix_correction_arm.md` (delegated verdict, session `b7d529c5`, 2 rounds AGREE) + the sibling riir-infer issue 1349 (bytegram — the deferred consumer-gated sibling) + Research 716's F2 wording ("A suffix score would need held-out calibration against existing option scores and abstention"; the rejection law verbatim: "Reject the combination if recall improves by editing more negatives").

## Run provenance

`PROVENANCE: power=AC Power load=4.99 swap=476.19M canary=skipped powermode=2(high) ane=ok` — `scripts/bench_preflight.sh` PASSED at launch (m3, load 5.2/16 at arm time, 406 GB free); the read ran ~20 min later at load ≤ 7.7 peak / 5.5 1-min mean (16-core box, the modelless lane ~2 s wall — the mid-run load watch took no sample inside its 30 s cadence; disclosed). Commit at read time: this tree (suffix arm landed, unpushed at read — the code hash is the diff set in this commit; the fit tool hash is engramer-rs `dd598bb`, MAIN, pushed). Datasets: `.raw/datasets_t20k/banking77` (the archived t20k pool, local). git_sha: see the landing commit.

- **The one frozen read:** stamped `.benchmarks/suffix_read_ledger.json` entry 2, supersede-disclosed. Entry 1 (stamp `1797617679`) was the SAME frozen read minutes earlier — identical inputs, identical numbers (deterministic; in-code ×2 asserted); entry 1's record carried a double-counted `hits` counter (2 determinism passes shared one counter: 496 = 2×248). The fix is record hygiene only; entry 2 (stamp `1797617773`, `--suffix-new-holdout`) re-prints the same read with the disclosure. Deltas unchanged.
- The λ calibration is IN-SAMPLE by the issue's own design (the table AND λ both fit on the cal split): the cal read (0.395 → 0.715 at λ*=0.001) is a memorization estimate, never a generalization claim — the TEST read below is the only evidence. Disclosed, not hidden.

## Cells (banking77, 500 test / 200-193 cal, one question per case, 77 options)

| arm | accuracy | note |
|---|---|---|
| literal-only (raw drafter pick) | **0.3940** | argmax of the lane's own raw probs (identity with the engine's pick asserted per question) |
| suffix-corrected (λ*=0.001) | **0.3280** | hits 248 / misses 252 (decline-on-miss identity asserted: every miss's corrected pick == the literal pick) |
| base (seated gate, abstain → wrong) | **0.2600** | raw picks × the calibrated gate's abstain mask (abstain rate 0.526) |
| base + existing-abstention (selective) | **0.5485** | answered-only accuracy |
| corrected × the same gate mask | **0.2020** | the correction composed with the deployed abstention — WORSE than base |
| held-out family slice ("how do i", n=27) | literal 0.4815 → corrected 0.4444 | the fit never saw this family's cal questions; shared-suffix hits still leak in (the family exclusion bounds the fit, not the match space) |

## T-verdict (pre-registered in the issue: the rejection law decides)

**REJECTED.** Δ = **−6.60 pp** (corrected − literal), paired LB95 = **−11.58 pp**. Flips: **+31 recalls / −64 negatives** — recall improved only by editing MORE THAN TWICE as many negatives; the law's condition (recall improves by editing more negatives) fires: `rejected_by_negative_edit_law = true`. The held-out family slice confirms the direction (−3.7 pp). λ* picked the smallest nonzero grid step (0.001) — the cal surface already showed the correction mass was memorization, and the smallest arm still cost 33 net questions on test.

**The question closes NEGATIVE: a suffix-score correction on the drafter's option scores does not clear its negative-edit bar on banking77.** Per the issue: a negative retires the question; a positive would have filed its own GOAT plan — neither the reflex harness nor engramer-rs carries a promotion path from this record. The sibling bytegram lane (riir-infer 1349) stays DEFERRED behind its own consumer gate (riir-ai 1330 T1 + sprint!528) — this negative is evidence for ITS seat-b note (a pre-classifier counted rung would need a different bar), not a verdict on it.

## Records

- Arm + table loader + dump + ledger: `src/harness/suffix_table.rs`, `src/harness/runner/suffix_correction.rs` (+ wiring in `runner.rs` / `run_phases.rs` / `bin/harness.rs`; the derived lane's `split_digest_of` widened to `pub(crate)` — one home).
- Fit tool: engramer-rs `dd598bb` (main) — additive `Memory::fit_with` count floor + `examples/fit_suite.rs` (std-only; one exact-row fit per order; corrections-as-data, provenance digest re-hashed at load).
- Ledger: `.benchmarks/suffix_read_ledger.json` (2 entries, supersede-disclosed). Provenance artifacts beside this record (dump, sidecar, vocab, meta, table).
- Results: `results.json` (`suites[0].modelless.suffix_correction`) + `TABLES.md`; the dump record `SUFFIX_DUMP.md`.
- Suite scope: banking77 ONLY (the issue's per-(suite, split) law — one suite's read closes the question this issue names; other suites are new questions, not owed reads).
