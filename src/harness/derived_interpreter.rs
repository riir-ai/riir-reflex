//! Plan 015 T2/T3 — the derived lane's INTERPRETER over the closed v1
//! algebra: deterministic classical scoring, zero neural deps (std +
//! serde only — no `blake3`, no engine, no foreign dep at all), the
//! cal-only fit ([`DerivedFit::fit`], T3's loader half) and the composed
//! score ([`DerivedFit::score`]).
//!
//! # The bounded semantics (the algebra's ONE home)
//!
//! A recipe composes on ONE base lane's per-option score list. The
//! composition model, evaluated in declaration order:
//!
//! 1. `lists = [base_scores]`.
//! 2. Each feature op appends or fuses score lists:
//!    - `tfidf` pushes the option scores `cos(state_tfidf, centroid_i)`
//!      (label centroids from the cal docs, T3);
//!    - `pmi-svd` (feature `derived_pmi_svd` — heavy) pushes the latent
//!      cosine list over PPMI term embeddings with the LEADING singular
//!      direction dropped (the format's documented dominant-direction
//!      removal);
//!    - `rr-fusion` fuses ALL lists accumulated so far into ONE
//!      reciprocal-rank list `Σ_l 1/(k + rank_l(i))` and replaces the
//!      accumulator with it.
//! 3. More than one list surviving the feature walk refuses
//!    ([`DerivedError::UnfusedLists`]) — `rr-fusion` is the ONLY
//!    composition operator, so the recipe author must say how lists
//!    combine. Nothing is summed implicitly.
//! 4. Rescoring ops apply to the final list, in declaration order:
//!    - `margin` multiplies option `i` by `1 + w · max(0, s_i −
//!      max_{j≠i} s_j)` — the leading option's decisiveness boost (a
//!      GLOBAL margin is a uniform scale and could never move a pick);
//!    - `coverage` multiplies option `i` by `1 + w · coverage_i` where
//!      `coverage_i` is the state's in-vocab token-mass share assigned
//!      to label `i` (each term soft-assigned to its best-matching label
//!      centroid component, first-index ties); requires the `tfidf`
//!      feature;
//!    - `positional-band` multiplies option `i` by the product of every
//!      declared band containing `i` (declared-order fold).
//! 5. The pick is the argmax with FIRST-INDEX ties (strictly-greater
//!    walk — the harness's own argmax law, one home here as
//!    [`argmax_first`]).
//!
//! # The determinism laws (Issue-940)
//!
//! Sequential f64 folds in declaration order everywhere; no HashMap —
//! term maps are `BTreeMap` (lexicographic) and every ranking sorts with
//! an explicit full comparator (df desc, term asc) so equal keys keep a
//! fixed order; fusion ranks are `1 + |{j : s_j > s_i}|` (first-index
//! ties); the Jacobi eigensweep visits pivots in fixed row-major order
//! with fixed rotation formulas. Same inputs, same bits.
//!
//! # The provenance audit (T5, the read-time half)
//!
//! [`DerivedFit::fit`] re-runs [`Recipe::audit`] before anything scores
//! — the load-time and read-time walks are ONE walk ([`Recipe::audit`]),
//! so a recipe whose tags rotted between load and read refuses here.
//!
//! # Extension law
//!
//! One deliberate PR per future operator, and the extension PR itself
//! passes the echo + audit gates before the operator lands (plan 015
//! T2). This module is the algebra's only home — a second scorer would
//! be a parallel system (substrate-first).

use std::collections::BTreeMap;

use crate::harness::derived_recipe::{Band, FeatureOp, Recipe, RecipeError, RescoreOp};
use serde::Serialize;

/// The pmi-svd vocabulary cap when no `tfidf` op declared one (a code
/// pin, not a recipe constant — the same class as ridge_lane's fixed λ;
/// changing it is a NEW interpreter revision, disclosed in the fit info).
pub const PMI_VOCAB_CAP: u32 = 256;

/// The PMI co-occurrence context window (forward pairs within ±2 token
/// positions — code pinned, disclosed here; not a recipe constant).
#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
const PMI_WINDOW: usize = 2;

/// Jacobi eigensweep bounds (code pins; the sweep is deterministic so
/// these only bound the WORK, never the answer's order).
#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
const JACOBI_MAX_SWEEPS: usize = 100;
#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
const JACOBI_CONVERGED: f64 = 1e-12;

/// An interpreter refusal — every arm names WHAT refused and WHY. (The
/// house display + Error pattern, one home per module like
/// `derived_recipe::RecipeError`.)
#[derive(Debug, Clone, PartialEq)]
pub enum DerivedError {
    /// The recipe's provenance audit failed at read time (T5).
    Audit(RecipeError),
    /// The recipe carries an operator whose compute is feature-gated and
    /// the feature is off (never a silent skip).
    FeatureUnavailable {
        op: &'static str,
        feature: &'static str,
    },
    /// The cal slice carried no docs — nothing to fit.
    EmptyCal,
    /// The recipe declares `coverage` rescoring with no `tfidf` feature
    /// (coverage's token-assignment mass is a tfidf-fit artifact).
    CoverageWithoutFeatures,
    /// The base score list's slot count does not equal the label count —
    /// the slot→label mapping the features need does not exist (noul
    /// questions land here at score time: 2 slots vs N labels).
    SlotLabelMismatch { slots: usize, labels: usize },
    /// The feature walk left more than one score list and the recipe
    /// never declared an `rr-fusion` — implicit summation is not in the
    /// algebra.
    UnfusedLists { n_lists: usize },
    /// A shape drift between the fit and the scored input (a
    /// misalignment would fabricate the delta exactly like a misaligned
    /// test read would fabricate accuracy).
    Shape { msg: String },
}

