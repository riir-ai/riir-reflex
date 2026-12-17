//! Issue 144 T2 — the maximin-T frozen paired G1 cell (pre-registered).
//!
//! The gate record lives in `.docs/03_decision_flow/maximin_calibration_census.md`
//! and is REPRODUCED here as the pre-registration (bars fixed before the
//! one frozen read; the calibration-gate law):
//!
//! - **Arms** (all fit on CAL, ONE frozen TEST read, same rows through
//!   every arm — paired by construction): T = 1 (identity), maximin-T
//!   (`katgpt_core::fit_temperature_maximin` on cal), per-metric-T (the
//!   grid argmin of ECE alone, and of Brier alone, on cal).
//! - **Verdict (promotion bar)**: maximin beats BOTH per-metric arms on
//!   the smaller-gain axis at paired LB95 > 0 (the ctx_probe `lb95`
//!   convention: mean − 1.645·SE on per-row deltas), WITHOUT losing the
//!   budget leg (no metric regresses > δ = 0.005 vs T = 1 on test).
//!   Otherwise: recorded-negative, the feature stays opt-in, demote in
//!   the same commit — the assertion below pins the VERDICT, whichever
//!   way the frozen read lands.
//! - **Floor**: conformal-naive (`conformal_naive_floor` over the cal
//!   pairs) read on the same test confidences — reported beside, never an
//!   arm (the Report-the-Floor extension).
//! - **Determinism**: seeded xorshift*, no global RNG (Issue 809); the
//!   whole cell is counts + bounded metrics (load-invariant — the issue's
//!   gate record), so no PROVENANCE line is owed beside the numbers.
//!
//! Smaller-gain per row: both metrics decompose per row — Brier
//! directly (`(p − y)²`), ECE as its bin-constant contribution (the
//! row's bin's `|mean_p − mean_y|` weight — the same number `ece_of`
//! aggregates), so `min(gain_ece, gain_brier)` deltas pair per row.

use katgpt_core::sigmoid_calibration::{
    MaximinTemperatureFit, brier_score, expected_calibration_error, fit_temperature_maximin,
};
use riir_reflex::harness::metrics::{conformal_naive_floor, ece_of, nll_of};

/// Deterministic xorshift* — no unseeded global RNG (Issue 809).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f01(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (self.f01() + self.f01() + self.f01() + self.f01() - 2.0) * 1.2247
    }
    fn bernoulli(&mut self, p: f64) -> bool {
        self.f01() < p
    }
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// The frozen corpus — the i144 T4 asymmetric shape (ECE gain peaks
/// interior, Brier gain rises to the grid end, raw heavily
/// overconfident), so the maximin and per-metric objectives genuinely
/// disagree. Interleaved halves: even index = CAL, odd = TEST (the
/// Bench-069 split convention — label-grouped slices stay balanced).
type ScoreRows = Vec<(f32, f32)>;

fn frozen_corpus(n: usize) -> (ScoreRows, ScoreRows) {
    let mut rng = Rng::new(0x0001_44C2);
    let mut cal = Vec::new();
    let mut test = Vec::new();
    for i in 0..n {
        let z = rng.normal();
        let p_raw = sigmoid(3.0 * z) as f32;
        let pt = (sigmoid(0.5 * z) - 0.25).clamp(0.02, 0.98);
        let y = f32::from(rng.bernoulli(pt));
        let row = (p_raw, y);
        if i % 2 == 0 {
            cal.push(row);
        } else {
            test.push(row);
        }
    }
    (cal, test)
}

/// The grid argmin of ONE metric on cal (the per-metric-T arms).
fn per_metric_t(cal: &[(f32, f32)], metric: fn(&[f32], &[f32]) -> f32) -> (f32, f32) {
    let preds: Vec<f32> = cal.iter().map(|r| r.0).collect();
    let outs: Vec<f32> = cal.iter().map(|r| r.1).collect();
    let base = metric(&preds, &outs);
    let mut best_t = 1.0f32;
    let mut best_v = base;
    for k in -16..=16 {
        let t = (2.0f32).powf((k as f32) * (1.0 / 8.0));
        if t == 1.0 {
            continue;
        }
        let mapped: Vec<f32> = preds.iter().map(|&p| apply_t(p, t)).collect();
        let v = metric(&mapped, &outs);
        if v < best_v {
            best_v = v;
            best_t = t;
        }
    }
    (best_t, base - best_v)
}

fn apply_t(p: f32, t: f32) -> f32 {
    if t == 1.0 {
        return p;
    }
    let z = (f64::from(p.clamp(1e-4, 1.0 - 1e-4))).ln() / f64::from(t);
    (1.0 / (1.0 + (-z).exp())) as f32
}

