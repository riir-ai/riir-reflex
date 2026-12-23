//! The encoder-input export arm (riir-train Issue 782 T2.1 / Plan 771).
//!
//! Early-exit mode (`harness --export-encoder-inputs <out.jsonl>`), like
//! `--distill`: no eval lane runs, no test row is touched. Per suite:
//!
//! 1. the train envelope goes through the SAME builder the eval lane uses
//!    ([`super::load_rows`] → `stratified_split` at the suite's own
//!    `cal_cap` → `spec.build`), so the rendered states/questions are
//!    byte-consistent with the arena's own laya lane — the exact law the
//!    distill pass states, reused;
//! 2. every (case, question) pair is written as ONE JSONL line
//!    `{suite, id, qid, state, question}` where `question` is the
//!    `case_questions` translation (kind → `type`; criteria omitted when
//!    null) — the exact shape `RiirAgent::encoder_forward_capture`
//!    consumes, so the capture bin needs no translation of its own.
//!
//! The CAL-SLICE LAW (G1): the export reads the calibration split ONLY
//! (`spec.cal_cap` train rows — the same rows the harness's own gates fit
//! on). Test rows are never read here; the capture corpus never leaks an
//! eval row.
//!
//! Output: one JSONL file. The FIRST line is the provenance header
//! (`{"header": {...}}` — git sha, date, host, datasets dir, per-suite
//! counts); every later line is `{"row": {...}}`. The file is DATA on
//! disk, never committed (`.raw/` is gitignored).

use std::io::Write;
use std::path::Path;

use serde_json::json;

use super::case_questions;
use super::{RunOptions, SUITES, git_sha, iso8601_utc, load_rows};
use crate::harness::runner::hostname_refusing_unknown;
use crate::harness::suites::stratified_split;

/// One export row (pre-serialization) — kept flat so the capture bin's
/// reader can be a dumb key lookup.
fn export_row(suite: &str, id: &str, qid: &str, state: &serde_json::Value, question: &serde_json::Value) -> serde_json::Value {
    json!({
        "suite": suite,
        "id": id,
        "qid": qid,
        "state": state,
        "question": question,
    })
}

/// The per-suite export outcome (the run record's table rows).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportSuiteRow {
    pub suite: String,
    pub rows: usize,
    pub skipped_reason: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportOutput {
    pub date_utc: String,
    pub git_sha: String,
    pub host: String,
    pub out_file: String,
    pub suites: Vec<ExportSuiteRow>,
    pub total_rows: usize,
}

/// The export run: every suite in `opts.suites` (empty = all registered
/// dataset suites; synthetic families are loud skips — they have no
/// dataset rows to reuse).
pub fn run_export_encoder_inputs(
    opts: &RunOptions,
    out_path: &Path,
) -> Result<ExportOutput, String> {
    let mut suite_rows: Vec<ExportSuiteRow> = Vec::new();
    let mut total = 0usize;

    let file = std::fs::File::create(out_path)
        .map_err(|e| format!("create {}: {e}", out_path.display()))?;
    let mut w = std::io::BufWriter::new(file);

    for spec in SUITES {
        if !opts.suites.is_empty() && !opts.suites.iter().any(|s| s == spec.name) {
            continue;
        }
        if spec.synthetic.is_some() {
            suite_rows.push(ExportSuiteRow {
                suite: spec.name.to_string(),
                rows: 0,
                skipped_reason: Some("synthetic family — no dataset rows".into()),
            });
            continue;
        }
        if spec.cal_cap == 0 {
            suite_rows.push(ExportSuiteRow {
                suite: spec.name.to_string(),
                rows: 0,
                skipped_reason: Some("cal_cap 0 — no calibration slice".into()),
            });
            continue;
        }
        let suite_dir = opts.datasets_dir.join(spec.dataset_dir);
        let built = match load_rows(&suite_dir, "train") {
            Ok(train_rows) => {
                let split = stratified_split(&train_rows, spec.name, spec.cal_cap);
                (spec.build)(&split.front, 0)
            }
            Err(e) => {
                suite_rows.push(ExportSuiteRow {
                    suite: spec.name.to_string(),
                    rows: 0,
                    skipped_reason: Some(e),
                });
                continue;
            }
        };
        let mut n = 0usize;
        for case in &built.cases {
            for (qid, qdef) in case_questions(case) {
                let line = export_row(spec.name, &case.id, &qid, &case.state, &qdef);
                serde_json::to_writer(&mut w, &json!({ "row": line }))
                    .map_err(|e| format!("write {out_path:?}: {e}"))?;
                writeln!(w).map_err(|e| format!("write {out_path:?}: {e}"))?;
                n += 1;
            }
        }
        if n == 0 {
            return Err(format!("{}: zero rows exported — the cal slice built no cases", spec.name));
        }
        total += n;
        suite_rows.push(ExportSuiteRow {
            suite: spec.name.to_string(),
            rows: n,
            skipped_reason: None,
        });
    }

    w.flush().map_err(|e| format!("flush {out_path:?}: {e}"))?;
    if total == 0 {
        return Err(format!(
            "export: no suite ran ({} skip/failure line(s))",
            suite_rows.len()
        ));
    }

    // The provenance header rides the SAME file, prepended by rewrite:
    // build it after the counts are known, then move the body down. The
    // file is calibration DATA — a two-pass write on an offline tool is
    // free next to the forwards it feeds.
    let body = std::fs::read(out_path).map_err(|e| format!("read {out_path:?}: {e}"))?;
    let header = json!({
        "header": {
            "date_utc": iso8601_utc(),
            "git_sha": git_sha().unwrap_or_else(|| "unknown".into()),
            "host": hostname_refusing_unknown(),
            "datasets_dir": opts.datasets_dir.display().to_string(),
            "total_rows": total,
            "suites": suite_rows,
            "law": "cal-split only (spec.cal_cap train rows); test rows never read",
        }
    });
    let mut out = std::fs::File::create(out_path).map_err(|e| format!("rewrite {out_path:?}: {e}"))?;
    serde_json::to_writer(&mut out, &header).map_err(|e| format!("write header: {e}"))?;
    writeln!(out).map_err(|e| format!("write header: {e}"))?;
    out.write_all(&body).map_err(|e| format!("write body: {e}"))?;

    Ok(ExportOutput {
        date_utc: iso8601_utc(),
        git_sha: git_sha().unwrap_or_else(|| "unknown".into()),
        host: hostname_refusing_unknown(),
        out_file: out_path.display().to_string(),
        suites: suite_rows,
        total_rows: total,
    })
}
