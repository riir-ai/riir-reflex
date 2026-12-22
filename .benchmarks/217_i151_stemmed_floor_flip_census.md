# Bench 217 — issue 151 T1/T2: the stemmed BM25-floor flip census (one real A2 verdict flips)

**Status:** RECORD — T1 executed + T2's gate FIRED (one flip: semantic_defects `FLOOR-PARITY@102` → `CORPUS-DEFECT`). Claimed + executed by `zed-b79829b7@amo` (claim `c2d1249`, epoch 1797968564).
**Lane:** the standing sweep lane (Bench 205 addendum's exact shape: `--skip-laya --bm25-floor --nb-select --ridge-select`, 7 suites) + the new census flag `--bm25-floor-stemmed` (feature `snowball`) — the SAME floor lane under the Porter2 word rule beside the plain row; the flip census reads the two A2 verdict labels against each other.
**Implementation:** landed in this bench's tree — `src/bm25_floor.rs` (`WordRule` { Plain, Stemmed }, the rule rides the index), `src/harness/runner/bm25_lane.rs` (the census arm: its own index, its own rows, its own parity join), the `snowball = ["katgpt-core/snowball"]` feature forward (the shared Issue-1285 hoist consumed, never forked — the ndb-656 BM25 lane and the riir-infer-1360 N3 rung consume the same module), the `--bm25-floor-stemmed` CLI flag (feature-off refuses loud), the renderer's stemmed row + flip line.
**Falsifier (the T1 premise, from the issue):** the Racine paper (arXiv:2612.31336) says stemming lifts lexical term-variant recall to 0.98 — if the N1-class floor is the literature's BM25 floor, existing verdicts may be measured against a handicapped baseline. The census decides: does a stronger floor change any recorded verdict class?

## Run (two independent runs, byte-identical floor blocks)

```
cargo build --release --features snowball --bin harness      # isolated CARGO_TARGET_DIR
harness --skip-laya --suites ag_news,emotion,xnli_en,massive_intent_en,banking77,semantic_defects,typed_decisions \
  --bm25-floor --bm25-floor-stemmed --nb-select --ridge-select --out <dir>   # ×2
```

- Binary: git sha `c2d1249` (the tree this bench lands with; the runs' `results.json` carry the same sha), release profile, isolated target dir, host **amo**, run1 2026-12-22T20:03Z / run2 minutes after, both EXIT 0, 7 suites, no absences.
- **Two-run identity: byte-identical** — the full serialized `bm25_floor` row of every suite (plain + stemmed arm, parity included) digests equal across the runs (`de90ea73c2f35c9e` over the canonical rows).
- **⛔ Latency NOT QUOTABLE — accuracy is deterministic and no latency number is cited.** The box was loaded by sibling sessions: preflight refused at load 6.06 > 6 (run1 launch), box-state start load 10.55 → end 8.83, the harness's own load watch disclosed `load_mid_run_max=10.23` (run1) / `13.14` (run2) — the sprint!136 out-of-spec line rides both logs. Deterministic counts are load-invariant (the Bench-200/205 posture: the record's numbers are accuracy/counts, not wall-clock).
- The datasets seat is the standing `.raw/datasets` (the meta's `datasets_dir` row carries the absolute path).

## The census table (the standing five real floor rows; typed_decisions + massive_intent_en stay typed n/a under BOTH rules)

| suite | plain floor | plain A2 verdict | stemmed floor | stemmed A2 verdict | floor delta | **flip** |
|---|---|---|---|---|---|---|
| ag_news | 0.9050 | **PASS** | 0.9100 | **PASS** | +0.0050 | none |
| emotion | 0.6000 | **PASS** | 0.6000 | **PASS** | +0.0000 | none |
| xnli_en | 0.3867 | **PASS** | 0.3433 | **PASS** | **−0.0433** | none |
| banking77 | 0.8080 | **PASS** | 0.8200 | **PASS** | +0.0120 | none |
| semantic_defects | 0.5784 | **FLOOR-PARITY@102** | **0.6471** | **CORPUS-DEFECT** | **+0.0686** | **FLIP** |

Paired reads (engine = the standing sweep posture, identical for both arms):

| suite | arm | b (bm25-right/engine-wrong) | c (engine-right/bm25-wrong) | McNemar p | Δ(engine−bm25) | verdict driver |
|---|---|---|---|---|---|---|
| semantic_defects | plain | 11 | 10 | 1.000 | −0.98 pp | the clause holds (n=102 < 400 · p=1.0 ≥ 0.05 · deficit 0.98 ≤ 2.0) |
| semantic_defects | stemmed | **17** | 9 | 0.169 | **−7.84 pp** | **the deficit cap fires on its own** (7.84 > 2.0 pp) |

- ag_news: the stemmed floor narrows the engine's margin (+1.50 → +1.00 pp, p 0.377 → 0.618) — PASS holds on both arms, but the margin thinned.
- banking77: the same direction (+3.40 → +2.20 pp, p 0.046 → 0.222) — the strict PASS actually **widens** its statistical footing (the engine's side p moved AWAY from significance, i.e. the "closest strict PASS" is closer to parity under the stemmed floor).
- xnli_en: the stemmed floor is WEAKER (−4.3 pp) — over-stemming collides the entailment vocabulary; the Racine "stemming lifts recall" claim is NOT monotone across suites (the paper's recall gain was on term-variant matching, not end-task accuracy).
- emotion: byte-identical floors (0.6000 both arms) — the two rules' term spaces score the same on this suite.
- Empty votes: 0 on every suite, both arms — the stemmed vocabulary did not orphan any query.

## T2 adjudication — the gate FIRED: one recorded verdict class flips

The pre-registered gate (issue 151 T2): "if the stemmed floor changes any recorded verdict class (PASS↔FLOOR-PARITY@n↔CORPUS-DEFECT), file the re-baseline note naming the flips; the next harness re-run adopts the stronger floor with disclosure. If nothing flips, record that the N1 floor was never load-bearing and stop."

**One flip, named: `semantic_defects: FLOOR-PARITY@102 → CORPUS-DEFECT` (bench 205 addendum's recorded verdict).**

- The mechanism is exactly the Racine hazard the issue names: the plain N1-class floor UNDERSTATED the floor on this suite by 6.9 pp — the 72-doc corpus is 3-gram-fresh authored text (bench 205's own finding), and stemming unifies the morphological variants the engine's hashed lexicon sees. With the honest floor, the engine sits **7.84 pp BELOW the floor** (b=17 vs c=9) — the parity clause's own deficit cap (≤ 2.0 pp) refuses the retirement.
- Honest caveats on the flip: (a) McNemar p = 0.169 (not significant by itself) — the CORPUS-DEFECT verdict rests on the deficit CAP, which the delegated-owner verdict (bench 205, session `060599b8`) added precisely because "p ≥ 0.05 alone is absence of evidence"; the cap is the load-bearing arm here, not the tail. (b) The clause's own expiry law ("re-adjudicates on any fixture, corpus or engine-scoring change") — the stemmed floor is a floor-side change, the exact class the re-adjudication law exists for. (c) The standing record is NOT rewritten by this bench (the record-preserving law): the bench-205 addendum's table stays as recorded; this bench carries the census and the flip.
- The four PASS suites stay PASS under the stemmed floor — the floor re-baseline would NOT touch them (ag_news's margin thins from +1.50 to +1.00 pp but holds; banking77's strict PASS holds with p moving to 0.222).

**Verdict recorded: the N1 floor WAS load-bearing on exactly one suite (semantic_defects), and the honest (stemmed) floor re-opens its corpus-defect finding.** Per T2's gate the next harness re-run adopts the stronger floor with disclosure — that adoption is the T3/T4 lane's rider, NOT this bench's act (T3's embedder lever + the re-baseline note are the next deliverables in issue 151's order; the adoption must not silently rewrite the recorded verdict — the disclosure line rides the harness when the stemmed rule becomes the floor's standing rule, if that promotion ever happens).

## What this bench is NOT

- No serving-posture change: the embedder (`src/embed.rs`) is untouched (T3's lever is feature-gated future work); the laya/ENC lanes untouched (the checkpoint tokenizers are frozen by parity law — the issue's caveat holds).
- The stemmed floor is NOT promoted to the standing floor by this bench: the census is report-only; the promotion decision rides T2's gate + the delegated-verdict lane (the flip is FILED here, adopted by a later lane with disclosure).
- No published table row changes (`data/bench.json` untouched — this is a harness-instrument census).
- Reflex stays public and this record describes measurement methodology only (the issue's disclosure law).

## The stemmer posture (consumed, never forked)

`katgpt_core::snowball_english::stem` behind reflex's opt-in `snowball` feature — the shared hoist of the two leaf ports (katgpt-rs Issue 1285; ndb Issue 656's BM25 lane + riir-infer Issue 1360's N3 rung are the named consumers). Reflex adds NO copy: the feature row forwards `katgpt-core/snowball`; feature-off, `--bm25-floor-stemmed` refuses at the CLI (the route-census pattern) and the lib pass refuses loud (the safety net), while the standing floor's word rule is byte-identical. Consumer guarantee honored per-token: a token with any non-ASCII byte passes through under the plain hash (the port's contract is lowercase ASCII), so the two rules' term spaces stay comparable on everything the stemmer never touches. Zero new dependencies (the "mirror the ndb implementation; no new deps" line in the issue is satisfied BETTER — a consume instead of a third copy; the issue's text was written before the Issue-1285 hoist landed).

## Provenance

- Claim: `c2d1249` (epoch 1797968564, expires 2026-12-24T19:42Z); implementation + this record land in the same family.
- Gates at the landing: `cargo test --lib` 851/0 (default) · 856/0 (snowball; the 5 new bm25_floor stemmed-rule tests + the 3 census pins inside) · `cargo clippy --all-targets -D warnings` clean at default AND snowball postures · wasm32 `--no-default-features` lib clippy clean · fmt gate PASS (161 files, drain list empty).
- Runs: `/tmp/i151/run{1,2}` (results.json + TABLES.md + logs; byte-identical floor blocks, digest `de90ea73c2f35c9e`).
- Related: Bench 200 (the standing sweep, pre-contract-gate) · Bench 205 addendum (the recorded standing verdicts this census compares against) · issue 126 + Bench 204 (the ag_news overlay + the parity clause's birth) · issue 121 (the floor lane's birth) · the Racine distill (riir-infer `.research/069`, arXiv:2612.31336) · katgpt-rs Issue 1285 (the shared stemmer hoist).
