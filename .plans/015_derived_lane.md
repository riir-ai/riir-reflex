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

**T0 DECIDED 2026-12-08 (zed-housekeeping@amo): HARNESS LANE ARM — the verdict's lean
confirmed at the seams.** The decision's reasons, read at source:

1. **The harness lane family is the established pattern for exactly this:**
   `src/harness/runner/{nb_lane,ridge_lane,oc_lane,genome_lane,lepski_depth}.rs` —
   sibling modules carrying selection/candidate structs + a cal-side fit + report-only
   `Selection` outputs, seated through a CLI flag (`--nb-select`/`--ridge-select`/
   `--genome-select`, `src/bin/harness.rs` L755+). A derived lane joins as
   `runner/derived_lane.rs` + `--derived-ab` — zero new seams.
2. **The instinct `LaneBackend`/`Ext` seam is the WRONG tier** (`../riir-instinct/src/server.rs`):
   it is a cross-crate SERVING extension point (a per-suite server rung) — seating an
   unproven comparison-only lane there would (a) violate the plan's own non-goal ("not a
   serve-path lane"), (b) add a cross-repo surface before any GOAT verdict, and (c) couple
   the recipe interpreter's evolution to a serving contract. Re-open ONLY after a T8 GOAT
   pass names a serve consumer.
3. **The arsenal seating table stays untouched** — the derived lane never serves, so no
   manifest row exists or is needed; the per-suite recipe DATA (T1) is the lane's own
   seating surface, loaded by the harness flag.

Consequence for T1: the recipe format lives in `src/harness/` (serde-only; leaf-crate
extraction deferred per the plan's own deferral row), the runner arm in
`src/harness/runner/derived_lane.rs`, the flag `--derived-ab` beside `--ridge-select`.

- [x] T0 — read `src/harness/` lane wiring + the arsenal per-suite seating table + the
      instinct `LaneBackend`/`Ext` seam; DECIDE the seat — DONE 2026-12-08, the decision
      and reasons recorded above (the verdict's lean confirmed; nothing stays open).
- [x] T1 — recipe format v1 — DONE 2026-12-08 (zed-housekeeping@amo, this session):
      `src/harness/derived_recipe.rs` (serde-only, ungated, no engine dep; the module doc
      carries the closed algebra): `RecipeFile { format_version, recipes[Recipe {
      suite, base_lane, features[], rescoring[] }] }`; features `tfidf{max_features}` ·
      `rr-fusion{k}` · `pmi-svd{rank}` (the format carries the heavy row now so a v1
      recipe stays loadable before T2's fast path; the COMPUTE stays T2-flagged);
      rescoring `margin{weight}` · `coverage{weight}` · `positional-band{bands}`;
      base_lane `modelless|nb|ridge`. THE PROVENANCE LAW structural at parse: every
      numeric/list constant rides `Tagged { value, tag: CalFit{split} | Cite{ref} }` — a
      bare number refuses naming the expected shape, a cal-fit tag without a split
      refuses (`UntaggedSplit`), the unknown-suite check runs against the registry
      (`runner::all_suite_names()` — added beside `synthetic_suite_names`, derived never
      hand-typed), duplicate suite rows + inverted/empty band tables + version mismatch
      refuse by name. Golden fixture `src/harness/fixtures/derived_recipe_v1.json`
      (3 recipes covering every operator + both provenance kinds) round-trips
      byte-identical (fixed-point pinned). Gates: 5 module tests (golden round-trip,
      every refusal arm by name, bare-constant/missing-tag refusals, unknown
      operator/base-lane, the legal empty control recipe) + workspace clippy -D clean
      + 779 lib green. The empty ops recipe is LEGAL (the honest control arm — base
      composition alone); documented in the format doc.
- [ ] T2 — the interpreter over the closed algebra: deterministic, zero neural deps,
      `katgpt-core` the only foreign dep (AFTER the boundary-guard run above); tie rules
      pinned per the Issue-940 law (fixed fold order, first-index ties); PMI-SVD behind a
      feature flag (heavy). Algebra extensions: one deliberate PR per operator, and the
      extension PR itself passes the echo + audit gates before the operator lands.
      **NEXT-SESSION LANE** — T0+T1 landed this session; the boundary-guard run is T2's
      FIRST step (its precondition), then the runner arm `runner/derived_lane.rs` + the
      `--derived-ab` flag seat per T0's decision.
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
