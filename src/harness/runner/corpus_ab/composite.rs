//! Experimental MASSIVE capture. Never enters the N3 veto artifact or the serving path.
use super::super::{
    load_rows,
    synth::{norm_key, single_text_field},
};
use super::{SUITES, TrainDoc, load_synth_corpus, prepare};
use crate::harness::suites::{rows_of_pub, train_docs};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

const SUITE: &str = "massive_intent_en";
const TAG: &str = "massive.composite.raw.v1";

#[derive(Debug, serde::Serialize)]
pub struct Pair {
    pub source_ids: [String; 2],
    pub prompt: String,
    pub first_gold: String,
    pub raw_teacher_label: String,
}

/// The clean rows here have already survived the scope, contamination and cap filters.
#[derive(Debug, serde::Serialize)]
pub struct Capture {
    pub tag: &'static str,
    pub teacher: String,
    pub clean_digest: String,
    pub extra_cap: usize,
    pub clean: Vec<TrainDoc>,
    pub pairs: Vec<Pair>,
}

impl Capture {
    /// Identical order and prompts. Only the labels of the appended rows differ.
    pub fn arms(&self) -> [Vec<TrainDoc>; 2] {
        [true, false].map(|teacher| {
            let mut docs = self.clean.clone();
            docs.extend(self.pairs.iter().map(|p| {
                TrainDoc {
                    text: p.prompt.clone(),
                    label: if teacher {
                        &p.raw_teacher_label
                    } else {
                        &p.first_gold
                    }
                    .clone(),
                }
            }));
            docs
        })
    }
}

/// The caller supplies a single raw classification per prompt, with no retry,
/// vote or fallback. No teacher backend is selected or invoked implicitly.
/// The callback receives only the prompt and the suite's label vocabulary.
pub fn capture(
    datasets: &Path,
    clean_path: &Path,
    extra_cap: usize,
    teacher: &str,
    draw: impl FnMut(&str, &[String]) -> Result<String, String>,
) -> Result<Capture, String> {
    let (header, docs, digest) = load_synth_corpus(clean_path)?;
    if header.suite != SUITE {
        return Err("composite capture requires MASSIVE clean synthesis".into());
    }
    let spec = SUITES
        .iter()
        .find(|s| s.name == SUITE)
        .ok_or("missing MASSIVE registry entry")?;
    let prepared = prepare(spec, datasets)?;
    // The frozen benchmark front is smaller than the full held-out split.
    let eval = load_rows(&datasets.join(spec.dataset_dir), spec.eval_split)?;
    let test = train_docs(&eval, SUITE);
    if test.is_empty() || test.len() != rows_of_pub(&eval).len() {
        return Err("incomplete MASSIVE test exclusion index".into());
    }
    let mut held = Vec::with_capacity(test.len() + prepared.cal_cases.len());
    for case in &prepared.cal_cases {
        let key = single_text_field(&case.state).ok_or("unsupported calibration state")?;
        held.push(
            case.state[&key]
                .as_str()
                .ok_or("missing calibration text")?,
        );
    }
    held.extend(test.iter().map(|d| d.text.as_str()));
    let pool = Pool {
        train: &prepared.train,
        labels: &prepared.labels,
        held: &held,
    };
    let mut result = pool.collect(docs, extra_cap, teacher, draw)?;
    result.clean_digest = digest;
    Ok(result)
}

struct Pool<'a> {
    train: &'a [TrainDoc],
    labels: &'a [String],
    held: &'a [&'a str],
}

// A complete source context is a payload. Exclude it even when it is a
// contiguous window inside a longer held-out utterance.
fn excluded(held: &[&str]) -> Result<HashSet<String>, String> {
    let mut keys = HashSet::new();
    for text in held {
        let normalized = norm_key(text);
        let words: Vec<_> = normalized.split_whitespace().collect();
        if words.is_empty() || words.len() > 128 {
            return Err("invalid held-out utterance length".into());
        }
        for start in 0..words.len() {
            for end in start + 1..=words.len() {
                keys.insert(words[start..end].join(" "));
            }
        }
    }
    Ok(keys)
}

