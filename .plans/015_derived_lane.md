# 015 — derived lane: per-suite authored scoring machinery, leakage-gated

**Status:** **PLAN COMPLETE 2026-12-10** — T0–T6 landed 2026-12-08 (`411d28c` + `fb83e59`); T7 + T8 DONE 2026-12-10 (bench 209 frozen reads on bmo + the GOAT verdict — banking77 PASS +9.00 pp LB95 +0.0386, sst5 PASS-marginal +4.00 pp LB95 +0.0006, massive_intent_en typed shape-refusal before the read — record `.benchmarks/209_derived_pilot/RESULTS.md`); **T4b DONE 2026-12-10** (implementation `cb03d64b`; evidence cell r5 job `194e830b` on bmo, main-clone posture, preflight PASS load 0.84, ledger-mutation guard held: **both echo arms retain on both suites — banking77 relabel 0.720 vs permuted 0.265 (the bench-209 arms reproduced exactly, same seed) + paraphrase retention 0.969** [honest 0.72 → paraphrased-fit 0.71, base-only 0.395, 137 docs / 333 tokens, seed 6391505285567050866], **sst5 paraphrase retention 0.805** [honest 0.61 → 0.53, base-only 0.20, 186 docs / 722 tokens, seed 9469888389364766831; the honest-cal delta vs bench-209's 0.57 is the probe's own re-fit draw, disclosed] — both ≫ the ½ bar, `paraphrase_fires: false` ×4, zero skips; NO falsifier fired). **The bench-209 seat verdict lifts: the recipes are the DEV-POSTURE derived arm, FULL (no longer provisional)** — never a serve claim (that stays the plan's separate owner-gated act). Record: `.benchmarks/209_derived_pilot/RESULTS.md` + `t4b_echo_probe/`. Companion skill: `katgpt-rs/.agents/skills/derived-suite/SKILL.md`; governing doctrine `grammar-not-answers` (riir-reflex), tuning loop `calibration-gate` (katgpt-rs).
**Lease closed:** zed-d7d88620@m3, 1796918458, expires 2026-12-12T16:00:58Z — T4b implementation + evidence cell executed and recorded same lineage; the plan completes, the lease folds.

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
- [x] T2 — the interpreter over the closed algebra — DONE 2026-12-08
      (zed-housekeeping@amo, this session): `src/harness/derived_interpreter.rs`
      (ungated, std + serde only — ZERO deps, not even blake3; the composition
      semantics are the module doc's law): lists = [base] → feature walk in
      declared order (tfidf pushes a cosine-to-centroid list; pmi-svd pushes a
      latent list; rr-fusion fuses ALL accumulated lists into ONE
      reciprocal-rank list and replaces the accumulator) → >1 surviving list
      refuses (`UnfusedLists` — rr-fusion is the ONLY composition operator;
      nothing sums implicitly) → rescoring in declared order (margin = the
      LEADING option's decisiveness boost `1 + w·max(0, s_i − runner-up)` — a
      global margin is a uniform scale and could never move a pick; coverage =
      per-label assigned token-mass share, tfidf-required; positional-band =
      declared-order multiply-through) → pick = `argmax_first` (the harness's
      own first-index law, one home here). Determinism (Issue-940): sequential
      f64 folds, BTreeMap term maps (lexicographic), full comparators (df
      desc, term asc), ranks = strictly-greater counts, fixed Jacobi pivot
      order. THE CAL-ONLY FIT (T3's loader half, same commit): `DerivedFit::fit`
      (smoothed idf = the sklearn convention, named; per-label L2 centroids;
      the recipe re-audits FIRST — T5's read-time half). PMI-SVD: the compute
      is feature-gated `derived_pmi_svd` (PPMI over a ±2 window, row
      normalization, Gram = XᵀX, cyclic-Jacobi eigendecomposition, directions
      2..=rank+1 — the LEADING direction DROPPED per the format's documented
      dominant-direction removal); a recipe carrying the op without the
      feature refuses typed (`FeatureUnavailable`) via the ONE-shape
      `pmi_fit` helper (a cfg'd expression block mistypes the arm — found
      live). Gates: 14 module tests (default) + 17 with the feature
      (cluster separation through the latent space, the rank clamp, bit-
      determinism); the audit-rerun refusal (a rotted tag between load and
      read refuses), unfused/slot-mismatch/coverage-without-tfidf/empty-cal
      refusals by name.
      **NEXT-SESSION LANE** — T0+T1 landed this session; the boundary-guard
      run is T2's FIRST step (its precondition), then the runner arm
      `runner/derived_lane.rs` + the `--derived-ab` flag seat per T0's decision.
      (Record: the boundary-guard run PASSED — `ci_boundary_contract.sh
      --repo riir-reflex` exit 0 unpiped, 7 cross-repo edges, zero violations,
      before any interpreter code landed; T2 landed IN THIS SESSION below —
      the lane note is historical.)
- [x] T3 — cal-only fit loader — DONE 2026-12-08 (with T2, same module): the
      fit's inputs are cal docs ONLY (one (state text, gold label) pair per
      cal question — the `nb_lane::pseudo_docs` convention); noul questions
      refuse typed (the v1 algebra's choice/score shape); the freeze stamps
      ride the record (T6): recipe_digest = BLAKE3 over the canonical compact
      JSON, split_digest = BLAKE3 over the test split's case-id sequence
      (0x00 separators), both in `DerivedAbRecord` + every ledger entry.
- [x] T4 — the echo gates — T4a (the relabel probe) DONE 2026-12-08 with T6:
      `relabel_echo` re-fits on a relabelled cal assignment and compares the
      composed cal accuracy; a recipe whose permuted accuracy does not DROP
      refuses the arm ("ECHO = the lane dies" — the refusal fires BEFORE the
      test read, and a refused arm never rebuilds an nb/ridge head on the
      test slice). The relabel ladder (`relabel_order`) walks deterministic
      seed derivatives until the Fisher–Yates draw MOVES (the identity draw
      would echo a fit against itself and fire on every recipe — found by
      the gate's own fixture, 4 attempts needed at n=2); exhaustion refuses
      loud. Control recipes (base-only) skip the gate — nothing content-
      fitted to echo; sub-2-label suites disclose no echo (Sattolo
      degenerates). TEST DESIGN FINDING recorded: a 2-label fixture cannot
      degrade (a rank swap fuses to an exact tie and first-index keeps slot
      0 standing) — the survives-fixture uses three clusters with truth-
      aligned base ranks. T4b (the paraphrase arm) CLOSED 2026-12-10 — its
      generator landed (below) and the evidence cell retained on both suites.
- [x] T5 — the structure-key audit gate — DONE 2026-12-08 (the read-time
      half with T2): `Recipe::audit()` in `derived_recipe.rs` is the SAME
      tag-walk the parse validator binds (validate() now delegates to it —
      load and read can never disagree about what a legal tag is); the
      interpreter's fit runs it first. Bands/empty-table checks ride the
      same walk. (The identifier half — test ids/texts in recipes — is
      structural: the format carries NO string fields that could name a
      test id beyond the suite key, which the registry validates.)
- [x] T6 — the `--derived-ab` paired frozen-read runner — DONE 2026-12-08
      (zed-housekeeping@amo, this session): `runner/derived_lane.rs` — the
      pass seats beside the other modelless A/B arms in `LaneResult.derived_ab`
      (skip-when-None); the incumbent arm IS the row's own raw forced read
      (`base_lane = modelless` reads `raw_eval.probs` directly; `nb`/`ridge`
      rebuild the head at ITS cal-selected posture ON TOP of the run's fitted
      cfg, requiring an armed `--nb-select`/`--ridge-select` — a recipe's
      base must be a REAL fitted head, refused by name otherwise); pairing =
      flip decomposition + Δ accuracy + `probe_delta_lcb95` (the cascade
      statistic, one home); box state captured into the record; the floor
      row is the suite row's own `bm25_floor` (arm `--bm25-floor` alongside —
      never duplicated). THE READ LEDGER: `DerivedReadLedger` (versioned
      JSON, default `.benchmarks/derived_read_ledger.json`, `--derived-ledger`
      overrides) — load/`check`/`stamp_and_save` (pid-suffixed tmp + rename,
      never a fixed temp path); a second read on the same (suite, split)
      REFUSES naming the prior stamp + recipe + remedy; `--derived-new-holdout`
      supersedes with the prior record disclosed in the new entry. Flags:
      `--derived-ab <recipe.json>` / `--derived-ledger <path>` /
      `--derived-new-holdout` in the harness bin. Wiring: `RunOptions`
      (+ `derived_arm(suite)` — the per-suite seat; `lanes_off` defaults),
      `ModellessInput.derived` (11 construction sites, all None), the laya
      lanes carry `derived_ab: None` (the None wire law). Gate results:
      802 lib tests (default) + 876 (all-features), clippy -D ×3 postures
      (default/all-features/no-default-features), fmt gate PASS, numbering
      gate green. **SMOKED LIVE** on ag_news (the pilot set untouched — the
      smoke burned only ag_news's derived read, into a /tmp ledger, at load
      13.7-16.8 DISCLOSED — functional only, never a quoted cell):
      Δ+0.1125 (lcb95 +0.0549), 81 flips (+63/−18), echo survived (honest
      0.665 vs permuted 0.240 over 200 cal questions), fit info disclosed
      (512 terms / 200 docs / 0 fallbacks), digests + ledger entry verified;
      the SECOND run refused by the frozen-read law, naming the remedy.
      En-route repairs: the no-default-features posture was PRE-EXISTING RED
      at HEAD (T1's registry check referenced the modelless-gated runner —
      found by this session's posture run, fixed by cfg'ing the check to the
      execution posture: no execution path exists at flag-off, so the gate
      cannot be bypassed by the compile-out; the flag-off lane now compiles
      clean).
      **BOUNDARY NOTE**: the T2 precondition's boundary-guard run
      (`ci_boundary_contract.sh --repo riir-reflex`) PASSED (exit 0 unpiped,
      7 cross-repo dep edges, zero violations) — the interpreter landed ZERO
      new dep edges (std + serde only).

## Phase 2 — gates + frozen read (T4/T5/T6 — all landed with the pass, above)

## Phase 3 — pilot + verdict

- [x] T7 — pilot cells: DONE 2026-12-10 (zed-d7d88620@m3, bench 209, bmo shared lane, launch-gate PROVENANCE `power=AC Power load=2.51 swap=21539.75M canary=skipped powermode=0(auto) ane=ok`, harness sha 3027e9e, canonical pool). banking77 **0.3940→0.4840 Δ+0.0900 LB95 +0.0386** (111 flips +78/−33, relabel-echo 0.720 vs 0.265 SURVIVED, audit clean, 465 terms/200 docs/0 fallbacks) — PASS. sst5 **0.2017→0.2417 Δ+0.0400 LB95 +0.0006** (114 flips +69/−45, echo 0.570 vs 0.290 SURVIVED, audit clean, 256 terms/200 docs/0 fallbacks) — PASS-marginal (the margin quoted, never a headline). massive_intent_en **typed refusal BEFORE the read** (`base score slot count 20 != label count 59` — per-question option spaces outside the v1 algebra's choice/score shape, the same class as its bm25-floor n/a) — shape-EXCLUDED, the read UNBURNED for a future v2 recipe. Floor rows beside: bm25 0.808/0.342 (`CorpusDefect` parity on both — the derived arm does NOT beat the corpus floor; composition-over-modelless only). The paraphrase-echo bar NOT executable (T4b open) — every echo number is the relabel arm only. Record: `.benchmarks/209_derived_pilot/RESULTS.md`.
- [x] T8 — verdict per the GOAT gate: DONE 2026-12-10 (same session). G1 PASS (executable bars — relabel echo + audit + slice-integrity), G2 PASS (1.7–2.1 s/suite, incidental), G3 PASS (nothing demoted — the incumbent quoted in every row), G4 PASS (`tests/derived_g4_alloc_census.rs`: fit 188 allocs / score 19 allocs per call at fixture scale — DETERMINISTIC and NON-ACCUMULATING, the falsifiers did not fire; zero-alloc never the bar — the interpreter allocates by design, std+serde only). **Verdict: PASS with scope — the bench-209 recipes seat as the DEV-POSTURE derived arm, PROVISIONAL pending T4b; never a serve claim (that is the plan's separate owner-gated act); quoting a derived number as validated requires the T4b evidence.** No falsifier fired; no demotion.
- [x] T4b — the paraphrase echo arm: DONE 2026-12-10 (two lanes, one session lineage). IMPLEMENTATION `cb03d64b`: the generator `harness/paraphrase.rs` (same-label token substitution drawn from the cal pool itself — TRAIN-POOL-only BY CONSTRUCTION per grammar-not-answers; df≥2, len≥4, the 1/3 substitution rate pre-registered as a design constant; SplitMix64-drawn, slot_seed suite-keyed) + the T4b gate in `derived_ab_pass` (the pre-registered bar: the paraphrased fit must retain ≥ half the content margin over base-only — collapse = exact-surface-string dependence = benchmark-conditioned, refusal BEFORE the test read; vacuous skips disclosed) + the report-only evidence instrument `--derived-echo-probe` (cal-side only, NO test read, NO ledger touch — the frozen-read law is why bench-209's stamped suites cannot re-read; 810 lib tests green, clippy clean both postures). EVIDENCE cell r5 (job `194e830b`, bmo main-clone posture — r2's worktree broke the sibling path-deps, r3/r4 taught the mirror-sync + in-cell-build lessons; preflight PASS `power=AC Power load=0.84 swap=21491.69M canary=skipped powermode=0(auto) ane=ok`, load-1m during the probe 5.77 under the 6.0 ceiling): **banking77 relabel 0.720 vs permuted 0.265 (the bench-209 arms reproduced EXACTLY, same seed 1807381746574299962) + paraphrase retention 0.969** (honest 0.72 → paraphrased-fit 0.71, base-only 0.395; 137 docs / 333 of 333 drawn tokens substituted, seed 6391505285567050866); **sst5 paraphrase retention 0.805** (honest 0.61 → 0.53, base-only 0.20; 186 docs / 722 tokens, seed 9469888389364766831 — the honest-cal delta vs bench-209's 0.57 is the probe's own re-fit draw, disclosed in the JSON); both ≫ the ½ bar, `paraphrase_fires: false` ×4, zero skips, the ledger-mutation guard held (md5 unchanged — the frozen-read law mechanically asserted). **NO falsifier fired — the seat lifts to FULL (no longer provisional); the recipes are NOT benchmark-conditioned on exact surface strings.** Record: `t4b_echo_probe/{derived_echo_probe.json,DERIVED_ECHO_PROBE.md}` beside RESULTS.md.

## Deferred (explicit)

- [-] The rethink encoder+rescoring arm (MEDIUM from the gist verdict): the algebra gains a
      base-score input for encoder scores, stacking rescoring layers on the rethink serving
      rung. Opens ONLY after this lane lands; the recipe format (T1) should not pre-build the
      encoder row — add it when the consumer exists.
