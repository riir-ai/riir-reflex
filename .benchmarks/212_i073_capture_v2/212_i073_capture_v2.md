# Bench 212 — i073 capture v2: the frozen Bench-195 capture gains the per-question gate-distance axis (massive_intent_en @ ρ 0.60, amo)

**Status:** DONE 2026-12-17 (zed-f46611ca@amo) — the v2 capture ran at the exact Bench-195 posture, the
six shared fields reproduced the frozen artifact **byte-for-byte on all 200 rows**, and every row now
carries `gate_distance`. riir-rethink Issue 073 T4's capture-v2 lane is COMPLETE; the T4 battery may
read the axis off the pinned artifact (code `See reflex develop`, commit this landing).

## Why (the scope finding this executes)

The frozen Bench-195 capture (blake3 `98697077c3a0…`) carried `gate_fired` (binary) but NO gate
score per question — under `--gate-distance-only` the fused gate runs on the corpus-distance axis
alone, so the veto battery's gate-dependent families ("gate retuning alone", "n-grams + gate",
"restricted fusion") were UNEVALUABLE on it. v2 threads the per-question corpus-distance abstain
confidence through the capture: engine observational read → `Eval.distances` →
`CalGateRecords.distance` → triples' `gate_distance`. (The axis rides `CalGateRecords` — the
capture's actual carrier — not `ModellessQuestions` as the scope finding guessed from memory; the
code path is the authority.)

## What ran

The Bench-195 record's exact flags, new binary at this landing's code:

```
LAYA_DEVICE=metal ./target/release/harness \
  --datasets-dir .raw/datasets_t20k --suites massive_intent_en \
  --nb-select --oc-select --ridge-select \
  --cascade --cascade-worthiness --cascade-worthiness-margin 0.05 \
  --gate-fit-selection --gate-distance-only --gate-rho 0.60 \
  --esc-capture .benchmarks/212_i073_capture_v2/capture --out .benchmarks/212_i073_capture_v2/run
```

- 2026-12-17T13:17:14Z → 13:18:05Z (~51 s wall), release profile, `laya-riir-metal`.
- Box state: load 6.04 (start) / 5.77 (end), AC power; the harness's own mid-run load watch
  (sprint!136) HELD (window 49.9 s, max 5.81). **No latency numbers are quoted from this run** —
  the run is a determinism/pinning run, and amo carried concurrent managed jobs.
- Slice integrity (TABLES.md): `test 300 (fnv1a64-328f111f90d7a0c1) · cal 200 (fnv1a64-74b76416cdd836d5) ·
  pool 11314 (fnv1a64-fb5a4f0d9147dc0d)` — **identical to the frozen record's digests**: same
  datasets, same splits, same corpus pool.

## The reproduction verdict (the lane's purpose)

`examples/esc_capture_repro <frozen> <fresh>` (landed with this bench; exit 1 on drift):

```
REPRO OK: 200 rows byte-identical on all six shared fields;
gate_distance present and finite on every fresh row
```

- Frozen triples blake3 re-verified ON DISK: `98697077c3a096bf203f389bfde1fa94ac0929a2f5f7e954eb35f4babf6f566a`
  — the exact i073 T1 pin. The frozen artifact was never touched.
- v2 triples blake3: `c8b2fc1c102a393feb6b996f002b76985355065e285dfcbb2bccde2c0b1bb690`
  (captured_ids `3a1011247dba072f…`, byte-identical to the frozen ids file — `diff` clean).
- All three summary lanes read identical to the frozen record: modelless acc 0.7800 ·
  cascade 0.7233 · esc 57.7% / 173 escalated; stats JSON byte-equal in every field
  (gate_fired 117 · disagreements 68 · think_wins 35 · cheap_wins 18 · armed true ·
  probe_delta 0.14529914529914523 · n 117).

**Read: the observational axis threading provably changed no decision — same frozen read + scores.
The v2 artifact is pin-legal.**

## The axis (what the battery reads)

| check | value |
|---|---|
| `gate_distance` range (200 rows) | 0.309860 … 0.951253 |
| fired rows (117) max | 0.640679 |
| quiet rows (83) min | 0.643066 |
| separation | clean — fired max < quiet min (the fitted ρ0.60 threshold sits in the gap) |
| means | fired 0.5184 · quiet 0.7691 |

The recomputed axis mirrors the gate's own decision on all 200 rows (the engine's short-circuit
skips the distance read on score-declined rows; the recompute is unconditional upstream — under
`--gate-distance-only` the score axis is disabled at threshold 0.0, so the postures coincide here).
Identity is pinned by `engine::tests::question_distance_confidence_reproduces_the_gate_arm`:
`DistanceGate` cause ⇒ conf < threshold, `Answered` ⇒ ≥ threshold, determinism bit-identical.

## Machinery (all in this landing's commit)

- `engine::question_distance_confidence(&req, qi, domain)` — the observational read: re-embeds the
  exact context bytes `decide_with` embedded (state + `\n` + prompt [+ `\n` + criteria], plain
  posture) and reads the domain gate. Never on the serve path; one hash-fold + max-dot per question
  in the harness lane only.
- `Eval.distances` (computed in `eval_engine` beside the Issue-060 causes capture) →
  `CalGateRecords.distance` → `EscTriple.gate_distance` (shape-validated fail-loud — an absent
  axis refuses the capture, never silent nulls).
- `tests`: engine identity gate (above) + `distance_shape_drift_refuses_loud` + the triples
  carry-axis assertion; lib suite 827 passed / 0 failed; clippy `-D warnings` clean at default AND
  `laya-riir-metal`.

## Artifacts

| file | what |
|---|---|
| `capture/triples.jsonl` (200 rows, blake3 `c8b2fc1c…`) | v1's six fields + `gate_distance` — **the v2 pinned artifact the T4 battery reads** |
| `capture/captured_ids.txt` (blake3 `3a101124…`) | identical to the frozen file (disjointness input unchanged) |
| `capture/esc_capture_stats.json` | byte-equal to the frozen stats in every field |
| `run/TABLES.md` + `run/results.json` | the harness record (slice digests matching Bench 195) |
| `.benchmarks/195_issue117_esc_capture_massive_run/` | UNTOUCHED — the frozen v1 capture + its bench record stand as-is |

## Next (riir-rethink Issue 073)

- **T4 battery** — the five-family comparison may now BUILD and CAL-SIDE validate every family
  (the axis is on the artifact); the ONE test read still covers all families together (the
  one-frozen-read law; the T4 freeze — test binds to the 300-step checkpoint `78ac44e4…` — stands).
- The veto pin chain gains one pin: the v2 triples blake3 `c8b2fc1c…` (the scorer's artifact pin
  moves from `98697077…` to this, per the artifact-pin law's mismatch-disables semantics).
