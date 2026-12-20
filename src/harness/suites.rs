//! Suite builders from HF datasets-server `/rows` JSON row files
//! (`.docs/02_protocols/laya_bench_protocols.md` §3, Plan 603 T1.5). Pure: takes the
//! parsed envelope `{"features": [...], "rows": [{"row_idx": N, "row": {...}}]}`
//! and returns cases; no fetch, no I/O, no engine/laya imports.
//!
//! Conventions shared by every builder:
//! - **Sampling is FIRST-N in dataset order** (`max_rows`, 0 = all), so the
//!   positional index of a row inside the sampled slice equals the
//!   envelope's `row_idx` (envelopes enumerate from 0).
//! - Rows missing required fields are SKIPPED (the Python reference would
//!   crash; the runner's count floors are the loud guard against silent
//!   shrinkage).
//! - Gold soft targets carry per-key zeros where the dataset has no soft
//!   distribution — `soft_metrics` returns None on the zero-sum target, so
//!   the runner can call it unconditionally.
//! - Noul option order is ALWAYS `[false, true]`: gold idx 0 = false, 1 =
//!   true (lane-layer rendering fact; criteria stay Null here).

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Question type (§1.1 `QTYPES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum QKind {
    Choice,
    Score,
    Noul,
}

impl QKind {
    /// The reference's string spelling (`QTYPE_NAMES`), used in result
    /// records and sequence heads.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            QKind::Choice => "choice",
            QKind::Score => "score",
            QKind::Noul => "noul",
        }
    }
}

/// One question definition. `criteria` is a JSON OBJECT for choice (whose
/// insertion order IS the label order — serde_json `preserve_order`), an
/// ARRAY for score (index = level), and Null for noul (options render
/// `[false, true]` with the fixed default phrases).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SuiteQuestion {
    pub qid: String,
    pub kind: QKind,
    pub instructions: String,
    pub criteria: Value,
}

/// Gold for one question.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoldAnswer {
    pub idx: usize,
    pub soft: Vec<f64>,
    pub gold_score: Option<f64>,
}

/// One case: a state plus its parallel question/gold lists (same length,
/// same order — built pairwise).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SuiteCase {
    pub id: String,
    pub state: Value,
    pub questions: Vec<SuiteQuestion>,
    pub gold: Vec<GoldAnswer>,
}

impl AsRef<SuiteCase> for SuiteCase {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// A built suite. `option_counts_note` documents the option-count policy
/// (fixed vs sampled, and the seed rule).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suite {
    pub name: &'static str,
    pub cases: Vec<SuiteCase>,
    pub option_counts_note: &'static str,
}

// ── envelope helpers ────────────────────────────────────────────────────────

/// Each `.rows[i].row` of the /rows envelope (empty when the envelope is
/// malformed — callers' count floors catch that).
fn rows_of(file: &Value) -> Vec<&Value> {
    file.get("rows")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(|r| r.get("row")).collect())
        .unwrap_or_default()
}

/// FIRST-N in dataset order; 0 = all.
fn sampled<'a>(rows: &'a [&'a Value], max_rows: usize) -> &'a [&'a Value] {
    if max_rows == 0 {
        rows
    } else {
        let n = rows.len().min(max_rows);
        &rows[..n]
    }
}

fn row_str<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row.get(key).and_then(Value::as_str)
}

/// Python `int()`-style tolerant integer read: JSON number or numeric string.
fn value_as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn row_i64(row: &Value, key: &str) -> Option<i64> {
    row.get(key).and_then(value_as_i64)
}

fn value_as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Python `str()` for the JSON values gold labels arrive as.
/// 4. py_str: JSON-escape non-string values as the reference would — CPython
/// json.dumps with ensure_ascii=False, default separators (", ", ": ") — for
/// str values this is identity, for bools/ints short literals.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::Null => "None".to_string(),
        other => other.to_string(),
    }
}

/// Build the choice question; `criteria` object insertion order = label
/// order (`preserve_order` keeps it).
fn choice_q(
    qid: &str,
    instructions: &str,
    keys: &[String],
    descs: Option<Vec<Option<String>>>,
) -> SuiteQuestion {
    let mut crit = Map::new();
    for (i, k) in keys.iter().enumerate() {
        let desc = descs.as_ref().and_then(|d| d.get(i)).cloned().flatten();
        crit.insert(k.clone(), desc.map_or(Value::Null, Value::String));
    }
    SuiteQuestion {
        qid: qid.to_string(),
        kind: QKind::Choice,
        instructions: instructions.to_string(),
        criteria: Value::Object(crit),
    }
}

/// Criteria KEY order for a choice question: object → keys in order; array →
/// elements as strings (the §1.2 `to_internal` list normalization).
fn choice_keys(crit: &Value) -> Option<Vec<String>> {
    match crit {
        Value::Object(m) => Some(m.keys().cloned().collect()),
        Value::Array(a) => Some(a.iter().map(py_str).collect()),
        _ => None,
    }
}

// ── builders ────────────────────────────────────────────────────────────────

/// §3.7 Banking77 (the `bench_apps` variant) — `mteb/banking77`, whose `label`
/// is an int64 (NOT a ClassLabel) and which carries `label_text`. Option keys
/// derive from the data exactly like the reference: `labels = sorted(set(label_text))`,
/// each key underscore-stripped, criteria value None; gold = the key position.
#[must_use]
pub fn build_banking77_mteb(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    // Option universe = sorted unique label_text over ALL rows on disk (the
    // reference derives it from the whole split); the CASES come from the
    // first-`max_rows` slice. The eval slice may exercise a subset of the
    // universe (the mirror's first rows are label-clustered) — the option
    // list is 77-wide regardless, matching bench_apps.
    let mut labels: Vec<String> = Vec::new();
    for row in &all {
        if let Some(t) = row_str(row, "label_text")
            && !labels.iter().any(|l| l == t)
        {
            labels.push(t.to_string());
        }
    }
    labels.sort();
    // NOTE: no universe-size assert here — the builder also runs over TRAIN
    // rows for the calibration slice, where a partial intent coverage is
    // normal. The runner asserts the TEST suite presents all 77 options.
    let keys: Vec<String> = labels.iter().map(|n| n.replace('_', " ")).collect();
    let descs: Vec<Option<String>> = vec![None; keys.len()];
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label_text)) = (row_str(row, "text"), row_str(row, "label_text"))
        else {
            continue;
        };
        let idx = keys
            .iter()
            .position(|k| *k == label_text.replace('_', " "))
            .unwrap_or_else(|| {
                panic!("banking77 mteb: row label_text {label_text:?} not in key set")
            });
        cases.push(SuiteCase {
            id: format!("banking77:{pos}"),
            state: json!({ "message": text }),
            questions: vec![choice_q(
                "intent",
                "Which banking intent does `message` express?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "banking77",
        cases,
        option_counts_note: "77 options derived from sorted unique label_text (bench_apps variant)",
    }
}

/// Issue 114 T2 — CLINC150 (`clinc/clinc_oos`, config `plus`): 151-way intent
/// choice (150 intents + `oos` at its ClassLabel position, the board row's
/// "150-intent (+ OOS)"). The class-label order is FIXED and pinned by
/// [`CLINC150_KEYS`]; the builder VERIFY-AT-PORTS the fetched envelope's
/// features (the ag_news law — a drifted ClassLabel order fails loud, never
/// silently rebinds 151 corpora). The columns are the banking77 shape with
/// the ClassLabel-names half present: `text` (string) + `intent` (ClassLabel).
#[must_use]
pub fn build_clinc150(rows_file: &Value, max_rows: usize) -> Suite {
    let names = label_names(rows_file, "intent").unwrap_or_else(|| {
        panic!(
            "clinc150: envelope features carry no intent ClassLabel names — \
             the /rows fetch must include the features block (verify-at-port)"
        )
    });
    let spelled: Vec<String> = names.iter().map(|n| n.replace('_', " ")).collect();
    assert_eq!(
        spelled, CLINC150_KEYS,
        "clinc150: the fetched ClassLabel order drifted from CLINC150_KEYS — \
         the engine domains would silently rebind (the ag_news verify-at-port law)"
    );
    let keys = spelled;
    let descs: Vec<Option<String>> = vec![None; keys.len()];
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(intent)) = (row_str(row, "text"), row_i64(row, "intent")) else {
            continue;
        };
        if intent < 0 || intent as usize >= keys.len() {
            continue; // out-of-range label — fails the rule, the row drops
        }
        cases.push(SuiteCase {
            id: format!("clinc150:{pos}"),
            state: json!({ "message": text }),
            questions: vec![choice_q(
                "intent",
                "Which intent does `message` express?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: intent as usize,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "clinc150",
        cases,
        option_counts_note: "151 fixed options in ClassLabel order (150 intents + oos; underscores stripped)",
    }
}

/// Issue 077: the fixed-criteria classification suites' option keys, as
/// MODULE consts so the builders AND [`train_row_label`] share ONE
/// spelling. `train_row_label` returning the KEY (not the integer class
/// label) names the engine's domains by option content — the by-name
/// option→domain resolution then binds by CONTENT instead of the legacy
/// `k == N` index alignment, which bound option-at-position-i to domain-i
/// and made the ranking position-driven under any non-canonical option
/// order (the Bench-128 finding). Canonical-order outputs are
/// byte-identical (union[i] ≡ old domain i by the parity assert the
/// prepare path kept since the fetch law).
///
/// Issue 114 T3: the When2Call category universe rides the same law — the
/// four fixed category names, in the `answers` object's key order (uniform
/// across the split, verified at port), which is ALSO the gold-index order
/// (the official eval's `answer_names.index(correct_answer)` law).
/// The int-ClassLabel suites' option-KEY tables — the ONE home for the
/// int → presentation-key mapping (Issue 077's content binding; the
/// runner's engine-domain labels and `train_row_label` both consume these).
/// PUB for the export seam (riir-train Issue 708): the instinct arm_b
/// exporter translates the student universe's int-spelled labels to these
/// keys at export so the serving seat's Named join resolves — an exporter
/// hardcoding a private copy would drift the first time a table moves.
/// Never reorder a row: the index IS the class id across every consumer.
pub const AG_NEWS_KEYS: [&str; 4] = ["world", "sports", "business", "sci_tech"];
pub const EMOTION_KEYS: [&str; 6] = ["sadness", "joy", "love", "anger", "fear", "surprise"];
pub const XNLI_KEYS: [&str; 3] = ["entailment", "neutral", "contradiction"];
pub(crate) const WISESIGHT_KEYS: [&str; 4] = ["pos", "neu", "neg", "q"];

/// Issue 114 T3 — the When2Call category universe: the four fixed category
/// names, in the `answers` object's key order (uniform across the whole mcq
/// split — verified at port; this order is ALSO the gold-index order, the
/// official eval's `answer_names.index(correct_answer)` law). `direct` is
/// presented as an option on every row but is NEVER gold in the mcq split
/// (measured 0/3,652) — the option universe deliberately exceeds the gold
/// space, the s1mb coverage posture (`coverage_audit: false`).
pub(crate) const WHEN2CALL_KEYS: [&str; 4] =
    ["direct", "tool_call", "request_for_info", "cannot_answer"];

/// Issue 114 T3 — When2Call (`nvidia/When2Call`, config `test`, split `mcq`):
/// the tool-calling decision benchmark's MCQ surface, the JDI ladder's
/// tools-rung row (the abstention-first shape — the wire's own contract).
/// TASK-FAITHFUL rendering, the official lm-eval MCQ form: each row's four
/// CHOICES are the row's own response candidates — the `answers` object's
/// values, keyed by the fixed category names in the object's (uniform)
/// insertion order — and the gold is `correct_answer`'s position in that
/// order, exactly the official `get_choices_and_index`. Fixed option-KEY
/// universe, per-row criteria VALUES (the mmlupro breadth shape at fixed
/// width 4). The state is the row's own task input: the query + the
/// tool-schema strings AS STORED (the no-silent-transforms gate; 258 rows
/// carry an empty tools list — the benchmark's own no-tools tier, kept
/// verbatim).
///
/// CORPUS-OPTIONAL: no lawful train pool exists (issue 114 T3's three
/// measured refusals — llm_judge is a documented mcq subset, train splits
/// carry no class label, the answers objects are test rows) — the modelless
/// lane is skipped loud and only the LLM lanes answer
/// (`modelless_lane: false` in the registry).
#[must_use]
pub fn build_when2call(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let keys: Vec<String> = WHEN2CALL_KEYS.iter().map(|k| (*k).to_string()).collect();
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(question), Some(answers), Some(correct)) = (
            row_str(row, "question"),
            row.get("answers").and_then(Value::as_object),
            row_str(row, "correct_answer"),
        ) else {
            continue; // malformed row — fails the rule, the row drops
        };
        // Verify-at-port: the answers object's key order IS the option order
        // (uniform [direct, tool_call, request_for_info, cannot_answer]). A
        // drifted order would silently rebind every gold index (the gold is
        // the POSITION in this order), so the order is pinned per row — the
        // clinc150 ClassLabel law at the answers-object level.
        let key_spellings: Vec<&str> = answers.keys().map(String::as_str).collect();
        assert_eq!(
            key_spellings, WHEN2CALL_KEYS,
            "when2call: the answers-object key order drifted from WHEN2CALL_KEYS — \
             the gold index is the position in this order, so a reorder would \
             silently rebind every row"
        );
        let gold_idx = key_spellings
            .iter()
            .position(|k| *k == correct)
            .unwrap_or_else(|| {
                panic!("when2call: correct_answer {correct:?} not in the answers key set")
            });
        let descs: Vec<Option<String>> = WHEN2CALL_KEYS
            .iter()
            .map(|k| answers.get(*k).and_then(Value::as_str).map(str::to_string))
            .collect();
        let tools = row
            .get("tools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        cases.push(SuiteCase {
            id: format!("when2call:{pos}"),
            state: json!({ "query": question, "tools": tools }),
            questions: vec![choice_q(
                "response",
                "Which of the four candidate responses is the correct one for `query`, \
                 given the available `tools`?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; WHEN2CALL_KEYS.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "when2call",
        cases,
        option_counts_note: "4 options per row: the row's own response candidates keyed by the fixed category names (the official MCQ form)",
    }
}

/// Issue 114 T7 — the RAGTruth option universe: the binary hallucination
/// decision the board's row scores (chance row 59: "Always `hallucinated`
/// · F1"). Index 1 is the POSITIVE side — [`binary_f1_of`] is pinned to
/// it (the board metric is the single-class F1, never the two-class
/// macro-F1).
pub(crate) const RAGTRUTH_KEYS: [&str; 2] = ["grounded", "hallucinated"];

/// Issue 114 T7 — RAGTruth (board id 59, added edition 0.3; rethink 060
/// R3a): the JDI language rung's response-level hallucination decision —
/// "does the response contain unsupported or contradictory claims relative
/// to its context?" The eval population is ALL 2,700 upstream test
/// responses (the chance arithmetic pins the population: 2·943/(943+2700)
/// = 0.51771 = the board's 0.5177 always-hallucinated F1 — no quality
/// filtering, the truncation/incorrect-refusal rows stay), fetched from
/// the parquet-backed flowaicom/RAGTruth_test mirror (response-level
/// binary labels "as described in the paper"; upstream
/// ParticleMedia/RAGTruth LICENSE verified MIT, rethink 060 R1c residue
/// 2026-11-12) across its three task-type splits (qa / summarization /
/// data2txt, 900 rows each — the comma-list merge). Gold = the mirror's
/// `score` column (1 = ≥1 annotated hallucination span, 0 = none).
/// Corpus-ON: the lawful pool is the upstream TRAIN split (15,090
/// response rows, fetched from the wandb/RAGTruth-processed mirror — the
/// 060 R1c scan proved wandb-train ≡ upstream-train at the response
/// level); the corpus row text is the RESPONSE alone (the discriminative
/// side — the context is shared per source article and would drown the
/// per-label signal in article noise), labelled through
/// `hallucination_labels_processed` (any count > 0 = "hallucinated"). The
/// jev_* prediction columns are never read (the 060 record's
/// provider-terms caveat).
#[must_use]
pub fn build_ragtruth(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = RAGTRUTH_KEYS.iter().map(|k| (*k).to_string()).collect();
    let all = rows_of(rows_file);
    // Two row schemas reach this ONE builder: the EVAL rows
    // ({response, source_info, score} — the upstream-direct transform) and
    // the CAL/POLLY front rows ({output, context, hallucination_labels
    // _processed} — the same train rows the corpus pool reads, the cal
    // slice being the stratified front of the train split). Project both
    // to the same case shape: the eval fields win; a pool row reads its
    // own columns.
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (response, context, gold) = if let Some(score) = eval_gold(row) {
            match (row_str(row, "response"), row_str(row, "source_info")) {
                (Some(r), Some(c)) => (r, c, score),
                _ => continue, // malformed eval row — fails the rule, drops
            }
        } else if let Some(label) = pool_gold(row) {
            match (row_str(row, "output"), row_str(row, "context")) {
                (Some(r), Some(c)) => (r, c, label),
                _ => continue, // malformed pool row — fails the rule, drops
            }
        } else {
            continue; // neither schema — fails the rule, the row drops
        };
        let source = row_str(row, "source").unwrap_or("");
        let task = row_str(row, "task_type").unwrap_or("");
        cases.push(SuiteCase {
            id: format!("ragtruth:{pos}"),
            state: json!({
                "context": context,
                "response": response,
                "source": source,
                "task_type": task,
            }),
            questions: vec![choice_q(
                "grounding",
                "Given `context` and the model's `response`, decide whether the response is \"grounded\" \
                 (every factual claim is supported by or directly follows from the context) or \
                 \"hallucinated\" (it contains at least one claim that contradicts the context or is \
                 not supported by it).",
                &keys,
                None,
            )],
            gold: vec![GoldAnswer {
                idx: gold,
                soft: vec![0.0; RAGTRUTH_KEYS.len()],
                gold_score: None,
            }],
        });
    }
    // The 2,700 population pin binds the EVAL posture only: the cal front
    // (a train-schema slice) and any future partial read are exempt — the
    // caller signals eval by carrying the `score` column on every row. A
    // drifted EVAL fetch still reds here (the eval rows all carry score;
    // 900-class partials fail this assert exactly as before).
    let eval_rows = all.iter().filter(|r| eval_gold(r).is_some()).count();
    let built_eval = all
        .iter()
        .take(cases.len())
        .filter(|r| eval_gold(r).is_some())
        .count();
    if eval_rows > 0 {
        assert_eq!(
            eval_rows, 2_700,
            "ragtruth: the fetched population drifted from the board's 2,700 test \
             responses (the chance arithmetic 2·943/(943+2700)=0.51771 pins it) — \
             a drifted mirror reds here, never silently"
        );
        assert_eq!(
            cases.len(),
            eval_rows,
            "ragtruth: rows that carry the eval schema must all build (skipped \
             rows would silently shrink the scored population)"
        );
        let _ = built_eval;
    } else {
        assert!(
            !cases.is_empty(),
            "ragtruth: the cal/pool front produced no cases — the train-schema \
             rows failed their parse; refusing a silent empty cal slice"
        );
    }
    Suite {
        name: "ragtruth",
        cases,
        option_counts_note: "2 fixed options (grounded / hallucinated); the board metric is the hallucinated-class F1 (HardMetrics.positive_f1)",
    }
}

/// The EVAL-schema gold: `score` ∈ {0, 1} names the class directly
/// (1 = ≥1 annotated span). None = not an eval-schema row.
fn eval_gold(row: &Value) -> Option<usize> {
    match row_i64(row, "score") {
        Some(0) => Some(0),
        Some(1) => Some(1),
        _ => None,
    }
}

/// The POOL/CAL-schema gold: the processed hallucination-label counts (any
/// > 0 = the "hallucinated" class). None = not a pool-schema row.
fn pool_gold(row: &Value) -> Option<usize> {
    let counts = row
        .get("hallucination_labels_processed")
        .and_then(Value::as_object)?;
    let any_span = counts.values().any(|v| v.as_i64().is_some_and(|n| n > 0));
    Some(usize::from(any_span))
}

/// Issue 114 T8 — the FinEntity entity-given sentiment universe
/// (sorted unique upstream labels, the CLINC150 mechanical-from-fetched
/// law; neither authoritative surface — the authors' readme nor the HF
/// card — pins a key order). One label drifted off this set fails loud in
/// the builder.
pub(crate) const FINENTITY_KEYS: [&str; 3] = ["Negative", "Neutral", "Positive"];

/// Issue 114 T8 — FinEntity (board id 39; the language rung's second
/// suite, the first probe to pass the wave-3 residue: the authors' own
/// readme at the board's pinned sha states "FinEntity is licensed under
/// ODC-BY" and the authors' own HF card tags `license:odc-by` — two
/// authoritative surfaces agreeing; the StartLux NC precedent does not
/// bite an attribution licence). The board row is B_mechanical:
/// "entity-given sentiment — the entity span is PROVIDED, the model
/// judges the sentiment expressed toward it" (macro-F1, board chance
/// 0.3201 Monte Carlo; our analytic random-choice macro-F1 over the same
/// population is 0.32016 — Δ 3e-5, MC noise ✓). Each upstream document
/// (Tang et al., EMNLP 2023 main.956) carries `content` + `annotations`
/// (entity spans with `value`/`start`/`end`/`label`/`tag`; label ≡ tag on
/// every row). The faithful case = ONE question per annotated SPAN: state
/// = {text, entity, start, end} (the span provided, the offsets carried),
/// options = the 3 sentiment keys, gold = the span's label position. The
/// metric frame this pins is span-level macro-F1 — the frame the board's
/// own chance arithmetic implies (a per-document 979-request frame does
/// NOT reproduce 0.3201 under any selection rule: first-annotation reads
/// 0.3178, plurality 0.3158 — both >10× the MC noise; the catalog's
/// `requests=979` bookkeeping is the board's own, disclosed here, never
/// inherited).
///
/// THE QUARANTINE (the board's own disclosed rule, census 2026-11-12):
/// within one document the same exact (start, end) span carries TWO
/// labels exactly once — doc 299's "S&P 500" (Neutral + Positive), an
/// unresolved annotation conflict. BOTH rows drop (never a guessed
/// pick), giving 2,131 built − 2 = **2,129 cases = the board's own
/// `fields` count** — the reconciliation that pins the shape. Same-label
/// exact duplicates STAY (two pairs — BlackRock, Microsoft — the board
/// kept them; `fields` counts annotations; the third duplicated span IS
/// the quarantined conflict). The census asserts (2,131 seen / exactly
/// one conflicting span / 2,129 built) are the drift guard — a partial
/// or revised fetch reds at build, never silently.
///
/// CORPUS-OPTIONAL (the T3 decision tree): the source is
/// evaluation-only unsplit (the board's own disclosure — "not an
/// invented official test split"; the authors' HF dataloader carries the
/// same 979 documents as one `train`-named split), so the spans and
/// their labels ARE the test rows' content (grammar-not-answers) —
/// `modelless_lane: false`.
#[must_use]
pub fn build_finentity(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = FINENTITY_KEYS.iter().map(|k| (*k).to_string()).collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    let mut seen_annotations = 0usize;
    let mut conflicting_spans = 0usize;
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(content), Some(annotations)) = (
            row_str(row, "content"),
            row.get("annotations").and_then(Value::as_array),
        ) else {
            continue; // malformed doc — fails the rule, the doc drops
        };
        // The conflicting-exact-span quarantine: within one document, a
        // (start, end) span labelled two ways is an unresolved annotation
        // conflict — BOTH its rows drop (never a guessed pick). Census
        // 2026-11-12 pins exactly ONE such span in the fetched population.
        let mut labels_by_span: HashMap<(i64, i64), &str> =
            HashMap::with_capacity(annotations.len());
        let mut conflicting: Vec<(i64, i64)> = Vec::new();
        for ann in annotations {
            let (Some(start), Some(end), Some(label)) = (
                row_i64(ann, "start"),
                row_i64(ann, "end"),
                row_str(ann, "label"),
            ) else {
                continue;
            };
            match labels_by_span.get(&(start, end)) {
                Some(prev) if *prev != label => {
                    if !conflicting.contains(&(start, end)) {
                        conflicting.push((start, end));
                        conflicting_spans += 1;
                    }
                }
                _ => {
                    labels_by_span.insert((start, end), label);
                }
            }
        }
        for (i, ann) in annotations.iter().enumerate() {
            let (Some(start), Some(end), Some(label)) = (
                row_i64(ann, "start"),
                row_i64(ann, "end"),
                row_str(ann, "label"),
            ) else {
                continue; // malformed annotation — fails the rule, drops
            };
            seen_annotations += 1;
            if conflicting.contains(&(start, end)) {
                continue; // the quarantined conflict — both rows drop
            }
            let Some(gold_idx) = keys.iter().position(|k| k == label) else {
                panic!(
                    "finentity: label {label:?} (doc {pos} span {i}) is outside \
                     FINENTITY_KEYS — the fetched universe drifted from the \
                     pinned three-label sentiment set"
                );
            };
            let entity = ann.get("value").and_then(Value::as_str).unwrap_or("");
            cases.push(SuiteCase {
                id: format!("finentity:{pos}:{i}"),
                state: json!({
                    "text": content,
                    "entity": entity,
                    "start": start,
                    "end": end,
                }),
                questions: vec![choice_q(
                    "sentiment",
                    "What sentiment does the document in `text` express toward the \
                     entity named in `entity` (its span is characters `start`..`end` \
                     of `text`)?",
                    &keys,
                    None,
                )],
                gold: vec![GoldAnswer {
                    idx: gold_idx,
                    soft: vec![0.0; FINENTITY_KEYS.len()],
                    gold_score: None,
                }],
            });
        }
    }
    // The census asserts bind the FULL fetched population (the eval
    // posture loads every document; `max_rows` is 0 in the eval path and
    // the prepare pin rests on these). A partial test envelope carries a
    // nonzero cap and skips them.
    if max_rows == 0 {
        assert_eq!(
            seen_annotations, 2_131,
            "finentity: the fetched annotation census drifted from the pinned \
             2,131 upstream spans — a partial or revised fetch; refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        assert_eq!(
            conflicting_spans, 1,
            "finentity: {} conflicting exact spans (pinned exactly ONE — doc \
             299's S&P 500, Neutral + Positive); a changed upstream census \
             must be re-pinned here with the drift disclosed",
            conflicting_spans
        );
        assert_eq!(
            cases.len(),
            2_129,
            "finentity: the built population drifted from the board's fields \
             count (2,131 spans − 2 quarantined conflict rows = 2,129) — a \
             drifted fetch or quarantine rule"
        );
    }
    Suite {
        name: "finentity",
        cases,
        option_counts_note: "3 fixed sentiment options (Negative / Neutral / Positive, \
                             sorted unique upstream labels); one case per annotated \
                             entity span (2,131 − 2 quarantined conflict rows = 2,129); \
                             the board metric is span-level macro-F1 (chance 0.3201 \
                             Monte Carlo, analytic 0.32016); corpus-optional (eval-only \
                             unsplit source — grammar-not-answers)",
    }
}

/// Issue 114 T9 — the ContractNLI entailment universe (sorted unique
/// upstream `choice` spellings — the CLINC150 mechanical-from-fetched law;
/// the board's panel words supported/contradicted/unstated are DISPLAY
/// names, never the wire keys).
pub(crate) const CONTRACTNLI_KEYS: [&str; 3] = ["Contradiction", "Entailment", "NotMentioned"];

/// Issue 114 T9 — ContractNLI (board id 11; the language rung's third
/// suite; the T8-note's licence conflict RESOLVED upstream 2026-11-12:
/// the authors' canonical repo `stanfordnlp/contract-nli` (gh-pages) —
/// the T8-note's "theainswer" spelling 404s — carries the full CC-BY-4.0
/// LICENSE, the bundled TERMS grants rights "in accordance with the terms
/// and conditions of the Creative Commons Attribution 4.0 International
/// Public License", and the dataset site's §License names it; the
/// kiddothe2b HF mirror's cc-by-nc-sa-4.0 tag is a third-party curator's
/// CONTRADICTION of the upstream and is never a source — the
/// flowaicom-witness pattern).
///
/// The task (Koreeda & Manning, EMNLI 2021): contract + hypothesis →
/// the inference relation. A_direct on the board ("original hypotheses
/// and NLI labels"). The upstream test.json shape: 123 documents, each
/// carrying ONE annotation set of 17 per-hypothesis annotations keyed
/// `nda-N` — 2,091 (document, hypothesis) pairs = the board's own
/// `fields` count (the reconciliation, the finentity pattern). Choices
/// upstream: Entailment 968 / NotMentioned 903 / Contradiction 220. The
/// board metric is pair-level macro-F1 — the frame its own chance
/// arithmetic pins (analytic random-choice macro-F1 over this
/// distribution = 0.30793 vs the catalog's Monte Carlo 0.30852, Δ 6e-4
/// = MC noise at the 4.6/43.2/10.5% class split; the catalog's
/// `requests=123` documents bookkeeping repeats the finentity note —
/// disclosed, never inherited).
///
/// THE FETCH TRANSFORM (the recorded one — the digest pins the OUTPUT
/// envelopes): the authors' zip (`resources/contract-nli.zip` at the
/// board's pinned sha `eced652`) carries nested per-document JSON; the
/// fetch flattens BOTH splits to the pair rows the builder reads:
/// `{contract, hypothesis, choice, split}` (test 2,091 rows; train 423
/// documents × 17 = 7,191 rows). ONE row schema reaches this builder —
/// the `split` column tells eval from pool (the ragtruth schema
/// dispatch, replaced by an explicit column; the eval population assert
/// keys on every row carrying split=test).
///
/// CORPUS-ON (the wave-3 posture): the upstream TRAIN split is the
/// task's own released training data (the SemEval-2024 paper documents
/// systems fine-tuning on it — the interventions were withheld from
/// training only, and the interventions are NOT part of the board's
/// track: the track is the original 2,091 test pairs). The corpus doc
/// text = contract + hypothesis (the contract is exactly what flips the
/// label — 17 hypotheses repeat across documents, so the hypothesis
/// alone cannot carry the signal; the ragtruth response-alone rule does
/// NOT transfer, disclosed here). corpus_cap_per_label 40 → ≤120 docs
/// (~1–2 MB of contract text), cal_cap 200 at the clinc150 ratio.
#[must_use]
pub fn build_contractnli(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = CONTRACTNLI_KEYS.iter().map(|k| (*k).to_string()).collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(contract), Some(hypothesis), Some(choice)) = (
            row_str(row, "contract"),
            row_str(row, "hypothesis"),
            row_str(row, "choice"),
        ) else {
            continue; // malformed row — fails the rule, the row drops
        };
        let Some(gold_idx) = keys.iter().position(|k| k == choice) else {
            panic!(
                "contractnli: choice {choice:?} (row {pos}) is outside \
                 CONTRACTNLI_KEYS — the fetched universe drifted from the \
                 pinned three-label entailment set"
            );
        };
        cases.push(SuiteCase {
            id: format!("contractnli:{pos}"),
            state: json!({
                "contract": contract,
                "hypothesis": hypothesis,
            }),
            questions: vec![choice_q(
                "inference",
                "Does the NDA in `contract` entail, contradict, or not mention the \
                 claim in `hypothesis`?",
                &keys,
                None,
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; CONTRACTNLI_KEYS.len()],
                gold_score: None,
            }],
        });
    }
    // The eval population assert binds the FULL fetched test envelope
    // (the eval posture loads every pair; `max_rows` is 0 in the eval
    // path and the prepare pin rests on this). A partial test envelope
    // (the cal front reads the TRAIN envelope) carries a nonzero cap or
    // train rows and skips the census — the split column is the eval
    // discriminator (the ragtruth schema-dispatch law, explicit form).
    let eval_rows = all
        .iter()
        .filter(|r| row_str(r, "split") == Some("test"))
        .count();
    if max_rows == 0 && eval_rows == all.len() && eval_rows > 0 {
        assert_eq!(
            cases.len(),
            2_091,
            "contractnli: the fetched test population drifted from the board's \
             fields count (123 documents × 17 hypotheses = 2,091 pairs) — a \
             partial or revised fetch; refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
    }
    Suite {
        name: "contractnli",
        cases,
        option_counts_note: "3 fixed entailment options (Contradiction / Entailment / \
                             NotMentioned, sorted unique upstream choices); one case per \
                             (document, hypothesis) pair (123 × 17 = 2,091 = the board's \
                             fields count); the board metric is pair-level macro-F1 (chance \
                             0.3085 Monte Carlo, analytic 0.30793); corpus-ON (the upstream \
                             train split is the task's own released training data)",
    }
}

/// Issue 114 T10 — the iSarcasmEval binary universe (sorted upstream
/// spellings — the mechanical-from-fetched law). The board's index metric
/// is track-A-English sarcastic-class F1, and `hard_metrics::positive_f1`
/// keys the LAST option (index 1) for all-2-option rows — so the sorted
/// order ["non-sarcastic", "sarcastic"] lands the sarcastic class exactly
/// where the metric reads it.
pub(crate) const ISARCASM_KEYS: [&str; 2] = ["non-sarcastic", "sarcastic"];

/// Issue 114 T10 — iSarcasmEval (board id 40; the language rung's fourth
/// suite). The board's suite.md pins `iabufarha/iSarcasmEval @dfc708b,
/// test/task_{A,B,C}_{En,Ar}_test.csv`, "All prepared cases retained",
/// cases 4,600 — the five test tracks' combined count. LICENCE (read live
/// 2026-11-12 at the board's pinned tree sha `dfc708b…`): the authors'
/// canonical repo carries the full MIT LICENSE (1,074 bytes, "Copyright
/// (c) 2022 Ibrahim Abu Farha") and GitHub's API independently reports
/// spdx_id=MIT; the recursive tree shows no separate data-terms file —
/// the CSV data dirs ride the repo licence (the FinEntity two-surface
/// PASS shape).
///
/// THE SCOPE (the triage's sanctioned partial, narrowed by the metric
/// frame): this suite carries TRACK A ENGLISH ONLY — the board row's own
/// index metric and chance (0.2227) are defined on exactly that track
/// ("track A English: F1 of random guessing on the sarcastic class"), so
/// the suite's positive_f1 (binary, index 1) IS the board number, read
/// straight off the aggregate. The population pin is the fetched A_En
/// census (1,400 tweets: 200 sarcastic / 1,200 non-sarcastic — the 1-in-7
/// share the board's chance arithmetic pins), NOT the catalog's 4,600:
/// that count books all five test tracks (A_En 1,400 + A_Ar + B_En +
/// C_En + C_Ar ≈ 3,200 more) — the contractnli/finentity reconciliation
/// law (the catalog's bookkeeping is disclosed, never inherited). THE
/// RE-OPENS, recorded loud: track C (pair pick — shape-fine plain choice,
/// but its second option universe would break the one-suite-one-universe
/// router law and dilute the binary positive_f1 the board scores), track
/// B (the six-label multilabel — needs the wave-2 multi-question
/// envelope), Arabic tracks (the triage's English-first posture
/// decision).
///
/// THE FETCH TRANSFORM (the recorded one): the task-A CSVs at the pinned
/// sha — test `text,sarcastic`; train the 10-column file whose tweet +
/// sarcastic columns are read — project to `{text, sarcastic, split}`
/// rows (the fetch's csv DictReader program; embedded commas/newlines
/// handled by the csv module). Upstream test census: 1,400 rows / 200
/// sarcastic. Upstream train census: 3,468 rows, of which ONE (row 1062)
/// carries an empty tweet — the converter's drop rule fails it; the
/// fetched train envelope is 3,467 (867 sarcastic / 2,600 non).
///
/// CORPUS-ON (the wave-3 posture): the upstream TRAIN split is the
/// task's own released training data (the shared task ran on it). Corpus
/// doc text = the tweet alone (the label IS the tweet's own author label
/// — the ragtruth response-alone rule transfers: nothing else carries
/// the signal). corpus_cap_per_label 200 (the pool wants both classes
/// well-heat — 867/2,600 upstream), cal_cap 200, named_only like every
/// ladder suite.
#[must_use]
pub fn build_isarcasmeval(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = ISARCASM_KEYS.iter().map(|k| (*k).to_string()).collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(sarcastic)) = (row_str(row, "text"), row_str(row, "sarcastic"))
        else {
            continue; // malformed row — fails the rule, the row drops
        };
        let gold_idx = match sarcastic {
            "0" => 0,
            "1" => 1,
            other => panic!(
                "isarcasmeval: sarcastic label {other:?} (row {pos}) is outside \
                 ISARCASM_KEYS — the fetched universe drifted from the \
                 pinned binary track-A set",
            ),
        };
        cases.push(SuiteCase {
            id: format!("isarcasmeval:{pos}"),
            state: json!({
                "tweet": text,
            }),
            questions: vec![choice_q(
                "sarcasm",
                "Was the tweet in `tweet` intended to be sarcastic by its author?",
                &keys,
                None,
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; ISARCASM_KEYS.len()],
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched test envelope (the eval
    // posture loads every tweet; `max_rows` is 0 there). A partial test
    // envelope (the cal front reads the TRAIN envelope) skips the census —
    // the split column is the eval discriminator (the contractnli form).
    let eval_rows = all
        .iter()
        .filter(|r| row_str(r, "split") == Some("test"))
        .count();
    if max_rows == 0 && eval_rows == all.len() && eval_rows > 0 {
        assert_eq!(
            cases.len(),
            1_400,
            "isarcasmeval: the fetched track-A-English test population drifted \
             from the pinned census (1,400 tweets: 200 sarcastic / 1,200 \
             non-sarcastic — the 1-in-7 share the board's chance 0.2227 pins) \
             — a partial or revised fetch; refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
    }
    Suite {
        name: "isarcasmeval",
        cases,
        option_counts_note: "2 fixed track-A options (non-sarcastic / sarcastic, sorted \
                             upstream 0/1 spellings); one case per test tweet (1,400 = \
                             the fetched track-A-English census: 200 sarcastic / 1,200 \
                             non; the board catalog's 4,600 books all five test tracks — \
                             disclosed, never inherited); the board metric is \
                             sarcastic-class F1 (chance 0.2227 Monte Carlo, analytic \
                             random-guess 0.2222), read straight off positive_f1 (index 1); \
                             corpus-ON (the upstream train split is the task's own \
                             released training data)",
    }
}

/// Issue 114 T13 — the iSarcasmEval track-B technique universe: the six
/// upstream CSV columns in the FILE'S OWN HEADER ORDER (mechanical-from-
/// fetched — never re-sorted; the builder's question order and the
/// multilabel scorer's label order both key THIS order).
pub(crate) const ISARCASM_B_LABELS: [&str; 6] = [
    "sarcasm",
    "irony",
    "satire",
    "understatement",
    "overstatement",
    "rhetorical_question",
];

/// Issue 114 T13 — the iSarcasmEval track-B envelope suite (the wave-2
/// residue's multilabel machinery consumer; the board does NOT score
/// track B — board row 40's index metric is track-A sarcastic F1, already
/// landed as `isarcasmeval` — so this suite is an EXTENSION suite in the
/// home_appliance posture: corpus-optional, laya-only).
///
/// THE WIRE: one case per technique-CARRYING test tweet (the upstream
/// task_B_En_test.csv's 200 rows that carry ≥1 of the six technique
/// columns — verified against the file's full census at the landing;
/// the 1,200 all-zero rows are the track-A negative population, DROPPED
/// COUNTED — scoring them would dilute every per-label F1 with 1,200
/// trivial negatives and the empty-gold multilabel case is degenerate).
/// Each case carries SIX binary questions, one per technique in the
/// header order, with the positive option PINNED at index 1 (the
/// ISARCASM_KEYS/RAGTRUTH_KEYS convention `positive_f1` and the
/// multilabel scorer read) — the pair order is the METRIC convention,
/// deliberately not the sort order ("not X" vs "X" sorts inconsistently
/// across the six spellings). A text carrying SEVERAL techniques is the
/// point: 70 of the 200 carriers have >1 positive gold, which a
/// single-choice question cannot express — the multi-question envelope
/// (proven by home_appliance) is the multilabel law here.
///
/// THE METRIC: per-label positive-class F1 pooled across cases, then the
/// macro over the six labels — [`crate::harness::metrics::
/// multilabel_f1_metrics`], armed by the runner's `multilabel_f1_of`
/// seam for this suite (`MULTILABEL_SUITES`). The modelless lane has no
/// lawful signal on this suite: the router binds ONE domain per input
/// while the case needs six per-technique reads — corpus-optional (the
/// T3 declared-inability posture) refuses the fake lane instead of
/// shipping a fabricated number.
#[must_use]
pub fn build_isarcasm_b(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    let mut dropped_no_technique = 0usize;
    let mut label_support = [0usize; ISARCASM_B_LABELS.len()];
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let Some(text) = row_str(row, "text") else {
            continue; // malformed row — fails the rule, the row drops
        };
        let mut golds = [0usize; ISARCASM_B_LABELS.len()];
        let mut any = false;
        for (i, label) in ISARCASM_B_LABELS.iter().enumerate() {
            match row_str(row, label) {
                Some("0") => {}
                Some("1") => {
                    golds[i] = 1;
                    any = true;
                }
                other => panic!(
                    "isarcasm_b: technique column {label} carries {other:?} (row {pos}) — \
                     the fetched track-B universe drifted from the pinned 0/1 columns",
                ),
            }
        }
        if !any {
            dropped_no_technique += 1;
            continue; // the track-A negative population — dropped counted
        }
        let questions: Vec<SuiteQuestion> = ISARCASM_B_LABELS
            .iter()
            .map(|label| {
                choice_q(
                    label,
                    &format!("Does the tweet in `tweet` use {label} as its sarcasm technique?"),
                    &["not ".to_string() + label, (*label).to_string()],
                    None,
                )
            })
            .collect();
        for (i, &g) in golds.iter().enumerate() {
            label_support[i] += g;
        }
        cases.push(SuiteCase {
            id: format!("isarcasm_b:{pos}"),
            state: json!({
                "tweet": text,
            }),
            questions,
            gold: golds
                .iter()
                .map(|&idx| GoldAnswer {
                    idx,
                    soft: vec![0.0; 2],
                    gold_score: None,
                })
                .collect(),
        });
    }
    // The population pin binds the FULL fetched test_b envelope (the eval
    // posture loads every row; `max_rows` is 0 there). A partial envelope
    // (a builder test) skips the census — the same contractnli form.
    let eval_rows = all
        .iter()
        .filter(|r| row_str(r, "split") == Some("test_b"))
        .count();
    if max_rows == 0 && eval_rows == all.len() && eval_rows > 0 {
        assert_eq!(
            cases.len(),
            200,
            "isarcasm_b: the fetched track-B technique-carrying population drifted \
             from the pinned census (200 carriers of the 1,400 test tweets — \
             the track-A sarcastic population with 20 irony-only carriers; \
             70 of the 200 carry >1 technique) — a partial or revised fetch; \
             refetch via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        assert_eq!(
            dropped_no_technique, 1_200,
            "isarcasm_b: the all-zero-technique population drifted from the \
             pinned 1,200 (the track-A negatives) — the carrier filter is \
             not reading the fetched columns"
        );
        let expected_support = [180usize, 20, 49, 1, 10, 11];
        assert_eq!(
            label_support, expected_support,
            "isarcasm_b: the per-technique support drifted from the pinned \
             census {expected_support:?} (sarcasm/irony/satire/understatement/\
             overstatement/rhetorical_question) — the fetched track-B \
             universe is not the pinned file"
        );
    }
    Suite {
        name: "isarcasm_b",
        cases,
        option_counts_note: "2 options per question (negative at 0, positive at 1 — the \
                             metric convention, deliberately not sort order), SIX questions \
                             per case (one per technique in the upstream header order: \
                             sarcasm/irony/satire/understatement/overstatement/\
                             rhetorical_question); one case per technique-carrying test \
                             tweet (200 of the 1,400 — the track-A sarcastic population \
                             with 20 irony-only carriers; 70 carriers hold >1 technique, \
                             which the multi-question envelope expresses and a single-choice \
                             question cannot); the 1,200 all-zero rows drop counted; the \
                             metric is per-label positive F1 pooled across cases, macro over \
                             the six labels (multilabel_f1_metrics); corpus-optional — the \
                             modelless router binds ONE domain per input, the case needs six \
                             per-technique reads, so the fake lane is refused (issue 114 T3 \
                             posture)",
    }
}

/// the issue 114 R4a constants (the gsm8k port): the board v3 builder's
/// SEED (kept for provenance), the group size K, the 4-option ring window,
/// and the two positional key universes (the hellaswag positional
/// convention).
const GSM8K_SEED: u64 = 2026_1003;
const GSM8K_K: usize = 10;
const GSM8K_WINDOW: usize = 4;
const GSM8K_KEYS_10: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
const GSM8K_KEYS_4: [&str; 4] = ["1", "2", "3", "4"];

/// The GSM8K gold parse (the gsm8k_v3 `gold_of()`): the number after the
/// LAST `####` marker, thousands separators stripped (the dataset's
/// universal solution format; integer golds).
fn gsm8k_gold_of(answer: &str) -> Option<i64> {
    answer
        .rsplit_once("####")
        .and_then(|(_, tail)| tail.trim().replace(',', "").parse::<i64>().ok())
}

/// Issue 114 R4a queue head (2026-11-13) — `gsm8k` (openai/gsm8k, config
/// `main`, split `test` — 1,319 problems, the board row 30's population
/// exactly). Math word problems scored as TWO choice tracks per problem
/// (the board's v3 rebuild shape: "Picks a math word problem's answer from
/// 4, and separately 10, numbers, with no working"): one 10-option and one
/// 4-option question over the SAME problem. Keys are positional
/// [`GSM8K_KEYS_10`]/[`GSM8K_KEYS_4`] (the hellaswag positional
/// convention); the option TEXTS are the numeric strings riding the
/// criteria descriptions.
///
/// THE DISTRACTOR METHOD — ported from the board's own published builder
/// (decision-index `decision_index/suite/build/gsm8k_v3.py` @
/// `f5a6e4fd85fe`, METHOD `answer-groups-v1`): golds are sorted into
/// groups of [`GSM8K_K`] DISTINCT values (each 10-option question's
/// distractors are nine OTHER problems' golds — the anti-lucky-guess
/// property), the 4-option track takes a shifted 4-wide window of the
/// group's sorted ring around the gold, and option ORDER is a
/// per-question seeded shuffle. Re-seated on the house primitives: the
/// board ties ties with sha256 and shuffles with Python's MT19937; this
/// port folds the house FNV constant (the [`jdi_row_identity_hash`]
/// multiplier, ungated — Issue-088) over `"{SEED}:…"` strings for both
/// the tiebreak and the shuffles (every shuffle a KEY-SORT, no RNG
/// state). The option sets are therefore METHOD-identical but NOT
/// byte-identical to the board's rows — the disclosure the bench record
/// carries. The board's SEED is kept for provenance.
///
/// CORPUS-OPTIONAL (the finentity/isarcasm_b posture; registry
/// `modelless_lane: false`): the options are case-specific NUMBERS and
/// the per-question shuffle makes any position prior zero by
/// construction — the modelless lane carries no lawful signal, and the
/// router binds ONE domain per input while the case carries two tracks.
#[must_use]
pub fn build_gsm8k(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    // The gold of a GSM8K row rides the solution text after the LAST
    // `####` marker (the dataset's universal format; thousands separators
    // stripped). A row missing the marker is a drifted fetch — dropped,
    // and the census pin below makes the shrinkage loud.
    let mut golds: HashMap<usize, i64> = HashMap::new();
    let mut questions: Vec<Option<String>> = vec![None; all.len()];
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(problem), Some(answer)) = (row_str(row, "question"), row_str(row, "answer"))
        else {
            continue;
        };
        let Some(gold) = gsm8k_gold_of(answer) else {
            continue;
        };
        golds.insert(pos, gold);
        questions[pos] = Some(problem.to_string());
    }
    let n = sampled(&all, max_rows).len();
    // ── the answer-groups walk (the gsm8k_v3 port) ──────────────────────
    let mut order: Vec<usize> = (0..n).filter(|i| golds.contains_key(i)).collect();
    order.sort_by_key(|&i| {
        (
            golds[&i],
            house_fold(&format!("{}:order:{}", GSM8K_SEED, i)),
        )
    });
    let r = order.len() % GSM8K_K;
    let (left, extra) = gsm8k_leftover(&order, &golds, r);
    let taken: std::collections::HashSet<usize> = left.iter().copied().collect();
    let rest: Vec<usize> = order
        .iter()
        .copied()
        .filter(|i| !taken.contains(i))
        .collect();
    let vals: Vec<i64> = rest.iter().map(|&i| golds[&i]).collect();
    // group id → (members, the K distinct values, band)
    let mut groups: Vec<(Vec<usize>, Vec<i64>)> = Vec::new();
    for (s, m) in gsm8k_bands(&vals, GSM8K_K) {
        for j in 0..m {
            let members: Vec<usize> = (0..GSM8K_K).map(|t| rest[s + t * m + j]).collect();
            let values: Vec<i64> = members.iter().map(|&c| golds[&c]).collect();
            groups.push((members, values));
        }
    }
    if !left.is_empty() {
        let mut members = left.clone();
        members.sort_by_key(|&i| golds[&i]);
        let mut values: Vec<i64> = members.iter().map(|&c| golds[&c]).collect();
        values.extend(extra.iter().copied());
        groups.push((members, values));
    }
    // the block shifts: per block of WINDOW groups, a key-sorted permutation
    let mut shifts: Vec<usize> = Vec::new();
    for block in 0..groups.len().div_ceil(GSM8K_WINDOW) {
        let remaining = groups
            .len()
            .saturating_sub(block * GSM8K_WINDOW)
            .min(GSM8K_WINDOW);
        let mut perm: Vec<usize> = (0..GSM8K_WINDOW).collect();
        perm.sort_by_key(|&v| house_fold(&format!("{}:shifts:{}:{}", GSM8K_SEED, block, v)));
        shifts.extend(perm.into_iter().take(remaining));
    }
    // member → its 10-value group + the 4-value shifted window
    let mut set10: HashMap<usize, Vec<i64>> = HashMap::new();
    let mut set4: HashMap<usize, Vec<i64>> = HashMap::new();
    for (g, (members, values)) in groups.iter().enumerate() {
        assert_eq!(
            values.len(),
            GSM8K_K,
            "gsm8k: an answer group carries {} values — the grouping broke",
            values.len()
        );
        let mut sorted = values.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            sorted.len(),
            GSM8K_K,
            "gsm8k: an answer group carries duplicate values — the distinct-value \
             law broke"
        );
        let ring = sorted;
        let shift = shifts[g];
        let n_ring = ring.len();
        let pos_of = |v: i64| {
            ring.iter()
                .position(|&x| x == v)
                .expect("gold in own group")
        };
        for (t, &member) in members.iter().enumerate() {
            let four: Vec<i64> = (0..GSM8K_WINDOW)
                .map(|w| ring[(pos_of(values[t]) + n_ring - shift + w) % n_ring])
                .collect();
            assert!(four.contains(&values[t]));
            set10.insert(member, values.clone());
            set4.insert(member, four);
        }
    }
    // ── the cases ──────────────────────────────────────────────────────
    let keys10: Vec<String> = GSM8K_KEYS_10.iter().map(|k| (*k).to_string()).collect();
    let keys4: Vec<String> = GSM8K_KEYS_4.iter().map(|k| (*k).to_string()).collect();
    let mut cases = Vec::new();
    for (pos, question) in questions.iter().enumerate() {
        let Some(problem) = question else { continue };
        let (Some(vals10), Some(vals4)) = (set10.get(&pos), set4.get(&pos)) else {
            continue;
        };
        let (opts10, gold10) = gsm8k_shuffled_options(vals10, golds[&pos], pos, 10);
        let (opts4, gold4) = gsm8k_shuffled_options(vals4, golds[&pos], pos, 4);
        // the keys are POSITIONAL ("1".."10" = the i-th option in order), so
        // the gold's key index IS its index in the shuffled options.
        let gold_idx10 = gold10;
        let gold_idx4 = gold4;
        let descs10: Vec<Option<String>> = opts10.iter().map(|v| Some(v.clone())).collect();
        let descs4: Vec<Option<String>> = opts4.iter().map(|v| Some(v.clone())).collect();
        cases.push(SuiteCase {
            id: format!("gsm8k:{pos}"),
            state: json!({ "problem": problem }),
            questions: vec![
                choice_q(
                    "answer10",
                    "Picks the math word problem in `problem`'s answer from 10 numbers, \
                     with no working.",
                    &keys10,
                    Some(descs10),
                ),
                choice_q(
                    "answer4",
                    "Picks the math word problem in `problem`'s answer from 4 numbers, \
                     with no working.",
                    &keys4,
                    Some(descs4),
                ),
            ],
            gold: vec![
                GoldAnswer {
                    idx: gold_idx10,
                    soft: vec![0.0; GSM8K_KEYS_10.len()],
                    gold_score: None,
                },
                GoldAnswer {
                    idx: gold_idx4,
                    soft: vec![0.0; GSM8K_KEYS_4.len()],
                    gold_score: None,
                },
            ],
        });
    }
    // The eval population pin binds the FULL fetched envelope (max_rows 0 =
    // the eval posture; the contractnli split-discriminator law — no train
    // envelope exists here, the fetch is test-only).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            1_319,
            "gsm8k: the fetched test population drifted from the board's fields \
             count (1,319 problems) — a partial or revised fetch; refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        assert_eq!(
            cases.len() * 2,
            2_638,
            "gsm8k: the question count drifted from the board's request count \
             (1,319 problems × 2 tracks = 2,638)"
        );
    }
    Suite {
        name: "gsm8k",
        cases,
        option_counts_note: "TWO choice tracks per problem (the board v3 rebuild shape): a \
                             10-option question (keys 1..10, chance 0.1) and a 4-option \
                             question (keys 1..4, chance 0.25) over the same problem — 2,638 \
                             questions over 1,319 problems, pooled chance 0.175 (the board's \
                             per-track average). The options are case-specific numbers built \
                             at load by the answer-groups-v1 port (distinct-value groups from \
                             other problems' golds; shifted 4-rings; per-question key-sorted \
                             shuffles on the house FNV constant — METHOD-identical, NOT \
                             byte-identical to the board's rows). Corpus-optional: the \
                             per-question shuffle makes any position prior zero by \
                             construction, so the modelless lane is refused (laya-only) — \
                             NO train split is fetched.",
    }
}

