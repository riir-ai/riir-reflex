//! Metric definitions ported verbatim from `.docs/02_protocols/laya_bench_protocols.md` §5
//! (Plan 603 T1.5). Pure f64 math over already-calibrated probabilities — no
//! engine, no laya, no I/O, no sibling imports. Every public function is a
//! known-answer unit test target in `tests/harness_units.rs`.
//!
//! Divergences from the Python reference (all deliberate, all tiny):
//! - sorts are Rust `sort_by` (stable) where numpy's default argsort is not
//!   stable — tie order is first-index-wins, which is deterministic across
//!   both lanes of THIS harness;
//! - cross-language FP summation order can differ in the last ulp from
//!   numpy; the protocol compares lanes that both run THESE functions, so
//!   internal consistency is what carries the comparison.

use std::collections::BTreeMap;

use serde::Serialize;

/// Hard metrics over `(gold_idx, probs)` rows — the §5.1 reference port.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HardMetrics {
    pub n: usize,
    pub accuracy: f64,
    pub macro_f1: f64,
    /// Issue 114 T7 (RAGTruth): the positive-class (index 1) F1 over the
    /// SAME picks — the board's binary rows score the single-class F1
    /// ("always hallucinated · F1"), which macro_f1 does not carry.
    /// Defined only for two-option suites; 0.0 whenever any row carries
    /// ≠2 options (never surfaced for those suites).
    pub positive_f1: f64,
    pub ece: f64,
    pub brier: f64,
    pub nll: f64,
    pub aurc: f64,
    pub mean_confidence: f64,
    pub acc_at_50_coverage: f64,
    pub acc_at_80_coverage: f64,
}

/// Soft-distribution metrics (§5.2): calibrated probs vs the normalized gold
/// soft target (typed-decisions only).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SoftMetrics {
    /// probability the model puts on gold under the soft truth
    pub soft_acc: f64,
    pub brier_soft: f64,
    /// total variation, 0.5 * L1
    pub tv: f64,
    /// KL(gp || pp) with the reference's 1e-12 / 1e4 clips
    pub kl: f64,
}

/// Score metrics (§5.3) for score-type questions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScoreMetrics {
    /// expected level under the calibrated probs: sum(i * p_i)
    pub expected: f64,
    pub mae: f64,
    /// |expected - gold| <= 1.0, as 0.0/1.0 (the reference's float(bool))
    pub within_1: f64,
}

/// One (confidence, correct) calibration observation — the split-conformal
/// calibration set element.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CalibrationPair {
    pub conf: f64,
    pub correct: bool,
}

/// §5.1 `hard_metrics`. `rows` are `(gold_idx, probs)` pairs with None-probs
/// already dropped upstream; non-empty is asserted (the reference would
/// produce a degenerate mean otherwise).
#[must_use]
pub fn hard_metrics(rows: &[(usize, Vec<f64>)]) -> HardMetrics {
    assert!(
        !rows.is_empty(),
        "hard_metrics: non-empty rows required (drop None-probs upstream)"
    );
    let n = rows.len() as f64;

    let mut golds = Vec::with_capacity(rows.len());
    let mut preds = Vec::with_capacity(rows.len());
    let mut confs = Vec::with_capacity(rows.len());
    let mut correct = Vec::with_capacity(rows.len());
    for (gold, probs) in rows {
        assert!(
            !probs.is_empty(),
            "hard_metrics: probability vector must be non-empty"
        );
        assert!(
            *gold < probs.len(),
            "hard_metrics: gold index {gold} out of range for {} probs",
            probs.len()
        );
        let (pred, conf) = argmax_first(probs);
        golds.push(*gold);
        preds.push(pred);
        confs.push(conf);
        correct.push(*gold == pred);
    }

    // argsort(-conf) descending, STABLE (first index wins ties)
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| confs[b].total_cmp(&confs[a]));

    let accuracy = correct.iter().filter(|&&c| c).count() as f64 / n;

    let macro_f1 = macro_f1_of(&golds, &preds);

    // Issue 114 T7: single-class F1 for the binary suites (2-option rows
    // only — the field is meaningless elsewhere and reads 0.0).
    let positive_f1 = if rows.iter().all(|(_, probs)| probs.len() == 2) {
        binary_f1_of(&golds, &preds, 1)
    } else {
        0.0
    };

    let pairs: Vec<(f64, bool)> = confs.iter().copied().zip(correct.iter().copied()).collect();
    let ece = ece_of(&pairs);

    // brier: sum over ALL classes of THAT question's probability vector
    let mut brier = 0.0;
    for (gold, probs) in rows {
        for (c, &p) in probs.iter().enumerate() {
            let d = p - f64::from(c == *gold);
            brier += d * d;
        }
    }
    let brier = brier / n;

    let nll: f64 = rows
        .iter()
        .map(|(gold, probs)| -(probs[*gold].max(1e-12)).ln())
        .sum::<f64>()
        / n;

    // aurc: mean over prefix lengths r=1..n of cum_error(r)/r
    let mut cum_error = 0.0_f64;
    let mut aurc = 0.0_f64;
    for (r, &i) in order.iter().enumerate() {
        if !correct[i] {
            cum_error += 1.0;
        }
        aurc += cum_error / (r as f64 + 1.0);
    }
    let aurc = aurc / n;

    // acc@X% coverage via the ONE law (acc_at_coverage_of) over this run's
    // own confs/correct — the order vector stays for aurc above.
    let acc_at = |frac: f64| -> f64 { acc_at_coverage_of(&confs, &correct, frac) };

    HardMetrics {
        n: rows.len(),
        accuracy,
        macro_f1,
        positive_f1,
        ece,
        brier,
        nll,
        aurc,
        mean_confidence: confs.iter().sum::<f64>() / n,
        acc_at_50_coverage: acc_at(0.5),
        acc_at_80_coverage: acc_at(0.8),
    }
}

/// §5.2 soft metrics. Normalizes the gold soft target to sum 1 (None when the
/// sum is <= 0 — including an empty target); truncates or zero-pads `p_cal`
/// to the target length, renormalizes with the 1e-12 guard.
#[must_use]
pub fn soft_metrics(p_cal: &[f64], gold_soft: &[f64]) -> Option<SoftMetrics> {
    let gp_sum: f64 = gold_soft.iter().sum();
    if gp_sum <= 0.0 {
        return None;
    }
    let gp: Vec<f64> = gold_soft.iter().map(|&v| v / gp_sum).collect();

    let mut pp: Vec<f64> = p_cal.iter().copied().take(gp.len()).collect();
    pp.resize(gp.len(), 0.0);
    let pp_norm = pp.iter().sum::<f64>().max(1e-12);
    for v in &mut pp {
        *v /= pp_norm;
    }

    let soft_acc: f64 = pp.iter().zip(&gp).map(|(&p, &g)| p * g).sum();
    let brier_soft: f64 = pp
        .iter()
        .zip(&gp)
        .map(|(&p, &g)| {
            let d = p - g;
            d * d
        })
        .sum();
    let tv: f64 = 0.5
        * pp.iter()
            .zip(&gp)
            .map(|(&p, &g)| (p - g).abs())
            .sum::<f64>();
    // KL(gp || pp): gp / clip(pp, 1e-12, None), then clip to [1e-12, 1e4]
    let kl: f64 = gp
        .iter()
        .zip(&pp)
        .map(|(&g, &p)| g * (g / p.max(1e-12)).clamp(1e-12, 1e4).ln())
        .sum();

    Some(SoftMetrics {
        soft_acc,
        brier_soft,
        tv,
        kl,
    })
}

/// §5.3 score metrics over the calibrated probability vector.
#[must_use]
pub fn score_metrics(p_cal: &[f64], gold_score: f64) -> ScoreMetrics {
    let expected: f64 = p_cal.iter().enumerate().map(|(i, &p)| i as f64 * p).sum();
    let mae = (expected - gold_score).abs();
    ScoreMetrics {
        expected,
        mae,
        within_1: if mae <= 1.0 { 1.0 } else { 0.0 },
    }
}

/// The split-conformal confidence recalibration floor: for each test score
/// `s`, `c'(s) = (1 + #{i in cal : s_i <= s}) / (n_cal + 1)` — the standard
/// conformal p-value CDF, exchangeability-valid recalibration. This is the
/// "conformal-naive floor" the G1 calibration gate must beat.
///
/// Monotone non-decreasing in `s` by construction (debug-asserted over the
/// s-sorted output); the (n_cal + 1) denominator keeps every value in (0, 1].
#[must_use]
pub fn conformal_naive_floor(cal: &[CalibrationPair], test_confs: &[f64]) -> Vec<f64> {
    let n_cal = cal.len();
    let scores: Vec<f64> = cal.iter().map(|p| p.conf).collect();
    let out: Vec<f64> = test_confs
        .iter()
        .map(|&s| {
            let count = scores.iter().filter(|&&si| si <= s).count();
            let v = (1 + count) as f64 / (n_cal + 1) as f64;
            // (0, 1] by construction (count in [0, n]); the clamp is
            // belt-and-braces per the G1 floor contract.
            v.clamp(1.0 / (n_cal + 1) as f64, 1.0)
        })
        .collect();

    #[cfg(debug_assertions)]
    {
        let mut sorted: Vec<(f64, f64)> = test_confs
            .iter()
            .copied()
            .zip(out.iter().copied())
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in sorted.windows(2) {
            debug_assert!(
                w[0].1 <= w[1].1,
                "conformal floor must be monotone non-decreasing in s"
            );
        }
    }
    out
}

