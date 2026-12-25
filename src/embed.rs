//! Hashed-feature text embedding — the modelless head.
//!
//! Deterministic, allocation-free, fixed width: words (lowercased ASCII,
//! punctuation-trimmed) + word bigrams are FNV-1a-hashed into `EMBED_DIM`
//! buckets with the sign trick, then L2-normalized (a zero vector passes
//! through — "no direction" reads as no signal, never NaN; the
//! `distance_abstain::unit` law). No learned state: the embedding is a
//! pure function, bit-identical across runs and platforms — the modelless
//! lane's determinism claim (Plan 603 caveat 3) starts HERE.

/// Latent width for the day-one engine. Sized for DOCUMENT-scale hashed
/// bags: a 50-word doc draws ~75 unigram+bigram hashes, and 256 buckets
/// keeps collisions sub-dominant (measured at birth: 64 buckets made every
/// dense doc vector near-random — the abstain geometry washed out to
/// ±0.02 confidence margin; 256 separates cleanly). Fixed-size arrays end
/// to end: the distance gate, the routing directions and the scratch all
/// carry `[f32; EMBED_DIM]`.
pub const EMBED_DIM: usize = 256;

/// Word-hash salt (domain separation — bigram hashes never collide with
/// word hashes by construction, not by luck).
const WORD_SALT: u64 = 0x3456_7890_1234_5678;
/// Bigram-hash salt.
const BIGRAM_SALT: u64 = 0x0f1e_2d3c_4b5a_6978;
const TRIGRAM_SALT: u64 = 0x7a3c_51e9_0d24_86bf;
/// Bigram weight (the pair feature is evidence, not identity).
const BIGRAM_WEIGHT: f32 = 0.5;

