//! The Cyborg-LM comparison lane (reflex Issue 148, from reflex Research
//! 021 track A): "Cyborg Language Models" (Ivanitskiy/Hu/Sharkey, Dec 2026,
//! <https://miv.name/clm>) replaced Gemma-3-270M's blocks 0-3 with prefix-only
//! Python programs plus a learned map; six replacement checkpoints are
//! published (HF `mivanitskiy/clm-data-v1`, tag v1). This lane measures them
//! on OUR decision suites — the fidelity→utility row the paper's own
//! self-described "somewhat inconclusive" downstream eval leaves open.
//!
//! LICENSE WALLS (the mammoth/startlux class, never a product lane):
//! - Engine code GPL-3.0 (`mivanit/cyborg-language-models`) → external
//!   subprocess ONLY. No linkage, no vendoring, no distribution; the clone
//!   lives in `.raw/cyborg-language-models` (bring-up recipe: reflex Issue
//!   148; pin `7228fff942788148da6064c39a54459b390f84f4`).
//! - Checkpoints are "Model Derivatives" under the Gemma Terms of Use →
//!   measurement-only; any product-surface adoption fails closed; the lane
//!   line says so beside the numbers.
//! - Programs/scores CC BY 4.0 → citable.
//!
//! Wire: the JSONL SUBPROCESS posture — ONE `cyborg-clm rollouts` invocation
//! per capped case set (the engine's own batch interface, `rollouts.toml`
//! shaped), so the program sandbox boots once per batch, never per case.
//! Every case renders to ONE multiple-choice prompt under the lane's
//! committed rendering (below); the engine continues it greedily
//! (temperature 0) under the checkpoint AND under plain Gemma (their
//! rollouts always run both — the `plain` column is the free reference arm);
//! the continuation text maps to an option by the exact-match law.
//!
//! Rendering law (ONE committed rendering for every suite, disclosed — the
//! PAW spec-authoring-quality confound class): the classic letter form,
//!
//! ```text
//! {state}
//!
//! {instructions}
//! A. {first option description}
//! B. {second option description}
//! ...
//! Respond with the letter of the best option only.
//! ```
//!
//! Options enumerate the criteria object's insertion order — which IS the
//! option order the harness scores against (`suites.rs`: "whose insertion
//! order IS the label order", serde_json `preserve_order`). Letters are
//! `A..`, wrapping at 26 via `AA`-style spreadsheet columns (banking77 is
//! 77-way — the stress cell that motivated the wrap).
//!
//! Mapping law (the PAW exact-match class): the continuation's FIRST
//! standalone spreadsheet letter parses to an option index; failing that,
//! the first option KEY the continuation starts with (case-insensitive)
//! parses; anything else is a counted REFUSAL, never guessed. The refusal
//! enters the hard metrics at its argmax (the uniform-probs encoding reads
//! as the first option — the deterministic, disclosed encoding; the refusal
//! count rides the metrics line beside it). No probability surface exists
//! (a greedy continuation is a hard pick) — the answer distribution is
//! one-hot 1.0, and there are NO confidence columns (disclosed divergence,
//! the PAW posture).
//!
//! Score and noul questions are not rendered: the lane REFUSES them loudly
//! per question (counted refusals in the metrics line, never a guessed
//! answer). The smoke suites are choice-only.
//!
//! Determinism: greedy temperature 0 promises determinism; the observed-
//! repeat check reruns the WHOLE batch once and compares the pick
//! projections (a batch lane cannot rerun 10 cases in isolation — the
//! doubled cost is disclosed; temp-0 makes it a formality).
//!
//! Env: `CYBORG_ROOT` (default `.raw/cyborg-language-models`, relative to
//! the harness cwd), `CYBORG_CONFIG` (default `m3-bringup.toml`, the
//! bring-up posture: cpu + 8/8/4 workers), `CYBORG_CHECKPOINT` (default
//! `pair-mlp-programs-extras` — the paper's headline programs+extras arm),
//! `CYBORG_NEW_TOKENS` (default 4; the engine's own `[chat] timeout`
//! governs the subprocess — the lane spawns and waits),
//! `CYBORG_SMOKE_MAX_CASES` (default
//! 50, the clef A6 ceiling law), `CYBORG_ALLOW_UNCAPPED` (`=1` records the
//! local zero-marginal-cost posture). `HF_TOKEN` passes through for the
//! gated base model.
//!
//! Timing disclosure (the bench-162 quarantine law): programs boot ~30 s
//! once per batch on m3 (4 sandbox workers), then ~0.1-1 s per decode step
//! with programs firing; latency columns are characterization on a shared
//! CPU box, never a claim.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use serde_json::Value;