/// acc@X% coverage over a plain (conf, correct) list — the ONE law (the
/// `hard_metrics` argsort extracted, so external consumers — the rethink
/// encoder-lane re-read's emitted cell — compute the identical number).
/// Rows sorted by conf DESCENDING, STABLE (first index wins ties); k =
/// max(1, floor(n*frac)); hits/k.
#[must_use]
pub fn acc_at_coverage_of(confs: &[f64], correct: &[bool], frac: f64) -> f64 {
    assert_eq!(
        confs.len(),
        correct.len(),
        "acc_at_coverage_of: confs/correct must be row-aligned"
    );
    let mut order: Vec<usize> = (0..confs.len()).collect();
    order.sort_by(|&a, &b| confs[b].total_cmp(&confs[a]));
    let k = ((confs.len() as f64) * frac).floor() as usize;
    let k = k.max(1);
    let hits = order.iter().take(k).filter(|&&i| correct[i]).count();
    hits as f64 / k as f64
}

/// The same 15-bin ECE as `hard_metrics`, over a plain (conf, correct) list.
/// Empty input → NaN (the reference convention); an input whose confidences
/// all fall in no bin (e.g. all exactly 0.0) → 0.0.
#[must_use]
pub fn ece_of(pairs: &[(f64, bool)]) -> f64 {
    if pairs.is_empty() {
        return f64::NAN;
    }
    let edges = ece_edges();
    let n = pairs.len() as f64;
    let mut cnt = [0_usize; 15];
    let mut conf_sum = [0.0_f64; 15];
    let mut corr_cnt = [0_usize; 15];
    for &(conf, correct) in pairs {
        if let Some(b) = bin_of(conf, &edges) {
            cnt[b] += 1;
            conf_sum[b] += conf;
            if correct {
                corr_cnt[b] += 1;
            }
        }
    }
    let mut ece = 0.0;
    for b in 0..15 {
        if cnt[b] > 0 {
            let weight = cnt[b] as f64 / n;
            let mean_conf = conf_sum[b] / cnt[b] as f64;
            let mean_acc = corr_cnt[b] as f64 / cnt[b] as f64;
            ece += weight * (mean_conf - mean_acc).abs();
        }
    }
    ece
}

/// Binary log loss over a plain (conf, correct) list — the per-item
/// `-[y·ln(p) + (1−y)·ln(1−p)]` mean. This is the quantity Platt scaling
/// actually minimizes; binned ECE is not. Empty input → NaN (the
/// `ece_of` convention); confidences are clamped to `[1e-12, 1−1e-12]`
/// before the log.
#[must_use]
pub fn nll_of(pairs: &[(f64, bool)]) -> f64 {
    if pairs.is_empty() {
        return f64::NAN;
    }
    const EPS: f64 = 1e-12;
    let n = pairs.len() as f64;
    pairs
        .iter()
        .map(|&(p, y)| {
            let p = p.clamp(EPS, 1.0 - EPS);
            -(if y { p.ln() } else { (1.0 - p).ln() })
        })
        .sum::<f64>()
        / n
}

/// Binary Brier score over a plain (conf, correct) list — the per-item
/// `(p − y)²` mean. Empty input → NaN (the `ece_of` convention).
#[must_use]
pub fn brier_of(pairs: &[(f64, bool)]) -> f64 {
    if pairs.is_empty() {
        return f64::NAN;
    }
    pairs
        .iter()
        .map(|&(p, y)| {
            let d = p - f64::from(y);
            d * d
        })
        .sum::<f64>()
        / pairs.len() as f64
}

/// AUROC of confidence against correctness (issue 047 R6 — the sharpness
/// companion binned ECE needs beside it): the Mann-Whitney U statistic —
/// the fraction of (correct, wrong) pairs whose confidence orders
/// correctly, ties counting ½. 0.5 = no discrimination (a near-constant
/// confidence at the base rate lands here and GAMES binned ECE); 1.0 =
/// every correct item outranks every wrong one. O(n log n) by the rank
/// method over a sorted copy. Empty or single-class input → NaN (no
/// ordering question exists).
#[must_use]
pub fn auroc_of(pairs: &[(f64, bool)]) -> f64 {
    let n_pos = pairs.iter().filter(|(_, ok)| *ok).count();
    let n_neg = pairs.len() - n_pos;
    if n_pos == 0 || n_neg == 0 {
        return f64::NAN;
    }
    // Sort by confidence ascending, carry the label; ranks are 1-based and
    // ties take their AVERAGE rank (the Mann-Whitney tie law).
    let mut idx: Vec<usize> = (0..pairs.len()).collect();
    idx.sort_by(|&a, &b| {
        pairs[a]
            .0
            .partial_cmp(&pairs[b].0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut rank_sum_pos = 0.0_f64;
    let mut i = 0usize;
    while i < idx.len() {
        let mut j = i;
        while j < idx.len() && pairs[idx[j]].0 == pairs[idx[i]].0 {
            j += 1;
        }
        // items i..j share one confidence → average of ranks i+1..j.
        let avg_rank = (i + 1 + j) as f64 / 2.0; // Σ(i+1..=j)/count = (i+1+j)/2
        for &k in &idx[i..j] {
            if pairs[k].1 {
                rank_sum_pos += avg_rank;
            }
        }
        i = j;
    }
    (rank_sum_pos - n_pos as f64 * (n_pos as f64 + 1.0) / 2.0) / (n_pos as f64 * n_neg as f64)
}

/// Brier decomposition over the SAME 15-bin edges `ece_of` uses — the
/// resolution term beside ECE (issue 047 R6):
/// `Brier = reliability − resolution + uncertainty` where
/// `uncertainty = p̄(1−p̄)` (the irreducible term at the base rate),
/// `reliability = Σ (n_b/N)(p̄_b − ȳ_b)²` (binned-in — what ECE measures),
/// `resolution = Σ (n_b/N)(ȳ_b − p̄)²` (does bin membership predict
/// outcome at all — a near-constant confidence has ~zero resolution and
/// passes binned ECE, which is exactly the loophole the companion
/// exists to close). Returns `(brier, resolution, uncertainty)`.
#[must_use]
pub fn brier_resolution_of(pairs: &[(f64, bool)]) -> (f64, f64, f64) {
    if pairs.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let edges = ece_edges();
    let n = pairs.len() as f64;
    let base = pairs.iter().filter(|(_, ok)| *ok).count() as f64 / n;
    let uncertainty = base * (1.0 - base);
    let mut cnt = [0_usize; 15];
    let mut conf_sum = [0.0_f64; 15];
    let mut corr_cnt = [0_usize; 15];
    for &(conf, correct) in pairs {
        if let Some(b) = bin_of(conf, &edges) {
            cnt[b] += 1;
            conf_sum[b] += conf;
            if correct {
                corr_cnt[b] += 1;
            }
        }
    }
    let mut reliability = 0.0;
    let mut resolution = 0.0;
    for b in 0..15 {
        if cnt[b] > 0 {
            let w = cnt[b] as f64 / n;
            let mean_conf = conf_sum[b] / cnt[b] as f64;
            let mean_acc = corr_cnt[b] as f64 / cnt[b] as f64;
            reliability += w * (mean_conf - mean_acc) * (mean_conf - mean_acc);
            resolution += w * (mean_acc - base) * (mean_acc - base);
        }
    }
    (
        reliability - resolution + uncertainty,
        resolution,
        uncertainty,
    )
}

/// The reference ECE bin edges: `np.linspace(0, 1, 16)` — 15 equal bins.
/// Interior edges are `i / 15`; a confidence sitting exactly on an interior
/// edge in exact arithmetic may differ from numpy's `i * (1/15)` by 1 ulp
/// (the knife-edge FP boundary the reference itself has). The exact
/// endpoints match: 0.0 and 1.0 are computed exactly, and binning is
/// left-open/right-closed, so conf 0.0 falls in NO bin and conf 1.0 falls in
/// the last.
#[must_use]
pub fn ece_edges() -> [f64; 16] {
    let mut edges = [0.0_f64; 16];
    for (i, e) in edges.iter_mut().enumerate() {
        *e = i as f64 / 15.0;
    }
    edges
}

/// Index of the `(edges[i], edges[i+1]]` bin containing `conf`, or None.
/// Left-open, right-closed per the reference: a conf exactly ON an edge
/// belongs to the bin it CLOSES (the edge is that bin's upper bound), and
/// `conf == edges[0]` (0.0) falls in no bin.
#[must_use]
pub fn bin_of(conf: f64, edges: &[f64]) -> Option<usize> {
    if edges.len() < 2 {
        return None;
    }
    (0..edges.len() - 1).find(|&i| conf > edges[i] && conf <= edges[i + 1])
}

/// The G1 calibration-gate verdict, spelled out for the tables and the
/// published JSON. `NoClaim` is the honest third state: the calibrator never
/// fitted (`refit` never moved it — the cal window is below the occupancy
/// floor), so the "calibrated vs raw" comparison compares the raw readout
/// against itself and there is no calibration claim to pass or fail. Never
/// read as a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum G1Verdict {
    /// Fitted AND beats both the uncalibrated readout and the conformal floor.
    Pass,
    /// Fitted but fails to beat both — including the identity fit (the
    /// calibrator looked at the evidence and concluded "no correction", which
    /// cannot strictly beat raw; the floor contract judges it).
    Fail,
    /// Nothing was fitted (cal window below the occupancy floor) — no
    /// calibration claim made.
    NoClaim,
}

/// The G1 verdict derivation — pure so the known-answer tests pin it. The
/// bool half is `g1_pass`'s wire-compatible projection (`None` for NoClaim —
/// a lane that fitted nothing must not serialize as a failed gate).
#[must_use]
pub fn g1_verdict_of(
    fitted: bool,
    n_cal_pairs: usize,
    readout_ece_cal: f64,
    readout_ece_raw: f64,
    floor_ece: f64,
) -> (Option<bool>, G1Verdict) {
    if !fitted || n_cal_pairs == 0 {
        return (None, G1Verdict::NoClaim);
    }
    let pass = readout_ece_cal < readout_ece_raw && readout_ece_cal < floor_ece;
    let verdict = if pass {
        G1Verdict::Pass
    } else {
        G1Verdict::Fail
    };
    (Some(pass), verdict)
}

// ── confusion readout (Issue 013 lever-3 probe) ────────────────────────────

/// One confused (gold → prediction) label pair, counted over the forced
/// categorical questions of one suite lane.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConfusionRow {
    pub gold: String,
    pub pred: String,
    pub count: usize,
    /// count / total mispredictions over the counted questions.
    pub share_of_errors: f64,
}

/// Top-K confused pairs from `(gold_key, pred_key)` misprediction rows — the
/// pair-concentration probe behind Issue 013 lever 3 (are a suite's errors
/// pair-structured, i.e. is a fitted pair head worth fitting?). Pure reduce:
/// BTreeMap counting, ties broken by (gold, pred) — deterministic by
/// construction, never a HashMap-order artifact.
#[must_use]
pub fn confusion_top(mispairs: &[(String, String)], top: usize) -> Vec<ConfusionRow> {
    let errors = mispairs.len();
    if errors == 0 {
        return Vec::new();
    }
    let mut counts: std::collections::BTreeMap<(String, String), usize> =
        std::collections::BTreeMap::new();
    for (g, p) in mispairs {
        *counts.entry((g.clone(), p.clone())).or_default() += 1;
    }
    let mut rows: Vec<ConfusionRow> = counts
        .into_iter()
        .map(|((gold, pred), count)| ConfusionRow {
            gold,
            pred,
            count,
            share_of_errors: count as f64 / errors as f64,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.gold.cmp(&b.gold))
            .then_with(|| a.pred.cmp(&b.pred))
    });
    rows.truncate(top);
    rows
}

