//! Plan 015 T4a/T6 — the derived lane's RUNNER half: the paired frozen-
//! read A/B (`--derived-ab <recipe.json>`) and the relabel echo gate
//! (T4a's first concrete probe), over the interpreter
//! ([`crate::harness::derived_interpreter`]).
//!
//! # The pass (T6)
//!
//! Report-only, seated beside the other modelless A/B arms
//! (`set_refine_ab`, `density_ab`): the derived recipe's composed head
//! vs the incumbent over ONE frozen test read, paired per question with
//! the flip decomposition + Δ accuracy + the one-sided-95% paired LCB
//! (the cascade worthiness statistic, one home). The incumbent arm IS
//! this row's own raw forced read — its per-option probs feed the
//! recipe's `base_lane = modelless` directly; `nb`/`ridge` rebuild the
//! head at ITS cal-selected posture ON TOP of the run's fitted cfg (an
//! armed `--nb-select` / `--ridge-select` on the same run — the recipe's
//! base must be a REAL fitted head, never a fresh arbitrary one).
//!
//! # The frozen-read law (the ledger)
//!
//! ONE frozen test read per (suite, split hash), stamped into a durable
//! ledger file (default `.benchmarks/derived_read_ledger.json`,
//! `--derived-ledger <path>` overrides). A second `--derived-ab` read on
//! the same suite + split REFUSES unless `--derived-new-holdout`
//! declared a new holdout — the new entry then discloses the record it
//! superseded (digest + stamp). The ledger is per suite-split, never per
//! recipe: no recipe change licenses a second read.
//!
//! # The echo gate (T4a, the relabel arm)
//!
//! Runs BEFORE the test read, on the cal slice only: the recipe's
//! cal-fit is re-fit on a Sattolo-permuted label assignment (seeded from
//! the suite name — deterministic across runs; `perm_orderings`' first
//! ordering is the identity, so the SECOND is the permutation) and the
//! composed cal accuracy under both fits compared. A recipe carrying
//! content operators (`tfidf` / `pmi-svd`) whose permuted-fit accuracy
//! does not DROP is reading structure, not label content — the gate
//! refuses the arm (the benchmark-conditioned verdict; "ECHO = the lane
//! dies"). Control recipes (base-only) carry no content fit and skip
//! the gate — there is nothing content-fitted to echo. A suite with
//! fewer than 2 labels cannot be meaningfully relabelled (Sattolo
//! degenerates to the identity) — the gate skips, disclosed as no echo.
//!
//! The T4a paraphrase arm (the plan's second probe) is its own design
//! task — its generator's data source (TRAIN-POOL text only) is a
//! recorded plan fact, never an accident.
//!
//! # The floor row
//!
//! The suite row's own `bm25_floor` field (arm `--bm25-floor`
//! alongside) IS the floor row — this record never duplicates it.

use std::path::{Path, PathBuf};

use blake3::Hasher;
use serde::{Deserialize, Serialize};

use crate::embed::EMBED_DIM;
use crate::engine::{DecisionEngine, EngineConfig};
use crate::harness::box_state::BoxState;
use crate::harness::derived_interpreter::{DerivedFit, DerivedFitInfo, argmax_first};
use crate::harness::derived_recipe::{BaseLane, FeatureOp, Recipe};
use crate::harness::paraphrase::paraphrase_docs;
use crate::harness::permutation::{perm_orderings, slot_seed};
use crate::harness::suites::{QKind, SuiteCase};

use super::Eval;

/// The ledger's wire version (mismatch refuses loud).
pub const LEDGER_FORMAT_VERSION: u32 = 1;

/// The arm's seating config: this suite's recipe + the ledger posture.
/// Built per suite by [`super::RunOptions::derived_arm`].
#[derive(Debug, Clone)]
pub struct DerivedArm<'a> {
    /// The suite's own recipe (validated at load; re-audited by the
    /// interpreter's fit at read time — T5).
    pub recipe: &'a Recipe,
    /// The frozen-read ledger's path (durable; committed for pilot runs).
    pub ledger_path: PathBuf,
    /// `--derived-new-holdout`: declare a NEW holdout, superseding the
    /// prior entry (disclosed in the new record, never deleted).
    pub new_holdout: bool,
}

/// The nb head's cal-selected posture (captured from the run's
/// `--nb-select` selection before the row literal consumes it).
#[derive(Debug, Clone, Copy)]
pub struct NbPosture {
    pub scale: f32,
    pub alpha: &'static str,
    pub noul_domain: Option<usize>,
    pub view: &'static str,
}

/// One arm's summary (forced-pick accuracy over ALL questions — the
/// like-for-like surface; the fused gate's abstention is not an
/// accuracy exclusion).
#[derive(Debug, Clone, Serialize)]
pub struct DerivedArmStats {
    pub accuracy: f64,
    /// The questions the accuracy read over.
    pub n: usize,
}

/// The relabel echo's verdict (T4a probe (a)). `None` on a control
/// recipe (no content operators) or a sub-2-label suite.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EchoReport {
    /// The honest cal-fit's composed cal accuracy.
    pub honest_cal_acc: f64,
    /// The Sattolo-permuted-label fit's composed cal accuracy.
    pub permuted_cal_acc: f64,
    /// Cal questions the echo scored.
    pub n_cal: usize,
    /// The Sattolo draw's seed (the ladder's winning attempt — the echo
    /// replays bit-identically).
    pub seed: u64,
}

/// The paraphrase echo's verdict (T4b probe (b) — the TEXT axis). `None`
/// on a control recipe, a content margin of zero (the content ops
/// contribute nothing on cal — nothing for a paraphrase to destroy), or a
/// vacuous paraphrase (zero substitutions — the pool cannot move the
/// corpus).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParaphraseEchoReport {
    /// The honest cal-fit's composed cal accuracy.
    pub honest_cal_acc: f64,
    /// The paraphrased-corpus fit's composed cal accuracy (SAME original
    /// probes, same base probs — only the fit corpus moved).
    pub paraphrased_cal_acc: f64,
    /// The base-only line (the composed accuracy of a control recipe over
    /// the same cal base probs) — the margin bar's zero.
    pub base_only_cal_acc: f64,
    /// Cal questions the echo scored.
    pub n_cal: usize,
    /// The generator's coverage disclosure (a vacuous echo is visible
    /// here, never hidden behind the `None`).
    pub n_docs_paraphrased: usize,
    pub n_tokens_substituted: usize,
    pub n_tokens_drawn: usize,
    /// The paraphrase draw's seed (the echo replays bit-identically).
    pub seed: u64,
}

/// The ledger stamp this record carries (the frozen-read law's receipt).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LedgerStamp {
    /// The ledger file's path (as resolved at stamp time).
    pub path: String,
    /// Entries the ledger held BEFORE this stamp (a first stamp reads 0).
    pub prior_entries: usize,
    /// Whether the stamp declared a new holdout.
    pub new_holdout: bool,
    /// The superseded entry's `recipe_digest@stamped_at_unix` (new-
    /// holdout stamps only).
    pub supersedes: Option<String>,
}

/// The plan-015 A/B record (rides the modelless row, `derived_ab`).
#[derive(Debug, Clone, Serialize)]
pub struct DerivedAbRecord {
    pub suite: String,
    /// The recipe's base lane (`modelless|nb|ridge`).
    pub base_lane: String,
    /// The declared op names in pipeline order (the receipt's audit line).
    pub ops: Vec<String>,
    /// BLAKE3 over the recipe's canonical compact JSON.
    pub recipe_digest: String,
    /// BLAKE3 over the test split's case-id sequence (the split hash).
    pub split_digest: String,
    /// The incumbent (the row's own raw forced read).
    pub incumbent: DerivedArmStats,
    /// The recipe's composed head.
    pub derived: DerivedArmStats,
    /// Total paired questions.
    pub n: usize,
    /// Questions whose pick moved, decomposed by outcome:
    pub flips: usize,
    pub flips_to_correct: usize,
    pub flips_to_wrong: usize,
    /// Δ accuracy (derived − incumbent), all questions, forced picks.
    pub delta_acc: f64,
    /// One-sided-95% paired lower bound on the accuracy delta.
    pub delta_lcb95: f64,
    /// The cal-fit's disclosure (see [`DerivedFitInfo`]).
    pub fit: DerivedFitInfo,
    /// The relabel echo's verdict (None on control recipes / sub-2-label
    /// suites).
    pub echo: Option<EchoReport>,
    /// The paraphrase echo's verdict (T4b, the TEXT axis; None on the
    /// same control/vacuous cases as `echo` plus a zero content margin).
    /// Additive post-bench-209 — old records deserialize with `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paraphrase_echo: Option<ParaphraseEchoReport>,
    /// The box state at read time (provenance).
    pub box_state: BoxState,
    /// The ledger stamp (the frozen-read law's receipt).
    pub ledger: LedgerStamp,
}

