# Issue 137 — parallel guard port (plan-663 fleet rollout)

**Status:** OPEN — in progress (parallel-guard fleet port; cheap validation COMPLETE, the one-lane end-to-end + first full-gate balance are QUIET-BOX-ONLY — see the ⏳ row)
**Lease closed:** zed-212f6d25@m3, 1795976483, was expires 2026-12-02T01:00:00+00:00 — m3 offline, holder dark past expiry, zero port commits landed (lint sweep found the expired line 2026-12-02T01:37Z; folded on takeover)
**Lease closed:** zed-3f0b96e8@4090, 1796175465, was expires 2026-12-04T02:00:00+00:00 — expired DISCHARGED-PARTIAL (port + cheap validation landed under the lease; the one-lane cargo e2e lapsed — folded 2026-12-04 on takeover)
**Claimed:** katgpt-rs-13@m3, 1796387981, expires 2026-12-05T12:39:41Z

riir-ai plan 663 (`.plans/663_parallel_guard_driver.md`) ported seal-remake's
parallel guard-lane shape (sprint!023_guard_serial; measured 3429 s parallel
vs ~3 h serial on the same gate shape): the serial
`scripts/ci_feature_guard.sh` grows `--layers <ids>` selection (VALID_LAYERS
+ `if want_layer "<id>"` wrappers on every layer block + per-layer `⏱` lines
+ `SELECTED PASS COMPLETE` + the `GUARD REDS:` exit trap — fail-fast law
unchanged), and `scripts/guard_parallel.sh` drives N concurrent lanes (each
`CARGO_TARGET_DIR=<own dir> ci_feature_guard.sh --layers <group>`, APFS-CoW
warm-base clones, lane teardown at close) with any wall-clock rows running
ALONE afterwards. Landed so far: riir-ai `9d3b6e2d1` · riir-chain
`1a545d00` · riir-kat `ae1f4d5` — those commits are the template (guard
wrapper + driver + AGENTS.md routing row, three files per repo).
Owner ask 2026-11-29: "do it parallel all shit" — the whole fleet.

## Shape notes (this repo)

Guard is 117 lines with `== [N/M] <label> ==` markers — the easiest variant: regex `^echo "== \[(N/M)\]` → ids. The G2 latency bench (`decision_set_goat`) is a BENCH, not a guard row — if any guard row asserts wall clock, census it into EXCLUSIVE_LAYERS; else the exclusive lane stays empty.

## Tasks

- [x] read the landed siblings' diffs first (three files each: guard wrapper, driver, AGENTS.md routing row) — note: the riir-train drivers carry the i723 Windows-port fixes (clone ladder `cp -cR` → reflink=auto → plain cp, hardlinks excluded; `uptime`-absent degrade) — the reflex port carries them FROM BIRTH (`782db3767`)
- [x] port the machinery (banner regex `^echo "== \[(N/M)\]`; every banner byte-identical; label-uniqueness N/A — ids are 1..11; full/quick positional kept backward-compatible)
- [x] port the driver (EXCLUSIVE_LAYERS="6" — the wall-clock census: the G2 bench asserts a p99 bar; GROUPING-LAW census: NONE; sibling barrier names katgpt-rs/riir-infer/riir-reflexer; 20 GiB floor + teardown ride the template; DEFAULT_GROUPS="1|2|3,5|4,7|8,9,10,11" v1 FIRST BALANCE)
- [x] validate cheap (bash -n ×2; guard `--layers 99` + unknown-arg refusals rc 2; driver `--dry-run` plan/coverage/subset + `--layers 99`/`--groups 1|99` refusals rc 2; real text-only layer `--layers 9` PASS with ⏱ + SELECTED PASS COMPLETE; REAL RED proved on layer 8 — jq absent on this box, fail-fast fired, GUARD REDS named 8, rc 1 — the exact line the driver's lane_reds reads back; `quick --layers 8` positional compat OK). ⏳ one-lane end-to-end compile + the first full-gate balance: QUIET-BOX-ONLY (post-campaign; this box runs the i723 riir-train campaign until ~05:00Z 2026-12-02) — rebalance DEFAULT_GROUPS from the ⏱ table it prints
- [x] AGENTS.md routing row (fleet wording per the siblings; GROUPING LAW = none yet)

## Expected gain

MEDIUM — three clippy postures + the gate suite per landing.

## Notes (2026-12-02 port session)

- The layer-8 self-test RED on the 4090 is a BOX TOOLING GAP (jq absent — "the gold join needs jq — sync data from a jq host"), not a port defect: the layer runs `fetch_datasets.sh --self-test` unchanged. Guard REDS naming + fail-fast + rc 1 all exercised by it — the canary the validation plan wanted, for free.
- Guard quick-mode contract preserved: layers 6/7 skip silently in quick (the [n/11] numbering is the partial signal); with `--layers`, unselected layers print `·· skip layer N` lines (new, honest) and the final line is `SELECTED PASS COMPLETE (layers: …)` — the driver greps the prefix, the appended `skipped:` disclosure rides it.
- Whole-gate + selected postures byte-tested where cheap; the PARTIAL/full final lines unchanged for the unselected path.