/// argmax with first-max-wins on ties (np.argmax semantics).
///
/// `pub(crate)`: the floor-parity join (`bm25_floor::floor_parity`) reads
/// the SAME pick law for the floor's rows — one tie rule, one home.
pub(crate) fn argmax_first(probs: &[f64]) -> (usize, f64) {
    let mut best = 0;
    for i in 1..probs.len() {
        if probs[i] > probs[best] {
            best = i;
        }
    }
    (best, probs[best])
}

/// Issue 024 T3: hard accuracy over the eval rows whose CASE carries no
/// leak flag — the same forced-row walk [`hard_metrics`] reads, restricted
/// to the unflagged cases. `rows` = the flattened forced rows in case
/// order (the order `forced_rows` produced); `flagged_case` = one flag per
/// case, `true` = the case is leak-flagged and is DROPPED (the same
/// semantics `scan_eval`'s flags carry — one meaning everywhere, so no
/// call site can silently invert it); `questions_per_case` = one question
/// count per case (their sum MUST equal `rows.len()` — the alignment
/// assertion, never a silent mis-walk). `None` when zero rows remain:
/// nothing measured, never a fabricated rate.
#[must_use]
pub fn subset_accuracy(
    rows: &[(usize, Vec<f64>)],
    flagged_case: &[bool],
    questions_per_case: &[usize],
) -> Option<f64> {
    assert_eq!(
        flagged_case.len(),
        questions_per_case.len(),
        "subset_accuracy: {} leak flags vs {} case question counts — the \
         flags and the case set disagree",
        flagged_case.len(),
        questions_per_case.len()
    );
    assert_eq!(
        questions_per_case.iter().sum::<usize>(),
        rows.len(),
        "subset_accuracy: the case question counts sum to {} but {} forced \
         rows were handed over — the walk would silently mis-align",
        questions_per_case.iter().sum::<usize>(),
        rows.len()
    );
    let (mut kept, mut correct) = (0usize, 0usize);
    let mut row = 0usize;
    for (ci, &q) in questions_per_case.iter().enumerate() {
        let keep = !flagged_case[ci];
        for _ in 0..q {
            let (gold, probs) = &rows[row];
            if keep {
                kept += 1;
                correct += usize::from(*gold == argmax_first(probs).0);
            }
            row += 1;
        }
    }
    (kept > 0).then(|| correct as f64 / kept as f64)
}

#[cfg(test)]
mod subset_accuracy_tests {
    use super::subset_accuracy;

    fn rows() -> Vec<(usize, Vec<f64>)> {
        // 3 cases of 1/2/1 questions; picks correct/WRONG/WRONG/correct.
        vec![
            (0, vec![0.9, 0.1]), // case 0: correct (pick 0)
            (0, vec![0.2, 0.8]), // case 1 q0: WRONG (gold 0, pick 1)
            (1, vec![0.8, 0.2]), // case 1 q1: WRONG (gold 1, pick 0)
            (1, vec![0.3, 0.7]), // case 2: correct (pick 1)
        ]
    }

    #[test]
    fn drops_only_the_flagged_cases() {
        // Flag case 1 (both its rows are wrong) → 2/2 correct among kept.
        let got = subset_accuracy(&rows(), &[false, true, false], &[1, 2, 1]);
        assert_eq!(got, Some(1.0));
        // Flag nothing → 2/4.
        let got = subset_accuracy(&rows(), &[false, false, false], &[1, 2, 1]);
        assert_eq!(got, Some(0.5));
        // Flag a CORRECT case (0) → the kept set drops to 1/3 — the de-leaked
        // read is allowed to be LOWER (the flag is a disclosure, not a boost).
        let got = subset_accuracy(&rows(), &[true, false, false], &[1, 2, 1]);
        assert_eq!(got, Some(1.0 / 3.0));
    }

    #[test]
    fn everything_flagged_is_none_never_a_zero() {
        let got = subset_accuracy(&rows(), &[true, true, true], &[1, 2, 1]);
        assert_eq!(got, None);
    }

    #[test]
    #[should_panic(expected = "mis-align")]
    fn misaligned_counts_refuse_loudly() {
        let _ = subset_accuracy(&rows(), &[false, true], &[1, 2]);
    }

    #[test]
    #[should_panic(expected = "disagree")]
    fn flag_and_case_count_mismatch_refuses() {
        let _ = subset_accuracy(&rows(), &[false, false, false], &[1, 2]);
    }
}

/// Issue 114 T11 (the JDI ladder wave-2 machinery; board rows 9 + 38) —
/// the board's all-sub-answers-exact case scorer (`scoring/index.py` n==1
/// arm): a case passes iff EVERY question's forced pick is exact, scored
/// as the fraction of passing cases; the case chance is the EXACT
/// EXPECTATION ∏(1/kᵢ) over the case's option counts, averaged over cases
/// (the board's `random_exact_case` baseline — chance-baselines.json's
/// kind for both rows; never interchanged with the per-question majority
/// chance [`chance_majority` carries]). The pick is the first-index
/// argmax ([`argmax_first`] — the house tie rule), the fold is sequential
/// in case order, and the option counts ride the questions' own criteria
/// (choice: the criteria entry count; noul/score: 2). Empty input is
/// `None` (nothing measured, never a fabricated rate); misaligned rows
/// refuse loud like [`subset_accuracy`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CaseExactMetrics {
    /// Evaluated cases (the `questions_per_case.len()` the caller handed
    /// over — restated so results.json carries its own denominator).
    pub cases: usize,
    /// Fraction of cases where every question's pick is exact.
    pub exact_accuracy: f64,
    /// Mean over cases of ∏(1/kᵢ) — the board's random whole-case guess
    /// expectation, re-derived from the actual presented options (the §B3
    /// re-derivation law; the board's pinned value stays a reference).
    pub exact_chance: f64,
}