use crate::harness::suites::{QKind, SuiteCase};

/// The engine clone root (relative to the harness cwd).
pub const ROOT_ENV: &str = "CYBORG_ROOT";
pub const DEFAULT_ROOT: &str = ".raw/cyborg-language-models";
/// The engine config TOML (the bring-up posture shipped by Issue 148).
pub const CONFIG_ENV: &str = "CYBORG_CONFIG";
pub const DEFAULT_CONFIG: &str = "m3-bringup.toml";
/// The published checkpoint arm under `[published.checkpoints]`.
pub const CHECKPOINT_ENV: &str = "CYBORG_CHECKPOINT";
pub const DEFAULT_CHECKPOINT: &str = "pair-mlp-programs-extras";
/// Greedy continuation budget: the REPLACED models often begin by echoing
/// the instruction line ("\nAnswer with…") and only reach the letter a few
/// tokens later — 4 truncates the echo mid-sentence and every answer reads
/// as a refusal (the first banking77 smoke's measured lesson, Issue 148).
/// 8 lets the echo complete to "Answer with the letter B".
pub const NEW_TOKENS_ENV: &str = "CYBORG_NEW_TOKENS";
pub const DEFAULT_NEW_TOKENS: u32 = 8;
/// The spend ceiling (cases per suite): the batch CUTS at it — the local
/// zero-marginal-cost box's safety cap, not a money cap (the hosted lanes
/// refuse; this lane cuts, the cut disclosed in the run). Lifting it is
/// `=1` (the elephant lane's record shape).
pub const MAX_CASES_ENV: &str = "CYBORG_SMOKE_MAX_CASES";
pub const DEFAULT_MAX_CASES: usize = 50;
/// The explicit uncapped override (`=1`) — the local posture (the elephant
/// lane's shape).
pub const UNCAPPED_ENV: &str = "CYBORG_ALLOW_UNCAPPED";

/// The intact base model the engine runs beside EVERY replacement (each
/// rollout record carries both continuations). The config's `[model].name`
/// is the authority; the engine clone is pinned to the release that names
/// gemma-3-270m (Issue 148's bring-up), and the plain reference row's
/// model column spells it — never a second env knob (the reference is not
/// selectable; it is the same decode's other output).
pub const PLAIN_MODEL: &str = "gemma-3-270m";

/// The license line (the bekko attribution law — external engines name
/// their license in the lane line).
pub const LICENSE_LINE: &str = "engine GPL-3.0 (external process only); \
checkpoints = Gemma Model Derivatives — MEASUREMENT-ONLY, adoption \
fail-closed (reflex Issue 148)";

/// One batch's projected answers: per case, per question — the one-hot
/// probability row + the parsed pick (`None` = a refusal).
type BatchAnswers = Vec<Vec<(Vec<f64>, Option<usize>)>>;

/// One rendered decision prompt and its parse contract.
struct RenderedCase {
    /// The case's index in the CAPTED case slice (the projections' index).
    case_i: usize,
    /// The question's index WITHIN its case — the projection slot. The
    /// answers vec is QUESTION-INDEXED (full width per case, placeholders
    /// at every non-rendered question), never position-packed: a mixed
    /// case (typed_decisions renders choice only) pushed positionally
    /// would misalign every answer after the first non-choice question and
    /// read a neighbour's answer as this question's (retry6 measured the
    /// panic class; the misalignment is a WRONG-ANSWER bug even where it
    /// does not panic).
    q_i: usize,
    /// The prompt text sent to the engine.
    prompt: String,
    /// Option keys in criteria insertion order (the parse contract).
    keys: Vec<String>,
}

/// Spreadsheet column letters: 0-based index → `A`, ..., `Z`, `AA`, ...
/// (banking77's 77-way rows are the reason this wraps).
fn spreadsheet_letter(mut n: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).expect("ASCII letters")
}

