//! The suffix-correction arm (riir-reflex issue 146, Research 716 F2) —
//! the harness side of the bytegram family's classification seat.
//!
//! Design (delegated verdict, recorded in the issue): the table is
//! corrections-as-data fitted OUT-OF-TREE (`engramer-rs
//! examples/fit_suite.rs` mass-balance over the suite's CAL token dump);
//! this lane dumps the cal tokens, loads the emitted table with the
//! provenance refusal battery, fits the additive mixing weight λ on the
//! CAL split ONLY, and takes ONE frozen test read per (suite, split)
//! under its own suffix read ledger. Four arms on identical prompts:
//! literal-only / suffix-corrected / base (the seated gate posture) /
//! base+existing-abstention — plus the correction composed with the same
//! gate mask. The engine and the serving path are untouched: every arm
//! recomputes picks POST-HOC from the per-option probabilities the
//! modelless lane already carries.
//!
//! Rejection law (Research 716, verbatim): "Reject the combination if
//! recall improves by editing more negatives."
//!
//! Decline-on-miss (the Engramer law): a suffix with no informative row
//! at any fitted order leaves the drafter's scores untouched — the
//! corrected pick is the literal pick by construction, asserted per
//! question.

use super::{Eval, RunOptions, SUITES, SuiteCase, derived_lane::split_digest_of};
use crate::harness::box_state::BoxState;
use crate::harness::suffix_table::{
    LAMBDA_GRID, Vocab, corrections_for, corrections_for_row, family_key, load_vocab, word_ids,
    word_tokens,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const LEDGER_FORMAT_VERSION: u32 = 1;
pub const DEFAULT_LEDGER_PATH: &str = ".benchmarks/suffix_read_ledger.json";
/// The dumped files' naming convention (the arm re-derives the same
/// paths from the table directory).
pub fn tokens_path(dir: &Path, suite: &str) -> PathBuf {
    dir.join(format!("cal_{suite}.tokens"))
}
pub fn vocab_path(dir: &Path, suite: &str) -> PathBuf {
    dir.join(format!("cal_{suite}.vocab.json"))
}
pub fn meta_path(dir: &Path, suite: &str) -> PathBuf {
    dir.join(format!("cal_{suite}.meta.txt"))
}
pub fn table_path(dir: &Path, suite: &str) -> PathBuf {
    dir.join(format!("{suite}.suffix_table.json"))
}

/// The arm's wiring (the RunOptions accessor builds it; owned paths so
/// it can ride `ModellessInput` by value).
#[derive(Clone, Debug)]
pub struct SuffixArm {
    pub table_dir: PathBuf,
    pub ledger_path: PathBuf,
    pub new_holdout: bool,
}

// ── the cal dump (the `--suffix-dump-cal` exclusive mode) ───────────────

#[derive(Serialize, Clone, Debug)]
pub struct SuffixDumpSuite {
    pub suite: String,
    pub n_docs: usize,
    pub n_held_out_docs: usize,
    pub held_out_family: String,
    pub vocab_words: usize,
    pub option_token_base: u32,
    pub n_options: usize,
    pub tokens_path: PathBuf,
    pub table_path_hint: PathBuf,
}

#[derive(Serialize, Clone, Debug)]
pub struct SuffixDumpReport {
    pub suites: Vec<SuffixDumpSuite>,
    pub skipped: Vec<String>,
}

fn case_text(case: &SuiteCase) -> Result<String, String> {
    // The input text's key is suite-shaped (banking77 mteb speaks
    // `message`; the generic datasets-server mirror speaks `text`) — read
    // both, refuse when neither carries a string (the arm is text-keyed;
    // a synthesized state is no suffix surface).
    for key in ["text", "message"] {
        if let Some(s) = case.state.get(key).and_then(|v| v.as_str()) {
            return Ok(s.to_string());
        }
    }
    Err(format!(
        "case {}: no state.text/state.message — the suffix arm is text-keyed",
        case.id
    ))
}

/// The held-out wording family: the LARGEST cal family (first-3-words
/// key), ties to the lexicographically smallest. Deterministic on the
/// texts alone. The family is excluded from the FIT (its questions never
/// enter the dump) so the test read measures cross-family generalization.
fn held_out_family_of(texts: &[String]) -> Option<(String, usize)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for t in texts {
        if t.is_empty() {
            continue;
        }
        *counts.entry(family_key(t)).or_insert(0) += 1;
    }
    let mut best: Option<(String, usize)> = None;
    for (k, n) in counts {
        if best.as_ref().is_none_or(|(_, bn)| n > *bn) {
            best = Some((k, n));
        }
    }
    best
}