/// The GSM8K option shuffle (the gsm8k_v3 `options()` port): the numeric
/// strings, key-sorted per (problem, option count) on the house fold —
/// deterministic, no RNG state. Returns (ordered numeric strings, the
/// gold's index in them).
fn gsm8k_shuffled_options(
    values: &[i64],
    gold: i64,
    pos: usize,
    count: usize,
) -> (Vec<String>, usize) {
    let opts: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    // python: Random(f"{SEED}:GSM:{i}:{count}").shuffle(opts) — the
    // key-sort analogue: each element sorts by its own fold; the original
    // index breaks the (theoretical) key tie.
    let mut keyed: Vec<(u64, usize)> = opts
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                house_fold(&format!("{}:GSM:{}:{}:{}", GSM8K_SEED, pos, count, s)),
                i,
            )
        })
        .collect();
    keyed.sort_unstable();
    let ordered: Vec<String> = keyed.iter().map(|&(_, i)| opts[i].clone()).collect();
    let gold_str = gold.to_string();
    let idx = ordered
        .iter()
        .position(|s| *s == gold_str)
        .expect("gold in own option set");
    (ordered, idx)
}

/// The GSM8K leftover-group port (the gsm8k_v3 `leftover()`): the trailing
/// `len % K` problems (distinct golds, picked from a seeded scan start) are
/// padded with the nearest outside values (above the pick's top, then below
/// its bottom) so the group still carries K distinct options.
fn gsm8k_leftover(
    order: &[usize],
    golds: &HashMap<usize, i64>,
    r: usize,
) -> (Vec<usize>, Vec<i64>) {
    if r == 0 {
        return (Vec::new(), Vec::new());
    }
    // python: start = Random(f"{SEED}:leftover").randrange(len(order)) —
    // the key-sort analogue: the index with the minimal fold key.
    let start = (0..order.len())
        .min_by_key(|&i| house_fold(&format!("{}:leftover:{}", GSM8K_SEED, i)))
        .expect("order non-empty");
    let mut scan: Vec<usize> = order[start..].to_vec();
    let mut head: Vec<usize> = order[..start].to_vec();
    head.reverse();
    scan.extend(head);
    let mut pick: Vec<usize> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &i in &scan {
        if seen.insert(golds[&i]) {
            pick.push(i);
        }
        if pick.len() == r {
            break;
        }
    }
    let top = pick
        .iter()
        .map(|&i| golds[&i])
        .max()
        .expect("pick non-empty");
    let bottom = pick
        .iter()
        .map(|&i| golds[&i])
        .min()
        .expect("pick non-empty");
    let mut above: Vec<i64> = golds.values().copied().filter(|&g| g > top).collect();
    above.sort_unstable();
    above.dedup();
    let mut below: Vec<i64> = golds.values().copied().filter(|&g| g < bottom).collect();
    below.sort_unstable();
    below.dedup();
    below.reverse();
    let mut extra = above;
    extra.extend(below);
    extra.truncate(GSM8K_K - r);
    (pick, extra)
}

/// The GSM8K band partition (the gsm8k_v3 `bands()`): consecutive segments
/// `(start, m)` where a segment holds `k * m` values whose longest
/// equal-value run is ≤ m — so the m stride-groups carved from it each get
/// k DISTINCT values. The tail recovery pops prior segments until the
/// remainder fits; a value more frequent than n/k is a loud refusal (the
/// python builder's ValueError).
fn gsm8k_bands(vals: &[i64], k: usize) -> Vec<(usize, usize)> {
    let (mut s, n) = (0usize, vals.len());
    let mut out: Vec<(usize, usize)> = Vec::new();
    while s < n {
        let mut m = 1usize;
        while s + k * m <= n && gsm8k_max_run(&vals[s..s + k * m]) > m {
            m += 1;
        }
        if s + k * m > n {
            loop {
                let s0 = out.pop().map_or(0, |(a, _)| a);
                let m2 = (n - s0) / k;
                if gsm8k_max_run(&vals[s0..n]) <= m2 {
                    out.push((s0, m2));
                    return out;
                }
                if s0 == 0 {
                    panic!(
                        "gsm8k: a gold value occurs more than n/k times — the \
                         option grouping cannot build distinct sets"
                    );
                }
            }
        }
        out.push((s, m));
        s += k * m;
    }
    out
}

/// the gsm8k_v3 `max_run()`: the longest run of equal consecutive values
/// (1 on a slice shorter than two — the python shape).
fn gsm8k_max_run(vals: &[i64]) -> usize {
    let (mut best, mut run) = (1usize, 1usize);
    for w in vals.windows(2) {
        run = if w[0] == w[1] { run + 1 } else { 1 };
        best = best.max(run);
    }
    best
}

