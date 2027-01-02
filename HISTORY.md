# HISTORY.md — riir-reflex

Compacted 2026-11-20: every heading kept verbatim, bodies <=2 lines of durable facts; full pre-compaction text in git history (pre-compaction HEAD 17463a3d). Operational rules live in `AGENTS.md`.

## 2026-12-27 (later) — bmo follow-through: the redundant train/.raw mammoth-1 duplicate deleted; the PINNED mammoth-local build over-deleted by mistake and RESTORED byte-verified

Watchdog handoff (`watch-f6` → session zed-61716c62@amo, "the deletion and record are yours", 15:39Z, 80 min after the 21:24+07 commit below). Intended deletion: bmo `~/git/riir-train/.raw/mammoth-1` (51G, unpinned redundant duplicate of the pinned snapshot, stale mtime 2026-11-01, no process/booking consumer; bmo df 352→454G) — DELETED. MISTAKE: the same rm also hit the verdict-protected pinned build `~/git/riir-reflex/.raw/mammoth-local/mammoth-1` (the only copy the verdict above KEPT — plans 499/764 T0.3 pin it). RESTORED same day: bmo rig job `8d616e93` (rig-run 01a2b839-253e) re-downloaded `baselabs/mammoth-1 --revision 61cec44c281c693992e3d6ebeb44dd3402dfa186` into mammoth-local (17/17 files, 1h21m) and sha256-verified both shards OK against the ledger pins — `29701f9a…` over 49,825,162,976 B and `4da0ff54…` over 4,888,445,168 B — byte-identical to the verdict-verified build, so the p499 T0.3 pin set (blake3s `4501668a…`/`43962f28…`, receipt `180704c5`, serve sha `d195f851…`) holds UNCHANGED; bmo df 454→403G (51G re-pinned). Everything else the handoff covered stands: rigs/logs/OneJev/decision-index kept, elephant-1 already absent on both boxes, booking CONFIRMED by katgpt-rs-61@amo (no rebook — bmo half of i1263 T4b books on their amo start, no mammoth dependency). LESSON: a watchdog handoff phrase like "the deletion" must be resolved against the standing verdict/plan pins BEFORE executing — the pinned-build path was in the record one scroll above; deletion and restore of the same 51G within 90 minutes is the cost of skipping that read. Session: zed-61716c62@amo, 1798392072.

## 2026-12-27 — the local teacher weights deleted (verdict-gated): amo mammoth-1 (51G) + elephant-1 (18G), bmo muse GGUF (18G); bmo mammoth-1 KEPT (required)

Disk-tripwire pass (amo 65G avail < 100G). Delegated verdict session `eeb951d4` (request_verdict, round 1 AGREE, 2026-12-27): amo `.raw/mammoth-local/mammoth-1/*.safetensors` (sha256 `29701f9a…` + `4da0ff54…`, verified on-box pre-delete) and `.raw/elephant-local/elephant-1/model.safetensors` (`682f0234…`, verified) DELETED — both open MIT, re-downloadable at the PINNED revisions (mammoth-1 `61cec44c281c693992e3d6ebeb44dd3402dfa186`, elephant-1 `b3f8a93462fb1051a9de031e94a7ff380e254072` via `hf download baselabs/<model> --revision <rev> --local-dir <dir>`; upstream repos have moved since download, so a bare re-download will NOT restore these bytes — pin the revision). The rigs stay: configs, tokenizers, `serve.patch`, `setup.sh`, `readout.json`, `.cache`, both READMEs — no local consumer remained (no serve process, :8793/:8096 silent; the SERVED mammoth-1 seat is the HOSTED ESC leg since 2026-11-07; the last local consumer, rethink issue 074's G1 cell, CLOSED G1-FAIL 2026-12-22). amo df 64→133G. bmo `~/i074-state/Muse-Glimmer-1.5-30B-Q4_K_M.gguf` (sha `46f1b945…16719a`, verified) DELETED, rest of `~/i074-state` KEPT (bench 125 cites it); bmo df 344→362G. **bmo `~/git/riir-reflex/.raw/mammoth-local/mammoth-1` KEPT — REQUIRED**: rethink plans 499/764 (open) need mammoth-1 served on bmo; after this deletion it is the only known local copy, and plan-499 shard hashes are recorded against its bytes. Ledger rows: `~/.local/state/sweep-ledger/{amo,bmo}.jsonl` (sweep_guard scratch REFUSED the class — gitignored files are not `??` rows — so this was a verdict-gated disk-clean delete, not a guard delete). Session: zed-7d5c2d62@amo, 1798365780.

## 2026-12-22 — Issue 150 LANDED + removed: `verifier_refused` — the head lane's deterministic certificate refusal (`verifier_abstain`)

The reserved sixth `AbstainCause` key (`src/engine.rs`, discriminant 5, `as_str` "verifier_refused", no payload — the fixed-wire-shape posture; census field `skip_serializing_if` at zero; the always-compiled discriminant pin guards the green-zero). The emitter: feature `verifier_abstain` (implies `modelless`, never default) — a `/decide` request that MATCHES a head's protocol shape (the pinned `noul` prompt + question count) but FAILS the head's certificate abstains AT the head lane (`Answer::abstain(id, 0.0)`, routing reason `game-head-verifier/<head>: <kind> certificate refused (verifier_refused)`) instead of the cosine engine's misattributed distance cause. `VerifierKind` side vocabulary (cfg-gated): tetris/flappy → `grammar_decode` (incl. flappy's non-two-line state), lanes → `lanes_joined_protocol` (line count / decode / position = lane law). Unarmed builds fall through BYTE-IDENTICALLY (the shape checks are pure re-expressions of the old let-chain; the lines split moved inside the flappy block — one fewer alloc when flappy is absent). Design = posture (b), fixture-membership/legality certificates — no new dep, per the issue's Consumers section. Gates: layer 5 grew the armed posture (`cargo clippy --all-targets --features verifier_abstain -- -D warnings` + `cargo test --features verifier_abstain --test game_heads_serve`); armed tests 18/18 (the 2 dedicated pins: tetris refusal kind + the byte-identical accept path; lanes positional/decode/line-count refusals), unarmed 16/16 unchanged; clippy -D at default/all-features/no-default/armed all green; fmt/docs-shape/site-mirror green. Filed from katgpt-rs `.research/721` (SymbioteAI Organ-18 distill; delegated verdict AGREE round 2, session `747e0b07`). The exec-verifiable harness-suites consumer stays the named future arm. History: `git log --follow -- .issues/150_symbiote_verifier_forced_abstain_cause.md`. Session: zed-e7d3aacc@m3, 1797880998.

## 2026-12-22 — the flag-OFF posture compiles again (the blake3 E0433 class + two missed required-features rows)

Layer 3 (`clippy --all-targets --no-default-features`) was RED at develop (verified pre-existing by stashing the lane's working tree): `dep:blake3` rode only `modelless`/`laya-riir`/`corpus_db`, but two surfaces hash unconditionally — `src/harness/suffix_table.rs::verify_corpus_digest` (the issue-146 provenance law, UNGATED lib code) and the clef-2 fixture pin (issue 138, lib-test). Fix: blake3 is an UNCONDITIONAL dep and the three `dep:blake3` feature entries dropped (cargo rejects `dep:` syntax on a non-optional dep); the laya-riir comment's E0433 rationale retired. Behind the first wall two MORE latent breaks surfaced (masked by the early build failure): `tests/i144_maximin_gate` (issue 144) and `examples/export_i072_bodies` (issue 138 T5 prep) are auto-discovered targets importing the modelless-gated `harness::runner` with NO manifest row — E0432 at no-default (the i110 missed-row class). Fix: explicit `required-features = ["modelless"]` rows with the reason. All five clippy postures green after (default / all-features / verifier_abstain / laya-riir / `--no-default-features --features laya-riir` — the last WITHOUT any blake3 row, the posture the old comment warned about); lib 848 + the affected test targets green. Session: zed-e7d3aacc@m3, 1797880998.

## 2026-12-20 — Issue 149 CLOSED + removed: the sensenaova whole-key scan's containment tie-break (the i074 G1 case-3 finding)

The i074 G1 cell's first real 500-case banking77 attempt died at case 3 on a parser limitation, not the model: the content named the hierarchical key `"card payment wrong exchange rate"` verbatim and the strict whole-key scan read it ambiguous across it and the embedded parent key `"exchange rate"`. Fix `633094fa`: a matched key that strictly CONTAINS another matched key resolves to the longer one (the embedded hit is a hierarchy artifact, never an independent answer signal); zero hits and independent multi-key hits still refuse loud (the verbatim-key grammar untouched — the Score path scans level indices, never descriptions, so the class is Choice-only). Fixture arms: the banking77-shaped choice triple + independent/zero refusals; 18/18 lane tests green, clippy -D at the default posture. Discovered en route (NOT this lane's file): the no-default posture has a pre-existing blake3 E0433 in `src/harness/suffix_table.rs:207` (the posture-red class, left for its owner). History: `git log --follow -- .issues/149_sensenaova_containment_tiebreak_hierarchical_keys.md`.

## 2026-12-19 — Issues 146 + 147 CLOSED + removed: the Engramer suffix-correction arm — bench 215 NEGATIVE, the v0.03 calibrated-gate re-adjudication bench 216 UNMEASURABLE (REJECTED stands)

i146 (katgpt-rs Research 716 F2's held-out-calibration question; delegated verdict 2 rounds AGREE, session `b7d529c5`): the one frozen test read — bench 215 (`.benchmarks/215_suffix_correction_arm/`, Bytegram@m3) — REJECTED the combination; the negative retires the question either way. i147 (the owner's "does upstream ver.0.03 overturn it" ask; pre-registration `746d01581241` pushed before the run; delegated verdict REVISE→AGREE `e17d8c37`): the frozen read's census fired the pre-registered floor (cal hurt n = 3 < 20) — typed UNMEASURABLE (`.benchmarks/216_suffix_gate_v003_arm/`), whose pre-registered meaning answers the owner: 0.0.3 cannot overturn the bench 215 rejection at this data scale; both canaries reproduced exactly (`b5c1652`), so the read is valid. Finality verdict (owner-asked, round 1 AGREE `19b2dd67`): the close is sound and final — `max_fpr=0.05` unestimable at n=3 (even 0/3 hurt carries a one-sided 95% upper bound ≈ 0.63); every in-scope alternative typed out on the record (split rotation in-sample / oracle-gate = a third bite / K-fold overlaps the frozen split / fresh holdout = a NEW question / cross-fit underpowered). Reopen = a NEW question only: fresh-holdout pre-registration with a hurt-count floor ≈ ≥3/FPR + cross-fitted out-of-fold calibration from the first read (forward law carried at riir-infer issue 1349 seat-b). History: `git log --follow -- .issues/146_suffix_correction_arm.md` / `-- .issues/147_suffix_gate_v003_arm.md`.