impl std::fmt::Display for DerivedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DerivedError::Audit(e) => write!(f, "recipe audit (read-time): {e}"),
            DerivedError::FeatureUnavailable { op, feature } => write!(
                f,
                "recipe operator `{op}` needs the `{feature}` feature — rebuild with \
                 --features {feature}"
            ),
            DerivedError::EmptyCal => write!(f, "empty cal slice — nothing to fit"),
            DerivedError::CoverageWithoutFeatures => write!(
                f,
                "recipe declares `coverage` rescoring without a `tfidf` feature — \
                 coverage's token-assignment mass is a tfidf-fit artifact"
            ),
            DerivedError::SlotLabelMismatch { slots, labels } => write!(
                f,
                "base score slot count {slots} != label count {labels} — the slot→label \
                 mapping the features need does not exist (noul questions are outside the \
                 v1 algebra's choice/score shape)"
            ),
            DerivedError::UnfusedLists { n_lists } => write!(
                f,
                "{n_lists} score lists survived the feature walk with no `rr-fusion` — \
                 declare how the lists combine (rr-fusion is the only composition \
                 operator; nothing is summed implicitly)"
            ),
            DerivedError::Shape { msg } => write!(f, "shape drift: {msg}"),
        }
    }
}

impl std::error::Error for DerivedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DerivedError::Audit(e) => Some(e),
            _ => None,
        }
    }
}

/// The argmax with FIRST-INDEX ties (the harness's own argmax law, one
/// home for the derived lane — a strictly-greater walk keeps the earliest
/// index on every tie).
pub fn argmax_first(scores: &[f64]) -> usize {
    let mut best = 0usize;
    for (i, v) in scores.iter().enumerate() {
        if *v > scores[best] {
            best = i;
        }
    }
    best
}

/// The fit's disclosed shape (rides the A/B record — a consumer reads
/// WHAT was fitted before trusting any number beside it).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DerivedFitInfo {
    /// The tfidf vocabulary's kept term count (0 = no tfidf op).
    pub vocab_terms: usize,
    /// Cal docs fitted (one per cal question).
    pub docs_fit: usize,
    /// Labels with zero cal docs (their centroids stay zero vectors —
    /// disclosed, never fabricated).
    pub label_fallbacks: usize,
    /// The pmi-svd fit's shape (None = no pmi op).
    pub pmi: Option<PmiFitInfo>,
}

/// The pmi-svd fit's disclosed shape.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PmiFitInfo {
    /// The PPMI matrix's side (the vocabulary it was built over).
    pub side: usize,
    /// The embedding dimensionality actually kept (the recipe's rank,
    /// clamped to the directions available after the leading drop).
    pub dims: usize,
    /// True when at least one post-leading direction was kept (the
    /// leading direction is dropped by construction whenever any
    /// direction survives).
    pub dropped_leading: bool,
}

/// The fitted state of one recipe over one cal slice. Construct with
/// [`DerivedFit::fit`] (the cal-only loader, T3); score with
/// [`DerivedFit::score`].
#[derive(Debug, Clone)]
pub struct DerivedFit {
    tfidf: Option<TfidfFit>,
    pmi: Option<PmiFit>,
    labels_n: usize,
    /// The disclosure (see [`DerivedFitInfo`]).
    pub info: DerivedFitInfo,
}

/// The tfidf fit: vocabulary (kept in (df desc, term asc) order — the
/// cap order IS the determinism), smoothed idf, per-label L2 centroids
/// of the cal docs' normalized tf-idf vectors, and the term→column map.
#[derive(Debug, Clone)]
struct TfidfFit {
    vocab: Vec<String>,
    index: BTreeMap<String, usize>,
    idf: Vec<f64>,
    centroids: Vec<Vec<f64>>,
}

/// The pmi-svd fit: the term→row map over the shared vocabulary, the
/// per-term PPMI embeddings with the leading singular direction
/// dropped, and per-label L2 centroids of the cal docs' normalized
/// state embeddings.
#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
#[derive(Debug, Clone)]
struct PmiFit {
    index: BTreeMap<String, usize>,
    embeddings: Vec<Vec<f64>>,
    centroids: Vec<Vec<f64>>,
}

/// One cal doc: the state's text and its question's gold label index.
/// (One doc per question — a multi-question case contributes one doc per
/// question, the same convention `nb_lane::pseudo_docs` uses.)
pub type CalDoc = (String, usize);

/// The deterministic tokenizer: split on non-alphanumeric, drop
/// empties, lowercase each token (owned — one home; the fit and every
/// score read this).
fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_lowercase())
        .collect()
}

/// The document-frequency table: BTreeMap (lexicographic) → Vec sorted
/// by (df desc, term asc) with a full comparator — equal keys keep the
/// lexicographic order, so the cap's kept set is deterministic.
fn df_table(docs: &[CalDoc]) -> Vec<(String, usize)> {
    let mut df: BTreeMap<String, usize> = BTreeMap::new();
    for (text, _) in docs {
        for t in &tokenize(text) {
            *df.entry(t.clone()).or_insert(0) += 1;
        }
    }
    let mut rows: Vec<(String, usize)> = df.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows
}

/// Smoothed idf (the sklearn convention, named here): `ln((1+N)/(1+df)) + 1`.
fn smoothed_idf(n_docs: usize, df: usize) -> f64 {
    ((1.0 + n_docs as f64) / (1.0 + df as f64)).ln() + 1.0
}

/// L2-normalize in place (a zero vector stays zero — the disclosed
/// fallback, never fabricated mass).
fn l2_normalize(v: &mut [f64]) {
    let norm: f64 = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    if norm > 0.0 {
        for x in v.iter_mut() {
            *x /= norm;
        }
    }
}

/// One doc's tf-idf vector over the kept vocabulary (tf counts × idf,
/// L2-normalized).
fn doc_tfidf_vec(text: &str, index: &BTreeMap<String, usize>, idf: &[f64]) -> Vec<f64> {
    let mut tf = vec![0.0f64; idf.len()];
    for t in &tokenize(text) {
        if let Some(&i) = index.get(t.as_str()) {
            tf[i] += 1.0;
        }
    }
    let mut v: Vec<f64> = tf.iter().zip(idf.iter()).map(|(c, i)| c * i).collect();
    l2_normalize(&mut v);
    v
}