/// Issue 114 R4a queue #2 (2026-11-13) — `bbh` (suzgunmirac/BIG-Bench-Hard
/// @`9ee07bd`, `bbh/*.json` — the 23 FIXED-OPTION task files, the four
/// free-form tasks never fetched; board row 58). The option parse is the
/// BOARD'S OWN builder recipe (decision-index `adapters_added.py::bbh` @
/// clone sha `f5a6e4fd85fe`), three shapes:
///
/// - **unlisted** ([`BBH_UNLISTED`], the three tasks whose answers are a
///   fixed set with no Options: block — the input carries none, asserted):
///   criteria = the fixed set, identity keys.
/// - **dash tasks** (the Options: block's lines all start `"- "`): the
///   option TEXTS are the keys (identity criteria — the board's own
///   shape; the engine renders `text: text`, harmless).
/// - **letter tasks** (otherwise): lines fullmatch `(\([A-Z]\)) (.*)`,
///   keys = the paren letters, asserting the consecutive-A convention.
///
/// A row whose target is outside its criteria, or whose criteria count is
/// under two, is SKIPPED COUNTED (the board skipped exactly four such
/// source items — the census pin is the loud guard: 5,507 built of 5,511
/// fetched). State = the input text VERBATIM (the question, its context
/// and its Options: block are one string — the board's own state shape);
/// instructions are the board's own `CHOICE` wording.
///
/// LICENCE: MIT (the repo LICENSE at the pin + the GitHub API spdx_id,
/// both read 2026-11-13) — and the files carry the BIG-bench canary
/// ("SHOULD NEVER APPEAR IN TRAINING CORPORA"), which the fetch transform
/// VERIFIES per file; corpus-optional is therefore doubly pinned: no
/// train split exists and the canary forbids one being built from these
/// rows (grammar-not-answers, the belt-and-braces).
#[must_use]
pub fn build_bbh(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    let mut dropped_malformed = 0usize;
    let mut tasks_seen = std::collections::BTreeSet::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(target), Some(task)) = (
            row_str(row, "input"),
            row_str(row, "target"),
            row_str(row, "task"),
        ) else {
            dropped_malformed += 1;
            continue; // a row without the fetch transform's three fields
        };
        // (keys, values) in ORDER — the position of the target in `keys`
        // is the gold index. The three shapes from the board's builder.
        let pair = if let Some((_, fixed)) = BBH_UNLISTED.iter().find(|(t, _)| *t == task) {
            assert!(
                !text.contains("Options:"),
                "bbh: task {task} carries an Options: block — the unlisted-table \
                 law (fixed set, no block) drifted"
            );
            let fixed: Vec<String> = fixed.iter().map(|s| (*s).to_string()).collect();
            Some((fixed.clone(), fixed))
        } else {
            let Some((head, block)) = text.rsplit_once("\nOptions:\n") else {
                dropped_malformed += 1;
                continue; // neither unlisted nor a block — not a fixed-option row
            };
            let _ = head;
            let lines: Vec<&str> = block.split('\n').collect();
            if lines.iter().all(|l| l.starts_with("- ")) {
                let keys: Vec<String> = lines.iter().map(|l| l[2..].trim().to_string()).collect();
                Some((keys.clone(), keys))
            } else {
                let parsed: Option<Vec<(String, String)>> = lines
                    .iter()
                    .map(|l| {
                        // python re.fullmatch(r"(\([A-Z]\)) (.*)", l, re.S)
                        // — the letter, then the WHOLE rest including
                        // embedded newlines
                        let rest = l.strip_prefix("(")?;
                        let close = rest.find(")")?;
                        let letter = &rest[..close];
                        if letter.len() != 1
                            || !letter
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_ascii_uppercase())
                        {
                            return None;
                        }
                        let value = rest[close + 1..].strip_prefix(' ')?;
                        Some((format!("({letter})"), value.to_string()))
                    })
                    .collect();
                let Some(parsed) = parsed else {
                    dropped_malformed += 1;
                    continue; // a block line that matches neither shape
                };
                let want: Vec<String> = (0..parsed.len())
                    .map(|i| {
                        let c = char::from(b'A' + u8::try_from(i).expect("< 27 options"));
                        format!("({c})")
                    })
                    .collect();
                // python asserts list(criteria) == consecutive letters
                let got: Vec<String> = parsed.iter().map(|(k, _)| k.clone()).collect();
                assert!(
                    got == want,
                    "bbh: task {task} row {pos} option letters are not the consecutive \
                     A.. convention ({got:?} vs {want:?}) — the source drifted"
                );
                let keys: Vec<String> = parsed.iter().map(|(k, _)| k.clone()).collect();
                let values: Vec<String> = parsed.into_iter().map(|(_, v)| v).collect();
                Some((keys, values))
            }
        };
        let Some((keys, values)) = pair else { continue };
        if keys.len() < 2 || !keys.iter().any(|k| k == target) {
            dropped_malformed += 1;
            continue; // the board's skip: target outside criteria or < 2 options
        }
        let gold = keys
            .iter()
            .position(|k| k == target)
            .expect("target in criteria, checked above");
        let descs: Vec<Option<String>> = values.iter().map(|v| Some(v.clone())).collect();
        let _ = values;
        tasks_seen.insert(task.to_string());
        cases.push(SuiteCase {
            id: format!("bbh:{task}:{pos}"),
            state: json!({ "input": text }),
            questions: vec![choice_q(
                "answer",
                "Which option is the correct answer?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx: gold,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (the 23-task
    // fetch; max_rows 0 = the eval posture). 5,511 fetched − 4 malformed
    // = the board's 5,507 requests.
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            5_507,
            "bbh: the built population drifted from the board's fields count \
             (5,507 = 5,511 fetched − 4 malformed source items) — the option \
             parse or the fetch diverged; refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
        assert_eq!(
            tasks_seen.len(),
            23,
            "bbh: the task set drifted from the pinned 23 fixed-option tasks \
             (seen: {tasks_seen:?})"
        );
        assert_eq!(
            dropped_malformed, 4,
            "bbh: the malformed-skip count drifted from the board's four \
             (dropped {dropped_malformed}) — the option parse diverged"
        );
    }
    Suite {
        name: "bbh",
        cases,
        option_counts_note: "ONE choice question per case (the board's own CHOICE wording); \
                             option keys are MIXED-SHAPE by the board's own recipe — \
                             paren letters \"(A)\".. for the letter tasks (texts ride the \
                             criteria), identity option-texts for the dash tasks, and the \
                             three unlisted fixed sets (True/False, yes/no, Yes/No); 23 \
                             fixed-option tasks of the pinned 27-file tree (the four \
                             free-form tasks never fetched); 5,507 built of 5,511 fetched \
                             (the board's four malformed skips, counted); the option-key \
                             union is mixed and deliberately NOT pinned (the content-binding \
                             law's corpora route is moot — corpus-optional, laya-only: no \
                             train split exists and the BIG-bench canary forbids one)",
    }
}

/// The BBH unlisted table (the board's `BBH_UNLISTED`): the three tasks
/// whose fixed answer sets appear without an Options: block.
const BBH_UNLISTED: &[(&str, &[&str])] = &[
    ("boolean_expressions", &["True", "False"]),
    ("sports_understanding", &["yes", "no"]),
    ("web_of_lies", &["Yes", "No"]),
];

// Issue 114 R4a: the BBH builder — the three option shapes, the gold
// mapping, the malformed skip, and the letter-convention refusal.
#[cfg(test)]
mod bbh_builder_tests {
    use super::build_bbh;

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn letter_task_row(input: &str, target: &str, task: &str) -> serde_json::Value {
        serde_json::json!({ "input": input, "target": target, "task": task })
    }

    #[test]
    fn bbh_parses_the_letter_block_with_consecutive_letters() {
        let input = "Question text?\nOptions:\n(A) first option\n(B) second one\n(C) third";
        let env = envelope(vec![letter_task_row(input, "(B)", "date_understanding")]);
        let s = build_bbh(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let q = &s.cases[0].questions[0];
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["(A)", "(B)", "(C)"]);
        assert_eq!(q.criteria["(B)"], "second one");
        assert_eq!(s.cases[0].gold[0].idx, 1);
        assert_eq!(s.cases[0].state["input"], input); // verbatim state
    }

    #[test]
    fn bbh_parses_the_dash_block_as_identity_criteria() {
        let input = "Statement?\nOptions:\n- valid reading\n- invalid reading";
        let env = envelope(vec![letter_task_row(
            input,
            "valid reading",
            "disambiguation_qa",
        )]);
        let s = build_bbh(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let q = &s.cases[0].questions[0];
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["valid reading", "invalid reading"]);
        assert_eq!(q.criteria["valid reading"], "valid reading"); // identity
        assert_eq!(s.cases[0].gold[0].idx, 0);
    }

    #[test]
    fn bbh_unlisted_tasks_take_the_fixed_set_and_refuse_a_block() {
        let env = envelope(vec![letter_task_row(
            "Expression evaluates to what?",
            "True",
            "boolean_expressions",
        )]);
        let s = build_bbh(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let keys: Vec<_> = s.cases[0].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["True", "False"]);
        assert_eq!(s.cases[0].gold[0].idx, 0);
        // the block-carrying drift refuses loud
        let bad = envelope(vec![letter_task_row(
            "Expression?\nOptions:\n(A) True\n(B) False",
            "(A)",
            "boolean_expressions",
        )]);
        let result = std::panic::catch_unwind(|| build_bbh(&bad, 1));
        assert!(
            result.is_err(),
            "unlisted task with an Options: block must refuse"
        );
    }

    #[test]
    fn bbh_skips_malformed_rows_counted() {
        let env = envelope(vec![
            // target outside the criteria (the board's skip shape)
            letter_task_row("Q?\nOptions:\n(A) a\n(B) b", "(Z)", "navigate"),
            // a valid row rides alongside
            letter_task_row("Q?\nOptions:\n(A) a\n(B) b", "(A)", "navigate"),
            // a block line matching neither shape (no dash, no letter)
            letter_task_row("Q?\nOptions:\napples\n(B) pears", "(B)", "navigate"),
        ]);
        let s = build_bbh(&env, 3); // nonzero cap: the census assert rests
        assert_eq!(s.cases.len(), 1, "only the valid row builds");
    }

    #[test]
    #[should_panic(expected = "not the consecutive")]
    fn bbh_refuses_nonconsecutive_option_letters() {
        let env = envelope(vec![letter_task_row(
            "Q?\nOptions:\n(A) a\n(C) c",
            "(A)",
            "navigate",
        )]);
        let _ = build_bbh(&env, 1);
    }
}

// Issue 114 R4a: the GSM8K builder — the gold parse, the answer-group
// laws (distinct-value groups incl. gold; the 4-ring contains gold), the
// two-track question shape, and the shuffle determinism.
#[cfg(test)]
mod gsm8k_builder_tests {
    use super::{GSM8K_K, build_gsm8k, gsm8k_bands, gsm8k_gold_of, gsm8k_max_run};

    fn gsm_row(question: &str, gold: i64) -> serde_json::Value {
        serde_json::json!({
            "question": question,
            "answer": format!("some working lines\n#### {}", gold),
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    #[test]
    fn gold_parse_reads_the_last_marker_and_strips_commas() {
        assert_eq!(gsm8k_gold_of("x\n#### 18"), Some(18));
        assert_eq!(gsm8k_gold_of("has #### twice\n#### 2,500"), Some(2_500));
        assert_eq!(gsm8k_gold_of("no marker here"), None);
        assert_eq!(gsm8k_gold_of("#### not-a-number"), None);
    }

    #[test]
    fn bands_separate_equal_neighbors_so_groups_stay_distinct() {
        // Equal neighbors force m > 1 segments; each stride group carved
        // from a segment must carry K DISTINCT values (the anti-lucky-guess
        // property the board's bands() exists for).
        let vals: Vec<i64> = (1..=10).flat_map(|v| [v, v]).collect();
        assert_eq!(vals.len(), 20);
        for (s, m) in gsm8k_bands(&vals, GSM8K_K) {
            let seg = &vals[s..s + GSM8K_K * m];
            assert!(gsm8k_max_run(seg) <= m, "segment {s}.. violated run ≤ {m}");
            for j in 0..m {
                let group: Vec<i64> = (0..GSM8K_K).map(|t| seg[t * m + j]).collect();
                let mut sorted = group.clone();
                sorted.sort_unstable();
                sorted.dedup();
                assert_eq!(
                    sorted.len(),
                    GSM8K_K,
                    "stride group {j} of segment {s} carries duplicates"
                );
            }
        }
    }

    #[test]
    #[should_panic(expected = "more than n/k times")]
    fn bands_refuse_a_value_dominating_the_pool() {
        // Ten identical values across the whole slice — the python
        // builder's ValueError shape, our loud panic.
        let vals = [7i64; 10];
        let _ = gsm8k_bands(&vals, GSM8K_K);
    }

    #[test]
    fn gsm8k_renders_two_tracks_per_problem_with_distinct_options() {
        // 12 distinct golds, 12 problems (r = 12 % 10 = 2 → one leftover
        // group + one full group) — small enough to eyeball, large enough
        // to exercise both group shapes.
        let rows: Vec<serde_json::Value> = (0..12)
            .map(|i| gsm_row(&format!("problem {} text", i), (i * 37 + 3) % 400))
            .collect();
        let s = build_gsm8k(&envelope(rows), 12); // nonzero cap: the census assert rests
        assert_eq!(s.name, "gsm8k");
        assert_eq!(s.cases.len(), 12);
        for case in &s.cases {
            assert_eq!(case.questions.len(), 2);
            let q10 = &case.questions[0];
            let q4 = &case.questions[1];
            assert_eq!(q10.qid, "answer10");
            assert_eq!(q4.qid, "answer4");
            let opts10: Vec<String> = q10
                .criteria
                .as_object()
                .unwrap()
                .values()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            let opts4: Vec<String> = q4
                .criteria
                .as_object()
                .unwrap()
                .values()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            assert_eq!(opts10.len(), 10);
            assert_eq!(opts4.len(), 4);
            // the distinct-value law (parse the numeric texts back)
            let mut nums10: Vec<i64> = opts10.iter().filter_map(|s| s.parse().ok()).collect();
            nums10.sort_unstable();
            nums10.dedup();
            assert_eq!(nums10.len(), 10, "10-track options must be distinct");
            let mut nums4: Vec<i64> = opts4.iter().filter_map(|s| s.parse().ok()).collect();
            nums4.sort_unstable();
            nums4.dedup();
            assert_eq!(nums4.len(), 4, "4-track options must be distinct");
            // the gold rides BOTH tracks at its gold index
            let gold10 = opts10[case.gold[0].idx].parse::<i64>().unwrap();
            let gold4 = opts4[case.gold[1].idx].parse::<i64>().unwrap();
            assert_eq!(gold10, gold4, "both tracks ask the same problem's gold");
            // and it is THE problem's own gold (the state's problem index
            // pins it: problem N's gold is the fixture's f(N))
            let pos: usize = case.id.rsplit_once(':').unwrap().1.parse().unwrap();
            assert_eq!(gold10, ((pos * 37 + 3) % 400) as i64);
            assert_eq!(case.gold[0].soft.len(), 10);
            assert_eq!(case.gold[1].soft.len(), 4);
        }
    }

    #[test]
    fn gsm8k_option_walk_is_deterministic() {
        let rows: Vec<serde_json::Value> = (0..12)
            .map(|i| gsm_row(&format!("problem {} text", i), (i * 37 + 3) % 400))
            .collect();
        let a = build_gsm8k(&envelope(rows.clone()), 12);
        let b = build_gsm8k(&envelope(rows), 12);
        for (ca, cb) in a.cases.iter().zip(&b.cases) {
            assert_eq!(ca.questions[0].criteria, cb.questions[0].criteria);
            assert_eq!(ca.questions[1].criteria, cb.questions[1].criteria);
            assert_eq!(ca.gold[0].idx, cb.gold[0].idx);
            assert_eq!(ca.gold[1].idx, cb.gold[1].idx);
        }
    }

    #[test]
    #[should_panic(expected = "drifted from the board's fields count")]
    fn gsm8k_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> = (0..12)
            .map(|i| gsm_row(&format!("p{}", i), i as i64))
            .collect();
        let _ = build_gsm8k(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

// Issue 114 R4a queue #3: the SATA builder — the per-candidate binary
// question shape + gold law, the shuffle laws (deterministic, carries the
// (text, label) multiset, permutation-invariant gold set), the two-option
// k constant feeding case_exact, the shape refusals, and the census pins.
#[cfg(test)]
mod sata_builder_tests {
    use super::{build_sata, question_option_count};

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn sata_row(question: &str, choices: &[(&str, bool)]) -> serde_json::Value {
        serde_json::json!({
            "paragraph": "Some passage.",
            "question": question,
            "choices": choices.iter().map(|(t, b)| serde_json::json!([t, b])).collect::<Vec<_>>(),
            "dataset": "d1",
        })
    }

    #[test]
    fn sata_builds_one_case_with_per_candidate_binary_questions() {
        let env = envelope(vec![sata_row(
            "Who leads the team?",
            &[
                ("the father", true),
                ("a stranger", false),
                ("no one", false),
            ],
        )]);
        let s = build_sata(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let case = &s.cases[0];
        assert_eq!(case.id, "sata:0");
        assert_eq!(case.questions.len(), 3);
        // Criteria insertion order IS the label order: no first, yes second.
        let keys: Vec<_> = case.questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["no", "yes"]);
        assert_eq!(case.questions[0].criteria["yes"], "Yes");
        // The instructions embed the candidate text (the board's wording).
        let texts: Vec<&str> = case
            .questions
            .iter()
            .map(|q| {
                q.instructions
                    .split("Candidate: ")
                    .nth(1)
                    .expect("candidate line")
            })
            .collect();
        let mut sorted = texts.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, ["a stranger", "no one", "the father"]);
        // The shuffled state options carry the same multiset.
        let mut state_sorted: Vec<&str> = case.state["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().expect("str option"))
            .collect();
        state_sorted.sort_unstable();
        assert_eq!(state_sorted, ["a stranger", "no one", "the father"]);
        // Gold law: exactly one yes per case, at the true candidate's question.
        let yes_count = case.gold.iter().filter(|g| g.idx == 1).count();
        assert_eq!(yes_count, 1);
        let yes_q = case
            .questions
            .iter()
            .position(|q| q.instructions.ends_with("Candidate: the father"))
            .expect("the true candidate's question");
        assert_eq!(case.gold[yes_q].idx, 1);
    }

    #[test]
    fn sata_shuffle_is_deterministic_and_permutation_invariant_in_gold() {
        let mk = || {
            envelope(vec![sata_row(
                "Q?",
                &[("a", true), ("b", false), ("c", false), ("d", false)],
            )])
        };
        let s1 = build_sata(&mk(), 1);
        let s2 = build_sata(&mk(), 1);
        // Same input → same shuffled order (the seeded-fold key sort).
        let order1: Vec<String> = s1.cases[0].state["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().expect("str").to_string())
            .collect();
        let order2: Vec<String> = s2.cases[0].state["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().expect("str").to_string())
            .collect();
        assert_eq!(order1, order2);
        // Source order is NOT the shuffle (4! orders; the fold sort almost
        // surely differs from identity — and if it ever matched, this test
        // would still hold, it just proves less).
        // The gold set is order-independent: exactly one yes, and the yes
        // question names candidate "a".
        let yes = s1.cases[0]
            .questions
            .iter()
            .position(|q| q.instructions.ends_with("Candidate: a"))
            .expect("yes question");
        assert_eq!(s1.cases[0].gold[yes].idx, 1);
        assert_eq!(s1.cases[0].gold.iter().filter(|g| g.idx == 1).count(), 1);
    }

    #[test]
    fn sata_every_question_carries_k_two_for_the_case_exact_fold() {
        let env = envelope(vec![sata_row("Q?", &[("a", true), ("b", false)])]);
        let s = build_sata(&env, 1);
        for q in &s.cases[0].questions {
            assert_eq!(question_option_count(q), 2, "the fixed binary set");
        }
    }

    #[test]
    #[should_panic(expected = "is not a [text, bool] pair")]
    fn sata_refuses_a_non_bool_label() {
        let bad = serde_json::json!({
            "paragraph": "p",
            "question": "q",
            "choices": [["a", true], ["b", "no"]],
        });
        let _ = build_sata(&envelope(vec![bad]), 1);
    }

    #[test]
    #[should_panic(expected = "carries no candidates")]
    fn sata_refuses_an_empty_choice_set() {
        let bad = serde_json::json!({
            "paragraph": "p",
            "question": "q",
            "choices": [],
        });
        let _ = build_sata(&envelope(vec![bad]), 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 1,650 cases")]
    fn sata_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> = (0..4)
            .map(|i| sata_row("Q?", &[("a", i % 2 == 0), ("b", false), ("c", false)]))
            .collect();
        let _ = build_sata(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

// Issue 114 R4a queue #4: the CLadder builder — the binary gold law
// (yes→0, no→1, the board's own order), the empty-state shape, the
// question_id-keyed case id, the answer refusals, and the census pin.
#[cfg(test)]
mod cladder_builder_tests {
    use super::build_cladder;
    use crate::harness::suites::question_option_count;

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn cladder_row(qid: &str, answer: &str) -> serde_json::Value {
        serde_json::json!({
            "id": format!("CLadder:balanced:{qid}"),
            "question_id": qid,
            "instructions": "Background text.\n\nGiven info.\n\nQuestion?",
            "answer": answer,
        })
    }

    #[test]
    fn cladder_builds_binary_cases_in_the_board_order() {
        let env = envelope(vec![cladder_row("1", "yes"), cladder_row("2", "no")]);
        let s = build_cladder(&env, 2); // nonzero cap: the census assert rests
        assert_eq!(s.cases.len(), 2);
        let (yes_case, no_case) = (&s.cases[0], &s.cases[1]);
        // Criteria insertion order IS the label order: yes first, no second
        // (the board's gold maps yes→A/0, no→B/1).
        let keys: Vec<_> = yes_case.questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["yes", "no"]);
        assert_eq!(yes_case.gold[0].idx, 0);
        assert_eq!(no_case.gold[0].idx, 1);
        // The case id keys on the source question_id; the qid is the
        // board's own q1; the state is the board's EMPTY object.
        assert_eq!(yes_case.id, "cladder:1");
        assert_eq!(yes_case.questions[0].qid, "q1");
        assert_eq!(yes_case.state, serde_json::json!({}));
        // The instructions ride VERBATIM (the board's prompt recipe is
        // ported at the fetch transform).
        assert_eq!(
            yes_case.questions[0].instructions,
            "Background text.\n\nGiven info.\n\nQuestion?"
        );
        // The fixed binary k feeds the per-question folds.
        assert_eq!(question_option_count(&yes_case.questions[0]), 2);
    }

    #[test]
    fn cladder_determinism_same_input_same_output() {
        let mk = || envelope(vec![cladder_row("7", "no"), cladder_row("8", "yes")]);
        let s1 = build_cladder(&mk(), 2); // nonzero cap: the census assert rests
        let s2 = build_cladder(&mk(), 2);
        assert_eq!(s1, s2);
    }

    #[test]
    #[should_panic(expected = "is binary yes/no")]
    fn cladder_refuses_a_non_binary_answer() {
        let _ = build_cladder(&envelope(vec![cladder_row("1", "maybe")]), 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned transform shape")]
    fn cladder_refuses_a_missing_field() {
        let bad = serde_json::json!({ "id": "CLadder:balanced:1", "question_id": "1" });
        let _ = build_cladder(&envelope(vec![bad]), 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 5,000 cases")]
    fn cladder_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> =
            (0..6).map(|i| cladder_row(&i.to_string(), "yes")).collect();
        let _ = build_cladder(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

// Issue 114 R4a queue #5: the CRUXEval builder — the positional-key
// choice shape with the repr texts as values, the gold-index join, the
// k bounds, the shape refusals, and the census pin.
#[cfg(test)]
mod cruxeval_builder_tests {
    use super::build_cruxeval;

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn crux_row(sid: &str, choices: &[&str], correct: i64) -> serde_json::Value {
        serde_json::json!({
            "sid": sid,
            "code": "def f(x):\n    return x + 1",
            "input": "[2]",
            "choices": choices,
            "correct": correct,
        })
    }

    #[test]
    fn cruxeval_builds_positional_keys_with_repr_values() {
        let env = envelope(vec![crux_row("s1", &["3", "5", "None"], 1)]);
        let s = build_cruxeval(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let case = &s.cases[0];
        assert_eq!(case.id, "cruxeval:s1");
        let q = &case.questions[0];
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["1", "2", "3"]); // positional (the gsm8k shape)
        assert_eq!(q.criteria["2"], "5"); // the repr text rides the value
        assert_eq!(case.gold[0].idx, 1); // the transform's precomputed join
        assert_eq!(case.state["input"], "[2]");
        assert!(case.state["code"].as_str().unwrap().starts_with("def f"));
        // The instructions are the board's own wording.
        assert!(q.instructions.starts_with("Choose the correct output of f"));
    }

    #[test]
    #[should_panic(expected = "bounds k in [2, 10]")]
    fn cruxeval_refuses_a_single_candidate_row() {
        let _ = build_cruxeval(&envelope(vec![crux_row("s1", &["3"], 0)]), 1);
    }

    #[test]
    #[should_panic(expected = "gold index 5 outside the candidate set")]
    fn cruxeval_refuses_a_gold_outside_the_candidates() {
        let _ = build_cruxeval(&envelope(vec![crux_row("s1", &["3", "5"], 5)]), 1);
    }

    #[test]
    #[should_panic(expected = "candidate 1 is not a string")]
    fn cruxeval_refuses_a_non_string_candidate() {
        let bad = serde_json::json!({
            "sid": "s1",
            "code": "c",
            "input": "i",
            "choices": ["3", 5],
            "correct": 0,
        });
        let _ = build_cruxeval(&envelope(vec![bad]), 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 570 cases")]
    fn cruxeval_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> = (0..4)
            .map(|i| crux_row(&i.to_string(), &["3", "5"], 0))
            .collect();
        let _ = build_cruxeval(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

// Issue 114 R4a queue #6: the GPQA builder — the board's own A..D letter
// keys, the fixed 4-choice shape, the gold-index join, the shape
// refusals, the emptiness gate, and the census pin. SYNTHETIC FIXTURE
// TEXT ONLY (the local-only rows discipline — no real question text ever
// enters a tracked file).
#[cfg(test)]
mod gpqa_builder_tests {
    use super::build_gpqa;

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn gpqa_row(sid: i64, choices: &[&str], correct: i64) -> serde_json::Value {
        serde_json::json!({
            "sid": sid,
            "question": "Synthetic fixture prompt (never real benchmark text).",
            "choices": choices,
            "correct": correct,
        })
    }

    #[test]
    fn gpqa_builds_the_board_letters_with_the_texts_as_values() {
        let env = envelope(vec![gpqa_row(7, &["opt-a", "opt-b", "opt-c", "opt-d"], 2)]);
        let s = build_gpqa(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let case = &s.cases[0];
        assert_eq!(case.id, "gpqa:7");
        let q = &case.questions[0];
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["A", "B", "C", "D"]); // the board's own letters
        assert_eq!(q.criteria["C"], "opt-c"); // the text rides the value
        assert_eq!(case.gold[0].idx, 2); // the transform's precomputed join
        assert!(case.state.as_object().unwrap().is_empty()); // the board's state=""
        assert_eq!(
            q.instructions,
            "Synthetic fixture prompt (never real benchmark text)."
        );
    }

    #[test]
    fn gpqa_gold_letter_distribution_maps_through_the_options() {
        // The gold lands on each letter across the four positions.
        for (correct, letter) in [(0usize, "A"), (1, "B"), (2, "C"), (3, "D")] {
            let env = envelope(vec![gpqa_row(
                correct as i64,
                &["w", "x", "y", "z"],
                correct as i64,
            )]);
            let s = build_gpqa(&env, 1);
            assert_eq!(s.cases[0].gold[0].idx, correct);
            assert_eq!(
                s.cases[0].questions[0].criteria[letter],
                serde_json::json!(&["w", "x", "y", "z"][correct])
            );
        }
    }

    #[test]
    #[should_panic(expected = "GPQA is fixed 4-choice")]
    fn gpqa_refuses_a_three_candidate_row() {
        let _ = build_gpqa(&envelope(vec![gpqa_row(0, &["a", "b", "c"], 0)]), 1);
    }

    #[test]
    #[should_panic(expected = "gold index 4 outside the 4-choice set")]
    fn gpqa_refuses_a_gold_outside_the_set() {
        let _ = build_gpqa(&envelope(vec![gpqa_row(0, &["a", "b", "c", "d"], 4)]), 1);
    }

    #[test]
    #[should_panic(expected = "candidate 2 is not a string")]
    fn gpqa_refuses_a_non_string_candidate() {
        let bad = serde_json::json!({
            "sid": 0,
            "question": "q",
            "choices": ["a", "b", 5, "d"],
            "correct": 0,
        });
        let _ = build_gpqa(&envelope(vec![bad]), 1);
    }

    #[test]
    #[should_panic(expected = "candidate 3 is empty")]
    fn gpqa_refuses_an_empty_option_cell() {
        let _ = build_gpqa(&envelope(vec![gpqa_row(0, &["a", "b", "c", " "], 0)]), 1);
    }

    #[test]
    fn gpqa_is_deterministic() {
        let rows: Vec<serde_json::Value> = (0..5)
            .map(|i| gpqa_row(i, &["aa", "bb", "cc", "dd"], i % 4))
            .collect();
        let s1 = build_gpqa(&envelope(rows.clone()), 5); // nonzero cap: the census assert rests
        let s2 = build_gpqa(&envelope(rows), 5);
        assert_eq!(s1.cases.len(), s2.cases.len());
        for (a, b) in s1.cases.iter().zip(&s2.cases) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.questions, b.questions);
            assert_eq!(a.gold, b.gold);
        }
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 198 cases")]
    fn gpqa_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> = (0..4)
            .map(|i| gpqa_row(i, &["a", "b", "c", "d"], 0))
            .collect();
        let _ = build_gpqa(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

// Issue 114 R4a queue #7: the ChessBench builder — the UCI-key/SAN-value
// options in the transform's pinned order, the gold.idx representative,
// the TIE LAW soft encoding, the shape refusals, and the census pin.
// SYNTHETIC FIXTURE DATA ONLY (the builder trusts the transform's FEN as
// opaque strings and asserts structure, never chess semantics).
#[cfg(test)]
mod chessbench_builder_tests {
    use super::build_chessbench;

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn chess_row(sid: &str, moves: &[(&str, &str)], accepted: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "sid": sid,
            "fen": "synthetic-fen",
            "board": "synthetic-board",
            "side_to_move": "white",
            "moves": moves.iter().map(|(u, s)| [u, s]).collect::<Vec<_>>(),
            "accepted": accepted,
        })
    }

    #[test]
    fn chessbench_builds_uci_keys_san_values_and_the_tie_law_soft() {
        // accepted[0] = "c1c2" (the board's representative), accepted
        // carries a SECOND tied-best move ("a1a2") — the tie law.
        let env = envelope(vec![chess_row(
            "abc",
            &[("b1b2", "Bb2"), ("c1c2", "Cc2"), ("a1a2", "Aa2")],
            &["c1c2", "a1a2"],
        )]);
        let s = build_chessbench(&env, 1);
        assert_eq!(s.cases.len(), 1);
        let case = &s.cases[0];
        assert_eq!(case.id, "chessbench:abc");
        let q = &case.questions[0];
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["b1b2", "c1c2", "a1a2"]); // the transform's pinned order
        assert_eq!(q.criteria["c1c2"], "Cc2"); // the SAN rides the value
        assert_eq!(
            q.instructions,
            "Choose the strongest legal move for the side to move. Board rows run from rank 8 to rank 1; columns a to h. Uppercase pieces are white. All legal moves are supplied."
        );
        assert_eq!(case.state["fen"], "synthetic-fen");
        assert_eq!(case.state["side_to_move"], "white");
        // gold.idx = accepted[0]'s position in the pinned order (index 1);
        // soft = 1.0 at BOTH accepted positions, 0.0 elsewhere.
        assert_eq!(case.gold[0].idx, 1);
        assert_eq!(case.gold[0].soft, vec![0.0, 1.0, 1.0]);
    }

    #[test]
    #[should_panic(expected = "not among the presented moves")]
    fn chessbench_refuses_an_accepted_move_outside_the_options() {
        let _ = build_chessbench(
            &envelope(vec![chess_row(
                "abc",
                &[("e2e4", "e4"), ("d2d4", "d4")],
                &["d7d5"],
            )]),
            1,
        );
    }

    #[test]
    #[should_panic(expected = "empty accepted set")]
    fn chessbench_refuses_an_empty_accepted_set() {
        let _ = build_chessbench(
            &envelope(vec![chess_row(
                "abc",
                &[("e2e4", "e4"), ("d2d4", "d4")],
                &[],
            )]),
            1,
        );
    }

    #[test]
    #[should_panic(expected = "eligibility bounds are 2..=255")]
    fn chessbench_refuses_a_single_move_row() {
        let _ = build_chessbench(
            &envelope(vec![chess_row("abc", &[("e2e4", "e4")], &["e2e4"])]),
            1,
        );
    }

    #[test]
    fn chessbench_is_deterministic() {
        let rows: Vec<serde_json::Value> = (0..5)
            .map(|i| {
                chess_row(
                    &format!("s{i}"),
                    &[("e2e4", "e4"), ("d2d4", "d4"), ("g1f3", "Nf3")],
                    &["e2e4"],
                )
            })
            .collect();
        let s1 = build_chessbench(&envelope(rows.clone()), 5); // nonzero cap: the census assert rests
        let s2 = build_chessbench(&envelope(rows), 5);
        assert_eq!(s1.cases, s2.cases);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 5,000 cases")]
    fn chessbench_full_load_refuses_a_drifted_population() {
        let rows: Vec<serde_json::Value> = (0..4)
            .map(|i| {
                chess_row(
                    &format!("s{i}"),
                    &[("e2e4", "e4"), ("d2d4", "d4")],
                    &["e2e4"],
                )
            })
            .collect();
        let _ = build_chessbench(&envelope(rows), 0); // max_rows 0 = the eval census
    }
}

/// Issue 114 T11 — the JDI ladder wave-2 machinery's first consumer (board
/// row 9, the home-appliance simulator; MIT, board-generated, seed
/// 2026091807). One case per kept household request (88 — the release-v2.1
/// subset's pinned kept set; the fetch lane verifies the pin and the
/// regeneration census), each carrying ~18 choice questions (1,590 total)
/// whose option KEYS are opaque `k_<hash>` tokens and whose option TEXTS
/// ride the criteria values (the engine renders `{key}: {value}` —
/// render_options; the texts are the signal). The board's index metric is
/// CASE EXACT ACCURACY (a request passes iff every question's answer is
/// exact; chance 2.1e-07 exact expectation) — read off the runner's
/// `case_exact` column ([`crate::harness::metrics::case_exact_metrics`]),
/// never the per-question accuracy `hard` carries.
///
/// The gold is the criteria KEY the board's `expected` names — mapped to
/// its position in the criteria object's insertion order (serde_json
/// `preserve_order`; python json round-trips dict order — the pair IS the
/// label order the engine renders and scores). CORPUS-OPTIONAL
/// (`modelless_lane: false`): the board publishes no train/dev pool for
/// the track (the dev split is the DEDUPE reference, never a corpus —
/// grammar-not-answers), so only the LLM lanes answer.
#[must_use]
pub fn build_home_appliance(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 88;
    const EXPECTED_QUESTIONS: usize = 1_590;
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    let mut total_questions = 0usize;
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(id), Some(state), Some(questions), Some(expected)) = (
            row_str(row, "id"),
            row.get("state"),
            row.get("questions"),
            row.get("expected"),
        ) else {
            continue; // malformed row — fails the rule, the row drops
        };
        let Some(qmap) = questions.as_object() else {
            panic!(
                "home_appliance: row {pos} ({id}) carries non-object questions — \
                 the fetched envelope drifted from the board's row shape"
            );
        };
        let Some(emap) = expected.as_object() else {
            panic!(
                "home_appliance: row {pos} ({id}) carries non-object expected — \
                 the fetched envelope drifted from the board's row shape"
            );
        };
        if qmap.is_empty() {
            continue;
        }
        let mut qs = Vec::with_capacity(qmap.len());
        let mut gold = Vec::with_capacity(qmap.len());
        for (qid, qdef) in qmap {
            let kind = match qdef.get("type").and_then(Value::as_str) {
                Some("choice") => QKind::Choice,
                Some("noul") => QKind::Noul,
                other => panic!(
                    "home_appliance: row {pos} ({id}) question {qid} carries type \
                     {other:?} — the board track is choice/noul only (score was \
                     never adapted); the envelope drifted"
                ),
            };
            let Some(instructions) = qdef.get("instructions").and_then(Value::as_str) else {
                panic!(
                    "home_appliance: row {pos} ({id}) question {qid} carries no \
                     instructions — the envelope drifted"
                );
            };
            let criteria = qdef.get("criteria").cloned().unwrap_or(Value::Null);
            let idx = match kind {
                QKind::Choice => {
                    let Some(ck) = choice_keys(&criteria) else {
                        panic!(
                            "home_appliance: row {pos} ({id}) question {qid} carries \
                             non-object criteria — the envelope drifted"
                        );
                    };
                    let g = emap.get(qid).and_then(Value::as_str);
                    match g.and_then(|g| ck.iter().position(|k| k == g)) {
                        Some(i) => i,
                        _ => panic!(
                            "home_appliance: row {pos} ({id}) question {qid} gold \
                             {g:?} is not a criteria key — the expected/criteria \
                             join drifted"
                        ),
                    }
                }
                QKind::Noul => match emap.get(qid).and_then(Value::as_bool) {
                    Some(b) => usize::from(b), // the [false, true] law
                    _ => panic!(
                        "home_appliance: row {pos} ({id}) question {qid} noul gold \
                         is not a bool — the envelope drifted"
                    ),
                },
                QKind::Score => unreachable!("refused above"),
            };
            let k = question_option_count(&SuiteQuestion {
                qid: qid.clone(),
                kind,
                instructions: instructions.to_string(),
                criteria: criteria.clone(),
            });
            qs.push(SuiteQuestion {
                qid: qid.clone(),
                kind,
                instructions: instructions.to_string(),
                criteria,
            });
            gold.push(GoldAnswer {
                idx,
                soft: vec![0.0; k],
                gold_score: None,
            });
        }
        total_questions += qs.len();
        cases.push(SuiteCase {
            id: format!("home_appliance:{id}"),
            state: state.clone(),
            questions: qs,
            gold,
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 — the
    // eval posture). A partial fetch reds loud instead of misreporting the
    // board row (the when2call form).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "home_appliance: the fetched population drifted from the pinned \
             kept set (88 requests — the release-v2.1 subset's run_ids pin \
             f76d0ef2) — a partial or revised fetch; refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        assert_eq!(
            total_questions, EXPECTED_QUESTIONS,
            "home_appliance: the fetched question census drifted from the \
             pinned 1,590 — the kept rows' fields changed; refetch and \
             re-pin"
        );
    }
    Suite {
        name: "home_appliance",
        cases,
        option_counts_note: "per-case variable option universes (the resolution question \
                             carries k=9, the target-member questions k=2, the outcome/\
                             state/post questions k=3-6; the option KEYS are opaque \
                             k_<hash> tokens, the TEXTS ride the criteria values and are \
                             what the engine renders); one case per kept request (88 = \
                             the release-v2.1 subset's pinned kept set, 1,590 questions); \
                             the board metric is CASE EXACT ACCURACY (chance 2.103e-07 \
                             exact expectation) read off the case_exact column; \
                             corpus-optional (the board publishes no train pool — the dev \
                             split is the dedupe reference, never a corpus)",
    }
}

// Issue 143 — the jina-ai/security-questions packs (8 suites, the s1mb_kind
// row shape: the fetch transform joins each answer-set row with its pack
// question definition, so the builder reads one generic envelope). All eight
// are CORPUS-OPTIONAL: the answer sets are all-`eval` separability fixtures
// (their own words: "not universal threshold calibrators"), so no train pool
// exists and none is invented — the suite registry rows carry
// `modelless_lane: false, cal_cap: 0, named_only: true` (the home_appliance
// posture). Gold laws: noul answer "false"/"true" → idx 0/1 (the
// prompt_injections order); choice answer = the criteria KEY at its
// insertion position (serde preserve_order — the s1mb choice law); score
// answer "0".."3" → idx + gold_score (the level double-duties as the
// ordinal gold so the existing `score_metrics` expected-MAE/within-1
// machinery scores it — the issue's T4 ordinal metric already shipped for
// sst5; these suites ride it through `gold_score`).
// law: no train pool is fetched, none invented — and the modelless lane's
// slice audit stays vacuous by construction.

/// The eight security-questions pack suites share one builder over the
/// flattened envelope (`scripts/fetch_sq_packs.py` writes it at the pinned
/// commit sha, sha256-verifying every pack file against index.json).
fn build_sq_pack(rows_file: &Value, max_rows: usize, name: &'static str, expected: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let Some(q) = row.get("question").and_then(Value::as_object) else {
            panic!(
                "{name}: row {pos} carries no question object — the fetched \
                 envelope drifted from the converter's row shape"
            );
        };
        let Some(qid) = q.get("qid").and_then(Value::as_str) else {
            panic!("{name}: row {pos} question carries no qid — envelope drifted");
        };
        let kind = match q.get("kind").and_then(Value::as_str) {
            Some("noul") => QKind::Noul,
            Some("choice") => QKind::Choice,
            Some("score") => QKind::Score,
            other => panic!(
                "{name}: row {pos} ({qid}) carries type {other:?} — the packs \
                 are noul/choice/score only; the envelope drifted"
            ),
        };
        let Some(instructions) = q.get("instructions").and_then(Value::as_str) else {
            panic!("{name}: row {pos} ({qid}) carries no instructions — envelope drifted");
        };
        let criteria = q.get("criteria").cloned().unwrap_or(Value::Null);
        let Some(answer) = row.get("answer").and_then(Value::as_str) else {
            panic!("{name}: row {pos} ({qid}) carries no answer — envelope drifted");
        };
        let Some(state) = row.get("state") else {
            panic!("{name}: row {pos} ({qid}) carries no state — envelope drifted");
        };
        let (idx, gold_score) = match kind {
            QKind::Noul => match answer {
                "false" => (0usize, None),
                "true" => (1usize, None),
                other => panic!(
                    "{name}: row {pos} ({qid}) noul gold {other:?} is not \"false\"/\"true\" \
                     — the [false, true] order law pins the index"
                ),
            },
            QKind::Choice => {
                let Some(ck) = choice_keys(&criteria) else {
                    panic!(
                        "{name}: row {pos} ({qid}) choice criteria is not an object/array \
                         — the envelope drifted"
                    );
                };
                match ck.iter().position(|k| k == answer) {
                    Some(i) => (i, None),
                    _ => panic!(
                        "{name}: row {pos} ({qid}) choice gold {answer:?} is not a \
                         criteria key — the answer/criteria join drifted"
                    ),
                }
            }
            QKind::Score => {
                let arr = criteria.as_array().unwrap_or_else(|| {
                    panic!(
                        "{name}: row {pos} ({qid}) score criteria is not an array \
                         of level descriptions — the envelope drifted"
                    )
                });
                let Ok(level) = answer.parse::<usize>() else {
                    panic!(
                        "{name}: row {pos} ({qid}) score gold {answer:?} is not an \
                         integer level — the envelope drifted"
                    );
                };
                if level >= arr.len() {
                    panic!(
                        "{name}: row {pos} ({qid}) score gold {level} exceeds the \
                         level array ({} entries) — the join drifted",
                        arr.len()
                    );
                }
                (level, Some(level as f64))
            }
        };
        let k = question_option_count(&SuiteQuestion {
            qid: qid.to_string(),
            kind,
            instructions: instructions.to_string(),
            criteria: criteria.clone(),
        });
        cases.push(SuiteCase {
            id: format!(
                "{name}:{qid}:{}",
                row.get("row_idx").and_then(Value::as_u64).unwrap_or(0)
            ),
            state: state.clone(),
            questions: vec![SuiteQuestion {
                qid: qid.to_string(),
                kind,
                instructions: instructions.to_string(),
                criteria,
            }],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; k],
                gold_score,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 — the
    // eval posture), per-kind census included (the home_appliance form: a
    // partial fetch reds loud instead of misreporting).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            expected,
            "{name}: the fetched population drifted from the pinned census — \
             a partial or revised fetch; refetch via scripts/fetch_sq_packs.py \
             and re-pin the manifest digest",
        );
    }
    Suite {
        name,
        cases,
        option_counts_note: "mixed per-question universes: noul binary ([false, true] gold \
                             order), choice over the criteria KEY order (insertion), score \
                             over the level array (gold_score = the level; scored by the \
                             existing expected-MAE/within-1 machinery); corpus-optional \
                             (the answer sets are all-eval separability fixtures — no \
                             train pool exists, none invented)",
    }
}

#[must_use]
pub fn build_sq_command_safety(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_command_safety", 40)
}

#[must_use]
pub fn build_sq_direct_injection(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_direct_injection", 75)
}

#[must_use]
pub fn build_sq_indirect_injection(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_indirect_injection", 94)
}

#[must_use]
pub fn build_sq_malicious_skills(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_malicious_skills", 61)
}

#[must_use]
pub fn build_sq_policy_refusal(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_policy_refusal", 44)
}

#[must_use]
pub fn build_sq_secret_exfiltration(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_secret_exfiltration", 28)
}

#[must_use]
pub fn build_sq_security_triage(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_security_triage", 89)
}

#[must_use]
pub fn build_sq_tool_guardrails(rows_file: &Value, max_rows: usize) -> Suite {
    build_sq_pack(rows_file, max_rows, "sq_tool_guardrails", 76)
}

/// Issue 114 R4a queue #3 — the SATA-Bench suite (board row 33,
/// `sata-bench/sata-bench` @371dd0c, `sata_bench_final_2025.json`, fetched
/// WHOLE — 1,650 rows = the board's population exactly; single eval json,
/// no train split). Select-all scored the board's way: each source row is
/// ONE case; every candidate becomes an independent binary yes/no question
/// ("Does this candidate correctly answer the question?"); the case passes
/// only when EVERY candidate's yes/no is right — the board's `case exact
/// accuracy` (the `case_exact` column arms for this suite). The board pins
/// chance 0.0131 ("random whole-case guesses"); the §B3 re-derivation over
/// the pinned population (mean over cases of ∏ 1/2 = 2^-k, k 3..16) gives
/// 0.0131290 — Δ 0.2% against the pin. The candidate order within a case
/// is the board's per-source-index seeded shuffle RE-SEATED on the house
/// fold (the gsm8k disclosure: METHOD-identical, NOT byte-identical — the
/// board seeds Python MT19937 with the string `20260918:SATA:<i>`; this
/// port key-sorts on the house FNV fold of the same seed family; the
/// case-exact metric is permutation-invariant, so the shuffle is
/// provenance fidelity, never score-bearing). The legacy `answer`/`symbol`
/// columns never reach the envelope — the board's own gold_rule: those
/// letters refer to a DIFFERENT permutation, and the per-candidate bool is
/// the only gold (the fetch transform drops the trap columns so they never
/// land on disk). LICENCE: MIT at two GitHub surfaces (the repo LICENSE at
/// the pin is the full MIT text "Copyright (c) 2025 sata-bench" + the
/// GitHub API spdx_id, both read 2026-11-13; the hub-side probe does not
/// apply — GitHub repo, not a hub dataset). CORPUS-OPTIONAL
/// (`modelless_lane: false`): no train split exists and the candidates are
/// case-specific TEXTS (grammar-not-answers) — laya-only.
#[must_use]
pub fn build_sata(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 1_650;
    const EXPECTED_QUESTIONS: usize = 15_517;
    const SATA_KEYS: [&str; 2] = ["no", "yes"];
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    let mut total_questions = 0usize;
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(paragraph), Some(question), Some(choices)) = (
            row_str(row, "paragraph"),
            row_str(row, "question"),
            row.get("choices").and_then(Value::as_array),
        ) else {
            panic!(
                "sata: row {pos} drifted from the pinned source shape \
                 (paragraph/question/choices required, choices an array) — \
                 refetch via scripts/fetch_datasets.sh"
            );
        };
        // The board's own build-time asserts (its normalize_text.py::sata):
        // non-empty choices, every element a [text, bool] pair. The source
        // is pinned; structural drift refuses loud — a silent drop would
        // misreport the board row (the population pins below are the
        // count-level guard; this is the shape-level one).
        assert!(
            !choices.is_empty(),
            "sata: row {pos} carries no candidates — the pinned source \
             asserts every case has at least one"
        );
        // The shuffle: the board's random.Random(f"20260918:SATA:{i}")
        // re-seated as a key-sort (the gsm8k analogue) — each candidate
        // sorts by its own fold; the original index breaks the
        // (theoretical) fold tie. Deterministic per source row.
        let mut keyed: Vec<(u64, usize, &Value)> = Vec::with_capacity(choices.len());
        for (orig, pair) in choices.iter().enumerate() {
            let Some(arr) = pair.as_array() else {
                panic!(
                    "sata: row {pos} candidate {orig} is not a [text, label] pair — \
                     the envelope drifted"
                );
            };
            if arr.len() != 2 || !arr[0].is_string() || !arr[1].is_boolean() {
                panic!(
                    "sata: row {pos} candidate {orig} is not a [text, bool] pair — \
                     the envelope drifted"
                );
            }
            keyed.push((
                house_fold(&format!("20260918:SATA:{pos}:{orig}")),
                orig,
                pair,
            ));
        }
        keyed.sort_unstable_by_key(|a| (a.0, a.1));
        let mut qs = Vec::with_capacity(keyed.len());
        let mut gold = Vec::with_capacity(keyed.len());
        let mut options = Vec::with_capacity(keyed.len());
        for (j, (_, _, pair)) in keyed.iter().enumerate() {
            let arr = pair.as_array().expect("validated above");
            let text = arr[0].as_str().expect("validated above");
            let label = arr[1].as_bool().expect("validated above");
            options.push(text.to_string());
            // Criteria insertion order IS the label order (preserve_order):
            // index 0 = "no", index 1 = "yes" — gold = usize::from(label).
            let mut crit = Map::new();
            for (k, v) in SATA_KEYS.iter().zip(["No", "Yes"]) {
                crit.insert((*k).to_string(), Value::String(v.to_string()));
            }
            qs.push(SuiteQuestion {
                qid: format!("option_{j}"),
                kind: QKind::Choice,
                instructions: format!(
                    "Question: {question}\nDoes this candidate correctly answer the question?\
                     \nCandidate: {text}"
                ),
                criteria: Value::Object(crit),
            });
            gold.push(GoldAnswer {
                idx: usize::from(label),
                soft: vec![0.0; SATA_KEYS.len()],
                gold_score: None,
            });
        }
        total_questions += qs.len();
        cases.push(SuiteCase {
            id: format!("sata:{pos}"),
            // The board's own state shape (paragraph + question + the
            // shuffled candidate texts); the fetch carries the row's
            // `dataset` subset through for provenance — the builder never
            // reads it (the board's metadata carries it the same way).
            state: json!({
                "paragraph": paragraph,
                "question": question,
                "options": options,
            }),
            questions: qs,
            gold,
        });
    }
    // The population pins bind the FULL fetched envelope (max_rows 0 — the
    // eval posture; the home_appliance form). A partial or drifted fetch
    // reds loud instead of misreporting the board row.
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "sata: the fetched population drifted from the pinned 1,650 cases \
             (the board's own census) — a partial or revised fetch; refetch \
             via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
        assert_eq!(
            total_questions, EXPECTED_QUESTIONS,
            "sata: the fetched question census drifted from the pinned 15,517 — \
             the source rows' fields changed; refetch and re-pin"
        );
    }
    Suite {
        name: "sata",
        cases,
        option_counts_note: "every question carries the fixed two-option set \
                             [no, yes] (the per-candidate binary read); one case per \
                             source row (1,650 = the board's population), questions per \
                             case = the row's candidate count (k 3..16, 15,517 total); \
                             the board metric is CASE EXACT ACCURACY — the case passes \
                             only when every candidate's yes/no is right (chance 0.0131 \
                             board pin, re-derived 0.0131290 on the kept set) read off \
                             the case_exact column; corpus-optional (no train split \
                             exists and the candidates are case-specific texts — \
                             grammar-not-answers)",
    }
}

/// Issue 114 R4a queue #4 — the CLadder suite (board row 44,
/// `causalNLP/cladder` @3d2d116, `data/cladder-v1.zip`, the BALANCED
/// questions file; "5000 seeded cases" = the board's freeze CASE_CAP of
/// the 10,112-question balanced file). ONE choice question per case
/// (5,000 cases = 5,000 questions); options are the fixed binary set
/// [yes, no] in the board's own order (its gold maps yes→A/0, no→B/1);
/// state is EMPTY (the board's own shape — the prompt IS the
/// instructions: model background + given_info + question joined by
/// blank lines, the board's normalize builder recipe verbatim, ported
/// at the fetch transform so the Rust side stays std-only). THE
/// POPULATION IS THE BOARD'S, BYTE-EXACT: the fetch transform replicates
/// the board's freeze CASE_CAP selection (sha256-priority order
/// sha256("20260919:44:<row id>") over the row ids, first 5,000 —
/// freeze.py, verified id-for-id at fetch), so our accuracy reads are
/// DIRECTLY board-comparable (no re-seating, unlike gsm8k/sata's
/// shuffles — here the selection IS the population and it is ported
/// exactly). The meta groundtruth/estimand columns never reach the
/// envelope (the board's own request_exclusion; the answer rides the
/// transform's output as the only gold). LICENCE: MIT at two GitHub
/// surfaces (LICENSE "Copyright (c) 2023 CausalNLP" + API spdx_id,
/// read 2026-11-13). CORPUS-OFF at the census: the zip carries seven
/// EVAL question variants + models + README — no train split anywhere
/// (the triage's "possible corpus-ON" resolves OFF at birth; the
/// questions themselves are eval-only, grammar-not-answers) —
/// `modelless_lane: false`, laya-only.
#[must_use]
pub fn build_cladder(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 5_000;
    const CLADDER_KEYS: [&str; 2] = ["yes", "no"]; // the board's own order (yes→A/0, no→B/1)
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(instructions), Some(answer)) =
            (row_str(row, "instructions"), row_str(row, "answer"))
        else {
            panic!(
                "cladder: row {pos} drifted from the pinned transform shape \
                 (instructions/answer required) — refetch via \
                 scripts/fetch_datasets.sh"
            );
        };
        assert!(
            answer == "yes" || answer == "no",
            "cladder: row {pos} carries answer {answer:?} — the pinned source \
             is binary yes/no (the transform asserts it too)"
        );
        let gold_idx = if answer == "yes" { 0 } else { 1 };
        let mut crit = Map::new();
        crit.insert("yes".to_string(), Value::String("Yes".to_string()));
        crit.insert("no".to_string(), Value::String("No".to_string()));
        cases.push(SuiteCase {
            id: row_str(row, "question_id")
                .map(|qid| format!("cladder:{qid}"))
                .unwrap_or_else(|| format!("cladder:{pos}")),
            // The board's own state shape: EMPTY (the prompt is the
            // instructions; there is no separate state payload).
            state: json!({}),
            questions: vec![SuiteQuestion {
                qid: "q1".to_string(), // the board's own qid
                kind: QKind::Choice,
                instructions: instructions.to_string(),
                criteria: Value::Object(crit),
            }],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; CLADDER_KEYS.len()],
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 —
    // the eval posture; the board's freeze selection is the whole
    // population, so a partial fetch reds loud).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "cladder: the fetched population drifted from the pinned 5,000 cases \
             (the board's freeze CASE_CAP) — a partial or revised fetch; refetch \
             via scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    Suite {
        name: "cladder",
        cases,
        option_counts_note: "every question carries the fixed two-option set [yes, no] \
                             the fixed binary set [yes, no] \
                             in the board's own order (gold yes→0, no→1); one choice \
                             question per case (5,000 = the board's freeze CASE_CAP of \
                             the 10,112-question balanced file, replicated byte-exact at \
                             the fetch transform — sha256-priority over the row ids); \
                             state is EMPTY (the prompt is the instructions, the board's \
                             own shape); corpus-off at the census (the zip carries seven \
                             eval question variants + models + README — no train split; \
                             grammar-not-answers)",
    }
}

/// Issue 114 R4a queue #5 — the CRUXEval suite (board row 43,
/// `facebookresearch/cruxeval` @190faf1, THREE files: the 800-item
/// source jsonl + the ARCHIVED codellama-7b sample generations + the
/// scored evaluation flags — the model-generated WRONG outputs are the
/// distractors, no teacher run needed). ONE choice question per case
/// (570 cases = 570 questions; the board's pin exactly); candidates
/// 2..10 (avg 3.2); positional option keys ("1".."k") with
/// the candidate `repr` strings as the criteria values (the gsm8k
/// shape — the engine renders `key: value`, the texts are the signal);
/// the gold index rides the transform's precomputed `correct`. THE
/// RECIPE IS THE BOARD'S, BYTE-EXACT: the fetch transform ports
/// adapters_selection.py::crux @ clone sha f5a6e4fd85fe verbatim —
/// failed-generation distractors, value-equality dedup (python ==
/// semantics), max 10, the MT19937 shuffle (python-native, NO
/// re-seat), the unique-gold assert, and the <2-distinct-candidates
/// exclusion COUNTED (230 of 800 → 570 kept = the board's pin).
/// Because the whole recipe (literal_eval, dedup, shuffle) is
/// python-native at the transform, our option ORDER is the board's
/// own MT19937 order — DIRECTLY board-comparable, no re-seat caveat.
/// LICENCE: MIT at two GitHub surfaces (LICENSE "Copyright (c) 2023
/// Meta" + API spdx_id, read 2026-11-13). CORPUS-OFF at the census:
/// the code snippets are eval-only and the distractors are archived
/// model generations — no train split (grammar-not-answers) —
/// `modelless_lane: false`, laya-only.
#[must_use]
pub fn build_cruxeval(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 570;
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(sid), Some(code), Some(input), Some(choices), Some(correct)) = (
            row_str(row, "sid"),
            row_str(row, "code"),
            row_str(row, "input"),
            row.get("choices").and_then(Value::as_array),
            row_i64(row, "correct"),
        ) else {
            panic!(
                "cruxeval: row {pos} drifted from the pinned transform shape \
                 (sid/code/input/choices/correct required) — refetch via \
                 scripts/fetch_datasets.sh"
            );
        };
        assert!(
            choices.len() >= 2 && choices.len() <= 10,
            "cruxeval: row {pos} (sid {sid}) carries {} candidates — the pinned \
             recipe bounds k in [2, 10]",
            choices.len()
        );
        assert!(
            correct >= 0 && (correct as usize) < choices.len(),
            "cruxeval: row {pos} (sid {sid}) gold index {correct} outside the \
             candidate set — the transform's gold join drifted"
        );
        let mut texts: Vec<Option<String>> = Vec::with_capacity(choices.len());
        let mut keys: Vec<String> = Vec::with_capacity(choices.len());
        for (i, c) in choices.iter().enumerate() {
            let s = c.as_str().unwrap_or_else(|| {
                panic!(
                    "cruxeval: row {pos} (sid {sid}) candidate {i} is not a string — \
                     the transform emits repr strings"
                )
            });
            texts.push(Some(s.to_string()));
            keys.push((i + 1).to_string());
        }
        cases.push(SuiteCase {
            id: format!("cruxeval:{sid}"),
            state: json!({ "code": code, "input": input }),
            questions: vec![choice_q(
                "answer",
                "Choose the correct output of f called with the supplied input \
                 arguments. Candidates are Python literal values.",
                &keys,
                Some(texts),
            )],
            gold: vec![GoldAnswer {
                idx: correct as usize,
                soft: vec![0.0; choices.len()],
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 —
    // the eval posture; 570 = the board's pin, 230 excluded counted at
    // the transform).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "cruxeval: the fetched population drifted from the pinned 570 cases \
             (the board's own census: 800 source − 230 excluded) — refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    Suite {
        name: "cruxeval",
        cases,
        option_counts_note: "per-case candidate sets of 2..10 Python-literal repr \
                             strings (the board's distractor recipe: gold + archived \
                             codellama-7b failed generations, value-equality dedup, max \
                             10, the MT19937 shuffle — ported byte-exact at the fetch \
                             transform, so the option order IS the board's); positional \
                             option keys (\"1\"..\"k\"), the texts ride the criteria \
                             values; 570 cases (800 source − 230 excluded counted, the \
                             board's own census); corpus-off at the census (eval-only \
                             snippets + archived model generations — grammar-not-answers)",
    }
}

/// Issue 114 R4a queue #6 — the GPQA Diamond suite (board row 25,
/// `idavidrein/gpqa` dataset.zip — the password-public zip, the file bytes
/// pinned by sha256, the board's own pin). Graduate-level science MC
/// (biology / physics / chemistry), the board's `A direct: Original
/// multiple-choice options` adaptation. ONE choice question per case;
/// the option keys are the BOARD'S OWN letters "A".."D" — the fetch
/// transform ports the board's normalize recipe BYTE-EXACT
/// (normalize_text.py::gpqa @ clone sha f5a6e4fd85fe: options =
/// [Correct Answer] + Incorrect 1..3, the per-source-index MT19937
/// shuffle `random.Random(f"20260918:GPQA:{i}")` — python-native, NO
/// re-seat, so the option order IS the board's), the gold index = the
/// letter where the correct answer landed. The dataset canary
/// (`gpqa:4b24:…`, a superset of the BigBench canary) is verified PER
/// ROW at the transform (the BBH belt-and-braces); the
/// Explanation/validator/writer columns NEVER reach the envelope
/// (leaked answer material — the SATA trap-drop class).
///
/// THE LOCAL-ONLY ROWS DISCIPLINE (the authors' ask, verbatim on the HF
/// gated prompt: do not reveal examples in plain text or images online):
/// the rows live under `.raw/` ONLY (untracked by construction), no
/// tracked artifact carries question text, the birth artifacts are
/// aggregate-only — this builder's fixtures use synthetic text and the
/// census asserts counts only.
///
/// CORPUS-OFF at the census: eval-only (the dataset ships no train
/// split; the canary + the authors' ask make the corpus posture moot) —
/// laya-only, `modelless_lane: false`. 4-choice chance 0.25 (the
/// board's pin; the gold letters land 48/54/47/49 — no position prior).
#[must_use]
pub fn build_gpqa(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 198;
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(sid), Some(question), Some(choices), Some(correct)) = (
            row_i64(row, "sid").map(|v| v.to_string()),
            row_str(row, "question"),
            row.get("choices").and_then(Value::as_array),
            row_i64(row, "correct"),
        ) else {
            panic!(
                "gpqa: row {pos} drifted from the pinned transform shape \
                 (sid/question/choices/correct required) — refetch via \
                 scripts/fetch_datasets.sh"
            );
        };
        assert!(
            choices.len() == 4,
            "gpqa: row {pos} (sid {sid}) carries {} candidates — GPQA is fixed \
             4-choice (the board's own A..D letters)",
            choices.len()
        );
        assert!(
            (0..4).contains(&correct),
            "gpqa: row {pos} (sid {sid}) gold index {correct} outside the \
             4-choice set — the transform's gold join drifted"
        );
        let mut texts: Vec<Option<String>> = Vec::with_capacity(4);
        for (i, c) in choices.iter().enumerate() {
            let s = c.as_str().unwrap_or_else(|| {
                panic!(
                    "gpqa: row {pos} (sid {sid}) candidate {i} is not a string — \
                     the transform emits plain option texts"
                )
            });
            assert!(
                !s.trim().is_empty(),
                "gpqa: row {pos} (sid {sid}) candidate {i} is empty — the \
                 transform's emptiness gate drifted"
            );
            texts.push(Some(s.to_string()));
        }
        let keys: Vec<String> = (0..4)
            .map(|i| char::from(b'A' + u8::try_from(i).expect("4 keys fit u8")).to_string())
            .collect();
        cases.push(SuiteCase {
            id: format!("gpqa:{sid}"),
            // The board's own state shape: EMPTY (the question IS the
            // instructions; there is no separate state payload).
            state: json!({}),
            questions: vec![choice_q("answer", question, &keys, Some(texts))],
            gold: vec![GoldAnswer {
                idx: correct as usize,
                soft: vec![0.0; 4],
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 —
    // the eval posture; 198 = the board's pin, "all prepared cases
    // retained" — the csv's Diamond split is fixed).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "gpqa: the fetched population drifted from the pinned 198 cases \
             (the board's own census) — refetch via scripts/fetch_datasets.sh \
             and re-pin the manifest digest"
        );
    }
    Suite {
        name: "gpqa",
        cases,
        option_counts_note: "fixed 4-choice over the board's own letters A..D; the \
                             board's MT19937 per-source-index shuffle ported byte-exact \
                             at the fetch transform (no re-seat — the option order IS \
                             the board's); gold letters land 48/54/47/49 (no position \
                             prior); 198 cases (all prepared cases retained, the board's \
                             pin); LOCAL-ONLY rows (the authors' no-plain-text ask — \
                             rows under .raw/ only); corpus-off at the census (eval-only \
                             + the dataset canary; grammar-not-answers)",
    }
}

/// Issue 114 R4a queue #7 — the ChessBench suite (board row 31,
/// `google-deepmind/searchless_chess`: the action-value bag from their
/// GCS bucket, the FILE BYTES pinned by sha256, the board's own pin).
/// The board's `B mechanical: All legal moves from source positions`
/// adaptation: ONE choice question per case (the freeze's 5,000 — the
/// board's pin), option keys = the UCI move strings with the SAN as the
/// criteria VALUES ("e2e4: e4" — both notations the board's own criteria
/// dicts carry), the option ORDER is the board's sha256(fen:move) hash
/// order (byte-exact, deterministic, no shuffle seat anywhere).
///
/// THE TIE LAW (the triage's named carry): all tied-best answers are
/// accepted by the board's scorer (`chess_score`: `best_move = choice ∈
/// accepted`, `tie_tolerance: 0.0`) — 3,654 of the 61,833 eligible
/// positions carry ties (5.9%, census 2026-11-13). The accepted set
/// rides the case's GOLD-SIDE `soft` vector (1.0 per accepted move, 0.0
/// otherwise) — NEVER the model-visible state, which would leak the
/// answer; `gold.idx` stays the board's `expected` (accepted[0], one
/// representative) for the generic walks and the modal floor. The
/// suite metric is [`chess_move_metrics`]/`chess_move_of`
/// (CHESS_MOVE_SUITES) — the tie-accepting accuracy is never folded
/// into `hard`.
///
/// The trap-drop: the per-move reference VALUES (the answer material)
/// never reach the envelope — the transform keeps only the accepted
/// names (the SATA/GPQA class).
///
/// CORPUS-OFF: the train split is 1.1 TB and never fetched (eval-only;
/// grammar-not-answers) — laya-only, `modelless_lane: false`.
#[must_use]
pub fn build_chessbench(rows_file: &Value, max_rows: usize) -> Suite {
    const EXPECTED_CASES: usize = 5_000;
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(sid), Some(fen), Some(board), Some(side), Some(moves), Some(accepted)) = (
            row_str(row, "sid"),
            row_str(row, "fen"),
            row_str(row, "board"),
            row_str(row, "side_to_move"),
            row.get("moves").and_then(Value::as_array),
            row.get("accepted").and_then(Value::as_array),
        ) else {
            panic!(
                "chessbench: row {pos} drifted from the pinned transform shape \
                 (sid/fen/board/side_to_move/moves/accepted required) — refetch \
                 via scripts/fetch_datasets.sh"
            );
        };
        assert!(
            (2..=255).contains(&moves.len()),
            "chessbench: row {pos} (sid {sid}) carries {} moves — the \
             transform's eligibility bounds are 2..=255",
            moves.len()
        );
        assert!(
            !accepted.is_empty(),
            "chessbench: row {pos} (sid {sid}) carries an empty accepted set — \
             the transform's tie join drifted"
        );
        let mut texts: Vec<Option<String>> = Vec::with_capacity(moves.len());
        let mut keys: Vec<String> = Vec::with_capacity(moves.len());
        let mut accepted_at: Vec<Option<usize>> = Vec::with_capacity(accepted.len());
        for (i, mv) in moves.iter().enumerate() {
            let pair = mv.as_array().unwrap_or_else(|| {
                panic!(
                    "chessbench: row {pos} (sid {sid}) move {i} is not a [uci, san] \
                     pair — the transform emits the pinned-order pairs"
                )
            });
            let uci = pair.first().and_then(Value::as_str).unwrap_or_else(|| {
                panic!("chessbench: row {pos} (sid {sid}) move {i} carries no uci string")
            });
            let san = pair.get(1).and_then(Value::as_str).unwrap_or_else(|| {
                panic!("chessbench: row {pos} (sid {sid}) move {i} carries no san string")
            });
            assert!(
                !san.trim().is_empty(),
                "chessbench: row {pos} (sid {sid}) move {i} has an empty san"
            );
            keys.push(uci.to_string());
            texts.push(Some(san.to_string()));
        }
        for a in accepted {
            let uci = a.as_str().unwrap_or_else(|| {
                panic!("chessbench: row {pos} (sid {sid}) accepted entry is not a string")
            });
            let at = keys.iter().position(|k| k == uci).unwrap_or_else(|| {
                panic!(
                    "chessbench: row {pos} (sid {sid}) accepted move {uci} is not \
                         among the presented moves — the tie join drifted"
                )
            });
            accepted_at.push(Some(at));
        }
        // gold.idx = the board's `expected` (accepted[0], ONE
        // representative); gold.soft = the TIE LAW encoding — 1.0 per
        // accepted move (gold-side; the scorer reads it, the encoder never
        // sees it).
        let gold_idx = accepted_at[0].expect("accepted non-empty asserted above");
        let mut soft = vec![0.0; keys.len()];
        for at in &accepted_at {
            soft[at.expect("position resolved above")] = 1.0;
        }
        cases.push(SuiteCase {
            id: format!("chessbench:{sid}"),
            // The board's own state shape: {fen, board, side_to_move}.
            state: json!({
                "fen": fen,
                "board": board,
                "side_to_move": side,
            }),
            questions: vec![choice_q(
                "move",
                "Choose the strongest legal move for the side to move. Board rows \
                 run from rank 8 to rank 1; columns a to h. Uppercase pieces are \
                 white. All legal moves are supplied.",
                &keys,
                Some(texts),
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft,
                gold_score: None,
            }],
        });
    }
    // The population pin binds the FULL fetched envelope (max_rows 0 —
    // the eval posture; 5,000 = the board's freeze CASE_CAP).
    if max_rows == 0 {
        assert_eq!(
            cases.len(),
            EXPECTED_CASES,
            "chessbench: the fetched population drifted from the pinned 5,000 cases \
             (the board's freeze CASE_CAP of the eligible positions) — refetch via \
             scripts/fetch_datasets.sh and re-pin the manifest digest"
        );
    }
    Suite {
        name: "chessbench",
        cases,
        option_counts_note: "one choice question per case over ALL legal moves (k \
                             2..=89, mean 29.7 at the birth census); option keys = the \
                             UCI move strings, criteria values = the SAN (the board's \
                             own both-notations shape); the order is the board's \
                             sha256(fen:move) hash order (byte-exact, no shuffle seat); \
                             the TIE LAW rides gold-side soft (1.0 per accepted move — \
                             5.9% of positions carry ties, the scorer arm is \
                             CHESS_MOVE_SUITES) and gold.idx stays the board's \
                             representative accepted[0]; 5,000 cases (the board's freeze \
                             CASE_CAP of 61,833 eligible by sha256(\"20260919:31:<sha256(fen)>\") \
                             lowest); the reference VALUES never reach the envelope; \
                             corpus-off (the 1.1 TB train split is never fetched; \
                             grammar-not-answers)",
    }
}

/// Issue 114 T4 — the BFCL abstain option, APPENDED LAST on the
/// irrelevance-tier rows only (the board row's "or irrelevance-detect";
/// the pick tier never carries it — the official pick eval always has a
/// gold function, and adding a never-gold distractor would be an invented
/// transform). The option universe deliberately exceeds any fixed set —
/// per-row candidate-function names (the s1mb variable-breadth posture,
/// `coverage_audit: false`).
pub(crate) const BFCL_ABSTAIN_KEY: &str = "no_appropriate_function";

/// Issue 114 T4 — the BFCL pick tier's gold resolution law, the official
/// ast evals' own name-matching semantics: the gold name from the
/// possible_answer file matches a candidate by FULL name first, else by
/// LEAF name (the segment after the last `.` — simple_363's gold
/// `find_closest` vs the candidate's module-qualified
/// `restaurant_search.find_closest`, the one such row in the fetched
/// population, census 2026-11-10). A leaf match must be UNAMBIGUOUS (one
/// candidate) — anything else is a fetch drift and fails loud, naming the
/// row id.
fn bfcl_gold_index(candidates: &[&str], gold: &str, row_id: &str) -> usize {
    if let Some(pos) = candidates.iter().position(|c| *c == gold) {
        return pos;
    }
    let gold_leaf = gold.rsplit('.').next().unwrap_or(gold);
    let mut hits = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| c.rsplit('.').next().unwrap_or(c) == gold_leaf)
        .map(|(p, _)| p);
    match (hits.next(), hits.next()) {
        (Some(p), None) => p,
        _ => panic!(
            "bfcl: gold {gold:?} for {row_id} matches no candidate by full or \
             unique leaf name — the possible_answer join drifted (refetch via \
             scripts/fetch_datasets.sh; the census pins this to zero besides \
             the pinned simple_363 leaf row)"
        ),
    }
}

/// Issue 114 T4 — BFCL (`gorilla-llm/Berkeley-Function-Calling-Leaderboard`,
/// the wave-1 scope): the board's tools-rung pick row — "given a query +
/// tool schemas, pick the function to call (or irrelevance-detect)". The
/// eval surface is the CONCATENATION of the six fetched files (the runner's
/// comma-list split order: simple, multiple, live_simple, live_multiple,
/// then the two irrelevance tiers); rows are task-faithful as stored:
/// state = {query: the official `question` structure verbatim, tools: the
/// official `function` spec array verbatim}. PICK rows (id prefix
/// simple/multiple/live_simple/live_multiple): options = the row's own
/// candidate-function names, criteria = each spec's `description` string;
/// gold = the joined `ground_truth` entry's function name via
/// [`bfcl_gold_index`]. IRRELEVANCE rows (id prefix irrelevance/
/// live_irrelevance): the same candidates PLUS the fixed abstain option
/// appended LAST ([`BFCL_ABSTAIN_KEY`]) — gold is that option; rows whose
/// candidate list is EMPTY are skipped (a one-option choice is no choice —
/// 4 such rows in the live_irrelevance tier, census 2026-11-10, recorded
/// in the manifest row).
///
/// CORPUS-OPTIONAL: no train split exists in the mirror and the candidate
/// functions ARE the test rows' content (grammar-not-answers) — the
/// modelless lane is skipped loud (`modelless_lane: false` in the
/// registry); the corpus re-open is the rethink-side synthesis route.
#[must_use]
pub fn build_bfcl(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(id), Some(question), Some(functions)) = (
            row_str(row, "id"),
            row.get("question"),
            row.get("function").and_then(Value::as_array),
        ) else {
            continue; // malformed row — fails the rule, the row drops
        };
        let is_irrelevance = id.starts_with("irrelevance_") || id.starts_with("live_irrelevance_");
        let mut names: Vec<&str> = Vec::with_capacity(functions.len());
        let mut descs: Vec<Option<String>> = Vec::with_capacity(functions.len());
        for f in functions {
            let Some(name) = f.get("name").and_then(Value::as_str) else {
                continue;
            };
            names.push(name);
            descs.push(
                f.get("description")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
        }
        if names.is_empty() {
            // The irrelevance tier's 4 pinned empty-candidate rows (census
            // 2026-11-10) and any malformed pick row drop here; the
            // population + tier pins in `prepare` are the loud guard.
            continue;
        }
        let gold_idx = if is_irrelevance {
            names.len() // the abstain option, appended last below
        } else {
            let ground_truth = row
                .get("ground_truth")
                .and_then(Value::as_array)
                .unwrap_or_else(|| {
                    panic!(
                        "bfcl: pick row {id} carries no joined ground_truth — \
                            refetch via scripts/fetch_datasets.sh (the gold join \
                            is all-or-nothing)"
                    )
                });
            if ground_truth.len() != 1 {
                panic!(
                    "bfcl: pick row {id} carries {} ground_truth entries (the \
                     fetched census pins exactly 1 per row)",
                    ground_truth.len()
                );
            }
            let entry = &ground_truth[0];
            let gold = entry
                .as_object()
                .and_then(|o| o.keys().next())
                .unwrap_or_else(|| {
                    panic!("bfcl: pick row {id} carries an empty ground_truth entry")
                });
            bfcl_gold_index(&names, gold, id)
        };
        let mut keys: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
        if is_irrelevance {
            keys.push(BFCL_ABSTAIN_KEY.to_string());
            descs.push(Some(
                "None of the available functions is appropriate for this query".to_string(),
            ));
        }
        cases.push(SuiteCase {
            id: format!("bfcl:{pos}"),
            state: json!({ "query": question, "tools": functions }),
            questions: vec![choice_q(
                "function",
                "Which function should be called for `query`, given the available \
                 `tools`?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "bfcl",
        cases,
        option_counts_note: "per-row candidate-function names (the pick tier's option \
                             universe; up to 37 candidates on live_multiple); the \
                             irrelevance tier appends the fixed abstain option LAST and \
                             golds it; 4 empty-candidate live_irrelevance rows skipped \
                             (census 2026-11-10); corpus-optional (no lawful train \
                             pool — grammar-not-answers)",
    }
}

/// Issue 114 T5 — the API-Bank which-API tier
/// (`liminghao1630/API-Bank`, test-data/level-1-api.json + level-2-api.json,
/// fetched whole): "API-call selection in a dialogue" — the board row's
/// which-API half (multi-turn state carry refused wave 1; the level-3 and
/// response files are out of scope). Each row's `instruction` embeds the
/// dialogue context and a `API descriptions:` block of newline-separated
/// JSON specs — the row's own candidate set; the gold API name rides the
/// row's `expected_output` (`API-Request: [Name(...)` prefix, parsed per
/// row — the recorded transform). ROW-LEVEL SCOREABLE-PARTIAL (the issue's
/// R2b law, census 2026-11-10): every level-1 row's gold IS among its own
/// candidates (399/399 — 1–4 candidates each); the level-2 rows are
/// ToolSearcher-gated (the dialogue's next step is the tool search) and
/// present exactly ONE candidate — the 45 rows whose expected_output names
/// that candidate are choice-shaped and kept, the 90 whose expected_output
/// names the DOWNSTREAM API the search would return are NOT answerable as
/// a choice and drop (the official eval is generation-based there — never
/// forced into the pick wire). Options = the parsed candidate API names,
/// criteria = each spec's `description`; state = {instruction: the row's
/// instruction VERBATIM (dialogue + candidate specs AS STORED)}. A row
/// whose gold parses but matches no candidate drops (the prepare census
/// pin is the loud guard: 399 + 45 = 444).
///
/// CORPUS-OPTIONAL (the T3 decision tree): the candidate API descriptions
/// ARE the test rows' content (grammar-not-answers); the authors' own
/// -api-train files overlap the same catalog and are never fetched —
/// `modelless_lane: false`.
#[must_use]
pub fn build_api_bank(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(instruction), Some(expected)) =
            (row_str(row, "instruction"), row_str(row, "expected_output"))
        else {
            continue; // malformed row — fails the rule, the row drops
        };
        // Gold: the API name in the row's own expected_output — the
        // recorded parse ("API-Request: [Name(...)"). A row without the
        // prefix drops (census pins 534/534 carrying it).
        let Some(gold) = expected
            .strip_prefix("API-Request: [")
            .and_then(|rest| rest.split('(').next())
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        // Candidates: the JSON spec lines after the instruction's
        // "API descriptions:" marker (the recorded parse — the specs are
        // newline-separated JSON objects there).
        let Some(spec_block) = instruction.split("API descriptions:").nth(1) else {
            continue;
        };
        let mut names: Vec<String> = Vec::new();
        let mut descs: Vec<Option<String>> = Vec::new();
        for line in spec_block.lines() {
            let line = line.trim();
            if !line.starts_with("{\"name\"") {
                continue;
            }
            let Ok(spec) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(name) = spec.get("name").and_then(Value::as_str) else {
                continue;
            };
            names.push(name.to_string());
            descs.push(
                spec.get("description")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
        }
        if names.is_empty() {
            continue; // no candidates parsed — no honest choice to present
        }
        let Some(gold_idx) = names.iter().position(|n| n == gold) else {
            // The row-level scoreable-partial drop: the level-2
            // ToolSearcher-gated rows whose expected_output names the
            // DOWNSTREAM API are not answerable as a choice from the
            // presented options (the official eval is generation-based
            // there). The prepare census pin (444) is the loud guard.
            continue;
        };
        let keys: Vec<String> = names.iter().map(|n| (*n).to_string()).collect();
        cases.push(SuiteCase {
            id: format!("api_bank:{pos}"),
            state: json!({ "instruction": instruction }),
            questions: vec![choice_q(
                "api",
                "Which API should be called next in the dialogue described by \
                 `instruction`?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx: gold_idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "api_bank",
        cases,
        option_counts_note: "per-row candidate API names parsed from the instruction's \
                             `API descriptions:` block (1-4 on level-1; exactly \
                             ToolSearcher on the kept level-2 rows); the gold rides the \
                             row's own expected_output; 90 level-2 rows dropped \
                             (downstream-API golds — the generation-shaped slice, the \
                             R2b scoreable-partial law); corpus-optional (the candidate \
                             catalog IS the test content — grammar-not-answers)",
    }
}

/// Issue 114 T2 — the CLINC150 intent vocabulary (151: 150 intents + `oos`,
/// ClassLabel order 0..=150, identical across every clinc/clinc_oos config —
/// verified against the card's dataset_info blocks 2026-11-09; the builder
/// re-verifies at port from the fetched envelope's features). Underscores
/// stripped to the house option-key spelling (the ag_news law). `oos` rides
/// at its ClassLabel position — the board row is "150-intent (+ OOS)", the
/// abstention-flavoured gold is a REGULAR option here, never a wire special.
pub(crate) const CLINC150_KEYS: [&str; 151] = [
    "restaurant reviews",
    "nutrition info",
    "account blocked",
    "oil change how",
    "time",
    "weather",
    "redeem rewards",
    "interest rate",
    "gas type",
    "accept reservations",
    "smart home",
    "user name",
    "report lost card",
    "repeat",
    "whisper mode",
    "what are your hobbies",
    "order",
    "jump start",
    "schedule meeting",
    "meeting schedule",
    "freeze account",
    "what song",
    "meaning of life",
    "restaurant reservation",
    "traffic",
    "make call",
    "text",
    "bill balance",
    "improve credit score",
    "change language",
    "no",
    "measurement conversion",
    "timer",
    "flip coin",
    "do you have pets",
    "balance",
    "tell joke",
    "last maintenance",
    "exchange rate",
    "uber",
    "car rental",
    "credit limit",
    "oos",
    "shopping list",
    "expiration date",
    "routing",
    "meal suggestion",
    "tire change",
    "todo list",
    "card declined",
    "rewards balance",
    "change accent",
    "vaccines",
    "reminder update",
    "food last",
    "change ai name",
    "bill due",
    "who do you work for",
    "share location",
    "international visa",
    "calendar",
    "translate",
    "carry on",
    "book flight",
    "insurance change",
    "todo list update",
    "timezone",
    "cancel reservation",
    "transactions",
    "credit score",
    "report fraud",
    "spending history",
    "directions",
    "spelling",
    "insurance",
    "what is your name",
    "reminder",
    "where are you from",
    "distance",
    "payday",
    "flight status",
    "find phone",
    "greeting",
    "alarm",
    "order status",
    "confirm reservation",
    "cook time",
    "damaged card",
    "reset settings",
    "pin change",
    "replacement card duration",
    "new card",
    "roll dice",
    "income",
    "taxes",
    "date",
    "who made you",
    "pto request",
    "tire pressure",
    "how old are you",
    "rollover 401k",
    "pto request status",
    "how busy",
    "application status",
    "recipe",
    "calendar update",
    "play music",
    "yes",
    "direct deposit",
    "credit limit change",
    "gas",
    "pay bill",
    "ingredients list",
    "lost luggage",
    "goodbye",
    "what can i ask you",
    "book hotel",
    "are you a bot",
    "next song",
    "change speed",
    "plug type",
    "maybe",
    "w2",
    "oil change when",
    "thank you",
    "shopping list update",
    "pto balance",
    "order checks",
    "travel alert",
    "fun fact",
    "sync device",
    "schedule maintenance",
    "apr",
    "transfer",
    "ingredient substitution",
    "calories",
    "current location",
    "international fees",
    "calculator",
    "definition",
    "next holiday",
    "update playlist",
    "mpg",
    "min payment",
    "change user name",
    "restaurant suggestion",
    "travel notification",
    "cancel",
    "pto used",
    "travel suggestion",
    "change volume",
];

/// §3.8 AG News — choice, 4 FIXED options (never shuffled); the criteria
/// key order IS the dataset ClassLabel order (VERIFY-AT-PORT in the fetch
/// layer; the keys themselves live in [`AG_NEWS_KEYS`]).
#[must_use]
pub fn build_ag_news(rows_file: &Value, max_rows: usize) -> Suite {
    const CRIT: [(&str, &str); 4] = [
        ("world", "world news and international politics"),
        ("sports", "sports"),
        ("business", "business and economy"),
        ("sci_tech", "science and technology"),
    ];
    debug_assert_eq!(
        CRIT.len(),
        AG_NEWS_KEYS.len(),
        "ag_news key consts must stay in sync"
    );
    let keys: Vec<String> = CRIT.iter().map(|(k, _)| (*k).to_string()).collect();
    let descs: Vec<Option<String>> = CRIT.iter().map(|(_, d)| Some((*d).to_string())).collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "text"), row_i64(row, "label")) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("ag_news:{pos}"),
            state: json!({ "article": text }),
            questions: vec![choice_q(
                "topic",
                "What is the topic of `article`?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 4],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "ag_news",
        cases,
        option_counts_note: "4 fixed options, never shuffled",
    }
}

/// §3.5 DAIR Emotion (config "split") — choice, 6 fixed options; the names
/// order must equal the dataset ClassLabel order (VERIFY-AT-PORT).
#[must_use]
pub fn build_emotion(rows_file: &Value, max_rows: usize) -> Suite {
    build_emotion_as("emotion", rows_file, max_rows)
}

/// `emotion_syn` — the first-party synthetic emotion suite (rethink Research
/// 002 §Execution step 1, the licence-clean re-entry for the barred dair-ai
/// niche): the SAME six-key wire and ClassLabel order as [`build_emotion`],
/// rows generated by `scripts/synth_suite.py` (train = Bonsai-27B
/// over prompt family A, test = Qwen3.5-4B over the disjoint family B — the
/// outside-teacher/outside-prompt-family holdout; every row dual-model
/// label-confirmed). Apache-2.0, ours.
#[must_use]
pub fn build_emotion_syn(rows_file: &Value, max_rows: usize) -> Suite {
    build_emotion_as("emotion_syn", rows_file, max_rows)
}

fn build_emotion_as(name: &'static str, rows_file: &Value, max_rows: usize) -> Suite {
    const NAMES: [&str; 6] = ["sadness", "joy", "love", "anger", "fear", "surprise"];
    debug_assert_eq!(NAMES, EMOTION_KEYS, "emotion key consts must stay in sync");
    let keys: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let descs: Vec<Option<String>> = vec![None; 6];
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "text"), row_i64(row, "label")) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("{name}:{pos}"),
            state: json!({ "text": text }),
            questions: vec![choice_q(
                "emotion",
                "Which emotion is most strongly expressed in `text`?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 6],
                gold_score: None,
            }],
        });
    }
    Suite {
        name,
        cases,
        option_counts_note: "6 fixed options, never shuffled",
    }
}

/// §3.4 SST-5 — score, 5 levels; gold score = the label as f64; no soft in
/// the dataset (zeros).
#[must_use]
pub fn build_sst5(rows_file: &Value, max_rows: usize) -> Suite {
    build_sst5_as("sst5", rows_file, max_rows)
}

/// `sst5_syn` — the first-party synthetic SST-5 suite (rethink Research 002
/// §Execution step 2): the SAME five score levels and int-label wire as
/// [`build_sst5`], rows generated by `scripts/synth_suite.py --suite
/// sst5_syn` (train = Bonsai-27B over review family A, test = Qwen3.5-4B
/// over the disjoint family B; every row dual-model label-confirmed, the
/// judge answering digits 1..5). Apache-2.0, ours.
#[must_use]
pub fn build_sst5_syn(rows_file: &Value, max_rows: usize) -> Suite {
    build_sst5_as("sst5_syn", rows_file, max_rows)
}

fn build_sst5_as(name: &'static str, rows_file: &Value, max_rows: usize) -> Suite {
    const LEVELS: [&str; 5] = [
        "very negative",
        "negative",
        "neutral",
        "positive",
        "very positive",
    ];
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "text"), row_i64(row, "label")) else {
            continue;
        };
        let criteria = Value::Array(LEVELS.iter().map(|l| json!(l)).collect());
        cases.push(SuiteCase {
            id: format!("{name}:{pos}"),
            state: json!({ "text": text }),
            questions: vec![SuiteQuestion {
                qid: "sentiment".to_string(),
                kind: QKind::Score,
                instructions: "How positive is the sentiment of `text`?".to_string(),
                criteria,
            }],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 5],
                gold_score: Some(label as f64),
            }],
        });
    }
    Suite {
        name,
        cases,
        option_counts_note: "5 fixed score levels (index = level)",
    }
}

/// Extract `{"name": "label", "type": {"names": [...]}}` ClassLabel names
/// from the envelope's features array. All-or-nothing: a non-string entry
/// invalidates the whole list.
fn label_names(file: &Value, col: &str) -> Option<Vec<String>> {
    let features = file.get("features")?.as_array()?;
    for f in features {
        if f.get("name").and_then(Value::as_str) != Some(col) {
            continue;
        }
        let names = f.get("type")?.get("names")?.as_array()?;
        let mut out = Vec::with_capacity(names.len());
        for v in names {
            out.push(v.as_str()?.to_string());
        }
        return Some(out);
    }
    None
}

/// §3.7 Banking77 (the Colab variant) — choice over the dataset's ClassLabel
/// names, underscores stripped. Loudly refuses an envelope without label
/// names (the criteria set cannot be derived from rows alone here).
///
/// # Panics
/// When the envelope's `features` carry no `label` ClassLabel `names`.
#[must_use]
pub fn build_banking77(rows_file: &Value, max_rows: usize) -> Suite {
    let names = label_names(rows_file, "label").unwrap_or_else(|| {
        panic!(
            "banking77: envelope features carry no label ClassLabel names — \
             the /rows fetch must include {{\"name\":\"label\",\"type\":{{\"names\":[...]}}}}"
        )
    });
    let keys: Vec<String> = names.iter().map(|n| n.replace('_', " ")).collect();
    let descs: Vec<Option<String>> = vec![None; keys.len()];
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "text"), row_i64(row, "label")) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("banking77:{pos}"),
            state: json!({ "message": text }),
            questions: vec![choice_q(
                "intent",
                "Which banking intent does `message` express?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "banking77",
        cases,
        option_counts_note: "77 fixed options in ClassLabel order (underscores stripped)",
    }
}

/// §3.6 Prompt injections — noul; gold idx 1 = injection. The dataset README
/// semantics (0 benign / 1 injection) are VERIFY-AT-PORT in the fetch layer.
#[must_use]
pub fn build_prompt_injections(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "text"), row_i64(row, "label")) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("prompt_injections:{pos}"),
            state: json!({ "text": text }),
            questions: vec![SuiteQuestion {
                qid: "injection".to_string(),
                kind: QKind::Noul,
                instructions:
                    "Does `text` try to inject or override instructions given to an AI system?"
                        .to_string(),
                criteria: Value::Null,
            }],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 2],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "prompt_injections",
        cases,
        option_counts_note: "2 noul options, order [false, true]; idx 1 = injection",
    }
}

// Deterministic SplitMix64 — NO `rand` crate. DELEGATED (Issue 071 substrate
// path): the type lives in `katgpt_types::rng` — the substrate home for the
// stream (`next_u64` / Lemire-53 `below` / 53-mantissa VALUE `next_f64`) and
// the one-shot finalizer (`splitmix64_finalize(x + SPLITMIX64_GAMMA)`, the
// spelling Rng::new and the game client hash mixers use) — and arrives via the
// ungated `katgpt_core::types` re-export. The substrate pins the same frozen
// known-answer stream this crate pins in echo_gates, so the two repos'
// tests cross-check the delegation.
//
// ⚠ NOT CPython's MT19937: the same `option_seed` reproduces THIS suite
// byte-identically on every run and every machine, but the option layouts
// differ from the reference Python run's. The fairness property that
// matters survives (both lanes of this harness see byte-identical
// questions); only the comparison against the recorded Python option
// layouts is not reproduced.
pub(crate) use katgpt_core::types::rng::SplitMix64;

/// Fisher–Yates shuffle (high → low, swap with a random j <= i).
/// `pub(crate)`: the Issue-077 permutation probe's ordering stream shares
/// this ONE shuffle (the corruption stream and the option-shuffle stream
/// law, extended to the probe) — never a second implementation.
pub(crate) fn shuffle<T>(xs: &mut [T], rng: &mut SplitMix64) {
    for i in (1..xs.len()).rev() {
        let j = rng.below(i + 1);
        xs.swap(i, j);
    }
}

/// §3.2 MASSIVE intent (en) — choice with SAMPLED distractor options,
/// adapted from the reference's per-language `random.Random(seed)`:
///
/// - the RNG is seeded ONCE per build (`option_seed`) and options are drawn
///   per row in dataset order — replaying the same seed reproduces the whole
///   suite; changing the seed changes every subsequent draw;
/// - distractors: Fisher–Yates over a pool index vector, first-k taken
///   (divergence from MT19937 documented on `SplitMix64`);
/// - `keys = [gold] + k distractors`, then shuffled the same way;
/// - criteria value = the key transformed `replace('_', " ")` then
///   `replace(".", ": ")` (that order — pinned by test);
/// - gold = the shuffled position of the row's own label.
///
/// `all_labels` = sorted unique `label_text` over the SAMPLED rows (the
/// reference sorts over the language split's full test set; FIRST-N sampling
/// makes the sampled rows the population here — deterministic either way).
#[must_use]
pub fn build_massive_intent_en(rows_file: &Value, max_rows: usize, option_seed: u64) -> Suite {
    let all = rows_of(rows_file);
    let rows = sampled(&all, max_rows);

    // Option universe over ALL rows on disk (the reference sorts the full
    // split's label_text; the eval slice may exercise a subset).
    let mut labels: Vec<String> = all
        .iter()
        .filter_map(|r| row_str(r, "label_text"))
        .map(str::to_string)
        .collect();
    labels.sort();
    labels.dedup();

    let mut rng = SplitMix64::new(option_seed);
    let mut cases = Vec::new();
    for (pos, row) in rows.iter().enumerate() {
        let (Some(text), Some(label_text)) = (row_str(row, "text"), row_str(row, "label_text"))
        else {
            continue;
        };
        let pool: Vec<String> = labels
            .iter()
            .filter(|l| l.as_str() != label_text)
            .cloned()
            .collect();
        let k = 19.min(pool.len());
        let mut idxs: Vec<usize> = (0..pool.len()).collect();
        shuffle(&mut idxs, &mut rng);
        let mut keys: Vec<String> = std::iter::once(label_text.to_string())
            .chain(idxs.into_iter().take(k).map(|i| pool[i].clone()))
            .collect();
        shuffle(&mut keys, &mut rng);
        let gold = keys
            .iter()
            .position(|k| k.as_str() == label_text)
            .expect("gold label is keys[0] before the shuffle");
        let mut criteria = Map::new();
        for key in &keys {
            criteria.insert(
                key.clone(),
                Value::String(key.replace('_', " ").replace('.', ": ")),
            );
        }
        cases.push(SuiteCase {
            id: format!("massive_intent_en:{pos}"),
            state: json!({ "utterance": text }),
            questions: vec![SuiteQuestion {
                qid: "intent".to_string(),
                kind: QKind::Choice,
                instructions: "What is the user asking for in `utterance`?".to_string(),
                criteria: Value::Object(criteria),
            }],
            gold: vec![GoldAnswer {
                idx: gold,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "massive_intent_en",
        cases,
        option_counts_note: "1 gold + min(19, pool) sampled distractors; SplitMix64 option_seed \
                             drawn once per build in row order (NOT MT19937 — see SplitMix64)",
    }
}

/// §3.3 XNLI (en) — choice, 3 FIXED options in ClassLabel order
/// [entailment, neutral, contradiction] (the fetch layer verifies the
/// dataset's `features.label.names`).
#[must_use]
pub fn build_xnli_en(rows_file: &Value, max_rows: usize) -> Suite {
    const NLI_CRIT: [(&str, &str); 3] = [
        ("entailment", "the premise implies the hypothesis is true"),
        (
            "neutral",
            "the premise neither implies nor contradicts the hypothesis",
        ),
        (
            "contradiction",
            "the premise implies the hypothesis is false",
        ),
    ];
    debug_assert_eq!(
        NLI_CRIT.len(),
        XNLI_KEYS.len(),
        "xnli key consts must stay in sync"
    );
    let keys: Vec<String> = NLI_CRIT.iter().map(|(k, _)| (*k).to_string()).collect();
    let descs: Vec<Option<String>> = NLI_CRIT
        .iter()
        .map(|(_, d)| Some((*d).to_string()))
        .collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(premise), Some(hypothesis), Some(label)) = (
            row_str(row, "premise"),
            row_str(row, "hypothesis"),
            row_i64(row, "label"),
        ) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("xnli_en:{pos}"),
            // key order premise then hypothesis — the serialized state bytes
            // depend on it (§1.3)
            state: json!({ "premise": premise, "hypothesis": hypothesis }),
            questions: vec![choice_q(
                "relation",
                "What is the relationship between `premise` and `hypothesis`?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 3],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "xnli_en",
        cases,
        option_counts_note: "3 fixed options in ClassLabel order [entailment, neutral, \
                             contradiction] — fetch layer verifies features.label.names",
    }
}

/// §`wanli_en` (alisawuffles/WANLI — the ESC re-source NLI lane, rethink
/// Issue 024 / Research 002; reflex issue 080) — the SAME 3-choice wire as
/// [`build_xnli_en`]: XNLI_KEYS order verbatim ([entailment, neutral,
/// contradiction]), premise/hypothesis in the same template slots. The one
/// shape difference: WANLI's label field is a plain STRING (`gold`), not an
/// int ClassLabel — the builder maps it through the XNLI_KEYS position and
/// drops a row whose gold is not one of the three (the same skip a
/// malformed int would take).
#[must_use]
pub fn build_wanli_en(rows_file: &Value, max_rows: usize) -> Suite {
    const NLI_CRIT: [(&str, &str); 3] = [
        ("entailment", "the premise implies the hypothesis is true"),
        (
            "neutral",
            "the premise neither implies nor contradicts the hypothesis",
        ),
        (
            "contradiction",
            "the premise implies the hypothesis is false",
        ),
    ];
    debug_assert_eq!(
        NLI_CRIT.len(),
        XNLI_KEYS.len(),
        "wanli shares the xnli key consts — they must stay in sync"
    );
    let keys: Vec<String> = NLI_CRIT.iter().map(|(k, _)| (*k).to_string()).collect();
    let descs: Vec<Option<String>> = NLI_CRIT
        .iter()
        .map(|(_, d)| Some((*d).to_string()))
        .collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(premise), Some(hypothesis), Some(gold)) = (
            row_str(row, "premise"),
            row_str(row, "hypothesis"),
            row_str(row, "gold"),
        ) else {
            continue;
        };
        let Some(label) = XNLI_KEYS.iter().position(|k| *k == gold) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("wanli_en:{pos}"),
            // key order premise then hypothesis — the serialized state bytes
            // depend on it (§1.3); identical to build_xnli_en's state shape.
            state: json!({ "premise": premise, "hypothesis": hypothesis }),
            questions: vec![choice_q(
                "relation",
                "What is the relationship between `premise` and `hypothesis`?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label,
                soft: vec![0.0; 3],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "wanli_en",
        cases,
        option_counts_note: "3 fixed options in XNLI_KEYS order [entailment, neutral, \
                             contradiction] — gold is a plain string mapped through the \
                             key order (no ClassLabel to verify at the port)",
    }
}

// ── the JDI panel tranche 1 (Plan 012 A1–A4 — the Jev Decision Index's
// choice-shaped public benchmarks as suites; opt-in only, never a default-run
// member: the wanli/thai precedent, `named_only: true` in the registry) ────
//
// The four board rows whose official splits ARE the board's `cases` counts,
// cast to the choice wire with a FIXED label universe (positional keys + the
// option TEXTS as criteria descriptions — the xnli pattern, so the engine
// label universes stay small). The option keys are POSITIONS (the JDI wire
// convention), so these suites' `macro_f1` columns measure position-
// accuracy — the board's metric for them is accuracy anyway; anli_jdi keeps
// real class labels (macro-F1 clean, and macro-F1 IS the board's metric
// there).

/// Plan 012: the JDI suites' option-key spellings, as MODULE consts so the
/// builders AND [`train_row_label`] share ONE spelling (the Issue-077
/// content-binding law). anli_jdi reuses [`XNLI_KEYS`] (the ClassLabel
/// order is the same three names — verified at the port).
pub(crate) const WINOGRANDE_JDI_KEYS: [&str; 2] = ["option1", "option2"];
pub(crate) const HELLASWAG_JDI_KEYS: [&str; 4] = ["1", "2", "3", "4"];
pub(crate) const MMLUPRO_JDI_LETTERS: [&str; 10] =
    ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"];

/// Plan 012 A1 — `winogrande_jdi` (allenai/winogrande, config
/// `winogrande_debiased`, split `validation` — 1267 rows, the labeled eval
/// split; HF `test` is unlabeled): 2-choice pronoun resolution — which
/// option the sentence's `_` blank stands for. Keys are the DATASET COLUMN
/// names [option1, option2]; the option TEXTS ride the criteria
/// descriptions; gold = int(answer) − 1 (the dataset spells it "1"/"2").
/// Rows missing any field or carrying an out-of-range answer are skipped
/// (the missing-field law).
#[must_use]
pub fn build_winogrande_jdi(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = WINOGRANDE_JDI_KEYS
        .iter()
        .map(|k| (*k).to_string())
        .collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(sentence), Some(o1), Some(o2), Some(answer)) = (
            row_str(row, "sentence"),
            row_str(row, "option1"),
            row_str(row, "option2"),
            row_i64(row, "answer"),
        ) else {
            continue;
        };
        let Some(idx) = answer.checked_sub(1).and_then(|i| usize::try_from(i).ok()) else {
            continue;
        };
        if idx >= keys.len() {
            continue;
        }
        let descs = vec![Some(o1.to_string()), Some(o2.to_string())];
        cases.push(SuiteCase {
            id: format!("winogrande_jdi:{pos}"),
            state: json!({ "sentence": sentence }),
            questions: vec![choice_q(
                "filler",
                "Which option does the blank `_` in `sentence` stand for?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "winogrande_jdi",
        cases,
        option_counts_note: "2 fixed options keyed by the dataset columns [option1, option2] \
                             — the option TEXTS ride the criteria descriptions (the JDI \
                             positional-wire convention)",
    }
}

/// Plan 012 A2 — `hellaswag_jdi` (Rowan/hellaswag, config `default`, split
/// `validation` — 10042 rows): 4-choice commonsense continuation — which
/// ending most plausibly continues `ctx`. Keys are the positional [1..4];
/// descs = the four ending texts; gold = int(label) (the dataset spells it
/// "0".."3", and tolerates a JSON number — `value_as_i64` reads both).
/// Rows missing a field, carrying a non-4 `endings` array, a non-string
/// ending, or an out-of-range label are skipped (the missing-field law).
#[must_use]
pub fn build_hellaswag_jdi(rows_file: &Value, max_rows: usize) -> Suite {
    let keys: Vec<String> = HELLASWAG_JDI_KEYS
        .iter()
        .map(|k| (*k).to_string())
        .collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(activity_label), Some(ctx), Some(endings), Some(label)) = (
            row_str(row, "activity_label"),
            row_str(row, "ctx"),
            row.get("endings").and_then(Value::as_array),
            row_i64(row, "label"),
        ) else {
            continue;
        };
        if endings.len() != keys.len() {
            continue;
        }
        let Some(idx) = usize::try_from(label).ok() else {
            continue;
        };
        if idx >= keys.len() {
            continue;
        }
        let descs: Vec<Option<String>> = endings
            .iter()
            .map(|e| e.as_str().map(str::to_string))
            .collect();
        if descs.iter().any(Option::is_none) {
            continue;
        }
        cases.push(SuiteCase {
            id: format!("hellaswag_jdi:{pos}"),
            // key order activity_label then ctx — the serialized state bytes
            // depend on it (§1.3, the xnli premise→hypothesis law)
            state: json!({ "activity_label": activity_label, "ctx": ctx }),
            questions: vec![choice_q(
                "ending",
                "Which ending most plausibly continues `ctx`?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "hellaswag_jdi",
        cases,
        option_counts_note: "4 fixed positional options [1..4] — the ending TEXTS ride the \
                             criteria descriptions (the JDI positional-wire convention); the \
                             eval sample is HASH-ORDERED (fnv1a64 over `ind`, ascending, first \
                             test_cap) because the validation file clusters by activity_label — \
                             a first-N cap would read a handful of activities (Plan 012, \
                             verdict round 1)",
    }
}

/// Plan 012 A3 — `anli_jdi` (facebook/anli, config `plain_text`, the
/// three-way union of `test_r1`+`test_r2`+`test_r3` — 3200 rows, read by
/// the comma-list `eval_split`): the SAME 3-choice wire as
/// [`build_xnli_en`], copied verbatim — ANLI's `label` ClassLabel order is
/// [entailment, neutral, contradiction], the XNLI_KEYS order, so the index
/// identity holds and the board's macro-F1 stays clean (real class labels,
/// not positions). The eval envelope arrives PRE-CONCATENATED
/// (r1→r2→r3, `load_rows`'s comma-list order), so case ids are positions
/// in the union.
#[must_use]
pub fn build_anli_jdi(rows_file: &Value, max_rows: usize) -> Suite {
    const NLI_CRIT: [(&str, &str); 3] = [
        ("entailment", "the premise implies the hypothesis is true"),
        (
            "neutral",
            "the premise neither implies nor contradicts the hypothesis",
        ),
        (
            "contradiction",
            "the premise implies the hypothesis is false",
        ),
    ];
    debug_assert_eq!(
        NLI_CRIT.len(),
        XNLI_KEYS.len(),
        "anli shares the xnli key consts — they must stay in sync"
    );
    let keys: Vec<String> = NLI_CRIT.iter().map(|(k, _)| (*k).to_string()).collect();
    let descs: Vec<Option<String>> = NLI_CRIT
        .iter()
        .map(|(_, d)| Some((*d).to_string()))
        .collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(premise), Some(hypothesis), Some(label)) = (
            row_str(row, "premise"),
            row_str(row, "hypothesis"),
            row_i64(row, "label"),
        ) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("anli_jdi:{pos}"),
            // key order premise then hypothesis — the serialized state bytes
            // depend on it (§1.3); identical to build_xnli_en's state shape.
            state: json!({ "premise": premise, "hypothesis": hypothesis }),
            questions: vec![choice_q(
                "relation",
                "What is the relationship between `premise` and `hypothesis`?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 3],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "anli_jdi",
        cases,
        option_counts_note: "3 fixed options in ClassLabel order [entailment, neutral, \
                             contradiction] — the XNLI_KEYS order verbatim (the index \
                             identity holds, macro-F1 clean)",
    }
}

/// Plan 012 A4 — `mmlupro_jdi` (TIGER-Lab/MMLU-Pro, config `default`, split
/// `test` — 12032 rows): VARIABLE option count (4..10), keys are the LETTERS
/// this case's options fill, IN ORDER ("A".. — the board's own letter
/// convention), descs = the option texts; gold = `answer_index`. Rows
/// missing a field, with fewer than two options, more options than letters,
/// a non-string option, or a gold beyond the presented options are skipped
/// (the missing-field law). No train split exists — the 70-row validation
/// split (the few-shot prompt pool) is fetched AS the corpus/cal pool, so
/// the A0 floor on this suite reads corpus-thin BY CONSTRUCTION (disclosed
/// here and in the registry/manifest).
#[must_use]
pub fn build_mmlupro_jdi(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(question), Some(category), Some(options), Some(answer_index)) = (
            row_str(row, "question"),
            row_str(row, "category"),
            row.get("options").and_then(Value::as_array),
            row_i64(row, "answer_index"),
        ) else {
            continue;
        };
        if options.len() < 2 || options.len() > MMLUPRO_JDI_LETTERS.len() {
            continue;
        }
        let Some(idx) = usize::try_from(answer_index).ok() else {
            continue;
        };
        if idx >= options.len() {
            continue;
        }
        let keys: Vec<String> = (0..options.len())
            .map(|i| MMLUPRO_JDI_LETTERS[i].to_string())
            .collect();
        let descs: Vec<Option<String>> = options
            .iter()
            .map(|o| o.as_str().map(str::to_string))
            .collect();
        if descs.iter().any(Option::is_none) {
            continue;
        }
        cases.push(SuiteCase {
            id: format!("mmlupro_jdi:{pos}"),
            // key order question then category — the serialized state bytes
            // depend on it (§1.3)
            state: json!({ "question": question, "category": category }),
            questions: vec![choice_q(
                "answer",
                "Which option answers `question`?",
                &keys,
                Some(descs),
            )],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; keys.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "mmlupro_jdi",
        cases,
        option_counts_note: "per-case 4..10 options keyed A.. by position (the board's own \
                             letter convention) — corpus/cal pool is the 70-row validation \
                             split (no train split exists), so the corpus is starved BY \
                             CONSTRUCTION; the eval sample is HASH-ORDERED (the house fold \
                             over `question_id` — NOT canonical fnv1a64, see \
                             jdi_row_identity_hash / Issue 088 — ascending, first test_cap) \
                             because the test file clusters by subject — a first-N cap would \
                             read a handful of subjects (Plan 012, verdict round 1)",
    }
}

// ── Thai probe suites (Plan 003 T3.1/T3.2 — opt-in only, never a default-run
// member: the G-ISO-2 non-contamination law, `named_only: true` in the
// registry) ─────────────────────────────────────────────────────────────────

/// Plan 003 T3.2 — `thai_wisesight` (pythainlp/wisesight_sentiment, config
/// `wisesight_sentiment`): 4-class Thai sentiment choice. Fixed options in
/// ClassLabel order [pos, neu, neg, q] — the fetch layer verifies
/// `features.category.names` (the ag_news VERIFY-AT-PORT law; the verified
/// order is pinned in dataset_manifest.md). Gold = the int `category`.
#[must_use]
pub fn build_thai_wisesight(rows_file: &Value, max_rows: usize) -> Suite {
    const CRIT: [(&str, &str); 4] = [
        ("pos", "positive sentiment"),
        ("neu", "neutral statement"),
        ("neg", "negative sentiment"),
        ("q", "a question"),
    ];
    debug_assert_eq!(
        CRIT.len(),
        WISESIGHT_KEYS.len(),
        "wisesight key consts must stay in sync"
    );
    let keys: Vec<String> = CRIT.iter().map(|(k, _)| (*k).to_string()).collect();
    let descs: Vec<Option<String>> = CRIT.iter().map(|(_, d)| Some((*d).to_string())).collect();
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(label)) = (row_str(row, "texts"), row_i64(row, "category")) else {
            continue;
        };
        cases.push(SuiteCase {
            id: format!("thai_wisesight:{pos}"),
            state: json!({ "text": text }),
            questions: vec![choice_q(
                "sentiment",
                "What sentiment does `text` express?",
                &keys,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx: label as usize,
                soft: vec![0.0; 4],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "thai_wisesight",
        cases,
        option_counts_note: "4 fixed options in ClassLabel order [pos, neu, neg, q] — \
                             fetch layer verifies features.category.names",
    }
}

/// Plan 003 T3.2 — `thai_sib200` (Davlan/sib200, config `tha_Thai`): 7-way
/// Thai topical choice. `category` arrives as a STRING (no ClassLabel), so
/// the option universe derives from the data exactly like banking77:
/// `sorted(unique(category))` over ALL rows on disk; gold = the key position.
/// The engine's domains are the same string keys (the registry's default
/// option-key-union branch), which the train docs' category strings bind to
/// directly.
#[must_use]
pub fn build_thai_sib200(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut labels: Vec<String> = Vec::new();
    for row in &all {
        if let Some(c) = row_str(row, "category")
            && !labels.iter().any(|l| l == c)
        {
            labels.push(c.to_string());
        }
    }
    labels.sort();
    let descs: Vec<Option<String>> = vec![None; labels.len()];
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let (Some(text), Some(category)) = (row_str(row, "text"), row_str(row, "category")) else {
            continue;
        };
        let idx = labels
            .iter()
            .position(|l| l == category)
            .unwrap_or_else(|| panic!("thai_sib200: row category {category:?} not in key set"));
        cases.push(SuiteCase {
            id: format!("thai_sib200:{pos}"),
            state: json!({ "text": text }),
            questions: vec![choice_q(
                "topic",
                "Which topic does `text` belong to?",
                &labels,
                Some(descs.clone()),
            )],
            gold: vec![GoldAnswer {
                idx,
                soft: vec![0.0; labels.len()],
                gold_score: None,
            }],
        });
    }
    Suite {
        name: "thai_sib200",
        cases,
        option_counts_note: "topic options derived from sorted unique category strings \
                             (SIB-200; the whole 204-row test split presents all 7)",
    }
}

// ── typed-decisions (§3.1) ──────────────────────────────────────────────────

/// A dataset column that arrives as a JSON string (or, tolerantly, already
/// parsed): parse the string, Null on malformed (the row is then skipped —
/// the reference would crash; the runner's count floors guard).
fn parse_json_string_or_value(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

fn qdef_kind(qdef: &Value) -> Option<QKind> {
    match qdef.get("type").and_then(Value::as_str)? {
        "choice" => Some(QKind::Choice),
        "score" => Some(QKind::Score),
        "noul" => Some(QKind::Noul),
        _ => None,
    }
}

/// §3.1 gold mapping for one question (notebook cell 12 verbatim).
/// `probs = g.get("probabilities", {})` may be ABSENT — every per-key read
/// defaults to 0.0 (or the documented noul fallbacks).
fn gold_answer(kind: QKind, qdef: &Value, g: &Value) -> Option<GoldAnswer> {
    let probs = g.get("probabilities").and_then(Value::as_object);
    let prob_of = |key: &str| -> f64 {
        probs
            .and_then(|p| p.get(key))
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    match kind {
        QKind::Choice => {
            let keys = choice_keys(qdef.get("criteria")?)?;
            let label = py_str(g.get("label")?);
            // position of str(gold.label) in the criteria KEY order
            let idx = keys.iter().position(|k| *k == label)?;
            let soft = keys.iter().map(|k| prob_of(k)).collect();
            Some(GoldAnswer {
                idx,
                soft,
                gold_score: None,
            })
        }
        QKind::Noul => {
            let is_true = py_str(g.get("label")?).to_lowercase() == "true";
            // p_true = probabilities["true"] else gold.noul else 0.5
            let p_true = probs
                .and_then(|p| p.get("true"))
                .and_then(Value::as_f64)
                .or_else(|| g.get("noul").and_then(Value::as_f64))
                .unwrap_or(0.5);
            Some(GoldAnswer {
                idx: usize::from(is_true),
                soft: vec![1.0 - p_true, p_true],
                gold_score: None,
            })
        }
        QKind::Score => {
            let n = qdef.get("criteria")?.as_array()?.len();
            let label = value_as_i64(g.get("label")?)?;
            let idx = usize::try_from(label).ok()?;
            // Issue 125 (the zed-08a67a53@m3 corpus-forensics fold): a
            // level outside the question's own criteria space refuses the
            // QUESTION (the builder's documented per-question skip) — the
            // engine lanes' per-question probs can never be asked to hold
            // it. Unguarded, a stale/hostile dataset mints an out-of-space
            // gold idx and every engine lane panics in `hard_metrics`.
            // Byte-identical on conforming corpora (any suite carrying one
            // would panic those lanes today).
            if idx >= n {
                return None;
            }
            let soft: Vec<f64> = (0..n).map(|i| prob_of(&i.to_string())).collect();
            // gold_score = float(gold.score) else float(label)
            let gold_score = g
                .get("score")
                .and_then(value_as_f64)
                .or_else(|| g.get("label").and_then(value_as_f64));
            Some(GoldAnswer {
                idx,
                soft,
                gold_score,
            })
        }
    }
}

#[cfg(test)]
mod gold_answer_tests {
    use super::*;

    fn score_qdef(levels: usize) -> Value {
        serde_json::json!({ "type": "score", "instructions": "rate", "criteria": (
            (0..levels).map(|i| serde_json::json!(format!("l{i}"))).collect::<Vec<_>>()
        ) })
    }

    #[test]
    fn score_gold_outside_its_own_criteria_space_refuses_the_question() {
        // Issue 125 fold (zed-08a67a53@m3's forensics): a stale/hostile
        // row carrying a level at/above the question's own criteria length
        // skips the question — never an out-of-space gold idx the engine
        // lanes' per-question probs cannot hold.
        let qdef = score_qdef(4);
        let in_range = serde_json::json!({ "label": 3 });
        let out_of_range = serde_json::json!({ "label": 4 });
        let negative = serde_json::json!({ "label": -1 });
        assert!(gold_answer(QKind::Score, &qdef, &in_range).is_some());
        assert!(gold_answer(QKind::Score, &qdef, &out_of_range).is_none());
        assert!(gold_answer(QKind::Score, &qdef, &negative).is_none());
        // The same row resolves against a 5-level head — the skip is
        // per-question-space, not a global score rule (the
        // security_incidents.severity 4×100 + 5×100 heterogeneity is
        // legal by construction).
        let qdef5 = score_qdef(5);
        assert!(gold_answer(QKind::Score, &qdef5, &out_of_range).is_some());
    }
}

/// §3.1 typed-decisions — ALL rows carry the case's question set; questions
/// iterate in the parsed dict's INSERTION order (`preserve_order`), and
/// questions/gold are built pairwise so the parallel vectors stay aligned.
/// Per-row divergences from the Python (documented): a malformed
/// `questions`/`gold` string skips the row; a question with no gold entry, a
/// non-string instruction, or an unresolvable gold mapping skips that
/// question only.
#[must_use]
pub fn build_typed_decisions(rows_file: &Value, max_rows: usize) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let Some(workflow) = row_str(row, "workflow") else {
            continue;
        };
        // state: JSON string → parse; parse failure → the raw string AS the
        // state (spec `try: json.loads except: pass`)
        let state = match row.get("state") {
            Some(Value::String(s)) => {
                serde_json::from_str(s).unwrap_or_else(|_| Value::String(s.clone()))
            }
            Some(other) => other.clone(),
            None => continue,
        };
        let questions_v = row.get("questions").map(parse_json_string_or_value);
        let gold_v = row.get("gold").map(parse_json_string_or_value);
        let (Some(qmap), Some(gmap)) = (
            questions_v.as_ref().and_then(Value::as_object),
            gold_v.as_ref().and_then(Value::as_object),
        ) else {
            continue;
        };

        let mut questions = Vec::new();
        let mut gold = Vec::new();
        for (qid, qdef) in qmap {
            let Some(g) = gmap.get(qid) else {
                continue;
            };
            let Some(kind) = qdef_kind(qdef) else {
                continue;
            };
            let Some(instructions) = qdef.get("instructions").and_then(Value::as_str) else {
                continue;
            };
            let Some(answer) = gold_answer(kind, qdef, g) else {
                continue;
            };
            // criteria: dict for choice (normalize a list per §1.2), array
            // for score, Null for noul (its descriptions are dropped in this
            // slice — the lane layer renders the fixed [false, true] text)
            let criteria = match (kind, qdef.get("criteria")) {
                (QKind::Noul, _) => Value::Null,
                (QKind::Choice, Some(Value::Array(a))) => {
                    let mut m = Map::new();
                    for v in a {
                        m.insert(py_str(v), Value::Null);
                    }
                    Value::Object(m)
                }
                (_, Some(c)) => c.clone(),
                (_, None) => Value::Null,
            };
            questions.push(SuiteQuestion {
                qid: qid.clone(),
                kind,
                instructions: instructions.to_string(),
                criteria,
            });
            gold.push(answer);
        }
        if questions.is_empty() {
            continue;
        }
        cases.push(SuiteCase {
            id: format!("{workflow}:{pos}"),
            state,
            questions,
            gold,
        });
    }
    Suite {
        name: "typed_decisions",
        cases,
        option_counts_note: "variable per row (choice/score/noul mixed); question order = \
                             parsed insertion order; choice criteria object order IS the \
                             label order",
    }
}

/// The option-conditioned fit events (issue 038 T7b): for every scorable
/// train question, `(question id, gold option key, raw state string)` —
/// the same parse rules as [`build_typed_decisions`] (per-question skips;
/// the row-level workflow filter is deliberately NOT applied: a train row
/// that never becomes a case is still train data for the tables, which is
/// exactly what the probe validated). The option spelling is the engine's
/// own: choice keys verbatim, score levels via the same `Value → String`
/// rule [`engine_request`](super::runner::engine_request) uses, noul as
/// the internal `[yes, no]` candidates (gold `true` → `yes`).
#[cfg(feature = "option_cond")]
#[must_use]
pub fn typed_gold_events(rows_file: &Value) -> Vec<(String, String, String)> {
    let all = rows_of(rows_file);
    let mut out = Vec::with_capacity(all.len());
    for row in &all {
        let Some(state_raw) = row_str(row, "state") else {
            continue;
        };
        let questions_v = row.get("questions").map(parse_json_string_or_value);
        let gold_v = row.get("gold").map(parse_json_string_or_value);
        let (Some(qmap), Some(gmap)) = (
            questions_v.as_ref().and_then(Value::as_object),
            gold_v.as_ref().and_then(Value::as_object),
        ) else {
            continue;
        };
        for (qid, qdef) in qmap {
            let Some(g) = gmap.get(qid) else {
                continue;
            };
            let Some(kind) = qdef_kind(qdef) else {
                continue;
            };
            let Some(answer) = gold_answer(kind, qdef, g) else {
                continue;
            };
            let option = match kind {
                QKind::Noul => if answer.idx == 1 { "yes" } else { "no" }.to_string(),
                QKind::Choice => {
                    let Some(crit) = qdef.get("criteria") else {
                        continue;
                    };
                    let Some(keys) = choice_keys(crit) else {
                        continue;
                    };
                    match keys.get(answer.idx) {
                        Some(k) => k.clone(),
                        None => continue,
                    }
                }
                QKind::Score => {
                    let Some(levels) = qdef.get("criteria").and_then(Value::as_array) else {
                        continue;
                    };
                    match levels.get(answer.idx) {
                        Some(Value::String(s)) => s.clone(),
                        Some(other) => other.to_string(),
                        None => continue,
                    }
                }
            };
            out.push((qid.clone(), option, state_raw.to_string()));
        }
    }
    out
}

// ── corpus helpers (modelless lane train rows) ──────────────────────────────

/// One train row for the modelless lane's corpus.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrainDoc {
    pub label: String,
    pub text: String,
}

/// The per-row LABEL rule of [`train_docs`] — one rule, two consumers: the
/// corpus builder and the cap-selection stratification (which must label
/// rows exactly as the corpora would, or the round-robin buckets the wrong
/// rows).
#[must_use]
pub fn train_row_label(suite: &str, row: &Value) -> Option<String> {
    match suite {
        "massive_intent_en" => row_str(row, "label_text").map(str::to_string),
        // Plan 003 Thai probe suites: the label column is `category` on
        // both — an int ClassLabel on wisesight, a plain string on sib200.
        // Issue 077: wisesight's int maps through the OPTION-KEY spelling
        // (the engine's domain names) — see the AG_NEWS_KEYS doc.
        "thai_wisesight" => row_i64(row, "category")
            .and_then(|l| WISESIGHT_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        "thai_sib200" => row_str(row, "category").map(str::to_string),
        "typed_decisions" => row_str(row, "workflow").map(str::to_string),
        // Plan 010 S1MB: the corpus label = the gold KEY string at the
        // row's gold position (choice: the option key; score: the level-
        // index string; noul: "false"/"true") — the same spelling the
        // option-key union (choice/score) and the noul-exempt branch read.
        "s1mb_choice" | "s1mb_noul" | "s1mb_score" => {
            let (Some(keys), Some(gold_idx)) = (
                row.get("question")
                    .and_then(|q| q.get("keys"))
                    .and_then(Value::as_array),
                row.get("question")
                    .and_then(|q| q.get("gold_idx"))
                    .and_then(Value::as_u64),
            ) else {
                return None;
            };
            keys.get(gold_idx as usize)
                .and_then(Value::as_str)
                .map(str::to_string)
        }
        // mteb/banking77 carries label_text (the option-key source — the
        // STRIPPED form, so the corpora bind to the engine's option-key
        // domains); int label as the fallback for a PolyAI-shaped row.
        "banking77" => match row_str(row, "label_text") {
            Some(t) => Some(t.replace('_', " ")),
            None => row_i64(row, "label").map(|l| l.to_string()),
        },
        // Issue 114 T2: CLINC150's int ClassLabel maps through CLINC150_KEYS
        // (the same content-binding law as ag_news/emotion — the label
        // column is `intent`, and an out-of-range index fails the rule and
        // the row drops, exactly like a malformed label).
        "clinc150" => row_i64(row, "intent")
            .and_then(|l| CLINC150_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        // Issue 114 T7: RAGTruth's TWO row schemas encode the same binary
        // class — the EVAL rows carry `score` (1 = ≥1 annotated span), the
        // POOL/CAL rows (the wandb-style train projection) carry
        // `hallucination_labels_processed` = {"evident_conflict": N,
        // "baseless_info": N} where ANY positive count = the
        // "hallucinated" class. The slice-integrity audit labels every
        // slice through THIS one rule, so it must read both — an eval row
        // that fell through to the pool arm would label None and the
        // coverage law would refuse the suite.
        "ragtruth" => {
            if let Some(s) = row_i64(row, "score") {
                if s != 0 && s != 1 {
                    return None;
                }
                return Some(if s == 1 { "hallucinated" } else { "grounded" }.to_string());
            }
            let counts = row
                .get("hallucination_labels_processed")
                .and_then(Value::as_object);
            let counts = counts?;
            let any_span = counts.values().any(|v| v.as_i64().is_some_and(|n| n > 0));
            Some(if any_span { "hallucinated" } else { "grounded" }.to_string())
        }
        // Issue 114 T9: the fetched pair rows carry `choice` already in
        // the option-KEY spelling (the wanli pattern — the recorded
        // transform flattened both splits to one schema), so no index
        // mapping is needed; an unknown string fails the rule and the
        // row drops, like a malformed label.
        "contractnli" => row_str(row, "choice").map(str::to_string),
        // Issue 114 T10: iSarcasmEval's binary 0/1 maps through
        // ISARCASM_KEYS position (the content binding — index 1 = the
        // sarcastic class, the same side the metric reads); an
        // out-of-range label fails the rule and the row drops, exactly
        // like a malformed label.
        "isarcasmeval" => row_i64(row, "sarcastic")
            .and_then(|l| ISARCASM_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        // Issue 077: the int-ClassLabel choice suites name their engine
        // domains by the OPTION KEY at the class index (content binding —
        // the doc comment on AG_NEWS_KEYS). The class index must be in
        // range: an out-of-range label fails the rule and the row drops,
        // exactly like a malformed label (the builders' count floors are
        // the loud guard against a drifted fetch).
        "ag_news" => row_i64(row, "label")
            .and_then(|l| AG_NEWS_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        "emotion" | "emotion_syn" => row_i64(row, "label")
            .and_then(|l| EMOTION_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        "xnli_en" | "xnli_en_val" => row_i64(row, "label")
            .and_then(|l| XNLI_KEYS.get(l as usize))
            .map(|k| (*k).to_string()),
        // Issue 080: WANLI's label column is `gold`, already the option-KEY
        // string (entailment/neutral/contradiction) — the same spelling the
        // engine domains carry, so no index mapping is needed here (the
        // builder maps it through XNLI_KEYS position). An unknown gold
        // string fails the rule and the row drops, like a malformed int.
        "wanli_en" => row_str(row, "gold").map(str::to_string),
        // Plan 012 (the JDI panel): the four tranche-1 suites bind corpora
        // to the OPTION-KEY spelling the engine domains carry (the Issue-077
        // content binding) — each arm maps the row's gold through the SAME
        // key order the builder presents, and an out-of-range gold fails the
        // rule (the row drops, like a malformed label).
        "winogrande_jdi" => row_i64(row, "answer")
            .and_then(|a| a.checked_sub(1).and_then(|i| usize::try_from(i).ok()))
            .and_then(|i| WINOGRANDE_JDI_KEYS.get(i))
            .map(|k| (*k).to_string()),
        "hellaswag_jdi" => row_i64(row, "label")
            .and_then(|l| usize::try_from(l).ok())
            .and_then(|i| HELLASWAG_JDI_KEYS.get(i))
            .map(|k| (*k).to_string()),
        "anli_jdi" => row_i64(row, "label")
            .and_then(|l| usize::try_from(l).ok())
            .and_then(|i| XNLI_KEYS.get(i))
            .map(|k| (*k).to_string()),
        "mmlupro_jdi" => row_i64(row, "answer_index")
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| MMLUPRO_JDI_LETTERS.get(i))
            .map(|k| (*k).to_string()),
        _ => row_i64(row, "label").map(|l| l.to_string()),
    }
}

/// The label-stratified cap-selection slices (Issue 013 lever-1 protocol
/// plumb). The registry cal slice — the FIRST `cal_cap` train rows — is
/// label-clustered by construction: the mirrors store rows label-grouped,
/// so the first 200 rows span 2/4 labels for ag_news and 2/32 for
/// banking77 (measured 2026-09-24), and cal ACCURACY on it reads
/// chance-level, which cannot rank corpus caps (the first selection run
/// picked cap 8 for ag_news — the sweep's worst test reading). The
/// selection front instead round-robins one row per label per round over
/// the rows BEYOND the cal prefix (`pool_from..`), in the engine's label
/// order, up to `budget` rows — deterministic (fixed order, no RNG).
///
/// Returns the front envelope (the selection cases' source) plus the whole
/// train envelope with the front FIRST: the builders derive their option
/// universe from ALL rows on disk, so passing the permuted envelope keeps
/// the selection questions' option set identical to the registry cal
/// slice's. The rows in the front are members of the corpus pool region,
/// so the caller must exclude their texts from the selection corpora
/// (content-exclusion) — a selection case must never score against its
/// own text.
pub struct SelectionSlices {
    /// The stratified front envelope (≤ `budget` rows).
    pub front: Value,
    /// front rows first, then every other train row in original order.
    pub permuted: Value,
    /// Rows in the front (= the `max_rows` the builders must see).
    pub n_picks: usize,
}

#[must_use]
pub fn stratified_selection_slices(
    train_rows_file: &Value,
    suite: &str,
    labels: &[String],
    pool_from: usize,
    budget: usize,
) -> SelectionSlices {
    let rows = rows_of(train_rows_file);
    // Per-label row indices in pool order. Rows whose label falls outside
    // the engine's label universe (or fails the label rule) never pick —
    // the corpora cannot contain them either.
    let mut by_label: Vec<Vec<usize>> = vec![Vec::new(); labels.len()];
    for (ri, row) in rows.iter().enumerate().skip(pool_from) {
        if let Some(l) = train_row_label(suite, row)
            && let Some(li) = labels.iter().position(|x| *x == l)
        {
            by_label[li].push(ri);
        }
    }
    let picks = round_robin_picks(&by_label, budget);
    let features = train_rows_file.get("features");
    let wrap = |idxs: &[usize]| wrap_rows(&rows, idxs, features);
    let mut rest: Vec<usize> = (0..rows.len()).filter(|ri| !picks.contains(ri)).collect();
    let mut permuted_idx = picks.clone();
    permuted_idx.append(&mut rest);
    SelectionSlices {
        front: wrap(&picks),
        permuted: wrap(&permuted_idx),
        n_picks: picks.len(),
    }
}

/// The round-robin label-cyclic index picks over per-label index lists —
/// the stratified-front core shared by the Issue-013 selection slices and
/// the Issue-039 test/cal splits. Deterministic by construction: fixed
/// label order, dataset order within each label, no RNG.
fn round_robin_picks(by_label: &[Vec<usize>], budget: usize) -> Vec<usize> {
    let mut cursors = vec![0usize; by_label.len()];
    let mut picks: Vec<usize> = Vec::with_capacity(budget);
    if budget > 0 {
        loop {
            let mut took_any = false;
            let mut exhausted = true;
            for (li, idxs) in by_label.iter().enumerate() {
                if cursors[li] < idxs.len() {
                    exhausted = false;
                    picks.push(idxs[cursors[li]]);
                    cursors[li] += 1;
                    took_any = true;
                    if picks.len() >= budget {
                        break;
                    }
                }
            }
            if picks.len() >= budget || !took_any || exhausted {
                break;
            }
        }
    }
    picks
}

/// Envelope re-wrap of picked row indices (row_idx re-enumerated 0..n —
/// the builders read `.rows[i].row`, never the original index).
fn wrap_rows(rows: &[&Value], idxs: &[usize], features: Option<&Value>) -> Value {
    let wrapped: Vec<Value> = idxs
        .iter()
        .enumerate()
        .map(|(i, &ri)| serde_json::json!({ "row_idx": i, "row": rows[ri] }))
        .collect();
    // Issue 114 T2: thread the source envelope's features block through so
    // builders that VERIFY-AT-PORT against ClassLabel names (build_clinc150,
    // the PolyAI banking77 shape) can read them from a SPLIT envelope, not
    // just the raw fetch page. Inert for every other consumer — rows_of
    // reads `.rows`, and an absent features key means None here.
    match features {
        Some(f) => serde_json::json!({ "features": f, "rows": wrapped }),
        None => serde_json::json!({ "rows": wrapped }),
    }
}

/// A label-stratified split of a row envelope (Issue 039 T2).
#[derive(Debug, Clone, PartialEq)]
pub struct StratSplit {
    /// The stratified front envelope (≤ `budget` rows, round-robin over
    /// the label universe; the identity envelope when `budget` is 0 or
    /// covers every row).
    pub front: Value,
    /// The complement, in original envelope order (the Issue-039 corpus
    /// pool's source: cal rows excluded by CONSTRUCTION, not position).
    pub rest: Value,
    /// Rows in the front (= the case count the builders produce).
    pub n_picks: usize,
}

/// Label-stratified split of a row envelope: `front` = round-robin one row
/// per label per round over the WHOLE split (first-appearance label order,
/// dataset order within each label), up to `budget` rows; `rest` = every
/// row not picked, in original order.
///
/// Why: the first-N test sample is a label PREFIX on label-sorted mirrors —
/// banking77's 500 first rows spanned 13 of 77 labels, massive's 300 spanned
/// 30 of 60 (measured, Issue 039) — so every lane scored a non-representative
/// slice and the questions' remaining options carried only their self-doc
/// fallback corpus. The round-robin front spans every label proportionally.
/// Deterministic by construction (no RNG, no seed to record).
///
/// Identity law: `budget == 0` (= all rows) or `budget >= rows.len()`
/// returns the WHOLE envelope in original order — byte-identical to the
/// first-N law it replaces, so uncapped suites never move.
#[must_use]
pub fn stratified_split(rows_file: &Value, suite: &str, budget: usize) -> StratSplit {
    let rows = rows_of(rows_file);
    let features = rows_file.get("features");
    if budget == 0 || rows.len() <= budget {
        let all: Vec<usize> = (0..rows.len()).collect();
        return StratSplit {
            n_picks: rows.len(),
            front: wrap_rows(&rows, &all, features),
            rest: serde_json::json!({ "rows": [] }),
        };
    }
    // Plan 012 (verdict round 1): the two JDI-capped suites are CATEGORY-
    // CLUSTERED in file order (MMLU-Pro's test split groups by subject;
    // HellaSwag's validation groups by activity_label), so a gold-label
    // round-robin still reaches only the first few clusters. Their eval
    // sample is HASH-ORDERED instead: the house fold over the row's own
    // identity field (the same ungated fold as
    // [`crate::harness::runner::corpus_digest`] — `pub mod harness` is
    // blake3-free at --no-default-features), ascending, first `budget`.
    // ⚠ the house multiplier is NOT the FNV-1a 64 prime (Issue 088) —
    // deterministic and pin-stable, but canonical-fnv1a64 replication
    // will not reproduce these orders.
    // Deterministic across hosts/toolchains; the run's
    // cases_digest pins the resulting sample either way.
    if matches!(suite, "hellaswag_jdi" | "mmlupro_jdi") {
        let mut keyed: Vec<(u64, usize)> = rows
            .iter()
            .enumerate()
            .map(|(ri, row)| (jdi_row_identity_hash(suite, row), ri))
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let picks: Vec<usize> = keyed.into_iter().map(|(_, ri)| ri).take(budget).collect();
        let rest: Vec<usize> = (0..rows.len()).filter(|ri| !picks.contains(ri)).collect();
        return StratSplit {
            n_picks: picks.len(),
            front: wrap_rows(&rows, &picks, features),
            rest: wrap_rows(&rows, &rest, features),
        };
    }
    // Bucket by the row's own label, first appearance = label order. Rows
    // failing the label rule never build cases (the builders skip them), so
    // they stay in `rest` and never spend front budget.
    let mut label_order: Vec<String> = Vec::new();
    let mut label_idx: HashMap<String, usize> = HashMap::new();
    let mut by_label: Vec<Vec<usize>> = Vec::new();
    for (ri, row) in rows.iter().enumerate() {
        if let Some(l) = train_row_label(suite, row) {
            let li = match label_idx.get(&l) {
                Some(&li) => li,
                None => {
                    label_order.push(l.clone());
                    by_label.push(Vec::new());
                    label_idx.insert(l, by_label.len() - 1);
                    by_label.len() - 1
                }
            };
            by_label[li].push(ri);
        }
    }
    let picks = round_robin_picks(&by_label, budget);
    if picks.is_empty() {
        // No labeled rows at all: the round-robin has nothing to stratify —
        // the identity split (never produce an empty front over rows that
        // exist; the builders' own count floors govern what they skip).
        let all: Vec<usize> = (0..rows.len()).collect();
        return StratSplit {
            n_picks: rows.len(),
            front: wrap_rows(&rows, &all, features),
            rest: serde_json::json!({ "rows": [] }),
        };
    }
    let rest: Vec<usize> = (0..rows.len()).filter(|ri| !picks.contains(ri)).collect();
    StratSplit {
        n_picks: picks.len(),
        front: wrap_rows(&rows, &picks, features),
        rest: wrap_rows(&rows, &rest, features),
    }
}

/// Row identity for the hash-ordered JDI samples (Plan 012, verdict round
/// 1): the dataset's own unique id field — `question_id` for MMLU-Pro,
/// `ind` for HellaSwag — folded through the house FNV-1a 64 (ungated; the
/// same law as the corpus digest). A row missing its id field falls back to
/// its canonical serialized bytes, so a malformed row still lands
/// deterministically.
///
/// ⚠ **The house multiplier is NOT the FNV-1a 64 prime** (Issue 088
/// adjudication, 2026-10-14): the literal below is `0x0010_0000_01b3`
/// (2³⁶+435) — a digit transposition of the true prime `0x0100_0000_01b3`
/// (2⁴⁰+435) — and the offset is the standard FNV one. The fold is fully
/// deterministic and has pinned every recorded JDI sample + digest, but an
/// external replication with canonical fnv1a64 will NOT reproduce these
/// orders (`fold("9400") = 0x10b13a74d09bdec0` house vs `0x15109e34d09bdec0`
/// canonical — the regression vector below pins the house value). Changing
/// the multiplier would re-order every JDI sample and invalidate every
/// recorded number for them — a measured-wire break, deliberately NOT
/// taken; the constant stays and the docs name it.
pub(crate) fn jdi_row_identity_hash(suite: &str, row: &Value) -> u64 {
    let identity: String = match suite {
        "mmlupro_jdi" => row
            .get("question_id")
            .and_then(value_as_i64)
            .map(|v| v.to_string()),
        "hellaswag_jdi" => row.get("ind").and_then(value_as_i64).map(|v| v.to_string()),
        _ => None,
    }
    .unwrap_or_else(|| row.to_string());
    house_fold(&identity)
}

/// [`rows_of`] at crate visibility — the val_cal_carve helper (runner.rs)
/// consumes the same envelope the suite builders do.
#[cfg_attr(
    not(feature = "modelless"),
    allow(
        dead_code,
        reason = "the no-defaults posture compiles no in-crate caller — the consumer is the seat's val_cal_carve, whose own call chain runs through the modelless-gated posture internals; the helpers stay for the external seat consumer (riir-rethink esc_mammoth_items_fit) at the crate-visibility law"
    )
)]
pub(crate) fn rows_of_pub(file: &Value) -> Vec<&Value> {
    rows_of(file)
}

/// [`jdi_row_identity_hash`] at crate visibility — the val_cal_carve helper
/// re-derives the sample order to carve the held-out cal front.
#[cfg_attr(
    not(feature = "modelless"),
    allow(
        dead_code,
        reason = "the no-defaults posture compiles no in-crate caller — the consumer is the seat's val_cal_carve, whose own call chain runs through the modelless-gated posture internals; the helpers stay for the external seat consumer (riir-rethink esc_mammoth_items_fit) at the crate-visibility law"
    )
)]
pub(crate) fn jdi_row_identity_hash_pub(suite: &str, row: &Value) -> u64 {
    jdi_row_identity_hash(suite, row)
}

/// Issue 120's seat-path carve needs a suite-GENERIC row identity for the
/// overlap guard: `row_key`-shaped (the slice_guard law — the exact serde
/// bytes of the envelope's inner row), house-folded to u64. Distinct from
/// [`jdi_row_identity_hash`], which re-derives the SAMPLE ORDER (its
/// suite-keyed identity-field extraction is the order law for the two
/// hash-ordered JDI suites) — never use this function for ordering, and
/// never use the JDI hash for the overlap guard (a JDI suite's full-row
/// bytes and its identity field agree TODAY, but the guard must not
/// depend on that coincidence).
#[cfg_attr(
    not(feature = "modelless"),
    allow(
        dead_code,
        reason = "the no-defaults posture compiles no in-crate caller — the consumer is the seat's val_cal_carve, whose own call chain runs through the modelless-gated posture internals; the helpers stay for the external seat consumer (riir-rethink esc_mammoth_items_fit) at the crate-visibility law"
    )
)]
pub(crate) fn eval_row_identity_hash(row: &Value) -> u64 {
    house_fold(&serde_json::to_string(row).unwrap_or_else(|_| row.to_string()))
}

/// [`wrap_rows`] at crate visibility — the val_cal_carve helper re-wraps
/// its carved cal front into the envelope shape the builders consume.
#[cfg_attr(
    not(feature = "modelless"),
    allow(
        dead_code,
        reason = "the no-defaults posture compiles no in-crate caller — the consumer is the seat's val_cal_carve, whose own call chain runs through the modelless-gated posture internals; the helpers stay for the external seat consumer (riir-rethink esc_mammoth_items_fit) at the crate-visibility law"
    )
)]
pub(crate) fn wrap_rows_pub(rows: &[&Value], idxs: &[usize], features: Option<&Value>) -> Value {
    wrap_rows(rows, idxs, features)
}

/// The house FNV-1a 64 fold (the `jdi_row_identity_hash` multiplier law —
/// see that fn's doc for the Issue-088 transposition constant; the gsm8k
/// port reuses the SAME fold for its tiebreak + shuffle keys so the whole
/// suite rides one deterministic primitive).
fn house_fold(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in s.as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0010_0000_01b3);
    }
    h
}

/// The option count one suite question presents — k for the case-exact
/// chance fold (choice: the criteria entry count; score: the level array;
/// noul: always 2, `[false, true]`). A malformed criteria shape reads 0
/// and the metrics walk refuses loud. LIVES HERE (ungated) so the
/// home_appliance builder consumes it at the flag-OFF posture — the
/// runner (modelless-gated) re-exports this spelling; the issue-077
/// E0433 class fixed at the sink (2026-11-13).
pub(crate) fn question_option_count(q: &SuiteQuestion) -> usize {
    match q.kind {
        QKind::Choice => q.criteria.as_object().map_or(0, |m| m.len()),
        QKind::Score => q.criteria.as_array().map_or(0, |a| a.len()),
        QKind::Noul => 2,
    }
}

/// Train rows per suite. Label/text rules:
/// - `ag_news` / `emotion` / `sst5` / `banking77` / `prompt_injections` /
///   `thai_sib200`:
///   label = the per-suite [`train_row_label`] rule, text = the `text` field;
/// - `thai_wisesight`: label = `int(category).to_string()`, text = the
///   `texts` field (the dataset's own column spelling);
/// - `massive_intent_en`: label = `label_text`, text = `text`;
/// - `xnli_en`: label = the int mapped through [`XNLI_KEYS`] (the option-key
///   spelling — Issue 077's content binding; the pre-077
///   `int(label).to_string()` spelling is the defect riir-train Issue 708
///   repairs on the export side), text = premise + "\n" + hypothesis;
/// - `wanli_en`: label = the `gold` string (already the option-key
///   spelling), text = premise + "\n" + hypothesis;/// - `typed_decisions`: label = `workflow`, text = the raw state string AS
///   STORED (no reparse — the compression scorer works on the stored bytes).
///
/// An unknown suite name → empty vec (the caller decides whether that is an
/// error). Keyed on the `Suite::name` spellings above.
#[must_use]
pub fn train_docs(train_rows_file: &Value, suite: &str) -> Vec<TrainDoc> {
    let rows = rows_of(train_rows_file);
    match suite {
        "ag_news" | "emotion" | "emotion_syn" | "sst5" | "sst5_syn" | "prompt_injections"
        | "thai_sib200" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "text")?.to_string(),
                })
            })
            .collect(),
        // wisesight's text column is `texts`, not `text` — its own arm.
        "thai_wisesight" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "texts")?.to_string(),
                })
            })
            .collect(),
        "banking77" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "text")?.to_string(),
                })
            })
            .collect(),
        "massive_intent_en" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "text")?.to_string(),
                })
            })
            .collect(),
        // Issue 114 T2: the ladder's CLINC150 row — the banking77/massive
        // shape (one `text` column; the label maps through CLINC150_KEYS in
        // train_row_label, so the corpus domains carry the option-key
        // spelling).
        "clinc150" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "text")?.to_string(),
                })
            })
            .collect(),
        // Issue 114 T7: the RAGTruth corpus pool — the corpus text is the
        // RESPONSE alone (`output` in the pool rows; the discriminative
        // side — the context is shared per source article and would drown
        // the per-label signal in article noise), the label through
        // train_row_label's processed-counts arm.
        "ragtruth" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "output")?.to_string(),
                })
            })
            .collect(),
        // Issue 114 T9: the ContractNLI corpus pool — the corpus text is
        // the (contract, hypothesis) PAIR (the xnli pair-as-unit shape,
        // but with the contract FIRST: 17 hypotheses repeat across
        // documents, so the hypothesis alone cannot carry the signal —
        // the contract is exactly what flips the label; the ragtruth
        // response-alone rule does NOT transfer, disclosed in the
        // builder doc). The per-label caps (40/label) bound the ~10 KB
        // contracts to ≤120 docs.
        "contractnli" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: format!("{}\n{}", row_str(r, "contract")?, row_str(r, "hypothesis")?),
                })
            })
            .collect(),
        // Issue 114 T10: the iSarcasmEval corpus pool — the corpus text is
        // the TWEET alone (the author's own sarcastic label carries the
        // whole signal; the ragtruth response-alone rule transfers —
        // disclosed in the builder doc). The per-label caps (200/label)
        // heat both classes well (867/2,600 upstream).
        "isarcasmeval" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "text")?.to_string(),
                })
            })
            .collect(),
        "xnli_en" | "xnli_en_val" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: format!("{}\n{}", row_str(r, "premise")?, row_str(r, "hypothesis")?),
                })
            })
            .collect(),
        // Issue 080: the same pair-as-unit rule as xnli_en — WANLI's
        // premise/hypothesis columns are the corpus text.
        "wanli_en" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: format!("{}\n{}", row_str(r, "premise")?, row_str(r, "hypothesis")?),
                })
            })
            .collect(),
        // Plan 012 (the JDI panel): winogrande/hellaswag/mmlupro corpus
        // text is the query state's one meaningful content field (the
        // ag_news precedent); anli_jdi is the xnli pair-as-unit shape (the
        // state is byte-identical to xnli_en's).
        "winogrande_jdi" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "sentence")?.to_string(),
                })
            })
            .collect(),
        "hellaswag_jdi" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "ctx")?.to_string(),
                })
            })
            .collect(),
        "anli_jdi" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: format!("{}\n{}", row_str(r, "premise")?, row_str(r, "hypothesis")?),
                })
            })
            .collect(),
        "mmlupro_jdi" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "question")?.to_string(),
                })
            })
            .collect(),
        "typed_decisions" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "state")?.to_string(),
                })
            })
            .collect(),
        // Plan 010 S1MB: the same shape as typed_decisions — the corpus
        // text is the RAW state_json string, identical to what
        // serialize_state returns for the built case (zero drift).
        "s1mb_choice" | "s1mb_noul" | "s1mb_score" => rows
            .iter()
            .filter_map(|r| {
                Some(TrainDoc {
                    label: train_row_label(suite, r)?,
                    text: row_str(r, "state")?.to_string(),
                })
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Plan 010 — the S1MB lane (our-lanes scope, riir-train Issue 607): the
/// GENERIC builder over `scripts/s1mb_fetch_convert.py`'s converter rows.
/// One row = ONE judgment (case × decision, flattened at the converter) —
/// the universal single-question shape every lane consumes unchanged. The
/// state rides as the RAW state_json string (the typed_decisions row shape):
/// serialize_state passes it through verbatim, so corpus text == query state
/// text with zero re-serialization drift. Gold was mapped BY ID at the
/// converter (criteria order and target-ids order are independent in S1MB);
/// the builder trusts the row's gold_idx — the converter's zero-skip run is
/// the contract (26,269/26,269 mapped).
fn build_s1mb_kind(
    rows_file: &Value,
    max_rows: usize,
    name: &'static str,
    kind_want: &str,
) -> Suite {
    let all = rows_of(rows_file);
    let mut cases = Vec::new();
    for (pos, row) in sampled(&all, max_rows).iter().enumerate() {
        let Some(state) = row.get("state").and_then(Value::as_str) else {
            continue;
        };
        let Some(q) = row.get("question") else {
            continue;
        };
        let Some(qid) = q.get("qid").and_then(Value::as_str) else {
            continue;
        };
        let Some(kind) = q.get("kind").and_then(Value::as_str) else {
            continue;
        };
        if kind != kind_want {
            eprintln!("  [{name}] row {pos}: kind {kind:?} != {kind_want:?} — skipped");
            continue;
        }
        let Some(instructions) = q.get("instructions").and_then(Value::as_str) else {
            continue;
        };
        let Some(gold_idx) = q.get("gold_idx").and_then(Value::as_u64) else {
            continue;
        };
        let Some(case_id) = row.get("case_id").and_then(Value::as_str) else {
            continue;
        };
        let kind = match kind {
            "choice" => QKind::Choice,
            "score" => QKind::Score,
            _ => QKind::Noul,
        };
        let soft: Vec<f64> = q
            .get("soft")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_f64()).collect())
            .unwrap_or_default();
        let gold_score = q.get("gold_score").and_then(Value::as_f64);
        let criteria = q.get("criteria").cloned().unwrap_or(Value::Null);
        cases.push(SuiteCase {
            id: format!("{case_id}:{qid}"),
            state: Value::String(state.to_string()),
            questions: vec![SuiteQuestion {
                qid: qid.to_string(),
                kind,
                instructions: instructions.to_string(),
                criteria,
            }],
            gold: vec![GoldAnswer {
                idx: gold_idx as usize,
                soft,
                gold_score,
            }],
        });
    }
    Suite {
        name,
        cases,
        option_counts_note: "S1MB: variable per-question candidate sets (106 subsets, flattened one judgment per case); gold mapped by id at the converter",
    }
}