## 2026-12-15 — Issue 142 CLOSED + REMOVED: the views-vs-flat hypothesis re-tested at the repaired instrument — UNINTERPRETABLE (weak twins), the first valid read of the hypothesis (Bench 211)

The re-registered experiment ran its ONE frozen test read at the repaired posture (reflex `c56d444d`: the seat-derivation fix `2dbbc09b` + the posture guard `8ac22de` + the guard-arm fix `c56d444d` — the first attempt was the guard's OWN head/ridge arms misreading "selected 0" as None, refusing the correct face pre-read; the read was never taken, evidence preserved as `read.attempt1/` on amo). T0 discharged twice (the arm-A anchor `gold 0.7800` exact at BOTH the pre-fix `fa3b649e` and the run tree `c56d444d`); the ladder matched the published face exactly (nb scale 4 / observed-laplace, head 0, ridge 0); ALL guards passed (entropy KL 0.0000 both directions both phases, echo no-clean-win, determinism true). The read: arm A **0.7800** (the anchor held through a full views run for the first time) vs arm B (views corpus) **0.77667**, paired LB95 −0.0319; excitation B centered 0.8622 > A 0.8543 → **UNINTERPRETABLE — weak-twins: the deterministic paraphrase twins carry usable spread but too weak a decision signal; never a negative on views**. Generator: 5,675 sources, 1,357 unchanged twins disclosed, 5,636 rows changed. Disposition: the view-augmented construction does NOT become a synth-lane intake option; the negative-of-record is on the twins' strength — any future test needs a stronger twin generator (e.g. hosted-teacher paraphrases) as its OWN new pre-registered experiment (own issue, own read), never a rescue or a re-tune. The instrument lessons are structural (the guard refuses a non-published posture pre-read; the pre-read anchor assert is the experiment's own duty, discharged same-tree). Claim `codex-views@m3`, epoch 1797331919 (expires 2026-12-17T10:51:59Z), folded at close. File life: `git log --follow -- .issues/142_views_hypothesis_retest_repaired_posture.md`.

## 2026-12-15 — Issue 141 CLOSED + REMOVED: the deciding arm-A test answered — views defect, substrate refuted; the anchor is alive; the views lane repaired (`2dbbc09b`) + the posture guard closed (`8ac22de`)

T1 ran both legs (amo exclusive; the incumbent `--corpus-ab` lane with the corpus_synth artifact — arm A is artifact-content-independent, and the B-arm numbers reproduced Bench 197's exactly because the i117 synthesis reproduced the 089-era synthesis bit-for-bit): leg A at `f04c6686` + katgpt-core 0.6.1 → arm A **0.7800 EXACTLY**; leg B at `1796ad6` + katgpt-core 0.5.0 (control) → **0.7800 exactly**. Substrate drift REFUTED — the anchor never moved, T2's re-baseline NOT-FIRED, and the earlier stale-anchor notes (Bench 197's + the anchor const's) are corrected in the same family. The 0.78667 miss was the `@views` lane's own seat defect: a hand-rolled Seat fed `fit_posture` a labels list in the static intent-file order, and the order-sensitive stratified selection slices fitted nb scale 1 where the published posture selects scale 4 — every sel-slice acc differed and the argmax flipped 0.5650-vs-0.6000; the lane's sorted-set label check could not see an ORDER difference. Fixed `2dbbc09b` (run_view_ab consumes `seat::prepare_seat` — the ONE derivation; frozen phase reconstructs from the seat, no second prepare; posture pin verified passing at 43s release: nb scale 4 / observed-laplace) and the hole the defect exploited closed `8ac22de` (the views lane refuses a non-published posture SELECTION before any read — the old guard checked only oc_scale/effective_cap, which the defect left untouched). Both leg jobs' exit-1 verdicts were a result-parsing shape (the plain lane prints Markdown, not JSON — my grep), post-measurement. Delegated verdicts: session `2b477546` round 1 REVISE (amendments folded), session `8541d37e` AGREE (the four close-out amendments: two i141-owned — the third-outcome rule and the like-for-like provenance note, both folded into i142; two disposition-owned — folded in b793ffa1). Claim `codex-views@m3`, epoch 1797326354 (expires 2026-12-17T09:19:14Z), folded at close. File life: `git log --follow -- .issues/141_corpus_ab_massive_anchor_stale_decide_and_rebaseline.md`. The hypothesis re-tests under Issue 142's own pre-registration (filed before any read; T0's ladder assert is structural via `8ac22de`).

## 2026-12-15 — Issue 140 CLOSED + REMOVED: the views-vs-flat frozen read consumed and refused INVALID by the arm-A anchor (Bench 210) — hypothesis unadjudicated; the anchor-staleness finding filed as Issue 141

The experiment ran its ONE frozen test read on amo (attempt 3 of the rig job; attempts 1–2 died at runner setup: undeclared sibling → mirrors per sprint!326 T2, then mirror-root cwd → `cd <repo>`). All guards PASSED (entropy KL 0.0000 both directions — the deterministic paraphrase twins are clean of label leakage; echo no-clean-win; determinism true) and the verdict refused on the ONLY failing leg: arm A read **0.78667** vs the published anchor **0.7800** (2/300 cases; `corpus_ab.rs:1353`). Diagnostic numbers (never a views answer): B 0.77 < A 0.78667, paired LB95 −0.0419, B excitation 0.8622 > A 0.8543 — the "would-have-been-UNINTERPRETABLE" reading is a counterfactual that decides nothing. Provenance disclosures: the job was poisoned (airportd ~15 s during the sleep window, no read-window impact) and the runner's wrong-tree sentinel refused it (the command fetched+switched `772ffaaa`→`f04c6686` inside the job — sprint!326 T3; future runs pin the worktree at the harness sha directly). Staleness attributed provisionally to tree drift (katgpt-core 0.5.0→0.6.1 + 196 reflex commits since Bench 197's exact reproduction; corpus size + posture knobs identical), NOT isolated — the deciding arm-A incumbent test (both trees) is Issue 141 T1, the deliberate re-baseline is its T2, and the pre-read anchor requirement (never let an anchor miss burn a hypothesis read again) is its T3. Delegated verdict session `2b477546` (claude reviewer, round 1 REVISE → amendments folded; the session expired before round 2 — the close-out was re-adjudicated fresh, session `8541d37e`, verdict **AGREE** with four non-blocking amendments folded: the substrate provenance line in Bench 210, the report copy beside the record, and this trigger). Claim `codex-views@m3`, epoch 1797319487 (expires 2026-12-17T07:24:47Z), folded at close. File life: `git log --follow -- .issues/140_prh_views_corpus_ab_experiment.md`. Re-open triggers (either, always as a NEW pre-registered experiment — own issue, own read, never a rescue): (a) Issue 141 T1 selecting the views-lane-defect branch AND the defect fixed; (b) Issue 141 T1 confirming substrate drift AND T2's re-baseline landed — the hypothesis is then untested against a valid instrument and may re-test.

## 2026-11-28 — Issue 135 CLOSED NO-REGRESSION + REMOVED: the sst5 "regression to ~chance" was a posture-comparator error — the published 0.3967 reproduces digit-exact at today's HEAD (Bench 208); the i132 stop-condition verdict's premise ("a regression exists") refuted explicitly

The published sst5 modelless cell (0.39667, corpus_digest `fnv1a64-726f717634ca24fb`, source_run 197e855) is the ARMED selection posture — full line `--skip-laya --nb-select --oc-select --ridge-select --drafter-fix per_byte` — and reproduces **digit-exact at today's develop tip c497e52** (Bench 208, `.benchmarks/208_i135_posture_root_cause/`, 07:37Z amo; two-flag positive control `--nb-select --ridge-select` also digit-exact — the oc-select/drafter-fix axes do not move sst5 hard acc). The 0.2017 "chance" readings were the BARE posture (no selection flags; `nb_posture: OFF` in every bad run's meta) compared against an armed-published cell; bare has been byte-stable since Bench 073 (pre-window, 0.2017 across 4 hosts/5 SHAs) — no engine change, no re-baseline. corpus_digest flips are posture markers (`nb_sets_for` fold, runner.rs ~5066), never construction movers (sst5-path hunks 8bc3791→83031d2 additive/comment/hook-only per 8374bc82's exhaustive diff). **Records-integrity obligation (zed-d4108612): the i132 A3-republish stop condition was a delegated-owner verdict (session `9dc5c21b`, 2 rounds AGREE, 2026-11-26) whose PREMISE was "a regression exists" — this closure REFUTES that premise explicitly and supersedes the stop condition on that basis, never silently.** Contributor bug found: the nb-posture label at `run_phases.rs:1454` ("OFF ... the published baseline posture", misleading since d66ef21 Sep-26 — head_scale's own OFF label at ~1444 is a separate axis and not cited here) — the reword rides zed-8374bc82's resolution lane. Probe evidence (probes torn down with the lane per plan-014 checklist item 4; durable copies = the committed `.benchmarks/208_i135_posture_root_cause/` — results.json/TABLES.md carry the posture tables): /tmp/i135/probe_sel_head (stamp-clean positive control, REMOVED at teardown), probe_kcore_07ac (valid bare, REMOVED), probe_era_matched SUSPECT (stamp ≠ pin, REMOVED — never era evidence), probe_reflex_old INVALID (checked-out HEAD+HEAD, REMOVED); full verdict + bare-vs-armed table: `.plans/014_i135_posture_verdict.md`. Claim `2df6d4d` (first-push-wins at 09:00Z expiry, no sibling push); closure + removal `1bbedde` (this commit; the row's earlier `2e48a11b` spelling was a pre-rebase hash, corrected in the errata pass). Re-open trigger: a new posture-comparator inversion, or a wanted BARE sst5 board row (that is a NEW posture row at 0.2017, never a regression fix).

## 2026-11-28 — Issue 122 CLOSED NEGATIVE + REMOVED: ESC worthiness gate supervised on outcome-delta (δ) targets — Bench 207 honest-death, NO GAIN

T3 served-side read (rig job `01a2209c`, 05:27–05:29Z): all three arms row-identical (precision 0.1040 / value −0.0983 / rate 0.577) — bar (a) FAIL (Newcombe CI straddles), the T4 inverted control's non-collapse confirming the T2 invariance served-side. Load-bearing posture finding: `gate-fit-calibrated`'s percentile threshold cannot express a target-driven cut, so the δ signal had no surface to act on; T5a's routing-ceiling row (oracle 85.5% / served-think 70.1% / cheap-alone 55.6% over the fired 117) landed in the RESULTS. Closure + lease folds: `fbdc79f`; durable record `.benchmarks/207_esc_delta_target_cell/RESULTS.md`; file removed by the hygiene pass this row is (T1's corpus floor was met by the Bench-195 capture, T5a's row was already in RESULTS — the two stale boxes discharged at removal).

Re-open trigger (from the closure's T6): a mechanism that moves the cut off the percentile posture (a direct δ head over escalation features) — its own issue, fresh bars; never a ρ/margin re-tune.

## 2026-11-23 — Issue 126 CLOSED + REMOVED: corpus defects vs the BM25 floor — ag_news PASS by a recorded gold overlay (Bench 204), semantic_defects FLOOR-PARITY@102 with the engine lever REFUTED (Bench 205)

Ag_news: a 15-row gold-corrections overlay (the symmetric 62-row audit; `src/harness/gold_overlay.rs`, applied at prepare to BOTH lanes, drift refuses loud) → engine 0.9200 vs floor 0.9050, strict PASS. semantic_defects: the corpus grew 3 → 12 docs/class (engine 0.4412 → 0.5686) and the pre-registered engine lever was then MEASURED NEGATIVE before any engine code — with nb/ridge unarmed the real binary scores 0.1961 forced (chance 0.1667), so the hashed-lexicon halves carry no class signal there (lever (a) has nothing to weight); a nearest-exemplar vote in that space is an exact wash; a BM25-shaped vote strong enough to move the suite is the floor itself (refused as circular). Delegated-owner verdict `060599b8` AGREE: the one-row gap (b=11, c=10, exact McNemar p=1.000, paired 95% CI [−9.8, +7.8] pp, an 18-case cal front) is below the instrument's resolution → `FLOOR-PARITY@102`, never a PASS.

Re-open triggers (any one): eval ≥ 400 rows or cal ≥ 60 cases; a two-run sweep breaking the clause (deficit > 2.0 pp at n=102, or p < 0.05 with the engine behind); a served consumer for semantic_defects (or a new tiny-corpus consumer, ≤ ~20 docs/class); any change to the engine's route/NB/ridge scoring. Optional follow-up named by the verdict, NOT filed by this lane: a route term that self-gates on corpus separability (leave-one-out centroid accuracy over the corpus docs alone) — needs a substrate-first check and a GOAT gate across all suites.

## 2026-11-23 — Issue 121 CLOSED + REMOVED: the BM25 lexical floor lane — LANDED + ADOPTED, and the A2 small-n parity clause is enforced by CODE; the closing standing sweep carries no corpus-defect finding

The floor (`--bm25-floor`, `src/bm25_floor.rs` + `harness/runner/bm25_lane.rs`) was ADOPTED at Bench 200 (A-pre not-redundant, violations existed → issue 126). The A2 closing rule gained a small-n parity clause (issue 126's verdict): a suite with engine < bm25 on a fresh two-run record closes as FLOOR-PARITY@n iff n < 400 AND exact McNemar p ≥ 0.05 AND the point deficit ≤ 2.0 pp — it retires the finding, never counts as a PASS, and expires on any fixture/corpus/engine-scoring change. `bm25_floor::floor_parity` joins the engine's and the floor's forced rows (a mis-join refuses loud) and puts the computed verdict + every disclosure on the floor row; 9 gate tests. Closing sweep (Bench 205 addendum, two runs byte-identical on the verdict table): ag_news/emotion/xnli_en/banking77 PASS, semantic_defects FLOOR-PARITY@102; typed_decisions and massive_intent_en are typed n/a (the issue-125 label-vote contract) — the standing floor covers FIVE suites, a disclosed coverage gap (Bench 200's massive row was pre-gate and is superseded). B3 (the receipts-deletion cross-check, a report-only byproduct) was NOT built: no decision attribution names corpus rows today — re-open when one does.

## 2026-11-22 — Issue 131 CLOSED + REMOVED: synth-corpus payload-only hardening (CPU-ARC §D STAGE 2) — T1–T4 landed, the harvest closure counted 23k/44k test-echo refusals on real corpora

Landed `7a0734b` (lease zed-amo-071num@amo, folded at close): artifact rows carry `scaffold_hash` (BLAKE3 16-hex over the normalized frame; writer self-check + loader verify, legacy rows without the field keep loading) + the id tuple (suite/kind/variant); degeneracy refuse-and-count (whole-text <10 chars — payloads are legitimately short, the payload-read floor killed the lane's own fixture — + conservative CoT markers); the T3 contamination closure ALWAYS-ON at plan time: whole-text AND payload-window test-echo refusals (the Bench-089 class the slice audit cannot see — a pool row sharing only a span with a test row). Real-data `--synth-plan`: 23,184 (massive_intent_en) + 43,999 (banking77) test-echo candidates refused AT HARVEST, allocated yield unchanged (2048). Gates: 5 planted-violation arms + legacy tolerance, lib 728/0, clippy −D ×3 postures. UNEXECUTED: the corpus-ab V5 veto leg (no veto teacher on amo — openthai env is the Windows lane's, hosted mammoth owner-gated; re-run trigger = the next real veto run anywhere). Research 019's row 5 updated to LANDED. Full file life: `git log --follow -- .issues/131_cpu_arc_synth_corpus_payload_only_hardening.md`

## 2026-11-21 — Issue 112 CLOSED + REMOVED: LTT risk-target posture stays REPORT-ONLY (delegated verdict AGREE) — serving wiring refused at current cal sizes

T1–T6 landed 2026-11-08 (`threshold.rs` RiskTarget + `NotCertified` + `--gate-risk-target`; Bench 175 frozen read: 0/8 suites certified at α=0.10, 0 breaches, lever-off byte-identical; the α=0.30 probe certified massive_intent_en end-to-end; katgpt-core `cp_upper` consumed since Issue 989). Disposition (2026-11-21, delegated verdict round 1 AGREE, session `0cfbc462`): serving wiring REFUSED — the posture's expected serving answer is none-certified at our cal sizes (config surface, zero behavioral gain), advisory-terminal per the riir-dao precedent. Numeric re-open triggers recorded in Bench 175 §Disposition: (a) a board suite certifies at α ≤ 0.10 — a cal front of n ≥ 29 accepted groups carrying ZERO accepted errors, reachable via calibration-slice growth/re-fit; (b) a serving surface needing a caller-quotable certified-abstention guarantee. Full file life: `git log --follow -- .issues/112_ltt_risk_target_threshold_posture.md`

## 2026-11-21 — Issue 123 CLOSED + REMOVED: bench_preflight ANE blind spot — probe landed both halves; the routed runbook row landed in riir-ai

P0 landed 2026-11-18 (`76d7f87c`, lease zed-33a4c7a2@amo): preflight §7 aned CPU-delta two-sample proxy (refuse ≥ 1 full CPU-second over `ANE_PROBE_SECS`=3s, `ane=warm` warn, sudo -n powermetrics disclosure, loud `ane=unknown` never a silent pass) + `box_state.rs` ane_state/parser fixtures (7 tests) + the AGENTS.md axis note; P1 reflex half (AGENTS.md box-state paragraph) same day. P1's routed 4090 bout-runbook row LANDED in riir-ai 2026-11-21 (`248c81c2c` — perf_rematch.sh runbook block above `gpu_exclusive_check` + league-doc rule 12). Detection-only; no timing bar moved. Advisory follow-up (unfiled): functional-gate wiring inside perf_rematch.sh needs a cross-platform probe story (reflex §7 is macOS-only; 4090/Windows boxes need a demote posture). Full file life: `git log --follow -- .issues/123_bench_preflight_ane_blind_spot.md`

## 2026-11-20 — Issue 130 CLOSED NEGATIVE: the Lepski cascade adaptive-depth premise REFUTED on the reflex surface (Bench 203)

The i130 frozen read ran under the pre-registered gates (`26fcfba9` — slice/bars written into the issue before the run): **P-A failed 8/8 suites** (no grid depth beats the routed-whole reference — flat-to-worse curves at EVERY depth), **P-B failed 7/8** (abstain 68–97% of cal questions, driven by σ̂ = 0 on 75–100% — the per-doc compressed-length deltas are near-constant step functions, not noisy continuous measurements), **P1 structural: 160/160 in-domain grids inert** (k₀ ≥ 8·ln n > n/2 at the ≤64-doc per-label corpora — `implementable_j` = 0 everywhere). Test slice never read — the gates' own verdict path. Latency shape (UNPROVENANCED — preflight refused powermode=2 high, disclosed in BENCH.md): σ̂ 1–2.5 µs p50, cascade fold ~0.04 µs — negligible; the adaptive scoring pass 0.4–17 ms — over budget, corroborating upstream G2. Lane: `lepski_depth` feature + `--lepski-depth` (harness-only, G-ISO, `runner/lepski_depth.rs`); flag refuses exit 2 without the feature; default build byte-identical (fully gated). The consumer stays at attention/belief (riir-ai Issue 1239 — Research 681 §2.3's pre-named fallback). Fleet state: upstream G2 FAIL (cost), refine 254 NO-GAIN (watch row), reflex NEGATIVE (this) — the remaining open consumer is riir-ai 1239 only. Record: `.benchmarks/203_lepski_depth_g3/`. Session: zed-m3-i130lepski@m3, epoch 1795201690

## 2026-11-20 — Issue 129 CLOSED + REMOVED: the epiplexity mix arm + saturation check LANDED — `--corpus-ab-mix`, the paper's mix law REPRODUCES on massive

T1–T4 landed (`--corpus-ab-mix` modifier on the corpus-ab lane; default two-arm lane byte-identical — V5 gate + aliveness anchor unchanged, mix block absent from the default JSON): arms {gold 0.7800, synth 0.4333, mix25 **0.8300**, mix50 0.8200} → **MIX-LAW PASS** (a mix arm beats both singles, paired LB95 > 0 — arXiv:2608.11746 §H.3 reproduces on the real artifact). T2 saturation: massive NOT saturated (majority 0.0200 vs engine 0.7800). T3 prequential curve: acc plateaus 0.8133 from f=0.25, marginal LB95 +0.0000 after — the artifact's first 25% carries the whole gain; the Plan-641-consumer follow-up DEFERRED (Bench 991 G2 FAIL context in the issue record — the curve is the intake evidence when upstream revives). T4 canaries: `src/harness/runner/canaries.rs` (rep ceiling + frozen-scorer admission band with df-based LEAVE-ONE-OUT gold banding + the similarity×novelty conjunction load-bearing) + 5 fixture tests; the artifact reads CLEAN (rep 0.291 < 0.47, dup 0.000, outliers 0.1%, admissible 0.999). Gates: lib 718/0, harness units/families/seat 54/0, clippy −D lib+bins+tests + the probe_delta_ab posture, rustfmt clean; the scorer's founding bug (bigram bonus inverted below the noise floor) caught by the fixture battery pre-landing. Full file life: `git log --follow -- .issues/129_epiplexity_mix_arm_saturation_check.md`. Lease zed-m3-i129mix@m3, 1795202907 — folded at close. Session: zed-m3-i129mix@m3, epoch 1795202907

## 2026-11-20 — Issue 128 CLOSED + REMOVED: laya pin-refresh assessment — PIN HELD, no drift (upstream 0.4.35, 2,942 commits past the 0.3.5 pin)

Verdict PIN HELD: checkpoint LFS oids + 12 small-file BLAKE3s byte-match the pins, so the G5 frozen captures stay valid; six Research-425 serving deltas pin-side-irrelevant.
WATCH trigger: `option_layout: "parallel"` (relevant only with a re-packed checkpoint); laya-onnx as a second G5 oracle DECLINED (no ONNX artifacts in the hub tree).

## 2026-11-20 — Issue 125 CLOSED + REMOVED: the BM25 floor's label-vote contract enforced — typed_decisions-shaped suites are a typed n/a, never the panic

The loader was not the defect: the BM25 floor lane's label-vote contract was. Fix `floor_contract_violation` pre-flight in `bm25_floor_pass_inner` types typed_decisions-shaped suites as `Bm25FloorReport.not_applicable`, never a panic.
The engine-side probs-length assert was the correct panic and stays.

## 2026-11-20 — Issue 127 CLOSED: laya probes re-run after riir-infer 1239 (`EncodedQuestion.hidden` = true encoder output) — Bench 201

POST (riir-infer `595ce32b`) vs PRE (`14654abe`): pair_free_probe verdict stays `low`; rho_suite_probe banking77 k=256 Thm-3 bound flips HELD to VIOLATED (449.14 vs floor 467.41).
That contradicts katgpt-rs Issue 978's round-2 HELD; routed as katgpt-rs Issue 1236 (`fca33de8c`).

## 2026-11-19 — Issue 124 CLOSED — basis_cert re-measured after the basis_split eigenvector fix (Bench 199)

Fixes katgpt-rs `9cae0610f` (basis_split returned rows of V) + this repo's `sig_eigvecs` transpose (`33ddc0b`); amo re-run `3c0ab5fa`.
Bench 138 basis-derived columns VOID (held-out leakage now <=0.0016, was 0.54); Bench 139 T3 verdicts reproduce exactly.

## 2026-11-15 — Issue 117 CLOSED (T1–T4 LANDED) + REMOVED: the ESC-disagreement corpus internalization (Benches 195/196/197)

Benches 195/196/197: ESC capture (`84675ac`, `c300600`), sealed synth corpus (`e261fc2`, 2,048 accepted), frozen `--corpus-ab` read V5 PASS 0.7800 to 0.8133 (+3.33 pp, paired LB95 +0.0110).
Serving adoption (seating, arming, rate band) stays owner-gated, never wired here; the echo-gate rule in Lessons applies.

## 2026-11-14 — Issue 118 LANDED: bench_preflight is cross-OS (the power-axis port + the Windows regression row)

bench_preflight power axis branches on `uname -s` (macOS byte-identical; Windows `Win32_Battery`; Linux sysfs) — fixes `335e55e` `5e5c044` `162faf1`.
Gotcha: MSYS2 `/proc/loadavg` is a stub (Windows load = `LoadPercentage` x logical CPUs); Linux arm code-verified only (no Linux box).

## 2026-11-12 — Issue 114 T1–T13 LANDED: the JDI-wave suite births + the scorer machinery (Benches 180–187)

JDI-wave suite births + scorer machinery, Benches 180-187 (bfcl/api_bank, ragtruth, finentity, contractnli, isarcasmeval, home_appliance + case-exact scorer, BRIGHT/ToolRet nDCG, isarcasm_b multilabel F1).
Refusals stand: ACOS (licence null), BRIGHT as shaped (512-token truncation measures truncation), VAST, NLI4CT; site republish + rethink-060 fold owner-gated.

## 2026-11-13 — the mammoth-1 licence-resolution propagation (records only)

The 2026-11-07 "licence UNSETTLED" bullet was superseded: mammoth-1 resolved MIT (rethink Research 019 finding 1); superseded-note `eff92da`, rethink-side propagation `4a7457b`.

## 2026-11-13 — Issue 114 R4a complete: the seven knowledge-rung suite births (Benches 188–194), the queue EMPTY

Seven knowledge-rung suite births, Benches 188-194 (gsm8k, bbh, sata, cladder, cruxeval, gpqa_diamond, chessbench); zero new cargo deps; every fetch sha-verified, licence read first.
Chessbench's tie law (`chess_move_metrics`/`chess_move_of`) is load-bearing (0.0842 vs representative-only 0.0594); reflex half DONE, queue empty (MuSR, HLE blocked).

## 2026-11-10 — Issues 110 + 115 CLOSED (negative) + REMOVED: the conflict-band + synth-div falsification cells (Benches 177/178)

110 (Bench 177): the 69% CONFLICT band is not decision-relevant; wire extension closed NEGATIVE, re-open only behind a corpus-posture gate where conflict predicts error.
115 (Bench 178): synth_div Spearman +0.41/+0.48 vs the 0.7 floor FAILED; T3 diversity-aware pool weight never wires without new evidence.

## 2026-11-10 — Issue 111 CLOSED (negative): collective-worth probe — T3 matched-cost A/B FAIL, the committee verdict is the worse arming rule at equal spend (Bench 179)

Report-only `--collective-worth` / `--worth-ab` landed (`4046f8f`); T3 matched-cost A/B FAIL (Bench 179): both-wrong 13.5%, lanes not error-diverse, the committee verdict is the worse arming rule at equal spend.
Typed_decisions arming gain (+127 questions) recorded as diagnostic only, not a promotion claim.

## 2026-11-10 — Issue 116 CLOSED (negative): pick_latch consumer intake at the pick_domain seat — G3 FAIL, the hold costs accuracy (Bench 176)

`PickLatch` at the `pick_domain` seat (opt-in `pick_latch`, wiring `1540a07`, gates 7/7) — G3 GOAT FAIL (Bench 176): the hold costs accuracy; katgpt-rs Issue 987 lead consumed negative.
Re-open only on a NEW stream shape (adjacency-correlated serving traffic), never a re-tune.

## 2026-11-09 — Issue 113 RESOLVED: JDI board moved 11-06 — REAX 1.3 new blended #1, teacher pointer unchanged (mammoth-1)

`watch_jdi.py` fired CHANGED (exit 1) after a four-day-stale pin (fetched 11-02, last board 10-29); the signal was filed, read, and re-pinned in one sitting (`--update`, the only writer).
Standing watch discipline unchanged: CHANGED = file-an-issue signal, never an auto-repin; offline boxes skip loud.

## 2026-11-06 — Issue 108 CLOSED (negative): CEILING_CONTRACT_V2 re-judge — κ 0.4496 < 0.70, the local seat ladder cannot price sst5 gold

CEILING_CONTRACT_V2 (`fdb3913`) re-judge on 600 sst5 items: kappa 0.4496 < 0.70 bar (unmoved), so the local seat ladder cannot price sst5 gold.
Validity PASS both seats (Bonsai 40/40, Qwen3-8B 39/40); g-hat Bonsai 0.7379, Qwen3-8B 0.6911.

## 2026-11-06 — Issue 108 cells: the gold-support ceiling probe (contract V1 + first cell + cross-family + LOCALIZE)

`--ceiling-probe` report-only arm under `CEILING_CONTRACT_V1` (`.docs/02_protocols/ceiling_adjudication_contract.md`): seat ladder Bonsai-27B PQ2_0 / Qwen3-8B, twin-control validity 0.85, verbatim-quote law.
LOCALIZE cell `fccf497` (22 disagreement items, Qwen3-8B repro 22/22); V2 re-judge above closed it negative.

## 2026-11-05 — Issue 109 CLOSED (landed): the gate-fit threshold-stability audit — all 8 board suites STABLE (Bench 174)

`--gate-stability` audit (B=200 SplitMix64 resamples): all 8 board suites STABLE, max SD 0.0197, zero vacuous resamples, zero knife edges (Bench 174).
Saturation support cliffs adjudicated `seam_support_cliff_at_zero_not_flagged` (quantization, not fragility).

## 2026-11-04 — Issues 106 + 107 CLOSED NEGATIVE + REMOVED: the supervised-readout class on reflex features is 0-for-2 (Bench 172 pair + Bench 173)

Supervised readout on reflex features 0-for-2 (Benches 172, 173): the first run's "floor violated 46-74%" was an in-sample overfit artifact; the corrected split-half protocol held the Thm-3 bound in 4 estimable arms, gains <=9.5% of identity.
Commits `186a634`, `61a65d0`, `74643fb`.

## 2026-11-03 — Issue 105 CLOSED: pair-free probe example — laya ↔ modelless hashed-bag transport (riir-train Issue 663 T2)

Example shipped `43fea6b` + `61cd062` (round-robin shard sampling in `load_rows` — the head-only slice had collapsed the class census); results recorded in riir-train [Bench 691](../riir-train/.benchmarks/691_pair_free_probe_t2.md)
(verdict `low` on all three suites; the GL(k)/nuisance mechanism recorded); close `95fcea9`; the ρ rider stays with katgpt-rs Issue 978.

## 2026-10-30 — Issue 104 CLOSED (recorded negative): the learnability-gate class — the too-easy pole IS where the lift lives

Bench 171; landings: claim+pre-registration `3596fca`; the lane (`learnability.rs` + `examples/learnability_gate.rs` + additive `synth_ok_cases`/`learnability_rule` disclosures), bench record, and issue close land in THIS commit.
Gate class verdict NEGATIVE at every rung (paired gated−ungated LB95 −0.0159 at the pre-registered p75 primary; p50 V5 FAIL outright; 0 gated-only wins at any dose) — ungated artifact stays seated, same posture as Benches 120–122.

## 2026-10-30 — Issue 103 CLOSED: serve request read under a TOTAL deadline (`RequestDeadlineGuard`)

**Status: Resolved. Fix `d947fa5` (HEAD at close; the general law = riir-refine batch 316 `per-read-timeout-vs-request-deadline`,
corpus `4d1fdb2e`; sibling fix riir-instinct issue 024 `c2f909b`).** (`02523aec`)

## 2026-10-28 — Issue 102 CLOSED: robust_ab inline f64 sigmoid delegates `exact_sigmoid_f64` — the router.rs copy-gate class, site 2

**Status: Resolved. Landings: claim `597dc0e` + fix `b1fc3fe` (delegation + frozen-legacy pin; one file,
`src/harness/runner/robust_ab.rs`). Same-day filing → same-day fix (the train-648 pattern).**

## 2026-10-27 — Issue 101 CLOSED: run_r1_read.sh no longer lies success — leg-rc abort + PATH pinned at BOTH ends, two-sided battery executed

**Status: Resolved. Two lanes, one checkout — `zed-amo-blockfix` landed the issue-file documentation + disclosures (`c1bcb94`,
`77960e1`) and `amo-rig-fix-lane` (claim `4372e6f`) the rig fixes + verification battery; the rig files are untracked** …

## 2026-10-27 — Issue 100 CLOSED (recorded negative): inductive-bias lane-seating diagnostics — no separable screen

**Status: Resolved-negative. Landings: probes `936b014` (`--robust-ab` T1 + `--label-smooth-ab` T2, `runner/robust_ab.rs` + one
`run_phases` phase fn; `SuiteResult.inductive_bias` skipped when unset → results.json byte-identical), T2 fix `bb39c3f`** …

## 2026-10-27 — Issue 099 CLOSED: the reflex fmt gate (katgpt-rs Issue 946 port), scoped — never `cargo fmt --all`

**Status: Resolved. Landings: gate `3934747` (scripts/fmt_gate.py + guard layer 11 + 6-row drain list), layer-echo renumber
`be50372`, recipe v3 `c6b9757`, drain `747c8ea` (the 6 files formatted + the list emptied in one commit), guard-header prose** …

## 2026-10-26 — Issue 098 CLOSED: the harness runner.rs carve — the 12,097-line monolith decomposed along the 20-module convention

**Status: Resolved. Landings: T1 `6e4737a` (comparison-lane bodies → `runner/lanes_wire.rs` + `runner/lanes_hosted.rs`), T2
`0687e6c` (report tail → `runner/report.rs`), T3 `77db63f` + `9c80a93` (`run()` split into phase fns in-place, then moved to)** …

## 2026-10-26 — Issue 097 CLOSED: the `--all-features` suite failures — density's inline GMM state was a stack bomb; the slice-leak oracle carried three drifted text-rule copies

**Status: Resolved. Landing: reflex `7f8f645` (claim `764964d`; the fix commit rehashed `d696538` → `7f8f645` on the fb57678
rebase — this file's hash is the corrected one).** (`062ec1e`)

## 2026-10-25 — Bench 161: the 635 T4 router-fold unblock — `classes_spelling` consumer + the t20k emotion/sst5 recapture — the emotion lift CONFIRMED (routed 0.7712, +14.1 pp over pplx)

**Status: Record.** Instrument reflex `22fb1c2` (the router canonicalizes both columns into the sorted-corpus space: names
inverted through the in-bin `classes_spelling` maps, gold/pick/q permuted when the source carried the student order; malformed) …

## 2026-10-24 — Issue 095 CLOSED: the StartLux-Decision v1.1 comparison lane — T1–T4 all landed; 4/8 incumbent suites beaten; the NC-lineage teacher corpus is sealed

**Status: Resolved. Landing: reflex `3a9e8f5` (T1 lane module + T2 harness wiring — `src/lanes/startlux.rs`, `--startlux`,
`--distill-teacher startlux`, 5 stub-listener tests, clippy 3 postures + lib 443 green);**

## 2026-10-23 — Issue 096 CLOSED: fetch_datasets resume truncation at a deduped page — the predicate consults the page's own num_rows_total

**Status: Resolved. Landing: reflex `9f686a8` (fix + two-sided self-test + guard layer 8 + the manifest pin-state note).**
(`c2bf5abc` · `ebfb0317`)

## 2026-10-18 — Issue 093 CLOSED: CorpusDistanceGate capacity-law drift MEASURED (Bench 154) — drift confirmed, no desert, response owner-gated

**Status: Resolved (recorded negative — T2's negative-close condition FAILED by its own law, so the record carries instead of a
close; file closed at owner direction).** (`6a9376e`)

## 2026-10-18 — Issue 085 CLOSED: the Drex v1.5 revisit — T0 resolved + T1 published; T2/T3 owner-gated (re-open = explicit written permission only)

**Status: Resolved (agent-executable work done; remainder owner-gated).** (`5fc1649` · `7ff32856` · `e8f79610`)

## 2026-10-18 — Issue 090 CLOSED: the jeva lane + the null/K-stability probe family — all legs landed and measured

**Status: Resolved (lane landed + board measured; C2 closed NEGATIVE).** (`83031d2` · `a3cd05c` · `a829918` · `85d0232`)

## 2026-10-16 — Issue 092 CLOSED: the 2-feature readout-gate candidate MEASURED NEGATIVE (Bench 151); the 047 acceptance stands

**Status: Resolved (negative; landing `fbdbf10`, issue filed+claimed `f767c64`).**

## 2026-10-16 — Issue 091 CLOSED: jdi_tranche1_fetched_count_floors now skips LOUD on a present-but-PARTIAL fetch

**Status: Resolved (fix `c48779f`, canary-proven both arms).**

## 2026-10-15 — Issue 089 CLOSED: the margin-null T1 — perm-disagreement carries NO signal on the modelless lane (0/345 untied slots); the residual laya signal closes it as a comparison note

**Status: Resolved (Bench 145; the issue's pre-registered scope statement executed as written).**

## 2026-10-14 — Issue 088 CLOSED: the mmlupro_jdi "unreplicable sample law" was a TRANSCRIBED PRIME — the law runs as documented, under a house fold that is not fnv1a64

**Status: Resolved (docs + pins; the prime itself stays, owner-gated).**

## 2026-10-14 — Issue 087 CLOSED: the JDI panel instrument complete end-to-end (Plan 012 A+B+C+the B2 clef fold) — the floor read exists as rethink Bench 067's three-lane record

**Status: Resolved.** The harness gained the JDI panel's four choice-shaped public benchmarks as suites (`winogrande_jdi` /
`hellaswag_jdi` / `anli_jdi` / `mmlupro_jdi` — the official splits ARE the board's row counts, 1267/10042/3200/12032), the …

## 2026-10-11 — code_fixtures RETIRED from the harness (owner call; board 9 → 8)

**Status: Resolved.** The last self-authored synthetic suite — harvested from this repo's own fn spans, n=32, BLAKE3-frozen
fixture (`code_fixtures_frozen.json`), seat-marked `synthetic` — is REMOVED.

## 2026-10-10 — Issue 084 CLOSED: corpus dot-name test red on every Windows box — the trailing-dot fixture is unrepresentable on NTFS (visible-skip + interior-dot companion)

**Status: Resolved** (reflex `bca951c`). `corpus::tests::directory_names_load_verbatim_including_dots` (Issue 081 T2c) failed on
every Windows box: Win32 path normalization strips trailing dots (and spaces) from the LAST path component at dir …

## 2026-10-10 — Issue 083 CLOSED: the site modelless timing graduates to quotable (bench 137's quiet-box re-read) + the vacuous-carry publisher fix

**Status: Resolved.** The home chart's "timing failed the loaded-box check — re-run pending" presence row (`Reflex · modelless`)
retired. (`8028a10` · `f068ae6` · `0413dcd` · `d3aeeae`)

## 2026-10-09 — Issue 081 CLOSED: the Jev-Mem System-One backend lane — zero-fork T1 adapter live, T2 parity-plus at −21% work, the stopping lever measured CLOSED on this substrate (T2b/T2c); T4 declined by the owner

**Status: Resolved.** The lane's full arc (Benches 133/134/135/136, reflex `a53ce4b`+`a3ba564`): T1 landed the native
`POST /v1/systemone` TypeSafe route (zero-fork, 14 wire gates, honest abstain mapping, `model:"reflex-modelless"`);

## 2026-10-09 — Issue 082 CLOSED: the pplx-decider v1.1 lane measured end-to-end (bench 132, MLX-4bit posture on M3) — board rank does NOT transfer to our suites at amplitude in BOTH directions (banking77 −15pt vs clef-flash; prompt_injections +34pt, xnli +14pt); site edition 2026-10-9 deployed; the 623 per-suite-teacher decision recorded; the standing JDI sha-watch armed

**Status: Resolved.** The JDI board's new #1 (Perplexity Decider v1.1 27B, Apache-2.0, published 2026-10-05) measured on our 9
frozen suites via the pplx lane (`src/lanes/pplx.rs`, the clef/agentjev sibling shape, 11 wire tests, reflex `741bda3`).

## 2026-10-09 — Issue 080 CLOSED: the wanli_en ESC re-source lane complete end-to-end (fetch → ledger → wiring → Bench 130 → the last leftover fixed); the t3 slice_leak wiring gate un-panicked for the Thai suites

**Status: Resolved.** The reflex-side half of the ESC re-source (rethink Issue 024 owns the re-fit) landed in one lane 2026-10-08;
the leftover PRE-EXISTING failure it reported (the opt-in `t3_runner_wiring_reproduces_the_probe_over_built_cases`) …

## 2026-10-08 — Issue 079 CLOSED: the legacy `k == N` position binding replaced by the index-anchored law — typed content-bound at the default (0.5630; board posture + per_byte lever 0.5700, −0.25 pt vs the leaked 0.5725), sst5's ordinal binding byte-preserved, the perm control PASSES on all ten suites, instinct H2 typed seat digit-holds 0.6475 (T2 PASS)

**Status: owner-gated A/B/C resolved via the Claude verdict protocol (round 1 REVISE — four amendments, all executed; round 2
re-confirmation RATE-BLOCKED at the reviewer's weekly limit — the round-1 verdict + the measured gates carry the decision)** …

## 2026-10-08 — Issue 078 CLOSED: the `--d1` lane landed — d1-3B measured third on typed (0.6510) but BEST-in-family calibrated (ECE 0.037–0.051 raw, no temperature artifact shipped), order-biased on 3 of 6 probed suites; Windows torch cannot run their one-pass tree (flash kernels absent through 2.11+cu128) — the windows-split posture disclosed

The lane (`src/lanes/d1.rs`, mirror of drex.rs on their official `/decisions/v1/systemone` wire, `D1_SERVE_URL` default
loopback:8078; `--d1` flag, `SuiteResult.d1`, `RunMeta.d1_lane`, perm-probe `--d1` mount, JDI crosswalk + dump-items +) …

## 2026-10-08 — Issue 077 CLOSED: the option-permutation probe falsified "invariant by construction" and the fix landed — content binding for the classification suites; drex measured order-biased, agentjev content-bound, laya tail-fragile

The probe (`--perm-probe`, exclusive early-exit mode): every probed lane answers the SAME choice questions under K deterministic
option orderings (identity + 4 SplitMix64 shuffles, `slot_seed(case_id,qid)`; every permutation vector recorded) through …

## 2026-10-08 — Issue 076 CLOSED (Drex follow-ups): the det ✗ was the timing tail, measured twice more; the per-kind cells are lane surface

Three tasks, all landed: T3 the `decide_raw` latency-tail strip + test (`cd0248b`, from Bench 125's control — a raw byte-compare
measures their clock, never the decision); (`e7111bc`)

## 2026-10-08 — Issue 075 CLOSED (the G4 800-alloc red at the nb_ridge posture): a per-question env lookup, not the ridge math

Root cause measured, not guessed (`284cc98`): `std::env::var_os` ALLOCATES on Windows even for a MISSING variable (probe: 1000
missing-var lookups → 1000 allocations, standalone counting-allocator binary), and the `[ridge-dbg]` guard read the env …

## 2026-10-08 — Issue 073 CLOSED (the Drex DLM comparison lane): measurement-only, card vindicated over homepage

Closed by the sibling session the same day it landed (T1–T4+T6 @ `48206d5`, T5 @ `a1bae34`); the issue file's own status block
said "removed per the noise-reduction rule" but the removal never happened — this entry completes the closure and the file …

## 2026-10-07 — Issue 072 CLOSED (`--dump-items`): the per-item outcome dump instrument served rethink 028's POC the same day it landed

Landed as `fd8e832` (same commit as this issue file, per the cross-repo hygiene rule) and closed the same day: riir-rethink's
Bench 062 (population-scaling POC, Issue 028 T1–T6) cites it as its instrument — the close condition.

## 2026-10-07 — Plan 011 CLOSED (the Clef comparison lane + JDI protocol adapter): the C4 headline verdict on the local posture

The owner call (2026-10-07, "close on local posture") supersedes C4's verdict-round-3 gate (the hosted-Clef deciding cell): the
hosted Workers-AI run never became credentialable — both provided CF tokens lack Workers-AI scope (probed 2026-10-03: 403) …

## 2026-10-07 — the artifact-lane structural adoption (riir-ai Plan 623 T5): manifest seed + gitignore law + gate green; the synth-corpus durability finding recorded

`artifacts/manifest.toml` seeded (schema v0, ZERO rows) + the directory law (`artifacts/**` + `!artifacts/manifest.toml`);
`ci_artifact_boundary --repo` PASSED zero findings and the sweep reads `✓ riir-reflex: migrated`.

## 2026-10-06 — Issue 071 CLOSED (the harness's duplicate SplitMix64 streams → one substrate home)

Duplicate SplitMix64 (`suites.rs` + `echo_gates.rs`) consolidated: minimal `479b042` + substrate half katgpt-rs `514989664`
exporting `katgpt_types::rng` + reflex `147309c` re-exporting `katgpt_core::types::rng::SplitMix64`; frozen-golden …

## 2026-10-06 — Issue 069 CLOSED (the public artifact fetch lane, riir-ai Plan 623 T6)

`scripts/fetch_artifacts.sh` — pulls public-class assets from `hf://gist-rs/<repo>-artifacts` into `artifacts/cache/`, BLAKE3 +
exact-size verified before use; protected rows refused; self-contained (a fresh public clone is the acceptance env); the …

## 2026-10-05 — Issue 070 CLOSED (the eval path's allocation surface: the scratch-refill face `eval_case_into`; serve-path pins 83 → 42 and 157 → 79)

Filed from instinct Issue 021's close-out: `eval_seat_abstained` (`1701f82`) + `eval_case_into`/`CaseEvalScratch` (`e0c43c7`) —
one caller-owned frame, `engine_request_into` refill, `answer_probs_pick` the ONE noul-flip/forced-argmax law; parity …

## 2026-10-05 — Issue 068 CLOSED (the lane HTTP micro-client extraction: one `parse_http_response`, chunked handling for every lane)

`src/lanes/http_mini.rs` (`d12e5d6`) — one std-only HTTP/1.1 client; clef's chunked decoding folded in for EVERY lane;
`LaneHttpError` Display formats byte-preserved; paw deliberately NOT a consumer (curl subprocess).

## 2026-10-05 — Issue 066 CLOSED (the fused-abstain density half: wired, measured, not certified — the many-label signal recorded)

[Bench 124](.benchmarks/124_density_gate_ab/RECORD.md) — the LSL App-E density half (arXiv:2610.02126) as the `density_gate`
feature over katgpt-rs `gmm_support` (Plan 618 `1d8da4862`, Bench 908); verdict NOT CERTIFIED (LCB95 < 0 all six suites at) …

## 2026-10-05 — Issue 065 CLOSED (the quotable-timing backlog: every comparison lane now plots)

[Bench 123](.benchmarks/123_lanes_rerun_4090_boxstate/RECORD.md) — four 4090 lane re-runs, one window, BoxState-stamped (openthai
11/11, clm 8/8 44.46 ms, agentjev 8/8 45.17 ms, gliner 8/8 22.85 ms); modelless controls bit-identical everywhere.

## 2026-10-04 — Issue 064 closed (the projection-ascent density gate: works as designed, buys no accuracy)

[Bench 120](.benchmarks/120_synth_density_pilot/RECORD.md) kill-gate PASS;

## 2026-10-04 — Issue 054 closed (all four parts terminal)

Part 1 openjev lane TERMINAL (owner: the 27B model is too huge); Part 2 prefix-state REFUTED for laya (ModernBERT is bidirectional
— no causal prefix state; shape stays valid for GDN decoders);

## 2026-10-03 — the v0.2.4 release cut

Tag `v0.2.4` → `e616814` (code identical to `4bea9fc`; docs-only sibling commit not force-moved over), 6 assets, brew tap
`813cb68` + scoop `596e156`; headline lanes: Issue 063 first-corpus (`RIIR_REFLEX_CORPUS`, `/healthz` `"corpus":…`) + Issue 062 …

## 2026-10-02

thai_sib200 pool floor 560→400 (`slice_guard::MIN_POOL_ROWS`, re-based on audited pool-after-cal); Bench 110 OpenThai EXL3 4.0-bpw
board NO-GO by the pre-registered letter, PROVISIONAL (riir-infer Plan 617 Phase A5, `617_openthai_exl3_4090*`);

## 2026-10-01

Issue 057 CLOSED (Bench 102 + reflex-site `8d33e3f`+`2b699f0`): the LANE_CARRY corpus-axis gap — every host slot can now refresh
published timing on a corpus change; the `_carry_into` defect (digest(new pool) + timing(old pool)) made m3 …

## 2026-09-30

Plan-426-T6 seat half `776e8db`: `seat::prepare_seat_with_synth` — blake3-verified overlay applied at BUILD time,
`specs_corpus_extended` SHARED with the corpus-ab lane; consumers instinct `c7b7165` (`INSTINCT_SYNTH_CORPUS_DIR`). (`0ce46a8`)

## 2026-09-29

Bench 090: paw-LOCAL twins for the new suites (accuracy-neutral vs hosted, det ✓ ×4, byte-identical ×2; the rule-had-not-generalised class
fixed at root — `paw::resolve_shapes` is the ONE per-shape resolver for BOTH lanes; M3 venv + sccache trap) …

## 2026-09-28

Bench 084: openthai all 17 suites on the 4090 (fp32 pinned via `OPENTHAI_SYSTEMONE_DTYPE`; massive 0.9200 == M3 exact; publish
steps + `PUBLISH_BENCH_LANES` law recorded in the doc's §Publish). (`d046a67` · `e66588c`)

## 2026-09-27

Issue 043 noul-polarity record: probe `37cb732d` (positional prefixes flip the preferred polarity by region; stratified slices discriminate at every budget), verdict `44bb7cbd`.
Issue 048 CLOSED (Bench 071: the combined-posture LCB leg is a PROVABLE no-op, all ten rows byte-identical; the Bench-070 repro
byte-exact incl. probe_lcb floats; watch item = sst5's combined LCB +0.0152). (`fe7c123` · `842f89d`)

## 2026-09-26/27

Issue 033 PAW lane CLOSED (record hash-pinned here): Posture A hosted + ft-tier cells (Benches 049/055/054 — the Issue-825 twin, ⚠
the M3 record was RENUMBERED 053→055) + Posture B local llama.cpp (Bench 056, accuracy-neutral, det 4/4, the uv-venv) …

## 2026-09-26

Issue 020 CLOSED — the riir Metal lane beats python torch MPS on every published cell, p50 AND p99 (Bench 050: 9/9 + 9/9;
full-lane 17/17 + 17/17, reflex-site `6074b2b`): ladder T2–T12 in riir-infer (waste removal, coalesced Wᵀ, packed) …

## 2026-09-25

Issue 007 CLOSED (`corpus_db` P1 `307a10b`; P2 DECIDED — the trigger was measured fired, answered in-harness as Issue 024's
`slice_leak`; deferred: corpus LOAD-from-kv until a consumer exists). (`78a91c3` · `5c8ec2a` · `36e4e0a` · `69a6eae`)

## 2026-09-24

Issue 026 CLOSED — `laya-riir-cuda` green (backend riir-infer `.issues/002`, records `e99d767`/`1efc8b7`; cudarc 0.19 + nvrtc
sm_89, the Metal architecture ported; `CudaSlice::clone()` is a dtod COPY, caches hold `Arc`); the 4090 row cpu→cuda (⚠) …

## 2026-09-23

crates.io publication DEFERRED (owner-gates menu v2 row 2) — no `cargo publish` until an external adopter asks; `katgpt-core`
ships to crates.io so a future publish needs no sibling-strip. (`367766c` · `932a2a3` · `00aa6221` · `2aa2dda`)

## Lessons

- Box state is part of every latency claim: power source, power mode (`pmset powermode` is a 3-state enum — only 1 refuses), load,
  settle-since-plug-in; `scripts/bench_preflight.sh` + `box_state::capture()` stamp it, never assume it.
- Release objects go on the DIST repo `gist-rs/reflex`, never this source repo; `gh release upload --clobber` with a renamed file creates a second asset — delete, re-upload, verify.
- 4090 comparison-lane windows: serialized passes only (never beside laya CUDA or the perf league), `--gpu-memory-utilization 0.72`, one fixed warmup request first, same-box latency law.
- Numbering collisions are the recurring class (018→019, 026→027, 033→034, 053, 061→062, 070→071): `ls .issues/` + fetch +
  `git log HEAD..origin/develop --name-only` before allocating; numbers never reused, renumber + citation rewrite.
- Metal chain-cache contract: ops need `begin_pass` per boundary — `(ptr, len, epoch)` keys silently hit stale slots at recycled
  addresses (a red after gpu_lock = caller epoch violation, not contention); the weights cache deliberately has NO epoch …
- A Metal staging stride must EXCEED the staged tile's row width (overlap corrupts silently); compare only within
  position-balanced swapped pairs; a vendor library (Apple MPS) is a Metal-stack change — price it before any kernel rewrite.
- The fused GLU output must be written to its own contiguous buffer (`[rows, 2I]`); bit-parity ports must mirror the SIMD-strided
  reduction (`candle_vec_sum`) and use `libm::erff` — approximations drift 1e-2-class through 22–28 layers.
- Selection law: the STRATIFIED selection slice, never the raw label-clustered cal; cal never enters a fit, the test split is read
  once; an accuracy promotion that breaks the G1 floor is a failed gate (Bench 064's massive, the xnli blend).
- noul questions never take route terms (k==N==2 anti-alignment) nor fitted heads; `noul` wire questions carry no options — sequences ride `state` one line each.
- `code_fixtures` is commit-relative (its cases are this repo's own source spans) — population-excluded from the cross-host drift gate, frozen `code_fixtures_frozen.json` + BLAKE3 pin.
- Author-synthetic fixtures leak by construction (the four-time corpus-overlap recurrence): `fixture_hygiene.rs` is the one shared checker; at-chance wide-eval reads killed the six families.
- Python subprocess lanes on a cp874 box: reconfigure stdin AND stdout/stderr to UTF-8 (`backslashreplace`); uv-venv trampolines
  deadlock on close-then-wait (Drop kills-then-waits); sccache breaks llama-cpp-python builds — mask it from PATH.
- Site publishes are lane-scoped (`PUBLISH_BENCH_LANES`) — uncalibrated by-product controls must never overwrite published
  postures; a fresh-docs publish wipes undeclared lanes (`guard_wholesale_replace`), the update path does not.
- The publisher carries staleness keyed on own-timing incumbents (LANE_CARRY) — a carried incumbent's equal digest stamps accuracy, never timing.
- CUDA: `CudaSlice::clone()` is a dtod COPY (caches hold `Arc`); dynamic smem died at the 48 KB default (footprints are
  compile-time bounds); block-fit on SM count, not the Metal m-floor; CUDA graphs closed NEGATIVE (`gpu == wall`).
- `laya_batch_parity` (the multi-question gate) must run at EVERY device posture — single-question G5 passed while packed attention ran on zeros.
- HF fetches ride 429 walls: cooldown + resume, the `SUITES` filter avoids pointless pulls; dataset pages byte-verified with `cmp`/SHA256 before any re-measure.
- The `.benchmarks/.highwater` is a single-line counter — read it with `head -n 1` (a `tr -d` reader concatenated "109144").
- `REFLEX_BENCH_HOST` is REQUIRED on the 4090 (unset label refuses at row birth); a lane nobody owns renders as `not run` on the board — a documented default posture, not a defect.
- Density/synthesis gates: echo gates (abstention-entropy KL + OOD word-dropout) are mandatory on every `--corpus-ab` pass; a clean V5 PASS with a negative gate-rung reads ECHO = the lane dies.

## 2026-11-15 — Issue 119 context-invariance probe CLOSED — G3 FIRED (Bench 198)

G3 fired at the pre-registered cell (Bench 198, m3, PROVENANCE quoted): g2a_sem_plac pooled LB95 −2.95 pp (n 241, 7 suites), g2a_sem_fused empty-at-fused (the score gate abstains heavily on this seat — n=0 cells named, never fabricated) …
**Scope: that run table, THAT engine (bag-of-hashed-words additive features), the tested families — not the class.** Re-open trigger: an engine with order-/context-sensitive features (position-aware n-grams, attention …

## 2026-09-22..24 — releases v0.2.2 / v0.2.3 + the reflex bin rename (moved from AGENTS.md, 2026-10-30)

v0.2.2: bin `riir-reflex` → `reflex` + fitted Tetris head + Metal-default laya (p50 78.1 vs 176.8 ms) (`367766c`, `932a2a3`);
v0.2.3: three-board release (lanes katgpt-rs Bench 880, flappy katgpt-rs Bench 882) with the Metal BK64+xwide lane (`a51ea42`).

## 2026-09-22..10-01 — the laya Metal ladder (moved from AGENTS.md, 2026-10-30)

v1 (Issue 005) 79.0/78.7/38.5 ms → pass 1 28.3/28.3/12.2 → pass 2 `4ef290c` → pass 3 `a51ea42` (beats the python oracle) →
pass 4 fused flash_attn → T12 head-defer + split-K folds (riir-infer `be46033`, `53334f9`) → T13 MPS GEMMs 9/9 p50+p99 wins (Issue 020, Bench 050).

## 2026-11-24 — Issue 133: ES-derived runtime variant selection + confidence-as-reward loop CLOSED — negative (T1 sweep: the class is covered)

The ES-at-Scale fusion ideas (arXiv:2509.24372 → reflex issue 133) die on the owed sweep (`3e34d1e`; full pins + verdict in that commit's issue-file history): the covering class is **Thompson-sampling online model selection** (arXiv:1905.08874 — production Thompson routing over a model pool; arXiv:2505.12092 — 2025 regret analysis), which covers population-of-config-variants-scored-at-runtime; LCB-vs-Thompson + abstain-to-incumbent are conservatism choices inside the class; and the engine already ships the nearest analogue (`mc_ensemble`, Plan 008/Bench 092 — serve-time seeded variant population → LCB ranking + rejection, its pre-registered null FIRED as an abstention channel). Idea B (confidence-as-reward) is dominated on every measurable surface (deterministic labels per R429's standing finding) and T2 finds NO surface satisfying (no gold labels) ∧ (legal mutated state) ∧ (plausible agreement signal); the ESC rate-guard latch stays the family's one legal mutated state. Re-open condition recorded in the sweep note: a label-free serving surface with a legal latch AND evidence the agreement signal correlates with outcomes there.

## 2026-11-24 — Issue 132 CLOSED + removed: SSR-distilled ordinal arena metrics — all code halves landed and verified, Item B NO-GAIN, the republish is a standing data event

Item A in-process `b6920214` (KS_sim + per-case Spearman + CI95 + the marginal-lane falsifier, ORDINAL_SUITES sst5-scoped); publisher `compute_ordinal` reflex-site `c23f65b`; site template `renderOrdinal` reflex-site `093746b` (present in `bench/index.html`). Item B CLOSED NO-GAIN (delegated verdict `d0c26531`: the stop condition fired — no captured free-text answers; the local-capture escape hatch REJECTED as a manufactured cell). The two-host republish renders the ordinal block at the next results.json carrying it — the standing bench-republish discipline, not an open task. History: `git log --follow -- .issues/132_ssr_ordinal_arena_metrics_and_anchor_mapper.md`.

## 2026-11-28 — sprint!136 CLOSED + removed: the bench_preflight mid-run load watch landed (the box-state law's window half)

The sampler `src/harness/load_watch.rs` (`1dae2a31`, zed-71634118@4090): background thread samples load ON the cadence grid (never t=0), the aggregate prints into the run's own log body at process end — grep token `load_mid_run_max=` (the sprint!020 detection lesson: the breach must be greppable in the log, not only in the end-mail). Env laws: `REFLEX_LOAD_WATCH=0` the exact-literal DEMOTE (byte-identical incumbent, verified live), `REFLEX_LOAD_WATCH_CADENCE_SECS` the override (junk falls back LOUD), `REFLEX_LOAD_WATCH_STRICT` PROMOTE-ONLY (breach exits 2 — the out-of-spec label automatic, the sprint!020 round-3 manual post-hoc act retired). Breach comparison is strict `> MAX_LOAD`, the same `box_state::judge` comparison as the launch gate, so launch-pass/mid-run-breach can never disagree at the ceiling. 9 lib gates + live validation on the loaded 4090 box: armed run over a real 6-suite perm-probe caught `load_mid_run_max=12.24 exceeds 6`, demoted run silent, strict+5s-cadence run exited 2, short window rendered honest `samples=0`. Mechanism validation only — no latency claim from those cells (the box was deliberately loaded). The poison-witness surfacing stays DEFERRED: the orchestrator's poison-record seam is cross-machine, unreachable from this repo; the sampler covers the same blind class by measurement — re-open only if that seam lands. Filing + design record: `git log --follow -- .issues/136_bench_preflight_mid_run_load_gate.md`.

## 2026-11-29 — Issue 134 CLOSED + removed: the SenseNova local-teacher lane — shipped, B5 completed UNDECIDABLE-BY-ABSENCE, record home = rethink 068

The lane landed `801ffca6` (2026-11-26): `src/lanes/sensenova.rs` (the repo's first chat-completions wire, parser written against the 068 probe's OBSERVED shapes — `content` final-answer-only, CoT in `message.reasoning_content`; read BOTH), `TeacherForward::Sensenova`, the `--sensenova` comparison lane; 15 lane tests, lib 761/761, clippy -D ×3 postures. B5 COMPLETED 2026-11-28 (amo zed-6addfb44): verdict UNDECIDABLE-BY-ABSENCE — the no-CoT dial posture answers OFF-CONTRACT under the harness's refuses-loud law; trained posture unservable latency; candidate NOT elected, mammoth-1 keeps the served seat, the ESC think-leg candidate cell CLOSED. Follow-ups landed with the cell: the masked-timeout fix `7d3803c` + the module doc's reasoning-class note; evidence dirs committed `6a4f4861`. Full record + re-open triggers live in riir-rethink `.issues/068` (its commits `7e3dc1b`/`f4c06b4`/`4b90dfb`) — this file was the reflex-side arm record, pure token cost after the verdict. The stale open `**Claimed:** zed-a73720e4@m3` line folds with the removal (the same lease is already recorded closed in rethink 068 — the cell reached its stop state). History: `git log --follow -- .issues/134_openai_wire_construct_teacher_variant.md`.

## 2026-11-29 — http_mini socket-timeout errno test fixed for Windows (found by the i699 pre-flight on the 4090)

`socket_timeout_spellings_carry_the_timeout_kinds` hard-coded the macOS errno values from the i068 diagnosis (EAGAIN 35 / ETIMEDOUT 60) and failed deterministically on Windows (`from_raw_os_error(35)` decodes to neither WouldBlock nor TimedOut there — first seen on this box running the lib suite during the i699 T2-s pre-flight, 772 passed / 1 failed, failure in 0.00 s = by construction, not load). Fix: per-target constants — Windows carries the WSA spellings (WSAEWOULDBLOCK 10035 / WSAETIMEDOUT 10060), non-Windows keeps the Darwin values; same two kind assertions, intent unchanged. http_mini 8/8 green at `--features laya-riir`; no production code touched (the read-site classification was already correct — only the test's constants were macOS-only).

## 2026-12-04 — Issue 137 closed: plan-663 parallel guard port green end-to-end

Port `782db3767`; exec-bit fix `7da30be3` (the Windows-born driver was 100644 — rc 126 on amo). Full parallel gate on amo job 6e864a02 @ `7da30be`: ALL LAYERS GREEN, wall 208 s (2 lanes + exclusive), teardown ≈2 GiB. Lease katgpt-rs-13@m3 1796387981 closed. Whole-gate quiet-box rebalance rides the next campaign.

## 2026-12-08..11 — plan 015 COMPLETE: the derived lane — the third harness lane class (modelless · encoder · derived)

Per-suite classical scoring recipes as DATA (the pilot trio at `.benchmarks/209_derived_pilot/recipes.json`, `7f42ea0`) over a bounded, auditable interpreter — fit on the cal split only, echo-gated every pass (no drop = ECHO refusal), ONE frozen test read per (suite, split) with the ledger refusing repeats (`--derived-ab`; `--derived-new-holdout` supersedes with disclosure). T0–T6 landed 2026-12-08 (`411d28c` + `fb83e59`); T7 + T8 DONE 2026-12-10 on bmo — bench 209 frozen reads: banking77 PASS +9.00 pp (LB95 +0.0386), sst5 PASS-marginal +4.00 pp (LB95 +0.0006), massive_intent_en typed shape-refusal before the read (UNBURNED); verdict PASS-with-scope, seat PROVISIONAL pending T4b; floor rows quoted beside (bm25 0.808/0.342 CorpusDefect — the derived arm does not beat the corpus floor, disclosed); G4 alloc census (fit 188 / score 19 per call, deterministic + non-accumulating). T4b (the paraphrase echo arm — deterministic same-label token substitution from the cal pool itself, TRAIN-POOL-only per grammar-not-answers) landed `cb03d64` + the evidence cell `28bf131` (bmo job 194e830b, ledger-mutation guard held): **both echo arms retain ≫ the ½ bar on both suites** — banking77 relabel 0.720 vs permuted 0.265 (the bench-209 arms reproduced exactly, same seed) + paraphrase retention 0.969; sst5 paraphrase retention 0.805; `paraphrase_fires: false` ×4, zero skips, NO falsifier fired → **the seat LIFTS to FULL** (the DEV-posture derived arm; never a serve claim — that stays the plan's separate owner-gated act). PLAN COMPLETE, lease folded. Companion skill `derived-suite` (katgpt-rs); governing doctrine `grammar-not-answers`; tuning loop `calibration-gate`. Record: `.benchmarks/209_derived_pilot/RESULTS.md` + `t4b_echo_probe/`. Session: zed-d7d88620@m3, 1796918458.

## 2026-12-17 — Issue 143 closed: the jina security-questions packs as harness suites

T1 fetch lane + T2 8 sq SUITES rows + T3 threshold-floor policy + T6 perm-probe rider landed (zed-99b0b705 / zed-b398cf83, 2026-12-17); T4 deferred-as-shipped (`metrics::score_metrics` already scores the ordinal rows); T5 read-recorded. T7 closed by Bench 214 (katgpt-rs-78@amo): the first scored laya `english` run — all 8 suites deterministic, laya beats the modal floor on 8/8 (injection packs thinnest, +5–7 pp); the G1 paired read vs the T3 floor keeps the always-answer seat (the transplanted thresholds decline 72% of rows on our uncalibrated maxp). The arena A0 pin has no shape for LLM-only suites — routed to riir-instinct issue 035.


## 2026-12-25 — Issue 151 CLOSED + file removed: the normalization arms — stemmed BM25 floor (T1/T2, one verdict flip) + the embed_norm lever (T3/T4 recorded negative)
The Racine-distill lane (source `../riir-infer/.research/069`, arXiv:2612.31336), all four tasks terminal — records `af868cc` (lease folded), `2b0cabd`/`07c2c5f` (the code), benches [217](.benchmarks/217_i151_stemmed_floor_flip_census.md)/[218](.benchmarks/218_i151_embed_norm_lever_negative.md) (the measurements), `c2d1249` (the claim reshape). T1: the stemmed-floor census arm (feature `snowball`, the katgpt-core Issue-1285 hoist consumed — no third copy) — two-run byte-identical; T2's gate FIRED: **semantic_defects `FLOOR-PARITY@102` → `CORPUS-DEFECT`** (stemmed floor 0.5784 → 0.6471; the parity clause's 2.0 pp cap refuses the retirement — the N1 floor WAS load-bearing there; McNemar p = 0.169), the four PASS suites stay PASS, the bench-205 record NOT rewritten (record-preserving law). xnli_en's stemmed floor is WEAKER (−4.3 pp — over-stemming collides the entailment vocabulary; the Racine lift is not monotone). T3/T4: the `embed_norm` lever (lexicon-level stem + stopword-minus-negation at the ONE `lexicon_hash` seam, both projections; opt-in `embed_norm`, feature-off byte-identical) measured **recorded negative** — zero pick movement on every suite (0 discordant rows, the sigmoid-saturation mechanism accounted); lands as the mattr_k_poc posture (kept for replication, never default, never RELEASE_FEATURES). Re-open shape: saturation-boundary postures / a lexicon-reading consumer. Latency never quoted (the 217 runs were load-contaminated; accuracy is deterministic).

## 2026-12-23 — Issue 148 CLOSED: the Cyborg-LM comparison lane — the full cell landed, the fidelity→utility verdict REPLICATES the paper

The lane (Research 021 track A): the published Cyborg-LM replacement checkpoints (Gemma-3-270M blocks 0-3 replaced by prefix-only Python programs; HF `mivanitskiy/clm-data-v1`; Gemma Model Derivatives — MEASUREMENT-ONLY, adoption fail-closed; engine GPL-3.0, external process only at the pinned sha `7228fff`) measured on OUR decision suites. Tasks 1-2 (bring-up + the subprocess lane, `02047a8f`/`29406c2f`, 2026-12-19); task 3 (the full cell) + the clean-Gemma reference arm landed 2026-12-22 (bench 219, `.benchmarks/219_i148_cyborg_full_cell.md`): 6 checkpoints × 9 suites on the bmo M5 Ultra exclusive (2 h 06 m, job `01a29f06`), the reference column riding every batch FREE (the engine runs plain + replaced side by side — the lane emits it as its own `cyborg-plain` LaneResult, `94b9c140`). Task 4's one frozen read: **NO correlation — the paper's Table 12/Fig 39 finding REPLICATES on our suites** (Spearman fidelity-rank vs utility-rank 0.257, n=6; the best-fidelity arm pair-mlp-oracle KL 0.158 is 5th of 6 on utility; the best-utility arm pair-mlp-programs-extras 0.2933 sits at mid fidelity KL 0.219; the program-gain delta re-measures as the largest consistent spread — ag_news +0.14/+0.16, xnli +0.06). The intact reference reads at-or-below chance on 8 of 9 suites; the modelless floor (0.3329) leads every arm — interpretability artifacts, never candidates. Task 5: the site republish LANDED (reflex-site `2cff0de` + `29bcac0` — the cyborg lane class through every surface the lane-surface gate names, edition 2026-12-23 via the ledger flow, 18 acc-only cells under the BMO host tag; the Issue-021 wall held: the cell's own box state judged its latency NOT QUOTABLE and only accuracy published; the CF deploy stays owner-gated). The fix chain (6 failure modes, each named at the source, 8 rig attempts): suite filter `4a1c283` → the 429 wall `f0131e5` (SLEEP=3) → the plain row `76a3047` → the engine import `a3db5c9` → question-indexed answers `682ade1` (the position-packed misalignment: a mixed-kind case read a neighbour's answer at every question after the first non-choice one) → the unconditional build `6ee5678` — **the lesson of record: never gate a rebuild on artifact existence when the checkout moves under a surviving target/ (retries 5-7 ran retry4's stale binary; three "fix didn't work" reads were stale-code reads)**; regression test `typed_decisions_rows_keep_gold_inside_the_option_width` pins the width≥gold invariant on the real dataset pages. Teardown: bmo `/tmp/i148cell` (7.0 GB, job `a1e100c2`) + the m3 `.raw/` clone this commit. Session: zed-cdab554b@m3, 1798045253.

## 2027-01-02 — AGENTS.md compaction

- Drex/mammoth-1 licence saga: the superseded 11-07 UNSETTLED note + the 11-13 UPDATE stack compressed in AGENTS.md to the standing posture (CC BY-NC measurement-only, family deferred per rethink decision-index-beat law 9, licence resolved MIT — rethink Research 019 finding 1, the hosted ESC remote think leg served since 2026-11-07, Benches 087/088/089). The propagation record already lives here (2026-11-13 row).
- Derived lane (plan 015): the bench-209 measured numbers (banking77 PASS +9.00 pp / sst5 PASS-marginal +4.00 pp, T4b echo arms retained ≫ the ½ bar ×4) compressed to the verdict — the DEV-posture derived arm FULL, never a serve claim — plus record pointers (`.benchmarks/209_derived_pilot/RESULTS.md` + `t4b_echo_probe/`). The plan-015 record already lives here (2026-12-08..11 row).
- Pick-latch (Issue 116): the measured detail (banking77 −8.0 pp at the producer defaults; the ln(3) margin exceeds the seat's cosine range) compressed to the verdict (G3 MEASURED NEGATIVE, Bench 176 — the hold costs accuracy, churn is SIGNAL). Record already here (2026-11-10 row).
- Lepski cascade (issue 130): the per-arm fail counts (P-A 8/8, P-B 7/8, σ̂ = 0 on 75–100% of questions, 160/160 in-domain grids inert) compressed to the verdict (bench 203 LANDED NEGATIVE, premise refuted on every suite). Record already here (2026-11-20 row).
- Parallel guard driver: the plan-663 game-client twin measurement (3429 s parallel vs ~3 h serial) compressed to a pointer — the port record already lives here (2026-12-04 Issue 137 row).
- Bodies compressed; full prose in git history (the AGENTS.md diff in this commit).