/// `--suffix-dump-cal <dir>`: per named suite, dump the CAL split as
/// token docs (gold option's synthetic id LAST), the vocab map, the meta
/// KEY=VALUE file and the blake3 sidecar — everything the out-of-tree
/// fit consumes. The held-out wording family is EXCLUDED from the dump.
pub fn dump_cal(opts: &RunOptions, out_dir: &Path) -> Result<SuffixDumpReport, String> {
    if opts.suites.is_empty() {
        return Err("--suffix-dump-cal needs --suites (the dump is per-suite; the held-out family is a per-suite decision)".into());
    }
    std::fs::create_dir_all(out_dir).map_err(|e| format!("create {}: {e}", out_dir.display()))?;
    let mut report = SuffixDumpReport {
        suites: Vec::new(),
        skipped: Vec::new(),
    };
    for name in &opts.suites {
        let Some(spec) = SUITES.iter().find(|s| s.name == *name) else {
            return Err(format!("--suffix-dump-cal: unknown suite {name:?}"));
        };
        if spec.synthetic.is_some() || spec.dataset_dir.is_empty() {
            report.skipped.push(format!(
                "{name}: synthetic/authored suite — the suffix arm is a dataset lane"
            ));
            continue;
        }
        let prepared = super::prepare(spec, &opts.datasets_dir)?;
        let texts = prepared
            .cal_cases
            .iter()
            .map(case_text)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{name}: {e}"))?;
        // n_options: the max question arity over cal (banking77: 77).
        let n_options = prepared
            .cal_cases
            .iter()
            .flat_map(|c| c.questions.iter())
            .map(|q| match &q.criteria {
                serde_json::Value::Object(m) => m.len(),
                serde_json::Value::Array(a) => a.len(),
                _ => 2,
            })
            .max()
            .unwrap_or(2);
        // Vocab: "<unk>" → 0, then every cal word in first-seen order.
        let mut vocab: Vocab = BTreeMap::new();
        vocab.insert("<unk>".to_string(), 0);
        let mut next_id: u32 = 1;
        let mut ids_per_q: Vec<Vec<u32>> = Vec::with_capacity(texts.len());
        for t in &texts {
            let tokens = word_tokens(t);
            let mut ids = Vec::with_capacity(tokens.len());
            for tok in tokens {
                let id = match vocab.get(&tok) {
                    Some(&id) => id,
                    None => {
                        let id = next_id;
                        vocab.insert(tok, id);
                        next_id += 1;
                        id
                    }
                };
                ids.push(id);
            }
            ids_per_q.push(ids);
        }
        let option_token_base = next_id;
        // Docs: one line per cal question NOT in the held-out family —
        // the word ids, then the gold's synthetic id LAST.
        let Some((family, _)) = held_out_family_of(&texts) else {
            return Err(format!("{name}: cal split is empty — nothing to dump"));
        };
        let mut lines: Vec<String> = Vec::new();
        let mut n_held_out_docs = 0usize;
        for (ci, case) in prepared.cal_cases.iter().enumerate() {
            let in_family = family_key(&texts[ci]) == family;
            for (qi, _q) in case.questions.iter().enumerate() {
                let gold = case.gold[qi].idx;
                if gold >= n_options {
                    return Err(format!(
                        "{name}: cal case {} gold idx {gold} outside n_options {n_options}",
                        case.id
                    ));
                }
                if in_family {
                    n_held_out_docs += 1;
                    continue;
                }
                let mut line = String::new();
                for id in &ids_per_q[ci] {
                    line.push_str(&id.to_string());
                    line.push(' ');
                }
                line.push_str(&(option_token_base + gold as u32).to_string());
                lines.push(line);
            }
        }
        let tokens = tokens_path(out_dir, name);
        std::fs::write(&tokens, lines.join("\n") + "\n")
            .map_err(|e| format!("write {}: {e}", tokens.display()))?;
        let digest = {
            let bytes =
                std::fs::read(&tokens).map_err(|e| format!("read {}: {e}", tokens.display()))?;
            blake3::hash(&bytes).to_hex().to_string()
        };
        std::fs::write(
            tokens.with_file_name(format!(
                "{}.blake3",
                tokens
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
            )),
            format!("{digest}\n"),
        )
        .map_err(|e| format!("write sidecar: {e}"))?;
        let vocab_json = serde_json::to_string(&vocab).expect("vocab serialize");
        std::fs::write(vocab_path(out_dir, name), vocab_json)
            .map_err(|e| format!("write vocab: {e}"))?;
        let meta = format!(
            "format_version=1\nsuite={name}\noption_token_base={option_token_base}\nn_options={n_options}\nheld_out_family={family}\n"
        );
        std::fs::write(meta_path(out_dir, name), meta).map_err(|e| format!("write meta: {e}"))?;
        report.suites.push(SuffixDumpSuite {
            suite: name.clone(),
            n_docs: lines.len(),
            n_held_out_docs,
            held_out_family: family,
            vocab_words: vocab.len() - 1,
            option_token_base,
            n_options,
            table_path_hint: table_path(out_dir, name),
            tokens_path: tokens,
        });
    }
    Ok(report)
}

pub fn render_dump_markdown(report: &SuffixDumpReport) -> String {
    let mut md = String::from("# suffix-cal dump (riir-reflex i146)\n\n");
    md.push_str("Cal-split token dumps for the out-of-tree engramer-rs fit; the held-out wording family is EXCLUDED from each dump (the fit never sees it).\n\n");
    md.push_str("| suite | docs | held-out docs | held-out family | vocab | option base | n_options | artifacts |\n|---|---|---|---|---|---|---|---|\n");
    for s in &report.suites {
        md.push_str(&format!(
            "| {} | {} | {} | `{}` | {} | {} | {} | `{}` + `.blake3` + vocab + meta |\n",
            s.suite,
            s.n_docs,
            s.n_held_out_docs,
            s.held_out_family,
            s.vocab_words,
            s.option_token_base,
            s.n_options,
            s.tokens_path.display()
        ));
    }
    for skip in &report.skipped {
        md.push_str(&format!("\n- skipped: {skip}"));
    }
    md.push('\n');
    md
}

// ── the suffix read ledger (one frozen test read per (suite, split)) ────

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
pub struct SuffixLedgerEntry {
    pub suite: String,
    pub split_digest: String,
    pub table_digest: String,
    pub stamped_at_unix: u64,
    pub literal_acc: f64,
    pub corrected_acc: f64,
    pub delta_acc: f64,
    pub new_holdout: bool,
    pub supersedes: Option<String>,
}

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
pub struct SuffixReadLedger {
    pub format_version: u32,
    pub entries: Vec<SuffixLedgerEntry>,
}

impl SuffixReadLedger {
    /// Missing file = empty ledger; anything unparseable or wrong-version
    /// refuses — the lane never overwrites a frozen-read record it cannot
    /// read (the derived-ledger law).
    pub fn load(path: &Path) -> Result<Self, String> {
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self {
                    format_version: LEDGER_FORMAT_VERSION,
                    entries: Vec::new(),
                });
            }
            Err(e) => return Err(format!("read {}: {e}", path.display())),
        };
        let ledger: Self = serde_json::from_str(&src)
            .map_err(|e| format!("{}: unparseable ledger ({e}) — repair it by hand; the lane never rewrites a frozen-read record", path.display()))?;
        if ledger.format_version != LEDGER_FORMAT_VERSION {
            return Err(format!(
                "{}: ledger format {} != {LEDGER_FORMAT_VERSION}",
                path.display(),
                ledger.format_version
            ));
        }
        Ok(ledger)
    }

    /// Per (suite, split_digest) — a table change licenses no second read
    /// (the derived-ledger law). Prior without `--suffix-new-holdout`
    /// refuses naming the prior stamp + remedy; with it, returns the
    /// superseded stamp for the disclosure.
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
        let Some(prior) = prior else { return Ok(None) };
        let stamp = format!("{}@{}", prior.table_digest, prior.stamped_at_unix);
        if !new_holdout {
            return Err(format!(
                "suite {suite}: suffix read already stamped {stamp} for this split — ONE frozen test read per (suite, split). Re-fit λ or re-dump does not license a re-read; declare a NEW holdout with --suffix-new-holdout (it discloses this record in the new one)."
            ));
        }
        Ok(Some(stamp))
    }

    pub fn stamp_and_save(&mut self, entry: SuffixLedgerEntry, path: &Path) -> Result<(), String> {
        self.entries.push(entry);
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
        std::fs::write(&tmp, json).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("rename {}: {e}", path.display()))?;
        Ok(())
    }
}