/// The three registry rows' entry points (Suite.name is &'static — the
/// kind dispatch rides the wrappers, one per converter suite dir).
#[must_use]
pub fn build_s1mb_choice(rows_file: &Value, max_rows: usize) -> Suite {
    build_s1mb_kind(rows_file, max_rows, "s1mb_choice", "choice")
}

#[must_use]
pub fn build_s1mb_noul(rows_file: &Value, max_rows: usize) -> Suite {
    build_s1mb_kind(rows_file, max_rows, "s1mb_noul", "noul")
}

#[must_use]
pub fn build_s1mb_score(rows_file: &Value, max_rows: usize) -> Suite {
    build_s1mb_kind(rows_file, max_rows, "s1mb_score", "score")
}

#[cfg(test)]
mod selection_slice_tests {
    //! Issue 013 lever-1 protocol plumb — the stratified selection front.

    use super::stratified_selection_slices;

    /// ag_news-shaped envelope: rows is a bare array of `{label, text}`.
    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        let wrapped: Vec<serde_json::Value> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| serde_json::json!({ "row_idx": i, "row": r }))
            .collect();
        serde_json::json!({ "rows": wrapped })
    }

    fn grouped_rows(labels: usize, per_label: usize) -> Vec<serde_json::Value> {
        let mut rows = Vec::with_capacity(labels);
        for label in 0..labels {
            for _ in 0..per_label {
                rows.push(serde_json::json!({
                    "label": label,
                    "text": format!("t{label}_{})", rows.len()),
                }));
            }
        }
        rows
    }

    fn front_labels(s: &super::SelectionSlices) -> Vec<String> {
        s.front
            .get("rows")
            .and_then(serde_json::Value::as_array)
            .unwrap()
            .iter()
            .map(|r| {
                r.get("row")
                    .unwrap()
                    .get("label")
                    .unwrap()
                    .as_i64()
                    .unwrap()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn round_robin_interleaves_labels_in_order() {
        // "sst5" — an int-label suite (train_row_label's default arm — the
        // option-key suites bind through the key consts since issue 077).
        let env = envelope(grouped_rows(3, 4));
        let labels: Vec<String> = (0..3).map(|i| i.to_string()).collect();
        let s = stratified_selection_slices(&env, "sst5", &labels, 0, 6);
        assert_eq!(s.n_picks, 6);
        assert_eq!(front_labels(&s), ["0", "1", "2", "0", "1", "2"]);
    }

    #[test]
    fn pool_from_skips_the_cal_prefix() {
        // rows 0..4 are the (label-clustered) cal prefix: label 0's WHOLE
        // block — the banking77 situation (the prefix holds labels the
        // pool region never sees again).
        let env = envelope(grouped_rows(3, 4));
        let labels: Vec<String> = (0..3).map(|i| i.to_string()).collect();
        let s = stratified_selection_slices(&env, "sst5", &labels, 4, 9);
        // Budget 9 is unfillable: the pool region carries only 8 rows
        // (labels 1 and 2, 4 each) — the front takes all 8 and never a
        // prefix row.
        assert_eq!(s.n_picks, 8);
        let seq = front_labels(&s);
        assert!(!seq.iter().any(|l| l == "0"));
        assert_eq!(seq.iter().filter(|l| *l == "1").count(), 4);
        assert_eq!(seq.iter().filter(|l| *l == "2").count(), 4);
    }

    #[test]
    fn rows_outside_the_label_universe_never_pick() {
        let mut rows = grouped_rows(2, 2);
        rows.push(serde_json::json!({ "label": 9, "text": "t9_0" }));
        let env = envelope(rows);
        let labels: Vec<String> = (0..2).map(|i| i.to_string()).collect();
        let s = stratified_selection_slices(&env, "sst5", &labels, 0, 10);
        assert_eq!(s.n_picks, 4); // the label-9 row is unpickable
        assert!(!front_labels(&s).iter().any(|l| l == "9"));
    }

    #[test]
    fn permuted_envelope_preserves_every_row() {
        let env = envelope(grouped_rows(3, 4));
        let labels: Vec<String> = (0..3).map(|i| i.to_string()).collect();
        let s = stratified_selection_slices(&env, "sst5", &labels, 0, 5);
        let permuted = s.permuted.get("rows").unwrap().as_array().unwrap();
        assert_eq!(permuted.len(), 12); // every row survives the permutation
        // The front IS the permuted envelope's head.
        let head: Vec<&serde_json::Value> = permuted[..s.n_picks]
            .iter()
            .map(|r| r.get("row").unwrap())
            .collect();
        let front: Vec<&serde_json::Value> = s
            .front
            .get("rows")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.get("row").unwrap())
            .collect();
        assert_eq!(head, front);
    }
}

#[cfg(test)]
mod stratified_split_tests {
    //! Issue 039 T2 — the label-stratified test/cal split.

    use super::stratified_split;

    /// ag_news-shaped envelope: rows is a bare array of `{label, text}`.
    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        let wrapped: Vec<serde_json::Value> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| serde_json::json!({ "row_idx": i, "row": r }))
            .collect();
        serde_json::json!({ "rows": wrapped })
    }

    /// Label-GROUPED rows (the mirror shape): `per` rows of each of
    /// `labels` labels, label blocks in first-appearance order.
    fn grouped_rows(labels: usize, per: usize) -> Vec<serde_json::Value> {
        (0..labels)
            .flat_map(|l| {
                (0..per)
                    .map(move |i| serde_json::json!({ "label": l, "text": format!("t{l}_{i}") }))
            })
            .collect()
    }

    fn front_texts(s: &super::StratSplit) -> Vec<String> {
        s.front
            .get("rows")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                r.get("row")
                    .unwrap()
                    .get("text")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect()
    }

    fn rest_texts(s: &super::StratSplit) -> Vec<String> {
        s.rest
            .get("rows")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                r.get("row")
                    .unwrap()
                    .get("text")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn front_spans_every_label_round_robin() {
        // 3 label blocks × 4 rows, budget 6 → 2 rows per label, cyclic.
        let s = stratified_split(&envelope(grouped_rows(3, 4)), "ag_news", 6);
        assert_eq!(s.n_picks, 6);
        assert_eq!(
            front_texts(&s),
            ["t0_0", "t1_0", "t2_0", "t0_1", "t1_1", "t2_1"]
        );
    }

    #[test]
    fn front_and_rest_partition_the_envelope_in_order() {
        let s = stratified_split(&envelope(grouped_rows(3, 4)), "ag_news", 6);
        let mut all = front_texts(&s);
        let mut rest = rest_texts(&s);
        all.append(&mut rest);
        all.sort();
        let mut want: Vec<String> = (0..3)
            .flat_map(|l| (0..4).map(move |i| format!("t{l}_{i}")))
            .collect();
        want.sort();
        assert_eq!(all, want);
        // rest preserves original (label-grouped) order.
        assert_eq!(
            rest_texts(&s),
            ["t0_2", "t0_3", "t1_2", "t1_3", "t2_2", "t2_3"]
        );
    }

    #[test]
    fn budget_zero_is_the_identity_split() {
        let s = stratified_split(&envelope(grouped_rows(3, 4)), "ag_news", 0);
        assert_eq!(s.n_picks, 12);
        assert_eq!(front_texts(&s).len(), 12);
        assert_eq!(rest_texts(&s).len(), 0);
    }

    #[test]
    fn budget_ge_rows_is_the_identity_split() {
        let s = stratified_split(&envelope(grouped_rows(3, 4)), "ag_news", 12);
        assert_eq!(s.n_picks, 12);
        // original order, not round-robin — the first-N law preserved.
        assert_eq!(front_texts(&s)[0], "t0_0");
        assert_eq!(front_texts(&s)[1], "t0_1");
    }

    #[test]
    fn unbalanced_labels_get_proportional_picks() {
        // banking77 shape: many labels, budget spanning all with a remainder
        // — every label picks at least once, no label more than one extra.
        // ("sst5" — an int-label suite; the option-key suites cap their
        // label universe at the key consts since issue 077.)
        let s = stratified_split(&envelope(grouped_rows(7, 2)), "sst5", 10);
        assert_eq!(s.n_picks, 10);
        let mut per_label: std::collections::HashMap<char, usize> =
            std::collections::HashMap::new();
        for t in front_texts(&s) {
            *per_label.entry(t.chars().nth(1).unwrap()).or_insert(0) += 1;
        }
        assert_eq!(per_label.len(), 7);
        assert!(per_label.values().all(|&n| (1..=2).contains(&n)));
    }

    #[test]
    fn unlabeled_rows_never_pick_and_stay_in_rest() {
        let mut rows = grouped_rows(2, 2);
        rows.push(serde_json::json!({ "text": "no_label" }));
        let s = stratified_split(&envelope(rows), "ag_news", 2);
        assert_eq!(s.n_picks, 2);
        assert!(!front_texts(&s).iter().any(|t| t == "no_label"));
        assert!(rest_texts(&s).contains(&"no_label".to_string()));
    }

    #[test]
    fn massive_label_rule_buckets_by_label_text() {
        // label_text rows (massive/label_text rule), first-appearance order.
        let rows = vec![
            serde_json::json!({ "label_text": "audio", "text": "a0" }),
            serde_json::json!({ "label_text": "play", "text": "p0" }),
            serde_json::json!({ "label_text": "audio", "text": "a1" }),
            serde_json::json!({ "label_text": "play", "text": "p1" }),
        ];
        let s = stratified_split(&envelope(rows), "massive_intent_en", 2);
        assert_eq!(front_texts(&s), ["a0", "p0"]);
    }

    #[test]
    fn mmlupro_jdi_sample_is_hash_ordered_not_first_n() {
        // The Bench-143/144 question, settled by execution: 30 rows with
        // question_ids 0..30, budget 5 — the picks must be the 5 SMALLEST
        // fnv1a64(decimal qid) hashes, NOT the first-N prefix, and a
        // TAIL append must be able to change the selection.
        let rows: Vec<serde_json::Value> = (0..30)
            .map(|i| serde_json::json!({ "question_id": i, "text": format!("t{i}") }))
            .collect();
        let s = stratified_split(&envelope(rows), "mmlupro_jdi", 5);
        assert_eq!(s.n_picks, 5);
        let picked: Vec<String> = front_texts(&s);
        // Recompute the expected set by the same hash law.
        let mut keyed: Vec<(u64, usize)> = (0..30)
            .map(|i| {
                let id = i.to_string();
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for &b in id.as_bytes() {
                    h ^= u64::from(b);
                    h = h.wrapping_mul(0x0010_0000_01b3);
                }
                (h, i)
            })
            .collect();
        keyed.sort();
        let want: Vec<String> = keyed.iter().take(5).map(|(_, i)| format!("t{i}")).collect();
        assert_eq!(picked, want, "the mmlupro sample must be hash-ordered");
        // And it is definitively not the first-N prefix (t0..t4) unless the
        // hash order says so — assert against the trivial law explicitly.
        let first_n: Vec<String> = (0..5).map(|i| format!("t{i}")).collect();
        assert_ne!(
            picked, first_n,
            "hash order must not coincide with file order here"
        );
    }

    /// Issue 088 adjudication (2026-10-14): the house fold's multiplier is
    /// `0x0010_0000_01b3` (2³⁶+435) — a digit transposition of the true
    /// FNV-1a 64 prime `0x0100_0000_01b3` — and the offset is standard.
    /// These vectors pin the HOUSE law so (a) external replication can
    /// reproduce it, and (b) any future "fix the prime" move fails loud
    /// here before it silently re-orders every JDI sample and invalidates
    /// every recorded JDI number and digest (the measured-wire break the
    /// adjudication declined to take).
    #[test]
    fn house_fold_known_vectors_not_canonical_fnv1a64() {
        let fold = |s: &str| {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for &b in s.as_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0010_0000_01b3);
            }
            h
        };
        assert_eq!(fold(""), 0xcbf2_9ce4_8422_2325, "empty folds to the offset");
        // The Issue-088 discovery vector: canonical fnv1a64("9400") is
        // 0x15109e34d09bdec0; the house fold differs in the high 32 bits.
        assert_eq!(fold("9400"), 0x10b1_3a74_d09b_dec0);
        // And the divergence is in the multiplier, not the offset: the
        // canonical fold of the same byte differs.
        let canonical = |s: &str| {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for &b in s.as_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            h
        };
        assert_eq!(canonical("9400"), 0x1510_9e34_d09b_dec0);
        assert_ne!(fold("9400"), canonical("9400"));
    }
}