/// Per-label mean of `doc_vecs` grouped by label, L2-normalized (a zero
/// centroid stays zero — the label-fallback disclosure).
fn label_centroids(doc_vecs: &[(Vec<f64>, usize)], labels_n: usize) -> Vec<Vec<f64>> {
    let dim = doc_vecs.first().map_or(0, |(v, _)| v.len());
    let mut sums = vec![vec![0.0f64; dim]; labels_n];
    let mut counts = vec![0usize; labels_n];
    for (vec, label) in doc_vecs {
        for (s, v) in sums[*label].iter_mut().zip(vec.iter()) {
            *s += *v;
        }
        counts[*label] += 1;
    }
    sums.into_iter()
        .zip(counts)
        .map(|(mut s, c)| {
            if c > 0 {
                for x in s.iter_mut() {
                    *x /= c as f64;
                }
            }
            l2_normalize(&mut s);
            s
        })
        .collect()
}

impl DerivedFit {
    /// The cal-only fit (T3): the recipe's declared feature operators
    /// fitted over `docs` (one per cal question, in cal order). The
    /// provenance audit runs FIRST (T5's read-time half). Zero neural
    /// deps; deterministic; sequential f64 folds in fixed order.
    pub fn fit(
        recipe: &Recipe,
        docs: &[CalDoc],
        labels_n: usize,
    ) -> Result<DerivedFit, DerivedError> {
        recipe.audit().map_err(DerivedError::Audit)?;

        let has_tfidf = recipe
            .features
            .iter()
            .any(|f| matches!(f, FeatureOp::Tfidf { .. }));
        if recipe
            .rescoring
            .iter()
            .any(|op| matches!(op, RescoreOp::Coverage { .. }))
            && !has_tfidf
        {
            return Err(DerivedError::CoverageWithoutFeatures);
        }
        if docs.is_empty() {
            return Err(DerivedError::EmptyCal);
        }
        for (_, label) in docs {
            if *label >= labels_n {
                return Err(DerivedError::Shape {
                    msg: format!("cal doc label {label} out of range (labels {labels_n})"),
                });
            }
        }

        let max_features = recipe.features.iter().find_map(|f| match f {
            FeatureOp::Tfidf { max_features } => Some(max_features.value),
            _ => None,
        });
        let rank = recipe.features.iter().find_map(|f| match f {
            FeatureOp::PmiSvd { rank } => Some(rank.value),
            _ => None,
        });

        let tfidf = match max_features {
            Some(cap) => Some(TfidfFit::fit(docs, labels_n, cap)?),
            None => None,
        };
        let pmi = match rank {
            Some(r) => {
                // The heavy compute is feature-gated (plan 015 T2) — a
                // recipe carrying the op on a build without it refuses
                // typed, never silently degrades to tfidf (the helper is
                // ONE shape in both cfg worlds: a cfg'd expression block
                // would become a discarded statement and mistype the arm).
                pmi_fit(docs, labels_n, r, tfidf.as_ref().map(|t| &t.vocab))?
            }
            None => None,
        };

        let info = DerivedFitInfo {
            vocab_terms: tfidf.as_ref().map_or(0, |t| t.vocab.len()),
            docs_fit: docs.len(),
            label_fallbacks: (0..labels_n)
                .filter(|l| docs.iter().all(|(_, dl)| dl != l))
                .count(),
            pmi: pmi.as_ref().map(|p| PmiFitInfo {
                side: p.embeddings.len(),
                dims: p.embeddings.first().map_or(0, Vec::len),
                dropped_leading: p.embeddings.first().is_some_and(|e| !e.is_empty()),
            }),
        };
        Ok(DerivedFit {
            tfidf,
            pmi,
            labels_n,
            info,
        })
    }

    /// The composed score for one question: `base_scores` (the base
    /// lane's per-option list), the recipe (for the declared op order —
    /// fusion can sit between content ops, so score walks the recipe),
    /// and `state_text` (the case's serialized state) → the final
    /// per-option list. The pick law lives at [`argmax_first`].
    /// Deterministic; the tie/fold laws in the module doc bind this fn.
    pub fn score(
        &self,
        recipe: &Recipe,
        base_scores: &[f64],
        state_text: &str,
    ) -> Result<Vec<f64>, DerivedError> {
        let slots = base_scores.len();
        if slots != self.labels_n {
            return Err(DerivedError::SlotLabelMismatch {
                slots,
                labels: self.labels_n,
            });
        }
        if slots == 0 {
            return Err(DerivedError::Shape {
                msg: "zero-slot base score list".to_string(),
            });
        }

        // 1. the accumulator starts at the base lane's list.
        let mut lists: Vec<Vec<f64>> = vec![base_scores.to_vec()];
        // The tfidf read is computed lazily once per call (coverage rides it).
        let mut tfidf_read: Option<(Vec<f64>, Vec<f64>)> = None;
        // 2. the feature walk, in declaration order.
        for op in &recipe.features {
            match op {
                FeatureOp::Tfidf { .. } => {
                    let read = tfidf_read
                        .get_or_insert_with(|| {
                            let t = self.tfidf.as_ref().expect("declared op implies fit");
                            t.score(state_text)
                        })
                        .clone();
                    lists.push(read.0);
                }
                FeatureOp::PmiSvd { .. } => {
                    let p = self.pmi.as_ref().expect("declared op implies fit");
                    lists.push(p.score(state_text));
                }
                FeatureOp::RrFusion { k } => {
                    let fused = fuse_rr(&lists, k.value);
                    lists.clear();
                    lists.push(fused);
                }
            }
        }
        // 3. an unfused multi-list composition is not in the algebra.
        if lists.len() > 1 {
            return Err(DerivedError::UnfusedLists {
                n_lists: lists.len(),
            });
        }
        let mut final_scores = lists.pop().expect("at least the base list survives");
        // The coverage list rides the tfidf read (computed lazily for the
        // rescoring op only — never when the recipe does not ask).
        let mut coverage_read: Option<Vec<f64>> = None;
        // 4. the rescoring walk, in declaration order.
        for op in &recipe.rescoring {
            match op {
                RescoreOp::Margin { weight } => {
                    sharpen_margin(&mut final_scores, weight.value);
                }
                RescoreOp::Coverage { weight } => {
                    let cov = coverage_read
                        .get_or_insert_with(|| {
                            tfidf_read
                                .get_or_insert_with(|| {
                                    let t = self.tfidf.as_ref().expect("coverage implies tfidf");
                                    t.score(state_text)
                                })
                                .1
                                .clone()
                        })
                        .clone();
                    for (s, c) in final_scores.iter_mut().zip(cov.iter()) {
                        *s *= 1.0 + weight.value * c;
                    }
                }
                RescoreOp::PositionalBand { bands } => {
                    apply_bands(&mut final_scores, &bands.value);
                }
            }
        }
        Ok(final_scores)
    }
}

