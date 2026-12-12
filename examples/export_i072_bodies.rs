//! The i072 T2b bodies exporter (issue 138 T5 prep; the holder's
//! coordination ask, rethink `3d53d78`'s input contract): the FIXED
//! 80-row spot-check sample's SystemOne REQUEST BODIES, built ONCE
//! through the harness's OWN suite construction and exported as a
//! digest-pinned `bodies.jsonl` — the single shared construction for
//! all three T2b consumers:
//!
//! (a) the T4 hosted row (the harness builds the same bodies at run
//!     time; `--verify` byte-compares them),
//! (b) the T5 Q8 local arm (per-family retention vs the BF16
//!     reference), and
//! (c) the BF16 reference run (rethink `scripts/i072_bf16_reference_run.py`
//!     passes each line VERBATIM to the vendor's `systemone()`).
//!
//! Construction-identity laws:
//! * the suite rows load through [`riir_reflex::harness::runner::load_rows`]
//!   (the harness's own page walk — never a re-implemented one);
//! * the suite data homes resolve through
//!   [`riir_reflex::harness::runner::eval_spec`] (the SUITES table —
//!   never a hand-typed copy);
//! * the cases build through the builders the harness prepares with,
//!   at `max_rows = 0` (ALL rows on disk — the option universes are
//!   disk-wide, so a capped T4 slice builds the SAME per-row bodies);
//! * each sample row addresses its raw page row by (shard, row_idx)
//!   — the page envelope's own index — and matches its built case by
//!   CONTENT (the builders embed the row's own fields verbatim in
//!   `case.state`); ANY unmatched or ambiguous-in-kind row REFUSES the
//!   export loud.
//!
//! The exported body is the `{state, questions}` wire WITHOUT the
//! hosted `model` selector field (the clef-2 hosted lane adds it at
//! send time — `build_body_for(.., "clef-2")` — so the hosted wire
//! body = exported body + that one field; the open-weights
//! `systemone()` takes the shape as exported).
//!
//! ```text
//! cargo run --release --example export_i072_bodies -- \
//!   --sample ../riir-rethink/.benchmarks/i072_bf16_sample.json \
//!   --datasets .raw/datasets \
//!   --out .benchmarks/i138_t2b_bodies.jsonl
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use riir_reflex::harness::runner::{eval_spec, load_rows};
use riir_reflex::lanes::clef::build_body_for;

/// One sample row as pinned in the sample artifact.
#[derive(Debug, Clone, serde::Deserialize)]
struct SampleRow {
    suite: String,
    shard: String,
    row_idx: u64,
    identity: String,
}

#[derive(Debug, serde::Deserialize)]
struct Sample {
    rows: Vec<SampleRow>,
}

/// The per-suite case-content key: the canonical JSON of the fields the
/// builder embeds into `case.state`, extracted from the RAW page row the
/// same way the builder reads them. A drifted field name lands here as a
/// `null`-keyed miss and the export REFUSES — never a silent misalignment.
fn raw_row_key(suite: &str, row: &serde_json::Value) -> Result<String, String> {
    let state = match suite {
        // build_banking77_mteb / build_clinc150: state = {"message": text}
        "banking77" | "clinc150" => serde_json::json!({ "message": row.get("text") }),
        // build_when2call: state = {"query": question, "tools": tools|[]}
        "when2call" => serde_json::json!({
            "query": row.get("question"),
            "tools": row.get("tools").cloned().unwrap_or_else(|| serde_json::json!([])),
        }),
        // build_bfcl: state = {"query": question, "tools": function}
        "bfcl" => serde_json::json!({
            "query": row.get("question"),
            "tools": row.get("function"),
        }),
        // build_api_bank: state = {"instruction": instruction}
        "api_bank" => serde_json::json!({ "instruction": row.get("instruction") }),
        other => {
            return Err(format!(
                "sample suite {other:?} is not one of the five T2b suites"
            ));
        }
    };
    Ok(state.to_string())
}