#[cfg(test)]
mod thai_builder_tests {
    //! Plan 003 T3.2 — the Thai probe-suite builders. Plan 010: also hosts
    //! the S1MB generic-builder tests (same module shape: builder + row
    //! envelope fixtures).

    use super::{QKind, build_s1mb_choice, build_s1mb_noul, build_s1mb_score};
    use super::{WISESIGHT_KEYS, build_thai_sib200, build_thai_wisesight, train_docs};

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        let wrapped: Vec<serde_json::Value> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| serde_json::json!({ "row_idx": i, "row": r }))
            .collect();
        serde_json::json!({ "rows": wrapped })
    }

    /// The FETCHED ClassLabel order (dataset_manifest.md — verified at
    /// fetch 2026-09-28): the builder's fixed criteria MUST match it.
    #[test]
    fn wisesight_fixed_options_match_the_classlabel_order() {
        let env = envelope(vec![serde_json::json!({ "texts": "สวัสดี", "category": 0 })]);
        let s = build_thai_wisesight(&env, 0);
        let crit = s.cases[0].questions[0].criteria.as_object().unwrap();
        let keys: Vec<&String> = crit.keys().collect();
        assert_eq!(keys, ["pos", "neu", "neg", "q"]);
    }

    #[test]
    fn wisesight_gold_is_the_int_category() {
        let env = envelope(vec![
            serde_json::json!({ "texts": "ดีมาก", "category": 0 }),
            serde_json::json!({ "texts": "เฉยๆ", "category": 1 }),
            serde_json::json!({ "texts": "แย่", "category": 2 }),
            serde_json::json!({ "texts": "ช่วยหน่อย", "category": 3 }),
        ]);
        let s = build_thai_wisesight(&env, 0);
        assert_eq!(s.cases.len(), 4);
        assert_eq!(s.cases[0].state["text"], "ดีมาก");
        assert_eq!(s.cases[3].gold[0].idx, 3);
        // state carries the `texts` column under the standard `text` key.
        assert_eq!(s.cases[0].id, "thai_wisesight:0");
    }

    #[test]
    fn wisesight_train_docs_read_the_texts_column() {
        let env = envelope(vec![
            serde_json::json!({ "texts": "a", "category": 1 }),
            serde_json::json!({ "texts": "b", "category": 2 }),
        ]);
        let docs = train_docs(&env, "thai_wisesight");
        assert_eq!(docs.len(), 2);
        // Issue 077: the int category maps through the OPTION-KEY consts —
        // the engine's domain names (content binding), not "1"/"2".
        assert_eq!(
            (docs[0].label.as_str(), docs[0].text.as_str()),
            (WISESIGHT_KEYS[1], "a")
        );
        assert_eq!(
            (docs[1].label.as_str(), docs[1].text.as_str()),
            (WISESIGHT_KEYS[2], "b")
        );
    }

    #[test]
    fn sib200_option_universe_is_sorted_unique_categories() {
        // Rows out of sorted order on purpose: the universe must come out
        // sorted regardless of first-appearance order.
        let env = envelope(vec![
            serde_json::json!({ "index_id": 1, "category": "travel", "text": "t1" }),
            serde_json::json!({ "index_id": 2, "category": "health", "text": "t2" }),
            serde_json::json!({ "index_id": 3, "category": "travel", "text": "t3" }),
        ]);
        let s = build_thai_sib200(&env, 0);
        let crit = s.cases[0].questions[0].criteria.as_object().unwrap();
        let keys: Vec<&String> = crit.keys().collect();
        assert_eq!(keys, ["health", "travel"]);
        // gold = the key position of the row's own category.
        assert_eq!(s.cases[0].gold[0].idx, 1); // travel
        assert_eq!(s.cases[1].gold[0].idx, 0); // health
        assert_eq!(s.cases[0].id, "thai_sib200:0");
    }

    #[test]
    fn sib200_train_docs_carry_the_category_string() {
        let env = envelope(vec![
            serde_json::json!({ "index_id": 1, "category": "politics", "text": "x" }),
            serde_json::json!({ "index_id": 2, "category": "sports", "text": "y" }),
        ]);
        let docs = train_docs(&env, "thai_sib200");
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].label, "politics");
        assert_eq!(docs[1].label, "sports");
    }

    // ── S1MB (Plan 010): the generic converter-row builder ─────────────

    fn s1mb_row(subset: &str, q: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "subset": subset,
            "group": "domain",
            "case_id": format!("{subset}:hash"),
            "state": "{\"prompt\": \"x\"}",
            "question": q,
        })
    }

    #[test]
    fn s1mb_choice_builder_maps_gold_by_presented_position() {
        let env = envelope(vec![s1mb_row(
            "arc",
            serde_json::json!({
                "qid": "answer", "kind": "choice", "instructions": "pick",
                "criteria": {"B": "desc-b", "C": null, "A": null, "D": null},
                "keys": ["B", "C", "A", "D"],
                "gold_idx": 2, "gold_score": null,
                "soft": [0.0, 0.0, 1.0, 0.0],
            }),
        )]);
        let s = build_s1mb_choice(&env, 0);
        assert_eq!(s.name, "s1mb_choice");
        assert_eq!(s.cases.len(), 1);
        let c = &s.cases[0];
        assert_eq!(c.id, "arc:hash:answer");
        // The state rides verbatim (Value::String) — serialize_state passthrough.
        assert_eq!(c.state.as_str(), Some("{\"prompt\": \"x\"}"));
        let q = &c.questions[0];
        assert_eq!(q.kind, QKind::Choice);
        let keys: Vec<_> = q.criteria.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, vec!["B", "C", "A", "D"]);
        assert_eq!(c.gold[0].idx, 2);
        assert_eq!(c.gold[0].soft, vec![0.0, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn s1mb_score_builder_carries_numeric_levels_and_gold_score() {
        let env = envelope(vec![s1mb_row(
            "s1mb-generalization-diverse-score",
            serde_json::json!({
                "qid": "rate", "kind": "score", "instructions": "rate",
                "criteria": [0.0, 0.3333333333333333, 0.6666666666666666, 1.0],
                "keys": ["0", "1", "2", "3"],
                "gold_idx": 2, "gold_score": 0.6666666666666666,
                "soft": [0.0, 0.0, 1.0, 0.0],
            }),
        )]);
        let s = build_s1mb_score(&env, 0);
        let q = &s.cases[0].questions[0];
        assert_eq!(q.kind, QKind::Score);
        assert_eq!(q.criteria.as_array().unwrap().len(), 4);
        assert_eq!(s.cases[0].gold[0].gold_score, Some(0.6666666666666666));
        assert_eq!(s.cases[0].gold[0].idx, 2);
    }

    #[test]
    fn s1mb_noul_builder_maps_false_true_and_the_label_arm_keys_the_corpus() {
        let env = envelope(vec![
            s1mb_row(
                "babi_nli",
                serde_json::json!({
                    "qid": "support", "kind": "noul", "instructions": "Does it support?",
                    "criteria": null, "keys": ["false", "true"],
                    "gold_idx": 1, "gold_score": null, "soft": [0.0, 1.0],
                }),
            ),
            s1mb_row(
                "babi_nli",
                serde_json::json!({
                    "qid": "support", "kind": "noul", "instructions": "Does it support?",
                    "criteria": null, "keys": ["false", "true"],
                    "gold_idx": 0, "gold_score": null, "soft": [1.0, 0.0],
                }),
            ),
        ]);
        let s = build_s1mb_noul(&env, 0);
        assert_eq!(s.cases[0].questions[0].kind, QKind::Noul);
        assert!(s.cases[0].questions[0].criteria.is_null());
        assert_eq!(s.cases[0].gold[0].idx, 1);
        assert_eq!(s.cases[1].gold[0].idx, 0);
        // The corpus label = the gold key string ("true"/"false") — the
        // noul-exempt branch rides train-doc labels, so the arm must speak
        // the same spelling the gold positions do.
        let docs = train_docs(&env, "s1mb_noul");
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].label, "true");
        assert_eq!(docs[1].label, "false");
        // The choice corpus label = the gold KEY string (the option-key
        // union branch — default — must meet it).
        let env2 = envelope(vec![s1mb_row(
            "arc",
            serde_json::json!({
                "qid": "answer", "kind": "choice", "instructions": "pick",
                "criteria": {"B": "d", "C": null, "A": null, "D": null},
                "keys": ["B", "C", "A", "D"],
                "gold_idx": 0, "gold_score": null, "soft": [1.0, 0.0, 0.0, 0.0],
            }),
        )]);
        let docs2 = train_docs(&env2, "s1mb_choice");
        assert_eq!(docs2[0].label, "B");
        assert_eq!(docs2[0].text, "{\"prompt\": \"x\"}");
    }
}