#[must_use]
pub fn case_exact_metrics(
    rows: &[(usize, Vec<f64>)],
    questions_per_case: &[usize],
    options_per_question: &[usize],
) -> Option<CaseExactMetrics> {
    assert_eq!(
        questions_per_case.iter().sum::<usize>(),
        rows.len(),
        "case_exact_metrics: the case question counts sum to {} but {} \
         forced rows were handed over — the walk would silently mis-align",
        questions_per_case.iter().sum::<usize>(),
        rows.len()
    );
    assert_eq!(
        options_per_question.len(),
        rows.len(),
        "case_exact_metrics: {} per-question option counts vs {} forced \
         rows — the k array must pair 1:1 with the rows or the walk would \
         silently mis-align",
        options_per_question.len(),
        rows.len()
    );
    if rows.is_empty() {
        return None;
    }
    let (mut exact_cases, mut chance_sum) = (0usize, 0.0_f64);
    let mut row = 0usize;
    for &q in questions_per_case {
        let mut all_exact = true;
        let mut chance = 1.0_f64;
        for _ in 0..q {
            let (gold, probs) = &rows[row];
            let k = options_per_question[row];
            assert!(
                k >= 1,
                "case_exact_metrics: question {row} carries k={k} — an \
                 option count below 1 cannot be scored"
            );
            let (pick, _) = argmax_first(probs);
            if pick != *gold {
                all_exact = false;
            }
            chance /= k as f64;
            row += 1;
        }
        if all_exact {
            exact_cases += 1;
        }
        chance_sum += chance;
    }
    let cases = questions_per_case.len();
    Some(CaseExactMetrics {
        cases,
        exact_accuracy: exact_cases as f64 / cases as f64,
        exact_chance: chance_sum / cases as f64,
    })
}

#[cfg(test)]
mod case_exact_metrics_tests {
    use super::case_exact_metrics;

    #[test]
    fn all_exact_only_when_every_question_is_right() {
        // Case 0: 2 questions, both exact → passes. Case 1: 1 question,
        // wrong → fails. Case 2: 2 questions, one wrong → fails.
        let rows = vec![
            (0, vec![0.9, 0.1]), // case 0 q0 exact
            (1, vec![0.2, 0.8]), // case 0 q1 exact
            (1, vec![0.9, 0.1]), // case 1 q0 WRONG (argmax 0, gold 1)
            (1, vec![0.3, 0.7]), // case 2 q0 exact
            (1, vec![0.8, 0.2]), // case 2 q1 WRONG (argmax 0, gold 1)
        ];
        let got = case_exact_metrics(&rows, &[2, 1, 2], &[2, 2, 2, 2, 2]).expect("non-empty");
        assert_eq!(got.cases, 3);
        assert!((got.exact_accuracy - 1.0 / 3.0).abs() < 1e-12);
        // chance: case 0 = 1/4, case 1 = 1/2, case 2 = 1/4 → 1/3.
        assert!((got.exact_chance - 1.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn chance_folds_the_option_counts_not_a_flat_half() {
        // One case of two questions: k=4 then k=2 → chance 1/8 regardless
        // of correctness (an exact case here, so accuracy 1.0).
        let rows = vec![(3, vec![0.1, 0.2, 0.3, 0.4]), (1, vec![0.3, 0.7])];
        let got = case_exact_metrics(&rows, &[2], &[4, 2]).expect("non-empty");
        assert!((got.exact_accuracy - 1.0).abs() < 1e-12);
        assert!((got.exact_chance - 0.125).abs() < 1e-12);
    }

    #[test]
    fn first_index_ties_pick_the_first_option() {
        // Tied probs → argmax lands on index 0; gold 0 passes, gold 1 does
        // not (the house first-index tie rule, no tolerance band). Two
        // one-question cases.
        let rows = vec![(0, vec![0.5, 0.5]), (1, vec![0.5, 0.5])];
        let got = case_exact_metrics(&rows, &[1, 1], &[2, 2]).expect("non-empty");
        assert!((got.exact_accuracy - 0.5).abs() < 1e-12);
    }

    #[test]
    fn empty_input_is_none_never_a_zero() {
        assert!(case_exact_metrics(&[], &[], &[]).is_none());
    }

    #[test]
    #[should_panic(expected = "mis-align")]
    fn misaligned_case_counts_refuse_loudly() {
        let rows = vec![(0, vec![1.0, 0.0])];
        let _ = case_exact_metrics(&rows, &[2], &[2]);
    }

    #[test]
    #[should_panic(expected = "mis-align")]
    fn misaligned_option_counts_refuse_loudly() {
        let rows = vec![(0, vec![1.0, 0.0])];
        let _ = case_exact_metrics(&rows, &[1], &[2, 2]);
    }
}

/// Issue 114 R4a queue #7 (board row 31, ChessBench) — the board's
/// best-move scorer accepting all exact reference ties
/// (`chess_score`: `best_move = choice ∈ accepted`, `tie_tolerance: 0.0`)
/// as ONE walk over the forced rows. The accepted set rides the case's
/// `gold[0].soft` vector — gold-side data the encoder never sees (the
/// state is model-visible and would leak the answer): `soft[j] = 1.0`
/// for every accepted move, `0.0` otherwise, so `soft[pick] > 0.0` IS
/// the tie-accepting hit. `gold.idx` stays the board's `expected`
/// (accepted[0], one representative) for the generic `hard` walk and the
/// modal floor; the tie-accepting accuracy is the SUITE metric (the
/// board's primary), never folded into `hard`.
///
/// Encoding laws, all asserted loud: every soft value is exactly 0.0 or
/// 1.0; at least one accepted (`Σsoft ≥ 1.0`); the representative IS
/// accepted (`soft[gold] == 1.0` — the board's own
/// `assert all(chess_score(row, move)["best_move"] for move in accepted)`
/// shape). The pick is the first-index argmax ([`argmax_first`] — the
/// house tie rule). The per-question chance is `1/k` (one legal move
/// among the presented k, the board's random-move baseline); the tie
/// census (share of questions carrying >1 accepted, mean accepted size)
/// rides beside, report-only. Empty input is `None` (nothing measured,
/// never a fabricated rate); misaligned rows/softs refuse loud.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChessMoveMetrics {
    /// Evaluated questions (restated so results.json carries its own
    /// denominator — one question per case on this suite).
    pub n: usize,
    /// Fraction of questions whose pick is ANY accepted (tied-best) move —
    /// the board's primary metric, the tie law verbatim.
    pub best_move_accuracy: f64,
    /// Mean `1/k` over the presented legal moves — the random-move
    /// baseline (the §B3 re-derivation law).
    pub chance: f64,
    /// Share of questions carrying >1 accepted move (the tie census).
    pub tie_share: f64,
    /// Mean accepted-set size over questions (the tie census).
    pub mean_accepted: f64,
}

#[must_use]
pub fn chess_move_metrics(
    rows: &[(usize, Vec<f64>, Vec<f64>)],
    options_per_question: &[usize],
) -> Option<ChessMoveMetrics> {
    assert_eq!(
        options_per_question.len(),
        rows.len(),
        "chess_move_metrics: {} per-question option counts vs {} rows — the \
         k array must pair 1:1 with the rows or the walk would silently \
         mis-align",
        options_per_question.len(),
        rows.len()
    );
    if rows.is_empty() {
        return None;
    }
    let (mut hits, mut chance_sum, mut ties, mut accepted_sum) = (0usize, 0.0_f64, 0usize, 0.0_f64);
    for (row, (gold, probs, soft)) in rows.iter().enumerate() {
        let k = options_per_question[row];
        assert!(
            k >= 2,
            "chess_move_metrics: row {row} carries k={k} — the transform's \
             eligibility floor is 2 legal moves"
        );
        assert_eq!(
            soft.len(),
            probs.len(),
            "chess_move_metrics: row {row} soft len {} vs probs len {} — the \
             accepted-set encoding is misaligned with the presented options",
            soft.len(),
            probs.len()
        );
        let mut accepted = 0usize;
        for (j, s) in soft.iter().enumerate() {
            assert!(
                *s == 0.0 || *s == 1.0,
                "chess_move_metrics: row {row} soft[{j}] = {s} — the accepted-set \
                 encoding is 0.0/1.0 only, never a probability"
            );
            if *s == 1.0 {
                accepted += 1;
            }
        }
        assert!(
            accepted >= 1,
            "chess_move_metrics: row {row} carries an empty accepted set — the \
             builder's tie join drifted"
        );
        assert!(
            soft[*gold] == 1.0,
            "chess_move_metrics: row {row} gold {gold} is not accepted — the \
             board's representative must sit inside the accepted set"
        );
        let (pick, _) = argmax_first(probs);
        if soft[pick] == 1.0 {
            hits += 1;
        }
        chance_sum += 1.0 / k as f64;
        ties += usize::from(accepted > 1);
        accepted_sum += accepted as f64;
    }
    let n = rows.len();
    Some(ChessMoveMetrics {
        n,
        best_move_accuracy: hits as f64 / n as f64,
        chance: chance_sum / n as f64,
        tie_share: ties as f64 / n as f64,
        mean_accepted: accepted_sum / n as f64,
    })
}

#[cfg(test)]
mod chess_move_metrics_tests {
    use super::chess_move_metrics;

    #[test]
    fn a_pick_in_the_accepted_set_hits_even_off_the_representative() {
        // Two tied-best moves at indices 0 and 2; the lane picked 2 — the
        // generic hard walk would score a miss, the tie law scores a hit.
        let rows = vec![(0, vec![0.1, 0.2, 0.7, 0.0], vec![1.0, 0.0, 1.0, 0.0])];
        let m = chess_move_metrics(&rows, &[4]).expect("non-empty");
        assert_eq!(m.n, 1);
        assert!((m.best_move_accuracy - 1.0).abs() < 1e-12);
        assert!((m.chance - 0.25).abs() < 1e-12);
        assert!((m.tie_share - 1.0).abs() < 1e-12);
        assert!((m.mean_accepted - 2.0).abs() < 1e-12);
    }

    #[test]
    fn a_pick_outside_the_accepted_set_misses_even_on_the_representative_row() {
        // The lane picked index 1 (not accepted); gold 0 IS accepted —
        // hard would score 0 here too, but this pins the scorer's own arm.
        let rows = vec![(0, vec![0.3, 0.5, 0.1, 0.1], vec![1.0, 0.0, 0.0, 0.0])];
        let m = chess_move_metrics(&rows, &[4]).expect("non-empty");
        assert!((m.best_move_accuracy - 0.0).abs() < 1e-12);
        assert!((m.tie_share - 0.0).abs() < 1e-12);
        assert!((m.mean_accepted - 1.0).abs() < 1e-12);
    }

    #[test]
    fn chance_averages_the_presented_k() {
        let rows = vec![
            (0, vec![0.5, 0.5], vec![1.0, 0.0]),
            (2, vec![0.2, 0.2, 0.3, 0.3], vec![0.0, 0.0, 1.0, 1.0]),
        ];
        let m = chess_move_metrics(&rows, &[2, 4]).expect("non-empty");
        assert!((m.chance - (0.5 + 0.25) / 2.0).abs() < 1e-12);
        // Both argmax_first picks land inside their accepted sets (row 1's
        // first-index tie at 0.3 is index 2, accepted) — accuracy 1.0.
        assert!((m.best_move_accuracy - 1.0).abs() < 1e-12);
        assert!((m.tie_share - 0.5).abs() < 1e-12);
        assert!((m.mean_accepted - 1.5).abs() < 1e-12);
    }

    #[test]
    fn empty_input_is_none_never_a_zero() {
        assert!(chess_move_metrics(&[], &[]).is_none());
    }

    #[test]
    #[should_panic(expected = "mis-align")]
    fn misaligned_option_counts_refuse_loudly() {
        let rows = vec![(0, vec![1.0, 0.0], vec![1.0, 0.0])];
        let _ = chess_move_metrics(&rows, &[2, 2]);
    }

    #[test]
    #[should_panic(expected = "misaligned with the presented options")]
    fn a_soft_shorter_than_probs_refuses() {
        let rows = vec![(0, vec![1.0, 0.0, 0.0], vec![1.0, 0.0])];
        let _ = chess_move_metrics(&rows, &[3]);
    }

    #[test]
    #[should_panic(expected = "0.0/1.0 only")]
    fn a_probability_valued_soft_refuses() {
        let rows = vec![(0, vec![0.1, 0.9], vec![0.7, 0.3])];
        let _ = chess_move_metrics(&rows, &[2]);
    }

    #[test]
    #[should_panic(expected = "empty accepted set")]
    fn an_empty_accepted_set_refuses() {
        let rows = vec![(0, vec![1.0, 0.0], vec![0.0, 0.0])];
        let _ = chess_move_metrics(&rows, &[2]);
    }

    #[test]
    #[should_panic(expected = "must sit inside the accepted set")]
    fn a_representative_outside_the_accepted_set_refuses() {
        let rows = vec![(1, vec![1.0, 0.0], vec![1.0, 0.0])];
        let _ = chess_move_metrics(&rows, &[2]);
    }
}

/// One retrieval case for [`ndcg_at_10_metrics`]: the candidate documents
/// of one query, each as (`doc_id`, relevance gain, model score). The
/// gains are the pinned relevance ladder's levels (0 = non-relevant);
/// the score is whatever the lane produced (probability, similarity —
/// the scorer only RANKS by it, never reads its scale).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NdcgCase {
    pub docs: Vec<(usize, u32, f64)>,
}

/// The board's retrieval scorer (`scoring/index.py` `score_query` +
/// `random_ndcg_baseline`, ported — the wave-2 machinery item for the
/// BRIGHT/ToolRet rows): documents are ranked by (score desc, doc_id
/// asc) — the board's (-p, id) key, the identity order as the
/// deterministic tie-break; DCG@10 folds the graded gain 2^g−1 over the
/// discount 1/log2(rank+2) for the top 10 ranked docs; IDCG is the same
/// fold over the gains sorted descending (also truncated at 10).
/// `ndcg_at_10` is the mean over the ANSWERABLE cases — a case whose
/// every gain is 0 has `idcg == 0` and is SKIPPED (the board's
/// answerable-queries filter, ≥1 relevant of the candidates), counted
/// in `skipped_zero_positive`, never folded as a fabricated 0.0.
/// `random_baseline` is the board's CLOSED FORM for a uniform random
/// permutation: E[gain at any rank] = mean gain over all n docs, so
/// E[DCG@10] = mean_gain · Σ_{i<min(10,n)} 1/log2(i+2), divided by the
/// case's IDCG (per the §B3 re-derivation law — the board's pinned
/// chance values stay reference columns). Empty input or zero
/// answerable cases is `None` (nothing measured, never a rate).
/// NO lane seam carries this yet: the seam lands WITH a servable
/// consumer — the BRIGHT lane verdict (Bench 186) found the current
/// laya wire starves full-text candidates at the 512-token budget, so
/// a seam without a lane would be a green-zero.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NdcgMetrics {
    /// Answerable cases scored (the mean's denominator, restated).
    pub cases: usize,
    /// Mean nDCG@10 over the answerable cases.
    pub ndcg_at_10: f64,
    /// Mean closed-form random-ranking nDCG@10 over the same cases —
    /// the scorer's chance column.
    pub random_baseline: f64,
    /// Cases skipped for carrying no positive document (empty or
    /// all-zero gains — the answerable filter's skip-and-count).
    pub skipped_zero_positive: usize,
}

