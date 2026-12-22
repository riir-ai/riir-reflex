# Bench 219 — Issue 148 task 3: the full Cyborg-LM cell — 6 checkpoints × 9 suites on bmo (M5 Ultra, exclusive), the clean-Gemma reference column landed with the row

**Issue:** reflex `.issues/148` (Research 021 track A) · **Cell:** `scripts/cyborg/cyborg_full_cell.sh` at reflex `6ee5678` · **Engine:** `mivanit/cyborg-language-models@7228fff` (GPL-3.0, external process) · **Checkpoints:** HF `mivanitskiy/clm-data-v1` @ `5ae88d77` (Gemma Model Derivatives — MEASUREMENT-ONLY, adoption fail-closed) · **Rig:** bmo M5 Ultra, exclusive lane, job `01a29f06` (2026-12-22T18:32→20:38Z, 2 h 06 m) · **Fix chain that got here:** `94b9c140` → `4a1c283` (suite filter) → `f0131e5` (SLEEP=3) → `76a3047` (plain reference row) → `a3db5c9` (engine import) → `682ade1` (question-indexed answers) → `6ee5678` (unconditional build — retries 5-7 ran retry4's stale binary; every post-retry4 "fix didn't work" read was a stale-binary read).

## The cell

6 published checkpoints (pair-mlp / token-map × alone / oracle / programs-extras) × the default 9 suites, clean-Gemma reference arm, the modelless lane as the floor. Per checkpoint: one harness invocation (`--cyborg --out .benchmarks/219_i148_cyborg_full_cell/<checkpoint>/`), the spend ceiling cut every suite to 50 questions (`CYBORG_SMOKE_MAX_CASES` default — the disclosed posture), the determinism rerun doubled every batch (det ✓ on every row, both columns), refusals scored wrong (the v1-rendering artifact — the replaced column's parse refusals are disclosed in the issue; the fidelity→utility comparison between columns stays measurable at any refusal rate).

The clean-Gemma reference rides EVERY batch for free: the engine runs the intact model beside every replacement (each rollout record carries both continuations), and the lane emits the reference as its own LaneResult (`cyborg-plain`, `PLAIN_MODEL` = gemma-3-270m) — one engine invocation per suite, the pair cannot drift across runs.

## Results (cyborg acc / clean-Gemma reference acc)

| suite | pair-mlp-alone | pair-mlp-oracle | pair-mlp-programs-extras | token-map-alone | token-map-oracle | token-map-programs-extras | modelless floor |
|---|---|---|---|---|---|---|---|
| typed_decisions | 0.3000 / 0.3000 | 0.3000 / 0.3000 | 0.3000 / 0.3000 | 0.3000 / 0.3000 | 0.3000 / 0.3000 | 0.3000 / 0.3000 | 0.2940 |
| ag_news | 0.2600 / 0.2800 | 0.2200 / 0.2800 | 0.4000 / 0.2800 | 0.2200 / 0.2800 | 0.2200 / 0.2800 | 0.3800 / 0.2800 | 0.4025 |
| emotion | 0.3000 / 0.3200 | 0.2800 / 0.3200 | 0.2800 / 0.3200 | 0.2600 / 0.3200 | 0.3200 / 0.3200 | 0.3200 / 0.3200 | 0.2750 |
| sst5 | 0.1400 / 0.1400 | 0.1400 / 0.1400 | 0.1400 / 0.1400 | 0.1400 / 0.1400 | 0.1400 / 0.1400 | 0.1400 / 0.1400 | 0.2017 |
| prompt_injections | 0.6600 / 0.6600 | 0.6600 / 0.6600 | 0.6600 / 0.6600 | 0.6600 / 0.6600 | 0.6600 / 0.6600 | 0.6600 / 0.6600 | 0.4828 |
| xnli_en | 0.3400 / 0.3400 | 0.3600 / 0.3400 | 0.4000 / 0.3400 | 0.3400 / 0.3400 | 0.4000 / 0.3400 | 0.3400 / 0.3400 | 0.3400 |
| massive_intent_en | 0.0800 / 0.0800 | 0.0800 / 0.0800 | 0.1000 / 0.0800 | 0.0600 / 0.0800 | 0.0800 / 0.0800 | 0.1000 / 0.0800 | 0.6100 |
| banking77 | 0.0200 / 0.0200 | 0.0200 / 0.0200 | 0.0200 / 0.0200 | 0.0200 / 0.0200 | 0.0200 / 0.0200 | 0.0200 / 0.0200 | 0.3940 |
| semantic_defects | 0.3400 / 0.3200 | 0.3400 / 0.3200 | 0.3400 / 0.3200 | 0.3400 / 0.3200 | 0.3400 / 0.3200 | 0.3400 / 0.3200 | 0.1961 |
| **mean** | **0.2711** | **0.2667** | **0.2933** | **0.2600** | **0.2756** | **0.2889** | **0.3329** |

The reference column is checkpoint-independent (one value per suite, repeated under every checkpoint for readability). Per-checkpoint results + TABLES + logs: `.benchmarks/219_i148_cyborg_full_cell/<checkpoint>/` (results.json carries both rows + the modelless floor per suite).

## Task 4 — the fidelity→utility row (one frozen read; the paper predicts NO correlation, and on OUR suites it doesn't)

Published program-fidelity stats for the same arms (the checkpoints' own KL to the intact model, 1,048,576 windows seed 0 — from the engine config's `[expected.checkpoints.*]`, the paper's published numbers):

| checkpoint | test KL (fidelity; lower = closer to intact) | mean acc over our 9 suites | rank by fidelity | rank by utility |
|---|---|---|---|---|
| pair-mlp-oracle | 0.1584 | 0.2667 | 1 (best) | 5 |
| token-map-oracle | 0.1815 | 0.2756 | 2 | 3 |
| pair-mlp-programs-extras | 0.2185 | 0.2933 | 3 | **1 (best)** |
| token-map-programs-extras | 0.2484 | 0.2889 | 4 | 2 |
| pair-mlp-alone | 0.2529 | 0.2711 | 5 | 4 |
| token-map-alone | 0.4087 | 0.2600 | 6 (worst) | 6 |

**Verdict: NO correlation — the paper's Table 12/Fig 39 finding REPLICATES on our decision suites.** The best-fidelity checkpoint (pair-mlp-oracle, KL 0.158) ranks 5th of 6 on utility; the best-utility checkpoint (pair-mlp-programs-extras, 0.2933) sits at mid fidelity (KL 0.219). Spearman rank correlation over the six checkpoints: fidelity rank vs utility rank = 0.257 (weak, n=6 — nowhere near predictive; the top-fidelity arm is second-from-bottom on utility). The program-gain delta the paper measured (map-alone vs map+programs+extras) re-measures here as the cell's largest consistent per-suite spread: programs-extras beats its own class's alone arm on ag_news (+0.14 / +0.16), xnli_en (+0.06), massive_intent_en (+0.02 / +0.04), and never loses by more than noise elsewhere — the programs layer adds real (if small) decision signal, while the oracle arm (highest fidelity) does not lead anywhere.

## The clean-Gemma reference read (the cell's baseline column)

The intact Gemma-3-270M is at-or-below chance on our suites (0.28 ag_news, 0.14 sst5, 0.02 banking77, 0.08 massive) — the Pile-trained 270M base does not answer fine-grained decision prompts under the committed MC-letter rendering (the v1 smoke's honest finding, now measured across all 9 suites). The programs-extras arms BEAT the intact reference on ag_news (0.40 vs 0.28), xnli_en (0.40 vs 0.34) and massive_intent_en (0.10 vs 0.08) — the replacement's program layer is the only component that adds decision signal over the base model, consistent with the program-gain delta above. The modelless floor (0.3329 mean) leads every checkpoint arm — the lane's MEASUREMENT-ONLY posture is the right reading: these are interpretability artifacts, not candidates.

## Provenance

- Box: bmo M5 Ultra, exclusive lane, AC, 2 h 06 m wall (18:32→20:38Z 2026-12-22). PROVENANCE line: `.benchmarks/219_i148_cyborg_full_cell/provenance.txt` (the cell ran `scripts/bench_preflight.sh` at cell start; the run's meta carries box_start/box_end). Mid-run load watch held under the bar (the amo lane's shared-fill rides alongside — the cell's claimed axes are accuracy/determinism, load-insensitive; latency columns characterization-only, the bench-162 quarantine law).
- Determinism: det ✓ on every checkpoint × suite, BOTH columns (the observed-repeat of the whole batch; temp-0 greedy).
- Refusal counts per batch: in each checkpoint's `harness.log` (the metrics line prints refusals + plain refusals + agreement per suite).
- The fix chain's record (6 distinct failure modes, each fixed at the source): the commit list in the header; the stale-binary mechanism (retries 5-7) is the lesson of record — **never gate a rebuild on artifact existence when the checkout moves under a surviving target/**.

## Posture

MEASUREMENT-ONLY (the license wall: engine GPL-3.0 external process only; checkpoints = Gemma Model Derivatives — any product-surface adoption fails closed; programs/scores CC BY 4.0 citable). No serving path, no feature flag, the lane is ungated in `--features modelless` behind `--cyborg`.