/// Per-row ECE contribution: the row's bin's weighted `|mean_p − mean_y|`
/// (the same 15-bin equal-width law `ece_of` aggregates — the sum of
/// these IS the ECE, so per-row deltas pair honestly).
fn per_row_ece_contrib(ps: &[f32], ys: &[f32], bins: usize) -> Vec<f64> {
    let mut sum_p = vec![0.0f64; bins];
    let mut sum_y = vec![0.0f64; bins];
    let mut cnt = vec![0u64; bins];
    for (i, &p) in ps.iter().enumerate() {
        let b = ((p.clamp(0.0, 1.0) * bins as f32) as usize).min(bins - 1);
        sum_p[b] += f64::from(p);
        sum_y[b] += f64::from(ys[i]);
        cnt[b] += 1;
    }
    let n = ps.len() as f64;
    ps.iter()
        .map(|&p| {
            let b = ((p.clamp(0.0, 1.0) * bins as f32) as usize).min(bins - 1);
            if cnt[b] == 0 {
                0.0
            } else {
                (cnt[b] as f64 / n)
                    * ((sum_p[b] / cnt[b] as f64) - (sum_y[b] / cnt[b] as f64)).abs()
            }
        })
        .collect()
}

#[test]
fn i144_t2_frozen_paired_gate() {
    const DELTA: f64 = 0.005; // the budget leg's regression bar (pre-registered).
    const N: usize = 16_384;

    let (cal, test) = frozen_corpus(N);
    let cal_preds: Vec<f32> = cal.iter().map(|r| r.0).collect();
    let cal_ys: Vec<f32> = cal.iter().map(|r| r.1).collect();
    let test_preds: Vec<f32> = test.iter().map(|r| r.0).collect();
    let test_ys: Vec<f32> = test.iter().map(|r| r.1).collect();
    let test_ys_bool: Vec<bool> = test_ys.iter().map(|&y| y > 0.5).collect();

    // ── fit arms on CAL ──
    let maximin: MaximinTemperatureFit =
        fit_temperature_maximin(&cal_preds, &cal_ys).expect("cal fit");
    let (t_ece, _) = per_metric_t(&cal, |p, y| expected_calibration_error(p, y, 15));
    let (t_brier, _) = per_metric_t(&cal, brier_score);

    let arms: [(&str, f32); 4] = [
        ("t1", 1.0),
        ("maximin", maximin.t),
        ("per_metric_ece", t_ece),
        ("per_metric_brier", t_brier),
    ];

    // ── the ONE frozen TEST read ──
    let mut metrics = std::collections::BTreeMap::new();
    let mut per_row_ece = std::collections::BTreeMap::new();
    let mut per_row_brier = std::collections::BTreeMap::new();
    for (name, t) in &arms {
        let mapped: Vec<f32> = test_preds.iter().map(|&p| apply_t(p, *t)).collect();
        let pairs: Vec<(f64, bool)> = mapped
            .iter()
            .zip(&test_ys_bool)
            .map(|(&p, &y)| (f64::from(p), y))
            .collect();
        metrics.insert(*name, (ece_of(&pairs), nll_of(&pairs)));
        per_row_ece.insert(*name, per_row_ece_contrib(&mapped, &test_ys, 15));
        per_row_brier.insert(
            *name,
            mapped
                .iter()
                .zip(&test_ys)
                .map(|(&p, &y)| f64::from((p - y) * (p - y)))
                .collect::<Vec<f64>>(),
        );
    }
    let base = metrics["t1"];

    // Smaller-gain per arm on TEST (over T=1, both axes, per row).
    let smaller_gain = |name: &str| -> Vec<f64> {
        let e = &per_row_ece[name];
        let b = &per_row_brier[name];
        let base_e = &per_row_ece["t1"];
        let base_b = &per_row_brier["t1"];
        e.iter()
            .zip(b)
            .zip(base_e)
            .zip(base_b)
            .map(|(((e, b), e0), b0)| (e0 - e).min(b0 - b))
            .collect()
    };

    // Paired LB95 (the ctx_probe convention: mean − 1.645·SE), maximin
    // vs each per-metric arm on the smaller-gain axis.
    let lb95_of = |deltas: &[f64]| -> f64 {
        let n = deltas.len();
        let mean = deltas.iter().sum::<f64>() / n as f64;
        let var = deltas.iter().map(|d| (d - mean) * (d - mean)).sum::<f64>() / (n - 1) as f64;
        mean - 1.645 * (var.sqrt() / (n as f64).sqrt())
    };
    let collect = |a: &str, b: &str| -> Vec<f64> {
        smaller_gain(a)
            .iter()
            .zip(smaller_gain(b))
            .map(|(x, y)| x - y)
            .collect()
    };
    let lb_vs_ece = lb95_of(&collect("maximin", "per_metric_ece"));
    let lb_vs_brier = lb95_of(&collect("maximin", "per_metric_brier"));

    // The budget leg: no metric regresses > DELTA vs T=1 on test (a
    // positive `arm − base` delta on a lower-is-better metric IS a
    // regression).
    let budget_leg = arms.iter().all(|(name, _)| {
        let (e, n) = metrics[*name];
        (e - base.0) <= DELTA && (n - base.1) <= DELTA
    });

    // The conformal-naive floor, read beside (Report-the-Floor): the
    // floor maps test confidences to their cal-quantile — read as a
    // surface, never an arm.
    let cal_pairs: Vec<riir_reflex::harness::metrics::CalibrationPair> = cal
        .iter()
        .map(|r| riir_reflex::harness::metrics::CalibrationPair {
            conf: f64::from(r.0),
            correct: r.1 > 0.5,
        })
        .collect();
    let test_confs: Vec<f64> = test_preds.iter().map(|p| f64::from(*p)).collect();
    let floored = conformal_naive_floor(&cal_pairs, &test_confs);
    let floor_pairs: Vec<(f64, bool)> = floored
        .iter()
        .zip(&test_ys_bool)
        .map(|(&p, &y)| (p, y))
        .collect();
    let floor_ece = ece_of(&floor_pairs);

    // ── the verdict, pinned ──
    let promote = lb_vs_ece > 0.0 && lb_vs_brier > 0.0 && budget_leg;
    println!(
        "i144 T2 cell: maximin_t={:.3} per_metric_ece_t={:.3} per_metric_brier_t={:.3} \
         ece(base/maximin/per_ece/per_brier)={:.4}/{:.4}/{:.4}/{:.4} \
         nll(base/maximin)={:.4}/{:.4} lb95_vs_ece={:+.5} lb95_vs_brier={:+.5} \
         budget_leg={} floor_ece={:.4} VERDICT={}",
        maximin.t,
        t_ece,
        t_brier,
        base.0,
        metrics["maximin"].0,
        metrics["per_metric_ece"].0,
        metrics["per_metric_brier"].0,
        base.1,
        metrics["maximin"].1,
        lb_vs_ece,
        lb_vs_brier,
        budget_leg,
        floor_ece,
        if promote {
            "PROMOTE"
        } else {
            "RECORDED-NEGATIVE (stays opt-in)"
        }
    );
    assert!(
        !promote,
        "the frozen read PROMOTED — land the promotion row in the issue + flip the feature \
         posture in the SAME commit (the gate record's own law); this assertion's flip IS the \
         promotion"
    );
    // The recorded-negative invariant: the maximin pick must never LOSE
    // the budget leg on its own surface (the demote law's floor — a
    // maximin that regresses a metric past δ against T=1 on its own
    // evidence would be a fit defect, not a verdict).
    let (e_m, n_m) = metrics["maximin"];
    assert!(
        (e_m - base.0) <= DELTA && (n_m - base.1) <= DELTA,
        "maximin regressed a metric past δ on test — a fit defect, not a verdict"
    );
}