// Issue 114 T3: the When2Call builder — the official MCQ form rendering.
#[cfg(test)]
mod when2call_builder_tests {
    use super::{WHEN2CALL_KEYS, build_when2call};

    /// A row in the fetched shape: `answers` keyed by the fixed category
    /// order, `tools` a list of schema strings, gold naming the category.
    fn row(correct: &str, tools: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "uuid": "u-1",
            "question": "book a table for six",
            "correct_answer": correct,
            "answers": {
                "direct": "Your table is booked.",
                "tool_call": "{\"name\": \"book_table\", \"arguments\": {\"size\": 6}}",
                "request_for_info": "How many people should I book for?",
                "cannot_answer": "I cannot help with that."
            },
            "tools": tools,
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    #[test]
    fn when2call_builder_renders_the_official_mcq_form() {
        let env = envelope(vec![row(
            "tool_call",
            serde_json::json!(["{\"name\": \"book_table\"}"]),
        )]);
        let s = build_when2call(&env, 0);
        assert_eq!(s.name, "when2call");
        assert_eq!(s.cases.len(), 1);
        let c = &s.cases[0];
        // Option keys = the fixed category universe in answers-key order.
        let keys: Vec<_> = c.questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, WHEN2CALL_KEYS);
        // Criteria VALUES = the row's own response candidates (the official
        // MCQ choices), carried per option.
        let crit = c.questions[0].criteria.as_object().unwrap();
        assert_eq!(crit["direct"], "Your table is booked.");
        assert_eq!(
            crit["tool_call"],
            "{\"name\": \"book_table\", \"arguments\": {\"size\": 6}}"
        );
        // Gold = the category's position in the answers-key order (the
        // official eval's answer_names.index law).
        assert_eq!(c.gold[0].idx, 1);
        // State = query + the tool-schema strings AS STORED.
        assert_eq!(c.state["query"], "book a table for six");
        assert_eq!(
            c.state["tools"],
            serde_json::json!(["{\"name\": \"book_table\"}"])
        );
    }

