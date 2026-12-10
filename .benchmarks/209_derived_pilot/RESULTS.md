# Bench 209 — the derived-lane T7 pilot cells (the frozen reads) + the T8 verdict

**Status:** RECORD — T7 executed + T8 verdict landed 2026-12-10 (zed-d7d88620@m3, expired-lease takeover of plan 015 from zed-housekeeping@amo; holder mailed, lease folded same day).
**Pre-registration:** `recipes.json` (commit `7f42ea0a`, 2026-12-09 — landed BEFORE any frozen read); procedure `katgpt-rs/.agents/skills/derived-suite/SKILL.md`; governing doctrine `grammar-not-answers` (riir-reflex).

## Run provenance

- Box: **bmo** via `agent-mail rig run --shared` (job `01a26084-23e1-7b10-98f7-efbd799b7f0f`; m3 refused its own launch — load 7.39 > MAX_LOAD 6.0, sibling compile on the box; the quiet-box gate routed the cells to bmo per the plan's quiet-box-gated row).
- Launch gate: `scripts/bench_preflight.sh` **PASS** — `PROVENANCE: power=AC Power load=2.51 swap=21539.75M canary=skipped powermode=0(auto) ane=ok`. Swap warn DISCLOSED (21.5 GB used — accuracy cells, not latency-sensitive; the derived arm's timing numbers below are incidental).
- Harness: release profile, `git_sha 3027e9e` (bmo's HEAD at run time; code-identical to the T6 landing `fb83e59` — the interim commits are docs/plan-only).
- Datasets: canonical `.raw/datasets` (banking77 500 test / 200 cal / pool 9793; massive_intent_en 300/200/11314; sst5 600/200/8333) — slice-integrity OK on all three (fnv1a64 digests in the per-suite results).
- One frozen read per (suite, split): the read ledger `.benchmarks/derived_read_ledger.json` (committed beside) carries exactly the stamped entries below; `new_holdout: false`, no supersession.
- Mid-run load watch: window < one 30 s cadence per cell (runs finished in seconds) — no mid-run sample taken; the launch gate certified the box.

## Cells (the smoke-proven trio per the pre-registration: tfidf + rr-fusion k=2 + margin w=0.5, base_lane modelless)

| suite | incumbent (raw modelless) | derived | Δ acc | LB95 (paired) | flips (+/−) | relabel-echo (honest vs permuted, n=200) | fit | verdict |
|---|---|---|---|---|---|---|---|---|
| banking77 | 0.3940 (n=500) | 0.4840 | **+0.0900** | **+0.0386** | 111 (+78/−33) | 0.720 vs 0.265 — SURVIVED | 465 terms / 200 docs / 0 fallbacks | **PASS** |
| massive_intent_en | — | — | — | — | — | — | — | **TYPED REFUSAL before the read** — no burn |
| sst5 | 0.2017 (n=600) | 0.2417 | **+0.0400** | **+0.0006** | 114 (+69/−45) | 0.570 vs 0.290 — SURVIVED | 256 terms / 200 docs / 0 fallbacks | **PASS (marginal)** |

- massive_intent_en refusal (verbatim from the harness): `base score slot count 20 != label count 59 — the slot→label mapping the features need does not exist (noul questions are outside the v1 algebra's choice/score shape)`. The refusal fired BEFORE the test read — **no ledger entry, the read is UNBURNED** for any future v2 recipe. The same shape class is why the suite's bm25 floor is typed n/a (`option space of 20 vs the doc-label universe of 59 — per-question option spaces outside the label-vote contract`).
- Ledger stamps: banking77 `split_digest 2960188761019cad…` recipe `a15feb2df48f1c97…` at 1796915627; sst5 `split_digest b8bc29356eac414f…` recipe `f3bec2cf885ba64a…` at 1796915633.
- Audit (T5's read-time `Recipe::audit`): clean on both executed cells — every constant carries its pre-registered provenance tag, no untagged hits.
- Per-question-type and floor rows: in each suite's `results.json`/`TABLES.md` beside this record (never pooled here).

## Floor rows (context, recorded never folded)

The derived arm composes ON TOP of the raw modelless incumbent (the stack, never the bypass). It does **not** beat the corpus floor on this pool — quoted beside, not averaged away:

- banking77: bm25 floor **0.808** (parity verdict `CorpusDefect`, McNemar p 7.9e-48, Δ −41.4 pp — the known canonical-pool corpus-defect finding, unchanged by this run); modal floor 0.046.
- sst5: bm25 floor **0.342** (`CorpusDefect`, Δ −14.0 pp); modal floor 0.138.

The honest reading: the T7 win is a **composition-over-modelless** finding (the algebra extracts what the tfidf/rank features offer over the raw drafter), exactly the points-scale the derived-suite skill expects — NOT a win over the seated composed incumbents (the t20k serving rows) and NOT a floor beat.

## T7 bar verdict (pre-registered: paired LB95 > 0 AND echo survives both arms AND audit clean)

- **banking77**: all executable bars PASS (LB95 +0.0386, relabel-echo survives, audit clean).
- **sst5**: all executable bars PASS (LB95 +0.0006 — clears zero by a hair; the margin is quoted, never rounded into a headline).
- **massive_intent_en**: shape-excluded by a typed refusal before any read — a v1-algebra scope boundary, not a recipe failure. A v2 format row for per-question option spaces is the named future extension (one deliberate PR per the extension law, echo + audit gates on the operator before it lands).
- **The paraphrase-echo bar is NOT executable yet** — T4b (the paraphrase echo arm) is the plan's recorded open item (its generator is a design task of its own, TRAIN-POOL text only). Every echo number above is the RELABEL arm (T4a) only.

## T8 GOAT-gate verdict

| gate | verdict | evidence |
|---|---|---|
| G1 correctness | **PASS (executable bars)** | relabel-echo survives on both cells (0.72 vs 0.265 / 0.57 vs 0.29), audit clean, slice-integrity OK, provenance tags verified at read time |
| G2 harness runtime (not serve latency) | **PASS** | 1.7–2.1 s per suite wall (comparison lane; incidental — p50 0.282/0.074 ms) |
| G3 incumbent never demoted | **PASS** | nothing demoted — the derived arm is a comparison arm beside the modelless lane; the incumbent is quoted in every row above |
| G4 alloc census on the interpreter | **PASS** | `tests/derived_g4_alloc_census.rs` (landed with this record): fit = **188 allocs**, score = **19 allocs/call** at the fixture scale (6 cal docs, 2 labels, tfidf+rrf); the census is DETERMINISTIC (two identical fits allocate identically) and NON-ACCUMULATING (10 repeated scores allocate exactly 10× one call) — the falsifiers (nondeterministic or superlinear counts) did not fire. Zero-alloc was never the bar: the interpreter allocates by design (report-side comparison lane, std+serde only, no foreign dep) |

**Verdict: PASS with scope — the bench-209 recipes seat as the DEV-POSTURE derived arm. PROVISIONAL pending T4b LIFTED 2026-12-10 (T4b evidence cell r5, job `194e830b`): both echo arms retain on both suites — banking77 relabel 0.720 vs permuted 0.265 (the bench-209 arms reproduced exactly, same seed) + paraphrase retention 0.969; sst5 paraphrase retention 0.805 — both ≫ the ½ bar, `paraphrase_fires: false` ×4, zero skips, the frozen-read ledger untouched (md5-guarded). The seat is FULL for the dev posture: the recipes are NOT benchmark-conditioned on exact surface strings. Never a serve claim — any serve promotion stays the plan's separate owner-gated act. The T4b record: `t4b_echo_probe/{derived_echo_probe.json,DERIVED_ECHO_PROBE.md}` beside this file; the full record lives in plan 015.

## Records

- Plan: `riir-reflex/.plans/015_derived_lane.md` (T7 + T8 ticked; T4b remains open; lease folded).
- Queue snapshot: the procedure-axis row's completion note in `riir-refine/.distill/001_mining_queue_snapshot.md`.
- Cousin-skill redirects: `grammar-not-answers` (riir-reflex) + `calibration-gate` (katgpt-rs) precedent rows.
- Teardown: the /tmp fetch staging on m3 (`/tmp/i015_t7_fetch`, `/tmp/i015_t7`) + bmo's runner script `/Users/katopz/i015_t7_pilot.sh` removed at record time; bmo's working-tree outputs are the copies committed here (the ledger + per-suite dirs).

Session: zed-d7d88620@m3, 1796915431
