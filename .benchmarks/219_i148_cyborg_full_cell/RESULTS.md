# Issue 148 — the full cell: cyborg acc / clean-Gemma reference (cyborg-plain)

Every checkpoint batch carries the intact model's own picks (the engine
runs plain + replaced side by side); the reference column is checkpoint-
independent — one value per suite, shown under every checkpoint.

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

(refusals scored wrong — the replaced column's parse refusals are the v1-rendering
 artifact, disclosed in the issue; the spend ceiling cut every suite to 50 questions;
 the determinism rerun doubled every batch, det ✓ throughout; latency columns
 characterization-only on a shared box. MEASUREMENT-ONLY: engine GPL-3.0 external
 process, checkpoints = Gemma Model Derivatives — adoption fail-closed.)