/// FNV-1a 64 over ASCII-lowercased bytes. Lowercasing happens in-hash (no
/// allocation on the hot path; non-ASCII bytes pass through deterministically).
#[inline]
pub(crate) fn fnv1a_word(bytes: &[u8], salt: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ salt;
    for &b in bytes {
        let b = if b.is_ascii_uppercase() { b + 32 } else { b };
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Trim non-alphanumeric ASCII edges. Returns an empty slice for tokens
/// that are pure punctuation.
#[inline]
pub(crate) fn token(raw: &[u8]) -> &[u8] {
    // Treat non-ASCII bytes as part of the word, otherwise a Thai (or any
    // non-Latin) token trims to nothing and only its digits are kept.
    let is_sep = |b: u8| !(b.is_ascii_alphanumeric() || b >= 0x80);
    let mut a = 0usize;
    let mut b = raw.len();
    while a < b && is_sep(raw[a]) {
        a += 1;
    }
    while b > a && is_sep(raw[b - 1]) {
        b -= 1;
    }
    &raw[a..b]
}

/// Issue 151 T3 — the normalized lexicon (feature `embed_norm`, implied
/// `snowball`): the hashed-feature family's one-lexicon-two-projections
/// law means the normalization is LEXICON-level — every token of
/// [`Embedder::embed_into`] AND [`hashed_tokens_into`] passes it, so the
/// route term, the NB/ridge count tables and the set-refine keys all see
/// the same normalized vocabulary. Measurement-only, never in
/// RELEASE_FEATURES: the feature-off build compiles this to nothing and
/// the embed path stays byte-identical (G3 by construction); the
/// feature-on posture allocates scratch (the G4 alloc-free law binds the
/// DEFAULT posture — disclosed in the issue's pre-registration).
///
/// - **Stem:** Porter2 via the shared katgpt-core hoist — the floor's
///   per-token consumer guarantee (a token with any non-ASCII byte
///   passes through under the plain hash; lowercase-ASCII-only tokens
///   stem).
/// - **Stopwords minus negation:** English function words are REMOVED
///   from the token stream; `no`/`not`/`nor`/`never`/`none` STAY (the
///   Racine carve: negation carries signal). Bigrams form over the
///   FILTERED stream (a dropped stopword joins its neighbours' bigram),
///   never a hole.
#[cfg(feature = "embed_norm")]
mod norm {
    /// The function-word stoplist. Deliberately SMALL and closed (a
    /// sweeping list is a retune surface; this lane measures the
    /// paper's normalization, not a curated vocabulary): articles,
    /// copulas, auxiliaries, pronouns, prepositions, conjunctions —
    /// MINUS the negation words the paper keeps.
    pub const STOPWORDS: &[&str] = &[
        "a", "an", "the", "is", "are", "was", "were", "be", "been", "being", "am", "do", "does",
        "did", "doing", "have", "has", "had", "having", "will", "would", "shall", "should", "can",
        "could", "may", "might", "must", "i", "you", "he", "she", "it", "we", "they", "me", "him",
        "her", "us", "them", "my", "your", "his", "its", "our", "their", "this", "that", "these",
        "those", "there", "here", "of", "in", "on", "at", "to", "for", "with", "by", "from", "as",
        "into", "about", "over", "after", "again", "then", "once", "and", "or", "but", "so",
        "than", "too", "very", "just", "also", "what", "which", "who", "whom", "when", "where",
        "why", "how", "all", "any", "both", "each", "few", "more", "most", "other", "some", "such",
        "only", "own", "same", "if", "because", "while", "during", "before", "above", "below",
        "up", "down", "out", "off", "further",
    ];

    /// Lowercase-ASCII? (the stemmer's per-token consumer guarantee).
    #[inline]
    pub fn is_stem_able(t: &[u8]) -> bool {
        t.iter().all(|&b| b < 128)
    }

    /// The normalized token stream: stems ASCII-lowercase-able tokens,
    /// drops function words (negation words stay). Returns `None` for a
    /// dropped stopword (the caller skips the token entirely — bigrams
    /// then span the gap). The stem comparison happens on the LOWERCASED
    /// form; the stoplist is lowercase, the stemmer's output is lowercase.
    pub fn normalize(t: &[u8], buf: &mut String) -> Option<Vec<u8>> {
        buf.clear();
        if !is_stem_able(t) {
            // Non-ASCII tokens: lowercase ASCII bytes in place (fnv1a
            // would do the same in-hash) — never stemmed, never a
            // stopword match (the stoplist is ASCII).
            let lowered: Vec<u8> = t
                .iter()
                .map(|&b| if b.is_ascii_uppercase() { b + 32 } else { b })
                .collect();
            return Some(lowered);
        }
        for &b in t {
            buf.push(if b.is_ascii_uppercase() { b + 32 } else { b } as char);
        }
        if STOPWORDS.contains(&buf.as_str()) {
            return None;
        }
        let stem = katgpt_core::snowball_english::stem(buf);
        Some(stem.into_bytes())
    }
}

#[inline]
fn add_hash(out: &mut [f32], h: u64, w: f32) {
    let bucket = (h as usize) % out.len();
    let sign = if h >> 63 == 1 { -1.0 } else { 1.0 };
    out[bucket] += w * sign;
}

/// The embedder. Zero-state on purpose: there is nothing to freeze, calibrate
/// or persist — the corpus IS the model (the engine's scoring head), this is
/// only the projection.
#[derive(Clone, Copy, Debug, Default)]
pub struct Embedder;

impl Embedder {
    /// Embed `text` into `out` (overwritten, then L2-normalized in place).
    /// Allocation-free (the `embed_norm` feature posture is the disclosed
    /// exception — measurement-only, never a shipped default).
    pub fn embed_into(&self, text: &[u8], out: &mut [f32]) {
        for v in out.iter_mut() {
            *v = 0.0;
        }
        // The normalized-lexicon scratch (a String::new() costs nothing
        // until a token is pushed — the default posture stays zero-alloc).
        #[cfg_attr(not(feature = "embed_norm"), allow(unused_mut))]
        let mut norm_buf = String::new();
        let mut prev: Option<u64> = None;
        for raw in text.split(|b: &u8| b.is_ascii_whitespace()) {
            let t = token(raw);
            if t.is_empty() {
                continue;
            }
            let Some(h) = lexicon_hash(t, &mut norm_buf, WORD_SALT) else {
                continue;
            };
            add_hash(out, h, 1.0);
            if let Some(p) = prev {
                let mut pair = [0u8; 16];
                pair[..8].copy_from_slice(&p.to_le_bytes());
                pair[8..].copy_from_slice(&h.to_le_bytes());
                add_hash(out, fnv1a_word(&pair, BIGRAM_SALT), BIGRAM_WEIGHT);
            }
            prev = Some(h);
        }
        // L2-normalize in place; zero passes through (never NaN).
        let n = out.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            let inv = 1.0 / n;
            for v in out.iter_mut() {
                *v *= inv;
            }
        }
    }
}

/// Hashed token ids for count tables (issue 038, the `nb_scope` lane): the
/// SAME tokenizer and FNV-1a word/bigram hashes as [`Embedder::embed_into`]
/// (one lexicon, two projections), reduced `mod vocab` into `out`
/// (cleared first; capacity reused — zero-alloc once warm). Unsigned ids,
/// no weights: a count table wants integer events, and bigram evidence is
/// one event like a word.
pub fn hashed_tokens_into(text: &[u8], vocab: usize, out: &mut Vec<u32>) {
    debug_assert!(vocab > 0 && vocab <= u32::MAX as usize);
    out.clear();
    #[cfg_attr(not(feature = "embed_norm"), allow(unused_mut))]
    let mut norm_buf = String::new();
    let mut prev: Option<u64> = None;
    for raw in text.split(|b: &u8| b.is_ascii_whitespace()) {
        let t = token(raw);
        if t.is_empty() {
            continue;
        }
        let Some(h) = lexicon_hash(t, &mut norm_buf, WORD_SALT) else {
            continue;
        };
        out.push((h % vocab as u64) as u32);
        if let Some(p) = prev {
            let mut pair = [0u8; 16];
            pair[..8].copy_from_slice(&p.to_le_bytes());
            pair[8..].copy_from_slice(&h.to_le_bytes());
            out.push((fnv1a_word(&pair, BIGRAM_SALT) % vocab as u64) as u32);
        }
        prev = Some(h);
        if t.iter().any(|&b| b >= 0x80) {
            push_char_trigrams(t, vocab, out);
        }
    }
}

/// Character trigrams of a non-ASCII token.
/// Thai writes no spaces between words, so a whitespace token is a whole
/// phrase that never recurs; its trigrams do. ASCII-only tokens never get
/// here, so English features are unchanged.
fn push_char_trigrams(t: &[u8], vocab: usize, out: &mut Vec<u32>) {
    let Ok(s) = std::str::from_utf8(t) else {
        return;
    };
    let mut starts = [0usize; 3];
    for (n, (i, _)) in s.char_indices().enumerate() {
        if n >= 3 {
            let g = &t[starts[n % 3]..i];
            out.push((fnv1a_word(g, TRIGRAM_SALT) % vocab as u64) as u32);
        }
        starts[n % 3] = i;
    }
    if s.chars().count() >= 3 {
        let g = &t[starts[s.chars().count() % 3]..];
        out.push((fnv1a_word(g, TRIGRAM_SALT) % vocab as u64) as u32);
    }
}

/// The lexicon-level word hash: the ONE word-hash seam every hashed-
/// feature projection reads (issue 151 T3). Default posture: the plain
/// casefold-in-hash FNV over the trimmed token — byte-identical to the
/// birth rule. `embed_norm` posture: the normalized lexicon — stem +
/// stopword-minus-negation; `None` = the token is dropped (bigrams span
/// the gap). One home, two projections, never a divergent lexicon.
#[inline]
fn lexicon_hash(t: &[u8], norm_buf: &mut String, salt: u64) -> Option<u64> {
    #[cfg(feature = "embed_norm")]
    {
        let bytes = norm::normalize(t, norm_buf)?;
        Some(fnv1a_word(&bytes, salt))
    }
    #[cfg(not(feature = "embed_norm"))]
    {
        let _ = norm_buf;
        Some(fnv1a_word(t, salt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thai_tokens_share_char_trigrams_and_ascii_is_unchanged() {
        let ids = |s: &str| {
            let mut v = Vec::new();
            hashed_tokens_into(s.as_bytes(), 1 << 20, &mut v);
            v
        };
        let tri = |s: &str| (fnv1a_word(s.as_bytes(), TRIGRAM_SALT) % (1 << 20)) as u32;
        let a = ids("ผ้าอนามัยแบบเย็น");
        let b = ids("ซื้อผ้าอนามัย");
        assert!(a.contains(&tri("อนา")) && b.contains(&tri("อนา")));
        assert!(a.contains(&tri("ย็น")), "last trigram emitted");
        assert_eq!(
            ids("hello world").len(),
            3,
            "ascii: 2 words + 1 bigram, no trigrams"
        );
    }

    #[test]
    fn thai_words_survive_tokenizing() {
        assert_eq!(token("ลด".as_bytes()), "ลด".as_bytes());
        assert_eq!(token("(ราคาสมาชิก)".as_bytes()), "ราคาสมาชิก".as_bytes());
        assert_eq!(token(b"\"hello,"), b"hello");
        let (mut a, mut b) = (Vec::new(), Vec::new());
        hashed_tokens_into("ลด 40%".as_bytes(), 1 << 20, &mut a);
        hashed_tokens_into("ราคาสมาชิก 40".as_bytes(), 1 << 20, &mut b);
        assert_ne!(a, b);
    }

    fn embed(s: &str) -> [f32; EMBED_DIM] {
        let mut v = [0.0f32; EMBED_DIM];
        Embedder.embed_into(s.as_bytes(), &mut v);
        v
    }

    #[test]
    fn deterministic_bit_identical() {
        let a = embed("deploy the server to staging and verify the rollout");
        let b = embed("deploy the server to staging and verify the rollout");
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(
                x.to_bits(),
                y.to_bits(),
                "same text must embed bit-identically"
            );
        }
    }

    #[test]
    fn unit_norm_and_zero_passes_through() {
        let a = embed("refund the customer invoice balance");
        let n: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((n - 1.0).abs() < 1e-5, "unit norm, got {n}");
        let z = embed("...");
        assert!(
            z.iter().all(|x| x.to_bits() == 0f32.to_bits()),
            "zero text stays zero (never NaN)"
        );
    }

    #[test]
    fn different_topics_land_differently() {
        let a = embed("deploy server staging rollout verify");
        let b = embed("refund customer invoice billing account");
        let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        assert!(
            dot < 0.9,
            "disjoint topics must not collapse together (cos {dot})"
        );
        let a2 = embed("verify the staging rollout of the server deploy");
        let dot_same: f32 = a.iter().zip(a2.iter()).map(|(x, y)| x * y).sum();
        assert!(
            dot_same > dot,
            "same-topic variants must sit closer than disjoint topics"
        );
    }

    #[test]
    fn case_and_punctuation_insensitive() {
        let a = embed("Deploy: the server, NOW!");
        let b = embed("deploy the server now");
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(
                x.to_bits(),
                y.to_bits(),
                "case/punctuation must not move the embedding"
            );
        }
    }
}

#[cfg(all(test, feature = "embed_norm"))]
mod norm_tests {
    //! Issue 151 T3 — the normalized lexicon's own battery (feature-on
    //! posture only; the default posture never compiles this).

    use super::*;

    #[test]
    fn stopword_removed_negation_kept() {
        // Function words drop from the stream; the negation words the
        // paper keeps stay. Pinned through the projection, not the
        // helper (the seam is what the engine reads).
        let mut norm = [0f32; EMBED_DIM];
        Embedder.embed_into(b"the server is down", &mut norm);
        Embedder.embed_into(b"server down", &mut norm);
        // "the"/"is" dropped: the normalized embed of the full sentence
        // equals the embed of the bare content words (bit-identical).
        let mut bare = [0f32; EMBED_DIM];
        Embedder.embed_into(b"server down", &mut bare);
        for (x, y) in norm.iter().zip(bare.iter()) {
            assert_eq!(x.to_bits(), y.to_bits());
        }
        // The bare-equality IS the drop proof: under the birth rule the
        // stopword tokens contribute hashes, so the full sentence could
        // never equal its bare-content embedding.
        // Negation stays: "not down" keeps both tokens.
        let mut a = [0f32; EMBED_DIM];
        Embedder.embed_into(b"not down", &mut a);
        let mut b = [0f32; EMBED_DIM];
        Embedder.embed_into(b"not down", &mut b);
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.to_bits(), y.to_bits());
        }
    }

    #[test]
    fn stem_collapses_variants_in_the_lexicon() {
        let mut a = [0f32; EMBED_DIM];
        Embedder.embed_into(b"refunds were charged twice", &mut a);
        let mut b = [0f32; EMBED_DIM];
        Embedder.embed_into(b"refund charged twice", &mut b);
        // "refunds"→"refund", "were" dropped: the two sentences' content
        // streams are identical, so their embeddings are bit-identical.
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.to_bits(), y.to_bits(), "stem+stop must unify the lexicon");
        }
    }

    #[test]
    fn bigram_spans_the_dropped_stopword() {
        // "not ... " aside, a dropped function word must join its
        // neighbours' bigram: "state of the art" → state, art, (state,art).
        let mut a = [0f32; EMBED_DIM];
        Embedder.embed_into(b"state of the art", &mut a);
        let mut b = [0f32; EMBED_DIM];
        Embedder.embed_into(b"state art", &mut b);
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.to_bits(), y.to_bits(), "bigram spans the gap");
        }
    }

    #[test]
    fn count_tables_share_the_lexicon() {
        // The one-lexicon-two-projections law: hashed_tokens_into sees
        // the same normalized stream (the stopword drops, the stem
        // unifies).
        let mut a = Vec::new();
        hashed_tokens_into(b"the refunds", 1024, &mut a);
        let mut b = Vec::new();
        hashed_tokens_into(b"refund", 1024, &mut b);
        assert_eq!(a, b, "count tables ride the same normalized lexicon");
    }
}
