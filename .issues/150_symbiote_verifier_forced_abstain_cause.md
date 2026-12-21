# Issue 150: VerifierRefused — a reserved AbstainCause key fed by deterministic checker certificates

**Status:** OPEN — claimed (fusion idea, novelty TBD; delegated verdict AGREE round 2, session `747e0b07-d8f1-4b5e-9425-856b0491cd43`; filed from katgpt-rs `.research/721_SymbioteAI_Cortex_Living_Modular_Network.md`)
**Claimed:** zed-e7d3aacc@m3, 1797880998, expires 2026-12-23T20:00:00+00:00

**Provenance:** SymbioteAI v3.0 / CORTEX Paper XII Proof 9 ("Organ 18 Metacognitive Self-Awareness"): abstention driven by HARD DETERMINISTIC VERIFIER OVERRIDES (UNSAT certificate / sandbox `EXEC_FAIL`) fused with learned signals — reported AUROC 0.9006 on n=455 held-out BBH, 100% honest abstention on n=120 UNSAT traps vs 47.5% baseline (source numbers self-authored; the MECHANISM is the adopt, never the magnitudes).

## The delta (signal-diff vs our abstention)

reflex `AbstainCause { Answered, ScoreGate, DistanceGate, GrammarInvalid, DensityGate }` (`src/engine.rs:958`, Issue-060 closed taxonomy, `#[repr(u8)]`, `Copy`) — every cause is distributional/grammatical. NO cause consumes a deterministic checker's verdict; `CorpusDistanceGate` and the conformal floor (Report-the-Floor) are distributional. Where a lane HAS ground truth, a certificate is the strongest abstention cause available: causal, not distributional — a checker-rejected input cannot be bluffed past.

## The wire posture (Issue-060 law)

- `VerifierRefused` = an APPENDED RESERVED KEY in the closed taxonomy: **no payload on the variant** (a `{kind}` payload would break `Copy`/`repr(u8)` and the per-cause dump shares), stable `as_str`, emitter feature-gated (e.g. `verifier_abstain`), unarmed builds carry it as the reserved sixth key with unchanged wire shape — the exact `GrammarInvalid`/`DensityGate` reserved-key posture ("fixed wire shape across feature postures").
- The verifier KIND lives in a side field of the harness results / a separate verifier-kind enum — never the wire variant.

## Where the verifier lives (the open design question — answer before any wiring)

reflex game heads serve BLAKE3-pinned fixtures (`TETRIS/LANES/FLAPPY_FIXTURE_FILE`, `src/game_heads.rs:68-82`) that are MINT INPUTS — never compiled into the serve binary — so a serve-time deterministic verifier is NOT free. Two postures:

- **(a) pinned oracle check at serve time** — a new dependency on the katgpt-rs-side oracle generator (`tetris_oracle_v3`); check BOUNDARY.md before any dep moves;
- **(b) fixture-membership / legality certificate as the verifier** — the head fit's answer is checked against the pinned fixture's legal-move set at serve time; no new dep, weaker but real.

Off-grammar input already falls through to the abstaining engine (`src/game_heads.rs:51-53` — "return None and the request falls through to the cosine engine, which abstains off-corpus"; test `the_wire_serves_the_head_and_abstains_off_grammar`, `tests/game_heads_serve.rs:335`). There is NO existing `GrammarInvalid` arm in game_heads — this issue EXTENDS the existing fall-through from "off-grammar" to "checker-rejected".

## Consumers

Arena game heads first (option (b)); exec-verifiable harness suites second. ESC grammar consumption noted: instinct `EscalateSpec` (`arsenal.rs:134`) could route verifier-RED events; rethink's ESC is exact/stationary — certificates are exact per-decision inputs, safe there (no dynamics signal proposed; the stationary-surface discipline holds by construction).

## Bars (pre-registered)

On a checker-equipped lane: honest abstention on impossible/UNSAT-class inputs ≥ the no-verifier baseline; answered precision 100% (never a bluffed wrong answer past a certificate); wire shape unchanged when the feature is unarmed (byte-identical responses).

**Filed from:** katgpt-rs `.research/721`. Session: zed@m3, 2026-12-20.
