//! The paraphrase echo's generator (plan 015 T4b) — deterministic,
//! TRAIN-POOL-ONLY text transformation for the derived lane's second echo
//! arm.
//!
//! # What it does
//!
//! Given the cal docs (the fit corpus — the train pool by the frozen-split
//! law), produces a paraphrased COPY: a seeded, deterministic subset of each
//! doc's eligible content tokens is replaced with a same-label alternative
//! drawn from the cal pool itself. Labels never move (the T4a relabel arm
//! owns the label axis; this is the TEXT axis). The derived-lane echo then
//! re-fits on the paraphrased docs and scores the ORIGINAL cal probes: a fit
//! reading same-label term structure transfers (the paraphrase preserves
//! label-aligned vocabulary); a fit keyed on exact surface strings collapses
//! toward the base-only line — the pre-registered refusal bar.
//!
//! # The laws (grammar-not-answers, `riir-reflex`)
//!
//! - **TRAIN-POOL text only.** The substitution pool is built from the cal
//!   docs and nothing else — no test rows at any proportion, no external
//!   resource, no hand table. A token that never appears in the cal pool can
//!   never be introduced by a paraphrase.
//! - **Deterministic.** Every draw is a SplitMix64 hash of (seed, doc index,
//!   token position) — the same corpus + seed replays byte-identically, and
//!   the seed derives from the suite name via [`slot_seed`] like the relabel
//!   arm's.
//! - **Same-label substitutions.** A replacement is always a token that
//!   occurs in ≥ 2 cal docs OF THE SAME LABEL (document-frequency floor —
//!   hapax noise is never substituted in). The paraphrase preserves the
//!   label evidence by construction; it destroys only the exact-string
//!   channel.
//! - **Rate is a design constant, never a tuning knob.** 1/3 of eligible
//!   positions (hash ≡ 0 mod 3) — tuned against the echo gate would be
//!   cal-gating the echo itself.
//!
//! # Tokenization (deliberately independent)
//!
//! Eligibility uses lowercase ASCII-alphabetic runs of length ≥ 4 — NOT the
//! recipes' content-op tokenizers. The echo transforms TEXT; tying its
//! eligibility to one recipe family's tokenizer would make the echo a
//! feature of that family rather than of the corpus.
//!
//! # Provenance of the constants
//!
//! - substitution rate 1/3, token length ≥ 4, df floor 2: plan 015 T4b
//!   design (pre-registered in the plan before any echo ran) — `cal-fit`
//!   class constants of the gate itself, not of any recipe.
//! - SplitMix64: the harness's delegated deterministic RNG (Issue 071).

use katgpt_core::types::rng::SplitMix64;
use serde::Serialize;

/// The substitution rate denominator: a position draws substitution when
/// `hash ≡ 0 (mod SUBST_RATE)`. 1-in-3 eligible positions.
const SUBST_RATE: u64 = 3;

/// Minimum token length for pool eligibility (short words are function
/// words or abbreviations; swapping them corrupts more than it paraphrases).
const MIN_TOKEN_LEN: usize = 4;

/// The per-label document-frequency floor for pool membership.
const DF_FLOOR: usize = 2;

/// Substitution coverage stats — the echo's disclosure (a vacuous echo is
/// visible in the numbers, never hidden behind a `None` alone).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParaphraseStats {
    /// Docs whose text changed (≥ 1 substitution).
    pub n_docs_paraphrased: usize,
    /// Tokens actually substituted.
    pub n_tokens_substituted: usize,
    /// Token positions eligible (in a non-singleton same-label pool AND
    /// drawn by the rate hash).
    pub n_tokens_drawn: usize,
}

/// One label's substitution pool: the tokens with cal-pool document
/// frequency ≥ [`DF_FLOOR`] among that label's docs, sorted (deterministic
/// rank order), each with its df.
type LabelPool = Vec<String>;

