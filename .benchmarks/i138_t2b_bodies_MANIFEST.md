# i138 T2b bodies — the ONE construction for the three consumers

**Status:** RECORD — exported 2026-12-12 by `examples/export_i072_bodies.rs`
(the construction-identity export seam, issue 138 T5 prep; the holder's
coordination ask answered — rethink issue 072 T2b).

## The artifact

- **File:** `.benchmarks/i138_t2b_bodies.jsonl` — 80 lines, one SystemOne
  REQUEST body per sample row, **line order = the sample's `rows` array
  order** (rethink `.benchmarks/i072_bf16_sample.json`, 16/suite ×
  banking77/clinc150/when2call/bfcl/api_bank, fnv1a64-selected).
- **Digests:** blake3 `8441b04cb3efb219e8bd48363fb0f50b55cd4916ae1157e7452d3155c0fa7536`
  · sha256 `ee97d3af661852dfda1f2726171c0882a654a6e265d57262946e936a9af3ed9f`
  · 281,171 bytes.
- **Shape:** `{state, questions}` per line — NO hosted `model` field (the
  clef-2 hosted lane adds `model:"clef-2"` at send time, `build_body_for`;
  the hosted wire body = exported body + that one field). The open-weights
  consumers (BF16 reference, Q8 arm) pass each line VERBATIM to the
  vendor's `systemone()`.

## Construction identity (why the three reads are apples-to-apples)

- Rows load through `runner::load_rows` — the harness's OWN page walk
  (sorted `{split}-*.json` concat, comma-list eval splits), never a
  re-implementation.
- Data homes + eval splits resolve through `runner::eval_spec` (the SUITES
  table itself; bfcl's six-split union and api_bank's `test_lv1,test_lv2`
  are the table's values, not copies).
- Cases build through the suite's own builder at `max_rows = 0` (full disk
  populations — the option universes are disk-wide, so a capped T4 slice
  builds the SAME per-row bodies): banking77 3076 · clinc150 5500 ·
  when2call 3652 · bfcl 3029 · api_bank 444 (the census pin, exact).
- Each sample row addresses its raw page row by (shard, page-envelope
  `row_idx`) and matches its built case by CONTENT (the builders embed the
  row's fields verbatim in `case.state`); any unmatched row REFUSES the
  export loud. 80/80 matched on the first pass.

## Consumers

| lane | input | note |
|---|---|---|
| BF16 reference (bmo, exclusive) | this file verbatim | rethink `scripts/i072_bf16_reference_run.py --bodies` — device mps pinned LOUD |
| T5 Q8 local arm | this file verbatim | per-family retention vs the BF16 reference (round-2 rider) |
| T4 hosted row (harness `--clef`, `CLEF_MODEL=clef-2`) | built at run time | parity = `export_i072_bodies -- --verify` against this file byte-identical (mode proven); run it in the T4 window |

## Reproduce / verify

```sh
cargo run --release --example export_i072_bodies -- \
  --sample ../riir-rethink/.benchmarks/i072_bf16_sample.json \
  --datasets .raw/datasets --out .benchmarks/i138_t2b_bodies.jsonl
# byte-identical rebuild proven twice (same blake3); the --verify mode
# exits non-zero on any drift.
```