// ── the arm (the modelless-lane seat) ───────────────────────────────────

#[derive(Serialize, Clone, Debug)]
pub struct SuffixRecord {
    pub suite: String,
    pub table_path: String,
    pub table_blake3: String,
    pub provenance: crate::harness::suffix_table::SuffixProvenance,
    pub split_digest: String,
    pub ledger: SuffixLedgerEntry,
    pub lambda_grid: Vec<f64>,
    pub lambda_chosen: f64,
    pub cal_literal_acc: f64,
    pub cal_corrected_acc: f64,
    pub n_questions: usize,
    pub hits: usize,
    pub misses: usize,
    pub literal_acc: f64,
    pub corrected_acc: f64,
    /// The seated posture (raw picks, the calibrated gate's abstain →
    /// wrong — the lane's own composition).
    pub base_gated_acc: f64,
    pub base_selective_acc: f64,
    pub base_abstain_rate: f64,
    pub corrected_gated_acc: f64,
    pub delta_acc: f64,
    pub delta_lcb95: f64,
    pub flips_to_correct: usize,
    pub flips_to_wrong: usize,
    pub rejected_by_negative_edit_law: bool,
    pub held_out_family: Option<String>,
    pub held_out_n: usize,
    pub held_out_literal_acc: f64,
    pub held_out_corrected_acc: f64,
    /// The v0.03 gate arm (issue 147): the cal application census, the
    /// τ sweep under the port's `calibrated()` law, and the two gated
    /// arms on the SAME frozen test read.
    pub gate_census: Option<GateCensus>,
    pub gate_arms: Vec<GateArmRecord>,
    /// blake3 over the sorted cal question identifiers (issue 147's split
    /// pin; no historical comparison exists — disclosed in the issue).
    pub cal_set_blake3: String,
    pub box_state: BoxState,
}

/// The cal application census (issue 147, pre-registered): the unit is
/// ONE APPLICATION (a cal question's longest-match row application).
/// helped = literal wrong → corrected gold; hurt = literal right →
/// corrected non-gold; churn = literal wrong → corrected different
/// wrong (EXCLUDED from the FPR budget); noop = the correction did not
/// move the pick. helped+hurt+churn+noop = applications (hits on cal).
#[derive(Serialize, Clone, Debug)]
pub struct GateCensus {
    pub applications: usize,
    pub helped: usize,
    pub hurt: usize,
    pub churn: usize,
    pub noop: usize,
    pub rows_with_support: usize,
    /// The pre-registered floor: 20 helped AND 20 hurt applications;
    /// below it the gate arms are typed UNMEASURABLE, never adjudicated.
    pub measurable: bool,
}

/// One gated arm's outcome on the SAME frozen test read. `arm_type` is
/// one of REJECTED / CLEARED_LAW / WITHHELD / EMPTY-GATE / UNMEASURABLE
/// (issue 147's typed vocabulary; CLEARED_LAW additionally requires
/// delta_lcb95 > 0 and only the PRIMARY arm files a GOAT plan).
#[derive(Serialize, Clone, Debug)]
pub struct GateArmRecord {
    pub kind: String,
    pub max_fpr: Option<f64>,
    pub tau: Option<f64>,
    pub no_feasible_tau: bool,
    pub admitted: usize,
    pub admitted_cal_supported: usize,
    pub admitted_zero_support: usize,
    pub flips_to_correct: usize,
    pub flips_to_wrong: usize,
    pub flips_to_correct_cal_supported: usize,
    pub flips_to_wrong_cal_supported: usize,
    pub accuracy: f64,
    pub delta_acc: f64,
    pub delta_lcb95: f64,
    pub rejected_by_negative_edit_law: bool,
    pub arm_type: String,
}

/// Post-hoc correction: per question, the longest fitted suffix wins; on
/// a miss the corrected scores ARE the host scores (decline-on-miss).
/// Returns per-question corrected picks and counts hits. Deterministic:
/// first-index argmax (the engine's tie rule), f64 arithmetic.
pub(crate) fn corrected_picks(
    table: &crate::harness::suffix_table::SuffixTableFile,
    vocab: &Vocab,
    texts: &[String],
    probs: &[Vec<f64>],
    lambda: f64,
    hits: &mut usize,
) -> Vec<usize> {
    let mut corr = Vec::new();
    let mut picks = Vec::with_capacity(probs.len());
    for (qi, p) in probs.iter().enumerate() {
        let ids = word_ids(&word_tokens(&texts[qi]), vocab);
        let hit = corrections_for(table, &ids, p.len(), &mut corr);
        *hits += usize::from(hit);
        let mut best = 0usize;
        for i in 1..p.len() {
            let c = if hit { corr[i] as f64 } else { 0.0 };
            let pi = p[i] + lambda * c;
            let pb = p[best] + lambda * (if hit { corr[best] as f64 } else { 0.0 });
            if pi > pb {
                best = i;
            }
        }
        picks.push(best);
    }
    picks
}

fn argmax_pick(probs: &[f64]) -> usize {
    let mut best = 0usize;
    for i in 1..probs.len() {
        if probs[i] > probs[best] {
            best = i;
        }
    }
    best
}