#[must_use]
pub fn ndcg_at_10_metrics(cases: &[NdcgCase]) -> Option<NdcgMetrics> {
    if cases.is_empty() {
        return None;
    }
    let (mut ndcg_sum, mut baseline_sum) = (0.0_f64, 0.0_f64);
    let (mut scored, mut skipped) = (0usize, 0usize);
    for case in cases {
        if case.docs.iter().all(|d| d.1 == 0) {
            skipped += 1;
            continue;
        }
        let (ndcg, baseline) = ndcg_case_of(&case.docs);
        ndcg_sum += ndcg;
        baseline_sum += baseline;
        scored += 1;
    }
    if scored == 0 {
        return None;
    }
    Some(NdcgMetrics {
        cases: scored,
        ndcg_at_10: ndcg_sum / scored as f64,
        random_baseline: baseline_sum / scored as f64,
        skipped_zero_positive: skipped,
    })
}

/// One answerable case's (nDCG@10, random baseline). The idcg==0 arm is
/// defensive (0.0 by definition) — the aggregate skips those cases
/// before calling, so it never reaches a mean.
fn ndcg_case_of(docs: &[(usize, u32, f64)]) -> (f64, f64) {
    let mut ranked: Vec<&(usize, u32, f64)> = docs.iter().collect();
    ranked.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    let mut dcg = 0.0_f64;
    for (rank, (_, gain, _)) in ranked.iter().take(10).enumerate() {
        dcg += dcg_gain(*gain) / log2_rank(rank);
    }
    let mut gains: Vec<u32> = docs.iter().map(|d| d.1).collect();
    gains.sort_unstable_by(|a, b| b.cmp(a));
    let mut idcg = 0.0_f64;
    for (rank, gain) in gains.iter().take(10).enumerate() {
        idcg += dcg_gain(*gain) / log2_rank(rank);
    }
    if idcg == 0.0 {
        return (0.0, 0.0);
    }
    let mean_gain = gains.iter().sum::<u32>() as f64 / docs.len() as f64;
    let mut random_dcg = 0.0_f64;
    for rank in 0..docs.len().min(10) {
        random_dcg += 1.0 / log2_rank(rank);
    }
    (dcg / idcg, mean_gain * random_dcg / idcg)
}

/// The graded DCG gain 2^g − 1 (binary gains are the g ∈ {0,1} case).
fn dcg_gain(gain: u32) -> f64 {
    2.0_f64.powi(gain as i32) - 1.0
}

/// The DCG discount 1/log2(rank + 2): rank 0 (the ideal position) gets
/// the full 1.0.
fn log2_rank(rank: usize) -> f64 {
    (rank as f64 + 2.0).log2()
}

#[cfg(test)]
mod ndcg_at_10_metrics_tests {
    use super::{NdcgCase, ndcg_at_10_metrics};

    // The discount constants, spelled as the hand derivation (not via
    // the impl's helpers) so the tests stay independent of the code
    // they pin.
    fn d3() -> f64 {
        1.0 / 3.0_f64.log2()
    }

    #[test]
    fn perfect_ranking_is_one_and_the_baseline_sits_below_it() {
        // Two relevant docs ranked first, one non-relevant last →
        // nDCG exactly 1.0. Baseline = (2/3)·(1 + d3 + 1/2)/(1 + d3):
        // the mean gain 2/3 times the full random-drawing discount
        // sum, over the ideal DCG (the zero-gain tail contributes 0).
        let case = NdcgCase {
            docs: vec![(0, 1, 0.9), (1, 1, 0.8), (2, 0, 0.1)],
        };
        let got = ndcg_at_10_metrics(&[case]).expect("answerable");
        assert_eq!(got.cases, 1);
        assert_eq!(got.skipped_zero_positive, 0);
        assert!((got.ndcg_at_10 - 1.0).abs() < 1e-12);
        let expected = (2.0 / 3.0) * (1.0 + d3() + 0.5) / (1.0 + d3());
        assert!((got.random_baseline - expected).abs() < 1e-12);
        assert!(got.random_baseline < got.ndcg_at_10);
    }