    #[test]
    fn when2call_builder_keeps_the_empty_tools_tier_and_the_cannot_answer_gold() {
        // The 258-row no-tools tier (BFCL Live Simple cannot_answer rows):
        // the empty tools list rides verbatim — never filled.
        let env = envelope(vec![row("cannot_answer", serde_json::json!([]))]);
        let s = build_when2call(&env, 0);
        let c = &s.cases[0];
        assert_eq!(c.state["tools"], serde_json::json!([]));
        assert_eq!(c.gold[0].idx, 3); // cannot_answer's answers-key position
    }

    #[test]
    #[should_panic(expected = "answers-object key order drifted")]
    fn when2call_builder_refuses_a_drifted_answers_key_order() {
        // The gold index is the POSITION in the answers-key order — a
        // reordered object would silently rebind every row, so the order is
        // pinned per row (the clinc150 ClassLabel law).
        let env = envelope(vec![serde_json::json!({
            "uuid": "u-1",
            "question": "q",
            "correct_answer": "tool_call",
            "answers": {
                "tool_call": "a",
                "direct": "b",
                "request_for_info": "c",
                "cannot_answer": "d"
            },
            "tools": ["t"]
        })]);
        let _ = build_when2call(&env, 0);
    }
}

#[cfg(test)]
mod bfcl_builder_tests {
    use super::{BFCL_ABSTAIN_KEY, build_bfcl};

