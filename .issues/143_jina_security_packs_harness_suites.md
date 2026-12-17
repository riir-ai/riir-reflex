# Issue 143 — jina security-questions packs as harness suites (+ threshold-only baseline arm)

**Status:** OPEN — filed 2026-12-16 from `../riir-rethink/.research/032_jina_decision_v1_rival_distill.md` §7 (owner-ask research lane; two-advocate panel top-1 modelless action). Unclaimed.
**Claimed:** zed-99b0b705@amo, 1797493286, expires 2026-12-19T07:41:26+00:00

## Why

The decision family has NO guardrail/command-safety/exfiltration evaluation surface — the harness carries `prompt_injections` only. jina's `github.com/jina-ai/security-questions` (Apache-2.0 for questions/schemas/scripts; answer-set rows MIT/Apache-2.0/CC-BY-4.0, per-row recorded) ships 33 closed questions / 8 packs (direct-injection, indirect-injection, tool-guardrails, command-safety, secret-exfiltration, malicious-skills, policy-refusal, security-triage) / 25 answer sets with **507 labelled rows** / MITRE ATLAS 2026.11 + OWASP mappings pinned by ID — and `packs/<pack>.json` are API-ready `{"questions"}` objects **in decision_wire's exact `choice`/`noul`/`score` shape** (zero question-semantics translation; a loader only). Agent guardrails are exactly the closed decisions the ESC think-leg consumes; jina's own mixture (33.6% security + 21.3% failure-mode) is the domain where abstention-first is the honest architecture.

⛔ **Scope fence (rethink beat law 9):** NO jina-comparison framing anywhere in this issue. The packs are APACHE-2.0 DATA scored by OUR lanes; any "our lanes vs jina-decision-v1" read is a separate law-9-gated lane (jina ≈ #55 of 384 on the live board — deferred). Baselines recorded in their repo (`baselines/jina-decision-v1.json`) are THEIR model's rows — usable only as context, never as a comparison bar for us.

## Tasks

- [ ] **T1 — fetch lane + pin.** Script (reuse the fetch_datasets.sh pattern) pulling the 8 packs + answer sets + index.json from a PINNED COMMIT SHA (their Releases list was EMPTY at the 2026-12-16 fetch and a weekly job pushes to `main` — never track `main`); blake3 digests into the dataset manifest; Apache-2.0 attribution row (+ per-row source licences already recorded in their answer sets). The question-set is small (33) — vendor the JSON into `datasets/` like the other suites rather than re-fetching at test time.
- [ ] **T2 — SUITES registry rows.** 8 rows in `harness/runner.rs`'s SUITES (the `prompt_injections` row is the pattern: noul packs map to the NoulPair student universe; `choice` packs (malicious-skills dominant-technique, command-safety risk-category) are label-pick suites; the `score` pack (security-triage severity, 0–4/0–10-ish levels) needs an ordinal metric — see T4 dependency). `state_format` matters: `object` questions require the JSON object shape their `state_format` names — a probability does not transfer across a different state layout (their contract law).
- [ ] **T3 — threshold-only baseline arm.** Their thresholds (`noul trigger_min 0.80 / clear_max 0.20`, between = typed ABSTAIN; `choice min_confidence 0.50`; score unthresholded) define a DETERMINISTIC MODEL-FREE policy over any confidence signal — the security analog of the conformal-naive floor (Report-the-Floor discipline): a lane claiming a security win must beat this policy on the same rows. Codify their honesty line beside it: "confidence is not the probability that the answer is correct".
- [ ] **T4 — ordinal expected-level-distance metric.** Score packs return fractional expected levels; add the expected-|level−gold| metric (+ its Brier analog) as harness metric rows (golden-pinned; deterministic). Unblocks T2's triage pack; also useful to existing ordinal surfaces (sst5).
- [ ] **T5 — ESC worthiness fit per pack.** Fit the cascade-worthiness margin on the packs' cal slices (the `--gate-fit-selection` posture) — security is the natural ESC consumer (cheap gate answers, hard rows escalate). The typed-indeterminate middle (their 0.2–0.8 band = neither trigger nor clear) maps to hold/escalate, never a guess — record whether the ESC latch carries that state or abstains it.
- [ ] **T6 — perm-probe standing rider.** jina's repo concedes option-order sensitivity on their live endpoint; `--perm-probe` (Issue 077/Bench 128) is our invariance test. Add the packs as perm-probe regression rows (gate median ≤ 2 pt; modelless control red refuses) — and note the generalization: perm-probe is the standing falsifier for ANY trained decision-model row we ever measure, jina included.
- [ ] **T7 — gates.** A0 identity pin (arena == run() == published row on the new suites) · per-pack floor rows in test_gate.sh (count floors, downward-firing) · G3: feature/unarmed builds byte-identical · answer sets as separability fixtures only (their words: "not universal threshold calibrators" — never calibrate thresholds on them).

## Gate record (pre-registered)

G1: per-pack ECE/Brier of the served seat vs uncalibrated AND vs the T3 threshold-only policy (paired, one frozen read). G2: in-process latency unchanged (suites are offline). G3: byte-identity unarmed. G4: no new allocs in the metric path. Proof path exists end to end (data is public + Apache-2.0; the SUITES machinery is the prompt_injections pattern).

## Provenance

`../riir-rethink/.research/032_jina_decision_v1_rival_distill.md` §7 (fetch log + licence + board deferral) · No-GD advocate session `d39f1e44` (top-1 action; verified the SUITES registry shape + NoulPair universe) · reflex `.issues/.highwater` 142 → 143 bump rides this allocation.