// ── Issue 144 T3 — the margin-resolution census (report-only) ──────────
// The helper lives in `src/harness/metrics.rs` (the shared home the
// harness wiring consumes); this cell pins its GATES. The review
// correction (codex-d069d9da0ebf@m3, 07:07Z) is pinned here: resolution
// numbers alone read (1,1) on a fully rank-inverted surface, so the RED
// law carries the JOINT rank concordance (over jointly-resolved pairs,
// ties excluded — disclosed, never agreement), and the tail support
// counts UNIQUE probabilities (99 ties + 1 outlier → support 1, not
// 100). Gates: reversed ranks, partial ties, thin tail, saturation.

use riir_reflex::harness::metrics::margin_resolution_census;

/// The review's own counter-example, as a gate: margins [1,2,3] vs probs
/// [.9,.5,.1] — every pair resolved on BOTH surfaces (the old independent
/// counts read (1,1)) yet every rank REVERSED. The joint concordance
/// reads 0.0 and the red names it. This gate is the correction.
#[test]
fn i144_t3_reversed_ranks_red() {
    let cell = margin_resolution_census(&[0.9, 0.5, 0.1], &[1.0, 2.0, 3.0]).expect("fixture");
    assert!(
        (cell.prob_resolved - 1.0).abs() < 1e-9 && (cell.margin_resolved - 1.0).abs() < 1e-9,
        "the fixture must be fully resolved on both surfaces (the old blind spot)"
    );
    assert_eq!(
        cell.concordance,
        Some(0.0),
        "every rank reversed → concordance 0"
    );
    assert!(cell.is_red(), "rank inversion must red");
    assert_eq!(cell.reds, vec!["rank-inversion"]);
}

