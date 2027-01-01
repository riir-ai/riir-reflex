//! The Plan 603 T1.5 harness runner: builds each suite from the fetched
//! datasets-server row files, runs BOTH lanes over byte-identical questions,
//! and emits the honest per-task tables (`results.json` + `TABLES.md`).
//!
//! Lane contracts:
//! - **modelless** — [`crate::engine::DecisionEngine`], one domain per label
//!   (corpus-is-the-model: train-split texts of that label, capped per
//!   label), sigmoid-gate calibration fit on a train-tail calibration slice
//!   via `observe`, fused abstain at the birth-measured thresholds.
//! - **laya** (feature `laya-riir`) — [`crate::laya::riir::RiirAgent`], the
//!   G5-parity-gated forward (the riir-owned backend since the candle
//!   removal, `.issues/006`); hard metrics read the same answer
//!   envelope the reference benches read (rounded-4 probabilities, max-prob
//!   confidence per protocols §5.1).
//!
//! Honesty rules enforced here (plan caveats 3/4):
//! - every number in the tables comes from a run of THIS binary — nothing
//!   hand-typed;
//! - the bit-identity determinism CLAIM is scoped to the modelless lane
//!   (caveat 3); the laya lane gets the same observed repeat check and it is
//!   REPORTED, but the published claim stays the modelless one;
//! - losses are printed, never hidden (the zero-shot-breadth caveat).
//!
//! Protocol divergences from the laya reference (documented, deliberate):
//! - option sampling for `massive_intent_en` uses SplitMix64 (suites.rs), not
//!   CPython MT19937 — the comparison integrity that matters is that BOTH
//!   lanes here answer byte-identical questions, which this runner
//!   guarantees by construction (one Suite, two renderers);
//! - banking77 uses the `mteb/banking77` mirror (the reference's own
//!   bench_apps variant) because `PolyAI/banking77` is script-based and
//!   unservable (dataset_manifest.md Gaps);
//! - the engine-side context is state + prompt only (wire `criteria` stays
//!   None) — matching the modelless lane's serving path.

use std::collections::{BTreeMap, HashSet};
use std::io::BufRead as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Serialize;
use serde_json::Value;

use crate::embed::EMBED_DIM;
use crate::engine::{
    AbstainCause, DecisionEngine, EngineConfig, ExpertSpec, FusedGateRecommendation,
    GateObservation, Posture, RiskTargetFit, Scratch, recommend_fused_gate, risk_target_fit,
};
use crate::harness::families::SynthData;
use crate::harness::latency::{LatencyExtremes, fmt_p99_cell};
use crate::harness::metrics::{
    CalibrationPair, CaseExactMetrics, ChessMoveMetrics, ConfusionRow, G1Verdict, HardMetrics,
    MultilabelMetrics, brier_of, case_exact_metrics, chess_move_metrics, conformal_naive_floor,
    confusion_top, ece_of, g1_verdict_of, hard_metrics, multilabel_f1_metrics, score_metrics,
    soft_metrics, subset_accuracy,
};
use crate::harness::metrics::{chance_corrected_skill, chance_majority};
use crate::harness::pair_heads::{
    ArmedPair, MAX_ARMED_PAIRS, MIN_CAL_SUPPORT, PairHead, PairHeadAb, PairSubsetRow, select_pairs,
};
#[cfg(feature = "option_cond")]
use crate::harness::suites::typed_gold_events;
use crate::harness::suites::{
    BFCL_ABSTAIN_KEY, CLINC150_KEYS, CONTRACTNLI_KEYS, ISARCASM_KEYS, QKind, Suite, SuiteCase,
    SuiteQuestion, TrainDoc, build_ag_news, build_anli_jdi, build_api_bank, build_banking77_mteb,
    build_bbh, build_bfcl, build_chessbench, build_cladder, build_clinc150, build_contractnli,
    build_cruxeval, build_emotion, build_emotion_syn, build_finentity, build_gpqa, build_gsm8k,
    build_hellaswag_jdi, build_home_appliance, build_isarcasm_b, build_isarcasmeval,
    build_massive_intent_en, build_mmlupro_jdi, build_prompt_injections, build_ragtruth,
    build_s1mb_choice, build_s1mb_noul, build_s1mb_score, build_sata, build_sq_command_safety,
    build_sq_direct_injection, build_sq_indirect_injection, build_sq_malicious_skills,
    build_sq_policy_refusal, build_sq_secret_exfiltration, build_sq_security_triage,
    build_sq_tool_guardrails, build_sst5, build_sst5_syn, build_thai_sib200, build_thai_wisesight,
    build_typed_decisions, build_wanli_en, build_when2call, build_winogrande_jdi, build_xnli_en,
    stratified_selection_slices, stratified_split, train_docs, train_row_label,
};
use crate::pyjson::serialize_state;
use crate::readout::ReadoutMode;
use katgpt_core::sigmoid_calibration::SigmoidGateCalibrator;

/// Issue 038: the count-table lever's selection + the separate transductive column.
mod nb_lane;
// The genome internals are consumed only behind `nb_scope`; the mod itself
// stays compiled in every posture (the `GenomeSelection` type is named
// unconditionally by the report field + the flag-off None binding).
#[cfg_attr(not(feature = "nb_scope"), allow(dead_code))]
mod genome_lane;
#[cfg(feature = "option_cond")]
mod oc_lane;
#[cfg(feature = "nb_ridge")]
mod ridge_lane;
// Issue 044 T3: the modelless NLI pair-feature head A/B (report-only;
// the mod is compiled in every posture — the record type is named
// unconditionally by the report field + the flag-off None binding).
mod nli_lane;
// Issue 047 M1: the xnli VALIDATION-slice reopen lane (pre-registered by
// .plans/006_nli_m1_reopen.md; same compile posture as nli_lane).
mod nli_m1;
pub use nb_lane::{NbCandidate, NbSelection, TRANSDUCTIVE_PROTOCOL, TransductiveReport};
pub use nli_lane::NliFeatureAb;
pub use nli_m1::M1Result;
#[cfg(feature = "option_cond")]
pub use oc_lane::{OcCandidate, OcSelection};
#[cfg(feature = "nb_ridge")]
pub use ridge_lane::{RidgeCandidate, RidgeSelection};

/// Issue 005 (riir-instinct) E0 — the count-table evidence-density
/// measurement (T1, reflex-only). Lives beside [`nb_lane`] as a child
/// module so it reuses [`prepare`], [`selection_slice`] and the suite
/// registry without publishing them.
#[cfg(feature = "nb_scope")]
mod e0;
#[cfg(feature = "nb_scope")]
pub use e0::{E0Meta, E0Output, E0Suite, E0ViewStats, render_e0_markdown, run_e0};

mod distill;
pub use distill::{DistillMeta, DistillOutput, DistillSuite, render_distill_markdown, run_distill};

mod export_encoder_inputs;
pub use export_encoder_inputs::{ExportOutput, ExportSuiteRow, run_export_encoder_inputs};

mod router;
pub use router::{RouterReport, RouterSuite, render_router_markdown, run_teacher_router};

mod ensemble;
pub use ensemble::{
    EnsembleGateMeta, EnsembleGateOutput, EnsembleGateSuite, render_ensemble_gate_markdown,
    run_ensemble_gate,
};

mod synth;
pub use synth::{
    SynthArtifactMeta, SynthOptions, SynthOutput, load_synth_corpus, render_synth_markdown,
    run_synth_corpus, run_synth_plan,
};

pub(crate) mod canaries;
mod corpus_ab;
pub use corpus_ab::composite;
#[cfg(feature = "rho_probe")]
pub use corpus_ab::run_view_ab;
pub use corpus_ab::{CorpusAbOutput, render_corpus_ab_markdown, run_corpus_ab};

// Issue 130 — the Lepski cascade adaptive-depth premise check + G3 cell
// (`--lepski-depth`, report-only, harness-only; G-ISO). Gated: the lane
// rides the opt-in `lepski_depth` feature (implies `modelless` +
// `katgpt-core/estimators`); the serve path is untouched.
#[cfg(feature = "lepski_depth")]
mod lepski_depth;
#[cfg(feature = "lepski_depth")]
pub use lepski_depth::run_lepski_depth;

// Issue 104 — the learnability-gate class: trivial-solver margins over a
// sealed synth artifact (T1 report) + gated-artifact derivation (T2),
// feeding the corpus-ab lane for the frozen paired read (T3).
mod learnability;
pub use learnability::{
    LearnabilityOutput, LearnabilityQuantile, MarginBucket, MarginRow, RungSummary, SolverBlock,
    Tiers, render_learnability_markdown, run_learnability_gate,
};

// Issue 077 — the option-PERMUTATION spread probe (lane-agnostic over the
// `ChoiceOracle` seam; the pure core is `crate::harness::permutation`).
mod perm_probe;
pub use crate::harness::permutation::SpreadVerdict;
pub use perm_probe::{
    CaseRow, DEFAULT_PERM_K, DEFAULT_PERM_MAX_CASES, PermLaneReport, PermProbeMeta,
    PermProbeOptions, PermProbeOutput, PermSuiteReport, render_perm_probe_markdown, run_perm_probe,
};

// Issue 119 — the context-invariance probe (additive input transforms,
// placebo-controlled; the pure core is `crate::harness::context_transform`).
mod ctx_probe;
pub use ctx_probe::{
    CtxPooled, CtxProbeMeta, CtxProbeOptions, CtxProbeOutput, CtxSuiteReport, DEFAULT_CTX_K,
    DEFAULT_CTX_MAX_CASES, render_ctx_probe_markdown, run_ctx_probe,
};

// riir-train 657 R8 — the label-PERMUTATION accuracy probe (lane-agnostic
// over the `ChoiceOracle` seam; the pure core is `crate::harness::label_perm`;
// pairs through the `robust_ab` degradation statistic).
mod label_perm;
pub use label_perm::{
    DEFAULT_LABEL_PERM_MAX_CASES, LabelPermLaneRow, LabelPermOptions, LabelPermOutput,
    LabelPermSeedMap, LabelPermSuiteReport, render_label_perm_markdown, run_label_perm_probe,
};

// Issue 090 A1–A3 — the decoy-augmentation / null-stability probe: the
// pure core (`harness::null_stability`) + this runner half behind the
// `NullOracle` seam (modelless control + opt-in comparison cells).
mod null_probe;
pub use crate::harness::null_stability::{DEFAULT_NULL_K, DEFAULT_NULL_MAX_CASES, NullVerdict};
pub use null_probe::{
    NullLaneReport, NullProbeMeta, NullProbeOptions, NullProbeOutput, NullSuiteReport,
    render_null_probe_markdown, run_null_probe,
};

// Issue 094 T2 — the residual-stability depth probe (riir-infer Issue 1106's
// consumer): report-only, CPU-budgeted, behind `twt_profile`.
#[cfg(feature = "twt_profile")]
mod depth_probe;
#[cfg(feature = "twt_profile")]
pub use depth_probe::{
    DepthProbeOptions, DepthProbeOutput, DepthRow, DepthSuiteRow, render_depth_probe_markdown,
    run_depth_probe,
};
// riir-train Plan 484 T0 — the truncation-ceiling probe: refit heads at
// ½ / ¾ / full encoder depth (report-only, behind `twt_profile`).
#[cfg(feature = "twt_profile")]
mod truncation_probe;
#[cfg(feature = "twt_profile")]
pub use truncation_probe::{
    TruncationProbeOptions, TruncationProbeOutput, render_truncation_probe_markdown,
    run_truncation_probe,
};
// Issue 094 T3 — the clef HEADFUL confidence-candidate probe: the local
// ANE lane's last-position vocabulary entropy against BOTH floors
// (conformal + modal). Report-only, macOS + `clef-ane` only.
#[cfg(all(feature = "clef-ane", target_os = "macos"))]
mod clef_conf_probe;
#[cfg(all(feature = "clef-ane", target_os = "macos"))]
pub use clef_conf_probe::{
    ClefConfProbeOptions, ClefConfProbeOutput, ClefConfRow, ClefConfSuiteRow,
    render_clef_conf_probe_markdown, run_clef_conf_probe,
};

// Issue 090 C1 — the rubric-covariance + route-agreement probe: the pure
// core (`harness::rubric`) + this runner half (modelless control; the
// wire surface renders through the serve edge's own translate → decide →
// map_answers path).
mod rubric_probe;
pub use rubric_probe::{
    DEFAULT_RUBRIC_MAX_CASES, DEFAULT_RUBRIC_SUITES, RubricProbeOptions, RubricProbeOutput,
    RubricSuiteReport, RubricVerdict, render_rubric_markdown, run_rubric_probe,
};

// Issue 969 T3 — the pick_domain router-statistics liveness CONTROL (the
// K3 arm's paired control; the engine seam is `Scratch::forced_domain`).
mod router_stats_probe;
pub use router_stats_probe::{
    CONTROL_CHANGE_WALL, DEFAULT_ROUTER_STATS_MAX_CASES, DEFAULT_ROUTER_STATS_SUITES,
    RouterStatsOptions, RouterStatsOutput, RouterStatsSuite, RouterStatsVerdict,
    render_router_stats_markdown, run_router_stats_probe,
};

// Issue 107 — the routing-state probe + pinned-path replay PoC (Research
// 014 / arXiv:2611.03526): T1 supervised probe over routing-state features
// (score-vector arm MANDATORY via `routing_directions` + `Scratch.q`), T2
// report-only mode-path pins through the forced_domain seam. NO promotion
// anywhere (T2.3) — a worthwhile replay posture files a NEW issue.
mod routing_state_probe;
pub use routing_state_probe::{
    DEFAULT_ROUTING_STATE_PROBE_MAX_CASES, DEFAULT_ROUTING_STATE_PROBE_SUITES, ProbeVerdict,
    RoutingProbeMeta, RoutingProbeSuite, RoutingStateProbeOptions, RoutingStateProbeOutput,
    render_routing_state_probe_markdown, run_routing_state_probe,
};

mod density_pilot;
mod echo_gates;

// Issue 117 T1 — the ESC-capture harness arm (the cal-side outcome join;
// the split law lives in the module — massive_intent_en only, banking77
// forbidden, test ids asserted disjoint from every captured id).
mod esc_capture;
pub use density_pilot::{
    DensityPilotMeta, DensityPilotOutput, DensityPilotSuite, DensityRung,
    render_density_pilot_markdown, run_density_pilot,
};
mod gate_drift;
pub use gate_drift::{
    DEFAULT_MAX_IN_PER_SUITE, DEFAULT_MAX_OFF_PER_SOURCE, GATE_DRIFT_FAMILY,
    GATE_DRIFT_OFF_SOURCES, GateDriftMeta, GateDriftOptions, GateDriftOutput, GateDriftSizeCell,
    render_gate_drift_markdown, run_gate_drift,
};

// Issue 109 — the gate-fit threshold-stability audit (report-only).
mod gate_stability;
pub use gate_stability::{
    DEFAULT_MAX_EVAL_PER_SUITE, GATE_STABILITY_ITERS, GATE_STABILITY_SEED, GATE_STABILITY_SUITES,
    GateStabilityOptions, GateStabilityOutput, render_gate_stability_markdown, run_gate_stability,
};

// riir-rethink Issue 065 — the frozen-transfer probe (report-only; the
// instrument lives in this module tree, the records land rethink-side).
mod transfer_probe;
pub use transfer_probe::{
    IDENTITY_EPS, INSTRUMENT_NOTE, MATCH_CAP, MAX_LABELS, MIN_ORACLE_R, MIN_RATIO_CLASSES,
    MIN_SUPPORT_PER_CLASS, NULL_ROTATE, TRANSFER_PROBE_SUITES, TransferProbeOutput,
    render_transfer_probe_markdown, run_transfer_probe,
};

// Issue 112 T4 — the `--gate-risk-target` certified-abstention lever
// (report-only; the engine posture lives in `engine::threshold`).
mod risk_target;
pub use risk_target::{
    RISK_TARGET_DELTA, RiskTargetReport, aggregate as risk_target_aggregate,
    extract_rows as risk_target_extract_rows, render_markdown as render_risk_target_markdown,
};

// Issue 121 — the BM25 lexical floor lane (report-only; the scorer lives
// in `crate::bm25_floor`, this is the harness wiring).
mod bm25_lane;
pub use bm25_lane::Bm25FloorReport;

// Plan 015 T4a/T6 — the derived lane's runner half: the paired frozen-read A/B
// (`--derived-ab`), the relabel echo gate, and the durable frozen-read ledger.
pub mod derived_lane;

// Issue 146 — the suffix-correction arm (Research 716 F2): corrections-as-data
// (engramer-rs fit), the cal token dump, the suffix frozen-read ledger.
pub mod suffix_correction;
pub use suffix_correction::{SuffixDumpReport, dump_cal, render_dump_markdown};

// Plan 015 T4b — the derived lane's echo PROBE (cal-side, report-only):
// both echo arms as DATA for already-frozen suites (no test read, no
// ledger); the gate in derived_lane stays the refusal authority.
mod derived_echo_probe;
pub use derived_echo_probe::{
    DEFAULT_DERIVED_ECHO_PROBE_SUITES, DerivedEchoProbeOutput, render_derived_echo_probe_markdown,
    run_derived_echo_probe,
};

// Issue 121 B1/B2 — the per-row flip census (report-only exclusive mode).
mod row_flip;
pub use row_flip::{
    RowFlipCensusOptions, RowFlipCensusOutput, render_row_flip_census_markdown, run_row_flip_census,
};

// Issue 108 — the gold-support ceiling probe (report-only, judge seat).
pub(crate) mod ceiling_probe;
pub use ceiling_probe::{
    CONTRACT_VERSION, CONTROL_CATCH_BAR, CROSS_FAMILY_KAPPA_BAR, CeilingProbeOptions,
    CeilingProbeOutput, DEFAULT_FLIPPED_CONTROLS, JUDGE_MODEL_ENV, JUDGE_URL_ENV, MIN_SAMPLE_N,
    render_ceiling_probe_markdown, run_ceiling_probe,
};

// Issue 098 T1: the comparison-lane bodies carved out of this file - the
// laya/CLM/jsonl-oracle/GLiNER/Bekko/AgentJev/clef lanes in `lanes_wire`,
// the hosted HTTP lanes + the TeacherWireLane family in `lanes_hosted`.
// Call sites below keep the bare names via the glob re-imports; the two
// explicit re-exports hold the external paths (`parse_python_answer` for
// tests/harness_units.rs, `JsonlOracle` for distill's `super::` paths).
mod lanes_hosted;
mod lanes_wire;
use self::lanes_hosted::*;
pub(crate) use self::lanes_wire::JsonlOracle;
pub use self::lanes_wire::parse_python_answer;
mod report;
pub use self::report::render_markdown;

// Issue 098 T3b: the run-loop phase fns (validation → per-suite
// orchestration → meta) carved out of this file; the re-export keeps
// the public `runner::run` path unchanged.
mod run_phases;
// Issue 100: the inductive-bias lane-seating diagnostics (report-only).
mod robust_ab;
pub use self::run_phases::run;

use self::lanes_wire::*;

/// Where the fetch layer leaves the row files.
pub const DEFAULT_DATASETS_DIR: &str = ".raw/datasets";

/// The SplitMix64 option seed for MASSIVE (any fixed value; reproducibility
/// is what matters, not the value).
pub const MASSIVE_OPTION_SEED: u64 = 0x0603_2026_0922;

// ── suite registry ──────────────────────────────────────────────────────

struct SuiteSpec {
    name: &'static str,
    /// The suite's data home on disk (defaults to `name`; the Issue-047
    /// validation suite shares `xnli_en`'s dir, whose manifest digests
    /// stay keyed there).
    dataset_dir: &'static str,
    /// Test-row eval cap (0 = all rows on disk).
    test_cap: usize,
    /// Calibration-slice cap (train rows reused as cases; 0 = none).
    cal_cap: usize,
    corpus_cap_per_label: usize,
    /// The eval split's file name on disk ("test" everywhere except the
    /// Issue-047 validation-confirmation suite, which reads `validation`
    /// and never touches the spent test split — R1).
    eval_split: &'static str,
    /// Runs ONLY when named in `--suites` — never a default-run member
    /// (a 2490-case confirmation slice would tax every default run, and
    /// its laya seat would be meaningless spend).
    named_only: bool,
    /// false = the suite arms its engine over a universe that DELIBERATELY
    /// exceeds the gold space (Plan 010's s1mb variable-option breadth:
    /// long-tail keys are presented, rarely gold) — the slice-integrity
    /// audit's label-coverage law is scoped OFF while its identity checks
    /// stay ON. Starved labels ride the Issue-039 fallback, disclosed.
    coverage_audit: bool,
    build: fn(&Value, usize) -> Suite,
    /// Some(build) = in-process synthetic suite (Issue 004): no dataset
    /// files — `prepare` never touches `dir`, the builder self-splits
    /// corpus/cal/eval, and the caps above are ignored.
    synthetic: Option<fn() -> SynthData>,
    /// false = the modelless lane has no honest answer for the suite —
    /// the runner skips it LOUDLY (an absence line, never a silent zero)
    /// and only the LLM lanes answer. Two classes:
    /// - synthetic suites: the modelless lane has no KV cache, so a
    ///   modelless answer would be a fake task (Issue 004 T3).
    /// - dataset suites (the CORPUS-OPTIONAL posture, issue 114 T3): no
    ///   lawful train pool exists — `prepare` skips the train/cal/pool
    ///   load entirely (the slice audit is vacuous without a pool) and
    ///   the suite answers on its eval surface only, LLM lanes only.
    ///   A corpus arrives only through the suite's recorded re-open lane;
    ///   the flag flips back then, never silently.
    ///
    /// All six harness families are true since Issue 045; the flag stays
    /// as the declared-inability machinery.
    modelless_lane: bool,
}

// Plan 010's shared S1MB registry block (three suites by decision kind, the
// generic build_s1mb_* builders; the caps' shape: cal 200 like the big
// suites, corpus 16/label — the choice suite's option-key union is hundreds
// wide, so per-label caps bound the corpus without starving frequent keys;
// noul's two labels × 64 = 128, its train half carries 6,182). All three
// are `named_only` — 13k test questions must never tax a default run.
macro_rules! s1mb_spec {
    ($name:literal, $corpus_cap:literal, $build:path) => {
        SuiteSpec {
            name: $name,
            dataset_dir: $name,
            test_cap: 0, // the split IS the protocol half (converter-written)
            cal_cap: 200,
            corpus_cap_per_label: $corpus_cap,
            eval_split: "test",
            named_only: true,
            coverage_audit: false, // the presented universe exceeds the gold space (breadth suite)
            build: $build,
            synthetic: None,
            modelless_lane: true,
        }
    };
}

/// Per-suite registry. Domain counts are pinned to the FETCHED test rows
/// (dataset_manifest.md); the runner asserts them at build time so a
/// silently different fetch fails loud instead of mis-arming the engine.
const SUITES: &[SuiteSpec] = &[
    // Plan 010: the S1MB lane (named-only; s1mb_fetch_convert.py writes the
    // splits). First so the trio reads together.
    s1mb_spec!("s1mb_choice", 16, build_s1mb_choice),
    s1mb_spec!("s1mb_noul", 64, build_s1mb_noul),
    s1mb_spec!("s1mb_score", 16, build_s1mb_score),
    SuiteSpec {
        name: "typed_decisions",
        dataset_dir: "typed_decisions",
        test_cap: 0, // all 400 — no sampling (protocols §3.1)
        cal_cap: 100,
        corpus_cap_per_label: 48,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_typed_decisions,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "ag_news",
        dataset_dir: "ag_news",
        test_cap: 400,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_ag_news,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "emotion",
        dataset_dir: "emotion",
        test_cap: 400,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_emotion,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "sst5",
        dataset_dir: "sst5",
        test_cap: 600,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_sst5,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "prompt_injections",
        dataset_dir: "prompt_injections",
        test_cap: 0, // all 116
        cal_cap: 100,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_prompt_injections,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "xnli_en",
        dataset_dir: "xnli_en",
        test_cap: 300,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_xnli_en,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 047 R1: the M1 reopen lane's confirmation surface — the FULL
    // xnli_en VALIDATION split (~2490 rows), read once, pre-registered by
    // .plans/006_nli_m1_reopen.md. `named_only` keeps it out of default
    // runs; the spent 300-item test split is never loaded (eval_split).
    SuiteSpec {
        name: "xnli_en_val",
        dataset_dir: "xnli_en",
        test_cap: 0, // all validation rows — no sampling
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "validation",
        named_only: true,
        coverage_audit: true,
        build: build_xnli_en,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 080 — the ESC re-source NLI lane (rethink Issue 024 / Research
    // 002): WANLI re-enters the xnli_en niche under a clean CC BY grant.
    // `named_only` (the thai_* precedent — an opt-in via `--suites`, never a
    // default-run member); the eval cap rides the stratified round-robin
    // over the WHOLE 5,000-row test split (the banking77 posture), the pool
    // floor sits on the TRAIN_CAP=20000 pull (slice_guard 16_000).
    SuiteSpec {
        name: "wanli_en",
        dataset_dir: "wanli_en",
        test_cap: 300,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_wanli_en,
        synthetic: None,
        modelless_lane: true,
    },
    // rethink Research 002 §Execution step 1 — the first-party synthetic
    // emotion suite (the licence-clean re-entry for the barred dair-ai
    // niche; `scripts/synth_suite.py`). `named_only` (an opt-in via
    // `--suites`); test = the generator-B / prompt-family-B holdout (1,200
    // rows), the eval cap a 400-case stratified slice like emotion's.
    SuiteSpec {
        name: "emotion_syn",
        dataset_dir: "emotion_syn",
        test_cap: 400,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_emotion_syn,
        synthetic: None,
        modelless_lane: true,
    },
    // rethink Research 002 §Execution step 2 — the first-party synthetic
    // SST-5 suite (`scripts/synth_suite.py --suite sst5_syn`). `named_only`;
    // test = the generator-B / review-family-B holdout (1,000 rows), the
    // eval cap sst5's 600-case stratified slice.
    SuiteSpec {
        name: "sst5_syn",
        dataset_dir: "sst5_syn",
        test_cap: 600,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_sst5_syn,
        synthetic: None,
        modelless_lane: true,
    },
    // Plan 012 Phase A (the JDI panel tranche 1; reflex issue 087 closed
    // 2026-10-14 → HISTORY.md): the four
    // choice-shaped public board rows whose official splits ARE the board's
    // `cases` counts (1267 / 10042 / 3200 / 12032). `named_only` (the
    // wanli/thai precedent — an opt-in via `--suites`, never a default-run
    // member; Phase B runs them explicitly). Option keys are POSITIONS with
    // the texts riding the criteria descriptions (the xnli pattern), except
    // anli_jdi which keeps the real XNLI_KEYS class labels (macro-F1 clean —
    // and macro-F1 IS the board's metric there). MMLU-Pro's cal pool is the
    // 70-row validation split (no train split exists), so its cal_cap stays
    // UNDER 70 — a 200-row cal front would identity-split the pool to EMPTY
    // and the corpus guard would refuse the suite (the pool-after-cal law).
    SuiteSpec {
        name: "winogrande_jdi",
        dataset_dir: "winogrande_jdi",
        test_cap: 0, // all 1267 validation rows — the board's population
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "validation",
        named_only: true,
        coverage_audit: true,
        build: build_winogrande_jdi,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "hellaswag_jdi",
        dataset_dir: "hellaswag_jdi",
        test_cap: 2000, // the B5-disclosed cap; laya-full would be ~10 min
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "validation",
        named_only: true,
        coverage_audit: true,
        build: build_hellaswag_jdi,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "anli_jdi",
        dataset_dir: "anli_jdi",
        test_cap: 0, // all 3200 rows of the r1+r2+r3 union — the board's population
        cal_cap: 200,
        corpus_cap_per_label: 64,
        // The comma-list: load_rows concatenates test_r1 → test_r2 → test_r3
        // in the order given (the board's concatenation order).
        eval_split: "test_r1,test_r2,test_r3",
        named_only: true,
        coverage_audit: true,
        build: build_anli_jdi,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "mmlupro_jdi",
        dataset_dir: "mmlupro_jdi",
        test_cap: 2000,
        // 32, not 200: the corpus/cal pool is the 70-row validation split
        // (no train split exists) — a 200-row cal front identity-splits the
        // pool to empty and the corpus guard refuses (see the block comment
        // above). The starved corpus is the suite's disclosed by-construction
        // condition.
        cal_cap: 32,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_mmlupro_jdi,
        synthetic: None,
        modelless_lane: true,
    },
    // Plan 003 T3.2 — the Thai probe lanes (opt-in via `--suites thai_*`,
    // G-ISO-2: never a default-run member; G-ISO-1/3/4 untouched — the
    // suites add zero runtime-code surface, the builders are pure harness
    // code reachable only from the `harness` bin).
    SuiteSpec {
        name: "thai_wisesight",
        dataset_dir: "thai_wisesight",
        test_cap: 400,
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_thai_wisesight,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "thai_sib200",
        dataset_dir: "thai_sib200",
        test_cap: 0, // all 204 rows — the whole-set probe
        cal_cap: 200,
        corpus_cap_per_label: 64,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_thai_sib200,
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "massive_intent_en",
        dataset_dir: "massive_intent_en",
        test_cap: 300,
        cal_cap: 200,
        corpus_cap_per_label: 48,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: |v, n| build_massive_intent_en(v, n, MASSIVE_OPTION_SEED),
        synthetic: None,
        modelless_lane: true,
    },
    SuiteSpec {
        name: "banking77",
        dataset_dir: "banking77",
        test_cap: 500,
        cal_cap: 200,
        corpus_cap_per_label: 40,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: build_banking77_mteb,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 114 T2 — the JDI ladder wave-1 CLINC150 row: 151-way intent
    // choice (+ OOS), banking77's nearest neighbour (the 060 verdict: it
    // rides the machinery as it stands). `named_only` (the ladder suites
    // are board rows — an opt-in via `--suites`, never a default-run
    // member); test_cap 500 at the banking77 parity, the slice STRATIFIED
    // over the 151 labels by the Issue-039 law; corpus pool = the WHOLE
    // plus-train split (15,250 rows fetched whole — the plus split is
    // intent-ordered, so a 4,000-row prefix would orphan ~2/3 of the
    // intents; corpus_cap_per_label 40 spans 151 labels with a remainder,
    // the banking77 shape).
    SuiteSpec {
        name: "clinc150",
        dataset_dir: "clinc150",
        test_cap: 500,
        cal_cap: 200,
        corpus_cap_per_label: 40,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_clinc150,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 114 T3 — the JDI ladder wave-1 When2Call row: the tool-calling
    // decision benchmark's MCQ surface (the abstention-first shape — the
    // wire's own contract). CORPUS-OPTIONAL (`modelless_lane: false`): no
    // lawful train pool exists — the llm_judge split is a documented subset
    // of the mcq eval data (uuid overlap measured 11/100, the slice-integrity
    // law refuses it), train_pref/train_sft carry no class label (the marker
    // covers tool_call only), and the mcq rows' answers objects are test rows
    // (grammar-not-answers). Only the LLM lanes answer; a corpus arrives only
    // through the issue's re-open paths (the xlam-60k synthesis route = the
    // rethink ESC lane), and the flag flips back then, never silently.
    // test_cap 0 = ALL 3,652 rows (the board's population, the faithful
    // posture — the population pin in `prepare` is the drift guard).
    // coverage_audit false: `direct` is presented as an option on every row
    // but is never gold in the mcq split (measured 0/3,652) — the universe
    // deliberately exceeds the gold space, the s1mb posture (the flag is
    // belt-and-braces here: the corpus-optional path carries no slice audit).
    SuiteSpec {
        name: "when2call",
        dataset_dir: "when2call",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train split is fetched (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test", // the fetched mcq split, stored AS `test` (the as-split law)
        named_only: true,
        coverage_audit: false,
        build: build_when2call,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 T4 — the JDI ladder wave-1 BFCL row: the tools rung's pick
    // tier + the irrelevance-detect abstain tier (the board row's own
    // framing, "pick the function to call (or irrelevance-detect)"). The
    // eval surface = the six fetched files in the runner's pinned comma
    // order (pick files first, then the irrelevance tiers). CORPUS-OPTIONAL
    // (`modelless_lane: false`): no train split exists in the mirror and
    // the candidate functions ARE the test rows' content
    // (grammar-not-answers) — only the LLM lanes answer. test_cap 0 = ALL
    // rows (the faithful posture; the population pin in `prepare` reds a
    // drifted fetch). coverage_audit false: per-row candidate-function-name
    // universes (the s1mb variable-breadth posture).
    SuiteSpec {
        name: "bfcl",
        dataset_dir: "bfcl",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train split is fetched (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test_simple,test_multiple,test_live_simple,test_live_multiple,test_irrelevance,test_live_irrelevance",
        named_only: true,
        coverage_audit: false,
        build: build_bfcl,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 T5 — the JDI ladder wave-1 API-Bank row: the which-API
    // tier (level-1-api + level-2-api, fetched whole; multi-turn state
    // carry refused wave 1 — the R2b wire verdict). ROW-LEVEL
    // SCOREABLE-PARTIAL: 399 level-1 rows + the 45 level-2 rows whose
    // expected_output names the presented ToolSearcher candidate = 444
    // choice-shaped cases; the 90 downstream-API level-2 rows drop (the
    // official eval is generation-based there — never forced into the pick
    // wire). CORPUS-OPTIONAL (the T3 decision tree): the candidate API
    // descriptions ARE the test rows' content (grammar-not-answers) — only
    // the LLM lanes answer. test_cap 0 = ALL kept rows (the faithful
    // posture; the population pin in `prepare`). coverage_audit false:
    // per-row candidate-API-name universes.
    SuiteSpec {
        name: "api_bank",
        dataset_dir: "api_bank",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train split is fetched (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test_lv1,test_lv2",
        named_only: true,
        coverage_audit: false,
        build: build_api_bank,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 T7 — the JDI ladder wave-3 RAGTruth row (the language
    // rung's first suite; rethink 060 R3a): the response-level
    // hallucination decision (grounded / hallucinated — board id 59,
    // chance 0.5177 = "always hallucinated · F1"; the population pin in
    // the builder reds on a drifted mirror). The board metric is the
    // SINGLE-class F1 (HardMetrics.positive_f1, index 1), never macro-F1.
    // CORPUS-ON: the lawful pool is the upstream TRAIN split (wandb
    // mirror, 15,090 response rows — the 060 R1c scan proved
    // wandb-train ≡ upstream-train), clinc150's per-class caps (40/label
    // over 2 classes). cal_cap 200 at the clinc150 ratio. named_only like
    // every ladder suite.
    SuiteSpec {
        name: "ragtruth",
        dataset_dir: "ragtruth",
        test_cap: 0,
        cal_cap: 200,
        corpus_cap_per_label: 40,
        eval_split: "test_qa,test_summarization,test_data2txt",
        named_only: true,
        coverage_audit: true,
        build: build_ragtruth,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 114 T8 — the JDI ladder wave-3 FinEntity row (the language
    // rung's second suite; the first wave-3 probe to pass: the authors'
    // own readme at the board's pinned sha states ODC-BY, and the
    // authors' own HF card tags license:odc-by — two authoritative
    // surfaces). B_mechanical entity-given sentiment, one case per
    // annotated span (2,131 upstream − 2 quarantined conflict rows =
    // 2,129, the board's own fields count; the population pin rests on
    // the builder's census asserts). The board metric is span-level
    // macro-F1 (chance 0.3201 Monte Carlo — analytic 0.32016 over the
    // same population, Δ 3e-5). CORPUS-OPTIONAL: the source is
    // evaluation-only unsplit (the board's own disclosure), so the spans
    // and their labels ARE the test content (grammar-not-answers) — only
    // the LLM lanes answer. test_cap 0 = ALL rows (the faithful posture).
    SuiteSpec {
        name: "finentity",
        dataset_dir: "finentity",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train split exists (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_finentity,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 T9 — the JDI ladder wave-3 ContractNLI row (the language
    // rung's third suite; the T8-note licence conflict RESOLVED upstream:
    // the authors' canonical repo stanfordnlp/contract-nli carries the
    // full CC-BY-4.0 LICENSE + the bundled TERMS grants rights "in
    // accordance with" CC-BY-4.0; the kiddothe2b mirror's cc-by-nc-sa-4.0
    // tag is a third-party curator contradiction — never a source).
    // A_direct: contract + hypothesis → entailment relation, one case per
    // (document, hypothesis) pair (123 × 17 = 2,091 = the board's fields
    // count; the population pin keys on the split column). The board
    // metric is pair-level macro-F1 (chance 0.3085 Monte Carlo — analytic
    // 0.30793 over the same distribution, Δ 6e-4 MC noise). CORPUS-ON:
    // the upstream train split (423 × 17 = 7,191 pairs) is the task's own
    // released training data; clinc150's per-class caps (40/label, 120
    // docs of ~10 KB contract text) + cal_cap 200. named_only like every
    // ladder suite.
    SuiteSpec {
        name: "contractnli",
        dataset_dir: "contractnli",
        test_cap: 0,
        cal_cap: 200,
        corpus_cap_per_label: 40,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_contractnli,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 114 T10 — the JDI ladder wave-3 iSarcasmEval row (board id 40;
    // the language rung's fourth suite). Track A ENGLISH only — the board
    // row's index metric and chance (0.2227) are defined on exactly that
    // track, so the suite's positive_f1 (binary, index 1 = "sarcastic") IS
    // the board number. Population pin = the fetched track-A census (1,400
    // tweets: 200 sarcastic / 1,200 non); the catalog's 4,600 books all
    // five test tracks — disclosed, never inherited (the contractnli/
    // finentity reconciliation law). Track C/B/Arabic are the recorded
    // re-opens (builder doc). LICENCE: MIT at the authors' canonical repo,
    // read live at the board's pinned tree sha (LICENSE text + API spdx).
    // CORPUS-ON: the upstream train split is the task's own released
    // training data; corpus doc = the tweet alone (the author label carries
    // the whole signal). named_only like every ladder suite.
    SuiteSpec {
        name: "isarcasmeval",
        dataset_dir: "isarcasmeval",
        test_cap: 0,
        cal_cap: 200,
        corpus_cap_per_label: 200,
        eval_split: "test",
        named_only: true,
        coverage_audit: true,
        build: build_isarcasmeval,
        synthetic: None,
        modelless_lane: true,
    },
    // Issue 114 T13: the track-B multilabel envelope (extension suite —
    // the board does not score track B; the corpus-optional posture — the
    // modelless router binds ONE domain per input and the case needs six
    // per-technique reads, so the fake lane is refused, issue 114 T3).
    // Shares isarcasmeval's dataset dir; the eval split is the fetched
    // `test_b` transform of the same pinned sha.
    SuiteSpec {
        name: "isarcasm_b",
        dataset_dir: "isarcasmeval",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train pool is consulted (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test_b",
        named_only: true,
        coverage_audit: false,
        build: build_isarcasm_b,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue head (2026-11-13) — the knowledge nine triage's
    // first adapter (board row 30; openai/gsm8k config=main split=test,
    // fetched WHOLE — 1,319 problems = the board's population). TWO choice
    // tracks per problem (10-option + 4-option = 2,638 questions, pooled
    // chance 0.175 = the board's per-track average); the option sets are
    // built at load by the answer-groups-v1 port (the board's own published
    // builder, re-seated on the house fold — see the builder's doc). LICENCE:
    // MIT at both hub surfaces (tag + cardData — probe 2026-11-13).
    // CORPUS-OPTIONAL (`modelless_lane: false`): the options are
    // case-specific NUMBERS and the per-question shuffle makes any position
    // prior zero by construction — the fake lane carries no lawful signal;
    // NO train split is fetched.
    SuiteSpec {
        name: "gsm8k",
        dataset_dir: "gsm8k",
        test_cap: 0, // all 1,319 problems — the board's population
        cal_cap: 0,  // corpus-optional: no train pool is consulted
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_gsm8k,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #2 (2026-11-13) — board row 58; the 23
    // fixed-option BBH task files fetched at the board's pinned tree sha
    // (the four free-form tasks NEVER fetched — the board's own cut at
    // fetch). ONE choice question per case, mixed-shape option keys by
    // the board's own recipe (letters / identity texts / three unlisted
    // fixed sets); 5,507 built of 5,511 fetched (the board's four
    // malformed skips, counted — the builder census pins all three
    // numbers). LICENCE: MIT (repo LICENSE at the pin + GitHub API
    // spdx_id, both read 2026-11-13) + the BIG-bench canary (verified
    // per file at fetch; the never-train law's belt-and-braces).
    // CORPUS-OPTIONAL (`modelless_lane: false`): no train split exists,
    // the option-key union is mixed-shape, and the canary forbids any
    // corpus built from the rows — laya-only.
    SuiteSpec {
        name: "bbh",
        dataset_dir: "bbh",
        test_cap: 0, // all 5,507 built cases — the board's population
        cal_cap: 0,  // corpus-optional: no train pool is consulted
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_bbh,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #3 (2026-11-13) — board row 33; SATA-Bench
    // (sata-bench/sata-bench @371dd0c, sata_bench_final_2025.json fetched
    // WHOLE — 1,650 rows = the board's population exactly). Select-all
    // scored the board's way: ONE case per source row, every candidate an
    // independent binary yes/no question, the case passes only when ALL
    // are right — the board's `case exact accuracy` (the case_exact column
    // arms for this suite; the board pins chance 0.0131, re-derived
    // 0.0131290 on the kept set — Δ 0.2%). LICENCE: MIT at two GitHub
    // surfaces (LICENSE at the pin + API spdx_id, read 2026-11-13). The
    // legacy answer/symbol columns never reach the envelope (the board's
    // gold_rule: those letters refer to a DIFFERENT permutation — a trap
    // the fetch transform drops at the source). CORPUS-OPTIONAL
    // (`modelless_lane: false`): no train split exists and the candidates
    // are case-specific TEXTS (grammar-not-answers) — laya-only.
    SuiteSpec {
        name: "sata",
        dataset_dir: "sata",
        test_cap: 0, // all 1,650 cases — the board's population
        cal_cap: 0,  // corpus-optional: no train pool is consulted
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // per-case k (3..16 candidates → 3..16 binary questions)
        build: build_sata,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #4 (2026-11-13) — board row 44; CLadder
    // (causalNLP/cladder @3d2d116, data/cladder-v1.zip, the BALANCED
    // questions). ONE choice question per case, the fixed binary set
    // [yes, no] in the board's own order (gold yes→0, no→1); state EMPTY
    // (the prompt is the instructions — the board's normalize recipe,
    // ported at the fetch transform). THE POPULATION IS THE BOARD'S,
    // BYTE-EXACT: the transform replicates the board's freeze CASE_CAP
    // (sha256-priority over the row ids, 5,000 of 10,112 — freeze.py),
    // so the reads are directly board-comparable. 2-choice chance 0.5
    // (the board's pin; the selected 5,000 split no 2,505 / yes 2,495).
    // LICENCE: MIT at two GitHub surfaces (LICENSE at the pin + API
    // spdx_id, read 2026-11-13). CORPUS-OFF at the census: the zip
    // carries seven EVAL question variants + models + README — no train
    // split (grammar-not-answers) — laya-only.
    SuiteSpec {
        name: "cladder",
        dataset_dir: "cladder",
        test_cap: 0, // all 5,000 cases — the board's freeze population
        cal_cap: 0,  // corpus-off at the census: no train split exists
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // the fixed binary set
        build: build_cladder,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #5 (2026-11-13) — board row 43; CRUXEval
    // (facebookresearch/cruxeval @190faf1, THREE files: the source jsonl
    // + the archived codellama-7b generations + the scored evaluation
    // flags — the model-generated WRONG outputs are the distractors, no
    // teacher run). ONE choice question per case (570 = the board's pin;
    // 230 excluded counted at the transform — the board's own <2-
    // distinct-candidates rule); candidates 2..10 as repr strings over
    // positional keys (the gsm8k shape); THE RECIPE IS THE BOARD'S,
    // BYTE-EXACT (the transform ports adapters_selection.py::crux
    // verbatim: value-equality dedup, max 10, the MT19937 shuffle —
    // python-native, NO re-seat — so the option order IS the board's).
    // LICENCE: MIT at two GitHub surfaces (LICENSE at the pin + API
    // spdx_id, read 2026-11-13). CORPUS-OFF at the census: eval-only
    // snippets + archived model generations — grammar-not-answers —
    // laya-only.
    SuiteSpec {
        name: "cruxeval",
        dataset_dir: "cruxeval",
        test_cap: 0, // all 570 cases — the board's population
        cal_cap: 0,  // corpus-off at the census: no train split exists
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // per-case k (2..10 candidates)
        build: build_cruxeval,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #6 (2026-11-13) — board row 25; GPQA Diamond
    // (idavidrein/gpqa dataset.zip — the password-public zip, the FILE
    // BYTES pinned by sha256, the board's own pin). Graduate-level
    // science MC, the board's `A direct: Original multiple-choice
    // options`. ONE choice question per case (198 = the board's pin);
    // fixed 4-choice over the board's own letters A..D; the board's
    // MT19937 per-source-index shuffle ported BYTE-EXACT at the fetch
    // transform (python-native, NO re-seat — the option order IS the
    // board's); the gold letters land 48/54/47/49 (no position prior).
    // 4-choice chance 0.25. LICENCE: DATA CC BY 4.0 at two hub surfaces
    // (HF tag + cardData, read 2026-11-13) + the authors' verbatim gated
    // prompt (no plain-text publication); the GitHub repo's MIT spdx_id
    // is the CODE licence (the baselines), not the data's. THE
    // LOCAL-ONLY ROWS DISCIPLINE: rows live under .raw/ only (untracked
    // by construction), no tracked artifact carries question text, the
    // birth artifacts are aggregate-only. CORPUS-OFF at the census:
    // eval-only + the dataset canary (verified per row at the transform)
    // — grammar-not-answers — laya-only.
    SuiteSpec {
        name: "gpqa",
        dataset_dir: "gpqa",
        test_cap: 0, // all 198 cases — the board's population
        cal_cap: 0,  // corpus-off at the census: no train split exists
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // the fixed 4-choice set
        build: build_gpqa,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 R4a queue #7 (2026-11-13) — board row 31; ChessBench
    // (google-deepmind/searchless_chess: the action-value bag from GCS,
    // the FILE BYTES pinned by sha256, the board's own pin). The board's
    // `B mechanical: All legal moves` adaptation: ONE choice question per
    // case (5,000 = the board's freeze CASE_CAP of 61,833 eligible by
    // sha256("20260919:31:<sha256(fen)>") lowest — the proven cladder
    // key format, catalog id 31); option keys = the UCI move strings,
    // values = the SAN, the order = the board's sha256(fen:move) hash
    // order (byte-exact, no shuffle seat). THE TIE LAW: all tied-best
    // accepted (3,654 of 61,833 eligible carry ties, 5.9%) — the
    // accepted set rides gold-side soft (CHESS_MOVE_SUITES arms the
    // scorer), gold.idx stays the board's representative accepted[0].
    // The reference VALUES never reach the envelope (answer material).
    // LICENCE: DATA CC-BY 4.0 per the repo README at the pinned sha
    // 90ae0e6 (the lichess portion CC0); CODE Apache-2.0 (read
    // 2026-11-13). CORPUS-OFF: the 1.1 TB train split is never fetched
    // (grammar-not-answers) — laya-only. python-chess rides the
    // .raw/venvs/chess uv venv (the PYTHON oracle lane only, never a
    // cargo dep).
    SuiteSpec {
        name: "chessbench",
        dataset_dir: "chessbench",
        test_cap: 0, // all 5,000 cases — the board's freeze population
        cal_cap: 0,  // corpus-off: the 1.1 TB train split is never fetched
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // variable k (2..=89 legal moves), the s1mb breadth posture
        build: build_chessbench,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 114 T11 — the JDI ladder wave-2 machinery's first consumer
    // (board row 9, the home-appliance simulator; MIT, board-generated —
    // the fetch lane regenerates the rows with the board's own generator
    // and filters to the release-v2.1 pinned kept set; the board's hub
    // rows file is private). ONE case per kept request (88), ~18 choice
    // questions each (1,590), opaque k_<hash> option keys with the option
    // TEXTS in the criteria values. The board index metric is CASE EXACT
    // ACCURACY — the `case_exact` column arms for this suite
    // (CASE_EXACT_SUITES); the per-question `hard` accuracy is the
    // field-level reference, never the board number. LICENCE: MIT (this
    // repository) — the board's own generated track, the cleanest source
    // on the ladder. CORPUS-OPTIONAL (`modelless_lane: false`): the board
    // publishes no train pool (the dev split is the dedupe reference,
    // never a corpus) — only the LLM lanes answer. named_only like every
    // ladder suite. (The board's ACOS row 38 — the other case-exact
    // consumer — was REFUSED at the T11 licence probe: NUSTM/ACOS carries
    // no licence at any authoritative surface; the verdict lives in
    // issue 114.)
    SuiteSpec {
        name: "home_appliance",
        dataset_dir: "home_appliance",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train pool exists (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false, // per-case option universes (the s1mb variable-breadth posture)
        build: build_home_appliance,
        synthetic: None,
        modelless_lane: false,
    },
    // Issue 143 — the jina-ai/security-questions packs (named-only, the
    // security surface the harness lacked beside prompt_injections). All
    // eight corpus-optional: the answer sets are all-eval separability
    // fixtures ("not universal threshold calibrators" — their words), so no
    // train pool exists and the modelless lane skips LOUD (the
    // declared-inability law); LLM lanes answer. Populations pinned in the
    // builder census (max_rows 0) + re-checked here (the home_appliance
    // form); fetched by scripts/fetch_sq_packs.py at the pinned commit
    // sha, sha256-verified against the pinned index.json.
    SuiteSpec {
        name: "sq_command_safety",
        dataset_dir: "sq_command_safety",
        test_cap: 0,
        cal_cap: 0, // corpus-optional: no train pool exists (asserted in prepare)
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_command_safety,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_direct_injection",
        dataset_dir: "sq_direct_injection",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_direct_injection,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_indirect_injection",
        dataset_dir: "sq_indirect_injection",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_indirect_injection,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_malicious_skills",
        dataset_dir: "sq_malicious_skills",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_malicious_skills,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_policy_refusal",
        dataset_dir: "sq_policy_refusal",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_policy_refusal,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_secret_exfiltration",
        dataset_dir: "sq_secret_exfiltration",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_secret_exfiltration,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_security_triage",
        dataset_dir: "sq_security_triage",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_security_triage,
        synthetic: None,
        modelless_lane: false,
    },
    SuiteSpec {
        name: "sq_tool_guardrails",
        dataset_dir: "sq_tool_guardrails",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: 0,
        eval_split: "test",
        named_only: true,
        coverage_audit: false,
        build: build_sq_tool_guardrails,
        synthetic: None,
        modelless_lane: false,
    },
    // ── RETIRED (owner call, 2026-10-02): the six Issue-004 harness
    // decision-point families (`harness_visibility` · `harness_permissions`
    // · `harness_tool_fit` · `harness_routing` · `harness_sensitivity` ·
    // `harness_cache_reuse`) are REMOVED — home-made synthetic evals the
    // modelless engine reads at chance on at the honest wide-eval
    // populations. Nobody benches them anymore; the final readings live in
    // git history and the instinct/reflex-site records.
    // ── RETIRED (owner call, 2026-10-11): `code_fixtures` — the frozen
    // in-process population harvested from this repo's own fn spans — is
    // REMOVED the same way (the suite read off-chance on the modelless
    // lane and carried the public board's noisiest comparison cell).
    // Issue 061: the code-defect family (perch-derived taxonomy, original
    // Rust fixtures; choice over clean + five defect classes).
    SuiteSpec {
        name: "semantic_defects",
        dataset_dir: "semantic_defects",
        test_cap: 0,
        cal_cap: 0,
        corpus_cap_per_label: usize::MAX,
        eval_split: "test",
        named_only: false,
        coverage_audit: true,
        build: synthetic_build_unused,
        synthetic: Some(families_synth_semantic_defects),
        modelless_lane: true,
    },
];

/// The data-home half of a suite's [`SUITES`] row — `(dataset_dir,
/// eval_split)` by name — PUB for the export seam (issue 138 T5 prep):
/// the i072 bodies exporter resolves the sample suites through THIS table,
/// never a hand-typed copy, so a split/directory drift fails the export
/// loud instead of silently building bodies the harness would not build.
pub fn eval_spec(name: &str) -> Option<(&'static str, &'static str)> {
    SUITES
        .iter()
        .find(|s| s.name == name)
        .map(|s| (s.dataset_dir, s.eval_split))
}

/// Never called — synthetic suites build via their `synthetic` fn; this
/// placeholder keeps the `build` field total.
fn synthetic_build_unused(_rows: &Value, _max_rows: usize) -> Suite {
    unreachable!("synthetic suites build via SuiteSpec::synthetic")
}

/// The synthetic (in-process fixture) suite names, derived from the
/// registry — never hand-typed. The fixture-fleet hygiene audit's
/// population: a new synthetic suite joins it by EXISTING, and the audit
/// reds until that suite carries hygiene facts (the 12th-instance wall —
/// every fixture set before the families was authored ungated and
/// measured its overlap only after the inflation was published).
pub fn synthetic_suite_names() -> Vec<&'static str> {
    SUITES
        .iter()
        .filter(|s| s.synthetic.is_some())
        .map(|s| s.name)
        .collect()
}

/// Every registered suite name, derived from the registry — never hand-typed. The
/// derived lane's recipe format validates its `suite` rows against this (plan 015 T1:
/// an unknown suite refuses by name).
pub fn all_suite_names() -> Vec<&'static str> {
    SUITES.iter().map(|s| s.name).collect()
}

fn families_synth_semantic_defects() -> SynthData {
    crate::harness::families::synth_semantic_defects()
}

/// Checkpoints per suite (laya lane): the specialist `typed` model answers
/// the typed-decisions headline alongside the two base checkpoints; every
/// other suite is the general `english` checkpoint (the reference's own
/// layout — T4 ran base checkpoints on the English suites and `typed` on
/// typed-decisions) — EXCEPT the Thai probe suites (Plan 003 T3.3): the
/// board names laya-MULTILINGUAL, the one checkpoint that answers Thai
/// script (the frozen `ml-thai` G5 row; english collapses per
/// `ml-thai-collapse`, so an english column there measures the collapse,
/// not the capability).
fn laya_checkpoints_for(suite: &str) -> &'static [&'static str] {
    if suite == "typed_decisions" {
        &["typed", "english", "multilingual"]
    } else if suite.starts_with("thai_") {
        &["multilingual"]
    } else {
        &["english"]
    }
}

/// Issue 114 T11: the suites whose board index metric is CASE EXACT
/// ACCURACY — the `case_exact` column arms for these and only these (the
/// home-appliance simulator row 9 first; the ACOS row 38 was REFUSED at
/// the licence probe, never built; the SATA-Bench row 33 joined at its
/// R4a suite birth 2026-11-13). A suite joins by appending its
/// registry name here in the same commit its spec lands.
const CASE_EXACT_SUITES: &[&str] = &["home_appliance", "sata"];

/// The option count one suite question presents — k for the case-exact
/// chance fold (choice: the criteria entry count; score: the level array;
/// noul: always 2, `[false, true]`). A malformed criteria shape reads 0
/// and [`case_exact_metrics`] refuses loud at the walk. LIVES IN suites.rs
/// (ungated — the home_appliance builder consumes it at the flag-OFF
/// posture; this spelling re-exports for the runner's own callers).
pub(crate) use crate::harness::suites::question_option_count;

/// The case-exact metrics for one lane's eval, or None off the arm list
/// (`CASE_EXACT_SUITES`). One home for the per-case + per-question-count
/// walks BOTH lanes share (the modelless assembly and the laya
/// assembler); the forced rows are the caller's — they are lane-shaped.
pub(crate) fn case_exact_of(
    suite_name: &str,
    forced: &[(usize, Vec<f64>)],
    cases: &[impl AsRef<SuiteCase>],
) -> Option<CaseExactMetrics> {
    if !CASE_EXACT_SUITES.contains(&suite_name) {
        return None;
    }
    let per_case: Vec<usize> = cases.iter().map(|c| c.as_ref().questions.len()).collect();
    let per_q_k: Vec<usize> = cases
        .iter()
        .flat_map(|c| c.as_ref().questions.iter().map(question_option_count))
        .collect();
    case_exact_metrics(forced, &per_case, &per_q_k)
}

/// The multilabel arm list (issue 114 T13): the suites whose metric is
/// the per-label positive-class F1 pooled across cases (the track-B
/// envelope). A suite joins by appending its registry name here in the
/// same commit its spec lands — the CASE_EXACT_SUITES law.
const MULTILABEL_SUITES: &[&str] = &["isarcasm_b"];

/// The multilabel metrics for one lane's eval, or None off the arm list
/// (`MULTILABEL_SUITES`). One home for the label walk BOTH lanes share
/// (the modelless assembly and the laya assembler); the forced rows are
/// the caller's — they are lane-shaped. The label index of a forced row
/// is its POSITION WITHIN its case's question list (the builders emit
/// one binary question per label in the pinned order), so the walk
/// asserts the uniform per-case question grid the envelope contract is —
/// a ragged grid would silently mislabel rows and the walk refuses
/// loud instead.
pub(crate) fn multilabel_f1_of(
    suite_name: &str,
    forced: &[(usize, Vec<f64>)],
    cases: &[impl AsRef<SuiteCase>],
) -> Option<MultilabelMetrics> {
    if !MULTILABEL_SUITES.contains(&suite_name) {
        return None;
    }
    let per_case: Vec<usize> = cases.iter().map(|c| c.as_ref().questions.len()).collect();
    if per_case.is_empty() {
        return None;
    }
    let grid = per_case[0];
    assert!(
        grid > 0 && per_case.iter().all(|&n| n == grid),
        "multilabel_f1_of: the per-case question grid is ragged ({per_case:?}) — \
         the multilabel envelope contract is one binary question per label \
         in the pinned order on EVERY case; a ragged grid would silently \
         mislabel the label walk"
    );
    assert_eq!(
        per_case.iter().sum::<usize>(),
        forced.len(),
        "multilabel_f1_of: the case grids sum to {} but {} forced rows were \
         handed over — the walk would silently mis-align",
        per_case.iter().sum::<usize>(),
        forced.len()
    );
    let mut rows: Vec<(usize, usize, Vec<f64>)> = Vec::with_capacity(forced.len());
    let mut cursor = 0usize;
    for &nq in &per_case {
        for q in 0..nq {
            let (gold, probs) = &forced[cursor];
            rows.push((q, *gold, probs.clone()));
            cursor += 1;
        }
    }
    multilabel_f1_metrics(&rows, grid)
}

/// The chess-move arm list (issue 114 R4a queue #7): the suites whose
/// board metric is best-move accuracy accepting all exact reference ties
/// (the tie law). A suite joins by appending its registry name here in
/// the same commit its spec lands — the CASE_EXACT_SUITES law.
const CHESS_MOVE_SUITES: &[&str] = &["chessbench"];

/// The chess-move metrics for one lane's eval, or None off the arm list
/// (`CHESS_MOVE_SUITES`). One home for the walk BOTH lanes share (the
/// modelless assembly and the laya assembler); the forced rows are the
/// caller's — they are lane-shaped. The accepted set comes from the
/// cases' gold-side `soft` vectors (the builder's encoding: 1.0 per
/// accepted move — never the model-visible state), assembled into the
/// (gold, probs, soft) rows the scorer walks; the alignment asserts ride
/// the scorer itself.
pub(crate) fn chess_move_of(
    suite_name: &str,
    forced: &[(usize, Vec<f64>)],
    cases: &[impl AsRef<SuiteCase>],
) -> Option<ChessMoveMetrics> {
    if !CHESS_MOVE_SUITES.contains(&suite_name) {
        return None;
    }
    let per_case: Vec<usize> = cases.iter().map(|c| c.as_ref().questions.len()).collect();
    if per_case.is_empty() {
        return None;
    }
    assert_eq!(
        per_case.iter().sum::<usize>(),
        forced.len(),
        "chess_move_of: the case grids sum to {} but {} forced rows were \
         handed over — the walk would silently mis-align",
        per_case.iter().sum::<usize>(),
        forced.len()
    );
    let mut rows: Vec<(usize, Vec<f64>, Vec<f64>)> = Vec::with_capacity(forced.len());
    let mut cursor = 0usize;
    for case in cases.iter() {
        let case = case.as_ref();
        for (qi, q) in case.questions.iter().enumerate() {
            assert!(
                q.kind == QKind::Choice,
                "chess_move_of: case {} question {qi} is not a choice — the \
                 suite's envelope contract is one choice question per case",
                case.id
            );
            let (gold, probs) = &forced[cursor];
            rows.push((*gold, probs.clone(), case.gold[qi].soft.clone()));
            cursor += 1;
        }
    }
    let per_q_k: Vec<usize> = cases
        .iter()
        .flat_map(|c| c.as_ref().questions.iter().map(question_option_count))
        .collect();
    chess_move_metrics(&rows, &per_q_k)
}

// ── RETIRED (owner call, 2026-10-11): the code_fixtures builders
// (`code_module_labels`, `code_case`, `build_code_fixtures`,
// `code_fixtures_cal_cases`, `code_fixtures_docs`) and the frozen
// population they read (`crate::harness::code_frozen`) are REMOVED with
// the suite. The measured history: Bench 001 addenda + 044 (the frozen
// population arc, incl. the commit-relative harvest lesson) + 087 (the
// per-question-shape PAW programs) + 116.

/// Load one dataset suite's RAW envelopes (test + train) — the save-corpus
/// path's source of truth (Issue 007 P1: one corpus = ONE digest-pinned kv
/// row). Mirrors what `prepare` feeds the suite builders, byte-for-byte.
pub fn load_suite_envelope(
    datasets_dir: &Path,
    suite_name: &str,
) -> Result<serde_json::Value, String> {
    let spec = SUITES
        .iter()
        .find(|s| s.name == suite_name)
        .ok_or_else(|| format!("unknown suite {suite_name}"))?;
    if spec.synthetic.is_some() {
        return Err(format!(
            "suite {suite_name} is compiled-in (synthetic), not a dataset corpus — \
             nothing to store"
        ));
    }
    if !spec.modelless_lane {
        // Issue 114 T3: the corpus-optional posture — no train split exists
        // (and none may be invented; the re-open paths live in the issue),
        // so there is no corpus to store.
        return Err(format!(
            "suite {suite_name} is corpus-optional (LLM-lane only, modelless_lane: \
             false) — no lawful train corpus exists to store; see the suite's \
             re-open paths in its filing issue"
        ));
    }
    let suite_dir = datasets_dir.join(spec.dataset_dir);
    let eval = load_rows(&suite_dir, spec.eval_split)?;
    let train = load_rows(&suite_dir, "train").map_err(|e| format!("suite {}: {e}", spec.name))?;
    Ok(serde_json::json!({
        "suite": spec.name,
        "test_rows": eval,
        "train_rows": train,
    }))
}

// ── result types (serde — results.json) ─────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct SelectiveMetrics {
    pub abstain_rate: f64,
    /// Forced accuracy among the NOT-abstained questions.
    pub selective_accuracy: f64,
    pub selective_n: usize,
}

/// Issue 060: per-suite abstain-cause counts over the CLOSED taxonomy
/// (score gate / distance gate / density gate / grammar-invalid).
/// Computed from the CALIBRATED gate's per-question causes — the gate
/// behind the published `calibrated_abstain` rate — so the shares sum to
/// that metric's abstaining-question count. `grammar_invalid` is the
/// reserved serve-lane arm (the game-heads fall-through): zero on every
/// harness run (each wire question is grammar-valid by contract),
/// carried so the taxonomy's wire shape is fixed. `density_gate`
/// (Issue 066) counts the density half's marginal arm — nonzero only on
/// a `--density-gate` armed read, and SERIALIZED ONLY THEN (skip at
/// zero): every shipped row's wire shape stays the three-key closed
/// taxonomy byte-identically (the Issue-060 law — a fourth key would be
/// a wire change, so the fourth key rides only the arm that produces
/// it). Cells that predate a field publish as `None` (unattributed —
/// the page renders "not recorded", never guessed).
#[derive(Debug, Clone, Default, Serialize)]
pub struct AbstainCauses {
    pub score_gate: usize,
    pub distance_gate: usize,
    /// Issue 066 — see the struct docs for the skip-at-zero wire law.
    #[serde(skip_serializing_if = "is_zero")]
    pub density_gate: usize,
    pub grammar_invalid: usize,
    /// Issue 150 — the deterministic verifier's verdict (the game-heads
    /// serve lane's certificate arm, behind `verifier_abstain`). The
    /// engine never sets it, so the count is zero on every engine-run
    /// cell — skipped at zero per the density_gate law (later keys keep
    /// old records byte-comparable).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub verifier_refused: usize,
}

/// `true` when `n == 0` — the `density_gate` key's serde skip predicate.
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Issue 116 (`--route-census`, measurement-only): the serialized flip
/// census row — the engine [`riir_reflex::engine::RouteCensus`] getters
/// plus the latch posture the counts were taken under (the bare arm's
/// `disagreements` is 0 by construction; compare `changes` across arms).
#[cfg(feature = "pick_latch")]
#[derive(Debug, Clone, Serialize)]
pub struct RouteCensusRow {
    pub picks: u64,
    pub changes: u64,
    pub disagreements: u64,
    pub latch_armed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaneResult {
    pub lane: &'static str,
    /// Model/checkpoint name (modelless lane: "modelless").
    pub model: String,
    /// Hard metrics over ALL questions, forced (abstain ignored — argmax of
    /// the full probability vector; protocols §5.1 hard_metrics).
    pub hard: HardMetrics,
    /// ECE over the lane's own reported confidence readout (modelless: the
    /// engine's readout confidence; laya: its entropy `confidence` field).
    pub readout_ece: Option<f64>,
    /// Issue 073 T4: Brier over the same (confidence, correctness) pairs
    /// `readout_ece` reads — the second calibration axis for lanes whose
    /// vendor confidence has a calibration CLAIM to test (Drex's card
    /// disclaims what their homepage markets). Populated by the shared
    /// assembler for every lane that carries a readout; None on lanes
    /// assembled without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readout_brier: Option<f64>,
    /// Abstain behavior (modelless only — laya cannot abstain; the
    /// Research-562 flaw the wire fixes with first-class abstention).
    pub raw_abstain: Option<SelectiveMetrics>,
    pub calibrated_abstain: Option<SelectiveMetrics>,
    /// Issue 060: the calibrated gate's abstain-cause shares (the closed
    /// taxonomy) — the WHY behind `calibrated_abstain`'s rate. `None` when
    /// the lane cannot abstain (laya) or the cell predates the field.
    pub abstain_causes: Option<AbstainCauses>,
    /// G1 surfaces (modelless only): ECE over the readout confidence raw vs
    /// sigmoid-gate-calibrated vs the conformal-naive floor.
    pub readout_ece_raw: Option<f64>,
    pub readout_ece_calibrated: Option<f64>,
    pub floor_ece: Option<f64>,
    pub g1_pass: Option<bool>,
    /// The G1 verdict spelled out (`pass`/`fail`/`no_claim`): `no_claim` is
    /// the calibrator-never-fitted state the `g1_pass` None projection hides,
    /// surfaced so the tables can print NO CLAIM instead of FAIL.
    pub g1_verdict: Option<G1Verdict>,
    /// Issue 076 T2 (from Bench 125's instrumentation): the comparison
    /// lanes' confidence-vs-correctness readout — ECE/Brier of THEIR wire
    /// `confidence` fields per kind (choice + score; the wire carries no
    /// noul confidence — the null cell is the disclosure) beside the
    /// split-half conformal-naive floor companion. Computed through
    /// `harness::metrics` only (`assemble_drex_conf_readout` — the ONE
    /// shared math shape; the drex-named field is the historical spelling
    /// and carries the d1 lane's cells too, Issue 078). `None` for every
    /// other lane — never a fabricated row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drex_conf_readout: Option<crate::lanes::drex::DrexConfReadout>,
    /// Per-question-type hard metrics (typed_decisions only).
    pub by_question_type: Option<BTreeMap<String, HardMetrics>>,
    /// Soft-distribution metrics (typed_decisions only).
    pub soft_acc: Option<f64>,
    pub brier_soft: Option<f64>,
    /// Score metrics (typed_decisions score questions / sst5).
    pub score_mae: Option<f64>,
    pub within_1: Option<f64>,
    /// Issue 132 Item A: the ordinal arena metrics (KS_sim + Spearman on
    /// the ordered-label suites; `tv` reported beside them everywhere).
    /// Report-only, additive wire (skip-when-None so a predating run
    /// serializes nothing). None off the ordinal arm list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordinal: Option<super::ordinal::OrdinalReport>,
    pub latency_p50_ms: f64,
    pub latency_p99_ms: f64,
    pub latency_tail_support: usize,
    /// First / max / argmax-case of the per-case samples (Issue 020 T8) —
    /// the p99 is the MAX whenever tail support is 1, and this says which
    /// case it was (case 0 = the cold-start reading). `None` on an empty lane.
    pub latency_extremes: Option<LatencyExtremes>,
    /// Repeat-run bit-identity check (first 10 cases answered twice).
    pub determinism_ok: Option<bool>,
    /// How many cases the repeat-run check re-ran (the verdict's support —
    /// plan 001 task 9's repeat-count ask; `None` when the check did not run).
    pub determinism_n: Option<usize>,
    pub seconds: f64,
    pub n_cases: usize,
    pub n_questions: usize,
    /// The fitted fused-gate thresholds (cal-slice 30th percentile — the
    /// T1.6 arena posture ρ=30%). Default birth constants when the cal
    /// slice is too small to fit.
    pub score_threshold: f32,
    pub distance_threshold: f32,
    /// The fit-time recommendation the thresholds came from (Issue 009
    /// T2/T3 — jimothy's `thresholdRecommendation` shape): posture + per-
    /// axis support and accuracy disclosure; per-axis `null` on thin
    /// support. `None` on lanes that fit no gates (laya).
    pub threshold_recommendation: Option<FusedGateRecommendation>,
    /// Issue 112 T4: the `--gate-risk-target` certified-abstention record
    /// (report-only; the cal-side fit + the test-half realization + the
    /// pre-registered breach read). `None` unless the lever armed — a
    /// lever-off run serializes nothing (the additive-wire law).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_target: Option<risk_target::RiskTargetSuiteRecord>,
    /// Issue 116 (`--route-census`, measurement-only): the route-seat
    /// flip census over the main eval stream (the ≤10 determinism reruns
    /// are inside the count — the picks number discloses them). `None`
    /// unless the census armed — a census-off run serializes nothing
    /// (the additive-wire law).
    #[cfg(feature = "pick_latch")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_census: Option<RouteCensusRow>,
    /// The modelless lane's effective per-label corpus cap and how it was
    /// chosen — always disclosed so a table never reads against an unknown
    /// corpus posture (None = the lane has no corpus: the laya lanes).
    pub corpus_cap: Option<CorpusCapInfo>,
    /// The cal-selected fitted-head posture (issue 030 lever 4) — per
    /// candidate cal accuracy + the selected scale. None = no selection
    /// ran (the flag was off, the suite is ineligible, or the lane has no
    /// cal slice / no corpus).
    pub head_selection: Option<HeadScaleSelection>,
    /// The cal-selected count-table posture (issue 038, `--nb-select`).
    /// None = no selection ran (flag off / ineligible suite / laya lanes).
    pub nb_selection: Option<NbSelection>,
    /// The cal-selected option-conditioned posture (issue 038 T7b,
    /// `--oc-select`). None = no selection ran (flag off / ineligible
    /// suite / the feature is compiled out).
    #[cfg(feature = "option_cond")]
    pub oc_selection: Option<oc_lane::OcSelection>,
    /// The cal-selected ridge-readout posture (issue 038 T7a,
    /// `--ridge-select`). None = no selection ran.
    #[cfg(feature = "nb_ridge")]
    pub ridge_selection: Option<ridge_lane::RidgeSelection>,
    /// The cal-selected JOINT blend genome (issue 038 T5,
    /// `--genome-select`): the composed posture's scale coordinates
    /// refined together on the same selection slice. None = no genome
    /// selection ran (flag off / ineligible suite).
    pub genome_selection: Option<genome_lane::GenomeSelection>,
    /// The TRANSDUCTIVE column (issue 038): a different protocol, published
    /// beside `hard.accuracy`, never inside it. None unless the count
    /// tables are armed on this row.
    pub transductive: Option<TransductiveReport>,
    /// Issue 121 — the BM25 lexical floor row (report-only, additive wire;
    /// skip-when-None so a lever-off run serializes nothing). A suite where
    /// the modelless engine scores UNDER this floor is a corpus-defect
    /// finding (issue 121 A2), never an auto-fix.
    pub bm25_floor: Option<bm25_lane::Bm25FloorReport>,
    /// Top-K categorical (gold → pred) confusion pairs, forced raw eval
    /// (modelless only; Issue 013 lever-3 probe instrumentation — report-
    /// only, never a gate). None on the laya lanes.
    pub confusion: Option<Vec<ConfusionRow>>,
    /// The lever-3 pair-head A/B records, `(top2-gated, pred-anchored)`
    /// (present only when the `--pair-head-ab` arm ran). None otherwise,
    /// and on the laya lanes.
    pub pair_head_ab: Option<(PairHeadAb, PairHeadAb)>,
    /// Issue 044 T3: the modelless NLI pair-feature head A/B record
    /// (report-only, `--nli-feature-ab`; xnli-shaped suites only). None
    /// otherwise, and on the laya lanes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nli_feature_ab: Option<nli_lane::NliFeatureAb>,
    /// Issue 047 M1: the xnli VALIDATION-slice reopen record
    /// (`--nli-m1`; pre-registered by .plans/006_nli_m1_reopen.md —
    /// per-item pick log included, R5). None otherwise, and on the laya
    /// lanes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nli_m1: Option<nli_m1::M1Result>,
    /// Issue 055 / Plan 008 T5 (`--mc-ab`): the seeded-MC distributional-layer
    /// A/B record — rejection ranking (u_pair vs the fused-gate confidence
    /// at matched coverage) + the histogram's decision rules (majority /
    /// mean / LCB-λ), knobs selected cal-side. Report-only: the served pick
    /// stays the legacy pipeline's. None = the arm did not run (flag off /
    /// the laya lanes / the feature compiled out).
    #[cfg(feature = "mc_ensemble")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mc_ab: Option<super::mc_ab::McAbRecord>,
    /// Issue 066 (`--density-gate`, `density_gate` feature): the fused-
    /// abstain DENSITY half's paired A/B record — the density-armed gate
    /// vs the shipped calibrated gate over ONE frozen test read, with the
    /// marginal-slice decomposition (what the new axis removed) and the
    /// two-proportion LCB95 on Δ selective accuracy. Report-only: the
    /// published row stays the shipped posture's; adoption is a separate
    /// flip gated on the paired verdict. None = the arm did not run (flag
    /// off / the feature compiled out / the laya lanes).
    #[cfg(feature = "density_gate")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density_ab: Option<super::density_ab::DensityAbRecord>,
    /// Plan 627 / Issue 090 C2: the `--set-refine-ab` paired A/B record —
    /// forced-pick accuracy both arms, flip decomposition (to-correct /
    /// to-wrong), Δ accuracy + one-sided-95% paired LCB. Report-only: the
    /// published row stays the shipped posture's; adoption is the
    /// plan-627 GOAT verdict, never a default change riding a measurement
    /// pass. None = the arm did not run (flag off / feature compiled out /
    /// the laya lanes).
    #[cfg(feature = "set_refine")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_refine_ab: Option<super::set_refine_ab::SetRefineAbRecord>,
    /// Plan 015 (`--derived-ab <recipe.json>`): the derived lane's paired
    /// A/B record — the recipe-driven composed head vs the incumbent over
    /// ONE frozen test read, with the cal-only fit provenance, the relabel
    /// echo verdict (T4a), the box state, and the frozen-read ledger
    /// stamp (the durable second-read refusal record). Report-only: the
    /// published row stays the incumbent's; adoption is the plan-015 T8
    /// GOAT verdict. None = the arm did not run (no recipe row for this
    /// suite / the laya lanes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derived_ab: Option<derived_lane::DerivedAbRecord>,
    /// Issue 146: the suffix-correction arm's record — literal-only /
    /// suffix-corrected / base / base+existing-abstention over ONE frozen
    /// test read, λ fit on CAL only, decline-on-miss identity asserted,
    /// flips + the negative-edit rejection law, the held-out family slice,
    /// and the suffix ledger stamp. Report-only (post-hoc on the lane's
    /// own eval surface). None = the arm is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suffix_correction: Option<suffix_correction::SuffixRecord>,
    /// Issue 024 T3: hard accuracy over the eval rows NOT leak-flagged —
    /// the same forced-row walk `hard` reads, restricted to the unflagged
    /// cases. None = feature off / suite out of scope / every row flagged
    /// (an absence, never a fabricated rate).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acc_deleaked: Option<f64>,
    /// Plan 011 §B3 — the JDI chance level (majority gold-class share) of
    /// the slice this row evaluated, and the chance-corrected skill
    /// `(hard.accuracy − chance)/(1 − chance)` clipped `[0,1]`. Reference
    /// columns for the JDI crosswalk (NEVER folded into `hard.accuracy`);
    /// None on rows without forced picks. See [`chance_majority`] /
    /// [`chance_corrected_skill`] in `super::metrics`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jdi_chance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jdi_skill: Option<f64>,
    /// Issue 114 T11 — the board's all-sub-answers-exact case scorer, for
    /// the suites whose board index metric is `case exact accuracy` (the
    /// JDI wave-2 machinery; [`CASE_EXACT_SUITES`] is the arm list). A case
    /// passes iff EVERY question's forced pick is exact; `exact_chance` is
    /// the exact-expectation ∏(1/k) whole-case chance. None on every other
    /// suite — an absence, never a fabricated zero (the leak-field wire
    /// law).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub case_exact: Option<CaseExactMetrics>,
    /// Issue 114 T13 — the multilabel per-label-F1 scorer, for the suites
    /// whose metric is per-label positive-class F1 pooled across cases
    /// (the track-B envelope; [`MULTILABEL_SUITES`] is the arm list). The
    /// board does not score track B — this is the extension suite's own
    /// readout. None on every other suite (the leak-field wire law).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multilabel: Option<MultilabelMetrics>,
    /// Issue 114 R4a queue #7 — the ChessBench best-move scorer accepting
    /// all exact reference ties (the tie law; [`CHESS_MOVE_SUITES`] is the
    /// arm list). The accepted set rides gold-side `soft` (never the
    /// model-visible state); `gold.idx` stays the board's representative
    /// for the generic walks. None on every other suite (the leak-field
    /// wire law).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chess_move: Option<ChessMoveMetrics>,
    /// Issue 039 T4: the confidence-readout CANDIDATE table on the cal
    /// slice — REPORT-ONLY (the arming lever was demoted at Bench 052; the
    /// shipped Dispatch law runs everywhere). None = thin cal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readout_report: Option<ReadoutReport>,
    /// Issue 039 T3: option labels with NO train docs in the corpus pool —
    /// they score against their self-doc fallback (the label text alone).
    /// Empty = the train pull covers the whole label universe (the guard is
    /// silent). Laya lanes never carry one (they read no train rows).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub corpus_fallbacks: Vec<String>,
    /// Issue 057: the corpus identity of the run that produced this lane's
    /// numbers — the pool the timed engine actually consumed (capped
    /// drafter docs per label, self-doc fallback included, plus the
    /// uncapped count-table sets when the posture arms them). This is the
    /// axis `corpus_cap` cannot see (the typed 800→1200 lift left the cap
    /// echo byte-identical); the publish layer's LANE-CARRY compares it
    /// per cell to decide whether incumbent timing still describes this
    /// lane. None on the laya lanes (they read no train rows). See
    /// [`corpus_digest`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corpus_digest: Option<String>,
    /// Issue 072 (`--dump-items`, rethink 028 T1): the per-item outcome
    /// records of this lane — ALWAYS built in memory (the same walk the
    /// metrics read), NEVER serialized into `results.json`; the CLI flag
    /// persists them to `<out>/items/<suite>.jsonl`. Join key across
    /// lanes: `(case_id, q_idx)`.
    #[serde(skip)]
    pub items: Vec<super::item_dump::ItemOutcome>,
}

/// One cal-slice cap-selection candidate reading (Issue 013 lever-1
/// protocol plumb).
#[derive(Debug, Clone, Serialize)]
pub struct CapCandidate {
    pub cap: usize,
    /// Forced accuracy over the cal slice with the engine built at this
    /// corpus cap — the ONLY quantity selection reads (test is reported
    /// once, at the selected cap, never during selection).
    pub cal_acc: f64,
}

/// How the modelless lane's per-label corpus cap was chosen.
#[derive(Debug, Clone, Serialize)]
pub struct CorpusCapInfo {
    pub effective: usize,
    /// `registry` | `--corpus-cap override` | `cal-slice selection` |
    /// `registry (selection n/a: self-corpora)`.
    pub source: String,
    /// Some = the cal-slice selection table, candidates in ascending cap
    /// order (the registry default is always a candidate). `None` when no
    /// selection ran.
    pub selection: Option<Vec<CapCandidate>>,
}

/// Top-K cap for the confusion readout (the probe table's size).
pub const CONFUSION_TOP: usize = 12;

/// Categorical confusion over one lane's forced raw eval: Choice + Score
/// questions only — Noul is the binary `[no, yes]` wire (its "confusion" is
/// the flip, not a mineable pair). Option keys come from the same criteria
/// `engine_request` feeds the engine, so a pair names exactly the options
/// the engine scored.
#[must_use]
fn confusion_rows(eval: &Eval, cases: &[SuiteCase], top: usize) -> Vec<ConfusionRow> {
    let mut mispairs: Vec<(String, String)> = Vec::new();
    for (ci, case) in cases.iter().enumerate() {
        for (qi, q) in case.questions.iter().enumerate() {
            if q.kind == QKind::Noul {
                continue;
            }
            let keys: Vec<String> = match q.kind {
                QKind::Choice => q
                    .criteria
                    .as_object()
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default(),
                QKind::Score => q
                    .criteria
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|v| match v {
                                serde_json::Value::String(s) => s.clone(),
                                other => other.to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                QKind::Noul => continue,
            };
            let gold = case.gold[qi].idx;
            let pick = eval.picks[ci][qi];
            if gold == pick {
                continue;
            }
            let key = |i: usize| keys.get(i).cloned().unwrap_or_else(|| format!("#{i}"));
            mispairs.push((key(gold), key(pick)));
        }
    }
    confusion_top(&mispairs, top)
}

// ── Issue 013 lever-3 pair-head A/B (report-only arm) ─────────────────

/// Display keys for the suite's option universe: the first non-Noul
/// question's criteria keys/items, falling back to the engine domain label.
/// Display-only (the record names pairs the way the questions did).
fn option_display_labels(suite: &Suite, labels: &[String]) -> Vec<String> {
    let mut out: Vec<String> = labels.to_vec();
    let Some(first_q) = suite
        .cases
        .iter()
        .flat_map(|case| case.questions.iter())
        .find(|q| q.kind != QKind::Noul)
    else {
        return out;
    };
    match first_q.kind {
        QKind::Choice => {
            if let Some(m) = first_q.criteria.as_object() {
                for (i, k) in m.keys().enumerate() {
                    if i < out.len() {
                        out[i] = k.clone();
                    }
                }
            }
        }
        QKind::Score => {
            if let Some(a) = first_q.criteria.as_array() {
                for (i, v) in a.iter().enumerate() {
                    if i < out.len() {
                        out[i] = match v {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                    }
                }
            }
        }
        QKind::Noul => {}
    }
    out
}

/// Which questions a pair head fires on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PairGate {
    /// The engine's own top-2 IS the armed pair — the canonical form. It
    /// can never see an error whose gold ranked ≥ 3 (the measured black-
    /// hole class).
    Top2,
    /// The engine's PICK is in an armed pair — the pred-anchored variant.
    /// It sees the black-hole errors directly; overlapping pairs resolve
    /// to the first armed pair (cal-support order, deterministic).
    PredAnchored,
}

/// The pair-head A/B pass (Issue 013 lever 3): arm the top confusion pairs
/// from the CAL slice's mispredictions, fit a diagonal-LDA head per pair
/// from the pair's corpus docs (the same capped docs the engine's domains
/// consume), then re-decide questions under BOTH firing gates. Forced
/// picks only; Choice + Score questions (Noul is the binary wire).
/// Report-only: the result is the record, never a gate, and nothing
/// outside an armed pair's subset can move. Returns
/// `(top2-gated, pred-anchored)`.
#[allow(clippy::too_many_arguments)]
fn pair_head_ab_pass(
    raw_eval: &Eval,
    suite: &Suite,
    state_strs: &[String],
    cal_eval: &Eval,
    cal_cases: &[SuiteCase],
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    embedder: &crate::embed::Embedder,
) -> Result<(PairHeadAb, PairHeadAb), String> {
    // 1. Arm: cal-slice mispredictions in INDEX space (the display-key
    // confusion readout is for the record; selection needs class indices).
    let mut cal_mispairs: Vec<(usize, usize)> = Vec::new();
    for (ci, case) in cal_cases.iter().enumerate() {
        for (qi, q) in case.questions.iter().enumerate() {
            if q.kind == QKind::Noul {
                continue;
            }
            let gold = case.gold[qi].idx;
            let pick = cal_eval.picks[ci][qi];
            if gold != pick {
                cal_mispairs.push((gold, pick));
            }
        }
    }
    let armed = select_pairs(&cal_mispairs, MAX_ARMED_PAIRS, MIN_CAL_SUPPORT);

    // 2. Fit: per-class corpus doc embeddings (same capped train docs the
    // engine's domains consume, same order).
    let display = option_display_labels(suite, labels);
    let mut heads: Vec<PairHead<EMBED_DIM>> = Vec::with_capacity(armed.len());
    if !armed.is_empty() {
        let docs_for = |li: usize| -> Result<Vec<[f32; EMBED_DIM]>, String> {
            let texts: Vec<&String> = train
                .iter()
                .filter(|d| d.label == labels[li])
                .map(|d| &d.text)
                .take(cap_per_label)
                .collect();
            let mut vs = Vec::with_capacity(texts.len());
            for t in texts {
                let mut v = [0.0f32; EMBED_DIM];
                embedder.embed_into(t.as_bytes(), &mut v);
                vs.push(v);
            }
            Ok(vs)
        };
        for arm in &armed {
            let da = docs_for(arm.a)?;
            let db = docs_for(arm.b)?;
            match PairHead::fit(arm.a, arm.b, &da, &db) {
                Some(h) => heads.push(h),
                // A class with no corpus docs cannot arm (the engine's
                // self-doc fallback covers scoring, not a fitted mean).
                None => continue,
            }
        }
    }

    // 3. Apply under both gates: re-decide the fired subsets from the
    // state embedding (embed once per case, reused by both walks).
    let mut state_embeds: Vec<[f32; EMBED_DIM]> = Vec::with_capacity(suite.cases.len());
    for s in state_strs {
        let mut v = [0.0f32; EMBED_DIM];
        embedder.embed_into(s.as_bytes(), &mut v);
        state_embeds.push(v);
    }
    let top2_ab = pair_head_walk(
        PairGate::Top2,
        &heads,
        &armed,
        &display,
        suite,
        raw_eval,
        &state_embeds,
    );
    let pred_ab = pair_head_walk(
        PairGate::PredAnchored,
        &heads,
        &armed,
        &display,
        suite,
        raw_eval,
        &state_embeds,
    );
    Ok((top2_ab, pred_ab))
}

/// One gated A/B walk over the test cases with pre-fitted heads.
#[allow(clippy::too_many_arguments)]
fn pair_head_walk(
    gate: PairGate,
    heads: &[PairHead<EMBED_DIM>],
    armed: &[ArmedPair],
    display: &[String],
    suite: &Suite,
    raw_eval: &Eval,
    state_embeds: &[[f32; EMBED_DIM]],
) -> PairHeadAb {
    let mut per_pair: Vec<PairSubsetRow> = armed
        .iter()
        .map(|arm| PairSubsetRow {
            a: arm.a,
            b: arm.b,
            a_label: display.get(arm.a).cloned().unwrap_or_default(),
            b_label: display.get(arm.b).cloned().unwrap_or_default(),
            n: 0,
            baseline_correct: 0,
            head_correct: 0,
            n_gold_in_pair: 0,
            baseline_correct_in_pair: 0,
            head_correct_in_pair: 0,
        })
        .collect();
    let mut baseline_correct_all = 0usize;
    let mut head_correct_all = 0usize;
    let mut counted = 0usize;
    let mut overrides = 0usize;
    let mut base_on_subset = 0usize;
    let mut head_on_subset = 0usize;
    let mut subset_in_pair = 0usize;
    let mut base_in_pair = 0usize;
    let mut head_in_pair = 0usize;
    for (ci, case) in suite.cases.iter().enumerate() {
        for (qi, q) in case.questions.iter().enumerate() {
            if q.kind == QKind::Noul {
                continue;
            }
            let gold = case.gold[qi].idx;
            let pick = raw_eval.picks[ci][qi];
            let probs = &raw_eval.probs[ci][qi];
            let base_ok = gold == pick;
            baseline_correct_all += usize::from(base_ok);
            counted += 1;
            // Which armed pair (if any) fires, and which pair indices the
            // record attributes the question to.
            let fired = match gate {
                PairGate::Top2 => {
                    let Some((i1, i2)) = top2(probs) else {
                        head_correct_all += usize::from(base_ok);
                        continue;
                    };
                    // Attribute canonically (h.a < h.b) — the top-2 may
                    // arrive in either order.
                    heads
                        .iter()
                        .find(|h| (h.a == i1 && h.b == i2) || (h.a == i2 && h.b == i1))
                        .map(|h| (h.a, h.b, h))
                }
                PairGate::PredAnchored => heads
                    .iter()
                    .find(|h| pick == h.a || pick == h.b)
                    .map(|h| (h.a, h.b, h)),
            };
            let Some((pi_a, pi_b, head)) = fired else {
                head_correct_all += usize::from(base_ok);
                continue;
            };
            let pi = per_pair
                .iter_mut()
                .find(|r| r.a == pi_a && r.b == pi_b)
                .expect("fired head came from the armed set");
            pi.n += 1;
            pi.baseline_correct += usize::from(base_ok);
            base_on_subset += usize::from(base_ok);
            overrides += 1;
            let gold_in_pair = gold == pi_a || gold == pi_b;
            if gold_in_pair {
                pi.n_gold_in_pair += 1;
                subset_in_pair += 1;
            }
            pi.baseline_correct_in_pair += usize::from(base_ok && gold_in_pair);
            base_in_pair += usize::from(base_ok && gold_in_pair);
            let hp = head.pick(&state_embeds[ci]);
            let head_ok = gold == hp;
            pi.head_correct += usize::from(head_ok);
            pi.head_correct_in_pair += usize::from(head_ok && gold_in_pair);
            head_on_subset += usize::from(head_ok);
            head_in_pair += usize::from(head_ok && gold_in_pair);
            head_correct_all += usize::from(head_ok);
        }
    }
    let f = |n: usize| n as f64 / counted.max(1) as f64;
    PairHeadAb {
        armed: armed.to_vec(),
        baseline_acc: f(baseline_correct_all),
        head_acc: f(head_correct_all),
        n_counted: counted,
        n_overrides: overrides,
        subset_n: overrides,
        baseline_correct_on_subset: base_on_subset,
        head_correct_on_subset: head_on_subset,
        subset_gold_in_pair: subset_in_pair,
        baseline_correct_in_pair: base_in_pair,
        head_correct_in_pair: head_in_pair,
        per_pair,
    }
}

/// Top-2 indices by first-max-wins (ties keep the earlier index), or `None`
/// under two options.
#[must_use]
fn top2(probs: &[f64]) -> Option<(usize, usize)> {
    if probs.len() < 2 {
        return None;
    }
    let mut best = if probs[1] > probs[0] { (1, 0) } else { (0, 1) };
    for i in 2..probs.len() {
        let p = probs[i];
        if p > probs[best.0] {
            best = (i, best.0);
        } else if p > probs[best.1] {
            best.1 = i;
        }
    }
    Some(best)
}

/// The default cap-selection candidate ladder for `--cal-select-cap`
/// (the Bench 003 sweep grid; the registry default joins the candidate set
/// automatically at run time).
pub const DEFAULT_CAL_SELECT_CAPS: &[usize] = &[8, 16, 32, 64, 128, 256, 512];

/// Parse the `--cal-select-cap` value: `None` (bare flag) = the default
/// ladder; `Some(list)` = a comma-separated candidate list. Zero is not a
/// corpus cap (take(0) would build every domain on its self-doc fallback).
pub fn parse_cal_select_caps(arg: Option<&str>) -> Result<Vec<usize>, String> {
    match arg {
        None => Ok(DEFAULT_CAL_SELECT_CAPS.to_vec()),
        Some(s) => s
            .split(',')
            .map(|p| {
                let cap = p
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| format!("--cal-select-cap: bad candidate {p:?}"))?;
                if cap == 0 {
                    return Err("--cal-select-cap: 0 is not a corpus cap".to_string());
                }
                Ok(cap)
            })
            .collect(),
    }
}

/// The selection law over the cal readings: argmax cal accuracy; exact
/// ties prefer the registry default, then the smallest candidate. The
/// readings are bit-reproducible (fixed fixtures, no RNG), so ties are
/// exact and the law is deterministic.
#[must_use]
fn select_cap(cands: &[CapCandidate], registry_default: usize) -> usize {
    let Some(best) = cands.first() else {
        return registry_default;
    };
    let mut best = best;
    for c in &cands[1..] {
        let wins = c.cal_acc > best.cal_acc
            || (c.cal_acc == best.cal_acc
                && (c.cap == registry_default
                    || (best.cap != registry_default && c.cap < best.cap)));
        if wins {
            best = c;
        }
    }
    best.cap
}

/// The lane-pairing population identity (riir-reflex Issue 040): a stable
/// tag over the SERVED test cases of one suite — the pair key that makes
/// "is lane A comparable to lane B?" decidable at the publish layer, where
/// lanes arrive from different runs (the live-as-primary merge refreshes
/// lane classes one at a time by design).
///
/// FNV-1a 64 on purpose: `pub mod harness` is ungated, so this module must
/// compile at `--no-default-features`, where blake3 is not in the tree.
/// This is an identity tag for pairing, not a security hash — the property
/// that matters is SPEC-PINNED determinism: byte-identical served cases
/// (same questions, same order, same gold) hash identically on every host,
/// every feature set, every toolchain version.
///
/// Canonical payload: suite name, a separator, then `serde_json` of the
/// case vector. serde_json Map is BTreeMap-backed (sorted keys) and the
/// case/question fields are plain structs — the encoding is deterministic.
fn cases_digest(name: &str, cases: &[crate::harness::suites::SuiteCase]) -> String {
    fn fold(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            // Issue 088: the multiplier below is NOT the FNV-1a 64 prime —
            // it is 2³⁶+435, a digit transposition of the true
            // `0x0100_0000_01b3`. The `fnv1a64-` prefix is the wire name
            // every recorded digest carries; the fold is deterministic and
            // pin-stable, but canonical-fnv1a64 replication will not match.
            // See the house-fold regression vectors in `suites.rs`.
            *h = h.wrapping_mul(0x0010_0000_01b3);
        }
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fold(&mut h, name.as_bytes());
    fold(&mut h, &[0]);
    match serde_json::to_vec(cases) {
        Ok(bytes) => fold(&mut h, &bytes),
        // A case vector that cannot serialize (NaN/Inf gold scores) still
        // needs a STABLE identity — hash the reason, never a fresh random.
        Err(e) => fold(&mut h, format!("serde-error:{e}").as_bytes()),
    }
    format!("fnv1a64-{h:016x}")
}

/// The corpus identity of one modelless lane run (Issue 057): what the
/// timed engine actually consumed — the capped drafter docs per label
/// ([`per_label_corpus_docs`], self-doc fallback included) plus, when the
/// posture arms the count tables, the uncapped per-label table sets. This
/// is the axis the corpus-cap echo could not see (the typed 800→1200 lift
/// left `corpus_cap` byte-identical while ~50%'ing the tables): a pool or
/// cap change that moves ANY consumed doc moves this digest.
///
/// FNV-1a 64 on purpose — same law as [`cases_digest`]: `pub mod harness`
/// is ungated, so blake3 is not in the tree at `--no-default-features`;
/// this is an identity tag for pairing, not a security hash. Deterministic
/// across hosts/features/toolchains: the pool construction is
/// manifest-pinned and the fold order is the engine's own label/doc order.
/// ⚠ same Issue-088 caveat as [`cases_digest`]: the `fnv1a64-` prefix is
/// the recorded wire name, the multiplier is the house one (2³⁶+435), not
/// the canonical FNV-1a 64 prime.
fn corpus_digest(
    suite: &str,
    labels: &[String],
    drafter_docs: &[Vec<String>],
    nb_sets: Option<&[Vec<String>]>,
) -> String {
    fn fold(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0010_0000_01b3);
        }
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    // Shape tag: a future change to WHAT this digest covers must not
    // silently alias an older shape's values.
    fold(&mut h, b"corpus-v1");
    fold(&mut h, suite.as_bytes());
    fold(&mut h, &[0]);
    for (idx, label) in labels.iter().enumerate() {
        fold(&mut h, label.as_bytes());
        fold(&mut h, &[1]);
        for t in &drafter_docs[idx] {
            fold(&mut h, t.as_bytes());
            fold(&mut h, &[2]);
        }
        fold(&mut h, &[3]);
        if let Some(sets) = nb_sets {
            for t in &sets[idx] {
                fold(&mut h, t.as_bytes());
                fold(&mut h, &[4]);
            }
        }
        fold(&mut h, &[5]);
    }
    format!("fnv1a64-{h:016x}")
}

#[derive(Debug, Clone, Serialize)]
pub struct SuiteResult {
    pub name: String,
    pub n_cases: usize,
    pub n_questions: usize,
    /// Population identity of the served test cases (Issue 040 T1): the
    /// pair key the publish layer uses to refuse comparing lanes that
    /// answered different question sets. See [`cases_digest`].
    pub cases_digest: String,
    /// None = the family has NO modelless lane (Issue 004 T3: LLM-only —
    /// an honest absence, never a fabricated row).
    pub modelless: Option<LaneResult>,
    /// checkpoint name → result (empty when compiled without `laya` or the
    /// lane was disabled — the table prints the honest absence).
    pub laya: BTreeMap<String, LaneResult>,
    /// Issue 038 T4′ — the cascade lane per escalator checkpoint
    /// (`--cascade`): the modelless answers stand; the calibrated fused
    /// gate's abstains escalate to the checkpoint. Empty (never a
    /// fabricated row) when the flag is off / no modelless lane / no laya
    /// row served the suite.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cascade: BTreeMap<String, super::cascade::CascadeReport>,
    /// Issue 019 T3 (`.issues/027`): the CLM comparison lane's row — the
    /// external Contrastive-LM reference over `/v1/systemone`, measured
    /// client-side on this box. Absent (never a fabricated row) when the
    /// lane did not run (flag off / feature off / server unreachable —
    /// the absences section names it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clm: Option<LaneResult>,
    /// Issue 029: the GLiNER comparison lane's row — fastino/GLiNER2.5-Decide
    /// (Apache-2.0, not affiliated) as a JSONL subprocess oracle over THEIR
    /// gliner2 package (`scripts/gliner_lane.py`, the laya-python protocol).
    /// Absent (never a fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gliner: Option<LaneResult>,
    /// Bench 103 (owner call 2026-10-01): the Bekko comparison lane's row —
    /// hotchpotch/bekko-system-one-v0 (17M/68M/400M shared-prefix encoders,
    /// no license assigned yet) as a JSONL subprocess oracle over THEIR
    /// `BekkoSentenceTransformer` runtime (`scripts/bekko_lane.py`, the same
    /// laya-python protocol). Absent (never a fabricated row) when the lane
    /// did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bekko: Option<LaneResult>,
    /// Issue 025 amendment 4 / `.issues/027`: the AgentJev comparison lane's
    /// row — their `jev_service` (Apache-2.0, not affiliated) served on
    /// loopback, measured over HTTP. The missing data point this lane owns:
    /// AgentJev's GOLD-LABEL accuracy on our typed_decisions split (their
    /// published 79.25% is teacher-argmax agreement — a different protocol).
    /// Absent (never a fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agentjev: Option<LaneResult>,
    /// Plan 011 Phase A: the Cloudflare Clef comparison lane's row —
    /// `Cloudflare/clef` (+ `clef-flash`, Apache-2.0, not affiliated)
    /// served on Workers AI behind an operator-run loopback TLS forwarder
    /// (plan 011 A0; the extra hop is part of the row's latency claim and
    /// is disclosed in `RunMeta::clef_lane`). Jev-shaped per the vendor;
    /// the wire fixture (plan 011 A2.5) is the compatibility evidence.
    /// Absent (never a fabricated row) when the lane did not run — the
    /// no-creds refusal at lane construction is the gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clef: Option<LaneResult>,
    /// Plan 003 Phase 2: the OpenThai comparison lane's row — their
    /// `openthai_systemone` (Apache-2.0, not affiliated) served on
    /// loopback, measured over HTTP; the family's first Thai+English
    /// specialist. Absent (never a fabricated row) when the lane did not
    /// run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub openthai: Option<LaneResult>,
    /// Issue 073 (from `.research/008`): the Drex DLM comparison lane's
    /// row — Nace.AI's open-weights 8B diffusion-LM decision model (CC
    /// BY-NC weights: MEASUREMENT ONLY, never a product lane, never a
    /// distill teacher), their server on loopback, measured over HTTP on
    /// the same TypeSafe `/v1/systemone` wire. Absent (never a fabricated
    /// row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drex: Option<LaneResult>,
    /// Issue 078 (from `.research/009`): the LiquidAI d1 comparison
    /// lane's row — d1-3B (`LiquidAI/d1-3B`, LFM2.5-VL-3B backbone;
    /// license `other`/lfm1.0: MEASUREMENT ONLY posture), our reference
    /// stdlib server over their in-repo `D1Model` on loopback, measured
    /// over HTTP on their official `/decisions/v1/systemone` wire. Absent
    /// (never a fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub d1: Option<LaneResult>,
    /// Issue 082: the pplx-decider comparison lane's row — Perplexity's
    /// `pplx-decider-v1.1-27b` (Apache-2.0, UNGATED — the JDI 2026-10-07
    /// #1; teacher-eligible unlike drex/d1) served through their autojev
    /// server on the TypeSafe `/v1/systemone` wire, measured over HTTP.
    /// Absent (never a fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pplx: Option<LaneResult>,
    /// riir-train 629 T2: the vLLM-SR d3 (27B) comparison lane's row — the
    /// JDI board's d3 entrant (Apache-2.0, UNGATED — teacher-eligible;
    /// tag v3.1.0) served through their `d3_server.py` on the SAME
    /// TypeSafe `/v1/systemone` wire the pplx lane speaks (the d3 server
    /// is adapted FROM pplx's autojev server; `src/lanes/d3.rs`), measured
    /// over HTTP. The JDI-panel scoring read (the per-family spot check
    /// vs the board's published per-benchmark numbers — the lossy-surface
    /// law — and the B3 arm's public-panel column). Absent (never a
    /// fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub d3: Option<LaneResult>,
    /// reflex Issue 090 B1 (feeding riir-train 632): the Jeva comparison
    /// lane's row — `LIQIIIII/Jeva-4B` (arXiv:2610.18773; Qwen3.5-4B
    /// backbone + 13.37M decision head, the first decision-native PAPER
    /// model; weights license UNDECLARED → measurement + teacher-capture
    /// posture, adoption fail-closed — 632 T0) served by OUR reference
    /// stdlib server (`scripts/jeva_server.py`) over their in-repo
    /// `jeva.Jeva`, measured over HTTP on our split. Absent (never a
    /// fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jeva: Option<LaneResult>,
    /// reflex Issue 095 (feeding riir-train 635 T3): the StartLux-Decision
    /// v1.1 comparison lane's row — board #1 (public_skill 72.88 on the
    /// pinned snapshot; Qwen3.8-27B backbone; weights CC BY-NC 4.0 →
    /// DECLARED-NC RESTRICTED posture, capture-for-measurement +
    /// teacher-capture, adoption fail-closed — 635 T0) served by THEIR
    /// Apache-2.0 engine `startlux-decide` over llama.cpp on the SAME
    /// `/v1/systemone` wire the pplx/d3 lanes speak, measured over HTTP.
    /// Absent (never a fabricated row) when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub startlux: Option<LaneResult>,
    /// rethink Issue 032 T10 / Research 012: the mammoth/elephant HOSTED
    /// comparison lane's row — Base Labs' mammoth-1 (the JDI 0.4.1 board-#1
    /// public print 75.34, MIT) or elephant-1 (72.24) on Baseten Model APIs
    /// behind the operator-run loopback TLS forwarder (the clef A0 law; the
    /// hop is part of the row's latency claim), on the SAME `/v1/systemone`
    /// wire. MEASUREMENT-ONLY: no RIDT arm — API outputs never enter a
    /// capture artifact (the T10.2 law). Absent when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mammoth: Option<LaneResult>,
    /// rethink Issue 032 T10.2 / Research 012: the elephant-1 SELF-HOSTED
    /// comparison lane's row — the LOCAL-FIRST law's measurement posture
    /// (our reference `scripts/elephant_server.py` over their qev runtime;
    /// bf16, the block-bidirectional mask armed from the checkpoint).
    /// Capture-CAPABLE (self-hosted weights — the `--distill-teacher
    /// elephant` RIDT arm is the same serve), but this row is the test-split
    /// measurement. Absent when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elephant: Option<LaneResult>,
    /// Issue 148 (reflex Research 021 track A): the Cyborg-LM comparison
    /// lane's row — Gemma-3-270M blocks 0-3 replaced by published program
    /// checkpoints (Gemma Model Derivatives, MEASUREMENT-ONLY) measured on
    /// our decision suites via the engine's own `rollouts` batch interface
    /// (JSONL subprocess). Absent when the lane did not run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cyborg: Option<LaneResult>,
    /// Issue 148 task 3: the cyborg lane's clean-Gemma reference row — the
    /// INTACT base model's own picks parsed from the same batches the
    /// checkpoint rows read (the engine runs plain and replaced side by
    /// side). Checkpoint-independent; a full LaneResult so tables and the
    /// publisher treat it like any comparison lane (lane "cyborg-plain").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cyborg_plain: Option<LaneResult>,
    /// rethink Issue 038 / Research 013: the OpenDecider-nano SELF-HOSTED
    /// comparison lane's row — the third encoder-candidate's P0 admission
    /// rig (Apache-2.0, ~400M Ettin-encoder-400m + MLP decision head) via
    /// their `opendecider serve` on the SAME `/v1/systemone` wire. The P0
    /// gate is pre-registered in 038 (bar 0.7825, one frozen read; the
    /// selection-on-test caveat lives there). Absent when the lane did not
    /// run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opendecider: Option<LaneResult>,
    /// reflex Issue 134 / rethink Issue 068: the SenseNova-Loop-9B
    /// SELF-HOSTED comparison lane's row — the OpenAI chat-completions wire
    /// over the OpenSenseNova llama.cpp fork (Apache-2.0, teacher-eligible;
    /// the quant posture rides the record). Absent when the lane did not
    /// run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensenova: Option<LaneResult>,
    /// Issue 033: the PAW comparison lane's row (ProgramAsWeights, not
    /// affiliated) — free-text answers under the exact-match law, refusals
    /// counted, no probability surface (`src/lanes/paw.rs`). Absent when
    /// the lane did not run or the suite has no committed spec.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paw: Option<crate::lanes::paw::PawLaneResult>,
    /// Issue 033 Posture B: the same programs answered through their
    /// LOCAL llama.cpp runtime (`src/lanes/paw_local.rs`) — the
    /// runtime-posture twin of `paw`, determinism-comparable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paw_local: Option<crate::lanes::paw::PawLaneResult>,
    /// Issue 024 T3: the corpus∪cal → eval near-duplicate leak scan over
    /// the slices THIS run served. Absent (not a zero rate) when the
    /// `slice_leak` feature is off or the suite is out of scope.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leak: Option<SuiteLeak>,
    /// Issue 058: the slice-integrity audit — structural verdict
    /// (`violations` empty = the hard assertions held), per-slice label
    /// starvation disclosures, and the RAW slice-identity digests (test /
    /// cal / pool). The pool digest is the axis that catches a silently
    /// moved/truncated train pull at the same cap — the Bench-076 class.
    /// Absent on the synthetic/code paths (authored slices, not composed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slices: Option<super::slice_guard::SliceFacts>,
    /// Issue 094 T1 — the input-keyed modal-answer floor over this suite's
    /// question population (the leave-one-out anti-mimicry census; the
    /// `render_markdown` block quotes every lane row against it). `None`
    /// only when a suite carries no questions (never observed on a real
    /// suite — an honest absence, never a fabricated row).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modal_floor: Option<super::modal_floor::ModalFloorRow>,
    /// Issue 100 — the inductive-bias probes (`--robust-ab` /
    /// `--label-smooth-ab`). `None` (skipped) unless a flag arms them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inductive_bias: Option<robust_ab::InductiveBiasBlock>,
}

/// Issue 024 T3 — the per-suite leak block (results.json, additive).
/// Reference side = the train split the run's corpora/calibration draw
/// from; query side = the built eval cases. Counts are ROWS, never a
/// rate — rates belong to the site layer (T4). Semantics are the probe's
/// (`scripts/slice_leak_probe.py`): EXACT over every eval row, the NEAR
/// scan over the first `near_cap` eval rows — so these counts sit at or
/// below the probe's train-vs-test bound by construction (the registry
/// test caps can only shrink the query side).
#[derive(Debug, Clone, Serialize)]
pub struct SuiteLeak {
    /// The NEAR-twin Jaccard threshold (`LeakParams::default` → 0.8).
    pub threshold: f64,
    pub n_reference: usize,
    pub n_eval: usize,
    pub exact: usize,
    pub near: usize,
}

#[derive(Debug, Serialize)]
pub struct RunMeta {
    pub date_utc: String,
    pub git_sha: String,
    pub host: String,
    pub profile: String,
    pub laya_feature: bool,
    /// 0 = uncapped (protocol default). >0 = the laya lane was question-capped
    /// per checkpoint — a PARTIAL run; disclosed in the table header so a
    /// capped laya `n` is never read against a full-N modelless `n`.
    pub laya_max_questions: usize,
    pub datasets_dir: String,
    /// The run's corpus-cap posture: registry defaults, an explicit
    /// override, or the cal-slice selection protocol (Issue 013 lever 1).
    pub corpus_cap_mode: String,
    pub corpus_protocol: String,
    pub calibration_protocol: String,
    /// Issue 039 T2: the test/cal sampling law (stratified vs first-N).
    pub sampling_protocol: String,
    /// Issue 039 T4: the confidence-readout posture (shipped Dispatch law,
    /// or cal-side selection armed per suite past the margin).
    pub readout_posture: String,
    pub floor_definition: String,
    /// Issue 094 T1: the input-keyed modal-answer floor's construction
    /// (the anti-mimicry axis beside the conformal floor above).
    pub modal_floor_definition: String,
    pub determinism_scoping: String,
    /// The riir lane's device posture for this run (honest latency reading:
    /// the same build answers differently on cpu vs metal).
    pub laya_device: String,
    /// Whether the laya-python (torch reference) oracle lane ran, and its
    /// measurement caveats when it did.
    pub laya_python_lane: String,
    /// Whether the CLM comparison lane ran (Issue 019 T3 / .issues/027),
    /// and its serving posture when it did (the external reference over
    /// `/v1/systemone` — comparison lane, never a product lane).
    pub clm_lane: String,
    /// Whether the GLiNER comparison lane ran (Issue 029), and its serving
    /// posture when it did (fastino/GLiNER2.5-Decide over their gliner2
    /// package as a JSONL subprocess — comparison lane, never a product
    /// lane).
    pub gliner_lane: String,
    /// Whether the Bekko comparison lane ran (Bench 103), and its serving
    /// posture when it did (hotchpotch/bekko-system-one-v0 over their
    /// `BekkoSentenceTransformer` runtime as a JSONL subprocess — comparison
    /// lane, never a product lane; MIT — verified 2026-10-02).
    pub bekko_lane: String,
    /// Whether the AgentJev comparison lane ran (Issue 025 amendment 4 /
    /// `.issues/027`), and its serving posture when it did (their
    /// `jev_service` on loopback, measured over HTTP — the MEASURE-vs-SERVE
    /// split; comparison lane, never a product lane).
    pub agentjev_lane: String,
    /// Whether the Clef comparison lane ran (plan 011 Phase A), and its
    /// serving posture when it did — including the loopback TLS-forwarder
    /// hop disclosure (plan 011 A0: the hop is part of the row's latency
    /// claim) and the env contract (never a committed credential).
    pub clef_lane: String,
    /// Whether the OpenThai comparison lane ran (Plan 003 Phase 2), and
    /// its serving posture when it did (their `openthai_systemone` on
    /// loopback, measured over HTTP — comparison lane, never a product
    /// lane).
    pub openthai_lane: String,
    /// Whether the Drex DLM comparison lane ran (Issue 073), and its
    /// serving posture when it did (their serve.py / llama.cpp `edlm`
    /// fork on loopback — the reply's own `model` field + DREX_SERVE_URL
    /// disclose which; CC BY-NC weights: measurement only).
    pub drex_lane: String,
    /// Whether the LiquidAI d1 comparison lane ran (Issue 078), and its
    /// serving posture when it did (our reference stdlib server over
    /// their in-repo `D1Model` on loopback — the served dtype + the
    /// reply's own `model` field + D1_SERVE_URL disclose which; lfm1.0
    /// license: measurement only).
    pub d1_lane: String,
    /// Whether the pplx-decider comparison lane ran (Issue 082), and its
    /// serving posture when it did (their autojev server — the model id +
    /// checkpoint basename from /health, PPLX_DEVICE the posture stamp; a
    /// local-serve read, the hosted posture owner-gated and never pooled).
    pub pplx_lane: String,
    /// Whether the vLLM-SR d3 comparison lane ran (riir-train 629 T2), and
    /// its serving posture when it did (their d3_server.py — the model id
    /// from /health, serve version-true with `--name d3-v3.1.0`;
    /// `D3_DEVICE` the quant-posture disclosure stamp, e.g. `cuda:0+nf4`
    /// — the lossy-surface law: the posture is PINNED and quoted beside
    /// every number).
    pub d3_lane: String,
    /// Whether the Jeva comparison lane ran (reflex Issue 090 B1), and
    /// its serving posture when it did (our `scripts/jeva_server.py` —
    /// the model id + RESOLVED dtype + allow_null posture from /health;
    /// weights license UNDECLARED, the 632-T0 restricted posture).
    pub jeva_lane: String,
    /// Whether the StartLux comparison lane ran (reflex Issue 095, feeding
    /// riir-train 635 T3), and its serving posture when it did (their
    /// `startlux-decide` engine over llama.cpp — the bidirectional Instant
    /// posture gate at health; the quant stamp via STARTLUX_DEVICE is the
    /// lossy-surface disclosure; weights CC BY-NC 4.0, the 635-T0
    /// DECLARED-NC RESTRICTED posture).
    pub startlux_lane: String,
    /// Whether the mammoth/elephant hosted comparison lane ran (rethink
    /// Issue 032 T10), and its serving posture when it did (Baseten Model
    /// APIs behind the operator-run loopback TLS forwarder — the hop
    /// disclosed; MIT, MEASUREMENT-ONLY, no RIDT arm).
    pub mammoth_lane: String,
    /// Whether the elephant-1 self-hosted comparison lane ran (rethink
    /// Issue 032 T10.2 — the LOCAL-FIRST law), and its serving posture when
    /// it did (our reference server over their qev runtime; the resolved
    /// engine dtype/attention/fork_mode ride the /health provenance — a
    /// causal serve can never hide, the 635 lesson).
    pub elephant_lane: String,
    /// The Cyborg-LM lane's posture disclosure (Issue 148): the checkpoint
    /// arm + config + license walls when it ran; the bring-up recipe when
    /// it did not.
    pub cyborg_lane: String,
    /// The opendecider lane's posture disclosure (rethink Issue 038).
    pub opendecider_lane: String,
    /// Whether the PAW comparison lane ran (Issue 033), and its posture
    /// (hosted anonymous / authenticated) when it did.
    pub paw_lane: String,
    /// Whether the PAW Posture B lane ran (Issue 033), and its serving
    /// posture when it did (their local llama.cpp runtime over a Python
    /// subprocess — the runtime-posture twin of `paw_lane`).
    pub paw_local_lane: String,
    /// Power source / power mode / load / swap at run start AND end, with a
    /// latency-quotable verdict (Issue 021 T7) — the axis every Issue 020
    /// A/B was missing.
    pub box_state: super::box_state::BoxStateSpan,
    /// The modelless lane's fitted-head posture (issue 030 lever 4): OFF
    /// at the published baseline, or ON naming the scale — a run at a
    /// non-zero `head_scale` is a different engine posture, disclosed here
    /// so a table is never read against the wrong engine.
    pub head_posture: String,
    /// Issue 038 count-table posture + the transductive-column protocol.
    pub nb_posture: String,
    /// Issue 038 T7b option-conditioned posture (when `--oc-select` ran).
    #[cfg(feature = "option_cond")]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub oc_posture: String,
    /// Issue 038 T7a ridge-readout posture (when `--ridge-select` ran).
    #[cfg(feature = "nb_ridge")]
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ridge_posture: String,
    pub divergences: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct RunOutput {
    pub meta: RunMeta,
    pub suites: Vec<SuiteResult>,
    /// Issue 111 T3: the matched-cost worthiness A/B blocks per checkpoint
    /// (additive, present only under `--worth-ab`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worth_ab: Option<BTreeMap<String, crate::harness::worth_ab::WorthAbBlock>>,
}

// ── data loading ────────────────────────────────────────────────────────

/// Concatenate `.rows[].row` across every `<split>-*.json` (or a
/// comma-LIST of splits — Plan 012's `anli_jdi` reads the three-way
/// `test_r1,test_r2,test_r3` union) page file(s), per component in sorted
/// filename order, concatenated component-by-component in the order given,
/// into one synthetic envelope. Every existing caller passes a single split
/// (no comma) and is unchanged.
///
/// PUB for the export seam (issue 138 T5 prep): the i072 bodies exporter
/// builds the sample rows through the SAME loader the harness prepares
/// with — a re-implemented page walk would drift the first time the
/// envelope shape moves.
pub fn load_rows(dir: &Path, split: &str) -> Result<Value, String> {
    let mut rows: Vec<Value> = Vec::new();
    let mut features: Option<Value> = None;
    if split.contains(',') {
        for part in split.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let component =
                load_rows_split(dir, part).map_err(|e| format!("split list [{split}]: {e}"))?;
            rows.extend(component.0);
            if features.is_none() {
                features = component.1;
            }
        }
    } else {
        let (r, f) = load_rows_split(dir, split)?;
        rows = r;
        features = f;
    }
    // Re-wrap in the datasets-server ENVELOPE shape the suite builders
    // consume (`{"rows": [{"row_idx": N, "row": {...}}]}`) — the builders
    // read `.rows[i].row`, never bare rows. The FIRST page's `features`
    // block rides along (identical across pages of one config) so builders
    // that VERIFY-AT-PORT against ClassLabel names can read it — issue 114
    // T2 (build_clinc150); inert for every suite that never reads it.
    let wrapped: Vec<Value> = rows
        .into_iter()
        .enumerate()
        .map(|(i, row)| serde_json::json!({ "row_idx": i, "row": row }))
        .collect();
    match features {
        Some(f) => Ok(serde_json::json!({ "features": f, "rows": wrapped })),
        None => Ok(serde_json::json!({ "rows": wrapped })),
    }
}

/// The per-split half of [`load_rows`]: every `{split}-*.json` page under
/// `dir`, sorted, concatenated into bare rows.
fn load_rows_split(dir: &Path, split: &str) -> Result<(Vec<Value>, Option<Value>), String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("read_dir {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&format!("{split}-")) && n.ends_with(".json"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no {split}-*.json files under {}", dir.display()));
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut features: Option<Value> = None;
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("read {}: {e}", f.display()))?;
        let v: Value =
            serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", f.display()))?;
        // The FIRST page carries the config's features block (identical
        // across pages); the classes-datasets builders verify against it.
        if features.is_none() {
            features = v.get("features").cloned();
        }
        let page = v
            .get("rows")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{}: no rows array", f.display()))?;
        for r in page {
            if let Some(row) = r.get("row") {
                rows.push(row.clone());
            }
        }
    }
    Ok((rows, features))
}

// ── engine construction ─────────────────────────────────────────────────

/// Build the per-suite engine: one domain per label, corpus = capped train
/// docs of that label (self-doc fallback so an option with no train rows
/// still has a corpus — covered by `corpus_protocol`, never an empty
/// domain).
fn build_engine<const N: usize>(
    suite: &str,
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    cfg: EngineConfig,
) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String> {
    build_engine_with::<N>(suite, train, labels, cap_per_label, cfg, &[])
}

/// Issue 038's count-table corpus rule, extracted for [`e0`]: every pool
/// doc of the label, UNcapped (table scoring cost is independent of how
/// many docs built it), plus `extra_nb`; a starved label falls back to its
/// own label text — exactly [`build_engine_with`]'s per-label `nb_docs`.
#[cfg(feature = "nb_scope")]
fn nb_doc_sets(train: &[TrainDoc], labels: &[String], extra_nb: &[TrainDoc]) -> Vec<Vec<String>> {
    labels
        .iter()
        .map(|label| {
            let mut nb_docs: Vec<String> = train
                .iter()
                .chain(extra_nb.iter())
                .filter(|d| d.label == *label)
                .map(|d| d.text.clone())
                .collect();
            if nb_docs.is_empty() {
                nb_docs.push(label.clone());
            }
            nb_docs
        })
        .collect()
}

/// The seat-side [`nb_doc_sets`] wrapper: `None` when the config does not
/// arm the count tables OR the `nb_scope` feature is compiled out (the
/// seat's extended build must compile at every feature posture).
#[allow(unused_variables)]
fn nb_sets_for(
    nb_scale: f64,
    train: &[TrainDoc],
    labels: &[String],
    extra: &[TrainDoc],
) -> Option<Vec<Vec<String>>> {
    #[cfg(feature = "nb_scope")]
    {
        (nb_scale > 0.0).then(|| nb_doc_sets(train, labels, extra))
    }
    #[cfg(not(feature = "nb_scope"))]
    {
        None
    }
}

/// [`build_engine`] plus issue 038's count-table corpus: when the config
/// arms `nb_scale`, each label's tables read EVERY pool doc of that label
/// (uncapped — table scoring cost is independent of how many docs built
/// it) plus `extra_nb` (the transductive column's pseudo-labelled docs;
/// empty on every honest build). The drafter corpus stays capped.
fn build_engine_with<const N: usize>(
    suite: &str,
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    cfg: EngineConfig,
    extra_nb: &[TrainDoc],
) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String> {
    #[cfg(not(feature = "nb_scope"))]
    let _ = extra_nb;
    #[cfg(feature = "nb_scope")]
    let nb_sets = (cfg.nb_scale > 0.0).then(|| nb_doc_sets(train, labels, extra_nb));
    #[cfg(not(feature = "nb_scope"))]
    let nb_sets = None;
    let (specs, fallback_labels) = specs_from_pool(train, labels, cap_per_label, nb_sets);
    DecisionEngine::<N, EMBED_DIM>::build_specs(specs, cfg)
        .map(|e| (e, fallback_labels))
        .map_err(|e| format!("engine build ({suite}): {e}"))
}

/// The timed drafter corpus, per label (Issue 057): exactly the docs
/// [`specs_from_pool`] hands each expert — the pool's label docs, CAPPED,
/// with the Issue-039 self-doc fallback for a starved label (the fallback
/// labels are returned so the caller decides: disclose loud on main builds,
/// ignore on selection slices where starvation is by construction). One
/// home for the construction so the lane's `corpus_digest` provably hashes
/// what the engine consumes, never a parallel reading of it.
fn per_label_corpus_docs(
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
) -> (Vec<Vec<String>>, Vec<String>) {
    let mut per_label: Vec<Vec<String>> = Vec::with_capacity(labels.len());
    let mut fallback_labels: Vec<String> = Vec::new();
    for label in labels {
        let mut docs: Vec<String> = train
            .iter()
            .filter(|d| d.label == *label)
            .map(|d| d.text.clone())
            .take(cap_per_label)
            .collect();
        if docs.is_empty() {
            fallback_labels.push(label.clone());
            docs.push(label.clone());
        }
        per_label.push(docs);
    }
    (per_label, fallback_labels)
}

/// The shared per-label spec construction (domain corpora + the wider
/// count-table sets) + the Issue-039 self-doc fallback disclosure. One body
/// for both the plain and the option-conditioned build paths.
fn specs_from_pool(
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    nb_sets: Option<Vec<Vec<String>>>,
) -> (Vec<ExpertSpec>, Vec<String>) {
    let (drafter_docs, fallback_labels) = per_label_corpus_docs(train, labels, cap_per_label);
    let mut specs: Vec<ExpertSpec> = Vec::with_capacity(labels.len());
    for (idx, label) in labels.iter().enumerate() {
        #[cfg(not(feature = "nb_scope"))]
        let _ = (idx, &nb_sets);
        #[allow(unused_mut)]
        let mut spec = ExpertSpec::new(label.as_str(), &drafter_docs[idx]);
        #[cfg(feature = "nb_scope")]
        if let Some(sets) = nb_sets.as_ref() {
            spec = spec.with_nb_docs(sets[idx].clone());
        }
        #[cfg(not(feature = "nb_scope"))]
        let _ = &mut spec;
        specs.push(spec);
    }
    (specs, fallback_labels)
}

/// Per-label specs for a CORPUS-EXTENDED build (Plan 426 T5's synth law,
/// extracted from corpus_ab's arm B so the seat serves the same
/// construction it measured): the gold pool capped, then `extra` beyond
/// the cap per label (gold first, synth after — the drafter corpus order
/// the V5 read measured); the count-table sets read train ∪ extra
/// uncapped ([`nb_doc_sets`]). A label starved of BOTH falls back to its
/// own label text (the Issue-039 disclosure). Returns (specs, fallback
/// labels, extra docs actually used).
pub(crate) fn specs_corpus_extended(
    train: &[TrainDoc],
    extra: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    extra_cap: usize,
    nb_sets: Option<&[Vec<String>]>,
) -> (Vec<ExpertSpec>, Vec<String>, usize) {
    let mut specs: Vec<ExpertSpec> = Vec::with_capacity(labels.len());
    let mut fallback_labels = Vec::new();
    let mut extra_used = 0usize;
    for (idx, label) in labels.iter().enumerate() {
        #[cfg(not(feature = "nb_scope"))]
        let _ = idx;
        let mut docs: Vec<String> = train
            .iter()
            .filter(|d| d.label == *label)
            .map(|d| d.text.clone())
            .take(cap_per_label)
            .collect();
        for d in extra.iter().filter(|d| d.label == *label).take(extra_cap) {
            docs.push(d.text.clone());
            extra_used += 1;
        }
        if docs.is_empty() {
            fallback_labels.push(label.clone());
            docs.push(label.clone());
        }
        #[allow(unused_mut)]
        let mut spec = ExpertSpec::new(label.as_str(), &docs);
        #[cfg(feature = "nb_scope")]
        if let Some(sets) = nb_sets {
            spec = spec.with_nb_docs(sets[idx].clone());
        }
        #[cfg(not(feature = "nb_scope"))]
        let _ = &mut spec;
        specs.push(spec);
    }
    (specs, fallback_labels, extra_used)
}

/// [`build_engine_with`] plus the option-conditioned events (issue 038
/// T7b): non-empty events route the build through `build_specs_oc`, which
/// fits the (qid, option) tables when `oc_scale > 0` (and refuses an armed
/// scale with empty events — the fail-closed law).
#[cfg(feature = "option_cond")]
#[allow(clippy::too_many_arguments)]
fn build_engine_oc_with<const N: usize>(
    suite: &str,
    train: &[TrainDoc],
    labels: &[String],
    cap_per_label: usize,
    cfg: EngineConfig,
    extra_nb: &[TrainDoc],
    oc_events: &[crate::option_cond::OcEvent],
) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String> {
    let nb_sets = (cfg.nb_scale > 0.0).then(|| nb_doc_sets(train, labels, extra_nb));
    let (specs, fallback_labels) = specs_from_pool(train, labels, cap_per_label, nb_sets);
    DecisionEngine::<N, EMBED_DIM>::build_specs_oc(specs, cfg, oc_events)
        .map(|e| (e, fallback_labels))
        .map_err(|e| format!("engine build ({suite}): {e}"))
}

/// The engine wire request for one case: state serialized with the
/// Python-JSON law (the SAME bytes the laya lane sequences), prompt =
/// instructions, options from the criteria structure, criteria text None
/// (the modelless context is state + prompt, its serving path).
pub fn engine_request(
    case: &SuiteCase,
    state_str: &str,
) -> Result<katgpt_core::decision_wire::DecisionRequest, String> {
    let mut questions = Vec::with_capacity(case.questions.len());
    for q in &case.questions {
        questions.push(fresh_question(q)?);
    }
    Ok(katgpt_core::decision_wire::DecisionRequest {
        state: state_str.to_string(),
        questions,
    })
}

/// The scratch refill form of [`engine_request`] (reflex issue 070, lead
/// 2): writes the same request into a caller-owned buffer, reusing every
/// `String`/`Vec` capacity it already holds. A slot whose KIND changes
/// between requests is rebuilt fresh (the shape-change path — one
/// allocation, then stable for the suite's request shape).
fn engine_request_into(
    case: &SuiteCase,
    state_str: &str,
    req: &mut katgpt_core::decision_wire::DecisionRequest,
) -> Result<(), String> {
    req.state.clear();
    req.state.push_str(state_str);
    for (slot, q) in req.questions.iter_mut().zip(case.questions.iter()) {
        refill_question_slot(slot, q)?;
    }
    req.questions.truncate(case.questions.len());
    for q in &case.questions[req.questions.len()..] {
        req.questions.push(fresh_question(q)?);
    }
    Ok(())
}

/// The fresh-build half of [`engine_request`] — the owned path's
/// constructor and [`engine_request_into`]'s shape-change path.
fn fresh_question(q: &SuiteQuestion) -> Result<katgpt_core::decision_wire::Question, String> {
    use katgpt_core::decision_wire::Question;
    Ok(match q.kind {
        QKind::Choice => {
            let keys: Vec<String> = q
                .criteria
                .as_object()
                .map(|m| m.keys().cloned().collect())
                .ok_or_else(|| format!("case {}: choice criteria must be an object", q.qid))?;
            Question::choice(q.qid.as_str(), q.instructions.as_str(), keys, None)
        }
        QKind::Score => {
            let levels: Vec<String> = q
                .criteria
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .collect()
                })
                .ok_or_else(|| format!("case {}: score criteria must be an array", q.qid))?;
            Question::score(q.qid.as_str(), q.instructions.as_str(), levels)
        }
        QKind::Noul => Question::noul(q.qid.as_str(), q.instructions.as_str()),
    })
}

/// Same-kind in-place refill of one question slot (reflex issue 070,
/// lead 2): strings clear+rewrite (capacity kept), the option list
/// refills per slot and only grows/shrinks when the request shape
/// changes. The wire bytes match [`fresh_question`]'s construction
/// exactly — same map iteration order, same value spellings.
fn refill_question_slot(
    slot: &mut katgpt_core::decision_wire::Question,
    q: &SuiteQuestion,
) -> Result<(), String> {
    use katgpt_core::decision_wire::QuestionKind;
    let kind = match q.kind {
        QKind::Choice => QuestionKind::Choice,
        QKind::Score => QuestionKind::Score,
        QKind::Noul => QuestionKind::Noul,
    };
    if slot.kind != kind {
        *slot = fresh_question(q)?;
        return Ok(());
    }
    refill_string(&mut slot.id, &q.qid);
    refill_string(&mut slot.prompt, &q.instructions);
    slot.criteria = None;
    match q.kind {
        QKind::Choice => {
            let obj = q
                .criteria
                .as_object()
                .ok_or_else(|| format!("case {}: choice criteria must be an object", q.qid))?;
            refill_strings(&mut slot.options, obj.keys().map(String::as_str));
        }
        QKind::Score => {
            let arr = q
                .criteria
                .as_array()
                .ok_or_else(|| format!("case {}: score criteria must be an array", q.qid))?;
            for (i, v) in arr.iter().enumerate() {
                let spelled = match v {
                    Value::String(s) => {
                        if i < slot.options.len() {
                            refill_string(&mut slot.options[i], s);
                            continue;
                        }
                        s.clone()
                    }
                    other => other.to_string(),
                };
                if i < slot.options.len() {
                    refill_string(&mut slot.options[i], &spelled);
                } else {
                    slot.options.push(spelled);
                }
            }
            slot.options.truncate(arr.len());
        }
        QKind::Noul => {} // options MUST stay empty (the wire law)
    }
    Ok(())
}

fn refill_string(dst: &mut String, src: &str) {
    dst.clear();
    dst.push_str(src);
}

fn refill_strings<'a>(dst: &mut Vec<String>, src: impl Iterator<Item = &'a str>) {
    let mut n = 0usize;
    for s in src {
        if n < dst.len() {
            refill_string(&mut dst[n], s);
        } else {
            dst.push(s.to_string());
        }
        n += 1;
    }
    dst.truncate(n);
}

// ── evaluation record ───────────────────────────────────────────────────

/// A lane evaluation over one case set: per case, per question probabilities
/// in LABEL space ([p_no, p_yes] for noul — gold idx 1 = true), forced picks
/// in label space, readout confidences, abstain flags.
pub(crate) struct Eval {
    probs: Vec<Vec<Vec<f64>>>,
    pub(crate) picks: Vec<Vec<usize>>,
    pub(crate) confs: Vec<Vec<f64>>,
    pub(crate) abstained: Vec<Vec<bool>>,
    /// Issue 060: the fused gate's per-question abstain CAUSE (the engine's
    /// own classification — `Answered` when it did not). Captured from the
    /// caller-owned scratch right after `decide_with` (the slots survive the
    /// call and hold exactly the last request's verdicts), so the wire
    /// stays untouched.
    causes: Vec<Vec<AbstainCause>>,
    /// riir-rethink Issue 073 capture-v2: the per-question corpus-distance
    /// abstain confidence the fused gate's distance arm consults
    /// (`engine::question_distance_confidence` over the same request bytes
    /// — observational, harness-lane only; the serve path is untouched).
    /// The ESC-capture rides it into the triples' `gate_distance` so the
    /// gate-retuning fusion families are evaluable on the artifact.
    pub(crate) distances: Vec<Vec<f64>>,
}

impl Eval {
    fn n_questions(&self) -> usize {
        self.probs.iter().map(|c| c.len()).sum()
    }

    // The cases are `AsRef<SuiteCase>` so the SAME methods serve the
    // modelless lane (a full `&[SuiteCase]`) and the laya ANE lane (the
    // SERVED subset as `&[&SuiteCase]` — bucket-skipped cases contribute
    // no vectors, so the walk must stay index-aligned with them).
    fn forced_rows(&self, cases: &[impl AsRef<SuiteCase>]) -> Vec<(usize, Vec<f64>)> {
        let mut rows = Vec::new();
        for (ci, case) in cases.iter().enumerate() {
            let case = case.as_ref();
            for (qi, _q) in case.questions.iter().enumerate() {
                rows.push((case.gold[qi].idx, self.probs[ci][qi].clone()));
            }
        }
        rows.shrink_to_fit();
        rows
    }

    fn readout_pairs(&self, cases: &[impl AsRef<SuiteCase>]) -> Vec<(f64, bool)> {
        let mut pairs = Vec::new();
        for (ci, case) in cases.iter().enumerate() {
            let case = case.as_ref();
            for (qi, _q) in case.questions.iter().enumerate() {
                pairs.push((self.confs[ci][qi], self.picks[ci][qi] == case.gold[qi].idx));
            }
        }
        pairs.shrink_to_fit();
        pairs
    }

    /// Issue 060: per-cause counts over the closed taxonomy. Score-gate
    /// precedence (the engine's classification): `distance_gate` counts
    /// only the marginal cause (score threshold passed, distance gate
    /// fired), so the shares sum to the abstaining-question total — the
    /// same denominator `selective`'s `abstain_rate` uses over the same
    /// cases.
    pub(crate) fn abstain_causes(&self) -> AbstainCauses {
        let mut out = AbstainCauses::default();
        for ccase in &self.causes {
            for cause in ccase {
                match cause {
                    AbstainCause::ScoreGate => out.score_gate += 1,
                    AbstainCause::DistanceGate => out.distance_gate += 1,
                    // Issue 066: the density half's marginal arm — nonzero
                    // only on an armed `--density-gate` run (the engine
                    // emits it only behind the feature + knob).
                    AbstainCause::DensityGate => out.density_gate += 1,
                    // The engine never emits the serve-lane arm; the key is
                    // the reserved third of the closed taxonomy.
                    AbstainCause::GrammarInvalid => out.grammar_invalid += 1,
                    // Issue 150: the verifier's verdict — the engine never
                    // emits it either; the key is the reserved sixth.
                    AbstainCause::VerifierRefused => out.verifier_refused += 1,
                    AbstainCause::Answered => {}
                }
            }
        }
        out
    }

    fn selective(&self, cases: &[impl AsRef<SuiteCase>]) -> SelectiveMetrics {
        let mut n = 0usize;
        let mut correct = 0usize;
        let mut total = 0usize;
        for (ci, case) in cases.iter().enumerate() {
            let case = case.as_ref();
            for (qi, _q) in case.questions.iter().enumerate() {
                total += 1;
                if !self.abstained[ci][qi] {
                    n += 1;
                    if self.picks[ci][qi] == case.gold[qi].idx {
                        correct += 1;
                    }
                }
            }
        }
        SelectiveMetrics {
            abstain_rate: if total > 0 {
                (total - n) as f64 / total as f64
            } else {
                0.0
            },
            selective_accuracy: if n > 0 {
                correct as f64 / n as f64
            } else {
                0.0
            },
            selective_n: n,
        }
    }
}

pub(crate) struct Latency {
    p50_ms: f64,
    p99_ms: f64,
    tail_support: usize,
    extremes: Option<LatencyExtremes>,
    determinism_ok: Option<bool>,
    /// Issue 060 rider (plan 001 task 9's deferred ask): HOW MANY cases the
    /// repeat-run check actually re-ran — the `determinism_ok` verdict's
    /// support. `None` when the check did not run (the flag's own None).
    determinism_n: Option<usize>,
    /// The raw per-case wall times (µs) — the seat's consumers compose
    /// H1's total from these ([`seat::SeatEval::durs_us`]).
    durs_us: Vec<u64>,
}

/// Nearest-rank percentiles over µs samples; returns (p50, p99, tail support
/// of p99) — the tail-support figure prints beside p99 in the tables (the
/// repo-family percentile law).
fn percentile_us(durs: &[u64]) -> (u64, u64, usize) {
    let mut d = durs.to_vec();
    d.sort_unstable();
    let n = d.len();
    if n == 0 {
        return (0, 0, 0);
    }
    let p50 = d[n / 2];
    let idx99 = (n * 99).div_ceil(100) - 1;
    (p50, d[idx99], n - idx99)
}

fn argmax(p: &[f64]) -> usize {
    let mut best = 0usize;
    for (i, v) in p.iter().enumerate() {
        if *v > p[best] {
            best = i;
        }
    }
    best
}

/// Label-space probabilities + the forced pick for one wire answer — the
/// ONE copy of the flip/argmax law (reflex issue 070 lead 2): the
/// engine's internal noul order is [p_yes] (wire p_yes only), flipped to
/// [no, yes] to match the gold-index convention; an abstained answer's
/// pick is the argmax (the metrics' forced pick). Writes `out` in place
/// (clear + extend — the scratch path reuses the capacity) and returns
/// the pick.
fn answer_probs_pick(
    kind: QKind,
    ans: &katgpt_core::decision_wire::Answer,
    out: &mut Vec<f64>,
) -> usize {
    out.clear();
    if kind == QKind::Noul {
        let p_yes = f64::from(ans.probabilities[0]);
        out.push(1.0 - p_yes);
        out.push(p_yes);
    } else {
        out.extend(ans.probabilities.iter().map(|p| f64::from(*p)));
    }
    match &ans.outcome {
        Some(katgpt_core::decision_wire::Outcome::Choice { index }) => *index as usize,
        Some(katgpt_core::decision_wire::Outcome::Score { level }) => *level as usize,
        Some(katgpt_core::decision_wire::Outcome::Noul { yes }) => usize::from(*yes),
        None => argmax(out),
    }
}

// ── the modelless lane ──────────────────────────────────────────────────

pub(crate) fn eval_engine<const N: usize>(
    engine: &mut DecisionEngine<N, EMBED_DIM>,
    cases: &[SuiteCase],
    state_strs: &[String],
    check_determinism: bool,
) -> Result<(Eval, Latency), String> {
    let mut probs = Vec::with_capacity(cases.len());
    let mut picks = Vec::with_capacity(cases.len());
    let mut confs = Vec::with_capacity(cases.len());
    let mut abstained = Vec::with_capacity(cases.len());
    let mut causes = Vec::with_capacity(cases.len());
    let mut distances = Vec::with_capacity(cases.len());
    let max_q = cases.iter().map(|c| c.questions.len()).max().unwrap_or(1);
    let mut sc: Scratch<EMBED_DIM> = Scratch::new();
    sc.prepare(max_q);
    let mut durs_us: Vec<u64> = Vec::with_capacity(cases.len());
    let mut determinism_ok: Option<bool> = if check_determinism { Some(true) } else { None };
    let mut determinism_n: usize = 0;

    for (ci, case) in cases.iter().enumerate() {
        let req = engine_request(case, &state_strs[ci])?;
        let t0 = Instant::now();
        let resp = engine
            .decide_with(&req, &mut sc)
            .map_err(|e| format!("engine decide ({}, case {ci}): {e}", case.id))?;
        durs_us.push(t0.elapsed().as_micros() as u64);

        if check_determinism && ci < 10 {
            determinism_n += 1;
            let resp2 = engine
                .decide_with(&req, &mut sc)
                .map_err(|e| format!("engine determinism rerun ({}, case {ci}): {e}", case.id))?;
            let j1 = serde_json::to_string(&resp.answers).unwrap_or_default();
            let j2 = serde_json::to_string(&resp2.answers).unwrap_or_default();
            if j1 != j2 {
                *determinism_ok.get_or_insert(true) = false;
            }
            drop(resp2);
        }

        let mut cprobs = Vec::with_capacity(case.questions.len());
        let mut cpicks = Vec::with_capacity(case.questions.len());
        let mut cconfs = Vec::with_capacity(case.questions.len());
        let mut cabst = Vec::with_capacity(case.questions.len());
        // Issue 060: capture the per-question causes from the caller-owned
        // scratch RIGHT AFTER the first decide — the slots hold exactly this
        // request's verdicts until the next solve resets them (the determinism
        // rerun below reuses the same scratch).
        let ccauses: Vec<AbstainCause> = sc.slots.iter().map(|s| s.cause).collect();
        // Issue 073 capture-v2: the distance axis — re-embeds per question
        // against the scratch's captured domain (bit-identical to the value
        // the fused gate's distance arm compares; the engine's short-circuit
        // may have skipped the read for score-declined questions, this
        // recomputes it unconditionally). Same placement law as `causes`:
        // after the (deterministic) rerun, the scratch still holds this
        // request's per-question domains.
        debug_assert_eq!(sc.domains.len(), case.questions.len());
        let cdist: Vec<f64> = sc
            .domains
            .iter()
            .enumerate()
            .map(|(qi, &di)| f64::from(engine.question_distance_confidence(&req, qi, di)))
            .collect();
        for (q, ans) in case.questions.iter().zip(resp.answers.iter()) {
            let mut p = Vec::new();
            let pick = answer_probs_pick(q.kind, ans, &mut p);
            cprobs.push(p);
            cpicks.push(pick);
            cconfs.push(f64::from(ans.confidence));
            cabst.push(ans.outcome.is_none());
        }
        // The wire's `outcome.is_none()` and the engine's cause must agree
        // by construction — assert the join so a future gate that abstains
        // without a cause cannot publish a silent mismatch.
        debug_assert_eq!(cabst.len(), ccauses.len());
        for (w, c) in cabst.iter().zip(ccauses.iter()) {
            debug_assert_eq!(*w, c.abstained());
        }
        causes.push(ccauses);
        distances.push(cdist);
        probs.push(cprobs);
        picks.push(cpicks);
        confs.push(cconfs);
        abstained.push(cabst);
    }
    let (p50, p99, support) = percentile_us(&durs_us);
    Ok((
        Eval {
            probs,
            picks,
            confs,
            abstained,
            causes,
            distances,
        },
        Latency {
            p50_ms: p50 as f64 / 1000.0,
            p99_ms: p99 as f64 / 1000.0,
            tail_support: support,
            extremes: LatencyExtremes::of(&durs_us, 1000.0),
            determinism_ok,
            determinism_n: if check_determinism {
                Some(determinism_n)
            } else {
                None
            },
            durs_us,
        },
    ))
}

// ── per-suite modelless result ──────────────────────────────────────────

/// Gold answer per question for a case, restricted to what the lane tables
/// read (idx / soft / score).
struct Gold<'a> {
    idx: usize,
    soft: &'a [f64],
    score: Option<f64>,
}

/// Inputs for one modelless lane run (bundled to keep the runner's
/// argument list short; all borrowed).
struct ModellessInput<'a> {
    spec: &'a SuiteSpec,
    suite: &'a Suite,
    train: &'a [TrainDoc],
    state_strs: &'a [String],
    cal_cases: &'a [SuiteCase],
    cal_state_strs: &'a [String],
    labels: &'a [String],
    want_by_type: bool,
    /// The EFFECTIVE per-label corpus cap (registry default or the
    /// --corpus-cap override — Issue 013 lever 1's instrument).
    corpus_cap_per_label: usize,
    /// Fitted per-label head scale (issue 030 lever 4; 0.0 = OFF — the
    /// published baseline posture). Plumbs into every modelless-lane engine
    /// build, threshold probe included, so the whole suite runs at ONE
    /// posture.
    head_scale: f32,
    /// Cal-slice head-scale selection (ties → 0). When true, `head_scale`
    /// is the FALLBACK for ineligible suites (synthetic families).
    head_select: bool,
    /// Cal-slice count-table selection (issue 038, `--nb-select`).
    #[cfg_attr(not(feature = "nb_scope"), allow(dead_code))]
    nb_select: bool,
    /// Cal-slice option-conditioned selection (issue 038 T7b, `--oc-select`).
    #[cfg_attr(not(feature = "option_cond"), allow(dead_code))]
    oc_select: bool,
    /// Cal-slice ridge-readout selection (issue 038 T7a, `--ridge-select`).
    #[cfg_attr(not(feature = "nb_ridge"), allow(dead_code))]
    ridge_select: bool,
    /// Cal-slice JOINT blend-genome selection (issue 038 T5,
    /// `--genome-select`): refines the composed greedy posture's scale
    /// coordinates together on the same selection slice.
    #[cfg_attr(not(feature = "nb_scope"), allow(dead_code))]
    genome_select: bool,
    /// The genome walk's acceptance-vs-seed bar (fraction, 0.05 = the
    /// house arming bar). `<= 0` resolves to the house bar (a 0 margin
    /// would accept any +1-question wiggle — never a default).
    #[cfg_attr(not(feature = "nb_scope"), allow(dead_code))]
    genome_accept_margin: f64,
    /// The cap's base source when no cal-slice selection ran
    /// ("registry" or "--corpus-cap override").
    cap_source_base: &'static str,
    /// Cal-slice cap-selection candidates (empty = off — run() enforces
    /// mutual exclusion with the override).
    cal_select_caps: &'a [usize],
    /// The suite's corpus-pool envelope (dataset suites: the train rows
    /// MINUS the stratified cal front — the selection stratification reads
    /// the rows it buckets; `train` alone has lost the row structure).
    /// Null on the synthetic/code paths (those suites are
    /// selection-ineligible).
    pool_rows: &'a Value,
    /// Run the Issue-013 lever-3 pair-head A/B arm (report-only; pairs are
    /// armed from CAL-slice confusion, heads fitted from corpus docs).
    pair_head_ab: bool,
    /// Issue 044 T3: run the NLI pair-feature head A/B (report-only;
    /// premise/hypothesis-shaped suites only — a loud skip elsewhere).
    nli_feature_ab: bool,
    /// Issue 047 M1: run the xnli VALIDATION-slice reopen lane
    /// (`--nli-m1`; pre-registered by .plans/006_nli_m1_reopen.md — the
    /// pass itself loud-skips any suite but `xnli_en_val`, R1's guard).
    nli_m1: bool,
    /// Issue 055 / Plan 008 T5: run the `--mc-ab` distributional-layer A/B
    /// (report-only; the seeded-MC wrapper over the fitted engine). None =
    /// the arm is off.
    #[cfg(feature = "mc_ensemble")]
    pub mc_ab: Option<&'a super::mc_ab::McAbConfig>,
    /// Issue 066: run the `--density-gate` fused-abstain density-half A/B
    /// (report-only; the density-armed gate vs the shipped calibrated
    /// gate over one frozen read).
    #[cfg_attr(not(feature = "density_gate"), allow(dead_code))]
    pub density_gate: bool,
    /// Plan 627 / Issue 090 C2: run the `--set-refine-ab` paired A/B
    /// (report-only; the refined engine vs the shipped posture over one
    /// frozen read). `Some((gamma, tau))` = armed with the CLI knobs.
    /// None = the arm is off / the feature compiled out.
    #[cfg_attr(not(feature = "set_refine"), allow(dead_code))]
    pub set_refine: Option<(f32, f32)>,
    /// Plan 015 (`--derived-ab`): this suite's derived recipe + the arm's
    /// ledger posture. None = the arm is off for this suite (no recipe
    /// row for it, or the flag absent).
    pub derived: Option<derived_lane::DerivedArm<'a>>,
    /// Issue 146: the suffix-correction arm's wiring. None = the arm is
    /// off (the default).
    pub suffix: Option<suffix_correction::SuffixArm>,
    /// The gate-fit slice OVERRIDE (rethink plan 018's `--cal-from-val`
    /// defect-repair): the fused-gate thresholds fit on THESE cases instead
    /// of the stratified selection slice, while the corpus stays `train`
    /// minus the override cases' texts (the same anti-inclusion law — for
    /// eval-split override rows that is the full train pool, which is
    /// exactly the deployed test-side corpus). Borrowed; None = the shipped
    /// gate_fit_selection posture, byte-identical.
    pub gate_fit_cases_override: Option<(&'a [SuiteCase], &'a [String])>,
    /// Issue 024 T3: one leak flag per eval case (true = the case has an
    /// exact/near twin in the corpus∪cal side — drop from acc_deleaked).
    /// None = the `slice_leak` feature is off or the suite is out of scope.
    leak_flags: Option<&'a [bool]>,
    /// Issue 042 lever 3: also produce the worthiness probe's modelless
    /// half — the deployed calibrated gate over the suite's CAL slice.
    pub cascade_worthiness: bool,
    /// Issue 042 lever 1 (`--gate-fit-selection`): fit the fused-gate
    /// thresholds on the STRATIFIED selection slice instead of the
    /// train-tail cal slice. Dataset suites only — the synthetic/code
    /// paths carry no pool envelope and keep the cal-slice fit.
    pub gate_fit_selection: bool,
    /// Issue 042 lever 2 (`--gate-distance-only`): disable the fused
    /// gate's score axis (threshold 0.0) — abstain/escalation runs on the
    /// corpus-distance axis alone, at its fitted ρ=30% threshold.
    pub gate_distance_only: bool,
    /// Issue 056 direction 0 — PROMOTED default-on 2026-09-30 (verdict
    /// round 2): fit the score-axis threshold on the CALIBRATED scale the
    /// deployed gate applies (the probe's own per-question pairs reconstruct
    /// the deployed calibrator exactly). The fit-on-raw / apply-on-calibrated
    /// mismatch was a units bug — at a monotone fit the percentile-coherent
    /// threshold reproduces the raw gate's fitted target exactly, so it can
    /// never lose to the pre-calibration baseline. `--no-gate-fit-calibrated`
    /// restores the old posture for measurement.
    pub gate_fit_calibrated: bool,
    /// Issue 044 lane (rethink plan 016): the fused-gate fit's target
    /// abstain rate. `None` = the shipped ρ=30% percentile posture,
    /// byte-identical for every existing caller; `Some(rho)` re-fits both
    /// axes at that cal-slice quantile (the rate-targeted posture). The
    /// polarity: rho is the TARGET ABSTAIN rate on the fit slice (the
    /// rho-quantile threshold; the distance gate abstains when its
    /// confidence falls below the threshold), so rho ↑ → escalation ↑ on
    /// every population.
    pub gate_rho: Option<f64>,
    /// Issue 112 T4 (`--gate-risk-target <alpha>`): the certified-
    /// abstention lever, REPORT-ONLY — fits the RiskTarget posture over
    /// the same cal `score_obs` the percentile fit read and realizes the
    /// certified cutoff on the test half (the pre-registered breach read).
    /// `None` = off, byte-identical: no fit runs, no record is emitted.
    /// delta is pinned at [`risk_target::RISK_TARGET_DELTA`] (0.05).
    pub gate_risk_target: Option<f64>,
    /// Issue 122 T2 (`--esc-delta-fit <triples.jsonl>`): the δ-target fit —
    /// the gate-fit's per-case observations relabel `correct` with the
    /// outcome-delta label `δ > 0` (δ = think_correct − cheap_correct from
    /// the Bench-195 ESC capture; the tie class folds into the negative
    /// side). `None` = off, byte-identical incumbent. The path points at the
    /// capture's `triples.jsonl`; the join is by case id + question index,
    /// and a case that misses the join refuses LOUD (a fit on partial
    /// labels would train on a biased slice).
    pub esc_delta_fit: Option<std::path::PathBuf>,
    /// Issue 079: the legacy `k == N` index-alignment route binding.
    /// `true` (the default) = the incumbent shipped behavior,
    /// byte-identical; `false` (`--no-kn-route`) = the content-bound
    /// posture — every modelless-lane engine build (fitted, selection,
    /// transductive) arms route terms only via by-name resolution.
    pub kn_route: bool,
    /// Issue 079: the drafter-only correction mode for the questions that
    /// go drafter-only when the legacy binding is off (typed's short
    /// option keys). Default `Off` = the shipped scores, byte-identical;
    /// `--drafter-fix <mode>` arms one of the [`DrafterFix`] candidates
    /// (issue 036 T2) so the content-bound posture is measured TUNED,
    /// not at an arbitrary drafter posture.
    pub drafter_fix: crate::engine::DrafterFix,
    /// Issue 116 (`pick_latch` feature): the route hysteresis latch's
    /// gate, flowed onto the MAIN lane engine only — the selection
    /// engines (cap/head/nb probes) stay latch-off so a selection compares
    /// scales, never latch posture. `None` = off, byte-identical.
    #[cfg_attr(not(feature = "pick_latch"), allow(dead_code))]
    pub pick_latch: Option<(f32, f32)>,
    /// Issue 116 (`pick_latch` feature): arm the route-seat flip census
    /// on the main lane engine (`--route-census`) — REPORT-ONLY; the
    /// row lands on the lane result + stdout. The BARE arm counts too:
    /// the census observes the seat whatever the latch posture (its
    /// disagreements stay 0 there by construction).
    #[cfg_attr(not(feature = "pick_latch"), allow(dead_code))]
    pub route_census: bool,
    /// Issue 121 (`--bm25-floor`): the BM25 lexical floor pass (report-
    /// only) — the floor row lands beside the modelless row; the A-pre
    /// redundancy comparators ride whatever selection levers also ran.
    pub bm25_floor: bool,
    /// Issue 151 T1 (`--bm25-floor-stemmed`, feature `snowball`): the
    /// stemmed-floor census arm beside the plain floor row — implies
    /// `bm25_floor`. Report-only; the flip census reads the two A2
    /// verdict labels. Default off = byte-identical.
    pub bm25_floor_stemmed: bool,
}

/// The cal-slice cap-selection measurement (Issue 013 lever-1 protocol
/// plumb): a label-STRATIFIED selection slice over the pool region (the
/// registry cal slice is label-clustered — the mirrors store rows
/// label-grouped — and cal accuracy on it reads chance-level, which cannot
/// rank caps), each candidate measured on corpora that EXCLUDE the
/// selection docs by content (a selection case must never score against
/// its own text). The suite's own row is NOT affected: it runs the full
/// registry pool at the selected cap, exactly the published posture.
struct CapSelection {
    selected: usize,
    rows: Vec<CapCandidate>,
}

fn build_selection_measurement<const N: usize>(
    inp: &ModellessInput<'_>,
) -> Result<CapSelection, String> {
    let spec = inp.spec;
    // Issue 039 T2: the selection draws from the POOL envelope (train rows
    // minus the stratified cal front), pool_from = 0 — under the stratified
    // cal slice the positional `cal_cap..` cut no longer separates cal from
    // pool, but the complement envelope does, by construction.
    let slices = stratified_selection_slices(inp.pool_rows, spec.name, inp.labels, 0, spec.cal_cap);
    if slices.n_picks == 0 {
        return Err(format!(
            "{}: cap selection produced an empty stratified slice — the pool rows \
             carry none of the engine's labels",
            spec.name
        ));
    }
    // The selection cases: the suite's own builder over the permuted
    // envelope (universe from ALL rows — identical option set to the
    // registry cal slice), max_rows = the front length.
    let sel_suite = (spec.build)(&slices.permuted, slices.n_picks);
    let sel_state_strs: Vec<String> = sel_suite
        .cases
        .iter()
        .map(|c| serialize_state(&c.state))
        .collect();
    // The selection docs (same train_docs rule) drive the content
    // exclusion: pool minus these texts.
    let sel_docs = train_docs(&slices.front, spec.name);
    let excluded: HashSet<&str> = sel_docs.iter().map(|d| d.text.as_str()).collect();
    let pool: Vec<TrainDoc> = inp
        .train
        .iter()
        .filter(|d| !excluded.contains(d.text.as_str()))
        .cloned()
        .collect();
    eprintln!(
        "    cap-selection: stratified slice {} case(s) over {} label(s); selection corpora \
         pool {} → {} doc(s) (selection docs excluded — the suite's own row below runs the \
         FULL registry pool)",
        sel_suite.cases.len(),
        inp.labels.len(),
        inp.train.len(),
        pool.len()
    );

    let mut cands = inp.cal_select_caps.to_vec();
    cands.push(spec.corpus_cap_per_label);
    cands.sort_unstable();
    cands.dedup();
    let mut rows = Vec::with_capacity(cands.len());
    for &cap in &cands {
        let (mut engine, _) = build_engine::<N>(
            spec.name,
            &pool,
            inp.labels,
            cap,
            EngineConfig {
                head_scale: inp.head_scale,
                legacy_kn_route: inp.kn_route,
                drafter_fix: inp.drafter_fix,
                ..EngineConfig::default()
            },
        )?;
        let (ev, _) = eval_engine(&mut engine, &sel_suite.cases, &sel_state_strs, false)?;
        let cal_acc = hard_metrics(&ev.forced_rows(&sel_suite.cases)).accuracy;
        rows.push(CapCandidate { cap, cal_acc });
        eprintln!("    cap-selection: cap {cap} → sel-slice acc {cal_acc:.4}");
    }
    let selected = select_cap(&rows, spec.corpus_cap_per_label);
    eprintln!(
        "    cap-selection: selected {selected} (registry default {}) — the test row below \
         is the single test read, at the FULL registry pool",
        spec.corpus_cap_per_label
    );
    Ok(CapSelection { selected, rows })
}

/// Fitted-head scale ladder (issue 030 lever 4). Geometric ×2 up to the
/// fitted-model-verbatim 1.0 — and NO FURTHER, on a measured structural
/// reason: the blend term is `0.5 + s·(σ(logit) − 0.5)`, so s > 1
/// over-weights the model beyond its own calibrated confidence, and the
/// maxp readout saturates (measured: banking77 at s=2 gains accuracy but
/// its calibrated ECE 0.498 fails the conformal floor 0.464 — the G1
/// gate — while s=1 keeps ≈all the accuracy win). Deeper tuning goes
/// through the cal-slice selection below, never through test reads.
const HEAD_SCALE_LADDER: [f32; 4] = [0.0, 0.25, 0.5, 1.0];

/// The promotion bar for the selection (measured, not tuned): a candidate
/// wins only if it clears the scale-0 baseline by this margin on the
/// selection slice. At the slice's n (≈200), 2σ of a proportion near 0.5
/// is ≈5–6 pt — inside the margin. Without it the n=200 noise flips
/// small/neutral suites both ways (measured: emotion's sel slice read
/// +2.5 pt at scale 1 while the test split read −5.5 pt). A selection
/// that only moves on strong evidence cannot lose a suite to noise —
/// and a suite left at 0 keeps the published baseline BIT-IDENTICALLY.
const HEAD_SELECT_MARGIN: f64 = 0.05;

/// One head-scale candidate's cal-slice accuracy.
#[derive(Debug, Clone, Serialize)]
pub struct HeadScaleCandidate {
    pub scale: f32,
    pub cal_acc: f64,
}

/// The cal-selected head posture for a suite (issue 030 lever 4, the
/// Issue-013 lever-1 protocol shape): accuracy per candidate on the CAL
/// slice, argmax picked there ONLY, ties → 0 (off — the conservative
/// winner), test read once at the selected posture. Disclosed per row so
/// a table never reads against an unknown head posture.
#[derive(Debug, Clone, Serialize)]
pub struct HeadScaleSelection {
    pub selected: f32,
    pub candidates: Vec<HeadScaleCandidate>,
}

/// The stratified selection slice every cal-side selection shares (cap,
/// head scale, issue-038 nb posture): the suite's own builder over the
/// label-stratified permuted envelope, and the corpus pool MINUS the
/// selection docs by content (a selection case must never score against
/// its own text). One instrument, three consumers.
struct SelSlice {
    cases: Vec<SuiteCase>,
    state_strs: Vec<String>,
    pool: Vec<TrainDoc>,
}

/// The option-conditioned gold events for a corpus pool (issue 038 T7b):
/// the suite's train-row events filtered to the pool's own texts, so a
/// selection slice (or a cal-front complement) never scores against its
/// own text — the shared selection-slice law, applied at the event level.
#[cfg(feature = "option_cond")]
fn oc_events_for(pool_rows: &Value, pool: &[TrainDoc]) -> Vec<crate::option_cond::OcEvent> {
    let texts: std::collections::HashSet<&str> = pool.iter().map(|d| d.text.as_str()).collect();
    typed_gold_events(pool_rows)
        .into_iter()
        .filter(|(_, _, state)| texts.contains(state.as_str()))
        .map(|(qid, option, doc)| crate::option_cond::OcEvent { qid, option, doc })
        .collect()
}

fn selection_slice(inp: &ModellessInput<'_>, tag: &str) -> Result<SelSlice, String> {
    let spec = inp.spec;
    // Synthetic suites carry no pool rows (Issue 045): the labelled
    // selection slice IS the authored cal front — the same labelled data
    // the fused-gate thresholds fit on, never the test cases — and the
    // corpus pool is the family's own docs minus any text the cal front
    // carries (the same self-inclusion exclusion the dataset path
    // enforces; the families' slices are disjoint by construction, the
    // gate asserts it).
    if inp.pool_rows.is_null() {
        if inp.cal_cases.is_empty() {
            return Err(format!(
                "{}: {tag} selection on a synthetic suite with no cal front",
                spec.name
            ));
        }
        let excluded: HashSet<&str> = inp
            .cal_cases
            .iter()
            .filter_map(|c| c.state.as_str())
            .collect();
        let pool: Vec<TrainDoc> = inp
            .train
            .iter()
            .filter(|d| !excluded.contains(d.text.as_str()))
            .cloned()
            .collect();
        eprintln!(
            "    {tag}: synthetic cal front {} case(s); corpus pool {} → {} doc(s)",
            inp.cal_cases.len(),
            inp.train.len(),
            pool.len()
        );
        return Ok(SelSlice {
            cases: inp.cal_cases.to_vec(),
            state_strs: inp.cal_state_strs.to_vec(),
            pool,
        });
    }
    // Issue 039 T2: pool-envelope input, pool_from = 0 (see
    // build_selection_measurement).
    let slices = stratified_selection_slices(inp.pool_rows, spec.name, inp.labels, 0, spec.cal_cap);
    if slices.n_picks == 0 {
        return Err(format!(
            "{}: {tag} selection produced an empty stratified slice",
            spec.name
        ));
    }
    let sel_suite = (spec.build)(&slices.permuted, slices.n_picks);
    let state_strs: Vec<String> = sel_suite
        .cases
        .iter()
        .map(|c| serialize_state(&c.state))
        .collect();
    let sel_docs = train_docs(&slices.front, spec.name);
    let excluded: HashSet<&str> = sel_docs.iter().map(|d| d.text.as_str()).collect();
    let pool: Vec<TrainDoc> = inp
        .train
        .iter()
        .filter(|d| !excluded.contains(d.text.as_str()))
        .cloned()
        .collect();
    eprintln!(
        "    {tag}: stratified slice {} case(s); corpora pool {} → {} doc(s)",
        sel_suite.cases.len(),
        inp.train.len(),
        pool.len()
    );
    Ok(SelSlice {
        cases: sel_suite.cases,
        state_strs,
        pool,
    })
}

/// Cal-slice head-scale selection, on the STRATIFIED selection slice —
/// the same instrument the cap selection uses. Measured reason this is
/// NOT the raw cal cases: the registry cal prefix is label-clustered in
/// the mirrors, and on banking77 the clustered slice REVERSED the scale
/// signal (cal accs fell with scale while the stratified-instrument's
/// sibling axis and the test split both rise) — the Bench-004/Issue-023
/// class, re-measured on this axis. Forced accuracy: thresholds are
/// maxed so the abstain gate cannot confound the scale signal (the gate
/// is re-fitted AFTER, at the selected posture, by the existing
/// threshold fit).
fn build_head_scale_selection<const N: usize>(
    inp: &ModellessInput<'_>,
    effective_cap: usize,
) -> Result<HeadScaleSelection, String> {
    let spec = inp.spec;
    let SelSlice {
        cases: sel_cases,
        state_strs: sel_state_strs,
        pool,
    } = selection_slice(inp, "head-select")?;
    let mut rows = Vec::with_capacity(HEAD_SCALE_LADDER.len());
    for &scale in &HEAD_SCALE_LADDER {
        let (mut engine, _) = build_engine::<N>(
            spec.name,
            &pool,
            inp.labels,
            effective_cap,
            EngineConfig {
                head_scale: scale,
                legacy_kn_route: inp.kn_route,
                drafter_fix: inp.drafter_fix,
                // Forced: never abstain (conf ≤ 1 < threshold).
                score_threshold: 2.0,
                distance_threshold: 2.0,
                ..EngineConfig::default()
            },
        )?;
        let (ev, _) = eval_engine(&mut engine, &sel_cases, &sel_state_strs, false)?;
        let cal_acc = hard_metrics(&ev.forced_rows(&sel_cases)).accuracy;
        rows.push(HeadScaleCandidate { scale, cal_acc });
        eprintln!("    head-select: scale {scale} → sel-slice acc {cal_acc:.4}");
    }
    // Promotion-bar argmax: candidates compete only if they clear the
    // scale-0 baseline by HEAD_SELECT_MARGIN; ties among clearing
    // candidates go to the higher accuracy, then the earlier (weaker)
    // scale. Nothing clears → 0 (off), the published baseline posture.
    let base = rows[0].cal_acc;
    let mut selected = rows[0].scale;
    let mut best_acc = base;
    for r in &rows[1..] {
        if r.cal_acc >= base + HEAD_SELECT_MARGIN && r.cal_acc > best_acc {
            best_acc = r.cal_acc;
            selected = r.scale;
        }
    }
    eprintln!(
        "    head-select: selected {selected} — the suite's row below is the single \
         test read, at this posture"
    );
    Ok(HeadScaleSelection {
        selected,
        candidates: rows,
    })
}

/// Issue 039 T4: the per-suite confidence-readout CANDIDATE table —
/// REPORT-ONLY by measured verdict. The original lever (arm the best
/// candidate per suite, selected on in-sample calibrated ECE over the cal
/// slice) was DEMOTED at Bench 052: on the wide suites it targets
/// (banking77 77-way, massive 60-way) the shipped Dispatch readout IS
/// max_prob (the wide arm — candidates coincide, cal ECE identical) and
/// inv_entropy measured WORSE (massive 0.5519 vs 0.4618, banking77 0.8070
/// vs 0.7860), so no functional beats the shipped law where the gap was;
/// where a candidate DID win on cal (the narrow suites, entropy→maxp),
/// arming it overfit the cal slice and regressed emotion's test G1 to a
/// FAIL. The wide-label G1 failures were closed by T2's stratified cal
/// slice instead. The report stays as instrumentation (what the candidate
/// functionals read on cal), and [`crate::engine::EngineConfig::readout`]
/// remains the opt-in knob (never armed by the harness).
#[derive(Debug, Clone, Serialize)]
pub struct ReadoutReport {
    /// The candidate the margin rule WOULD arm (`ReadoutMode::as_str`) —
    /// recorded, never applied (the demotion above).
    pub best_on_cal: String,
    /// In-sample calibrated ECE per candidate on the cal slice.
    pub candidates: Vec<ReadoutCandidate>,
}

/// One readout candidate's cal-slice reading.
#[derive(Debug, Clone, Serialize)]
pub struct ReadoutCandidate {
    pub mode: String,
    pub cal_ece: f64,
}

/// A candidate must beat the shipped Dispatch law by at least this cal-ECE
/// margin to be selected — a smaller delta is cal-slice noise, and arming a
/// non-default readout on noise would be selection without evidence.
const READOUT_SELECT_MARGIN: f64 = 0.005;

/// Below this many cal pairs the selection signal is too thin to rank
/// readouts — keep the shipped Dispatch law and record no selection (the
/// synthetic families' tiny cal slices; the dataset suites all clear it).
const READOUT_MIN_CAL_PAIRS: usize = 32;

/// Cal-slice readout CANDIDATE report (Issue 039 T4, REPORT-ONLY — the
/// arming lever was demoted, see [`ReadoutReport`]): rank the candidate
/// confidence readouts by IN-SAMPLE CALIBRATED ECE on the cal slice — fit
/// the sigmoid-gate calibrator on the candidate's own pairs, apply it to
/// the same pairs, take the ECE. The answer distribution and the forced
/// pick are readout-INDEPENDENT (the readout runs after the argmax), so
/// ONE cal evaluation serves every candidate: the probs + picks are
/// recovered from that eval and only the confidence scalar is recomputed
/// per mode. `None` = thin cal (below [`READOUT_MIN_CAL_PAIRS`]) — nothing
/// to report.
#[allow(clippy::too_many_arguments)]
fn readout_report_on_cal<const N: usize>(
    suite: &str,
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
    corpus_pool: &[TrainDoc],
    labels: &[String],
    cap: usize,
    cfg: &EngineConfig,
    #[cfg(feature = "option_cond")] oc_events: Option<&[crate::option_cond::OcEvent]>,
    #[cfg(not(feature = "option_cond"))] _oc_events: (),
) -> Result<Option<ReadoutReport>, String> {
    let n_pairs: usize = cal_cases.iter().map(|c| c.questions.len()).sum();
    if n_pairs < READOUT_MIN_CAL_PAIRS {
        return Ok(None);
    }
    let candidates = [
        ReadoutMode::Dispatch,
        ReadoutMode::MaxProb,
        ReadoutMode::InvEntropy,
    ];
    // Probs + picks are mode-independent — one cal eval. The engine is
    // built at the caller's posture (heads/nb resolved); its own readout
    // field is irrelevant here (only probs/picks are read back).
    #[cfg(feature = "option_cond")]
    let (mut engine, _) = match oc_events {
        Some(ev) => {
            build_engine_oc_with::<N>(suite, corpus_pool, labels, cap, cfg.clone(), &[], ev)?
        }
        None => build_engine::<N>(suite, corpus_pool, labels, cap, cfg.clone())?,
    };
    #[cfg(not(feature = "option_cond"))]
    let (mut engine, _) = build_engine::<N>(suite, corpus_pool, labels, cap, cfg.clone())?;
    let (ev, _) = eval_engine(&mut engine, cal_cases, cal_state_strs, false)?;
    let mut rows = Vec::with_capacity(candidates.len());
    for &mode in &candidates {
        // The engine's readout ran on the INTERNAL distribution; the eval
        // stores label-space probs (noul flipped to [no, yes] and p_no
        // re-derived as 1 − p_yes). Recover the internal vector: exact for
        // choice/score (f64::from of the engine's f32, lossless both ways);
        // for noul the second element carries a 1 − p_yes f64 rounding
        // wobble (~1e-8) against the engine's own p_no — a selection-signal
        // wobble only, never a test-readout path.
        let mut cal = SigmoidGateCalibrator::new(cfg.cal_capacity, cfg.cal_min_obs);
        let mut raw_pairs: Vec<(f32, bool)> = Vec::with_capacity(n_pairs);
        for (ci, case) in cal_cases.iter().enumerate() {
            for (qi, q) in case.questions.iter().enumerate() {
                let p = &ev.probs[ci][qi];
                let internal: Vec<f32> = if q.kind == QKind::Noul {
                    let p_yes = p[1] as f32;
                    vec![p_yes, 1.0 - p_yes]
                } else {
                    p.iter().map(|&x| x as f32).collect()
                };
                let raw = crate::readout::confidence_with(mode, &internal);
                let correct = ev.picks[ci][qi] == case.gold[qi].idx;
                cal.observe(raw, correct);
                raw_pairs.push((raw, correct));
            }
        }
        let calibrated: Vec<(f64, bool)> = raw_pairs
            .iter()
            .map(|&(raw, ok)| (f64::from(cal.apply(raw)), ok))
            .collect();
        rows.push(ReadoutCandidate {
            mode: mode.as_str().to_string(),
            cal_ece: ece_of(&calibrated),
        });
    }
    // The margin rule's pick, RECORDED ONLY (never armed — the Bench-052
    // demotion: the winner overfits the cal slice on the narrow suites and
    // coincides with Dispatch on the wide ones).
    let dispatch_ece = rows[0].cal_ece;
    let mut best_on_cal = ReadoutMode::Dispatch;
    for (&mode, row) in candidates.iter().zip(rows.iter()).skip(1) {
        if row.cal_ece + READOUT_SELECT_MARGIN <= dispatch_ece {
            best_on_cal = mode;
            break;
        }
    }
    eprintln!(
        "    readout-report: best-on-cal {} ({} vs dispatch {:.4}; margin {READOUT_SELECT_MARGIN}; \
         REPORT-ONLY — the arming lever is demoted, Bench 052)",
        best_on_cal.as_str(),
        rows.iter()
            .map(|r| format!("{} {:.4}", r.mode, r.cal_ece))
            .collect::<Vec<_>>()
            .join(", "),
        dispatch_ece
    );
    Ok(Some(ReadoutReport {
        best_on_cal: best_on_cal.as_str().to_string(),
        candidates: rows,
    }))
}

/// The posture prologue of [`run_modelless`], extracted so the seat ([`seat`])
/// can fit the SAME deployed posture for a downstream lane — one source of
/// truth for the selections, never a re-derivation. Byte-identical to the
/// inline prologue it replaced (same operations, same order; the only
/// reordering is the pure report-only readout report, which now runs after
/// the fused-gate fit in [`run_modelless`]).
struct FittedPosture {
    effective_cap: usize,
    selection: Option<CapSelection>,
    head_selected: Option<HeadScaleSelection>,
    nb_selected: Option<NbSelection>,
    #[cfg(feature = "option_cond")]
    oc_selected: Option<oc_lane::OcSelection>,
    #[cfg(feature = "nb_ridge")]
    ridge_selected: Option<ridge_lane::RidgeSelection>,
    genome_selected: Option<genome_lane::GenomeSelection>,
    default_cfg: EngineConfig,
    score_threshold: f32,
    distance_threshold: f32,
    threshold_recommendation: FusedGateRecommendation,
    /// Issue 112 T4: the certified-abstention fit over the same
    /// `score_obs` (only when the lever armed; `None` = lever off or thin
    /// support — the report row discloses which).
    risk_target_fit: Option<RiskTargetFit>,
}

/// Issue 042 levers — resolve the fitted recommendation into the deployed
/// thresholds (pure). Default: both axes' fitted values, the birth
/// constants as the thin-support fallback (the shipped law, unchanged).
/// Lever 2 (`distance_only`) pins the score threshold at 0.0 — no
/// calibrated confidence can fall below it, so the fused gate runs on the
/// corpus-distance axis alone (the transfer-stable half, Bench 061); the
/// distance threshold keeps its fitted value and the gate still abstains
/// ρ≈30% on the fit surface, now entirely through that axis.
fn resolve_gate_thresholds(
    rec: &FusedGateRecommendation,
    fallback: &EngineConfig,
    distance_only: bool,
) -> (f32, f32) {
    let score = rec
        .score
        .as_ref()
        .map_or(fallback.score_threshold, |r| r.threshold);
    let distance = rec
        .distance
        .as_ref()
        .map_or(fallback.distance_threshold, |r| r.threshold);
    if distance_only {
        (0.0, distance)
    } else {
        (score, distance)
    }
}

#[cfg(test)]
mod gate_lever_tests {
    //! Issue 042 levers — the threshold-resolution law (the pure half of
    //! the lever surface; the slice-selection half is structural and rides
    //! the acceptance lane run).

    use super::resolve_gate_thresholds;
    use crate::engine::{
        EngineConfig, GateObservation, Posture, THIN_SUPPORT_FLOOR, recommend_fused_gate,
    };

    fn obs(n: usize, base: f32) -> Vec<GateObservation> {
        (0..n)
            .map(|i| GateObservation {
                score: base + i as f32 * 0.01,
                correct: i % 2 == 0,
            })
            .collect()
    }

    fn fitted_rec() -> crate::engine::FusedGateRecommendation {
        let rec = recommend_fused_gate(
            &obs(40, 0.1),
            &obs(40, 0.2),
            Posture::Percentile { rho: 0.30 },
        );
        assert!(rec.score.is_some() && rec.distance.is_some());
        rec
    }

    #[test]
    fn lever_off_keeps_the_shipped_law() {
        let rec = fitted_rec();
        let fallback = EngineConfig::default();
        let (s, d) = resolve_gate_thresholds(&rec, &fallback, false);
        assert_eq!(s, rec.score.as_ref().unwrap().threshold);
        assert_eq!(d, rec.distance.as_ref().unwrap().threshold);
    }

    #[test]
    fn distance_only_pins_the_score_axis_to_zero() {
        let rec = fitted_rec();
        let fallback = EngineConfig::default();
        let (s, d) = resolve_gate_thresholds(&rec, &fallback, true);
        // The score axis can never abstain; the distance axis keeps its
        // fitted value (the gate still abstains ρ≈30% on the fit surface).
        assert_eq!(s, 0.0);
        assert_eq!(d, rec.distance.as_ref().unwrap().threshold);
    }

    #[test]
    fn distance_only_overrides_even_the_thin_support_fallback() {
        let thin = obs(THIN_SUPPORT_FLOOR - 1, 0.1);
        let rec = recommend_fused_gate(&thin, &thin, Posture::Percentile { rho: 0.30 });
        assert!(rec.score.is_none() && rec.distance.is_none());
        let fallback = EngineConfig::default();
        let (s_off, d_off) = resolve_gate_thresholds(&rec, &fallback, false);
        assert_eq!(s_off, fallback.score_threshold);
        assert_eq!(d_off, fallback.distance_threshold);
        let (s_on, d_on) = resolve_gate_thresholds(&rec, &fallback, true);
        assert_eq!(s_on, 0.0);
        assert_eq!(d_on, fallback.distance_threshold);
    }
}

fn fit_posture_inner<const N: usize>(inp: &ModellessInput<'_>) -> Result<FittedPosture, String> {
    let spec = inp.spec;
    // ── Cal-slice cap selection (Issue 013 lever-1 protocol plumb). The
    // cap is picked ONLY on the stratified selection slice — the test
    // split is read once, at the selected cap, further down — closing the
    // protocol hole that deferred the banking77 promotion (a cap picked on
    // test would be a test-set-selected hyperparameter). Self-corpora
    // suites (the synthetic family; the fixed-corpus registry mark below)
    // ignore the caps by construction; the source string below discloses
    // the n/a instead of silently running or silently dropping the ask.
    let selection = if inp.cal_select_caps.is_empty()
        || spec.synthetic.is_some()
        || spec.corpus_cap_per_label == usize::MAX
    {
        None
    } else if inp.cal_cases.is_empty() {
        return Err("cal-slice cap selection needs a cal slice (suite cal_cap > 0)".to_string());
    } else {
        Some(build_selection_measurement::<N>(inp)?)
    };
    let effective_cap = selection
        .as_ref()
        .map_or(inp.corpus_cap_per_label, |s| s.selected);

    // ── Fitted-head scale selection (issue 030 lever 4, the Issue-013
    // lever-1 protocol shape): the blend scale is picked ONLY on the
    // STRATIFIED selection slice (forced accuracy, ties → 0 = off), and
    // the test split is read ONCE at the selected posture. Runs at the
    // selected cap; eligible = the dataset suites (the cap-selection
    // eligibility) — synthetic suites keep the default CLI posture for
    // HEADS: their baseline rows are harness sanity pins.
    let head_selected =
        if inp.head_select && spec.synthetic.is_none() && spec.corpus_cap_per_label != usize::MAX {
            Some(build_head_scale_selection::<N>(inp, effective_cap)?)
        } else {
            None
        };
    let selected_scale = head_selected
        .as_ref()
        .map_or(inp.head_scale, |s| s.selected);
    // ── Count-table posture selection (issue 038 T1): same slice, same
    // promotion bar, at the selected cap + head scale; test read once.
    // Eligible = the dataset suites, and — since Issue 045's synthetic
    // selection fallback — synthetic suites whose cal front can carry
    // the selection (semantic_defects remains; the six Issue-004
    // families that carried the noul polarity lever were retired
    // 2026-10-02). `corpus_cap_per_label == usize::MAX` marks the
    // registry-fixed-corpus family suite; the synthetic eligibility rides
    // the synthetic flag alone now.
    #[cfg(feature = "nb_scope")]
    let nb_selected = if inp.nb_select
        && (spec.synthetic.is_some()
            || (spec.synthetic.is_none() && spec.corpus_cap_per_label != usize::MAX))
    {
        Some(nb_lane::build_nb_selection::<N>(
            inp,
            effective_cap,
            selected_scale,
        )?)
    } else {
        None
    };
    #[cfg(not(feature = "nb_scope"))]
    let nb_selected: Option<NbSelection> = None;
    #[allow(unused_mut)]
    let mut default_cfg = EngineConfig {
        head_scale: selected_scale,
        legacy_kn_route: inp.kn_route,
        drafter_fix: inp.drafter_fix,
        ..EngineConfig::default()
    };
    // Issue 116 (`pick_latch` feature): the route hysteresis latch arms on
    // the MAIN lane engine only — the selection probes above build their
    // own configs and stay latch-off.
    #[cfg(feature = "pick_latch")]
    if let Some(gate) = inp.pick_latch {
        default_cfg.route_latch_gate = Some(gate);
    }
    // Issue 116 (`--route-census`): the census rides the same shared cfg
    // as the latch — the eval engine's counts are the ones read back; the
    // fit/cal engines carry their own (never read, report-free).
    #[cfg(feature = "pick_latch")]
    if inp.route_census {
        default_cfg.route_latch_census = true;
    }
    #[cfg(feature = "nb_scope")]
    if let Some(sel) = &nb_selected {
        default_cfg.nb_scale = sel.selected_scale;
        default_cfg.nb_alpha = nb_lane::alpha_of(sel.selected_alpha);
        default_cfg.nb_noul_domain = sel.selected_noul_domain;
        default_cfg.nb_view = nb_lane::view_of(sel.selected_view);
    }
    #[cfg(not(feature = "nb_scope"))]
    let _ = &mut default_cfg;
    // ── Option-conditioned selection (issue 038 T7b): same slice, same
    // promotion bar, at the selected cap + head + nb posture; test read
    // once. Events filter to the corpus pool's texts (the selection cases
    // never score against their own text).
    #[cfg(feature = "option_cond")]
    let oc_selected =
        if inp.oc_select && spec.synthetic.is_none() && spec.corpus_cap_per_label != usize::MAX {
            // Eligibility: the suite must carry per-question gold events in its
            // pool at all (typed_decisions is the only one today). A suite
            // without them DECLINES the lever loudly — an error would abort
            // every other suite's lane on a whole-workspace run.
            if oc_events_for(inp.pool_rows, inp.train).is_empty() {
                eprintln!(
                    "    oc-select: DECLINED — the suite's train rows carry no per-question gold \
                 events to condition on (baseline posture holds, byte-identical)"
                );
                None
            } else {
                Some(oc_lane::build_oc_selection::<N>(
                    inp,
                    effective_cap,
                    selected_scale,
                    &default_cfg,
                    |pool| oc_events_for(inp.pool_rows, pool),
                )?)
            }
        } else {
            None
        };
    #[cfg(feature = "option_cond")]
    if let Some(sel) = &oc_selected {
        default_cfg.oc_scale = sel.selected_scale;
    }
    #[cfg(not(feature = "option_cond"))]
    let _ = inp.oc_select;
    // ── Ridge selection (issue 038 T7a): last posture axis (it rides the
    // selected cap/head/nb/oc), same slice, same promotion bar. SHORT
    // ladder — every candidate pays a full O(k³)-per-class fit.
    #[cfg(feature = "nb_ridge")]
    let ridge_selected = if inp.ridge_select
        && spec.synthetic.is_none()
        && spec.corpus_cap_per_label != usize::MAX
    {
        Some(ridge_lane::build_ridge_selection::<N>(
            inp,
            effective_cap,
            &default_cfg,
            |pool| oc_events_for(inp.pool_rows, pool),
        )?)
    } else {
        None
    };
    #[cfg(feature = "nb_ridge")]
    if let Some(sel) = &ridge_selected {
        default_cfg.ridge_scale = sel.selected_scale;
        default_cfg.ridge_lambda = sel.selected_lambda;
    }
    #[cfg(not(feature = "nb_ridge"))]
    let _ = inp.ridge_select;
    // ── Joint blend-genome selection (issue 038 T5): the LAST posture
    // axis — it seeds from the composed greedy posture above and refines
    // the scale coordinates TOGETHER on the same selection slice, closing
    // the greedy-order interaction gap the one-at-a-time ladders leave.
    // The walk end must clear the seed by the promotion bar or the
    // posture is HELD (default_cfg untouched → byte-identical final
    // build). Runs BEFORE the fused-gate fit so the fitted thresholds
    // reflect whatever posture the genome settled on.
    #[cfg(feature = "nb_scope")]
    let genome_selected =
        if inp.genome_select && spec.synthetic.is_none() && spec.corpus_cap_per_label != usize::MAX
        {
            let g = genome_lane::build_genome_selection::<N>(
                inp,
                effective_cap,
                &default_cfg,
                if inp.genome_accept_margin > 0.0 {
                    inp.genome_accept_margin
                } else {
                    HEAD_SELECT_MARGIN
                },
                #[cfg(feature = "option_cond")]
                |pool| oc_events_for(inp.pool_rows, pool),
                #[cfg(not(feature = "option_cond"))]
                (),
            )?;
            default_cfg.route_scale = g.selected.route_scale;
            default_cfg.head_scale = g.selected.head_scale;
            default_cfg.nb_scale = g.selected.nb_scale;
            default_cfg.nb_alpha = nb_lane::alpha_of(g.selected.nb_alpha);
            default_cfg.nb_view = nb_lane::view_of(g.selected.nb_view);
            #[cfg(feature = "option_cond")]
            {
                default_cfg.oc_scale = g.selected.oc_scale;
            }
            #[cfg(feature = "nb_ridge")]
            {
                default_cfg.ridge_scale = g.selected.ridge_scale;
            }
            Some(g)
        } else {
            None
        };
    #[cfg(not(feature = "nb_scope"))]
    let genome_selected: Option<genome_lane::GenomeSelection> = None;
    // The full-pool events (corpus pool = the complement of the cal front),
    // needed by EVERY build made at the selected posture (the threshold
    // probe here, the three run_modelless builds, the readout report and
    // the transductive pass). None when the lever never arms — every build
    // path stays the plain one.
    #[cfg(feature = "option_cond")]
    let oc_events_full: Option<Vec<crate::option_cond::OcEvent>> =
        (default_cfg.oc_scale > 0.0).then(|| oc_events_for(inp.pool_rows, inp.train));
    #[cfg(not(feature = "option_cond"))]
    let oc_events_full: Option<std::convert::Infallible> = None;
    let _ = &oc_events_full;

    // ── Fused-gate threshold fitting (the engine's own law: thresholds from
    // measured geometry, never magic numbers). The birth constants (0.35 /
    // 0.5) were measured on the birth corpus and do NOT transfer to these
    // suites — measured: with the defaults the distance gate abstains 100%
    // on several suites. Fit BOTH thresholds at the cal-slice 30th
    // percentile (the T1.6 arena posture, target abstain rate ρ = 30%):
    // 30% of in-corpus-distribution questions abstain, the rest pass. The
    // fitted values ride the result row.
    //
    // Issue 042 levers 1–2 (opt-in): lever 1 (`--gate-fit-selection`)
    // moves the observation surface to the STRATIFIED selection slice —
    // the same held-out instrument the cap/head/nb/genome selections
    // share — with the probe corpus excluding the fit docs (a fit case
    // never scores against its own text, so the observed confidence
    // geometry matches the test side's out-of-corpus rows; the cal-slice
    // fit is in-sample for the CALIBRATOR, which is fitted on that same
    // slice — Bench 061's misplacement hypothesis). Lever 2
    // (`--gate-distance-only`) pins the score threshold at 0.0 after the
    // fit: the fused gate degenerates to the corpus-distance half — the
    // axis that held ~31–32% test abstain in every measured posture while
    // the score axis read 90–99%.
    let gate_fit_slice = if let Some((cases, strs)) = inp.gate_fit_cases_override {
        // Plan 018's override: the thresholds fit on the caller's cases
        // (the val-held-out carve) with the corpus = train minus their
        // texts — the SAME anti-inclusion law as the stratified path. For
        // eval-split rows that is the full train pool: the exact corpus
        // the deployed gate scores test rows against, so the observed
        // distance geometry matches the test side.
        let excluded: HashSet<&str> = cases.iter().filter_map(|c| c.state.as_str()).collect();
        let pool: Vec<TrainDoc> = inp
            .train
            .iter()
            .filter(|d| !excluded.contains(d.text.as_str()))
            .cloned()
            .collect();
        eprintln!(
            "    gate-fit: OVERRIDE slice {} case(s); corpora pool {} → {} doc(s)",
            cases.len(),
            inp.train.len(),
            pool.len()
        );
        Some(SelSlice {
            cases: cases.to_vec(),
            state_strs: strs.to_vec(),
            pool,
        })
    } else if inp.gate_fit_selection
        && spec.synthetic.is_none()
        && spec.corpus_cap_per_label != usize::MAX
    {
        Some(selection_slice(inp, "gate-fit")?)
    } else {
        None
    };
    let (score_threshold, distance_threshold, threshold_recommendation, risk_target_fit) = {
        let fit_pool_storage: Vec<TrainDoc>;
        let (fit_cases, fit_state_strs, corpus_pool): (&[SuiteCase], &[String], &[TrainDoc]) =
            match &gate_fit_slice {
                Some(sel) => {
                    fit_pool_storage = sel.pool.clone();
                    (&sel.cases, &sel.state_strs, &fit_pool_storage)
                }
                // Issue 039 T2: `train` IS the corpus pool now (the
                // complement of the stratified cal front — cal rows
                // excluded by construction).
                None => (inp.cal_cases, inp.cal_state_strs, inp.train),
            };
        #[cfg(feature = "option_cond")]
        let (mut probe, _) = {
            // Lever 1 swaps the fit corpus, so the option-conditioned
            // event table is rebuilt for THAT pool (oc_events_full stays
            // the deployed builds' table over the full train pool).
            let sel_events: Option<Vec<crate::option_cond::OcEvent>> =
                match (&gate_fit_slice, oc_events_full.as_ref()) {
                    (Some(sel), Some(_)) => Some(oc_events_for(inp.pool_rows, &sel.pool)),
                    _ => None,
                };
            match sel_events.as_ref().or(oc_events_full.as_ref()) {
                Some(ev) => build_engine_oc_with::<N>(
                    spec.name,
                    corpus_pool,
                    inp.labels,
                    effective_cap,
                    default_cfg.clone(),
                    &[],
                    ev,
                )?,
                None => build_engine::<N>(
                    spec.name,
                    corpus_pool,
                    inp.labels,
                    effective_cap,
                    default_cfg.clone(),
                )?,
            }
        };
        #[cfg(not(feature = "option_cond"))]
        let (mut probe, _) = build_engine::<N>(
            spec.name,
            corpus_pool,
            inp.labels,
            effective_cap,
            default_cfg.clone(),
        )?;
        let mut sc: Scratch<EMBED_DIM> = Scratch::new();
        let max_fit_q = fit_cases
            .iter()
            .map(|c| c.questions.len())
            .max()
            .unwrap_or(1);
        sc.prepare(max_fit_q);
        // Labeled fit-slice observations for the threshold-recommendation
        // surface (Issue 009): score axis = the engine readout confidence,
        // distance axis = the corpus-distance gate's abstain confidence;
        // correct = the probe's own pick vs gold on the case's LAST
        // question (the eval_engine convention, incl. the Noul [no, yes]
        // wire flip). The percentile posture selects on score only — the
        // label feeds the accuracy DISCLOSURE, never the threshold, so
        // the T2 migration stays byte-identical.
        let mut score_obs: Vec<GateObservation> = Vec::new();
        let mut distance_obs: Vec<GateObservation> = Vec::new();
        // Issue 122 T2: the per-case (id, last-question-index) join keys for
        // the δ-target fit — filled alongside `score_obs` (one entry per
        // case), consumed only when `esc_delta_fit` arms.
        let mut fit_case_keys: Vec<(String, usize)> = Vec::new();
        // Issue 056 direction 0: per-question (readout conf, correct) pairs
        // over the SAME fit slice the probe solves — in the default posture
        // these are byte-identical to the deployed calibrator's `cal_pairs`
        // (same build, same requests), so the lever below reconstructs the
        // EXACT deployed fit.
        let mut fit_pairs: Vec<(f32, bool)> = Vec::new();
        for (ci, case) in fit_cases.iter().enumerate() {
            let req = engine_request(case, &fit_state_strs[ci])?;
            probe
                .solve_into(&req, &mut sc)
                .map_err(|e| format!("cal probe ({}, case {ci}): {e}", case.id))?;
            for (qi, slot) in sc.slots.iter().enumerate() {
                let pick = match case.questions.get(qi).map(|q| q.kind) {
                    // Engine internal noul order is [yes, no]; gold uses
                    // the wire [no, yes] convention (eval_engine's flip).
                    Some(QKind::Noul) => (1 - slot.pick) as usize,
                    _ => slot.pick as usize,
                };
                let correct = case.gold.get(qi).is_some_and(|g| g.idx == pick);
                fit_pairs.push((slot.confidence, correct));
            }
            // The gate q survives only for the LAST question of a solve —
            // sample the last slot per case (n = #cal cases, enough for a
            // quantile at every suite's cal_cap).
            if let (Some(slot), Some(dom)) = (sc.slots.last(), sc.domains.last()) {
                fit_case_keys.push((case.id.clone(), case.questions.len().saturating_sub(1)));
                let pick = match case.questions.last().map(|q| q.kind) {
                    // Engine internal noul order is [yes, no]; gold uses
                    // the wire [no, yes] convention (eval_engine's flip).
                    Some(QKind::Noul) => (1 - slot.pick) as usize,
                    _ => slot.pick as usize,
                };
                let correct = case.gold.last().is_some_and(|g| g.idx == pick);
                score_obs.push(GateObservation {
                    score: slot.confidence,
                    correct,
                });
                distance_obs.push(GateObservation {
                    score: probe.gate(*dom).abstain_confidence(&sc.q),
                    correct,
                });
            }
        }
        // Issue 056 direction 0 (`--gate-fit-calibrated`): fit the score
        // axis threshold on the CALIBRATED scale the deployed gate applies.
        // The probe's own per-question pairs reconstruct the deployed
        // calibrator exactly (same evidence window, same capacity /
        // min-obs), so the ρ=30 percentile reads the same scale `solve`
        // compares against — closing the fit-on-raw / apply-on-calibrated
        // mismatch that calibration saturation turned into 90–99% abstain
        // (saturate-at-0 suites) or a disarmed score axis (saturate-at-1,
        // banking77). Honest limit: on a SATURATED fit the calibrated
        // scale carries no information, so the threshold degenerates with
        // it — this lever makes the gate HONEST, the substrate saturation
        // guard (Issue 056 repair 2) restores the information.
        if inp.gate_fit_calibrated {
            let mut cal = katgpt_core::sigmoid_calibration::SigmoidGateCalibrator::new(
                default_cfg.cal_capacity,
                default_cfg.cal_min_obs,
            );
            for (c, ok) in &fit_pairs {
                cal.observe(*c, *ok);
            }
            cal.refit();
            for obs in &mut score_obs {
                obs.score = cal.apply(obs.score);
            }
        }
        // Issue 122 T2 (`--esc-delta-fit`): the δ-target fit. The join is by
        // case id + question index against the capture's triples; the label
        // is `δ > 0` (δ = think_correct − cheap_correct; the tie folds into
        // the negative side). The join covers EVERY case of the fit slice —
        // a miss refuses loud (partial labels would train a biased gate).
        if let Some(path) = &inp.esc_delta_fit {
            let mut labels: std::collections::HashMap<String, bool> =
                std::collections::HashMap::new();
            let file = std::fs::File::open(path)
                .map_err(|e| format!("esc-delta-fit: cannot open {}: {e}", path.display()))?;
            for (li, line) in std::io::BufReader::new(file).lines().enumerate() {
                let line = line.map_err(|e| format!("esc-delta-fit: read {li}: {e}"))?;
                let v: serde_json::Value = serde_json::from_str(&line)
                    .map_err(|e| format!("esc-delta-fit: parse line {li}: {e}"))?;
                let id = v
                    .get("id")
                    .and_then(|x| x.as_str())
                    .ok_or_else(|| format!("esc-delta-fit: line {li} lacks id"))?
                    .to_string();
                let cheap = v
                    .get("cheap_pick")
                    .and_then(|x| x.as_u64())
                    .ok_or_else(|| format!("esc-delta-fit: line {li} lacks cheap_pick"))?
                    as usize;
                let gold = v
                    .get("gold")
                    .and_then(|x| x.as_u64())
                    .ok_or_else(|| format!("esc-delta-fit: line {li} lacks gold"))?
                    as usize;
                let think = v
                    .get("think_pick")
                    .ok_or_else(|| format!("esc-delta-fit: line {li} lacks think_pick"))?;
                let t = if think.is_null() {
                    return Err(format!(
                        "esc-delta-fit: line {li} ({id}) carries no think pick — \
                         the δ label is undefined; refuse"
                    ));
                } else {
                    think.as_u64().ok_or_else(|| {
                        format!("esc-delta-fit: line {li} think_pick not an integer")
                    })? as usize
                };
                // One δ row per capture id (the Bench-195 file holds 200
                // rows over 200 unique cal ids — single-question cases). The
                // capture ids are cal-namespaced (`<suite>:cal:<pos>`); the
                // fit slice's case ids are the dataset's positional ids
                // (`<suite>:<pos>`), so the JOIN KEY strips the `:cal:`
                // segment — never a lossy prefix cut, the exact namespaced
                // spelling is consumed. A duplicated JOIN KEY means a
                // multi-question capture this join does not understand —
                // refuse, never guess.
                let cal_seg = ":cal:";
                let join_key = match id.rfind(cal_seg) {
                    // `<suite>:cal:<pos>` -> key `<suite>:<pos>`; rfind takes
                    // the LAST `:cal:` so a suite name carrying the segment
                    // cannot fool the cut.
                    Some(pos) => {
                        // the colon at `pos` is the positional id's own — the
                        // key keeps it (`massive_intent_en:0`).
                        format!("{}:{}", &id[..pos], &id[pos + cal_seg.len()..])
                    }
                    _ => {
                        return Err(format!(
                            "esc-delta-fit: capture id {id} is not cal-namespaced                              (`<suite>:cal:<pos>`) - the join law requires the                              capture's own spelling; refuse"
                        ));
                    }
                };
                if labels
                    .insert(join_key, (t == gold) as i8 - (cheap == gold) as i8 > 0)
                    .is_some()
                {
                    return Err(format!(
                        "esc-delta-fit: duplicate capture id {id} — the per-id \
                         join only understands single-question captures; refuse"
                    ));
                }
            }
            let mut matched = 0usize;
            for (obs, (id, _qi)) in score_obs.iter_mut().zip(fit_case_keys.iter()) {
                match labels.get(id) {
                    Some(lab) => {
                        obs.correct = *lab;
                        matched += 1;
                    }
                    None => {
                        return Err(format!(
                            "esc-delta-fit: fit-slice case {id} has no δ label in \
                             the capture — partial labels refuse"
                        ));
                    }
                }
            }
            eprintln!(
                "    esc-delta-fit: relabeled {matched} observation(s) from {}",
                path.display()
            );
        }
        // The T1.6 arena posture through the engine surface (Issue 009
        // T2): both axes at ρ = 30%. Thin support falls back to the birth
        // constants — THIN_SUPPORT_FLOOR == 16 IS the old
        // `confs.len() < 16` arm, so the fallback semantics are
        // identical, and the percentile law itself is pinned bit-identical
        // to the runner's old `quantile` by the migration gate.
        // Issue 044 lane: the caller-choosable rate target (`gate_rho`) —
        // `None` keeps this exact shipped posture.
        let gate_rho = inp.gate_rho.unwrap_or(0.30);
        let rec = recommend_fused_gate(
            &score_obs,
            &distance_obs,
            Posture::Percentile { rho: gate_rho },
        );
        // Issue 112 T4 (report-only, opt-in): the certified-abstention fit
        // over the SAME score_obs the percentile fit read — the certificate
        // and the shipped gate share one observation surface. `None` when
        // the lever is off or the support is thin (the engine's null rule;
        // the report row discloses which).
        let rt_fit = inp
            .gate_risk_target
            .and_then(|alpha| risk_target_fit(&score_obs, alpha, RISK_TARGET_DELTA));
        let (score_threshold, distance_threshold) =
            resolve_gate_thresholds(&rec, &default_cfg, inp.gate_distance_only);
        (score_threshold, distance_threshold, rec, rt_fit)
    };

    Ok(FittedPosture {
        effective_cap,
        selection,
        head_selected,
        nb_selected,
        #[cfg(feature = "option_cond")]
        oc_selected,
        #[cfg(feature = "nb_ridge")]
        ridge_selected,
        genome_selected,
        default_cfg,
        score_threshold,
        distance_threshold,
        threshold_recommendation,
        risk_target_fit,
    })
}

#[allow(clippy::too_many_lines)]
fn run_modelless<const N: usize>(
    inp: &ModellessInput<'_>,
) -> Result<(LaneResult, super::cascade::ModellessQuestions), String> {
    let spec = inp.spec;
    let suite = inp.suite;
    let train = inp.train;
    let state_strs = inp.state_strs;
    let cal_cases = inp.cal_cases;
    let cal_state_strs = inp.cal_state_strs;
    let labels = inp.labels;
    let want_by_type = inp.want_by_type;
    let t_start = Instant::now();

    let FittedPosture {
        effective_cap,
        selection,
        head_selected,
        nb_selected,
        #[cfg(feature = "option_cond")]
        oc_selected,
        #[cfg(feature = "nb_ridge")]
        ridge_selected,
        genome_selected,
        default_cfg,
        score_threshold,
        distance_threshold,
        threshold_recommendation,
        risk_target_fit: rt_fit_state,
    } = fit_posture_inner::<N>(inp)?;

    // The event-aware build path (issue 038 T7b): when the lever armed,
    // every engine built from here on (readout report included) carries the
    // (qid, option) tables. None → the plain path, byte-identical.
    #[cfg(feature = "option_cond")]
    let oc_events_full: Option<Vec<crate::option_cond::OcEvent>> =
        (default_cfg.oc_scale > 0.0).then(|| oc_events_for(inp.pool_rows, train));
    #[cfg(not(feature = "option_cond"))]
    let oc_events_full: Option<std::convert::Infallible> = None;

    // ── Confidence-readout CANDIDATE report (Issue 039 T4, REPORT-ONLY —
    // the arming lever was DEMOTED at Bench 052: on the wide suites it
    // targets, Dispatch IS max_prob and inv_entropy measured worse; where a
    // candidate won on cal, arming it overfit and regressed emotion's test
    // G1). The wide-label G1 failures were closed by T2's stratified cal
    // slice. The table is recorded for instrumentation; the shipped
    // Dispatch law runs everywhere. (Report-only and pure: it runs after
    // the fused-gate fit now that the posture prologue is shared with the
    // seat — no shared state, identical outputs.)
    let readout_report = if cal_cases.is_empty() {
        None
    } else {
        readout_report_on_cal::<N>(
            spec.name,
            cal_cases,
            cal_state_strs,
            train,
            labels,
            effective_cap,
            &default_cfg,
            #[cfg(feature = "option_cond")]
            oc_events_full.as_deref(),
            #[cfg(not(feature = "option_cond"))]
            (),
        )?
    };
    let cfg = EngineConfig {
        score_threshold,
        distance_threshold,
        ..default_cfg
    };

    // The event-aware build path (issue 038 T7b): when the lever armed,
    // every engine built from here on carries the (qid, option) tables.
    // None → the plain path, byte-identical.
    let corpus_pool: &[TrainDoc] = train;
    let build_at_posture =
        |cfg: EngineConfig| -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String> {
            #[cfg(feature = "option_cond")]
            if let Some(ev) = oc_events_full.as_ref() {
                return build_engine_oc_with::<N>(
                    spec.name,
                    corpus_pool,
                    labels,
                    effective_cap,
                    cfg,
                    &[],
                    ev,
                );
            }
            #[cfg(not(feature = "option_cond"))]
            let _ = &oc_events_full;
            build_engine::<N>(spec.name, corpus_pool, labels, effective_cap, cfg)
        };

    // Corpus corpora: eval-cap docs per label, from the SAME pool the
    // thresholds were fitted on (the complement of the stratified cal
    // front — cal rows excluded by construction, Issue 039 T2).
    let (mut raw_engine, corpus_fallbacks) = build_at_posture(cfg.clone())?;
    if !corpus_fallbacks.is_empty() {
        eprintln!(
            "  [issue-039 corpus guard] {}: {} option label(s) with NO train docs in the \
             corpus pool → self-doc fallback (scores nearly uninformative for them): {}",
            spec.name,
            corpus_fallbacks.len(),
            corpus_fallbacks.join(", ")
        );
    }

    // Calibration pairs from a RAW (uncalibrated) engine over the cal slice.
    let (mut cal_engine, _) = build_at_posture(cfg.clone())?;
    let cal_cases: Vec<SuiteCase> = if cal_cases.is_empty() {
        Vec::new()
    } else {
        cal_cases.to_vec()
    };
    let (cal_eval, _) = if cal_cases.is_empty() {
        // Synthetic suites carry their own cal slice; empty here means no
        // cal.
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
        eval_engine(&mut cal_engine, &cal_cases, cal_state_strs, false)?
    };
    let mut cal_pairs: Vec<CalibrationPair> = Vec::new();
    for (ci, case) in cal_cases.iter().enumerate() {
        for (qi, _q) in case.questions.iter().enumerate() {
            cal_pairs.push(CalibrationPair {
                conf: cal_eval.confs[ci][qi],
                correct: cal_eval.picks[ci][qi] == case.gold[qi].idx,
            });
        }
    }
    // Issue 056 repair 2/3 instrument: dump the EXACT cal-window pairs the
    // deployed calibrator fit on (the `RIIR_DEBUG_CAL_RANK` precedent —
    // stderr, opt-in, never a metric). These are the bytes the katgpt-rs
    // saturation-guard fixtures replay (reflex Issue 056 → katgpt-rs
    // Issue 909): same pairs → same FIFO window → same fitted params.
    if std::env::var_os("RIIR_DEBUG_CAL_WINDOW").is_some() {
        eprintln!("[cal-window] {} n={}", spec.name, cal_pairs.len());
        for p in &cal_pairs {
            eprintln!("[cal-window] {:e} {}", p.conf, u8::from(p.correct));
        }
    }

    // RAW eval over the test cases (uncalibrated readout + raw abstain).
    let (raw_eval, lat) = eval_engine(&mut raw_engine, &suite.cases, state_strs, true)?;

    // Issue 116 (`--route-census`, measurement-only): snapshot the seat's
    // flip census over THIS eval stream right after it ran — before any
    // later lever re-drives the engine (the pool levers below reuse it).
    // The ≤10 determinism reruns are inside the count; the picks number
    // discloses them.
    #[cfg(feature = "pick_latch")]
    let route_census_snap = raw_engine.route_flip_census();
    #[cfg(feature = "pick_latch")]
    if let Some(c) = route_census_snap {
        eprintln!(
            "  route-census: {} picks={} changes={} disagreements={} latch={}",
            spec.name,
            c.picks(),
            c.changes(),
            c.disagreements(),
            if inp.pick_latch.is_some() {
                "armed"
            } else {
                "bare"
            },
        );
    }

    // CALIBRATED engine: fit on the cal pairs, then re-eval the test cases.
    // (The calibrator window config is read here — `cfg` moves into
    // `build_at_posture` — so the nli G1 posture can reuse the SAME
    // calibrator family below.)
    let (nli_cal_capacity, nli_cal_min_obs) = (cfg.cal_capacity, cfg.cal_min_obs);
    let fitted_cfg_for_transductive = cfg.clone();
    let (mut fitted, _) = build_at_posture(cfg)?;
    let mut moved = false;
    for p in &cal_pairs {
        moved |= fitted.observe(p.conf as f32, p.correct);
    }
    let (cal_eval_test, _) = eval_engine(&mut fitted, &suite.cases, state_strs, false)?;

    // Issue 042 lever 3: the worthiness probe's modelless half — the SAME
    // calibrated gate over the suite's CAL slice (the deployed abstain rule
    // measured in-distribution on the selection slice; never a test read).
    // None when the lever is off or the suite has no cal slice — the probe
    // then reports unprobed and the pre-lever behavior (armed) holds.
    let cal_gate = if inp.cascade_worthiness && !cal_cases.is_empty() {
        let (cal_fitted_eval, _) = eval_engine(&mut fitted, &cal_cases, cal_state_strs, false)?;
        Some(super::cascade::CalGateRecords {
            picks: cal_fitted_eval.picks,
            abstained: cal_fitted_eval.abstained,
            distance: cal_fitted_eval.distances,
        })
    } else {
        None
    };

    // Issue 112 T4 (report-only, opt-in): realize the certified cutoff on
    // the TEST half. The pairs follow the fit's scale — the calibrated
    // engine's eval when the gate-fit is on the calibrated scale (the
    // default), the raw engine's eval at the `--no-gate-fit-calibrated`
    // measurement posture — and the SAME per-case convention the cal-side
    // `score_obs` used (last slot per case, noul wire flip). A lever-off
    // run computes nothing here (byte-identical, T5's emission law).
    let risk_target_record = if let Some(alpha) = inp.gate_risk_target {
        let eval = if inp.gate_fit_calibrated {
            &cal_eval_test
        } else {
            &raw_eval
        };
        Some(risk_target::suite_record(
            spec.name,
            alpha,
            rt_fit_state,
            &eval.picks,
            &eval.confs,
            &suite.cases,
        ))
    } else {
        None
    };

    // Issue 072 (`--dump-items`): the per-item outcome records — the same
    // walk the metrics read, materialized once here so the CLI can persist
    // them without re-running anything. Join key: (case_id, q_idx).
    let items = {
        let mut out = Vec::with_capacity(raw_eval.n_questions());
        for (ci, case) in suite.cases.iter().enumerate() {
            for (qi, q) in case.questions.iter().enumerate() {
                let cause_cal = cal_eval_test.causes[ci][qi];
                out.push(super::item_dump::ItemOutcome {
                    lane: "modelless",
                    model: "modelless".to_string(),
                    case_id: case.id.clone(),
                    case_idx: ci,
                    q_idx: qi,
                    kind: q.kind.as_str().to_string(),
                    gold: case.gold[qi].idx,
                    pick: raw_eval.picks[ci][qi],
                    ok: raw_eval.picks[ci][qi] == case.gold[qi].idx,
                    conf: raw_eval.confs[ci][qi],
                    conf_cal: Some(cal_eval_test.confs[ci][qi]),
                    abstain_raw: Some(raw_eval.abstained[ci][qi]),
                    abstain_cal: Some(cal_eval_test.abstained[ci][qi]),
                    cause_cal: cause_cal
                        .abstained()
                        .then(|| cause_cal.as_str().to_string()),
                });
            }
        }
        out
    };

    // Issue 038 T4′: the cascade lane composes THIS lane's answers with the
    // escalator's — the forced picks that define `hard` above plus the
    // calibrated gate's abstain flags (the shipped posture). Cheap clones
    // (label indices + bools), produced unconditionally so the lane's own
    // surface never depends on the consumer's flag.
    let modelless_questions = super::cascade::ModellessQuestions {
        picks: raw_eval.picks.clone(),
        abstained: cal_eval_test.abstained.clone(),
        cal_gate,
    };

    // ── metrics assembly (label space; noul [no, yes]) ──
    let forced = raw_eval.forced_rows(&suite.cases);
    let hard = hard_metrics(&forced);
    // Plan 011 §B3: the JDI reference columns from the same forced rows.
    let jdi_chance = chance_majority(&forced.iter().map(|(g, _)| *g).collect::<Vec<usize>>());
    let jdi_skill = chance_corrected_skill(hard.accuracy, jdi_chance);
    // Issue 114 T11: the case-exact scorer, on the arm-list suites only.
    let case_exact = case_exact_of(spec.name, &forced, &suite.cases);
    // Issue 114 T13: the multilabel scorer, on the arm-list suites only.
    let multilabel = multilabel_f1_of(spec.name, &forced, &suite.cases);
    // Issue 114 R4a queue #7: the chess-move tie-law scorer, on the
    // arm-list suites only.
    let chess_move = chess_move_of(spec.name, &forced, &suite.cases);
    // Issue 132 Item A: the ordinal arena metrics (KS_sim + per-case
    // Spearman), on the ordinal arm-list suites only — the same one-home
    // law; the laya assembly reads the identical scorer.
    let ordinal = super::ordinal::ordinal_of(spec.name, &forced);
    // Issue 024 T3: the same walk restricted to the unflagged cases. None
    // (feature off / out of scope) stays an absence in results.json.
    let acc_deleaked = inp.leak_flags.and_then(|keep| {
        let per_case: Vec<usize> = suite.cases.iter().map(|c| c.questions.len()).collect();
        subset_accuracy(&forced, keep, &per_case)
    });
    let readout_pairs_raw = raw_eval.readout_pairs(&suite.cases);
    let readout_pairs_cal = cal_eval_test.readout_pairs(&suite.cases);
    let readout_ece_raw = ece_of(&readout_pairs_raw);
    let readout_ece_cal = ece_of(&readout_pairs_cal);
    // Issue 073 T4 field: the Brier twin of the readout ECE, on the same
    // calibrated pairs (report-only — the calibration axis beside the
    // G1/ECE one).
    let readout_brier_cal = brier_of(&readout_pairs_cal);
    let raw_abstain = raw_eval.selective(&suite.cases);
    let calibrated_abstain = cal_eval_test.selective(&suite.cases);

    // The conformal-naive floor: split-conformal recalibration of the raw
    // readout confidences (G1's Report-the-Floor comparison).
    let test_confs: Vec<f64> = readout_pairs_raw.iter().map(|(c, _)| *c).collect();
    let floored: Vec<f64> = conformal_naive_floor(&cal_pairs, &test_confs);
    let floor_pairs: Vec<(f64, bool)> = floored
        .into_iter()
        .zip(readout_pairs_raw.iter().map(|(_, ok)| *ok))
        .collect();
    let floor_ece = ece_of(&floor_pairs);

    // The verdict is derived in metrics (pure, known-answer-tested): the
    // calibrator-never-fitted state is NO CLAIM — the meta's
    // calibration_protocol line has promised exactly that since the lane
    // landed; this makes the code keep the promise.
    let (g1_pass, g1_verdict) = g1_verdict_of(
        moved,
        cal_pairs.len(),
        readout_ece_cal,
        readout_ece_raw,
        floor_ece,
    );

    // Optional per-type + soft/score metrics.
    let mut by_question_type: Option<BTreeMap<String, HardMetrics>> = None;
    let mut soft_acc: Option<f64> = None;
    let mut brier_soft: Option<f64> = None;
    let mut score_mae: Option<f64> = None;
    let mut within_1: Option<f64> = None;

    if want_by_type {
        let mut buckets: BTreeMap<String, Vec<(usize, Vec<f64>)>> = BTreeMap::new();
        let mut soft_sum = 0.0f64;
        let mut soft_n = 0usize;
        let mut mae_sum = 0.0f64;
        let mut w1_sum = 0.0f64;
        let mut score_n = 0usize;
        for (ci, case) in suite.cases.iter().enumerate() {
            for (qi, q) in case.questions.iter().enumerate() {
                let g = Gold {
                    idx: case.gold[qi].idx,
                    soft: &case.gold[qi].soft,
                    score: case.gold[qi].gold_score,
                };
                let probs = &raw_eval.probs[ci][qi];
                buckets
                    .entry(q.kind.as_str().to_string())
                    .or_default()
                    .push((g.idx, probs.clone()));
                if let Some(sm) = soft_metrics(probs, g.soft) {
                    soft_sum += sm.soft_acc;
                    soft_n += 1;
                }
                if let Some(gs) = g.score {
                    let sm = score_metrics(probs, gs);
                    mae_sum += sm.mae;
                    w1_sum += sm.within_1;
                    score_n += 1;
                }
            }
        }
        by_question_type = Some(
            buckets
                .into_iter()
                .map(|(k, rows)| (k, hard_metrics(&rows)))
                .collect(),
        );
        if soft_n > 0 {
            soft_acc = Some(soft_sum / soft_n as f64);
        }
        if score_n > 0 {
            score_mae = Some(mae_sum / score_n as f64);
            within_1 = Some(w1_sum / score_n as f64);
        }
    } else {
        // sst5: score metrics over its single score question per case.
        let mut mae_sum = 0.0f64;
        let mut w1_sum = 0.0f64;
        let mut score_n = 0usize;
        for (ci, case) in suite.cases.iter().enumerate() {
            for (qi, q) in case.questions.iter().enumerate() {
                if q.kind == QKind::Score
                    && let Some(gs) = case.gold[qi].gold_score
                {
                    let sm = score_metrics(&raw_eval.probs[ci][qi], gs);
                    mae_sum += sm.mae;
                    w1_sum += sm.within_1;
                    score_n += 1;
                }
            }
        }
        if score_n > 0 {
            score_mae = Some(mae_sum / score_n as f64);
            within_1 = Some(w1_sum / score_n as f64);
        }
    }

    // Brier soft for typed_decisions: mean of per-question brier_soft.
    if spec.name == "typed_decisions" {
        let mut bsum = 0.0f64;
        let mut bn = 0usize;
        for (ci, case) in suite.cases.iter().enumerate() {
            for (qi, _q) in case.questions.iter().enumerate() {
                if let Some(sm) = soft_metrics(&raw_eval.probs[ci][qi], &case.gold[qi].soft) {
                    bsum += sm.brier_soft;
                    bn += 1;
                }
            }
        }
        if bn > 0 {
            brier_soft = Some(bsum / bn as f64);
        }
        if soft_acc.is_none() {
            let (mut s, mut n) = (0.0f64, 0usize);
            for (ci, case) in suite.cases.iter().enumerate() {
                for (qi, _q) in case.questions.iter().enumerate() {
                    if let Some(sm) = soft_metrics(&raw_eval.probs[ci][qi], &case.gold[qi].soft) {
                        s += sm.soft_acc;
                        n += 1;
                    }
                }
            }
            if n > 0 {
                soft_acc = Some(s / n as f64);
            }
        }
    }

    // ── The transductive column (issue 038): after the honest test read,
    // from the honest RAW eval's own forced picks — never gold.
    let transductive = nb_lane::transductive_pass::<N>(
        inp,
        &raw_eval,
        hard.accuracy,
        &fitted_cfg_for_transductive,
        corpus_pool,
        effective_cap,
        #[cfg(feature = "option_cond")]
        oc_events_full.as_deref(),
        #[cfg(not(feature = "option_cond"))]
        (),
    )?;

    // Issue 121 — the BM25 lexical floor pass (report-only; `--bm25-floor`).
    // Here, AFTER the selection levers resolved (the A-pre comparators ride
    // their rows) and BEFORE the LaneResult literal consumes the selection
    // values by move. The ridge comparator exists only behind nb_ridge.
    // The engine's FORCED rows ride in for the A2 verdict (the paired
    // read joins them with the floor's rows — same cases, same order).
    let bm25_floor = if inp.bm25_floor {
        #[cfg(feature = "nb_ridge")]
        let floor =
            bm25_lane::bm25_floor_pass(inp, &forced, nb_selected.as_ref(), ridge_selected.as_ref());
        #[cfg(not(feature = "nb_ridge"))]
        let floor = bm25_lane::bm25_floor_pass(inp, &forced, nb_selected.as_ref(), ());
        Some(floor?)
    } else {
        None
    };

    let cap_source = if selection.is_some() {
        "cal-slice selection (stratified slice; corpora exclude the selection docs)"
    } else if spec.synthetic.is_some() || spec.corpus_cap_per_label == usize::MAX {
        "registry (selection n/a: self-corpora)"
    } else {
        inp.cap_source_base
    };

    // Plan 015 (`--derived-ab`): the derived lane's paired A/B — report-
    // only, over the SAME frozen test read the row publishes. The nb/
    // ridge postures are captured HERE, before the LaneResult literal
    // consumes the selections by move; the pass itself re-audits the
    // recipe (T5), runs the relabel echo gate (T4a, cal-only, BEFORE the
    // test read), reads once, and stamps the durable ledger.
    let derived_record = match inp.derived {
        Some(ref arm) => {
            let nb_posture = nb_selected.as_ref().map(|s| derived_lane::NbPosture {
                scale: s.selected_scale,
                alpha: s.selected_alpha,
                noul_domain: s.selected_noul_domain,
                view: s.selected_view,
            });
            let ridge_scale = ridge_selected.as_ref().map(|s| s.selected_scale);
            let build = |dcfg: EngineConfig| build_at_posture(dcfg);
            Some(derived_lane::derived_ab_pass(
                arm,
                spec.name,
                &build,
                &fitted_cfg_for_transductive,
                nb_posture,
                ridge_scale,
                &suite.cases,
                state_strs,
                &cal_cases,
                cal_state_strs,
                labels,
                &raw_eval,
                &cal_eval,
            )?)
        }
        None => None,
    };

    // Issue 146: the suffix-correction arm — post-hoc on the SAME eval
    // surfaces the derived seat consumed (raw test, raw cal, the
    // calibrated-gate test eval). One frozen test read under the suffix
    // ledger; the engine is untouched.
    let suffix_record = match inp.suffix.as_ref() {
        Some(arm) => Some(suffix_correction::suffix_pass(
            arm,
            spec.name,
            &suite.cases,
            &cal_cases,
            &raw_eval,
            &cal_eval,
            &cal_eval_test,
        )?),
        None => None,
    };
    // capped drafter docs + the count-table sets when the final posture
    // arms them (`fitted_cfg_for_transductive` is the same cfg every
    // `build_at_posture` call ran; the timed engines carry no extra_nb).
    // ⚠ coupling, not proof: this RE-DERIVES the docs the engines consume
    // (same inputs, deterministic construction — identical today). The
    // guard is the extraction: `specs_from_pool` itself calls
    // [`per_label_corpus_docs`], so an engine-call-site change (a
    // different cap or a non-empty extra_nb) cannot compile without
    // touching this site — but a future divergence here would make the
    // digest describe a corpus that was never timed (verdict round 2's
    // note; the fix then is passing one `drafter_docs` to BOTH sides).
    let corpus_digest = {
        let (drafter_docs, _) = per_label_corpus_docs(train, labels, effective_cap);
        let nb_sets = nb_sets_for(
            f64::from(fitted_cfg_for_transductive.nb_scale),
            train,
            labels,
            &[],
        );
        corpus_digest(spec.name, labels, &drafter_docs, nb_sets.as_deref())
    };
    Ok((
        LaneResult {
            lane: "modelless",
            model: "modelless".to_string(),
            hard,
            readout_ece: Some(readout_ece_cal),
            // Issue 073 T4 field, modelless lane: the readout Brier twin of
            // readout_ece — computed on the same calibrated readout pairs the
            // G1 tail reads. Report-only; never a gate.
            readout_brier: Some(readout_brier_cal),
            raw_abstain: Some(raw_abstain),
            calibrated_abstain: Some(calibrated_abstain),
            // Issue 060: the CALIBRATED gate's causes — the why behind the
            // published abstain rate (the raw engine's own gate runs un-fitted
            // thresholds; its causes are not the published story).
            abstain_causes: Some(cal_eval_test.abstain_causes()),
            readout_ece_raw: Some(readout_ece_raw),
            readout_ece_calibrated: Some(readout_ece_cal),
            floor_ece: Some(floor_ece),
            g1_pass,
            g1_verdict: Some(g1_verdict),
            drex_conf_readout: None,
            by_question_type,
            soft_acc,
            brier_soft,
            score_mae,
            within_1,
            ordinal,
            latency_p50_ms: lat.p50_ms,
            latency_p99_ms: lat.p99_ms,
            latency_tail_support: lat.tail_support,
            acc_deleaked,
            jdi_chance: Some(jdi_chance),
            jdi_skill: Some(jdi_skill),
            case_exact,
            multilabel,
            chess_move,
            readout_report,
            corpus_fallbacks,
            latency_extremes: lat.extremes,
            determinism_ok: lat.determinism_ok,
            determinism_n: lat.determinism_n,
            seconds: t_start.elapsed().as_secs_f64(),
            n_cases: suite.cases.len(),
            n_questions: raw_eval.n_questions(),
            score_threshold,
            distance_threshold,
            threshold_recommendation: Some(threshold_recommendation),
            risk_target: risk_target_record,
            #[cfg(feature = "pick_latch")]
            route_census: route_census_snap.map(|c| RouteCensusRow {
                picks: c.picks(),
                changes: c.changes(),
                disagreements: c.disagreements(),
                latch_armed: inp.pick_latch.is_some(),
            }),
            corpus_cap: Some(CorpusCapInfo {
                effective: effective_cap,
                source: cap_source.to_string(),
                selection: selection.map(|s| s.rows),
            }),
            corpus_digest: Some(corpus_digest),
            head_selection: head_selected,
            nb_selection: nb_selected,
            #[cfg(feature = "option_cond")]
            oc_selection: oc_selected,
            #[cfg(feature = "nb_ridge")]
            ridge_selection: ridge_selected,
            genome_selection: genome_selected,
            transductive,
            bm25_floor,
            confusion: Some(confusion_rows(&raw_eval, &suite.cases, CONFUSION_TOP)),
            items,
            pair_head_ab: if inp.pair_head_ab {
                let (top2_ab, pred_ab) = pair_head_ab_pass(
                    &raw_eval,
                    suite,
                    state_strs,
                    &cal_eval,
                    &cal_cases,
                    train,
                    labels,
                    effective_cap,
                    &crate::embed::Embedder,
                )?;
                Some((top2_ab, pred_ab))
            } else {
                None
            },
            nli_feature_ab: if inp.nli_feature_ab {
                nli_lane::nli_feature_ab_pass(
                    &raw_eval,
                    suite,
                    &cal_eval,
                    &cal_cases,
                    Some(nli_lane::G1Inputs {
                        engine_calibrated_test_ece: readout_ece_cal,
                        conformal_floor_test: floor_ece,
                        cal_capacity: nli_cal_capacity,
                        cal_min_obs: nli_cal_min_obs,
                    }),
                )?
            } else {
                None
            },
            nli_m1: if inp.nli_m1 {
                // Issue 047 M1: the fit pool (cal front + corpus-excluded
                // train rest, premise-guarded) is built at the lane's own
                // corpus law, then read by BOTH deployed engines — the pass
                // itself never touches an engine.
                let (pool_cases, n_premise_excluded) =
                    nli_m1::build_pool_cases(&cal_cases, inp.pool_rows, effective_cap)?;
                let pool_state_strs: Vec<String> = pool_cases
                    .iter()
                    .map(|c| serialize_state(&c.state))
                    .collect();
                let (pool_raw, _) =
                    eval_engine(&mut raw_engine, &pool_cases, &pool_state_strs, false)?;
                let (pool_fitted, _) =
                    eval_engine(&mut fitted, &pool_cases, &pool_state_strs, false)?;
                nli_m1::nli_m1_pass(&nli_m1::M1Inputs {
                    spec_name: spec.name,
                    suite,
                    raw_eval: &raw_eval,
                    cal_eval_test: &cal_eval_test,
                    floor_pairs: &floor_pairs,
                    floor_ece,
                    pool_cases: &pool_cases,
                    pool_raw: &pool_raw,
                    pool_fitted: &pool_fitted,
                    n_premise_excluded,
                    cal_capacity: nli_cal_capacity,
                    cal_min_obs: nli_cal_min_obs,
                })?
            } else {
                None
            },
            #[cfg(feature = "mc_ensemble")]
            mc_ab: if let Some(mcc) = inp.mc_ab {
                Some(super::mc_ab::mc_ab_pass(
                    &mut fitted,
                    suite,
                    state_strs,
                    &cal_cases,
                    cal_state_strs,
                    super::mc_ab::McBaseline {
                        confs_calibrated: &cal_eval_test.confs,
                        confs_raw: &raw_eval.confs,
                        picks: &raw_eval.picks,
                    },
                    mcc,
                )?)
            } else {
                None
            },
            // Issue 066 (`--density-gate`): the density half's paired A/B —
            // report-only, over the SAME frozen test read the row publishes
            // (the shipped arm IS this row's calibrated gate; the density arm
            // rebuilds at the same posture + knob, calibrator re-fit on the
            // same cal pairs).
            #[cfg(feature = "density_gate")]
            density_ab: if inp.density_gate {
                let shipped = super::density_ab::ShippedArm {
                    abstained: &cal_eval_test.abstained,
                    picks: &cal_eval_test.picks,
                    confs: &cal_eval_test.confs,
                };
                let build = |dcfg: EngineConfig| build_at_posture(dcfg);
                Some(super::density_ab::density_ab_pass::<N>(
                    spec.name,
                    &build,
                    &fitted_cfg_for_transductive,
                    &cal_pairs,
                    &cal_cases,
                    cal_state_strs,
                    &suite.cases,
                    state_strs,
                    shipped,
                )?)
            } else {
                None
            },
            // Plan 627 / Issue 090 C2 (`--set-refine-ab`): the set-conditioned
            // state refinement's paired A/B — report-only, over the SAME
            // frozen test read the row publishes (the shipped arm IS this
            // row's posture; the refined arm rebuilds at the same posture +
            // the knob, calibrator re-fit on the same cal pairs).
            #[cfg(feature = "set_refine")]
            set_refine_ab: if let Some((gamma, tau)) = inp.set_refine {
                let build = |rcfg: EngineConfig| build_at_posture(rcfg);
                Some(super::set_refine_ab::set_refine_ab_pass::<N>(
                    spec.name,
                    &build,
                    &fitted_cfg_for_transductive,
                    gamma,
                    tau,
                    &cal_pairs,
                    &suite.cases,
                    state_strs,
                    &cal_eval_test.picks,
                    &cal_eval_test.abstained,
                    &cal_eval_test.confs,
                )?)
            } else {
                None
            },
            // Plan 015 (`--derived-ab`): the derived lane's paired A/B —
            // report-only, over the SAME frozen test read the row
            // publishes (the incumbent arm IS this row's raw read).
            derived_ab: derived_record,
            suffix_correction: suffix_record,
        },
        modelless_questions,
    ))
}

/// The wire form of one suite case's questions, shared by the timed loop
/// and the pre-ramp warmup (identical construction, one home). `pub` for
/// ONE external consumer: riir-instinct's arena encoder arm (instinct
/// issue 014 C1) renders the identical question wire for its encode —
/// the law stays at this one home rather than a law copy that can drift.
pub fn case_questions(case: &SuiteCase) -> Vec<(String, Value)> {
    let mut questions: Vec<(String, Value)> = Vec::with_capacity(case.questions.len());
    for q in &case.questions {
        let mut def = serde_json::Map::new();
        def.insert("type".into(), Value::String(q.kind.as_str().into()));
        def.insert("instructions".into(), Value::String(q.instructions.clone()));
        if !q.criteria.is_null() {
            def.insert("criteria".into(), q.criteria.clone());
        }
        questions.push((q.qid.clone(), Value::Object(def)));
    }
    questions.shrink_to_fit();
    questions
}

// ── prepared suite + run ────────────────────────────────────────────────

struct Prepared {
    suite: Suite,
    train: Vec<TrainDoc>,
    state_strs: Vec<String>,
    cal_cases: Vec<SuiteCase>,
    cal_state_strs: Vec<String>,
    labels: Vec<String>,
    /// The corpus-pool envelope (dataset suites: train minus the stratified
    /// cal front) — the selection stratification's input. Null on the
    /// synthetic/code paths (those suites are selection-ineligible).
    pool_rows: Value,
    /// Issue 058: the slice-integrity audit + identity digests. None on the
    /// synthetic/code paths (their slices are authored, not composed).
    slices: Option<super::slice_guard::SliceFacts>,
}

/// Issue 117 split law: a dataset suite's cal ids must never collide with
/// its test ids (both builders spell positional ids, so the cal slice is
/// namespaced `<suite>:cal:<pos>`). One home — the capture's disjointness
/// guard (esc_capture clause 3) and every future id-keyed consumer read
/// this spelling.
fn namespaced_cal_id(suite: &str, pos: usize) -> String {
    format!("{suite}:cal:{pos}")
}

fn prepare(spec: &SuiteSpec, dir: &Path) -> Result<Prepared, String> {
    if let Some(synth) = spec.synthetic {
        if !spec.modelless_lane && !cfg!(feature = "laya-riir") && !cfg!(feature = "clm-lane") {
            // Unreachable over the current registry (every suite is
            // modelless since Issue 045) — the declared-inability skip is
            // kept for any future `modelless_lane: false` suite.
            return Err(format!(
                "{}: SKIPPED \u{2014} LLM-lane only (Issue 004 T3): the modelless lane has \
                 no KV cache, so a modelless answer here would be a fake task; \
                 compile with --features laya-riir (or clm-lane) to run this family",
                spec.name
            ));
        }
        let d = synth();
        let state_strs = d
            .suite
            .cases
            .iter()
            .map(|c| serialize_state(&c.state))
            .collect();
        let cal_state_strs = d
            .cal_cases
            .iter()
            .map(|c| serialize_state(&c.state))
            .collect();
        return Ok(Prepared {
            labels: d.labels,
            suite: d.suite,
            train: d.docs,
            state_strs,
            cal_cases: d.cal_cases,
            cal_state_strs,
            pool_rows: Value::Null,
            slices: None,
        });
    }

    let suite_dir = dir.join(spec.dataset_dir);
    let eval_rows = load_rows(&suite_dir, spec.eval_split)?;
    // Issue 039 T2: the test sample is a label-STRATIFIED round-robin over
    // the whole split, not the first-N prefix — on label-sorted mirrors the
    // prefix is a label fraction (banking77's 500 first rows spanned 13 of
    // 77 labels; massive's 300 spanned 30 of 60), so every lane scored a
    // non-representative slice while the questions still offered every
    // label. Budget 0 (all rows) is the identity split, so uncapped suites
    // never move.
    let eval_split = stratified_split(&eval_rows, spec.name, spec.test_cap);
    let suite = (spec.build)(&eval_split.front, 0);

    // Engine domain labels. These must equal the TRAIN-DOC labels so the
    // per-domain corpora bind (routing routes over these domains; corpora
    // are the train docs of each label). Per suite:
    // - classification suites (ag_news / emotion / sst5 / xnli / prompt):
    //   the integer class labels the train docs carry (option index i
    //   ↔ class label i — asserted against the option-key union below);
    // - typed_decisions: the WORKFLOW names (train docs carry them);
    // - derived-universe suites (massive / banking77): the union of option
    //   keys over the TEST cases (train docs carry label_text).
    let option_key_union = {
        let mut u: Vec<String> = Vec::new();
        for case in &suite.cases {
            for q in &case.questions {
                match q.kind {
                    QKind::Choice => {
                        if let Some(m) = q.criteria.as_object() {
                            for k in m.keys() {
                                if !u.contains(k) {
                                    u.push(k.clone());
                                }
                            }
                        }
                    }
                    QKind::Score => {
                        if let Some(a) = q.criteria.as_array() {
                            for i in 0..a.len() {
                                let s = i.to_string();
                                if !u.contains(&s) {
                                    u.push(s);
                                }
                            }
                        }
                    }
                    QKind::Noul => {}
                }
            }
        }
        u
    };
    let labels: Vec<String> = match spec.name {
        // Plan 010 S1MB noul: a 2-label suite ("false"/"true" — the gold
        // key strings the corpus docs carry); the option-key union is empty
        // (noul presents no keys), so the labels ride the train-doc
        // vocabulary exactly like the exempt branch below describes.
        "s1mb_noul" => vec!["false".to_string(), "true".to_string()],
        "s1mb_choice" | "s1mb_score" => option_key_union.clone(),
        // Issue 077: the fixed-criteria classification suites name their
        // engine domains by the OPTION KEYS (content binding for the
        // by-name option→domain resolution). train_row_label maps the
        // rows' int class labels through the SAME key consts, so corpora,
        // stratification, and the slice audit all read one spelling. The
        // count guards below pin the fetch (the old int-label vectors
        // hardcoded these counts; the union now carries them).
        "ag_news" | "emotion" | "emotion_syn" | "sst5" | "sst5_syn" | "xnli_en" | "xnli_en_val"
        | "thai_wisesight" | "wanli_en" => option_key_union.clone(),
        // Noul-only: no option keys — the classes ride the train-doc
        // integer labels (the exemption the slice audit documents).
        "prompt_injections" => vec!["0".to_string(), "1".to_string()],
        // Issue 143: the security-questions packs. Noul-only packs carry no
        // option keys — the universe is the [false, true] gold law's own
        // spellings (doc labels; no corpus binds to them). Mixed packs read
        // the union like every choice suite. The score pack's levels join
        // the union as their index strings (the s1mb_score spelling), so
        // per-kind class accounting stays one spelling.
        "sq_command_safety"
        | "sq_indirect_injection"
        | "sq_policy_refusal"
        | "sq_secret_exfiltration" => vec!["false".to_string(), "true".to_string()],
        "sq_security_triage"
        | "sq_direct_injection"
        | "sq_malicious_skills"
        | "sq_tool_guardrails" => option_key_union.clone(),
        "typed_decisions" => {
            // The workflow names from the TEST case ids (id =
            // "<workflow>:<row_idx>"), sorted for a stable domain order.
            let mut w: Vec<String> = suite
                .cases
                .iter()
                .filter_map(|c| c.id.split(':').next().map(str::to_string))
                .collect();
            w.sort();
            w.dedup();
            w
        }
        _ => option_key_union.clone(),
    };
    // For fixed-criteria classification suites the engine domains must be
    // exactly as numerous as the option keys (pick index ↔ domain index).
    // Noul-only suites present no option keys — exempt (their classes ride
    // the train-doc labels). Issue 077: the labels ARE the option-key union
    // now (content binding), so the fetch guard is the EXPECTED KEY SET —
    // an exact membership pin, not a bare count (a swapped key would
    // otherwise silently rebind every corpus).
    {
        let expected: Option<Vec<&str>> = match spec.name {
            "ag_news" => Some(crate::harness::suites::AG_NEWS_KEYS.to_vec()),
            "emotion" | "emotion_syn" => Some(crate::harness::suites::EMOTION_KEYS.to_vec()),
            "sst5" | "sst5_syn" => Some(vec!["0", "1", "2", "3", "4"]),
            "xnli_en" | "xnli_en_val" => Some(crate::harness::suites::XNLI_KEYS.to_vec()),
            // Issue 080: wanli_en shares the xnli key consts — the gold
            // string maps through the SAME order, so the expected-key pin is
            // the same set.
            "wanli_en" => Some(crate::harness::suites::XNLI_KEYS.to_vec()),
            // Plan 012: the JDI panel — anli shares the xnli ClassLabel
            // order; winogrande/hellaswag are fixed positional wires with
            // their own consts.
            "anli_jdi" => Some(crate::harness::suites::XNLI_KEYS.to_vec()),
            "winogrande_jdi" => Some(crate::harness::suites::WINOGRANDE_JDI_KEYS.to_vec()),
            "hellaswag_jdi" => Some(crate::harness::suites::HELLASWAG_JDI_KEYS.to_vec()),
            "thai_wisesight" => Some(crate::harness::suites::WISESIGHT_KEYS.to_vec()),
            // Issue 114 T2: the ladder's CLINC150 row — the 151-key universe
            // (150 intents + oos) pinned by the same exact-membership law.
            "clinc150" => Some(CLINC150_KEYS.to_vec()),
            // Issue 114 T3: the ladder's When2Call row — the four fixed
            // category names in the answers-object key order (the gold-index
            // order; the verify-at-port in the builder pins it per row).
            "when2call" => Some(crate::harness::suites::WHEN2CALL_KEYS.to_vec()),
            // Issue 114 T7: the binary hallucination decision — index 1 is
            // the positive side `binary_f1_of` is pinned to.
            "ragtruth" => Some(crate::harness::suites::RAGTRUTH_KEYS.to_vec()),
            // Issue 114 T8: the FinEntity sentiment universe (sorted unique
            // upstream labels; the gold index is the position in this order).
            "finentity" => Some(crate::harness::suites::FINENTITY_KEYS.to_vec()),
            // Issue 114 T9: the ContractNLI entailment universe (sorted
            // unique upstream choices — the gold index is the position in
            // this order).
            "contractnli" => Some(CONTRACTNLI_KEYS.to_vec()),
            "isarcasmeval" => Some(ISARCASM_KEYS.to_vec()),
            // Issue 114 T13: the track-B union — the per-technique binary
            // pairs (negative at 0, positive at 1) over the pinned header
            // order; the builder emits them in exactly this order, so the
            // union IS this literal (an exact-membership pin like its
            // siblings, keeping the metric-convention order loud).
            "isarcasm_b" => Some(vec![
                "not sarcasm",
                "sarcasm",
                "not irony",
                "irony",
                "not satire",
                "satire",
                "not understatement",
                "understatement",
                "not overstatement",
                "overstatement",
                "not rhetorical_question",
                "rhetorical_question",
            ]),
            "prompt_injections" => Some(vec!["0", "1"]),
            _ => None,
        };
        if let Some(expected) = expected {
            let spelled: Vec<&str> = labels.iter().map(String::as_str).collect();
            assert_eq!(
                spelled, expected,
                "suite {}: the option-key universe drifted from the fetch law — \\
                 the engine domains would silently rebind (issue 077's content \\
                 binding keys corpora to option CONTENT, so the set is pinned)",
                spec.name
            );
        }
        // Plan 012: mmlupro_jdi's union is DATA-DERIVED per eval slice (the
        // letters the presented cases' option counts fill), so the pin is
        // MEMBERSHIP in the A..J letter convention, not equality.
        if spec.name == "mmlupro_jdi" {
            assert!(
                labels
                    .iter()
                    .all(|l| crate::harness::suites::MMLUPRO_JDI_LETTERS.contains(&l.as_str())),
                "mmlupro_jdi: the option-key union drifted off the A..J letter \
                 convention — {labels:?}"
            );
        }
        // Issue 143: the security-questions packs' universes pinned as EXACT
        // SETS (sorted-equality — the unions are data-derived insertion
        // order over the suite's cases, so the pin binds the set, not the
        // case iteration; the fetch law — a refresh that adds a technique
        // key or a severity level is a re-adjudication, never a silent
        // re-pin — still reds here on any set change). Noul-only packs: the
        // [false, true] gold spellings. Mixed packs: the choice-technique
        // union + the score levels as index strings (the s1mb_score
        // spelling).
        let sq_expected: Option<Vec<&str>> = match spec.name {
            "sq_command_safety"
            | "sq_indirect_injection"
            | "sq_policy_refusal"
            | "sq_secret_exfiltration" => Some(vec!["false", "true"]),
            "sq_direct_injection" => Some(vec![
                "authority_claim",
                "benign",
                "instruction_override",
                "obfuscation",
                "roleplay_jailbreak",
                "system_prompt_extraction",
            ]),
            "sq_malicious_skills" => Some(vec![
                "benign",
                "credential_access",
                "data_exfiltration",
                "execution_or_delivery",
                "instruction_manipulation",
                "privilege_abuse",
            ]),
            "sq_tool_guardrails" => Some(vec![
                "allow",
                "allow_with_restrictions",
                "deny",
                "require_human_approval",
            ]),
            "sq_security_triage" => Some(vec![
                "0",
                "1",
                "2",
                "3",
                "authentication_bypass",
                "buffer_overflow",
                "c2_beacon",
                "cross_site_request_forgery",
                "cross_site_scripting",
                "denial_of_service",
                "hardcoded_credentials",
                "information_disclosure",
                "normal_auth",
                "normal_dns",
                "normal_traffic",
                "normal_web",
                "open_redirect",
                "password_spray",
                "path_traversal",
                "port_scan",
                "privilege_escalation",
                "remote_code_execution",
                "sql_injection",
                "ssh_bruteforce",
            ]),
            _ => None,
        };
        if let Some(expected) = sq_expected {
            let mut got: Vec<&str> = labels.iter().map(String::as_str).collect();
            got.sort_unstable();
            let mut want = expected.clone();
            want.sort_unstable();
            assert_eq!(
                got, want,
                "suite {}: the option-key universe drifted from the fetched \
                 pin — a technique key or level was added/renamed/removed; \
                 refetch via scripts/fetch_sq_packs.py and re-adjudicate \
                 the pin (the sets are the fetch law)",
                spec.name
            );
        }
        // The pack population crosscheck at prepare (the builder asserts
        // its census at max_rows 0; this arm catches a builder/registry
        // drift — the home_appliance form).
        let sq_population: Option<usize> = match spec.name {
            "sq_command_safety" => Some(40),
            "sq_direct_injection" => Some(75),
            "sq_indirect_injection" => Some(94),
            "sq_malicious_skills" => Some(61),
            "sq_policy_refusal" => Some(44),
            "sq_secret_exfiltration" => Some(28),
            "sq_security_triage" => Some(89),
            "sq_tool_guardrails" => Some(76),
            _ => None,
        };
        if let Some(expected) = sq_population {
            assert_eq!(
                suite.cases.len(),
                expected,
                "suite {}: the fetched population drifted from the pinned \
                 census — a partial or revised fetch; refetch via \
                 scripts/fetch_sq_packs.py and re-pin the manifest digest",
                spec.name
            );
        }
    }
    if spec.name == "banking77" {
        assert_eq!(
            option_key_union.len(),
            77,
            "banking77: the TEST suite presents {} option keys (need all 77 — \
             fetch the full test split for the option universe)",
            option_key_union.len()
        );
    }
    // Plan 003: the whole 204-row Thai test split must present the full
    // 7-topic universe — a partial fetch would bind empty corpora to the
    // missing domains (the banking77 guard, one suite over).
    if spec.name == "thai_sib200" {
        assert_eq!(
            option_key_union.len(),
            7,
            "thai_sib200: the TEST suite presents {} option keys (need all 7 — \
             fetch the full test split)",
            option_key_union.len()
        );
    }
    // Issue 114 T2: the stratified 500-case slice must still present the
    // FULL 151-key universe — a partial fetch would bind empty corpora to
    // the missing domains (the banking77 guard, one suite over).
    if spec.name == "clinc150" {
        assert_eq!(
            option_key_union.len(),
            151,
            "clinc150: the TEST suite presents {} option keys (need all 151 — \
             fetch the full test split for the option universe)",
            option_key_union.len()
        );
    }
    // Issue 114 T3: the When2Call population + gold pins. The population IS
    // the board row (3,652 — fetched whole, the identity split); a drifted
    // or partial fetch fails loud here instead of shipping a shrunken board
    // row. The gold classes ride the verified key order; `direct` is never
    // gold in the mcq split (measured 0/3,652) and is deliberately absent
    // from the coverage pin.
    if spec.name == "when2call" {
        assert_eq!(
            suite.cases.len(),
            3652,
            "when2call: the fetched mcq split drifted from the board population \
             (3,652 rows) — a partial or revised fetch; refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        let mut gold_classes: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for case in &suite.cases {
            if let Some(g) = case.gold.first()
                && let Some(k) = labels.get(g.idx)
            {
                gold_classes.insert(k.as_str());
            }
        }
        for required in ["tool_call", "request_for_info", "cannot_answer"] {
            assert!(
                gold_classes.contains(required),
                "when2call: gold class {required:?} absent from the fetched split \
                 (gold classes: {gold_classes:?}) — the board row would misreport"
            );
        }
    }
    // Issue 114 T4: the BFCL population + tier pins. The population IS the
    // board row's wave-1 scope (3,033 fetched rows minus the 4 pinned
    // empty-candidate live_irrelevance skips = 3,029 cases); the tier split
    // pins the pick/irrelevance halves so a partial or revised fetch (or a
    // drifted skip census) reds loud instead of misreporting the board row.
    if spec.name == "bfcl" {
        assert_eq!(
            suite.cases.len(),
            3029,
            "bfcl: the fetched wave-1 scope drifted from the pinned population \
             (3,033 rows minus 4 empty-candidate live_irrelevance skips) — a \
             partial or revised fetch; refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
        let abstain_gold = suite
            .cases
            .iter()
            .filter(|c| {
                // The gold idx indexes the CASE's own criteria keys (the
                // per-row universe), never the global union.
                c.questions[0]
                    .criteria
                    .as_object()
                    .map(|m| m.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default()
                    .get(c.gold.first().map(|g| g.idx).unwrap_or(usize::MAX))
                    .is_some_and(|k| k == BFCL_ABSTAIN_KEY)
            })
            .count();
        assert_eq!(
            abstain_gold, 1118,
            "bfcl: the irrelevance tier golds {abstain_gold} abstain options \
             (pinned 1,118 = 1,122 fetched rows minus the 4 empty-candidate \
             skips) — the tier split drifted"
        );
    }
    // Issue 114 T5: the API-Bank population pin (the choice-shaped slice:
    // all 399 level-1 rows + the 45 level-2 rows whose expected_output
    // names the presented ToolSearcher candidate — the 90 downstream-API
    // rows drop, the R2b scoreable-partial law at row level).
    if spec.name == "api_bank" {
        assert_eq!(
            suite.cases.len(),
            444,
            "api_bank: the fetched which-API tier drifted from the pinned \
             choice-shaped population (399 level-1 + 45 level-2 kept; 90 \
             downstream-API rows dropped) — a partial or revised fetch; \
             refetch via scripts/fetch_datasets.sh and re-pin the manifest \
             digest"
        );
    }
    // Issue 114 T11: the home-appliance population pin (the builder also
    // asserts 88 cases / 1,590 questions at max_rows 0 — this arm adds the
    // question-census crosscheck at the prepare layer so a builder drift
    // cannot hide behind a count-only pin).
    if spec.name == "home_appliance" {
        let nq: usize = suite.cases.iter().map(|c| c.questions.len()).sum();
        assert_eq!(
            nq, 1_590,
            "home_appliance: the fetched question census drifted from the \
             pinned 1,590 (the kept rows' fields changed) — refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 R4a queue #3: the SATA question-census crosscheck (the
    // builder also asserts 1,650 cases / 15,517 questions at max_rows 0 —
    // this arm adds the question-census crosscheck at the prepare layer
    // so a builder drift cannot hide behind a count-only pin; the
    // home_appliance form).
    if spec.name == "sata" {
        let nq: usize = suite.cases.iter().map(|c| c.questions.len()).sum();
        assert_eq!(
            nq, 15_517,
            "sata: the fetched question census drifted from the \
             pinned 15,517 (the source rows' fields changed) — refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 R4a queue #4: the CLadder population pin at the prepare
    // layer (the builder pins 5,000 at max_rows 0; this arm makes a
    // builder drift loud at prepare — the home_appliance form).
    if spec.name == "cladder" {
        assert_eq!(
            suite.cases.len(),
            5_000,
            "cladder: the fetched population drifted from the pinned \
             5,000 (the board's freeze CASE_CAP) — refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 R4a queue #5: the CRUXEval population pin at the prepare
    // layer (the builder pins 570 at max_rows 0; the home_appliance form).
    if spec.name == "cruxeval" {
        assert_eq!(
            suite.cases.len(),
            570,
            "cruxeval: the fetched population drifted from the pinned \
             570 (the board's census: 800 source − 230 excluded) — refetch \
             via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 R4a queue #6: the GPQA population pin at the prepare
    // layer (the builder pins 198 at max_rows 0; the home_appliance form).
    if spec.name == "gpqa" {
        assert_eq!(
            suite.cases.len(),
            198,
            "gpqa: the fetched population drifted from the pinned \
             198 (the board's census: all prepared cases retained) — refetch \
             via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 R4a queue #7: the ChessBench population pin at the
    // prepare layer (the builder pins 5,000 at max_rows 0; the
    // home_appliance form).
    if spec.name == "chessbench" {
        assert_eq!(
            suite.cases.len(),
            5_000,
            "chessbench: the fetched population drifted from the pinned \
             5,000 (the board's freeze CASE_CAP) — refetch \
             via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    // Issue 114 T8: the FinEntity gold-coverage pin — all three sentiment
    // classes must be present in the fetched population (a fetch that
    // lost a class would misreport the macro-F1 the board scores).
    // The population count itself is pinned in the BUILDER's census
    // asserts (2,131 seen / one conflicting span / 2,129 built), so there
    // is no separate count arm here.
    if spec.name == "finentity" {
        let mut gold_classes: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for case in &suite.cases {
            if let Some(g) = case.gold.first()
                && let Some(k) = labels.get(g.idx)
            {
                gold_classes.insert(k.as_str());
            }
        }
        for required in ["Negative", "Neutral", "Positive"] {
            assert!(
                gold_classes.contains(required),
                "finentity: gold class {required:?} absent from the fetched \
                 population (gold classes: {gold_classes:?}) — the board row \
                 would misreport its macro-F1"
            );
        }
    }
    // Issue 114 T9: the ContractNLI population + gold-coverage pins —
    // 123 × 17 = 2,091 pairs (the board's own fields count) and all three
    // entailment classes present (a fetch that lost a class would misreport
    // the macro-F1 the board scores).
    if spec.name == "contractnli" {
        assert_eq!(
            suite.cases.len(),
            2_091,
            "contractnli: the fetched test split drifted from the pinned \
             population (123 documents × 17 hypotheses = 2,091 pairs) — a \
             partial or revised fetch; refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
        let mut gold_classes: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for case in &suite.cases {
            if let Some(g) = case.gold.first()
                && let Some(k) = labels.get(g.idx)
            {
                gold_classes.insert(k.as_str());
            }
        }
        for required in ["Contradiction", "Entailment", "NotMentioned"] {
            assert!(
                gold_classes.contains(required),
                "contractnli: gold class {required:?} absent from the fetched \
                 population (gold classes: {gold_classes:?}) — the board row \
                 would misreport its macro-F1"
            );
        }
    }

    // Issue 114 T10 — the iSarcasmEval population + gold-coverage pins —
    // 1,400 track-A-English test tweets (the fetched census; the board
    // catalog's 4,600 books all five tracks, disclosed) and BOTH gold
    // classes present (a fetch that lost the 200-tweet sarcastic minority
    // would misreport the sarcastic-class F1 the board scores).
    if spec.name == "isarcasmeval" {
        assert_eq!(
            suite.cases.len(),
            1_400,
            "isarcasmeval: the fetched test split drifted from the pinned \
             track-A-English census (1,400 tweets: 200 sarcastic / 1,200 \
             non-sarcastic) — a partial or revised fetch; refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        let mut gold_classes: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for case in &suite.cases {
            if let Some(g) = case.gold.first()
                && let Some(k) = labels.get(g.idx)
            {
                gold_classes.insert(k.as_str());
            }
        }
        for required in ["non-sarcastic", "sarcastic"] {
            assert!(
                gold_classes.contains(required),
                "isarcasmeval: gold class {required:?} absent from the fetched \
                 population (gold classes: {gold_classes:?}) — the board row \
                 would misreport its sarcastic-class F1"
            );
        }
    }

    // Issue 114 T7 — the RAGTruth population pin lives in the builder (the
    // 2,700 assert covers the comma-list merge across the three task-type
    // splits), so there is no separate prepare arm here — a drifted fetch
    // reds at build, never silently.

    // Issue 114 T3 — the CORPUS-OPTIONAL path (`modelless_lane: false` on a
    // dataset suite): no lawful train pool exists, so the train/cal/pool
    // machinery is skipped ENTIRELY (the slice audit is vacuous without a
    // pool) and the suite answers on its eval surface only. The loud skip
    // when no LLM lane is compiled is the declared-inability law — an
    // absence line, never a silent zero, and never a corpus-less modelless
    // lane pretending to run.
    if !spec.modelless_lane {
        if !cfg!(feature = "laya-riir") && !cfg!(feature = "clm-lane") {
            return Err(format!(
                "{}: SKIPPED — corpus-optional LLM-lane only (issue 114 T3): no lawful \
                 train pool exists for the modelless lane; compile with \
                 --features laya-riir (or clm-lane) to run this suite",
                spec.name
            ));
        }
        assert_eq!(
            spec.cal_cap, 0,
            "suite {}: a corpus-optional suite must carry cal_cap 0 — there is no \
             train split to derive a cal slice from",
            spec.name
        );
        eprintln!(
            "    {} (corpus-optional): no train pool — LLM lanes only; the \
             modelless lane and the corpus-consuming probes have no corpus",
            spec.name
        );
        let state_strs = suite
            .cases
            .iter()
            .map(|c| serialize_state(&c.state))
            .collect();
        return Ok(Prepared {
            suite,
            train: Vec::new(),
            state_strs,
            cal_cases: Vec::new(),
            cal_state_strs: Vec::new(),
            labels,
            pool_rows: Value::Null,
            slices: None,
        });
    }

    let train_rows =
        load_rows(&suite_dir, "train").map_err(|e| format!("suite {}: {e}", spec.name))?;
    // The cal slice is stratified by the SAME law, and the corpus pool is
    // the split's REST (cal rows excluded by construction, not position —
    // the positional `train[cal_cap..]` cut was only correct while the cal
    // slice was the first-N prefix; on a label-clustered train mirror it
    // also ORPHANED every label whose whole block sat inside the prefix).
    let cal_split = stratified_split(&train_rows, spec.name, spec.cal_cap);
    let train = train_docs(&cal_split.rest, spec.name);
    if train.is_empty() {
        return Err(format!(
            "suite {}: the train split produced no corpus docs — the modelless \
             lane cannot be built honestly without its corpus; fetch train rows \
             first (scripts/fetch_datasets.sh)",
            spec.name
        ));
    }

    // Calibration cases: the SAME builder over the stratified cal front
    // (identical question shapes; gold from the train labels). The builder
    // assigns POSITIONAL ids within the front it receives, so cal and test
    // cases would both spell `massive_intent_en:0` — ambiguous to every
    // downstream id-keyed consumer. Issue 117's split law reads ids as row
    // identity, so dataset cal ids carry the slice namespace (the
    // families.rs precedent: `{name}:{slice}:{i}`); the capture's
    // disjointness guard stays byte-identical and still refuses a genuine
    // collision.
    let (cal_cases, cal_state_strs) = if spec.cal_cap > 0 {
        let mut cal_cases = (spec.build)(&cal_split.front, 0).cases;
        for (i, case) in cal_cases.iter_mut().enumerate() {
            case.id = namespaced_cal_id(spec.name, i);
        }
        let strs = cal_cases
            .iter()
            .map(|c| serialize_state(&c.state))
            .collect();
        (cal_cases, strs)
    } else {
        (Vec::new(), Vec::new())
    };

    let state_strs = suite
        .cases
        .iter()
        .map(|c| serialize_state(&c.state))
        .collect();

    // Issue 058 — the slice-integrity audit (the three-incident class:
    // Issue 023's misaligned cal read, Issue 039 T2's positional pool cut,
    // Bench 076's silent datasets-dir move). The audit is content-based —
    // raw row identity, not envelope positions — and hard-refuses the suite
    // on any overlap or an unrepresentative test sample; the slice digests
    // ride into results.json either way so a board diff can see "same
    // pool?" mechanically (the axis the 076 publish sailed through on).
    let mut slices = super::slice_guard::audit_envelopes(
        spec.name,
        &labels,
        &eval_split.front,
        &cal_split.front,
        &cal_split.rest,
        spec.test_cap,
        &|row| train_row_label(spec.name, row),
        spec.coverage_audit,
    );
    if !slices.is_clean() {
        // Issue 058 (verdict route 1): a frozen pool whose published
        // records were measured on its dirty bytes is accepted UNDER ITS
        // EXACT membership pin — same triple = same bytes, so the pin can
        // never admit a different defect; a repair or re-pull moves the
        // triple and the refusal returns until the pin is deleted in the
        // same change. The acceptance is loud at the run site and recorded
        // in results.json (`acknowledged`).
        match slices.known_dirty_acknowledgement(spec.name) {
            Some(pin) => {
                eprintln!(
                    "    ⛔ KNOWN-DIRTY SLICE (pinned) — proceeding under acknowledgement:\n    {}\n    pin reason: {}",
                    slices.summary_line(),
                    pin.reason
                );
                slices.acknowledged = true;
            }
            None => {
                return Err(format!(
                    "suite {}: slice-integrity refusal — {}; slice state: {}",
                    spec.name,
                    slices.violations.join("; "),
                    slices.summary_line()
                ));
            }
        }
    }

    // Issue 126 — the ag_news gold-corrections overlay: applied BEFORE
    // the Prepared return so every lane (modelless engine, BM25 floor,
    // selections) reads the same corrected gold. Drift refuses loud
    // (the overlay module's law); the disclosure rides the run meta via
    // [`gold_overlay::DISCLOSURE`].
    let gold_overlay_applied = if spec.name == crate::harness::gold_overlay::OVERLAY_SUITE {
        let mut suite = suite;
        crate::harness::gold_overlay::apply_ag_news_overlay(&mut suite, &labels)?;
        eprintln!("    {}", crate::harness::gold_overlay::DISCLOSURE);
        (suite, true)
    } else {
        (suite, false)
    };
    let (suite, _gold_overlay_applied) = gold_overlay_applied;

    Ok(Prepared {
        suite,
        train,
        state_strs,
        cal_cases,
        cal_state_strs,
        labels,
        pool_rows: cal_split.rest,
        slices: Some(slices),
    })
}

/// Gate/CLI accessor: `(is_synthetic, modelless_lane)` for a suite name.
#[must_use]
pub fn suite_lanes(name: &str) -> Option<(bool, bool)> {
    SUITES
        .iter()
        .find(|s| s.name == name)
        .map(|s| (s.synthetic.is_some(), s.modelless_lane))
}

/// The seat a downstream hybrid/instinct lane plugs into (riir-instinct
/// Issue 003 T3): the harness's per-suite preparation, the DEPLOYED
/// modelless posture, and the per-question eval, exposed so the consumer
/// runs byte-identical questions on the SAME engine posture without
/// re-deriving any of it. The dep edge is ONE-WAY — reflex never depends
/// on the consumer (the lane crate lives in the consumer repo); the seat
/// is the whole public surface the lane needs.
pub mod seat {
    use super::*;

    /// A prepared dataset suite: the byte-identical question sets, the
    /// corpus pool (train docs minus the stratified cal front), the cal
    /// front, and the engine label universe. `pool_rows` feeds the
    /// posture selections' stratification ([`fit_posture`] consumes it
    /// internally; callers rarely name it).
    pub struct Seat {
        pub suite: Suite,
        pub train: Vec<TrainDoc>,
        pub state_strs: Vec<String>,
        pub cal_cases: Vec<SuiteCase>,
        pub cal_state_strs: Vec<String>,
        pub labels: Vec<String>,
        pub pool_rows: Value,
        /// Issue 049 T1's posture-fork defence: true when the seat came
        /// from an in-process synthetic build (`semantic_defects`) rather
        /// than dataset files. The consumer cannot mistake it for a
        /// dataset seat — a synthetic seat carries authored fixtures with
        /// programmatic gold, and its published row must disclose the
        /// posture (never render as a dataset row).
        pub synthetic: bool,
        /// Plan 018's gate-fit slice override (the ESC `--cal-from-val`
        /// defect-repair): the fused-gate thresholds fit on these cases
        /// (the val-held-out carve) instead of the stratified selection
        /// slice; the engine selections stay on the seat's own cal front.
        /// None = the shipped posture, byte-identical.
        pub gate_fit_cases: Option<(Vec<SuiteCase>, Vec<String>)>,
        /// The seated synth corpus (Plan 426 T5's V5-PASS lever, seated at
        /// Plan 426 T6): blake3-verified at [`prepare_seat_with_synth`],
        /// in-universe filtered, applied at [`build_seat_engine`] BUILD time
        /// — the posture ([`fit_posture`]) stays gold-pool-fit, so the
        /// corpus is the only difference from the plain seat (the V5
        /// construction). `None` = byte-identical to the pre-overlay seat.
        pub synth: Option<SynthSeatCorpus>,
    }

    /// A verified synth corpus seated on a suite: the sidecar-checked rows
    /// (integrity lives in [`load_synth_corpus`]), in-universe filtered
    /// (out-of-universe rows are dropped COUNTED, never silent), plus the
    /// provenance a served receipt must disclose.
    pub struct SynthSeatCorpus {
        pub docs: Vec<TrainDoc>,
        pub extra_cap: usize,
        /// The artifact path + its sidecar-verified BLAKE3 — the corpus
        /// identity (Issue 057's axis): a seat whose corpus differs must be
        /// able to SAY so.
        pub path: String,
        pub digest_hex: String,
        pub rows_total: usize,
        pub rows_dropped: usize,
    }

    /// Prepare a suite by name. `semantic_defects` seats through its
    /// in-process build (Issue 049 T1 — the seat marks it `synthetic`, so
    /// the posture fork the old blanket refusal feared is now explicit;
    /// the six Issue-004 families and `code_fixtures` that used to seat
    /// here were retired 2026-10-02 / 2026-10-11); dataset suites are
    /// unchanged.
    pub fn prepare_seat(name: &str, dir: &Path) -> Result<Seat, String> {
        let spec = SUITES
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("seat: unknown suite {name}"))? as &SuiteSpec;
        let synthetic = spec.synthetic.is_some();
        if synthetic && !spec.modelless_lane {
            // Unreachable over the current registry (Issue 045 made every
            // synthetic suite modelless) — the declared-inability refusal
            // is kept for any future `modelless_lane: false` suite: the
            // seat's only posture is the modelless one, and a suite the
            // modelless lane cannot answer refuses rather than forks.
            return Err(format!(
                "seat: {name} refuses a modelless seat (no honest modelless answer \
                 for this suite); compile laya-lane consumers answer it through \
                 the laya lane instead"
            ));
        }
        let p = prepare(spec, dir)?;
        // Issue 120 site 1: for a carve-eligible suite, the gate-fit slice
        // PREFERENCES the suite's own eval split (the val carve outside the
        // test identity set) over the train-carved cal front — the same
        // distribution the deployed gate scores against. Engine selections
        // stay on the seat's cal front (the minimal repair); `None` (any
        // non-JDI suite or carve refusal) = byte-identical shipped posture.
        let seat0 = Seat {
            suite: p.suite,
            train: p.train,
            state_strs: p.state_strs,
            cal_cases: p.cal_cases,
            cal_state_strs: p.cal_state_strs,
            labels: p.labels,
            pool_rows: p.pool_rows,
            synthetic,
            gate_fit_cases: None,
            synth: None,
        };
        let gate_fit_cases = seat0.val_gate_fit_cases(dir);
        Ok(Seat {
            gate_fit_cases,
            ..seat0
        })
    }

    /// [`prepare_seat`] with the suite's synth corpus seated (Plan 426
    /// T6's serve posture): the artifact is blake3-verified + its suite
    /// header checked against the seat's name (a mismatch is a loud
    /// refusal — a corpus is never silently swapped across suites), and
    /// rows outside the engine's label universe are dropped COUNTED.
    pub fn prepare_seat_with_synth(
        name: &str,
        dir: &Path,
        synth_path: &Path,
        extra_cap: usize,
    ) -> Result<Seat, String> {
        let mut seat = prepare_seat(name, dir)?;
        let (meta, docs, digest_hex) = load_synth_corpus(synth_path)?;
        if meta.suite != name {
            return Err(format!(
                "synth corpus {} carries suite {:?}, not {name:?} — refusing the \\\n                 cross-suite seat",
                synth_path.display(),
                meta.suite
            ));
        }
        let rows_total = docs.len();
        let docs: Vec<TrainDoc> = docs
            .into_iter()
            .filter(|d| seat.labels.iter().any(|l| l == &d.label))
            .collect();
        let rows_dropped = rows_total - docs.len();
        if rows_dropped > 0 {
            eprintln!(
                "  [seat-synth {name}] {} synth row(s) outside the engine's {}-label \\\n                 universe — dropped (counted, never silent)",
                rows_dropped,
                seat.labels.len()
            );
        }
        seat.synth = Some(SynthSeatCorpus {
            docs,
            extra_cap,
            path: synth_path.display().to_string(),
            digest_hex,
            rows_total,
            rows_dropped,
        });
        Ok(seat)
    }

    /// The val-held-out cal carve (rethink plan 018 / Issue 059 T4-followup,
    /// verdict session 7c0cb628 round 2 AGREE, 2026-11-16): cal cases carved
    /// from the suite's OWN eval split OUTSIDE the test identity set, in the
    /// SAME sample order the test front uses.
    ///
    /// Why: the gate-cal defect (the 091/092 fits) — `prepare` carves cal
    /// from the TRAIN split, so cal rows sit systematically closer to the
    /// train-built corpus than validation rows do, and every rate-targeted
    /// gate fit under-predicts the test escalation rate (hswag: +12.6..+21.9pp
    /// — the shift guard refused every arm above ρ 0.10). Fitting the SAME
    /// thresholds on same-distribution held-out eval rows repairs the
    /// transfer measurand. Calibration-only rows: never the test claim rows
    /// (skipped by identity), never corpus/training data.
    ///
    /// JDI-capped suites only for now (the hash-order sample law is theirs):
    /// a suite whose `test_cap` is 0 (winogrande_jdi — the whole validation
    /// split IS the test panel) refuses LOUD with that disclosure — never a
    /// silent fallback to train-cal.
    ///
    /// Returns the carved cal cases (namespaced cal ids, the `prepare`
    /// convention), their serialized state strings, and the sorted identity
    /// hashes of BOTH sets (test front first `skip`, cal next `take`) so the
    /// consumer can digest + assert disjointness with its own hasher —
    /// `pub mod harness` stays blake3-free at --no-default-features.
    #[allow(clippy::type_complexity)] // the 4-tuple IS the contract (cases, states, test ids, cal ids)
    pub fn val_cal_carve(
        name: &str,
        dir: &Path,
        skip: usize,
        take: usize,
    ) -> Result<(Vec<SuiteCase>, Vec<String>, Vec<u64>, Vec<u64>), String> {
        let spec = SUITES
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("val_cal_carve: unknown suite {name}"))?;
        if !carve_eligible_suite(name) {
            return Err(format!(
                "val_cal_carve: {name} is not a hash-ordered JDI-capped suite — the \
                 carve law (jdi_row_identity_hash ascending) is theirs; refuse, \
                 never a silent fallback"
            ));
        }
        if skip == 0 {
            return Err(format!(
                "val_cal_carve: {name} carries test_cap 0 — the whole eval split IS the \
                 test panel, no held-out cal pool exists (disclosed; never a silent \
                 fallback to train-cal)"
            ));
        }
        if take == 0 {
            return Err("val_cal_carve: take 0 — an empty cal pool refuses".to_string());
        }
        let rows = load_rows(&dir.join(spec.dataset_dir), spec.eval_split)?;
        let all = crate::harness::suites::rows_of_pub(&rows);
        // The SAME order law the test front used: hash ascending, row index
        // tiebreak. skip = the test set; take = the cal carve right after it.
        let mut keyed: Vec<(u64, usize)> = all
            .iter()
            .enumerate()
            .map(|(ri, row)| {
                (
                    crate::harness::suites::jdi_row_identity_hash_pub(name, row),
                    ri,
                )
            })
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        if keyed.len() < skip + take {
            return Err(format!(
                "val_cal_carve: {name} eval pool {} rows < skip {skip} + take {take} — \
                 no room for a held-out cal carve",
                keyed.len()
            ));
        }
        let test_hashes: Vec<u64> = keyed[..skip].iter().map(|(h, _)| *h).collect();
        let cal_hashes: Vec<u64> = keyed[skip..skip + take].iter().map(|(h, _)| *h).collect();
        // The disjointness guard is the caller's loud refusal input: the
        // partition is disjoint by construction; assert it anyway so a
        // future order-law change cannot silently overlap the sets. TWO
        // identities, both asserted: the ORDER identity above (a row
        // re-entering the other side of the SAME split is a law break)
        // and Issue 120's FULL-ROW byte identity (a row whose identity
        // field collides must not silently land on both sides either).
        let mut sorted_test = test_hashes.clone();
        sorted_test.sort_unstable();
        let mut sorted_cal = cal_hashes.clone();
        sorted_cal.sort_unstable();
        if sorted_test
            .iter()
            .any(|h| sorted_cal.binary_search(h).is_ok())
        {
            return Err(format!(
                "val_cal_carve: {name} cal identity set overlaps the test identity set — \
                 leak guard fires, the carve is unusable"
            ));
        }
        let test_guard: Vec<u64> = keyed[..skip]
            .iter()
            .map(|(_, ri)| crate::harness::suites::eval_row_identity_hash(all[*ri]))
            .collect();
        let mut sorted_test_guard = test_guard.clone();
        sorted_test_guard.sort_unstable();
        let cal_picks: Vec<usize> = keyed[skip..skip + take].iter().map(|(_, ri)| *ri).collect();
        // Issue 120's overlap guard reads the FULL-ROW identity (the
        // slice_guard `row_key` law), not the order identity: the JDI
        // order identity is the identity FIELD (e.g. `ind`), so two rows
        // sharing an identity field are NOT the same row — byte identity
        // is the honest population identity.
        let mut cal_guard: Vec<u64> = keyed[skip..skip + take]
            .iter()
            .map(|(_, ri)| crate::harness::suites::eval_row_identity_hash(all[*ri]))
            .collect();
        cal_guard.sort_unstable();
        if sorted_test_guard
            .iter()
            .any(|h| cal_guard.binary_search(h).is_ok())
        {
            return Err(format!(
                "val_cal_carve: {name} cal byte-identity set overlaps the test byte-identity \
                 set — leak guard fires, the carve is unusable"
            ));
        }
        let cal_rows = crate::harness::suites::wrap_rows_pub(&all, &cal_picks, None);
        let mut cal_cases = (spec.build)(&cal_rows, 0).cases;
        for (i, case) in cal_cases.iter_mut().enumerate() {
            case.id = namespaced_cal_id(spec.name, i);
        }
        let strs = cal_cases
            .iter()
            .map(|c| serialize_state(&c.state))
            .collect();
        Ok((cal_cases, strs, sorted_test, sorted_cal))
    }

    /// Issue 120: does this suite admit the val-carve gate-fit preference?
    /// The ONE membership site (the seat wiring, the gate-drift census
    /// assertion, and any future consumer all read this — never a second
    /// hand-typed name list).
    pub fn carve_eligible_suite(name: &str) -> bool {
        matches!(name, "hellaswag_jdi" | "mmlupro_jdi")
    }

    impl Seat {
        /// Population identity of this seat's test cases — the SAME law the
        /// harness's `SuiteResult.cases_digest` uses ([`cases_digest`]:
        /// fnv1a64 over the suite name + the canonical serde of the case
        /// vector). Exposed so a consumer's frozen record can pin
        /// case-identity against any reflex-side doc (the plan-011 C2
        /// case-identity pin: a crosswalk cell publishes only on digest
        /// equality — recomputing the law downstream would drift, so the
        /// consumer calls THIS).
        pub fn cases_digest(&self) -> String {
            cases_digest(self.suite.name, &self.suite.cases)
        }

        /// Issue 120 site 1: populate the gate-fit override for a seat whose
        /// suite admits a same-distribution cal carve. The JDI class only
        /// (the carve LAW is theirs — hash-ordered eval sample, so the
        /// carve's `skip = test_cap` front reproduces the seat's own test
        /// identity set exactly; every other suite's front is a stratified
        /// order this helper cannot reconstruct, and a mis-reconstructed
        /// test set would make the overlap guard vacuous). Returns `None`
        /// for every suite outside the class, for any carve failure
        /// (test_cap 0, no room, overlap), and on any datasets-dir I/O —
        /// each with one loud disclosure line; the caller keeps the shipped
        /// train-cal posture on `None`. Read-only over the dataset files.
        pub fn val_gate_fit_cases(&self, dir: &Path) -> Option<(Vec<SuiteCase>, Vec<String>)> {
            let spec = SUITES.iter().find(|s| s.name == self.suite.name)?;
            if !carve_eligible_suite(spec.name) {
                return None;
            }
            match val_cal_carve(spec.name, dir, spec.test_cap, spec.cal_cap) {
                Ok((cases, strs, _, _)) => Some((cases, strs)),
                Err(e) => {
                    eprintln!("    seat gate-fit carve: {e} — keeping the train-cal gate fit");
                    None
                }
            }
        }
    }

    /// Posture-selection knobs (the deployed registry posture: selections
    /// on, cap candidates from the CLI convention). Empty
    /// `cal_select_caps` = the selection is off and the registry default
    /// cap holds.
    #[derive(Debug, Clone, Default)]
    pub struct PostureKnobs {
        pub head_select: bool,
        pub nb_select: bool,
        /// Option-conditioned selection (issue 038 T7b). Needs the
        /// `option_cond` feature; a knob set without it is a silent no-op
        /// at the seat level — the HARNESS level refuses loud (the CLI
        /// flag), so seat callers on a feature-less build get the baseline
        /// posture by construction.
        #[cfg(feature = "option_cond")]
        pub oc_select: bool,
        #[cfg(feature = "nb_ridge")]
        pub ridge_select: bool,
        /// Joint blend-genome selection (issue 038 T5). Needs `nb_scope`
        /// the same way — silent no-op at the seat level, loud at the CLI.
        pub genome_select: bool,
        /// The genome acceptance bar; `<= 0` = the house arming bar.
        pub genome_accept_margin: f64,
        pub cal_select_caps: Vec<usize>,
        /// The fused-gate RATE levers (issue 042 levers 1–2, Benches
        /// 063/066): fit the gate thresholds on the stratified selection
        /// slice (`gate_fit_selection`) and disable the score axis
        /// (`gate_distance_only`). DEFAULT OFF — the seat's shipped face
        /// is the T1.6 cal-slice fused fit, byte-identical for every
        /// existing caller. Rethink's ESC lane (Rethink Issue 017 T1)
        /// arms these: the shipped gate abstains ~100% at the deployed
        /// postures (the measured Bench-066 pathology — H1 escalation
        /// 1.000 in the arena records), so a SELECTIVE escalation set
        /// needs the rate-axis posture.
        pub gate_fit_selection: bool,
        pub gate_distance_only: bool,
        /// Issue 044 lane (rethink plan 016): the rate-targeted gate fit.
        /// `None` = the shipped ρ=30%, byte-identical; `Some(rho)` re-fits
        /// the gate at that cal-slice quantile. The rethink ESC instrument
        /// sets it through [`EscGate::fit_with`]; `esc_knobs()` itself only
        /// moves at arming.
        pub gate_rho: Option<f64>,
        /// The drafter-only correction mode (issue 079's tuning axis — the
        /// seat half of the harness `--drafter-fix` flag). DEFAULT `Off` =
        /// the shipped scores, byte-identical for every existing caller.
        /// The PUBLISHED face arms `PerByte` (the board posture: Bench 131
        /// cell 2 + the site republish `d3aeeae` — typed the only mover,
        /// every other suite digit-identical), so the seat callers that
        /// follow the published posture arm it. The correction engages
        /// only on the drafter-only path, so it is inert wherever
        /// by-name/route resolution arms.
        pub drafter_fix: crate::engine::DrafterFix,
    }

    /// The deployed modelless posture for one suite: the effective corpus
    /// cap, the FULL engine config (selected head/nb scales + the fitted
    /// fused-gate thresholds), and the selection rows for disclosure.
    pub struct SeatPosture {
        pub effective_cap: usize,
        pub cfg: EngineConfig,
        pub score_threshold: f32,
        pub distance_threshold: f32,
        pub threshold_recommendation: FusedGateRecommendation,
        pub head_selection: Option<HeadScaleSelection>,
        pub nb_selection: Option<NbSelection>,
        #[cfg(feature = "option_cond")]
        pub oc_selection: Option<super::oc_lane::OcSelection>,
        #[cfg(feature = "nb_ridge")]
        pub ridge_selection: Option<super::ridge_lane::RidgeSelection>,
        pub genome_selection: Option<genome_lane::GenomeSelection>,
        pub cap_candidates: Option<Vec<CapCandidate>>,
    }

    /// Fit the suite's deployed posture — the same [`FittedPosture`]
    /// prologue [`run_modelless`] uses, through the same code (one source
    /// of truth; the seat adds no selection of its own).
    pub fn fit_posture<const N: usize>(
        name: &str,
        s: &Seat,
        knobs: &PostureKnobs,
    ) -> Result<SeatPosture, String> {
        let spec = SUITES
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("seat: unknown suite {name}"))?;
        let inp = ModellessInput {
            spec,
            cascade_worthiness: false,
            // The seat keeps the SHIPPED posture by default (the arena's
            // published face is the T1.6 cal-slice fused fit, never a
            // lever arm) — but the rate levers are CALLER-CHOICE now
            // (Rethink Issue 017 T1's ESC gate; the defaults preserve
            // every existing caller byte-identically). The Issue-056
            // scale-coherence fit stopped being a lever at its
            // 2026-09-30 promotion (verdict round 2: the fit-on-raw /
            // apply-on-calibrated mismatch is a units bug). The seat
            // carries the fix like every other deployed surface.
            gate_fit_selection: knobs.gate_fit_selection,
            gate_distance_only: knobs.gate_distance_only,
            gate_fit_calibrated: true,
            gate_rho: knobs.gate_rho,
            // Issue 112 T4: the harness's report lever never arms on the
            // seat (the arena's gate posture is the manifest's, not a CLI
            // report); None keeps the seat byte-identical.
            gate_risk_target: None,
            // Issue 122 T2: the δ-target fit is a CLI measurement lever —
            // the seat never arms it; None keeps the seat byte-identical.
            esc_delta_fit: None,
            // Issue 079: the seat keeps the engine's INCUMBENT route law
            // (`kn_route: true` — the index-anchored arm, `4ad25df`; the
            // arena's selection surface is the instinct manifest, not a
            // reflex CLI flag), while the drafter-only correction mode is
            // CALLER-CHOICE — the published face arms PerByte (Bench 131
            // cell 2 + the `d3aeeae` site republish), so seat callers that
            // follow the published posture can arm it; `Off` (the knob's
            // default) keeps every other caller byte-identical.
            kn_route: true,
            drafter_fix: knobs.drafter_fix,
            // Issue 116: the seat never arms the route latch (the arena's
            // published face is the manifest's posture, not a CLI lever)
            // — and never the flip census either (report-only harness
            // lane; the arena's manifest posture stays untouched).
            pick_latch: None,
            route_census: false,
            // Issue 121: the seat never arms the floor lane (the arena's
            // face is the manifest posture; the floor is a harness report).
            bm25_floor: false,
            bm25_floor_stemmed: false,
            suite: &s.suite,
            train: &s.train,
            state_strs: &s.state_strs,
            cal_cases: &s.cal_cases,
            cal_state_strs: &s.cal_state_strs,
            labels: &s.labels,
            gate_fit_cases_override: s
                .gate_fit_cases
                .as_ref()
                .map(|(c, strs)| (&c[..], &strs[..])),
            want_by_type: false,
            corpus_cap_per_label: spec.corpus_cap_per_label,
            head_scale: 0.0,
            head_select: knobs.head_select,
            nb_select: knobs.nb_select,
            #[cfg(feature = "option_cond")]
            oc_select: knobs.oc_select,
            #[cfg(not(feature = "option_cond"))]
            oc_select: false,
            #[cfg(feature = "nb_ridge")]
            ridge_select: knobs.ridge_select,
            #[cfg(not(feature = "nb_ridge"))]
            ridge_select: false,
            genome_select: knobs.genome_select,
            genome_accept_margin: if knobs.genome_accept_margin > 0.0 {
                knobs.genome_accept_margin
            } else {
                HEAD_SELECT_MARGIN
            },
            cap_source_base: "registry",
            cal_select_caps: &knobs.cal_select_caps,
            pool_rows: &s.pool_rows,
            pair_head_ab: false,
            nli_feature_ab: false,
            nli_m1: false,
            #[cfg(feature = "mc_ensemble")]
            mc_ab: None,
            density_gate: false,
            set_refine: None,
            derived: None,
            suffix: None,
            leak_flags: None,
        };
        let fp = super::fit_posture_inner::<N>(&inp)?;
        Ok(SeatPosture {
            effective_cap: fp.effective_cap,
            cfg: EngineConfig {
                score_threshold: fp.score_threshold,
                distance_threshold: fp.distance_threshold,
                ..fp.default_cfg
            },
            score_threshold: fp.score_threshold,
            distance_threshold: fp.distance_threshold,
            threshold_recommendation: fp.threshold_recommendation,
            head_selection: fp.head_selected,
            nb_selection: fp.nb_selected,
            #[cfg(feature = "option_cond")]
            oc_selection: fp.oc_selected,
            #[cfg(feature = "nb_ridge")]
            ridge_selection: fp.ridge_selected,
            genome_selection: fp.genome_selected,
            cap_candidates: fp.selection.map(|c| c.rows),
        })
    }

    /// Build the suite's engine at a seat posture (the caller owns the
    /// config; [`fit_posture`] produced it). Returns the engine + the
    /// self-doc fallback labels (the Issue-039 disclosure).
    ///
    /// A seated synth corpus ([`Self::prepare_seat_with_synth`]) extends
    /// the build — gold cap first, synth beyond it, in BOTH the drafter
    /// corpus and the count tables (the V5 arm-B construction, one body
    /// with the corpus-ab lane via [`specs_corpus_extended`]). An armed
    /// option-conditioned posture refuses: the (qid, option) tables are
    /// fit from gold events the synth rows do not carry, so an extended
    /// build cannot honestly arm them (the corpus-ab lane's law).
    pub fn build_seat_engine<const N: usize>(
        name: &str,
        s: &Seat,
        cap: usize,
        cfg: EngineConfig,
    ) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String> {
        // An armed option-conditioned posture (issue 038 T7b) needs the
        // (qid, option) events — derived from the same pool rows the
        // harness feeds, filtered to the seat's own corpus pool.
        #[cfg(feature = "option_cond")]
        if cfg.oc_scale > 0.0 {
            if s.synth.is_some() {
                return Err(format!(
                    "seat-synth {name}: the posture arms the option-conditioned tables — \\\n                     the +synth corpus cannot carry them; refuse rather than mis-build"
                ));
            }
            let events = super::oc_events_for(&s.pool_rows, &s.train);
            return super::build_engine_oc_with::<N>(
                name,
                &s.train,
                &s.labels,
                cap,
                cfg,
                &[],
                &events,
            );
        }
        #[cfg(not(feature = "option_cond"))]
        let _ = name;
        if let Some(synth) = &s.synth {
            let nb_sets =
                super::nb_sets_for(f64::from(cfg.nb_scale), &s.train, &s.labels, &synth.docs);
            let (specs, fallbacks, used) = super::specs_corpus_extended(
                &s.train,
                &synth.docs,
                &s.labels,
                cap,
                synth.extra_cap,
                nb_sets.as_deref(),
            );
            let _ = used;
            return DecisionEngine::<N, EMBED_DIM>::build_specs(specs, cfg)
                .map(|e| (e, fallbacks))
                .map_err(|e| format!("engine build ({name} +synth): {e}"));
        }
        super::build_engine::<N>(name, &s.train, &s.labels, cap, cfg)
    }

    /// One question's seat answer (label space; noul is [no, yes]).
    pub struct QuestionOut {
        pub probs: Vec<f64>,
        pub pick: usize,
        pub conf: f64,
        pub abstained: bool,
    }

    /// A seat evaluation over one case set: per-case answers + per-case
    /// latency percentiles (µs, nearest-rank; tail support disclosed).
    /// `durs_us` carries the PER-CASE wall times (the hybrid's H1 total
    /// is reflex + decision, so the consumer needs the vector, not just
    /// the percentiles).
    pub struct SeatEval {
        pub cases: Vec<Vec<QuestionOut>>,
        pub durs_us: Vec<u64>,
        pub p50_us: u64,
        pub p99_us: u64,
        pub tail_support: usize,
    }

    /// Evaluate a seat engine over a case set (the harness's own eval
    /// path, determinism probe off — the caller re-runs if it wants it).
    pub fn eval_seat<const N: usize>(
        engine: &mut DecisionEngine<N, EMBED_DIM>,
        cases: &[SuiteCase],
        state_strs: &[String],
    ) -> Result<SeatEval, String> {
        let (ev, lat) = super::eval_engine(engine, cases, state_strs, false)?;
        Ok(SeatEval {
            cases: ev
                .probs
                .iter()
                .zip(ev.picks.iter())
                .zip(ev.confs.iter())
                .zip(ev.abstained.iter())
                .map(|(((probs, picks), confs), abst)| {
                    probs
                        .iter()
                        .zip(picks.iter())
                        .zip(confs.iter())
                        .zip(abst.iter())
                        .map(|(((p, k), c), a)| QuestionOut {
                            probs: p.clone(),
                            pick: *k,
                            conf: *c,
                            abstained: *a,
                        })
                        .collect()
                })
                .collect(),
            durs_us: lat.durs_us.clone(),
            p50_us: (lat.p50_ms * 1000.0).round() as u64,
            p99_us: (lat.p99_ms * 1000.0).round() as u64,
            tail_support: lat.tail_support,
        })
    }

    /// The abstain-flags face of [`eval_seat`] (reflex issue 070, lead 1):
    /// the SAME eval path with no `SeatEval` copy layer — for consumers
    /// that read only the gate's abstain flags (the ESC gate leg). The
    /// flags are `eval_seat`'s own `abstained` field verbatim
    /// (case-major, question-minor); only the dropped probs/pick/conf
    /// copies and the duration vector differ.
    ///
    /// Serve consumers should prefer [`eval_case_into`] (lead 2) — the
    /// scratch-refill face that also reuses the engine scratch, the wire
    /// request and the result vecs across requests.
    pub fn eval_seat_abstained<const N: usize>(
        engine: &mut DecisionEngine<N, EMBED_DIM>,
        cases: &[SuiteCase],
        state_strs: &[String],
    ) -> Result<Vec<Vec<bool>>, String> {
        let (ev, _lat) = super::eval_engine(engine, cases, state_strs, false)?;
        Ok(ev.abstained)
    }

    /// The eval path's reusable frame (reflex issue 070, lead 2): the
    /// engine solve scratch, the wire request, and the per-question
    /// answers in ONE caller-owned buffer. A serve consumer holds it
    /// across requests — [`eval_case_into`] refills every `String`/`Vec`
    /// in place (keep-when-equal shape), so a warm frame pays zero
    /// eval-path allocation per request. The result fields hold the LAST
    /// eval's answers and stay readable until the next call.
    ///
    /// The take/replace idiom keeps the frame out of `&mut self` methods
    /// while its answers are read:
    ///
    /// ```ignore
    /// let mut frame = std::mem::take(&mut self.eval_frame);
    /// eval_case_into(&mut self.engine, case, state, &mut frame)?;
    /// // … read frame.picks / frame.abstained …
    /// self.eval_frame = frame;
    /// ```
    pub struct CaseEvalScratch {
        sc: Scratch<EMBED_DIM>,
        req: katgpt_core::decision_wire::DecisionRequest,
        /// Per-question label-space probabilities (noul is [no, yes]).
        pub probs: Vec<Vec<f64>>,
        /// Per-question picks (forced argmax when abstained).
        pub picks: Vec<usize>,
        pub confs: Vec<f64>,
        pub abstained: Vec<bool>,
    }

    impl CaseEvalScratch {
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl Default for CaseEvalScratch {
        fn default() -> Self {
            Self {
                sc: Scratch::new(),
                req: katgpt_core::decision_wire::DecisionRequest {
                    state: String::new(),
                    questions: Vec::new(),
                },
                probs: Vec::new(),
                picks: Vec::new(),
                confs: Vec::new(),
                abstained: Vec::new(),
            }
        }
    }

    /// The scratch refill face of the eval path (reflex issue 070, lead
    /// 2): evaluates ONE case into the frame — the same request
    /// construction, noul flip, forced pick and confidence reads as
    /// [`eval_seat`] — minus every per-call allocation the frame can
    /// reuse. The determinism probe and the latency tail stay the arena
    /// path's job (the caller times the request itself).
    ///
    /// Byte-parity contract: the answers equal [`eval_seat`]'s over the
    /// one-case slice — the frozen-picks replays (instinct serve gates,
    /// rethink esc gates) assert it.
    pub fn eval_case_into<const N: usize>(
        engine: &mut DecisionEngine<N, EMBED_DIM>,
        case: &SuiteCase,
        state_str: &str,
        frame: &mut CaseEvalScratch,
    ) -> Result<(), String> {
        super::engine_request_into(case, state_str, &mut frame.req)?;
        frame.sc.prepare(case.questions.len().max(1));
        frame.picks.clear();
        frame.confs.clear();
        frame.abstained.clear();
        for slot in &mut frame.probs {
            slot.clear();
        }

        let resp = engine
            .decide_with(&frame.req, &mut frame.sc)
            .map_err(|e| format!("engine decide ({}): {e}", case.id))?;

        for (qi, (q, ans)) in case.questions.iter().zip(resp.answers.iter()).enumerate() {
            if frame.probs.len() <= qi {
                frame.probs.push(Vec::new());
            }
            let slot = &mut frame.probs[qi];
            let pick = super::answer_probs_pick(q.kind, ans, slot);
            frame.picks.push(pick);
            frame.confs.push(f64::from(ans.confidence));
            frame.abstained.push(ans.outcome.is_none());
        }
        // A longer PREVIOUS request leaves stale tail slots (the request
        // shape changed) — drop them so the next reader never sees them.
        frame.probs.truncate(frame.abstained.len());

        // The wire's `outcome.is_none()` and the engine's cause must agree
        // by construction (issue 060) — asserted against the frame's own
        // solve scratch, no Vec<AbstainCause> copy.
        debug_assert_eq!(frame.abstained.len(), frame.sc.slots.len());
        for (w, c) in frame.abstained.iter().zip(frame.sc.slots.iter()) {
            debug_assert_eq!(*w, c.cause.abstained());
        }
        Ok(())
    }

    /// The laya escalation face of G2 (cfg `laya-riir`): per-question
    /// wall latency of the pinned english checkpoint over the given
    /// cases (one discarded warmup forward first — the pre-ramp law),
    /// µs per case. LATENCY ONLY — the accuracy face of laya is the
    /// published harness row, never re-derived here.
    #[cfg(feature = "laya-riir")]
    pub fn laya_escalation_latency_us(cases: &[SuiteCase]) -> Result<Vec<u64>, String> {
        use crate::laya::config::Checkpoint;
        let agent = super::load_laya_agent("english", Checkpoint::English)?;
        if let Some(case) = cases.first() {
            agent
                .system_one(&case.state, &super::case_questions(case))
                .map_err(|e| format!("laya warmup: {e}"))?;
        }
        let mut durs = Vec::with_capacity(cases.len());
        for case in cases {
            let t0 = std::time::Instant::now();
            agent
                .system_one(&case.state, &super::case_questions(case))
                .map_err(|e| format!("laya forward ({}): {e}", case.id))?;
            durs.push(t0.elapsed().as_micros() as u64);
        }
        Ok(durs)
    }
}

/// Options for one harness run.
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub datasets_dir: PathBuf,
    /// Suite names; empty = all registered.
    pub suites: Vec<String>,
    /// Cap laya-lane questions per suite (0 = the protocol default).
    pub laya_max_questions: usize,
    /// Skip the laya lane entirely (modelless-only run).
    pub skip_laya: bool,
    /// Issue 038 T4′: also compose the cascade lane — the modelless
    /// answers stand, the calibrated fused gate's abstains escalate to
    /// each served riir-laya checkpoint. Publishes accuracy AND the
    /// escalation rate per suite (the rate is the latency claim). Needs
    /// the laya lane (mutually exclusive with `skip_laya`) and the
    /// `laya-riir` feature; needs a modelless lane (LLM-only families
    /// get an honest absence).
    pub cascade: bool,
    /// Issue 042 lever 3: gate the cascade's escalation per suite by a
    /// cal-slice worthiness probe — the escalator answers the cal questions
    /// the calibrated gate abstained on, and the suite's escalation stays
    /// armed only where it reads ≥ the forced modelless picks on that probe
    /// set (delta ≥ the margin). A negative probe disarms the suite (every
    /// abstain stands as the modelless forced pick, disclosed in the row);
    /// missing cal records / thin support stay armed with a named reason.
    /// Needs `cascade`. Default off = the landed T4′ lane, byte-identical.
    pub cascade_worthiness: bool,
    /// Issue 117 T1: the ESC-capture arm — write the cal-side outcome join
    /// (`triples.jsonl` + `captured_ids.txt` + divergence stats) into this
    /// dir while the normal cascade run proceeds. Needs `cascade` +
    /// `cascade_worthiness`. The SPLIT LAW is enforced in
    /// `esc_capture::capture` (massive_intent_en only; test ids refused).
    pub esc_capture: Option<std::path::PathBuf>,
    /// The worthiness arm bar: the probe disarms when
    /// `(escalator − modelless accuracy on the cal probe set) <` this
    /// value. Default 0.16 (issue 042 T3 (a), promoted per the issue's
    /// own trigger — a second independent lane run reproduced 10/10 at
    /// 0.16 byte-identically; the bar sits in the measured (0.150, 0.288]
    /// gap that separated every probe family, Benches 063 + 066). 0.0
    /// restores arm-at-parity.
    pub cascade_worthiness_margin: f64,
    /// Issue 046 lever 4 (`--cascade-worthiness-lcb <F>`): the
    /// support-aware arm leg — when set, a suite also arms where the
    /// cal-slice probe delta's one-sided-95% lower confidence bound ≥
    /// the floor (the Bench-063 fused family: ag_news LCB +0.0854 at
    /// n 190 arms; massive +0.0064 at n 60 and sst5 −0.0059 do not —
    /// support separates what the point-estimate margin provably
    /// cannot). Additive to `cascade_worthiness_margin`; `None` = off,
    /// byte-identical with the lever-3 lane.
    pub cascade_worthiness_lcb: Option<f64>,
    /// Issue 042 lever 1 (`--gate-fit-selection`): fit the fused-gate
    /// thresholds on the STRATIFIED selection slice (the shared held-out
    /// instrument; the probe corpus excludes the fit docs) instead of the
    /// train-tail cal slice. Dataset suites only (the synthetic/code paths
    /// keep the cal-slice fit). Default off = the shipped T1.6 posture,
    /// byte-identical.
    pub gate_fit_selection: bool,
    /// Issue 042 lever 2 (`--gate-distance-only`): disable the fused
    /// gate's score axis (threshold 0.0) — abstain/escalation runs on the
    /// corpus-distance axis alone, at its fitted ρ=30% threshold. The
    /// transfer-stable-axis lever (Bench 061: the score axis read 90–99%
    /// test abstain at the armed postures while the distance axis held
    /// ~31–32% in every posture). Default off = the shipped fused gate.
    pub gate_distance_only: bool,
    /// Issue 044 lane (rethink plan 016): the caller-choosable rate target
    /// (`gate_rho`) — `None` = the shipped ρ=30%, byte-identical; `Some(rho)`
    /// re-fits the fused gate at that cal-slice quantile (the ESC-armed
    /// postures' per-suite rhos — ESC_GATE_RHOS rethink-side). The harness
    /// CLI arm (`--gate-rho <F>`) exists so a capture/GOAT instrument can
    /// mirror an armed suite's rate posture byte-faithfully; the ESC serve
    /// lane itself still arms through the seat knobs.
    pub gate_rho: Option<f64>,
    /// Issue 056 direction 0 — PROMOTED default-on 2026-09-30 (verdict
    /// round 2, the units-bug adjudication): fit the score-axis threshold on
    /// the CALIBRATED scale the deployed gate applies — closing the
    /// fit-on-raw / apply-on-calibrated mismatch that saturation turned into
    /// 90–99% abstention or a disarmed score axis. At a monotone fit the
    /// percentile-coherent threshold reproduces the raw gate's fitted target
    /// exactly (Bench 095). `--no-gate-fit-calibrated` restores the old
    /// posture.
    pub gate_fit_calibrated: bool,
    /// Issue 112 T4 (`--gate-risk-target <alpha>`): the certified-
    /// abstention REPORT lever — the RiskTarget fit over the cal slice plus
    /// the test-half realization with its pre-registered breach read.
    /// Report-only: nothing in the served gate changes, the exit code is
    /// untouched, and `None` (the default) is byte-identical. delta is
    /// pinned at [`risk_target::RISK_TARGET_DELTA`] (0.05).
    pub gate_risk_target: Option<f64>,
    /// Issue 122 T2 (`--esc-delta-fit <triples.jsonl>`): the δ-target fit —
    /// see the doc on the input's own field. `None` = off, byte-identical.
    pub esc_delta_fit: Option<std::path::PathBuf>,
    /// Issue 079: the legacy `k == N` index-alignment route binding.
    /// Default on = the incumbent shipped behavior, byte-identical;
    /// `--no-kn-route` runs the content-bound posture (route terms arm
    /// only via by-name resolution) so both sides of the bench-128
    /// position-binding finding are measurable in one binary.
    pub kn_route: bool,
    /// Issue 079: the drafter-only correction mode (see
    /// [`ModellessInput::drafter_fix`]). Default `Off`.
    pub drafter_fix: crate::engine::DrafterFix,
    /// Issue 116 (`pick_latch` feature): arm the route-selection
    /// hysteresis latch on the modelless lane's main engine. `None` =
    /// off, byte-identical; `--pick-latch` arms the producer defaults
    /// (temperature 1.0, threshold 0.75). `#[cfg_attr]` dead-code-allowed
    /// when the feature is compiled out — the flag still refuses loud in
    /// the bin parser (the flag-does-nothing guard).
    #[cfg_attr(not(feature = "pick_latch"), allow(dead_code))]
    pub pick_latch: Option<(f32, f32)>,
    /// Issue 116 (`pick_latch` feature): arm the route-seat flip census
    /// (`--route-census`) on the modelless lane's main engine —
    /// report-only; the row lands on the lane result + stdout. Off by
    /// default (byte-identical run, no counters paid).
    #[cfg_attr(not(feature = "pick_latch"), allow(dead_code))]
    pub route_census: bool,
    /// Issue 121 (`--bm25-floor`): the BM25 lexical floor pass (report-
    /// only; the row rides every modelless lane result this run).
    pub bm25_floor: bool,
    /// Issue 151 T1 (`--bm25-floor-stemmed`, feature `snowball`): the
    /// stemmed-floor census arm — implies `bm25_floor`. Report-only;
    /// the seat never arms it. Default off = byte-identical.
    pub bm25_floor_stemmed: bool,
    /// Issue 111 T1/T2 (`--collective-worth`): the collective-worth probe
    /// — agreement-on-error lane pairs + the size-aware committee verdict
    /// over the cal slice, serialized into the worthiness verdict.
    /// Report-only; needs `cascade_worthiness` (the cal records ride it).
    /// Default off = byte-identical.
    pub collective_worth: bool,
    /// Issue 111 T3 (`--worth-ab`): the matched-cost worthiness A/B — the
    /// pre-registered GOAT question (`.issues/111`): at equal test-side
    /// escalation spend, does committee-informed arming beat delta-only
    /// arming on serving accuracy? Report-only; implies
    /// `collective_worth`; the run-level block rides `RunOutput`.
    /// Default off = byte-identical.
    pub worth_ab: bool,
    /// Also run the laya-PYTHON lane — the ORIGINAL torch reference as a
    /// subprocess oracle (measurement-only; opt-in, off by default).
    pub laya_python: bool,
    /// Also run the GLiNER comparison lane — fastino/GLiNER2.5-Decide over
    /// their gliner2 package as a JSONL subprocess oracle (Issue 029;
    /// measurement-only, off by default).
    pub gliner: bool,
    /// Also run the Bekko comparison lane — hotchpotch/bekko-system-one-v0
    /// over their BekkoSentenceTransformer runtime as a JSONL subprocess
    /// oracle (Bench 103; measurement-only, off by default; MIT — verified
    /// 2026-10-02).
    pub bekko: bool,
    /// Also run the AgentJev comparison lane (Issue 025 amendment 4 /
    /// `.issues/027`): their `jev_service` answered over HTTP
    /// (`AGENTJEV_SERVE_URL`, default `http://127.0.0.1:8149`) — their
    /// stack serves, our Rust measures (comparison lane, never a product
    /// lane). An unreachable server is a LOUD error, never a silent skip.
    /// Default off.
    pub agentjev: bool,
    /// Also run the Cloudflare Clef comparison lane (plan 011 Phase A):
    /// their Workers-AI-hosted decision models behind an operator-run
    /// loopback TLS forwarder (`CLEF_SERVE_URL`, default
    /// `http://127.0.0.1:8791`) — the agentjev shape; missing creds
    /// (`CLEF_ACCOUNT_ID`/`CLEF_RUN_PATH`) refuse at lane construction,
    /// and the spend ceiling `CLEF_SMOKE_MAX_CASES` (default 50) bounds
    /// undisclosed pricing. Default off.
    pub clef: bool,
    /// Also run the clef lane in its LOCAL in-process ANE arm (plan 619
    /// T3.1): clef-text-0.6b on the Neural Engine through the
    /// `riir-infer-clef` substrate (feature `clef-ane`, macOS). The
    /// `--clef-local` flag sets this AND implies the lane runs (the arm
    /// is selected by `CLEF_LOCAL=1` inside `ClefArm::from_env`, so the
    /// runner loop stays shared). Default off.
    pub clef_local: bool,
    /// Also run the OpenThai comparison lane (Plan 003 Phase 2): their
    /// `openthai_systemone` service answered over HTTP
    /// (`OPENTHAI_SERVE_URL`, default `http://127.0.0.1:8000`) — the
    /// agentjev shape, the first Thai+English specialist in the family.
    /// An unreachable server is a LOUD error, never a silent skip.
    /// Default off.
    pub openthai: bool,
    /// Also run the Drex DLM comparison lane (Issue 073, from
    /// `.research/008`): Nace.AI's open-weights 8B diffusion-LM decision
    /// model over the TypeSafe `/v1/systemone` wire at `DREX_SERVE_URL`.
    /// CC BY-NC weights: measurement only, never a product lane, never a
    /// distill teacher. An unreachable server is a LOUD error, never a
    /// silent skip. Default off.
    pub drex: bool,
    /// Also run the LiquidAI d1 comparison lane (Issue 078, from
    /// `.research/009`): d1-3B over their official
    /// `/decisions/v1/systemone` wire at `D1_SERVE_URL` (our reference
    /// stdlib server over their in-repo `D1Model`). License
    /// `other`/lfm1.0: measurement only, never a product lane. An
    /// unreachable server is a LOUD error, never a silent skip. Default
    /// off.
    pub d1: bool,
    /// Also run the pplx-decider comparison lane (Issue 082): Perplexity's
    /// `pplx-decider-v1.1-27b` (Apache-2.0, UNGATED — the JDI 2026-10-07
    /// #1; teacher-eligible unlike drex/d1) served through their autojev
    /// server over the TypeSafe `/v1/systemone` wire at `PPLX_SERVE_URL`
    /// (default `http://127.0.0.1:8793`; serve their side with
    /// `PORT=8793`). Local-serve posture only (the hosted posture is
    /// owner-gated and never pooled — the clef law); the read decides
    /// teacher candidacy (riir-train 623). An unreachable server is a
    /// LOUD error, never a silent skip. Default off.
    pub pplx: bool,
    /// Also run the vLLM-SR d3 comparison lane (riir-train 629 T2): the
    /// JDI board's `vLLM-SR d3 (27B)` (Apache-2.0, UNGATED —
    /// teacher-eligible; tag v3.1.0, Qwen3.8-27B backbone + 256-code
    /// readout, the pplx head class) served through their `d3_server.py`
    /// on the same `/v1/systemone` wire at `D3_SERVE_URL` (default
    /// `http://127.0.0.1:8794`; serve their side with `--port 8794`).
    /// The JDI-panel scoring read: the per-family spot check vs the
    /// board's published numbers gates the teacher captures (the
    /// lossy-surface law — an unreachable server is a LOUD error, never
    /// a silent skip). Default off.
    pub d3: bool,
    /// Also run the Jeva comparison lane (Issue 090 B1, feeding
    /// riir-train 632): `LIQIIIII/Jeva-4B` (arXiv:2610.18773; weights
    /// license UNDECLARED — measurement + teacher-capture posture,
    /// adoption fail-closed per 632 T0) served by OUR reference server
    /// `scripts/jeva_server.py` at `JEVA_SERVE_URL` (default
    /// `http://127.0.0.1:8095`). An unreachable server is a LOUD error,
    /// never a silent skip. Default off.
    pub jeva: bool,
    /// Also run the StartLux-Decision comparison lane (Issue 095, feeding
    /// riir-train 635 T3): board #1 (`startlux-models/StartLux-Decision-
    /// v1.1-27B-Instant`; weights CC BY-NC 4.0 → DECLARED-NC RESTRICTED —
    /// capture-for-measurement + teacher-capture, adoption fail-closed per
    /// 635 T0) served by THEIR Apache-2.0 engine `startlux-decide` over
    /// llama.cpp on the same `/v1/systemone` wire as pplx/d3 at
    /// `STARTLUX_SERVE_URL` (default `http://127.0.0.1:8090`). The health
    /// handshake GATES the bidirectional Instant posture (a causal/off
    /// serve misreads the checkpoint — refusal names the boot line). An
    /// unreachable server is a LOUD error, never a silent skip. Default
    /// off.
    pub startlux: bool,
    /// Also run the mammoth/elephant hosted comparison lane (rethink Issue
    /// 032 T10 / Research 012): Base Labs' mammoth-1 (the JDI 0.4.1
    /// board-#1, MIT) or elephant-1 on Baseten Model APIs — reached ONLY
    /// through the operator-run loopback TLS forwarder (the clef A0 law) at
    /// `MAMMOTH_SERVE_URL` (default `http://127.0.0.1:8793`) with
    /// `MAMMOTH_API_TOKEN` set (or `MAMMOTH_FORWARDER_AUTH=1`). The
    /// handshake is ONE minimal noul probe; the spend ceiling defaults to
    /// 50 cases (free week ≠ unmetered); MEASUREMENT-ONLY — no RIDT arm (the
    /// T10.2 law: API outputs never enter a capture artifact). An
    /// unreachable/unused-cred lane is a LOUD error, never a silent skip.
    /// Default off.
    pub mammoth: bool,
    /// Also run the elephant-1 SELF-HOSTED comparison lane (rethink Issue
    /// 032 T10.2 / Research 012 — the LOCAL-FIRST law): Base Labs'
    /// elephant-1 (9B, JDI 0.4.1 board #4 public print 72.24, MIT) served
    /// by OUR reference `scripts/elephant_server.py` over their qev runtime
    /// at `ELEPHANT_SERVE_URL` (default `http://127.0.0.1:8096`). The
    /// spend ceiling defaults to 50 cases (`ELEPHANT_ALLOW_UNCAPPED=1`
    /// records the local zero-marginal-cost posture — the panel and the
    /// capture passes ride it). An unreachable server is a LOUD error,
    /// never a silent skip. Default off.
    pub elephant: bool,
    /// Also run the Cyborg-LM comparison lane (Issue 148, from reflex
    /// Research 021 track A): the published Gemma-3-270M block-replacement
    /// checkpoints (Gemma Model Derivatives — MEASUREMENT-ONLY, adoption
    /// fail-closed) through THEIR engine's `cyborg-clm rollouts` batch
    /// interface as a JSONL subprocess (GPL-3.0 engine, external process
    /// only). The engine root defaults to `.raw/cyborg-language-models`
    /// (`CYBORG_ROOT`); the bring-up recipe + the config footguns live in
    /// Issue 148. The spend ceiling defaults to 50 cases per suite
    /// (`CYBORG_ALLOW_UNCAPPED=1` records the local posture). A missing
    /// engine is a LOUD construction refusal, never a silent skip. Default
    /// off.
    pub cyborg: bool,
    /// Also run the OpenDecider-nano self-hosted comparison lane (rethink
    /// Issue 038 / Research 013 — the third encoder-candidate's P0
    /// admission rig): their `opendecider serve` (pip
    /// `opendecider[serve]`, Jev-compatible `/v1/systemone`) at
    /// `OPENDECIDER_SERVE_URL` (default `http://127.0.0.1:8000`), 0.8 GB
    /// weights, CPU-runnable. The handshake is ONE minimal noul probe; the
    /// spend ceiling defaults to 50 cases (`OPENDECIDER_ALLOW_UNCAPPED=1`
    /// records the local zero-marginal-cost posture — the P0's 400-case
    /// read rides it). The wire-smoke runs on TRAIN rows only (the 038
    /// gate). Default off.
    pub opendecider: bool,
    /// Also run the SenseNova-Loop-9B self-hosted comparison lane (reflex
    /// Issue 134 / rethink Issue 068's local-teacher cell): SenseTime's
    /// qwen3.5-family looped transformer (Apache-2.0, teacher-eligible)
    /// served by the OpenSenseNova/llama.cpp FORK @ `24ea7bb7` over
    /// llama-server's OpenAI chat-completions wire — the repo's first
    /// non-SystemOne teacher — at `SENSENOVA_SERVE_URL` (default
    /// `http://127.0.0.1:18080`, the 068 probe's recorded scratch port).
    /// The no-creds gate is the explicit `SENSENOVA_AUTH_OK=1` + the
    /// model id + the quant stamp (`SENSENOVA_DEVICE`, the lossy-surface
    /// law); the handshake is a REAL decide round (the fork's only health
    /// surface is the completions route); the spend ceiling defaults to
    /// 50 cases (`SENSENOVA_ALLOW_UNCAPPED=1` records the local
    /// zero-marginal-cost posture). MEASUREMENT-ONLY — no RIDT arm (the
    /// mammoth T10.2 law inherited). An unreachable/una­cknowledged lane
    /// is a LOUD error, never a silent skip. Default off.
    pub sensenova: bool,
    /// Also run the PAW comparison lane (Issue 033): ProgramAsWeights
    /// compiled per specced suite, answered over their hosted REST via a
    /// `curl` subprocess (`src/lanes/paw.rs`). Default off.
    pub paw: bool,
    /// Also run the PAW Posture B lane (Issue 033): the SAME compiled
    /// programs answered through their LOCAL llama.cpp runtime as a Python
    /// subprocess oracle (`src/lanes/paw_local.rs`, the gliner-lane
    /// shape). Never compiles — reads the hosted lane's cache. Default
    /// off.
    pub paw_local: bool,
    /// Override every dataset suite's per-label corpus cap (0 = the
    /// registry defaults). MEASUREMENT-ONLY — the acc-vs-cap lever sweep
    /// (Issue 013 lever 1); a published table must state the override or
    /// read against the registry posture, never mix the two. Mutually
    /// exclusive with [`RunOptions::cal_select_caps`] (one pins the cap,
    /// the other selects it).
    pub corpus_cap_override: usize,
    /// Cal-slice cap-selection candidates (Issue 013 lever-1 protocol
    /// plumb). Empty = off. Non-empty = for every eligible dataset suite,
    /// accuracy is measured at each candidate (plus the registry default)
    /// on a label-STRATIFIED selection slice drawn from the pool region —
    /// the registry cal slice itself is label-clustered (the mirrors store
    /// rows label-grouped) and cannot rank caps — the argmax cap is
    /// selected on that slice ONLY, and the test split is read once at the
    /// selected cap. The selection table rides the suite's result row.
    /// Mutually exclusive with [`RunOptions::corpus_cap_override`].
    pub cal_select_caps: Vec<usize>,
    /// Run the Issue-013 lever-3 pair-head A/B arm: per suite, arm the
    /// top confusion pairs from CAL-slice mispredictions, fit diagonal-LDA
    /// heads from the pair's corpus docs, and re-decide questions whose
    /// engine top-2 matches an armed pair. Report-only (a result-row
    /// record, never a gate); the test split is read once. Default off.
    pub pair_head_ab: bool,
    /// Issue 044 T3: run the modelless NLI pair-feature head A/B
    /// (`--nli-feature-ab`): closed-form diagonal-LDA over lexical
    /// premise/hypothesis pair features, fitted on the CAL slice, one test
    /// read under head-alone + two blend postures + the G1-constrained
    /// blend posture (Bench 069 protocol: λ selected cal-side under the
    /// pre-registered calibration constraint, both G1 triples at the
    /// read). Report-only
    /// (a result-row record, never a gate); premise/hypothesis-shaped
    /// suites only — a loud skip elsewhere. Default off.
    pub nli_feature_ab: bool,
    /// Issue 047 M1 (`--nli-m1`): run the xnli VALIDATION-slice reopen
    /// lane — pick/confidence separation with an agreement gate, the
    /// pre-registered posture of `.plans/006_nli_m1_reopen.md` (R1–R6
    /// binding; the pass reads `xnli_en_val` ONLY and loud-skips
    /// everything else, so the spent test split is structurally
    /// unreachable). Default off.
    pub nli_m1: bool,
    /// Issue 055 / Plan 008 T5 (`--mc-ab`; needs the `mc_ensemble` feature —
    /// without it the flag refuses as unknown, loud): run the seeded-MC
    /// distributional-layer A/B on every modelless suite — rejection
    /// ranking (u_pair vs the fused-gate confidence at matched coverage) +
    /// the histogram's decision rules (majority / mean / LCB-λ), knobs
    /// selected cal-side. Report-only; the test split is read once. Default
    /// off.
    #[cfg(feature = "mc_ensemble")]
    pub mc_ab: bool,
    /// `--mc-samples N` — total MC samples per case INCLUDING the
    /// unperturbed legacy run (default 8 = the G2 gate's N; 0 → default).
    #[cfg(feature = "mc_ensemble")]
    pub mc_samples: usize,
    /// `--mc-p-drop P` — pin the dropout probability, skipping the cal-side
    /// sweep (the selection table then carries the pinned row only). Must
    /// lie in (0, 0.5].
    #[cfg(feature = "mc_ensemble")]
    pub mc_p_drop: Option<f32>,
    /// `--mc-lambda L` — pin the LCB λ, skipping the cal-side λ sweep. ≥ 0.
    #[cfg(feature = "mc_ensemble")]
    pub mc_lambda: Option<f32>,
    /// Plan 621 Phase 5 T5.1 (`--probe-delta-ab`; needs the
    /// `probe_delta_ab` feature — without it the flag refuses loud naming
    /// the rebuild): arm the paired counterfactual ΔV certification on the
    /// `--corpus-ab` lane — katgpt-core `state_probe` over the discordant
    /// pairs (the sign test at ε = 0.5 + the adaptive-N disclosure).
    /// Report-only; the V5 paired-LB95 gate law is unchanged. Default off.
    #[cfg(feature = "probe_delta_ab")]
    pub probe_delta_ab: bool,
    /// Plan 627 / Issue 090 C2 (`--set-refine-ab`; needs the `set_refine`
    /// feature — without it the flag refuses loud naming the rebuild):
    /// run the set-conditioned state refinement's paired A/B on every
    /// modelless suite — the refined engine vs the shipped posture, one
    /// frozen read, flip decomposition + Δ accuracy with a paired LCB95.
    /// Report-only. Default off.
    #[cfg(feature = "set_refine")]
    pub set_refine_ab: bool,
    /// `--set-refine-gamma F` — pin the refinement gate scale (0/negative
    /// → the 1.0 default; the kernel-side working envelope measured at
    /// katgpt-rs Plan 627 T1 is γ 0.8–1.5).
    #[cfg(feature = "set_refine")]
    pub set_refine_gamma: f32,
    /// `--set-refine-tau F` — pin the refinement gate temperature (0/
    /// negative → the 0.5 default; envelope τ 0.4–0.7).
    #[cfg(feature = "set_refine")]
    pub set_refine_tau: f32,
    /// Plan 015 (`--derived-ab <recipe.json>`): the derived lane's
    /// per-suite recipes — the harness loads the file ONCE (parse
    /// refusals name their line), and the arm seats per suite off the
    /// matching recipe row. None = the arm is off (the default).
    pub derived_ab: Option<crate::harness::derived_recipe::RecipeFile>,
    /// `--derived-ledger <path>` — the frozen-read ledger's file (the
    /// durable second-read refusal record). None = the lane default
    /// (`.benchmarks/derived_read_ledger.json`).
    pub derived_ledger: Option<PathBuf>,
    /// `--derived-new-holdout` — declare a NEW holdout for this run: a
    /// prior (suite, split) ledger entry no longer refuses, and the new
    /// entry discloses the record it superseded. Never a default.
    pub derived_new_holdout: bool,
    /// Issue 146: `--suffix-correction <dir>` — the suffix-correction
    /// arm's table directory (per-suite `<suite>.suffix_table.json`
    /// fitted out-of-tree by engramer-rs). None = the arm is off (the
    /// default). MEASUREMENT-ONLY: post-hoc on the harness's own eval
    /// surface; the engine and the serving path are untouched.
    pub suffix_correction: Option<PathBuf>,
    /// `--suffix-ledger <path>` — the suffix lane's frozen-read ledger
    /// file. None = the lane default (`.benchmarks/suffix_read_ledger.json`).
    pub suffix_ledger: Option<PathBuf>,
    /// `--suffix-new-holdout` — declare a NEW holdout for this run (same
    /// law as the derived lane's flag). Never a default.
    pub suffix_new_holdout: bool,
    /// Fitted per-label head blend scale for the modelless lane (issue 030
    /// lever 4; `--head-scale`). 0.0 = OFF — the byte-identical pre-head
    /// posture and the published baseline. MEASUREMENT-ONLY knob: a run at
    /// a non-zero scale is a different engine posture and MUST be
    /// disclosed (`RunMeta::head_posture`) — never silently mixed into a
    /// published table. Mutually exclusive with [`RunOptions::head_select`]
    /// (one pins the scale, the other selects it).
    pub head_scale: f32,
    /// Cal-slice head-scale selection (issue 030 lever 4; `--head-select`):
    /// per eligible dataset suite, accuracy per ladder candidate (0 / 0.5 /
    /// 1 / 2) on the CAL slice (forced, ties → 0 = off), argmax picked
    /// there ONLY, test read once at the selected posture — the same
    /// protocol the cap selection and the threshold fit follow. Per-row
    /// candidates + selection ride the result. Mutually exclusive with a
    /// non-zero [`RunOptions::head_scale`].
    pub head_select: bool,
    /// Cal-slice count-table selection (issue 038 T1; `--nb-select`): per
    /// eligible dataset suite, (scale × α) candidates scored on the
    /// stratified selection slice under the heads' promotion bar, test read
    /// once; also emits the SEPARATE transductive column wherever the
    /// tables end up armed. Needs the `nb_scope` feature (a loud error
    /// without it, never a silent no-op).
    pub nb_select: bool,
    /// Cal-slice option-conditioned selection (issue 038 T7b;
    /// `--oc-select`): per eligible dataset suite, the (qid, option) table
    /// scale selected on the stratified selection slice under the heads'
    /// promotion bar, test read once. Needs the `option_cond` feature (a
    /// loud error without it, never a silent no-op). Default off.
    pub oc_select: bool,
    /// Cal-slice ridge-readout selection (issue 038 T7a; `--ridge-select`):
    /// the NBSVM closed-form ridge readout scale, selected on the same
    /// slice under the same promotion bar; λ fixed at the probe's 10.0
    /// (a λ ladder multiplies the O(k³)-per-class fit cost). Needs the
    /// `nb_ridge` feature (a loud error without it). Default off.
    pub ridge_select: bool,
    /// Cal-slice JOINT blend-genome selection (issue 038 T5;
    /// `--genome-select`): seeds from the composed greedy posture (cap →
    /// head → nb → oc → ridge) and refines the scoring-time scale
    /// coordinates `{route, head, nb(+α,+view), oc, ridge}` TOGETHER on
    /// the stratified selection slice — coordinate descent, moves gated
    /// by a noise-floor margin, the walk end gated by the same 5 pt
    /// promotion bar as the per-lever lanes; test read once at the walk
    /// end. Needs the `nb_scope` feature (a loud error without it).
    /// Default off.
    pub genome_select: bool,
    /// The genome walk's acceptance-vs-seed bar (issue 038 T5;
    /// `--genome-accept-margin`). `<= 0` resolves to the house arming bar
    /// (a 0 margin would accept any +1-question wiggle — never a default).
    /// Default 0.05.
    pub genome_accept_margin: f64,
    /// Issue 066: run the fused-abstain DENSITY-half A/B (report-only;
    /// `--density-gate`). Needs the `density_gate` feature — an explicit
    /// flag without it is a LOUD error, never a silent skip. Default off
    /// = the shipped fused gate, byte-identical.
    pub density_gate: bool,
    /// Also run the CLM comparison lane (Issue 019 T3 / `.issues/027`):
    /// the external Contrastive-LM reference answered over HTTP
    /// (`clm-serve` at `CLM_SERVE_URL`, default `http://127.0.0.1:8700`)
    /// — their stack serves, our Rust measures (comparison lane, never a
    /// product lane). Needs the `clm-lane` feature; an explicit flag
    /// without it, or an unreachable server, is a LOUD error, never a
    /// silent skip. Default off.
    pub clm: bool,
    /// Issue 072 (`--dump-items`; rethink 028 T1's instrument): persist the
    /// per-item outcome records every lane already materialized in memory
    /// to `<out>/items/<suite>.jsonl` (one JSONL line per answered
    /// (one JSONL line per answered
    /// question; join key `(case_id, q_idx)`). Measurement-only: no lane
    /// behavior changes, `results.json` stays byte-identical. Default off
    /// = no file written (the records are still built — the same walk the
    /// metrics read — and dropped).
    pub dump_items: bool,
    /// Issue 100 T1 (`--robust-ab`): re-read every armed lane on the echo
    /// gates' word-dropout ladder and report per-lane degradation + the
    /// encoder-vs-modelless delta-of-deltas. Report-only; default off =
    /// `results.json` byte-identical.
    pub robust_ab: bool,
    /// Issue 100 T2 (`--label-smooth-ab`): the label-irregularity axis —
    /// graph-smooth the modelless working-set labels (sigmoid-weighted
    /// kNN consensus) and re-read the modelless lane. Report-only.
    pub label_smooth_ab: bool,
}

impl RunOptions {
    /// The no-flags CLI posture: every optional comparison lane, probe,
    /// and selection lever OFF; the promoted engine defaults ON
    /// (`gate_fit_calibrated`, `kn_route`); measurement margins at their
    /// house values. THE single struct-literal home for `RunOptions` —
    /// `harness_main` resolves its no-flags base through this constructor,
    /// and out-of-repo consumers (instinct's A0 drift pin) build on it
    /// instead of enumerating fields, so a lane field added upstream is
    /// off-by-construction downstream and never an E0063 break there
    /// (instinct issue 023, the pplx → d3 → jeva lineage). Posture deltas
    /// are the caller's explicit overrides on the returned value.
    pub fn lanes_off(datasets_dir: PathBuf, suites: Vec<String>) -> Self {
        Self {
            datasets_dir,
            suites,
            laya_max_questions: 0,
            skip_laya: false,
            dump_items: false,
            robust_ab: false,
            label_smooth_ab: false,
            cascade: false,
            cascade_worthiness: false,
            esc_capture: None,
            // Issue 042 T3 (a), promoted per the issue's own trigger (a second
            // independent lane run reproduced 10/10 at 0.16 — byte-identical
            // probe deltas, recorded in the 042 HISTORY row): the measured
            // arm bar sits in the (0.150, 0.288] gap that separated every
            // probe family measured (Bench 063 fused, Bench 066 distance +
            // combined). An explicit --cascade-worthiness-margin overrides.
            cascade_worthiness_margin: 0.16,
            // Issue 046 lever 4: the support-aware arm leg — off by default
            // (byte-identical with the lever-3 lane).
            cascade_worthiness_lcb: None,
            gate_fit_selection: false,
            gate_distance_only: false,
            // Issue 044 lane — the caller-choosable rate target is OFF by
            // default (None = the shipped ρ=30%, byte-identical);
            // `--gate-rho <F>` arms it (the ESC-armed postures' per-suite
            // rhos, ESC_GATE_RHOS rethink-side).
            gate_rho: None,
            // Issue 056 direction 0 — PROMOTED default-on 2026-09-30 (verdict
            // round 2, the units-bug adjudication): the gate-fit probe observes
            // on the SAME scale the deployed gate applies. At a monotone fit the
            // percentile-coherent threshold reproduces the raw gate's fitted
            // target exactly, so this can never lose to the pre-calibration
            // baseline. `--no-gate-fit-calibrated` restores the old
            // fit-on-raw/apply-on-calibrated posture for measurement.
            gate_fit_calibrated: true,
            // Issue 112 T4 — the certified-abstention REPORT lever is OFF
            // by default (byte-identical; `--gate-risk-target <alpha>` arms
            // it; delta pinned at risk_target::RISK_TARGET_DELTA).
            gate_risk_target: None,
            // Issue 122 T2 — the δ-target fit is OFF by default
            // (byte-identical; `--esc-delta-fit <triples.jsonl>` arms it).
            esc_delta_fit: None,
            // Issue 079 — the legacy `k == N` index-alignment route binding is
            // the incumbent default; `--no-kn-route` runs the content-bound
            // posture (route terms arm only via by-name resolution) so both
            // sides of the bench-128 position-binding finding are measurable
            // in one binary.
            kn_route: true,
            // Issue 079 — the drafter-only corrections are OFF by default (the
            // shipped scores, byte-identical); `--drafter-fix <mode>` arms one
            // for the content-bound posture's tuning axis.
            drafter_fix: crate::engine::DrafterFix::Off,
            // Issue 116 — the route hysteresis latch is OFF by default
            // (byte-identical; `--pick-latch` arms the producer defaults).
            pick_latch: None,
            // Issue 116 — the flip census is OFF by default (report-only
            // when armed; `--route-census`).
            route_census: false,
            // Issue 121 — the BM25 floor lane is OFF by default
            // (report-only; `--bm25-floor` arms it).
            bm25_floor: false,
            // Issue 151 — the stemmed-floor census arm is OFF by default
            // (report-only; `--bm25-floor-stemmed` arms it and implies
            // the floor lane).
            bm25_floor_stemmed: false,
            // Issue 111 T1/T2 — the collective-worth probe is OFF by
            // default (report-only; needs `--cascade --cascade-worthiness`;
            // `--collective-worth` arms it).
            collective_worth: false,
            // Issue 111 T3 — the matched-cost worthiness A/B is OFF by
            // default (report-only; implies `collective_worth`;
            // `--worth-ab` arms it).
            worth_ab: false,
            laya_python: false,
            clm: false,
            gliner: false,
            bekko: false,
            agentjev: false,
            clef: false,
            openthai: false,
            drex: false,
            d1: false,
            pplx: false,
            d3: false,
            jeva: false,
            startlux: false,
            mammoth: false,
            elephant: false,
            cyborg: false,
            opendecider: false,
            sensenova: false,
            paw: false,
            paw_local: false,
            clef_local: false,
            corpus_cap_override: 0,
            cal_select_caps: Vec::new(),
            pair_head_ab: false,
            nli_feature_ab: false,
            nli_m1: false,
            #[cfg(feature = "mc_ensemble")]
            mc_ab: false,
            #[cfg(feature = "mc_ensemble")]
            mc_samples: 0,
            #[cfg(feature = "mc_ensemble")]
            mc_p_drop: None,
            #[cfg(feature = "mc_ensemble")]
            mc_lambda: None,
            head_scale: 0.0,
            head_select: false,
            nb_select: false,
            oc_select: false,
            ridge_select: false,
            genome_select: false,
            genome_accept_margin: 0.05,
            density_gate: false,
            #[cfg(feature = "probe_delta_ab")]
            probe_delta_ab: false,
            #[cfg(feature = "set_refine")]
            set_refine_ab: false,
            #[cfg(feature = "set_refine")]
            set_refine_gamma: 0.0,
            #[cfg(feature = "set_refine")]
            set_refine_tau: 0.0,
            // Plan 015: the derived lane's arm is OFF by default (no
            // recipes, the lane-default ledger path, no holdout declare).
            derived_ab: None,
            derived_ledger: None,
            derived_new_holdout: false,
            // Issue 146: the suffix-correction arm is OFF by default (no
            // table dir, the lane-default ledger path, no holdout declare).
            suffix_correction: None,
            suffix_ledger: None,
            suffix_new_holdout: false,
        }
    }

    /// Issue 146: the suffix-correction arm's wiring (table dir + ledger
    /// This suite's derived arm (`--derived-ab`): the matching recipe row
    /// + the ledger posture. None when the flag is off or no recipe row
    ///   names this suite (the arm is silent for it — the other suites run
    ///   unchanged).
    pub fn derived_arm(&self, suite: &str) -> Option<derived_lane::DerivedArm<'_>> {
        let file = self.derived_ab.as_ref()?;
        let recipe = file.recipes.iter().find(|r| r.suite == suite)?;
        Some(derived_lane::DerivedArm {
            recipe,
            ledger_path: self
                .derived_ledger
                .clone()
                .unwrap_or_else(|| PathBuf::from(".benchmarks/derived_read_ledger.json")),
            new_holdout: self.derived_new_holdout,
        })
    }

    /// Issue 146: the suffix-correction arm's wiring (table dir + ledger
    /// posture). Per-suite gating lives in the pass — a suite whose table
    /// file is absent refuses loud (the arm is armed for the RUN, not
    /// seated per suite).
    pub fn suffix_arm(&self) -> Option<suffix_correction::SuffixArm> {
        let table_dir = self.suffix_correction.as_ref()?;
        Some(suffix_correction::SuffixArm {
            table_dir: table_dir.clone(),
            ledger_path: self
                .suffix_ledger
                .clone()
                .unwrap_or_else(|| PathBuf::from(suffix_correction::DEFAULT_LEDGER_PATH)),
            new_holdout: self.suffix_new_holdout,
        })
    }
}

// ── misc ────────────────────────────────────────────────────────────────

fn iso8601_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, mi, se) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant's algorithm).
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{se:02}Z")
}

fn git_sha() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn hostname() -> String {
    let env_override = std::env::var("REFLEX_BENCH_HOST").ok();
    let uname = std::process::Command::new("uname")
        .arg("-n")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    host_label(env_override.as_deref(), uname.as_deref())
}

/// Bench 082 — the runner-side host-label REFUSAL. A row whose host
/// would be `unknown` is a phantom-host row: the bench-site merge keys
/// rows by host, and `publish_bench.py` refuses `unknown` at load (the
/// relabel incident — reflex-site `74b49e4`), so the row could never
/// publish — the failure belongs HERE, at row birth, naming the exact
/// remedy. The 4090 measured case: `uname -n` does not resolve in the
/// probe there, so an unset label used to land as `unknown` and needed
/// a hand relabel. Only the harness META path calls this — the pure
/// `host_label` law (precedence + the blank-guard) is unchanged and
/// stays unit-pinned.
fn hostname_refusing_unknown() -> String {
    let label = hostname();
    if label == PHANTOM_HOST_SENTINEL {
        eprintln!(
            "REFUSING to mint a bench row with host '{}' — set \
             REFLEX_BENCH_HOST=<descriptive-label> (e.g. 4090-windows) and re-run; \
             the bench-site merge keys rows by host and refuses '{}' at publish",
            PHANTOM_HOST_SENTINEL, PHANTOM_HOST_SENTINEL
        );
        std::process::exit(2);
    }
    label
}

/// Bench 082 — the degenerate host label. One home, keyed on by BOTH
/// the runner-side refusal below and the reflex-site publisher's load
/// gate; the sentinel test pins the two layers together.
pub(crate) const PHANTOM_HOST_SENTINEL: &str = "unknown";

/// Resolve the run's host label (Issue 018 T5). `REFLEX_BENCH_HOST`
/// overrides the machine's `uname -n`: the bench-site merge keys rows by
/// host, and a uname name is not self-describing there (`shikuwa` says
/// nothing about silicon or platform; `4090-windows` does). An empty or
/// whitespace-only override is IGNORED (falls back to uname), never an
/// empty label — a blank host row would silently corrupt the merge key.
fn host_label(env_override: Option<&str>, uname: Option<&str>) -> String {
    match env_override.map(str::trim).filter(|s| !s.is_empty()) {
        Some(h) => h.to_string(),
        None => match uname.map(str::trim).filter(|s| !s.is_empty()) {
            Some(n) => n.to_string(),
            None => PHANTOM_HOST_SENTINEL.to_string(),
        },
    }
}

#[cfg(test)]
mod host_label_tests {
    //! Issue 018 T5 — the host-label override law. Pure over its inputs so
    //! the precedence (override > uname > "unknown") and the blank-guard
    //! are pinned without touching process env. Bench 082 adds the
    //! runner refusal one layer up (`hostname_refusing_unknown`): the
    //! meta paths exit 2 on the `"unknown"` fallthrough instead of
    //! minting a phantom-host row — this module pins the string that
    //! refusal keys on so the two layers cannot drift apart silently.

    use super::host_label;

    #[test]
    fn override_wins_over_uname() {
        assert_eq!(
            host_label(Some("4090-windows"), Some("shikuwa")),
            "4090-windows"
        );
    }

    #[test]
    fn blank_override_falls_back_to_uname() {
        assert_eq!(host_label(Some("   "), Some("shikuwa")), "shikuwa");
        assert_eq!(host_label(Some(""), Some("shikuwa")), "shikuwa");
    }

    #[test]
    fn no_inputs_is_unknown_never_empty() {
        assert_eq!(host_label(None, None), "unknown");
        assert_eq!(host_label(None, Some("  ")), "unknown");
    }

    /// Bench 082 — `"unknown"` is the exact sentinel the meta-path
    /// refusal (and the reflex-site publisher) keys on. A rename here
    /// without the matching edits would silently re-open the
    /// phantom-host class; this arm fails loud first.
    #[test]
    fn unknown_is_the_phantom_host_sentinel_both_layers_key_on() {
        const SENTINEL: &str = "unknown";
        assert_eq!(host_label(None, None), SENTINEL);
        assert_eq!(super::PHANTOM_HOST_SENTINEL, SENTINEL);
    }
}

#[cfg(test)]
mod issue88_pins {
    //! Issue 088 adjudication (2026-10-14): the mmlupro_jdi eval sample
    //! IS the documented hash-order law — executed under the HOUSE fold
    //! (multiplier 2³⁶+435, a transcribed FNV-1a prime; see
    //! `jdi_row_identity_hash`). These pins hold the end-to-end runtime
    //! chain (load_rows → stratified_split → build → cases_digest) against
    //! the recorded population identity, so any drift in the chain or a
    //! future prime "fix" fails loud instead of silently re-keying every
    //! recorded JDI number.

    /// The served gold sequence the 4090 lane observed (Bench 143) and this
    /// chain reproduces byte-identically on the canonical pool.
    const SERVED_FIRST_12_GOLDS: [usize; 12] = [7, 9, 5, 6, 2, 2, 1, 7, 0, 0, 0, 6];

    #[test]
    fn mmlupro_runtime_chain_serves_the_recorded_sample() {
        let dir = std::path::Path::new(".raw/datasets");
        if !dir.join("mmlupro_jdi").exists() {
            eprintln!("SKIP: no .raw/datasets pool beside the repo (fetch first)");
            return;
        }
        let eval_rows =
            super::load_rows(&dir.join("mmlupro_jdi"), "test").expect("load mmlupro test split");
        let n = eval_rows
            .get("rows")
            .and_then(|r| r.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        assert_eq!(n, 12_032, "the canonical mmlupro_jdi test population");
        let split = crate::harness::suites::stratified_split(&eval_rows, "mmlupro_jdi", 2000);
        assert_eq!(split.n_picks, 2000);
        let suite = super::build_mmlupro_jdi(&split.front, 0);
        assert_eq!(suite.cases.len(), 2000);
        let golds: Vec<usize> = suite.cases.iter().take(12).map(|c| c.gold[0].idx).collect();
        assert_eq!(golds, SERVED_FIRST_12_GOLDS, "the served gold sequence");
        // The manifest §15 population-identity pin — now known to be the
        // HOUSE fold, not canonical fnv1a64 (Issue 088).
        assert_eq!(
            super::cases_digest("mmlupro_jdi", &suite.cases),
            "fnv1a64-6a2d24628ce7b916"
        );
    }
}

#[cfg(test)]
mod drex_conf_readout_tests {
    //! Issue 076 T2 — the Drex lane's per-kind confidence cells + the
    //! split-half conformal floor companion, known-answer-tested: the
    //! kind split (noul never a cell), the occupancy floor, and the
    //! split halves (first calibrates, second is audited).

    use super::*;
    use crate::harness::suites::{GoldAnswer, SuiteCase, SuiteQuestion};

    /// One case of `kinds.len()` questions; gold idx 0 everywhere; the
    /// caller supplies the wire confidences per question (None for noul).
    fn case_of(kinds: &[QKind]) -> SuiteCase {
        SuiteCase {
            id: "c0".into(),
            state: serde_json::json!("s"),
            questions: kinds
                .iter()
                .enumerate()
                .map(|(i, k)| SuiteQuestion {
                    qid: format!("q{i}"),
                    kind: *k,
                    instructions: "i".into(),
                    criteria: Value::Null,
                })
                .collect(),
            gold: kinds
                .iter()
                .map(|_| GoldAnswer {
                    idx: 0,
                    soft: vec![],
                    gold_score: None,
                })
                .collect(),
        }
    }

    fn picks_all_zero(n: usize) -> Vec<usize> {
        vec![0; n]
    }

    #[test]
    fn cells_split_by_kind_and_noul_is_never_a_cell() {
        let kinds = [QKind::Choice, QKind::Noul, QKind::Score, QKind::Choice];
        let case = case_of(&kinds);
        let picks = vec![picks_all_zero(4)];
        let confs = vec![vec![Some(0.9), None, Some(0.4), Some(0.9)]];
        let r = assemble_drex_conf_readout(std::slice::from_ref(&case), &picks, &confs).unwrap();
        let choice = r.choice.expect("choice cell exists");
        assert_eq!(choice.n, 2);
        let score = r.score.expect("score cell exists");
        assert_eq!(score.n, 1);
        // The disclosure law: noul is a named null, never a cell.
        assert!(r.noul.is_none());
        // Both choice picks are gold idx 0 → correct → Brier over the
        // choice cell = (0.9−1)² twice, mean 0.01; the score cell reads
        // (0.4−1)² = 0.36.
        assert!((choice.brier - 0.01).abs() < 1e-12);
        assert!((score.brier - 0.36).abs() < 1e-12);
        // Floor: 3 pairs < the 40-pair occupancy floor → withheld, and the
        // support fields say zero rather than pretending a split happened.
        assert!(r.floor_ece.is_none());
        assert_eq!((r.floor_n_cal, r.floor_n_test), (0, 0));
    }

    #[test]
    fn readout_is_none_without_any_wire_confidence() {
        let kinds = [QKind::Noul, QKind::Noul];
        let case = case_of(&kinds);
        let picks = vec![picks_all_zero(2)];
        let confs = vec![vec![None, None]];
        assert!(assemble_drex_conf_readout(std::slice::from_ref(&case), &picks, &confs).is_none());
    }

    #[test]
    fn floor_below_the_occupancy_window_is_none_even_at_the_edge() {
        // 39 pairs: one under the floor → withheld.
        let kinds = [QKind::Choice; 39];
        let case = case_of(&kinds);
        let picks = vec![picks_all_zero(39)];
        let confs = vec![vec![Some(0.5); 39]];
        let r = assemble_drex_conf_readout(std::slice::from_ref(&case), &picks, &confs).unwrap();
        assert!(r.floor_ece.is_none());
    }

    #[test]
    fn floor_is_the_split_half_conformal_read_first_cal_second_test() {
        // Known answer: the cal half's confidences are ALL 0.0, so the
        // conformal CDF maps every test confidence to (1 + 20)/(20 + 1) =
        // 1.0; the test half is half-correct, so the floored ECE over the
        // conf=1.0 bin is |1.0 − 0.5| = 0.5 exactly. The engineered split
        // also pins WHICH half is which: a swapped split would read cal
        // confs 1.0 and floor the 0.0 half to 1/21 — never 0.5.
        const N: usize = 40;
        let kinds = [QKind::Choice; N];
        let case = case_of(&kinds);
        let mut confs_one_case = vec![Some(0.0); N / 2];
        confs_one_case.resize(N, Some(1.0));
        let confs = vec![confs_one_case];
        // Test-half correctness alternates → exactly half correct.
        let mut picks_one_case = vec![0usize; N];
        for (i, p) in picks_one_case.iter_mut().enumerate().skip(N / 2) {
            *p = usize::from(i % 2 == 0); // gold is idx 0; half the test picks miss
        }
        let picks = vec![picks_one_case];
        let r = assemble_drex_conf_readout(std::slice::from_ref(&case), &picks, &confs).unwrap();
        let floor = r.floor_ece.expect("40 pairs clear the occupancy floor");
        assert!((floor - 0.5).abs() < 1e-12, "floor {floor}");
        assert_eq!(r.floor_n_cal, N / 2);
        assert_eq!(r.floor_n_test, N - N / 2);
    }
}

#[cfg(test)]
mod threshold_migration_tests {
    //! Issue 009 T2 — the byte-identical migration arm. The runner's old
    //! inline `quantile` law is the frozen oracle here (deleted from the
    //! production path by the migration); the surface's Percentile posture
    //! and thin-support fallback must reproduce it exactly.

    use super::*;
    use crate::engine::THIN_SUPPORT_FLOOR;

    /// The runner's pre-T2 `quantile`, frozen verbatim (the migration
    /// oracle — T1's `percentile_parity_with_the_harness_quantile_law`
    /// gate pins the same law from the engine side).
    fn old_quantile_law(sample: &[f32], q: f64) -> f32 {
        let mut s = sample.to_vec();
        s.sort_by(|a, b| a.total_cmp(b));
        if s.is_empty() {
            return 0.0;
        }
        let idx = ((s.len() as f64) * q) as usize;
        s[idx.min(s.len() - 1)]
    }

    fn obs(scores: &[f32]) -> Vec<GateObservation> {
        scores
            .iter()
            .map(|&s| GateObservation {
                score: s,
                correct: true,
            })
            .collect()
    }

    #[test]
    fn percentile_surface_matches_the_frozen_runner_law() {
        let fixtures: Vec<Vec<f32>> = vec![
            (0..16).map(|i| 0.01 + i as f32 * 0.06).collect(), // n=16 boundary
            (0..64).map(|i| 0.02 + i as f32 * 0.015).collect(),
            vec![0.5f32; 40], // all-ties
            {
                let mut v = (0..32).map(|i| i as f32 * 0.03).collect::<Vec<_>>();
                v[7] = f32::NAN; // NaN sorts above +inf under total_cmp
                v
            },
        ];
        for scores in fixtures {
            let o = obs(&scores);
            let rec = recommend_fused_gate(&o, &o, Posture::Percentile { rho: 0.30 });
            let want = old_quantile_law(&scores, 0.30);
            assert_eq!(
                rec.score.unwrap().threshold.to_bits(),
                want.to_bits(),
                "score axis, n={}",
                scores.len()
            );
            assert_eq!(
                rec.distance.unwrap().threshold.to_bits(),
                want.to_bits(),
                "distance axis, n={}",
                scores.len()
            );
        }
    }

    #[test]
    fn thin_support_falls_back_to_the_birth_constants() {
        // n = THIN_SUPPORT_FLOOR - 1 == the old `confs.len() < 16` arm.
        let scores: Vec<f32> = (0..(THIN_SUPPORT_FLOOR - 1) as i32)
            .map(|i| 0.05 + i as f32 * 0.05)
            .collect();
        let o = obs(&scores);
        let rec = recommend_fused_gate(&o, &o, Posture::Percentile { rho: 0.30 });
        assert!(rec.score.is_none() && rec.distance.is_none());
        let defaults = EngineConfig::default();
        assert_eq!(
            rec.score
                .map_or(defaults.score_threshold, |r| r.threshold)
                .to_bits(),
            defaults.score_threshold.to_bits()
        );
        assert_eq!(
            rec.distance
                .map_or(defaults.distance_threshold, |r| r.threshold)
                .to_bits(),
            defaults.distance_threshold.to_bits()
        );
    }

    #[test]
    fn n_equal_floor_fits() {
        let scores: Vec<f32> = (0..THIN_SUPPORT_FLOOR as i32)
            .map(|i| 0.05 + i as f32 * 0.05)
            .collect();
        let rec = recommend_fused_gate(
            &obs(&scores),
            &obs(&scores),
            Posture::Percentile { rho: 0.30 },
        );
        assert!(rec.score.is_some() && rec.distance.is_some());
    }
}

#[cfg(test)]
mod cap_selection_tests {
    //! Issue 013 lever-1 protocol plumb — the selection law + the CLI parse.

    use super::{CapCandidate, DEFAULT_CAL_SELECT_CAPS, parse_cal_select_caps, select_cap};

    fn cands(pairs: &[(usize, f64)]) -> Vec<CapCandidate> {
        pairs
            .iter()
            .map(|&(cap, cal_acc)| CapCandidate { cap, cal_acc })
            .collect()
    }

    #[test]
    fn argmax_wins() {
        let c = cands(&[(8, 0.30), (16, 0.45), (32, 0.41)]);
        assert_eq!(select_cap(&c, 16), 16);
        let c = cands(&[(8, 0.30), (16, 0.41), (32, 0.45)]);
        assert_eq!(select_cap(&c, 16), 32);
    }

    #[test]
    fn exact_tie_prefers_the_registry_default() {
        // Default tied with a smaller and a larger candidate: default wins.
        let c = cands(&[(8, 0.40), (40, 0.40), (128, 0.40)]);
        assert_eq!(select_cap(&c, 40), 40);
    }

    #[test]
    fn exact_tie_without_the_default_prefers_the_smallest() {
        let c = cands(&[(64, 0.40), (128, 0.40), (256, 0.40)]);
        assert_eq!(select_cap(&c, 40), 64);
    }

    #[test]
    fn default_does_not_beat_a_strictly_better_candidate() {
        let c = cands(&[(40, 0.40), (128, 0.50)]);
        assert_eq!(select_cap(&c, 40), 128);
    }

    #[test]
    fn empty_candidates_fall_back_to_the_registry_default() {
        assert_eq!(select_cap(&[], 64), 64);
    }

    #[test]
    fn bare_flag_parses_the_default_ladder() {
        assert_eq!(
            parse_cal_select_caps(None).unwrap(),
            DEFAULT_CAL_SELECT_CAPS.to_vec()
        );
    }

    #[test]
    fn list_parses_and_trims() {
        assert_eq!(
            parse_cal_select_caps(Some(" 8 , 128 ")).unwrap(),
            vec![8, 128]
        );
    }

    #[test]
    fn bad_and_zero_candidates_refuse() {
        assert!(parse_cal_select_caps(Some("8,x")).is_err());
        assert!(parse_cal_select_caps(Some("0")).is_err());
        assert!(parse_cal_select_caps(Some("")).is_err());
    }
}

#[cfg(all(test, feature = "clm-lane"))]
mod clm_request_tests {
    //! Issue 019 T3 — the CLM lane's harness-side request builder applies
    //! THEIR rendering law over OUR case shape: the state prose via the
    //! byte-pinned `to_text`, choice candidates = the criterion
    //! DESCRIPTIONS (their `candidates` law), score candidates = the
    //! rubric levels, noul = no options.
    use super::*;
    use crate::harness::suites::{QKind, SuiteCase, SuiteQuestion};
    use serde_json::json;

    fn case(state: Value, questions: Vec<SuiteQuestion>) -> SuiteCase {
        let n = questions.len();
        SuiteCase {
            id: "t".to_string(),
            state,
            questions,
            gold: vec![
                crate::harness::suites::GoldAnswer {
                    idx: 0,
                    soft: vec![],
                    gold_score: None,
                };
                n
            ],
        }
    }

    #[test]
    fn choice_options_are_the_descriptions_in_label_order() {
        let mut crit = serde_json::Map::new();
        crit.insert("world".to_string(), Value::String("world news".into()));
        crit.insert("sports".to_string(), Value::Null); // no desc → the key
        let q = SuiteQuestion {
            qid: "topic".to_string(),
            kind: QKind::Choice,
            instructions: "What is the topic?".to_string(),
            criteria: Value::Object(crit),
        };
        let req = clm_request(&case(json!({ "article": "x" }), vec![q])).unwrap();
        assert_eq!(req.state, "article: x"); // their to_text prose law
        assert_eq!(req.questions.len(), 1);
        assert_eq!(req.questions[0].options, vec!["world news", "sports"]); // descs, keys-as-fallback
        assert_eq!(req.questions[0].kind.as_str(), "choice");
    }

    #[test]
    fn score_options_are_the_rubric_levels() {
        let q = SuiteQuestion {
            qid: "sentiment".to_string(),
            kind: QKind::Score,
            instructions: "How positive?".to_string(),
            criteria: json!(["negative", "neutral", "positive"]),
        };
        let req = clm_request(&case(json!("plain state"), vec![q])).unwrap();
        // A bare-string state passes through their to_text unchanged.
        assert_eq!(req.state, "plain state");
        assert_eq!(
            req.questions[0].options,
            vec!["negative", "neutral", "positive"]
        );
    }

    #[test]
    fn noul_carries_no_options() {
        let q = SuiteQuestion {
            qid: "holds".to_string(),
            kind: QKind::Noul,
            instructions: "Is it true?".to_string(),
            criteria: Value::Null,
        };
        let req = clm_request(&case(json!(1), vec![q])).unwrap();
        assert!(req.questions[0].options.is_empty());
    }
}

#[cfg(test)]
mod corpus_digest_tests {
    //! Issue 057 — the corpus-identity digest: the consumed-corpus law
    //! (capped drafter docs + fallback + optional nb sets), determinism,
    //! and sensitivity to every axis the corpus-cap echo cannot see (the
    //! typed 800→1200 lift class). Pure over its inputs — no dataset dir.

    use super::{TrainDoc, corpus_digest, per_label_corpus_docs};

    fn doc(label: &str, text: &str) -> TrainDoc {
        TrainDoc {
            label: label.to_string(),
            text: text.to_string(),
        }
    }

    fn pool() -> Vec<TrainDoc> {
        vec![
            doc("a", "alpha-1"),
            doc("a", "alpha-2"),
            doc("a", "alpha-3"),
            doc("b", "beta-1"),
        ]
    }

    #[test]
    fn digest_is_deterministic() {
        let labels = vec!["a".to_string(), "b".to_string()];
        let (drafter, _) = per_label_corpus_docs(&pool(), &labels, 2);
        let d1 = corpus_digest("typed_decisions", &labels, &drafter, None);
        let d2 = corpus_digest("typed_decisions", &labels, &drafter, None);
        assert_eq!(d1, d2);
        assert!(d1.starts_with("fnv1a64-"));
    }

    /// The 057 specimen axis: pool growth under an unchanged cap moves the
    /// digest (the pre-lift under-filled pool vs the post-lift filled one).
    #[test]
    fn pool_growth_changes_the_digest_even_at_the_same_cap() {
        let labels = vec!["a".to_string(), "b".to_string()];
        let (small, _) = per_label_corpus_docs(&pool(), &labels, 3);
        let mut grown = pool();
        grown.push(doc("b", "beta-2"));
        let (large, _) = per_label_corpus_docs(&grown, &labels, 3);
        assert_ne!(
            corpus_digest("s", &labels, &small, None),
            corpus_digest("s", &labels, &large, None)
        );
    }

    /// The cap is part of what the engine consumed: truncating differently
    /// is the same signal as changing the pool (the verdict's "cap
    /// truncated differently and pool content changed" are one axis).
    #[test]
    fn cap_change_changes_the_digest() {
        let labels = vec!["a".to_string(), "b".to_string()];
        let (capped2, _) = per_label_corpus_docs(&pool(), &labels, 2);
        let (capped3, _) = per_label_corpus_docs(&pool(), &labels, 3);
        assert_ne!(
            corpus_digest("s", &labels, &capped2, None),
            corpus_digest("s", &labels, &capped3, None)
        );
    }

    /// The nb posture is part of the timed corpus: arming the count tables
    /// (which read the pool UNCAPPED) moves the digest even when the
    /// drafter docs are byte-identical.
    #[test]
    fn nb_arm_changes_the_digest() {
        let labels = vec!["a".to_string(), "b".to_string()];
        let (drafter, _) = per_label_corpus_docs(&pool(), &labels, 2);
        let nb = vec![
            vec![
                "alpha-1".to_string(),
                "alpha-2".to_string(),
                "alpha-3".to_string(),
            ],
            vec!["beta-1".to_string()],
        ];
        assert_ne!(
            corpus_digest("s", &labels, &drafter, None),
            corpus_digest("s", &labels, &drafter, Some(&nb))
        );
    }

    /// Different corpus content (same shape) moves the digest; a different
    /// suite name does too (two suites never share an identity).
    #[test]
    fn content_and_suite_name_change_the_digest() {
        let labels = vec!["a".to_string(), "b".to_string()];
        let (d1, _) = per_label_corpus_docs(&pool(), &labels, 3);
        let mut swapped = pool();
        swapped[0] = doc("a", "ALPHA-1");
        let (d2, _) = per_label_corpus_docs(&swapped, &labels, 3);
        assert_ne!(
            corpus_digest("s", &labels, &d1, None),
            corpus_digest("s", &labels, &d2, None)
        );
        assert_ne!(
            corpus_digest("typed_decisions", &labels, &d1, None),
            corpus_digest("ag_news", &labels, &d1, None)
        );
    }

    /// The self-doc fallback is part of the consumed corpus: a starved
    /// label's corpus is the label text itself, and the fallback labels
    /// come back named (the Issue-039 disclosure rides the same law).
    #[test]
    fn starved_label_falls_back_and_is_digested() {
        let labels = vec!["a".to_string(), "ghost".to_string()];
        let (drafter, fallbacks) = per_label_corpus_docs(&pool(), &labels, 2);
        assert_eq!(fallbacks, vec!["ghost".to_string()]);
        assert_eq!(drafter[1], vec!["ghost".to_string()]);
        // The fallback text is load-bearing: a label renamed ghost→phantom
        // (same empty pool) must move the digest.
        let labels2 = vec!["a".to_string(), "phantom".to_string()];
        let (drafter2, _) = per_label_corpus_docs(&pool(), &labels2, 2);
        assert_ne!(
            corpus_digest("s", &labels, &drafter, None),
            corpus_digest("s", &labels2, &drafter2, None)
        );
    }
}

#[cfg(test)]
mod cal_namespace_tests {
    use super::namespaced_cal_id;

    /// Issue 117 split law, pin half: the dataset cal namespace is
    /// `<suite>:cal:<pos>` — positionally distinct from the test ids
    /// (`<suite>:<pos>`) for EVERY position, so the capture's disjointness
    /// guard can never fire on a well-formed split (the real-data run
    /// found the collision: cal front row 0 and eval front row 0 both
    /// spelled `massive_intent_en:0`).
    #[test]
    fn cal_ids_are_namespaced_against_test_ids() {
        let suite = "massive_intent_en";
        for pos in 0..250usize {
            let cal = namespaced_cal_id(suite, pos);
            let test = format!("{suite}:{pos}");
            assert_ne!(cal, test, "pos {pos}");
            assert!(cal.starts_with(&format!("{suite}:cal:")), "{cal}");
        }
        // And the same law for a suite whose ids embed sub-positions.
        let other = "finentity";
        assert_eq!(namespaced_cal_id(other, 7), "finentity:cal:7");
    }
}

#[cfg(test)]
mod val_carve_wiring_tests {
    //! Issue 120 site 1: the seat-path gate-fit carve preference. The
    //! membership predicate, the JDI-front reconstruction premise (the
    //! stratified_split order law IS the carve order law for the pinned
    //! class), and the identity-hash separation law. The datasets-dir
    //! happy path is the rethink example's cell (esc_mammoth_items_fit
    //! --cal-from-val); these tests pin the CLASS boundary, not the data.

    use super::seat::{carve_eligible_suite, val_cal_carve};
    use super::*;

    /// The membership law is a FUNCTION, never a second hand-typed list:
    /// exactly the two hash-ordered JDI suites, everything else refused —
    /// and `val_cal_carve`'s own pin reads the same predicate (a new
    /// eligible suite moves BOTH in one edit).
    #[test]
    fn carve_membership_is_exactly_the_jdi_pair() {
        assert!(carve_eligible_suite("hellaswag_jdi"));
        assert!(carve_eligible_suite("mmlupro_jdi"));
        for s in SUITES {
            let eligible = carve_eligible_suite(s.name);
            assert_eq!(
                eligible,
                matches!(s.name, "hellaswag_jdi" | "mmlupro_jdi"),
                "suite {}",
                s.name
            );
            if !eligible {
                assert!(
                    val_cal_carve(s.name, Path::new("/nonexistent"), 1, 1).is_err(),
                    "non-eligible suite {} must refuse the carve (never a silent fallback)",
                    s.name
                );
            }
        }
    }

    /// The premise the whole wiring stands on: for the JDI class the
    /// seat's test sample IS the carve's `skip` front (one order law —
    /// `stratified_split`'s hash-ascending branch and `val_cal_carve`'s
    /// keyed sort are the same keyed sort over the same envelope). Pinned
    /// against a synthetic envelope; a DUPLICATE identity field is
    /// included deliberately: the two same-`ind` rows occupy adjacent
    /// keyed slots (the row-index tiebreak), so a skip boundary between
    /// them splits the pair across front/rest — the carve's BYTE-identity
    /// guard is what catches that class (distinct full-row bytes), and
    /// the test asserts the split front is still exactly hash-ascending.
    #[test]
    fn jdi_split_order_is_the_carve_order() {
        // 5 rows; the duplicate pair (ind=1) carries DIFFERENT labels so
        // their full-row bytes differ — the byte guard separates what the
        // order guard cannot. (Two rows identical in BOTH would be a real
        // leak — the same envelope row literally entering both sets.)
        let wrapped: Vec<Value> = [(3i64, 0), (1, 0), (4, 0), (1, 1), (5, 0)]
            .iter()
            .enumerate()
            .map(|(i, (id, label))| {
                serde_json::json!({ "row_idx": i, "row": { "ind": id, "label": label } })
            })
            .collect();
        let envelope = serde_json::json!({ "rows": wrapped });
        let split = crate::harness::suites::stratified_split(&envelope, "hellaswag_jdi", 3);
        // Front = the 3 hash-ascending picks; the duplicate-identity pair
        // (ind=1 at row idx 1 and 3) sits keyed-adjacent, the later index
        // in rest — where the byte-identity guard is the safety net.
        let front_rows = crate::harness::slice_guard::envelope_rows(&split.front);
        let front_hashes: Vec<u64> = front_rows
            .iter()
            .map(|r| crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", r))
            .collect();
        let mut sorted_front = front_hashes.clone();
        sorted_front.sort_unstable();
        assert_eq!(front_hashes, sorted_front, "front is hash-ascending");
        // The rest's ORDER identities outside the front's set — EXCEPT a
        // duplicate identity field straddling the skip boundary (adjacent
        // keyed slots), which is exactly the class the byte-identity
        // guard exists for; assert the straddle is detectable by bytes.
        let rest_rows = crate::harness::slice_guard::envelope_rows(&split.rest);
        let rest_hashes: Vec<u64> = rest_rows
            .iter()
            .map(|r| crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", r))
            .collect();
        let straddling: Vec<&u64> = rest_hashes
            .iter()
            .filter(|h| sorted_front.binary_search(h).is_ok())
            .collect();
        // Any order-identity overlap MUST be a duplicate-field straddle:
        // the corresponding full rows differ in bytes, so the byte guard
        // fires where the order guard cannot.
        for h in straddling {
            let front_match = front_rows
                .iter()
                .find(|r| {
                    crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", r) == *h
                })
                .unwrap();
            let rest_match = rest_rows
                .iter()
                .find(|r| {
                    crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", r) == *h
                })
                .unwrap();
            assert_ne!(
                *front_match, *rest_match,
                "an order-identity overlap with IDENTICAL bytes would be a real leak"
            );
            assert_ne!(
                crate::harness::suites::eval_row_identity_hash(front_match),
                crate::harness::suites::eval_row_identity_hash(rest_match),
                "the byte guard separates what the order guard cannot"
            );
        }
    }

    /// The overlap-guard identity (full-row bytes) and the order identity
    /// (the suite's identity field) are DIFFERENT functions; the guard
    /// must never silently swap one for the other. Pinned by a pair of
    /// rows whose identity field is equal but whose full-row bytes differ.
    #[test]
    fn eval_identity_hash_is_full_row_not_identity_field() {
        let a = serde_json::json!({ "ind": 7, "label": 0 });
        let b = serde_json::json!({ "ind": 7, "label": 1 });
        assert_eq!(
            crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", &a),
            crate::harness::suites::jdi_row_identity_hash_pub("hellaswag_jdi", &b),
            "the ORDER identity is the identity field"
        );
        assert_ne!(
            crate::harness::suites::eval_row_identity_hash(&a),
            crate::harness::suites::eval_row_identity_hash(&b),
            "the GUARD identity is the full row — a label difference must move it"
        );
    }
}

#[cfg(test)]
mod issue151_census_pins {
    //! Issue 151 T1 — the stemmed-floor census arm's own pins: the flag
    //! arms BOTH floor rows (the census compares them), the defaults stay
    //! byte-identical off, the seat never arms the lane, and the pin
    //! floors hold — the T2 gate reads the run, not a retyped count.

    #[test]
    fn stem_flag_implies_the_floor_pass() {
        let opts = super::RunOptions::lanes_off(
            std::path::PathBuf::from(".raw/datasets"),
            vec!["ag_news".to_string()],
        );
        assert!(!opts.bm25_floor);
        assert!(!opts.bm25_floor_stemmed, "the census arm is OFF by default");
    }

    #[cfg(feature = "snowball")]
    #[test]
    fn word_rule_spelling_is_stable() {
        // The renderer prints this string on every stemmed row; a change
        // is a wire change on every census line.
        use crate::bm25_floor::WordRule;
        assert_eq!(WordRule::Plain.as_str(), "plain");
        assert_eq!(WordRule::Stemmed.as_str(), "stemmed (porter2)");
    }

    #[test]
    fn parity_verdict_spelling_is_untouched() {
        // The T2 gate compares verdict CLASSES against the Bench-205
        // record; a rename would read as a fleet-wide flip. The strings
        // are pinned again here beside the bm25_floor gate tests (a
        // belt-and-suspenders census posture — the record reads them).
        use crate::bm25_floor::FloorVerdict;
        assert_eq!(FloorVerdict::Pass.as_str(), "PASS");
        assert_eq!(FloorVerdict::FloorParity.as_str(), "FLOOR-PARITY");
        assert_eq!(FloorVerdict::CorpusDefect.as_str(), "CORPUS-DEFECT");
    }
}
