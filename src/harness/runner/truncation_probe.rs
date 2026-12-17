//! The truncation-ceiling probe (riir-train Plan 484 T0.1–T0.3) — does the
//! EXISTING English encoder already carry its decision at ½ / ¾ depth?
//!
//! Per (case, question) of each seated suite: one
//! `RiirAgent::encoder_forward_capture` (the Issue-1106 consumer seam the
//! depth probe uses) pooling EVERY stage's hidden rows two ways — MEAN over
//! positions and the LAST position — so one forward yields the whole depth
//! curve. Per suite and per stage, one-vs-rest label heads
//! ([`crate::label_heads::DynLabelHeads`], the house fit: deterministic SGD,
//! sigmoid never softmax) are REFIT on the suite's cal slice and read on the
//! eval stride. The control is the SAME refit at full depth, so retention
//! isolates DEPTH, not head-fitting noise; the serving pick (`system_one`)
//! rides beside as the incumbent reference.
//!
//! Plan 484 T0.2's pre-registered branch reads straight off the output:
//! ½-depth retention ≥ 0.95 on every seated suite ⇒ the elastic gain needs
//! NO training (seam-only path); otherwise Phase 1 is justified.
//!
//! REPORT-ONLY: no serving edit, no exit-code coupling beyond loud refusals.
//! Choice and noul questions are read; score questions are skipped and
//! counted (a refit head has no honest score target here).

#![cfg(feature = "twt_profile")]

use serde::Serialize;

use super::perm_probe::stride_indices;
use super::*;
use crate::label_heads::DynLabelHeads;

/// Probe options (the `--truncation-probe` flag set).
#[derive(Debug, Clone)]
pub struct TruncationProbeOptions {
    /// Stride-capped EVAL cases per suite (the depth probe's budget).
    pub max_cases: usize,
    /// Stride-capped CAL cases per suite (the refit pool).
    pub max_cal_cases: usize,
}

impl Default for TruncationProbeOptions {
    fn default() -> Self {
        Self {
            max_cases: 100,
            max_cal_cases: 200,
        }
    }
}

/// The two poolings of a stage's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[repr(u8)]
pub enum Pool {
    Mean,
    Last,
}

const POOLS: [Pool; 2] = [Pool::Mean, Pool::Last];

/// One suite × pooling depth curve.
#[derive(Debug, Clone, Serialize)]
pub struct TruncationCurve {
    pub pool: Pool,
    /// Refit-head accuracy per stage ordinal (`Embedding` = 0, layer i = i+1).
    pub acc_by_stage: Vec<f64>,
    /// The cut stages read (½, ¾, full) and their accuracies.
    pub half_stage: usize,
    pub three_quarter_stage: usize,
    pub full_stage: usize,
    pub acc_half: f64,
    pub acc_three_quarter: f64,
    pub acc_full: f64,
    /// Retention = acc(cut) / acc(full refit control). None when the
    /// control is 0 (no honest ratio).
    pub retention_half: Option<f64>,
    pub retention_three_quarter: Option<f64>,
    /// Paired discordance ½ vs full (McNemar b = right only at full,
    /// c = right only at ½).
    pub discord_full_only: usize,
    pub discord_half_only: usize,
}