/// Build the same-label pools from the cal docs: `pools[label]` = the
/// df-≥-2 tokens of that label, sorted ascending (the draw's rank order is
/// this sort, so the pool order is corpus-deterministic, not hash-order).
fn label_pools(docs: &[(String, usize)], n_labels: usize) -> Vec<LabelPool> {
    let mut per_label_df: Vec<std::collections::BTreeMap<String, usize>> =
        vec![std::collections::BTreeMap::new(); n_labels];
    for (text, label) in docs {
        let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for tok in token_spans(text).into_iter().map(|(s, e)| &text[s..e]) {
            // a doc contributes ONE df per distinct token
            if seen.insert(tok) {
                *per_label_df[*label].entry(tok.to_owned()).or_insert(0) += 1;
            }
        }
    }
    per_label_df
        .into_iter()
        .map(|df| {
            df.into_iter()
                .filter(|(_, c)| *c >= DF_FLOOR)
                .map(|(t, _)| t)
                .collect()
        })
        .collect()
}

/// Lowercase ASCII-alphabetic runs of length ≥ [`MIN_TOKEN_LEN`], as byte
/// spans into `text` (ASCII-only eligibility keeps the spans char-safe).
fn token_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, b) in bytes.iter().enumerate() {
        let alpha = b.is_ascii_alphabetic();
        if alpha && start.is_none() {
            start = Some(i);
        } else if (!alpha)
            && let Some(s) = start.take()
            && (i - s >= MIN_TOKEN_LEN)
        {
            out.push((s, i));
        }
    }
    if let Some(s) = start
        && (bytes.len() - s >= MIN_TOKEN_LEN)
    {
        out.push((s, bytes.len()));
    }
    out.shrink_to_fit();
    out
}