/// One row's cal application tallies (issue 147: the unit is ONE
/// APPLICATION; churn and noop are recorded but excluded from the FPR
/// budget; the row score is helped − hurt, the mined help/hurt
/// separation).
#[derive(Clone, Copy, Default)]
struct RowTally {
    helped: usize,
    hurt: usize,
    churn: usize,
    noop: usize,
}

impl RowTally {
    fn score(&self) -> i64 {
        self.helped as i64 - self.hurt as i64
    }
    fn applications(&self) -> usize {
        self.helped + self.hurt + self.churn + self.noop
    }
}

/// The τ sweep, porting the port's `calibrated()` law with issue 147's
/// signed-integer amendments: distinct score boundaries DESCENDING with
/// sentinels min(s)−1 and max(s)+1 (over rows with ≥ 1 application),
/// cumulative admission from the top, the FPR break AFTER the
/// accumulation (the breaching boundary is the last considered), cutoff
/// = boundary midpoint, tie tuple (utility, −fp, −wrong, width, cutoff)
/// kept-max with first-seen-wins (descending iteration → the highest
/// cutoff wins an exact tie). Churn NEVER enters fp/n_neg/n_pos.
/// Returns None when no boundary satisfies the budget (the caller types
/// EMPTY-GATE: the only feasible posture is zero admissions).
fn gate_tau_sweep(tallies: &[RowTally], max_fpr: Option<f64>) -> Option<(f64, i64, usize, usize)> {
    let active: Vec<&RowTally> = tallies.iter().filter(|t| t.applications() > 0).collect();
    if active.is_empty() {
        return None;
    }
    let mut scores: Vec<i64> = active.iter().map(|t| t.score()).collect();
    scores.sort_unstable();
    scores.dedup();
    let lo_sent = scores[0] - 1;
    let hi_sent = *scores.last().expect("non-empty") + 1;
    let mut boundaries = scores.clone();
    boundaries.push(lo_sent);
    boundaries.push(hi_sent);
    boundaries.sort_unstable_by(|a, b| b.cmp(a));
    let n_pos: i64 = active.iter().map(|t| t.helped as i64).sum();
    let n_neg: i64 = active.iter().map(|t| t.hurt as i64).sum();
    let mut correct = 0i64;
    let mut fp = 0i64;
    let mut wrong = 0i64;
    let mut best: Option<(i64, i64, i64, f64, f64)> = None;
    for pair in boundaries.windows(2) {
        let (upper, lower) = (pair[0], pair[1]);
        for t in active.iter().filter(|t| t.score() == upper) {
            correct += t.helped as i64;
            fp += t.hurt as i64;
            wrong += t.churn as i64;
        }
        if let Some(budget) = max_fpr
            && fp as f64 > budget * n_neg as f64
        {
            break;
        }
        let cutoff = (upper + lower) as f64 / 2.0;
        if (lower as f64) < cutoff && cutoff < 1.0e18 {
            let utility = match max_fpr {
                Some(_) => correct,
                None => correct * n_neg - fp * n_pos,
            };
            let width = (upper - lower) as f64;
            let candidate = (utility, -fp, -wrong, width, cutoff);
            if best.is_none_or(|b| candidate > b) {
                best = Some(candidate);
            }
        }
    }
    best.map(|(u, f, w, _, cutoff)| {
        (
            cutoff,
            u,
            f.unsigned_abs() as usize,
            w.unsigned_abs() as usize,
        )
    })
}

/// Admission predicate shared by the arm evaluation and its cal-split
/// accounting: the row is admitted iff its score clears τ.
fn row_scores_admitted(tallies: &[RowTally], row_idx: usize, tau: f64) -> bool {
    tallies[row_idx].score() as f64 >= tau
}

/// The gated test application (issue 147): per question, the
/// longest-match row is admitted iff s(row) ≥ τ; a refused row means the
/// LITERAL pick (no shorter-row retry — decline-on-miss semantics).
/// Returns picks + admission counts split by the row's cal support (a
/// zero-support row never applied on cal — the sweep never scored it,
/// so its admissions are reported separately per the verdict note).
fn gated_picks(
    table: &crate::harness::suffix_table::SuffixTableFile,
    vocab: &Vocab,
    texts: &[String],
    probs: &[Vec<f64>],
    lambda: f64,
    tallies: &[RowTally],
    tau: f64,
) -> (Vec<usize>, usize, usize, usize) {
    let mut hits = 0usize;
    let mut corr = Vec::new();
    let mut picks = Vec::with_capacity(probs.len());
    let mut admitted = 0usize;
    let mut admitted_zero_support = 0usize;
    for (qi, p) in probs.iter().enumerate() {
        let ids = word_ids(&word_tokens(&texts[qi]), vocab);
        let Some(row_idx) = corrections_for_row(table, &ids, p.len(), &mut corr) else {
            picks.push(argmax_pick(p));
            continue;
        };
        let zero_support = tallies[row_idx].applications() == 0;
        hits += 1;
        let mut best = 0usize;
        for i in 1..p.len() {
            let c = corr[i] as f64;
            let pi = p[i] + lambda * c;
            let pb = p[best] + lambda * corr[best] as f64;
            if pi > pb {
                best = i;
            }
        }
        if tallies[row_idx].score() as f64 >= tau {
            admitted += 1;
            if zero_support {
                admitted_zero_support += 1;
            }
            picks.push(best);
        } else {
            picks.push(argmax_pick(p));
        }
    }
    (picks, admitted, admitted_zero_support, hits)
}

fn texts_of(cases: &[SuiteCase]) -> Result<Vec<String>, String> {
    cases.iter().map(case_text).collect()
}

fn per_q_slices(cases: &[SuiteCase]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (ci, c) in cases.iter().enumerate() {
        for qi in 0..c.questions.len() {
            out.push((ci, qi));
        }
    }
    out
}