/// One ledger entry (the durable frozen-read record).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DerivedLedgerEntry {
    pub suite: String,
    pub split_digest: String,
    pub recipe_digest: String,
    pub stamped_at_unix: u64,
    pub incumbent_acc: f64,
    pub derived_acc: f64,
    pub delta_acc: f64,
    pub new_holdout: bool,
    /// The superseded entry's `recipe_digest@stamped_at_unix`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
}

/// The durable frozen-read ledger (one JSON file, versioned).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DerivedReadLedger {
    pub format_version: u32,
    pub entries: Vec<DerivedLedgerEntry>,
}

/// The pairing result (one struct — the pass and its gate tests share
/// the arithmetic through this shape).
pub(crate) struct Pairing {
    pub incumbent: DerivedArmStats,
    pub derived: DerivedArmStats,
    pub flips: usize,
    pub flips_to_correct: usize,
    pub flips_to_wrong: usize,
    pub n: usize,
    pub delta_acc: f64,
    pub delta_lcb95: f64,
}

impl DerivedReadLedger {
    /// Load the ledger at `path`; a missing file is an empty ledger (a
    /// first read on this box), a present-but-unparseable one REFUSES —
    /// never a silent wipe of the frozen-read record.
    pub fn load(path: &Path) -> Result<DerivedReadLedger, String> {
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(DerivedReadLedger {
                    format_version: LEDGER_FORMAT_VERSION,
                    entries: Vec::new(),
                });
            }
            Err(e) => return Err(format!("derived ledger {}: {e}", path.display())),
        };
        let ledger: DerivedReadLedger = serde_json::from_str(&src).map_err(|e| {
            format!(
                "derived ledger {} is unparseable ({e}) — repair it by hand; the lane \
                 never overwrites a frozen-read record",
                path.display()
            )
        })?;
        if ledger.format_version != LEDGER_FORMAT_VERSION {
            return Err(format!(
                "derived ledger {} carries format_version {} (expected \
                 {LEDGER_FORMAT_VERSION})",
                path.display(),
                ledger.format_version
            ));
        }
        Ok(ledger)
    }

    /// The frozen-read check: an existing (suite, split) entry refuses a
    /// second read unless `new_holdout` — the refusal names the prior
    /// stamp, its recipe, and the remedy.
    pub fn check(
        &self,
        suite: &str,
        split_digest: &str,
        new_holdout: bool,
    ) -> Result<Option<String>, String> {
        let prior = self
            .entries
            .iter()
            .find(|e| e.suite == suite && e.split_digest == split_digest);
        match prior {
            None => Ok(None),
            Some(e) if new_holdout => {
                Ok(Some(format!("{}@{}", e.recipe_digest, e.stamped_at_unix)))
            }
            Some(e) => Err(format!(
                "frozen-read refusal: `{suite}` split {split_digest} was already read at \
                 unix {} with recipe {} (Δacc {:+.4}); a second read on the same split \
                 refuses — declare a NEW holdout with --derived-new-holdout, which \
                 discloses this record in the new one",
                e.stamped_at_unix, e.recipe_digest, e.delta_acc
            )),
        }
    }

    /// Append + write atomically (pid-suffixed tmp + rename — never a
    /// fixed temp path another process could truncate).
    pub fn stamp_and_save(&mut self, entry: DerivedLedgerEntry, path: &Path) -> Result<(), String> {
        self.entries.push(entry);
        let body =
            serde_json::to_string_pretty(self).map_err(|e| format!("ledger serialize: {e}"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("ledger dir {}: {e}", parent.display()))?;
        }
        let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
        std::fs::write(&tmp, body.as_bytes())
            .map_err(|e| format!("ledger write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("ledger rename {}: {e}", tmp.display()))?;
        Ok(())
    }
}

/// BLAKE3 hex over a byte slice (the digest law's one helper here).
fn digest_hex(bytes: &[u8]) -> String {
    let mut h = Hasher::new();
    h.update(bytes);
    h.finalize().to_hex().to_string()
}

/// The split hash: BLAKE3 over the test split's case-id sequence, each id
/// followed by a 0x00 separator (the ids are positional spellings — the
/// sequence IS the split identity, per the harness's split law).
pub(crate) fn split_digest_of(suite: &str, cases: &[SuiteCase]) -> String {
    let mut h = Hasher::new();
    h.update(suite.as_bytes());
    h.update(&[0u8]);
    for case in cases {
        h.update(case.id.as_bytes());
        h.update(&[0u8]);
    }
    h.finalize().to_hex().to_string()
}

/// The recipe digest: BLAKE3 over the recipe's canonical compact JSON
/// (field order = declaration order; `to_string`, never pretty).
fn recipe_digest_of(recipe: &Recipe) -> String {
    let canonical = serde_json::to_string(recipe).expect("Recipe serializes by construction");
    digest_hex(canonical.as_bytes())
}

/// The declared op names in pipeline order (the record's audit line).
fn op_names(recipe: &Recipe) -> Vec<String> {
    use crate::harness::derived_recipe::RescoreOp;
    let mut out = Vec::with_capacity(recipe.features.len() + recipe.rescoring.len());
    for f in &recipe.features {
        out.push(
            match f {
                FeatureOp::Tfidf { .. } => "tfidf",
                FeatureOp::RrFusion { .. } => "rr-fusion",
                FeatureOp::PmiSvd { .. } => "pmi-svd",
            }
            .to_string(),
        );
    }
    for r in &recipe.rescoring {
        out.push(
            match r {
                RescoreOp::Margin { .. } => "margin",
                RescoreOp::Coverage { .. } => "coverage",
                RescoreOp::PositionalBand { .. } => "positional-band",
            }
            .to_string(),
        );
    }
    out.shrink_to_fit();
    out
}

/// The recipe carries content operators (the echo gate's scope).
fn has_content_ops(recipe: &Recipe) -> bool {
    recipe
        .features
        .iter()
        .any(|f| matches!(f, FeatureOp::Tfidf { .. } | FeatureOp::PmiSvd { .. }))
}

/// The cal docs for the fit: one (state text, gold label) pair per cal
/// question, in cal order. A noul question refuses typed (the v1
/// algebra's choice/score shape only).
fn cal_docs(
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
) -> Result<Vec<(String, usize)>, String> {
    let mut docs = Vec::new();
    for (ci, case) in cal_cases.iter().enumerate() {
        for (qi, q) in case.questions.iter().enumerate() {
            if matches!(q.kind, QKind::Noul) {
                return Err(format!(
                    "derived lane: cal case `{}` question `{}` is noul — the v1 algebra's \
                     choice/score shape only",
                    case.id, q.qid
                ));
            }
            docs.push((cal_state_strs[ci].clone(), case.gold[qi].idx));
        }
    }
    Ok(docs)
}

/// Per-question correctness for the composed head over `cases` (the ONE
/// scoring walk the test read and the echo share). `base_probs` must
/// align with `cases` × questions.
fn composed_picks(
    fit: &DerivedFit,
    recipe: &Recipe,
    cases: &[SuiteCase],
    state_strs: &[String],
    base_probs: &[Vec<Vec<f64>>],
) -> Result<Vec<bool>, String> {
    if base_probs.len() != cases.len() {
        return Err(format!(
            "derived lane: shape drift — {} base-prob case vectors vs {} cases",
            base_probs.len(),
            cases.len()
        ));
    }
    if state_strs.len() != cases.len() {
        return Err(format!(
            "derived lane: shape drift — {} state strings vs {} cases",
            state_strs.len(),
            cases.len()
        ));
    }
    let mut ok = Vec::with_capacity(cases.len());
    for (ci, case) in cases.iter().enumerate() {
        if base_probs[ci].len() != case.questions.len() {
            return Err(format!(
                "derived lane: shape drift — case `{}` carries {} base vectors for {} \
                 questions",
                case.id,
                base_probs[ci].len(),
                case.questions.len()
            ));
        }
        for (qi, q) in case.questions.iter().enumerate() {
            // The v1 algebra is choice/score only — a noul question has
            // 2 slots vs N labels and the interpreter's slot law would
            // refuse it; refuse HERE with the shape's name (the cal doc
            // walk caught cal-side noul already; this is the test side).
            if matches!(q.kind, QKind::Noul) {
                return Err(format!(
                    "derived lane: case `{}` question `{}` is noul — the v1 algebra's \
                     choice/score shape only",
                    case.id, q.qid
                ));
            }
            let list = fit
                .score(recipe, &base_probs[ci][qi], &state_strs[ci])
                .map_err(|e| e.to_string())?;
            ok.push(argmax_first(&list) == case.gold[qi].idx);
        }
    }
    Ok(ok)
}

/// The pairing arithmetic (one home — the pass and its gate tests share
/// it): accuracy per arm + the flip decomposition + Δ + the paired LCB.
fn pair_and_delta(derived_ok: &[bool], incumbent_ok: &[bool]) -> Result<Pairing, String> {
    if derived_ok.len() != incumbent_ok.len() {
        return Err(format!(
            "derived lane: pairing shape drift — {} vs {} question verdicts",
            derived_ok.len(),
            incumbent_ok.len()
        ));
    }
    let n = derived_ok.len();
    let d_correct = derived_ok.iter().filter(|o| **o).count();
    let i_correct = incumbent_ok.iter().filter(|o| **o).count();
    let mut flips = 0usize;
    let mut to_correct = 0usize;
    let mut to_wrong = 0usize;
    for (d, i) in derived_ok.iter().zip(incumbent_ok.iter()) {
        if d != i {
            flips += 1;
            match (i, d) {
                (false, true) => to_correct += 1,
                (true, false) => to_wrong += 1,
                _ => {}
            }
        }
    }
    let d_acc = if n > 0 {
        d_correct as f64 / n as f64
    } else {
        0.0
    };
    let i_acc = if n > 0 {
        i_correct as f64 / n as f64
    } else {
        0.0
    };
    let delta = d_acc - i_acc;
    let lcb = crate::harness::cascade::probe_delta_lcb95(d_acc, i_acc, n);
    Ok(Pairing {
        incumbent: DerivedArmStats { accuracy: i_acc, n },
        derived: DerivedArmStats { accuracy: d_acc, n },
        flips,
        flips_to_correct: to_correct,
        flips_to_wrong: to_wrong,
        n,
        delta_acc: delta,
        delta_lcb95: lcb,
    })
}

/// Run the paired A/B (the `--derived-ab` arm). Loud `Err` on any shape
/// drift, the echo gate's verdict, or the frozen-read law.
#[allow(clippy::too_many_arguments)]
pub(crate) fn derived_ab_pass<const N: usize>(
    arm: &DerivedArm<'_>,
    spec_name: &str,
    build: &dyn Fn(EngineConfig) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String>,
    base_cfg: &EngineConfig,
    nb_posture: Option<NbPosture>,
    ridge_scale: Option<f32>,
    cases: &[SuiteCase],
    state_strs: &[String],
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
    labels: &[String],
    raw_eval: &Eval,
    cal_eval: &Eval,
) -> Result<DerivedAbRecord, String> {
    let recipe = arm.recipe;
    let recipe_digest = recipe_digest_of(recipe);
    let split_digest = split_digest_of(spec_name, cases);

    // ── the frozen-read law, BEFORE anything scores.
    let mut ledger = DerivedReadLedger::load(&arm.ledger_path)?;
    let supersedes = ledger.check(spec_name, &split_digest, arm.new_holdout)?;
    let prior_entries = ledger.entries.len();

    // ── the cal fit (T3; the interpreter re-audits — T5's read-time half).
    let docs = cal_docs(cal_cases, cal_state_strs)?;
    let fit = DerivedFit::fit(recipe, &docs, labels.len()).map_err(|e| e.to_string())?;

    // ── the echo gate (T4a relabel) — BEFORE the test read, cal-only.
    // Control recipes (base-only) skip the gate: nothing content-fitted
    // to echo.
    let echo = if has_content_ops(recipe) {
        let echo = relabel_echo(
            &fit,
            recipe,
            spec_name,
            labels,
            &docs,
            cal_cases,
            cal_state_strs,
            recipe.base_lane,
            build,
            base_cfg,
            nb_posture,
            ridge_scale,
            cal_eval,
        )?;
        if let Some(e) = &echo
            && e.permuted_cal_acc >= e.honest_cal_acc
        {
            return Err(format!(
                "ECHO refusal (`{spec_name}`): the recipe's composed cal accuracy survives \
                 a Sattolo label permutation ({:.4} → {:.4} over {} cal questions) — the \
                 features read structure, not label content; the lane dies here",
                e.honest_cal_acc, e.permuted_cal_acc, e.n_cal
            ));
        }
        echo
    } else {
        None
    };

    // ── the echo gate (T4b paraphrase, the TEXT axis) — also cal-only,
    // also BEFORE the test read. The pre-registered bar: the paraphrased
    // fit must retain at least half the content margin over base-only;
    // a collapse is surface-string dependence (the benchmark-conditioned
    // verdict). Runs only where the relabel arm found label content
    // worth echoing (same has_content_ops condition).
    let paraphrase_echo = if has_content_ops(recipe) {
        let pe = paraphrase_echo(
            &fit,
            recipe,
            spec_name,
            labels,
            &docs,
            cal_cases,
            cal_state_strs,
            recipe.base_lane,
            build,
            base_cfg,
            nb_posture,
            ridge_scale,
            cal_eval,
        )?;
        if let Some(p) = &pe {
            let margin_honest = p.honest_cal_acc - p.base_only_cal_acc;
            let margin_para = p.paraphrased_cal_acc - p.base_only_cal_acc;
            if margin_para < 0.5 * margin_honest {
                return Err(format!(
                    "ECHO refusal (`{spec_name}`, paraphrase arm): the paraphrased-corpus fit \
                     retains {margin_para:.4} of a {:.4} content margin over base-only \
                     ({:.4} → {:.4}, base {:.4}; {} docs / {} tokens paraphrased) — the fit is \
                     keyed on exact cal surface strings, not same-label structure; the lane \
                     dies here",
                    margin_honest,
                    p.honest_cal_acc,
                    p.paraphrased_cal_acc,
                    p.base_only_cal_acc,
                    p.n_docs_paraphrased,
                    p.n_tokens_substituted,
                ));
            }
        }
        pe
    } else {
        None
    };

    // ── the base lane's probs (after the echo gate — a refused arm
    // never rebuilds a head on the test slice).
    let base_probs = match recipe.base_lane {
        BaseLane::Modelless => BaseProbs::Same(&raw_eval.probs),
        BaseLane::Nb => BaseProbs::Owned(build_and_eval(
            build,
            nb_cfg(base_cfg, nb_posture, spec_name)?,
            cases,
            state_strs,
        )?),
        BaseLane::Ridge => BaseProbs::Owned(build_and_eval(
            build,
            ridge_cfg(base_cfg, ridge_scale, spec_name)?,
            cases,
            state_strs,
        )?),
    };

    // ── the composed test read (the ONE frozen read; the incumbent arm
    // is this row's own raw picks).
    if raw_eval.picks.len() != cases.len() || raw_eval.probs.len() != cases.len() {
        return Err("derived lane: incumbent eval misaligned with the cases".to_string());
    }
    let derived_ok = composed_picks(&fit, recipe, cases, state_strs, base_probs.slice())?;
    let mut incumbent_ok = Vec::with_capacity(cases.len());
    for (ci, case) in cases.iter().enumerate() {
        for (qi, _q) in case.questions.iter().enumerate() {
            incumbent_ok.push(raw_eval.picks[ci][qi] == case.gold[qi].idx);
        }
    }
    let p = pair_and_delta(&derived_ok, &incumbent_ok)?;

    // ── the ledger stamp (durable; the frozen-read law's receipt).
    let stamp_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ledger.stamp_and_save(
        DerivedLedgerEntry {
            suite: spec_name.to_string(),
            split_digest: split_digest.clone(),
            recipe_digest: recipe_digest.clone(),
            stamped_at_unix: stamp_unix,
            incumbent_acc: p.incumbent.accuracy,
            derived_acc: p.derived.accuracy,
            delta_acc: p.delta_acc,
            new_holdout: arm.new_holdout,
            supersedes: supersedes.clone(),
        },
        &arm.ledger_path,
    )?;

    let box_state = crate::harness::box_state::capture();
    let record = DerivedAbRecord {
        suite: spec_name.to_string(),
        base_lane: match recipe.base_lane {
            BaseLane::Modelless => "modelless",
            BaseLane::Nb => "nb",
            BaseLane::Ridge => "ridge",
        }
        .to_string(),
        ops: op_names(recipe),
        recipe_digest,
        split_digest,
        incumbent: p.incumbent,
        derived: p.derived,
        n: p.n,
        flips: p.flips,
        flips_to_correct: p.flips_to_correct,
        flips_to_wrong: p.flips_to_wrong,
        delta_acc: p.delta_acc,
        delta_lcb95: p.delta_lcb95,
        fit: fit.info,
        echo,
        paraphrase_echo,
        box_state,
        ledger: LedgerStamp {
            path: arm.ledger_path.display().to_string(),
            prior_entries,
            new_holdout: arm.new_holdout,
            supersedes,
        },
    };
    eprintln!(
        "  [derived-ab] {}: base {} ops {:?} acc {:.4}→{:.4} Δ{:+.4} (lcb95 {:+.4}) flips {} \
         (+{} / −{}) echo {} ledger {} (+{})",
        record.suite,
        record.base_lane,
        record.ops,
        record.incumbent.accuracy,
        record.derived.accuracy,
        record.delta_acc,
        record.delta_lcb95,
        record.flips,
        record.flips_to_correct,
        record.flips_to_wrong,
        record
            .echo
            .as_ref()
            .map_or("none", |e| if e.permuted_cal_acc >= e.honest_cal_acc {
                "FIRED"
            } else {
                "survived"
            }),
        record.ledger.path,
        record.ledger.prior_entries,
    );
    Ok(record)
}

/// The base probs: the incumbent's own (`Same`) or a rebuilt head's
/// (`Owned` — nb/ridge).
enum BaseProbs<'a> {
    Same(&'a [Vec<Vec<f64>>]),
    Owned(Vec<Vec<Vec<f64>>>),
}

impl BaseProbs<'_> {
    fn slice(&self) -> &[Vec<Vec<f64>>] {
        match self {
            BaseProbs::Same(p) => p,
            BaseProbs::Owned(p) => p,
        }
    }
}

