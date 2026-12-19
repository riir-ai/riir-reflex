//! Suffix-correction tables (riir-reflex issue 146) — corrections-as-data.
//!
//! The table is FITTED out-of-tree (`engramer-rs examples/fit_suite.rs`
//! mass-balance over the suite's CAL token dump) and loaded here as plain
//! data with a refusal battery. The provenance law: a table without a
//! naming provenance (tool, commit, corpus digest) refuses; the digest is
//! re-hashed against the dump file beside it, never trusted.
//!
//! Format (v1): rows sorted by (key length, key) — keys are word-id
//! suffixes of the input text, entries are option-token corrections
//! (log-ratio weights; the additive mixing weight λ is a CAL-fit
//! calibration step, never a fit here).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FORMAT_VERSION: u32 = 1;
/// Reserved word id for vocabulary unseen at fit time (the dump reserves
/// id 0; a test question whose word never appeared in cal reads UNK and
/// the suffix walk falls through to a shorter order — disclosed, never
/// guessed).
pub const UNK_ID: u32 = 0;
/// The additive mixing-weight grid — fit on the CAL split ONLY (the
/// calibration step the issue names). Ascending; ties resolve to the
/// FIRST (most conservative) λ.
pub const LAMBDA_GRID: [f64; 8] = [0.0, 0.001, 0.003, 0.01, 0.03, 0.1, 0.3, 1.0];
/// The wording-family width (first-K words) — the holdout unit.
pub const FAMILY_WORDS: usize = 3;

pub type Vocab = BTreeMap<String, u32>;

pub fn load_vocab(path: &Path) -> Result<Vocab, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&src).map_err(|e| format!("parse {}: {e}", path.display()))
}

/// The word tokenizer — ONE home, so the dump (fit side) and the arm
/// (lookup side) tokenize identically. Lowercase alphanumeric runs.
pub fn word_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_alphanumeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn word_ids(tokens: &[String], vocab: &Vocab) -> Vec<u32> {
    tokens
        .iter()
        .map(|t| vocab.get(t).copied().unwrap_or(UNK_ID))
        .collect()
}

