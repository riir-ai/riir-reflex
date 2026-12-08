# 015 — derived lane: per-suite authored scoring machinery, leakage-gated

**Status:** open — plan filed 2026-12-07 (verdict session ff6fb6f8 AGREE round 1, five write-time amendments folded); tasks below unchecked. Companion skill: `katgpt-rs/.agents/skills/derived-suite/SKILL.md` (the procedure this plan implements); governing doctrine `grammar-not-answers` (riir-reflex), tuning loop `calibration-gate` (katgpt-rs).
**Claimed:** zed-housekeeping@amo, 1796770000, expires 2026-12-10T14:00:00Z

## Goal

The third lane class in the harness (modelless · encoder · **derived**): per-suite classical
scoring recipes as DATA over a bounded, auditable interpreter — fit on the cal split only,
echo-gated every iteration, ONE frozen test read per (suite, split hash). The honest answer to
the Astra vector-DB class (jxmorris12 gist, 2026-12-07): transfer the machinery, never the
protocol.

## Non-goals

- Not a serve-path lane — harness comparison only. Any serve promotion is a separate
  owner-gated act after a GOAT verdict.
- Not arbitrary authored code — the bounded algebra only (the audit argument: the interpreter
  is read once for test-leak paths; arbitrary per-suite Rust would need an audit per recipe).

## Substrate (grep-verified 2026-12-07)

- Fixed per-suite heads already exist: `src/nb_ridge.rs`, `src/mc_ensemble.rs`,
  `src/label_heads.rs`, `src/option_cond.rs` — the derived lane JOINS this head family as a
  recipe-driven member; never a parallel registry.
- Echo machinery exists: `src/harness/permutation.rs` + `runner/perm_probe.rs` (the
  Sattolo-class relabel probe) and the corpus-ab echo gates ("ECHO = the lane dies").
- Floor rows: `src/bm25_floor.rs` + `floor_parity` (the typed floor-verdict machinery).
- Provenance: `scripts/bench_preflight.sh` box-state line; the harness frozen-split law
  (cal ρ=30, cal-disjoint) is already the house discipline.
- Only foreign dep permitted: `katgpt-core` (the ONE foreign code-level dep this repo already
  carries). ⛔ Boundary gate FIRST: run the `boundary-guard` skill on this repo before the
  interpreter lands any new dep edge (T2's precondition).

## Phase 0 — seat + format

- [ ] T0 — read `src/harness/` lane wiring + the arsenal per-suite seating table + the
      instinct `LaneBackend`/`Ext` seam; DECIDE the seat. Lean per the verdict: a HARNESS LANE
      ARM (the seating table + native-only harness already exist; a LaneBackend impl adds a
      cross-crate seam for an unproven lane). Record the decision + reasons in this file
      before Phase 1 starts — the decision does not stay open past Phase 0.
- [ ] T1 — recipe format v1 (serde-only module in `src/harness/` first; leaf-crate extraction
      deferred to the second consumer — the todogram/strategyvocab shape): rows
      `{ suite, features[], rescoring[], base_lane }` over the bounded algebra
      (lexical tf-idf / RR-fusion · PMI-SVD drop-leading-cosine · top-k + stable matching ·
      margin / coverage / positional-band rescoring · base composition on an incumbent head);
      `FORMAT_VERSION` + golden fixture + refusal battery (unknown operator, unknown suite,
      untagged constant — see T5). Constants carry provenance tags: `cal-fit` + cal-split hash,
      or an external citation.

## Phase 1 — interpreter + fit

- [ ] T2 — the interpreter over the closed algebra: deterministic, zero neural deps,
      `katgpt-core` the only foreign dep (AFTER the boundary-guard run above); tie rules
      pinned per the Issue-940 law (fixed fold order, first-index ties); PMI-SVD behind a
      feature flag (heavy). Algebra extensions: one deliberate PR per operator, and the
      extension PR itself passes the echo + audit gates before the operator lands.
- [ ] T3 — cal-only fit loader: recipes fit on the cal slice; freeze gate = BLAKE3 of the
      split id list + the recipe digest stamped into the run receipt.

## Phase 2 — gates + frozen read

- [ ] T4 — echo-gate arm with TWO concrete probes: (a) relabel/permute the dev probe reusing
      `permutation.rs`/`perm_probe.rs` (Sattolo-class seeded relabel); (b) a paraphrase arm —
      paraphrases generated from TRAIN-POOL text only, never from test items (stated here so
      the generator's data source is a design fact, not an accident). GATE: echo flip ⇒ the
      feature is benchmark-conditioned, refused.
- [ ] T5 — structure-key audit gate: identifiers (test ids, test-query texts, row-position
      priors) AND constants — every numeric/list constant must carry its provenance tag; an
      untagged constant refuses the recipe by name (data smuggles logic without naming a test
      id). Typed refusal; runs at load AND at read time.
- [ ] T6 — the `--derived-ab` paired frozen-read runner: paired table vs the incumbent head
      (same split, same seed), paired delta with LB95, floor row (BM25-floor/naive per
      suite), box-state provenance. READ LEDGER: one frozen test read per (suite, split
      hash), stamped into the receipt; a second read on the same split REFUSES unless a new
      holdout is declared and the old read is disclosed in the new record. The ledger is per
      suite-split, never per recipe.

## Phase 3 — pilot + verdict

- [ ] T7 — pilot cells: `massive_intent_en` + `banking77` (strong composed incumbents — the
      honest-bar test) + `sst5` (weak-modelless headroom test). Pre-registered bars: paired
      LB95 > 0 AND echo survives both arms AND audit clean. An honest NEGATIVE is a valid
      outcome — a flat read against a strong incumbent is a finding about the incumbent, not a
      failure of the track; record it and stop.
- [ ] T8 — verdict per the GOAT gate (G1 correctness, G2 harness runtime not serve latency,
      G3 incumbent never demoted without a paired frozen-read win, G4 alloc census on the
      interpreter); demote on falsifier; records in this file + the queue-snapshot row +
      PASS-Redirect lines on the two cousin skills' notes if any.

## Deferred (explicit)

- [-] The rethink encoder+rescoring arm (MEDIUM from the gist verdict): the algebra gains a
      base-score input for encoder scores, stacking rescoring layers on the rethink serving
      rung. Opens ONLY after this lane lands; the recipe format (T1) should not pre-build the
      encoder row — add it when the consumer exists.
