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
    LAMBDA_GRID, Vocab, corrections_for, family_key, load_vocab, word_ids, word_tokens,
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
    pub box_state: BoxState,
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