/// Per-suite summary.
#[derive(Debug, Clone, Serialize)]
pub struct TruncationSuiteRow {
    pub suite: String,
    pub cal_questions: usize,
    pub eval_questions: usize,
    pub labels: usize,
    /// Eval questions whose gold label never appears in the cal slice (a
    /// refit head cannot name it — counted wrong at every depth, disclosed).
    pub eval_unseen_gold: usize,
    pub skipped_score_questions: usize,
    /// The incumbent serving pick's accuracy on the same eval questions.
    pub serving_accuracy: f64,
    pub curves: Vec<TruncationCurve>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TruncationProbeOutput {
    pub checkpoint: String,
    pub device: String,
    pub max_cases: usize,
    pub max_cal_cases: usize,
    pub stages: usize,
    pub suites: Vec<TruncationSuiteRow>,
    /// Plan 484 T0.2: min ½-depth retention over seated suites (mean pool
    /// and last pool separately) and the branch it selects.
    pub min_retention_half_mean: Option<f64>,
    pub min_retention_half_last: Option<f64>,
    pub t02_branch: String,
    pub skipped: Vec<(String, String)>,
}

/// One captured question: its gold label key, candidate keys, and the
/// pooled state per (pool, stage).
struct Captured {
    gold: String,
    candidates: Vec<String>,
    /// `[pool][stage]` → unit-norm pooled vector.
    pooled: [Vec<Vec<f32>>; 2],
}

/// The label key space of a question: choice keys in wire order, noul as
/// `[no, yes]` (the gold wire convention). None for score questions.
fn candidate_keys(q: &SuiteQuestion) -> Option<Vec<String>> {
    match q.kind {
        QKind::Choice => Some(
            q.criteria
                .as_object()
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default(),
        ),
        QKind::Noul => Some(vec!["no".to_string(), "yes".to_string()]),
        QKind::Score => None,
    }
}

fn unit_norm(v: &mut [f32]) {
    let n: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

/// Capture every stage of one question, pooled both ways.
fn capture_question(
    agent: &crate::laya::riir::RiirAgent,
    case: &SuiteCase,
    qdef: &Value,
    last_row: usize,
) -> Result<[Vec<Vec<f32>>; 2], String> {
    use crate::laya::riir::encoder::CaptureStage;
    // Per stage: running mean-sum, row count, last row.
    let mut sums: Vec<Vec<f32>> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut lasts: Vec<Vec<f32>> = Vec::new();
    {
        let mut sink = |stage: CaptureStage, row_index: usize, row: &[f32]| {
            let s = match stage {
                CaptureStage::Embedding => 0,
                CaptureStage::AfterLayer(i) => i + 1,
            };
            if sums.len() <= s {
                sums.resize_with(s + 1, Vec::new);
                counts.resize(s + 1, 0);
                lasts.resize_with(s + 1, Vec::new);
            }
            if sums[s].is_empty() {
                sums[s] = vec![0.0; row.len()];
            }
            for (a, &x) in sums[s].iter_mut().zip(row) {
                *a += x;
            }
            counts[s] += 1;
            if row_index == last_row {
                lasts[s] = row.to_vec();
            }
        };
        agent
            .encoder_forward_capture(&case.state, qdef, &mut sink)
            .map_err(|e| format!("capture: {e}"))?;
    }
    let mut mean = sums;
    for (v, &c) in mean.iter_mut().zip(&counts) {
        if c > 0 {
            v.iter_mut().for_each(|x| *x /= c as f32);
        }
        unit_norm(v);
    }
    for v in &mut lasts {
        unit_norm(v);
    }
    if lasts.iter().any(Vec::is_empty) {
        return Err("capture: a stage never emitted the last row".into());
    }
    Ok([mean, lasts])
}

/// Capture all choice/noul questions of the given cases.
fn capture_cases(
    agent: &crate::laya::riir::RiirAgent,
    cases: &[SuiteCase],
    idx: &[usize],
    skipped: &mut Vec<(String, String)>,
    score_skips: &mut usize,
) -> Result<Vec<Captured>, String> {
    let mut out = Vec::new();
    for &ci in idx {
        let case = &cases[ci];
        let questions = case_questions(case);
        for (qi, (qid, qdef)) in questions.iter().enumerate() {
            let q = &case.questions[qi];
            let Some(candidates) = candidate_keys(q) else {
                *score_skips += 1;
                continue;
            };
            let Some(gold) = case.gold.get(qi).and_then(|g| candidates.get(g.idx)) else {
                skipped.push((
                    format!("{}:{qid}", case.id),
                    "gold index out of range".into(),
                ));
                continue;
            };
            let (ids, _markers) = agent
                .tokenize_question(&case.state, qdef)
                .map_err(|e| format!("tokenize ({}:{qid}): {e}", case.id))?;
            let last = ids.len().saturating_sub(1);
            match capture_question(agent, case, qdef, last) {
                Ok(pooled) => out.push(Captured {
                    gold: gold.clone(),
                    candidates: candidates.clone(),
                    pooled,
                }),
                Err(e) => skipped.push((format!("{}:{qid}", case.id), e)),
            }
        }
    }
    Ok(out)
}

/// Refit heads at one (pool, stage) on the cal captures; return per-eval
/// correctness.
fn refit_and_read(
    cal: &[Captured],
    eval: &[Captured],
    labels: &[String],
    pool: usize,
    stage: usize,
) -> Vec<bool> {
    let dim = cal[0].pooled[pool][stage].len();
    let mut rows: Vec<Vec<&[f32]>> = vec![Vec::new(); labels.len()];
    for c in cal {
        let li = labels
            .binary_search(&c.gold)
            .expect("labels built from cal golds");
        rows[li].push(&c.pooled[pool][stage]);
    }
    let heads = DynLabelHeads::fit(&rows, dim);
    eval.iter()
        .map(|e| {
            let x = &e.pooled[pool][stage];
            // First-index strict argmax over the question's own candidates;
            // a candidate absent from the cal label space cannot be scored.
            let mut best: Option<(usize, f32)> = None;
            for (ci, key) in e.candidates.iter().enumerate() {
                let Ok(li) = labels.binary_search(key) else {
                    continue;
                };
                let z = heads.raw_logit(li, x);
                if best.is_none_or(|(_, bz)| z > bz) {
                    best = Some((ci, z));
                }
            }
            best.is_some_and(|(ci, _)| e.candidates[ci] == e.gold)
        })
        .collect()
}

fn acc(v: &[bool]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().filter(|&&b| b).count() as f64 / v.len() as f64
}

pub fn run_truncation_probe(
    opts: &RunOptions,
    topts: &TruncationProbeOptions,
) -> Result<TruncationProbeOutput, String> {
    use crate::laya::riir::agent::DeviceKind;
    let device = DeviceKind::from_env()
        .map(|d| format!("{d:?}"))
        .unwrap_or_else(|_| "default".to_string());
    let ckpt = "english";
    let agent = super::load_laya_agent(ckpt, crate::laya::config::Checkpoint::English)?;

    let mut suites: Vec<TruncationSuiteRow> = Vec::new();
    let mut skipped: Vec<(String, String)> = Vec::new();
    let mut n_stages = 0usize;

    for spec in SUITES {
        if !opts.suites.is_empty() {
            if !opts.suites.iter().any(|s| s == spec.name) {
                continue;
            }
        } else if spec.named_only {
            continue;
        }
        let prepared = match prepare(spec, &opts.datasets_dir) {
            Ok(p) => p,
            Err(e) => {
                skipped.push((spec.name.to_string(), format!("prepare: {e}")));
                continue;
            }
        };
        if prepared.cal_cases.is_empty() {
            skipped.push((
                spec.name.to_string(),
                "no cal slice (corpus-optional)".into(),
            ));
            continue;
        }
        let cal_idx = stride_indices(prepared.cal_cases.len(), topts.max_cal_cases);
        let eval_idx = stride_indices(prepared.suite.cases.len(), topts.max_cases);
        eprintln!(
            "[truncation-probe] {}: cal {} case(s), eval {} case(s)",
            spec.name,
            cal_idx.len(),
            eval_idx.len()
        );
        let mut score_skips = 0usize;
        let cal = capture_cases(
            &agent,
            &prepared.cal_cases,
            &cal_idx,
            &mut skipped,
            &mut score_skips,
        )?;
        let eval = capture_cases(
            &agent,
            &prepared.suite.cases,
            &eval_idx,
            &mut skipped,
            &mut score_skips,
        )?;
        if cal.is_empty() || eval.is_empty() {
            skipped.push((spec.name.to_string(), "no choice/noul captures".into()));
            continue;
        }

        // Serving reference on the same eval questions.
        let mut serving: Vec<bool> = Vec::new();
        for &ci in &eval_idx {
            let case = &prepared.suite.cases[ci];
            let answers = match agent.system_one(&case.state, &case_questions(case)) {
                Ok(a) => a,
                Err(e) => {
                    skipped.push((case.id.clone(), format!("system_one: {e}")));
                    continue;
                }
            };
            for (qi, q) in case.questions.iter().enumerate() {
                if q.kind == QKind::Score {
                    continue;
                }
                let Some(ans) = answers.get(qi) else { break };
                let (_p, pick) = super::laya_prob_pick(q, ans);
                serving.push(pick == case.gold[qi].idx);
            }
        }

        let mut labels: Vec<String> = cal.iter().map(|c| c.gold.clone()).collect();
        labels.sort_unstable();
        labels.dedup();
        let unseen = eval
            .iter()
            .filter(|e| labels.binary_search(&e.gold).is_err())
            .count();
        let stages = cal[0].pooled[0].len();
        n_stages = n_stages.max(stages);
        // Stage ordinals: layer count L = stages − 1; the cut after layer k
        // is stage k. ½ = round(L/2), ¾ = round(3L/4), full = L.
        let layers = stages - 1;
        let half = layers.div_ceil(2);
        let tq = (3 * layers + 2) / 4;

        let mut curves = Vec::new();
        for (pi, pool) in POOLS.iter().enumerate() {
            let per_stage: Vec<Vec<bool>> = (0..stages)
                .map(|s| refit_and_read(&cal, &eval, &labels, pi, s))
                .collect();
            let acc_by_stage: Vec<f64> = per_stage.iter().map(|v| acc(v)).collect();
            let (a_h, a_t, a_f) = (acc_by_stage[half], acc_by_stage[tq], acc_by_stage[layers]);
            let ratio = |a: f64| (a_f > 0.0).then(|| a / a_f);
            let (mut b, mut c) = (0usize, 0usize);
            for (h, f) in per_stage[half].iter().zip(&per_stage[layers]) {
                match (*h, *f) {
                    (false, true) => b += 1,
                    (true, false) => c += 1,
                    _ => {}
                }
            }
            curves.push(TruncationCurve {
                pool: *pool,
                acc_by_stage,
                half_stage: half,
                three_quarter_stage: tq,
                full_stage: layers,
                acc_half: a_h,
                acc_three_quarter: a_t,
                acc_full: a_f,
                retention_half: ratio(a_h),
                retention_three_quarter: ratio(a_t),
                discord_full_only: b,
                discord_half_only: c,
            });
        }
        suites.push(TruncationSuiteRow {
            suite: spec.name.to_string(),
            cal_questions: cal.len(),
            eval_questions: eval.len(),
            labels: labels.len(),
            eval_unseen_gold: unseen,
            skipped_score_questions: score_skips,
            serving_accuracy: acc(&serving),
            curves,
        });
    }

    let min_ret = |pool: Pool| {
        suites
            .iter()
            .filter_map(|s| s.curves.iter().find(|c| c.pool == pool))
            .map(|c| c.retention_half)
            .try_fold(f64::INFINITY, |m, r| r.map(|r| m.min(r)))
            .filter(|m| m.is_finite())
    };
    let (min_mean, min_last) = (min_ret(Pool::Mean), min_ret(Pool::Last));
    let best = match (min_mean, min_last) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    let t02_branch = match best {
        Some(r) if r >= 0.95 => format!(
            "SEAM-ONLY — ½-depth refit retention {r:.3} ≥ 0.95 on every seated suite: \
             no training needed (Phase 3 path; T1.2 latency bar still owed)"
        ),
        Some(r) => format!(
            "TRAIN — ½-depth refit retention {r:.3} < 0.95 on at least one suite: \
             Phase 1 justified"
        ),
        None => "UNDECIDED — a suite's full-depth control read 0 (no honest ratio)".into(),
    };

    Ok(TruncationProbeOutput {
        checkpoint: ckpt.into(),
        device,
        max_cases: topts.max_cases,
        max_cal_cases: topts.max_cal_cases,
        stages: n_stages,
        suites,
        min_retention_half_mean: min_mean,
        min_retention_half_last: min_last,
        t02_branch,
        skipped,
    })
}

#[must_use]
pub fn render_truncation_probe_markdown(out: &TruncationProbeOutput) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "# Truncation-ceiling probe (riir-train Plan 484 T0)\n\n\
         checkpoint `{}` · device {} · stages {} · ≤{} eval / ≤{} cal case(s) per suite\n",
        out.checkpoint, out.device, out.stages, out.max_cases, out.max_cal_cases
    );
    let _ = writeln!(
        s,
        "| suite | pool | cal q | eval q | labels | unseen | serving | ½ (stage) | ¾ (stage) | full | ret ½ | ret ¾ | b/c ½ vs full |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    let f = |r: Option<f64>| r.map_or("—".to_string(), |v| format!("{v:.3}"));
    for row in &out.suites {
        for c in &row.curves {
            let _ = writeln!(
                s,
                "| {} | {:?} | {} | {} | {} | {} | {:.3} | {:.3} ({}) | {:.3} ({}) | {:.3} | {} | {} | {}/{} |",
                row.suite,
                c.pool,
                row.cal_questions,
                row.eval_questions,
                row.labels,
                row.eval_unseen_gold,
                row.serving_accuracy,
                c.acc_half,
                c.half_stage,
                c.acc_three_quarter,
                c.three_quarter_stage,
                c.acc_full,
                f(c.retention_half),
                f(c.retention_three_quarter),
                c.discord_full_only,
                c.discord_half_only,
            );
        }
    }
    let _ = writeln!(
        s,
        "\nmin ½ retention: mean {} · last {}\n\n**T0.2 branch:** {}\n",
        f(out.min_retention_half_mean),
        f(out.min_retention_half_last),
        out.t02_branch
    );
    if !out.skipped.is_empty() {
        let _ = writeln!(s, "skipped: {}", out.skipped.len());
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cap(gold: &str, cands: &[&str], v: &[f32]) -> Captured {
        let mut x = v.to_vec();
        unit_norm(&mut x);
        Captured {
            gold: gold.into(),
            candidates: cands.iter().map(|s| s.to_string()).collect(),
            pooled: [vec![x.clone()], vec![x]],
        }
    }

    #[test]
    fn refit_separates_a_separable_stage_and_refuses_unseen_gold() {
        let cal = vec![
            cap("a", &["a", "b"], &[1.0, 0.0]),
            cap("a", &["a", "b"], &[0.9, 0.1]),
            cap("b", &["a", "b"], &[0.0, 1.0]),
            cap("b", &["a", "b"], &[0.1, 0.9]),
        ];
        let eval = vec![
            cap("a", &["a", "b"], &[0.8, 0.2]),
            cap("b", &["a", "b"], &[0.2, 0.8]),
            cap("z", &["z", "a"], &[0.8, 0.2]), // unseen gold → wrong
        ];
        let mut labels: Vec<String> = vec!["a".into(), "b".into()];
        labels.sort_unstable();
        let r = refit_and_read(&cal, &eval, &labels, 0, 0);
        assert_eq!(r, vec![true, true, false]);
        // Determinism: a second refit reads identically.
        assert_eq!(r, refit_and_read(&cal, &eval, &labels, 1, 0));
    }

    #[test]
    fn noul_keys_follow_the_gold_wire_order() {
        let q = SuiteQuestion {
            qid: "q".into(),
            kind: QKind::Noul,
            instructions: String::new(),
            criteria: Value::Null,
        };
        assert_eq!(candidate_keys(&q).unwrap(), vec!["no", "yes"]);
    }
}