/// The committed rendering: one prompt per CHOICE question.
fn render_prompt(case: &SuiteCase, q_i: usize) -> Result<RenderedCase, String> {
    let q = &case.questions[q_i];
    let Some(keys) = q.criteria.as_object() else {
        return Err(format!(
            "case {} q {}: the cyborg lane renders CHOICE questions only \
             ({} is not rendered — counted as a refusal at run time)",
            case.id,
            q.qid,
            q.kind.as_str()
        ));
    };
    let keys: Vec<String> = keys.keys().cloned().collect();
    let descriptions = q
        .criteria
        .as_object()
        .expect("checked above")
        .values()
        .map(|v| v.as_str().unwrap_or_default().to_string());
    let mut prompt = String::new();
    match &case.state {
        Value::String(s) => prompt.push_str(s),
        other => prompt.push_str(&other.to_string()),
    }
    prompt.push_str("\n\n");
    prompt.push_str(&q.instructions);
    prompt.push('\n');
    for (i, d) in descriptions.enumerate() {
        prompt.push_str(&spreadsheet_letter(i));
        prompt.push_str(". ");
        prompt.push_str(d.trim());
        prompt.push('\n');
    }
    prompt.push_str("Respond with the letter of the best option only.");
    Ok(RenderedCase {
        case_i: 0, // patched by the caller (it knows the slice index)
        q_i: 0,    // patched beside it
        prompt,
        keys,
    })
}

/// Parse one continuation into an option index (the exact-match law):
/// the first standalone spreadsheet letter, else the first option key the
/// continuation starts with (case-insensitive), else `None` = a refusal.
fn parse_answer(text: &str, keys: &[String]) -> Option<usize> {
    let trimmed = text.trim();
    // A standalone letter token: scan whitespace-delimited words for one
    // that is a spreadsheet letter within the option range. "A", "B)",
    // "(B)", "A." all count — strip the surrounding punctuation first.
    for word in trimmed.split_whitespace() {
        let w = word.trim_matches(|c: char| !c.is_ascii_alphabetic());
        if w.is_empty() {
            continue;
        }
        if w.chars().all(|c| c.is_ascii_uppercase()) {
            // Spreadsheet value: A=0, ..., Z=25, AA=26, ...
            let mut n = 0usize;
            for c in w.bytes() {
                n = n * 26 + usize::from(c - b'A' + 1);
            }
            let idx = n - 1;
            if idx < keys.len() {
                return Some(idx);
            }
        }
    }
    // Exact-key prefix (case-insensitive): the option's own label as the
    // answer text ("walk" for a walk option) — only when unambiguous among
    // the keys.
    let lower = trimmed.to_ascii_lowercase();
    let hits: Vec<usize> = keys
        .iter()
        .enumerate()
        .filter(|(_, k)| lower.starts_with(k.to_ascii_lowercase().trim()))
        .map(|(i, _)| i)
        .collect();
    if hits.len() == 1 {
        return Some(hits[0]);
    }
    None
}

/// The lane: one `cyborg-clm rollouts` subprocess per batch.
#[derive(Debug, Clone)]
pub struct CyborgLane {
    root: PathBuf,
    config: String,
    checkpoint: String,
    new_tokens: u32,
}

impl Default for CyborgLane {
    fn default() -> Self {
        Self {
            root: PathBuf::from(DEFAULT_ROOT),
            config: DEFAULT_CONFIG.into(),
            checkpoint: DEFAULT_CHECKPOINT.into(),
            new_tokens: DEFAULT_NEW_TOKENS,
        }
    }
}

impl CyborgLane {
    /// Build from the env contract (the elephant lane's shape). The gate is
    /// CONSTRUCTION: a missing engine root refuses with the bring-up recipe
    /// (the jeva posture — the loud refusal is the gate).
    pub fn from_env() -> Result<Self, String> {
        let root = PathBuf::from(std::env::var(ROOT_ENV).unwrap_or_else(|_| DEFAULT_ROOT.into()));
        let engine = root.join("cyborg_lm");
        let config = root.join(std::env::var(CONFIG_ENV).unwrap_or_else(|_| DEFAULT_CONFIG.into()));
        if !engine.is_dir() || !config.is_file() {
            return Err(format!(
                "cyborg lane: engine not found at {} (config {}): clone \
                 mivanit/cyborg-language-models there and run the Issue-148 \
                 bring-up recipe (uv venv --python 3.13 && uv sync; dataset \
                 4.7 GB; wasmtime) — GPL-3.0 external process, measurement \
                 only",
                engine.display(),
                config.display()
            ));
        }
        Ok(Self {
            root,
            config: std::env::var(CONFIG_ENV).unwrap_or_else(|_| DEFAULT_CONFIG.into()),
            checkpoint: std::env::var(CHECKPOINT_ENV).unwrap_or_else(|_| DEFAULT_CHECKPOINT.into()),
            new_tokens: std::env::var(NEW_TOKENS_ENV)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(DEFAULT_NEW_TOKENS),
        })
    }