/// Build + eval one head over `cases` (the nb/ridge arm's engine leg).
fn build_and_eval<const N: usize>(
    build: &dyn Fn(EngineConfig) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String>,
    cfg: EngineConfig,
    cases: &[SuiteCase],
    state_strs: &[String],
) -> Result<Vec<Vec<Vec<f64>>>, String> {
    let (mut engine, _) = build(cfg)?;
    let (ev, _) = super::eval_engine(&mut engine, cases, state_strs, false)?;
    Ok(ev.probs)
}

/// The nb head's cfg at its cal-selected posture, ON TOP of the run's
/// fitted cfg (the head rides the same thresholds/caps the row read —
/// only the nb posture is the selection's).
#[cfg(feature = "nb_scope")]
fn nb_cfg(
    base_cfg: &EngineConfig,
    posture: Option<NbPosture>,
    spec_name: &str,
) -> Result<EngineConfig, String> {
    use super::nb_lane::{alpha_of, view_of};
    let Some(p) = posture else {
        return Err(format!(
            "derived lane (`{spec_name}`): base_lane `nb` needs an armed --nb-select on \
             this run — the recipe's base must be a REAL fitted head"
        ));
    };
    Ok(EngineConfig {
        nb_scale: p.scale,
        nb_alpha: alpha_of(p.alpha),
        nb_noul_domain: p.noul_domain,
        nb_view: view_of(p.view),
        ..base_cfg.clone()
    })
}