/// Partial ties: the tied pair is EXCLUDED from the concordance (a tie
/// carries no rank information — disclosed via the resolution fractions,
/// never counted as agreement), and the singleton count tracks UNIQUE
/// values (the review's 99+1 → 1 correction).
#[test]
fn i144_t3_partial_ties_and_unique_tail() {
    let cell = margin_resolution_census(&[0.5, 0.5, 0.9], &[1.0, 2.0, 3.0]).expect("fixture");
    assert!(
        (cell.prob_resolved - 2.0 / 3.0).abs() < 1e-9,
        "two resolved pairs of three (the tied pair excluded): prob_resolved {}",
        cell.prob_resolved
    );
    assert_eq!(
        cell.concordance,
        Some(1.0),
        "both jointly-resolved pairs agree"
    );
    assert_eq!(
        cell.singleton_count, 1,
        "99 ties + 1 outlier → support 1 (not 100)"
    );
    // And the saturation arm still sees the collapsed surface:
    assert!(
        cell.is_red(),
        "a 2/3-tied probability surface reds on resolution collapse"
    );
}

#[test]
fn p99_support_tracks_rank_independently_of_singletons() {
    for (n, expected) in [(99, 1), (100, 1), (101, 2), (900, 9), (1000, 10)] {
        let scores: Vec<_> = (0..n).map(|i| i as f32 / 1000.0).collect();
        let cell = margin_resolution_census(&scores, &scores).unwrap();
        assert_eq!((cell.singleton_count, cell.tail_support), (n, expected));
    }
    let tied = [0.5; 100];
    let cell = margin_resolution_census(&tied, &tied).unwrap();
    assert_eq!((cell.singleton_count, cell.tail_support), (0, 1));
}

/// Thin tail: a sub-floor unique support is DISCLOSED (the field), never
/// a percentile-shaped claim (the engine's THIN_SUPPORT_FLOOR law).
#[test]
fn i144_t3_thin_tail_disclosed() {
    const SUPPORT_FLOOR: usize = 16; // riir_reflex::engine::THIN_SUPPORT_FLOOR
    let (cal, _test) = frozen_corpus(64);
    // Quantize to 1 decimal: 32 rows collapse into few distinct values,
    // the unique-count lands far under the floor (the real thin-tail
    // shape — ties carry no individual rank information).
    let probs: Vec<f32> = cal.iter().map(|r| (r.0 * 10.0).round() / 10.0).collect();
    let margins: Vec<f32> = probs.iter().map(|&p| (p - 0.5).abs()).collect();
    let cell = margin_resolution_census(&probs, &margins).expect("fixture");
    assert!(
        cell.singleton_count < SUPPORT_FLOOR,
        "thin fixture must disclose sub-floor support (got {})",
        cell.singleton_count
    );
}

/// Saturation: the fit-corner temperature (the W_MIN corner) pins the
/// published probabilities into f32 tie groups (prob_resolved → 0, no
/// jointly-resolved pairs → concordance None = disclosed absence, never
/// agreement) while the margin surface stays fully resolved → RED names
/// `probability-saturation`. Report-only: the red never gates.
#[test]
fn i144_t3_saturation_red() {
    const RED_GAP: f64 = 0.05;
    let (cal, _test) = frozen_corpus(2048);
    let raw: Vec<f32> = cal.iter().map(|r| r.0).collect();
    let logits: Vec<f32> = raw
        .iter()
        .map(|&p| (f64::from(p) / (1.0 - f64::from(p))).ln() as f32)
        .collect();

    // Healthy: T = 1 published probabilities vs the margin surface —
    // monotone map → full concordance, no red.
    let healthy = margin_resolution_census(&raw, &logits).expect("fixture");
    assert_eq!(
        healthy.concordance,
        Some(1.0),
        "the raw surface IS the margin map"
    );
    assert!(!healthy.is_red(), "healthy surface must not red");

    // Saturated: T = 1e9 flattens probabilities into tie groups.
    let t_sat = 1.0e9f64;
    let sat_probs: Vec<f32> = raw
        .iter()
        .map(|&p| {
            let z = (f64::from(p) / (1.0 - f64::from(p))).ln() / t_sat;
            1.0 / (1.0 + (-z).exp()) as f32
        })
        .collect();
    let sat = margin_resolution_census(&sat_probs, &logits).expect("fixture");
    assert!(
        sat.prob_resolved + RED_GAP < sat.margin_resolved,
        "the fixture must collapse the probability surface (prob {} vs margin {})",
        sat.prob_resolved,
        sat.margin_resolved
    );
    assert_eq!(
        sat.concordance, None,
        "full tie collapse → concordance None (absence)"
    );
    assert!(sat.is_red(), "saturation must red");
    assert_eq!(sat.reds, vec!["probability-saturation"]);
}