/// The arm's pass. `raw_eval` = the raw engine over the TEST split (the
/// literal surface), `cal_eval` = the raw engine over CAL (the λ fit
/// surface), `gated_eval` = the calibrated-gate engine over the TEST
/// split (the seated posture's abstain mask). Every number is post-hoc;
/// no engine config changes; no serving path is touched.
pub(crate) fn suffix_pass(
    arm: &SuffixArm,
    spec_name: &str,
    cases: &[SuiteCase],
    cal_cases: &[SuiteCase],
    raw_eval: &Eval,
    cal_eval: &Eval,
    gated_eval: &Eval,
) -> Result<SuffixRecord, String> {
    // ── the frozen-read law, BEFORE anything scores.
    let split_digest = split_digest_of(spec_name, cases);
    let mut ledger = SuffixReadLedger::load(&arm.ledger_path)?;
    let supersedes = ledger.check(spec_name, &split_digest, arm.new_holdout)?;

    // ── load the table (parse battery + digest re-hash).
    let tpath = table_path(&arm.table_dir, spec_name);
    let src = std::fs::read_to_string(&tpath)
        .map_err(|e| format!("{spec_name}: read table {}: {e}", tpath.display()))?;
    let table = crate::harness::suffix_table::SuffixTableFile::parse(&src, spec_name)
        .map_err(|e| format!("{spec_name}: {e}"))?;
    table
        .verify_corpus_digest(&tokens_path(&arm.table_dir, spec_name))
        .map_err(|e| format!("{spec_name}: {e}"))?;
    let table_digest = {
        let bytes = std::fs::read(&tpath).map_err(|e| format!("{spec_name}: read table: {e}"))?;
        blake3::hash(&bytes).to_hex().to_string()
    };
    let vocab = load_vocab(&vocab_path(&arm.table_dir, spec_name))?;

    // ── texts + flat per-question slices (test + cal).
    let texts = texts_of(cases).map_err(|e| format!("{spec_name}: {e}"))?;
    let cal_texts = texts_of(cal_cases).map_err(|e| format!("{spec_name}: {e}"))?;
    let slices = per_q_slices(cases);
    let cal_slices = per_q_slices(cal_cases);
    let flat_probs: Vec<Vec<f64>> = slices
        .iter()
        .map(|&(ci, qi)| raw_eval.probs[ci][qi].clone())
        .collect();
    let flat_cal_probs: Vec<Vec<f64>> = cal_slices
        .iter()
        .map(|&(ci, qi)| cal_eval.probs[ci][qi].clone())
        .collect();
    let golds: Vec<usize> = slices
        .iter()
        .map(|&(ci, qi)| cases[ci].gold[qi].idx)
        .collect();
    let cal_golds: Vec<usize> = cal_slices
        .iter()
        .map(|&(ci, qi)| cal_cases[ci].gold[qi].idx)
        .collect();

    // ── sanity: the literal surface IS the lane's raw surface (first-index
    // argmax over probs reproduces the engine's pick; any drift refuses —
    // never a silent mis-armed arm).
    for (i, p) in flat_probs.iter().enumerate() {
        if argmax_pick(p) != raw_eval.picks[slices[i].0][slices[i].1] {
            return Err(format!(
                "{spec_name}: literal argmax drift at slice {i} — the arm's post-hoc surface no longer matches the lane (internal error, refuse)"
            ));
        }
    }
    let literal_picks: Vec<usize> = slices
        .iter()
        .map(|&(ci, qi)| raw_eval.picks[ci][qi])
        .collect();

    // ── the λ calibration step: CAL split ONLY, ascending grid, ties to
    // the first (most conservative) λ.
    let mut cal_hits = 0usize;
    let mut cal_accs = Vec::with_capacity(LAMBDA_GRID.len());
    let mut lambda_chosen = LAMBDA_GRID[0];
    let mut best_acc = -1.0f64;
    for &lambda in LAMBDA_GRID.iter() {
        let picks = corrected_picks(
            &table,
            &vocab,
            &cal_texts,
            &flat_cal_probs,
            lambda,
            &mut cal_hits,
        );
        let acc = picks
            .iter()
            .zip(cal_golds.iter())
            .filter(|(p, g)| p == g)
            .count() as f64
            / picks.len() as f64;
        cal_accs.push(acc);
        if acc > best_acc {
            best_acc = acc;
            lambda_chosen = lambda;
        }
    }
    let cal_literal_acc = cal_golds
        .iter()
        .zip(flat_cal_probs.iter())
        .filter(|(g, p)| argmax_pick(p) == **g)
        .count() as f64
        / flat_cal_probs.len() as f64;

    // ── the ONE frozen test read (determinism ×2 pinned; the hit count
    // comes from the FIRST pass only — a second counter keeps the
    // determinism rerun from double-counting).
    let mut hits = 0usize;
    let corrected = corrected_picks(
        &table,
        &vocab,
        &texts,
        &flat_probs,
        lambda_chosen,
        &mut hits,
    );
    let mut rerun_hits = 0usize;
    let corrected2 = corrected_picks(
        &table,
        &vocab,
        &texts,
        &flat_probs,
        lambda_chosen,
        &mut rerun_hits,
    );
    if corrected != corrected2 {
        return Err(format!(
            "{spec_name}: corrected picks not deterministic — refuse"
        ));
    }
    let n = corrected.len() as f64;
    let literal_acc = literal_picks
        .iter()
        .zip(golds.iter())
        .filter(|(p, g)| p == g)
        .count() as f64
        / n;
    let corrected_acc = corrected
        .iter()
        .zip(golds.iter())
        .filter(|(p, g)| p == g)
        .count() as f64
        / n;
    // Decline-on-miss identity: a miss MUST equal the literal pick.
    let mut miss_checked = 0usize;
    let mut corr3 = Vec::new();
    for (i, p) in flat_probs.iter().enumerate() {
        let ids = word_ids(&word_tokens(&texts[i]), &vocab);
        let hit = corrections_for(&table, &ids, p.len(), &mut corr3);
        if !hit {
            miss_checked += 1;
            if corrected[i] != literal_picks[i] {
                return Err(format!(
                    "{spec_name}: decline-on-miss violated at slice {i} — a miss moved the pick"
                ));
            }
        }
    }
    let misses = miss_checked;

    // ── the seated arms (raw picks + the gate's abstain mask — the lane's
    // own composition; the correction composes with the SAME mask).
    let mut answered = 0usize;
    let mut base_ok = 0usize;
    let mut base_answered_ok = 0usize;
    let mut corrected_gated_ok = 0usize;
    for i in 0..slices.len() {
        let (ci, qi) = slices[i];
        let abstained = gated_eval.abstained[ci][qi];
        if abstained {
            continue;
        }
        answered += 1;
        if literal_picks[i] == golds[i] {
            base_ok += 1;
            base_answered_ok += 1;
        }
        if corrected[i] == golds[i] {
            corrected_gated_ok += 1;
        }
    }
    let base_gated_acc = base_ok as f64 / n;
    let base_selective_acc = if answered > 0 {
        base_answered_ok as f64 / answered as f64
    } else {
        0.0
    };
    let base_abstain_rate = (slices.len() - answered) as f64 / n;
    let corrected_gated_acc = corrected_gated_ok as f64 / n;

    // ── flips + the rejection law (Research 716, verbatim).
    let mut flips_to_correct = 0usize;
    let mut flips_to_wrong = 0usize;
    for i in 0..slices.len() {
        let was = literal_picks[i] == golds[i];
        let now = corrected[i] == golds[i];
        if !was && now {
            flips_to_correct += 1;
        } else if was && !now {
            flips_to_wrong += 1;
        }
    }
    let delta_acc = corrected_acc - literal_acc;
    let delta_lcb95 =
        crate::harness::cascade::probe_delta_lcb95(corrected_acc, literal_acc, corrected.len());
    let rejected_by_negative_edit_law = flips_to_correct > 0 && flips_to_wrong >= flips_to_correct;

    // ── the bench 215 canaries (issue 147, pre-registered): the literal
    // and ungated arms MUST reproduce 0.3940 (197/500) / 0.3280 (164/500)
    // with flips +31/−64. Any drift means the surface moved since bench
    // 215 — the re-check is VOID (refuse; never adjudicate on a drifted
    // canary).
    if n as usize == 500
        && ((literal_acc * n).round() as usize != 197
            || (corrected_acc * n).round() as usize != 164
            || flips_to_correct != 31
            || flips_to_wrong != 64)
    {
        return Err(format!(
            "{spec_name}: bench 215 canary DRIFT (literal {:.4} corrected {:.4} flips +{}/−{}) — the re-check is VOID per issue 147; diagnose before any verdict",
            literal_acc, corrected_acc, flips_to_correct, flips_to_wrong
        ));
    }

    // ── the v0.03 gate arm (issue 147). Cal replay at λ*: per question,
    // the longest-match row application is classified helped / hurt /
    // churn / noop against the cal literal pick and cal gold.
    let mut tallies = vec![RowTally::default(); table.rows.len()];
    let mut cal_apps = 0usize;
    {
        let mut corr = Vec::new();
        for (qi, p) in flat_cal_probs.iter().enumerate() {
            let ids = word_ids(&word_tokens(&cal_texts[qi]), &vocab);
            let Some(row_idx) = corrections_for_row(&table, &ids, p.len(), &mut corr) else {
                continue;
            };
            cal_apps += 1;
            let literal = argmax_pick(p);
            let mut best = 0usize;
            for i in 1..p.len() {
                let pi = p[i] + lambda_chosen * corr[i] as f64;
                let pb = p[best] + lambda_chosen * corr[best] as f64;
                if pi > pb {
                    best = i;
                }
            }
            let was_right = literal == cal_golds[qi];
            let now_right = best == cal_golds[qi];
            let moved = best != literal;
            let t = &mut tallies[row_idx];
            if !moved {
                t.noop += 1;
            } else if !was_right && now_right {
                t.helped += 1;
            } else if was_right && !now_right {
                t.hurt += 1;
            } else {
                // moved, was wrong, still wrong (right→right-but-moved is
                // logically unreachable — both picks would be the gold).
                debug_assert!(!was_right && !now_right);
                t.churn += 1;
            }
        }
    }
    let helped: usize = tallies.iter().map(|t| t.helped).sum();
    let hurt: usize = tallies.iter().map(|t| t.hurt).sum();
    let churn: usize = tallies.iter().map(|t| t.churn).sum();
    let noop: usize = tallies.iter().map(|t| t.noop).sum();
    let rows_with_support = tallies.iter().filter(|t| t.applications() > 0).count();
    let measurable = helped >= 20 && hurt >= 20;
    eprintln!(
        "[suffix-gate] {}: census applications {} (helped {} / hurt {} / churn {} / noop {}) rows-with-support {} measurable={} (floor 20/20, unit=application, churn EXCLUDED from the budget)",
        spec_name, cal_apps, helped, hurt, churn, noop, rows_with_support, measurable
    );
    let gate_census = GateCensus {
        applications: cal_apps,
        helped,
        hurt,
        churn,
        noop,
        rows_with_support,
        measurable,
    };
    // cal_set pin: blake3 over the sorted cal question identifiers (the
    // case index + first question text — the ledger's split_digest scheme
    // has no cal spelling; this pin is recorded for future attribution).
    let mut cal_ids: Vec<&str> = cal_texts.iter().map(|s| s.as_str()).collect();
    cal_ids.sort_unstable();
    let mut cal_hasher = blake3::Hasher::new();
    for id in &cal_ids {
        cal_hasher.update(id.as_bytes());
        cal_hasher.update(b"\n");
    }
    let cal_set_blake3 = cal_hasher.finalize().to_hex().to_string();

    let mut gate_arms: Vec<GateArmRecord> = Vec::new();
    if measurable {
        for (kind, max_fpr) in [("primary", Some(0.05)), ("secondary", None)] {
            let Some((tau, _utility, _fp, _wrong)) = gate_tau_sweep(&tallies, max_fpr) else {
                // No boundary satisfies the budget → the only feasible
                // posture is zero admissions → EMPTY-GATE.
                gate_arms.push(GateArmRecord {
                    kind: kind.to_string(),
                    max_fpr,
                    tau: None,
                    no_feasible_tau: true,
                    admitted: 0,
                    admitted_cal_supported: 0,
                    admitted_zero_support: 0,
                    flips_to_correct: 0,
                    flips_to_wrong: 0,
                    flips_to_correct_cal_supported: 0,
                    flips_to_wrong_cal_supported: 0,
                    accuracy: literal_acc,
                    delta_acc: 0.0,
                    delta_lcb95: 0.0,
                    rejected_by_negative_edit_law: false,
                    arm_type: "EMPTY-GATE".to_string(),
                });
                continue;
            };
            let (gated, admitted, admitted_zero_support, _gated_hits) = gated_picks(
                &table,
                &vocab,
                &texts,
                &flat_probs,
                lambda_chosen,
                &tallies,
                tau,
            );
            let g_acc = gated
                .iter()
                .zip(golds.iter())
                .filter(|(p, g)| p == g)
                .count() as f64
                / n;
            let mut g_fc = 0usize;
            let mut g_fw = 0usize;
            let mut g_fc_cal = 0usize;
            let mut g_fw_cal = 0usize;
            for i in 0..gated.len() {
                let was = literal_picks[i] == golds[i];
                let now = gated[i] == golds[i];
                if !was && now {
                    g_fc += 1;
                } else if was && !now {
                    g_fw += 1;
                }
            }
            // The cal-supported split of the flips: re-walk the test
            // questions whose flip came from an admitted row with cal
            // applications (a zero-support row was never scored by the
            // sweep — reported separately per the verdict note).
            {
                let mut corr = Vec::new();
                for i in 0..gated.len() {
                    let was = literal_picks[i] == golds[i];
                    let now = gated[i] == golds[i];
                    if was == now {
                        continue;
                    }
                    let ids = word_ids(&word_tokens(&texts[i]), &vocab);
                    if let Some(row_idx) =
                        corrections_for_row(&table, &ids, flat_probs[i].len(), &mut corr)
                        && tallies[row_idx].applications() > 0
                        && row_scores_admitted(&tallies, row_idx, tau)
                    {
                        if !was {
                            g_fc_cal += 1;
                        } else {
                            g_fw_cal += 1;
                        }
                    }
                }
            }
            let g_delta = g_acc - literal_acc;
            let g_lcb = crate::harness::cascade::probe_delta_lcb95(g_acc, literal_acc, gated.len());
            let g_rejected = g_fc > 0 && g_fw >= g_fc;
            let empty = admitted == 0 || gated == literal_picks;
            let arm_type = if empty {
                "EMPTY-GATE"
            } else if g_rejected {
                "REJECTED"
            } else if g_lcb > 0.0 {
                "CLEARED_LAW"
            } else {
                "WITHHELD"
            };
            eprintln!(
                "[suffix-gate] {}: {} τ={:.1} admitted {} (zero-support {}) flips +{}/−{} acc {:.4} Δ{:+.4} (lcb95 {:+.4}) law_rejected={} type={}",
                spec_name,
                kind,
                tau,
                admitted,
                admitted_zero_support,
                g_fc,
                g_fw,
                g_acc,
                g_delta,
                g_lcb,
                g_rejected,
                arm_type
            );
            gate_arms.push(GateArmRecord {
                kind: kind.to_string(),
                max_fpr,
                tau: Some(tau),
                no_feasible_tau: false,
                admitted,
                admitted_cal_supported: admitted - admitted_zero_support,
                admitted_zero_support,
                flips_to_correct: g_fc,
                flips_to_wrong: g_fw,
                flips_to_correct_cal_supported: g_fc_cal,
                flips_to_wrong_cal_supported: g_fw_cal,
                accuracy: g_acc,
                delta_acc: g_delta,
                delta_lcb95: g_lcb,
                rejected_by_negative_edit_law: g_rejected,
                arm_type: arm_type.to_string(),
            });
        }
    } else {
        for (kind, max_fpr) in [("primary", Some(0.05)), ("secondary", None)] {
            gate_arms.push(GateArmRecord {
                kind: kind.to_string(),
                max_fpr,
                tau: None,
                no_feasible_tau: false,
                admitted: 0,
                admitted_cal_supported: 0,
                admitted_zero_support: 0,
                flips_to_correct: 0,
                flips_to_wrong: 0,
                flips_to_correct_cal_supported: 0,
                flips_to_wrong_cal_supported: 0,
                accuracy: literal_acc,
                delta_acc: 0.0,
                delta_lcb95: 0.0,
                rejected_by_negative_edit_law: false,
                arm_type: "UNMEASURABLE".to_string(),
            });
        }
    }

    // ── the held-out family slice (fit never saw its cal questions; the
    // test read reports its slice separately).
    let held_out_family = table.provenance.held_out_family.clone();
    let mut held_out_n = 0usize;
    let mut held_out_literal_ok = 0usize;
    let mut held_out_corrected_ok = 0usize;
    if let Some(family) = &held_out_family {
        for i in 0..slices.len() {
            if family_key(&texts[i]) != family.as_str() {
                continue;
            }
            held_out_n += 1;
            if literal_picks[i] == golds[i] {
                held_out_literal_ok += 1;
            }
            if corrected[i] == golds[i] {
                held_out_corrected_ok += 1;
            }
        }
    }

    // ── stamp the durable ledger (the frozen second-read refusal record).
    let entry = SuffixLedgerEntry {
        suite: spec_name.to_string(),
        split_digest: split_digest.clone(),
        table_digest: table_digest.clone(),
        stamped_at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        literal_acc,
        corrected_acc,
        delta_acc,
        new_holdout: arm.new_holdout,
        supersedes: supersedes.clone(),
    };
    ledger.stamp_and_save(entry.clone(), &arm.ledger_path)?;

    let record = SuffixRecord {
        suite: spec_name.to_string(),
        table_path: tpath.display().to_string(),
        table_blake3: table_digest,
        provenance: table.provenance.clone(),
        split_digest,
        ledger: entry,
        lambda_grid: LAMBDA_GRID.to_vec(),
        lambda_chosen,
        cal_literal_acc,
        cal_corrected_acc: best_acc,
        n_questions: corrected.len(),
        hits,
        misses,
        literal_acc,
        corrected_acc,
        base_gated_acc,
        base_selective_acc,
        base_abstain_rate,
        corrected_gated_acc,
        delta_acc,
        delta_lcb95,
        flips_to_correct,
        flips_to_wrong,
        rejected_by_negative_edit_law,
        held_out_family,
        held_out_n,
        held_out_literal_acc: if held_out_n > 0 {
            held_out_literal_ok as f64 / held_out_n as f64
        } else {
            0.0
        },
        held_out_corrected_acc: if held_out_n > 0 {
            held_out_corrected_ok as f64 / held_out_n as f64
        } else {
            0.0
        },
        gate_census: Some(gate_census),
        gate_arms,
        cal_set_blake3,
        box_state: crate::harness::box_state::capture(),
    };
    eprintln!(
        "[suffix-ab] {}: λ*={} cal {:.4}→{:.4} hits {}/misses {} literal {:.4} corrected {:.4} Δ{:+.4} (lcb95 {:+.4}) flips +{}/−{} base-gated {:.4} corrected-gated {:.4} rejected={} ledger {}",
        spec_name,
        record.lambda_chosen,
        record.cal_literal_acc,
        record.cal_corrected_acc,
        record.hits,
        record.misses,
        record.literal_acc,
        record.corrected_acc,
        record.delta_acc,
        record.delta_lcb95,
        record.flips_to_correct,
        record.flips_to_wrong,
        record.base_gated_acc,
        record.corrected_gated_acc,
        record.rejected_by_negative_edit_law,
        arm.ledger_path.display()
    );
    Ok(record)
}