#[cfg(not(feature = "nb_scope"))]
fn nb_cfg(
    _base_cfg: &EngineConfig,
    _posture: Option<NbPosture>,
    _spec_name: &str,
) -> Result<EngineConfig, String> {
    Err("derived lane: base_lane `nb` needs the nb_scope feature".to_string())
}

/// The ridge head's cfg at its cal-selected posture (same base-cfg law).
#[cfg(feature = "nb_ridge")]
fn ridge_cfg(
    base_cfg: &EngineConfig,
    scale: Option<f32>,
    spec_name: &str,
) -> Result<EngineConfig, String> {
    let Some(scale) = scale else {
        return Err(format!(
            "derived lane (`{spec_name}`): base_lane `ridge` needs an armed \
             --ridge-select on this run — the recipe's base must be a REAL fitted head"
        ));
    };
    Ok(EngineConfig {
        ridge_scale: scale,
        ridge_lambda: super::ridge_lane::RIDGE_LAMBDA,
        ..base_cfg.clone()
    })
}

#[cfg(not(feature = "nb_ridge"))]
fn ridge_cfg(
    _base_cfg: &EngineConfig,
    _scale: Option<f32>,
    _spec_name: &str,
) -> Result<EngineConfig, String> {
    Err("derived lane: base_lane `ridge` needs the nb_ridge feature".to_string())
}

/// One suite's echo-probe row (plan 015 T4b — the cal-side, report-only
/// echo evidence instrument). Both echo arms run as DATA here: a collapse
/// is the FINDING (printed + serialized), never a run refusal — the
/// refusal authority stays in [`derived_ab_pass`] (the gate), this probe
/// is the EVIDENCE instrument (no test read, no ledger touch — the
/// frozen-read law is untouched).
#[derive(Debug, Clone, Serialize)]
pub struct EchoProbeSuite {
    pub suite: String,
    /// The declared op names (the receipt's audit line).
    pub ops: Vec<String>,
    /// BLAKE3 over the recipe's canonical compact JSON.
    pub recipe_digest: String,
    pub n_cal: usize,
    /// The relabel echo (T4a) — `None` on a sub-2-label suite.
    pub relabel: Option<EchoReport>,
    /// True when the relabel arm's verdict would REFUSE the gate
    /// (permuted >= honest — the structure-not-label-content finding).
    pub relabel_fires: bool,
    /// The paraphrase echo (T4b) — `None` on a zero content margin or a
    /// vacuous paraphrase (the reason is disclosed beside).
    pub paraphrase: Option<ParaphraseEchoReport>,
    /// Why the paraphrase arm is `None` (disclosed, never silent).
    pub paraphrase_skip: Option<String>,
    /// True when the paraphrase arm's verdict would REFUSE the gate (the
    /// paraphrased fit retained < half the content margin — the
    /// surface-string-dependence finding).
    pub paraphrase_fires: bool,
    /// The content margin the bar reads (honest − base-only; None on the
    /// vacuous cases).
    pub content_margin: Option<f64>,
    /// The retention ratio the bar reads (margin_para / margin_honest;
    /// None on the vacuous cases). The bar: ≥ 0.5.
    pub retention_ratio: Option<f64>,
}

