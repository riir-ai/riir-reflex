//! Plan 015 T4b — the derived lane's echo PROBE (the cal-side, report-only
//! evidence instrument for both echo arms).
//!
//! The `--derived-ab` gate (T4a + T4b, in `runner/derived_lane.rs`) REFUSES
//! a read whose echo flips — the protection. This probe is the EVIDENCE
//! instrument: it runs the SAME two echo arms (the Sattolo relabel + the
//! train-pool paraphrase) on the CAL slice and prints the verdicts as DATA
//! — a collapse is the finding, never a run refusal. **No test read, no
//! ledger touch** — the frozen-read law is untouched (the probe reads the
//! cal slice only, which the run's own cal fit also reads).
//!
//! Why the probe exists: the bench-209 frozen reads are STAMPED — re-running
//! `--derived-ab` on the same (suite, split) refuses at the ledger before
//! the echo runs, so the T4b evidence for already-read suites can only come
//! from a cal-side instrument. The seat verdict (PROVISIONAL pending T4b)
//! adjudicates on this probe's output.
//!
//! Scope: the modelless base posture only (the bench-209 recipes' class) —
//! an nb/ridge recipe refuses typed; the full base-lane support lives in
//! the gate. Suites outside the recipe file are skipped with disclosure.
//!
//! Report-only: exit 0 on every successful read; the verdicts (fires /
//! retains / vacuous) are in the JSON + markdown. There is deliberately no
//! RED here — a `paraphrase_fires` row is the honest finding the plan's
//! verdict adjudicates, never a run failure.
//!
//! Box state: the provenance line rides the output (the Issue-021 law).

use serde::Serialize;

use super::{
    FittedPosture, ModellessInput, Prepared, RunOptions, SUITES, SuiteSpec, build_engine_with,
    fit_posture_inner, git_sha, hostname_refusing_unknown, iso8601_utc, prepare,
};
use crate::engine::EngineConfig;
use crate::harness::box_state::capture;
use crate::harness::derived_recipe::{Recipe, RecipeFile};
use crate::harness::runner::derived_lane::{EchoProbeSuite, derived_echo_probe_pass};
use crate::harness::runner::{Eval, Latency, eval_engine};

/// The default suites the probe covers when `--suites` is empty: the
/// bench-209 frozen-read suites.
pub const DEFAULT_DERIVED_ECHO_PROBE_SUITES: &[&str] = &["banking77", "sst5"];