#[cfg(test)]
mod gate_sweep_tests {
    use super::{RowTally, gate_tau_sweep};

    fn t(helped: usize, hurt: usize, churn: usize) -> RowTally {
        RowTally {
            helped,
            hurt,
            churn,
            noop: 0,
        }
    }

    #[test]
    fn fpr_break_freezes_the_admit_nothing_sentinel() {
        // scores {9, 5, −8}; n_neg = 11, budget 0.05 → fp ≤ 0.55. The
        // sentinel pair (10, 9) admits nothing (utility 0) and is
        // feasible; the next pair (9, 5) admits the s=9 row → fp = 1
        // breaches → break. Best stays the admit-nothing sentinel at
        // 9.5 (the ARM then types EMPTY-GATE: zero admissions).
        let rows = vec![t(10, 1, 0), t(5, 0, 2), t(2, 10, 1)];
        let (tau, utility, fp, _wrong) =
            gate_tau_sweep(&rows, Some(0.05)).expect("sentinel feasible");
        assert_eq!((tau, utility, fp), (9.5, 0, 0));
    }

    #[test]
    fn all_rows_breaching_leaves_only_the_admit_nothing_sentinel() {
        // The top sentinel pair accumulates nothing and is always
        // feasible, so the sweep never returns None in this score space;
        // an all-breaching budget resolves to the admit-nothing sentinel
        // (the ARM then types EMPTY-GATE: zero admissions at τ = −98.5).
        let rows = vec![t(1, 100, 0)];
        let (tau, utility, fp, _w) = gate_tau_sweep(&rows, Some(0.001)).expect("sentinel feasible");
        assert_eq!((tau, utility, fp), (-98.5, 0, 0));
    }