/// The wording-family key (first [`FAMILY_WORDS`] words) — the holdout
/// unit. Deterministic on the raw text.
pub fn family_key(text: &str) -> String {
    word_tokens(text)
        .into_iter()
        .take(FAMILY_WORDS)
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SuffixFitConfig {
    pub vocab: u32,
    pub option_token_base: u32,
    pub min: u32,
    pub max: u32,
    pub l1: f64,
    pub min_count: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SuffixProvenance {
    pub tool: String,
    pub commit: String,
    pub corpus_digest: String,
    pub split: String,
    pub n_docs: u64,
    pub held_out_family: Option<String>,
    pub config: SuffixFitConfig,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SuffixRow {
    pub key: Vec<u32>,
    /// `[token, correction]` pairs — option tokens only
    /// (>= `option_token_base`); word-to-word mass never ships.
    pub entries: Vec<(u32, f32)>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SuffixTableFile {
    pub format_version: u32,
    pub suite: String,
    pub provenance: SuffixProvenance,
    pub rows: Vec<SuffixRow>,
}

impl SuffixTableFile {
    /// The refusal battery: version, suite binding, provenance shape,
    /// sorted-and-unique keys within the fitted order window, option-only
    /// entries. Unknown shapes refuse by name (the derived_recipe law).
    pub fn parse(src: &str, suite: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(src).map_err(|e| format!("suffix table: {e}"))?;
        if file.format_version != FORMAT_VERSION {
            return Err(format!(
                "suffix table: format_version {} unsupported (want {FORMAT_VERSION})",
                file.format_version
            ));
        }
        if file.suite != suite {
            return Err(format!(
                "suffix table: suite mismatch — file carries {:?}, lane asked for {suite:?}",
                file.suite
            ));
        }
        if file.provenance.commit.is_empty() || file.provenance.tool.is_empty() {
            return Err("suffix table: provenance tool/commit must be named".into());
        }
        if file.provenance.split != "cal" {
            return Err(format!(
                "suffix table: split {:?} is not cal — a test-split fit is leakage by definition",
                file.provenance.split
            ));
        }
        if file.provenance.corpus_digest.len() != 64
            || !file
                .provenance
                .corpus_digest
                .chars()
                .all(|c| c.is_ascii_hexdigit())
        {
            return Err("suffix table: corpus_digest is not a 64-hex blake3 digest".into());
        }
        let cfg = &file.provenance.config;
        if cfg.min == 0 || cfg.min > cfg.max {
            return Err(format!(
                "suffix table: config orders invalid ({}..={})",
                cfg.min, cfg.max
            ));
        }
        if cfg.l1 <= 0.0 || cfg.l1 >= 1.0 {
            return Err(format!("suffix table: config l1 {} outside (0,1)", cfg.l1));
        }
        if cfg.min_count == 0 {
            return Err("suffix table: config min_count must be >= 1".into());
        }
        if file.rows.is_empty() {
            return Err("suffix table: zero rows — a fit that priced nothing refuses".into());
        }
        for (i, w) in file.rows.windows(2).enumerate() {
            let a = (&w[0].key.len(), &w[0].key);
            let b = (&w[1].key.len(), &w[1].key);
            if a >= b {
                return Err(format!(
                    "suffix table: rows not sorted/unique at {} (keys must ascend by (len, key))",
                    i
                ));
            }
        }
        for (i, row) in file.rows.iter().enumerate() {
            let n = row.key.len() as u32;
            if !(cfg.min..=cfg.max).contains(&n) {
                return Err(format!(
                    "suffix table: row {i} key length {n} outside the fitted order window ({}..={})",
                    cfg.min, cfg.max
                ));
            }
            if row.entries.is_empty() {
                return Err(format!("suffix table: row {i} carries no entries"));
            }
            for (t, v) in &row.entries {
                if *t < cfg.option_token_base || *t >= cfg.option_token_base + cfg.vocab {
                    return Err(format!(
                        "suffix table: row {i} entry token {t} outside the option token range (>= {})",
                        cfg.option_token_base
                    ));
                }
                if !v.is_finite() {
                    return Err(format!(
                        "suffix table: row {i} entry token {t} is non-finite"
                    ));
                }
            }
        }
        Ok(file)
    }

    /// The digest half of the provenance law: re-hash the dump file the
    /// table claims to have been fitted on and refuse any mismatch (an
    /// absent dump refuses too — a table without its corpus beside it is
    /// unprovenanced, not convenient).
    pub fn verify_corpus_digest(&self, tokens_path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(tokens_path)
            .map_err(|e| format!("suffix table: read dump {}: {e}", tokens_path.display()))?;
        let digest = blake3::hash(&bytes).to_hex().to_string();
        if digest != self.provenance.corpus_digest {
            return Err(format!(
                "suffix table: corpus digest MISMATCH — table claims {}, dump hashes {}",
                self.provenance.corpus_digest, digest
            ));
        }
        Ok(())
    }

    /// Exact-key row lookup (binary search over the (len, key)-sorted
    /// rows). No fall-through here — the walk lives in [`corrections_for`].
    fn row_exact(&self, ids: &[u32]) -> Option<&SuffixRow> {
        let idx = self
            .rows
            .binary_search_by(|r| (r.key.len(), r.key.as_slice()).cmp(&(ids.len(), ids)))
            .ok()?;
        Some(&self.rows[idx])
    }
}

/// The longest-suffix-first walk over the table (the Engramer lookup
/// law): the longest fitted order that carries this suffix wins; a
/// suffix with no informative row at ANY order declines (returns None)
/// and the caller leaves the host scores untouched. `out` is resized to
/// `n_options` zeros and filled from the winning row's option entries.
/// Returns the matched ROW INDEX so the caller can gate the application
/// per row (issue 147's admission unit). One walk, two spellings:
/// [`corrections_for`] is the bool view of this.
pub fn corrections_for_row(
    table: &SuffixTableFile,
    ids: &[u32],
    n_options: usize,
    out: &mut Vec<f32>,
) -> Option<usize> {
    out.clear();
    out.resize(n_options, 0.0);
    let cfg = &table.provenance.config;
    for n in (cfg.min..=cfg.max).rev() {
        if ids.len() < n as usize {
            continue;
        }
        let key = &ids[ids.len() - n as usize..];
        let Some(row) = table.row_exact(key) else {
            continue;
        };
        let idx = self::row_index_of(table, row);
        for (t, v) in &row.entries {
            let idx = (*t - cfg.option_token_base) as usize;
            if idx < n_options {
                out[idx] = *v;
            }
        }
        return Some(idx);
    }
    None
}

/// The row's index in the table (rows are (len, key)-sorted; the exact
/// binary search recovers it from the row reference).
fn row_index_of(table: &SuffixTableFile, row: &SuffixRow) -> usize {
    table
        .rows
        .binary_search_by(|r| {
            (r.key.len(), r.key.as_slice()).cmp(&(row.key.len(), row.key.as_slice()))
        })
        .expect("row reference came from this table")
}

/// The bool spelling of [`corrections_for_row`] (the original issue-146
/// surface; identical walk).
pub fn corrections_for(
    table: &SuffixTableFile,
    ids: &[u32],
    n_options: usize,
    out: &mut Vec<f32>,
) -> bool {
    corrections_for_row(table, ids, n_options, out).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(dead_code)]
    fn config(min: u32, max: u32) -> SuffixFitConfig {
        SuffixFitConfig {
            vocab: 10,
            option_token_base: 100,
            min,
            max,
            l1: 0.05,
            min_count: 2,
        }
    }

    #[allow(dead_code)]
    fn provenance(min: u32, max: u32) -> SuffixProvenance {
        SuffixProvenance {
            tool: "engramer-rs/examples/fit_suite.rs".into(),
            commit: "dd598bb".into(),
            corpus_digest: "a".repeat(64),
            split: "cal".into(),
            n_docs: 3,
            held_out_family: Some("how do i".into()),
            config: config(min, max),
        }
    }

    fn table_json(rows: &str, suite: &str, min: u32, max: u32) -> String {
        format!(
            r#"{{"format_version":1,"suite":"{suite}","provenance":{{"tool":"t","commit":"c","corpus_digest":"{}","split":"cal","n_docs":3,"held_out_family":"how do i","config":{{"vocab":10,"option_token_base":100,"min":{min},"max":{max},"l1":0.05,"min_count":2}}}},"rows":[{rows}]}}"#,
            "a".repeat(64)
        )
    }

    #[test]
    fn tokenizer_splits_and_lowercases() {
        assert_eq!(
            word_tokens("How do I locate my CARD?"),
            vec!["how", "do", "i", "locate", "my", "card"]
        );
        assert_eq!(
            word_tokens("  --hello_world 42 "),
            vec!["hello", "world", "42"]
        );
        assert!(word_tokens("!!!").is_empty());
    }

    #[test]
    fn unknown_words_read_unk_and_family_key_takes_first_words() {
        let mut vocab: Vocab = BTreeMap::new();
        vocab.insert("how".into(), 1);
        assert_eq!(
            word_ids(&["how".into(), "zzz".into()], &vocab),
            vec![1, UNK_ID]
        );
        assert_eq!(family_key("How Do I transfer money fast"), "how do i");
    }

    #[test]
    fn parse_refuses_version_suite_and_provenance_shapes() {
        let good = table_json(r#"{"key":[1],"entries":[[100,0.5]]}"#, "banking77", 1, 3);
        assert!(SuffixTableFile::parse(&good, "banking77").is_ok());
        let bad_version = good.replace("\"format_version\":1", "\"format_version\":2");
        assert!(
            SuffixTableFile::parse(&bad_version, "banking77")
                .err()
                .unwrap()
                .contains("format_version")
        );
        let bad_suite = table_json(r#"{"key":[1],"entries":[[100,0.5]]}"#, "sst5", 1, 3);
        assert!(
            SuffixTableFile::parse(&bad_suite, "banking77")
                .err()
                .unwrap()
                .contains("suite mismatch")
        );
        let bad_split = good.replace("\"split\":\"cal\"", "\"split\":\"test\"");
        assert!(
            SuffixTableFile::parse(&bad_split, "banking77")
                .err()
                .unwrap()
                .contains("leakage")
        );
        let bad_digest = good.replace(&"a".repeat(64), "zz");
        assert!(
            SuffixTableFile::parse(&bad_digest, "banking77")
                .err()
                .unwrap()
                .contains("64-hex")
        );
        let no_commit = good.replace("\"commit\":\"c\"", "\"commit\":\"\"");
        assert!(
            SuffixTableFile::parse(&no_commit, "banking77")
                .err()
                .unwrap()
                .contains("provenance")
        );
    }

    #[test]
    fn parse_refuses_unsorted_keys_and_bad_entries() {
        let unsorted = table_json(
            r#"{"key":[5],"entries":[[100,0.5]]},{"key":[1],"entries":[[100,0.5]]}"#,
            "banking77",
            1,
            3,
        );
        assert!(
            SuffixTableFile::parse(&unsorted, "banking77")
                .err()
                .unwrap()
                .contains("not sorted")
        );
        let word_entry = table_json(r#"{"key":[1],"entries":[[7,0.5]]}"#, "banking77", 1, 3);
        assert!(
            SuffixTableFile::parse(&word_entry, "banking77")
                .err()
                .unwrap()
                .contains("option token range")
        );
        let key_too_long = table_json(
            r#"{"key":[1,2,3,4],"entries":[[100,0.5]]}"#,
            "banking77",
            1,
            3,
        );
        assert!(
            SuffixTableFile::parse(&key_too_long, "banking77")
                .err()
                .unwrap()
                .contains("order window")
        );
    }

    #[test]
    fn digest_verify_refuses_mismatch_and_missing_dump() {
        let file = SuffixTableFile::parse(
            &table_json(r#"{"key":[1],"entries":[[100,0.5]]}"#, "banking77", 1, 3),
            "banking77",
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("i146_digest_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tokens = dir.join("cal_x.tokens");
        std::fs::write(&tokens, b"one two three\n").unwrap();
        // The provenance digest is all-'a' — the real hash differs → refuse.
        assert!(file.verify_corpus_digest(&tokens).is_err());
        let missing = dir.join("cal_absent.tokens");
        assert!(file.verify_corpus_digest(&missing).is_err());
        // Now embed the TRUE digest and verify passes.
        let true_digest = blake3::hash(b"one two three\n").to_hex().to_string();
        let mut provenance = file.provenance.clone();
        provenance.corpus_digest = true_digest;
        let mut verified = file.clone();
        verified.provenance = provenance;
        assert!(verified.verify_corpus_digest(&tokens).is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrections_walk_longest_first_and_decline_on_complete_miss() {
        let table = SuffixTableFile::parse(
            &table_json(
                r#"{"key":[2],"entries":[[101,1.0]]},{"key":[1,2],"entries":[[100,2.0],[103,-0.5]]}"#,
                "banking77",
                1,
                3,
            ),
            "banking77",
        )
        .unwrap();
        let mut out = Vec::new();
        // Longest key [1,2] wins even though [2] also fits.
        assert!(corrections_for(&table, &[9, 1, 2], 4, &mut out));
        assert_eq!(out, vec![2.0, 0.0, 0.0, -0.5]);
        // [1,2] absent → fall through to [2].
        assert!(corrections_for(&table, &[5, 2], 4, &mut out));
        assert_eq!(out, vec![0.0, 1.0, 0.0, 0.0]);
        // Nothing fits → decline.
        assert!(!corrections_for(&table, &[9, 9], 4, &mut out));
        assert_eq!(out, vec![0.0; 4]);
        // Truncated option index (token beyond n_options) is ignored.
        assert!(corrections_for(&table, &[1, 2], 2, &mut out));
        assert_eq!(out, vec![2.0, 0.0]);
    }
}