/// The same key from a BUILT case (`case.state`, verbatim).
fn case_key(case: &riir_reflex::harness::suites::SuiteCase) -> String {
    case.state.to_string()
}

/// The page row the sample addresses: `<datasets>/<dir>/<shard>`, the
/// envelope's `.rows[]` entry carrying `row_idx == N`.
fn page_row(
    datasets: &Path,
    dir: &str,
    shard: &str,
    row_idx: u64,
) -> Result<serde_json::Value, String> {
    let path = datasets.join(dir).join(shard);
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let rows = v
        .get("rows")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("{}: no rows array", path.display()))?;
    rows.iter()
        .find(|r| r.get("row_idx").and_then(serde_json::Value::as_u64) == Some(row_idx))
        .and_then(|r| r.get("row").cloned())
        .ok_or_else(|| {
            format!(
                "{}: no row_idx {row_idx} in the page envelope",
                path.display()
            )
        })
}

/// Build the FULL suite the harness prepares with (the spec table picks
/// the data home + split; the builder is the suite's own). `max_rows = 0`
/// = all rows on disk.
fn build_suite(
    suite: &str,
    datasets: &Path,
) -> Result<riir_reflex::harness::suites::Suite, String> {
    let (dir, split) = eval_spec(suite)
        .ok_or_else(|| format!("suite {suite:?} is not in the SUITES table (eval_spec)"))?;
    let envelope = load_rows(&datasets.join(dir), split)
        .map_err(|e| format!("suite {suite}: load_rows: {e}"))?;
    let built = match suite {
        "banking77" => riir_reflex::harness::suites::build_banking77_mteb(&envelope, 0),
        "clinc150" => riir_reflex::harness::suites::build_clinc150(&envelope, 0),
        "when2call" => riir_reflex::harness::suites::build_when2call(&envelope, 0),
        "bfcl" => riir_reflex::harness::suites::build_bfcl(&envelope, 0),
        "api_bank" => riir_reflex::harness::suites::build_api_bank(&envelope, 0),
        other => return Err(format!("no builder arm for suite {other:?}")),
    };
    if built.cases.is_empty() {
        return Err(format!(
            "suite {suite}: the builder produced ZERO cases — the datasets dir is wrong or empty"
        ));
    }
    Ok(built)
}