    #[test]
    fn inverted_ranking_scores_below_the_random_baseline() {
        // The non-relevant doc ranked first: DCG = 0 + d3 + 1/2, so the
        // nDCG lands BELOW the random baseline (the model did worse than
        // chance — the disclosure a fabricated floor would hide). The
        // baseline itself is score-independent (gains + n only).
        let case = NdcgCase {
            docs: vec![(0, 1, 0.1), (1, 1, 0.2), (2, 0, 0.9)],
        };
        let got = ndcg_at_10_metrics(&[case]).expect("answerable");
        let expected = (d3() + 0.5) / (1.0 + d3());
        assert!((got.ndcg_at_10 - expected).abs() < 1e-12);
        let baseline = (2.0 / 3.0) * (1.0 + d3() + 0.5) / (1.0 + d3());
        assert!((got.random_baseline - baseline).abs() < 1e-12);
        assert!(got.ndcg_at_10 < got.random_baseline);
    }

    #[test]
    fn score_ties_break_by_ascending_doc_id_not_input_order() {
        // Equal scores: the (-p, id) key puts the LOWEST id first. Doc 0
        // relevant → perfect (1.0); the same tie with the relevant doc
        // at id 1 → the non-relevant doc 0 leads, nDCG = d3. Input order
        // must not matter — only the identity order does.
        let a = NdcgCase {
            docs: vec![(0, 1, 0.5), (1, 0, 0.5)],
        };
        let got = ndcg_at_10_metrics(&[a]).expect("answerable");
        assert!((got.ndcg_at_10 - 1.0).abs() < 1e-12);

        let b = NdcgCase {
            docs: vec![(1, 1, 0.5), (0, 0, 0.5)],
        };
        let got = ndcg_at_10_metrics(&[b]).expect("answerable");
        assert!((got.ndcg_at_10 - d3()).abs() < 1e-12);
    }

    #[test]
    fn truncation_at_ten_holds_for_dcg_idcg_and_the_baseline_sum() {
        // 12 relevant docs, all tied → ranked by id, so ranks 0..9 score;
        // ranks 10..11 fall outside @10. DCG == IDCG (the top-10 truncation
        // on both) → nDCG 1.0; baseline = 1.0 · Σ_{i<10} disc / IDCG = 1.0
        // (the min(10, n) arm with n = 12 > 10).
        let case = NdcgCase {
            docs: (0..12).map(|i| (i, 1, 0.5)).collect(),
        };
        let got = ndcg_at_10_metrics(&[case]).expect("answerable");
        assert!((got.ndcg_at_10 - 1.0).abs() < 1e-12);
        assert!((got.random_baseline - 1.0).abs() < 1e-12);
    }

    #[test]
    fn unanswerable_cases_are_skipped_and_counted_never_folded() {
        // Case 0 carries no positive → skipped + counted; the mean is
        // over case 1 alone. A perfect ranking in case 1 → nDCG 1.0,
        // and the baseline is case 1's alone.
        let dead = NdcgCase {
            docs: vec![(0, 0, 0.9), (1, 0, 0.1)],
        };
        let live = NdcgCase {
            docs: vec![(0, 1, 0.9), (1, 0, 0.1)],
        };
        let got = ndcg_at_10_metrics(&[dead, live]).expect("one answerable");
        assert_eq!(got.cases, 1);
        assert_eq!(got.skipped_zero_positive, 1);
        assert!((got.ndcg_at_10 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn empty_input_and_all_unanswerable_are_none_never_a_zero() {
        assert!(ndcg_at_10_metrics(&[]).is_none());
        let dead = NdcgCase {
            docs: vec![(0, 0, 0.9), (1, 0, 0.1)],
        };
        assert!(ndcg_at_10_metrics(&[dead]).is_none());
    }
}

/// Plan 011 C2 — the macro-F1 law over `(gold, pick)` index vectors, the
/// ONE home of the computation `hard_metrics` uses (§5.1: classes =
/// sorted(set(gold) | set(pred)); F1_c = 2tp / max(1, 2tp+fp+fn); the mean
/// over classes). Exported because consumer-side lane records freeze picks
/// WITHOUT probability vectors (the encoder/ESC lanes) yet still owe the
/// crosswalk the same axis every lane carries — riir-rethink's lane-doc
/// emitter consumes this, never a mirror (the seam law).
#[must_use]
pub fn macro_f1_of(golds: &[usize], preds: &[usize]) -> f64 {
    assert!(!golds.is_empty(), "macro_f1_of: non-empty golds required");
    assert_eq!(
        golds.len(),
        preds.len(),
        "macro_f1_of: picks must pair with gold"
    );
    let mut classes: Vec<usize> = golds.iter().chain(preds.iter()).copied().collect();
    classes.sort_unstable();
    classes.dedup();
    let f1_sum: f64 = classes
        .iter()
        .map(|&c| {
            let mut tp = 0.0_f64;
            let mut fp = 0.0_f64;
            let mut fnegative = 0.0_f64;
            for (&g, &p) in golds.iter().zip(preds.iter()) {
                match (g == c, p == c) {
                    (true, true) => tp += 1.0,
                    (false, true) => fp += 1.0,
                    (true, false) => fnegative += 1.0,
                    (false, false) => {}
                }
            }
            2.0 * tp / 1.0_f64.max(2.0 * tp + fp + fnegative)
        })
        .sum();
    f1_sum / classes.len() as f64
}

/// Issue 114 T7 (the JDI ladder wave-3 RAGTruth row) — the SINGLE-class
/// F1 the board's row scores by ("always hallucinated · F1": the
/// positive-class F1 of the binary hallucination decision, NOT the
/// two-class macro-F1 `hard_metrics` carries). `positive` names the
/// class whose F1 is reported (the board's "hallucinated" side);
/// denominator floors at 1 like [`macro_f1_of`] so all-negative or
/// all-positive predictions read a defined 0/1 instead of dividing by
/// zero. Exported beside [`macro_f1_of`] for the same crosswalk reason.
#[must_use]
pub fn binary_f1_of(golds: &[usize], preds: &[usize], positive: usize) -> f64 {
    assert!(!golds.is_empty(), "binary_f1_of: non-empty golds required");
    assert_eq!(
        golds.len(),
        preds.len(),
        "binary_f1_of: picks must pair with gold"
    );
    let mut tp = 0.0_f64;
    let mut fp = 0.0_f64;
    let mut fnegative = 0.0_f64;
    for (&g, &p) in golds.iter().zip(preds.iter()) {
        match (g == positive, p == positive) {
            (true, true) => tp += 1.0,
            (false, true) => fp += 1.0,
            (true, false) => fnegative += 1.0,
            (false, false) => {}
        }
    }
    2.0 * tp / 1.0_f64.max(2.0 * tp + fp + fnegative)
}

/// The wave-2 residue's multilabel scorer (issue 114 T13 — the iSarcasm
/// track-B envelope): one row per (LABEL, gold, probs) where the label
/// names which per-case binary question the row answers (the
/// multi-question envelope carries one binary question per technique;
/// a case is the set of questions, so a text may carry SEVERAL positive
/// labels — the multilabel law a single-choice scorer cannot express).
/// Per label: pool its rows across all cases, pick by the house
/// first-index argmax ([`argmax_first`]), and read the positive-class
/// F1 through [`binary_f1_of`] (positive = 1 — the binary questions pin
/// the positive option at index 1, the ISARCASM_KEYS convention).
/// `macro_f1` is the sequential mean over the pinned label order
/// (plain `+=` fold — the float-reduction determinism law). Every
/// label must carry at least one row: a missing label is fetch drift,
/// refused loud (a skipped label would silently inflate the macro).
/// Empty input is `None` (nothing measured, never a fabricated rate).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MultilabelMetrics {
    /// The label count (the per-case question count — restated so
    /// results.json carries its own denominator).
    pub labels: usize,
    /// Per-label positive-class F1, in the pinned label order.
    pub per_label_f1: Vec<f64>,
    /// The sequential mean of `per_label_f1` over the labels.
    pub macro_f1: f64,
}

#[must_use]
pub fn multilabel_f1_metrics(
    rows: &[(usize, usize, Vec<f64>)],
    n_labels: usize,
) -> Option<MultilabelMetrics> {
    if rows.is_empty() {
        return None;
    }
    assert_eq!(
        rows.iter().filter(|(l, _, _)| *l >= n_labels).count(),
        0,
        "multilabel_f1_metrics: a row names a label past the pinned label \
         order — the walk would silently index outside the label set"
    );
    let mut golds: Vec<Vec<usize>> = vec![Vec::new(); n_labels];
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n_labels];
    for (label, gold, probs) in rows {
        assert!(
            *gold <= 1,
            "multilabel_f1_metrics: gold {gold} on label {label} — the \
             per-technique questions are binary, a ≠0/1 gold is fetch drift"
        );
        let (pick, _) = argmax_first(probs);
        golds[*label].push(*gold);
        preds[*label].push(pick);
    }
    let mut per_label_f1 = Vec::with_capacity(n_labels);
    for label in 0..n_labels {
        assert!(
            !golds[label].is_empty(),
            "multilabel_f1_metrics: label {label} carried no rows — a missing \
             label is fetch drift and a skipped label would silently inflate \
             the macro"
        );
        per_label_f1.push(binary_f1_of(&golds[label], &preds[label], 1));
    }
    let mut macro_sum = 0.0_f64;
    for f1 in &per_label_f1 {
        macro_sum += f1;
    }
    Some(MultilabelMetrics {
        labels: n_labels,
        macro_f1: macro_sum / n_labels as f64,
        per_label_f1,
    })
}

#[cfg(test)]
mod multilabel_f1_metrics_tests {
    use super::multilabel_f1_metrics;