    /// The provenance line: the checkpoint name + the resolved config (the
    /// gliner law — never a hardcoded engine posture; the config file the
    /// run used IS the posture).
    pub fn info(&self) -> String {
        format!(
            "checkpoint={checkpoint} config={config} new_tokens={nt} ({license})",
            checkpoint = self.checkpoint,
            config = self.config,
            nt = self.new_tokens,
            license = LICENSE_LINE
        )
    }

    /// The checkpoint arm's name (the LaneResult's model column — the
    /// published arm under `[published.checkpoints]`, never a hardcoded
    /// name here either: it resolves from the env contract).
    #[must_use]
    pub fn checkpoint_name(&self) -> &str {
        &self.checkpoint
    }

    /// One decision batch over the capped cases: render → write the
    /// rollouts TOML → run the engine once → parse the JSONL → project.
    /// Returns, per case, per question, TWO projected answer sets — the
    /// REPLACED column (the checkpoint IS the arm; the lane's headline row)
    /// and the PLAIN column (the intact model the engine runs beside every
    /// replacement — the clean-Gemma reference arm of the full cell, Issue
    /// 148 task 3; its answers are checkpoint-independent at temp-0, so
    /// every checkpoint batch re-measures the same reference for free) —
    /// plus `(engine wall seconds, refusal count, plain-model agreement
    /// count)` as `(f64, usize, usize)`. The plain-vs-replaced agreement
    /// count rides the return so the row can disclose where the replacement
    /// changed the answer (the fidelity→utility read's raw material).
    pub fn decide_batch(
        &self,
        cases: &[SuiteCase],
    ) -> Result<(BatchAnswers, BatchAnswers, f64, usize, usize), String> {
        // Render every choice question; non-choice questions are counted
        // refusals, never rendered (the module law).
        let mut rendered: Vec<RenderedCase> = Vec::new();
        let mut refusals = 0usize;
        for (ci, case) in cases.iter().enumerate() {
            for (qi, q) in case.questions.iter().enumerate() {
                match q.kind {
                    QKind::Choice => {
                        let mut r = render_prompt(case, qi).map_err(|e| {
                            format!("cyborg render (case {}, q {}): {e}", case.id, q.qid)
                        })?;
                        r.case_i = ci;
                        r.q_i = qi;
                        rendered.push(r);
                    }
                    _ => refusals += 1,
                }
            }
        }
        if rendered.is_empty() {
            return Ok((Vec::new(), Vec::new(), 0.0, refusals, 0));
        }

        // The rollouts file: the engine's own batch shape. One greedy
        // setting, one seed (temp-0: the seed changes nothing, but the
        // engine ran zero runs on an empty seed list — Issue 148's recorded
        // footgun). Rendered by hand — the shape is four keys and serde's
        // TOML writer is not a dependency here; `toml_string` does the
        // escaping.
        let prompts: Vec<&str> = rendered.iter().map(|r| r.prompt.as_str()).collect();
        let mut rollouts_body = String::new();
        rollouts_body.push_str(&format!("new_tokens = {}\n", self.new_tokens));
        rollouts_body.push_str("seeds = [0]\n");
        rollouts_body.push_str("prompts = [\n");
        for p in &prompts {
            rollouts_body.push_str(&format!("\t{},\n", toml_string(p)));
        }
        rollouts_body.push_str(
            "]\n\n[settings.greedy]\ntemperature = 0.0\ntop_k = 0\ntop_p = 1.0\ndry = 0.0\n",
        );

        let batch_dir = self.root.join("runs").join("cyborg-lane");
        std::fs::create_dir_all(&batch_dir)
            .map_err(|e| format!("cyborg lane: mkdir {}: {e}", batch_dir.display()))?;
        // Relative to the engine root — the subprocess's cwd (the CLI arg
        // resolves from the cwd, unlike the config's own paths).
        let rollouts_rel = Path::new("runs/cyborg-lane/m3-rollouts-lane.toml");
        let rollouts_path = self.root.join(rollouts_rel);
        std::fs::write(&rollouts_path, &rollouts_body)
            .map_err(|e| format!("cyborg lane: write {}: {e}", rollouts_path.display()))?;

        // ONE subprocess per batch: programs boot once (the module doc's
        // wire law). The engine needs the gated base model on first load —
        // HF_TOKEN passes through when set.
        // The LANED config: CYBORG_CONFIG with TWO [chat] lines raised —
        // `max_tokens` to fit the rendered prompts (banking77's 77-option
        // letter list is ~400+ tokens alone; the shipped 256 refuses the
        // render — the engine's own `Refused` error names the budget) and
        // `timeout` for the sandbox's once-per-batch program definition
        // (23,557 programs on 4 workers measured ~30-60 s warm on m3; the
        // shipped 60 s is the m3-warm budget and an overrun ENDS THE SESSION
        // — a cold first definition on a fresh rig can exceed it, the
        // retry4-class instant per-suite error). One deterministic,
        // SECTION-AWARE rewrite ([chat] only — the config also carries a
        // [sandbox] timeout = 120.0 that must stay verbatim), written at the
        // ENGINE ROOT beside the source config so every config-relative path
        // (run dir, dataset dir, pile) resolves IDENTICALLY — only the two
        // chat lines differ.
        let config_src = self.root.join(&self.config);
        let config_text = std::fs::read_to_string(&config_src)
            .map_err(|e| format!("cyborg lane: read config {}: {e}", config_src.display()))?;
        let lane_budget = 2048u32;
        let lane_timeout = 600.0f64;
        let mut config_out = String::with_capacity(config_text.len());
        let mut patched = false;
        let mut timeout_patched = false;
        let mut section = String::new();
        for line in config_text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                section = trimmed.to_string();
            }
            if section == "[chat]" && trimmed.starts_with("timeout") {
                config_out.push_str(&format!(
                    "timeout = {lane_timeout} # raised by src/lanes/cyborg.rs (the sandbox defines 23,557 programs once per batch; the shipped 60 s is the m3-warm budget)\n"
                ));
                timeout_patched = true;
            } else if section == "[chat]" && trimmed.starts_with("max_tokens") {
                config_out.push_str(&format!("max_tokens = {lane_budget} # raised by src/lanes/cyborg.rs (the MC-letter render needs the option list budget)\n"));
                patched = true;
            } else {
                config_out.push_str(line);
                config_out.push('\n');
            }
        }
        if !patched || !timeout_patched {
            return Err(format!(
                "cyborg lane: config {} carries no [chat] {} line — the lane's \
                 budget/timeout patch has nothing to rewrite (found max_tokens={patched} \
                 timeout={timeout_patched})",
                config_src.display(),
                if patched { "timeout" } else { "max_tokens" }
            ));
        }
        let config_rel = Path::new("m3-lane-config.toml");
        let config_path = self.root.join(config_rel);
        std::fs::write(&config_path, &config_out)
            .map_err(|e| format!("cyborg lane: write {}: {e}", config_path.display()))?;

        let t0 = Instant::now();
        let out = Command::new("uv")
            .arg("run")
            .arg("cyborg-clm")
            .arg("rollouts")
            .arg(config_rel)
            .arg(rollouts_rel)
            .arg(&self.checkpoint)
            .current_dir(&self.root)
            .env("HF_TOKEN", std::env::var("HF_TOKEN").unwrap_or_default())
            .output()
            .map_err(|e| format!("cyborg lane: spawn uv run cyborg-clm: {e}"))?;
        let wall = t0.elapsed().as_secs_f64();
        if !out.status.success() {
            let tail: String = String::from_utf8_lossy(&out.stderr)
                .lines()
                .rev()
                .take(12)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            return Err(format!(
                "cyborg lane: engine rollouts failed ({}):\n{tail}",
                out.status
            ));
        }

        // Read the rollout records (the engine overwrites the checkpoint's
        // file per invocation — Issue 148's observed behavior).
        // The config's `run` value is relative to the CONFIG's dir (= the
        // engine root here) — join it as-is, never a second "runs".
        let records_path = self
            .root
            .join(config_run_dir(&self.root.join(&self.config))?)
            .join("rollouts")
            .join(format!("{}.jsonl", self.checkpoint));
        let raw = std::fs::read_to_string(&records_path).map_err(|e| {
            format!(
                "cyborg lane: read {}: {e} (the engine's run dir may differ — \
                 set CYBORG_CONFIG to a config whose `run` dir this lane can \
                 resolve)",
                records_path.display()
            )
        })?;
        let records: Vec<Value> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()
            .map_err(|e| format!("cyborg lane: parse {}: {e}", records_path.display()))?;
        // One record PER PROMPT per run (greedy + one seed = one run): each
        // record's `records` array carries the prompt record then one step
        // record PER DECODED TOKEN, each step's `plain`/`replaced` one token
        // of the two continuations. The answer text is the CONCATENATION of
        // the step tokens (new_tokens=4 → a four-token answer window; the
        // exact-match law reads the first standalone letter from it).
        if records.len() < rendered.len() {
            return Err(format!(
                "cyborg lane: {} carries {} records for {} prompts — the \
                 engine wrote fewer runs than prompts (the seeds footgun?)",
                records_path.display(),
                records.len(),
                rendered.len()
            ));
        }

        // Project: continuation text → pick per rendered prompt, in order.
        // The engine's step records run plain AND replaced side by side;
        // the LANE's answer is the REPLACED column (the checkpoint IS the
        // arm); plain agreement is counted for the disclosure line.
        let mut plain_texts: Vec<String> = Vec::with_capacity(rendered.len());
        let mut replaced_texts: Vec<String> = Vec::with_capacity(rendered.len());
        for record in records.iter().take(rendered.len()) {
            let steps = record["records"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|r| r.get("step").is_some())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut plain = String::new();
            let mut replaced = String::new();
            for step in &steps {
                plain.push_str(
                    step.get("plain")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                );
                replaced.push_str(
                    step.get("replaced")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                );
            }
            plain_texts.push(plain);
            replaced_texts.push(replaced);
        }
        let mut agreement = 0usize;
        let mut parse_refusals = 0usize;
        // QUESTION-INDEXED answers: every case carries exactly one entry
        // per question at ITS OWN width (the non-choice refusal row = the
        // one-home question_option_count, floored at 1), and a rendered
        // answer OVERWRITES its own slot. Never position-packed — a mixed
        // case packed positionally reads a neighbour's answer at every
        // question after the first non-choice one (wrong answers, and the
        // retry6 panic class when a short tail falls through).
        let mut out: Vec<Vec<(Vec<f64>, Option<usize>)>> = cases
            .iter()
            .map(|c| {
                c.questions
                    .iter()
                    .map(|q| {
                        (
                            vec![0.0; crate::harness::suites::question_option_count(q).max(1)],
                            None,
                        )
                    })
                    .collect()
            })
            .collect();
        let mut plain_out = out.clone();
        for (i, r) in rendered.iter().enumerate() {
            let replaced_pick = parse_answer(&replaced_texts[i], &r.keys);
            let plain_pick = parse_answer(&plain_texts[i], &r.keys);
            if replaced_pick.is_none() {
                parse_refusals += 1;
            }
            if replaced_pick.is_some() && replaced_pick == plain_pick {
                agreement += 1;
            }
            let n = r.keys.len();
            let mut probs = vec![0.0; n];
            if let Some(idx) = replaced_pick {
                probs[idx] = 1.0;
            }
            out[r.case_i][r.q_i] = (probs, replaced_pick);
            let mut plain_probs = vec![0.0; n];
            if let Some(idx) = plain_pick {
                plain_probs[idx] = 1.0;
            }
            plain_out[r.case_i][r.q_i] = (plain_probs, plain_pick);
        }
        Ok((out, plain_out, wall, refusals + parse_refusals, agreement))
    }
}