#[derive(Debug, Clone, Serialize)]
pub struct DerivedEchoProbeMeta {
    pub date_utc: String,
    pub git_sha: Option<String>,
    pub host: String,
    pub datasets_dir: String,
    pub recipe_path: String,
    pub measurement_posture: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DerivedEchoProbeOutput {
    pub meta: DerivedEchoProbeMeta,
    pub suites: Vec<EchoProbeSuite>,
    /// Per-suite rows the probe could not run (prepare failures, recipes
    /// missing from the file, typed refusals) — disclosed, never silent.
    pub skipped: Vec<(String, String)>,
    pub box_state: crate::harness::box_state::BoxState,
}

macro_rules! with_echo_width {
    ($n:literal, $spec:expr, $prepared:expr, $recipe:expr) => {
        echo_probe_suite::<$n>($spec, $prepared, $recipe)
    };
}

/// Run the probe over the selected suites. The recipe file arrives ALREADY
/// PARSED (the bin's `--derived-ab` posture — one parse, one source of
/// record); `recipe_path` is provenance only.
pub fn run_derived_echo_probe(
    opts: &RunOptions,
    file: &RecipeFile,
    recipe_path: &str,
) -> Result<DerivedEchoProbeOutput, String> {
    let mut suites = Vec::new();
    let mut skipped: Vec<(String, String)> = Vec::new();
    for spec in SUITES {
        if !opts.suites.is_empty() {
            if !opts.suites.iter().any(|s| s == spec.name) {
                continue;
            }
        } else if spec.named_only || !DEFAULT_DERIVED_ECHO_PROBE_SUITES.contains(&spec.name) {
            continue;
        }
        let recipe = match file.recipes.iter().find(|r| r.suite == spec.name) {
            Some(r) => r,
            None => {
                skipped.push((
                    spec.name.to_string(),
                    "no recipe in the file for this suite".to_string(),
                ));
                continue;
            }
        };
        let prepared = match prepare(spec, &opts.datasets_dir) {
            Ok(p) => p,
            Err(e) => {
                skipped.push((spec.name.to_string(), format!("prepare: {e}")));
                continue;
            }
        };
        eprintln!("═══ suite {} (derived echo probe) ═══", spec.name);
        let rep = match prepared.labels.len() {
            2 => with_echo_width!(2, spec, &prepared, recipe),
            3 => with_echo_width!(3, spec, &prepared, recipe),
            4 => with_echo_width!(4, spec, &prepared, recipe),
            5 => with_echo_width!(5, spec, &prepared, recipe),
            6 => with_echo_width!(6, spec, &prepared, recipe),
            7 => with_echo_width!(7, spec, &prepared, recipe),
            8 => with_echo_width!(8, spec, &prepared, recipe),
            10 => with_echo_width!(10, spec, &prepared, recipe),
            15 => with_echo_width!(15, spec, &prepared, recipe),
            59 => with_echo_width!(59, spec, &prepared, recipe),
            77 => with_echo_width!(77, spec, &prepared, recipe),
            n => Err(format!(
                "no engine instantiation for {n} domains — extend the dispatch \
                 table in derived_echo_probe.rs"
            )),
        };
        match rep {
            Ok(r) => suites.push(r),
            Err(e) => skipped.push((spec.name.to_string(), e)),
        }
    }
    Ok(DerivedEchoProbeOutput {
        meta: DerivedEchoProbeMeta {
            date_utc: iso8601_utc(),
            git_sha: git_sha(),
            host: hostname_refusing_unknown(),
            datasets_dir: opts.datasets_dir.display().to_string(),
            recipe_path: recipe_path.to_string(),
            measurement_posture: "cal-side echo probe (no test read, no ledger)".to_string(),
        },
        suites,
        skipped,
        box_state: capture(),
    })
}

/// One suite: the deployed modelless posture (the routing-probe scaffold's
/// BARE-input literal — the measurement rides the same engine the run's
/// raw arm builds), then the cal-side echo pass.
fn echo_probe_suite<const N: usize>(
    spec: &SuiteSpec,
    prepared: &Prepared,
    recipe: &Recipe,
) -> Result<EchoProbeSuite, String> {
    let inp = ModellessInput {
        spec,
        cascade_worthiness: false,
        gate_fit_selection: false,
        gate_distance_only: false,
        gate_fit_calibrated: true,
        gate_rho: None,
        gate_risk_target: None,
        esc_delta_fit: None,
        kn_route: false,
        drafter_fix: crate::engine::DrafterFix::Off,
        pick_latch: None,
        route_census: false,
        bm25_floor: false,
        bm25_floor_stemmed: false,
        suite: &prepared.suite,
        train: &prepared.train,
        state_strs: &prepared.state_strs,
        cal_cases: &prepared.cal_cases,
        cal_state_strs: &prepared.cal_state_strs,
        labels: &prepared.labels,
        want_by_type: false,
        corpus_cap_per_label: spec.corpus_cap_per_label,
        head_scale: 0.0,
        head_select: false,
        nb_select: false,
        oc_select: false,
        ridge_select: false,
        genome_select: false,
        genome_accept_margin: 0.0,
        cap_source_base: "registry",
        cal_select_caps: &[],
        pool_rows: &prepared.pool_rows,
        pair_head_ab: false,
        nli_feature_ab: false,
        nli_m1: false,
        #[cfg(feature = "mc_ensemble")]
        mc_ab: None,
        density_gate: false,
        set_refine: None,
        derived: None,
        suffix: None,
        gate_fit_cases_override: None,
        leak_flags: None,
    };
    let FittedPosture {
        effective_cap,
        default_cfg,
        score_threshold,
        distance_threshold,
        ..
    } = fit_posture_inner::<N>(&inp)?;
    let cfg = EngineConfig {
        score_threshold,
        distance_threshold,
        ..default_cfg
    };
    let (mut cal_engine, _) = build_engine_with::<N>(
        spec.name,
        &prepared.train,
        &prepared.labels,
        effective_cap,
        cfg,
        &[],
    )?;
    // The cal eval — the SAME posture the run's raw arm's cal fit reads
    // (the deployed engine at the fitted posture; the echo's modelless
    // base probs are exactly these).
    let (cal_eval, _): (Eval, Latency) = if prepared.cal_cases.is_empty() {
        (
            Eval {
                probs: vec![],
                picks: vec![],
                confs: vec![],
                abstained: vec![],
                causes: vec![],
                distances: vec![],
            },
            Latency {
                p50_ms: 0.0,
                p99_ms: 0.0,
                tail_support: 0,
                extremes: None,
                determinism_ok: None,
                determinism_n: None,
                durs_us: Vec::new(),
            },
        )
    } else {
        eval_engine(
            &mut cal_engine,
            &prepared.cal_cases,
            &prepared.cal_state_strs,
            false,
        )?
    };
    derived_echo_probe_pass(
        recipe,
        spec.name,
        &prepared.labels,
        &prepared.cal_cases,
        &prepared.cal_state_strs,
        &cal_eval,
    )
}

pub fn render_derived_echo_probe_markdown(out: &DerivedEchoProbeOutput) -> String {
    let mut s = String::new();
    s.push_str("# derived echo probe (plan 015 T4b — cal-side, report-only)\n\n");
    s.push_str(&format!(
        "- date: {} · git: {} · host: {}\n- datasets: `{}` · recipes: `{}`\n- posture: {}\n- box: {}\n\n",
        out.meta.date_utc,
        out.meta.git_sha.as_deref().unwrap_or("unknown"),
        out.meta.host,
        out.meta.datasets_dir,
        out.meta.recipe_path,
        out.meta.measurement_posture,
        serde_json::to_string(&out.box_state).unwrap_or_default(),
    ));
    for r in &out.suites {
        s.push_str(&format!(
            "## {} — {} ops, {} cal questions, digest `{}`\n\n",
            r.suite,
            r.ops.len(),
            r.n_cal,
            &r.recipe_digest[..12.min(r.recipe_digest.len())],
        ));
        match &r.relabel {
            Some(e) => {
                s.push_str(&format!(
                    "- relabel (T4a): honest {:.4} → permuted {:.4} (seed {}){}\n",
                    e.honest_cal_acc,
                    e.permuted_cal_acc,
                    e.seed,
                    if r.relabel_fires {
                        " — **FIRES** (permuted >= honest)"
                    } else {
                        " — survives"
                    },
                ));
            }
            None => s.push_str("- relabel (T4a): skipped (sub-2-label suite)\n"),
        }
        match &r.paraphrase {
            Some(p) => {
                s.push_str(&format!(
                    "- paraphrase (T4b): honest {:.4} → paraphrased {:.4}, base-only {:.4} \
                     (margin {:.4}, retention **{:.3}** vs the 0.5 bar; {} docs / {} of {} \
                     drawn tokens substituted, seed {}){}\n",
                    p.honest_cal_acc,
                    p.paraphrased_cal_acc,
                    p.base_only_cal_acc,
                    r.content_margin.unwrap_or(f64::NAN),
                    r.retention_ratio.unwrap_or(f64::NAN),
                    p.n_docs_paraphrased,
                    p.n_tokens_substituted,
                    p.n_tokens_drawn,
                    p.seed,
                    if r.paraphrase_fires {
                        " — **FIRES** (retention < 0.5: the fit is keyed on exact cal surface \
                         strings, not same-label structure)"
                    } else {
                        " — retains (the fit reads same-label structure)"
                    },
                ));
            }
            None => {
                s.push_str(&format!(
                    "- paraphrase (T4b): skipped — {}\n",
                    r.paraphrase_skip.as_deref().unwrap_or("unknown reason"),
                ));
            }
        }
        s.push('\n');
    }
    if !out.skipped.is_empty() {
        s.push_str("## skipped\n\n");
        for (suite, why) in &out.skipped {
            s.push_str(&format!("- `{suite}`: {why}\n"));
        }
        s.push('\n');
    }
    s
}