    #[test]
    fn churn_never_enters_the_budget_utility_or_tau() {
        // Same helped/hurt, wildly different churn → identical
        // (tau, utility, fp). Churn DOES flow into the recorded `wrong`
        // count (census), which is exactly what the issue pre-registers.
        let a = vec![t(10, 1, 0), t(4, 0, 0), t(1, 8, 0)];
        let b = vec![t(10, 1, 99), t(4, 0, 50), t(1, 8, 7)];
        let (ta, ua, fa, wa) = gate_tau_sweep(&a, None).expect("feasible");
        let (tb, ub, fb, wb) = gate_tau_sweep(&b, None).expect("feasible");
        assert_eq!((ta, ua, fa), (tb, ub, fb));
        // Churn reaches the recorded `wrong` ONLY for ADMITTED rows: the
        // winning τ admits the s=9 and s=4 rows (99 + 50 = 149) and the
        // s=−7 row sits below τ (its 7 never accumulates).
        assert_eq!(wa, 0);
        assert_eq!(wb, 149);
    }

    #[test]
    fn tau_is_the_half_integer_midpoint_between_adjacent_scores() {
        // scores {9, 3, −1}; n_neg = 3, budget 0.2 → fp ≤ 0.6 → fp = 0.
        // Descending: (10,9) utility 0 at 9.5; (9,3) admits s=9 (fp 0,
        // correct 9) at 6.0; (3,−1) admits s=3 (fp 1) → breach → break.
        let rows = vec![t(9, 0, 0), t(4, 1, 0), t(1, 2, 0)];
        let (tau, utility, fp, _w) = gate_tau_sweep(&rows, Some(0.2)).expect("feasible");
        assert_eq!((tau, utility, fp), (6.0, 9, 0));
        // Admission: s ≥ 6 admits ONLY the s=9 row.
        assert!((9i64) as f64 >= tau);
        assert!(((3i64) as f64) < tau);
    }

    #[test]
    fn exact_tie_prefers_the_first_seen_higher_cutoff() {
        // A noop-only row moves NO counter (correct/fp/wrong all zero),
        // so the sentinel pair (1,0) and the score pair (0,−1) tie on
        // (utility, fp, wrong, width) = (0, 0, 0, 1) — the descending
        // sweep sees 0.5 first and keeps it over −0.5.
        let rows = vec![RowTally {
            helped: 0,
            hurt: 0,
            churn: 0,
            noop: 5,
        }];
        let (tau, _, _, _) = gate_tau_sweep(&rows, Some(1.0)).expect("feasible");
        assert_eq!(tau, 0.5);
    }

    #[test]
    fn zero_application_rows_are_excluded_from_the_boundary_set() {
        // A row with no applications never enters the sweep (its score 0
        // must not create a boundary); the sweep sees only the three
        // supported rows → identical verdict to the supported-only set.
        let rows = vec![t(0, 0, 0), t(9, 0, 0), t(4, 1, 0), t(1, 2, 0)];
        let (tau, utility, fp, _w) = gate_tau_sweep(&rows, Some(0.2)).expect("feasible");
        assert_eq!((tau, utility, fp), (6.0, 9, 0));
    }
}
