# derived echo probe (plan 015 T4b — cal-side, report-only)

- date: 2026-12-10T17:59:03Z · git: 2980127 · host: bmo
- datasets: `/Users/katopz/git/riir-reflex/.raw/datasets` · recipes: `.benchmarks/209_derived_pilot/recipes.json`
- posture: cal-side echo probe (no test read, no ledger)
- box: {"power":"AC Power","power_mode":null,"load_1m":5.77,"swap_used_mb":21483.69,"load_source":"loadavg1m","gpu_util_pct":null,"gpu_mem_mib":null,"latency_quotable":true,"refusals":[],"ane_state":"ok"}

## sst5 — 3 ops, 200 cal questions, digest `f3bec2cf885b`

- relabel (T4a): honest 0.6100 → permuted 0.2750 (seed 2578926521551833805) — survives
- paraphrase (T4b): honest 0.6100 → paraphrased 0.5300, base-only 0.2000 (margin 0.4100, retention **0.805** vs the 0.5 bar; 186 docs / 722 of 722 drawn tokens substituted, seed 9469888389364766831) — retains (the fit reads same-label structure)

## banking77 — 3 ops, 200 cal questions, digest `a15feb2df48f`

- relabel (T4a): honest 0.7200 → permuted 0.2650 (seed 1807381746574299962) — survives
- paraphrase (T4b): honest 0.7200 → paraphrased 0.7100, base-only 0.3950 (margin 0.3250, retention **0.969** vs the 0.5 bar; 137 docs / 333 of 333 drawn tokens substituted, seed 6391505285567050866) — retains (the fit reads same-label structure)

