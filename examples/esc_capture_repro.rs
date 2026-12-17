//! riir-rethink Issue 073 T4 capture-v2 reproduction check.
//!
//! Compares a FROZEN v1 ESC-capture `triples.jsonl` (the six-field
//! artifact — Bench 195's) against a FRESH v2 run (the same six fields +
//! `gate_distance`) and asserts the shared fields match per row: `id`,
//! `split`, `cheap_pick`, `think_pick`, `gold`, `gate_fired`. The v2 run's
//! harness re-run carries the observational distance axis; its DECISION
//! fields must be byte-identical to the frozen capture — pick drift means
//! the veto pin chain re-derives, and the v2 artifact must NOT be pinned.
//!
//! Usage:
//! `cargo run --release --example esc_capture_repro -- <frozen.jsonl> <fresh.jsonl>`
//!
//! Exit 0 = reproduction holds · exit 1 = drift (drift rows printed).

use std::process::ExitCode;

/// The six shared fields, by JSON key — the v1 field set exactly.
const SHARED: [&str; 6] = [
    "id",
    "split",
    "cheap_pick",
    "think_pick",
    "gold",
    "gate_fired",
];

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(frozen_path), Some(fresh_path)) = (args.next(), args.next()) else {
        eprintln!("usage: esc_capture_repro <frozen-triples.jsonl> <fresh-triples.jsonl>");
        return ExitCode::from(2);
    };

    let frozen = read_rows(&frozen_path);
    let fresh = read_rows(&fresh_path);
    if frozen.len() != fresh.len() {
        eprintln!(
            "DRIFT: row count {} (frozen) vs {} (fresh) — the v2 run's \
             cal slice does not reproduce the frozen capture",
            frozen.len(),
            fresh.len()
        );
        return ExitCode::FAILURE;
    }

    let mut drifts = 0usize;
    for (i, (fr, fs)) in frozen.iter().zip(fresh.iter()).enumerate() {
        // Order alignment: both runs iterate the same deterministic cal
        // split; the id check turns any silent reordering into a named
        // drift instead of a field-wise false match.
        if fr["id"] != fs["id"] {
            eprintln!(
                "DRIFT row {i}: id {} vs {} — order misalignment",
                fr["id"], fs["id"]
            );
            drifts += 1;
            continue;
        }
        for key in SHARED {
            if fr[key] != fs[key] {
                eprintln!(
                    "DRIFT row {i} ({}) field {key}: {} (frozen) vs {} (fresh)",
                    fr["id"], fr[key], fs[key]
                );
                drifts += 1;
            }
        }
        // The v2 axis must be present and well-formed on EVERY fresh row
        // — a null or out-of-range value means the axis threading broke.
        let d = &fs["gate_distance"];
        let ok = d.is_number()
            && d.as_f64()
                .is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v));
        if !ok {
            eprintln!(
                "DRIFT row {i} ({}) field gate_distance: {} not a finite [0,1] number",
                fr["id"], d
            );
            drifts += 1;
        }
    }

    if drifts == 0 {
        println!(
            "REPRO OK: {} rows byte-identical on all six shared fields; \
             gate_distance present and finite on every fresh row",
            frozen.len()
        );
        ExitCode::SUCCESS
    } else {
        println!(
            "REPRO FAILED: {drifts} drift row(s) over {} rows",
            frozen.len()
        );
        ExitCode::FAILURE
    }
}

fn read_rows(path: &str) -> Vec<serde_json::Value> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("parse {path} line: {e}")))
        .collect()
}