/// The T4b echo PROBE: both echo arms, cal-side only, verdicts as data.
/// The modelless-base posture only (the bench-209 recipes' class) — an
/// nb/ridge recipe refuses typed (the probe's v1 scope; the gate in
/// [`derived_ab_pass`] carries the full base-lane support).
pub(crate) fn derived_echo_probe_pass(
    recipe: &Recipe,
    spec_name: &str,
    labels: &[String],
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
    cal_eval: &Eval,
) -> Result<EchoProbeSuite, String> {
    if recipe.base_lane != BaseLane::Modelless {
        return Err(format!(
            "derived echo probe (`{spec_name}`): base lane `{base:?}` is outside the \
             probe's v1 modelless scope — the gate in --derived-ab carries the full \
             support; the probe refuses rather than half-measure",
            base = recipe.base_lane
        ));
    }
    let recipe_digest = recipe_digest_of(recipe);
    let docs = cal_docs(cal_cases, cal_state_strs)?;
    // The T5 read-time audit: the probe re-audits like the gate does.
    let fit = DerivedFit::fit(recipe, &docs, labels.len()).map_err(|e| e.to_string())?;
    let n_cal: usize = cal_cases.iter().map(|c| c.questions.len()).sum();

    // ── the relabel arm (T4a) — verdict as data, never a refusal.
    let relabel = relabel_echo::<1>(
        &fit,
        recipe,
        spec_name,
        labels,
        &docs,
        cal_cases,
        cal_state_strs,
        BaseLane::Modelless,
        &|_cfg| {
            Err(
                "derived echo probe: the nb/ridge build seam is never reached at the \
                 modelless base — an internal routing bug if this fires"
                    .to_string(),
            )
        },
        &EngineConfig::default(),
        None,
        None,
        cal_eval,
    )?;
    let relabel_fires = relabel
        .as_ref()
        .is_some_and(|e| e.permuted_cal_acc >= e.honest_cal_acc);

    // ── the paraphrase arm (T4b) — verdict as data, never a refusal.
    // The honest + base-only lines come from the same composed walks the
    // gate makes; the bar arithmetic is inlined here as the probe's
    // verdict (the gate refuses, the probe reports).
    let (paraphrase, paraphrase_skip, content_margin, retention_ratio) = if !has_content_ops(recipe)
    {
        (
            None,
            Some("control recipe — no content ops to echo".to_string()),
            None,
            None,
        )
    } else {
        let cal_base: Vec<Vec<Vec<f64>>> = cal_eval.probs.clone();
        let control = Recipe {
            suite: recipe.suite.clone(),
            base_lane: recipe.base_lane,
            features: Vec::new(),
            rescoring: Vec::new(),
        };
        let control_fit =
            DerivedFit::fit(&control, &docs, labels.len()).map_err(|e| e.to_string())?;
        let acc = |ok: &[bool]| {
            if ok.is_empty() {
                0.0
            } else {
                ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64
            }
        };
        let honest_ok = composed_picks(&fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
        let base_only_ok =
            composed_picks(&control_fit, &control, cal_cases, cal_state_strs, &cal_base)?;
        let honest = acc(&honest_ok);
        let base_only = acc(&base_only_ok);
        let margin = honest - base_only;
        if margin <= 0.0 {
            (
                None,
                Some(format!(
                    "zero content margin on cal (honest {honest:.4} vs base-only {base_only:.4}) \
                     — the content ops contribute nothing for a paraphrase to destroy"
                )),
                Some(margin),
                None,
            )
        } else {
            let seed = slot_seed(spec_name, "derived-echo-paraphrase");
            let (para_docs, pstats) = paraphrase_docs(&docs, labels.len(), seed);
            if pstats.n_tokens_substituted == 0 {
                (
                    None,
                    Some(
                        "vacuous paraphrase — zero substitutions (the pool cannot move the corpus)"
                            .to_string(),
                    ),
                    Some(margin),
                    None,
                )
            } else {
                let para_fit =
                    DerivedFit::fit(recipe, &para_docs, labels.len()).map_err(|e| e.to_string())?;
                let para_ok =
                    composed_picks(&para_fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
                let para = acc(&para_ok);
                let m_para = para - base_only;
                let ratio = m_para / margin;
                let report = ParaphraseEchoReport {
                    honest_cal_acc: honest,
                    paraphrased_cal_acc: para,
                    base_only_cal_acc: base_only,
                    n_cal,
                    n_docs_paraphrased: pstats.n_docs_paraphrased,
                    n_tokens_substituted: pstats.n_tokens_substituted,
                    n_tokens_drawn: pstats.n_tokens_drawn,
                    seed,
                };
                (Some(report), None, Some(margin), Some(ratio))
            }
        }
    };
    let paraphrase_fires = retention_ratio.is_some_and(|r| r < 0.5);

    Ok(EchoProbeSuite {
        suite: spec_name.to_string(),
        ops: op_names(recipe),
        recipe_digest,
        n_cal,
        relabel,
        relabel_fires,
        paraphrase,
        paraphrase_skip,
        paraphrase_fires,
        content_margin,
        retention_ratio,
    })
}

/// The relabel ladder: the first drawn ordering that MOVES something,
/// with the seed that drew it. The shuffle is a Fisher–Yates draw and
/// CAN be the identity (a fixed seed picking j = i at every step) —
/// echoing a fit against itself would fire the gate on every recipe, so
/// the ladder walks deterministic seed derivatives until the ordering
/// moves; bounded, exhaustion refuses loud (measure-zero).
fn relabel_order(n: usize, seed: u64) -> Result<(Vec<usize>, u64), String> {
    let mut attempt = 0u64;
    loop {
        let attempt_seed = seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        // perm_orderings' FIRST ordering is the identity — the SECOND is
        // the shuffle this ladder draws.
        let candidate = perm_orderings(n, 2, attempt_seed)
            .pop()
            .ok_or_else(|| "derived lane: the permutation pool came back empty".to_string())?;
        if candidate.iter().enumerate().any(|(i, o)| i != *o) {
            return Ok((candidate, attempt_seed));
        }
        attempt += 1;
        if attempt >= 64 {
            return Err(
                "derived lane: the relabel ladder drew only identity orderings — refusing \
                 rather than echoing a fit against itself"
                    .to_string(),
            );
        }
    }
}

/// The T4a relabel echo: re-fit on a Sattolo-permuted label assignment
/// (seeded from the suite name), score the CAL slice under both fits
/// with the SAME base probs, compare. `None` on a sub-2-label suite
/// (Sattolo degenerates to the identity — nothing to relabel).
#[allow(clippy::too_many_arguments)]
fn relabel_echo<const N: usize>(
    fit: &DerivedFit,
    recipe: &Recipe,
    spec_name: &str,
    labels: &[String],
    docs: &[(String, usize)],
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
    base_lane: BaseLane,
    build: &dyn Fn(EngineConfig) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String>,
    base_cfg: &EngineConfig,
    nb_posture: Option<NbPosture>,
    ridge_scale: Option<f32>,
    cal_eval: &Eval,
) -> Result<Option<EchoReport>, String> {
    if labels.len() < 2 {
        return Ok(None);
    }
    let seed = slot_seed(spec_name, "derived-echo-relabel");
    let (order, order_seed) = relabel_order(labels.len(), seed)?;
    // The permuted fit: same docs, labels mapped through the Sattolo order.
    let permuted_docs: Vec<(String, usize)> = docs
        .iter()
        .map(|(text, label)| (text.clone(), order[*label]))
        .collect();
    let permuted_fit =
        DerivedFit::fit(recipe, &permuted_docs, labels.len()).map_err(|e| e.to_string())?;
    // The cal base probs: the honest head over cal. For the modelless
    // base this is `cal_eval` (already computed by the run); nb/ridge
    // rebuild (a cal-side read — unrestricted by the frozen law).
    let cal_base: Vec<Vec<Vec<f64>>> = match base_lane {
        BaseLane::Modelless => cal_eval.probs.clone(),
        BaseLane::Nb => build_and_eval(
            build,
            nb_cfg(base_cfg, nb_posture, spec_name)?,
            cal_cases,
            cal_state_strs,
        )?,
        BaseLane::Ridge => build_and_eval(
            build,
            ridge_cfg(base_cfg, ridge_scale, spec_name)?,
            cal_cases,
            cal_state_strs,
        )?,
    };
    let honest_ok = composed_picks(fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
    let permuted_ok = composed_picks(&permuted_fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
    let acc = |ok: &[bool]| {
        if ok.is_empty() {
            0.0
        } else {
            ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64
        }
    };
    Ok(Some(EchoReport {
        honest_cal_acc: acc(&honest_ok),
        permuted_cal_acc: acc(&permuted_ok),
        n_cal: honest_ok.len(),
        seed: order_seed,
    }))
}

/// The T4b paraphrase echo (the TEXT axis): re-fit on a paraphrased copy
/// of the cal docs (same labels — the generator substitutes same-label
/// pool tokens, train-pool-only), score the ORIGINAL cal probes under
/// both fits with the SAME base probs, compare against the base-only
/// line. The pre-registered bar (plan 015 T4b): the paraphrased fit must
/// RETAIN at least half of the content margin over base-only — a fit
/// keyed on exact surface strings loses the strings to the paraphrase
/// and collapses toward the line (the refusal fires BEFORE the test
/// read). `None` on a content margin of zero (the content ops contribute
/// nothing on cal — nothing for a paraphrase to destroy) or a vacuous
/// paraphrase (zero substitutions — the pool cannot move the corpus).
#[allow(clippy::too_many_arguments)]
fn paraphrase_echo<const N: usize>(
    fit: &DerivedFit,
    recipe: &Recipe,
    spec_name: &str,
    labels: &[String],
    docs: &[(String, usize)],
    cal_cases: &[SuiteCase],
    cal_state_strs: &[String],
    base_lane: BaseLane,
    build: &dyn Fn(EngineConfig) -> Result<(DecisionEngine<N, EMBED_DIM>, Vec<String>), String>,
    base_cfg: &EngineConfig,
    nb_posture: Option<NbPosture>,
    ridge_scale: Option<f32>,
    cal_eval: &Eval,
) -> Result<Option<ParaphraseEchoReport>, String> {
    // The base-only line: the composed accuracy of a CONTROL recipe (no
    // features, no rescoring — pure base argmax) over the same base
    // probs — the margin bar's zero. The control stays EMPTY even when
    // the recipe carries rescoring ops: a Coverage rescoring without
    // features refuses at fit, and the zero of the margin is the base
    // lane alone by the pre-registered definition (plan 015 T4b).
    let control = Recipe {
        suite: recipe.suite.clone(),
        base_lane: recipe.base_lane,
        features: Vec::new(),
        rescoring: Vec::new(),
    };
    let cal_base: Vec<Vec<Vec<f64>>> = match base_lane {
        BaseLane::Modelless => cal_eval.probs.clone(),
        BaseLane::Nb => build_and_eval(
            build,
            nb_cfg(base_cfg, nb_posture, spec_name)?,
            cal_cases,
            cal_state_strs,
        )?,
        BaseLane::Ridge => build_and_eval(
            build,
            ridge_cfg(base_cfg, ridge_scale, spec_name)?,
            cal_cases,
            cal_state_strs,
        )?,
    };
    let control_fit = DerivedFit::fit(&control, docs, labels.len()).map_err(|e| e.to_string())?;
    let base_only_ok =
        composed_picks(&control_fit, &control, cal_cases, cal_state_strs, &cal_base)?;
    let honest_ok = composed_picks(fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
    let acc = |ok: &[bool]| {
        if ok.is_empty() {
            0.0
        } else {
            ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64
        }
    };
    let base_only = acc(&base_only_ok);
    let honest_cal_acc = acc(&honest_ok);
    let margin_honest = honest_cal_acc - base_only;
    if margin_honest <= 0.0 {
        // The content ops contribute nothing on cal — a paraphrase has
        // no margin to destroy; the echo is vacuous, disclosed.
        return Ok(None);
    }
    // The paraphrased fit: same labels, paraphrased texts (train-pool
    // only — `paraphrase_docs` draws replacements from these docs).
    let seed = slot_seed(spec_name, "derived-echo-paraphrase");
    let (para_docs, pstats) = paraphrase_docs(docs, labels.len(), seed);
    if pstats.n_tokens_substituted == 0 {
        // The pool cannot move this corpus — the echo would compare a
        // fit against itself. Vacuous, disclosed.
        return Ok(None);
    }
    let para_fit = DerivedFit::fit(recipe, &para_docs, labels.len()).map_err(|e| e.to_string())?;
    let para_ok = composed_picks(&para_fit, recipe, cal_cases, cal_state_strs, &cal_base)?;
    let para_acc = acc(&para_ok);
    Ok(Some(ParaphraseEchoReport {
        honest_cal_acc,
        paraphrased_cal_acc: para_acc,
        base_only_cal_acc: base_only,
        n_cal: para_ok.len(),
        n_docs_paraphrased: pstats.n_docs_paraphrased,
        n_tokens_substituted: pstats.n_tokens_substituted,
        n_tokens_drawn: pstats.n_tokens_drawn,
        seed,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::derived_recipe::Recipe;
    use crate::harness::suites::{GoldAnswer, SuiteQuestion};

    /// A tfidf+rrf recipe (the echo arm's scope — content ops present).
    fn content_recipe() -> Recipe {
        serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless",
                "features":[
                  {"op":"tfidf","max_features":{"value":64,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
                ],
                "rescoring":[]}"#,
        )
        .expect("parses")
    }

    fn control_recipe() -> Recipe {
        serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless","features":[],"rescoring":[]}"#,
        )
        .expect("parses")
    }

    /// One choice question over two options with gold `label`.
    fn choice_case(id: &str, text: &str, label: usize) -> SuiteCase {
        SuiteCase {
            id: id.to_string(),
            state: serde_json::json!({"text": text}),
            questions: vec![SuiteQuestion {
                qid: "q".to_string(),
                kind: QKind::Choice,
                instructions: "pick".to_string(),
                criteria: serde_json::json!({"a": {}, "b": {}}),
            }],
            gold: vec![GoldAnswer {
                idx: label,
                soft: Vec::new(),
                gold_score: None,
            }],
        }
    }

    /// The degenerate echo fixture: every cal doc carries the SAME text
    /// with alternating labels → the centroids (and thus the tfidf
    /// lists) are identical under ANY label assignment → the permuted
    /// accuracy EQUALS the honest one → the gate's >= verdict FIRES.
    fn degenerate_cal() -> (Vec<SuiteCase>, Vec<String>) {
        let mut cases = Vec::with_capacity(6);
        let mut strs = Vec::with_capacity(6);
        for i in 0..6 {
            let label = i % 2;
            cases.push(choice_case(
                &format!("cal:{i}"),
                "the same state text",
                label,
            ));
            strs.push("the same state text".to_string());
        }
        (cases, strs)
    }

    #[test]
    fn the_echo_fires_when_the_fit_cannot_read_labels() {
        let recipe = content_recipe();
        let (cal_cases, cal_strs) = degenerate_cal();
        let _labels = ["a".to_string(), "b".to_string()];
        // The echo's base probs ride the modelless path — hand-built
        // here (the base is inert for this fixture; no engine needed).
        let cal_base: Vec<Vec<Vec<f64>>> = cal_cases
            .iter()
            .map(|c| vec![vec![0.5, 0.5]; c.questions.len()])
            .collect();
        let docs = cal_docs(&cal_cases, &cal_strs).expect("docs");
        let fit = DerivedFit::fit(&recipe, &docs, 2).expect("fit");
        // The echo body minus the engine arms (the modelless path).
        let seed = slot_seed("sst5", "derived-echo-relabel");
        // The shared ladder: the first drawn ordering that MOVES.
        let (order, _order_seed) = relabel_order(2, seed).expect("order");
        let permuted_docs: Vec<(String, usize)> =
            docs.iter().map(|(t, l)| (t.clone(), order[*l])).collect();
        let permuted_fit = DerivedFit::fit(&recipe, &permuted_docs, 2).expect("fit");
        let honest_ok =
            composed_picks(&fit, &recipe, &cal_cases, &cal_strs, &cal_base).expect("honest");
        let permuted_ok = composed_picks(&permuted_fit, &recipe, &cal_cases, &cal_strs, &cal_base)
            .expect("permuted");
        let acc = |ok: &[bool]| ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64;
        // Identical text + alternating labels → identical fits → equal
        // accuracies → the gate's >= verdict FIRES.
        assert_eq!(
            acc(&honest_ok),
            acc(&permuted_ok),
            "degenerate fits agree exactly"
        );
        // And the ladder's order really moved something (n=2 non-identity
        // = the swap).
        assert_eq!(order, vec![1, 0], "the 2-label non-identity permutation");
    }

    #[test]
    fn a_label_reading_fit_survives_the_echo() {
        // THREE labels (a 2-label fixture cannot degrade — a rank swap
        // fuses to an exact tie and the first-index law keeps slot 0
        // standing): cat / mouse / dog clusters, the base ranks each
        // doc's TRUE label first (a realistic incumbent), and the
        // content lists agree → the honest fit classifies perfectly.
        // Under the PERMUTED fit the content ranks the permuted label
        // first while the base still ranks the true one → the two-list
        // rank swap fuses to an exact tie on the top pair and the
        // first-index law settles toward the smaller index — docs whose
        // true label is not that index read WRONG. Strictly worse, never
        // equal → the gate's >= verdict does NOT fire (the recipe
        // survives).
        let recipe = content_recipe();
        let texts = [
            ("the cat sat on the mat", 0usize),
            ("a cat napped on the mat", 0),
            ("the mouse hid under the bed", 1),
            ("a mouse ran under the couch", 1),
            ("the dog barked at the post", 2),
            ("a dog growled at the gate", 2),
        ];
        let cases: Vec<SuiteCase> = texts
            .iter()
            .enumerate()
            .map(|(i, (t, l))| {
                let mut c = choice_case(&format!("cal:{i}"), t, *l);
                c.questions[0].criteria = serde_json::json!({"a": {}, "b": {}, "c": {}});
                c
            })
            .collect();
        let strs: Vec<String> = texts.iter().map(|(t, _)| t.to_string()).collect();
        let _labels = ["cat".to_string(), "mouse".to_string(), "dog".to_string()];
        // The base ranks each doc's true label first (any magnitudes —
        // RRF reads ranks only).
        let cal_base: Vec<Vec<Vec<f64>>> = cases
            .iter()
            .map(|c| {
                let mut v = vec![0.2, 0.2, 0.2];
                v[c.gold[0].idx] = 0.6;
                vec![v; c.questions.len()]
            })
            .collect();
        let docs = cal_docs(&cases, &strs).expect("docs");
        let fit = DerivedFit::fit(&recipe, &docs, 3).expect("fit");
        let honest_ok = composed_picks(&fit, &recipe, &cases, &strs, &cal_base).expect("honest");
        assert!(
            honest_ok.iter().all(|o| *o),
            "the honest fit classifies the cal slice perfectly: {honest_ok:?}"
        );
        let seed = slot_seed("sst5", "derived-echo-relabel");
        let (order, _order_seed) = relabel_order(3, seed).expect("order");
        let permuted_docs: Vec<(String, usize)> =
            docs.iter().map(|(t, l)| (t.clone(), order[*l])).collect();
        let permuted_fit = DerivedFit::fit(&recipe, &permuted_docs, 3).expect("fit");
        let permuted_ok =
            composed_picks(&permuted_fit, &recipe, &cases, &strs, &cal_base).expect("permuted");
        let acc = |ok: &[bool]| ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64;
        assert!(
            acc(&permuted_ok) < acc(&honest_ok),
            "the permuted fit reads worse ({} < {} under order {order:?})",
            acc(&permuted_ok),
            acc(&honest_ok)
        );
    }

    #[test]
    fn noul_cal_questions_refuse_by_name() {
        let (mut cal_cases, cal_strs) = degenerate_cal();
        cal_cases[0].questions[0].kind = QKind::Noul;
        let e = cal_docs(&cal_cases, &cal_strs).unwrap_err();
        assert!(e.contains("noul"), "{e}");
    }

    #[test]
    fn pairing_arithmetic_known_answer() {
        // incumbent 5/10, derived 6/10; flips at 3 (F→T), 4 (F→T),
        // 8 (T→F) = 3 flips (2 to-correct, 1 to-wrong); Δ +0.1.
        let inc = [
            true, true, true, false, false, false, true, false, true, false,
        ];
        let der = [
            true, true, true, true, true, false, true, false, false, false,
        ];
        let p = pair_and_delta(&der, &inc).expect("pair");
        assert!((p.incumbent.accuracy - 0.5).abs() < 1e-12);
        assert!((p.derived.accuracy - 0.6).abs() < 1e-12);
        assert_eq!(p.flips, 3);
        assert_eq!(p.flips_to_correct, 2);
        assert_eq!(p.flips_to_wrong, 1);
        assert_eq!(p.n, 10);
        assert!((p.delta_acc - 0.1).abs() < 1e-12);
        assert!(p.delta_lcb95 < p.delta_acc, "LCB under the point estimate");
    }

    #[test]
    fn pairing_degrades_honestly_on_empty() {
        let p = pair_and_delta(&[], &[]).expect("empty pair");
        assert_eq!((p.incumbent.accuracy, p.derived.accuracy), (0.0, 0.0));
        assert_eq!(p.n, 0);
    }

    #[test]
    fn the_ledger_refuses_a_second_read_and_supersedes_on_declare() {
        let dir = std::env::temp_dir().join(format!(
            "derived_lane_test_{}_{}_ledger",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("tmp dir");
        let path = dir.join("ledger.json");

        let mut ledger = DerivedReadLedger::load(&path).expect("empty ledger");
        assert_eq!(ledger.entries.len(), 0);
        let entry = DerivedLedgerEntry {
            suite: "sst5".to_string(),
            split_digest: "abc".to_string(),
            recipe_digest: "deadbeef".to_string(),
            stamped_at_unix: 1,
            incumbent_acc: 0.5,
            derived_acc: 0.6,
            delta_acc: 0.1,
            new_holdout: false,
            supersedes: None,
        };
        ledger.stamp_and_save(entry, &path).expect("first stamp");

        // Reload + check: the second read on the same (suite, split)
        // refuses, naming the remedy.
        let reloaded = DerivedReadLedger::load(&path).expect("reload");
        assert_eq!(reloaded.entries.len(), 1);
        let e = reloaded.check("sst5", "abc", false).unwrap_err();
        assert!(e.contains("frozen-read refusal"), "{e}");
        assert!(e.contains("--derived-new-holdout"), "{e}");
        // A different split reads free.
        assert_eq!(
            reloaded.check("sst5", "other", false).expect("no prior"),
            None
        );
        // The new-holdout declare returns the superseded record.
        let sup = reloaded
            .check("sst5", "abc", true)
            .expect("supersede")
            .expect("carries the prior");
        assert_eq!(sup, "deadbeef@1");

        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn the_recipe_and_split_digests_are_deterministic() {
        let recipe = content_recipe();
        let (cases, _strs) = degenerate_cal();
        let a = recipe_digest_of(&recipe);
        let b = recipe_digest_of(&recipe);
        assert_eq!(a, b);
        assert_eq!(a.len(), 64, "blake3 hex");
        let sa = split_digest_of("sst5", &cases);
        let sb = split_digest_of("sst5", &cases);
        assert_eq!(sa, sb);
        // A different suite name (or a reordered case) digests apart.
        assert_ne!(sa, split_digest_of("banking77", &cases));
        let mut reordered = cases.clone();
        reordered.reverse();
        assert_ne!(sa, split_digest_of("sst5", &reordered));
    }

    #[test]
    fn control_recipes_skip_the_echo_scope() {
        assert!(!has_content_ops(&control_recipe()));
        assert!(has_content_ops(&content_recipe()));
    }

    /// The paraphrase-echo fixture: three same-label clusters whose docs
    /// SHARE vocabulary inside the label (so the substitution pool is
    /// populated and the paraphrase preserves label evidence), with a
    /// WEAK base (uniform — the content fit owns the whole margin).
    fn paraphrase_cal() -> (Vec<SuiteCase>, Vec<String>, Vec<Vec<Vec<f64>>>) {
        let texts = [
            ("the cat sat on the mat", 0usize),
            ("a cat napped on the mat", 0),
            ("the cat rested quietly here", 0),
            ("the mouse hid under the bed", 1),
            ("a mouse ran under the couch", 1),
            ("the mouse scurried beneath there", 1),
            ("the dog barked at the post", 2),
            ("a dog growled at the gate", 2),
            ("the dog waited near outside", 2),
        ];
        let cases: Vec<SuiteCase> = texts
            .iter()
            .enumerate()
            .map(|(i, (t, l))| {
                let mut c = choice_case(&format!("cal:{i}"), t, *l);
                c.questions[0].criteria = serde_json::json!({"a": {}, "b": {}, "c": {}});
                c
            })
            .collect();
        let strs: Vec<String> = texts.iter().map(|(t, _)| t.to_string()).collect();
        // The WEAK base: uniform — argmax-first answers slot 0, so the
        // content fit owns the entire margin (the bar's discriminating
        // posture).
        let cal_base: Vec<Vec<Vec<f64>>> = cases
            .iter()
            .map(|c| vec![vec![0.2, 0.2, 0.2]; c.questions.len()])
            .collect();
        (cases, strs, cal_base)
    }

    #[test]
    fn the_paraphrase_echo_survives_a_structure_reading_fit() {
        let recipe = content_recipe();
        let (cal_cases, strs, cal_base) = paraphrase_cal();
        let _labels = ["cat".to_string(), "mouse".to_string(), "dog".to_string()];
        let docs = cal_docs(&cal_cases, &strs).expect("docs");
        let fit = DerivedFit::fit(&recipe, &docs, 3).expect("fit");
        let acc = |ok: &[bool]| {
            if ok.is_empty() {
                0.0
            } else {
                ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64
            }
        };
        let honest_ok =
            composed_picks(&fit, &recipe, &cal_cases, &strs, &cal_base).expect("honest");
        let honest = acc(&honest_ok);
        // The echo body minus the engine arms (the modelless path): the
        // control recipe for the base-only line, the seed from the same
        // slot_seed call the echo makes.
        let control = Recipe {
            suite: recipe.suite.clone(),
            base_lane: recipe.base_lane,
            features: Vec::new(),
            rescoring: Vec::new(),
        };
        let control_fit = DerivedFit::fit(&control, &docs, 3).expect("control fit");
        let base_only = acc(
            &composed_picks(&control_fit, &control, &cal_cases, &strs, &cal_base).expect("base"),
        );
        let seed = slot_seed("sst5", "derived-echo-paraphrase");
        let (para_docs, pstats) = paraphrase_docs(&docs, 3, seed);
        assert!(
            pstats.n_tokens_substituted > 0,
            "the shared-vocab fixture must produce substitutions"
        );
        let para_fit = DerivedFit::fit(&recipe, &para_docs, 3).expect("para fit");
        let para =
            acc(&composed_picks(&para_fit, &recipe, &cal_cases, &strs, &cal_base).expect("para"));
        // THE BAR (pre-registered): the paraphrased fit retains at least
        // half the content margin over base-only.
        let margin = honest - base_only;
        assert!(
            margin > 0.0,
            "the content fit must own margin here (honest {honest}, base {base_only})"
        );
        assert!(
            para - base_only >= 0.5 * margin,
            "the structure-reading fit survives the paraphrase (honest {honest}, para {para}, base {base_only})"
        );
    }

    #[test]
    fn the_paraphrase_echo_is_vacuous_without_a_pool() {
        // Every content token unique to its doc: no same-label pool, zero
        // substitutions → the echo refuses to compare a fit against
        // itself (the gate discloses a None).
        let texts = [
            ("aaaabbbbccccdddd eee", 0usize),
            ("ffffgggghhhhiiii eee", 0),
            ("jjjjkkkkllllmmmm eee", 1),
            ("nnnnooooppppqqqq eee", 1),
        ];
        let cases: Vec<SuiteCase> = texts
            .iter()
            .enumerate()
            .map(|(i, (t, l))| {
                let mut c = choice_case(&format!("cal:{i}"), t, *l);
                c.questions[0].criteria = serde_json::json!({"a": {}, "b": {}});
                c
            })
            .collect();
        let strs: Vec<String> = texts.iter().map(|(t, _)| t.to_string()).collect();
        let labels = ["x".to_string(), "y".to_string()];
        let docs = cal_docs(&cases, &strs).expect("docs");
        let seed = slot_seed("sst5", "derived-echo-paraphrase");
        let (para_docs, pstats) = paraphrase_docs(&docs, labels.len(), seed);
        assert_eq!(pstats.n_tokens_substituted, 0, "no pool, no substitutions");
        assert_eq!(para_docs, docs, "the corpus is untouched");
    }

    #[test]
    fn the_paraphrase_echo_vacuous_on_a_zero_content_margin() {
        // The relabel fixture's strong base (true label first): the
        // content fit adds nothing over base-only → margin 0 → the echo
        // is vacuous EVEN with a populated pool.
        let recipe = content_recipe();
        let (cal_cases, strs, _weak) = paraphrase_cal();
        let _labels = ["cat".to_string(), "mouse".to_string(), "dog".to_string()];
        // The STRONG base: true label first at 0.6.
        let cal_base: Vec<Vec<Vec<f64>>> = cal_cases
            .iter()
            .map(|c| {
                let mut v = vec![0.2, 0.2, 0.2];
                v[c.gold[0].idx] = 0.6;
                vec![v; c.questions.len()]
            })
            .collect();
        let docs = cal_docs(&cal_cases, &strs).expect("docs");
        let fit = DerivedFit::fit(&recipe, &docs, 3).expect("fit");
        let acc = |ok: &[bool]| {
            if ok.is_empty() {
                0.0
            } else {
                ok.iter().filter(|o| **o).count() as f64 / ok.len() as f64
            }
        };
        let control = Recipe {
            suite: recipe.suite.clone(),
            base_lane: recipe.base_lane,
            features: Vec::new(),
            rescoring: Vec::new(),
        };
        let control_fit = DerivedFit::fit(&control, &docs, 3).expect("control fit");
        let honest =
            acc(&composed_picks(&fit, &recipe, &cal_cases, &strs, &cal_base).expect("honest"));
        let base_only = acc(
            &composed_picks(&control_fit, &control, &cal_cases, &strs, &cal_base).expect("base"),
        );
        assert!(
            honest - base_only <= 0.0,
            "fixture premise: the strong base leaves no content margin (honest {honest}, base {base_only})"
        );
        // The seed path still produces a populated pool here (the same
        // corpus substituted fine in the weak-base test) — the margin
        // guard, not the pool, is what makes this echo vacuous.
        let seed = slot_seed("sst5", "derived-echo-paraphrase");
        let (_, pstats) = paraphrase_docs(&docs, 3, seed);
        assert!(
            pstats.n_tokens_substituted > 0,
            "fixture premise: the pool is populated"
        );
    }

    #[test]
    fn op_names_walk_the_declared_order() {
        let recipe: Recipe = serde_json::from_str(
            r#"{"suite":"sst5","base_lane":"modelless",
                "features":[
                  {"op":"tfidf","max_features":{"value":8,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
                ],
                "rescoring":[
                  {"op":"margin","weight":{"value":0.3,"tag":{"kind":"cal-fit","split":"t"}}},
                  {"op":"positional-band","bands":{"value":[{"lo":0,"hi":1,"weight":1.0}],"tag":{"kind":"cite","ref":"t"}}}
                ]}"#,
        )
        .expect("parses");
        assert_eq!(
            op_names(&recipe),
            vec!["tfidf", "rr-fusion", "margin", "positional-band"]
        );
    }
}