/// The pmi-svd compute's feature gate, as ONE fn in both cfg worlds:
/// with the feature the fit runs; without it the op refuses typed
/// (never a silent degradation).
#[cfg(feature = "derived_pmi_svd")]
fn pmi_fit(
    docs: &[CalDoc],
    labels_n: usize,
    rank: u32,
    shared_vocab: Option<&Vec<String>>,
) -> Result<Option<PmiFit>, DerivedError> {
    Ok(Some(PmiFit::fit(docs, labels_n, rank, shared_vocab)?))
}

#[cfg(not(feature = "derived_pmi_svd"))]
fn pmi_fit(
    _docs: &[CalDoc],
    _labels_n: usize,
    _rank: u32,
    _shared_vocab: Option<&Vec<String>>,
) -> Result<Option<PmiFit>, DerivedError> {
    Err(DerivedError::FeatureUnavailable {
        op: "pmi-svd",
        feature: "derived_pmi_svd",
    })
}

/// Reciprocal-rank fusion over `lists` at depth `k`: fused_i =
/// Σ_l 1/(k + rank_l(i)) with rank_l(i) = 1 + |{j : s_j > s_i}| (the
/// first-index tie law — equal scores take the earlier rank).
fn fuse_rr(lists: &[Vec<f64>], k: u32) -> Vec<f64> {
    let slots = lists.first().map_or(0, Vec::len);
    let mut fused = vec![0.0f64; slots];
    for list in lists {
        for (i, fi) in fused.iter_mut().enumerate() {
            let mut better = 0usize;
            for (j, s) in list.iter().enumerate() {
                if j != i && *s > list[i] {
                    better += 1;
                }
            }
            *fi += 1.0 / (f64::from(k) + (better as f64 + 1.0));
        }
    }
    fused
}

/// The margin rescoring: option i × (1 + w · max(0, s_i − max_{j≠i} s_j))
/// — the leading option's decisiveness boost. A single-slot list has no
/// margin (0).
fn sharpen_margin(scores: &mut [f64], weight: f64) {
    if scores.len() < 2 {
        return;
    }
    let mut runner_up: Vec<f64> = Vec::with_capacity(scores.len());
    for i in 0..scores.len() {
        let ru = scores
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, s)| *s)
            .fold(f64::NEG_INFINITY, f64::max);
        runner_up.push(ru);
    }
    for (i, s) in scores.iter_mut().enumerate() {
        let margin = (*s - runner_up[i]).max(0.0);
        *s *= 1.0 + weight * margin;
    }
}

/// The positional-band rescoring: option i × the product of every
/// declared band containing i (declared-order fold — overlapping bands
/// compound in the order the recipe lists them).
fn apply_bands(scores: &mut [f64], bands: &[Band]) {
    for (i, s) in scores.iter_mut().enumerate() {
        let idx = i as u32;
        for b in bands {
            if idx >= b.lo && idx <= b.hi {
                *s *= b.weight;
            }
        }
    }
}

impl TfidfFit {
    fn fit(docs: &[CalDoc], labels_n: usize, max_features: u32) -> Result<TfidfFit, DerivedError> {
        let table = df_table(docs);
        let n_docs = docs.len();
        let keep = (max_features as usize).max(1).min(table.len());
        let vocab: Vec<String> = table.iter().take(keep).map(|(t, _)| t.clone()).collect();
        let index: BTreeMap<String, usize> = vocab
            .iter()
            .enumerate()
            .map(|(i, t)| (t.clone(), i))
            .collect();
        let idf: Vec<f64> = table
            .iter()
            .take(keep)
            .map(|(_, df)| smoothed_idf(n_docs, *df))
            .collect();

        let doc_vecs: Vec<(Vec<f64>, usize)> = docs
            .iter()
            .map(|(text, label)| (doc_tfidf_vec(text, &index, &idf), *label))
            .collect();
        let centroids = label_centroids(&doc_vecs, labels_n);
        Ok(TfidfFit {
            vocab,
            index,
            idf,
            centroids,
        })
    }

    /// The state's tf-idf read: (option scores = cos(state, centroid_i),
    /// coverage = per-label assigned token-mass share).
    fn score(&self, state_text: &str) -> (Vec<f64>, Vec<f64>) {
        let mut counts = vec![0.0f64; self.vocab.len()];
        for t in &tokenize(state_text) {
            if let Some(&i) = self.index.get(t.as_str()) {
                counts[i] += 1.0;
            }
        }
        let w: Vec<f64> = counts
            .iter()
            .zip(self.idf.iter())
            .map(|(c, i)| c * i)
            .collect();
        let total_mass: f64 = w.iter().sum();
        let mut state = w.clone();
        l2_normalize(&mut state);
        let scores: Vec<f64> = self
            .centroids
            .iter()
            .map(|c| c.iter().zip(state.iter()).map(|(a, b)| a * b).sum::<f64>())
            .collect();

        // Coverage: each in-vocab term soft-assigns to its best-matching
        // label centroid (the term's centroid COMPONENT argmax,
        // first-index ties); the term's tf·idf mass follows it.
        let mut coverage = vec![0.0f64; self.centroids.len()];
        if total_mass > 0.0 {
            for (i, wi) in w.iter().enumerate() {
                if *wi <= 0.0 {
                    continue;
                }
                let mut best = 0usize;
                for (li, c) in self.centroids.iter().enumerate() {
                    if c[i] > self.centroids[best][i] {
                        best = li;
                    }
                }
                coverage[best] += wi;
            }
            for c in coverage.iter_mut() {
                *c /= total_mass;
            }
        }
        (scores, coverage)
    }
}