// Interleave two consecutive spans of each context, retaining every token
// in its original relative order. No gold label is included in the prompt.
fn interleave(first: &str, second: &str) -> String {
    let a: Vec<_> = first.split_whitespace().collect();
    let b: Vec<_> = second.split_whitespace().collect();
    let (a0, a1) = a.split_at(a.len().div_ceil(2));
    let (b0, b1) = b.split_at(b.len().div_ceil(2));
    [a0, b0, a1, b1]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Pool<'_> {
    fn collect(
        &self,
        docs: Vec<TrainDoc>,
        extra_cap: usize,
        teacher: &str,
        mut draw: impl FnMut(&str, &[String]) -> Result<String, String>,
    ) -> Result<Capture, String> {
        if teacher.trim().is_empty() {
            return Err("missing teacher provenance".into());
        }
        let blocked = excluded(self.held)?;
        let gold: HashSet<_> = self.train.iter().map(|d| norm_key(&d.text)).collect();
        let mut seen = gold;
        let mut used = HashMap::<String, usize>::new();
        let mut clean = Vec::new();
        for doc in docs {
            let key = norm_key(&doc.text);
            if key.is_empty() || blocked.contains(&key) || !self.labels.contains(&doc.label) {
                continue;
            }
            let count = used.entry(doc.label.clone()).or_default();
            if *count < extra_cap && seen.insert(key) {
                *count += 1;
                clean.push(doc);
            }
        }
        // p/(n+p) <= 3/10 iff 7p <= 3n. No rounding up and no
        // counting filtered or over-cap rows in the denominator.
        let budget = clean.len() * 3 / 7;
        let mut b = used.clone();
        let mut c = used;
        let mut pairs = Vec::new();
        for (i, src) in self.train.windows(2).enumerate() {
            if pairs.len() >= budget {
                break;
            }
            let [first, second] = [&src[0], &src[1]];
            if first.label == second.label
                || src.iter().any(|d| {
                    let k = norm_key(&d.text);
                    k.is_empty() || blocked.contains(&k) || !self.labels.contains(&d.label)
                })
            {
                continue;
            }
            let left = c.entry(first.label.clone()).or_default();
            if *left >= extra_cap {
                continue;
            }
            let prompt = interleave(&first.text, &second.text);
            let key = norm_key(&prompt);
            if blocked.contains(&key) || !seen.insert(key) {
                continue;
            }
            let raw = draw(&prompt, self.labels)?;
            if !self.labels.contains(&raw) || raw.trim().is_empty() {
                return Err("missing or invalid raw teacher label".into());
            }
            let right = b.entry(raw.clone()).or_default();
            if *right >= extra_cap {
                continue;
            }
            *right += 1;
            *left += 1;
            let source_ids = [0, 1].map(|j| {
                format!(
                    "{SUITE}:train:{}:{}",
                    i + j,
                    blake3::hash(src[j].text.as_bytes())
                )
            });
            pairs.push(Pair {
                source_ids,
                prompt,
                first_gold: first.label.clone(),
                raw_teacher_label: raw,
            });
        }
        if pairs.is_empty() {
            return Err("no eligible composite pairs with raw teacher capture".into());
        }
        Ok(Capture {
            tag: TAG,
            teacher: teacher.to_owned(),
            clean_digest: String::new(),
            extra_cap,
            clean,
            pairs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(label: &str, text: &str) -> TrainDoc {
        TrainDoc {
            label: label.into(),
            text: text.into(),
        }
    }
    fn clean() -> Vec<TrainDoc> {
        (0..7)
            .map(|i| doc("other", &format!("clean {i}")))
            .collect()
    }
    fn fixture() -> (Vec<TrainDoc>, Vec<String>) {
        (
            (0..8)
                .map(|i| {
                    doc(
                        if i % 2 == 0 { "a" } else { "b" },
                        &format!("intent{i} detail{i}"),
                    )
                })
                .collect(),
            ["a", "b", "other"].map(String::from).to_vec(),
        )
    }
    #[test]
    fn composite_cap_after_filter_and_same_pair_control() {
        let (train, labels) = fixture();
        let pool = Pool {
            train: &train,
            labels: &labels,
            held: &["CLEAN 6"],
        };
        let mut docs = clean();
        docs.extend([
            doc("other", "clean 0"),
            doc("unknown", "not a label"),
            doc("a", "intent0 detail0"),
        ]);
        let mut calls = 0;
        let out = pool
            .collect(docs, 5, "fixture", |prompt, _| {
                if calls == 0 {
                    assert_eq!(prompt, "intent0\nintent1\ndetail0\ndetail1");
                }
                calls += 1;
                Ok("b".into())
            })
            .unwrap();
        assert_eq!((out.clean.len(), calls, out.pairs.len()), (5, 2, 2));
        let [b, c] = out.arms();
        assert_eq!(b[5].label, "b");
        assert_eq!(c[5].label, "a");
        assert!(b.iter().zip(c).all(|(x, y)| x.text == y.text));
        assert!(out.pairs.iter().all(|p| {
            p.source_ids[0] != p.source_ids[1]
                && p.source_ids
                    .iter()
                    .all(|s| s.starts_with("massive_intent_en:train:"))
        }));
        let out = pool
            .collect(
                (0..7).map(|i| doc("other", &format!("row {i}"))).collect(),
                7,
                "fixture",
                |_, _| Ok("a".into()),
            )
            .unwrap();
        assert_eq!((out.pairs.len(), out.arms()[0].len()), (3, 10));
    }
    #[test]
    fn composite_blocks_both_sources_and_join_before_draw() {
        let (train, labels) = fixture();
        for held in [
            "prefix INTENT0  detail0 tail",
            "intent1 detail1",
            "intent0 intent1 detail0 detail1",
        ] {
            let pool = Pool {
                train: &train[..2],
                labels: &labels,
                held: &[held],
            };
            assert!(
                pool.collect(clean(), 8, "fixture", |_, _| panic!("leaked to teacher"))
                    .is_err()
            );
        }
    }
    #[test]
    fn composite_requires_raw_label_and_provenance() {
        let (train, labels) = fixture();
        let pool = Pool {
            train: &train,
            labels: &labels,
            held: &[],
        };
        assert!(pool.collect(clean(), 8, " ", |_, _| panic!()).is_err());
        for answer in ["", "A", " b ", "unknown"] {
            assert!(
                pool.collect(clean(), 8, "fixture", |_, _| Ok(answer.into()))
                    .is_err()
            );
        }
        assert!(
            pool.collect(clean(), 8, "fixture", |_, _| Err("offline".into()))
                .is_err()
        );
        assert!(
            pool.collect(clean(), 2, "fixture", |_, _| panic!("no budget"))
                .is_err()
        );
        assert!(
            pool.collect(clean(), 3, "fixture", |_, _| Ok("other".into()))
                .is_err()
        );
    }
}