/// The plain column's parse-refusal count for the batch (the disclosure
/// line reads it beside the replaced column's) — recomputed from the
/// projections the caller holds, never a second engine pass.
pub fn plain_refusal_count(plain: &BatchAnswers) -> usize {
    plain
        .iter()
        .flatten()
        .filter(|(_, pick)| pick.is_none())
        .count()
}

/// The `run` dir a config names — read from the TOML (one `run = "…"` line;
/// the bring-up configs carry it at the top). Values are relative to the
/// config's dir, which IS the engine root here.
fn config_run_dir(config: &Path) -> Result<String, String> {
    let path = config;
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cyborg lane: read config {}: {e}", path.display()))?;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("run") {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let v = rest.trim().trim_matches('"');
                if !v.is_empty() {
                    return Ok(v.to_string());
                }
            }
        }
    }
    Err(format!(
        "cyborg lane: config {} names no run dir",
        path.display()
    ))
}

/// A TOML basic string with the escapes the engine's TOML reader needs
/// (backslash, quote, control chars as \\u; newlines are the \\n form the
/// shipped rollouts.toml itself uses inside its prompt strings).
fn toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push('\t'),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::{parse_answer, spreadsheet_letter, toml_string};

    #[test]
    fn spreadsheet_letters_wrap() {
        assert_eq!(spreadsheet_letter(0), "A");
        assert_eq!(spreadsheet_letter(25), "Z");
        assert_eq!(spreadsheet_letter(26), "AA");
        assert_eq!(spreadsheet_letter(76), "BY");
    }

    /// The retry6 panic class, pinned on the REAL dataset pages (skip-loud
    /// without them): every built typed_decisions question's gold idx sits
    /// INSIDE its own option width — the precondition the misaligned
    /// position-packed answers violated (a noul question's gold 1 read a
    /// slot that could be short). The lane's answers are question-indexed
    /// at `question_option_count` widths by construction now; this test
    /// pins the widths the builder's Issue-125 guard promises, so a
    /// dataset drift or a width-helper regression reds HERE, not on a rig
    /// 60 minutes into a cell.
    #[test]
    fn typed_decisions_rows_keep_gold_inside_the_option_width() {
        let root = std::path::Path::new(".raw/datasets/typed_decisions");
        let Ok(entries) = std::fs::read_dir(root) else {
            eprintln!("skip: no typed_decisions pages at {}", root.display());
            return;
        };
        let mut pages = 0usize;
        let mut questions = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            pages += 1;
            let raw = std::fs::read_to_string(&path).expect("read page");
            let suite = crate::harness::suites::build_typed_decisions(
                &serde_json::from_str(&raw).expect("parse page"),
                10_000,
            );
            for case in &suite.cases {
                for (q, g) in case.questions.iter().zip(case.gold.iter()) {
                    questions += 1;
                    let width = crate::harness::suites::question_option_count(q).max(1);
                    assert!(
                        g.idx < width,
                        "{} q{} ({}): gold {} outside width {width} — the \
                         refusal/projection rows would panic in hard_metrics",
                        case.id,
                        q.qid,
                        q.kind.as_str(),
                        g.idx
                    );
                }
            }
        }
        assert!(pages > 0, "typed_decisions dir exists but no pages read");
        eprintln!("widths pinned over {pages} page(s), {questions} question(s)");
    }

    #[test]
    fn parse_letter_forms() {
        let keys = vec!["alpha".to_string(), "beta".to_string(), "gamma".to_string()];
        assert_eq!(parse_answer(" A", &keys), Some(0));
        assert_eq!(parse_answer("B.", &keys), Some(1));
        assert_eq!(parse_answer("(C)", &keys), Some(2));
        assert_eq!(parse_answer("C is the answer", &keys), Some(2));
        // Out-of-range letters refuse (never wrap into a wrong option).
        assert_eq!(parse_answer("Z", &keys), None);
        // Nothing parseable refuses.
        assert_eq!(parse_answer("the moon", &keys), None);
        assert_eq!(parse_answer("", &keys), None);
        // The exact-key prefix law, unambiguous only.
        assert_eq!(parse_answer("alpha wins", &keys), Some(0));
        assert_eq!(parse_answer("ALPHA", &keys), Some(0));
    }

    #[test]
    fn toml_string_escapes() {
        assert_eq!(toml_string("plain"), "\"plain\"");
        assert_eq!(toml_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