/// Hash one draw: SplitMix64 (the harness's delegated RNG, Issue 071) over
/// (seed, doc index, token position) — the paraphrase replays
/// byte-identically for the same corpus + seed.
fn draw(seed: u64, doc_idx: usize, pos: usize) -> u64 {
    let mut rng = SplitMix64::new(
        seed ^ (doc_idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (pos as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F),
    );
    rng.next_u64()
}

/// Paraphrase the cal docs: same labels, seeded same-label token
/// substitutions from the pool. Returns the paraphrased copy (the input is
/// never mutated) + the coverage stats.
#[must_use]
pub fn paraphrase_docs(
    docs: &[(String, usize)],
    n_labels: usize,
    seed: u64,
) -> (Vec<(String, usize)>, ParaphraseStats) {
    let pools = label_pools(docs, n_labels);
    let mut out: Vec<(String, usize)> = Vec::with_capacity(docs.len());
    let mut stats = ParaphraseStats {
        n_docs_paraphrased: 0,
        n_tokens_substituted: 0,
        n_tokens_drawn: 0,
    };
    for (doc_idx, (text, label)) in docs.iter().enumerate() {
        let pool = &pools[*label];
        let spans = token_spans(text);
        let mut pieces: Vec<&str> = Vec::with_capacity(spans.len() * 2 + 1);
        let mut cursor = 0usize;
        let mut doc_changed = false;
        for (si, (s, e)) in spans.iter().enumerate() {
            let tok = &text[*s..*e];
            let drawn = draw(seed, doc_idx, si).is_multiple_of(SUBST_RATE);
            // eligible: drawn AND the pool carries an alternative
            if drawn && pool.len() >= 2 {
                stats.n_tokens_drawn += 1;
                let mut rank =
                    (draw(seed ^ 0x5A5A_5A5A_5A5A_5A5A, doc_idx, si) as usize) % pool.len();
                if pool[rank] == tok {
                    rank = (rank + 1) % pool.len();
                }
                let replacement = &pool[rank];
                if replacement != tok {
                    pieces.push(&text[cursor..*s]);
                    pieces.push(replacement);
                    cursor = *e;
                    doc_changed = true;
                    stats.n_tokens_substituted += 1;
                }
            }
        }
        pieces.push(&text[cursor..]);
        if doc_changed {
            stats.n_docs_paraphrased += 1;
            out.push((pieces.concat(), *label));
        } else {
            out.push((text.clone(), *label));
        }
    }
    (out, stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs() -> Vec<(String, usize)> {
        vec![
            ("transfer money to my savings account".to_string(), 0),
            ("savings deposit rates went up this week".to_string(), 0),
            ("savings account interest compounded".to_string(), 0),
            ("the concert tickets sold out overnight".to_string(), 1),
            ("concert venue announced another show".to_string(), 1),
            ("live concert recordings released today".to_string(), 1),
        ]
    }

    #[test]
    fn determinism_same_seed_replays_byte_identically() {
        let d = docs();
        let (a, sa) = paraphrase_docs(&d, 2, 42);
        let (b, sb) = paraphrase_docs(&d, 2, 42);
        assert_eq!(a, b);
        assert_eq!(sa, sb);
    }

    #[test]
    fn labels_never_move() {
        let d = docs();
        let (p, _) = paraphrase_docs(&d, 2, 7);
        assert_eq!(
            p.iter().map(|(_, l)| *l).collect::<Vec<_>>(),
            d.iter().map(|(_, l)| *l).collect::<Vec<_>>()
        );
    }

    #[test]
    fn substitutions_stay_inside_the_same_label_pool() {
        // TRAIN-POOL purity + same-label: every introduced token must exist
        // in the ORIGINAL pool of its doc's label.
        let d = docs();
        let pools = label_pools(&d, 2);
        let (p, stats) = paraphrase_docs(&d, 2, 7);
        assert!(
            stats.n_tokens_substituted > 0,
            "fixture must produce substitutions"
        );
        for ((ptext, plabel), (otext, olabel)) in p.iter().zip(d.iter()) {
            assert_eq!(plabel, olabel);
            for (s, e) in token_spans(ptext) {
                let tok = &ptext[s..e];
                // every token of the paraphrased doc is either an original
                // token of the same doc, or a same-label pool member
                let original_has = token_spans(otext)
                    .iter()
                    .any(|(os, oe)| &otext[*os..*oe] == tok);
                let pool_has = pools[*plabel].iter().any(|t| t == tok);
                assert!(
                    original_has || pool_has,
                    "token `{tok}` came from outside the label-{plabel} cal pool"
                );
            }
        }
    }

    #[test]
    fn zero_coverage_pool_is_vacuous() {
        // every token unique to its doc (df 1 everywhere): no pool, no
        // substitutions — the echo would be vacuous.
        let d = vec![
            ("aaaabbbbccccdddd".to_string(), 0),
            ("eeeeffffgggghhhh".to_string(), 0),
            ("iiiijjjjkkkkllll".to_string(), 1),
            ("mmmmnnnnoooopppp".to_string(), 1),
        ];
        let (p, stats) = paraphrase_docs(&d, 2, 3);
        assert_eq!(stats.n_tokens_substituted, 0);
        assert_eq!(p, d);
    }

    #[test]
    fn short_tokens_are_never_eligible() {
        // len < MIN_TOKEN_LEN tokens are ineligible even when shared.
        let d = vec![
            ("the cat sat on the red mat today".to_string(), 0),
            ("the cat sat again on the red mat".to_string(), 0),
            ("the fox ran past the old barn".to_string(), 1),
            ("the fox ran by the old barn".to_string(), 1),
        ];
        let (_, stats) = paraphrase_docs(&d, 2, 11);
        // "today" (label 0) and "again"/"past" (label 1) are the only
        // len>=4 non-shared... assert nothing was substituted: every
        // len>=4 token here has df>=2 per label ("today" df=1, "again"
        // df=1, "past" df=1) → pool empty → zero substitutions.
        assert_eq!(stats.n_tokens_substituted, 0);
    }
}