    #[test]
    fn per_label_f1_pools_across_cases_and_macros_the_mean() {
        // Two labels, three cases. Label 0: golds [1,1,0] preds [1,0,1]
        // → tp=1 fp=1 fn=1 → F1 = 2/(2+1+1) = 1/2. Label 1:
        // golds [0,1,1] preds [0,1,0] → tp=1 fp=0 fn=1 → F1 = 2/3.
        let rows = vec![
            (0, 1, vec![0.9, 0.1]), // label 0 case 0: pick 1 = gold → tp
            (1, 0, vec![0.8, 0.2]), // label 1 case 0: pick 0 = gold
            (0, 1, vec![0.2, 0.8]), // label 0 case 1: pick 0 ≠ gold → fn
            (1, 1, vec![0.1, 0.9]), // label 1 case 1: pick 1 = gold → tp
            (0, 0, vec![0.3, 0.7]), // label 0 case 2: pick 1 ≠ gold → fp
            (1, 1, vec![0.9, 0.1]), // label 1 case 2: pick 0 ≠ gold → fn
        ];
        let got = multilabel_f1_metrics(&rows, 2).expect("non-empty");
        assert_eq!(got.labels, 2);
        assert!((got.per_label_f1[0] - 0.5).abs() < 1e-12);
        assert!((got.per_label_f1[1] - 2.0 / 3.0).abs() < 1e-12);
        assert!((got.macro_f1 - (0.5 + 2.0 / 3.0) / 2.0).abs() < 1e-12);
    }

    #[test]
    fn all_negative_predictions_read_a_defined_zero_not_a_nan() {
        // Label 1 never predicted positive: F1 = 2·0 / max(1, 0+0+2) = 0
        // (the binary_f1_of denominator floor — the posture a
        // rare-positive label like the 1-support technique lives in).
        let rows = vec![
            (0, 1, vec![0.1, 0.9]),
            (1, 1, vec![0.9, 0.1]), // pick 0, gold 1 → fn
            (1, 1, vec![0.8, 0.2]), // pick 0, gold 1 → fn
        ];
        let got = multilabel_f1_metrics(&rows, 2).expect("non-empty");
        assert!((got.per_label_f1[0] - 1.0).abs() < 1e-12);
        assert!((got.per_label_f1[1] - 0.0).abs() < 1e-12);
        assert!((got.macro_f1 - 0.5).abs() < 1e-12);
    }

    #[test]
    fn first_index_ties_pick_the_negative_side_of_a_tied_pair() {
        // Tied probs → argmax lands on index 0 (the house rule); with the
        // positive pinned at index 1, a tie reads the NEGATIVE pick.
        let rows = vec![
            (0, 0, vec![0.5, 0.5]), // pick 0 = gold
            (0, 1, vec![0.5, 0.5]), // pick 0 ≠ gold → fn
        ];
        let got = multilabel_f1_metrics(&rows, 1).expect("non-empty");
        assert!((got.per_label_f1[0] - 0.0).abs() < 1e-12);
    }

    #[test]
    fn empty_input_is_none_never_a_zero() {
        assert!(multilabel_f1_metrics(&[], 6).is_none());
    }

    #[test]
    #[should_panic(expected = "carried no rows")]
    fn a_missing_label_refuses_loud_never_inflates_the_macro() {
        let rows = vec![(0, 1, vec![0.9, 0.1])];
        let _ = multilabel_f1_metrics(&rows, 2);
    }

    #[test]
    #[should_panic(expected = "past the pinned label order")]
    fn a_label_index_out_of_range_refuses_loud() {
        let rows = vec![(7, 1, vec![0.9, 0.1])];
        let _ = multilabel_f1_metrics(&rows, 2);
    }
}

/// Plan 011 §B3 — the JDI chance level for one evaluated slice: the
/// MAJORITY gold-class share (the no-skill classifier's expected score),
/// computed from the label distribution ACTUALLY EVALUATED — a stratified
/// cap that drops rows has a different chance level than the board's
/// full-label-set figure, so the pinned board chance values stay
/// reference columns only and this number is re-derived per run.
/// Classes are the harness's gold option-indices (fixed-option suites:
/// index IS the label identity — banking77 carries all 77 options per
/// case; disclosed in the crosswalk header).
#[must_use]
pub fn chance_majority(golds: &[usize]) -> f64 {
    assert!(
        !golds.is_empty(),
        "chance_majority: non-empty golds required"
    );
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for g in golds {
        *counts.entry(*g).or_default() += 1;
    }
    let top = counts.values().copied().max().unwrap_or(0);
    top as f64 / golds.len() as f64
}

/// Plan 011 §B3 — the JDI chance-corrected skill:
/// `(score − chance) / (1 − chance)` clipped to `[0, 1]`. A chance of 1
/// (single-class slice) carries no skill information and reports 0 rather
/// than dividing by zero.
#[must_use]
pub fn chance_corrected_skill(score: f64, chance: f64) -> f64 {
    let denom = 1.0 - chance;
    if denom <= 1e-9 {
        return 0.0;
    }
    ((score - chance) / denom).clamp(0.0, 1.0)
}

#[cfg(test)]
mod binary_f1_tests {
    use super::{binary_f1_of, hard_metrics};

    #[test]
    fn positive_class_f1_matches_hand_computation() {
        // golds/preds over {0=grounded, 1=hallucinated}: tp=2 (rows 0,1),
        // fp=1 (row 2 predicted 1, gold 0), fn=1 (row 3 predicted 0, gold 1)
        // → F1 = 2*2 / (2*2 + 1 + 1) = 0.666…, the "hallucinated" class only.
        let got = binary_f1_of(&[1, 1, 0, 1], &[1, 1, 1, 0], 1);
        assert!((got - 2.0 / 3.0).abs() < 1e-12);
        // The negative side of the same picks: tp=0, fp=1, fn=0 → 0.0
        // (every negative was missed; the floor guard keeps it defined).
        let got = binary_f1_of(&[1, 1, 0, 1], &[1, 1, 1, 0], 0);
        assert_eq!(got, 0.0);
    }

    #[test]
    fn perfect_and_degenerate_postures() {
        // Perfect → 1.0; always-positive over half-positives → the chance
        // row the board pins: 2*P*R/(P+R) with R=1, P=share positives.
        assert_eq!(binary_f1_of(&[1, 0, 1, 0], &[1, 0, 1, 0], 1), 1.0);
        let always_one = binary_f1_of(&[1, 0, 1, 0], &[1, 1, 1, 1], 1);
        assert!((always_one - 2.0 * 0.5 / 1.5).abs() < 1e-12);
        // Always-negative → 0.0 (floor at 1, the macro_f1_of convention).
        assert_eq!(binary_f1_of(&[1, 0, 1, 0], &[0, 0, 0, 0], 1), 0.0);
    }

    #[test]
    fn hard_metrics_carries_positive_f1_for_binary_rows_only() {
        // 2-option rows → positive_f1 populated (index 1 side).
        let rows = vec![
            (1usize, vec![0.2, 0.8]),
            (0, vec![0.9, 0.1]),
            (1, vec![0.3, 0.7]),
        ];
        let m = hard_metrics(&rows);
        let expected = binary_f1_of(&[1, 0, 1], &[1, 0, 1], 1);
        assert!((m.positive_f1 - expected).abs() < 1e-12);
        // 3-option rows → the field stays 0.0 (never surfaced).
        let rows3 = vec![(2usize, vec![0.1, 0.2, 0.7]), (0, vec![0.8, 0.1, 0.1])];
        let m3 = hard_metrics(&rows3);
        assert_eq!(m3.positive_f1, 0.0);
    }
}

#[cfg(test)]
mod binary_pairs_metrics_tests {
    use super::{brier_of, nll_of};

    #[test]
    fn nll_known_answer_and_clamping() {
        // Perfect confidence on both outcomes → loss at the clamp floor
        // (1.0 clamps to 1−1e-12; the residual is ~1e-12 per item).
        assert!(nll_of(&[(1.0, true), (0.0, false)]) < 1e-9);
        // p=0.5 both ways → ln(2) per item.
        let got = nll_of(&[(0.5, true), (0.5, false)]);
        assert!((got - 2.0_f64.ln()).abs() < 1e-12);
        // Confidence 0.0 on a correct item clamps to 1e-12 → −ln(1e-12).
        let got = nll_of(&[(0.0, true)]);
        assert!((got - -(1e-12_f64).ln()).abs() < 1e-6);
        // Empty → NaN (the ece_of convention).
        assert!(nll_of(&[]).is_nan());
    }