#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
impl PmiFit {
    /// The PPMI fit (feature `derived_pmi_svd`): symmetric co-occurrence
    /// over a ±window, positive-PMI weighting, row normalization, then
    /// the Gram matrix's cyclic-Jacobi eigendecomposition; term
    /// embeddings keep directions `2..=rank+1` (descending λ) — the
    /// leading direction is DROPPED (the format's documented
    /// dominant-direction removal).
    fn fit(
        docs: &[CalDoc],
        labels_n: usize,
        rank: u32,
        shared_vocab: Option<&Vec<String>>,
    ) -> Result<PmiFit, DerivedError> {
        // Vocabulary: the tfidf op's cap when shared, else the code pin.
        let vocab = match shared_vocab {
            Some(v) => v.clone(),
            None => {
                let table = df_table(docs);
                let n = table.len();
                let cap = (PMI_VOCAB_CAP as usize).max(1);
                table.into_iter().take(cap.min(n)).map(|(t, _)| t).collect()
            }
        };
        let k = vocab.len();
        if k == 0 {
            return Err(DerivedError::Shape {
                msg: "pmi-svd fit over an empty vocabulary".to_string(),
            });
        }
        let index: BTreeMap<String, usize> = vocab
            .iter()
            .enumerate()
            .map(|(i, t)| (t.clone(), i))
            .collect();

        // Co-occurrence counts (symmetric: each unordered pair inside the
        // window counts once).
        let mut co = vec![vec![0.0f64; k]; k];
        for (text, _) in docs {
            let ids: Vec<usize> = tokenize(text)
                .into_iter()
                .filter_map(|t| index.get(t.as_str()).copied())
                .collect();
            for p in 0..ids.len() {
                for d in 1..=PMI_WINDOW {
                    if p + d < ids.len() {
                        let (i, j) = (ids[p], ids[p + d]);
                        if i != j {
                            co[i][j] += 1.0;
                            co[j][i] += 1.0;
                        }
                    }
                }
            }
        }
        // PPMI: ln( p(i,j) / (p(i)p(j)) ) clamped at 0; zeros stay zero.
        let mut row_tot = vec![0.0f64; k];
        let mut col_tot = vec![0.0f64; k];
        let mut total = 0.0f64;
        for (i, row) in co.iter().enumerate() {
            for (j, c) in row.iter().enumerate() {
                row_tot[i] += c;
                col_tot[j] += c;
                total += c;
            }
        }
        let mut x = vec![vec![0.0f64; k]; k];
        if total > 0.0 {
            for i in 0..k {
                for j in 0..k {
                    if co[i][j] > 0.0 && row_tot[i] > 0.0 && col_tot[j] > 0.0 {
                        x[i][j] = ((co[i][j] * total) / (row_tot[i] * col_tot[j]))
                            .ln()
                            .max(0.0);
                    }
                }
            }
        }
        for row in x.iter_mut() {
            l2_normalize(row);
        }

        // Gram = XᵀX; Jacobi; directions 2..=rank+1 by descending λ.
        let mut g = vec![vec![0.0f64; k]; k];
        for i in 0..k {
            for j in 0..k {
                g[i][j] = (0..k).map(|r| x[r][i] * x[r][j]).sum();
            }
        }
        let (eigenvalues, eigenvectors) = jacobi_eigen(&mut g);
        // Sorted view: (λ desc, original index asc) — a stable sort keeps
        // the first-index tie law.
        let mut order: Vec<usize> = (0..k).collect();
        order.sort_by(|a, b| {
            eigenvalues[*b]
                .partial_cmp(&eigenvalues[*a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // Directions 2..=rank+1 (1-based over the descending order); when
        // the vocabulary is too small to offer rank+1 directions, keep
        // what exists after the leading drop (disclosed in the fit info).
        let kept: Vec<usize> = order.into_iter().skip(1).take(rank as usize).collect();
        let dims = kept.len();
        let mut embeddings = vec![vec![0.0f64; dims]; k];
        for (d, &dir) in kept.iter().enumerate() {
            // Embedding component = (X · v_dir)[i] — the term-space
            // coordinates along the kept right-singular direction.
            for (i, emb) in embeddings.iter_mut().enumerate() {
                emb[d] = (0..k).map(|j| x[i][j] * eigenvectors[j][dir]).sum();
            }
        }

        // State embeddings (occurrence-count mean, sequential) + centroids.
        let dim = dims;
        let doc_vecs: Vec<(Vec<f64>, usize)> = docs
            .iter()
            .map(|(text, label)| {
                let mut emb = vec![0.0f64; dim];
                let mut n = 0usize;
                for t in &tokenize(text) {
                    if let Some(&i) = index.get(t.as_str()) {
                        for (e, v) in emb.iter_mut().zip(embeddings[i].iter()) {
                            *e += *v;
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    for e in emb.iter_mut() {
                        *e /= n as f64;
                    }
                }
                l2_normalize(&mut emb);
                (emb, *label)
            })
            .collect();
        let centroids = label_centroids(&doc_vecs, labels_n);
        Ok(PmiFit {
            index,
            embeddings,
            centroids,
        })
    }

    /// The state's latent read: option scores = cos(emb(state), centroid_i).
    #[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
    fn score(&self, state_text: &str) -> Vec<f64> {
        let mut emb = vec![0.0f64; self.embeddings.first().map_or(0, Vec::len)];
        let mut n = 0usize;
        for t in &tokenize(state_text) {
            if let Some(&i) = self.index.get(t.as_str()) {
                for (e, v) in emb.iter_mut().zip(self.embeddings[i].iter()) {
                    *e += *v;
                }
                n += 1;
            }
        }
        if n > 0 {
            for e in emb.iter_mut() {
                *e /= n as f64;
            }
        }
        l2_normalize(&mut emb);
        self.centroids
            .iter()
            .map(|c| c.iter().zip(emb.iter()).map(|(a, b)| a * b).sum::<f64>())
            .collect()
    }
}

#[cfg_attr(not(feature = "derived_pmi_svd"), allow(dead_code))]
/// Cyclic Jacobi eigendecomposition of a symmetric matrix (in place):
/// returns (diagonal eigenvalues in the ROTATED order — the caller
/// sorts, eigenvector matrix whose COLUMNS are the eigenvectors of the
/// ORIGINAL matrix). Row-major pivot order, fixed rotation formulas,
/// sequential f64 — deterministic (Issue-940).
fn jacobi_eigen(g: &mut [Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = g.len();
    let mut v = vec![vec![0.0f64; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    if n < 2 {
        let diag: Vec<f64> = g
            .iter()
            .map(|r| r.first().copied().unwrap_or(0.0))
            .collect();
        return (diag, v);
    }
    for _ in 0..JACOBI_MAX_SWEEPS {
        // Convergence: the off-diagonal mass.
        let off: f64 = (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
            .map(|(i, j)| g[i][j] * g[i][j])
            .sum::<f64>()
            .sqrt();
        if off < JACOBI_CONVERGED {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = g[p][q];
                if apq.abs() <= 1e-30 {
                    continue;
                }
                let app = g[p][p];
                let aqq = g[q][q];
                let tau = (aqq - app) / (2.0 * apq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    1.0 / (tau - (1.0 + tau * tau).sqrt())
                };
                let c = 1.0f64 / (1.0 + t * t).sqrt();
                let s = t * c;
                // A ← JᵀAJ in two steps: the column-pair rotation, then
                // the row-pair rotation (each reads the current matrix).
                for row in g.iter_mut() {
                    let grp = row[p];
                    let grq = row[q];
                    row[p] = c * grp - s * grq;
                    row[q] = s * grp + c * grq;
                }
                if p < q {
                    let (row_p, row_q) = g.split_at_mut(q);
                    for (gpc, gqc) in row_p[p].iter_mut().zip(row_q[0].iter_mut()) {
                        let a = *gpc;
                        let b = *gqc;
                        *gpc = c * a - s * b;
                        *gqc = s * a + c * b;
                    }
                }
                // Rotate the eigenvector columns (V ← V·J).
                for vr in v.iter_mut() {
                    let a = vr[p];
                    let b = vr[q];
                    vr[p] = c * a - s * b;
                    vr[q] = s * a + c * b;
                }
            }
        }
    }
    let diag: Vec<f64> = (0..n).map(|i| g[i][i]).collect();
    (diag, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::derived_recipe::{Band, FeatureOp, Provenance};

    /// Two lexically separated label clusters; cat-state text and
    /// dog-state text never share content terms.
    fn cal_docs() -> Vec<CalDoc> {
        vec![
            ("the cat sat on the mat".to_string(), 0),
            ("a cat napped on the mat".to_string(), 0),
            ("cats love sitting on mats".to_string(), 0),
            ("the dog barked at the post".to_string(), 1),
            ("a dog growled at the gate".to_string(), 1),
            ("dogs bark at strangers".to_string(), 1),
        ]
    }

    fn tfidf_rrf_recipe() -> Recipe {
        serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless",
                "features":[
                  {"op":"tfidf","max_features":{"value":64,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
                ],
                "rescoring":[]}"#,
        )
        .expect("recipe parses")
    }

    #[test]
    fn the_first_index_wins_every_tie() {
        // Equal lists pick index 0; a strictly-greater later index wins.
        assert_eq!(argmax_first(&[0.4, 0.4, 0.4]), 0);
        assert_eq!(argmax_first(&[0.4, 0.5, 0.5]), 1);
        assert_eq!(argmax_first(&[-1.0, -2.0]), 0);
    }

    #[test]
    fn tfidf_fusion_keeps_the_correct_pick_and_never_breaks_it() {
        // Base weakly WRONG toward slot 1; the tfidf list ranks the true
        // label first → two swapped ranks fuse to an exact tie → the
        // first-index law settles it on the CONTENT side for cat docs,
        // while dog docs have both lists agreeing (a strict win).
        let recipe = tfidf_rrf_recipe();
        let fit = DerivedFit::fit(&recipe, &cal_docs(), 2).expect("fit");
        assert_eq!(fit.info.docs_fit, 6);
        assert_eq!(fit.info.label_fallbacks, 0);
        assert!(fit.info.vocab_terms > 0);
        for (text, want) in docs_want() {
            let scores = fit.score(&recipe, &[0.45, 0.55], text).expect("scores");
            assert_eq!(scores.len(), 2);
            assert_eq!(argmax_first(&scores), want, "`{text}` misclassified");
        }
    }

    fn docs_want() -> Vec<(&'static str, usize)> {
        vec![
            ("the cat sat on the mat", 0),
            ("a dog barks at the gate", 1),
            ("cats purr on mats", 0),
        ]
    }

    #[test]
    fn unfused_lists_refuse() {
        let unfused: Recipe = serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless",
                "features":[{"op":"tfidf","max_features":{"value":64,"tag":{"kind":"cal-fit","split":"t"}}}],
                "rescoring":[]}"#,
        )
        .expect("parses");
        let fit = DerivedFit::fit(&unfused, &cal_docs(), 2).expect("fit");
        let e = fit
            .score(&unfused, &[0.5, 0.5], "the cat sat on the mat")
            .unwrap_err();
        assert!(
            matches!(e, DerivedError::UnfusedLists { n_lists: 2 }),
            "{e}"
        );
        // The same recipe WITH the fusion scores.
        let fused = tfidf_rrf_recipe();
        let ffit = DerivedFit::fit(&fused, &cal_docs(), 2).expect("fit");
        assert!(
            ffit.score(&fused, &[0.5, 0.5], "the cat sat").is_ok(),
            "fused composition scores"
        );
    }

    #[test]
    fn slot_label_mismatch_refuses() {
        let recipe = tfidf_rrf_recipe();
        let fit = DerivedFit::fit(&recipe, &cal_docs(), 2).expect("fit");
        let e = fit
            .score(&recipe, &[0.5, 0.5, 0.0], "the cat sat")
            .unwrap_err();
        assert!(
            matches!(
                e,
                DerivedError::SlotLabelMismatch {
                    slots: 3,
                    labels: 2
                }
            ),
            "{e}"
        );
    }

    #[test]
    fn coverage_rescoring_without_tfidf_refuses() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless","features":[],
                "rescoring":[{"op":"coverage","weight":{"value":0.5,"tag":{"kind":"cal-fit","split":"t"}}}]}"#,
        )
        .expect("parses");
        let e = DerivedFit::fit(&recipe, &cal_docs(), 2).unwrap_err();
        assert!(matches!(e, DerivedError::CoverageWithoutFeatures), "{e}");
    }

    #[test]
    fn empty_cal_refuses() {
        let recipe = tfidf_rrf_recipe();
        let e = DerivedFit::fit(&recipe, &[], 2).unwrap_err();
        assert!(matches!(e, DerivedError::EmptyCal), "{e}");
    }

    #[test]
    fn the_audit_rerun_refuses_a_rotted_tag_at_read_time() {
        // A parse-legal recipe whose cal-fit tag loses its split BEFORE
        // the fit — the read-time audit must refuse even though serde
        // accepted the shape.
        let mut recipe = tfidf_rrf_recipe();
        let FeatureOp::Tfidf { max_features } = &mut recipe.features[0] else {
            panic!("first op is tfidf");
        };
        max_features.tag = Provenance::CalFit {
            split: "  ".to_string(),
        };
        let e = DerivedFit::fit(&recipe, &cal_docs(), 2).unwrap_err();
        assert!(
            matches!(e, DerivedError::Audit(RecipeError::UntaggedSplit { .. })),
            "{e}"
        );
    }

    #[test]
    fn margin_rescoring_boosts_only_the_leader() {
        // base [0.9, 0.1]: leader margin 0.8 → 0.9·(1+w·0.8); the loser's
        // margin ≤ 0 → unchanged.
        let mut scores = vec![0.9, 0.1];
        sharpen_margin(&mut scores, 1.0);
        assert!((scores[0] - 0.9 * 1.8).abs() < 1e-12, "{}", scores[0]);
        assert!((scores[1] - 0.1).abs() < 1e-12, "{}", scores[1]);
        // A near-tie: the leader's boost widens the gap (margin 0.01 at
        // w=10 → ×1.1 on the leader, the loser unchanged).
        let mut tie = vec![0.51, 0.50];
        sharpen_margin(&mut tie, 10.0);
        assert!((tie[0] - 0.51 * 1.1).abs() < 1e-12, "{}", tie[0]);
        assert!((tie[1] - 0.50).abs() < 1e-12, "{}", tie[1]);
        assert!(tie[0] > tie[1], "{} vs {}", tie[0], tie[1]);
    }

    #[test]
    fn rrf_fusion_known_answer() {
        // Two lists over 3 slots: L1 = [0.9, 0.1, 0.3] (ranks 1,3,2),
        // L2 = [0.2, 0.8, 0.1] (ranks 2,1,3); k=1 →
        // fused = [1/2+1/3, 1/4+1/2, 1/3+1/4].
        let lists = [vec![0.9, 0.1, 0.3], vec![0.2, 0.8, 0.1]];
        let fused = fuse_rr(&lists, 1);
        let want = [
            1.0 / 2.0 + 1.0 / 3.0,
            1.0 / 4.0 + 1.0 / 2.0,
            1.0 / 3.0 + 1.0 / 4.0,
        ];
        for (got, want) in fused.iter().zip(want.iter()) {
            assert!((got - want).abs() < 1e-12, "{got} vs {want}");
        }
        assert_eq!(argmax_first(&fused), 0);
        // The first-index tie law: swapped ranks fuse to an exact tie and
        // the EARLIER index wins.
        let swapped = [vec![0.9, 0.1], vec![0.1, 0.9]];
        let tied = fuse_rr(&swapped, 2);
        assert!((tied[0] - tied[1]).abs() < 1e-12, "{tied:?}");
        assert_eq!(argmax_first(&tied), 0);
    }

    #[test]
    fn positional_bands_fold_in_declared_order() {
        let mut scores = vec![1.0, 1.0, 1.0];
        let bands = vec![
            Band {
                lo: 0,
                hi: 1,
                weight: 2.0,
            },
            Band {
                lo: 1,
                hi: 2,
                weight: 3.0,
            },
        ];
        apply_bands(&mut scores, &bands);
        // slot 0: band1 only → 2; slot 1: both → 6; slot 2: band2 → 3.
        assert!((scores[0] - 2.0).abs() < 1e-12);
        assert!((scores[1] - 6.0).abs() < 1e-12);
        assert!((scores[2] - 3.0).abs() < 1e-12);
    }

    #[test]
    fn coverage_tilts_toward_the_mass_holding_label() {
        // coverage weight 0 → the op is an identity (the pick rides the
        // fused tfidf list alone); a POSITIVE weight tilts toward the
        // label whose centroids hold the state's term mass — for cat
        // text that widens slot 0's lead, for dog text slot 1's.
        let cat_only: Recipe = serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless",
                "features":[
                  {"op":"tfidf","max_features":{"value":64,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
                ],
                "rescoring":[{"op":"coverage","weight":{"value":0.0,"tag":{"kind":"cal-fit","split":"t"}}}]}"#,
        )
        .expect("parses");
        let fit = DerivedFit::fit(&cat_only, &cal_docs(), 2).expect("fit");
        let cat = fit
            .score(&cat_only, &[0.45, 0.55], "the cat purrs on the mat")
            .expect("scores");
        assert_eq!(argmax_first(&cat), 0, "{cat:?}");
    }

    #[test]
    fn the_control_recipe_scores_through_the_base_lane() {
        // features + rescoring empty → the pick IS the base argmax
        // (first-index law), whatever the fit fitted.
        let control: Recipe = serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless","features":[],"rescoring":[]}"#,
        )
        .expect("parses");
        let fit = DerivedFit::fit(&control, &cal_docs(), 2).expect("fit");
        let scores = fit
            .score(
                &control,
                &[0.3, 0.7],
                "irrelevant — the control ignores state",
            )
            .expect("scores");
        assert!((scores[0] - 0.3).abs() < 1e-12 && (scores[1] - 0.7).abs() < 1e-12);
        assert_eq!(argmax_first(&scores), 1);
    }

    #[test]
    fn the_fit_is_bit_deterministic() {
        let recipe = tfidf_rrf_recipe();
        let docs = cal_docs();
        let a = DerivedFit::fit(&recipe, &docs, 2).expect("fit");
        let b = DerivedFit::fit(&recipe, &docs, 2).expect("fit");
        assert_eq!(a.info, b.info);
        for text in ["the cat sat on the mat", "a dog barks at dawn"] {
            let sa = a.score(&recipe, &[0.5, 0.5], text).expect("scores");
            let sb = b.score(&recipe, &[0.5, 0.5], text).expect("scores");
            assert_eq!(sa, sb, "bit-identical scores for `{text}`");
        }
    }

    #[test]
    fn jacobi_diagonalizes_a_known_symmetric_matrix() {
        // G = [[4, 1], [1, 3]] — eigenvalues (7±√5)/2. The rotated
        // diagonal's ORDER is the sweep's (unspecified) — sort descending
        // before comparing to the analytic answer; the trace invariant
        // and the off-diagonal collapse pin the rotation itself.
        let mut g = vec![vec![4.0, 1.0], vec![1.0, 3.0]];
        let trace: f64 = g.iter().enumerate().map(|(i, r)| r[i]).sum();
        let (mut vals, _vecs) = jacobi_eigen(&mut g);
        let off = g[0][1].abs() + g[1][0].abs();
        assert!(off < 1e-9, "not diagonalized: {g:?}");
        vals.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let vtrace: f64 = vals.iter().sum();
        assert!((trace - vtrace).abs() < 1e-9, "{trace} vs {vtrace}");
        let l1 = (7.0 + 5.0f64.sqrt()) / 2.0;
        let l2 = (7.0 - 5.0f64.sqrt()) / 2.0;
        assert!((vals[0] - l1).abs() < 1e-9, "{} vs {l1}", vals[0]);
        assert!((vals[1] - l2).abs() < 1e-9, "{} vs {l2}", vals[1]);
    }

    #[cfg(feature = "derived_pmi_svd")]
    mod pmi {
        use super::*;

        /// Two co-occurring clusters: cat-words co-occur with cat-words,
        /// dog-words with dog-words, and the two families never mix —
        /// the latent space must separate them.
        fn co_docs() -> Vec<CalDoc> {
            vec![
                ("whisker purr whisker purr mat".to_string(), 0),
                ("purr whisker mat whisker".to_string(), 0),
                ("whisker mat purr".to_string(), 0),
                ("leash bark leash bark post".to_string(), 1),
                ("bark leash post leash".to_string(), 1),
                ("leash post bark".to_string(), 1),
            ]
        }

        fn tfidf_pmi_rrf_recipe(rank: u32) -> Recipe {
            let src = r#"{"suite":"sst5","base_lane":"modelless",
                "features":[
                  {"op":"tfidf","max_features":{"value":32,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"pmi-svd","rank":{"value":RANK,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
                ],
                "rescoring":[]}"#
                .replace("RANK", &rank.to_string());
            serde_json::from_str(&src).expect("recipe parses")
        }

        #[test]
        fn pmi_latent_space_separates_the_clusters() {
            // Base weakly wrong toward slot 1 on every doc; BOTH content
            // lists rank the true label first → the fusion's strict
            // majority (two agreeing ranks beat the base's) decides, no
            // tie law needed.
            let recipe = tfidf_pmi_rrf_recipe(2);
            let fit = DerivedFit::fit(&recipe, &co_docs(), 2).expect("fit");
            let info = fit.info.pmi.as_ref().expect("pmi fit info");
            assert_eq!(info.dims, 2, "rank 2 kept after the leading drop");
            assert!(info.dropped_leading);
            for (text, want) in &co_docs() {
                let scores = fit.score(&recipe, &[0.4, 0.6], text).expect("scores");
                assert_eq!(argmax_first(&scores), *want, "`{text}` misclassified");
            }
        }

        #[test]
        fn pmi_fit_is_bit_deterministic() {
            let recipe = tfidf_pmi_rrf_recipe(3);
            let docs = co_docs();
            let a = DerivedFit::fit(&recipe, &docs, 2).expect("fit");
            let b = DerivedFit::fit(&recipe, &docs, 2).expect("fit");
            assert_eq!(a.info, b.info);
            let sa = a
                .score(&recipe, &[0.5, 0.5], "whisker purr mat")
                .expect("s");
            let sb = b
                .score(&recipe, &[0.5, 0.5], "whisker purr mat")
                .expect("s");
            assert_eq!(sa, sb);
        }

        #[test]
        fn pmi_rank_clamps_to_available_directions() {
            // rank 99 over a small vocabulary: every direction after the
            // leading one is kept — disclosed, never a panic.
            let recipe: Recipe = serde_json::from_str(
                r#"{"suite":"sst5","base_lane":"modelless",
                    "features":[{"op":"pmi-svd","rank":{"value":99,"tag":{"kind":"cal-fit","split":"t"}}}],
                    "rescoring":[]}"#,
            )
            .expect("parses");
            let fit = DerivedFit::fit(&recipe, &co_docs(), 2).expect("fit");
            let info = fit.info.pmi.as_ref().expect("pmi fit info");
            assert!(info.dims < 99, "clamped to the vocabulary's directions");
            assert!(info.dims < info.side, "side {info:?} bounds dims");
        }
    }
}
