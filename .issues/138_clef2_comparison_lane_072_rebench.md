# Issue 138 — clef-2 comparison lane: the 072 re-bench harness (T2b/T3 execution arm)

> **Status:** OPEN — filed 2026-12-12 from riir-rethink `.issues/072` (the clef-2 rival re-bench lane; reflex owns the harness file — this issue is that file's work order, never edited from rethink). T1/T1b/T2a are DONE rethink-side (`.research/031`: hosted-lane ToS verdict PERMITTED; sample + spend ceiling pre-registered in rethink `.benchmarks/117`). Routed to this lane 2026-12-12 (rethink route `01a2698b`, holder report `01a2698f`) — no reflex lane held it.
**Claimed:** riir-rethink@amo ([M] riir-rethink lane), 1797067751, expires 2026-12-14T09:29:11+00:00

## Why

Cloudflare shipped `@cf/cloudflare/clef-2` (2026-12-11): same System One wire as clef (migration "is a model-id change" per the vendor), same price ($0.24/M input, no output charge), self-reported table claims large gains exactly on our bar suites (BANKING77 96.0, CLINC150+OOS 99.0, When2Call 96.7, BFCL 99.4, API-Bank 94.9 — LABELED self-reported, never comparable). rethink's beat bar (pre-registered) needs a **measured, same-panel, same-edition** clef-2 row paired against our lanes, plus latency + cost columns on both sides. The existing clef lane (`src/lanes/clef.rs`, plan 011) is the adapter this lane extends — never a fork.

## Preconditions (DONE elsewhere — inputs this lane consumes)

- **ToS: benchmarking PERMITTED** — rethink `.research/031` §ToS (Self-Serve §2.2.2 + SST Workers AI section read 2026-12-12). Two contractual disclosure duties flow INTO the run records: (i) any disclosure carries replicability info — edition + corpus sha + model id/selector + harness + sampling method + spend cap (the hosted arm has NO content revision pin — model id + response DATE per batch is the pin; §2.2.2(i) is met by the full harness description); (ii) reciprocity (noted, no action).
- **The FIXED spot-check sample is PINNED** — rethink `.benchmarks/117` §1: 80 rows = 16/suite × {banking77, clinc150, when2call, bfcl, api_bank}, fnv1a64(identity) ascending from the reflex mirror's own test shards (per-suite source digests + sample BLAKE3 `3934db74…` pinned there). The sample lives in THIS repo's datasets — the adapter reads the same files the T3 our-stack lanes read (same-source pairing).
- **Spend ceiling $10.00 absolute** — rethink `.benchmarks/117` §2: the harness computes projected spend from its token census BEFORE the first hosted call and refuses above the ceiling; `CLEF_ALLOW_UNCAPPED=1` must NOT bypass this lane's ceiling (the existing uncapped env is the OLD lane's; this lane pins its own check).
- **The lossless BF16 reference row** (round-2 rider) — queued rethink-side (bmo download job `01a2698e-bc15`, run queued behind i705/i932); the Q8 arm's per-family retention gates read against it. This lane's hosted+Q8 rows quote only what the sample covers, labeled as such.

## Scope

- [ ] **T1 — clef-2 lane extension** (extend `src/lanes/clef.rs`, never fork): `CLEF_MODEL=clef-2` joins the selector set (model id `@cf/cloudflare/clef-2`, required `model` selector `"clef-2"`, pattern `^\s*clef-2\s*$`); the response DATE recorded per call batch (the hosted-model silent-change pin — batch header carries `clef-2 @ <date>`); the schema deltas verified against the captured wire fixture (64 questions max, answers keyed by qid, `noul`/`choice`/`score` types unchanged per the vendor changelog — T2a's paper PASS gets its runtime confirmation on the first real call). No pre-softmax access exists on the hosted lane — the lane consumes probabilities/confidences only, labeled schema-derived.
- [ ] **T2 — wire fixture refresh** (plan 011 A2.5 class): one real captured clef-2 request/response pair, token redacted, BLAKE3-pinned into the fixtures — the strict-read posture above stays (missing qid / missing distribution / foreign shape = loud error).
- [ ] **T3 — token census + spend projection**: projected input tokens for the planned hosted run (the JDI public-panel subset this lane serves + the 80-row sample), computed BEFORE the first call, printed + pinned in the run record; refuses above the $10 ceiling (rethink `.benchmarks/117` §2).
- [ ] **T4 — the measured hosted row** (rethink 072 T2b's hosted arm): clef-2 over the panel subset + the 80-row sample, same edition (decision-index-0.3), hash-ordered caps per the standing sampling law; latency + cost columns recorded per row (the product-pitch column rethink 072 T3 requires); response DATE pinned per batch; run record lands in rethink `.benchmarks/118+` (allocated at run time) with box state per the preflight law.
- [ ] **T5 — the Q8 local arm + retention gates** (rethink 072 T2b's local arm; ONLY after the BF16 reference row lands — queued on bmo): the pinned Q8 posture over the 80-row sample, per-suite retention vs the BF16 reference (per-family, conditional — the lossy-surface rule; never pooled), `iogpu.wired_limit_mb` in the record; a per-suite retention FAIL demotes that suite's local row to no-quote.
- [ ] **T6 — the memorization probe evidence** (rethink 072 T2b's probe — the T4 contamination gate consumes it): perturbed slice (paraphrased + held-out rows, hash-ordered) over the sample suites, clef-2's drop reported per suite. Grammar-not-answers binds: no test rows into any corpus/training at any proportion; the probe is measurement-only.
- [ ] **T7 — the paired our-stack re-score inputs** (rethink 072 T3): our lanes (A0, ENC, cascade, incumbent hybrid) over the SAME panel rows, same edition — the third both-served-rows table + per-row zeros-included headline; latency/cost recorded on BOTH sides.
- [ ] **T8 — disclosure duty check** (the §2.2.2(i) obligation): before any published row, the record carries edition + corpus sha + model id/selector + response DATE + harness + sampling method + spend — the replicability pin, now contractual.

## Boundary

- Reflex owns this file and the adapter; rethink stays the seat (bars, verdicts, site). Numbers flow rethink-ward via the run records; no rethink-side edit of reflex code, no reflex-side edit of rethink bars.
- The no-sidecar repo law holds: the hosted lane still rides the operator-run loopback TLS forwarder (`CLEF_SERVE_URL`, std-only plaintext HTTP) — direct HTTPS stays the owner-gated boundary change NOT taken.
- No new deps (the lane is std-only like its siblings).

## Non-goals

- No training/capture on this lane (rethink 072 T4's capture gate is evidence-gated and structurally blocked on the hosted lane — no pre-softmax access; an open-weights capture, if T4 ever opens it, is its own lane).
- No Q4/other quant postures (the round-2 rider pinned Q8-class only).
- No board submission (hard owner-gated; prep-only forever until the owner act).

Session: filed by zed-992f4c41@amo (katgpt-rs-ec lane), epoch 1797065345, 2026-12-12.
