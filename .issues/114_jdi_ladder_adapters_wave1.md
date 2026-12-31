# Issue 114 — JDI ladder adapters, wave 1: the decision-shaped tools three (BFCL / When2Call / API-Bank) + CLINC150 (retrieval)

**Status:** OPEN — STANDING/TRIGGER-GATED (refreshed 2026-11-17, amo idle lane zed-626b2738; the R4a adapter queue is EMPTY — every scoreable-uncontingent adapter LANDED 2026-11-13, Benches 188–194): nothing is owed until a trigger fires. The four parked rows, each with its named unblock: **MuSR** — truncation-as-shaped (the Bench-186 BRIGHT class); fires on a long-context encoder posture (rethink Research 014's rerank-tier vehicle, owner-gated booking) or an owner wire re-scope. **HLE — OWNER-GATED, CORRECTED 2026-11-24 (zed-ecf1cf81@m3): the first probe read was WRONG — a 200 on the card `README.md` was taken as access, but the README is HF's PUBLIC card artifact (identical unauthenticated — gated repos serve card metadata publicly); every gated-file lane (resolve + raw on `data/test-…parquet`/`hle_v1.json`/`eval.yaml`, `hf_hub_download`, `/auth-check`) returns 403 "Access to dataset cais/hle is restricted and you are not in the authorized list". `gated: auto` @ sha `5a81a4c7271a` — the acceptance click is still an account act on the owner's HF identity (an agent never does it, delegated verdict `2541f68d`), so the item stays parked. THE STANDING PROBE IS CORRECTED to the purpose-built endpoint: `GET https://huggingface.co/api/datasets/cais/hle/auth-check` with the bearer — 200 = the terms are accepted on the account (HLE becomes the queue head, no message needed), 403 = parked; the README probe is RETIRED (it reads green on every gated repo — a false-trigger instrument). Owner ask (one actionable line): accept terms at https://huggingface.co/datasets/cais/hle with the HF account behind riir-train's `HF_TOKEN` (`katopz`).** **R4b capture** — the teacher capture + ESC fit + arming wave = the owner-gated amo booking (rethink 060). **WinoGrande + MMLU-Pro** — ride 059's arming (rethink-side), never triaged here. plan-half of rethink Issue 060's R1a/R2a/R3a. (Closed leases for the iSarcasmEval adapter lane and the wave-2 iSarcasm track-B lane live in their `**Lease closed:**` rows below; the embedded fragments were removed 2026-11-13 — they were malformed mid-line claim shapes that blinded `claim_lease_check` for every lane.)
**Trigger check 2026-12-31:** two parked rows name closed lanes. R4b: rethink 060 closed 2026-11-13, no lane owns it. WinoGrande and MMLU-Pro: rethink captured both (0.9605, 0.7720), row done. MuSR now waits for an encoder posture above 512 tokens. HLE waits on the licence click.
**HLE probe re-run 2026-12-13 (katgpt-rs-1a@amo idle lane, after its disk-clean pass #3 + queue sweep):** the corrected standing probe live-verified — `GET /api/datasets/cais/hle/auth-check` with the riir-train bearer → **403**; terms still not accepted on `katopz`, the owner ask stands (one click at https://huggingface.co/datasets/cais/hle), parked stands.
**Standing-row re-verify 2026-12-17T03:4xZ (zed-c1307974@m3, the post-Batch-547 housekeeping lane — the prescribed probes, read-only): (1) **HLE: the purpose-built `GET /api/datasets/cais/hle/auth-check` probe with the riir-train `HF_TOKEN` bearer returned 403 — terms still NOT accepted on the account; stays parked; the owner ask line above stands** (accept at https://huggingface.co/datasets/cais/hle with the account behind riir-train's HF_TOKEN, `katopz`). (2) MuSR — no trigger fired: no long-context encoder posture / owner wire re-scope observed (rethink HEAD `7206c85` 12-16 carries only the 072 custody chain, no rerank-tier booking). (3) R4b capture — rethink 060's owner-gated amo booking still absent. (4) WinoGrande + MMLU-Pro — ride 059's arming, still un-armed. Nothing owed; next read on trigger or a future housekeeping pass.

**Lease closed:** zed-ecf1cf81@m3, 1795463231, was expires 2026-11-25T19:43:44+00:00 — claimed at the mis-probe (README 200 read as access), the corrected probe 403s on every gated-file lane within the hour, ZERO adapter work done; DEFER stands, the probe mechanism corrected in the Status row above
**HLE probe re-run 2026-11-26 (zed-9e2d2a6f@amo, idle-lane pass):** the corrected standing probe live-verified — `GET /api/datasets/cais/hle/auth-check` with the riir-train bearer → **403**; terms still not accepted on `katopz`, the owner ask stands (one click at https://huggingface.co/datasets/cais/hle), parked stands.
**HLE probe re-run 2026-11-28 (zed-3c261a6d@4090, idle-lane pass):** the corrected standing probe live-verified — `GET /api/datasets/cais/hle/auth-check` with the riir-train bearer → **403**; terms still not accepted on `katopz`, the owner ask stands (one click at https://huggingface.co/datasets/cais/hle), parked stands.
**HLE probe re-run 2026-12-08 (zed idle-lane pass @amo):** the corrected standing probe live-verified — `GET /api/datasets/cais/hle/auth-check` with the riir-train bearer → **403**; terms still not accepted on `katopz`, the owner ask stands (one click at https://huggingface.co/datasets/cais/hle), parked stands.
**HLE probe re-run 2026-12-10 (zed idle-lane pass @4090, during the box's disk-clean pass):** the corrected standing probe live-verified — `GET /api/datasets/cais/hle/auth-check` with the riir-train bearer → **403**; terms still not accepted on `katopz`, the owner ask stands (one click at https://huggingface.co/datasets/cais/hle), parked stands.
**Lease closed:** ChessBench — zed-9c41e2d7@amo (amo), 1794585500, was expires 2026-11-15T16:05:00+00:00 — the ChessBench adapter LANDED under it (2026-11-13; [Bench 194](../.benchmarks/194_chessbench_suite_birth.md); suite §34): the fetch lane (`fetch_chessbench` + `_chessbench_rows`, stanza #32 — the action-value TEST bag via the GCS direct lane, the FILE BYTES sha256-pinned at the board's own pin `5f73aac8…986b0` and VERIFIED at fetch; python-chess in the untracked `.raw/venvs/chess` uv venv — the PYTHON oracle lane only, never a cargo dep; the 1.1 TB train split never fetched), the board's `adapters_scored.py::chessbench` recipe ported BYTE-EXACT (the bagz reader + LEB128/big-endian-f64 decode verbatim; per-fen value maps with the duplicate assert — 0 dupes; the eligibility excludes — 0 coverage / 728 non-decision; the sha256(fen:move) option order; the freeze CASE_CAP 5,000 of 61,833 eligible by sha256("20260919:31:<sha256(fen)>") lowest — the proven cladder key format, catalog id 31), **the TIE LAW carried as the suite metric** (all tied-best accepted — 5.78% of the frozen positions carry ties, mean accepted 1.53, max 71; the accepted set rides the case's GOLD-SIDE `soft` vector — 1.0 per accepted move, never the model-visible state which would leak the answer; `gold.idx` stays the board's representative accepted[0]; the new `chess_move_metrics` scorer + the one-home `chess_move_of` seam arming BOTH lane assemblies — the CASE_EXACT/MULTILABEL law — with the encoding laws asserted loud), the trap-drop (the per-move reference VALUES never reach the envelope — answer material, the SATA/GPQA class), the builder (`build_chessbench` — UCI keys/SAN values in the pinned order, the board's {fen, board, side_to_move} state, k 2..81 mean 29.5, census pinned two-layer 5,000; 6 fixture tests), the licence read at the source pin (the repo README's License section at `90ae0e6` read verbatim: DATA CC-BY 4.0 with a CC0 lichess portion; CODE Apache-2.0 — the split named on the manifest row), the registry + manifest §34 + licence-table rows, and the birth read: **laya english chess-move acc (the tie law) 0.0842 (n 5,000) — ABOVE the pooled chance 0.0595 (+0.025, SE ≈ 0.003, significant) and the modal floor 0.0792 — the BBH birth class, real input-dependent signal; and the tie law is materially load-bearing: the generic representative-only walk reads 0.0594 (below the majority floor 0.0656 — a false-floor posture) while the board's scorer semantics read above both — exactly why the triage carried it.** ECE 0.1214 at mean conf 0.181 (underconfident); p50 20 ms; det ✓ n=10; posture QUOTABLE (preflight PASSED, load 3.22–3.09). Far below the searchless_chess paper's transformer rows — the gap rides R4b (owner-gated). **THE R4A REFLEX HALF IS DONE — the queue is EMPTY of scoreable-uncontingent adapters (blocked: MuSR truncation-as-shaped, HLE owner gate).**
**Lease closed:** GPQA Diamond — zed-9c41e2d7@amo (amo), 1794584400, was expires 2026-11-15T15:40:00+00:00 — the GPQA Diamond adapter LANDED under it (2026-11-13; [Bench 193](../.benchmarks/193_gpqa_suite_birth.md); suite §33): the fetch lane (`fetch_gpqa` + `_gpqa_rows`, stanza #31 — the password-public zip fetched via the GitHub raw lane, the FILE BYTES sha256-pinned at the board's own pin `461ae732…08dc` and VERIFIED at fetch, the password the upstream README's own), the board's normalize recipe ported BYTE-EXACT (member `dataset/gpqa_diamond.csv`, utf-8-sig DictReader, options [Correct]+Incorrect 1..3, the per-source-index MT19937 shuffle — python-native, NO re-seat, so our option order IS the board's; gold = order.index(0); 198 rows = the board's pin), the **LOCAL-ONLY rows discipline landed structurally** (the authors' verbatim ask carried: rows + envelope under `.raw/` only, untracked by construction; no tracked artifact carries question text; birth artifacts verified aggregate-only; `--dump-items` never armed; the dataset canary verified PER ROW at the transform — the BBH belt-and-braces), the trap-drop (the Explanation + 60+ validator columns never reach the envelope — the SATA class), the builder (`build_gpqa` — fixed 4-choice over the board's own letters A..D, state EMPTY, gold letters 48/54/47/49, census pinned two-layer 198), the licence read (DATA CC BY 4.0 at two hub metadata surfaces 2026-11-13; the GitHub MIT surface is the CODE licence, not the data's — the mteb-mirror lesson named), the registry + manifest §33 + licence-table rows, and the birth read: **laya english acc 0.2727 (n 198) — EXACTLY the majority floor 54/198 (skill 0.0) and the modal floor; +0.023 over the board's 0.25 pooled chance, within noise at n=198 (SE ≈ 0.031) — the GSM8K class, the infrastructure is the deliverable; the harness printed its own at-floor verdict (⛔ no input-independent signal); the teacher side rides R4b (owner-gated).** The est. truncation disclosure: 1 of 198 rows (0.5%) estimates over the 512-token serving window (max 5607 chars; median 551) — a one-row tail, never a blocker (unlike MuSR). Posture QUOTABLE (preflight PASSED, load 4.94–4.52; p50 14 ms); det ✓ n=10. **Queue after this: ChessBench (the last scoreable; blocked: MuSR truncation-as-shaped, HLE owner gate).**
**Lease closed:** zed-df4de198@amo (amo), 1794481564, was expires 2026-11-14T11:06:04+00:00 — the wave-2 residue's iSarcasm track-B lane LANDED under it (2026-11-12): the **multilabel scorer** (`multilabel_f1_metrics` + `MultilabelMetrics` in `src/harness/metrics.rs`, 6 known-answer tests — per-label positive-class F1 pooled across cases via `binary_f1_of` (positive = 1, the ISARCASM_KEYS convention), the macro as the sequential mean over the pinned label order; a missing label refuses loud — a skipped label would silently inflate the macro; empty input None) + the **`multilabel_f1_of` seam** (`MULTILABEL_SUITES`, the CASE_EXACT_SUITES law) arming BOTH lane assemblies from ONE home — the label index is the question's POSITION in the pinned per-case grid, grid uniformity asserted loud (a ragged grid would silently mislabel the walk) — and the **isarcasm_b suite birth** (manifest §27; [Bench 187](../.benchmarks/187_isarcasm_b_suite_birth.md)): the track-B technique columns at the SAME pinned sha the T10 MIT read covers (`test/task_B_En_test.csv` → the `test_b` split, the `_csv_b_rows` transform, envelope blake3 `d0719511…`; 200 technique-carrying cases of the 1,400 — the track-A sarcastic population with 20 irony-only carriers, 70 multi-technique — six binary questions per case in the header order `ISARCASM_B_LABELS`, positive option pinned at index 1, the 1,200 all-zero rows dropped counted, support pins [180, 20, 49, 1, 10, 11] asserted at full load), CORPUS-OPTIONAL laya-only (the home_appliance/T3 posture: the modelless router binds ONE domain per input while the case needs six per-technique reads — no lawful modelless signal, the lane skips LOUD, never a fabricated number). Read: laya acc 0.7700 = the negative-majority floor (§B3 chance 0.7742 → skill 0.0 clipped), **multilabel macro_f1 0.0813** (per-label [sarcasm 0.1340, irony 0, satire 0, understatement 0, overstatement 0.2, rhetorical 0.1538]) — the seam's numbers CROSS-CHECK `hard` exactly (Σtp=16, Σfp=21 → acc 924/1200 = 0.7700; pooled positive F1 32/308 = 0.10390 = hard.positive_f1 — the label walk is provably aligned with the per-question walk); determinism ✓ n=10; latency NOT QUOTABLE (load 8.58/8.05 > 6 — the grafts_cell sibling job). The machinery is the deliverable (the last wave-2 machinery item — track B is now SCOREABLE for any future lane); the encoder's technique read needs the corpus/teacher re-open (the rethink-side booking). **Wave-2 residue after this: EMPTY — every triaged row is landed, refused, or verdict-parked (BRIGHT/ToolRet verdict-refused Bench 186; ACOS refused; iSarcasm B LANDED; the Arabic posture decision stands; NLI4CT/VAST owner-call re-opens; the site republish + rethink fold owner-gated).**
**Lease closed:** zed-df4de198@amo (amo), 1794470660, was expires 2026-11-14T08:37:00+00:00 — the wave-2 nDCG lane LANDED under it (2026-11-12): the **nDCG@10 scorer port** (`ndcg_at_10_metrics` + `NdcgCase`/`NdcgMetrics` in `src/harness/metrics.rs`, 6 known-answer tests — the board's `score_query` rank key (score desc, doc_id asc), the 2^g−1/log2 DCG/IDCG folds @10, the answerable filter as SKIP-AND-COUNT (`skipped_zero_positive` — never a fabricated 0.0; zero answerable → None), the closed-form `random_ndcg_baseline` port (mean_gain · Σ_{i<min(10,n)} 1/log2(i+2) / idcg); **NO lane seam** — nothing consumes the scorer yet and an empty gate is a green-zero, the seam lands with the first servable consumer) — [Bench 186](../.benchmarks/186_bright_toolret_ndcg_machinery_and_verdicts.md); the **BRIGHT licence probe PASS** (cc-by-4.0, hub tag + cardData agree; documents ≈470 MB feasible) but the **suite birth REFUSED-AS-SHAPED**: the board wire is per-(query, doc) `Score` over FULL-TEXT documents and the laya `english` serving posture truncates the sequence at **512 tokens** (`riir-infer-laya` config.rs L20-21/L59-60; tokenize.rs L245-254 truncates silently) — the lane would measure TRUNCATION, not retrieval capability; the modelless half is corpus-less (the grammar-not-answers class); the named re-opens are a long-context encoder posture (the rethink Research-014 rerank-tier vehicle, owner-gated booking) or an OWNER wire re-scope, never unilateral; **ToolRet UNDECIDED** (aggregate-of-upstream-terms — the candidate pool is many upstream tool-doc sources, the board's own suite.md row punts the same way; the per-source licence census is the re-open gate); manifest licence rows landed (bright ✓ scored-never-lane-blocked; toolret ⛔ UNDECIDED). Wave-2 residue after this: iSarcasm track B (the multilabel scorer, next claimable); the Arabic posture decision. No suite run exists — no numbers to quote (the machinery is pure-function + tests only).
**Lease closed:** zed-df4de198@amo (amo), 1794467987, was expires 2026-11-14T07:46:00+00:00 — the wave-2 scorer machinery + the ACOS lane LANDED under it (2026-11-12): the all-sub-answers-exact case scorer (`case_exact_metrics` + the shared `case_exact_of` seam arming BOTH lane assemblies — [Bench 185](../.benchmarks/185_home_appliance_suite_birth.md), machinery item 2), the **home_appliance suite birth** (board row 9 — MIT, the board's OWN generated track; the hub rows file is private, so the fetch lane regenerates the rows with the board's own generator at the clone sha `f5a6e4fd` and filters to the release-v2.1 subset's cryptographically pinned kept set — the 88 run_ids hash to the file's `run_ids_sha256` pin `f76d0ef2`, verified; regeneration proofs 240/160/80 + duplicate census 24 exact + 1,590 questions; envelope blake3 `52572e34`; manifest §26 + the licence-ledger rows) — laya-only, field acc 0.4717 (skill +0.044), **case exact 0/88 (the board metric — the floor disclosure; best case 15/17)**, chance re-derived 2.1583e-07 vs the board pin 2.1031e-07 (Δ 2.6%, the §B3 law); and the **ACOS licence probe: REFUSED, no build** (NUSTM/ACOS @45d179a — GitHub API `license: null`, README citation-request-only at the pinned sha, no LICENSE/terms file in the tree; the board's own suite.md records "not stated in the repository"; the underlying data compounds it — SemEval-2014 extension + Amazon reviews; the VAST verdict class; the named re-open is an AUTHORS' STATEMENT, an owner call, never filed unilaterally). Wave-2 remaining: BRIGHT + ToolRet (the nDCG scorer, its own claim); iSarcasm track B (the multilabel option scorer — the multi-question ENVELOPE itself is proven by home_appliance); the Arabic tracks (the posture decision). Latency NOT QUOTABLE (load > 6 — the grafts_cell sibling job; the 180–184 convention). the all-sub-answers-exact case scorer (`case_exact_metrics` + the shared `case_exact_of` seam arming BOTH lane assemblies — [Bench 185](../.benchmarks/185_home_appliance_suite_birth.md), machinery item 2), the **home_appliance suite birth** (board row 9 — MIT, the board's OWN generated track; the hub rows file is private, so the fetch lane regenerates the rows with the board's own generator at the clone sha `f5a6e4fd` and filters to the release-v2.1 subset's cryptographically pinned kept set — the 88 run_ids hash to the file's `run_ids_sha256` pin `f76d0ef2`, verified; regeneration proofs 240/160/80 + duplicate census 24 exact + 1,590 questions; envelope blake3 `52572e34`; manifest §26 + the licence-ledger rows) — laya-only, field acc 0.4717 (skill +0.044), **case exact 0/88 (the board metric — the floor disclosure; best case 15/17)**, chance re-derived 2.1583e-07 vs the board pin 2.1031e-07 (Δ 2.6%, the §B3 law); and the **ACOS licence probe: REFUSED, no build** (NUSTM/ACOS @45d179a — GitHub API `license: null`, README citation-request-only at the pinned sha, no LICENSE/terms file in the tree; the board's own suite.md records "not stated in the repository"; the underlying data compounds it — SemEval-2014 extension + Amazon reviews; the VAST verdict class; the named re-open is an AUTHORS' STATEMENT, an owner call, never filed unilaterally). Wave-2 remaining: BRIGHT + ToolRet (the nDCG scorer, its own claim); iSarcasm track B (the multilabel option scorer — the multi-question ENVELOPE itself is proven by home_appliance); the Arabic tracks (the posture decision). Latency NOT QUOTABLE (load > 6 — the grafts_cell sibling job; the 180–184 convention).
**Lease closed:** zed-f616e69f@amo (amo), 1794460688, was expires 2026-11-14T05:20:00+00:00 — the iSarcasmEval adapter lane LANDED under it the same hour (2026-11-12): the licence probe PASS at the board's pinned tree sha (MIT — the repo LICENSE full text + GitHub's API spdx_id, no separate data-terms file in the tree), the track-A-ENGLISH suite birth ([Bench 184](../.benchmarks/184_isarcasmeval_suite_birth.md) — the board row's index metric and chance are defined on exactly that track, so the suite's positive_f1 IS the board number: modelless 0.2538 above chance 0.2227, laya 0.0872 the majority-class floor disclosure; the catalog's 4,600 books all five tracks — disclosed, never inherited; corpus-ON, 1,400 test / 3,467 train fetched, slice-integrity OK; manifest §25 + the licence-ledger row landed before any number), the re-opens recorded loud (track C: the second option universe would break the router law and dilute the binary metric; track B: the wave-2 envelope; Arabic: the triage's English-first posture). Wave-3 remaining: VAST REFUSED; NLI4CT licence-pending; ACOS behind wave-2's scorers (its own claim); the iSarcasm B/C/Ar re-opens.
**Site note (evidence-only, 2026-11-12, zed-f616e69f@amo; probe-verified by zed-1b71f790@amo the same day):** reflex-site `data/bench.json` is stale since Nov 8 — NO wave suite is published (clinc150 / when2call / bfcl / api_bank / ragtruth / finentity / contractnli / isarcasmeval — Benches 100/101/180–184; the earlier JDI waves ARE published as `*_jdi`/`thai_*`). Every bench dir carries a publishable `results.json`; when the fold lands, the lane-safe path is the lane-scoped update (the CURRENT bench.json as primary — it cannot drop lanes by construction; the acc-only lane env `PUBLISH_BENCH_LANES="modelless:acc-only,laya:acc-only"` cleanly strips the unquotable latency slots — 5 of the 6 first-wave docs are refused outright by their own box_state: NOT QUOTABLE; 180_bfcl_api_bank is the ONLY fully quotable doc — its latency may publish bare in a second pass). **The amo-host join prerequisite (the probe's finding): the four amo-host rows (Benches 181/182/183/184) cannot join as extras — the join law refuses a new host with no known suite, and amo is not in the site's known-host list (m3-max-metal / m3-max-ane / 4090-win / bmo (M5 Ultra)). When the fold lands: EITHER an amo anchor run carrying one already-known suite first (sst5 n=200 is the cheapest paired anchor — amo joins via it, then the birth docs' rows join as known-host suite-joins) OR publish an amo superset run as primary.** The display-scope call rides the owner-gated T6 rethink fold: publish_bench rederives the areas/TL;DR on update, and the wave rows carry below-floor disclosures (ragtruth modelless 0.0099 positive_f1, isarcasm laya 0.0872 sarcastic-F1, the contractnli majority-class reads) that would flow into public averages. Parked until the owner act — recorded here so the debt is visible, never silently. **Wave-3 OPEN: T7 ragtruth LANDED 2026-11-12 ([Bench 181](../.benchmarks/181_ragtruth_suite_birth.md) — the language rung's first suite: 2,700 cases corpus-ON, the upstream-direct lane, the board-metric positive_f1 readout; the honest first read BELOW the always-hallucinated floor: laya positive_f1 0.3361 / modelless 0.0099 — the api_bank-class floor disclosure; the row is now SCOREABLE, the teacher capture can ride it).** **T8 finentity LANDED the same day ([Bench 182](../.benchmarks/182_finentity_suite_birth.md) — the wave-3 residue's first passing probe: the authors' own readme at the board's pinned sha states ODC-BY + the authors' own HF card tags license:odc-by; 2,129 span cases (the board's own fields count via the disclosed conflict quarantine); laya macro-F1 0.7433 vs the board chance 0.3201 = skill +0.423, honestly BELOW the modal floor 0.8027 — the corpus-less zero-shot disclosure).** **T9 contractnli LANDED the same day ([Bench 183](../.benchmarks/183_contractnli_suite_birth.md) — the T8-note licence conflict RESOLVED upstream: CC-BY-4.0 at three authoritative surfaces (the authors' canonical repo stanfordnlp/contract-nli LICENSE, the zip's bundled TERMS, the site §License); the kiddothe2b cc-by-nc-sa-4.0 mirror tag is a third-party curator contradiction — never a source; 2,091 (document, hypothesis) pairs = the board's fields count, corpus-ON; both lanes read the majority class — the floor disclosure).** **Wave-3 TRIAGE (2026-11-12, zed-3aa7e916@amo): the language seven triaged below — five scoreable on existing machinery (ContractNLI, FinEntity, VAST, NLI4CT, RAGTruth), two scoreable-partial sharing wave-2's scorers (ACOS, iSarcasmEval), none refused.** ⚠ Licence verdicts after the T8 probe pass + the NLI4CT probe (same day): **the scoreable-on-existing-machinery lane is EXHAUSTED** — ragtruth + finentity LANDED (T7/T8, Benches 181/182); VAST's source REFUSED (no licence at any surface); NLI4CT UNDECIDED licence-pending (the Codalab terms defer to an unstated licence); ContractNLI UNDECIDED (mirror-tag conflict pending an upstream-authoritative read); ACOS + iSarcasmEval behind wave-2's scorers. Wave state after the 2026-11-10 third session (zed-64abf0dd@m3): T1 probes DONE (all licences verified) · **T2 clinc150 LANDED** ([Bench 100](../.benchmarks/100_clinc150_suite_birth.md)) · **T3 when2call LANDED** ([Bench 101](../.benchmarks/101_when2call_suite_birth.md): the CORPUS-OPTIONAL posture chose re-open path (b) — the only self-serve path; the suite + the runner change landed, laya-only full-population read recorded, honestly below the majority floor) · **T4 bfcl LANDED** + **T5 api_bank LANDED** ([Bench 180](../.benchmarks/180_bfcl_api_bank_suite_birth.md) — the direct-resolve fetch lane + the two builders, corpus-optional; bfcl reads 0.5612 / skill +0.31, api_bank 0.6081 / skill ≈ 0 — the honest floor posture) · T6 clinc150+when2call+bfcl+api_bank reflex halves DONE; the rethink fold = the rethink-side booking (owner-gated amo hours, unchanged). The wave's remaining DECISIONS are unchanged: the modelless corpus for T3/T4/T5 (paths (a)/(d) = owner/lane-gated spend or rethink-side synthesis) and the owner-gated amo booking.
**Lease closed:** zed-64abf0dd@m3 (riir-refine idle loop continuation, m3), 1794350458, expires 2026-11-12T22:40:58+00:00 — discharged by the T4+T5 landing (Bench 180 + the fetch lane + the builders, this session); the wave's residue is the rethink-side booking, not a reflex claim.
**Lease closed:** zed-3aa7e916@amo (amo), 1794451200, was expires 2026-11-14T02:40:00+00:00 — the R3a TRIAGE + T7's ragtruth suite birth LANDED under it (2026-11-12; the claim scope was triage-only and the birth rode the same session's lane after the triage — recorded here as one lease, two landings); the wave-3 residue (ContractNLI / FinEntity / VAST / NLI4CT adapters, one at a time; ACOS + iSarcasmEval behind wave-2's scorers) is its own next claim
**Lease closed:** zed-wave3@amo (amo), 1794454786, was expires 2026-11-14T03:39:46+00:00 — claimed the wave-3 residue lane (the FinEntity/VAST/NLI4CT licence probes + the first passing suite's adapter, one suite at a time per the issue law) and DISCHARGED it the same day: the T8 probes ran (FinEntity PASS at two authoritative ODC-BY surfaces; VAST REFUSED no-licence; NLI4CT probe deferred to its build start) and the finentity suite LANDED ([Bench 182](../.benchmarks/182_finentity_suite_birth.md)); the wave-3 residue is now NLI4CT + ContractNLI (licence-pending) + ACOS/iSarcasmEval (behind wave-2's scorers) — the next adapter is its own claim
**Lease closed:** zed-wave3@amo (amo), 1794456524, was expires 2026-11-14T04:08:44+00:00 — claimed the NLI4CT adapter lane (the wave-3 residue's next suite: the licence probe + the build if it passes) and the probe resolved the same hour: UNDECIDED fail-closed (licence-pending) — the Codalab Terms tab (the only rendering surface, via the page's embedded script) defers to "its licence", which no authoritative surface states (both repos licence-less; the paper silent; the archived site carrying no terms) — no build; the named re-open is an organizers' statement (an owner call, never filed unilaterally). The wave-3 scoreable-on-existing-machinery lane is now EXHAUSTED: ragtruth + finentity LANDED; VAST REFUSED; NLI4CT + ContractNLI licence-pending; ACOS + iSarcasmEval behind wave-2's scorers
**Lease closed:** zed-wave3@amo (amo), 1794457060, was expires 2026-11-14T04:17:40+00:00 — claimed the ContractNLI upstream-authoritative licence read + the build if it resolves clean; the read RESOLVED it (**CC-BY-4.0** at three authoritative surfaces — the authors' canonical repo `stanfordnlp/contract-nli` gh-pages LICENSE file, the zip's bundled TERMS, the site §License; the kiddothe2b mirror's cc-by-nc-sa-4.0 tag is a third-party curator contradiction — never a source) and the contractnli suite LANDED under the same lease ([Bench 183](../.benchmarks/183_contractnli_suite_birth.md)): 2,091 (document, hypothesis) pairs = the board's fields count, the recorded pairs-flatten transform over the authors' zip at the board's pinned sha, corpus-ON (the task's own released training data), both lanes read the majority class (laya acc 0.4596 = the Entailment share, acc-frame skill 0.000, macro-F1 0.2344 below the board chance 0.3085 — the floor disclosure; G1 PASS; slice-integrity OK). Wave-3 remaining: VAST REFUSED; NLI4CT licence-pending; ACOS + iSarcasmEval behind wave-2's scorers

Rethink Issue 060 (the beat-the-JDI ladder) orders the areas most-use × quick-win first:
**tools (18.3% fold weight, ZERO coverage today)**, then retrieval (20.0%, one served
suite). This issue carries the reflex-side half: real harness adapters for the
decision-shaped suites, so the teacher capture + ESC fit + arming wave (rethink Issue
059's machinery) can ride them exactly like banking77 rides today. **Boundary law
rethink 060 R1a: adapters are FILED here and built here — rethink never edits reflex.**

## The board rows we are adapting (snapshot 66d25721, edition decision-index-0.3)

| board row | chance | gold weight | what it asks | wire verdict (R2b law, triaged here) |
|---|---|---|---|---|
| BFCL | 0.2592 | ×1.2 | given a query + tool schemas, pick the function to call (or irrelevance-detect) | **scoreable-partial**: the pick-a-tool tier is choice-shaped; the arg-filling tiers are NOT choice-shaped — out of scope for wave 1, never forced |
| When2Call | 0.25 | ×1.0 | given a query + tool set: call a tool (which one?) or answer directly | **scoreable**: this IS the abstention-first shape — the wire's own contract (choice with an abstain option) |
| API-Bank | 0.0189 | ×1.2 | API-call selection in a dialogue | **scoreable-partial**: the which-API tier is choice-shaped; multi-turn state carry is out of scope wave 1 |
| CLINC150 | 0.006 | ×1.2 | 150-intent (+ OOS) classification | **scoreable**: banking77's nearest neighbour — same intent lane, one more suite on existing machinery |

Home appliances (chance 0) and ToolRet (0.1341) stay TRIAGE-LATER per rethink 060 R1
(the shapes are weakest fits; the decision-shaped three carry the rung's points).
**TRIAGE LANDED 2026-11-11 (amo-idle, the R1a tail + rethink 060 R2b) — see "The wave-2
triage" below.**

## The wave-2 triage (the ranking + case-exact rows; R1a tail + 060 R2b, 2026-11-11)

Grounded in the board's own release record
(`riir-rethink/.research/data/jdi_index_release-v4_2026-10-22_da1586d5.json`, rows 2/9/36)
and the harness's question grammar (`src/harness/suites.rs`: Choice = object-as-ordered-labels,
Score = array-as-levels, Noul; the engine scores `k = options.len()` per question, option-name
routing needs `options.len() <= N` = 8):

| board row | chance | metric + shape (the board's own explainer) | wire verdict |
|---|---|---|---|
| BRIGHT (id 36) | 0.116 | **nDCG@10 over 32 candidate documents per query**, answerable queries only (≥1 of the 32 relevant), 220 sampled cases (arXiv:2407.12883, xlangai/BRIGHT) | **scoreable-partial — wave 2.** The wire speaks it as per-(query, doc) `Score` questions over a pinned relevance ladder, ranked by level with the identity order as the deterministic tie-break; the harness needs ONE new scorer (nDCG@10 — every existing scorer is accuracy/F1-class) + the fetch stanza + the answerable filter. NOT wave 1: the machinery is real, and the honest expectation is weak — BRIGHT is reasoning-intensive retrieval by construction (the gold docs share little vocabulary with the query), so the modelless half lands near the lexical floor; the laya encoder half is the real read. Corpus decision (paths (a)/(d)) rides the same owner-gated rethink booking as T3/T4/T5 |
| ToolRet (id 2) | 0.1341 | **nDCG@10 over 32 candidate tools per request**, answerable queries only, 685 cases (arXiv:2503.01763) | **scoreable-partial — wave 2, the SAME shape and the SAME new nDCG scorer as BRIGHT** (rank the 32 tools per request). One scorer buys both rows; the suites differ only in the fetch stanza + the candidate text renderer |
| Home appliances (id 9) | 0 | **case exact accuracy**: given a simulated home + a command, answer ~18 handling questions, ALL must be right; duplicate + dev rows removed | **scoreable-partial — wave 2.** The wire speaks it: the multi-question envelope carries the ~18 sub-questions (each Choice/Noul over the sim state as the case's `state` JSON); the new machinery is an all-sub-answers-exact case scorer (the current scorers grade per question). The kept-rows rule (duplicate + dev removed) rides the fetch stanza's dedupe | 

Why wave 2 and never forced: every one of the three needs new harness machinery (an nDCG
scorer for the two ranking rows; an all-exact case scorer for the case-exact row) — wave 1's
law was "no new machinery invented", and the decision-shaped three + CLINC150 already carry
the tools rung's points. The triage is a shape verdict ONLY: the licence + contamination
probes remain build-time gates (the T1 pattern), and the corpus decision stays the rethink-
side owner-gated booking. Never force the wire.

## The wave-3 triage (the language seven; rethink 060 R3a, 2026-11-12)

Board facts from the board's own catalog clone `.raw/mammoth-local/decision-index` (`decision_index/data/benchmarks.json` — the Jev-adapted track catalog with per-row `adaptation_class`/`track_files`/explainers + `index-0.3.json` chance rows; the snapshot rethink 060 pins as 66d25721, generated_utc 2026-11-06T09:05:08Z). The structural fact the triage rests on: **the board rows are ALREADY-ADAPTED tracks** — `A_direct` (the original task's labels as the alternatives) or `B_mechanical` (the board mechanically projected the task to choice questions) — so the adapter's job is the fetch stanza + builder, never a task re-design; the shapes below are the board's own, never invented by us (never force the wire).

| board row (id) | chance · label (panel) | what it asks (the board's own track) | wire verdict |
|---|---|---|---|
| ContractNLI (11) | 0.3085 · Random choices · F1 | contract + statement → supported / contradicted / unstated (123 test contracts × 17 hypotheses, macro-F1, A_direct; "evidence extraction not yet adapted" — projected away) | **scoreable** — plain 3-way choice per (contract, statement); existing F1-class scorers; the heavy contract text rides `state` (a request-cost lane, not a shape problem) |
| ACOS (38) | 0.031 · Always yes · per-review F1 | per review: fixed category×sentiment binary questions grouped back to the review; the review passes only if EVERY sub-answer is right (case exact accuracy, 1,399 cases / 5,479 requests, B_mechanical — "not full tuple extraction": the quadruple task is already projected away) | **scoreable-partial — wave-2's case scorer**: the multi-question envelope + the all-sub-answers-exact case scorer (the SAME new scorer Home appliances needs — one scorer buys both). Note: benchmarks.json's `random_baseline` (7.58e-13, whole-case random) differs from the panel chance (0.031, always-yes F1) — the panel value is what the index computes |
| FinEntity (39) | 0.3201 · Random choices · F1 | entity-given sentiment: the entity span is PROVIDED, the model judges the sentiment expressed toward it (979 requests, macro-F1, B_mechanical; "evaluation-only unsplit source, not an invented official test split") | **scoreable** — plain choice over sentiment labels; existing machinery; zero extraction (the span task is projected away) |
| iSarcasmEval (40) | 0.2227 · Random choices · F1 | five tracks: A-En / A-Ar binary sarcasm (F1 on the sarcastic class), B-En six-label sarcasm-type multilabel (avg positive-class F1), C-En / C-Ar pick-the-sarcastic-of-a-pair (4,600 cases, A_direct; the headline is "conservative sarcasm F1, track A English") | **scoreable-partial** — tracks A/C are plain choice (existing machinery); track B's multilabel needs the multi-question envelope (or scoping to A+C with the envelope recorded as the re-open); the Arabic tracks are shape-fine but English-first scope is a recorded posture decision, never a silent drop |
| VAST (41) | 0.3333 · Random choices · F1 | stance toward a supplied topic: supportive / opposed / neutral (3,006 cases, macro-F1, A_direct, official test split, topic included) | **scoreable** — plain 3-way choice; existing machinery |
| NLI4CT (42) | 0.486 · Random choices · F1 | clinical-trial section + statement → support / contradict incl. deliberately altered statements (5,500 requests, macro-F1, A_direct; "no gold evidence-span selection" — the span tier is projected away) | **scoreable** — plain 2/3-way choice; existing machinery; the seven's largest request count → the sampling law applies (hash-ordered sampling if rows cluster) |
| RAGTruth (59, added 0.3) | 0.5177 · Always "hallucinated" · F1 | RAG response → hallucinated / not (response-level binary F1 per the chance method; the row was ADDED in edition 0.3 and its catalog row + track file are NOT in the local clone — the fetch stanza targets the board's release lane, re-read per the edition law) | **scoreable** — noul-shaped binary per response; the T1-pattern gates are ALREADY RUN for this row's family (2026-11-12, rethink 060 R1c residue: upstream `ParticleMedia/RAGTruth` licence = MIT confirmed at the source; the training-side candidate Jev-RAG-130K CLEAN at the language rung) — the suite track still re-probes its own file's licence at build time |

Wave-3 verdict summary: **five scoreable on existing machinery** (ContractNLI, FinEntity, VAST, NLI4CT, RAGTruth — choice/noul + the existing F1-class scorers), **two scoreable-partial sharing wave-2's new scorers** (ACOS ↔ Home appliances' all-exact case scorer; iSarcasm B ↔ the multi-question envelope). **No row is refused.** The wave-1 law ("no new machinery invented") holds for a wave-3 that lands the five scoreable rows FIRST — they are fetch-stanza + builder work (per-row T1 licence/contamination probes stay the build-time gates; RAGTruth's are largely discharged). Suite naming follows the plain-board-name law (`contractnli`, `acos`, `finentity`, `isarcasmeval`, `vast`, `nli4ct`, `ragtruth`). The capture side stays the rethink-side owner-gated booking (rethink 060 R3a/R1b), unchanged; the in_index=False rows (ACOS, FinEntity, NLI4CT) are catalog rows outside the current edition's aggregate — runnable and braggable, never folded into public_skill by us (the builder derives; the renderer renders).

Why wave 3 and never forced: same law as wave 2's section — the triage is a shape verdict ONLY. The five scoreable rows ride the banking77 recipe (fetch stanza → manifest digest + licence row → builder keyed on the track's real columns); the two partial rows wait on wave-2's scorers. Nothing here claims numbers.

**T8 ordering note (the same day's licence probe, 2026-11-12, zed-continuation):** the first probe of the wave-3 residue FLIPPED the order — **ContractNLI's licence is CONFLICTED**: the canonical mirror `kiddothe2b/contract-nli` (1.3k downloads, the Koreeda & Manning EMNLI-2021 citation) tags **cc-by-nc-sa-4.0** (NC + ShareAlike) while the mteb/legalbench subset rows tag cc-by-4.0 (the legalbench CURATION's licence, not the corpus's own). UNDECIDED fail-closed pending an upstream-authoritative read (the theainswer/contract-nli GitHub README / the authors' statement) — the StartLux precedent (issue 095, DECLARED-NC RESTRICTED) binds any NC verdict. **The next suite is therefore FinEntity, VAST, or NLI4CT — whichever probe passes first** (all three: shape-clean choice rows; licence probes still owed). RAGTruth is DONE (T7). ACOS + iSarcasmEval stay behind wave-2's scorers.

## The adapter recipe (exactly what banking77 got — no new machinery invented)

1. **`scripts/fetch_datasets.sh` stanza** — the `want_suite`/`fetch_suite`/
   `probe_license`/`dedupe_train` pattern per suite; parquet-backed mirrors preferred
   (the PolyAI/banking77 script-dataset 404 lesson — probe /rows BEFORE committing the
   source; a script-based dataset needs its mteb-class mirror named in the stanza
   comment). Candidate sources to probe: BFCL `gorilla/cs-bench-...` — no: the BFCL
   test set lives in the gorilla repo's `berkeley-function-call-leaderboard` data dir
   (JSON, NOT a parquet HF dataset — the fetcher may need a direct-JSON lane or an
   HF mirror; probe first, record the verdict, never invent a transform silently).
   When2Call: `nvidia/when2call`-family (probe /rows). API-Bank: ` Backbone-Models/...`
   mirrors exist; probe. CLINC150: `clinc_oos` is script-based on the Hub (the
   banking77 404 shape) — the parquet-backed mirror is `FaizaanAliza/clinc_oos`-class;
   probe /splits + /rows first, record the chosen mirror + licence in the manifest.
2. **`.docs/02_protocols/dataset_manifest.md`** — every fetched file's blake3 digest +
   a VERIFIED licence row; `license.json` probes ride the fetch (the drift tripwire).
   Licence verdicts recorded BEFORE any number is published; fail-closed.
3. **`src/harness/suites.rs` builders** — one `build_<suite>` fn per suite, keyed on
   the mirror's real columns (banking77's `label_text` precedent); `Suite::name` is
   the OUR_SUITES spelling (`bfcl_jdi`? — NO: name them what the board names them
   minus fold-mapping noise: `bfcl`, `when2call`, `api_bank`, `clinc150`. The
   `_jdi` suffix exists because the four rethink panel suites are re-captures of
   board rows under fresh digests; the ladder suites are FIRST-CLASS suites — plain
   names, the fold maps them).
4. **`src/harness/runner.rs` SuiteSpec rows** — test/cal/corpus caps per suite shape:
   BFCL pick-tier test rows cluster by API domain — apply the sampling law
   (hash-ordered sampling if rows cluster, the 060 gate); When2Call test_cap ~its
   real split; CLINC150 test_cap 500 first-row convention (banking77 parity),
   cal_cap 200.
5. **Option-key universes**: tools suites carry LARGE option sets (BFCL 100+ APIs,
   CLINC150 150+1 intents) — reuse banking77's derived-universe rule (labels = sorted
   unique label keys, gold = key position); the seat's corpus_cap_per_label bounds
   the train side.
6. **The served-cells path (already live)** — rethink's `build_jdi_data.py`
   `served_composed` tier + rethink `scripts/jdi_aggregate.py` `OUR_SUITES` extend by
   ONE row per new suite (suite → gid, metric, label); the ESC fit instrument
   (`esc_mammoth_items_fit`) extends per the 087 pattern. That half is RETHINK-side
   (060 R1d) — reflex only ships the harness suite + the feed cells.

## Gates (bind every suite, in order)

- **Licence first, fail-closed** — a suite whose source licence does not read clean
  is refused, noted in this issue, never "annotated in" later.
- **grammar-not-answers** — no test rows in any training pool; a future distill corpus
  for the tools rung builds from TRAIN splits only, echo-gated + leak-scanned before
  any number.
- **Sampling law** — clustered test rows → hash-ordered sampling, disclosed in the
  record.
- **B5 law** — the JDI public read and the our-suite paired read ship together.
- **No silent transforms** — a source needing a normalization (BFCL's JSON lane)
  records the transform in the stanza comment + the manifest row; the digest pins
  the OUTPUT.

## Disposition

- [x] T1 — fetch probes for all four sources: /splits + /rows + licence per dataset;
      verdicts recorded here (mirror + config + split per suite), sources that 404
      named honestly. **DONE 2026-11-09 (m3, datasets-server + HF API + gorilla HF mirror):**
  - **CLINC150** — `clinc/clinc_oos` (the CANONICAL name now — the old bare `clinc_oos`
    404s with "renamed", and the issue's `FaizaanAliza/clinc_oos`-class mirror guess
    does NOT exist; no mirror needed, the canonical is parquet-backed on
    datasets-server). Splits: configs `imbalanced` + `plus`, each train/validation/test.
    Licence **CC-BY-3.0**, not gated. Test rows = the 4500-row test split (150 intents
    + oos); config `plus` (the balanced 100/intent version) is the candidate — builder
    decides at T2, the probe pins both.
  - **When2Call** — `nvidia/When2Call` (the capital-W spelling is live; the lower-case
    probe 404s "renamed"). Splits: config `test` with splits `llm_judge` + `mcq`, plus
    `train_pref` + `train_sft`. The pick-shaped suite = **config test / split mcq**.
    Licence **CC-BY-4.0**, not gated. /rows probe hit transient 502/503s
    (datasets-server flaked mid-probe); the /splits + /tree + licence probes all
    resolved — columns read at T3 from the parquet directly.
  - **BFCL** — the gorilla GitHub data dir 404s (data moved INTO the `bfcl-eval` PyPI
    package — the fetcher's direct-JSON lane would need pip, refused); the OFFICIAL
    HF mirror is `gorilla-llm/Berkeley-Function-Calling-Leaderboard` (the gorilla
    org itself, 85k downloads, licence **Apache-2.0**, not gated). NOT
    datasets-server-backed ("No supported data files found" — it is raw JSON-LINES,
    one .json per category), so the stanza needs the direct-resolve lane
    (`/resolve/main/<file>.json`) — a new fetcher pattern, the banking77 parquet
    stanza does NOT cover it; recorded as the transform-to-name. Pick-tier files
    probed with row counts: live_simple 258, live_multiple 1053, multiple 200,
    simple 400, irrelevance 240, live_irrelevance 882. The pick tier = simple +
    multiple (+ their live twins); the irrelevance files are the abstain tier —
    the When2Call-shaped abstention signal rides THERE (the R2b triage's
    "irrelevance-detect" is scoreable after all, as a second option-key universe).
  - **API-Bank** — `Backbone-Models/...` mirrors: NOT probed this session (the T5
    suite is last in the wave; the probe rides T5's start, one less stale verdict
    to re-check at build time). Named honestly as UNPROBED, not a 404.
  - **Fetch infra note (T2 prerequisite):** datasets-server flaked 502/503
    mid-probe (recovered for /splits, not for /rows) — the fetch script's retry
    + probe-then-fetch order (the banking77 lesson) is load-bearing; the stanza
    probes /splits BEFORE /rows, and a red /rows is a retry, never a verdict.
- [x] T2 — CLINC150 first (the 060 verdict: it reuses banking77's machinery as it
      stands): stanza + builder + SuiteSpec + manifest row + a smoke `harness`
      run; the teacher capture for it rides the NEXT amo trip (rethink 059 lineage,
      owner-gated amo hours — book it with the R1b tools capture, one booking).
      **DONE 2026-11-09 (m3, this session):** stanza (probe splits/size + licence +
      test/train WHOLE — the plus split is intent-ordered, so the train pull is
      uncapped or the corpus starves); `CLINC150_KEYS` (151, mechanical from the
      FETCHED features — the card's YAML differs in TWO spellings: `no'`/`yes'`
      card-typo vs the served `no`/`yes`; the verify-at-port caught it live);
      `build_clinc150` + the `train_row_label`/`train_docs` arms + the 151 dispatch
      arm + the expected-key pin + the 151-universe guard. **Two envelope root-fixes
      rode the lane** (both additive): `wrap_rows` threads the source features
      through split envelopes, and `load_rows` carries the first page's features
      block (verify-at-port builders need them on BOTH envelopes — the PolyAI
      banking77 shape has wanted this since its panic message was written).
      Smoke: 500 cases / 151 domains, slice-integrity OK (test `fnv1a64-317d15fe`
      · cal `fnv1a64-7dc66be9` · pool 15,050 `fnv1a64-705b33da`), modelless acc
      **0.3520** at p50 0.567 ms (chance 0.0066 — 53× above random on the 151-way
      task, zero-shot modelless). 560 lib tests + clippy `-D warnings` + rustfmt
      clean; fetch self-test PASS. Manifest §18 + the licence row landed
      (CC BY 3.0, card-stub caveat). Teacher capture: still rides the owner-gated
      amo booking (unchanged).
- [x] T3 — When2Call second (the abstention-first shape is the wire's own; highest
      product-value of the three tools suites). **SHAPE + CORPUS DISPOSITION 2026-11-09
      (this session, one probe pass):** the wire is CONFIRMED scoreable — the repo
      README + the Artificial-Analysis read agree: MCQ = ONE choice among FOUR fixed
      categories (`direct` / `tool_call` / `request_for_info` / `cannot_answer`; the
      row's `answers` object carries all four responses; `correct_answer` names the
      gold). test/mcq = 3,652 rows (the board's population; eval cap = all — the
      faithful paired-read posture). **BUT the suite is BLOCKED on a lawful corpus
      source** — three refusals, each measured:
  1. `test/llm_judge` (300 labeled rows) is **documented in the repo README as "a
     subset of the MCQ evaluation data"** (and uuid-overlap MEASURED 11/100 in the
     first pages) — the slice-integrity law refuses it as a train pool, full stop.
  2. `train_pref` (9,000) / `train_sft` (15,000) carry **no class label** — the
     README documents a tool-call MARKER (` ... `) for one class only; deriving
     direct/request_for_info/cannot_answer from response shapes would be an
     INVENTED transform (refused per the no-silent-transforms gate; a guessed
     label poisons every corpus it feeds).
  3. The mcq rows' own `answers` objects are the only per-class labeled text —
     and they are TEST rows (grammar-not-answers: never a training pool).
  **RESOLUTION 2026-11-09 (second session): re-open path (b) CHOSEN — the runner
  no-corpus (corpus-optional) posture — because it is the only self-serve path:**
  (a) is teacher spend (owner-gated), (d) is rethink-side synthesis (the ESC lane's
  machinery, owner-gated amo hours), (c) demotes the wave's highest-value row to
  nothing. The posture landed: `modelless_lane: false` on a dataset suite now
  means corpus-optional (prepare skips train/cal/pool entirely; the modelless lane
  skips loud; only the LLM lanes answer; the no-LLM-lane build refuses loud —
  verified). **The suite LANDED**: fetch stanza (mcq WHOLE, 3,652 rows, stored as
  `test`), the task-faithful builder (the official MCQ form: the row's own four
  response candidates as the choices, gold = correct_answer's position in the
  uniform answers-key order, pinned per row; state = query + tools AS STORED,
  258 empty-tools rows kept verbatim), WHEN2CALL_KEYS + the expected-key pin, the
  population/gold guards, manifest §19 + the CC-BY-4.0 licence row (commercial-use
  declared). First read ([Bench 101](../.benchmarks/101_when2call_suite_birth.md)):
  laya[english] 0.2757 on ALL 3,652 rows — BELOW the majority floor 0.3546, an
  honest negative for the encoder on the response-pick rendering (the diagnosis
  arms: state truncation over multi-KB tool schemas, response-length bias, or the
  category-classification comparison rendering — the ESC lane's question).
  **The modelless corpus REMAINS OPEN** — the recorded owner/lane decisions
  (a)/(d) are unchanged; when a corpus lands, the corpus-optional flag flips
  back and the train_row_label/train_docs arms + the modelless dispatch join.
- [x] T4 — BFCL pick-tier third (the arg-filling tiers REFUSED wave 1 — recorded as
      the R2b-class wire verdict, never forced). **CORPUS DISPOSITION 2026-11-09
      (same probe pass as T3):** the distribution is SINGLE-FILE-PER-CATEGORY
      (id/question/function — verified live on `BFCL_v3_live_simple.jsonl`); NO
      train split exists anywhere in it, so the corpus wall bites the same way:
      the candidate functions' names/descriptions ARE the test rows' content
      (grammar-not-answers). Structural note for the re-open: BFCL's option
      universe is PER-ROW (each row carries its own candidate list — the
      mmlupro/s1mb variable-breadth shape, `coverage_audit: false` posture), and
      the options carry their own descriptions in the criteria, so the corpus-less
      scoring question is thinner than When2Call's. **UPDATE 2026-11-09 (second
      session): the T3 corpus-optional posture UNBLOCKS this build** — the same
      `modelless_lane: false` posture applies (no train split exists → none is
      lawful to invent). The remaining build work is the FETCH lane, not the
      posture: the gorilla-llm mirror is raw JSON-LINES, not datasets-server-backed
      — the stanza needs the direct-resolve pattern (`/resolve/main/<file>.json`),
      a new fetcher shape (the banking77 parquet stanza does not cover it), plus
      the per-row candidate-list builder (the mmlupro breadth machinery). Ride a
      follow-up lane. **LANDED 2026-11-10 (zed-64abf0dd@m3, the follow-up lane —
      T4+T5 as the ONE shared work item):** the direct-resolve fetch lane
      (`fetch_raw_json` + `fetch_bfcl_join` + `_raw_convert`, self-test scenario 4)
      + the six wave-1 files fetched + the gold join (all-or-nothing by exact id,
      ONE pinned upstream-typo normalization `live_multiple_1052-79-0` →
      `live_multiple_1052-279-0` — the gold id-chain …277/…278/…279 proves the
      eval file dropped a digit; any other mismatch still fails the fetch loud) +
      `build_bfcl` (per-row candidate-name options; the irrelevance tier appends
      the fixed `no_appropriate_function` option LAST and golds it; the pick tier
      never carries it; gold = full-name then UNIQUE-leaf match — the official ast
      evals' semantics; 3,033 fetched → 3,029 built, 4 empty-candidate
      live_irrelevance rows skipped) + the prepare pins (3,029 / 1,118 abstain
      golds). First read [Bench 180](../.benchmarks/180_bfcl_api_bank_suite_birth.md):
      laya[english] **0.5612** on ALL 3,029 (jdi_chance 0.3665, **jdi_skill
      +0.3075** — a POSITIVE first read for the pick shape). The corpus re-open
      stays the rethink-side synthesis route (unchanged).
- [x] T5 — API-Bank which-API tier (multi-turn refused wave 1). **CORPUS
      DISPOSITION 2026-11-09:** not probed further this session (T5 is last in
      the wave); the T3/T4 corpus wall is structural to the tools rung — expect
      the same disposition; probe its splits + corpus posture when its build
      lane opens. **PROBE + DISPOSITION 2026-11-09 (second session — the build
      lane opened via T3's corpus-optional posture):** the canonical mirror is
      `liminghao1630/API-Bank` (4,720 downloads, **MIT**, the original authors'
      org; configs default/{train,test}). ⛔ NOT datasets-server-servable: the
      raw JSON files have inconsistent columns across files — the /rows call
      dies with `DatasetGenerationCastError` (some files carry
      `id/file/expected_output`, others `output`), so the banking77 parquet
      stanza cannot fetch it. **T4+T5 are now ONE shared work item:** the
      direct-JSON fetch lane (the `/resolve/main/<file>.json` pattern BFCL
      also needs) + per-suite builders. The corpus posture rides the same
      T3 decision tree — the which-API tier's candidate functions are the
      test rows' content (grammar-not-answers), so a corpus for the modelless
      lane needs synthesis (the rethink-side routes) or the suite ships
      corpus-optional like when2call. Wave-1 reflex-side work ends here;
      the remaining builds are the follow-up lane's (the direct-JSON fetcher
      + the BFCL/API-Bank builders), filed as this issue's T4/T5 residuals.
      **LANDED 2026-11-10 (zed-64abf0dd@m3, the same lane as T4):**
      level-1-api (399) + level-2-api (135) fetched whole via the
      direct-resolve lane (JSON-array shape). ROW-LEVEL SCOREABLE-PARTIAL
      (the R2b law at row level, census 2026-11-10): every level-1 row's
      gold IS among its own candidates; the level-2 rows are
      ToolSearcher-gated and present exactly ONE candidate — the 45 rows
      whose expected_output names that candidate are choice-shaped (KEPT),
      the 90 whose expected_output names the DOWNSTREAM API drop (the
      official eval is generation-based there — never forced into the pick
      wire). `build_api_bank`: gold parsed per row from the row's own
      `expected_output` (the recorded transform), candidates parsed from
      the instruction's `API descriptions:` block, state = the instruction
      VERBATIM; **444 cases** built (399 + 45; the prepare pin). First read
      [Bench 180](../.benchmarks/180_bfcl_api_bank_suite_birth.md):
      laya[english] **0.6081** on ALL 444 — ≈ the majority class (jdi_chance
      0.6059, **jdi_skill +0.0057**), an honest near-zero-skill floor read
      at the corpus-less posture (the corpus re-open stays the rethink-side
      route, unchanged).
  **Wave-level corpus note (path (d), NEW this session):** the When2Call train
  data derives from **Salesforce/xlam-function-calling-60k (Apache-2.0)** — a
  DIFFERENT dataset from the test surface (the README's synthetic-data-gen
  section documents the lineage). A corpus for the four BEHAVIOR domains could
  be constructed from xlam rows WITHOUT touching When2Call's test rows — but
  that is corpus-synthesis work (the rethink ESC lane's machinery, the
  grammar-not-answers echo-gate on every pass), never a fetch stanza. Routed to
  the rethink-side follow-up; reflex only ships the harness suite once a
  corpus path exists.
- [x] T6 — per-suite paired read (modelless + laya on the new suites, the standard
      harness posture) + the results.json cells land in the feed; rethink's fold
      extends (060 R1d/R2a) — separate booking, gate, and record on the rethink side.
      **clinc150's reflex-side half DONE 2026-11-09** ([Bench 100](../.benchmarks/100_clinc150_suite_birth.md):
      modelless 0.3520 n=500 / laya 0.6500 n=100-capped, chance 0.0066, slice
      digests pinned; latency NOT QUOTABLE — the box-state disclosure + preflight
      refusal quoted in the record; re-run at the quiet posture before quoting
      any p50). The feed cells + the rethink fold (060 R1d/R2a) stay the
      rethink-side booking, gated on the T3/T4/T5 corpus decisions + owner-gated
      amo hours.
- [x] T7 — ragtruth (the language rung's first suite, rethink 060 R3a's wave-3
      opener). **LANDED 2026-11-12 ([Bench 181](../.benchmarks/181_ragtruth_suite_birth.md))**:
      2,700 cases (the chance-arithmetic population, no quality filtering),
      corpus-ON (the upstream TRAIN split as the lawful pool — the wave-3
      posture upgrade over wave-1's corpus-optional rows), the upstream-direct
      fetch lane (MIT verified at the source by 060 R1c's residue work the
      same morning; the flowaicom mirror kept as the cross-verification witness
      only — its `score` column is the INVERTED polarity, 0-exception on all
      2,700 rows), the board-metric readout (`binary_f1_of` +
      `HardMetrics.positive_f1` — the single-class F1, never macro-F1).
      Reads: laya acc 0.6430 / positive_f1 0.3361, modelless 0.6304 / 0.0099 —
      BOTH BELOW the always-hallucinated floor (0.5177): the honest birth
      disclosure (the majority-class read; the api_bank lesson at the corpus-ON
      posture — the floor read, not the ceiling read). Latency NOT QUOTABLE
      (preflight refused twice: load 6.88–18.92). Gates: 596 lib tests, clippy
      clean, slice-integrity OK both schemas, G1 calibration PASS. The teacher
      capture side stays the rethink booking (060 R3a/R1b, owner-gated).
      Wave-3 residue: ContractNLI / FinEntity / VAST / NLI4CT adapters (one at
      a time per the issue law), ACOS + iSarcasmEval behind wave-2's scorers.
- [x] T8 — the wave-3 residue's first passing probe + its adapter (the T8
      ordering note's law: "whichever probe passes first"). **PROBES + LANDED
      2026-11-12 (zed-wave3@amo):**
      - **FinEntity PASS** — the authors' own readme at the board's pinned
        GitHub sha (`yixuantt/FinEntity@3b6cedc`, the file list fetched from
        the GitHub API at that ref) states verbatim "FinEntity is licensed
        under ODC-BY"; the authors' OWN HF dataloader (linked from that
        readme) tags `license:odc-by`. Two authoritative surfaces agreeing;
        the fetched HF `FinEntity.json` verified BYTE-IDENTICAL to the
        GitHub pinned `data/FinEntity.json` (710,430 bytes, sha256
        `3208667d…55463`). The board's suite.md cell ("not stated in the
        repository") predates the readme's licence section.
      - **VAST REFUSED (fail-closed)** — the upstream
        `emilyallaway/zero-shot-stance` carries NO licence at any surface:
        no LICENSE file at the pinned sha e7c4775 (API contents listing
        checked), the README silent. The wave-3 triage's "scoreable" shape
        verdict stands; the SOURCE is refused until an author statement
        (the StartLux DECLARED-NC precedent binds any restricted verdict;
        absent licence is strictly worse). Noted here; never "annotated in"
        later.
      - **ContractNLI stays UNDECIDED** (the earlier T8-note probe:
        cc-by-nc-sa-4.0 canonical mirror vs cc-by-4.0 legalbench curation —
        pending an upstream-authoritative read).
      - **NLI4CT PROBED — UNDECIDED fail-closed, licence-pending** (2026-11-12,
        zed-wave3@amo): every authoritative surface read — the board's pin
        `ai-systems/Task-2-SemEval-2024 @7f32fa6` carries NO LICENSE (tree
        listing checked; the training_data.zip contents carry data only); the
        dataset's primary repo `ai-systems/nli4ct` (the task paper's own
        link) is `license: null`, README silent; the task paper
        (arXiv:2404.04963, full HTML read) says only "The dataset, competition
        leaderboard, and website are publicly available"; the archived task
        site (wayback 2023-05-22) carries NO terms section; the LIVE Codalab
        page's embedded Terms and Conditions (retrieved from the page's
        script content, the only surface that renders it) is score-release
        boilerplate PLUS the load-bearing clause "You agree not to use or
        redistribute the shared task data EXCEPT IN THE MANNER PRESCRIBED BY
        ITS LICENCE" — and that licence is stated nowhere. The board's
        suite.md cell ("SemEval-2024 Task 2 terms") names terms that DEFER to
        an unstated licence, not a grant (its own convention would have said
        "not stated" had it read the tab's text). Default copyright + an
        explicit no-use-except-per-licence clause = does not read clean. NOT
        the VAST class (VAST has no terms at all — refused terminal): NLI4CT
        is licence-PENDING — the named re-open path is an organizers'
        statement (nli4clinicaltrials@gmail.com; an outbound contact is an
        owner call, never filed unilaterally). The shape stays scoreable
        (A_direct, plain 2-way choice, the paper's Table 2 test census
        5,000 perturbed statements vs the board's 5,500-request catalog row —
        an upstream census question for any future build to reconcile).
      **THE SUITE LANDED** ([Bench 182](../.benchmarks/182_finentity_suite_birth.md)):
      the fetch stanza (the authors' own dataloader via the existing
      /resolve lane — zero new fetch machinery; one `probe_license` repair:
      the hub API wants the literal slash, the first two-segment id through
      the probe), the builder (one case per annotated SPAN, 2,131 upstream −
      2 quarantined conflict rows = **2,129 = the board's own fields count**,
      the reconciliation; the builder's census asserts + the prepare
      gold-coverage pin), FINENTITY_KEYS + the exact-membership guard, the
      manifest §23 + the licence-ledger row (both authoritative surfaces
      named), corpus-optional (`modelless_lane: false` — evaluation-only
      unsplit source, the board's own disclosure). Read: laya macro-F1
      **0.7433** vs the board chance 0.3201 = **skill +0.423** (acc 0.7412,
      acc-frame chance 0.5303 / skill +0.4490) — honestly BELOW the modal
      floor 0.8027 (the corpus-less zero-shot disclosure; the corpus/teacher
      re-open stays the rethink-side booking). Latency NOT QUOTABLE
      (preflight refused, load). Gates: 600 lib tests, clippy clean, the
      licence rows landed before any number.
- [x] T9 — ContractNLI (the licence-pending row the T8-note left UNDECIDED;
      the upstream-authoritative read it asked for ran under the T9 claim).
      **PROBE + LANDED 2026-11-12 (zed-wave3@amo):**
      - **Licence RESOLVED: CC-BY-4.0 at three authoritative surfaces** —
        the T8-note's "theainswer/contract-nli" spelling 404s (a wrong
        repo-name memory); the authors' canonical repo is
        `stanfordnlp/contract-nli` (the EMNLI-2021 authors' org, default
        branch gh-pages) and it carries the full CC-BY-4.0 LICENSE file
        (18,656 bytes verified); the zip's own bundled TERMS grants rights
        "in accordance with the terms and conditions of the Creative
        Commons Attribution 4.0 International Public License"; the dataset
        site's §License names it verbatim. No NC/ShareAlike anywhere
        upstream. The kiddothe2b mirror's cc-by-nc-sa-4.0 tag is a
        THIRD-PARTY curator contradiction of the upstream — never a source
        (the flowaicom-witness pattern); the mteb/legalbench cc-by-4.0
        curation tag was right.
      **THE SUITE LANDED** ([Bench 183](../.benchmarks/183_contractnli_suite_birth.md)):
      the fetch lane (`fetch_contractnli_pairs`: the authors' zip at the
      board's pinned sha via the GitHub raw lane — the hub /resolve does not
      serve GitHub — ONE 65 MB download reused for both splits + the recorded
      pairs-flatten transform `{contract, hypothesis, choice, split}` + the
      existing `_raw_convert`; one repair rode the lane: PY3 resolves lazily
      now, the jq-present boxes never resolved it), the builder (one case per
      (document, hypothesis) pair, **123 × 17 = 2,091 = the board's own fields
      count**, the reconciliation; the split column is the eval discriminator),
      CONTRACTNLI_KEYS + the exact-membership guard, the manifest §24 + the
      licence-ledger row (three authoritative CC-BY-4.0 surfaces named, the
      kiddothe2b mirror named never-a-source), CORPUS-ON (the upstream train
      split = the task's own released training data; corpus text = contract +
      hypothesis — the contract flips the label, the ragtruth response-alone
      rule does not transfer). Read: laya acc 0.4596 = the Entailment share
      (acc-frame skill 0.000), macro-F1 **0.2344** BELOW the board chance
      0.3085; modelless 0.3367 / 0.2330 — both lanes read the majority class
      (the corpus-ON floor posture); G1 PASS, slice-integrity OK, determinism
      ✓ both lanes. Latency NOT QUOTABLE (preflight refused, load 12.35).
      Gates: 603 lib tests, clippy clean, fmt clean.
- [x] T10 — the iSarcasmEval adapter lane (board row 40). **LANDED
      2026-11-12** ([Bench 184](../.benchmarks/184_isarcasmeval_suite_birth.md);
      full record in the lease-closed fold, epoch 1794460688): licence MIT at
      the board's pinned tree sha, the track-A-ENGLISH suite birth (the
      board row's index metric + chance are defined on exactly that track),
      the track-B/C/Arabic re-opens recorded loud. The track-B multilabel
      scorer is the wave-2 residue's next claimable.
- [x] T11 — the wave-2 scorer machinery + the ACOS lane. **LANDED + REFUSED
      2026-11-12** ([Bench 185](../.benchmarks/185_home_appliance_suite_birth.md);
      full record in the lease-closed fold, epoch 1794467987): the
      all-sub-answers-exact case scorer (`case_exact_metrics` + the shared
      `case_exact_of` seam arming BOTH lane assemblies) + the home_appliance
      suite birth (board row 9 — the board's own generated track, the kept
      set cryptographically pinned); the ACOS licence probe REFUSED (no
      licence at any surface — an authors' statement re-open, an owner
      call).
- [x] T12 — the wave-2 nDCG lane (BRIGHT board row 36 + ToolRet board row
      2 — the triage's "one scorer buys both rows"). **MACHINERY LANDED +
      SUITE BIRTHS VERDICT-REFUSED 2026-11-12**
      ([Bench 186](../.benchmarks/186_bright_toolret_ndcg_machinery_and_verdicts.md);
      full record in the lease-closed fold, epoch 1794470660): the nDCG@10
      scorer port (`ndcg_at_10_metrics` + `NdcgCase`/`NdcgMetrics`, 6
      known-answer tests — the (-score, id) rank key, the 2^g−1/log2 DCG/
      IDCG folds @10, the answerable filter skip-and-count, the closed-form
      random baseline; NO lane seam — an empty gate is a green-zero). BRIGHT
      licence PASS (cc-by-4.0) but the suite birth REFUSED-AS-SHAPED: the
      laya `english` 512-token budget truncates full-text candidates
      silently — the lane would measure truncation, not capability
      (re-opens: a long-context encoder posture or an owner wire re-scope).
      ToolRet UNDECIDED (aggregate-of-upstream-terms; the per-source licence
      census is the gate). Manifest licence rows landed (bright ✓
      scored-never-lane-blocked; toolret ⛔ UNDECIDED).
- [x] T13 — the wave-2 residue's iSarcasm track-B lane (the multilabel
      envelope suite + the multilabel per-label-F1 scorer). **LANDED
      2026-11-12** ([Bench 187](../.benchmarks/187_isarcasm_b_suite_birth.md);
      full record in the lease-closed fold, epoch 1794481564): the
      multilabel scorer (`multilabel_f1_metrics` + the
      `multilabel_f1_of`/`MULTILABEL_SUITES` seam arming BOTH lane
      assemblies, 6 known-answer tests; per-label positive-class F1
      pooled across cases, macro over the pinned label order; a missing
      label refuses loud) + the **isarcasm_b suite birth** (manifest §27:
      the track-B technique columns at the SAME pinned sha the T10 MIT
      read covers — 200 technique-carrying cases of 1,400, six binary
      questions per case in the header order, the 1,200 all-zero rows
      dropped counted, support pins [180, 20, 49, 1, 10, 11]; the fetch
      lane's `_csv_b_rows` transform, envelope blake3 `d0719511…`) —
      CORPUS-OPTIONAL laya-only (the home_appliance/T3 posture: the
      modelless router binds one domain per input, the case needs six
      per-technique reads — the fake lane skips loud). Read: laya acc
      0.7700 = the negative-majority floor (skill 0.0), **multilabel
      macro_f1 0.0813** (per-label [sarcasm 0.1340, irony 0, satire 0,
      understatement 0, overstatement 0.2, rhetorical 0.1538] — the
      seam's numbers cross-check `hard` exactly: Σtp=16, Σfp=21 → acc
      924/1200 and pooled positive F1 32/308); the machinery is the
      deliverable, the encoder's technique read needs the corpus/teacher
      re-open (the rethink-side booking). Latency NOT QUOTABLE
      (preflight refused, load 8.58/8.05).

### Landscape note (2026-11-12, amo idle lane zed-c21902cf — wave-2/3 candidate, recorded not restated)

**PolyRoute (arXiv:2611.13843, 2026-11-10)** — a 12-language + code-mixed benchmark for TYPED-DECISION ROUTING with baselines and a leaderboard. Adjacent to the JDI family's typed_decisions lane (multilingual + code-mixed axes the current board rows don't carry). Not a wave-1/wave-2 adapter candidate as recorded (no fetch stanza scored, no licence read yet); the decision-index-beat lane owns any future board/lane read. Recorded here because this file is the adapters' triage home.

### R4a — the knowledge nine TRIAGED (2026-11-13, zed-b7add734@amo; triage only — adapters stay one-at-a-time claims)

rethink 060's R4a discharged at the reflex side: the nine knowledge-area benchmarks triaged into wire-scoreable vs partial, with licence verdicts — the evidence base is the BOARD'S OWN adaptation record (`.raw/mammoth-local/decision-index/docs/suite.md` @ decision-index `f5a6e4fd85fe`, 2026-10-14: per-benchmark pinned sources, the A-direct/B-mechanical/C-semantic adaptation classes, sha256 pins, and the sampling rules) + the JDI v4 index data (rethink `.research/data/jdi_index_release-v4_2026-10-22_da1586d5.json`, ids 25/30/31/32/33/43/44/45/58). The board scores ALL NINE as choice/whole-case already, so "scoreable" here = OUR fetch+build+lane feasibility at a clean licence; three "see repository LICENSE" rows settled by fetch (CLadder MIT © 2023 CausalNLP; SATA-Bench MIT © 2025 sata-bench; searchless_chess README: dataset CC-BY 4.0, lichess portion CC0, code Apache-2.0). Verdicts:

- **GSM8K — SCOREABLE, best first adapter (LANDED 2026-11-13, [Bench 188](../.benchmarks/188_gsm8k_suite_birth.md) — see the lease-closed fold below).** MIT (openai/gsm8k @740312a main/test); the board's rebuild recipe is PUBLISHED ("deterministic numeric distractors, seed 20260917", B mechanical — no teacher needed, no synthesis); CONTEXT SHORT. Chance arithmetic: the board's per-track 4-/10-choice split (0.175 = the two tracks averaged) — the build carries both tracks. ⚠ CORRECTED AT THE LANDING: CORPUS-OPTIONAL, not corpus-ON — the options are case-specific NUMBERS and the per-question shuffle makes any position prior zero by construction, so the modelless lane is REFUSED (laya-only, the finentity/isarcasm_b posture) and NO train split is fetched.
- **BBH — SCOREABLE, mechanical.** MIT + the BIG-bench canary (never train — consistent with grammar-not-answers; corpus-OFF); suzgunmirac/BIG-Bench-Hard @9ee07bd `bbh/*.json`, 23 fixed-option task files (the board dropped the 4 free-form tasks — same cut); options come from the files' OWN `Options:` block or the task's fixed answer set; 4 malformed source items skipped by the board (same skip, counted). The board pins 5,507 requests.
- **SATA-Bench — SCOREABLE, whole-case machinery exists (LANDED 2026-11-13, [Bench 190](../.benchmarks/190_sata_suite_birth.md) — see the lease-closed fold below).** MIT (fetched this session); sata-bench/sata-bench @371dd0c `sata_bench_final_2025.json`; A direct select-all alternatives; the scorer is the whole-case exact (all per-candidate yes/no right — `case exact accuracy`, chance 0.0131 = random whole-case guesses) — the machinery pattern in-tree (home_appliance's case_exact scorer). CORPUS-OFF (single json — census at birth): 1,650 cases / 15,517 questions, k 3..16.
- **CLadder — SCOREABLE, binary (LANDED 2026-11-13, [Bench 191](../.benchmarks/191_cladder_suite_birth.md) — see the lease-closed fold below).** MIT (fetched this session); causalNLP/cladder @3d2d116 `data/cladder-v1.zip` (balanced questions); A direct original yes/no outcomes (2-choice, chance 0.5); the zip's census: SEVEN EVAL variants + models + README — NO train split (the "possible corpus-ON" resolved OFF at birth; corpus-off, laya-only). Contexts short. The board's "5000 seeded cases" = its freeze CASE_CAP of the 10,112-question file — ported byte-exact at our fetch transform.
- **CRUXEval — SCOREABLE, C semantic with in-repo distractors (LANDED 2026-11-13, [Bench 192](../.benchmarks/192_cruxeval_suite_birth.md) — see the lease-closed fold below).** MIT; facebookresearch/cruxeval @190faf1 `data/cruxeval.jsonl` + `samples/` — the board's distractor recipe is ARCHIVED IN-REPO (codellama-7b wrong outputs, no teacher run needed); output-prediction track as choice (2..10 candidates); 570 board requests. Token census at birth: CLOSED — inputs tiny (max 128 chars), a full-context read; the recipe ported BYTE-EXACT at the python3 transform (no re-seat — the option order IS the board's).
- **GPQA Diamond — SCOREABLE, two constraints carried (LANDED 2026-11-13, [Bench 193](../.benchmarks/193_gpqa_suite_birth.md) — see the lease-closed fold below).** CC BY 4.0; the authors ASK not to publish the questions in plain text (the board's own note flags it) — our rows stay local-only (`.raw/` untracked), no published artifact carries them; the source zip is password-gated with the password PUBLIC in the upstream README (mechanical); A direct original MC options; 198 cases; corpus-OFF (eval-only). The landing resolves both constraints structurally: the FILE BYTES sha256-pin verified at fetch (the board's own pin), the plain-text ask carried as the LOCAL-ONLY rows discipline (`.raw/`-only rows, no tracked artifact carries text, artifacts aggregate-only, the per-row canary verification).
- **ChessBench — SCOREABLE, the heaviest build (LANDED 2026-11-13, [Bench 194](../.benchmarks/194_chessbench_suite_birth.md) — see the lease-closed fold below).** Dataset CC-BY 4.0 (lichess portion CC0), code Apache-2.0 (README fetched this session); source: the pinned `action_value_data.bag` (141 MB test bucket, sha256-pinned) + google-deepmind/searchless_chess @90ae0e6; B mechanical (all legal moves enumerated from source positions — the build lane needs a chess legal-move enumerator + the bagz reader; python-chess-class dep in the PYTHON oracle lane only, never a cargo dep); 5,000 seeded cases; tied-best answers accepted by the board's scorer (their `expected` holds one representative — the adapter carries the tie law). Corpus-OFF (train is 1.1 TB). The landing carries every piece: the GCS fetch at the verified file pin, the bagz reader + the recipe byte-exact, the freeze cap via the proven key format, the tie law as the SUITE metric (gold-side soft + the CHESS_MOVE_SUITES scorer arm), and the birth read ABOVE chance and floor with the tie law materially load-bearing.
- **MuSR — PARTIAL-AS-SHAPED (the BRIGHT class).** MIT, A direct original options (756 board requests), but the narratives run ~600-1,200 tokens vs the encoder serving posture's 512-token truncation (riir-infer-laya config.rs; the Bench-186 BRIGHT finding) — the lane would measure TRUNCATION, not the跨-story reasoning the board frames. Re-opens on a long-context encoder posture (rethink Research 014's rerank-tier vehicle, owner-gated booking) or an OWNER wire re-scope. Not claimed blind.
- **HLE — SCOREABLE, OWNER-GATED ACCESS.** MIT per dataset card; cais/hle @5a81a4c (Hub, GATED — accept-the-terms = an account credential act, the mammoth-hosted-key class); B mechanical original MC options only (text-only items, 501 in v4); corpus-OFF. Parked until the owner accepts the gate on our HF account (one line to the owner in the next sweep, never self-approved).

**Adapter queue (scoreable + uncontingent, cheapest-first):** ~~GSM8K~~ ✅ → ~~BBH~~ ✅ → ~~SATA-Bench~~ ✅ → ~~CLadder~~ ✅ → ~~CRUXEval~~ ✅ → ~~GPQA Diamond~~ ✅ → ~~ChessBench~~ ✅ — **THE QUEUE IS EMPTY: every scoreable-uncontingent R4a adapter LANDED (2026-11-13).** Blocked: MuSR (truncation-as-shaped), HLE (owner gate). Capture implications stay R4b (owner-gated amo booking; the quant-posture spot-check law per family rides it — the teacher-dependent lane is the slow one, the 060 text's own warning). WinoGrande + MMLU-Pro are NOT in this triage — they ride 059's arming.

**Lease closed:** zed-b7add734@amo (amo), 1794630584, was expires 2026-11-15T13:55:00+00:00 — the GSM8K adapter LANDED under it (2026-11-13; [Bench 188](../.benchmarks/188_gsm8k_suite_birth.md); suite §28 of the manifest): the fetch stanza (#26 — openai/gsm8k config=main split=test fetched WHOLE, 1,319 problems = the board's population, licence MIT at both hub surfaces probed at fetch), the **builder** (`build_gsm8k` — the TWO-track board-v3 shape: a 10-option + a 4-option question per problem = 2,638 questions, pooled chance 0.175; the option sets BUILT AT LOAD by the answer-groups-v1 port of the board's own published builder gsm8k_v3.py @ clone sha f5a6e4fd85fe — distinct-value gold groups, shifted 4-rings, per-question seeded shuffles, RE-SEATED on the house FNV fold (the board's sha256 ties + MT19937 shuffles not replicated; METHOD-identical, NOT byte-identical — disclosed), deterministic end to end, 6 fixture tests incl. the group laws + the dominating-value refusal), the registry row (corpus-optional, modelless_lane: false — see the correction below), manifest §28 + the licence-table row, and the birth read: **laya english acc 0.1706 (n 2,638) BELOW the modal floor 0.1785 — and the floor sits at the pooled chance 0.175: the suite is chance-hard BY CONSTRUCTION (the board's distinct-value anti-lucky-guess design) and a zero-shot encoder picking numeric answers with no working reads chance; skill ≈ 0 at birth, the infrastructure is the deliverable (the contractnli/finentity disclosure posture), the teacher side rides R4b (owner-gated).** Posture QUOTABLE (preflight PASSED, load 2.03–3.85; p50 17.0 ms). **THE CORRECTION the landing carries:** the triage row's initial "corpus-ON — the modelless lane plays" reading was WRONG — the options are case-specific NUMBERS and the per-question shuffle makes any position prior zero by construction, so the modelless lane is refused (the finentity/isarcasm_b posture) and NO train split is fetched; the triage row above is amended in place. **Queue after this: BBH → SATA-Bench → CLadder → CRUXEval → GPQA Diamond → ChessBench (blocked: MuSR truncation-as-shaped, HLE owner gate).**

**Claimed (BBH; closed — see the Lease closed row below):** zed-b7add734@amo (amo), 1794630584 — the BBH adapter (R4a queue #2): the GitHub-raw fetch lane for the 23 fixed-option task files at the board's pinned tree sha, the board's option-parse recipe as the builder, the census pins (5,507 built / 23 tasks / 4 malformed counted), the registry + manifest + one frozen read + bench record.
**Lease closed (CRUXEval):** zed-a833e55b@amo (amo), 1794583400, was expires 2026-11-15T15:23:20+00:00 — the CRUXEval adapter LANDED under it (2026-11-13; [Bench 192](../.benchmarks/192_cruxeval_suite_birth.md); suite §32): the fetch lane (`fetch_cruxeval` + `_cruxeval_rows`, stanza #30 — THREE files at the board's pinned sha `190faf1`: the source jsonl + the archived codellama-7b generations + the scored flags; **the model-generated wrong outputs are the distractors, no teacher run**), the transform ports the board's recipe BYTE-EXACT (adapters_selection.py::crux: value-equality dedup, max 10, the MT19937 shuffle — **python-native, NO re-seat, so our option order IS the board's** — the cleanest board comparability of the five knowledge adapters), 570 kept / 230 excluded-counted = the board's pin, the **builder** (`build_cruxeval` — ONE choice question per case, positional keys "1".."k" with the repr strings as values, the precomputed gold join, k-bounds + gold-bounds + string-type refusals, census pinned two-layer 570), the licence read at two GitHub surfaces (LICENSE "Copyright (c) 2023 Meta" + API spdx_id, MIT), the registry + manifest §32 rows, CORPUS-OFF at the census (eval-only snippets + archived model generations), and the birth read: **laya english acc 0.3860 (n 570) ABOVE the pooled chance 0.3697 (+0.019) and the modal floor 0.3684 — the BBH birth class; the triage's truncation question CLOSED for this suite at the birth census (inputs tiny: max 128 chars — a full-context read); far below the board leaders (0.5–0.8) — the gap rides R4b (owner-gated).** Posture QUOTABLE (preflight PASSED, load 3.86–3.66; p50 12 ms); det ✓ n=10. **Queue after this: GPQA Diamond → ChessBench (blocked: MuSR truncation-as-shaped, HLE owner gate).**
**Lease closed (CLadder):** zed-a833e55b@amo (amo), 1794582643, was expires 2026-11-15T15:10:43+00:00 — the CLadder adapter LANDED under it (2026-11-13; [Bench 191](../.benchmarks/191_cladder_suite_birth.md); suite §31; the claim's "board row 41" typo corrected here — CLadder is board ROW 44, VAST is 41): the fetch lane (`fetch_cladder` + `_cladder_rows`, stanza #29 — the zip at the board's pinned sha `3d2d116`, and the transform ports the board's TWO board-exact steps: the normalize prompt recipe + the FREEZE CASE_CAP selection — 5,000 of the 10,112-question balanced file by sha256-priority over the row ids, verified id-for-id at fetch, so OUR population IS the board's, byte-exact; the meta groundtruth/estimand columns never reach the envelope), the **builder** (`build_cladder` — ONE choice question per case, the fixed binary set [yes, no] in the board's own order (gold yes→0, no→1), qid q1, state EMPTY (the board's own shape — the prompt IS the instructions), census pinned two-layer 5,000), the licence read at two GitHub surfaces (LICENSE "Copyright (c) 2023 CausalNLP" + API spdx_id, MIT), the registry + manifest §31 rows, **the corpus census resolving the triage's "possible corpus-ON" to OFF at birth** (the zip carries seven EVAL variants + models + README — no train split anywhere), and the birth read: **laya english acc 0.5346 (n 5,000) ABOVE the majority floor 0.501 and the board chance 0.5 — skill +0.067, the knowledge rung's first real skill read at birth (BBH +0.030; GSM8K ~0; SATA negative); ECE 0.2327 at mean confidence 0.767 (overconfident — the calibration lane's work); far below the board leaders (0.6–0.9) — the gap rides R4b (owner-gated).** Posture QUOTABLE (preflight PASSED, load 4.61–4.22; p50 12 ms); det ✓ n=10. En-route: two fixture-test bugs caught before landing (a cap-0 census fire + an expected-substring mismatch). **Queue after this: CRUXEval → GPQA Diamond → ChessBench (blocked: MuSR truncation-as-shaped, HLE owner gate).**
**Lease closed (SATA):** zed-a833e55b@amo (amo), 1794580593, was expires 2026-11-15T14:36:33+00:00 — the SATA-Bench adapter LANDED under it (2026-11-13; [Bench 190](../.benchmarks/190_sata_suite_birth.md); suite §30): the fetch lane (`fetch_sata` + `_sata_rows`, stanza #28 — the single jsonl at the board's pinned sha `371dd0c`, 1,650 rows = the board's population, 0 failed requests; **the legacy answer/symbol columns never land on disk** — the board's gold_rule names them a different permutation, a trap dropped at the transform), the **builder** (`build_sata` — select-all → independent binary yes/no questions on the board's own wire: criteria `{"no","yes"}` verbatim, per-source-index seeded shuffle RE-SEATED on the house fold — the case-exact metric is permutation-invariant, so the shuffle is provenance fidelity, not score-bearing; census pinned two-layer 1,650 cases / 15,517 questions), the **case-exact arming** (`CASE_EXACT_SUITES` += sata), the licence read at two GitHub surfaces (LICENSE "Copyright (c) 2025 sata-bench" + API spdx_id, MIT), the registry + manifest §30 rows, and the birth read: **case exact 10/1,650 = 0.0061 BELOW the chance 0.0131290 (board pin 0.0131, Δ 0.2%); per-question acc 0.4538 < majority 0.6166 < modal floor 0.6117 — the floor disclosure (the home_appliance posture): the encoder over-says yes (0.807 mean confidence on a 61.7%-no population) and the all-exact bar compounds it; the 10 exact cases + det ✓ prove the wire join end to end; teacher side rides R4b (owner-gated).** Posture QUOTABLE (preflight PASSED, load 4.89–3.02; p50 153 ms); run from an isolated worktree at the claim sha (the sibling issue-117 lane was mid-flight in the shared tree). En-route repair: the claim-lease lane's blind spots (114's GSM8K/BBH malformed claim lines folded into their closed rows; 117's ms-epoch/Z-ISO routing claim normalized + folded; zed-02f4db55@amo's live claim reshaped verbatim). **Queue after this: CLadder → CRUXEval → GPQA Diamond → ChessBench (blocked: MuSR truncation-as-shaped, HLE owner gate).**
**Lease closed (BBH):** zed-b7add734@amo (amo), 1794630584 — the BBH adapter LANDED under it (2026-11-13; [Bench 189](../.benchmarks/189_bbh_suite_birth.md); suite §29): the fetch lane (`fetch_bbh` + the `_bbh_examples` transform that VERIFIES the BIG-bench canary GUID line per file — the never-train law's belt-and-braces; the FOUR FREE-FORM tasks never fetched, the board's own cut taken at fetch so the excluded rows never land on disk), the builder (the board's option-parse recipe verbatim: the three UNLISTED fixed sets — block-carrying input there refuses loud — the DASH identity tasks, and the LETTER tasks with the consecutive-letters assert; state = the input text VERBATIM; **5,507 built of 5,511 fetched — the board's four malformed skips counted, all three census numbers pinned loud: 5,507 / 23 tasks / exactly 4**), the registry row (corpus-optional, modelless_lane: false — no train split, the canary, and the mixed-shape key union), manifest §29 + the licence-table row (**MIT at two GitHub surfaces at the pin** — LICENSE text + API spdx_id, both read 2026-11-13; the hub-side probe does not apply to a GitHub-repo source), and the birth read: **laya english acc 0.3397 (n 5,507; ECE 0.2581; p50 13.0 ms; det ✓) ABOVE the modal floor 0.3223 AND above the board chance 0.3101 — real, small, input-dependent signal (skill +0.030 over both), unlike GSM8K's chance-hard read; far below the board leaders (0.5–0.9) — the gap is R4b's (owner-gated).** Posture QUOTABLE (preflight PASSED, load 3.26–2.77). Option order within a case is the source file's own published order (the board preserved it too) so BBH rows are DIRECTLY board-comparable — no re-seated shuffle, unlike gsm8k. 5 fixture tests (the three shapes + the counted skip + the letter refusal). **Queue after this: SATA-Bench → CLadder → CRUXEval → GPQA Diamond → ChessBench (blocked: MuSR truncation-as-shaped, HLE owner gate).**