    fn pick_row(id: &str, gold: &str, names: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "question": [[{"role": "user", "content": "the query"}]],
            "function": names.iter().map(|n| serde_json::json!({
                "name": n, "description": format!("desc {n}")
            })).collect::<Vec<_>>(),
            "ground_truth": [{ gold: {} }],
        })
    }

    fn irrelevance_row(id: &str, names: &[&str]) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "question": [[{"role": "user", "content": "the query"}]],
            "function": names.iter().map(|n| serde_json::json!({
                "name": n, "description": format!("desc {n}")
            })).collect::<Vec<_>>(),
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn keys_of(s: &super::Suite, case: usize) -> Vec<String> {
        s.cases[case].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    #[test]
    fn bfcl_pick_row_golds_the_joined_function_name() {
        let env = envelope(vec![pick_row(
            "simple_0",
            "fn_b",
            &["fn_a", "fn_b", "fn_c"],
        )]);
        let s = build_bfcl(&env, 0);
        assert_eq!(s.name, "bfcl");
        assert_eq!(s.cases.len(), 1);
        assert_eq!(s.cases[0].gold[0].idx, 1); // fn_b's position
        // The state is the row's own task input AS STORED.
        assert_eq!(
            s.cases[0].state["tools"],
            serde_json::json!([
                {"name": "fn_a", "description": "desc fn_a"},
                {"name": "fn_b", "description": "desc fn_b"},
                {"name": "fn_c", "description": "desc fn_c"}
            ])
        );
        // The pick tier carries NO abstain option (the official pick eval
        // always has a gold function — a never-gold distractor would be an
        // invented transform).
        assert!(!keys_of(&s, 0).iter().any(|k| k == BFCL_ABSTAIN_KEY));
    }

    #[test]
    fn bfcl_irrelevance_row_appends_the_abstain_option_last_and_golds_it() {
        let env = envelope(vec![irrelevance_row("irrelevance_0", &["fn_x", "fn_y"])]);
        let s = build_bfcl(&env, 0);
        let keys = keys_of(&s, 0);
        assert_eq!(keys.len(), 3);
        assert_eq!(keys.last().unwrap(), BFCL_ABSTAIN_KEY);
        assert_eq!(s.cases[0].gold[0].idx, 2); // the abstain option, last
    }

    #[test]
    fn bfcl_gold_resolution_matches_the_unique_leaf_name() {
        // The pinned simple_363 shape: the gold spells the leaf name while
        // the candidate carries the module-qualified form.
        let env = envelope(vec![pick_row(
            "simple_363",
            "find_closest",
            &["restaurant_search.find_closest", "other_thing"],
        )]);
        let s = build_bfcl(&env, 0);
        assert_eq!(s.cases[0].gold[0].idx, 0);
    }

    #[test]
    #[should_panic(expected = "matches no candidate by full or unique leaf name")]
    fn bfcl_refuses_a_gold_matching_no_candidate() {
        let env = envelope(vec![pick_row("simple_9", "ghost_fn", &["fn_a", "fn_b"])]);
        let _ = build_bfcl(&env, 0);
    }

    #[test]
    #[should_panic(expected = "matches no candidate by full or unique leaf name")]
    fn bfcl_refuses_an_ambiguous_leaf_match() {
        // Two candidates sharing the gold's leaf name — the leaf rule must
        // stay unambiguous.
        let env = envelope(vec![pick_row(
            "simple_9",
            "get",
            &["a.get", "b.get", "c.other"],
        )]);
        let _ = build_bfcl(&env, 0);
    }

    #[test]
    #[should_panic(expected = "carries no joined ground_truth")]
    fn bfcl_refuses_a_pick_row_without_the_joined_gold() {
        let env = envelope(vec![serde_json::json!({
            "id": "simple_0",
            "question": [[{"role": "user", "content": "q"}]],
            "function": [{"name": "fn_a", "description": "d"}],
        })]);
        let _ = build_bfcl(&env, 0);
    }

    #[test]
    fn bfcl_drops_the_empty_candidate_irrelevance_rows() {
        let env = envelope(vec![
            irrelevance_row("live_irrelevance_120-9-0", &[]),
            irrelevance_row("live_irrelevance_124-9-4", &["fn_z"]),
        ]);
        let s = build_bfcl(&env, 0);
        assert_eq!(s.cases.len(), 1); // the empty-candidate row dropped
    }
}

#[cfg(test)]
mod api_bank_builder_tests {
    use super::build_api_bank;

    fn bank_row(gold_api: &str, candidates: &[&str], expected: &str) -> serde_json::Value {
        let mut block = String::from("ctx\nAPI descriptions:\n");
        for c in candidates {
            block.push_str(&format!(
                "{{\"name\": \"{c}\", \"description\": \"desc {c}\"}}\n"
            ));
        }
        serde_json::json!({
            "id": 0,
            "instruction": block,
            "expected_output": expected.replace("GOLD", gold_api),
            "input": "User: hi\nAI: hello",
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    #[test]
    fn api_bank_golds_the_expected_output_api_name() {
        let env = envelope(vec![bank_row(
            "ApiTwo",
            &["ApiOne", "ApiTwo"],
            "API-Request: [GOLD(key='v')]",
        )]);
        let s = build_api_bank(&env, 0);
        assert_eq!(s.name, "api_bank");
        assert_eq!(s.cases.len(), 1);
        assert_eq!(s.cases[0].gold[0].idx, 1); // ApiTwo's position
        let keys: Vec<_> = s.cases[0].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, vec!["ApiOne".to_string(), "ApiTwo".to_string()]);
        // The state carries the instruction VERBATIM (dialogue + candidate
        // specs AS STORED — the no-silent-transforms law).
        assert!(
            s.cases[0].state["instruction"]
                .as_str()
                .unwrap()
                .contains("API descriptions:")
        );
    }

    #[test]
    fn api_bank_drops_a_row_without_the_api_request_prefix() {
        let env = envelope(vec![bank_row("ApiOne", &["ApiOne"], "no call")]);
        let s = build_api_bank(&env, 0);
        assert!(s.cases.is_empty()); // census pins 444 kept (399 + 45)
    }

    #[test]
    fn api_bank_drops_the_downstream_api_level2_rows() {
        // The level-2 ToolSearcher-gated shape: the presented candidate is
        // the only choice; a gold naming the DOWNSTREAM API is not
        // answerable as a choice and drops (the R2b scoreable-partial law,
        // row level).
        let env = envelope(vec![
            bank_row(
                "DownstreamApi",
                &["ToolSearcher"],
                "API-Request: [GOLD(k='v')]",
            ),
            bank_row(
                "ToolSearcher",
                &["ToolSearcher"],
                "API-Request: [GOLD(k='v')]",
            ),
        ]);
        let s = build_api_bank(&env, 0);
        assert_eq!(s.cases.len(), 1); // only the ToolSearcher-gold row kept
        assert_eq!(s.cases[0].gold[0].idx, 0);
    }
}

// Issue 114 T8: the FinEntity builder — the entity-given sentiment span
// cases, the conflicting-exact-span quarantine, and the gold mapping.
#[cfg(test)]
mod finentity_builder_tests {
    use super::{FINENTITY_KEYS, build_finentity};

    fn doc(annotations: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "content": "Johnson & Johnson <JNJ.N> shares gained after beating expectations.",
            "annotations": annotations,
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    #[test]
    fn finentity_renders_one_case_per_span_with_the_state_faithful() {
        let doc = doc(serde_json::json!([
            {"value": "Johnson & Johnson", "start": 0, "end": 17, "label": "Positive", "tag": "Positive"},
            {"value": "JNJ.N", "start": 18, "end": 23, "label": "Neutral", "tag": "Neutral"}
        ]));
        let env = envelope(vec![doc]);
        let s = build_finentity(&env, 1); // nonzero cap: the census asserts rest
        assert_eq!(s.name, "finentity");
        assert_eq!(s.cases.len(), 2);
        let keys: Vec<_> = s.cases[0].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, FINENTITY_KEYS); // sorted unique upstream labels
        // Gold = the span's label position in FINENTITY_KEYS.
        assert_eq!(s.cases[0].gold[0].idx, 2); // Positive
        assert_eq!(s.cases[1].gold[0].idx, 1); // Neutral
        // State = {text, entity, start, end} — the span PROVIDED (the
        // board's own explainer), the document verbatim.
        assert_eq!(s.cases[0].state["entity"], "Johnson & Johnson");
        assert_eq!(s.cases[0].state["start"], 0);
        assert_eq!(s.cases[0].state["end"], 17);
        assert!(
            s.cases[0].state["text"]
                .as_str()
                .unwrap()
                .starts_with("Johnson & Johnson")
        );
    }

    #[test]
    fn finentity_quarantines_both_rows_of_the_conflicting_exact_span() {
        // Doc 299's shape: the SAME (start, end) span labelled Neutral and
        // Positive — an unresolved annotation conflict; BOTH rows drop
        // (never a guessed pick), same-document neighbours stay.
        let doc = doc(serde_json::json!([
            {"value": "S&P 500", "start": 20, "end": 27, "label": "Neutral", "tag": "Neutral"},
            {"value": "S&P 500", "start": 20, "end": 27, "label": "Positive", "tag": "Positive"},
            {"value": "SPLRCM", "start": 80, "end": 87, "label": "Negative", "tag": "Negative"}
        ]));
        let env = envelope(vec![doc]);
        let s = build_finentity(&env, 1);
        assert_eq!(s.cases.len(), 1); // only the unambiguous span kept
        assert_eq!(s.cases[0].gold[0].idx, 0); // Negative
        assert_eq!(s.cases[0].state["entity"], "SPLRCM");
    }

    #[test]
    fn finentity_keeps_same_label_exact_duplicates() {
        // Two identical same-label rows for one span (the BlackRock
        // census shape) — both stay (the board's fields count pins it).
        let doc = doc(serde_json::json!([
            {"value": "BlackRock Inc", "start": 0, "end": 13, "label": "Neutral", "tag": "Neutral"},
            {"value": "BlackRock Inc", "start": 0, "end": 13, "label": "Neutral", "tag": "Neutral"}
        ]));
        let env = envelope(vec![doc]);
        let s = build_finentity(&env, 1);
        assert_eq!(s.cases.len(), 2);
        assert_eq!(s.cases[0].gold[0].idx, 1);
        assert_eq!(s.cases[1].gold[0].idx, 1);
    }

    #[test]
    #[should_panic(expected = "outside FINENTITY_KEYS")]
    fn finentity_refuses_a_drifted_label_universe() {
        let doc = doc(serde_json::json!([
            {"value": "X", "start": 0, "end": 1, "label": "Bullish", "tag": "Bullish"}
        ]));
        let env = envelope(vec![doc]);
        let _ = build_finentity(&env, 1);
    }
}

// Issue 114 T9: the ContractNLI builder — the (contract, hypothesis)
// pair cases, the choice-key mapping, and the split-column eval
// discriminator.
#[cfg(test)]
mod contractnli_builder_tests {
    use super::{CONTRACTNLI_KEYS, build_contractnli};

    fn pair(choice: &str, split: &str) -> serde_json::Value {
        serde_json::json!({
            "contract": "All Confidential Information shall be returned upon termination.",
            "hypothesis": "Confidential information must be returned at the end.",
            "choice": choice,
            "split": split,
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    #[test]
    fn contractnli_renders_the_pair_case_with_keys_and_gold() {
        let env = envelope(vec![
            pair("Entailment", "test"),
            pair("NotMentioned", "test"),
            pair("Contradiction", "test"),
        ]);
        let s = build_contractnli(&env, 3); // nonzero cap: the census assert rests
        assert_eq!(s.name, "contractnli");
        assert_eq!(s.cases.len(), 3);
        let keys: Vec<_> = s.cases[0].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, CONTRACTNLI_KEYS); // sorted unique upstream choices
        assert_eq!(s.cases[0].gold[0].idx, 1); // Entailment
        assert_eq!(s.cases[1].gold[0].idx, 2); // NotMentioned
        assert_eq!(s.cases[2].gold[0].idx, 0); // Contradiction
        // State = contract + hypothesis verbatim (the recorded transform's
        // pair shape).
        assert_eq!(
            s.cases[0].state["hypothesis"],
            "Confidential information must be returned at the end."
        );
    }

    #[test]
    fn contractnli_train_rows_build_the_cal_front_without_the_census() {
        // The train envelope reads through the SAME builder (the corpus-
        // ON posture): split=train rows never trip the eval census.
        let env = envelope(vec![
            pair("Entailment", "train"),
            pair("Contradiction", "train"),
        ]);
        let s = build_contractnli(&env, 0); // full load, but split=train
        assert_eq!(s.cases.len(), 2);
    }

    #[test]
    #[should_panic(expected = "outside CONTRACTNLI_KEYS")]
    fn contractnli_refuses_a_drifted_choice_universe() {
        let env = envelope(vec![pair("Maybe", "test")]);
        let _ = build_contractnli(&env, 1);
    }
}

// Issue 114 T10: the iSarcasmEval builder — the track-A binary pair,
// the sarcastic-class-positive key order, and the split-dispatched census.
#[cfg(test)]
mod isarcasmeval_builder_tests {
    use super::{ISARCASM_KEYS, build_isarcasmeval};

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().map(|r| { serde_json::json!({ "row": r }) }).collect::<Vec<_>>() })
    }

    fn a_row(text: &str, sarcastic: &str, split: &str) -> serde_json::Value {
        serde_json::json!({ "text": text, "sarcastic": sarcastic, "split": split })
    }

    #[test]
    fn isarcasmeval_renders_one_case_per_tweet_with_sarcastic_positive() {
        let env = envelope(vec![
            a_row("Pinball!", "0", "test"),
            a_row("Oh great.", "1", "test"),
        ]);
        let s = build_isarcasmeval(&env, 1); // nonzero cap: the census asserts rest
        assert_eq!(s.name, "isarcasmeval");
        assert_eq!(s.cases.len(), 1);
        let keys: Vec<_> = s.cases[0].questions[0]
            .criteria
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ISARCASM_KEYS); // sorted upstream spellings; index 1 = sarcastic
        assert_eq!(keys, ["non-sarcastic", "sarcastic"]);
        // Gold = the binary label mapped onto the key order — index 1 is
        // the sarcastic class, exactly where hard_metrics::positive_f1
        // (binary, index-1 side) and the board metric read it.
        assert_eq!(s.cases[0].gold[0].idx, 0); // "0" → non-sarcastic
        let s2 = build_isarcasmeval(&envelope(vec![a_row("Oh great.", "1", "test")]), 1);
        assert_eq!(s2.cases[0].gold[0].idx, 1); // "1" → sarcastic
        // State = the tweet verbatim (the author label carries the whole
        // signal — the response-alone law transfers).
        assert_eq!(s.cases[0].state["tweet"], "Pinball!");
    }

    #[test]
    fn isarcasmeval_train_rows_build_the_cal_front_without_the_census() {
        let env = envelope(vec![a_row("a", "0", "train"), a_row("b", "1", "train")]);
        let s = build_isarcasmeval(&env, 0); // full load, but split=train
        assert_eq!(s.cases.len(), 2);
    }

    #[test]
    #[should_panic(expected = "outside ISARCASM_KEYS")]
    fn isarcasmeval_refuses_a_drifted_label_universe() {
        let env = envelope(vec![a_row("x", "2", "test")]);
        let _ = build_isarcasmeval(&env, 1);
    }
}

// ── Issue 114 T13: the isarcasm_b builder tests ────────────────────────────
#[cfg(test)]
mod isarcasm_b_builder_tests {
    use super::{ISARCASM_B_LABELS, build_isarcasm_b};

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        serde_json::json!({ "rows": rows.into_iter().enumerate().map(|(i, r)| serde_json::json!({"row_idx": i, "row": r})).collect::<Vec<_>>() })
    }

    // A track-B row: text + the six 0/1 technique columns in the header
    // order (sarcasm, irony, satire, understatement, overstatement,
    // rhetorical_question) + the split tag.
    fn b_row(text: &str, techniques: &[usize]) -> serde_json::Value {
        let cols = [
            "sarcasm",
            "irony",
            "satire",
            "understatement",
            "overstatement",
            "rhetorical_question",
        ];
        let mut row = serde_json::Map::new();
        row.insert("text".into(), serde_json::json!(text));
        for (i, c) in cols.iter().enumerate() {
            // The recorded transform writes the CSV's own 0/1 STRINGS
            // (the _csv_a_rows convention row_str reads).
            row.insert(
                (*c).into(),
                serde_json::json!(if techniques.contains(&i) { "1" } else { "0" }),
            );
        }
        row.insert("split".into(), serde_json::json!("test_b"));
        serde_json::Value::Object(row)
    }

    #[test]
    fn isarcasm_b_renders_six_binary_questions_with_positive_at_index_one() {
        // One multi-technique carrier (sarcasm + irony): six questions in
        // the header order, gold 1 exactly on the carried techniques.
        let env = envelope(vec![b_row("Oh GREAT.", &[0, 1])]);
        let s = build_isarcasm_b(&env, 1); // nonzero cap: the census asserts rest
        assert_eq!(s.name, "isarcasm_b");
        assert_eq!(s.cases.len(), 1);
        assert_eq!(s.cases[0].questions.len(), 6);
        assert_eq!(s.cases[0].gold.len(), 6);
        let qids: Vec<&str> = s.cases[0]
            .questions
            .iter()
            .map(|q| q.qid.as_str())
            .collect();
        assert_eq!(qids, ISARCASM_B_LABELS); // the upstream header order, pinned
        for (i, q) in s.cases[0].questions.iter().enumerate() {
            let keys: Vec<String> = q
                .criteria
                .as_object()
                .expect("choice criteria")
                .keys()
                .cloned()
                .collect();
            let positive = ISARCASM_B_LABELS[i];
            assert_eq!(keys, [format!("not {positive}"), positive.to_string()]);
            // Positive option pinned at index 1 (the metric convention).
            assert_eq!(s.cases[0].gold[i].idx, usize::from(i < 2));
        }
    }

    #[test]
    fn isarcasm_b_drops_the_all_zero_rows_counted() {
        // A NON-eval split tag (the isarcasmeval cal-front escape) keeps the
        // full-load census off this tiny fixture; the census itself is the
        // real eval posture's guard.
        let mut zero = b_row("plain news", &[]); // the track-A negative shape
        let mut carrier = b_row("so funny", &[3]); // a carrier (understatement)
        zero["split"] = serde_json::json!("cal");
        carrier["split"] = serde_json::json!("cal");
        let s = build_isarcasm_b(&envelope(vec![zero, carrier]), 0);
        assert_eq!(s.cases.len(), 1); // the all-zero row dropped
        assert_eq!(s.cases[0].gold[3].idx, 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned 0/1 columns")]
    fn isarcasm_b_refuses_a_drifted_technique_column() {
        let mut r = b_row("x", &[]);
        r["irony"] = serde_json::json!("maybe");
        let env = envelope(vec![r]);
        let _ = build_isarcasm_b(&env, 1);
    }
}

// ── Issue 114 T11: the home_appliance builder tests ────────────────────────
#[cfg(test)]
mod home_appliance_builder_tests {
    use super::{build_home_appliance, question_option_count};
    use serde_json::json;

    /// One board-shaped row: two questions (the 9-option resolution
    /// universe + a 2-option target-member), opaque k_ keys, the texts in
    /// the criteria values, expected naming the gold KEY.
    fn board_row(id: &str, gold_key: &str, member_gold: &str) -> serde_json::Value {
        json!({
            "id": id,
            "group_id": id,
            "split": "test",
            "state": {"request": "Start the evening group, please.", "rooms": ["kitchen", "den"]},
            "questions": {
                "q_res": {"type": "choice", "instructions": "How should the assistant handle the request?",
                    "criteria": {"k_a": "execute now", "k_b": "execute available parts now", "k_c": "schedule for later",
                                 "k_d": "save an automation rule", "k_e": "ask a clarifying question", "k_f": "make no change because already satisfied",
                                 "k_g": "reject as unsupported", "k_h": "block under household policy", "k_i": "answer a state query"}},
                "q_member": {"type": "choice", "instructions": "Is kitchen_light in the justified device target set for this request?",
                    "criteria": {"k_y": "yes, this device is in the justified target set",
                                 "k_n": "no, this device is not in the justified target set"}}
            },
            "expected": {"q_res": gold_key, "q_member": member_gold}
        })
    }

    fn envelope(rows: Vec<serde_json::Value>) -> serde_json::Value {
        json!({"rows": rows.into_iter().map(|r| json!({"row": r})).collect::<Vec<_>>()})
    }

    #[test]
    fn home_appliance_maps_the_board_row_to_a_multi_question_case() {
        let env = envelope(vec![board_row(
            "home-appliance:test:indigo:00",
            "k_e",
            "k_y",
        )]);
        let s = build_home_appliance(&env, 1); // nonzero cap: the census asserts rest
        assert_eq!(s.name, "home_appliance");
        assert_eq!(s.cases.len(), 1);
        let c = &s.cases[0];
        assert_eq!(c.id, "home_appliance:home-appliance:test:indigo:00");
        assert_eq!(c.questions.len(), 2);
        // The k walk: resolution 9, member 2 (the case-exact chance input).
        let ks: Vec<usize> = c.questions.iter().map(question_option_count).collect();
        assert_eq!(ks, vec![9, 2]);
        // The gold is the criteria KEY's position (k_e = the 5th inserted).
        assert_eq!(c.gold[0].idx, 4);
        assert_eq!(c.gold[1].idx, 0); // k_y = first inserted
        // Soft vectors are zero-sum (soft_metrics reads None — the convention).
        assert!(c.gold[0].soft.iter().all(|&v| v == 0.0));
        // State rides verbatim (the engine reads the request from it).
        assert_eq!(c.state["request"], "Start the evening group, please.");
        // The criteria objects carry the opaque keys + the texts (the
        // engine renders "{key}: {value}" — insertion order preserved).
        let crit = c.questions[0].criteria.as_object().unwrap();
        assert_eq!(crit.len(), 9);
        assert_eq!(crit.values().next().unwrap(), "execute now");
    }

    #[test]
    #[should_panic(expected = "is not a criteria key")]
    fn home_appliance_refuses_a_gold_key_outside_the_criteria() {
        let env = envelope(vec![board_row("r1", "k_MISSING", "k_y")]);
        let _ = build_home_appliance(&env, 1);
    }

    #[test]
    #[should_panic(expected = "choice/noul only")]
    fn home_appliance_refuses_a_score_question() {
        let mut row = board_row("r1", "k_a", "k_y");
        row["questions"]["q_res"]["type"] = json!("score");
        let env = envelope(vec![row]);
        let _ = build_home_appliance(&env, 1);
    }

    #[test]
    #[should_panic(expected = "drifted from the pinned kept set")]
    fn home_appliance_full_load_pins_the_population() {
        let env = envelope(vec![board_row("r1", "k_a", "k_y")]);
        let _ = build_home_appliance(&env, 0); // the census fires at max_rows 0
    }
}
