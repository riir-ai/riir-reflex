# Issue 149 — sensenaova/teacher prose lanes: containment tie-break for hierarchical option keys (i074 G1 finding)

**Status:** OPEN — filed 2026-12-20 (zed-74128e15@m3) from the i074 G1 cell's first real 500-case attempt (rethink `.issues/074`, booking row 6): the Muse-Glimmer Q4_K_M read over banking77 died at **case 3** on a parser limitation, not a model failure.

## The finding

`text_key_scan` (`src/lanes/sensenova.rs`, the shared whole-key scan for choice/score keys) collects every key bounded by non-key chars in the content and refuses on ≥2 hits. banking77's option keys are hierarchical intent names: content `"card payment wrong exchange rate"` matched BOTH `"card payment wrong exchange rate"` (exact) AND `"exchange rate"` (a bounded hit — the space before it is a non-key boundary), so the strict ambiguity guard refused a prose answer that names exactly ONE option — the more specific one. The model's answer was valid; the two-key reading is an artifact of the label hierarchy. The same shape exists in every score suite: `"negative"` ⊂ `"very negative"`.

## The fix (bounded, principled)

**Containment tie-break: when a matched key strictly contains another matched key, the embedded hit is dropped** — it is not an independent answer signal; the model named the more specific label and the hierarchy embedded the shorter text. The grammar stays verbatim-key, never a guess: zero hits still refuse loud, and two INDEPENDENT keys (neither contains the other) still refuse loud. Longest-match is the standard disambiguation for hierarchical labels; the 068 probe's wire law (answers in `content`, strict read) is untouched.

## Tasks

- [ ] Implement the tie-break in `text_key_scan` + update the fn's law docstring (two or more INDEPENDENT keys = loud; an embedded hit under a longer matched key resolves to the longer key).
- [ ] Fixture arms: `score_q`'s own hierarchy carries the case — "very negative" resolves to `very negative` (was ambiguous-refused), "very positive" likewise; "negative" alone stays 1-hit; the true-ambiguous arm (two independent keys) still refuses; zero-hit still refuses.
- [ ] clippy `-D` + lib tests green at the lane's postures.
- [ ] Close + remove per the noise-reduction rule, record in HISTORY.md.

## Boundary

The fix lives in reflex (reflex owns the teacher-lane files — rethink never edits reflex; decision-index-beat boundary law). The i074 G1 cell consumes it from the rig's guarded sync (the driver pins the fix sha as an ancestry requirement before any read).