fn main() {
    let mut sample_path = PathBuf::from("../riir-rethink/.benchmarks/i072_bf16_sample.json");
    let mut datasets = PathBuf::from(".raw/datasets");
    let mut out_path = PathBuf::from(".benchmarks/i138_t2b_bodies.jsonl");
    let mut verify_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--sample" => sample_path = PathBuf::from(args.next().expect("--sample needs a value")),
            "--datasets" => {
                datasets = PathBuf::from(args.next().expect("--datasets needs a value"))
            }
            "--out" => out_path = PathBuf::from(args.next().expect("--out needs a value")),
            "--verify" => {
                verify_path = Some(PathBuf::from(args.next().expect("--verify needs a value")))
            }
            other => {
                eprintln!(
                    "unknown arg {other:?}; usage: [--sample P] [--datasets D] [--out P] [--verify P]"
                );
                std::process::exit(2);
            }
        }
    }

    let sample: Sample = serde_json::from_str(
        &std::fs::read_to_string(&sample_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", sample_path.display())),
    )
    .unwrap_or_else(|e| panic!("parse {}: {e}", sample_path.display()));
    eprintln!(
        "sample: {} rows, {} suites — the exporter serves exactly what the sample pins, \
         in the sample's order",
        sample.rows.len(),
        {
            let mut s: Vec<&str> = sample.rows.iter().map(|r| r.suite.as_str()).collect();
            s.sort_unstable();
            s.dedup();
            s.len()
        }
    );

    // Build each suite once; index its cases by content key (first wins —
    // identical content keys build identical bodies by construction).
    let mut suite_index: HashMap<&str, HashMap<String, usize>> = HashMap::new();
    let mut suite_cases: HashMap<&str, Vec<riir_reflex::harness::suites::SuiteCase>> =
        HashMap::new();
    let mut suites: Vec<&str> = sample.rows.iter().map(|r| r.suite.as_str()).collect();
    suites.sort_unstable();
    suites.dedup();
    for suite in &suites {
        let built = build_suite(suite, &datasets).unwrap_or_else(|e| panic!("{e}"));
        eprintln!(
            "  {suite}: {} cases built (full disk population)",
            built.cases.len()
        );
        let mut index = HashMap::new();
        for (i, c) in built.cases.iter().enumerate() {
            index.entry(case_key(c)).or_insert(i);
        }
        suite_index.insert(suite, index);
        suite_cases.insert(suite, built.cases);
    }

    // Walk the sample IN ORDER; resolve every row; build the body.
    let mut lines: Vec<String> = Vec::with_capacity(sample.rows.len());
    for (pos, srow) in sample.rows.iter().enumerate() {
        let raw = page_row(
            &datasets,
            eval_spec(&srow.suite).expect("checked above").0,
            &srow.shard,
            srow.row_idx,
        )
        .unwrap_or_else(|e| panic!("sample row {pos} ({}): {e}", srow.identity));
        let key = raw_row_key(&srow.suite, &raw)
            .unwrap_or_else(|e| panic!("sample row {pos} ({}): {e}", srow.identity));
        let case_idx = suite_index
            .get(srow.suite.as_str())
            .and_then(|ix| ix.get(&key))
            .copied()
            .unwrap_or_else(|| {
                panic!(
                    "sample row {pos} ({}): the row's content matched NO built case — \
                     the construction drifted (field shape or builder change); \
                     refusing, never exporting a misaligned body",
                    srow.identity
                )
            });
        let case = &suite_cases[srow.suite.as_str()][case_idx];
        // The exported body: the DEFAULT-MODEL wire shape (no hosted
        // `model` field) — the open-weights consumers pass it verbatim to
        // the vendor's systemone(); the hosted lane adds the clef-2 field
        // at send time.
        let body = build_body_for(case, riir_reflex::lanes::clef::DEFAULT_MODEL)
            .unwrap_or_else(|e| panic!("sample row {pos}: body build: {e}"));
        lines.push(body.to_string());
    }

    // Verify mode: byte-compare against an existing export (the T4-time
    // parity check — the harness lane re-runs this and diffs).
    if let Some(vp) = verify_path {
        let existing =
            std::fs::read_to_string(&vp).unwrap_or_else(|e| panic!("read {}: {e}", vp.display()));
        let old: Vec<&str> = existing.lines().filter(|l| !l.trim().is_empty()).collect();
        if old.len() != lines.len() {
            eprintln!(
                "VERIFY FAIL: line count moved ({} on disk vs {} rebuilt) — the sample or the construction changed",
                old.len(),
                lines.len()
            );
            std::process::exit(1);
        }
        let mut mismatches = 0usize;
        for (i, (o, n)) in old.iter().zip(lines.iter()).enumerate() {
            if o.trim() != n {
                mismatches += 1;
                eprintln!("VERIFY MISMATCH line {i}: disk vs rebuilt differ");
            }
        }
        if mismatches > 0 {
            eprintln!(
                "VERIFY FAIL: {mismatches} line(s) differ — the bodies on disk are not what the current construction builds"
            );
            std::process::exit(1);
        }
        eprintln!("VERIFY PASS: {} bodies byte-identical", lines.len());
        return;
    }

    // Write + digest (the house hash — the receipt/blake3 small-file
    // law; the BF16 reference script hashes the file with sha256 at run
    // time itself, so both digests exist across the two records).
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("mkdir {}: {e}", parent.display()));
    }
    std::fs::write(&out_path, lines.join("\n") + "\n")
        .unwrap_or_else(|e| panic!("write {}: {e}", out_path.display()));
    let blake = blake3_hex(&out_path);
    println!(
        "EXPORT {} rows={} blake3={blake}",
        out_path.display(),
        lines.len()
    );
}

fn blake3_hex(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    blake3::hash(&bytes).to_string()
}
