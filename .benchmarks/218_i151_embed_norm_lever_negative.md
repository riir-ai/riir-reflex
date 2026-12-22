# Bench 218 — issue 151 T3/T4: the normalized-embedder lever — engaged, zero pick movement, RECORDED NEGATIVE

**Status:** RECORD — T3 executed to the pre-registered protocol; T4's verdict: the lever wins NO suite (every suite ties at 0 discordant rows) → the mattr_k_poc posture (kept behind `embed_norm`, never default, never RELEASE_FEATURES). Same session/claim as Bench 217 (`zed-b79829b7@amo`).
**Pre-registration:** written into `.issues/151` BEFORE any lever code or run (bars, support floor, expectations, determinism gate — the issue carries it verbatim).

## Implementation (feature `embed_norm`, implies `snowball`)

- `src/embed.rs`: the ONE lexicon seam (`lexicon_hash`) — both `embed_into` and `hashed_tokens_into` (the documented one-lexicon-two-projections law) normalize: ASCII tokens Porter2-stem (the shared katgpt-core hoist; non-ASCII passthrough per the floor's consumer guarantee), English function-word stopwords REMOVED from the stream (unigrams drop, bigrams span the gap), `no`/`not`/`nor`/`never`/`none` STAY (the Racine carve). Feature-off compiles the lane to nothing — the embed path is byte-identical by construction (G3 structural, the "lane compiled to nothing" posture).
- Known cost, disclosed pre-run: the feature posture allocates (scratch + stem returns); the G4 alloc-free law binds the DEFAULT posture only — measurement-only, never ships.
- Tests: 4 feature-posture battery tests (drop-equality proves the stopword removal, negation kept, stem collapse, bigram span, count-table lexicon parity) + the full default-posture suite green (851) + `embed_norm` posture green (859; the density-gate fixture's p90 band is cfg-scoped to the default posture — its band was measured under the birth lexicon and expires under a lexicon change by its own law).

## The A/B (the frozen read)

```
cargo build --release [--features embed_norm] --bin harness   # two binaries, isolated target dir
harness --skip-laya --suites ag_news,emotion,xnli_en,massive_intent_en,banking77,semantic_defects,typed_decisions,sst5 \
  --nb-select --ridge-select --dump-items --out <dir>          # ×2 per posture
```

- amo, release, sha = the landing tree of this record; run pairs byte-identical within each posture (per-suite item dumps digest-equal: the postures' own determinism gate PASSED first).
- **The paired join (one frozen read, on run1 of each posture): ZERO discordant rows on every suite.** Every pick identical; every `conf` and `conf_cal` bit-identical (full-row digests equal cross-posture). b = c = 0 everywhere → LB95 = 0 → no WIN, no LOSE → every suite ties.

| suite | base acc | lever acc | Δ | b (lever>base) | c (base>lever) | verdict |
|---|---|---|---|---|---|---|
| ag_news | 0.9200 | 0.9200 | 0 | 0 | 0 | tie |
| emotion | 0.8850 | 0.8850 | 0 | 0 | 0 | tie |
| xnli_en | 0.5233 | 0.5233 | 0 | 0 | 0 | tie |
| massive_intent_en | 0.7800 | 0.7800 | 0 | 0 | 0 | tie |
| banking77 | 0.8420 | 0.8420 | 0 | 0 | 0 | tie |
| semantic_defects | 0.5686 | 0.5686 | 0 | 0 | 0 | tie |
| typed_decisions | 0.2940 | 0.2940 | 0 | 0 | 0 | tie |
| sst5 | 0.3967 | 0.3967 | 0 | 0 | 0 | tie |

## Engagement proof (the Issue-1124 law — never a green zero by disengagement)

Throwaway probe examples (deleted at teardown, reproducible from these lines):

- `embed("the server is down")` ≡ `embed("server down")` bit-identical at the feature posture, ≠ at default — the embedder provably normalizes.
- A fitted `NbScope::in_scores` on the stopword-laden probe: 14.444 nats (default) → 27.186 (feature) — the count tables provably re-tokenize.

## Why zero flips is the TRUE answer (the mechanism, fully accounted)

1. **The NB blend term saturates:** `blend_term = scale · sigmoid(margin/n_tok)`. On corpus-scale suites the winning domain's margin/n_tok is large under BOTH lexicons → sigmoid ≈ 1 both ways → the term is piecewise-constant. Only boundary cases (margin ≈ 0) can flip, and the standing suites carry none.
2. **The route term moves but never crosses:** the stopword-laden state's cosine to its content-matched centroid rises (both sides normalize consistently), but no fused argmax crosses a boundary on any standing row.
3. **sst5 — the issue's named negation arm — never arms the NB/route path at eval:** Score-kind questions over named level domains have `route_active = false` (the index-anchored arm needs index-named experts; by-name needs option keys == domain names), so the engine decides drafter+distance only — the lexicon is never read on that path. The stopword hazard is real for the FLOOR (Bench 217's floor lane) and the selection lanes, not the main engine's pick path at these postures.

## Verdict (T4) + re-open shape

**RECORDED NEGATIVE.** The lever does not move any standing-harness pick at the standing postures; it is kept for replication behind `embed_norm` and never promoted. Re-open = a posture where the lexicon reaches a boundary case: tiny corpora / low scales (unsaturated blend margins), or a serving consumer whose pick path reads the lexicon directly (the floor lane already does — Bench 217 is that consumer's flip). A new pre-registration would be required; never a retune of the stoplist (the list is closed by the pre-registration's own rule).

## Provenance

- Same claim/session as Bench 217 (`c2d1249` lineage; the landing tree of this record). amo, release, AC; deterministic accuracy/counts — **no latency number is cited** (the box carried sibling load; the runs' meta carries box_state with `latency_quotable: false`).
- Runs: `/tmp/i151/ab/{base1,base2,lever1,lever2}` (items/ + results.json + TABLES.md); the join was a throwaway offline script (reproducible from the record's description; the 202 precedent — not committed).
- Gates at the landing: `cargo test --lib` 851/0 default · 859/0 `embed_norm` · clippy `-D` clean at default/embed_norm/snowball/embed_norm+snowball · wasm32 no-default lib clippy clean · fmt gate PASS.
- Related: Bench 217 (the floor-side census — the SAME lexicon question, where the instrument DOES move) · issue 151 (the pre-registration) · riir-infer `.research/069` (the Racine distill) · katgpt-rs Issue 1285 (the shared stemmer hoist).