    #[test]
    fn brier_known_answer() {
        // Perfect → 0; worst → 1; half-and-half → 0.5 mean of squares.
        assert_eq!(brier_of(&[(1.0, true), (0.0, false)]), 0.0);
        assert_eq!(brier_of(&[(0.0, true), (1.0, false)]), 1.0);
        let got = brier_of(&[(0.5, true), (0.5, false)]);
        assert!((got - 0.25).abs() < 1e-12);
        assert!(brier_of(&[]).is_nan());
    }

    #[test]
    fn auroc_known_answers() {
        use super::auroc_of;
        // Perfect separation: every correct item outranks every wrong one.
        let perfect = [(0.1, false), (0.2, false), (0.8, true), (0.9, true)];
        assert!((auroc_of(&perfect) - 1.0).abs() < 1e-12);
        // Anti-separated: every ordering inverted.
        let inverted = [(0.9, false), (0.8, false), (0.2, true), (0.1, true)];
        assert!((auroc_of(&inverted) - 0.0).abs() < 1e-12);
        // Constant confidence → all ties → exactly 0.5 (the ECE-gaming
        // near-constant surface MUST read here, never at 1.0).
        let flat = [(0.6, true), (0.6, false), (0.6, true), (0.6, false)];
        assert!((auroc_of(&flat) - 0.5).abs() < 1e-12);
        // Chance-level hand case: 1 pos @0.5, 1 neg @0.5, 1 pos @0.9,
        // 1 neg @0.2 → orderings: (0.9pos beats both negs)=2, (0.5pos vs
        // 0.2neg)=1, (0.5pos vs 0.5neg)=0.5 → U = 3.5 of 4 → 0.875.
        let mixed = [(0.5, true), (0.5, false), (0.9, true), (0.2, false)];
        assert!((auroc_of(&mixed) - 0.875).abs() < 1e-12);
        // Single-class → NaN (no ordering question exists).
        assert!(auroc_of(&[(0.5, true), (0.9, true)]).is_nan());
        assert!(auroc_of(&[]).is_nan());
    }

    #[test]
    fn brier_decomposition_known_answers() {
        use super::{brier_of, brier_resolution_of};
        // A sharp AND calibrated surface (sigmoid-range confidences — conf
        // 0.0 falls in no bin per the ece_edges convention, so the exact
        // 0/1 form is out of the decomposition's domain):
        // reliability ≈ 1e-6 (binned-in error), resolution = base(1−base)
        // = 0.25, uncertainty 0.25, and the Murphy identity is exact.
        let pairs = [(0.999, true), (0.001, false)];
        let (br, res, unc) = brier_resolution_of(&pairs);
        assert!((br - brier_of(&pairs)).abs() < 1e-12);
        assert!((res - 0.25).abs() < 1e-9);
        assert!((unc - 0.25).abs() < 1e-12);
        // A constant-confidence surface at the base rate: every item conf
        // 0.5, half correct. One bin → mean_conf ≈ mean_acc → reliability
        // ≈ 0 AND resolution ≈ 0 (bin membership predicts nothing) — the
        // R6 loophole shape, Brier = uncertainty = 0.25.
        let flat = [(0.5, true), (0.5, false), (0.5, true), (0.5, false)];
        let (br, res, unc) = brier_resolution_of(&flat);
        assert!((br - 0.25).abs() < 1e-9);
        assert!(res.abs() < 1e-9);
        assert!((unc - 0.25).abs() < 1e-12);
        // Empty → NaNs (the ece_of convention).
        let (br, res, unc) = brier_resolution_of(&[]);
        assert!(br.is_nan() && res.is_nan() && unc.is_nan());
    }
}

/// The Wilson score interval at 95% (z = 1.959964); n = 0 → (0, 1).
/// One home (ungated, pure): the Issue-111 collective-worth verdict and
/// the worth-ab evaluator reuse the exact bound the ceiling probe reads
/// (a second copy is a second thing to drift); it moved here from
/// `runner/ceiling_probe.rs` when the ungated cascade module needed it —
/// `runner` is `modelless`-gated and an ungated module cannot see it.
pub fn wilson95(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let z = 1.959_964_f64;
    let p = k as f64 / n as f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n as f64;
    let center = (p + z2 / (2.0 * n as f64)) / denom;
    let half = z / denom * ((p * (1.0 - p) / n as f64 + z2 / (4.0 * n as f64 * n as f64)).sqrt());
    ((center - half).max(0.0), (center + half).min(1.0))
}

// ── Issue 144 T3 — the margin-resolution census (report-only) ──────────
// The companion-note law (rethink Research 032): rank/threshold on score
// DIFFERENCES (the margin surface), never post-temperature probabilities.
// The residual is a CENSUS: over the same rows, read the published
// probability surface against the margin surface JOINTLY — per-pair rank
// concordance among jointly-resolved pairs, per-surface resolution, and
// p99 support alongside singleton counts (a row
// carries individual rank information only when its value is unique).

/// One census cell over a published probability surface vs its margin
/// surface (same rows, aligned). All fields are disclosures; the red law
/// is [`Self::is_red`].
#[derive(Debug, Clone, Serialize)]
pub struct MarginResolutionCensus {
    /// Share of pairs the probability surface orders distinctly (f32).
    pub prob_resolved: f64,
    /// Share of pairs the margin surface orders distinctly (f32).
    pub margin_resolved: f64,
    /// Rank concordance over JOINTLY-RESOLVED pairs (both surfaces strict):
    /// the fraction ordered the same direction. `None` when no pair is
    /// jointly resolved (full tie collapse) — disclosed as absence, NEVER
    /// counted as agreement.
    pub concordance: Option<f64>,
    /// Rows whose probability is UNIQUE in the surface — the rows that
    /// carry individual rank information (99 ties + 1 outlier → 1, not
    /// 100). Independent of the percentile rank.
    pub singleton_count: usize,
    /// Rows from zero-based floor(0.99 * n) through the maximum, including ties.
    pub tail_support: usize,
    /// The reds, named (`probability-saturation` /
    /// `rank-inversion`). Empty = clean (the census line is silent).
    pub reds: Vec<&'static str>,
}

impl MarginResolutionCensus {
    /// The pre-registered red law (i144 T3, bars fixed before any run):
    /// - `probability-saturation`: the probability surface resolved
    ///   meaningfully less than the margin surface (gap > 0.05) —
    ///   probabilities pinned into tie groups while margins stay alive.
    /// - `rank-inversion`: both surfaces resolved enough to measure
    ///   (concordance is `Some`) and the jointly-resolved ranks DISAGREE
    ///   (concordance < 0.9) — margins resolved yet flipping picks.
    ///
    /// Resolution numbers alone are NOT the red: independently-counted
    /// resolutions read (1, 1) on a fully rank-inverted surface (the
    /// [1,2,3] vs [.9,.5,.1] defect the review caught).
    #[must_use]
    pub fn is_red(&self) -> bool {
        if self.prob_resolved + 0.05 < self.margin_resolved {
            return true;
        }
        match self.concordance {
            Some(c) => c < 0.9,
            None => false,
        }
    }
}

/// The census over aligned `probs` (published confidences) and `margins`
/// (the margin surface the engine ranks on — pre-temperature scores /
/// logits). `None` on empty/mismatched/non-finite input (scanned first,
/// nothing written).
#[must_use]
pub fn margin_resolution_census(probs: &[f32], margins: &[f32]) -> Option<MarginResolutionCensus> {
    if probs.is_empty() || probs.len() != margins.len() {
        return None;
    }
    if probs.iter().any(|p| !p.is_finite()) || margins.iter().any(|m| !m.is_finite()) {
        return None;
    }
    let n = probs.len();
    let mut total = 0u64;
    let mut prob_resolved = 0u64;
    let mut margin_resolved = 0u64;
    let mut joint = 0u64;
    let mut concordant = 0u64;
    for i in 0..n {
        for j in (i + 1)..n {
            total += 1;
            let p_ord = probs[i].total_cmp(&probs[j]);
            let m_ord = margins[i].total_cmp(&margins[j]);
            if p_ord != std::cmp::Ordering::Equal {
                prob_resolved += 1;
            }
            if m_ord != std::cmp::Ordering::Equal {
                margin_resolved += 1;
            }
            if p_ord != std::cmp::Ordering::Equal && m_ord != std::cmp::Ordering::Equal {
                joint += 1;
                if p_ord == m_ord {
                    concordant += 1;
                }
            }
        }
    }
    let total_f = total as f64;
    // Singletons: rows whose probability is unique in the surface (no
    // other row shares the value) — only those carry individual rank
    // information.
    let singleton_count = (0..n)
        .filter(|&i| {
            (0..n).all(|j| j == i || probs[i].total_cmp(&probs[j]) != std::cmp::Ordering::Equal)
        })
        .count();
    let concordance = if joint == 0 {
        None
    } else {
        Some(concordant as f64 / joint as f64)
    };
    let cell = MarginResolutionCensus {
        prob_resolved: prob_resolved as f64 / total_f,
        margin_resolved: margin_resolved as f64 / total_f,
        concordance,
        singleton_count,
        // n - floor(99*n/100), without multiplication overflow.
        tail_support: n.div_ceil(100),
        reds: Vec::new(),
    };
    let mut reds = Vec::new();
    if cell.prob_resolved + 0.05 < cell.margin_resolved {
        reds.push("probability-saturation");
    }
    if matches!(cell.concordance, Some(c) if c < 0.9) {
        reds.push("rank-inversion");
    }
    Some(MarginResolutionCensus { reds, ..cell })
}
